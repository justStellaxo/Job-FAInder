"""Verify the worker lifecycle without CUDA, network access or model files."""

import asyncio
import os
import sys
import unittest
from contextlib import contextmanager
from types import SimpleNamespace as Record
from unittest.mock import AsyncMock, Mock, patch

import inference as model
import serve
import service
from test_service import request


def configuration(context=model.STANDARD):
    return Record(
        model_config=Record(
            model=model.MODEL,
            revision=model.REVISION,
            tokenizer_revision=model.REVISION,
            max_model_len=context,
        ),
        speculative_config=Record(
            method="dflash",
            model=model.MODEL + "-assistant",
            num_speculative_tokens=15,
            draft_model_config=Record(revision=model.DRAFT_REVISION),
        ),
        scheduler_config=Record(max_num_seqs=1),
        cache_config=Record(
            cache_dtype="nvfp4",
            sliding_window_cache_dtype="fp8",
            enable_prefix_caching=False,
            kv_cache_size_tokens=context,
        ),
        structured_outputs_config=Record(reasoning_parser=None),
    )


def tokenizer(count=16):
    return Record(
        apply_chat_template=Mock(return_value="<|start|>assistant"),
        encode=Mock(return_value=[200000] + [10] * (count - 1)),
    )


class Engine:
    def __init__(self):
        self.vllm_config = configuration()
        self.errored = False
        self.abort = AsyncMock()
        self.shutdown = Mock()
        self.tokenizer = tokenizer()
        self.started = asyncio.Event()
        self.done = asyncio.Event()
        self.done.set()
        self.tickets = []
        self.status = "stop"

    def get_tokenizer(self):
        return self.tokenizer

    async def generate(self, prompt, params, ticket, *, reasoning_ended):
        self.tickets.append(ticket)
        self.started.set()
        await self.done.wait()
        if (
            not reasoning_ended
            or prompt["prompt_token_ids"][0] != 200000
            or params.temperature != 0
        ):
            raise ValueError
        yield Record(
            finished=True,
            outputs=[Record(finish_reason=self.status, text='{"ok":true}', token_ids=[1, 2, 3])],
        )


@contextmanager
def fake_runtime():
    engine = Engine()
    build = Mock(return_value=engine)
    device = Record(
        is_available=lambda: True,
        get_device_capability=lambda: (12, 0),
        mem_get_info=Mock(return_value=(88 * model.GIB, 96 * model.GIB)),
    )
    versions = {
        "vllm": model.VLLM,
        "transformers": "5.27.0",
        "flashinfer-python": "0.7.7",
        "torch": "2.14.0+cu132",
    }
    packages = {
        "torch": Record(cuda=device),
        "vllm": Record(AsyncEngineArgs=Record, SamplingParams=Record),
        "vllm.config": Record(StructuredOutputsConfig=Record),
        "vllm.sampling_params": Record(
            RequestOutputKind=Record(FINAL_ONLY="final"), StructuredOutputsParams=Record
        ),
        "vllm.v1.engine.async_llm": Record(AsyncLLM=Record(from_engine_args=build)),
    }
    with (
        patch.dict(os.environ, {}, clear=True),
        patch.dict(sys.modules, packages),
        patch.object(model, "version", versions.__getitem__),
    ):
        yield engine, build, device


class TestModel(unittest.IsolatedAsyncioTestCase):
    def test_exact_budget_and_no_truncation(self):
        for context in (model.STANDARD, model.LONG):
            tok = tokenizer(context - 64)
            self.assertEqual(len(model.prompt(tok, request(), context)), context - 64)
            self.assertFalse(tok.encode.call_args.kwargs["add_special_tokens"])
            self.assertTrue(tok.encode.call_args.args[0].endswith(" to=user<|message|>"))
            self.assertEqual(
                tok.apply_chat_template.call_args.kwargs["response_format"],
                request()["response_format"],
            )
            with self.assertRaisesRegex(model.InferenceError, "context_length_exceeded"):
                model.prompt(tokenizer(context - 63), request(), context)
        tok = tokenizer()
        tok.apply_chat_template.return_value = "different template"
        with self.assertRaisesRegex(model.InferenceError, "unexpected_template"):
            model.prompt(tok, request(), model.STANDARD)

    async def test_no_model_fallback_and_no_start_for_an_unsupported_profile(self):
        with fake_runtime() as (_, build, device):
            for change in (
                {"model": "other"},
                {"max_model_len": model.LONG},
                {"speculative_config": None},
                {"kv_cache_dtype": "auto"},
                {"gpu_memory_utilization": 0.95},
            ):
                with self.assertRaisesRegex(model.InferenceError, "unsupported_profile"):
                    async with model.worker(model.standard_profile() | change):
                        self.fail()
            device.mem_get_info.return_value = (19 * model.GIB, 96 * model.GIB)
            with self.assertRaisesRegex(model.InferenceError, "insufficient_vram"):
                async with model.worker(model.standard_profile(), local_long=True):
                    self.fail()
            build.assert_not_called()

    async def test_standard_device_profile_and_no_external_long_context(self):
        with fake_runtime() as (engine, build, _):
            os.environ["GPU_GLIMMER_CONFIG"] = "set"
            with self.assertRaisesRegex(model.InferenceError, "unsupported_profile"):
                async with model.worker(model.standard_profile(), local_long=True):
                    self.fail()
            async with model.worker(model.standard_profile()) as running:
                self.assertIs(running, engine)
                args = build.call_args.args[0]
                self.assertEqual(args.speculative_config["revision"], model.DRAFT_REVISION)
                self.assertEqual(args.gpu_memory_utilization, 0.30)
                self.assertEqual(args.max_model_len, 32768)
                self.assertFalse(
                    args.enable_prefix_caching or args.trust_remote_code or args.enable_log_requests
                )
                self.assertEqual(os.environ["HF_HUB_OFFLINE"], "1")
                self.assertEqual(os.environ["VLLM_NO_USAGE_STATS"], "1")
            engine.shutdown.assert_called_once_with(timeout=10.0)

    async def test_long_context_requires_explicit_choice_and_verified_capacity(self):
        with fake_runtime() as (engine, build, _):
            engine.vllm_config = configuration(model.LONG)
            async with model.worker(model.standard_profile(), local_long=True):
                self.assertEqual(build.call_args.args[0].max_model_len, 524288)
            engine.vllm_config.cache_config.kv_cache_size_tokens -= 1
            with self.assertRaisesRegex(model.InferenceError, "insufficient_vram"):
                async with model.worker(model.standard_profile(), local_long=True):
                    self.fail()
            self.assertEqual(engine.shutdown.call_count, 2)

    async def test_mismatch_and_low_memory_release_initialized_engine(self):
        with fake_runtime() as (engine, _, device):
            engine.vllm_config.cache_config.cache_dtype = "auto"
            with self.assertRaisesRegex(model.InferenceError, "unsupported_profile"):
                async with model.worker(model.standard_profile()):
                    self.fail()
            engine.vllm_config = configuration()
            device.mem_get_info.side_effect = [
                (88 * model.GIB, 96 * model.GIB),
                (model.GIB, 96 * model.GIB),
            ]
            with self.assertRaisesRegex(model.InferenceError, "insufficient_vram"):
                async with model.worker(model.standard_profile()):
                    self.fail()
            self.assertEqual(engine.shutdown.call_count, 2)

    async def test_generation_requires_one_complete_answer_and_a_unique_ticket(self):
        with fake_runtime() as (engine, _, _):
            for _ in range(2):
                self.assertEqual(await model.generate(engine, request()), ('{"ok":true}', 16, 3))
            self.assertNotEqual(*engine.tickets)
            engine.status = "length"
            with self.assertRaises(service.Failure) as failure:
                await serve.handle(engine, request())
            self.assertEqual(failure.exception.status, 502)
            engine.tokenizer = tokenizer(model.STANDARD)
            with self.assertRaises(service.Failure) as failure:
                await serve.handle(engine, request())
            self.assertEqual(failure.exception.status, 413)
            self.assertEqual(len(engine.tickets), 3)

    async def test_cancel_releases_only_this_generation(self):
        with fake_runtime() as (engine, _, _):
            engine.done.clear()
            pending = asyncio.create_task(model.generate(engine, request()))
            await asyncio.wait_for(engine.started.wait(), 2)
            pending.cancel()
            with self.assertRaises(asyncio.CancelledError):
                await pending
            engine.abort.assert_awaited_once_with(engine.tickets[0])
            engine.done.set()
            self.assertEqual(await serve.handle(engine, request()), '{"ok":true}')
            engine.abort.assert_awaited_once()

    async def test_no_http_service_in_a_batch(self):
        with fake_runtime() as (_, build, _):
            os.environ["GPU_GLIMMER_CONFIG"] = "set"
            with self.assertRaisesRegex(model.InferenceError, "local_only"):
                await serve.serve({}, 1, False, Mock())
            build.assert_not_called()

    async def test_short_lived_service_shuts_down_and_does_not_log_inputs(self):
        # Only the ephemeral port and the simulated runtime differ from the
        # manual launcher. This also exercises aiohttp's handler arguments.
        from aiohttp import web

        real_site = web.TCPSite
        with fake_runtime() as (engine, _, _):
            notice = []
            sites = []

            def site(runner, host, port):
                self.assertEqual((host, port), ("127.0.0.1", 8000))
                link = real_site(runner, host, 0)
                sites.append(link)
                return link

            token = "synthetic-demo-access-jobfainder"
            with patch.object(serve.web, "TCPSite", site):
                await asyncio.wait_for(
                    serve.serve({"jobfainder": token}, 0.001, False, notice.append), 3
                )
            self.assertTrue(any("32768" in s for s in notice))
            self.assertFalse(any(token in s for s in notice))
            self.assertEqual(len(sites), 1)
            self.assertFalse(sites[0]._server.is_serving())
            engine.shutdown.assert_called_once()

    async def test_model_files_require_a_matching_checksum(self):
        import hashlib
        import tempfile
        from pathlib import Path

        import prepare

        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            (root / "sample").write_bytes(b"synthetic")
            expected = {"sample": hashlib.sha256(b"synthetic").hexdigest()}
            prepare.verify(root, expected)
            (root / "sample").write_bytes(b"different")
            with self.assertRaises(ValueError):
                prepare.verify(root, expected)
