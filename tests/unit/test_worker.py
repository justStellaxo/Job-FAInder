from dataclasses import dataclass, field

import pytest
from sqlalchemy import select

from jobfinder_api.models import (
    CompanyLocationORM,
    CompanyORM,
    CompanyRelationshipORM,
    SearchRunResultORM,
    WebEvidenceORM,
)
from jobfinder_api.schemas.search_profiles import SearchProfileCreate
from jobfinder_api.schemas.search_runs import SearchRunCreate
from jobfinder_api.services.search_profiles import create_search_profile
from jobfinder_api.services.search_runs import (
    create_search_run,
    get_search_run,
    list_search_run_events,
    list_search_run_results,
)
from jobfinder_worker.company_research import CompanyResearchResult, EvidenceClaimRecord
from jobfinder_worker.fetchers import fetch_jobs_for_source
from jobfinder_worker.llm_contracts import JobExtractionPayload
from jobfinder_worker.main import run_pipeline_preview, run_search_run
from jobfinder_worker.openai_agent import (
    JobExtractionError,
    JobExtractionResult,
    OpenAIGatewayResult,
    OpenAITiming,
    RoutingDecision,
)
from jobfinder_worker.search_runs import _attach_evidence_claims


@dataclass
class FakeOpenAIGateway:
    payload: JobExtractionPayload
    calls: int = 0

    def extract_job(self, job) -> JobExtractionResult:
        self.calls += 1
        return JobExtractionResult(
            payload=self.payload,
            prompt_version="job_extraction_v1",
            validation_status="validated",
            gateway_result=OpenAIGatewayResult(
                task_type="job_extraction",
                prompt=f"extract {job.external_job_id}",
                content="{}",
                routing=RoutingDecision(
                    task_type="job_extraction",
                    model_name="gpt-6.2-sol",
                    route_name="structured",
                    reason="task type maps to the structured extraction model",
                ),
                timing=OpenAITiming(started_at_s=1.0, finished_at_s=1.1, latency_ms=100.0),
                request_metadata={},
                response_metadata={},
            ),
        )


@dataclass
class FailingOpenAIGateway:
    calls: int = 0

    def extract_job(self, job) -> JobExtractionResult:
        self.calls += 1
        gateway_result = OpenAIGatewayResult(
            task_type="job_extraction",
            prompt=f"extract {job.external_job_id}",
            content="not-json",
            routing=RoutingDecision(
                task_type="job_extraction",
                model_name="gpt-6.2-sol",
                route_name="structured",
                reason="task type maps to the structured extraction model",
            ),
            timing=OpenAITiming(started_at_s=2.0, finished_at_s=2.2, latency_ms=200.0),
            request_metadata={},
            response_metadata={"raw_response": {"response": "not-json"}},
        )
        raise JobExtractionError(
            "Job extraction response failed validation: invalid json",
            prompt_version="job_extraction_v1",
            validation_status="invalid_payload",
            gateway_result=gateway_result,
        )


@dataclass
class MappingOpenAIGateway:
    payloads: dict[str, JobExtractionPayload]
    latencies_ms: dict[str, float] = field(default_factory=dict)
    calls: list[str] = field(default_factory=list)

    def extract_job(self, job) -> JobExtractionResult:
        self.calls.append(job.external_job_id)
        payload = self.payloads[job.external_job_id]
        latency_ms = self.latencies_ms.get(job.external_job_id, 100.0)
        return JobExtractionResult(
            payload=payload,
            prompt_version="job_extraction_v1",
            validation_status="validated",
            gateway_result=OpenAIGatewayResult(
                task_type="job_extraction",
                prompt=f"extract {job.external_job_id}",
                content=payload.model_dump_json(),
                routing=RoutingDecision(
                    task_type="job_extraction",
                    model_name="gpt-6.2-sol",
                    route_name="structured",
                    reason="task type maps to the structured extraction model",
                ),
                timing=OpenAITiming(
                    started_at_s=1.0,
                    finished_at_s=1.0 + (latency_ms / 1000.0),
                    latency_ms=latency_ms,
                ),
                request_metadata={"job_id": job.external_job_id},
                response_metadata={"raw_response": {"response": payload.model_dump_json()}},
            ),
        )


def test_attach_evidence_claims_links_matching_source_and_location() -> None:
    company = CompanyORM(id="company-1", name="Acme AI", normalized_name="acme ai")
    result = SearchRunResultORM()
    berlin_evidence = WebEvidenceORM(
        id="evidence-berlin",
        company_id=company.id,
        evidence_kind="job_posting",
        source_url="https://acme.example.com/jobs/berlin",
        title="Berlin role",
        snippet="Berlin AI platform role.",
    )
    munich_evidence = WebEvidenceORM(
        id="evidence-munich",
        company_id=company.id,
        evidence_kind="job_posting",
        source_url="https://acme.example.com/jobs/munich",
        title="Munich role",
        snippet="Munich AI platform role.",
    )
    about_evidence = WebEvidenceORM(
        id="evidence-about",
        company_id=company.id,
        evidence_kind="company_profile",
        source_url="https://acme.example.com/about",
        title="About Acme AI",
        snippet="Acme AI builds evaluation tooling.",
    )
    result.evidence_items.extend([berlin_evidence, munich_evidence, about_evidence])

    berlin_location = CompanyLocationORM(
        id="location-berlin",
        company_id=company.id,
        location_name="Berlin, Germany",
        location_scope="job_location",
        city="Berlin",
        region="Berlin",
        country="Germany",
        source_url="https://acme.example.com/jobs/berlin",
    )
    munich_location = CompanyLocationORM(
        id="location-munich",
        company_id=company.id,
        location_name="Munich, Germany",
        location_scope="job_location",
        city="Munich",
        region="Bavaria",
        country="Germany",
        source_url="https://acme.example.com/jobs/munich",
    )
    company_research = CompanyResearchResult(
        company_name="Acme AI",
        website_url="https://acme.example.com",
        industry="Software",
        product_domain="AI evaluation tooling",
        headquarters=None,
        size_hint=None,
        summary="Acme AI builds evaluation tooling.",
        hiring_relevance_notes=None,
        evidence_items=(),
        relationships=(),
        evidence_claims=(
            EvidenceClaimRecord(
                claim_type="berlin_role",
                claim_subject="Acme AI Berlin",
                claim_text="The Berlin, Germany posting is for AI platform work.",
                location_scope="job_location",
                confidence=0.82,
                verification_status="verified",
                source_url="https://acme.example.com/jobs/berlin/",
                location_name="Berlin, Germany",
            ),
            EvidenceClaimRecord(
                claim_type="company_domain",
                claim_subject="Acme AI",
                claim_text="Acme AI builds evaluation tooling.",
                location_scope=None,
                confidence=0.9,
                verification_status="verified",
                source_url="https://acme.example.com/about",
            ),
            EvidenceClaimRecord(
                claim_type="ambiguous_location",
                claim_subject="Acme AI",
                claim_text="The posting is associated with a German office.",
                location_scope="job_location",
                confidence=0.5,
                verification_status="needs_verification",
                source_url="https://acme.example.com/about",
            ),
        ),
    )

    _attach_evidence_claims(
        result,
        company,
        {
            berlin_location.location_name: berlin_location,
            munich_location.location_name: munich_location,
        },
        company_research,
    )

    claims_by_type = {claim.claim_type: claim for claim in result.evidence_claims}
    assert claims_by_type["berlin_role"].web_evidence is berlin_evidence
    assert claims_by_type["berlin_role"].company_location is berlin_location
    assert claims_by_type["company_domain"].web_evidence is about_evidence
    assert claims_by_type["company_domain"].company_location is None
    assert claims_by_type["ambiguous_location"].web_evidence is about_evidence
    assert claims_by_type["ambiguous_location"].company_location is None


def test_worker_pipeline_preview_reports_expected_counts() -> None:
    result = run_pipeline_preview()

    assert result["input_jobs"] == 2
    assert result["unique_jobs"] == 1
    assert result["duplicate_groups"] == 1
    assert result["scored_jobs"][0]["score"] >= 75.0


def test_fetch_jobs_for_source_uses_registered_fetchers() -> None:
    greenhouse_jobs = fetch_jobs_for_source("greenhouse")
    lever_jobs = fetch_jobs_for_source("lever")
    modern_jobs = fetch_jobs_for_source("modern-platform")
    company_jobs = fetch_jobs_for_source("company-careers")

    assert len(greenhouse_jobs) == 1
    assert greenhouse_jobs[0].source_name == "greenhouse"
    assert len(lever_jobs) == 1
    assert lever_jobs[0].source_name == "lever"
    assert len(modern_jobs) == 2
    assert modern_jobs[0].source_name == "modern-platform"
    assert company_jobs == []


def test_run_search_run_updates_persisted_statuses(db_session) -> None:
    profile = create_search_profile(
        db_session,
        SearchProfileCreate(
            name="Worker Run",
            target_titles=["Python Backend Developer"],
            required_skills=["python"],
        ),
    )
    search_run = create_search_run(
        db_session,
        SearchRunCreate(
            search_profile_id=profile.id,
            source_names=["greenhouse", "lever", "company-careers"],
        ),
    )

    result = run_search_run(search_run.id, session=db_session)

    assert result["status"] == "completed"
    assert result["input_jobs"] == 2
    assert result["unique_jobs"] == 1
    assert result["persisted_results"] == 1
    assert result["llm_enabled"] is False
    assert result["llm_enriched_jobs"] == 0
    assert result["llm_failed_jobs"] == 0

    results = list_search_run_results(db_session, search_run.id)
    assert len(results) == 1
    assert results[0].search_run_id == search_run.id
    assert results[0].review_status == "unreviewed"
    assert results[0].review_notes is None
    assert results[0].company_id is not None
    assert results[0].company_summary is not None
    assert results[0].fit_explanation_summary is not None
    assert len(results[0].evidence_items) >= 1

    company = db_session.scalar(select(CompanyORM).where(CompanyORM.id == results[0].company_id))
    assert company is not None
    assert company.name == "Signal Stack"

    updated_run = get_search_run(db_session, search_run.id)
    assert updated_run is not None
    assert updated_run.status == "completed"
    assert updated_run.completed_at is not None
    assert updated_run.summary_json == result
    source_counts = {source.source_name: source.fetched_count for source in updated_run.sources}
    assert source_counts == {
        "greenhouse": 1,
        "lever": 1,
        "company-careers": 0,
    }
    assert [event.event_type for event in list_search_run_events(db_session, search_run.id)] == [
        "created",
        "running",
        "source_fetched",
        "source_fetched",
        "source_fetched",
        "results_upserted",
        "completed",
    ]


@pytest.mark.parametrize("limit", [0, 1])
def test_job_limit_preserves_all_results(db_session, monkeypatch, limit):
    from jobfinder_api.config import settings

    monkeypatch.setattr(settings, "ai_job_limit", limit)
    profile = create_search_profile(db_session, SearchProfileCreate(name="Budget test"))
    run = create_search_run(
        db_session,
        SearchRunCreate(search_profile_id=profile.id, source_names=["modern-platform"]),
    )
    gateway = FailingOpenAIGateway()
    summary = run_search_run(run.id, session=db_session, llm_gateway=gateway)
    assert gateway.calls == limit
    assert summary["llm_failed_jobs"] == limit
    assert summary["persisted_results"] == 2


def test_run_search_run_persists_scoring_from_search_profile(db_session) -> None:
    profile = create_search_profile(
        db_session,
        SearchProfileCreate(
            name="Worker Run Blacklist",
            target_titles=["Python Backend Developer"],
            required_skills=["python"],
            blacklisted_companies=["Signal Stack"],
        ),
    )
    search_run = create_search_run(
        db_session,
        SearchRunCreate(
            search_profile_id=profile.id,
            source_names=["greenhouse", "lever"],
        ),
    )

    result = run_search_run(search_run.id, session=db_session)

    assert result["status"] == "completed"
    assert result["persisted_results"] == 1

    results = list_search_run_results(db_session, search_run.id)
    assert len(results) == 1
    assert results[0].final_score == 0.0
    assert results[0].rules_score == 0.0
    assert results[0].reasons == ["Company is blacklisted."]
    assert results[0].missing_skills == ["python"]


def test_run_search_run_enriches_jobs_with_openai_extraction(db_session) -> None:
    profile = create_search_profile(
        db_session,
        SearchProfileCreate(
            name="Worker Run LLM",
            target_titles=["Principal Platform Engineer"],
            required_skills=["rust", "distributed systems"],
        ),
    )
    search_run = create_search_run(
        db_session,
        SearchRunCreate(
            search_profile_id=profile.id,
            source_names=["greenhouse"],
        ),
    )
    gateway = FakeOpenAIGateway(
        payload=JobExtractionPayload(
            company_name="Signal Stack",
            title="Principal Platform Engineer",
            location_raw="Remote - Germany",
            remote_type="remote",
            required_skills=["rust", "distributed systems"],
            summary="Platform role focused on distributed systems.",
        )
    )

    result = run_search_run(search_run.id, session=db_session, llm_gateway=gateway)

    assert result["status"] == "completed"
    assert result["llm_enabled"] is True
    assert result["llm_enriched_jobs"] == 1
    assert result["llm_failed_jobs"] == 0
    assert gateway.calls == 1

    results = list_search_run_results(db_session, search_run.id)
    assert len(results) == 1
    assert results[0].title == "Principal Platform Engineer"
    assert results[0].remote_type == "remote"
    assert results[0].required_skills == ["rust", "distributed systems"]
    assert results[0].llm_model == "gpt-6.2-sol"
    assert results[0].llm_task_type == "job_extraction"
    assert results[0].llm_route_name == "structured"
    assert results[0].llm_prompt_version == "job_extraction_v1"
    assert results[0].llm_validation_status == "validated"
    assert results[0].llm_latency_ms == pytest.approx(100.0)
    assert results[0].review_status == "unreviewed"


def test_run_search_run_persists_llm_failure_metadata_and_falls_back(db_session) -> None:
    profile = create_search_profile(
        db_session,
        SearchProfileCreate(
            name="Worker Run LLM Failure",
            target_titles=["Python Backend Developer"],
            required_skills=["python"],
        ),
    )
    search_run = create_search_run(
        db_session,
        SearchRunCreate(
            search_profile_id=profile.id,
            source_names=["greenhouse"],
        ),
    )
    gateway = FailingOpenAIGateway()

    result = run_search_run(search_run.id, session=db_session, llm_gateway=gateway)

    assert result["status"] == "completed"
    assert result["llm_enabled"] is True
    assert result["llm_enriched_jobs"] == 0
    assert result["llm_failed_jobs"] == 1
    assert gateway.calls == 1

    results = list_search_run_results(db_session, search_run.id)
    assert len(results) == 1
    assert results[0].llm_model == "gpt-6.2-sol"
    assert results[0].llm_prompt_version == "job_extraction_v1"
    assert results[0].llm_validation_status == "invalid_payload"
    assert results[0].llm_raw_response == {"response": "not-json"}


def test_run_search_run_processes_modern_fixture_pipeline_with_llm_metadata(db_session) -> None:
    profile = create_search_profile(
        db_session,
        SearchProfileCreate(
            name="Worker Run Modern Fixture",
            target_titles=[
                "Applied AI Platform Engineer",
                "Staff Platform Engineer",
                "Python Backend Developer",
            ],
            required_skills=["python", "fastapi", "llmops"],
            nice_to_have_skills=["vector search", "kubernetes"],
            remote_preferences=["remote", "hybrid"],
        ),
    )
    search_run = create_search_run(
        db_session,
        SearchRunCreate(
            search_profile_id=profile.id,
            source_names=["greenhouse", "lever", "modern-platform"],
        ),
    )
    gateway = MappingOpenAIGateway(
        payloads={
            "gh-001": JobExtractionPayload(
                company_name="Signal Stack",
                title="Python Backend Developer",
                location_raw="Berlin, Germany",
                remote_type="hybrid",
                required_skills=["python", "fastapi", "postgresql", "docker"],
                summary="Backend platform role.",
            ),
            "mp-001": JobExtractionPayload(
                company_name="NextRole Labs",
                title="Staff Platform Engineer",
                location_raw="Germany (Remote)",
                remote_type="remote",
                required_skills=["python", "kubernetes", "distributed systems", "observability"],
                summary="Platform reliability and Kubernetes ownership.",
            ),
            "mp-002": JobExtractionPayload(
                company_name="NextRole Labs",
                title="Applied AI Platform Engineer",
                location_raw="Munich, Germany",
                remote_type="hybrid",
                required_skills=["python", "fastapi", "llmops", "vector search", "evaluation"],
                summary="Applied AI platform and evaluation tooling.",
            ),
        },
        latencies_ms={"gh-001": 110.0, "mp-001": 140.0, "mp-002": 160.0},
    )

    result = run_search_run(search_run.id, session=db_session, llm_gateway=gateway)

    assert result["status"] == "completed"
    assert result["input_jobs"] == 4
    assert result["unique_jobs"] == 3
    assert result["duplicate_groups"] == 1
    assert result["persisted_results"] == 3
    assert result["llm_enabled"] is True
    assert result["llm_enriched_jobs"] == 2
    assert result["llm_failed_jobs"] == 0
    assert gateway.calls == ["gh-001", "mp-001", "mp-002"]

    results = list_search_run_results(db_session, search_run.id)
    assert [row.external_job_id for row in results] == ["mp-002", "gh-001", "mp-001"]
    assert [row.fit_band for row in results] == ["high", "medium", "medium"]
    assert results[0].final_score == pytest.approx(87.5)
    assert results[1].final_score == pytest.approx(73.33)
    assert results[2].final_score == pytest.approx(64.17)
    assert results[0].matching_skills == ["fastapi", "llmops", "python"]
    assert results[0].missing_skills == []
    assert results[0].llm_model == "gpt-6.2-sol"
    assert results[0].llm_task_type == "job_extraction"
    assert results[0].llm_route_name == "structured"
    assert results[0].llm_prompt_version == "job_extraction_v1"
    assert results[0].llm_latency_ms == pytest.approx(160.0)
    assert results[0].llm_validation_status == "validated"
    assert results[0].review_status == "unreviewed"
    assert results[0].company_summary is not None
    assert (
        results[0].company_domain
        == "AI platform tooling, retrieval systems, and evaluation workflows"
    )
    assert results[0].company_relationship_summary is not None
    assert len(results[0].evidence_items) >= 2
    assert results[0].llm_raw_response == {
        "response": (
            '{"company_name":"NextRole Labs","title":"Applied AI Platform Engineer",'
            '"location_raw":"Munich, Germany","remote_type":"hybrid",'
            '"required_skills":["python","fastapi","llmops","vector search","evaluation"],'
            '"summary":"Applied AI platform and evaluation tooling."}'
        )
    }
    assert results[2].remote_type == "remote"
    assert results[2].location_raw == "Germany (Remote)"
    assert results[2].required_skills == [
        "python",
        "kubernetes",
        "distributed systems",
        "observability",
    ]

    companies = db_session.scalars(select(CompanyORM).order_by(CompanyORM.name.asc())).all()
    assert [company.name for company in companies] == [
        "NextRole Group",
        "NextRole Labs",
        "Signal Stack",
    ]
    relationships = db_session.scalars(select(CompanyRelationshipORM)).all()
    assert len(relationships) == 1
    assert relationships[0].relationship_type == "subsidiary"
    assert relationships[0].confidence == pytest.approx(0.71)

    evidence_items = db_session.scalars(select(WebEvidenceORM)).all()
    assert len(evidence_items) >= 5


def test_run_search_run_rejects_completed_runs(db_session) -> None:
    profile = create_search_profile(
        db_session,
        SearchProfileCreate(
            name="Worker Run Repeat",
            target_titles=["Python Backend Developer"],
            required_skills=["python"],
        ),
    )
    search_run = create_search_run(
        db_session,
        SearchRunCreate(
            search_profile_id=profile.id,
            source_names=["greenhouse"],
        ),
    )

    run_search_run(search_run.id, session=db_session)

    with pytest.raises(ValueError, match="not executable"):
        run_search_run(search_run.id, session=db_session)


def test_run_search_run_marks_unknown_sources_as_failed(db_session) -> None:
    profile = create_search_profile(
        db_session,
        SearchProfileCreate(
            name="Worker Run Invalid Source",
            target_titles=["Python Backend Developer"],
            required_skills=["python"],
        ),
    )
    search_run = create_search_run(
        db_session,
        SearchRunCreate(
            search_profile_id=profile.id,
            source_names=["unknown-source"],
        ),
    )

    with pytest.raises(ValueError, match="Unsupported source"):
        run_search_run(search_run.id, session=db_session)

    updated_run = get_search_run(db_session, search_run.id)
    assert updated_run is not None
    assert updated_run.status == "failed"
    assert updated_run.error_message == "Unsupported source 'unknown-source'."
    assert updated_run.sources[0].status == "failed"
    assert updated_run.sources[0].error_message == "Unsupported source 'unknown-source'."
    assert [event.event_type for event in list_search_run_events(db_session, search_run.id)] == [
        "created",
        "running",
        "failed",
    ]


def test_attach_evidence_claims_uses_matching_source_and_location() -> None:
    company = CompanyORM(id="company-1", name="NextRole Labs", normalized_name="nextrole labs")
    result = SearchRunResultORM(
        id="result-1",
        search_run_id="run-1",
        company_id=company.id,
        source_name="modern-platform",
        external_job_id="mp-1",
        canonical_url="https://jobs.example.com/mp-1",
        company_name="NextRole Labs",
        title="AI Platform Engineer",
        location_raw="Munich, Germany",
        location_normalized="munich, germany",
        remote_type="hybrid",
        description_text="Build AI platform tooling.",
        required_skills=["python"],
        rules_score=90.0,
        final_score=90.0,
        fit_band="high",
        matching_skills=["python"],
        missing_skills=[],
        reasons=["Matched Python."],
    )
    first_evidence = WebEvidenceORM(
        id="evidence-1",
        company_id=company.id,
        search_run_result_id=result.id,
        evidence_kind="company_profile",
        source_url="https://nextrole.example.com/company",
        title="Company",
        snippet="Company overview.",
    )
    location_evidence = WebEvidenceORM(
        id="evidence-2",
        company_id=company.id,
        search_run_result_id=result.id,
        evidence_kind="job_location",
        source_url="https://nextrole.example.com/jobs/munich/",
        title="Munich job",
        snippet="Munich platform team.",
    )
    result.evidence_items.extend([first_evidence, location_evidence])
    munich_location = CompanyLocationORM(
        id="location-1",
        company_id=company.id,
        location_name="Munich, Germany",
        location_scope="job_location",
        city="Munich",
        country="Germany",
        source_url="https://nextrole.example.com/jobs/munich",
    )
    berlin_location = CompanyLocationORM(
        id="location-2",
        company_id=company.id,
        location_name="Berlin, Germany",
        location_scope="job_location",
        city="Berlin",
        country="Germany",
        source_url="https://nextrole.example.com/jobs/berlin",
    )
    company_research = CompanyResearchResult(
        company_name="NextRole Labs",
        website_url="https://nextrole.example.com",
        industry=None,
        product_domain=None,
        headquarters=None,
        size_hint=None,
        summary="AI platform company.",
        hiring_relevance_notes=None,
        evidence_items=(),
        relationships=(),
        evidence_claims=(
            EvidenceClaimRecord(
                claim_type="location",
                claim_subject="NextRole Labs Munich, Germany",
                claim_text="The role is tied to the Munich platform team.",
                location_scope="job_location",
                confidence=0.8,
                verification_status="verified",
                source_url="https://nextrole.example.com/jobs/munich",
                location_name="Munich, Germany",
            ),
        ),
    )

    _attach_evidence_claims(
        result,
        company,
        {
            "Munich, Germany": munich_location,
            "Berlin, Germany": berlin_location,
        },
        company_research,
    )

    assert len(result.evidence_claims) == 1
    claim = result.evidence_claims[0]
    assert claim.web_evidence is location_evidence
    assert claim.company_location is munich_location
