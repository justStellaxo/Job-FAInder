"""Review synthetic inputs only. Never invoke Cargo, a model or the HTTP service."""

import contextlib
import hashlib
import io
import json
import stat
import subprocess
import tempfile
import unittest
import warnings
import zipfile
from pathlib import Path
from unittest.mock import patch

import review

MARKER = "Ungeprüfter Modelltext"
BODY = {
    "model": "glimmer-local",
    "n": 1,
    "temperature": 0,
    "stream": False,
    "max_tokens": 4096,
    "messages": [{"role": "user", "content": "Erfundene Eingabe"}],
    "response_format": {
        "type": "json_schema",
        "json_schema": {
            "name": "example",
            "strict": True,
            "schema": {
                "type": "object",
                "properties": {"text": {"type": "string"}},
                "required": ["text"],
                "additionalProperties": False,
            },
        },
    },
}


def archive(data, name="result.json", count=1, mode=stat.S_IFREG, method=zipfile.ZIP_DEFLATED):
    stream = io.BytesIO()
    with zipfile.ZipFile(stream, "w") as out, warnings.catch_warnings():
        warnings.simplefilter("ignore", UserWarning)
        for _ in range(count):
            entry = zipfile.ZipInfo(name)
            entry.external_attr = (mode | 0o600) << 16
            out.writestr(entry, data, compress_type=method)
    return stream.getvalue()


class ReviewTest(unittest.TestCase):
    def test_deadlines_match_the_live_endpoint_including_the_exact_limit(self):
        for seconds in (45, 180):
            self.assertIn("Frist überschritten", review.timing(seconds, seconds))
            self.assertNotIn("Frist überschritten", review.timing(seconds - 0.001, seconds))

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.base = Path(tmp.name)
        self.output = self.base / "new"
        self.request = self.base / "request.json"
        self.result = self.base / "result.json"
        self.common = {
            "project": "jobfainder",
            "version": 1,
            "request_id": "dca39405-595b-4d03-89db-4be3178bf7db",
        }
        self.source = self.common | {"task": "glimmer_text_batch", "input": [BODY] * 40}
        self.request.write_bytes(json.dumps(self.source).encode())
        self.entries = [
            {
                "index": i,
                "finish_reason": "stop",
                "content": json.dumps({"text": MARKER}),
            }
            for i in range(40)
        ]
        self.response = self.common | {"status": "ok", "result": self.entries}
        self.result.write_bytes(json.dumps(self.response).encode())
        self.rows = [{"id": case, "checked": {"report": "Ein Beleg."}} for case in review.IDS]
        self.rows[-1]["checked"] = {"rejected": "Kein Beleg."}
        self.mock = self.enterContext(patch.object(subprocess, "run", side_effect=self.rust))

    def rust(self, command, **options):
        self.assertEqual(
            command,
            [
                "cargo",
                "test",
                "--offline",
                "--locked",
                "--bin",
                "jobfinder",
                "--",
                "--exact",
                review.TEST,
            ],
        )
        self.assertTrue(options["check"])
        for fd in ("stdin", "stdout", "stderr"):
            self.assertEqual(options[fd], subprocess.DEVNULL)
        folder = Path(options["env"]["JOBFINDER_FICTIONAL_GLIMMER"])
        self.assertEqual(stat.S_IMODE(folder.stat().st_mode), 0o700)
        self.assertFalse(self.output.exists())
        self.folder = folder
        if not (folder / "request.json").exists():
            (folder / "request.json").write_bytes(self.request.read_bytes())
        else:
            self.assertEqual((folder / "request.json").read_bytes(), self.request.read_bytes())
            result = json.loads((folder / "result.json").read_bytes())
            self.assertNotIn("telemetry", result)
            self.assertNotIn("seconds", result["result"][39])
            self.assertEqual(result["result"][39]["index"], 39)
            (folder / "reports.json").write_bytes(json.dumps(self.rows).encode())

    def rejected(self, result=None, request=None):
        with self.assertRaises(
            (ValueError, OSError, TypeError, review.service.Failure, zipfile.BadZipFile)
        ):
            review.check(request or self.request, result or self.result, self.output)
        self.assertFalse(self.output.exists())
        self.mock.assert_not_called()

    def test_private_new_template_never_replaces_files(self):
        with contextlib.redirect_stdout(io.StringIO()):
            review.main(["template", str(self.output)])
        self.assertFalse(self.folder.exists())
        self.assertEqual(stat.S_IMODE(self.output.stat().st_mode), 0o700)
        target = self.output / "request.json"
        self.assertEqual(stat.S_IMODE(target.stat().st_mode), 0o600)
        self.assertEqual(target.read_bytes(), self.request.read_bytes())
        target.write_bytes(b"keep")
        with self.assertRaises(SystemExit):
            review.main(["template", str(self.output)])
        self.mock.assert_called_once()
        with self.assertRaises(FileExistsError):
            review.publish(self.output, {"request.json": b"replace"})
        self.assertEqual(target.read_bytes(), b"keep")

    def test_cpu_times_are_separate_from_factual_review(self):
        for entry in self.entries:
            entry.update(
                seconds=186.7,
                input_tokens=10,
                output_tokens=8,
                expected_deadline_seconds=180,
            )
        self.response["telemetry"] = {
            "probe_seconds": 51,
            "completed": 40,
            "context": 6144,
            "process_stopped": True,
        }
        self.result.write_bytes(json.dumps(self.response).encode())
        review.check(self.request, self.result, self.output)
        sheet = (self.output / "review.txt").read_text()
        self.assertIn("A01 · 186.7 s", sheet)
        self.assertIn("K10", sheet)
        self.assertIn("Schutzfälle · 9 ausgegeben, 1 verworfen", sheet)
        self.assertEqual(sheet.count("Frist überschritten"), 41)
        self.assertNotIn(MARKER, sheet)
        self.assertEqual(json.loads((self.output / "reports.json").read_bytes()), self.rows)
        self.assertEqual({f.name for f in self.output.iterdir()}, {"review.txt", "reports.json"})
        self.assertFalse(self.folder.exists())

    def test_single_zip_entry_with_matching_digest_and_status(self):
        self.response["telemetry"] = {
            "sha256": hashlib.sha256(self.request.read_bytes()).hexdigest(),
            "model": {"completed": 40, "probe": True},
        }
        packed = self.base / "result.zip"
        packed.write_bytes(archive(json.dumps(self.response).encode()))
        review.check(self.request, packed, self.output)
        self.mock.assert_called_once()
        self.assertIn("Fachliche Prüfung offen", (self.output / "review.txt").read_text())

    def test_zip_paths_duplicates_links_bomb_crc_and_trailing_data(self):
        data = self.result.read_bytes()
        bad_crc = bytearray(archive(data, method=zipfile.ZIP_STORED))
        bad_crc[48] ^= 1
        for bad in [
            archive(data, "../result.json"),
            archive(data, "/result.json"),
            archive(data, count=2),
            archive(data, mode=stat.S_IFLNK),
            archive(b"x" * (review.LIMIT + 1)),
            bad_crc,
            archive(data) + b"x",
            archive(data).replace(b"result.json", b"result.j\x00on"),
        ]:
            packed = self.base / "result.zip"
            packed.write_bytes(bad)
            self.rejected(packed)

    def test_symlinks_input_output_or_parent_and_oversize(self):
        link = self.base / "linked"
        link.symlink_to(self.base, target_is_directory=True)
        self.rejected(link / "result.json")
        with self.assertRaises(OSError):
            review.publish(link / "new", {"file": b"bad"})
        saved = self.result.rename(self.base / "saved")
        self.result.symlink_to(saved)
        self.rejected()
        self.result.unlink()
        self.result.write_bytes(b" " * (review.LIMIT + 1))
        self.rejected()

    def test_wrong_version_project_order_status_and_failed_telemetry(self):
        for change in (
            {"version": True},
            {"version": 1.0},
            {"project": "other"},
            {"request_id": "another"},
            {"status": "error"},
            {"error": {}},
            {"unknown": 1},
            {"result": self.entries[:-1]},
            {"result": self.entries[::-1]},
            {"telemetry": {"sha256": "0" * 64}},
            {"telemetry": {"model": {"probe": False}}},
            {"telemetry": {"completed": 39}},
            {"telemetry": {"probe_seconds": True}},
            {"telemetry": {"guard": True}},
            {"telemetry": {"process_stopped": False}},
            {"telemetry": {"context": False}},
        ):
            self.result.write_bytes(json.dumps(self.response | change).encode())
            self.rejected()

    def test_top_level_failures_cannot_be_hidden_by_a_second_progress_object(self):
        for telemetry in [
            {"probe": False, "model": {}},
            {"completed": 0, "model": {"completed": 40}},
            {"probe_seconds": -1, "model": {"probe_seconds": 1.5}},
            {"probe_seconds": 3, "model": {"probe_seconds": 1.5}},
            {"model": {"guard": True}},
            {"model": {"process_stopped": False}},
            {"model": {"phase": "case", "index": 39, "completed": 40}},
            {"model": {"phase": "complete", "index": 38, "completed": 40}},
        ]:
            with self.subTest(telemetry=telemetry):
                self.result.write_bytes(
                    json.dumps(self.response | {"telemetry": telemetry}).encode()
                )
                self.rejected()

    def test_reject_wrong_task_or_non_chat_before_rust(self):
        for change in (
            {"task": "other"},
            {"version": True},
            {"request_id": "x" * 36},
            {"input": [BODY | {"stream": True}] * 40},
            {"input": [BODY | {"model": "other"}] * 40},
        ):
            self.request.write_bytes(json.dumps(self.source | change).encode())
            self.rejected()

    def test_bad_content_or_item_invalidates_all_rows(self):
        stats = {"input_tokens": 5, "output_tokens": 5, "seconds": 1}
        for change in (
            {"index": False},
            {"index": 0.0},
            {"finish_reason": "length"},
            {"tool_calls": []},
            {"content": 1},
            {"content": "{}"},
            {"content": '{"text":"x","text":"y"}'},
            {"content": '{"text":true}'},
            {"content": '{"text":NaN}'},
            {"content": json.dumps({"text": "x" * 131072})},
            stats | {"input_tokens": True},
            stats | {"output_tokens": 4097},
            stats | {"seconds": -1},
            stats | {"expected_deadline_seconds": 45},
        ):
            items = [self.entries[0] | change, *self.entries[1:]]
            self.result.write_bytes(json.dumps(self.response | {"result": items}).encode())
            self.rejected()

    def test_bad_json_rejected_at_every_depth(self):
        original = self.result.read_bytes()
        for value in (b'{"x":1,"x":1}', b"1e9999", b"NaN", b"Infinity", b'"\\udfff"'):
            self.result.write_bytes(original[:-1] + b',"telemetry":{"unused":' + value + b"}}")
            self.rejected()
        self.result.write_bytes(original[:-1] + b',"version":1}')
        self.rejected()

    def test_rust_failure_or_missing_output_does_not_expose_input_or_keep_files(self):
        def fail(cmd, **kwargs):
            self.folder = Path(kwargs["env"]["JOBFINDER_FICTIONAL_GLIMMER"])
            raise subprocess.CalledProcessError(1, cmd, output=MARKER, stderr=MARKER)

        for fake in (fail, lambda *args, **kwargs: None):
            self.mock.side_effect = fake
            log = io.StringIO()
            with (
                contextlib.redirect_stderr(log),
                contextlib.redirect_stdout(log),
                self.assertRaises(SystemExit) as exc,
            ):
                review.main(["check", str(self.request), str(self.result), str(self.output)])
            self.assertNotIn(MARKER, str(exc.exception) + log.getvalue())
            self.assertFalse(self.folder.exists())
            self.assertFalse(self.output.exists())

    def test_wrong_report_case_is_never_published(self):
        self.rows[-1]["id"] = "K11"
        with self.assertRaises(ValueError):
            review.check(self.request, self.result, self.output)
        self.assertFalse(self.folder.exists())
        self.assertFalse(self.output.exists())


class ReplayTests(unittest.IsolatedAsyncioTestCase):
    async def test_order_and_original_content_are_required_even_for_similar_requests(self):
        requests = [
            BODY | {"messages": [{"role": "user", "content": f"Fall {i}"}]} for i in range(40)
        ]
        answers = [{"content": json.dumps({"text": str(i)})} for i in range(40)]
        replay = review.Replay(requests, answers)
        with self.assertRaises(ValueError):
            await replay(requests[0])
        self.assertFalse(replay.complete())
        probe = BODY | {
            "max_tokens": 64,
            "messages": [
                {"role": "system", "content": "Antworte nur im vorgegebenen Format."},
                {"role": "user", "content": "Verbindungstest: Setze ok auf true."},
            ],
            "response_format": {
                "type": "json_schema",
                "json_schema": {
                    "name": "probe",
                    "strict": True,
                    "schema": {
                        "type": "object",
                        "properties": {"ok": {"type": "boolean"}},
                        "required": ["ok"],
                        "additionalProperties": False,
                    },
                },
            },
        }
        replay = review.Replay(requests, answers)
        self.assertEqual(json.loads(await replay(probe)), {"ok": True})
        for i, body in enumerate(requests):
            self.assertFalse(replay.complete())
            self.assertEqual(await replay(body), answers[i]["content"])
        self.assertTrue(replay.complete())
        with self.assertRaises(ValueError):
            await replay(requests[-1])
        self.assertFalse(replay.complete())
        for wrong in (requests[1], requests[0] | {"temperature": False}, probe):
            replay = review.Replay(requests, answers)
            await replay(probe)
            with self.assertRaises(ValueError):
                await replay(wrong)
            with self.assertRaises(ValueError):
                await replay(requests[0])

    async def test_foreign_replay_port_cannot_make_an_offline_check_connect(self):
        with (
            patch.dict(review.os.environ, JOBFINDER_GLIMMER_REPLAY_PORT="8000"),
            patch.object(subprocess, "run") as call,
        ):
            review.rust(Path("fictional"))
            self.assertFalse("JOBFINDER_GLIMMER_REPLAY_PORT" in call.call_args.kwargs["env"])
