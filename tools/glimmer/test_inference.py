"""Verify the worker lifecycle without CUDA, network access or model files."""

import asyncio
import os
import sys
import threading
import unittest
from contextlib import contextmanager
from types import SimpleNamespace as Record
from unittest.mock import AsyncMock, Mock, patch

import inference as model
import prepare
import serve
import service
from test_service import request

SNAPSHOTS = (
    "target-model/snapshots/" + model.REVISION,
    "draft-model/snapshots/" + model.DRAFT_REVISION,
)


def configuration(context=model.STANDARD):
    return Record(
        model_config=Record(
            model=SNAPSHOTS[0],
            tokenizer=SNAPSHOTS[0],
            revision=model.REVISION,
            tokenizer_revision=model.REVISION,
            max_model_len=context,
            quantization="modelopt_mixed",
            is_nvfp4_quantized=lambda: True,
        ),
        speculative_config=Record(
            method="dflash",
            model=SNAPSHOTS[1],
            num_speculative_tokens=15,
            speculator_config=Record(
                speculator_class="vllm.v1.worker.gpu.spec_decode.dflash2.speculator.DFlash2Speculator"
            ),
            draft_model_config=Record(
                model=SNAPSHOTS[1],
                revision=model.DRAFT_REVISION,
                quantization="modelopt_fp4",
                is_nvfp4_quantized=lambda: True,
            ),
        ),
        scheduler_config=Record(max_num_seqs=1),
        cache_config=Record(
            cache_dtype="nvfp4",
            sliding_window_cache_dtype="fp8",
            enable_prefix_caching=False,
            kv_cache_size_tokens=context,
            gpu_memory_utilization=None,
        ),
        structured_outputs_config=Record(reasoning_parser=None, backend="xgrammar"),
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
        self.pause_generation = AsyncMock()
        self.resume_generation = AsyncMock()
        self.process = Record(pid=4444, exitcode=None)
        self.engine_core = Record(resources=Record(engine_manager=Record(processes=[self.process])))
        self.shutdown = Mock(side_effect=lambda **_: setattr(self.process, "exitcode", 0))
        self.tokenizer = tokenizer()
        self.started = asyncio.Event()
        self.done = asyncio.Event()
        self.done.set()
        self.tickets = []
        self.status = "stop"
        self.change = lambda reply: None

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
        reply = Record(
            request_id=ticket,
            prompt_token_ids=prompt["prompt_token_ids"].copy(),
            finished=True,
            outputs=[
                Record(index=0, finish_reason=self.status, text='{"ok":true}', token_ids=[1, 2, 3])
            ],
        )
        self.change(reply)
        yield reply


@contextmanager
def fake_runtime():
    engine = Engine()

    def create(args):
        engine.process.exitcode = None
        cache = engine.vllm_config.cache_config
        if cache.gpu_memory_utilization is None:
            cache.gpu_memory_utilization = args.gpu_memory_utilization
        return engine

    build = Mock(side_effect=create)
    device = Record(
        is_available=lambda: True,
        get_device_capability=lambda: (12, 0),
        mem_get_info=Mock(return_value=(88 * model.GIB, 96 * model.GIB)),
    )
    versions = {
        "vllm": model.VLLM,
        "transformers": "5.27.0",
        "xgrammar": "0.2.9",
        "flashinfer-python": "0.7.7",
        "flashinfer-cubin": "0.7.7",
        "flashinfer-jit-cache": "0.7.7+cu130",
        "torch": "2.14.0+cu132",
    }
    packages = {
        "torch": Record(cuda=device, version=Record(cuda="13.2")),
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
        patch.object(prepare, "prepare", return_value=SNAPSHOTS),
        patch.object(model, "find_spec", return_value=object()),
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

    def test_cancelled_device_check_cannot_authorize_following_downloads(self):
        from contextlib import nullcontext

        output = []
        with (
            fake_runtime() as (_, build, device),
            patch.object(sys, "argv", ["serve.py", "--check-device"]),
            patch.object(serve, "private_output", return_value=nullcontext(output.append)),
            patch.object(serve, "credentials", side_effect=AssertionError),
        ):
            device.mem_get_info.side_effect = KeyboardInterrupt
            self.assertEqual(serve.main(), 130)
            self.assertEqual(output, ["Vorprüfung abgebrochen. Kein Modell geladen."])
            build.assert_not_called()
            prepare.prepare.assert_not_called()

    def test_device_check_only_admits_families_supported_by_the_pinned_nvfp4_backend(self):
        with fake_runtime() as (_, build, device):
            for capability in ((7, 5), (9, 0), (11, 0), (12, 2), (13, 0)):
                with (
                    self.subTest(capability=capability),
                    patch.object(device, "get_device_capability", return_value=capability),
                    self.assertRaisesRegex(model.InferenceError, "unsupported_device"),
                ):
                    model.device_profile(model.standard_profile(), model.STANDARD)
            device.mem_get_info.assert_not_called()
            for capability in ((10, 0), (10, 3), (12, 0), (12, 1)):
                with (
                    self.subTest(capability=capability),
                    patch.object(device, "get_device_capability", return_value=capability),
                ):
                    model.device_profile(model.standard_profile(), model.STANDARD)
            self.assertEqual(device.mem_get_info.call_count, 4)
            build.assert_not_called()
            prepare.prepare.assert_not_called()

    def test_device_check_requires_no_credentials_model_kernels_or_listener(self):
        from contextlib import nullcontext

        with (
            fake_runtime() as (_, build, device),
            patch.object(serve, "credentials", side_effect=AssertionError) as credentials,
            patch.object(serve, "loopback", side_effect=AssertionError) as bind,
            patch.object(serve, "serve", side_effect=AssertionError) as start,
            patch.object(
                model, "version", side_effect=lambda name: {"torch": "2.14.0+cu132"}[name]
            ),
        ):
            for size, long, expected in [
                (24, False, 1),
                (26, False, 0),
                (26, True, 1),
                (32, True, 0),
            ]:
                with self.subTest(gib=size, long_context=long):
                    device.mem_get_info.return_value = (size * model.GIB, size * model.GIB)
                    command = ["serve.py", "--check-device"] + (["--long-context"] if long else [])
                    output = []
                    with (
                        patch.object(sys, "argv", command),
                        patch.object(
                            serve, "private_output", return_value=nullcontext(output.append)
                        ),
                    ):
                        self.assertEqual(serve.main(), expected)
                    self.assertEqual(len(output), 1)
                    self.assertIn(
                        "Grafikspeicher" if expected else "Kein Modell geladen", output[0]
                    )
            self.assertEqual(device.mem_get_info.call_count, 4)
            self.assertEqual(os.environ["HF_HUB_OFFLINE"], "1")
            prepare.prepare.assert_not_called()
            bind.assert_not_called()
            credentials.assert_not_called()
            build.assert_not_called()
            start.assert_not_called()

    def test_device_check_cannot_run_as_a_remote_probe_or_on_an_earlier_device(self):
        from contextlib import nullcontext

        output = []
        with (
            fake_runtime() as (_, build, device),
            patch.object(sys, "argv", ["serve.py", "--check-device"]),
            patch.object(serve, "private_output", return_value=nullcontext(output.append)),
            patch.object(serve, "credentials", side_effect=AssertionError),
        ):
            os.environ["GPU_GLIMMER_CONFIG"] = "set"
            self.assertEqual(serve.main(), 1)
            self.assertIn("lokalen Zielrechner", output[-1])
            del os.environ["GPU_GLIMMER_CONFIG"]
            device.get_device_capability = lambda: (9, 0)
            self.assertEqual(serve.main(), 1)
            self.assertIn("NVIDIA", output[-1])
            device.mem_get_info.assert_not_called()
            build.assert_not_called()
            prepare.prepare.assert_not_called()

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
                self.assertEqual(args.model, SNAPSHOTS[0])
                self.assertEqual(args.tokenizer, SNAPSHOTS[0])
                self.assertEqual(args.speculative_config["model"], SNAPSHOTS[1])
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

    async def test_free_memory_must_cover_the_reserve_before_and_after_loading(self):
        with fake_runtime() as (engine, build, device):
            os.environ["GPU_GLIMMER_CONFIG"] = "set"
            device.mem_get_info.return_value = (36 * model.GIB, 96 * model.GIB)
            with self.assertRaisesRegex(model.InferenceError, "insufficient_vram"):
                async with model.worker(model.standard_profile()):
                    self.fail("no space for the common reserve")
            build.assert_not_called()
            device.mem_get_info.side_effect = [
                (84 * model.GIB, 96 * model.GIB),
                (5 * model.GIB, 96 * model.GIB),
            ]
            with self.assertRaisesRegex(model.InferenceError, "insufficient_vram"):
                async with model.worker(model.standard_profile()):
                    self.fail("reserve consumed by model or another process")
            engine.shutdown.assert_called_once()

    async def test_local_memory_budget_accounts_for_existing_desktop_usage(self):
        with fake_runtime() as (_, build, device):
            device.mem_get_info.return_value = (30 * model.GIB, 32 * model.GIB)
            async with model.worker(model.standard_profile()):
                fraction = build.call_args.args[0].gpu_memory_utilization
                self.assertLessEqual(fraction * 32, 30 - 3.2)
                self.assertGreater(fraction * 32, 25)

    def test_memory_admission_counts_all_five_draft_windows(self):
        total = 32 * model.GIB
        for context in (model.STANDARD, model.LONG):
            target = 13 * 288 * context + 39 * 512 * 2048
            draft = 5 * 2 * 8 * 128 * 2048
            minimum = model.WEIGHT_BYTES + target + draft + 4 * model.GIB
            with self.assertRaisesRegex(model.InferenceError, "insufficient_vram"):
                model.memory_guard(total, total, (minimum - 1) / total, context)
            self.assertEqual(model.memory_guard(total, total, minimum / total, context), minimum)

    async def test_long_context_is_for_one_explicitly_selected_project(self):
        with fake_runtime() as (engine, build, _):
            engine.vllm_config = configuration(model.LONG)
            tokens = {
                "jobfainder": "synthetic-demo-access-jobfainder",
                "kitbash": "synthetic-demo-access-kitbash",
            }
            with (
                patch.object(serve, "loopback", return_value=serve.loopback(0)),
                self.assertRaisesRegex(model.InferenceError, "unsupported_profile"),
            ):
                await serve.serve(tokens, 0.001, True, Mock())
            build.assert_not_called()
            with self.assertRaises(ValueError):
                service.application(tokens, None, context=model.LONG)
            service.application({"kitbash": tokens["kitbash"]}, None, context=model.LONG)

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
            for status, expected in (
                ("length", "output_length_exceeded"),
                ("content_filter", "content_filtered"),
                ("unknown", "invalid_response"),
            ):
                engine.status = status
                with self.assertRaises(service.Failure) as failure:
                    await serve.handle(engine, request())
                self.assertEqual(failure.exception.status, 502)
                self.assertEqual(failure.exception.code, expected)
            engine.tokenizer = tokenizer(model.STANDARD)
            with self.assertRaises(service.Failure) as failure:
                await serve.handle(engine, request())
            self.assertEqual(failure.exception.status, 413)
            self.assertEqual(len(engine.tickets), 5)

    async def test_no_result_from_a_different_ticket_prompt_or_position_is_accepted(self):
        foreign = (
            lambda reply: setattr(reply, "request_id", "foreign"),
            lambda reply: reply.prompt_token_ids.__setitem__(1, 42),
            lambda reply: setattr(reply, "prompt_token_ids", None),
        )
        for change in foreign + (
            lambda reply: setattr(reply.outputs[0], "index", 1),
            lambda reply: setattr(reply.outputs[0], "index", False),
            lambda reply: setattr(reply.outputs[0], "token_ids", []),
            lambda reply: setattr(reply.outputs[0], "token_ids", [3] * 65),
        ):
            with self.subTest(change=change), fake_runtime() as (engine, _, _):
                engine.change = change
                with self.assertRaises(service.Failure) as failure:
                    await serve.handle(engine, request())
                if change in foreign:
                    self.assertFalse(model.available(engine))
                    self.assertEqual(failure.exception.status, 503)
                    self.assertEqual(failure.exception.code, "model_unavailable")
                else:
                    self.assertTrue(model.available(engine))
                    self.assertEqual(failure.exception.status, 502)
                    self.assertEqual(failure.exception.code, "invalid_response")

    async def test_probe_finishing_on_a_failed_engine_does_not_announce_readiness(self):
        with fake_runtime() as (engine, _, _):
            engine.change = lambda reply: setattr(engine, "errored", True)
            with self.assertRaises(service.Failure) as failure:
                await serve.handle(engine, request())
            self.assertEqual(failure.exception.status, 503)
            self.assertEqual(failure.exception.code, "model_unavailable")

    async def test_a_foreign_return_stops_further_inference_and_only_aborts_our_ticket(self):
        with fake_runtime() as (engine, _, _):
            engine.change = lambda reply: setattr(reply, "request_id", "foreign")
            with self.assertRaisesRegex(model.InferenceError, "invalid_response"):
                await model.generate(engine, request())
            self.assertFalse(model.available(engine))
            with self.assertRaisesRegex(model.InferenceError, "model_unavailable"):
                await model.generate(engine, request())
            self.assertEqual(len(engine.tickets), 1)
            engine.abort.assert_awaited_once_with(engine.tickets[0])
            self.assertNotEqual(engine.tickets[0], "foreign")

    async def test_unhealthy_engine_cannot_announce_readiness(self):
        with fake_runtime() as (engine, _, _), serve.loopback(0) as listener:
            engine.errored = True
            notice = []
            with self.assertRaisesRegex(model.InferenceError, "unavailable"):
                await serve.serve_bound(
                    listener,
                    {"jobfainder": "synthetic-demo-access-jobfainder"},
                    4,
                    False,
                    notice.append,
                )
            engine.shutdown.assert_called_once()
            self.assertFalse(any("bereit" in line for line in notice))

    async def test_stop_during_loading_never_announces_a_new_session(self):
        loop = asyncio.get_running_loop()
        with fake_runtime() as (engine, _, _), serve.loopback(0) as listener:
            notice = []
            with (
                patch.object(
                    loop,
                    "add_signal_handler",
                    side_effect=lambda _, callback: loop.call_soon(callback),
                ),
                patch.object(loop, "remove_signal_handler"),
            ):
                await asyncio.wait_for(
                    serve.serve_bound(
                        listener,
                        {"jobfainder": "synthetic-demo-access-jobfainder"},
                        4,
                        False,
                        notice.append,
                    ),
                    2,
                )
            engine.shutdown.assert_called_once()
            self.assertFalse(any("bereit" in line for line in notice))

    async def test_worker_requires_the_only_engine_process_to_finish_cleanly(self):
        for status in (-9, 1, None, False):
            with self.subTest(status=status), fake_runtime() as (engine, _, _):
                engine.shutdown.side_effect = lambda *, timeout, code=status: setattr(
                    engine.process, "exitcode", code
                )
                with self.assertRaisesRegex(model.InferenceError, "shutdown_failed"):
                    async with model.worker(model.standard_profile()):
                        pass
                engine.shutdown.assert_called_once_with(timeout=10.0)

    async def test_worker_refuses_to_guess_which_process_to_watch(self):
        for count in (0, 2):
            with self.subTest(count=count), fake_runtime() as (engine, _, _):
                engine.engine_core.resources.engine_manager.processes = [engine.process] * count
                with self.assertRaisesRegex(model.InferenceError, "unsupported_runtime"):
                    async with model.worker(model.standard_profile()):
                        self.fail("service reported readiness with an ambiguous worker")
                engine.shutdown.assert_called_once()

    async def test_offline_start_rejects_missing_kernels_before_engine_creation(self):
        from importlib.metadata import PackageNotFoundError

        with fake_runtime() as (_, build, _):
            read = model.version
            for missing in ("flashinfer-cubin", "flashinfer-jit-cache"):

                def version(name, missing=missing):
                    if name == missing:
                        raise PackageNotFoundError(name)
                    return read(name)

                with (
                    patch.object(model, "version", version),
                    self.assertRaisesRegex(model.InferenceError, "unsupported_runtime"),
                ):
                    async with model.worker(model.standard_profile()):
                        self.fail()
            with (
                patch.object(sys.modules["torch"].version, "cuda", "12.8"),
                self.assertRaisesRegex(model.InferenceError, "unsupported_runtime"),
            ):
                async with model.worker(model.standard_profile()):
                    self.fail()
            build.assert_not_called()

    async def test_offline_start_rejects_a_different_tokenizer_or_draft(self):
        with fake_runtime() as (engine, _, _):
            cfg = engine.vllm_config
            for component, attr in (
                (cfg.model_config, "tokenizer"),
                (cfg.model_config, "model"),
                (cfg.speculative_config, "model"),
                (cfg.speculative_config.draft_model_config, "model"),
            ):
                with (
                    patch.object(component, attr, "other"),
                    self.assertRaisesRegex(model.InferenceError, "unsupported_profile"),
                ):
                    async with model.worker(model.standard_profile()):
                        self.fail()
            self.assertEqual(engine.shutdown.call_count, 4)

    async def test_rejects_regular_dflash_and_changed_effective_quantization(self):
        with fake_runtime() as (engine, _, _):
            target = engine.vllm_config.model_config
            spec = engine.vllm_config.speculative_config
            draft = spec.draft_model_config
            for component, attr, value in (
                (
                    spec.speculator_config,
                    "speculator_class",
                    "vllm.v1.worker.gpu.spec_decode.dflash.speculator.DFlashSpeculator",
                ),
                (spec.speculator_config, "speculator_class", None),
                (spec, "speculator_config", None),
                (target, "quantization", "modelopt_fp4"),
                (draft, "quantization", "modelopt_mixed"),
                (target, "is_nvfp4_quantized", lambda: False),
                (draft, "is_nvfp4_quantized", lambda: False),
            ):
                with (
                    self.subTest(attr=attr, value=value),
                    patch.object(component, attr, value),
                    self.assertRaisesRegex(model.InferenceError, "unsupported_profile"),
                ):
                    async with model.worker(model.standard_profile()):
                        self.fail("wrong effective runtime accepted")
            self.assertEqual(engine.shutdown.call_count, 7)

    async def test_enforce_pinned_grammar_and_effective_cache_budget(self):
        for component, field, wrong in (
            ("cache_config", "gpu_memory_utilization", 0.9),
            ("structured_outputs_config", "backend", "auto"),
        ):
            with self.subTest(field=field), fake_runtime() as (engine, _, _):
                setattr(getattr(engine.vllm_config, component), field, wrong)
                with self.assertRaisesRegex(model.InferenceError, "unsupported_profile"):
                    async with model.worker(model.standard_profile()):
                        self.fail("unexpected effective device profile")
                engine.shutdown.assert_called_once()
        with fake_runtime() as (_, build, _):
            current = model.version
            with (
                patch.object(
                    model,
                    "version",
                    side_effect=lambda name: "0.2.8" if name == "xgrammar" else current(name),
                ),
                self.assertRaisesRegex(model.InferenceError, "unsupported_runtime"),
            ):
                async with model.worker(model.standard_profile()):
                    self.fail("different grammar runtime")
            build.assert_not_called()

    async def test_cancel_releases_only_this_generation(self):
        with fake_runtime() as (engine, _, _):
            engine.done.clear()
            pending = asyncio.create_task(model.generate(engine, request()))
            await asyncio.wait_for(engine.started.wait(), 2)
            pending.cancel()
            with self.assertRaises(asyncio.CancelledError):
                await pending
            engine.abort.assert_awaited_once_with(engine.tickets[0])
            engine.pause_generation.assert_awaited_once_with(mode="wait", clear_cache=True)
            engine.resume_generation.assert_awaited_once_with()
            self.assertTrue(model.available(engine))
            engine.done.set()
            self.assertEqual(await serve.handle(engine, request()), '{"ok":true}')
            engine.abort.assert_awaited_once()

    async def test_next_generation_waits_for_confirmed_cleanup(self):
        with fake_runtime() as (engine, _, _):
            engine.done.clear()
            draining = asyncio.Event()

            async def pause(*, mode, clear_cache):
                engine.abort.assert_awaited_once_with(engine.tickets[0])
                draining.set()
                await engine.done.wait()

            engine.pause_generation.side_effect = pause
            task = asyncio.create_task(model.generate(engine, request()))
            await asyncio.wait_for(engine.started.wait(), 2)
            task.cancel()
            await asyncio.wait_for(draining.wait(), 1)
            engine.resume_generation.assert_not_awaited()
            self.assertFalse(task.done())
            with self.assertRaisesRegex(model.InferenceError, "model_unavailable"):
                await model.generate(engine, request())
            engine.done.set()
            with self.assertRaises(asyncio.CancelledError):
                await task
            engine.resume_generation.assert_awaited_once()
            self.assertEqual(len(engine.tickets), 1)

    async def test_unconfirmed_cleanup_blocks_future_requests_even_if_engine_looks_alive(self):
        for step in ("abort", "pause_generation", "resume_generation", "timeout"):
            with self.subTest(step=step), fake_runtime() as (engine, _, _):
                engine.done.clear()
                if step == "timeout":

                    async def blocked(**kwargs):
                        await engine.done.wait()

                    engine.pause_generation.side_effect = blocked
                else:
                    getattr(engine, step).side_effect = RuntimeError("private")
                task = asyncio.create_task(model.generate(engine, request()))
                await asyncio.wait_for(engine.started.wait(), 2)
                with patch.object(model, "RELEASE_SECONDS", 0.05):
                    task.cancel()
                    with self.assertRaises(asyncio.CancelledError):
                        await asyncio.wait_for(task, 1)
                self.assertFalse(model.available(engine))
                engine.done.set()
                with self.assertRaisesRegex(model.InferenceError, "model_unavailable"):
                    await model.generate(engine, request())
                self.assertEqual(len(engine.tickets), 1)

    async def test_second_cancellation_cannot_reopen_an_unconfirmed_engine(self):
        with fake_runtime() as (engine, _, _):
            engine.done.clear()
            draining = asyncio.Event()

            async def pause(**kwargs):
                draining.set()
                await engine.done.wait()

            engine.pause_generation.side_effect = pause
            task = asyncio.create_task(model.generate(engine, request()))
            await asyncio.wait_for(engine.started.wait(), 1)
            task.cancel()
            await asyncio.wait_for(draining.wait(), 1)
            task.cancel()
            with self.assertRaises(asyncio.CancelledError):
                await asyncio.wait_for(task, 1)
            self.assertFalse(model.available(engine))
            engine.resume_generation.assert_not_awaited()

    async def test_cancel_during_tokenization_does_not_release_a_running_tokenizer(self):
        with fake_runtime() as (engine, _, _):
            loop = asyncio.get_running_loop()
            release = threading.Event()

            def encode(*args, **kwargs):
                loop.call_soon_threadsafe(engine.started.set)
                release.wait(timeout=2)
                return [200000]

            engine.tokenizer.encode.side_effect = encode
            task = asyncio.create_task(model.generate(engine, request()))
            try:
                await asyncio.wait_for(engine.started.wait(), 1)
                task.cancel()
                await asyncio.sleep(0.01)
                self.assertFalse(task.done())
            finally:
                release.set()
            with self.assertRaises(asyncio.CancelledError):
                await task
            self.assertTrue(model.available(engine))
            self.assertEqual(engine.tickets, [])
            engine.abort.assert_not_awaited()

    async def test_failed_engine_rejects_before_tokenization(self):
        with fake_runtime() as (engine, _, _):
            engine.errored = True
            with self.assertRaisesRegex(model.InferenceError, "model_unavailable"):
                await model.generate(engine, request())
            self.assertFalse(model.available(engine))
            engine.tokenizer.encode.assert_not_called()

    async def test_no_http_service_in_a_batch(self):
        with fake_runtime() as (_, build, _):
            os.environ["GPU_GLIMMER_CONFIG"] = "set"
            with self.assertRaisesRegex(model.InferenceError, "local_only"):
                await serve.serve({}, 1, False, Mock())
            build.assert_not_called()

    async def test_short_lived_service_shuts_down_and_does_not_log_inputs(self):
        # Only the ephemeral port and the simulated runtime differ from the
        # manual launcher. This also exercises aiohttp's handler arguments.
        bind = serve.loopback
        with fake_runtime() as (engine, _, _), bind(0) as listener:
            from contextlib import nullcontext

            self.assertEqual(listener.getsockname()[0], "127.0.0.1")
            notice = []
            token = "synthetic-demo-access-jobfainder"
            with patch.object(serve, "loopback", return_value=nullcontext(listener)):
                await asyncio.wait_for(
                    serve.serve({"jobfainder": token}, 0.001, False, notice.append), 3
                )
            self.assertTrue(any("32768" in s for s in notice))
            self.assertFalse(any(token in s for s in notice))
            self.assertEqual(listener.fileno(), -1)
            engine.shutdown.assert_called_once()

    async def test_port_conflict_prevents_loading_and_runtime_failure_stops_service(self):
        bind = serve.loopback
        with fake_runtime() as (engine, build, _), bind(0) as occupied:
            occupied.listen()
            with (
                patch.object(serve, "loopback", return_value=bind(occupied.getsockname()[1])),
                self.assertRaisesRegex(model.InferenceError, "address_unavailable"),
            ):
                await serve.serve({}, 1, False, Mock())
            build.assert_not_called()
            engine.errored = True
            with (
                patch.object(serve, "loopback", return_value=bind(0)),
                self.assertRaisesRegex(model.InferenceError, "unavailable"),
            ):
                await asyncio.wait_for(
                    serve.serve(
                        {"jobfainder": "synthetic-demo-access-jobfainder"}, 1, False, Mock()
                    ),
                    3,
                )
            engine.shutdown.assert_called_once()

    def test_terminal_must_be_able_to_hide_the_project_secret(self):
        import getpass
        import warnings

        def no_terminal(_):
            warnings.warn("No tty", getpass.GetPassWarning, stacklevel=1)
            self.fail("Password input would be visible")

        with (
            patch.object(sys.stdin, "isatty", return_value=True),
            patch.object(getpass, "getpass", no_terminal),
            self.assertRaisesRegex(SystemExit, "Keine verdeckte Eingabe"),
        ):
            serve.credentials(["jobfainder"])

    def test_rejected_or_interrupted_credentials_explain_the_rules_without_a_traceback(self):
        import getpass

        good = "synthetic-demo-access-one"
        for replies in (["kurz"], ["sk-" + "x" * 30], ["ä" * 30], ["a b" * 10], [good, good]):
            with (
                self.subTest(replies=replies),
                patch.object(sys.stdin, "isatty", return_value=True),
                patch.object(getpass, "getpass", side_effect=replies),
                self.assertRaises(SystemExit) as failure,
            ):
                serve.credentials(["jobfainder", "kitbash"])
            message = str(failure.exception)
            for rule in ("eigenen", "24 bis 512", "ASCII", "Leerzeichen", "sk-"):
                self.assertIn(rule, message)
            for reply in replies:
                self.assertNotIn(reply, message)
        with (
            patch.object(sys, "argv", ["serve.py"]),
            patch.object(sys.stdin, "isatty", return_value=True),
            patch.object(getpass, "getpass", side_effect=KeyboardInterrupt),
            patch.object(serve, "private_output", side_effect=AssertionError),
            self.assertRaises(SystemExit) as failure,
        ):
            serve.main()
        self.assertIn("Kein Modell geladen", str(failure.exception))

    def test_setup_guide_installs_the_runtime_and_models_the_service_requires(self):
        from pathlib import Path

        guide = Path(serve.__file__).with_name("README.md").read_text("utf-8")
        release, build = model.VLLM.split("+g")
        self.assertIn(f"/vllm-{release}%2Bg{build}-cp311-abi3-manylinux_2_28_x86_64.whl#", guide)
        with fake_runtime():
            for package in ("transformers", "flashinfer-python"):
                self.assertIn(model.version(package), guide)
            self.assertIn("Torch " + model.version("torch").split("+")[0], guide)
        for pin in ("XGrammar 0.2.9", "CUDA 13.2", "--torch-backend=cu132"):
            self.assertIn(pin, guide)
        for revision in (model.REVISION, model.DRAFT_REVISION):
            self.assertIn("/tree/" + revision, guide)
        self.assertIn(f"{model.WEIGHT_BYTES / 1e9:.1f}".replace(".", ",") + " GB", guide)
        for context, text in ((model.STANDARD, "24,58"), (model.LONG, "26,48")):
            size = float(text.replace(",", ".")) * model.GIB
            for total, enough in ((size * 0.999, False), (size * 1.001, True)):
                total = int(total)
                fraction = (total - model.memory_reserve(total)) / total
                if enough:
                    model.memory_guard(total, total, fraction, context)
                else:
                    with self.assertRaisesRegex(model.InferenceError, "insufficient_vram"):
                        model.memory_guard(total, total, fraction, context)

    async def test_model_files_require_a_matching_checksum(self):
        import hashlib
        import tempfile
        from pathlib import Path

        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            (root / "sample").write_bytes(b"synthetic")
            expected = {"sample": hashlib.sha256(b"synthetic").hexdigest()}
            prepare.verify(root, expected)
            (root / "sample").write_bytes(b"different")
            with self.assertRaises(ValueError):
                prepare.verify(root, expected)

    def test_pinned_licence_and_usage_policy_are_verified_for_both_snapshots(self):
        for expected in [prepare.TARGET, prepare.ASSISTANT]:
            with self.subTest(entries=len(expected)):
                self.assertEqual(
                    expected.get("LICENSE"),
                    "cfc7749b96f63bd31c3c42b5c471bf756814053e847c10f3eb003417bc523d30",
                )
                self.assertEqual(
                    expected.get("USAGE_POLICY.md"),
                    "d04f6dc1bba1bdef906c089b0e1b773dbdcc2189165f8ee776ba8f54081056af",
                )

    def test_explicit_download_is_separate_from_local_snapshot_checks(self):
        import tempfile
        from pathlib import Path

        with tempfile.TemporaryDirectory() as folder:
            target = Path(folder) / "model"
            draft = Path(folder) / "draft"
            target.mkdir()
            draft.mkdir()
            for download in (True, False):
                fetch = Mock(side_effect=[target, draft])
                fake_hub = Record(snapshot_download=fetch)
                with (
                    patch.dict(sys.modules, {"huggingface_hub": fake_hub}),
                    patch.dict(os.environ, {}, clear=True),
                    patch.object(prepare, "verify") as verify,
                ):
                    self.assertEqual(prepare.prepare(download=download), (str(target), str(draft)))
                    self.assertEqual(os.environ["HF_HUB_DISABLE_IMPLICIT_TOKEN"], "1")
                for i, (revision, path, expected) in enumerate(
                    (
                        (model.REVISION, target, prepare.TARGET),
                        (model.DRAFT_REVISION, draft, prepare.ASSISTANT),
                    )
                ):
                    args = fetch.call_args_list[i].kwargs
                    self.assertIs(args["token"], False)
                    self.assertEqual(args["revision"], revision)
                    self.assertIs(args["local_files_only"], not download)
                    self.assertEqual(
                        set(args["allow_patterns"]), {*expected, "LICENSE", "USAGE_POLICY.md"}
                    )
                    self.assertEqual(verify.call_args_list[i].args, (path, expected))

    async def test_service_waits_for_inflight_cancellation_before_model_shutdown(self):
        from secrets import token_hex
        from uuid import uuid4

        from aiohttp import ClientSession, ClientTimeout
        from test_service import CHAT

        token = token_hex(24)
        ready, clearing, release = asyncio.Event(), asyncio.Event(), asyncio.Event()
        sequence = []

        async def hold_cleanup(**_):
            sequence.append("pause")
            clearing.set()
            await release.wait()

        def notify(message):
            if "bereit" in message:
                ready.set()

        with fake_runtime() as (engine, _, _), serve.loopback(0) as listener:
            engine.done.clear()
            engine.pause_generation.side_effect = hold_cleanup
            engine.resume_generation.side_effect = lambda: sequence.append("resume")

            def shutdown(**_):
                engine.process.exitcode = 0
                sequence.append("shutdown")

            engine.shutdown.side_effect = shutdown
            url = f"http://127.0.0.1:{listener.getsockname()[1]}{CHAT}"
            headers = {
                "X-Request-ID": str(uuid4()),
                "X-Project": "kitbash",
                "Authorization": "Bearer " + token,
            }
            server = asyncio.create_task(
                serve.serve_bound(listener, {"kitbash": token}, 5, False, notify)
            )
            async with ClientSession(timeout=ClientTimeout(total=12)) as client:
                await asyncio.wait_for(ready.wait(), 2)
                active = asyncio.create_task(
                    client.post(url, headers=headers, json=request("Text", "detail"))
                )
                try:
                    await asyncio.wait_for(engine.started.wait(), 2)
                    server.cancel()
                    await asyncio.wait_for(clearing.wait(), 8)
                    engine.shutdown.assert_not_called()
                    release.set()
                    with self.assertRaises(asyncio.CancelledError):
                        await asyncio.wait_for(server, 4)
                finally:
                    release.set()
                    engine.done.set()
                    if not server.cancelling() and not server.done():
                        server.cancel()
                    await asyncio.gather(active, server, return_exceptions=True)
            engine.abort.assert_awaited_once_with(engine.tickets[-1])
            self.assertEqual(sequence, ["pause", "resume", "shutdown"])
            self.assertEqual(listener.fileno(), -1)

    async def test_shared_runtime_releases_one_cancelled_request_before_serving_a_partner(self):
        from secrets import token_hex
        from uuid import uuid4

        from aiohttp import ClientSession, ClientTimeout
        from test_service import CHAT, jobfinder_probe

        tokens = {project: token_hex(24) for project in service.PROJECTS}
        ready = asyncio.Event()
        notice = []

        def notify(message):
            notice.append(message)
            if "bereit" in message:
                ready.set()

        with fake_runtime() as (engine, build, _), serve.loopback(0) as listener:
            url = f"http://127.0.0.1:{listener.getsockname()[1]}{CHAT}"
            server = asyncio.create_task(serve.serve_bound(listener, tokens, 5, False, notify))
            try:
                await asyncio.wait_for(ready.wait(), 3)
                async with ClientSession(timeout=ClientTimeout(total=4)) as client:
                    sessions = {}

                    async def send(project, body):
                        headers = {
                            "Authorization": "Bearer " + tokens[project],
                            "X-Request-ID": str(uuid4()),
                            "X-Project": project,
                        }
                        if project in sessions:
                            headers[service.SESSION] = sessions[project]
                        async with client.post(url, headers=headers, json=body) as reply:
                            self.assertEqual(reply.status, 200)
                            self.assertEqual(reply.headers["X-Request-ID"], headers["X-Request-ID"])
                            session = reply.headers[service.SESSION]
                            self.assertEqual(sessions.setdefault(project, session), session)
                            return await reply.json()

                    for project in sorted(tokens):
                        await send(project, jobfinder_probe())
                    self.assertEqual(len(set(sessions.values())), 3)
                    engine.started.clear()
                    engine.done.clear()
                    active = asyncio.create_task(
                        send("jobfainder", request("Text eins", "analysis"))
                    )
                    await asyncio.wait_for(engine.started.wait(), 2)
                    ticket = engine.tickets[-1]
                    clearing, cleared = asyncio.Event(), asyncio.Event()

                    async def hold_cleanup(**_):
                        clearing.set()
                        await cleared.wait()

                    engine.pause_generation.side_effect = hold_cleanup
                    waiting = asyncio.create_task(send("kitbash", request("Text zwei", "detail")))
                    try:
                        active.cancel()
                        with self.assertRaises(asyncio.CancelledError):
                            await active
                        await asyncio.wait_for(clearing.wait(), 2)
                        self.assertFalse(waiting.done())
                        self.assertEqual(len(engine.tickets), 4)
                        engine.resume_generation.assert_not_awaited()
                        engine.abort.assert_awaited_once_with(ticket)
                        engine.pause_generation.assert_awaited_once_with(
                            mode="wait", clear_cache=True
                        )
                        engine.done.set()
                        cleared.set()
                        await waiting
                        engine.resume_generation.assert_awaited_once()
                        await send("wowvoice", request("Text drei", "casting"))
                    finally:
                        cleared.set()
                        engine.done.set()
                        if not waiting.done():
                            waiting.cancel()
                        await asyncio.gather(waiting, return_exceptions=True)
            finally:
                server.cancel()
                with self.assertRaises(asyncio.CancelledError):
                    await asyncio.wait_for(server, 3)
            build.assert_called_once()
            self.assertEqual(len(set(engine.tickets)), 6)
            engine.shutdown.assert_called_once()
            self.assertEqual(listener.fileno(), -1)
            for hidden in [
                *sessions.values(),
                *tokens.values(),
                "Text eins",
                "Text zwei",
                "Text drei",
            ]:
                self.assertFalse(any(hidden in line for line in notice))

    async def test_client_and_service_timeouts_cancel_one_generation_only_once(self):
        from secrets import token_hex
        from uuid import uuid4

        from aiohttp import ClientSession, ClientTimeout
        from aiohttp.test_utils import TestServer
        from test_service import CHAT

        # The app and the service both stop after 180 seconds. The hangup and
        # the service's own timer therefore arrive while one cleanup is running.
        token = token_hex(24)
        for hangup, limit in ((0.15, 0.2), (0.25, 0.2)):
            with (
                self.subTest(hangup=hangup, limit=limit),
                fake_runtime() as (engine, _, _),
                patch.object(service, "TEXT_SECONDS", limit),
            ):
                cleaned = asyncio.Event()

                async def cleanup(*, mode, clear_cache, cleaned=cleaned):
                    await asyncio.sleep(0.2)
                    cleaned.set()

                engine.done.clear()
                engine.pause_generation.side_effect = cleanup
                app = service.application({"kitbash": token}, serve.Generation(engine))

                async def send(client, server, seconds):
                    headers = {
                        "X-Request-ID": str(uuid4()),
                        "X-Project": "kitbash",
                        "Authorization": "Bearer " + token,
                    }
                    async with client.post(
                        server.make_url(CHAT),
                        headers=headers,
                        json=request("Text", "detail"),
                        timeout=ClientTimeout(total=seconds),
                    ) as reply:
                        return reply.status

                async with (
                    TestServer(app, host="127.0.0.1") as server,
                    ClientSession() as client,
                ):
                    with self.assertRaises(TimeoutError):
                        await send(client, server, hangup)
                    await asyncio.wait_for(cleaned.wait(), 2)
                    await asyncio.sleep(0.05)
                    engine.resume_generation.assert_awaited_once_with()
                    self.assertTrue(model.available(engine))
                    engine.done.set()
                    self.assertEqual(await send(client, server, 2), 200)
                engine.abort.assert_awaited_once_with(engine.tickets[0])

    async def test_a_new_session_can_start_right_after_a_stop_during_a_request(self):
        from secrets import token_hex
        from uuid import uuid4

        from aiohttp import ClientError, ClientSession
        from test_service import CHAT

        token = token_hex(24)
        ready = asyncio.Event()

        def notify(message):
            if "bereit" in message:
                ready.set()

        with fake_runtime() as (engine, _, _), serve.loopback(0) as listener:
            port = listener.getsockname()[1]
            engine.done.clear()
            server = asyncio.create_task(
                serve.serve_bound(listener, {"kitbash": token}, 5, False, notify)
            )
            await asyncio.wait_for(ready.wait(), 2)
            headers = {
                "X-Request-ID": str(uuid4()),
                "X-Project": "kitbash",
                "Authorization": "Bearer " + token,
            }
            async with ClientSession() as client:
                active = asyncio.create_task(
                    client.post(
                        f"http://127.0.0.1:{port}{CHAT}",
                        headers=headers,
                        json=request("Text", "detail"),
                    )
                )
                await asyncio.wait_for(engine.started.wait(), 2)
                # The service closes this connection first and owns its remains.
                server.cancel()
                with self.assertRaises(asyncio.CancelledError):
                    await asyncio.wait_for(server, 8)
                with self.assertRaises(ClientError):
                    await active
        with serve.loopback(port) as second:
            self.assertEqual(second.getsockname()[1], port)
            # Loading a model takes minutes. The address stays reserved meanwhile.
            for listening in (False, True):
                if listening:
                    second.setsockopt(serve.socket.SOL_SOCKET, serve.socket.SO_REUSEADDR, 1)
                    second.listen()
                with (
                    self.subTest(listening=listening),
                    self.assertRaisesRegex(model.InferenceError, "address_unavailable"),
                    serve.loopback(port),
                ):
                    self.fail("two services share one endpoint")

    async def test_a_hangup_during_shutdown_does_not_interrupt_the_cleanup(self):
        with fake_runtime() as (engine, _, _):
            engine.done.clear()
            clearing, release = asyncio.Event(), asyncio.Event()

            async def cleanup(**_):
                clearing.set()
                await release.wait()

            engine.pause_generation.side_effect = cleanup
            generation = serve.Generation(engine)
            handler = asyncio.create_task(service._exclusive(generation(request())))
            await asyncio.wait_for(engine.started.wait(), 2)
            shutdown = asyncio.create_task(generation.drain(None))
            await asyncio.wait_for(clearing.wait(), 3)
            # The app closes its connection while the service is already stopping.
            handler.cancel()
            await asyncio.sleep(0.02)
            handler.cancel()
            await asyncio.sleep(0.02)
            self.assertFalse(handler.done())
            release.set()
            with self.assertRaises(asyncio.CancelledError):
                await asyncio.wait_for(handler, 2)
            await asyncio.wait_for(shutdown, 2)
            engine.resume_generation.assert_awaited_once_with()
            self.assertTrue(model.available(engine))
