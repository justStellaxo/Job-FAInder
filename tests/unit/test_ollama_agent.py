from __future__ import annotations

from dataclasses import dataclass, field

import pytest

from jobfinder_core import JobPosting
from jobfinder_worker.ollama_agent import (
    CompanyResearchError,
    JobExtractionError,
    OllamaGateway,
    ResumeParseError,
    RoutingDecision,
)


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


@dataclass
class SequentialJsonHttpClient:
    responses: list[dict[str, object]]
    calls: list[tuple[str, dict[str, object], float | None]] = field(default_factory=list)

    def post_json(
        self,
        url: str,
        payload: dict[str, object],
        timeout_s: float | None = None,
    ) -> dict[str, object]:
        self.calls.append((url, payload, timeout_s))
        return self.responses.pop(0)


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


def test_summarize_company_research_uses_reasoning_model_and_validates_payload() -> None:
    client = FakeJsonHttpClient(
        response={
            "response": (
                '{"summary":"Acme builds AI tooling.",'
                '"industry":"Applied AI",'
                '"product_domain":"Evaluation tooling",'
                '"headquarters":null,'
                '"size_hint":null,'
                '"hiring_relevance_notes":"Relevant for platform roles.",'
                '"claims":[{"claim_type":"company_domain",'
                '"claim_text":"Acme works on evaluation tooling.",'
                '"source_url":"https://acme.example.com/about",'
                '"confidence":0.8}]}'
            ),
            "done": True,
        }
    )
    gateway = OllamaGateway(
        base_url="http://ollama.local",
        structured_model="phi3:mini",
        reasoning_model="llama3.1:8b",
        client=client,
    )

    result = gateway.summarize_company_research(
        {
            "company_name": "Acme",
            "web_search_results": [
                {
                    "title": "About Acme",
                    "url": "https://acme.example.com/about",
                    "snippet": "Acme builds AI tooling.",
                }
            ],
        }
    )

    assert result.validation_status == "validated"
    assert result.payload["summary"] == "Acme builds AI tooling."
    assert result.payload["claims"][0]["confidence"] == pytest.approx(0.8)
    assert result.gateway_result.routing.route_name == "reasoning"
    assert result.gateway_result.routing.model_name == "llama3.1:8b"
    assert client.calls[0][1]["format"] == "json"


def test_summarize_company_research_rejects_empty_summary() -> None:
    client = FakeJsonHttpClient(response={"response": '{"summary": ""}', "done": True})
    gateway = OllamaGateway(
        base_url="http://ollama.local",
        structured_model="phi3:mini",
        reasoning_model="llama3.1:8b",
        client=client,
    )

    with pytest.raises(CompanyResearchError) as exc_info:
        gateway.summarize_company_research({"company_name": "Acme"})

    assert exc_info.value.validation_status == "invalid_payload"


def test_summarize_company_research_retries_without_json_format() -> None:
    client = SequentialJsonHttpClient(
        responses=[
            {"response": "", "done": True},
            {
                "response": (
                    'Notes: {"summary":"Acme builds AI tooling.",'
                    '"industry":null,"product_domain":null,"headquarters":null,'
                    '"size_hint":null,"hiring_relevance_notes":null,"claims":[]}'
                ),
                "done": True,
            },
        ]
    )
    gateway = OllamaGateway(
        base_url="http://ollama.local",
        structured_model="phi3:mini",
        reasoning_model="llama3.1:8b",
        client=client,
    )

    result = gateway.summarize_company_research({"company_name": "Acme"})

    assert result.payload["summary"] == "Acme builds AI tooling."
    assert len(client.calls) == 2
    assert client.calls[0][1]["format"] == "json"
    assert "format" not in client.calls[1][1]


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


def test_parse_resume_validates_fact_payload_with_source_spans() -> None:
    client = FakeJsonHttpClient(
        response={
            "model": "phi3:mini",
            "response": (
                '{"facts":[{"fact_id":" Skill 1 ","category":"Skill",'
                '"text":"Python APIs with FastAPI",'
                '"source_span":{"start":6,"end":30,"text":"Python APIs with FastAPI"}}]}'
            ),
            "done": True,
        }
    )
    clock_values = iter([20.0, 20.08])
    gateway = OllamaGateway(
        base_url="http://ollama.local",
        structured_model="phi3:mini",
        reasoning_model="llama3.1:8b",
        client=client,
        clock=lambda: next(clock_values),
    )

    result = gateway.parse_resume("Built Python APIs with FastAPI.")

    assert result.payload.facts[0].fact_id == "skill_1"
    assert result.prompt_version == "resume_parse_v1"
    assert result.validation_status == "validated"
    assert result.gateway_result.routing.route_name == "structured"
    assert client.calls[0][1]["format"] == "json"


def test_parse_resume_wraps_invalid_source_spans_with_metadata() -> None:
    client = FakeJsonHttpClient(
        response={
            "model": "phi3:mini",
            "response": (
                '{"facts":[{"fact_id":"skill_1","category":"Skill","text":"Ruby",'
                '"source_span":{"start":0,"end":5,"text":"Java"}}]}'
            ),
            "done": True,
        }
    )
    gateway = OllamaGateway(
        base_url="http://ollama.local",
        structured_model="phi3:mini",
        reasoning_model="llama3.1:8b",
        client=client,
    )

    with pytest.raises(ResumeParseError, match="failed validation") as exc_info:
        gateway.parse_resume("Python developer")

    assert exc_info.value.validation_status == "invalid_payload"
    assert exc_info.value.prompt_version == "resume_parse_v1"
    assert exc_info.value.gateway_result is not None


def test_parse_resume_repairs_model_source_span_offsets() -> None:
    client = FakeJsonHttpClient(
        response={
            "response": (
                '{"facts":[{"fact_id":"skill_1","category":"skill","text":"Python",'
                '"source_span":{"start":99,"end":105,"text":"Python"}}]}'
            ),
            "done": True,
        }
    )
    gateway = OllamaGateway(
        base_url="http://ollama.local",
        structured_model="phi3:mini",
        reasoning_model="llama3.1:8b",
        client=client,
    )

    result = gateway.parse_resume("Built Python APIs.")

    assert result.validation_status == "validated"
    assert result.payload.facts[0].source_span.start == 6
    assert result.payload.facts[0].source_span.end == 12


def test_enhance_resume_for_job_validates_truthfulness_refs() -> None:
    client = FakeJsonHttpClient(
        response={
            "model": "llama3.1:8b",
            "response": (
                '{"suggestions":[{"suggestion_id":"Summary 1",'
                '"target_section":"Summary",'
                '"suggested_text":"Emphasize Python API delivery.",'
                '"truthfulness_status":"supported",'
                '"supporting_resume_fact_refs":["skill_1"]}]}'
            ),
            "done": True,
        }
    )
    clock_values = iter([30.0, 30.12])
    gateway = OllamaGateway(
        base_url="http://ollama.local",
        structured_model="phi3:mini",
        reasoning_model="llama3.1:8b",
        client=client,
        clock=lambda: next(clock_values),
    )

    result = gateway.enhance_resume_for_job(
        {
            "job": {"title": "Backend Engineer"},
            "resume_facts": [{"fact_id": "skill_1", "text": "Python APIs with FastAPI"}],
        }
    )

    assert result.payload.suggestions[0].suggestion_id == "summary_1"
    assert result.prompt_version == "resume_enhancement_v1"
    assert result.validation_status == "validated"
    assert result.gateway_result.routing.route_name == "reasoning"
    assert client.calls[0][1]["format"] == "json"


def test_enhance_resume_for_job_retries_without_json_format() -> None:
    client = SequentialJsonHttpClient(
        responses=[
            {"response": "", "done": True},
            {
                "response": (
                    'JSON: {"suggestions":[{"suggestion_id":"summary_1",'
                    '"target_section":"Summary",'
                    '"suggested_text":"Emphasize Python API work.",'
                    '"truthfulness_status":"supported",'
                    '"supporting_resume_fact_refs":["skill_1"]}]}'
                ),
                "done": True,
            },
        ]
    )
    gateway = OllamaGateway(
        base_url="http://ollama.local",
        structured_model="phi3:mini",
        reasoning_model="llama3.1:8b",
        client=client,
    )

    result = gateway.enhance_resume_for_job(
        {
            "resume_fact_ids": ["skill_1"],
            "resume_facts": [{"fact_id": "skill_1", "text": "Python APIs"}],
        }
    )

    assert result.validation_status == "validated"
    assert result.payload.suggestions[0].suggested_text == "Emphasize Python API work."
    assert len(client.calls) == 2
    assert client.calls[0][1]["format"] == "json"
    assert "format" not in client.calls[1][1]


def test_enhance_resume_for_job_normalizes_common_model_field_aliases() -> None:
    client = FakeJsonHttpClient(
        response={
            "response": (
                '{"suggestions":[{"id":"summary one","section":"Summary",'
                '"suggestion":"Mention Python APIs in the profile summary.",'
                '"support_status":"supported","fact_refs":["skill_1"]}]}'
            ),
            "done": True,
        }
    )
    gateway = OllamaGateway(
        base_url="http://ollama.local",
        structured_model="phi3:mini",
        reasoning_model="llama3.1:8b",
        client=client,
    )

    result = gateway.enhance_resume_for_job(
        {
            "resume_fact_ids": ["skill_1"],
            "resume_facts": [{"fact_id": "skill_1", "text": "Python APIs"}],
        }
    )

    suggestion = result.payload.suggestions[0]
    assert suggestion.suggestion_id == "summary_one"
    assert suggestion.target_section == "Summary"
    assert suggestion.suggested_text == "Mention Python APIs in the profile summary."
    assert suggestion.supporting_resume_fact_refs == ["skill_1"]


def test_enhance_resume_for_job_downgrades_supported_claims_without_fact_refs() -> None:
    client = FakeJsonHttpClient(
        response={
            "model": "llama3.1:8b",
            "response": (
                '{"suggestions":[{"suggestion_id":"summary_1",'
                '"target_section":"Summary",'
                '"suggested_text":"Claim Kubernetes ownership.",'
                '"truthfulness_status":"supported",'
                '"supporting_resume_fact_refs":[]}]}'
            ),
            "done": True,
        }
    )
    gateway = OllamaGateway(
        base_url="http://ollama.local",
        structured_model="phi3:mini",
        reasoning_model="llama3.1:8b",
        client=client,
    )

    result = gateway.enhance_resume_for_job(
        {
            "job": {"title": "Backend Engineer"},
            "resume_fact_ids": ["skill_1"],
        }
    )

    assert result.validation_status == "validated"
    assert result.payload.suggestions[0].truthfulness_status == "unsupported_do_not_claim"
    assert result.payload.suggestions[0].supporting_resume_fact_refs == []
