"""Verify the llama.cpp path with a small stand-in for llama-server. No card, no model."""

import asyncio
import hashlib
import http.client
import io
import json
import os
import re
import resource
import signal
import struct
import subprocess
import sys
import tarfile
import tempfile
import time
import unittest
import urllib.error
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
import asyncio, json, os, resource, signal, sys, time
sys.path[:0] = {path!r}

args = dict(zip(sys.argv[1:], sys.argv[2:]))
mode = {mode!r}
draft = "--model-draft" in args
note = open({log!r}, "a", buffering=1)
print(
    json.dumps(
        {{
            "start": sys.argv[1:],
            "pid": os.getpid(),
            "rlimit_core": list(resource.getrlimit(resource.RLIMIT_CORE)),
            "env": dict(os.environ),
        }}
    ),
    file=note,
)
if mode == "oom":
    print("ggml_cuda: CUDA error: out of memory", flush=True)
    sys.exit(1)
if mode == "fail-start":
    print("llama-server: error while loading shared libraries", flush=True)
    sys.exit(127)
if mode == "hang-start":
    time.sleep(60)
    sys.exit(0)
if mode == "stubborn":
    signal.signal(signal.SIGTERM, signal.SIG_IGN)
from aiohttp import web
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
    tokens = [200000] + [10] * 15
    if mode == "no-bos":
        tokens = [10] * 15
    elif mode == "empty-tokens":
        tokens = []
    elif mode == "double-bos":
        tokens = [200000, 200000] + [10] * 14
    return web.json_response({{"tokens": tokens}})


async def _free_later():
    global busy
    await asyncio.sleep(0.35)
    busy = False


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
        if mode in ("block", "stuck", "stubborn", "slow-release"):
            await asyncio.sleep(60)
        if mode == "crash":
            os._exit(3)
        await send({{"content": "true}}", "stop": False}})
        if mode != "cut":
            await send(final)
        busy = False
    finally:
        if mode == "slow-release":
            asyncio.create_task(_free_later())
        elif mode != "stuck":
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

    async def test_dflash_is_default_and_must_really_be_active(self):
        self.assertIs(llamacpp.DFLASH, True)
        self.fake()
        async with llamacpp.worker():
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
            async with llamacpp.worker():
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

        for kwargs, expected_dflash in (
            ({}, True),
            ({"dflash": True}, True),
            ({"dflash": False}, False),
        ):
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
                        **kwargs,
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
            self.assertEqual(info["speculative_tokens"], 15 if expected_dflash else 0)
            self.assertEqual(models["data"][0]["root"], llamacpp.MODEL)
            self.assertTrue(all("llama.cpp" in text for text in notice), notice)
            self.assertIn(f"DFlash-2 {'an' if expected_dflash else 'aus'}", notice[-1])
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

    async def test_llama_release_limit_allows_slow_prefill_abort_and_keeps_vllm_at_two_seconds(
        self,
    ):
        self.assertEqual(inference.RELEASE_SECONDS, 2)
        self.assertEqual(llamacpp.RELEASE_SECONDS, 3)
        self.assertLessEqual(llamacpp.RELEASE_SECONDS, service.CLEANUP_SECONDS)
        self.fake("slow-release")
        async with llamacpp.worker(dflash=False) as engine:
            with (
                patch.object(inference, "RELEASE_SECONDS", 0.15),
                patch.object(llamacpp, "RELEASE_SECONDS", 1.0),
            ):
                task = asyncio.create_task(llamacpp.generate(engine, request()))
                while not self.seen("completion"):
                    await asyncio.sleep(0.02)
                await asyncio.sleep(0.05)
                task.cancel()
                with self.assertRaises(asyncio.CancelledError):
                    await task
                self.assertTrue(inference.available(engine))
                # drain must wait for llama's release window, even past vLLM's RELEASE_SECONDS + 1.
                slow_cleaned = asyncio.Event()

                async def slow_generate(_engine, _body):
                    try:
                        await asyncio.sleep(60)
                    finally:
                        await asyncio.sleep(1.2)
                        slow_cleaned.set()

                generation = serve.Generation(engine, slow_generate, 1.5)
                handler = asyncio.create_task(service._exclusive(generation(request())))
                await asyncio.sleep(0.05)
                with patch.object(inference, "RELEASE_SECONDS", 0.05):
                    await generation.drain(None)
                with self.assertRaises(asyncio.CancelledError):
                    await asyncio.wait_for(handler, 2)
                self.assertTrue(slow_cleaned.is_set())
                self.assertTrue(inference.available(engine))
            # Shorter than the slow prefill release must still fail and block the engine.
            with patch.object(llamacpp, "RELEASE_SECONDS", 0.15):
                task = asyncio.create_task(llamacpp.generate(engine, request()))
                while len(self.seen("completion")) < 2:
                    await asyncio.sleep(0.02)
                await asyncio.sleep(0.05)
                task.cancel()
                with self.assertRaises((asyncio.CancelledError, InferenceError)):
                    await task
                self.assertFalse(inference.available(engine))
        self.assert_gone()
        # serve_bound must pass llamacpp.RELEASE_SECONDS to Generation for way="llama".
        self.log.write_text("")
        recorded = []
        real_generation = serve.Generation

        def capture(*args, **kwargs):
            recorded.append((args, kwargs))
            return real_generation(*args, **kwargs)

        token, ready = token_hex(24), asyncio.Event()
        with (
            patch.object(serve, "Generation", side_effect=capture),
            serve.loopback(0) as listener,
        ):
            running = asyncio.create_task(
                serve.serve_bound(
                    listener,
                    {"jobfainder": token},
                    5,
                    False,
                    lambda text: ready.set() if "bereit" in text else None,
                    way="llama",
                    dflash=False,
                )
            )
            await asyncio.wait_for(ready.wait(), 10)
            running.cancel()
            with self.assertRaises(asyncio.CancelledError):
                await running
        self.assertEqual(recorded[0][0][2], llamacpp.RELEASE_SECONDS)
        self.assert_gone()

    async def test_engine_process_disables_core_dumps(self):
        self.fake()
        soft, hard = resource.getrlimit(resource.RLIMIT_CORE)
        raised = hard != 0
        if raised:
            resource.setrlimit(resource.RLIMIT_CORE, (hard, hard))
        try:
            async with llamacpp.worker(dflash=False):
                (limits,) = self.seen("rlimit_core")
                self.assertEqual(limits, [0, 0])
        finally:
            if raised:
                resource.setrlimit(resource.RLIMIT_CORE, (soft, hard))
        self.assert_gone()

    async def test_engine_environment_filters_out_llama_and_foreign_variables(self):
        self.fake()
        dirty = {
            "LLAMA_ARG_LOG_FILE": "/tmp/should-never-leak.log",
            "LLAMA_ARG_API_KEY": "synthetic-secret",
            "HTTP_PROXY": "http://127.0.0.1:9",
            "UNRELATED_SECRET": "hidden",
            "CUDA_VISIBLE_DEVICES": "0",
        }
        with patch.dict(os.environ, dirty):
            async with llamacpp.worker(dflash=False):
                (child_env,) = self.seen("env")
                (args,) = self.seen("start")
                socket_dir = str(Path(args[args.index("--host") + 1]).parent)
        for forbidden in (
            "LLAMA_ARG_LOG_FILE",
            "LLAMA_ARG_API_KEY",
            "HTTP_PROXY",
            "UNRELATED_SECRET",
        ):
            self.assertNotIn(forbidden, child_env)
        self.assertEqual(child_env["CUDA_VISIBLE_DEVICES"], "0")
        self.assertEqual(child_env["HF_HUB_OFFLINE"], "1")
        self.assertEqual(child_env["CUDA_DEVICE_ORDER"], "PCI_BUS_ID")
        self.assertEqual(child_env["HOME"], socket_dir)
        self.assertEqual(child_env["TMPDIR"], socket_dir)
        self.assert_gone()

    async def test_prompt_rejects_missing_or_doubled_bos_token(self):
        for mode in ("no-bos", "empty-tokens", "double-bos"):
            with self.subTest(mode=mode):
                self.log.write_text("")
                self.fake(mode)
                async with llamacpp.worker(dflash=False) as engine:
                    with self.assertRaisesRegex(InferenceError, "unexpected_template"):
                        await llamacpp.generate(engine, request())
                    self.assertTrue(inference.available(engine))
                self.assertEqual(self.seen("completion"), [])
                self.assert_gone()

    async def test_startup_failure_reports_its_own_message_unlike_a_runtime_crash(self):
        # Crash before readiness -> startup_failed
        self.fake("fail-start")
        with self.assertRaisesRegex(InferenceError, "startup_failed"):
            async with llamacpp.worker(dflash=False):
                self.fail()
        self.assert_gone()
        # Timeout before readiness -> startup_failed
        self.log.write_text("")
        self.fake("hang-start")
        with (
            patch.object(llamacpp, "START_SECONDS", 0.6),
            self.assertRaisesRegex(InferenceError, "startup_failed"),
        ):
            async with llamacpp.worker(dflash=False):
                self.fail()
        self.assert_gone()
        # User-facing message differs between startup failure and runtime crash.
        self.assertIn("konnte nicht gestartet werden", serve.LLAMA_MESSAGES["startup_failed"])
        self.assertNotIn("ausgefallen", serve.LLAMA_MESSAGES["startup_failed"])
        self.assertIn("ausgefallen", serve.MESSAGES["unavailable"])
        self.assertNotIn("unavailable", serve.LLAMA_MESSAGES)
        # Runtime crash after service became ready still raises unavailable.
        self.log.write_text("")
        self.fake("crash")
        token, ready = token_hex(24), asyncio.Event()

        def notify(text):
            if "bereit" in text:
                ready.set()

        with serve.loopback(0) as listener:
            url = f"http://127.0.0.1:{listener.getsockname()[1]}"
            running = asyncio.create_task(
                serve.serve_bound(
                    listener, {"jobfainder": token}, 5, False, notify, way="llama", dflash=False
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
                self.assertEqual(reply.status, 503)
            with self.assertRaisesRegex(InferenceError, "unavailable"):
                await asyncio.wait_for(running, 5)
        self.assert_gone()

    async def test_sigterm_during_llama_loading_aborts_promptly_and_stops_engine(self):
        self.fake("hang-start")
        token, notice = token_hex(24), []
        with serve.loopback(0) as listener:
            running = asyncio.create_task(
                serve.serve_bound(
                    listener,
                    {"jobfainder": token},
                    5,
                    False,
                    notice.append,
                    way="llama",
                    dflash=False,
                )
            )
            until = time.monotonic() + 5
            while not self.seen("start") and time.monotonic() < until:
                await asyncio.sleep(0.02)
            self.assertTrue(self.seen("start"))
            (args,) = self.seen("start")
            socket_dir = Path(args[args.index("--host") + 1]).parent
            started = time.monotonic()
            os.kill(os.getpid(), signal.SIGTERM)
            await asyncio.wait_for(running, 5)
            elapsed = time.monotonic() - started
        self.assertLess(elapsed, 3.0)
        self.assertFalse(any("bereit" in text for text in notice), notice)
        self.assertFalse(socket_dir.exists())
        self.assert_gone()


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
                self.assertNotIn("--no-dflash", text)
                code, text = self.launch("--check-device", "--engine", "llama")
                self.assertEqual(code, 0)
                self.assertIn("llama.cpp", text)
                self.assertIn("DFlash-2 an", text)
                code, text = self.launch("--check-device", "--engine", "llama", "--dflash")
                self.assertEqual(code, 0)
                self.assertIn("llama.cpp", text)
                self.assertIn("DFlash-2 an", text)
                code, text = self.launch("--check-device", "--engine", "llama", "--no-dflash")
                self.assertEqual(code, 0)
                self.assertIn("llama.cpp", text)
                self.assertIn("DFlash-2 aus", text)
                code, text = self.launch("--check-device", "--long-context")
                self.assertNotIn("--engine llama", text)
            # A 20 GB card (or 24 GB card with ~19 GiB free) fits only without DFlash-2.
            tight = ("NVIDIA RTX 4000 Ada", "580.1", (8, 9), 20480, 19000)
            with patch.object(llamacpp, "query", return_value=tight):
                code, text = self.launch("--check-device")
                self.assertEqual(code, 1)
                self.assertIn("NVIDIA RTX 4000 Ada", text)
                self.assertIn("--engine llama --no-dflash", text)
                self.assertIn("prepare.py --engine llama --no-dflash --download", text)
                code, text = self.launch("--check-device", "--engine", "llama")
                self.assertEqual(code, 1)
                self.assertIn("Grafikspeicher", text)
                self.assertIn("--no-dflash", text)
                code, text = self.launch("--check-device", "--engine", "llama", "--no-dflash")
                self.assertEqual(code, 0)
                self.assertIn("DFlash-2 aus", text)
            small = (*L4[:3], 16384, 16000)
            with patch.object(llamacpp, "query", return_value=small):
                code, text = self.launch("--check-device")
                self.assertEqual(code, 1)
                self.assertNotIn("--engine llama", text)
                code, text = self.launch("--check-device", "--engine", "llama")
                self.assertEqual(code, 1)
                self.assertNotIn("--no-dflash", text)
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
            (["--engine", "llama"], "llama", True),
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

    def test_missing_model_repair_respects_the_selected_download(self):
        for args, option in (([], ""), (["--dflash"], ""), (["--no-dflash"], " --no-dflash")):
            output = []
            with (
                self.subTest(args=args),
                patch.object(sys, "argv", ["serve.py", "--engine", "llama", *args]),
                patch.object(serve, "credentials", return_value={}),
                patch.object(serve, "private_output", return_value=nullcontext(output.append)),
                patch.object(serve, "serve", side_effect=InferenceError("missing_model")),
            ):
                self.assertEqual(serve.main(), 1)
                (text,) = output
                self.assertIn(f"prepare.py --engine llama{option} --download", text)
                self.assertEqual(text.count("--download"), 1)

    def test_prepare_cli_downloads_and_verifies_dflash_by_default_unless_disabled(self):
        for args, expected_download, expected_dflash, marker in (
            (["--engine", "llama"], False, True, "DFlash-2 und"),
            (["--engine", "llama", "--download"], True, True, "DFlash-2 und"),
            (["--engine", "llama", "--dflash"], False, True, "DFlash-2 und"),
            (["--engine", "llama", "--no-dflash"], False, False, "ohne DFlash-2"),
            (["--engine", "llama", "--no-dflash", "--download"], True, False, "ohne DFlash-2"),
        ):
            with (
                self.subTest(args=args),
                patch.object(sys, "argv", ["prepare.py", *args]),
                patch.object(llamacpp, "check_system") as check_sys,
                patch.object(llamacpp, "prepare") as run_prepare,
                patch.object(sys, "stdout", new_callable=io.StringIO) as out,
            ):
                prepare.main()
            self.assertEqual(run_prepare.call_args.kwargs["download"], expected_download)
            self.assertEqual(run_prepare.call_args.kwargs["dflash"], expected_dflash)
            self.assertEqual(check_sys.call_count, int(expected_download))
            self.assertIn(marker, out.getvalue())
        for bad in (["--dflash"], ["--no-dflash"]):
            with (
                self.subTest(args=bad),
                patch.object(sys, "argv", ["prepare.py", *bad]),
                patch.object(sys, "stderr", new_callable=io.StringIO),
                self.assertRaises(SystemExit) as failure,
            ):
                prepare.main()
            self.assertEqual(failure.exception.code, 2)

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
        with (
            patch.object(llamacpp.shutil, "disk_usage", return_value=Mock(free=17_000_000_000)),
            patch.object(llamacpp, "open_url", side_effect=AssertionError),
            self.assertRaisesRegex(ValueError, "Speicherplatz"),
        ):
            llamacpp.prepare(download=True, dflash=False)

    def test_download_without_dflash_skips_draft_and_needs_less_space(self):
        _, models = self.installed()
        (models / llamacpp.DRAFT).unlink()
        with (
            patch.object(llamacpp.shutil, "disk_usage", return_value=Mock(free=18_000_000_000)),
            patch.object(llamacpp, "open_url", side_effect=AssertionError),
        ):
            files = llamacpp.prepare(download=True, dflash=False)
        self.assertIsNone(files[3])
        self.assertFalse((models / llamacpp.DRAFT).exists())

    def fake_elf_verdef(self, path, names):
        """Write a minimal ELF64 little-endian shared library with SHT_GNU_verdef."""
        dynstr = bytearray(b"\x00")
        offsets = []
        for name in names:
            offsets.append(len(dynstr))
            dynstr.extend(name.encode("ascii") + b"\x00")
        verdef = bytearray()
        for idx, name_off in enumerate(offsets):
            nxt = 28 if idx + 1 < len(offsets) else 0
            verdef.extend(struct.pack("<HHHHIII", 1, 0, idx + 1, 1, 0, 20, nxt))
            verdef.extend(struct.pack("<II", name_off, 0))
        dynstr_off = 64
        verdef_off = dynstr_off + len(dynstr)
        shoff = verdef_off + len(verdef)
        header = (
            b"\x7fELF\x02\x01\x01"
            + b"\x00" * 9
            + struct.pack("<HHIQQQIHHHHHH", 3, 62, 1, 0, 0, shoff, 0, 64, 0, 0, 64, 3, 0)
        )
        null_shdr = b"\x00" * 64
        str_shdr = struct.pack("<IIQQQQIIQQ", 0, 3, 0, 0, dynstr_off, len(dynstr), 0, 0, 1, 0)
        ver_shdr = struct.pack(
            "<IIQQQQIIQQ", 0, 0x6FFFFFFD, 0, 0, verdef_off, len(verdef), 1, len(names), 8, 0
        )
        path.write_bytes(header + dynstr + verdef + null_shdr + str_shdr + ver_shdr)
        return path

    def test_system_check_rejects_old_glibc_and_old_libstdcxx_before_download(self):
        old_so = self.fake_elf_verdef(self.root / "old.so", ["GLIBCXX_3.4.30", "GLIBCXX_3.4.31"])
        new_so = self.fake_elf_verdef(self.root / "new.so", ["GLIBCXX_3.4.31", "GLIBCXX_3.4.32"])
        self.assertEqual(llamacpp._verdefs(old_so), {"GLIBCXX_3.4.30", "GLIBCXX_3.4.31"})
        self.assertIn(llamacpp.GLIBCXX, llamacpp._verdefs(new_so))
        # glibc too old or unavailable
        for raw in ("glibc 2.35", "glibc 2.37", "musl 1.2", ""):
            with (
                self.subTest(glibc=raw),
                patch.object(llamacpp.os, "confstr", return_value=raw),
                patch.object(llamacpp, "_libstdcxx", return_value=new_so),
                self.assertRaisesRegex(InferenceError, "unsupported_system"),
            ):
                llamacpp.check_system()
        with (
            patch.object(llamacpp.os, "confstr", side_effect=OSError),
            patch.object(llamacpp, "_libstdcxx", return_value=new_so),
            self.assertRaisesRegex(InferenceError, "unsupported_system"),
        ):
            llamacpp.check_system()
        # glibc new enough, but libstdc++ missing or too old
        for library in (None, old_so):
            with (
                self.subTest(library=library),
                patch.object(llamacpp.os, "confstr", return_value="glibc 2.38"),
                patch.object(llamacpp, "_libstdcxx", return_value=library),
                self.assertRaisesRegex(InferenceError, "unsupported_system"),
            ):
                llamacpp.check_system()
        # Both satisfy the minimum -> passes
        with (
            patch.object(llamacpp.os, "confstr", return_value="glibc 2.38"),
            patch.object(llamacpp, "_libstdcxx", return_value=new_so),
        ):
            llamacpp.check_system()
        # End-to-end --check-device reports clear German message and blocks llama hint
        with (
            patch.object(llamacpp.os, "confstr", return_value="glibc 2.35"),
            patch.object(llamacpp, "query", return_value=L4),
            patch.object(
                inference, "device_profile", side_effect=InferenceError("unsupported_device")
            ),
        ):
            code, text = self.launch("--check-device", "--engine", "llama")
            self.assertEqual(code, 1)
            self.assertIn("glibc 2.38", text)
            self.assertIn("GLIBCXX_3.4.32", text)
            self.assertIn("Ubuntu 24.04", text)
            self.assertNotIn("--engine vllm", text)
            # vLLM check must not recommend llama.cpp on an incompatible OS
            code, text = self.launch("--check-device")
            self.assertEqual(code, 1)
            self.assertNotIn("--engine llama", text)
        # On a large Blackwell card with old glibc, llama check still hints at vLLM
        big_blackwell = ("Blackwell", "580.1", (12, 0), 97887, 97000)
        with (
            patch.object(llamacpp.os, "confstr", return_value="glibc 2.35"),
            patch.object(llamacpp, "query", return_value=big_blackwell),
        ):
            code, text = self.launch("--check-device", "--engine", "llama")
            self.assertEqual(code, 1)
            self.assertIn("glibc 2.38", text)
            self.assertIn("--engine vllm", text)

    def test_short_clean_eof_counts_as_a_download_failure_instead_of_looping(self):
        data = b"0123456789"
        calls = []

        def short(url, offset):
            calls.append(offset)
            self.assertLessEqual(len(calls), llamacpp.RESUMES + 2, "download looped past limit")
            # Clean EOF after 2 bytes on first try, then 0 bytes on every resume
            chunk = data[:2] if offset == 0 else b""
            status = 206 if offset else 200
            return (
                self.reply(chunk, status, 0)
                if status == 200
                else self._raw_reply(chunk, 206, {"Content-Range": f"bytes {offset}-9/10"})
            )

        with (
            patch.object(llamacpp, "open_url", side_effect=short),
            patch.object(llamacpp.time, "sleep"),
            self.assertRaisesRegex(ValueError, "Download abgebrochen"),
        ):
            llamacpp.fetch("short.gguf", self.pin(data), self.root)
        self.assertEqual(len(calls), llamacpp.RESUMES + 1)
        self.assertEqual(calls[0], 0)
        self.assertTrue(all(offset == 2 for offset in calls[1:]))

    def _raw_reply(self, payload, status, headers):
        answer = io.BytesIO(payload)
        answer.status = status
        answer.headers = headers
        return nullcontext(answer)

    def test_download_restarts_from_zero_when_resume_lacks_valid_content_range(self):
        data = b"synthetic weights"
        for label, bad_reply in (
            ("status-200", self._raw_reply(data, 200, {})),
            ("missing-range", self._raw_reply(data[5:], 206, {})),
            ("wrong-offset", self._raw_reply(data, 206, {"Content-Range": "bytes 0-16/17"})),
        ):
            with self.subTest(case=label):
                target = self.root / f"{label}.bin"
                partial = self.root / f"{label}.bin.part"
                partial.write_bytes(data[:5])
                offsets = []

                def fake_open(url, offset, first=bad_reply, seen=offsets):
                    seen.append(offset)
                    if len(seen) == 1:
                        return first
                    return self.reply(data, 200, 0)

                with (
                    patch.object(llamacpp, "open_url", side_effect=fake_open),
                    patch.object(llamacpp.time, "sleep"),
                ):
                    result = llamacpp.fetch(target.name, self.pin(data), self.root)
                self.assertEqual(result.read_bytes(), data)
                self.assertEqual(offsets, [5, 0])

    def test_download_stops_at_the_resume_limit_and_on_client_errors(self):
        data = b"synthetic weights"
        # Exactly RESUMES transient failures followed by success must succeed.
        transient = [OSError("drop")] * llamacpp.RESUMES + [self.reply(data)]
        with (
            patch.object(llamacpp, "open_url", side_effect=transient) as get,
            patch.object(llamacpp.time, "sleep"),
        ):
            self.assertEqual(llamacpp.fetch("ok.bin", self.pin(data), self.root).read_bytes(), data)
            self.assertEqual(get.call_count, llamacpp.RESUMES + 1)
        # RESUMES + 1 transient failures must abort.
        too_many = [http.client.IncompleteRead(b"")] * (llamacpp.RESUMES + 1)
        with (
            patch.object(llamacpp, "open_url", side_effect=too_many) as get,
            patch.object(llamacpp.time, "sleep"),
            self.assertRaisesRegex(ValueError, "Download abgebrochen"),
        ):
            llamacpp.fetch("fail.bin", self.pin(data), self.root)
        self.assertEqual(get.call_count, llamacpp.RESUMES + 1)
        # HTTP 4xx aborts immediately without retrying.
        not_found = urllib.error.HTTPError(
            "https://huggingface.co/x/404", 404, "Not Found", {}, None
        )
        with (
            patch.object(llamacpp, "open_url", side_effect=not_found) as get,
            patch.object(llamacpp.time, "sleep") as pause,
            self.assertRaisesRegex(ValueError, "Download abgebrochen"),
        ):
            llamacpp.fetch("missing.bin", self.pin(data), self.root)
        self.assertEqual(get.call_count, 1)
        pause.assert_not_called()

    def test_unpack_rejects_modified_archive_contents_and_keeps_existing_runtime(self):
        base, _ = self.installed()
        original_archive = (base / (llamacpp.ARCHIVE + ".tar.gz")).read_bytes()
        original_cudart = (base / (llamacpp.CUDART + ".tar.gz")).read_bytes()
        # First unpack a valid runtime into target.
        runtime = base / "runtime"
        llamacpp.unpack(base, runtime)
        valid_digest = llamacpp.fingerprint(runtime)
        # Tamper with the unpacked content inside the archive (different bytes).
        tampered = io.BytesIO()
        with tarfile.open(fileobj=tampered, mode="w:gz") as archive:
            entry = tarfile.TarInfo(f"llama-{llamacpp.BUILD}/file")
            entry.size, entry.mode = 1, 0o755
            archive.addfile(entry, io.BytesIO(b"z"))
        (base / (llamacpp.ARCHIVE + ".tar.gz")).write_bytes(tampered.getvalue())
        with self.assertRaisesRegex(ValueError, "entpackte Laufzeit"):
            llamacpp.unpack(base, runtime)
        # Existing verified runtime remains intact and no scratch directory is left behind.
        self.assertEqual(llamacpp.fingerprint(runtime), valid_digest)
        self.assertEqual(list(base.glob(".runtime-*")), [])
        # Fresh target is never created when fingerprint fails.
        fresh_target = base / "fresh-runtime"
        with self.assertRaisesRegex(ValueError, "entpackte Laufzeit"):
            llamacpp.unpack(base, fresh_target)
        self.assertFalse(fresh_target.exists())
        self.assertEqual(list(base.glob(".runtime-*")), [])
        # Restore original archives and verify unpack succeeds into fresh target.
        (base / (llamacpp.ARCHIVE + ".tar.gz")).write_bytes(original_archive)
        (base / (llamacpp.CUDART + ".tar.gz")).write_bytes(original_cudart)
        llamacpp.unpack(base, fresh_target)
        self.assertEqual(llamacpp.fingerprint(fresh_target), valid_digest)

    def test_setup_guide_names_the_pinned_files_and_limits(self):
        guide = Path(serve.__file__).with_name("README.md").read_text("utf-8")
        for text in (
            llamacpp.WEIGHTS,
            "/tree/" + llamacpp.REVISION,
            "/releases/tag/" + llamacpp.BUILD,
            "prepare.py --engine llama --download",
            "serve.py --engine llama --check-device",
            "--dflash",
            "--no-dflash",
            f"glibc {llamacpp.GLIBC[0]}.{llamacpp.GLIBC[1]}",
            llamacpp.GLIBCXX,
        ):
            self.assertIn(text, guide)
        size = sum(pin[1] for pin in [*llamacpp.MODELS.values(), *llamacpp.ARCHIVES.values()])
        self.assertIn(f"{size / 1e9:.1f}".replace(".", ",") + " GB", guide)
        size_no_draft = size - llamacpp.MODELS[llamacpp.DRAFT][1]
        self.assertIn(f"{size_no_draft / 1e9:.1f}".replace(".", ",") + " GB", guide)
        for dflash in (False, True):
            need = llamacpp.required(L4[3], dflash) / 1024
            self.assertIn(f"{need:.1f}".replace(".", ",") + " GiB", guide)


if __name__ == "__main__":
    unittest.main()
