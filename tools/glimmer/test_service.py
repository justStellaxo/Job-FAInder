"""Loopback tests with fake generation only."""

import asyncio
import io
import json
import secrets
import unittest
from unittest.mock import patch
from uuid import uuid4

import serve
import service
from aiohttp.test_utils import TestClient, TestServer

CHAT = "/v1/chat/completions"
OK = '{"ok":true}'


def closed(**fields):
    return {
        "type": "object",
        "properties": fields,
        "required": list(fields),
        "additionalProperties": False,
    }


def request(text="Prüfung", name="probe", schema=None):
    return {
        "model": "glimmer-local",
        "n": 1,
        "temperature": 0,
        "stream": False,
        "max_tokens": 64 if name == "probe" else 4096,
        "messages": [
            {"role": "system", "content": "Antworte als JSON."},
            {"role": "user", "content": text},
        ],
        "response_format": {
            "type": "json_schema",
            "json_schema": {
                "name": name,
                "strict": True,
                "schema": schema or closed(ok={"type": "boolean"}),
            },
        },
    }


def jobfinder_probe():
    body = request("Verbindungstest: Setze ok auf true.")
    body["messages"][0]["content"] = "Antworte nur im vorgegebenen Format."
    return body


class ServiceTest(unittest.IsolatedAsyncioTestCase):
    async def asyncSetUp(self):
        self.tokens = {p: secrets.token_hex(24) for p in service.PROJECTS}
        self.calls = []
        self.answer = OK
        self.started, self.release, self.cleaned = (asyncio.Event() for _ in range(3))

        async def generate(body):
            text = body["messages"][-1]["content"]
            self.calls.append(text)
            if text == "block":
                self.started.set()
                try:
                    await self.release.wait()
                finally:
                    self.cleaned.set()
            if isinstance(self.answer, Exception):
                raise self.answer
            return self.answer

        self.stop = asyncio.Event()
        app = service.application(self.tokens, generate, stop=self.stop)
        self.client = TestClient(TestServer(app, host="127.0.0.1"))
        self.addAsyncCleanup(self.client.close)
        await self.client.server.start_server(access_log=None)
        self.session = None
        async with await self.post(jobfinder_probe()) as result:
            self.session = result.headers["X-Glimmer-Session"]
        self.calls.clear()

    def headers(self, project="jobfainder"):
        headers = {
            "X-Request-ID": str(uuid4()),
            "X-Project": project,
            "Authorization": "Bearer " + self.tokens[project],
        }
        if project == "jobfainder" and self.session:
            headers["X-Glimmer-Session"] = self.session
        return headers

    async def post(self, body=None, project="jobfainder", headers=None):
        return await self.client.post(
            CHAT, headers=headers or self.headers(project), json=body or request(), timeout=3
        )

    async def error(self, reply, status, code):
        self.assertEqual(reply.status, status)
        self.assertEqual(await reply.json(), {"error": {"code": code}})

    async def test_probe_and_metadata(self):
        headers = self.headers()
        result = await self.post(headers=headers)
        self.assertEqual(result.status, 200)
        self.assertEqual(result.headers.getall("X-Request-ID"), [headers["X-Request-ID"]])
        self.assertEqual(result.headers["Cache-Control"], "no-store")
        self.assertEqual(
            await result.json(),
            {
                "model": "glimmer-local",
                "choices": [
                    {
                        "message": {"role": "assistant", "content": OK},
                        "index": 0,
                        "finish_reason": "stop",
                    }
                ],
            },
        )
        models = await self.client.get("/v1/models", headers=self.headers("kitbash"))
        (model,) = (await models.json())["data"]
        self.assertEqual(model["id"], "glimmer-local")
        self.assertEqual(model["architecture"]["input_modalities"], ["text"])
        caps = await self.client.get("/v1/capabilities", headers=self.headers("wowvoice"))
        info = await caps.json()
        self.assertEqual(info["max_model_len"], 32768)
        self.assertFalse(info["streaming"] or info["tools"])
        self.assertEqual(self.calls, ["Prüfung"])

    async def test_project_profile_and_session_are_returned_by_the_same_probe(self):
        heads = self.headers()
        heads.pop("X-Glimmer-Session", None)
        first = await self.post(jobfinder_probe(), headers=heads)
        profile = first.headers.getall("X-Glimmer-Profile", [])
        self.assertEqual(len(profile), 1)
        self.assertIn("meta-models/Muse-Glimmer-1.5-30B-NVFP4@", profile[0])
        self.assertIn("kv=nvfp4_swa_fp8;dflash=15;text-json=1", profile[0])
        self.assertEqual(first.headers.getall("X-Glimmer-Context"), ["32768"])
        session = first.headers["X-Glimmer-Session"]
        self.assertRegex(session, service.UUID4)
        other = await self.post(project="kitbash")
        self.assertNotEqual(other.headers["X-Glimmer-Session"], session)
        info = await (await self.client.get("/v1/capabilities", headers=self.headers())).json()
        self.assertEqual(info["profile"], profile[0])
        self.assertEqual(info["model_id"], service.CHECKPOINT)
        self.assertEqual(info["max_model_len"], 32768)
        self.assertNotIn(session, json.dumps(info))
        self.assertEqual(self.calls, ["Verbindungstest: Setze ok auf true.", "Prüfung"])

    async def test_jobfainder_rejects_missing_stale_or_other_project_sessions_before_inference(
        self,
    ):
        other = await self.post(project="wowvoice")
        heads = self.headers()
        heads.pop("X-Glimmer-Session", None)
        body = request("Ausschließlich erfundene Daten", name="job_hints")
        await self.error(await self.post(body, headers=heads), 409, "session_changed")
        for bad in [str(uuid4()), other.headers["X-Glimmer-Session"]]:
            wrong = self.headers() | {"X-Glimmer-Session": bad}
            await self.error(await self.post(body, headers=wrong), 409, "session_changed")
        repeated = list(self.headers().items()) + [("X-Glimmer-Session", self.session)]
        await self.error(await self.post(body, headers=repeated), 409, "session_changed")
        self.assertEqual(self.calls, ["Prüfung"])
        valid = await self.post(body)
        self.assertEqual(valid.status, 200)
        self.assertEqual(valid.headers["X-Glimmer-Session"], self.session)

    async def test_duplicated_id_in_separate_projects_cancels_only_its_own_ticket(self):
        headers = self.headers()
        first = await self.start_blocked(headers)
        next_headers = self.headers("kitbash")
        next_headers["X-Request-ID"] = headers["X-Request-ID"]
        second = asyncio.create_task(self.post(request("nächste"), headers=next_headers))
        await asyncio.sleep(0.02)
        self.assertEqual(self.calls, ["block"])
        first.cancel()
        with self.assertRaises(asyncio.CancelledError):
            await first
        await asyncio.wait_for(self.cleaned.wait(), 2)
        result = await second
        self.assertEqual(result.status, 200)
        self.assertEqual(result.headers["X-Request-ID"], headers["X-Request-ID"])
        self.assertEqual(self.calls, ["block", "nächste"])

    async def test_session_deadline_leaves_time_for_an_accepted_request_to_finish(self):
        calls = []

        async def generate(body):
            calls.append(body["max_tokens"])
            return OK

        for remaining, status in [(10, 429), (90, 200)]:
            deadline = asyncio.get_running_loop().time() + remaining
            app = service.application(self.tokens, generate, deadline=deadline)
            async with TestClient(TestServer(app, host="127.0.0.1")) as client:
                headers = self.headers("kitbash")
                reply = await client.post(CHAT, headers=headers, json=request())
                self.assertEqual(reply.status, status)
                if status == 429:
                    await self.error(reply, 429, "session_ending")
                headers = self.headers("kitbash")
                reply = await client.post(CHAT, headers=headers, json=request(name="detail"))
                await self.error(reply, 429, "session_ending")
        self.assertEqual(calls, [64])

    async def test_shared_readiness_probe_leaves_time_for_text_for_every_project(self):
        calls = []

        async def generate(body):
            calls.append(body["max_tokens"])
            return OK

        for remaining in (90, 200):
            deadline = asyncio.get_running_loop().time() + remaining
            app = service.application(self.tokens, generate, deadline=deadline)
            async with TestClient(TestServer(app, host="127.0.0.1")) as client:
                for project in service.PROJECTS:
                    headers = self.headers(project)
                    headers.pop(service.SESSION, None)
                    reply = await client.post(CHAT, headers=headers, json=jobfinder_probe())
                    await self.error(reply, 429, "session_ending")
                headers = self.headers("kitbash")
                reply = await client.post(CHAT, headers=headers, json=request(name="detail"))
                if remaining > service.MIN_TEXT_SECONDS:
                    self.assertEqual(reply.status, 200)
                else:
                    await self.error(reply, 429, "session_ending")
        self.assertEqual(calls, [4096])

    async def test_only_the_fixed_probe_can_reach_jobfinder_without_a_session(self):
        for changed in ("text", "system", "budget", "schema"):
            body = jobfinder_probe()
            if changed == "text":
                body["messages"][1]["content"] = "Fiktiver Bewerber"
            elif changed == "system":
                body["messages"][0]["content"] = "Andere Anweisung"
            elif changed == "budget":
                body["max_tokens"] = 4096
            else:
                body["response_format"]["json_schema"]["schema"] = closed(other={"type": "boolean"})
            headers = self.headers()
            del headers["X-Glimmer-Session"]
            await self.error(await self.post(body, headers=headers), 409, "session_changed")
        self.assertEqual(self.calls, [])
        self.assertEqual((await self.post(jobfinder_probe())).status, 200)

    async def test_jobfinder_does_not_verify_a_service_too_close_to_its_end_for_text(self):
        async def never(_):
            self.fail("too late for a complete session")

        deadline = asyncio.get_running_loop().time() + 210
        app = service.application(self.tokens, never, deadline=deadline)
        async with TestClient(TestServer(app, host="127.0.0.1")) as client:
            headers = self.headers()
            del headers["X-Glimmer-Session"]
            reply = await client.post(CHAT, headers=headers, json=jobfinder_probe())
            await self.error(reply, 429, "session_ending")

    def test_short_or_ambiguous_launch_fails_before_asking_for_a_secret(self):
        for args in (
            ["--minutes", "3"],
            ["--minutes", "61"],
            ["--project", "kitbash", "--minutes", "1"],
            ["--project", "wowvoice", "--minutes", "3"],
            ["--project", "kitbash", "--project", "wowvoice", "--minutes", "2"],
            ["--project", "jobfainder", "--project", "wowvoice", "--long-context"],
        ):
            with (
                patch("sys.argv", ["serve.py", *args]),
                patch("sys.stderr", new_callable=io.StringIO),
                patch.object(serve, "credentials", side_effect=AssertionError) as ask,
                self.assertRaises(SystemExit) as failure,
            ):
                serve.main()
            self.assertEqual(failure.exception.code, 2)
            ask.assert_not_called()

    async def test_no_shared_tokens_or_cloud_keys(self):
        for invalid in ("", "sk-fake", "sk-" + "x" * 30, "short", "a\nb", "ä", " "):
            with self.assertRaises(ValueError):
                service.application({"jobfainder": invalid}, None)
        with self.assertRaises(ValueError):
            service.application(dict.fromkeys(service.PROJECTS, secrets.token_hex()), None)

    async def test_project_isolation_duplicate_headers_and_proxy_rejection(self):
        headers = self.headers()
        for change in ({"X-Project": "kitbash"}, {"Authorization": "Bearer fake"}):
            await self.error(await self.post(headers=headers | change), 401, "unauthorized")
        for key in ("Authorization", "X-Project", "X-Request-ID"):
            # aiohttp's client coalesces duplicates spelled in different cases.
            values = [*headers.items(), (key, headers[key])]
            self.assertEqual(
                (await self.post(headers=values)).status, 400 if key == "X-Request-ID" else 401
            )
        invalid = headers | {"X-Request-ID": "not-a-uuid"}
        reply = await self.post(headers=invalid)
        self.assertNotIn("X-Request-ID", reply.headers)
        await self.error(reply, 400, "invalid_request")
        for field in ("Host", "X-Forwarded-For", "Origin", "Forwarded"):
            await self.error(
                await self.post(headers=headers | {field: "invalid"}), 403, "forbidden"
            )
        await self.error(await self.client.get("/v1/models"), 401, "unauthorized")
        self.assertFalse(self.calls)

    async def test_text_only_no_fallback(self):
        for change in (
            {"stream": True},
            {"temperature": False},
            {"n": True},
            {"tools": []},
            {"model": "unknown"},
            {"store": False},
            {"messages": [{"role": "user", "content": [{"type": "image_url"}]}]},
        ):
            await self.error(await self.post(request() | change), 422, "unsupported_capability")
        await self.error(
            await self.post(request() | {"max_tokens": 32768}), 413, "context_length_exceeded"
        )
        headers = self.headers() | {"Content-Type": "application/json"}
        for raw in ('{"model":1,"model":2}', '{"x":NaN}', '{"x":1e999}', b"\xff"):
            await self.error(
                await self.client.post(CHAT, headers=headers, data=raw), 400, "invalid_request"
            )
        self.assertFalse(self.calls)

    async def test_reject_unsafe_and_open_schemas(self):
        obj = closed(ok={"type": "boolean"})
        for schema in (
            obj | {"additionalProperties": True},
            obj | {"required": []},
            obj | {"$id": "invalid"},
            closed(ok={"$ref": "invalid"}),
            closed(x={"type": "string", "format": "uri"}),
            closed(image_url={"type": "string"}),
            closed(script={"type": "string"}),
            closed(x={"type": "array", "items": {"type": "object"}}),
            closed(x={"type": "string", "enum": ["<script>"]}),
            closed(**{"invalid://field": {"type": "boolean"}}),
        ):
            await self.error(await self.post(request(schema=schema)), 422, "unsupported_schema")
        self.assertFalse(self.calls)

    async def test_shared_detail_contract_accepts_user_text_only(self):
        body = request(
            name="detail",
            schema=closed(picture={"type": "integer"}, visible={"type": ["boolean", "null"]}),
        )
        del body["temperature"]
        del body["messages"][0]
        self.answer = '{"picture":501,"visible":null}'
        self.assertEqual((await self.post(body, "kitbash")).status, 200)

    async def test_shared_speech_schema_checks_minimums_and_confidence_after_generation(self):
        string = {"type": "string"}
        item = closed(before=string, after=string, reason=string)
        schema = closed(
            spoken_text=string | {"minLength": 1},
            delivery_labels={"type": "array", "items": string},
            changes={"type": "array", "items": item},
            confidence={"type": "number", "minimum": 0.0, "maximum": 1.0},
            evidence={"type": "array", "minItems": 1, "items": string},
        )
        body = request("Lies zwei Farben vor.", name="speech_revision_proposal", schema=schema)
        body["max_tokens"] = 512
        reply = {
            "spoken_text": "Rot und Blau.",
            "delivery_labels": [],
            "changes": [{"before": "und", "after": "und", "reason": "unverändert"}],
            "confidence": 0.85,
            "evidence": ["Zwei Farben"],
        }
        self.answer = json.dumps(reply)
        self.assertEqual((await self.post(body, "wowvoice")).status, 200)
        for modification in (
            {"spoken_text": ""},
            {"evidence": []},
            {"confidence": -0.1},
            {"confidence": 1.01},
            {"confidence": True},
            {"changes": [{"before": "Rot"}]},
        ):
            self.answer = json.dumps(reply | modification)
            await self.error(await self.post(body, "wowvoice"), 502, "invalid_response")

    async def test_only_bounded_numeric_and_size_constraints_reach_the_worker(self):
        for option in (
            {"type": "number", "minimum": True, "maximum": 1.0},
            {"type": "number", "minimum": 1.5, "maximum": 0.5},
            {"type": "number", "exclusiveMinimum": 0.0},
            {"type": "string", "minLength": True},
            {"type": "string", "minLength": 1000000000},
            {"type": "array", "minItems": -1, "items": {"type": "string"}},
            {"type": "array", "minItems": 1000000000, "items": {"type": "string"}},
            {"type": "array", "minItems": 1, "items": {"$ref": "unsafe"}},
        ):
            await self.error(
                await self.post(request(schema=closed(x=option))), 422, "unsupported_schema"
            )
        self.assertFalse(self.calls)

    async def test_hints_nullable_and_enum(self):
        string = {"type": "string"}
        item = closed(
            category=string | {"enum": ["requirement", "gap"]},
            statement=string,
            job_quote=string,
            cv_quote={"type": ["string", "null"]},
        )
        body = request(name="job_hints", schema=closed(hints={"type": "array", "items": item}))
        hint = {"category": "gap", "statement": "Kein Beleg.", "job_quote": "C++", "cv_quote": None}
        self.answer = json.dumps({"hints": [hint]})
        self.assertEqual((await self.post(body)).status, 200)
        for change in ({"category": "unexpected"}, {"cv_quote": 1}, {"extra": True}):
            self.answer = json.dumps({"hints": [hint | change]})
            await self.error(await self.post(body), 502, "invalid_response")
        del hint["cv_quote"]
        self.answer = json.dumps({"hints": [hint]})
        await self.error(await self.post(body), 502, "invalid_response")

    async def test_bad_output_and_backend_errors_are_private(self):
        for bad in (
            '{"ok":false,"ok":true}',
            "[]",
            '{"ok":1}',
            '{"ok":true,"x":1}',
            '{"ok":true} trailing',
            '{"ok":NaN}',
            None,
        ):
            self.answer = bad
            await self.error(await self.post(), 502, "invalid_response")
        for error, status, code in (
            (ValueError("private"), 503, "model_unavailable"),
            (service.Failure(413, "context_length_exceeded"), 413, "context_length_exceeded"),
            (service.Failure(503, "private"), 503, "model_unavailable"),
        ):
            self.answer = error
            await self.error(await self.post(), status, code)

    async def test_limit_counts_serialized_response_with_envelope(self):
        body = request(schema=closed(text={"type": "string"}))
        self.answer = json.dumps({"text": "ä" * 470}, ensure_ascii=False)
        with patch.object(service, "LIMIT", 1024):
            self.assertLess(len(self.answer.encode()), service.LIMIT)
            await self.error(await self.post(body), 502, "invalid_response")
        too_big = io.BytesIO(json.dumps(request(text="a" * service.LIMIT)).encode())
        headers = self.headers() | {"Content-Type": "application/json"}
        await self.error(
            await self.client.post(CHAT, headers=headers, data=too_big),
            413,
            "context_length_exceeded",
        )

    async def start_blocked(self, headers=None):
        task = asyncio.create_task(self.post(request("block"), headers=headers))
        await asyncio.wait_for(self.started.wait(), 2)
        return task

    async def queued(self, project, name):
        # Validation and queue admission have no intervening await.
        ready = asyncio.Event()
        validate = service._validate

        def observed(body, context):
            spec = validate(body, context)
            ready.set()
            return spec

        with patch.object(service, "_validate", observed):
            task = asyncio.create_task(self.post(request(name), project))
            await asyncio.wait_for(ready.wait(), 2)
        return task

    async def test_duplicate_and_full_project_are_rejected_before_body_read(self):
        headers = self.headers()
        active = await self.start_blocked(headers)
        try:
            with patch.object(service.web.Request, "read", side_effect=AssertionError) as read:
                await self.error(await self.post(headers=headers), 429, "busy")
                read.assert_not_called()
            queued = await self.queued("kitbash", "one")
            with patch.object(service.web.Request, "read", side_effect=AssertionError) as read:
                await self.error(await self.post(project="kitbash"), 429, "busy")
                read.assert_not_called()
        finally:
            self.release.set()
            await active
        self.assertEqual((await queued).status, 200)
        self.assertEqual(self.calls, ["block", "one"])

    async def test_ending_service_can_finish_one_text_but_cannot_announce_readiness(self):
        async def answer(body):
            if body["max_tokens"] != 64:
                self.stop.set()
            return OK

        app = service.application(
            self.tokens, answer, deadline=asyncio.get_running_loop().time() + 600, stop=self.stop
        )
        async with TestClient(TestServer(app, host="127.0.0.1")) as client:
            headers = self.headers()
            headers.pop(service.SESSION)
            probe = await client.post(CHAT, headers=headers, json=jobfinder_probe())
            self.assertNotIn("X-Glimmer-Closing", probe.headers)
            headers[service.SESSION] = probe.headers[service.SESSION]
            text = await client.post(CHAT, headers=headers, json=request(name="analysis"))
            self.assertEqual(text.status, 200)
            self.assertEqual(text.headers.get("X-Glimmer-Closing"), "1")
            self.assertEqual(text.headers[service.SESSION], headers[service.SESSION])
            self.assertEqual((await text.json())["choices"][0]["message"]["content"], OK)
            new = await client.post(CHAT, headers=headers, json=request(name="analysis"))
            await self.error(new, 503, "model_unavailable")

    async def test_one_waiter_per_project_and_fifo(self):
        headers = self.headers()
        active = await self.start_blocked(headers)
        await self.error(await self.post(headers=headers), 429, "busy")
        one = await self.queued("kitbash", "one")
        two = await self.queued("jobfainder", "two")
        await self.error(await self.post(project="kitbash"), 429, "busy")
        self.assertEqual(self.calls, ["block"])
        self.release.set()
        for reply in await asyncio.gather(active, one, two):
            self.assertEqual(reply.status, 200)
        self.assertEqual(self.calls, ["block", "one", "two"])

    async def test_deadline_includes_queue_and_frees_slot(self):
        active = await self.start_blocked()
        with patch.object(service, "PROBE_SECONDS", 0.03):
            await self.error(await self.post(project="kitbash"), 504, "timeout")
        self.assertFalse(self.cleaned.is_set())
        next_task = await self.queued("kitbash", "next")
        self.release.set()
        self.assertEqual((await active).status, 200)
        self.assertEqual((await next_task).status, 200)
        self.assertEqual(self.calls, ["block", "next"])

    async def test_timeout_cleans_up_active_job_and_releases_slot(self):
        with patch.object(service, "TEXT_SECONDS", 0.03):
            await self.error(await self.post(request("block")), 504, "timeout")
        self.assertTrue(self.cleaned.is_set())
        self.assertEqual((await self.post(project="kitbash")).status, 200)

    async def test_disconnect_cancels_only_own_work(self):
        active = await self.start_blocked()
        waiting = await self.queued("kitbash", "removed")
        waiting.cancel()
        with self.assertRaises(asyncio.CancelledError):
            await waiting
        next_task = await self.queued("wowvoice", "next")
        self.assertFalse(self.cleaned.is_set())
        active.cancel()
        with self.assertRaises(asyncio.CancelledError):
            await active
        await asyncio.wait_for(self.cleaned.wait(), 2)
        self.assertEqual((await next_task).status, 200)
        self.assertEqual(self.calls, ["block", "next"])

    async def test_partner_probes_bind_each_project_to_its_own_session(self):
        for project in ("kitbash", "wowvoice"):
            probe = await self.post(jobfinder_probe(), project)
            self.assertEqual(probe.status, 200)
            session = probe.headers[service.SESSION]
            self.assertNotEqual(session, self.session)
            stale = self.headers(project) | {service.SESSION: self.session}
            body = request("Freigegebener Text", name="detail")
            await self.error(await self.post(body, headers=stale), 409, "session_changed")
            valid = self.headers(project) | {service.SESSION: session}
            reply = await self.post(body, headers=valid)
            self.assertEqual(reply.status, 200)
            self.assertEqual(reply.headers[service.SESSION], session)
            self.assertEqual(reply.headers["X-Request-ID"], valid["X-Request-ID"])
        self.assertEqual(
            self.calls, ["Verbindungstest: Setze ok auf true.", "Freigegebener Text"] * 2
        )

    async def test_partner_casting_example_supports_greedy_defaults_and_validates_evidence(self):
        from check_grammar import extra_examples

        name, schema, answer, budget = next(
            row for row in extra_examples() if row[0] == "casting_brief"
        )
        body = request("Eine erwachsene Stimme, ruhiges Tempo.", name, schema)
        body.update(temperature=0.0, top_p=1.0, max_tokens=budget)
        self.answer = json.dumps(answer)
        result = await self.post(body, "wowvoice")
        self.assertEqual(result.status, 200)
        for option in ({"seed": 1}, {"top_p": True}, {"top_p": 0.9}, {"temperature": 0.2}):
            await self.error(
                await self.post(body | option, "wowvoice"), 422, "unsupported_capability"
            )
        self.assertEqual(len(self.calls), 1)
        for change in ({"confidence": 1.01}, {"evidence": []}, {"extra": True}, {"pitch": ""}):
            self.answer = json.dumps(answer | change)
            await self.error(await self.post(body, "wowvoice"), 502, "invalid_response")

    async def test_capabilities_announce_admission_limits_without_user_data(self):
        async def never(_):
            self.fail("Capabilities must not start generation")

        app = service.application(
            self.tokens, never, deadline=asyncio.get_running_loop().time() + 200
        )
        async with TestClient(TestServer(app, host="127.0.0.1")) as client:
            for project in service.PROJECTS:
                headers = self.headers(project)
                result = await client.get("/v1/capabilities", headers=headers)
                info = await result.json()
                self.assertEqual(result.headers["X-Request-ID"], headers["X-Request-ID"])
                self.assertEqual(info["session_required"], project == "jobfainder")
                self.assertEqual(info["minimum_remaining_seconds"], {"probe": 228, "text": 183})
                self.assertEqual(info["sampling"], {"temperature": 0, "top_p": 1.0})
                self.assertTrue(0 < info["remaining_seconds"] <= 200)
                for secret in [self.session, *self.tokens.values()]:
                    self.assertNotIn(secret, json.dumps(info))

    async def test_every_project_allows_a_probe_and_text_with_four_minutes_left(self):
        async def answer(_):
            return OK

        app = service.application(
            self.tokens, answer, deadline=asyncio.get_running_loop().time() + 240
        )
        async with TestClient(TestServer(app, host="127.0.0.1")) as client:
            for project in service.PROJECTS:
                headers = self.headers(project)
                headers.pop(service.SESSION, None)
                probe = await client.post(CHAT, headers=headers, json=jobfinder_probe())
                self.assertEqual(probe.status, 200)
                headers = self.headers(project) | {service.SESSION: probe.headers[service.SESSION]}
                text = await client.post(CHAT, headers=headers, json=request(name="detail"))
                self.assertEqual(text.status, 200)

    async def test_sessionless_jobfinder_probe_deadline_covers_receiving_the_body(self):
        interrupted = asyncio.Event()

        async def slow_body():
            try:
                await asyncio.sleep(0.15)
            except asyncio.CancelledError:
                interrupted.set()
                raise
            return json.dumps(jobfinder_probe()).encode()

        headers = self.headers()
        headers.pop(service.SESSION)
        with (
            patch.object(service, "PROBE_SECONDS", 0.03),
            patch.object(service.web.Request, "read", side_effect=slow_body),
        ):
            await self.error(await self.post(jobfinder_probe(), headers=headers), 504, "timeout")
        self.assertTrue(interrupted.is_set())
        self.assertEqual(self.calls, [])

    async def test_jobfinder_deadline_is_known_before_reading_any_private_body(self):
        async def never(_):
            self.fail("no generation expected")

        now = asyncio.get_running_loop().time
        with patch.object(service, "uuid4", return_value=self.session):
            app = service.application(
                {"jobfainder": self.tokens["jobfainder"]}, never, deadline=now() + 100
            )
        async with TestClient(TestServer(app, host="127.0.0.1")) as client:
            with patch.object(service.web.Request, "read", side_effect=AssertionError) as read:
                for body in (jobfinder_probe(), request(name="analysis")):
                    headers = self.headers()
                    if body["max_tokens"] == 64:
                        headers.pop(service.SESSION)
                    result = await client.post(CHAT, headers=headers, json=body)
                    await self.error(result, 429, "session_ending")
                read.assert_not_called()

    async def test_timed_service_gives_a_conservative_request_window(self):
        async def answer(_):
            return OK

        app = service.application(
            self.tokens, answer, deadline=asyncio.get_running_loop().time() + 300
        )
        async with TestClient(TestServer(app, host="127.0.0.1")) as client:
            headers = self.headers()
            headers.pop(service.SESSION)
            probe = await client.post(CHAT, headers=headers, json=jobfinder_probe())
            self.assertEqual(probe.status, 200)
            seconds = int(probe.headers["X-Glimmer-Remaining"])
            self.assertTrue(228 <= seconds <= 300)
            headers = self.headers() | {service.SESSION: probe.headers[service.SESSION]}
            text = await client.post(CHAT, headers=headers, json=request(name="analysis"))
            self.assertEqual(text.status, 200)
            self.assertLessEqual(int(text.headers["X-Glimmer-Remaining"]), seconds)

    async def test_stop_during_the_probe_never_opens_a_new_session(self):
        async def answer(_):
            self.stop.set()
            return OK

        app = service.application(
            self.tokens, answer, deadline=asyncio.get_running_loop().time() + 300, stop=self.stop
        )
        async with TestClient(TestServer(app, host="127.0.0.1")) as client:
            headers = self.headers()
            headers.pop(service.SESSION)
            probe = await client.post(CHAT, headers=headers, json=jobfinder_probe())
            await self.error(probe, 503, "model_unavailable")
            self.assertNotIn(service.SESSION, probe.headers)
            self.assertNotIn("X-Glimmer-Remaining", probe.headers)

    async def test_stop_prevents_partner_requests_after_waiting_for_a_busy_engine(self):
        active = await self.start_blocked()
        waiting = await self.queued("kitbash", "waiting")
        self.stop.set()
        self.release.set()
        self.assertEqual((await active).status, 200)
        await self.error(await waiting, 503, "model_unavailable")
        await self.error(await self.post(project="wowvoice"), 503, "model_unavailable")
        self.assertEqual(self.calls, ["block"])
