from __future__ import annotations

from collections.abc import Mapping, Sequence
from dataclasses import dataclass
from typing import Any, Protocol, cast
from urllib.parse import urlparse

from jobfinder_api.config import settings
from jobfinder_core.models import JobPosting
from jobfinder_worker.fetchers import (
    WebSearchResult,
    fetch_web_search_results,
    is_web_search_configured,
)


@dataclass(frozen=True, slots=True)
class EvidenceRecord:
    evidence_kind: str
    source_url: str
    title: str
    snippet: str


@dataclass(frozen=True, slots=True)
class CompanyLocationRecord:
    location_name: str
    location_scope: str
    city: str | None
    region: str | None
    country: str | None
    confidence: float
    source_url: str
    evidence_text: str


@dataclass(frozen=True, slots=True)
class EvidenceClaimRecord:
    claim_type: str
    claim_subject: str
    claim_text: str
    location_scope: str | None
    confidence: float
    verification_status: str
    source_url: str
    location_name: str | None = None


@dataclass(frozen=True, slots=True)
class RelationshipRecord:
    related_company_name: str
    relationship_type: str
    confidence: float
    source_url: str
    evidence_text: str
    related_company_website_url: str | None = None
    related_company_summary: str | None = None
    related_company_domain: str | None = None
    related_company_headquarters: str | None = None
    related_company_industry: str | None = None
    direction: str = "outgoing"


@dataclass(frozen=True, slots=True)
class CompanyResearchResult:
    company_name: str
    website_url: str | None
    industry: str | None
    product_domain: str | None
    headquarters: str | None
    size_hint: str | None
    summary: str
    hiring_relevance_notes: str | None
    evidence_items: tuple[EvidenceRecord, ...]
    relationships: tuple[RelationshipRecord, ...]
    locations: tuple[CompanyLocationRecord, ...] = ()
    evidence_claims: tuple[EvidenceClaimRecord, ...] = ()


class CompanyResearchGateway(Protocol):
    def summarize_company_research(self, context: Mapping[str, Any]) -> object: ...


def _normalize_company_name(value: str) -> str:
    return " ".join(value.lower().strip().split())


def _domain_from_url(url: str | None) -> str | None:
    if not url:
        return None
    hostname = urlparse(url).hostname
    return hostname.lower() if hostname else None


def _result_payload(result: object) -> Mapping[str, Any]:
    payload = getattr(result, "payload", result)
    return payload if isinstance(payload, Mapping) else {}


def _company_search_query(job: JobPosting) -> str:
    domain = _domain_from_url(str(job.canonical_url)) or ""
    parts = [
        f'"{job.company_name}"',
        "company",
        "about",
        "headquarters",
        "product",
        "industry",
        domain,
    ]
    return " ".join(part for part in parts if part)


def _fetch_company_web_results(job: JobPosting) -> tuple[WebSearchResult, ...]:
    if not (settings.company_research_web_enabled or settings.web_search_enabled):
        return ()
    provider = settings.web_search_provider
    if not is_web_search_configured(provider):
        return ()
    results = fetch_web_search_results(
        provider,
        _company_search_query(job),
        settings.company_research_web_max_results,
    )
    return tuple(cast(list[WebSearchResult], results))


def _web_result_evidence(results: Sequence[WebSearchResult]) -> tuple[EvidenceRecord, ...]:
    return tuple(
        EvidenceRecord(
            evidence_kind="company_web_search",
            source_url=result.url,
            title=result.title,
            snippet=result.snippet,
        )
        for result in results
    )


def _job_evidence(job: JobPosting) -> EvidenceRecord:
    return EvidenceRecord(
        evidence_kind="job_posting",
        source_url=str(job.canonical_url),
        title=f"{job.company_name} job posting",
        snippet=job.description_text,
    )


def _company_research_context(
    job: JobPosting,
    *,
    website_url: str | None,
    web_results: Sequence[WebSearchResult],
) -> dict[str, object]:
    return {
        "company_name": job.company_name,
        "website_url": website_url,
        "job": {
            "title": job.title,
            "canonical_url": str(job.canonical_url),
            "location_raw": job.location_raw,
            "remote_type": job.remote_type,
            "required_skills": list(job.required_skills),
            "description_text": job.description_text[:4000],
        },
        "web_search_results": [
            {
                "title": result.title,
                "url": result.url,
                "snippet": result.snippet,
                "source_name": result.source_name,
            }
            for result in web_results
        ],
    }


def _agent_payload(
    gateway: CompanyResearchGateway | None,
    context: Mapping[str, Any],
) -> Mapping[str, Any]:
    if gateway is None:
        return {}
    try:
        return _result_payload(gateway.summarize_company_research(context))
    except Exception:
        return {}


def _agent_claims(
    company_name: str,
    payload: Mapping[str, Any],
    fallback_url: str,
) -> tuple[EvidenceClaimRecord, ...]:
    claims = payload.get("claims")
    if not isinstance(claims, Sequence) or isinstance(claims, str | bytes):
        return ()
    records: list[EvidenceClaimRecord] = []
    for item in claims:
        if not isinstance(item, Mapping):
            continue
        claim_text = item.get("claim_text")
        if not isinstance(claim_text, str) or not claim_text.strip():
            continue
        claim_type = item.get("claim_type")
        source_url = item.get("source_url")
        confidence = item.get("confidence", 0.7)
        try:
            confidence_float = float(confidence)
        except (TypeError, ValueError):
            confidence_float = 0.7
        records.append(
            EvidenceClaimRecord(
                claim_type=claim_type.strip()
                if isinstance(claim_type, str) and claim_type.strip()
                else "company_background",
                claim_subject=company_name,
                claim_text=claim_text.strip(),
                location_scope=None,
                confidence=min(max(confidence_float, 0.0), 1.0),
                verification_status="agent_summarized",
                source_url=source_url.strip()
                if isinstance(source_url, str) and source_url.strip()
                else fallback_url,
            )
        )
    return tuple(records)


def _text_or_none(payload: Mapping[str, Any], key: str) -> str | None:
    value = payload.get(key)
    return value.strip() if isinstance(value, str) and value.strip() else None


COMPANY_CATALOG: dict[str, CompanyResearchResult] = {
    "signal stack": CompanyResearchResult(
        company_name="Signal Stack",
        website_url="https://signalstack.example.com",
        industry="Developer Tooling",
        product_domain="Platform observability and backend infrastructure",
        headquarters="Berlin, Germany",
        size_hint="50-200",
        summary=(
            "Signal Stack builds internal platform and backend tooling for engineering teams "
            "with a focus on Python services, observability, and operational reliability."
        ),
        hiring_relevance_notes=(
            "Strong match for backend and platform profiles targeting Python, FastAPI, and "
            "operational product work."
        ),
        evidence_items=(
            EvidenceRecord(
                evidence_kind="company_profile",
                source_url="https://signalstack.example.com/about",
                title="Signal Stack company profile",
                snippet=(
                    "Signal Stack describes itself as a platform engineering company focused on "
                    "backend reliability and developer tooling."
                ),
            ),
        ),
        locations=(
            CompanyLocationRecord(
                location_name="Berlin, Germany",
                location_scope="company_headquarters",
                city="Berlin",
                region="Berlin",
                country="Germany",
                confidence=0.85,
                source_url="https://signalstack.example.com/about",
                evidence_text="Company profile lists Berlin, Germany as headquarters.",
            ),
        ),
        evidence_claims=(
            EvidenceClaimRecord(
                claim_type="company_domain",
                claim_subject="Signal Stack",
                claim_text=(
                    "Signal Stack focuses on platform observability and backend infrastructure."
                ),
                location_scope=None,
                confidence=0.86,
                verification_status="verified",
                source_url="https://signalstack.example.com/about",
            ),
        ),
        relationships=(),
    ),
    "nextrole labs": CompanyResearchResult(
        company_name="NextRole Labs",
        website_url="https://nextrolelabs.example.com",
        industry="Applied AI Infrastructure",
        product_domain="AI platform tooling, retrieval systems, and evaluation workflows",
        headquarters="Munich, Germany",
        size_hint="20-80",
        summary=(
            "NextRole Labs builds internal AI platform systems around retrieval, evaluation, "
            "and model-enabled developer workflows."
        ),
        hiring_relevance_notes=(
            "High relevance for roles involving Python, FastAPI, LLMOps, and platform "
            "engineering in applied AI teams."
        ),
        evidence_items=(
            EvidenceRecord(
                evidence_kind="company_profile",
                source_url="https://nextrolelabs.example.com/platform",
                title="NextRole Labs platform overview",
                snippet=(
                    "Public positioning centers on AI platform services, evaluation tooling, "
                    "retrieval pipelines, and internal enablement systems."
                ),
            ),
        ),
        locations=(
            CompanyLocationRecord(
                location_name="Munich, Germany",
                location_scope="job_location",
                city="Munich",
                region="Bavaria",
                country="Germany",
                confidence=0.82,
                source_url="https://nextrolelabs.example.com/platform",
                evidence_text="The platform role is associated with Munich, Germany.",
            ),
        ),
        evidence_claims=(
            EvidenceClaimRecord(
                claim_type="company_domain",
                claim_subject="NextRole Labs",
                claim_text="NextRole Labs works on AI platform tooling and evaluation workflows.",
                location_scope=None,
                confidence=0.86,
                verification_status="verified",
                source_url="https://nextrolelabs.example.com/platform",
            ),
        ),
        relationships=(
            RelationshipRecord(
                related_company_name="NextRole Group",
                relationship_type="subsidiary",
                confidence=0.71,
                source_url="https://nextrolelabs.example.com/about",
                evidence_text=(
                    "Company profile states that NextRole Labs operates as the applied AI product "
                    "subsidiary within NextRole Group."
                ),
                related_company_website_url="https://nextrolegroup.example.com",
                related_company_summary=(
                    "NextRole Group is the holding entity for a portfolio of hiring and developer "
                    "workflow products."
                ),
                related_company_domain="Hiring infrastructure and developer workflow products",
                related_company_headquarters="Berlin, Germany",
                related_company_industry="Software",
            ),
        ),
    ),
}


def build_company_research(
    job: JobPosting,
    *,
    research_gateway: CompanyResearchGateway | None = None,
    web_search_results: Sequence[WebSearchResult] | None = None,
    web_cache: dict[str, tuple[WebSearchResult, ...]] | None = None,
) -> CompanyResearchResult:
    if web_cache is not None and web_search_results is None:
        query = _company_search_query(job)
        if query not in web_cache:
            try:
                web_cache[query] = _fetch_company_web_results(job)
            except (ValueError, OSError, TypeError):
                web_cache[query] = ()
        web_search_results = web_cache[query]
    effective_web_results = (
        tuple(web_search_results)
        if web_search_results is not None
        else _fetch_company_web_results(job)
    )
    web_evidence = _web_result_evidence(effective_web_results)
    normalized_name = _normalize_company_name(job.company_name)
    profile = COMPANY_CATALOG.get(normalized_name)
    if profile is not None:
        return CompanyResearchResult(
            company_name=profile.company_name,
            website_url=profile.website_url,
            industry=profile.industry,
            product_domain=profile.product_domain,
            headquarters=profile.headquarters,
            size_hint=profile.size_hint,
            summary=profile.summary,
            hiring_relevance_notes=profile.hiring_relevance_notes,
            evidence_items=profile.evidence_items + (_job_evidence(job),) + web_evidence,
            locations=profile.locations,
            evidence_claims=profile.evidence_claims,
            relationships=profile.relationships,
        )

    inferred_domain = _domain_from_url(str(job.canonical_url))
    website_url = f"https://{inferred_domain}" if inferred_domain else None
    context = _company_research_context(
        job,
        website_url=website_url,
        web_results=effective_web_results,
    )
    payload = _agent_payload(research_gateway, context)
    fallback_url = effective_web_results[0].url if effective_web_results else str(job.canonical_url)
    skills_summary = ", ".join(job.required_skills[:4]) or "general engineering work"
    inferred_summary = (
        f"{job.company_name} is represented in the current search corpus by a {job.title} role. "
        f"The posting emphasizes {skills_summary}."
    )
    summary = _text_or_none(payload, "summary") or inferred_summary
    product_domain = _text_or_none(payload, "product_domain")
    if product_domain is None and effective_web_results:
        product_domain = "Summarized from search result snippets"
    return CompanyResearchResult(
        company_name=job.company_name,
        website_url=website_url,
        industry=_text_or_none(payload, "industry") or "Unknown",
        product_domain=product_domain or "Undetermined from source corpus",
        headquarters=_text_or_none(payload, "headquarters"),
        size_hint=_text_or_none(payload, "size_hint"),
        summary=summary,
        hiring_relevance_notes=_text_or_none(payload, "hiring_relevance_notes")
        or (
            "Needs manual review because company research is inferred from job data "
            "and available search snippets."
        ),
        evidence_items=(_job_evidence(job),) + web_evidence,
        locations=(
            CompanyLocationRecord(
                location_name=job.location_raw,
                location_scope="job_location",
                city=None,
                region=None,
                country=None,
                confidence=0.55,
                source_url=str(job.canonical_url),
                evidence_text=(
                    "Location is inferred from the job posting only and is not a "
                    "headquarters claim."
                ),
            ),
        ),
        evidence_claims=(
            EvidenceClaimRecord(
                claim_type="job_location",
                claim_subject=job.company_name,
                claim_text=f"The posting is associated with {job.location_raw}.",
                location_scope="job_location",
                confidence=0.55,
                verification_status="inferred",
                source_url=str(job.canonical_url),
                location_name=job.location_raw,
            ),
        )
        + _agent_claims(job.company_name, payload, fallback_url),
        relationships=(),
    )
