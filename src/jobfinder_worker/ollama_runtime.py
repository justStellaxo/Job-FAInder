from __future__ import annotations

import json
from collections.abc import Callable, Mapping
from dataclasses import dataclass
from time import monotonic, sleep
from urllib import error, request

from jobfinder_api.config import settings


@dataclass(frozen=True)
class OllamaRuntimeStatus:
    base_url: str
    required_models: tuple[str, ...]
    available_models: tuple[str, ...]

    @property
    def missing_models(self) -> tuple[str, ...]:
        available = set(self.available_models)
        return tuple(model for model in self.required_models if model not in available)


class OllamaRuntimeError(RuntimeError):
    pass


class OllamaRuntimeHttpClient:
    def __init__(self, *, base_url: str) -> None:
        self._base_url = base_url.rstrip("/")

    def list_models(self, *, timeout_s: float | None = None) -> tuple[str, ...]:
        payload = self._request_json("/api/tags", timeout_s=timeout_s)
        models = payload.get("models", [])
        if not isinstance(models, list):
            msg = "Ollama tags response must contain a 'models' list."
            raise OllamaRuntimeError(msg)

        names: list[str] = []
        for model in models:
            if not isinstance(model, Mapping):
                continue
            name = model.get("name")
            if isinstance(name, str) and name.strip():
                names.append(name.strip())
        return tuple(dict.fromkeys(names))

    def list_running_models(self, *, timeout_s: float | None = None) -> tuple[str, ...]:
        payload = self._request_json("/api/ps", timeout_s=timeout_s)
        models = payload.get("models", [])
        if not isinstance(models, list):
            msg = "Ollama ps response must contain a 'models' list."
            raise OllamaRuntimeError(msg)

        names: list[str] = []
        for model in models:
            if not isinstance(model, Mapping):
                continue
            name = model.get("name")
            if isinstance(name, str) and name.strip():
                names.append(name.strip())
        return tuple(dict.fromkeys(names))

    def pull_model(self, model_name: str, *, timeout_s: float | None = None) -> None:
        payload = self._request_json(
            "/api/pull",
            payload={"name": model_name, "stream": False},
            timeout_s=timeout_s,
        )
        if isinstance(payload.get("error"), str) and payload["error"].strip():
            msg = f"Failed to pull Ollama model '{model_name}': {payload['error']}"
            raise OllamaRuntimeError(msg)

    def unload_model(self, model_name: str, *, timeout_s: float | None = None) -> None:
        payload = self._request_json(
            "/api/generate",
            payload={"model": model_name, "prompt": "", "keep_alive": "0s", "stream": False},
            timeout_s=timeout_s,
        )
        if isinstance(payload.get("error"), str) and payload["error"].strip():
            msg = f"Failed to unload Ollama model '{model_name}': {payload['error']}"
            raise OllamaRuntimeError(msg)

    def create_model(
        self,
        model_name: str,
        modelfile: str,
        *,
        timeout_s: float | None = None,
    ) -> Mapping[str, object]:
        """Create a custom model from a Modelfile via POST /api/create."""
        payload = self._request_json(
            "/api/create",
            payload={"name": model_name, "modelfile": modelfile, "stream": False},
            timeout_s=timeout_s,
        )
        if isinstance(payload.get("error"), str) and payload["error"].strip():
            msg = f"Failed to create Ollama model '{model_name}': {payload['error']}"
            raise OllamaRuntimeError(msg)
        return payload

    def delete_model(self, model_name: str, *, timeout_s: float | None = None) -> None:
        """Delete a model via DELETE /api/delete."""
        self._request_json(
            "/api/delete",
            payload={"name": model_name},
            timeout_s=timeout_s,
        )

    def show_model(
        self, model_name: str, *, timeout_s: float | None = None
    ) -> Mapping[str, object]:
        """Get model details via POST /api/show."""
        payload = self._request_json(
            "/api/show",
            payload={"name": model_name},
            timeout_s=timeout_s,
        )
        if isinstance(payload.get("error"), str) and payload["error"].strip():
            msg = f"Failed to show Ollama model '{model_name}': {payload['error']}"
            raise OllamaRuntimeError(msg)
        return payload

    def _request_json(
        self,
        path: str,
        *,
        payload: Mapping[str, object] | None = None,
        timeout_s: float | None = None,
    ) -> Mapping[str, object]:
        url = f"{self._base_url}{path}"
        data = None
        headers: dict[str, str] = {}
        if payload is not None:
            data = json.dumps(payload).encode("utf-8")
            headers["Content-Type"] = "application/json"

        req = request.Request(
            url,
            data=data,
            headers=headers,
            method="POST" if payload is not None else "GET",
        )
        try:
            with request.urlopen(req, timeout=timeout_s) as response:
                body = response.read().decode("utf-8")
        except error.HTTPError as exc:
            detail = exc.read().decode("utf-8", errors="replace")
            msg = f"Ollama admin request failed with status {exc.code}: {detail}"
            raise OllamaRuntimeError(msg) from exc
        except error.URLError as exc:
            msg = f"Ollama admin request failed: {exc.reason}"
            raise OllamaRuntimeError(msg) from exc

        if not body:
            return {}
        parsed = json.loads(body)
        if not isinstance(parsed, Mapping):
            msg = "Ollama admin response must be a JSON object."
            raise OllamaRuntimeError(msg)
        return parsed


def get_required_ollama_models() -> tuple[str, ...]:
    ordered_models = (
        settings.ollama_structured_model.strip(),
        settings.ollama_reasoning_model.strip(),
    )
    return tuple(dict.fromkeys(model for model in ordered_models if model))


def ensure_ollama_runtime(
    *,
    client: OllamaRuntimeHttpClient | None = None,
    timeout_s: float | None = None,
    poll_interval_s: float | None = None,
    pull_enabled: bool | None = None,
    clock: Callable[[], float] = monotonic,
    sleeper: Callable[[float], None] = sleep,
) -> OllamaRuntimeStatus:
    timeout_seconds = (
        timeout_s if timeout_s is not None else settings.ollama_startup_timeout_seconds
    )
    poll_interval = (
        poll_interval_s
        if poll_interval_s is not None
        else settings.ollama_poll_interval_seconds
    )
    should_pull = pull_enabled if pull_enabled is not None else settings.ollama_pull_enabled
    required_models = get_required_ollama_models()
    runtime_client = client or OllamaRuntimeHttpClient(base_url=settings.ollama_host)
    deadline = clock() + max(timeout_seconds, 0.0)
    last_error: Exception | None = None

    while True:
        try:
            available_models = runtime_client.list_models(timeout_s=settings.ollama_timeout_seconds)
            status = OllamaRuntimeStatus(
                base_url=settings.ollama_host,
                required_models=required_models,
                available_models=available_models,
            )
            if not status.missing_models:
                return status

            if should_pull:
                for model_name in status.missing_models:
                    runtime_client.pull_model(model_name, timeout_s=settings.ollama_timeout_seconds)
                available_models = runtime_client.list_models(
                    timeout_s=settings.ollama_timeout_seconds
                )
                status = OllamaRuntimeStatus(
                    base_url=settings.ollama_host,
                    required_models=required_models,
                    available_models=available_models,
                )
                if not status.missing_models:
                    return status
        except Exception as exc:
            last_error = exc

        if clock() >= deadline:
            break
        sleeper(max(poll_interval, 0.0))

    detail = ""
    if last_error is not None:
        detail = f" Last error: {last_error}"
    missing = ", ".join(required_models) if required_models else "none"
    msg = (
        "Ollama runtime did not become ready with the required models "
        f"within {timeout_seconds:.1f}s. Required models: {missing}.{detail}"
    )
    raise OllamaRuntimeError(msg)


def format_runtime_status(status: OllamaRuntimeStatus) -> str:
    available = ", ".join(status.available_models) or "none"
    required = ", ".join(status.required_models) or "none"
    return (
        f"Ollama runtime ready at {status.base_url}. "
        f"Required models: {required}. Available models: {available}."
    )
