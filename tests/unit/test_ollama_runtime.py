from __future__ import annotations

from dataclasses import dataclass, field

import pytest

from jobfinder_worker.ollama_runtime import (
    OllamaRuntimeError,
    ensure_ollama_runtime,
    format_runtime_status,
)


@dataclass
class FakeOllamaRuntimeClient:
    list_responses: list[tuple[str, ...]]
    pull_effects: dict[str, tuple[str, ...]] = field(default_factory=dict)
    pull_calls: list[str] = field(default_factory=list)
    list_calls: int = 0

    def list_models(self, *, timeout_s: float | None = None) -> tuple[str, ...]:
        response_index = min(self.list_calls, len(self.list_responses) - 1)
        self.list_calls += 1
        return self.list_responses[response_index]

    def pull_model(self, model_name: str, *, timeout_s: float | None = None) -> None:
        self.pull_calls.append(model_name)
        if model_name in self.pull_effects:
            self.list_responses.append(self.pull_effects[model_name])


def test_ensure_ollama_runtime_pulls_missing_models(monkeypatch) -> None:
    monkeypatch.setattr("jobfinder_worker.ollama_runtime.settings.ollama_host", "http://ollama.local")
    monkeypatch.setattr(
        "jobfinder_worker.ollama_runtime.settings.ollama_structured_model",
        "structured:latest",
    )
    monkeypatch.setattr(
        "jobfinder_worker.ollama_runtime.settings.ollama_reasoning_model",
        "reasoning:latest",
    )
    client = FakeOllamaRuntimeClient(
        list_responses=[()],
        pull_effects={
            "structured:latest": ("structured:latest",),
            "reasoning:latest": ("structured:latest", "reasoning:latest"),
        },
    )
    clock_values = iter([0.0, 0.1, 0.2])

    status = ensure_ollama_runtime(
        client=client,  # type: ignore[arg-type]
        timeout_s=5.0,
        poll_interval_s=0.01,
        clock=lambda: next(clock_values),
        sleeper=lambda _seconds: None,
    )

    assert status.base_url == "http://ollama.local"
    assert status.required_models == ("structured:latest", "reasoning:latest")
    assert status.available_models == ("structured:latest", "reasoning:latest")
    assert client.pull_calls == ["structured:latest", "reasoning:latest"]


def test_ensure_ollama_runtime_fails_when_models_never_appear(monkeypatch) -> None:
    monkeypatch.setattr(
        "jobfinder_worker.ollama_runtime.settings.ollama_structured_model",
        "structured:latest",
    )
    monkeypatch.setattr(
        "jobfinder_worker.ollama_runtime.settings.ollama_reasoning_model",
        "reasoning:latest",
    )
    client = FakeOllamaRuntimeClient(list_responses=[()])
    clock_values = iter([0.0, 0.5, 1.0, 1.5])

    with pytest.raises(OllamaRuntimeError, match="did not become ready"):
        ensure_ollama_runtime(
            client=client,  # type: ignore[arg-type]
            timeout_s=1.0,
            poll_interval_s=0.01,
            pull_enabled=False,
            clock=lambda: next(clock_values),
            sleeper=lambda _seconds: None,
        )


def test_format_runtime_status_reports_required_and_available_models() -> None:
    status_text = format_runtime_status(
        type(
            "Status",
            (),
            {
                "base_url": "http://ollama.local",
                "required_models": ("structured:latest", "reasoning:latest"),
                "available_models": ("structured:latest", "reasoning:latest"),
            },
        )()
    )

    assert "http://ollama.local" in status_text
    assert "structured:latest" in status_text
    assert "reasoning:latest" in status_text
