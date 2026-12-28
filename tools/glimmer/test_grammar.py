"""Offline guard tests. No XGrammar, model files or Rust build needed."""

import contextlib
import io
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import Mock, patch

import check_grammar as grammar
import service
from test_service import closed, request


def example(cv=None, edit=False):
    string = {"type": "string"}
    categories = ["company", "task", "requirement", "question"]
    if cv:
        categories.extend(["match", "gap"])
    item = closed(
        category=string | {"enum": categories},
        statement=string,
        job_quote=string,
        cv_quote={"type": ["string", "null"]},
    )
    field, name = "hints", "job_hints"
    if edit:
        field, name = "edits", "tailored_cv"
        item = closed(cv_quote=string, job_quote=string, rewrite=string)
    text = service._encode({"job": "Briefe sortieren", "cv": cv}).decode()
    return request(text, name, closed(**{field: {"type": "array", "items": item}}))


def batch(first):
    return service._encode(
        {
            "version": 1,
            "project": "jobfainder",
            "request_id": "dca39405-595b-4d03-89db-4be3178bf7db",
            "task": "glimmer_text_batch",
            "input": [first, example("Post"), example("Post", edit=True)] + [example()] * 37,
        }
    )


class GrammarTest(unittest.TestCase):
    def test_examples_are_distinct_and_pass_response_validation(self):
        examples, _ = grammar.cases(batch(example()))
        self.assertEqual(len(examples), 44)
        schemas = set()
        for body, answer in examples:
            schema = service._validate(body)["schema"]
            service._reply(service._encode(answer).decode(), schema)
            schemas.add(service._encode(schema))
        self.assertEqual(len(schemas), 7)
        self.assertIsNone(examples[0][1]["hints"][0]["cv_quote"])
        self.assertEqual(examples[1][1]["hints"][0]["category"], "match")

    def test_unexpected_schema_and_wrong_cv_permissions_fail_before_loading(self):
        swapped = example("Post")
        swapped["messages"] = example()["messages"]
        changed = example()
        changed["response_format"]["json_schema"]["schema"] = closed(other={"type": "boolean"})
        for body in (changed, swapped, example(edit=True)):
            service._validate(body)
            with self.assertRaises(ValueError):
                grammar.cases(batch(body))

    def test_missing_format_rejected(self):
        data = grammar.review.parse(batch(example()))
        data["input"][2] = example()
        with self.assertRaises(ValueError):
            grammar.cases(service._encode(data))

    def test_mismatched_response_stops_before_loading(self):
        response = {
            "version": 1,
            "project": "jobfainder",
            "request_id": "1871ab8d-81ab-40f8-824d-a7279b073e0a",
            "status": "ok",
            "result": [],
        }
        with (
            patch.object(
                grammar.review, "read", side_effect=[batch(example()), service._encode(response)]
            ),
            patch.object(grammar, "load_tokenizer") as load,
            self.assertRaises(ValueError),
        ):
            grammar.check(Path("request.json"), Path("tokenizer"), Path("result.json"))
        load.assert_not_called()

    def test_declared_context_and_measured_input_tokens_match_the_canonical_template(self):
        raw = batch(example())
        examples, _ = grammar.cases(raw)
        request_data = grammar.review.request_data(raw)
        response = {key: request_data[key] for key in ("project", "version", "request_id")}
        tokenizer = Mock()
        tokenizer.apply_chat_template.return_value = "Vorlage<|start|>assistant"
        tokenizer.encode.return_value = [200000] + [4] * 565
        answers = [
            {
                "index": i,
                "finish_reason": "stop",
                "content": service._encode(reply).decode(),
                "seconds": 1.0,
                "input_tokens": 566,
                "output_tokens": 5,
            }
            for i, (_, reply) in enumerate(examples[:40])
        ]
        for context, declared, probe_tokens, valid in (
            (4662, 566, 566, True),
            (6144, 565, 566, False),
            (4097, 1, 566, False),
            (6144, 566, 565, False),
            (4097, None, 566, False),
        ):
            results = [dict(item, input_tokens=declared) for item in answers]
            if declared is None:
                for item in results:
                    for key in ("input_tokens", "output_tokens", "seconds"):
                        item.pop(key)
            meta = {"model": {"context": context, "probe_input_tokens": probe_tokens}}
            packet = response | {"telemetry": meta, "status": "ok", "result": results}
            with (
                self.subTest(context=context, declared=declared, probe_tokens=probe_tokens),
                patch.object(grammar.review, "read", side_effect=[raw, service._encode(packet)]),
                patch.object(
                    grammar, "load_tokenizer", return_value=(tokenizer, 100, [200001, 200008])
                ),
                patch.object(grammar, "version", side_effect=["0.2.9", "5.27.0"]),
                patch.object(grammar, "json_vocabulary"),
                patch.object(grammar, "replay"),
                patch.object(grammar, "accepts", return_value=True),
                patch.dict("sys.modules", {"xgrammar": Mock()}),
            ):
                if valid:
                    self.assertEqual(grammar.check(None, None, True), ([566] * 40, 40, 0))
                else:
                    with self.assertRaises((ValueError, grammar.inference.InferenceError)):
                        grammar.check(None, None, True)

    def test_diagnostic_preserves_values_and_does_not_count_as_success(self):
        body = example(edit=True, cv="Post")
        schema = service._validate(body)["schema"]
        row = {"rewrite": "Büro", "job_quote": "Briefe", "cv_quote": "Post"}
        data = {"edits": [row, row | {"cv_quote": "Ablage"}]}
        text = grammar.reordered(service._encode(data).decode(), schema)
        result = service._parse(text, ValueError())
        self.assertEqual(result, data)
        self.assertEqual(list(result["edits"][0]), ["cv_quote", "job_quote", "rewrite"])
        with (
            patch.object(grammar, "check", return_value=([10] * 40, 0, 40)),
            contextlib.redirect_stdout(io.StringIO()),
            self.assertRaises(SystemExit),
        ):
            grammar.main(
                ["--request", "request.json", "--tokenizer", "local", "--result", "result.json"]
            )

    def test_unsafe_schema_does_not_reach_compiler_or_logs(self):
        body = example()
        body["response_format"]["json_schema"]["schema"] = {"$ref": "privat"}
        output = io.StringIO()
        with (
            patch.object(grammar.review, "read", return_value=batch(body)),
            patch.object(grammar, "load_tokenizer") as load,
            contextlib.redirect_stderr(output),
            contextlib.redirect_stdout(output),
            self.assertRaises(SystemExit) as error,
        ):
            grammar.main(["--request", "privat", "--tokenizer", "privat"])
        load.assert_not_called()
        self.assertNotIn("privat", str(error.exception) + output.getvalue())

    def test_bad_checksums_rejected_before_transformers(self):
        with tempfile.TemporaryDirectory() as tmp:
            for name in grammar.FILES:
                (Path(tmp) / name).write_bytes(b"invalid")
            with self.assertRaises(ValueError):
                grammar.load_tokenizer(Path(tmp))

    def test_vocabulary_keeps_positions_and_excludes_special_and_out_of_range(self):
        tokenizer = Mock()
        tokenizer.added_tokens_decoder = {
            1: SimpleNamespace(special=True),
            2: SimpleNamespace(special=False),
        }
        tokenizer.get_vocab.return_value = {"x": 0, "stop": 1, "z": 2, "outside": 4}
        xgr = Mock()
        grammar.json_vocabulary(xgr, tokenizer, 4)
        info = xgr.TokenizerInfo
        info.from_huggingface.assert_called_once_with(tokenizer, vocab_size=4)
        info.from_vocab_and_metadata.assert_called_once_with(
            ["x", "", "z", ""], info.from_huggingface.return_value.dump_metadata.return_value
        )

    def test_replay_requires_completion_stop_and_actual_rejection(self):
        tokenizer = Mock()
        tokenizer.encode.side_effect = lambda text, **kwargs: [1, 2] if "ok" in text else [3]
        for failure in ("none", "incomplete", "stop", "wrong"):
            xgr = Mock()
            matcher = xgr.GrammarMatcher.return_value
            matcher.is_completed.return_value = failure != "incomplete"
            matcher.is_terminated.side_effect = [False, True]
            blocked = {"none": 3, "stop": 4}.get(failure)
            matcher.accept_token.side_effect = lambda token, blocked=blocked: token != blocked
            args = xgr, None, tokenizer, {"ok": True}, 64, [4]
            if failure == "none":
                grammar.replay(*args)
            else:
                with self.assertRaises(ValueError):
                    grammar.replay(*args)
