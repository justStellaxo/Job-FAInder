"""One supervised local run of the fictional Glimmer corpus. Never start on import."""

import asyncio
import os
import signal
import subprocess
import sys
import tempfile
import time
from contextlib import contextmanager
from datetime import UTC, datetime
from pathlib import Path

import inference
import review
import serve
import service
from review import require

# Digest of the 40 approved fictional bodies, including key order. Only
# the request ID may vary. Deliberately separate from the model's answers.
INPUT = "e92164ebd9f35f99f663cf5e669adfdabc9100ae1225670af045cb3276407011"
RUN_SECONDS = 900
CLEANUP_SECONDS = 15
INTERVAL = 0.25
TOLERANCE = 256 * 1024**2


def examples(folder):
    raw = review.read(folder / "request.json")
    request = review.request_data(raw)
    require(review.digest(service._encode(request["input"])) == INPUT)
    probe = review.parse(review.read(folder / "probe.json"))
    require(service._probe("jobfainder", probe, service._validate(probe)))
    require(
        review.digest(service._encode(probe))
        == "4ff9f8d8fcb86cebf52a5126eb27bcc08236ed5360509c818ba780ccde834d07"
    )
    return raw, request, probe


def remaining(end):
    left = end - time.monotonic()
    if left <= 0:
        raise TimeoutError
    return left


async def answer(engine, body, end, limit):
    start = time.monotonic()
    stop = min(end, start + limit)
    async with asyncio.timeout(remaining(stop)):
        text, used, generated = await inference.generate(engine, body)
        require(inference.available(engine))
        require(type(used) is int and 0 < used <= service.CONTEXT - body["max_tokens"])
        require(type(generated) is int and 0 < generated <= body["max_tokens"])
        require(isinstance(text, str) and 0 < len(text.encode()) <= 131072)
        service._reply(text, body["response_format"]["json_schema"]["schema"])
        if limit == service.PROBE_SECONDS:
            require(review.parse(text.encode())["ok"] is True)
    finished = time.monotonic()
    if not start < finished < stop:
        raise TimeoutError
    return {
        "content": text,
        "finish_reason": "stop",
        "input_tokens": used,
        "output_tokens": generated,
        "seconds": finished - start,
    }


async def evaluate(folder, end):
    """The child owns the complete Torch/vLLM lifecycle and never listens on a port."""
    raw, request, probe = examples(folder)
    started = time.monotonic()
    require("GPU_GLIMMER_CONFIG" not in os.environ and started < end <= started + RUN_SECONDS)
    stats = {"sha256": review.digest(raw), "context": service.CONTEXT, "profile": service.PROFILE}
    answers = []
    async with inference.worker(inference.standard_profile()) as engine:
        # The worker checks the effective model, assistant, cache and backend.
        cache = engine.vllm_config.cache_config
        stats.update(
            torch=inference.version("torch"),
            xgrammar=inference.version("xgrammar"),
            transformers=inference.version("transformers"),
            load_seconds=time.monotonic() - started,
            capacity=cache.kv_cache_size_tokens,
            gpu_memory_utilization=cache.gpu_memory_utilization,
        )
        test = await answer(engine, probe, end, service.PROBE_SECONDS)
        stats.update(
            probe_seconds=test["seconds"],
            probe_input_tokens=test["input_tokens"],
            probe_output_tokens=test["output_tokens"],
        )
        for index, body in enumerate(request["input"]):
            item = await answer(engine, body, end, service.TEXT_SECONDS)
            answers.append(dict(index=index, **item))
        shutdown = time.monotonic()
    stats.update(
        shutdown_seconds=time.monotonic() - shutdown,
        completed=len(answers),
        engine_returncode=engine._glimmer_exitcode,
    )
    result = {key: request[key] for key in ("version", "project", "request_id")}
    result.update(status="ok", telemetry=stats, result=answers)
    payload = service._encode(result)
    require(len(payload) <= review.LIMIT)
    review.validate_result(payload, request, raw)
    review.publish(folder / "completed", {"result.json": payload})


def child():
    try:
        asyncio.run(evaluate(Path(sys.argv[1]), float(sys.argv[2])))
    except TimeoutError:
        sys.exit(2)
    except inference.InferenceError as error:
        sys.exit(
            {
                "missing_model": 3,
                "unsupported_runtime": 4,
                "unsupported_device": 5,
                "insufficient_vram": 6,
                "unsupported_profile": 7,
                "shutdown_failed": 8,
            }.get(str(error), 1)
        )
    except (Exception, KeyboardInterrupt):  # noqa: BLE001 - never expose model or driver output
        sys.exit(1)


def group_alive(pid):
    try:
        os.killpg(pid, 0)
    except ProcessLookupError:
        return False
    return True


def stop(process):
    """Stop only this supervised session, including vLLM subprocesses."""
    for sig, grace in ((signal.SIGINT, 12), (signal.SIGTERM, 2), (signal.SIGKILL, 2)):
        if process.poll() is not None and not group_alive(process.pid):
            return
        try:
            if sig == signal.SIGINT and process.returncode is None:
                # The worker should run its own async shutdown first.
                process.send_signal(sig)
            else:
                os.killpg(process.pid, sig)
        except ProcessLookupError:
            pass
        until = time.monotonic() + grace
        while time.monotonic() < until:
            if process.poll() is not None and not group_alive(process.pid):
                return
            time.sleep(0.1)
    raise RuntimeError


class Device:
    """Observe this process group via the exact vLLM package's NVML bindings."""

    def __init__(self, nvml):
        self.api = nvml
        # A plain ordinal may refer to a different CUDA device. On a
        # multi-card host require the operator's single explicit GPU UUID.
        selection = os.environ.get("CUDA_VISIBLE_DEVICES")
        if selection and selection.startswith("GPU-") and "," not in selection:
            self.card = nvml.nvmlDeviceGetHandleByUUID(selection)
            require(nvml.nvmlDeviceGetUUID(self.card) == selection)
        else:
            require(selection in (None, "0") and nvml.nvmlDeviceGetCount() == 1)
            self.card = nvml.nvmlDeviceGetHandleByIndex(0)
        self.name = nvml.nvmlDeviceGetName(self.card)
        self.driver = nvml.nvmlSystemGetDriverVersion()
        self.capability = list(nvml.nvmlDeviceGetCudaComputeCapability(self.card))
        self.total, self.before = self.memory()
        self.lowest = self.before
        self.peak = 0
        self.worker_samples = 0
        self.samples = 0

    def memory(self):
        info = self.api.nvmlDeviceGetMemoryInfo(self.card)
        require(0 < info.free <= info.total)
        return info.total, info.free

    def sample(self, group):
        total, free = self.memory()
        require(total == self.total)
        self.lowest = min(self.lowest, free)
        used = 0
        for proc in self.api.nvmlDeviceGetComputeRunningProcesses_v3(self.card):
            try:
                own = os.getpgid(proc.pid) == group
            except ProcessLookupError:
                continue
            if own:
                require(type(proc.usedGpuMemory) is int and 0 <= proc.usedGpuMemory <= total)
                used += proc.usedGpuMemory
        self.samples += 1
        if used > 0:
            self.worker_samples += 1
        self.peak = max(self.peak, used)
        return free, used

    def released(self, group):
        # Driver accounting can lag a normal exit. Observe only, never restart.
        deadline = time.monotonic() + 5
        while True:
            free, used = self.sample(group)
            if not used and free + TOLERANCE >= self.before and not group_alive(group):
                return free
            remaining(deadline)
            time.sleep(INTERVAL)

    def report(self, after):
        require(
            self.worker_samples > 0 and self.lowest < self.before and 0 < self.peak <= self.total
        )
        return {
            "device": self.name,
            "driver": self.driver,
            "compute_capability": self.capability,
            "total_bytes": self.total,
            "free_before_bytes": self.before,
            "free_after_bytes": after,
            "minimum_free_bytes": self.lowest,
            "sampled_process_peak_bytes": self.peak,
            "sample_interval_seconds": INTERVAL,
            "samples": self.samples,
            "worker_samples": self.worker_samples,
            "release_tolerance_bytes": TOLERANCE,
        }


@contextmanager
def observe():
    inference.offline()
    require(inference.version("vllm") == inference.VLLM)
    from vllm.third_party import pynvml

    pynvml.nvmlInit()
    try:
        yield Device(pynvml)
    finally:
        pynvml.nvmlShutdown()


def launch(folder, end):
    return subprocess.Popen(
        [
            sys.executable,
            "-I",
            "-B",
            "-c",
            "import sys; sys.path.insert(0,sys.argv.pop(1)); import measure; measure.child()",
            str(Path(__file__).resolve().parent),
            str(folder),
            str(end),
        ],
        cwd=Path(__file__).resolve().parent,
        stdin=subprocess.DEVNULL,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
        start_new_session=True,
    )


class ReviewPending(Exception):
    pass


class ReleaseUnclear(Exception):
    pass


@contextmanager
def interrupts():
    # A signal raised inside Popen could leave the new session running
    # without a handle. Remember it until we own and can stop the child.
    requested = False

    def request(*_):
        nonlocal requested
        requested = True

    def check():
        if requested:
            raise KeyboardInterrupt

    previous = {}
    try:
        # The worker has its own session and never sees the terminal's hangup.
        # Keep an ignored hangup ignored, for example under nohup.
        for sig in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP):
            if sig == signal.SIGHUP and signal.getsignal(sig) == signal.SIG_IGN:
                continue
            previous[sig] = signal.signal(sig, request)
        yield check
    finally:
        for sig, original in previous.items():
            signal.signal(sig, original)


def supervise(folder, device):
    start = time.monotonic()
    end = start + RUN_SECONDS
    # Keep 15 s for a normal worker shutdown, then reserve time for
    # interrupt, termination, forced cleanup and observing driver release.
    cutoff = end - 23
    with interrupts() as check:
        check()
        process = launch(folder, cutoff - CLEANUP_SECONDS)
        try:
            check()
            while process.poll() is None:
                check()
                device.sample(process.pid)
                try:
                    process.wait(timeout=min(remaining(cutoff), INTERVAL))
                except subprocess.TimeoutExpired:
                    continue
            if process.returncode != 0:
                raise ChildProcessError(process.returncode)
            # Python's multiprocessing resource tracker can exit shortly
            # after its parent. Do not send signals during normal cleanup.
            until = min(cutoff, time.monotonic() + 2)
            while group_alive(process.pid):
                check()
                time.sleep(min(remaining(until), INTERVAL))
            remaining(cutoff)
        finally:
            try:
                stop(process)
                after = device.released(process.pid)
            except BaseException as exc:
                raise ReleaseUnclear from exc
        check()
    elapsed = time.monotonic() - start
    if elapsed >= RUN_SECONDS:
        raise TimeoutError
    return {
        **device.report(after),
        "process_stopped": True,
        "returncode": process.returncode,
        "total_seconds": elapsed,
    }


def sources():
    files = ["measure.py", "inference.py", "prepare.py", "serve.py"]
    return {
        **review.reviewer(),
        "measurement_sources": {
            name: review.digest(review.read(Path(__file__).resolve().with_name(name)))
            for name in files
        },
    }


def run(output, notify):
    if not sys.platform.startswith("linux") or any(
        name == "GPU_GLIMMER_CONFIG" or name.startswith("COLAB_") for name in os.environ
    ):
        raise inference.InferenceError("local_only")
    review.new_output(output)
    with tempfile.TemporaryDirectory() as tmp:
        folder = Path(tmp)
        notify("Die App erstellt die Verbindungsprobe und 40 erfundene Beispiele.")
        source = sources()
        review.rust(folder)
        raw, request, probe = examples(folder)
        require(source == sources())
        with serve.loopback(), observe() as device:
            # The socket is reserved only to exclude a concurrent text service.
            notify("Die lokale Messung läuft höchstens 15 Minuten. Abbruch mit Strg+C.")
            stamp = datetime.now(UTC).isoformat()
            measured = supervise(folder, device)
        payload = review.read(folder / "completed/result.json")
        review.validate_result(payload, request, raw)
        result = review.parse(payload)
        stats = result["telemetry"]
        require(
            stats["engine_returncode"] == 0
            and stats["profile"] == service.PROFILE
            and stats["sha256"] == review.digest(raw)
            and stats["context"] == service.CONTEXT
            and stats["capacity"] >= service.CONTEXT
            and 0 < stats["gpu_memory_utilization"] <= 1
            and stats["completed"] == len(review.IDS)
            and 0 < stats["probe_seconds"] < service.PROBE_SECONDS
            and all(0 < item["seconds"] < service.TEXT_SECONDS for item in result["result"])
        )
        stats.update(
            measured,
            started_utc=stamp,
            ended_utc=datetime.now(UTC).isoformat(),
            probe_sha256=review.digest(service._encode(probe)),
            **source,
        )
        data = service._encode(result)
        require(len(data) <= review.LIMIT)
        review.validate_result(data, request, raw)
        require(source == sources())
        review.publish(
            output,
            {
                "request.json": raw,
                "probe.json": service._encode(probe),
                "result.json": data,
            },
        )
    notify("Die Messung ist gespeichert. Modellprozess und Speicher wurden geprüft.")
    try:
        require(source == sources())
        review.check(output / "request.json", output / "result.json", output / "auswertung")
    except (
        OSError,
        ValueError,
        RuntimeError,
        TypeError,
        subprocess.SubprocessError,
        service.Failure,
    ) as exc:
        raise ReviewPending from exc
    notify(
        "40 Antworten geprüft. Das Fachurteil in einer Kopie von auswertung/review.txt ergänzen."
    )


def main(argv=None):
    parser = review.Parser(
        allow_abbrev=False,
        description="Einmalige Messung mit 40 erfundenen Beispielen auf dem eigenen Linux-Rechner.",
    )
    parser.add_argument(
        "--run-local",
        action="store_true",
        required=True,
        help="Lokale Grafikkarte und vorhandene Glimmer-Gewichte einmal verwenden.",
    )
    parser.add_argument("output", type=Path, help="Neuer privater Ausgabeordner")
    options = parser.parse_args(argv)
    with serve.private_output() as notify:
        try:
            run(options.output, notify)
            return 0
        except KeyboardInterrupt:
            notify("Messung abgebrochen. Keine automatische Wiederholung.")
            return 130
        except ReviewPending:
            notify(
                "Die Antworten bleiben erhalten. Nur die Auswertung mit review.py check wiederholen."
            )
        except ReleaseUnclear:
            notify(
                "Freigabe ungeklärt. Vor der nächsten Nutzung Prozesse und Grafikspeicher prüfen."
            )
        except FileExistsError:
            notify("Der Ausgabeordner ist bereits vorhanden. Bitte ein neues Ziel wählen.")
        except ChildProcessError as error:
            notify(
                {
                    2: "Die Zeit für die Probe oder eine Antwort ist abgelaufen.",
                    3: "Modelldateien mit prepare.py prüfen.",
                    4: "Die installierten Versionen der Laufzeit prüfen.",
                    5: "Die lokale Grafikkarte unterstützt dieses Profil nicht.",
                    6: "Zu wenig freier Grafikspeicher.",
                    7: "Das geladene Modellprofil weicht ab.",
                    8: "Der Modellprozess wurde nicht regulär beendet. Keine gültige Messung.",
                }.get(error.args[0], "Das Modell konnte den Prüflauf nicht abschließen.")
            )
        except TimeoutError:
            notify("Zeitlimit der Messung erreicht.")
        except inference.InferenceError as error:
            notify(
                "Den laufenden lokalen Dienst zuerst beenden."
                if str(error) == "address_unavailable"
                else "Nur auf dem eigenen Linux-Rechner ausführen."
            )
        except Exception:  # noqa: BLE001 - never expose model, terminal or driver data
            notify(
                "Prüfung fehlgeschlagen. Zielordner, Rust, Installation und eindeutige Geräteauswahl prüfen."
            )
    return 1


if __name__ == "__main__":
    signal.signal(signal.SIGTERM, signal.default_int_handler)
    sys.exit(main())
