from __future__ import annotations

from dataclasses import dataclass, field

import pytest

from jobfinder_core import JobPosting
from jobfinder_worker.ollama_agent import JobExtractionError, OllamaGateway, RoutingDecision


@dataclass
class FakeJsonHttpClient:
    response: dict[str, object]
    calls: list[tuple[str, dict[str, object], float | None]] = field(default_factory=list)

    def post_json(
        self,
        url: str,
        payload: dict[str, object],
        timeout_s: float | None = None,
    ) -> dict[str, object]:
        self.calls.append((url, payload, timeout_s))
        return self.response


def test_route_selects_models_deterministically() -> None:
    gateway = OllamaGateway(
        base_url="http://ollama.local",
        structured_model="phi3:mini",
        reasoning_model="llama3.1:8b",
    )

    assert gateway.route("extraction") == RoutingDecision(
        task_type="extraction",
        model_name="phi3:mini",
        route_name="structured",
        reason="task type maps to the structured extraction model",
    )
    assert gateway.route("fit_explanation") == RoutingDecision(
        task_type="fit_explanation",
        model_name="llama3.1:8b",
        route_name="reasoning",
        reason="task type maps to the reasoning model",
    )
    assert gateway.route("company_summary") == RoutingDecision(
        task_type="company_summary",
        model_name="llama3.1:8b",
        route_name="reasoning",
        reason="task type maps to the reasoning model",
    )
    assert gateway.route("relationship_inference") == RoutingDecision(
        task_type="relationship_inference",
        model_name="llama3.1:8b",
        route_name="reasoning",
        reason="task type maps to the reasoning model",
    )


def test_generate_records_timing_and_metadata() -> None:
    client = FakeJsonHttpClient(
        response={
            "model": "phi3:mini",
            "created_at": "2026-04-21T10:00:00Z",
            "response": '{"company_name":"Acme"}',
            "done": True,
            "total_duration": 123456789,
        }
    )
    clock_values = iter([100.0, 100.25])

    gateway = OllamaGateway(
        base_url="http://ollama.local/",
        structured_model="phi3:mini",
        reasoning_model="llama3.1:8b",
        client=client,
        timeout_s=12.5,
        clock=lambda: next(clock_values),
    )

    result = gateway.generate(
        "extraction",
        "Extract the company name.",
        system_prompt="Return only JSON.",
        options={"temperature": 0.0, "num_ctx": 1024},
    )

    assert result.task_type == "extraction"
    assert result.content == '{"company_name":"Acme"}'
    assert result.routing.model_name == "phi3:mini"
    assert result.routing.route_name == "structured"
    assert result.timing.started_at_s == 100.0
    assert result.timing.finished_at_s == 100.25
    assert result.timing.latency_ms == pytest.approx(250.0)
    assert result.request_metadata == {
        "base_url": "http://ollama.local",
        "endpoint": "/api/generate",
        "model": "phi3:mini",
        "task_type": "extraction",
        "route_name": "structured",
        "prompt_length": 25,
        "has_system_prompt": True,
        "keep_alive": None,
        "option_keys": ["num_ctx", "temperature"],
        "request_retries": 0,
    }
    assert result.response_metadata["model"] == "phi3:mini"
    assert result.response_metadata["created_at"] == "2026-04-21T10:00:00Z"
    assert result.response_metadata["total_duration"] == 123456789
    assert result.response_metadata["raw_response"] == client.response

    assert client.calls == [
        (
            "http://ollama.local/api/generate",
            {
                "model": "phi3:mini",
                "prompt": "Extract the company name.",
                "stream": False,
                "system": "Return only JSON.",
                "options": {"temperature": 0.0, "num_ctx": 1024},
            },
            12.5,
        )
    ]


def test_generate_retries_transient_failures() -> None:
    class FlakyJsonHttpClient:
        def __init__(self) -> None:
            self.calls = 0

        def post_json(
            self,
            url: str,
            payload: dict[str, object],
            timeout_s: float | None = None,
        ) -> dict[str, object]:
            self.calls += 1
            if self.calls == 1:
                raise RuntimeError("temporary failure")
            return {"response": '{"company_name":"Acme"}', "done": True}

    client = FlakyJsonHttpClient()
    clock_values = iter([10.0, 10.4])
    gateway = OllamaGateway(
        base_url="http://ollama.local",
        structured_model="phi3:mini",
        reasoning_model="llama3.1:8b",
        client=client,
        request_retries=1,
        keep_alive="15m",
        clock=lambda: next(clock_values),
    )

    result = gateway.generate("extraction", "Extract the company name.")

    assert result.content == '{"company_name":"Acme"}'
    assert result.request_metadata["request_retries"] == 1
    assert result.request_metadata["keep_alive"] == "15m"
    assert client.calls == 2


def test_generate_unloads_running_models_after_resource_limit_error(monkeypatch) -> None:
    class ResourceLimitedJsonHttpClient:
        def __init__(self) -> None:
            self.calls = 0

        def post_json(
            self,
            url: str,
            payload: dict[str, object],
            timeout_s: float | None = None,
        ) -> dict[str, object]:
            self.calls += 1
            if self.calls == 1:
                raise RuntimeError("model failed to load due to resource limitations")
            return {"response": '{"company_name":"Acme"}', "done": True}

    unloaded = {"called": False}
    client = ResourceLimitedJsonHttpClient()
    clock_values = iter([5.0, 5.3])
    gateway = OllamaGateway(
        base_url="http://ollama.local",
        structured_model="phi3:mini",
        reasoning_model="llama3.1:8b",
        client=client,
        request_retries=1,
        clock=lambda: next(clock_values),
    )

    monkeypatch.setattr(
        gateway,
        "_unload_running_models",
        lambda: unloaded.__setitem__("called", True),
    )

    result = gateway.generate("company_summary", "Summarize the company.")

    assert result.content == '{"company_name":"Acme"}'
    assert client.calls == 2
    assert unloaded["called"] is True


def test_generate_uses_chat_like_message_content_when_present() -> None:
    client = FakeJsonHttpClient(
        response={
            "model": "llama3.1:8b",
            "message": {"role": "assistant", "content": "Reasoned answer."},
            "done": True,
        }
    )
    clock_values = iter([1.0, 1.1])

    gateway = OllamaGateway(
        base_url="http://ollama.local",
        structured_model="phi3:mini",
        reasoning_model="llama3.1:8b",
        client=client,
        clock=lambda: next(clock_values),
    )

    result = gateway.generate("company_summary", "Summarize the company.")

    assert result.content == "Reasoned answer."
    assert result.routing.route_name == "reasoning"


def test_extract_job_validates_structured_payload() -> None:
    client = FakeJsonHttpClient(
        response={
            "model": "phi3:mini",
            "response": (
                '{"company_name":" Signal Stack ","title":"Python Backend Developer",'
                '"location_raw":"Berlin, Germany","remote_type":"hybrid",'
                '"required_skills":["Python","fastapi","python"],'
                '"summary":" Builds APIs. "}'
            ),
            "done": True,
        }
    )
    clock_values = iter([10.0, 10.05])
    gateway = OllamaGateway(
        base_url="http://ollama.local",
        structured_model="phi3:mini",
        reasoning_model="llama3.1:8b",
        client=client,
        clock=lambda: next(clock_values),
    )

    result = gateway.extract_job(
        JobPosting(
            source_name="greenhouse",
            external_job_id="gh-123",
            canonical_url="https://example.com/jobs/gh-123",
            company_name="Signal Stack",
            title="Backend Engineer",
            location_raw="Berlin",
            remote_type="unknown",
            description_text="Build APIs with Python and FastAPI.",
            required_skills=["python"],
        )
    )

    assert result.payload.company_name == "Signal Stack"
    assert result.payload.required_skills == ["python", "fastapi"]
    assert result.prompt_version == "job_extraction_v1"
    assert result.validation_status == "validated"
    assert result.gateway_result.routing.route_name == "structured"
    assert client.calls[0][1]["format"] == "json"


def test_extract_job_wraps_invalid_payloads_with_metadata() -> None:
    client = FakeJsonHttpClient(
        response={
            "model": "phi3:mini",
            "response": '{"company_name":"Signal Stack"}',
            "done": True,
        }
    )
    gateway = OllamaGateway(
        base_url="http://ollama.local",
        structured_model="phi3:mini",
        reasoning_model="llama3.1:8b",
        client=client,
    )

    with pytest.raises(JobExtractionError, match="failed validation") as exc_info:
        gateway.extract_job(
            JobPosting(
                source_name="greenhouse",
                external_job_id="gh-123",
                canonical_url="https://example.com/jobs/gh-123",
                company_name="Signal Stack",
                title="Backend Engineer",
                location_raw="Berlin",
                remote_type="unknown",
                description_text="Build APIs with Python and FastAPI.",
                required_skills=["python"],
            )
        )

    assert exc_info.value.validation_status == "invalid_payload"
    assert exc_info.value.prompt_version == "job_extraction_v1"
    assert exc_info.value.gateway_result is not None
