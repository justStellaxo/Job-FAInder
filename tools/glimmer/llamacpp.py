"""Glimmer INT4 with a pinned llama.cpp build, for NVIDIA cards that vLLM's NVFP4 path excludes.

Needs neither Torch nor vLLM. llama-server is a private child process on a Unix
socket. Importing this module starts nothing and downloads nothing.
"""

import asyncio
import ctypes
import hashlib
import http.client
import json
import os
import re
import shutil
import signal
import struct
import subprocess
import sys
import tarfile
import tempfile
import time
import urllib.error
import urllib.parse
import urllib.request
from contextlib import asynccontextmanager, suppress
from pathlib import Path

import inference
from inference import InferenceError, available

MODEL = "meta-models/Muse-Glimmer-1.5-30B-GGUF"
REVISION = "916bf4e6737f6e99751310a7d4c569f21da516aa"
BUILD = "b13743"
WEIGHTS = "Muse-Glimmer-1.5-30B-INT4-Q4_K.gguf"
DRAFT = "dflash-Muse-Glimmer-1.5-30B-INT4-Q4_K.gguf"
ARCHIVE = f"llama-{BUILD}-bin-ubuntu-cuda-12.8-x64"
CUDART = "cudart-" + ARCHIVE
HUB = f"https://huggingface.co/{MODEL}/resolve/{REVISION}/"
GITHUB = f"https://github.com/ggml-org/llama.cpp/releases/download/{BUILD}/"
# name: origin, bytes, SHA-256
MODELS = {
    "LICENSE": (HUB, 11358, "cfc7749b96f63bd31c3c42b5c471bf756814053e847c10f3eb003417bc523d30"),
    "USAGE_POLICY.md": (
        HUB,
        5238,
        "d04f6dc1bba1bdef906c089b0e1b773dbdcc2189165f8ee776ba8f54081056af",
    ),
    WEIGHTS: (
        HUB,
        15686273440,
        "ded20b3bb3e98b9872a53e6e4c59b4b2e4c77d793c9559ac5c534d415addeb91",
    ),
    DRAFT: (
        HUB,
        1883980192,
        "f60ab6dee1087d830cea161e8b9aa0190fe4e1dd857a78caa892aa2664f461d2",
    ),
}
ARCHIVES = {
    ARCHIVE + ".tar.gz": (
        GITHUB,
        245347370,
        "95aa2f07fdb2ab57d247a3a2ad332eac46641ca3086de7f46fa29affca98ba64",
    ),
    CUDART + ".tar.gz": (
        GITHUB,
        594373749,
        "6c9bdc8e7b8c5762ff87bb9c38e1339f2b738bf9bc0e4d0fb148f96d76a3bda5",
    ),
}
# Fingerprint of everything both archives unpack to. An added library also changes it.
RUNTIME = "32eb8b321ac87639b721b4358496501f420b16f28b90651a4d7e9ed5778a6f88"
RUNTIME_BYTES = 2_100_000_000  # both archives and their contents during the setup
HOSTS = ("huggingface.co", "github.com")
HOST_SUFFIXES = (".hf.co", ".githubusercontent.com")
RESUMES = 5
CHUNK = 4 * 1024**2

CONTEXT = inference.STANDARD
LAYERS = 53  # 52 blocks and the output layer
DRAFT_LAYERS = 6  # five blocks and the output layer
SPECULATIVE = 15
DFLASH = False  # Until a card has shown that it is faster and answers alike.
SEED = 3615
MIB = 1024**2
# The model alone peaked at 15,126 MiB on an L4. The share of DFlash-2 (weights,
# its small window cache and work buffers) is an estimate, not yet a measurement.
MODEL_MIB = 15360
DRAFT_MIB = 2560
DRIVER = 570  # first driver branch for CUDA 12.8
CAPABILITY = (7, 5)  # this build ran on 7.5 and 8.9
GLIBC = (2, 38)  # pinned llama-server archive requires glibc 2.38 and GLIBCXX_3.4.32
GLIBCXX = "GLIBCXX_3.4.32"
START_SECONDS = 420
STOP_SECONDS = 15
# llama-server polls client disconnects once per second during prefill and finishes the
# running 512-token batch before checking again, followed by two idle checks.
RELEASE_SECONDS = 3
LINE = 4 * MIB
# Fixed for one service version. DFlash-2 only proposes tokens, every one is checked by
# the same model, so the switch stays outside of the identity and is reported separately.
PROFILE = f"{MODEL}@{REVISION};file={WEIGHTS};llama.cpp={BUILD};kv=f16;dflash=optional;text-json=1"

# The engine must never outlive this program, even when it is killed, and never dump memory.
BOOT = (
    "import ctypes,os,resource,signal,sys\n"
    "resource.setrlimit(resource.RLIMIT_CORE,(0,0))\n"
    "if ctypes.CDLL(None).prctl(1,signal.SIGKILL,0,0,0)!=0 or os.getppid()!=int(sys.argv[1]):"
    " sys.exit(125)\n"
    "os.execv(sys.argv[2],sys.argv[2:])\n"
)


def root():
    base = os.environ.get("XDG_CACHE_HOME", "")
    base = Path(base) if base.startswith("/") else Path.home() / ".cache"
    return base / "jobfinder-glimmer"


# --- files ----------------------------------------------------------------------------------


def trusted(url):
    part = urllib.parse.urlsplit(url)
    host = part.hostname or ""
    return part.scheme == "https" and (host in HOSTS or host.endswith(HOST_SUFFIXES))


class Redirects(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        if not trusted(newurl):
            raise ValueError("Der Download leitet auf eine unerwartete Adresse um.")
        return super().redirect_request(req, fp, code, msg, headers, newurl)


def open_url(url, offset):
    """No login and no cookies. The only extra header continues a dropped transfer."""
    if not trusted(url):
        raise ValueError("Unerwartete Adresse.")
    headers = {"Accept-Encoding": "identity", "User-Agent": "glimmer-setup"}
    if offset:
        headers["Range"] = f"bytes={offset}-"
    opener = urllib.request.build_opener(Redirects())
    return opener.open(urllib.request.Request(url, headers=headers), timeout=60)


def sha256(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def fetch(name, pin, folder, say=lambda text: None):
    """Download one pinned file. A partial file from an earlier attempt is continued."""
    origin, size, digest = pin
    target, partial = folder / name, folder / (name + ".part")
    if target.is_file() and target.stat().st_size == size and sha256(target) == digest:
        return target
    failures = 0
    while (done := partial.stat().st_size if partial.exists() else 0) < size:
        try:
            with open_url(origin + name, done) as reply, partial.open("ab") as out:
                start = reply.headers.get("Content-Range") or ""
                if done and (reply.status != 206 or not start.startswith(f"bytes {done}-")):
                    out.truncate(0)
                    raise OSError
                note = time.monotonic() + 15
                while done < size and (block := reply.read(min(CHUNK, size - done))):
                    out.write(block)
                    done += len(block)
                    if time.monotonic() >= note:
                        note = time.monotonic() + 15
                        say(f"{name}: {done / size:.0%} von {size / 1e9:.1f} GB")
                if done < size:
                    raise OSError
        except (OSError, http.client.HTTPException) as error:
            code = error.code if isinstance(error, urllib.error.HTTPError) else None
            failures += 1
            if failures > RESUMES or (code is not None and 400 <= code < 500):
                raise ValueError(f"Download abgebrochen für {name}.") from None
            time.sleep(1)
    if partial.stat().st_size != size or sha256(partial) != digest:
        partial.unlink()
        raise ValueError(f"Prüfsumme stimmt nicht für {name}.")
    os.replace(partial, target)
    return target


def fingerprint(folder):
    """One hash over names, link targets, the executable bit and every byte below a folder."""
    lines = []
    for path in sorted(folder.rglob("*")):
        name = path.relative_to(folder).as_posix()
        if path.is_symlink():
            lines.append(f"{name} -> {os.readlink(path)}")
        elif path.is_file():
            lines.append(f"{name} {path.stat().st_mode & 0o100:o} {sha256(path)}")
        elif not path.is_dir():
            raise ValueError("Unerwartete Datei in der Laufzeit.")
    return hashlib.sha256("\n".join(lines).encode()).hexdigest()


def unpack(folder, target):
    """Unpack both archives next to the target and move the verified result into place."""
    with tempfile.TemporaryDirectory(dir=folder, prefix=".runtime-") as scratch:
        fresh = Path(scratch) / "runtime"
        fresh.mkdir()
        for name in ARCHIVES:
            with tarfile.open(folder / name, "r:gz") as archive:
                archive.extractall(fresh, filter="data")
        if fingerprint(fresh) != RUNTIME:
            raise ValueError("Die entpackte Laufzeit stimmt nicht.")
        if target.exists():
            os.replace(target, Path(scratch) / "previous")
        os.replace(fresh, target)


def prepare(*, download=False, dflash=True, say=lambda text: None):
    """Verify the pinned runtime and models. Only an explicit download uses the network."""
    base = root()
    models, runtime = base / REVISION, base / f"{BUILD}-cuda-12.8"
    if download:
        models.mkdir(parents=True, exist_ok=True)
        missing = sum(
            size
            for name, (_, size, _) in MODELS.items()
            if not (models / name).exists() and not (models / (name + ".part")).exists()
        )
        if not runtime.is_dir():
            missing += RUNTIME_BYTES
        if shutil.disk_usage(base).free < missing:
            raise ValueError(f"Zu wenig Speicherplatz, nötig sind {missing / 1e9:.1f} GB.")
        for name, pin in MODELS.items():
            say(f"{name} wird geprüft oder geladen.")
            fetch(name, pin, models, say)
        if not runtime.is_dir() or fingerprint(runtime) != RUNTIME:
            for name, pin in ARCHIVES.items():
                say(f"{name} wird geprüft oder geladen.")
                fetch(name, pin, base, say)
            unpack(base, runtime)
            for name in ARCHIVES:
                (base / name).unlink()
    else:
        for name, (_, size, digest) in MODELS.items():
            path = models / name
            if name == DRAFT and not dflash:
                continue
            if path.stat().st_size != size or sha256(path) != digest:
                raise ValueError(f"Prüfsumme stimmt nicht für {name}.")
        if not runtime.is_dir():
            raise FileNotFoundError
        if fingerprint(runtime) != RUNTIME:
            raise ValueError("Die Laufzeit stimmt nicht.")
    return (
        runtime / f"llama-{BUILD}" / "llama-server",
        runtime / CUDART,
        models / WEIGHTS,
        models / DRAFT if dflash else None,
    )


# --- card -----------------------------------------------------------------------------------


def query():
    """Ask the driver's own tool. This works before anything has been downloaded."""
    fields = "name,driver_version,compute_cap,memory.total,memory.free,mig.mode.current"
    command = ["nvidia-smi", "--query-gpu=" + fields, "--format=csv,noheader,nounits"]
    if (chosen := os.environ.get("CUDA_VISIBLE_DEVICES")) is not None:
        if not re.fullmatch(r"[0-9]{1,2}|GPU-[0-9a-f-]{8,64}", chosen):
            raise InferenceError("multiple_devices" if chosen else "unsupported_device")
        command.append("--id=" + chosen)
    try:
        reply = subprocess.run(
            command,
            timeout=15,
            stdin=subprocess.DEVNULL,
            capture_output=True,
            text=True,
            check=True,
        ).stdout
    except (OSError, subprocess.SubprocessError):
        raise InferenceError("unsupported_device") from None
    rows = [[part.strip() for part in line.split(",")] for line in reply.splitlines() if line]
    if len(rows) != 1:
        # The service would have to guess which card is meant.
        raise InferenceError("multiple_devices" if rows else "unsupported_device")
    (row,) = rows
    if (
        len(row) != 6
        or not re.fullmatch(r"\d+(\.\d+)+", row[1])
        or not re.fullmatch(r"\d+\.\d+", row[2])
        or not all(part.isdecimal() for part in row[3:5])
        or row[5] == "Enabled"
    ):
        raise InferenceError("unsupported_device")
    return row[0], row[1], tuple(map(int, row[2].split("."))), int(row[3]), int(row[4])


def required(total, dflash):
    """MiB that must be free before loading, including the same reserve as the vLLM path."""
    reserve = -(-inference.memory_reserve(total * MIB) // MIB)
    return MODEL_MIB + (DRAFT_MIB if dflash else 0) + reserve


class _LinkMap(ctypes.Structure):
    _fields_ = [("l_addr", ctypes.c_void_p), ("l_name", ctypes.c_char_p)]


def glibc_version():
    """Return the running glibc version as (major, minor), or None if unavailable."""
    try:
        text = os.confstr("CS_GNU_LIBC_VERSION")
    except (AttributeError, ValueError, OSError):
        return None
    match = re.fullmatch(r"glibc (\d+)\.(\d+)(?:\.\d+)*", text or "")
    return (int(match[1]), int(match[2])) if match else None


def _libstdcxx():
    """Resolve libstdc++.so.6 through the system dynamic linker."""
    try:
        library = ctypes.CDLL("libstdc++.so.6")
        dlinfo = ctypes.CDLL(None).dlinfo
        dlinfo.argtypes = [ctypes.c_void_p, ctypes.c_int, ctypes.c_void_p]
        dlinfo.restype = ctypes.c_int
        link = ctypes.POINTER(_LinkMap)()
        if dlinfo(library._handle, 2, ctypes.byref(link)) != 0 or not link:
            return None
        name = link.contents.l_name
        return Path(os.fsdecode(name)) if name else None
    except (AttributeError, OSError):
        return None


def _verdefs(path):
    """Read ELF64 symbol version definitions (SHT_GNU_verdef) from a shared library."""
    try:
        with path.open("rb") as stream:
            header = stream.read(64)
            if len(header) < 64 or header[:6] != b"\x7fELF\x02\x01":
                return set()
            (shoff,) = struct.unpack_from("<Q", header, 40)
            shentsize, shnum = struct.unpack_from("<HH", header, 58)
            if not shoff or shentsize < 64 or not shnum:
                return set()
            stream.seek(shoff)
            table = stream.read(shentsize * shnum)
            if len(table) < shentsize * shnum:
                return set()
            sections = [struct.unpack_from("<IIQQQQII", table, i * shentsize) for i in range(shnum)]
            for _, kind, _, _, offset, size, link, count in sections:
                if kind != 0x6FFFFFFD or not (0 <= link < shnum):
                    continue
                _, _, _, _, str_off, str_size, _, _ = sections[link]
                stream.seek(offset)
                verdef = stream.read(size)
                stream.seek(str_off)
                dynstr = stream.read(str_size)
                names = set()
                pos = 0
                for _ in range(count):
                    if pos + 20 > len(verdef):
                        break
                    _, _, _, _, _, aux, nxt = struct.unpack_from("<HHHHIII", verdef, pos)
                    if pos + aux + 4 > len(verdef):
                        break
                    (name_off,) = struct.unpack_from("<I", verdef, pos + aux)
                    end = dynstr.find(b"\x00", name_off)
                    if 0 <= name_off < end:
                        names.add(dynstr[name_off:end].decode("ascii", "ignore"))
                    if not nxt:
                        break
                    pos += nxt
                return names
    except (OSError, struct.error):
        return set()
    return set()


def check_system():
    """Verify the system libraries needed by the pinned llama-server archive before download."""
    libc = glibc_version()
    if libc is None or libc < GLIBC:
        raise InferenceError("unsupported_system")
    stdcxx = _libstdcxx()
    if stdcxx is None or GLIBCXX not in _verdefs(stdcxx):
        raise InferenceError("unsupported_system")


def device_profile(dflash=DFLASH):
    check_system()
    name, driver, capability, total, free = query()
    if capability < CAPABILITY:
        raise InferenceError("unsupported_device")
    if int(driver.split(".")[0]) < DRIVER:
        raise InferenceError("unsupported_driver")
    if not 0 < free <= total or free < required(total, dflash):
        raise InferenceError("insufficient_vram")
    return name, total, free


# --- engine ---------------------------------------------------------------------------------


def arguments(socket, weights, draft):
    speculative = ["--spec-type", "none"]
    if draft:
        # This driver reads the kind of draft from the file and then runs DFlash-2.
        speculative = ["--spec-type", "draft-dflash", "--model-draft", str(draft)]
        speculative += ["--spec-draft-n-max", str(SPECULATIVE)]
        speculative += ["--spec-draft-device", "CUDA0", "--spec-draft-ngl", "999"]
    return [
        *("--host", str(socket), "--port", "1"),  # a path ending in .sock opens no TCP port
        *("--offline", "--no-webui", "--alias", "glimmer-local", "--model", str(weights)),
        *("--fit", "off", "--ctx-size", str(CONTEXT), "--parallel", "1"),
        *("--batch-size", "512", "--ubatch-size", "512", "--load-mode", "mmap"),
        *("--no-context-shift", "--no-cache-prompt", "--cache-ram", "0"),
        *("--device", "CUDA0", "--gpu-layers", str(LAYERS), "--kv-offload"),
        *("--cache-type-k", "f16", "--cache-type-v", "f16", "--flash-attn", "on"),
        *("--threads", "2", "--threads-batch", "2"),
        *("--log-colors", "off", "--log-verbosity", "4"),
        *speculative,
    ]


def environment(home, server, libraries):
    env = {k: os.environ[k] for k in ("PATH", "CUDA_VISIBLE_DEVICES") if k in os.environ}
    paths = [str(server.parent), str(libraries), os.environ.get("LD_LIBRARY_PATH", "")]
    paths.append("/usr/lib64-nvidia")  # driver library on some hosted machines
    env.update(
        HOME=str(home),
        TMPDIR=str(home),
        LANG="C.UTF-8",
        LD_LIBRARY_PATH=":".join(filter(None, paths)),
        OMP_NUM_THREADS="2",
        HF_HUB_OFFLINE="1",
        CUDA_DEVICE_ORDER="PCI_BUS_ID",  # the numbering of nvidia-smi
        # Cards without ready-made kernels compile them once. Keep only those, no texts.
        CUDA_CACHE_PATH=str(root() / "kernels"),
    )
    return env


class Engine:
    """The one llama-server of a session, reachable only through a private socket."""

    context = CONTEXT

    def __init__(self, process, client, weights, dflash):
        self.process, self.client = process, client
        self.weights, self.dflash = weights, dflash
        self.offloaded = []
        self.memory_error = False
        self.reader = asyncio.create_task(self._read())

    @property
    def errored(self):
        return self.process.returncode is not None

    async def _read(self):
        """Keep two facts from the log in memory and drop every line. Nothing is written."""
        rest = b""
        while block := await self.process.stdout.read(65536):
            *lines, rest = (rest + block).split(b"\n")
            rest = rest[-4096:]
            for line in lines:
                if found := re.search(rb"offloaded (\d+)/(\d+) layers to GPU", line):
                    self.offloaded.append(tuple(map(int, found.groups())))
                elif b"out of memory" in line or b"failed to allocate" in line:
                    self.memory_error = True

    async def call(self, method, path, body=None):
        async with self.client.request(method, path, json=body) as reply:
            if reply.status != 200:
                raise InferenceError("model_unavailable")
            return json.loads(await reply.content.read())

    async def idle(self):
        slots = await self.call("GET", "/slots")
        return (
            isinstance(slots, list)
            and len(slots) == 1
            and slots[0].get("is_processing") is False
            and slots[0]
        )

    async def ready(self):
        from aiohttp import ClientError

        while True:
            if self.errored:
                await self.reader
                raise InferenceError("insufficient_vram" if self.memory_error else "startup_failed")
            with suppress(ClientError, OSError, InferenceError, ValueError):
                if await self.call("GET", "/health") == {"status": "ok"}:
                    return
            await asyncio.sleep(0.25)

    async def verify(self):
        """The running engine must confirm the fixed values. A failed draft is not an error
        for llama-server, it would silently continue without DFlash-2."""
        props = await self.call("GET", "/props")
        slot = await self.idle()
        layers = [(LAYERS, LAYERS)] + ([(DRAFT_LAYERS, DRAFT_LAYERS)] if self.dflash else [])
        if (
            self.offloaded != layers
            or props.get("total_slots") != 1
            or props.get("model_path") != str(self.weights)
            or not slot
            or slot.get("n_ctx") != CONTEXT
            or slot.get("speculative") is not self.dflash
        ):
            raise InferenceError("unsupported_profile")

    def _group(self, sig):
        try:
            os.killpg(self.process.pid, sig)
            return True
        except ProcessLookupError:
            return False

    async def stop(self):
        """Ask first, then force. True only when the whole process group is gone, as the
        driver returns the card's memory with the end of the process."""
        for sig in (signal.SIGTERM, signal.SIGKILL):
            if self.process.returncode is None or self._group(0):
                self._group(sig)
                with suppress(TimeoutError):
                    await asyncio.wait_for(self.process.wait(), STOP_SECONDS)
        with suppress(TimeoutError):  # the log ends together with the process
            await asyncio.wait_for(self.reader, 1)
        return self.process.returncode is not None and not self._group(0)


async def _finish(operation):
    """Complete the shutdown even if a second cancellation arrives meanwhile."""
    task = asyncio.ensure_future(operation)
    interrupted = False
    while not task.done():
        try:
            await asyncio.wait({task})
        except asyncio.CancelledError:
            interrupted = True
    if task.result() and interrupted:
        raise asyncio.CancelledError
    return task.result()


async def _wait_ready(engine, stop):
    """Wait for llama-server to answer /health, or return False immediately on stop."""
    ready = asyncio.create_task(engine.ready())
    if stop is None:
        await asyncio.wait_for(ready, START_SECONDS)
        return True
    stopping = asyncio.create_task(stop.wait())
    try:
        done, pending = await asyncio.wait(
            {ready, stopping},
            timeout=START_SECONDS,
            return_when=asyncio.FIRST_COMPLETED,
        )
        for task in pending:
            task.cancel()
        if pending:
            await asyncio.gather(*pending, return_exceptions=True)
        if not done:
            raise TimeoutError
        if ready in done and not ready.cancelled():
            ready.result()
            return True
        return False
    except BaseException:
        for task in (ready, stopping):
            if not task.done():
                task.cancel()
        await asyncio.gather(ready, stopping, return_exceptions=True)
        raise


@asynccontextmanager
async def worker(*, dflash=DFLASH, stop=None):
    """Run one pinned model for one bounded session. There is no fallback to other files."""
    from aiohttp import ClientSession, ClientTimeout, UnixConnector

    if "GPU_GLIMMER_CONFIG" in os.environ:
        raise InferenceError("local_only")
    if stop is not None and stop.is_set():
        yield None
        return
    device_profile(dflash)
    try:
        server, libraries, weights, draft = prepare(download=False, dflash=dflash)
    except (OSError, ValueError):
        raise InferenceError("missing_model") from None
    with tempfile.TemporaryDirectory(prefix="glimmer-") as folder:  # mode 0700
        socket = Path(folder) / "model.sock"
        # A new session keeps Ctrl+C away from the engine. It ends after the last answer.
        process = await asyncio.create_subprocess_exec(
            sys.executable,
            *("-IBS", "-c", BOOT, str(os.getpid()), str(server)),
            *arguments(socket, weights, draft),
            cwd=folder,
            env=environment(folder, server, libraries),
            stdin=asyncio.subprocess.DEVNULL,
            stdout=asyncio.subprocess.PIPE,
            stderr=asyncio.subprocess.STDOUT,
            start_new_session=True,
        )
        client = ClientSession(
            "http://localhost",
            connector=UnixConnector(str(socket), force_close=True),
            timeout=ClientTimeout(total=None),
            trust_env=False,
        )
        engine = Engine(process, client, weights, dflash)
        try:
            try:
                if not await _wait_ready(engine, stop):
                    yield None
                    return
            except TimeoutError:
                raise InferenceError("startup_failed") from None
            if stop is not None and stop.is_set():
                yield None
                return
            try:
                await engine.verify()
            except InferenceError as error:
                if str(error) == "unsupported_profile":
                    raise
                if stop is not None and stop.is_set():
                    yield None
                    return
                raise InferenceError("startup_failed") from None
            except Exception:  # noqa: BLE001 - never disclose backend details
                if stop is not None and stop.is_set():
                    yield None
                    return
                raise InferenceError("startup_failed") from None
            if stop is not None and stop.is_set():
                yield None
                return
            _, _, _, total, free = query()
            if free * MIB < inference.memory_reserve(total * MIB):
                raise InferenceError("insufficient_vram")
            yield engine
        finally:

            async def close():
                await client.close()
                return await engine.stop()

            if not await _finish(close()):
                raise InferenceError("shutdown_failed")


# --- generation -----------------------------------------------------------------------------


async def prompt(engine, body):
    """The template and tokenizer inside the model file, with the same input as under vLLM."""
    budget = body["max_tokens"]
    if type(budget) is not int or budget < 1 or budget >= CONTEXT:
        raise InferenceError("context_length_exceeded")
    kwargs = {"reasoning_effort": "low", "response_format": body["response_format"]}
    reply = await engine.call(
        "POST",
        "/apply-template",
        {"messages": body["messages"], "chat_template_kwargs": kwargs},
    )
    text = reply.get("prompt")
    if not isinstance(text, str) or not text.endswith("<|start|>assistant"):
        raise InferenceError("unexpected_template")
    # Open the answer directly. The template alone would start with the thinking channel.
    reply = await engine.call(
        "POST",
        "/tokenize",
        {"content": text + " to=user<|message|>", "add_special": True, "parse_special": True},
    )
    ids = reply.get("tokens")
    if (
        not isinstance(ids, list)
        or not all(type(i) is int for i in ids)
        or ids[:1] != [200000]
        or ids[1:2] == [200000]
    ):
        raise InferenceError("unexpected_template")
    if len(ids) + budget > CONTEXT:
        raise InferenceError("context_length_exceeded")
    return ids


async def _release(engine):
    """The answer's connection is closed. Confirm that the only slot is really free."""
    confirmed = False
    try:
        async with asyncio.timeout(RELEASE_SECONDS):
            free = 0
            # Twice, as a request can still be on its way into the queue.
            while free < 2:
                free = free + 1 if await engine.idle() else 0
                await asyncio.sleep(0.05)
        confirmed = True
    except Exception:  # noqa: BLE001 - never disclose backend exceptions to callers
        raise InferenceError("model_unavailable") from None
    finally:
        if not confirmed:
            engine._glimmer_release_failed = True


async def _events(reply):
    rest = b""
    async for block in reply.content.iter_any():
        *lines, rest = (rest + block).split(b"\n")
        if len(rest) > LINE:
            raise InferenceError("invalid_response")
        for line in lines:
            if line.startswith(b"data:"):
                event = json.loads(line[5:])
                if not isinstance(event, dict) or "error" in event:
                    raise InferenceError("invalid_response")
                yield event


async def _complete(engine, ids, body):
    request = {
        "prompt": ids,
        "json_schema": body["response_format"]["json_schema"]["schema"],
        "n_predict": body["max_tokens"],
        "temperature": 0.0,
        "top_k": 1,
        "seed": SEED,
        "stream": True,
        "cache_prompt": False,
        "n_keep": 0,
    }
    final, text = None, []
    try:
        async with engine.client.post("/completion", json=request) as reply:
            if reply.status != 200:
                raise InferenceError("invalid_response")
            async for event in _events(reply):
                text.append(event.get("content", ""))
                if event.get("stop") is True:
                    final = event
                    break
    finally:
        # Closing the connection cancels the request inside llama-server.
        if final is None and not engine.errored:
            await _release(engine)
    if final is None:
        raise InferenceError("invalid_response")
    used, made = final.get("tokens_evaluated"), final.get("tokens_predicted")
    if final.get("stop_type") == "limit" and final.get("truncated") is False:
        raise InferenceError("output_length_exceeded")
    if (
        final.get("stop_type") != "eos"
        or final.get("truncated") is not False
        or used != len(ids)
        or type(made) is not int
        or not 0 < made <= body["max_tokens"]
        or not all(isinstance(part, str) for part in text)
    ):
        raise InferenceError("invalid_response")
    return "".join(text), used, made


async def generate(engine, body):
    """Hold the only slot through template, generation and cleanup. No second attempt."""
    if not available(engine) or getattr(engine, "_glimmer_busy", False):
        raise InferenceError("model_unavailable")
    engine._glimmer_busy = True
    try:
        return await _complete(engine, await prompt(engine, body), body)
    except InferenceError:
        raise
    except Exception:  # noqa: BLE001 - client errors can contain parts of a request
        raise InferenceError("model_unavailable") from None
    finally:
        engine._glimmer_busy = False
