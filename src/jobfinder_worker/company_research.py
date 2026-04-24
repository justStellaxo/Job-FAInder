from __future__ import annotations

from dataclasses import dataclass
from urllib.parse import urlparse

from jobfinder_core.models import JobPosting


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


def _normalize_company_name(value: str) -> str:
    return " ".join(value.lower().strip().split())


def _domain_from_url(url: str | None) -> str | None:
    if not url:
        return None
    hostname = urlparse(url).hostname
    return hostname.lower() if hostname else None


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
                    "Signal Stack focuses on platform observability and backend "
                    "infrastructure."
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


def build_company_research(job: JobPosting) -> CompanyResearchResult:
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
            evidence_items=profile.evidence_items
            + (
                EvidenceRecord(
                    evidence_kind="job_posting",
                    source_url=str(job.canonical_url),
                    title=f"{job.company_name} job posting",
                    snippet=job.description_text,
                ),
            ),
            locations=profile.locations,
            evidence_claims=profile.evidence_claims,
            relationships=profile.relationships,
        )

    inferred_domain = _domain_from_url(str(job.canonical_url))
    skills_summary = ", ".join(job.required_skills[:4]) or "general engineering work"
    inferred_summary = (
        f"{job.company_name} is represented in the current search corpus by a {job.title} role. "
        f"The posting emphasizes {skills_summary}."
    )
    return CompanyResearchResult(
        company_name=job.company_name,
        website_url=f"https://{inferred_domain}" if inferred_domain else None,
        industry="Unknown",
        product_domain="Undetermined from source corpus",
        headquarters=None,
        size_hint=None,
        summary=inferred_summary,
        hiring_relevance_notes=(
            "Needs manual review because company research is inferred from job data only."
        ),
        evidence_items=(
            EvidenceRecord(
                evidence_kind="job_posting",
                source_url=str(job.canonical_url),
                title=f"{job.company_name} job posting",
                snippet=job.description_text,
            ),
        ),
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
        ),
        relationships=(),
    )
