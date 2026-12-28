"""Fictional data and process accounting only. Never load a model or require a GPU."""

import asyncio
import contextlib
import io
import os
import signal
import tempfile
import time
import unittest
from pathlib import Path
from types import SimpleNamespace as Record
from unittest.mock import AsyncMock, Mock, patch

import inference
import measure
import review
import serve
import service
from test_inference import fake_runtime
from test_review import BODY

PROBE = {
    "max_tokens": 64,
    "messages": [
        {"content": "Antworte nur im vorgegebenen Format.", "role": "system"},
        {"content": "Verbindungstest: Setze ok auf true.", "role": "user"},
    ],
    "model": "glimmer-local",
    "n": 1,
    "response_format": {
        "json_schema": {
            "name": "probe",
            "schema": {
                "additionalProperties": False,
                "properties": {"ok": {"type": "boolean"}},
                "required": ["ok"],
                "type": "object",
            },
            "strict": True,
        },
        "type": "json_schema",
    },
    "stream": False,
    "temperature": 0,
}


class Measurement(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.output = self.root / "measurement"
        self.engine, self.build, _ = self.enterContext(fake_runtime())
        self.core = self.engine.process
        self.enterContext(patch.object(serve, "loopback", return_value=contextlib.nullcontext()))
        self.observe = self.enterContext(patch.object(measure, "observe"))
        self.launch = self.enterContext(patch.object(measure, "launch", side_effect=AssertionError))
        self.rust = self.enterContext(patch.object(review, "rust", side_effect=self.exchange))
        self.template = {
            "version": 1,
            "task": "glimmer_text_batch",
            "project": "jobfainder",
            "request_id": "dca39405-595b-4d03-89db-4be3178bf7db",
            "input": [BODY] * 40,
        }
        digest = review.digest(service._encode(self.template["input"]))
        self.assertNotEqual(digest, measure.INPUT)
        self.enterContext(patch.object(measure, "INPUT", digest))
        self.log = []
        self.enterContext(
            patch.object(
                serve, "private_output", return_value=contextlib.nullcontext(self.log.append)
            )
        )

    def exchange(self, folder):
        if not (folder / "request.json").exists():
            (folder / "request.json").write_bytes(service._encode(self.template))
            (folder / "probe.json").write_bytes(service._encode(PROBE))
        else:
            rows = [{"id": name, "checked": {"report": "Ein Zitat."}} for name in review.IDS]
            (folder / "reports.json").write_bytes(service._encode(rows))

    def invoke(self):
        return measure.main(["--run-local", str(self.output)])

    def test_existing_or_redirected_output_and_remote_context_stop_before_setup(self):
        for env in ["GPU_GLIMMER_CONFIG", "COLAB_GPU"]:
            with self.subTest(env=env), patch.dict(os.environ, {env: ""}):
                self.assertEqual(self.invoke(), 1)
        self.output.mkdir()
        self.assertEqual(self.invoke(), 1)
        self.output = self.root / "link"
        self.output.symlink_to("missing")
        self.assertEqual(self.invoke(), 1)
        self.rust.assert_not_called()
        self.observe.assert_not_called()

    def test_no_implicit_run(self):
        with contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as exc:
            measure.main([str(self.output)])
        self.assertEqual(exc.exception.code, 2)
        self.rust.assert_not_called()

    def test_tampering_or_changed_order_never_reaches_a_device(self):
        self.template["input"][0] = dict(reversed(list(BODY.items())))
        self.assertEqual(self.invoke(), 1)
        self.template["input"][0] = BODY
        self.template["input"][1] = dict(
            BODY, messages=[{"role": "user", "content": "Anderer Text"}]
        )
        self.assertEqual(self.invoke(), 1)
        self.template["input"][1] = BODY
        with patch.dict(PROBE, {"max_tokens": 63}):
            self.assertEqual(self.invoke(), 1)
        self.observe.assert_not_called()
        self.assertFalse(self.output.exists())

    def test_single_process_all_cases_and_local_review_only_after_shutdown(self):
        def answer(response):
            if len(self.engine.tickets) > 1:
                response.outputs[0].text = '{"text":"Erfundene Angabe"}'

        def run(folder, _device):
            asyncio.run(measure.evaluate(folder, time.monotonic() + 20))
            self.engine.shutdown.assert_called_once()
            self.assertFalse(self.output.exists())
            return {"process_stopped": True, "returncode": 0, "device": "simulation"}

        self.engine.change = answer
        with patch.object(measure, "supervise", side_effect=run) as supervisor:
            self.assertEqual(self.invoke(), 0, self.log)
        supervisor.assert_called_once()
        self.build.assert_called_once()
        self.assertEqual(len(set(self.engine.tickets)), 41)
        self.assertEqual(self.rust.call_count, 2)
        self.assertNotIn("Erfundene Angabe", str(self.log))
        for file in self.output.rglob("*"):
            self.assertEqual(file.stat().st_mode & 0o777, 0o700 if file.is_dir() else 0o600)
        result = review.parse(review.read(self.output / "result.json"))
        self.assertEqual(result["telemetry"]["probe_input_tokens"], 16)
        self.assertEqual(result["telemetry"]["probe_output_tokens"], 3)
        for i, item in enumerate(result["result"]):
            self.assertEqual(
                (item["index"], item["input_tokens"], item["output_tokens"]), (i, 16, 3)
            )
        evidence = review.parse(review.read(self.output / "auswertung/evidence.json"))
        self.assertFalse(evidence["device_verified"])
        self.assertEqual(len(evidence["cases"]), 40)
        self.assertEqual(evidence["declared_origin"], "simulation")

    def test_negative_probe_or_bad_case_produces_no_result(self):
        self.exchange(self.root)
        for content, count in [('{"ok":false}', 1), ('{"ok":true}', 2)]:
            self.core.exitcode = None
            self.engine.change = lambda reply, value=content: setattr(
                reply.outputs[0], "text", value
            )
            self.engine.tickets.clear()
            with self.assertRaises((ValueError, service.Failure)):
                asyncio.run(measure.evaluate(self.root, time.monotonic() + 15))
            self.assertEqual(len(self.engine.tickets), count)
            self.assertFalse((self.root / "completed").exists())
        self.assertEqual(self.engine.shutdown.call_count, 2)

    def test_completed_answers_survive_a_subsequent_review_error(self):
        def answer(response):
            if len(self.engine.tickets) > 1:
                response.outputs[0].text = '{"text":"Erfundene Angabe"}'

        def run(folder, _device):
            asyncio.run(measure.evaluate(folder, time.monotonic() + 20))
            return {"process_stopped": True, "returncode": 0, "device": "simulation"}

        self.engine.change = answer
        with (
            patch.object(measure, "supervise", side_effect=run),
            patch.object(review, "check", side_effect=ValueError),
        ):
            self.assertEqual(self.invoke(), 1)
        self.assertIn("review.py check", str(self.log))
        self.assertEqual(len(review.parse(review.read(self.output / "result.json"))["result"]), 40)
        self.assertFalse((self.output / "auswertung").exists())
        self.build.assert_called_once()

    def test_abort_or_unconfirmed_release_cannot_write_a_success_report(self):
        for error, code in (
            (KeyboardInterrupt, 130),
            (measure.ReleaseUnclear, 1),
            (ChildProcessError(6), 1),
            (TimeoutError, 1),
        ):
            with self.subTest(error=error), patch.object(measure, "supervise", side_effect=error):
                self.assertEqual(self.invoke(), code)
                self.assertFalse(self.output.exists())
        self.assertIn("Freigabe ungeklärt", str(self.log))

    def test_errors_never_echo_driver_messages_or_paths(self):
        with patch.object(measure, "supervise", side_effect=RuntimeError("Geheime Eingabe")):
            self.assertEqual(self.invoke(), 1)
        self.assertNotIn("Geheime Eingabe", str(self.log))
        self.assertNotIn(str(self.output), str(self.log))

    def test_flag_requires_full_name(self):
        for flag in ("--r", "--run"):
            with (
                self.subTest(flag=flag),
                contextlib.redirect_stderr(io.StringIO()),
                self.assertRaises(SystemExit),
            ):
                measure.main([flag, str(self.output)])
        self.assertFalse(self.rust.called)

    def test_engine_must_exit_normally_even_if_backend_shutdown_returns(self):
        self.exchange(self.root)

        def synthetic(response):
            if len(self.engine.tickets) > 1:
                response.outputs[0].text = '{"text":"Erfunden"}'

        self.engine.change = synthetic
        self.engine.shutdown.side_effect = lambda **_: setattr(self.core, "exitcode", -9)
        with self.assertRaisesRegex(inference.InferenceError, "shutdown_failed"):
            asyncio.run(measure.evaluate(self.root, time.monotonic() + 15))
        self.assertFalse((self.root / "completed").exists())
        self.engine.shutdown.assert_called_once()

    def test_slow_driver_cleanup_counts_against_the_run_limit(self):
        process = Mock(pid=4400, returncode=0)
        process.poll.return_value = 0
        device = Mock()
        device.report.return_value = {}
        clock = [1]

        def slow(_pid):
            clock[0] += measure.RUN_SECONDS + 1
            return 500

        device.released.side_effect = slow
        with (
            patch.object(measure, "launch", return_value=process),
            patch.object(measure, "group_alive", return_value=False),
            patch.object(time, "monotonic", side_effect=lambda: clock[0]),
            self.assertRaises(TimeoutError),
        ):
            measure.supervise(self.root, device)
        device.released.assert_called_once()

    def test_short_lived_helpers_are_given_time_to_exit(self):
        process = Mock(pid=4400, returncode=0)
        process.poll.return_value = 0
        device = Mock()
        device.report.return_value = {}
        live = iter([True, False])
        with (
            patch.object(measure, "launch", return_value=process),
            patch.object(measure, "group_alive", side_effect=lambda _pid: next(live, False)),
            patch.object(os, "killpg") as kill,
            patch.object(time, "sleep"),
        ):
            self.assertTrue(measure.supervise(self.root, device)["process_stopped"])
        kill.assert_not_called()

    def test_interrupt_during_launch_is_deferred_until_worker_can_be_stopped(self):
        process = Mock(pid=4400, returncode=None)
        process.poll.return_value = None
        device = Mock()

        def interrupt(_folder, _end):
            signal.raise_signal(signal.SIGINT)
            return process

        previous = signal.getsignal(signal.SIGINT)
        with (
            patch.object(measure, "launch", side_effect=interrupt),
            patch.object(measure, "stop") as stop,
            self.assertRaises(KeyboardInterrupt),
        ):
            measure.supervise(self.root, device)
        self.assertIs(signal.getsignal(signal.SIGINT), previous)
        stop.assert_called_once_with(process)
        device.released.assert_called_once_with(process.pid)
        device.sample.assert_not_called()

    def test_closing_the_terminal_stops_the_separate_worker_session(self):
        # The model runs in its own session, so the terminal's hangup reaches
        # only the supervisor. It must not leave the worker on the card.
        process = Mock(pid=4400, returncode=None)
        process.poll.return_value = None

        def hangup(_folder, _end):
            signal.raise_signal(signal.SIGHUP)
            return process

        def default(*_):
            raise AssertionError("the supervisor would have ended without cleanup")

        for handler, stopped in ((default, True), (signal.SIG_IGN, False)):
            previous = signal.signal(signal.SIGHUP, handler)
            try:
                with (
                    self.subTest(stopped=stopped),
                    patch.object(measure, "launch", side_effect=hangup),
                    patch.object(measure, "stop") as stop,
                    # Under nohup the measurement continues until its first sample.
                    self.assertRaises(KeyboardInterrupt if stopped else LookupError),
                ):
                    measure.supervise(self.root, Mock(sample=Mock(side_effect=LookupError)))
                stop.assert_called_once_with(process)
                self.assertIs(signal.getsignal(signal.SIGHUP), handler)
            finally:
                signal.signal(signal.SIGHUP, previous)

    def test_worker_stderr_and_late_shutdown_cannot_approve_bad_replies(self):
        self.exchange(self.root)
        self.engine.shutdown.side_effect = RuntimeError("DEBUG")

        def synthetic(response):
            if len(self.engine.tickets) > 1:
                response.outputs[0].text = '{"text":"Erfunden"}'

        self.engine.change = synthetic
        with self.assertRaisesRegex(inference.InferenceError, "^shutdown_failed$"):
            asyncio.run(measure.evaluate(self.root, time.monotonic() + 15))
        self.assertFalse((self.root / "completed").exists())

    def test_timing_stops_after_schema_validation_and_includes_exact_boundary(self):
        async def late():
            times = iter([100.0, 101.0, 145.0])
            with (
                patch.object(
                    inference, "generate", AsyncMock(return_value=('{"ok":true}', 225, 4))
                ),
                patch.object(measure, "time", Record(monotonic=lambda: next(times))),
                self.assertRaises(TimeoutError),
            ):
                await measure.answer(self.engine, PROBE, 500, 45)

        asyncio.run(late())


class DeviceAccounting(unittest.TestCase):
    def setUp(self):
        self.enterContext(patch.dict(os.environ, {}, clear=True))
        self.api = Mock()
        self.api.nvmlDeviceGetHandleByIndex.return_value = "test"
        self.api.nvmlDeviceGetName.return_value = "simulation"
        self.api.nvmlDeviceGetCount.return_value = 1
        self.api.nvmlSystemGetDriverVersion.return_value = "1.0"
        self.api.nvmlDeviceGetCudaComputeCapability.return_value = (12, 0)
        self.api.nvmlDeviceGetUUID.return_value = "GPU-test-only"
        self.mem = Record(total=32 * inference.GIB, free=30 * inference.GIB)
        self.api.nvmlDeviceGetMemoryInfo.return_value = self.mem
        self.procs = []
        self.api.nvmlDeviceGetComputeRunningProcesses_v3.return_value = self.procs
        self.pid = self.enterContext(
            patch.object(os, "getpgid", side_effect=lambda pid: pid // 100)
        )
        self.group = self.enterContext(patch.object(measure, "group_alive", return_value=False))

    def test_device_must_be_unambiguous_and_ids_are_not_reported(self):
        self.api.nvmlDeviceGetCount.return_value = 2
        for selection in ("0", "", "0,1", "GPU-other", "GPU-a,GPU-b"):
            with (
                self.subTest(selection=selection),
                patch.dict(os.environ, {"CUDA_VISIBLE_DEVICES": selection}),
                self.assertRaises(ValueError),
            ):
                measure.Device(self.api)
        os.environ["CUDA_VISIBLE_DEVICES"] = "GPU-test-only"
        device = measure.Device(self.api)
        self.api.nvmlDeviceGetHandleByIndex.assert_not_called()
        self.procs.extend(
            [
                Record(pid=100, usedGpuMemory=18 * inference.GIB),
                Record(pid=101, usedGpuMemory=2 * inference.GIB),
                Record(pid=200, usedGpuMemory=5 * inference.GIB),
            ]
        )
        self.mem.free = 5 * inference.GIB
        device.sample(1)
        self.procs.clear()
        self.mem.free = 30 * inference.GIB
        result = device.report(device.released(1))
        self.assertNotIn("GPU-test-only", str(result))
        self.assertEqual(result["sampled_process_peak_bytes"], 20 * inference.GIB)
        self.assertEqual(result["compute_capability"], [12, 0])
        self.assertEqual(result["driver"], "1.0")

    def test_another_app_cannot_supply_the_memory_high_water_mark(self):
        device = measure.Device(self.api)
        self.mem.free = 6 * inference.GIB
        self.procs.append(Record(pid=200, usedGpuMemory=24 * inference.GIB))
        for _ in range(2):
            device.sample(1)
        with self.assertRaises(ValueError):
            device.report(self.mem.free)

    def test_unknown_allocation_or_memory_total_change_invalidates_the_measurement(self):
        device = measure.Device(self.api)
        for value in (None, False, -1, 50 * inference.GIB):
            self.procs[:] = [Record(pid=109, usedGpuMemory=value)]
            with self.subTest(value=value), self.assertRaises(ValueError):
                device.sample(1)
        self.procs.clear()
        self.mem.total += inference.GIB
        with self.assertRaises(ValueError):
            device.sample(1)

    def test_release_checks_memory_processes_and_group_even_after_normal_exit(self):
        for loss, allocated, group in (
            (measure.TOLERANCE + 1, 0, False),
            (0, 1, False),
            (0, 0, True),
        ):
            self.mem.free = 30 * inference.GIB
            device = measure.Device(self.api)
            self.group.return_value = group
            self.mem.free -= loss
            self.procs[:] = [Record(pid=100, usedGpuMemory=allocated)]
            with (
                self.subTest(loss=loss, allocated=allocated, group=group),
                patch.object(time, "monotonic", side_effect=[0, 5]),
                self.assertRaises(TimeoutError),
            ):
                device.released(1)

    def test_late_worker_is_stopped_before_reporting_a_failed_measurement(self):
        process = Mock(pid=4400, returncode=None)
        process.poll.return_value = None
        device = Mock()
        clock = [1]

        def late(_pid):
            clock[0] += measure.RUN_SECONDS

        device.sample.side_effect = late
        with (
            patch.object(measure, "launch", return_value=process),
            patch.object(measure, "stop") as stop,
            patch.object(time, "monotonic", side_effect=lambda: clock[0]),
            self.assertRaises(TimeoutError),
        ):
            measure.supervise(Path("."), device)
        stop.assert_called_once_with(process)
        device.released.assert_called_once_with(process.pid)
        device.report.assert_not_called()

    def test_release_unknown_overrides_a_nominally_successful_exit(self):
        process = Mock(pid=4400, returncode=0)
        process.poll.return_value = 0
        device = Mock()
        device.released.side_effect = RuntimeError("Private detail")
        with (
            patch.object(measure, "launch", return_value=process),
            self.assertRaises(measure.ReleaseUnclear),
        ):
            measure.supervise(Path("."), device)
        device.report.assert_not_called()
