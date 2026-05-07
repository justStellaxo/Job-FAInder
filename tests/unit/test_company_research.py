from __future__ import annotations

from dataclasses import dataclass, field

from jobfinder_core import JobPosting
from jobfinder_worker.company_research import build_company_research
from jobfinder_worker.fetchers import WebSearchResult


def _job(company_name: str = "Acme AI") -> JobPosting:
    return JobPosting(
        source_name="web-search",
        external_job_id="job-1",
        canonical_url="https://acme.example.com/jobs/platform-engineer",
        company_name=company_name,
        title="Platform Engineer",
        location_raw="Berlin, Germany",
        location_normalized="berlin germany",
        remote_type="hybrid",
        description_text="Build Python platform services for AI evaluation workflows.",
        required_skills=["python", "platform engineering"],
    )


@dataclass
class FakeCompanyResearchGateway:
    calls: list[dict[str, object]] = field(default_factory=list)

    def summarize_company_research(self, context):
        self.calls.append(context)
        return {
            "summary": "Acme AI builds evaluation tooling for AI platform teams.",
            "industry": "Applied AI",
            "product_domain": "AI evaluation tooling",
            "headquarters": "Berlin, Germany",
            "size_hint": None,
            "hiring_relevance_notes": "Relevant for Python platform engineering profiles.",
            "claims": [
                {
                    "claim_type": "company_domain",
                    "claim_text": "Acme AI works on AI evaluation tooling.",
                    "source_url": "https://acme.example.com/about",
                    "confidence": 0.82,
                }
            ],
        }


def test_company_research_uses_web_evidence_and_ollama_agent_payload() -> None:
    gateway = FakeCompanyResearchGateway()
    web_results = (
        WebSearchResult(
            title="About Acme AI",
            url="https://acme.example.com/about",
            snippet="Acme AI builds AI evaluation tooling from Berlin.",
            source_name="brave",
        ),
    )

    result = build_company_research(
        _job(),
        research_gateway=gateway,
        web_search_results=web_results,
    )

    assert gateway.calls
    assert gateway.calls[0]["company_name"] == "Acme AI"
    assert result.summary == "Acme AI builds evaluation tooling for AI platform teams."
    assert result.industry == "Applied AI"
    assert result.product_domain == "AI evaluation tooling"
    assert result.headquarters == "Berlin, Germany"
    assert result.hiring_relevance_notes == "Relevant for Python platform engineering profiles."
    assert {item.evidence_kind for item in result.evidence_items} == {
        "job_posting",
        "company_web_search",
    }
    assert result.evidence_claims[-1].verification_status == "agent_summarized"
    assert result.evidence_claims[-1].source_url == "https://acme.example.com/about"


def test_company_research_keeps_catalog_profile_and_adds_web_evidence() -> None:
    web_results = (
        WebSearchResult(
            title="Signal Stack careers",
            url="https://signalstack.example.com/careers",
            snippet="Signal Stack is hiring platform engineers.",
            source_name="brave",
        ),
    )

    result = build_company_research(
        _job("Signal Stack"),
        web_search_results=web_results,
    )

    assert result.company_name == "Signal Stack"
    assert result.summary.startswith("Signal Stack builds internal platform")
    assert [item.evidence_kind for item in result.evidence_items].count("company_web_search") == 1
