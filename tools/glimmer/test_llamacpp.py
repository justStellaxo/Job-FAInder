"""Verify the llama.cpp path with a small stand-in for llama-server. No card, no model."""

import asyncio
import hashlib
import io
import json
import os
import re
import subprocess
import sys
import tarfile
import tempfile
import time
import unittest
from contextlib import nullcontext
from pathlib import Path
from secrets import token_hex
from unittest.mock import Mock, patch
from uuid import uuid4

import inference
import llamacpp
import prepare
import serve
import service
from aiohttp import ClientSession, ClientTimeout
from inference import InferenceError
from test_service import CHAT, jobfinder_probe, request

L4 = ("NVIDIA L4", "580.126.09", (8, 9), 23034, 22560)
FAKE = """#!{python}
import asyncio, json, os, signal, sys
sys.path[:0] = {path!r}
from aiohttp import web

args = dict(zip(sys.argv[1:], sys.argv[2:]))
mode = {mode!r}
draft = "--model-draft" in args
note = open({log!r}, "a", buffering=1)
print(json.dumps({{"start": sys.argv[1:], "pid": os.getpid()}}), file=note)
if mode == "oom":
    print("ggml_cuda: CUDA error: out of memory", flush=True)
    sys.exit(1)
if mode == "stubborn":
    signal.signal(signal.SIGTERM, signal.SIG_IGN)
print("load_tensors: offloaded %s/53 layers to GPU" % (20 if mode == "partial" else 53))
if draft:
    print("load_tensors: offloaded 6/6 layers to GPU")
sys.stdout.flush()
busy = False


async def health(_):
    return web.json_response({{"status": "ok"}})


async def props(_):
    return web.json_response({{"total_slots": 1, "model_path": args["--model"]}})


async def slots(_):
    row = {{"n_ctx": int(args["--ctx-size"]), "is_processing": busy}}
    return web.json_response([row | {{"speculative": draft and mode != "no-draft"}}])


async def template(req):
    body = await req.json()
    print(json.dumps({{"template": body}}), file=note)
    return web.json_response({{"prompt": "<|start|>assistant" if mode != "template" else "x"}})


async def tokenize(req):
    body = await req.json()
    print(json.dumps({{"tokenize": body}}), file=note)
    return web.json_response({{"tokens": [200000] + [10] * 15}})


async def completion(req):
    global busy
    body = await req.json()
    print(json.dumps({{"completion": body}}), file=note)
    reply = web.StreamResponse()
    await reply.prepare(req)
    busy = True

    async def send(event):
        await reply.write(b"data: " + json.dumps(event).encode() + b"\\n\\n")

    final = {{"content": "", "stop": True, "stop_type": "eos", "truncated": False}}
    final |= {{"tokens_evaluated": len(body["prompt"]), "tokens_predicted": 3}} | {final!r}
    try:
        await send({{"content": '{{"ok":', "stop": False}})
        if mode in ("block", "stuck", "stubborn"):
            await asyncio.sleep(60)
        if mode == "crash":
            os._exit(3)
        await send({{"content": "true}}", "stop": False}})
        if mode != "cut":
            await send(final)
        busy = False
    finally:
        if mode != "stuck":
            busy = False
    return reply


app = web.Application(handler_args={{"handler_cancellation": True}})
app.add_routes(
    [
        web.get("/health", health),
        web.get("/props", props),
        web.get("/slots", slots),
        web.post("/apply-template", template),
        web.post("/tokenize", tokenize),
        web.post("/completion", completion),
    ]
)
web.run_app(app, path=args["--host"], print=None, handle_signals=mode != "stubborn")
"""


class LlamaTest(unittest.IsolatedAsyncioTestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.log = self.root / "log"
        self.log.touch()
        self.query = Mock(return_value=L4)
        self.enterContext(patch.object(llamacpp, "query", self.query))
        self.enterContext(patch.dict(os.environ, {"XDG_CACHE_HOME": str(self.root)}))
        os.environ.pop("GPU_GLIMMER_CONFIG", None)

    def fake(self, mode="", **final):
        server = self.root / "llama-server"
        server.write_text(
            FAKE.format(
                python=sys.executable, path=sys.path, mode=mode, log=str(self.log), final=final
            )
        )
        server.chmod(0o700)

        def files(*, download, dflash):
            self.assertIs(download, False)
            draft = self.root / "draft.gguf" if dflash else None
            return server, self.root, self.root / "model.gguf", draft

        self.enterContext(patch.object(llamacpp, "prepare", side_effect=files))

    def seen(self, kind):
        rows = [json.loads(line) for line in self.log.read_text().splitlines()]
        return [row[kind] for row in rows if kind in row]

    def assert_gone(self):
        (process,) = [json.loads(s)["pid"] for s in self.log.read_text().splitlines() if "pid" in s]
        with self.assertRaises(ProcessLookupError):
            os.kill(process, 0)

    async def test_request_matches_the_vllm_prompt_and_the_measured_settings(self):
        self.fake()
        async with llamacpp.worker(dflash=False) as engine:
            text, used, made = await llamacpp.generate(engine, request())
        self.assertEqual((text, used, made), ('{"ok":true}', 16, 3))
        body = request()
        self.assertEqual(
            self.seen("template"),
            [
                {
                    "messages": body["messages"],
                    "chat_template_kwargs": {
                        "reasoning_effort": "low",
                        "response_format": body["response_format"],
                    },
                }
            ],
        )
        (tokens,) = self.seen("tokenize")
        self.assertEqual(tokens["content"], "<|start|>assistant to=user<|message|>")
        self.assertTrue(tokens["add_special"] and tokens["parse_special"])
        (sent,) = self.seen("completion")
        self.assertEqual(sent["json_schema"], body["response_format"]["json_schema"]["schema"])
        self.assertEqual((sent["temperature"], sent["top_k"], sent["n_predict"]), (0.0, 1, 64))
        self.assertIs(sent["cache_prompt"], False)
        self.assertNotIn("stop", sent)
        self.assert_gone()

    async def test_engine_is_private_and_starts_with_the_measured_options(self):
        self.fake()
        async with llamacpp.worker(dflash=False) as engine:
            (args,) = self.seen("start")
            socket = Path(args[args.index("--host") + 1])
            self.assertEqual(socket.suffix, ".sock")
            self.assertEqual(socket.parent.stat().st_mode & 0o777, 0o700)
            self.assertNotEqual(os.getsid(engine.process.pid), os.getsid(0))
        self.assertFalse(socket.parent.exists())
        for option, value in {
            "--ctx-size": "32768",
            "--parallel": "1",
            "--gpu-layers": "53",
            "--fit": "off",
            "--cache-ram": "0",
            "--cache-type-k": "f16",
            "--cache-type-v": "f16",
            "--flash-attn": "on",
            "--spec-type": "none",
        }.items():
            self.assertEqual(args[args.index(option) + 1], value, option)
        self.assertIn("--offline", args)
        self.assertIn("--no-cache-prompt", args)
        self.assertFalse({"--log-file", "--api-key", "--model-draft", "--mmproj"} & set(args))

    async def test_dflash_is_optional_and_must_really_be_active(self):
        self.fake()
        async with llamacpp.worker(dflash=True):
            (args,) = self.seen("start")
        for option, value in {
            "--spec-type": "draft-dflash",
            "--spec-draft-n-max": "15",
            "--spec-draft-ngl": "999",
            "--model-draft": str(self.root / "draft.gguf"),
        }.items():
            self.assertEqual(args[args.index(option) + 1], value, option)
        # llama-server only logs a failed draft and continues without it.
        self.log.write_text("")
        self.fake("no-draft")
        with self.assertRaisesRegex(InferenceError, "unsupported_profile"):
            async with llamacpp.worker(dflash=True):
                self.fail()
        self.assert_gone()

    async def test_partial_offload_or_a_failed_load_never_becomes_ready(self):
        for mode, code in (("partial", "unsupported_profile"), ("oom", "insufficient_vram")):
            with self.subTest(mode=mode):
                self.log.write_text("")
                self.fake(mode)
                with self.assertRaisesRegex(InferenceError, code):
                    async with llamacpp.worker(dflash=False):
                        self.fail()
                self.assert_gone()

    async def test_too_little_reserve_after_loading_ends_the_session(self):
        self.fake()
        self.query.side_effect = [L4, (*L4[:4], 2303)]
        with self.assertRaisesRegex(InferenceError, "insufficient_vram"):
            async with llamacpp.worker(dflash=False):
                self.fail()
        self.assert_gone()

    async def test_only_a_complete_answer_to_the_same_prompt_is_accepted(self):
        for final, code in (
            ({"stop_type": "limit"}, "output_length_exceeded"),
            ({"stop_type": "word"}, "invalid_response"),
            ({"truncated": True}, "invalid_response"),
            ({"tokens_evaluated": 15}, "invalid_response"),
            ({"tokens_predicted": 65}, "invalid_response"),
        ):
            with self.subTest(final=final):
                self.fake(**final)
                async with llamacpp.worker(dflash=False) as engine:
                    with self.assertRaisesRegex(InferenceError, code):
                        await llamacpp.generate(engine, request())
                    self.assertTrue(inference.available(engine))
        for mode in ("cut", "template"):
            with self.subTest(mode=mode):
                self.fake(mode)
                async with llamacpp.worker(dflash=False) as engine:
                    with self.assertRaises(InferenceError):
                        await llamacpp.generate(engine, request())

    async def test_text_that_does_not_fit_is_never_generated_or_shortened(self):
        self.fake()
        async with llamacpp.worker(dflash=False) as engine:
            for budget in (32768, 32753):
                with self.assertRaisesRegex(InferenceError, "context_length_exceeded"):
                    await llamacpp.generate(engine, request() | {"max_tokens": budget})
        self.assertEqual(self.seen("completion"), [])

    async def test_cancel_frees_the_slot_before_the_next_request(self):
        self.fake("block")
        async with llamacpp.worker(dflash=False) as engine:
            task = asyncio.create_task(llamacpp.generate(engine, request()))
            while not self.seen("completion"):
                await asyncio.sleep(0.02)
            with self.assertRaisesRegex(InferenceError, "model_unavailable"):
                await llamacpp.generate(engine, request())  # one at a time
            await asyncio.sleep(0.1)
            self.assertFalse(await engine.idle())
            task.cancel()
            with self.assertRaises(asyncio.CancelledError):
                await task
            self.assertTrue(await engine.idle())
            self.assertTrue(inference.available(engine))

    async def test_unconfirmed_release_or_a_crash_blocks_the_session(self):
        for mode in ("stuck", "crash"):
            with self.subTest(mode=mode):
                self.log.write_text("")
                self.fake(mode)
                async with llamacpp.worker(dflash=False) as engine:
                    task = asyncio.create_task(llamacpp.generate(engine, request()))
                    while not self.seen("completion"):
                        await asyncio.sleep(0.02)
                    await asyncio.sleep(0.1)
                    task.cancel()
                    with self.assertRaises((asyncio.CancelledError, InferenceError)):
                        await task
                    self.assertFalse(inference.available(engine))
                    with self.assertRaisesRegex(InferenceError, "model_unavailable"):
                        await llamacpp.generate(engine, request())
                self.assert_gone()

    async def test_an_engine_that_ignores_the_request_to_stop_is_ended(self):
        self.fake("stubborn")
        with patch.object(llamacpp, "STOP_SECONDS", 0.3):
            async with llamacpp.worker(dflash=False):
                pass
        self.assert_gone()

    def test_the_engine_ends_even_when_the_service_is_killed(self):
        code = (
            "import os,subprocess,sys;from pathlib import Path;import llamacpp;"
            "p=subprocess.Popen([sys.executable,'-IBS','-c',llamacpp.BOOT,str(os.getpid()),"
            "'/bin/sleep','60']);print(p.pid,flush=True);"
            "print(Path(f'/proc/{p.pid}/comm').read_text() if p.poll() is None else '');"
            "sys.stdin.read()"
        )
        with subprocess.Popen(
            [sys.executable, "-c", code],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            env=os.environ | {"PYTHONPATH": str(Path(llamacpp.__file__).parent)},
        ) as service_process:
            child = int(service_process.stdout.readline())
            comm = Path(f"/proc/{child}/comm")
            until = time.monotonic() + 10
            while comm.read_text().strip() != "sleep" and time.monotonic() < until:
                time.sleep(0.02)
            service_process.kill()
        while comm.exists() and time.monotonic() < until:
            time.sleep(0.02)
        self.assertFalse(comm.exists())

    async def test_service_reports_its_own_profile_and_ends_without_leftovers(self):
        self.fake()
        token, ready, notice = token_hex(24), asyncio.Event(), []

        def notify(text):
            notice.append(text)
            if "bereit" in text:
                ready.set()

        for dflash in (False, True):
            self.log.write_text("")
            ready.clear()
            notice.clear()
            with serve.loopback(0) as listener:
                url = f"http://127.0.0.1:{listener.getsockname()[1]}"
                running = asyncio.create_task(
                    serve.serve_bound(
                        listener,
                        {"jobfainder": token},
                        5,
                        False,
                        notify,
                        way="llama",
                        dflash=dflash,
                    )
                )
                await asyncio.wait_for(ready.wait(), 10)
                headers = {
                    "X-Request-ID": str(uuid4()),
                    "X-Project": "jobfainder",
                    "Authorization": "Bearer " + token,
                }
                async with ClientSession(url, timeout=ClientTimeout(total=5)) as client:
                    reply = await client.post(CHAT, headers=headers, json=jobfinder_probe())
                    self.assertEqual(reply.status, 200)
                    self.assertEqual(reply.headers["X-Glimmer-Profile"], llamacpp.PROFILE)
                    self.assertEqual(reply.headers["X-Glimmer-Context"], "32768")
                    info = await (await client.get("/v1/capabilities", headers=headers)).json()
                    models = await (await client.get("/v1/models", headers=headers)).json()
                running.cancel()
                with self.assertRaises(asyncio.CancelledError):
                    await running
            self.assertEqual(info["profile"], llamacpp.PROFILE)
            self.assertEqual(info["model_id"], llamacpp.MODEL)
            self.assertEqual(info["speculative_tokens"], 15 if dflash else 0)
            self.assertEqual(models["data"][0]["root"], llamacpp.MODEL)
            self.assertTrue(all("llama.cpp" in text for text in notice), notice)
            self.assertIn(f"DFlash-2 {'an' if dflash else 'aus'}", notice[-1])
            self.assertFalse(any(token in text for text in notice))
            self.assert_gone()

    async def test_no_start_for_a_long_context_or_inside_a_batch(self):
        with (
            patch.object(llamacpp, "worker", side_effect=AssertionError),
            self.assertRaisesRegex(InferenceError, "unsupported_profile"),
        ):
            await serve.serve_bound(None, {"kitbash": "x"}, 5, True, Mock(), way="llama")
        with (
            patch.dict(os.environ, {"GPU_GLIMMER_CONFIG": "set"}),
            self.assertRaisesRegex(InferenceError, "local_only"),
        ):
            async with llamacpp.worker(dflash=False):
                self.fail()
        self.query.assert_not_called()


class SetupTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.enterContext(patch.dict(os.environ, {"XDG_CACHE_HOME": str(self.root)}))
        for name in ("GPU_GLIMMER_CONFIG", "CUDA_VISIBLE_DEVICES"):
            os.environ.pop(name, None)

    def test_profiles_of_both_ways_differ_and_name_the_pinned_files(self):
        self.assertNotEqual(llamacpp.PROFILE, service.PROFILE)
        for part in (llamacpp.MODEL, llamacpp.REVISION, llamacpp.WEIGHTS, llamacpp.BUILD):
            self.assertIn(part, llamacpp.PROFILE)
        client = Path(__file__).resolve().parents[2] / "native/ai/glimmer.rs"
        source = re.sub(r'",\s+"', "", client.read_text("utf-8"))
        for profile in (llamacpp.PROFILE, service.PROFILE):
            self.assertIn(f'"{profile}"', source)

    def test_card_limits_of_this_way(self):
        def check(card, dflash=False):
            with patch.object(llamacpp, "query", return_value=card):
                return llamacpp.device_profile(dflash)

        for dflash in (False, True):
            self.assertEqual(check(L4, dflash), ("NVIDIA L4", 23034, 22560))
        # 15,360 MiB for the model, 2,560 for DFlash-2, ten percent as reserve.
        check((*L4[:4], 17664))
        check((*L4[:4], 20224), True)
        for card, dflash, code in (
            ((*L4[:4], 17663), False, "insufficient_vram"),
            ((*L4[:4], 20223), True, "insufficient_vram"),
            (("Tesla T4", "580.1", (7, 5), 15360, 15000), False, "insufficient_vram"),
            (("Tesla V100", "580.1", (7, 0), 32768, 32000), False, "unsupported_device"),
            (("NVIDIA L4", "550.54", (8, 9), 23034, 22560), False, "unsupported_driver"),
        ):
            with self.subTest(card=card), self.assertRaisesRegex(InferenceError, code):
                check(card, dflash)

    def test_card_query_never_guesses_between_cards(self):
        row = "NVIDIA L4, 580.126.09, 8.9, 23034, 22560, [N/A]\n"
        with patch.object(subprocess, "run") as run:
            run.return_value.stdout = row
            self.assertEqual(llamacpp.query(), L4)
            for text, code in (
                (row * 2, "multiple_devices"),
                ("", "unsupported_device"),
                (row.replace("[N/A]", "Enabled"), "unsupported_device"),
                (row.replace("8.9", "[N/A]"), "unsupported_device"),
            ):
                run.return_value.stdout = text
                with self.subTest(text=text), self.assertRaisesRegex(InferenceError, code):
                    llamacpp.query()
            run.return_value.stdout = row
            with patch.dict(os.environ, {"CUDA_VISIBLE_DEVICES": "1"}):
                llamacpp.query()
                self.assertEqual(run.call_args.args[0][-1], "--id=1")
            for chosen in ("0,1", "", "-1"):
                with (
                    patch.dict(os.environ, {"CUDA_VISIBLE_DEVICES": chosen}),
                    self.assertRaises(InferenceError),
                ):
                    llamacpp.query()
            run.side_effect = FileNotFoundError
            with self.assertRaisesRegex(InferenceError, "unsupported_device"):
                llamacpp.query()

    def launch(self, *args):
        output = []
        with (
            patch.object(sys, "argv", ["serve.py", *args]),
            patch.object(serve, "private_output", return_value=nullcontext(output.append)),
            patch.object(serve, "credentials", side_effect=AssertionError),
            patch.object(serve, "loopback", side_effect=AssertionError),
            patch.object(llamacpp, "prepare", side_effect=AssertionError),
        ):
            code = serve.main()
        (text,) = output
        return code, text

    def test_device_check_suggests_the_other_way_but_never_switches(self):
        failure = InferenceError("unsupported_device")
        with patch.object(inference, "device_profile", side_effect=failure):
            with patch.object(llamacpp, "query", return_value=L4):
                code, text = self.launch("--check-device")
                self.assertEqual(code, 1)
                self.assertIn("NVIDIA L4", text)
                self.assertIn("--engine llama", text)
                code, text = self.launch("--check-device", "--engine", "llama", "--dflash")
                self.assertEqual(code, 0)
                self.assertIn("llama.cpp", text)
                self.assertIn("DFlash-2 an", text)
                code, text = self.launch("--check-device", "--long-context")
                self.assertNotIn("--engine llama", text)
            small = (*L4[:3], 16384, 16000)
            with patch.object(llamacpp, "query", return_value=small):
                code, text = self.launch("--check-device")
                self.assertEqual(code, 1)
                self.assertNotIn("--engine llama", text)
            new = ("Neue Karte", "550.1", (12, 0), 97887, 97000)
            with patch.object(llamacpp, "query", return_value=new):
                code, text = self.launch("--check-device", "--engine", "llama")
                self.assertEqual(code, 1)
                self.assertIn("Treiber", text)
            with patch.object(llamacpp, "query", return_value=(*new[:2], (7, 0), *new[3:])):
                _, text = self.launch("--check-device", "--engine", "llama")
                self.assertNotIn("--engine vllm", text)

    def test_contradictory_options_fail_before_asking_for_a_secret(self):
        for args in (
            ["--engine", "llama", "--long-context"],
            ["--dflash"],
            ["--no-dflash"],
            ["--engine", "auto"],
        ):
            with (
                self.subTest(args=args),
                patch.object(sys, "argv", ["serve.py", *args]),
                patch.object(sys, "stderr", new_callable=io.StringIO),
                patch.object(serve, "credentials", side_effect=AssertionError),
                self.assertRaises(SystemExit) as failure,
            ):
                serve.main()
            self.assertEqual(failure.exception.code, 2)

    def test_the_chosen_way_reaches_the_service(self):
        for args, way, dflash in (
            ([], "vllm", False),
            (["--engine", "llama"], "llama", False),
            (["--engine", "llama", "--dflash"], "llama", True),
            (["--engine", "llama", "--no-dflash"], "llama", False),
        ):
            with (
                self.subTest(args=args),
                patch.object(sys, "argv", ["serve.py", *args]),
                patch.object(serve, "credentials", return_value={}),
                patch.object(serve, "private_output", return_value=nullcontext(Mock())),
                patch.object(serve, "serve", new_callable=Mock) as start,
                patch.object(asyncio, "run"),
            ):
                self.assertEqual(serve.main(), 0)
            self.assertEqual(start.call_args.kwargs, {"way": way, "dflash": dflash})

    def pin(self, data):
        return ("https://huggingface.co/x/", len(data), hashlib.sha256(data).hexdigest())

    def reply(self, data, status=200, start=0):
        answer = io.BytesIO(data[start:])
        answer.status = status
        answer.headers = {"Content-Range": f"bytes {start}-"} if status == 206 else {}
        return nullcontext(answer)

    def test_download_continues_a_partial_file_and_rejects_changed_bytes(self):
        data = b"synthetic weights"
        (self.root / "file.part").write_bytes(data[:5])
        with patch.object(llamacpp, "open_url", return_value=self.reply(data, 206, 5)) as get:
            llamacpp.fetch("file", self.pin(data), self.root)
            get.assert_called_once_with("https://huggingface.co/x/file", 5)
            llamacpp.fetch("file", self.pin(data), self.root)  # already complete
            get.assert_called_once()
        self.assertEqual((self.root / "file").read_bytes(), data)
        with (
            patch.object(llamacpp, "open_url", return_value=self.reply(b"x" * len(data))),
            self.assertRaisesRegex(ValueError, "Prüfsumme"),
        ):
            llamacpp.fetch("other", self.pin(data), self.root)
        self.assertFalse(list(self.root.glob("other*")))

    def test_downloads_stay_on_the_two_pinned_hosts(self):
        for url in ("http://huggingface.co/x", "https://huggingface.co.example/x"):
            with self.assertRaises(ValueError):
                llamacpp.open_url(url, 0)
        with self.assertRaises(ValueError):
            llamacpp.Redirects().redirect_request(None, None, 302, "", {}, "https://example.org/")
        for origin, size, digest in [*llamacpp.MODELS.values(), *llamacpp.ARCHIVES.values()]:
            self.assertTrue(llamacpp.trusted(origin))
            self.assertRegex(digest, "^[0-9a-f]{64}$")
            self.assertGreater(size, 0)
        self.assertIn(llamacpp.REVISION, llamacpp.HUB)
        for name in ("LICENSE", "USAGE_POLICY.md"):
            self.assertEqual(llamacpp.MODELS[name][2], prepare.TERMS[name])

    def installed(self):
        """A synthetic installation with its own pins."""
        base = llamacpp.root()
        models = base / llamacpp.REVISION
        models.mkdir(parents=True)
        pins = {}
        for name in llamacpp.MODELS:
            (models / name).write_bytes(name.encode())
            pins[name] = self.pin(name.encode())
        archives = {}
        folders = {
            llamacpp.ARCHIVE + ".tar.gz": f"llama-{llamacpp.BUILD}",
            llamacpp.CUDART + ".tar.gz": llamacpp.CUDART,
        }
        for name in llamacpp.ARCHIVES:
            data = io.BytesIO()
            with tarfile.open(fileobj=data, mode="w:gz") as archive:
                entry = tarfile.TarInfo(folders[name] + "/file")
                entry.size, entry.mode = 1, 0o755
                archive.addfile(entry, io.BytesIO(b"x"))
            (base / name).write_bytes(data.getvalue())
            archives[name] = self.pin(data.getvalue())
        with tempfile.TemporaryDirectory() as scratch:
            for name in archives:
                with tarfile.open(base / name) as archive:
                    archive.extractall(scratch, filter="data")
            digest = llamacpp.fingerprint(Path(scratch))
        self.enterContext(patch.multiple(llamacpp, MODELS=pins, ARCHIVES=archives, RUNTIME=digest))
        return base, models

    def test_every_start_verifies_models_and_the_whole_runtime_offline(self):
        base, models = self.installed()
        with patch.object(llamacpp, "open_url", side_effect=AssertionError):
            with self.assertRaises(OSError):
                llamacpp.prepare(download=False)
            files = llamacpp.prepare(download=True)
            self.assertEqual(files, llamacpp.prepare(download=False))
            self.assertFalse(list(base.glob("*.tar.gz")) + list(base.glob(".runtime-*")))
            runtime = files[1].parent
            extra = files[0].parent / "libggml-extra.so"
            extra.touch()  # llama.cpp loads every backend library it finds there
            with self.assertRaises(ValueError):
                llamacpp.prepare(download=False)
            extra.unlink()
            (runtime / files[0].parent.name / "file").write_bytes(b"y")
            with self.assertRaises(ValueError):
                llamacpp.prepare(download=False)
            (runtime / files[0].parent.name / "file").write_bytes(b"x")
            (models / llamacpp.DRAFT).unlink()
            self.assertIsNone(llamacpp.prepare(download=False, dflash=False)[3])
            with self.assertRaises(OSError):
                llamacpp.prepare(download=False, dflash=True)
            (models / llamacpp.WEIGHTS).write_bytes(b"changed")
            with self.assertRaises(ValueError):
                llamacpp.prepare(download=False, dflash=False)

    def test_download_stops_before_filling_the_disk(self):
        with (
            patch.object(llamacpp.shutil, "disk_usage", return_value=Mock(free=19_000_000_000)),
            patch.object(llamacpp, "open_url", side_effect=AssertionError),
            self.assertRaisesRegex(ValueError, "Speicherplatz"),
        ):
            llamacpp.prepare(download=True)

    def test_setup_guide_names_the_pinned_files_and_limits(self):
        guide = Path(serve.__file__).with_name("README.md").read_text("utf-8")
        for text in (
            llamacpp.WEIGHTS,
            "/tree/" + llamacpp.REVISION,
            "/releases/tag/" + llamacpp.BUILD,
            "prepare.py --engine llama --download",
            "serve.py --engine llama --check-device",
            "--dflash",
        ):
            self.assertIn(text, guide)
        size = sum(pin[1] for pin in [*llamacpp.MODELS.values(), *llamacpp.ARCHIVES.values()])
        self.assertIn(f"{size / 1e9:.1f}".replace(".", ",") + " GB", guide)
        for dflash in (False, True):
            need = llamacpp.required(L4[3], dflash) / 1024
            self.assertIn(f"{need:.1f}".replace(".", ",") + " GiB", guide)


if __name__ == "__main__":
    unittest.main()
