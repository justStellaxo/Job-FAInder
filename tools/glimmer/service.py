"""Loopback-only text adapter. The caller owns the engine and HTTP runner."""

import asyncio
import json
import re
from hmac import compare_digest
from uuid import uuid4

import inference
from aiohttp import web
from jsonschema import Draft202012Validator

MODEL = "glimmer-local"
CHECKPOINT = inference.MODEL
CONTEXT = inference.STANDARD
# This is the single profile accepted by inference.worker and verify_engine.
# Only the context length can differ between two approved text sessions.
PROFILE = (
    f"{CHECKPOINT}@{inference.REVISION};assistant={inference.DRAFT_REVISION};"
    f"vllm={inference.VLLM};kv=nvfp4_swa_fp8;dflash=15;text-json=1"
)
SESSION = "X-Glimmer-Session"
LIMIT = 2 * 1024 * 1024
PROBE_SECONDS = 45
TEXT_SECONDS = 180
CLEANUP_SECONDS = 3
MIN_TEXT_SECONDS = TEXT_SECONDS + CLEANUP_SECONDS
MIN_PROBE_SECONDS = PROBE_SECONDS + MIN_TEXT_SECONDS
PROJECTS = {"jobfainder", "kitbash", "wowvoice"}
UUID4 = re.compile(r"[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}")
NAME = re.compile(r"[a-zA-Z0-9_-]{1,64}")
ERRORS = {
    400: {"invalid_request"},
    401: {"unauthorized"},
    403: {"forbidden"},
    404: {"not_found"},
    409: {"session_changed"},
    413: {"context_length_exceeded"},
    422: {"unsupported_schema", "unsupported_capability"},
    429: {"busy", "session_ending"},
    499: {"cancelled"},
    502: {"invalid_response", "output_length_exceeded", "content_filtered"},
    503: {"insufficient_vram", "model_unavailable"},
    504: {"timeout"},
}


class Failure(Exception):
    """Only allow public codes, even when a backend supplies the exception."""

    def __init__(self, status: int, code: str):
        super().__init__()
        if code not in ERRORS.get(status, ()):
            status, code = 503, "model_unavailable"
        self.status, self.code = status, code


def _unique(pairs):
    obj = dict(pairs)
    if len(obj) != len(pairs):
        raise ValueError
    return obj


def _encode(obj):
    return json.dumps(obj, ensure_ascii=False, allow_nan=False, separators=(",", ":")).encode()


def _parse(text, failure):
    try:
        obj = json.loads(text, object_pairs_hook=_unique)
        _encode(obj)  # Reject non-finite numbers and unpaired Unicode surrogates.
        return obj
    except (ValueError, TypeError, RecursionError):
        raise failure from None


def _name(value):
    return isinstance(value, str) and NAME.fullmatch(value) is not None


def _field(key):
    return _name(key) and not re.search(r"(^|[_-])(script|url|uri)($|[_-])", key, re.IGNORECASE)


def _schema(node, depth=0):
    """Accept only the closed schema subset, without any references or extensions."""
    if depth > 8 or not isinstance(node, dict):
        return False
    kind = node.get("type")
    if kind == "object":
        props, required = node.get("properties"), node.get("required")
        return (
            node.keys() == {"type", "properties", "required", "additionalProperties"}
            and node["additionalProperties"] is False
            and isinstance(props, dict)
            and 1 <= len(props) <= 64
            and isinstance(required, list)
            and len(required) == len(props)
            and all(_field(key) for key in required)
            and set(required) == props.keys()
            and all(_schema(value, depth + 1) for value in props.values())
        )
    if depth == 0:
        return False
    if kind == "array":
        # A nonempty array is sufficient for the shared evidence schema.
        # Avoid multiplying large minimum lengths across nested arrays.
        minimum = node.get("minItems", 0)
        return (
            node.keys() - {"minItems"} == {"type", "items"}
            and type(minimum) is int
            and minimum in (0, 1)
            and _schema(node["items"], depth + 1)
        )
    if kind == "number":
        low, high = node.get("minimum"), node.get("maximum")
        return (
            node.keys() == {"type", "minimum", "maximum"}
            and type(low) in (float, int)
            and type(high) in (float, int)
            and 0 <= low <= high <= 1
        )
    if kind == "string" and "minLength" in node:
        return (
            node.keys() == {"type", "minLength"}
            and type(node["minLength"]) is int
            and node["minLength"] in (0, 1)
        )
    if kind == "string" and "enum" in node:
        values = node["enum"]
        return (
            node.keys() == {"type", "enum"}
            and isinstance(values, list)
            and 1 <= len(values) <= 64
            and all(_name(v) for v in values)
            and len(set(values)) == len(values)
        )
    scalars = ("string", "boolean", "integer")
    return node.keys() == {"type"} and (
        kind in (*scalars, "null") or any(kind == [s, "null"] for s in scalars)
    )


def _validate(body, context=CONTEXT):
    fields = {"model", "stream", "n", "messages", "max_tokens", "response_format"}
    if (
        not isinstance(body, dict)
        or body.keys() - {"temperature", "top_p"} != fields
        or body["model"] != MODEL
        or body["stream"] is not False
        or type(body["n"]) is not int
        or body["n"] != 1
        or type(body.get("temperature", 0)) not in (int, float)
        or body.get("temperature", 0) != 0
        # The pinned runtime fixes top_p to 1.0 at zero temperature.
        or type(body.get("top_p", 1.0)) not in (int, float)
        or body.get("top_p", 1.0) != 1.0
    ):
        raise Failure(422, "unsupported_capability")
    budget = body["max_tokens"]
    if type(budget) is not int or budget < 1:
        raise Failure(400, "invalid_request")
    if budget >= context:
        raise Failure(413, "context_length_exceeded")
    msgs = body["messages"]
    if (
        not isinstance(msgs, list)
        or len(msgs) not in (1, 2)
        or not all(
            isinstance(m, dict)
            and m.keys() == {"role", "content"}
            and isinstance(m["content"], str)
            and m["content"].strip()
            for m in msgs
        )
        or [m["role"] for m in msgs] not in (["user"], ["system", "user"])
    ):
        raise Failure(422, "unsupported_capability")

    fmt = body["response_format"]
    spec = fmt.get("json_schema") if isinstance(fmt, dict) else None
    if (
        not isinstance(spec, dict)
        or fmt.keys() != {"type", "json_schema"}
        or fmt["type"] != "json_schema"
        or spec.keys() != {"name", "schema", "strict"}
        or spec["strict"] is not True
        or not _name(spec["name"])
        or len(_encode(spec["schema"])) > 16384
        or not _schema(spec["schema"])
    ):
        raise Failure(422, "unsupported_schema")
    return spec


def _probe(project, body, spec):
    if spec["name"] != "probe" or body["max_tokens"] != 64:
        return False
    return project != "jobfainder" or _readiness(body, spec)


def _readiness(body, spec):
    # The standard readiness probe may precede the JobFINDER session.
    # Partners can also send their own short diagnostics with no such promise.
    return body["messages"] == [
        {"role": "system", "content": "Antworte nur im vorgegebenen Format."},
        {"role": "user", "content": "Verbindungstest: Setze ok auf true."},
    ] and spec["schema"] == {
        "type": "object",
        "properties": {"ok": {"type": "boolean"}},
        "required": ["ok"],
        "additionalProperties": False,
    }


def _single(headers, key):
    values = headers.getall(key, [])
    return values[0] if len(values) == 1 else ""


def _authorize(request, tokens):
    headers = request.headers
    if (
        request.remote != "127.0.0.1"
        or not request.raw_path.startswith("/")
        or not re.fullmatch(r"127\.0\.0\.1(:[0-9]{1,5})?", _single(headers, "Host"))
        or request.query_string
        or "Origin" in headers
        or "Forwarded" in headers
        or any(k.lower().startswith(("x-forwarded-", "proxy-")) for k in headers)
    ):
        raise Failure(403, "forbidden")
    project = _single(headers, "X-Project")
    auth = _single(headers, "Authorization")
    if (
        project not in tokens
        or not auth.isascii()
        or not compare_digest(auth, "Bearer " + tokens[project])
    ):
        raise Failure(401, "unauthorized")
    return project


def _reply(content, schema):
    error = Failure(502, "invalid_response")
    if not isinstance(content, str) or len(content) > LIMIT:
        raise error
    obj = _parse(content, error)
    if not Draft202012Validator(schema).is_valid(obj):
        raise error
    data = _encode(
        {
            "model": MODEL,
            "choices": [
                {
                    "index": 0,
                    "finish_reason": "stop",
                    "message": {"role": "assistant", "content": content},
                }
            ],
        }
    )
    if len(data) > LIMIT:
        raise error
    return web.Response(body=data, content_type="application/json")


async def _exclusive(operation):
    """Cancel a generation once, then keep its slot until its cleanup has finished.

    The client's hangup, the deadline and a shutdown can arrive milliseconds
    apart. A second cancellation would interrupt the engine's bounded cleanup
    and leave the whole session unusable.
    """
    task = asyncio.ensure_future(operation)
    try:
        return await asyncio.shield(task)
    except asyncio.CancelledError:
        if not task.cancelling():
            task.cancel()
        while not task.done():
            try:
                await asyncio.wait({task})
            except asyncio.CancelledError:
                continue
        if not task.cancelled():
            task.exception()  # Never forward a late result or private error to the loop.
        raise


def application(
    tokens: dict[str, str],
    generate,
    *,
    context=CONTEXT,
    deadline=None,
    stop=None,
    checkpoint=CHECKPOINT,
    profile=PROFILE,
    speculative=15,
) -> web.Application:
    if context not in (CONTEXT, inference.LONG) or (context == inference.LONG and len(tokens) != 1):
        raise ValueError("Invalid context")
    tokens = dict(tokens)
    if (
        not tokens
        or not tokens.keys() <= PROJECTS
        or any(
            not isinstance(t, str) or not re.fullmatch("[!-~]{24,512}", t) or t.startswith("sk-")
            for t in tokens.values()
        )
        or len(set(tokens.values())) != len(tokens)
    ):
        raise ValueError("Invalid local credentials")

    # asyncio.Lock admits waiters in FIFO order. Cancellation removes the
    # waiter, and a running generator keeps its slot throughout cleanup.
    sessions = {project: str(uuid4()) for project in tokens}
    slot = asyncio.Lock()
    waiting = set()
    active = None

    async def chat(request, project, rid):
        nonlocal active
        # Reject a stale client at the header boundary, before reading its text.
        if SESSION in request.headers and _single(request.headers, SESSION) != sessions[project]:
            raise Failure(409, "session_changed")
        if (
            "Content-Encoding" in request.headers
            or request.content_type != "application/json"
            or not _single(request.headers, "Content-Type")
        ):
            raise Failure(400, "invalid_request")
        clock = asyncio.get_running_loop().time
        start = clock()
        # A session has a hard end. Leave time to send the answer and release
        # the slot even when admission, generation and validation use the full budget.
        latest = float("inf") if deadline is None else deadline - CLEANUP_SECONDS
        # JobFINDER can only submit the public probe or a full text.
        # Neither can fit a short diagnostic window. Reject at the headers.
        new_session = project == "jobfainder" and SESSION not in request.headers
        minimum = PROBE_SECONDS
        if project == "jobfainder":
            minimum = TEXT_SECONDS + PROBE_SECONDS if new_session else TEXT_SECONDS
        if start + minimum > latest:
            raise Failure(429, "session_ending")
        # A caller cannot add a second waiter or reuse the active request.
        # Avoid parsing its body when the queue is already full. Recheck
        # after reading, as other requests can enter during that await.
        if project in waiting or active == (project, rid):
            raise Failure(429, "busy")
        # Only the public probe is legal before this client has a session.
        limit = PROBE_SECONDS if new_session else TEXT_SECONDS
        async with asyncio.timeout_at(min(start + limit, latest)) as timer:
            raw = await request.read()
            try:
                text = raw.decode("utf-8")
            except UnicodeDecodeError:
                raise Failure(400, "invalid_request") from None
            body = _parse(text, Failure(400, "invalid_request"))
            spec = _validate(body, context)
            probe = _probe(project, body, spec)
            if probe:
                # Leave time for the first evaluation after the public probe.
                if (
                    deadline is not None
                    and start + MIN_PROBE_SECONDS > deadline
                    and _readiness(body, spec)
                ):
                    raise Failure(429, "session_ending")
                timer.reschedule(start + PROBE_SECONDS)
            elif new_session:
                raise Failure(409, "session_changed")
            elif deadline is not None and start + MIN_TEXT_SECONDS > deadline:
                raise Failure(429, "session_ending")
            if project in waiting or active == (project, rid):
                raise Failure(429, "busy")
            waiting.add(project)
            try:
                await slot.acquire()
            finally:
                waiting.remove(project)
            active = (project, rid)
            try:
                if stop is not None and stop.is_set():
                    raise Failure(503, "model_unavailable")
                if clock() >= timer.when():
                    raise Failure(504, "timeout")
                content = await _exclusive(generate(body))
            finally:
                active = None
                slot.release()
            # Let an already admitted text finish. Never confirm readiness
            # after shutdown has been requested during a connection test.
            if probe and stop is not None and stop.is_set():
                raise Failure(503, "model_unavailable")
            result = _reply(content, spec["schema"])
            if timer.expired() or clock() >= timer.when():
                raise Failure(504, "timeout")
            result.headers["X-Glimmer-Profile"] = profile
            result.headers["X-Glimmer-Context"] = str(context)
            result.headers[SESSION] = sessions[project]
            if deadline is not None:
                # The client measures from before sending. Return whole seconds
                # at admission so time in the queue is counted exactly once.
                result.headers["X-Glimmer-Remaining"] = str(int(deadline - start))
            return result

    async def dispatch(request, rid):
        project = _authorize(request, tokens)
        if not UUID4.fullmatch(rid):
            raise Failure(400, "invalid_request")
        if stop is not None and stop.is_set():
            raise Failure(503, "model_unavailable")
        if request.method == "POST" and request.path == "/v1/chat/completions":
            return await chat(request, project, rid)
        if request.method == "GET" and not request.can_read_body:
            if request.path == "/v1/models":
                return web.json_response(
                    {
                        "object": "list",
                        "data": [
                            {
                                "id": MODEL,
                                "object": "model",
                                "root": checkpoint,
                                "architecture": {"input_modalities": ["text"]},
                            }
                        ],
                    }
                )
            if request.path == "/v1/capabilities":
                remaining = None
                if deadline is not None:
                    remaining = max(0, int(deadline - asyncio.get_running_loop().time()))
                return web.json_response(
                    {
                        "model": MODEL,
                        "model_id": checkpoint,
                        "profile": profile,
                        "speculative_tokens": speculative,
                        "max_model_len": context,
                        "remaining_seconds": remaining,
                        "minimum_remaining_seconds": {
                            "probe": MIN_PROBE_SECONDS,
                            "text": MIN_TEXT_SECONDS,
                        },
                        "session_required": project == "jobfainder",
                        "sampling": {"temperature": 0, "top_p": 1.0},
                        "input_modalities": ["text"],
                        "json_schema": True,
                        "streaming": False,
                        "tools": False,
                    }
                )
        raise Failure(404, "not_found")

    async def handle(request):
        rid = _single(request.headers, "X-Request-ID")
        try:
            result = await dispatch(request, rid)
        # Backend and parser exceptions can contain an entire CV. Never forward them.
        except Exception as exc:  # noqa: BLE001
            if isinstance(exc, web.HTTPRequestEntityTooLarge):
                exc = Failure(413, "context_length_exceeded")
            elif isinstance(exc, TimeoutError):
                exc = Failure(504, "timeout")
            elif not isinstance(exc, Failure):
                exc = Failure(503, "model_unavailable")
            result = web.json_response({"error": {"code": exc.code}}, status=exc.status)
        if UUID4.fullmatch(rid):
            result.headers["X-Request-ID"] = rid
        if stop is not None and stop.is_set():
            # A previously admitted answer still belongs to the old session.
            # Its admission time alone cannot signal an early service stop.
            result.headers["X-Glimmer-Closing"] = "1"
        result.headers["Cache-Control"] = "no-store"
        return result

    app = web.Application(
        client_max_size=LIMIT,
        handler_args={
            "auto_decompress": False,
            "handler_cancellation": True,
            "access_log": None,
        },
    )
    app.router.add_route("*", "/{path:.*}", handle)
    return app
