from __future__ import annotations

import json

import httpx
import pytest
from pydantic import SecretStr

from jobfinder_core import JobPosting
from jobfinder_worker.openai_agent import (
    CompanyResearchError,
    JobExtractionError,
    OpenAIGateway,
    ProviderError,
    ResumeParseError,
)


class SequentialJsonHttpClient:
    def __init__(self, responses):
        self.responses = responses
        self.calls = []

    def __call__(self, request):
        self.calls.append((str(request.url), json.loads(request.content)))
        if "text" in self.calls[-1][1]:
            assert "JSON" in self.calls[-1][1]["input"]
        data = self.responses.pop(0) if len(self.responses) > 1 else self.responses[0]
        part = {"type": "output_text", "text": data["response"]}
        return httpx.Response(
            200,
            json={
                "status": "completed",
                "output": [{"type": "reasoning"}, {"type": "message", "content": [part]}],
            },
        )


class FakeJsonHttpClient(SequentialJsonHttpClient):
    def __init__(self, response):
        super().__init__([response])


def test_responses_request_and_safe_metadata():
    def respond(request):
        assert request.url == "https://api.openai.com/v1/responses"
        assert request.headers["Authorization"] == "Bearer dummy"
        body = json.loads(request.content)
        assert body["store"] is False
        assert body["input"] == "sample"
        assert body["model"] == "gpt-6.2-sol"
        return FakeJsonHttpClient({"response": "done"})(request)

    gateway = OpenAIGateway(
        model="gpt-6.2-sol", api_key=SecretStr("dummy"), transport=httpx.MockTransport(respond)
    )
    result = gateway.generate("probe", "sample")
    assert result.content == "done"
    assert "dummy" not in repr(result)
    assert "raw_response" not in result.response_metadata


@pytest.mark.parametrize("status", [302, 401, 429, 500])
def test_error_redaction(status):
    def respond(request):
        return httpx.Response(status, text="sensitive", headers={"location": "https://example.org"})

    gateway = OpenAIGateway(
        model="test", api_key=SecretStr("dummy"), transport=httpx.MockTransport(respond)
    )
    with pytest.raises(ProviderError, match=str(status)) as exc:
        gateway.generate("probe", "sample")
    assert "sensitive" not in str(exc.value)


@pytest.mark.parametrize("mode", ["timeout", "incomplete", "refusal", "missing"])
def test_reject_unusable_responses(mode):
    def respond(request):
        if mode == "timeout":
            raise httpx.ReadTimeout("timeout")
        return httpx.Response(
            200,
            json={
                "status": "incomplete" if mode == "incomplete" else "completed",
                "output": [{"type": "message", "content": [{"type": mode}]}],
            },
        )

    gateway = OpenAIGateway(
        model="test", api_key=SecretStr("dummy"), transport=httpx.MockTransport(respond)
    )
    with pytest.raises(ProviderError):
        gateway.generate("probe", "sample")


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
    gateway = OpenAIGateway(
        model="test-model",
        api_key=SecretStr("test"),
        transport=httpx.MockTransport(client),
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
    assert result.gateway_result.routing.model_name == "test-model"
    assert client.calls[0][1]["text"]["format"]["type"] == "json_object"


def test_summarize_company_research_rejects_empty_summary() -> None:
    client = FakeJsonHttpClient(response={"response": '{"summary": ""}', "done": True})
    gateway = OpenAIGateway(
        model="test-model",
        api_key=SecretStr("test"),
        transport=httpx.MockTransport(client),
    )

    with pytest.raises(CompanyResearchError) as exc_info:
        gateway.summarize_company_research({"company_name": "Acme"})

    assert exc_info.value.validation_status == "invalid_payload"


def test_summarize_company_research_retries_without_json_format() -> None:
    client = SequentialJsonHttpClient(
        responses=[
            {"response": "{}", "done": True},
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
    gateway = OpenAIGateway(
        model="test-model",
        api_key=SecretStr("test"),
        transport=httpx.MockTransport(client),
    )

    result = gateway.summarize_company_research({"company_name": "Acme"})

    assert result.payload["summary"] == "Acme builds AI tooling."
    assert len(client.calls) == 2
    assert client.calls[0][1]["text"]["format"]["type"] == "json_object"
    assert "text" not in client.calls[1][1]


def test_extract_job_validates_structured_payload() -> None:
    client = FakeJsonHttpClient(
        response={
            "model": "test-model",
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
    gateway = OpenAIGateway(
        model="test-model",
        api_key=SecretStr("test"),
        transport=httpx.MockTransport(client),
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
    assert client.calls[0][1]["text"]["format"]["type"] == "json_object"


def test_extract_job_wraps_invalid_payloads_with_metadata() -> None:
    client = FakeJsonHttpClient(
        response={
            "model": "test-model",
            "response": '{"company_name":"Signal Stack"}',
            "done": True,
        }
    )
    gateway = OpenAIGateway(
        model="test-model",
        api_key=SecretStr("test"),
        transport=httpx.MockTransport(client),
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
            "model": "test-model",
            "response": (
                '{"facts":[{"fact_id":" Skill 1 ","category":"Skill",'
                '"text":"Python APIs with FastAPI",'
                '"source_span":{"start":6,"end":30,"text":"Python APIs with FastAPI"}}]}'
            ),
            "done": True,
        }
    )
    clock_values = iter([20.0, 20.08])
    gateway = OpenAIGateway(
        model="test-model",
        api_key=SecretStr("test"),
        transport=httpx.MockTransport(client),
        clock=lambda: next(clock_values),
    )

    result = gateway.parse_resume("Built Python APIs with FastAPI.")

    assert result.payload.facts[0].fact_id == "skill_1"
    assert result.prompt_version == "resume_parse_v1"
    assert result.validation_status == "validated"
    assert result.gateway_result.routing.route_name == "structured"
    assert client.calls[0][1]["text"]["format"]["type"] == "json_object"


def test_parse_resume_wraps_invalid_source_spans_with_metadata() -> None:
    client = FakeJsonHttpClient(
        response={
            "model": "test-model",
            "response": (
                '{"facts":[{"fact_id":"skill_1","category":"Skill","text":"Ruby",'
                '"source_span":{"start":0,"end":5,"text":"Java"}}]}'
            ),
            "done": True,
        }
    )
    gateway = OpenAIGateway(
        model="test-model",
        api_key=SecretStr("test"),
        transport=httpx.MockTransport(client),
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
    gateway = OpenAIGateway(
        model="test-model",
        api_key=SecretStr("test"),
        transport=httpx.MockTransport(client),
    )

    result = gateway.parse_resume("Built Python APIs.")

    assert result.validation_status == "validated"
    assert result.payload.facts[0].source_span.start == 6
    assert result.payload.facts[0].source_span.end == 12


def test_enhance_resume_for_job_validates_truthfulness_refs() -> None:
    client = FakeJsonHttpClient(
        response={
            "model": "test-model",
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
    gateway = OpenAIGateway(
        model="test-model",
        api_key=SecretStr("test"),
        transport=httpx.MockTransport(client),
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
    assert client.calls[0][1]["text"]["format"]["type"] == "json_object"


def test_enhance_resume_for_job_retries_without_json_format() -> None:
    client = SequentialJsonHttpClient(
        responses=[
            {"response": "{}", "done": True},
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
    gateway = OpenAIGateway(
        model="test-model",
        api_key=SecretStr("test"),
        transport=httpx.MockTransport(client),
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
    assert client.calls[0][1]["text"]["format"]["type"] == "json_object"
    assert "text" not in client.calls[1][1]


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
    gateway = OpenAIGateway(
        model="test-model",
        api_key=SecretStr("test"),
        transport=httpx.MockTransport(client),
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
            "model": "test-model",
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
    gateway = OpenAIGateway(
        model="test-model",
        api_key=SecretStr("test"),
        transport=httpx.MockTransport(client),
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
