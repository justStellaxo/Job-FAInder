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
        self.assertEqual(
            {f.name for f in self.output.iterdir()}, {"review.txt", "reports.json", "evidence.json"}
        )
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
            {"context": 6144, "model": {"context": 32768}},
            {"model": {"context": 6144, "probe_input_tokens": 6081}},
            {"context": 6144, "model": {"context": 6144.0}},
            {"model": {"process_stopped": False}},
            {"model": {"phase": "case", "index": 39, "completed": 40}},
            {"model": {"phase": "complete", "index": 38, "completed": 40}},
        ]:
            with self.subTest(telemetry=telemetry):
                self.result.write_bytes(
                    json.dumps(self.response | {"telemetry": telemetry}).encode()
                )
                self.rejected()

    def test_probe_token_counts_cannot_exceed_budget_or_contradict_each_other(self):
        for key, limit in (
            ("probe_input_tokens", review.service.CONTEXT - 64),
            ("probe_output_tokens", 64),
        ):
            for wrong in (False, None, 0, 1.0, -1, limit + 1):
                for info in (
                    {key: wrong},
                    {"model": {key: wrong}},
                    {key: wrong, "model": {key: 1}},
                ):
                    with self.subTest(info=info):
                        raw = json.dumps(
                            self.response | {"telemetry": dict(info, probe_seconds=1)}
                        ).encode()
                        with self.assertRaises(ValueError):
                            review.validate_result(raw, self.source, self.request.read_bytes())
            with self.subTest(key=key):
                stats = {key: 4, "model": {key: 3}}
                raw = json.dumps(self.response | {"telemetry": stats}).encode()
                with self.assertRaises(ValueError):
                    review.validate_result(raw, self.source, self.request.read_bytes())
            for count in (1, limit):
                for info in (
                    {key: count},
                    {"model": {key: count}},
                    {key: count, "model": {key: count}},
                ):
                    raw = json.dumps(self.response | {"telemetry": info}).encode()
                    self.assertEqual(
                        review.validate_result(raw, self.source, self.request.read_bytes())[0],
                        self.entries,
                    )
        self.result.write_bytes(
            json.dumps(
                self.response
                | {
                    "telemetry": {
                        "model": {"probe": True, "probe_seconds": 1, "probe_output_tokens": 65}
                    }
                }
            ).encode()
        )
        self.rejected()

    def test_the_reference_digest_is_portable_between_lf_and_crlf_checkouts(self):
        before = review.reviewer()
        read = review.read

        def windows(path):
            data = read(path)
            if path == review.ROOT / "docs/lokale-kipruefung.md":
                return data.replace(b"\r\n", b"\n").replace(b"\n", b"\r\n")
            return data

        with patch.object(review, "read", side_effect=windows):
            self.assertEqual(before["reference_sha256"], review.reviewer()["reference_sha256"])

    def test_every_rule_module_is_part_of_the_reviewer_fingerprint(self):
        read, seen = review.read, set()

        def record(path):
            seen.add(path.relative_to(review.ROOT).as_posix())
            return read(path)

        with patch.object(review, "read", side_effect=record):
            review.reviewer()
        native = review.ROOT / "native"
        rules = {path for name in ("ai/glimmer/corpus", "ai/grounded", "ai/tailor") for path in native.glob(f"{name}/*.rs")}
        rules.add(native / "cv/everyday.rs")
        names = {path.relative_to(review.ROOT).as_posix() for path in rules if path.name != "tests.rs"}
        self.assertGreater(len(names), 3)
        self.assertLessEqual(names, seen)

    def test_matching_rules_are_part_of_the_reviewer_fingerprint(self):
        original = review.reviewer()
        read = review.read

        def changed(path):
            data = read(path)
            return data + b"\n" if path == review.ROOT / "native/model/matching.rs" else data

        with patch.object(review, "read", side_effect=changed):
            after = review.reviewer()
        self.assertNotEqual(original["reviewer_sha256"], after["reviewer_sha256"])
        self.assertEqual(original["reference_sha256"], after["reference_sha256"])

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

    def test_review_changed_while_checking_cannot_issue_the_wrong_receipt(self):
        before = review.reviewer()
        after = before | {"reviewer_sha256": "0" * 64}
        with (
            patch.object(review, "reviewer", side_effect=[before, after]),
            self.assertRaises(ValueError),
        ):
            review.check(self.request, self.result, self.output)
        self.mock.assert_called_once()
        self.assertFalse(self.output.exists())
        self.assertFalse(self.folder.exists())

    def test_rounding_or_zero_cannot_make_misleading_deadlines(self):
        for limit in [45, 180]:
            before = limit - 0.00001
            self.assertIn(str(before) + " s", review.timing(before, limit))
            self.assertEqual(review.deadline(0, limit), "unknown")
            self.assertIn("unbekannt", review.timing(0, limit))
            self.assertEqual(review.deadline(before, limit), "within")
            self.assertEqual(review.deadline(limit, limit), "exceeded")
        self.response["telemetry"] = {"probe_seconds": 0.0, "device": "simulation"}
        self.entries[0].update(seconds=0, input_tokens=2, output_tokens=1)
        self.result.write_bytes(json.dumps(self.response).encode())
        review.check(self.request, self.result, self.output)
        receipt = json.loads((self.output / "evidence.json").read_bytes())
        self.assertEqual(receipt["probe_deadline"], "unknown")
        self.assertEqual(receipt["cases"][0]["deadline"], "unknown")
        self.assertIn(
            "0 innerhalb der Frist, 0 zu spät, 10 ohne verwertbare Zeitangabe",
            (self.output / "review.txt").read_text(),
        )

    def test_receipt_binds_exact_files_and_the_review_path_without_content(self):
        payload = self.result.read_bytes()
        zip_path = self.base / "result.zip"
        zip_path.write_bytes(archive(payload))
        review.check(self.request, zip_path, self.output)
        proof = self.output / "evidence.json"
        self.assertEqual(stat.S_IMODE(proof.stat().st_mode), 0o600)
        receipt = json.loads(proof.read_bytes())
        self.assertEqual(receipt["version"], 1)
        self.assertEqual(receipt["project"], self.common["project"])
        self.assertEqual(receipt["request_id"], self.common["request_id"])
        self.assertEqual(receipt["review_path"], "direct")
        self.assertEqual(receipt["declared_origin"], "unverified")
        self.assertFalse(receipt["device_verified"])
        self.assertFalse(receipt["template_digest_provided"])
        self.assertEqual(
            receipt["files"],
            {
                p.name: hashlib.sha256(p.read_bytes()).hexdigest()
                for p in (
                    self.request,
                    self.result,
                    zip_path,
                    self.output / "reports.json",
                    self.output / "review.txt",
                )
            },
        )
        self.assertIn("reviewer_sha256", receipt)
        self.assertRegex(receipt["reviewer_sha256"], "^[0-9a-f]{64}$")
        self.assertRegex(receipt["reference_sha256"], "^[0-9a-f]{64}$")
        self.assertEqual(receipt["cases"][0]["id"], "A01")
        self.assertEqual(receipt["cases"][0]["deadline"], "unknown")
        self.assertEqual(receipt["cases"][-1]["decision"], "rejected")
        self.assertTrue(receipt["reviewed_utc"].endswith("Z"))
        for secret in [MARKER, "Ein Beleg.", "Erfundene Eingabe", str(self.base)]:
            self.assertNotIn(secret, proof.read_text())

    def test_declared_cpu_segments_and_deadline_limits_are_distinct_from_acceptance(self):
        self.response["telemetry"] = {
            "device": "cpu",
            "sha256": hashlib.sha256(self.request.read_bytes()).hexdigest(),
            "diagnostic_only": True,
            "probe_seconds": 55,
            "probe_aggregation": "maximum of individual measured probes",
            "segments": [
                {"probe_seconds": 38, "cancelled": True},
                {"probe_seconds": 55, "complete_range": True},
            ],
        }
        for item, seconds in zip(self.entries, [179.99, 180, 185]):
            item.update(seconds=seconds, input_tokens=2, output_tokens=1)
        self.result.write_bytes(json.dumps(self.response).encode())
        review.check(self.request, self.result, self.output)
        receipt = json.loads((self.output / "evidence.json").read_bytes())
        self.assertEqual(receipt["declared_origin"], "cpu_diagnostic")
        self.assertTrue(receipt["template_digest_provided"])
        self.assertEqual(receipt["probe_deadline"], "exceeded")
        self.assertEqual(receipt["probe_aggregation"], "maximum")
        self.assertEqual(receipt["segments"], 2)
        self.assertFalse(receipt["device_verified"])
        self.assertEqual(
            [x["deadline"] for x in receipt["cases"][:4]],
            ["within", "exceeded", "exceeded", "unknown"],
        )
        sheet = (self.output / "review.txt").read_text()
        self.assertIn("CPU-Diagnose", sheet)
        self.assertIn("längste Probe", sheet)
        self.assertIn("1 innerhalb der Frist, 2 zu spät, 7 ohne verwertbare Zeitangabe", sheet)
        self.assertIn("Fachliche Freigabe offen", sheet)

    def test_a_segment_is_bound_to_its_own_cases_and_not_to_the_fastest_probe(self):
        parts = [
            {"probe_seconds": 18, "validated_cases": [], "cancelled": True},
            {
                "probe_seconds": 55,
                "validated_cases": review.IDS[:2],
                "continued_from": 0,
                "completed": 2,
                "expected_last": 10,
                "cancelled": True,
                "forced_termination": True,
                "process_stopped": True,
                "returncode": -9,
            },
            {
                "probe_seconds": 44.99,
                "validated_cases": review.IDS[2:],
                "completed": 40,
                "continued_from": 2,
                "complete_range": True,
                "expected_last": 40,
            },
        ]
        self.response["telemetry"] = {
            "device": "cpu",
            "diagnostic_only": True,
            "segments": parts,
            "probe_seconds": 55,
            "probe_aggregation": "maximum of individual measured probes",
        }
        for item, seconds in zip(self.entries, [100, 180, 179.99, 180]):
            item.update(seconds=seconds, input_tokens=2, output_tokens=1)
        self.result.write_bytes(json.dumps(self.response).encode())
        review.check(self.request, self.result, self.output)
        receipt = json.loads((self.output / "evidence.json").read_bytes())
        self.assertEqual(receipt["empty_segments"], 1)
        self.assertEqual(
            [x["probe_deadline"] for x in receipt["cases"][:4]],
            ["exceeded", "exceeded", "within", "within"],
        )
        self.assertEqual(receipt["cases"][0]["deadline"], "within")
        self.assertFalse(receipt["device_verified"])
        sheet = (self.output / "review.txt").read_text()
        self.assertIn("1 ohne abgeschlossene Fälle", sheet)
        self.assertIn("Beide Fristen eingehalten · 1 von 10", sheet)
        self.assertIn("Zugehörige Probe · 55 s · Frist überschritten", sheet)

    def test_unmapped_segments_do_not_assign_the_best_or_worst_time_to_a_case(self):
        self.response["telemetry"] = {
            "device": "cpu",
            "segments": [{"probe_seconds": 12}, {"probe_seconds": 49}],
            "probe_seconds": 49,
            "probe_aggregation": "maximum of individual measured probes",
        }
        self.result.write_bytes(json.dumps(self.response).encode())
        review.check(self.request, self.result, self.output)
        receipt = json.loads((self.output / "evidence.json").read_bytes())
        self.assertEqual(receipt["probe_deadline"], "exceeded")
        self.assertTrue(all(x["probe_deadline"] == "unknown" for x in receipt["cases"]))
        self.assertIsNone(receipt["empty_segments"])

    def test_partial_overlapping_or_conflicting_segments_are_rejected_before_review(self):
        first = {"validated_cases": review.IDS[:2]}
        rest = {"validated_cases": review.IDS[2:]}
        for parts in (
            [first],
            [first, rest, first],
            [first, rest, {}],
            [first, rest, {"validated_cases": ["K11"]}],
            [first | {"validated_cases": ["A01", "A01"]}, rest],
            [first | {"validated_cases": "A01"}, rest],
            [first | {"context": 8192}, rest],
            [first | {"context": 6144.0}, rest],
            [first | {"device": "simulation"}, rest],
            [first | {"process_stopped": False}, rest],
            [first | {"complete_range": True, "cancelled": True}, rest],
            [first | {"complete_range": True, "guard": True}, rest],
            [first | {"complete_range": True, "returncode": -9}, rest],
            [first | {"completed": 3, "continued_from": 0}, rest],
            [first | {"completed": 2, "continued_from": 1}, rest],
            [first | {"completed": 2, "continued_from": 0, "expected_last": 1}, rest],
            [
                first
                | {"completed": 2, "continued_from": 0, "expected_last": 3, "complete_range": True},
                rest,
            ],
        ):
            with self.subTest(parts=parts):
                telemetry = {"device": "cpu", "context": 6144, "segments": parts}
                self.result.write_bytes(
                    json.dumps(self.response | {"telemetry": telemetry}).encode()
                )
                self.rejected()

    def test_a_failed_overall_run_cannot_claim_completion(self):
        for failure in (
            {"cancelled": True},
            {"forced_termination": True},
            {"returncode": -9},
            {"cancelled": 0},
            {"returncode": False},
            {"engine_returncode": -9},
            {"engine_returncode": False},
            {"complete_range": False},
        ):
            for stats in (failure, {"model": failure}):
                with self.subTest(stats=stats):
                    self.result.write_bytes(
                        json.dumps(self.response | {"telemetry": stats}).encode()
                    )
                    self.rejected()

    def test_untimed_replies_still_require_space_for_the_input_and_output(self):
        self.result.write_bytes(
            json.dumps(self.response | {"telemetry": {"context": 4096}}).encode()
        )
        self.rejected()

    def test_no_device_claim_even_if_the_file_names_a_card(self):
        for i, (device, label) in enumerate(
            [
                ("simulation", "simulation"),
                ("cpu", "cpu_diagnostic"),
                ("unrelated GPU " + MARKER, "unverified"),
            ]
        ):
            folder = self.base / f"case{i}"
            self.response["telemetry"] = {"device": device}
            self.result.write_bytes(json.dumps(self.response).encode())
            review.check(self.request, self.result, folder)
            receipt = json.loads((folder / "evidence.json").read_bytes())
            self.assertEqual(receipt["declared_origin"], label)
            self.assertFalse(receipt["device_verified"])
            self.assertNotIn(MARKER, (folder / "evidence.json").read_text())
            self.assertNotIn(MARKER, (folder / "review.txt").read_text())

    def test_inconsistent_diagnostic_probe_fails_before_cargo(self):
        for meta in (
            {"diagnostic_only": 1},
            {"probe_aggregation": "maximum of individual measured probes", "probe_seconds": 1},
            {
                "device": "cpu",
                "probe_aggregation": "maximum of individual measured probes",
                "probe_seconds": 35,
                "segments": [{"probe_seconds": 45}],
            },
            {"segments": [{"probe_seconds": True}]},
            {"segments": ["private text"]},
        ):
            self.response["telemetry"] = meta
            self.result.write_bytes(json.dumps(self.response).encode())
            self.rejected()

    def test_schema_failures_name_only_the_local_case_and_publish_no_report(self):
        self.entries[25]["content"] = json.dumps({"mistake": MARKER})
        self.result.write_bytes(json.dumps(self.response).encode())
        with self.assertRaises(SystemExit) as exc:
            review.main(["check", str(self.request), str(self.result), str(self.output)])
        self.assertIn("L06", str(exc.exception))
        self.assertNotIn(MARKER, str(exc.exception))
        self.assertFalse(self.output.exists())
        self.mock.assert_not_called()

    def test_replay_route_and_unaltered_reports(self):
        async def fake_transport(folder, bodies, answers):
            self.assertEqual(bodies, self.source["input"])
            self.assertEqual(answers, self.entries)
            review.rust(folder)

        with patch.object(review, "replay_on_loopback", side_effect=fake_transport):
            review.check(self.request, self.result, self.output, loopback=True)
        proof = json.loads((self.output / "evidence.json").read_bytes())
        self.assertEqual(proof["review_path"], "loopback")
        self.assertFalse(proof["device_verified"])
        self.assertEqual(json.loads((self.output / "reports.json").read_bytes()), self.rows)

    def test_mixed_edits_make_the_omission_visible_without_leaking_its_content(self):
        self.rows[21]["checked"] = {"report": "Artikel erfasst.", "omitted_edits": 1}
        self.entries[21]["content"] = json.dumps(
            {"edits": [{"rewrite": "Artikel erfasst."}, {"rewrite": MARKER}]}
        )
        sheet = review.worksheet(self.rows, self.entries, None).decode()
        self.assertIn("1 von 2 Vorschlägen ausgelassen", sheet)
        self.assertNotIn(MARKER, sheet)
        for count in [-1, True, 0, 2, 3]:
            self.rows[21]["checked"]["omitted_edits"] = count
            with self.assertRaises(ValueError):
                review.worksheet(self.rows, self.entries, None)

    def test_original_shortening_is_reported_separately_and_cannot_exceed_kept_edits(self):
        item = self.rows[20]["checked"] = {
            "report": "Artikel erfasst.",
            "shortened_edits": 1,
            "omitted_edits": 1,
        }
        self.entries[20]["content"] = json.dumps(
            {"edits": [{"rewrite": "Erfasste Artikel."}, {"rewrite": MARKER}]}
        )
        sheet = review.worksheet(self.rows, self.entries, None).decode()
        self.assertIn("Aus dem Original lokal gekürzt · 1", sheet)
        self.assertIn("1 von 2 Vorschlägen ausgelassen", sheet)
        self.assertNotIn(MARKER, sheet)
        receipt = json.loads(
            review.proof(
                self.source, self.entries, {}, self.rows, None, {}, review.reviewer(), False
            )
        )
        self.assertEqual(receipt["cases"][20]["shortened_edits"], 1)
        self.assertEqual(receipt["cases"][20]["omitted_edits"], 1)
        for count in [-1, True, 0, 2, 3]:
            item["shortened_edits"] = count
            with self.assertRaises(ValueError):
                review.worksheet(self.rows, self.entries, None)
        del item["omitted_edits"]
        item["shortened_edits"] = 2
        sheet = review.worksheet(self.rows, self.entries, None).decode()
        self.assertIn("Aus dem Original lokal gekürzt · 2", sheet)
        del item["report"]
        item["rejected"] = "Keine Vorschläge."
        with self.assertRaises(ValueError):
            review.worksheet(self.rows, self.entries, None)

    def test_result_to_rust_binds_order_as_well_as_request_values(self):
        previous = self.mock.side_effect

        def verify(command, **options):
            folder = Path(options["env"]["JOBFINDER_FICTIONAL_GLIMMER"])
            actual = json.loads((folder / "result.json").read_bytes())
            expected = hashlib.sha256(review.service._encode(self.source["input"])).hexdigest()
            self.assertEqual(actual["ordered_input_sha256"], expected)
            previous(command, **options)

        self.mock.side_effect = verify
        review.check(self.request, self.result, self.output)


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
