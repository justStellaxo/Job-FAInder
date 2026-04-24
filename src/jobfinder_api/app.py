from __future__ import annotations

from pathlib import Path
from typing import Annotated

from fastapi import Depends, FastAPI, HTTPException, status
from fastapi.responses import HTMLResponse
from fastapi.staticfiles import StaticFiles
from pydantic import BaseModel
from sqlalchemy.orm import Session

from jobfinder_api.config import settings
from jobfinder_api.db import get_session
from jobfinder_api.schemas.company import (
    CompanyDetailRead,
    CompanyRelationshipRead,
    CompanySummaryRead,
    WebEvidenceRead,
)
from jobfinder_api.schemas.review import ReviewDecisionCreate
from jobfinder_api.schemas.search_profiles import (
    SearchProfileCreate,
    SearchProfileRead,
    SearchProfileUpdate,
)
from jobfinder_api.schemas.search_runs import (
    SearchRunCreate,
    SearchRunEventRead,
    SearchRunRead,
    SearchRunResultRead,
)
from jobfinder_api.services.companies import get_company, list_company_relationships
from jobfinder_api.services.jobs import get_job, list_jobs
from jobfinder_api.services.review import (
    get_search_run_result,
    set_search_run_result_review_status,
)
from jobfinder_api.services.search_profiles import (
    create_search_profile,
    get_search_profile,
    get_search_profile_by_name,
    list_search_profiles,
    update_search_profile,
)
from jobfinder_api.services.search_runs import (
    create_search_run,
    get_search_run,
    list_search_run_events,
    list_search_run_results,
    list_search_runs,
)
from jobfinder_core import CandidateProfile, JobPosting, deduplicate_postings, score_job
from jobfinder_core.models import DedupeResult, JobScore
from jobfinder_core.sample_data import build_sample_jobs, build_sample_profile

SessionDependency = Annotated[Session, Depends(get_session)]
WEB_DIR = Path(__file__).resolve().parents[2] / "apps" / "web"
WEB_INDEX = WEB_DIR / "index.html"
WEB_MOCKUPS = WEB_DIR / "mockups.html"


class HealthResponse(BaseModel):
    status: str
    environment: str
    ollama_host: str


class ScoreJobRequest(BaseModel):
    job: JobPosting
    profile: CandidateProfile


class DedupeJobsRequest(BaseModel):
    jobs: list[JobPosting]


def _serialize_company_relationship(relationship) -> CompanyRelationshipRead:
    return CompanyRelationshipRead(
        id=relationship.id,
        from_company_id=relationship.from_company_id,
        from_company_name=relationship.from_company.name,
        to_company_id=relationship.to_company_id,
        to_company_name=relationship.to_company.name,
        relationship_type=relationship.relationship_type,
        confidence=relationship.confidence,
        source_url=relationship.source_url,
        evidence_text=relationship.evidence_text,
        last_verified_at=relationship.last_verified_at,
        created_at=relationship.created_at,
    )


def create_app() -> FastAPI:
    app = FastAPI(title=settings.app_name)

    if WEB_DIR.exists():
        app.mount("/app/assets", StaticFiles(directory=str(WEB_DIR)), name="web-assets")

    @app.get("/health", response_model=HealthResponse)
    async def healthcheck() -> HealthResponse:
        return HealthResponse(
            status="ok",
            environment=settings.env,
            ollama_host=settings.ollama_host,
        )

    @app.get("/api/v1/demo/plan")
    async def demo_plan() -> dict[str, object]:
        jobs = build_sample_jobs()
        profile = build_sample_profile()
        score = score_job(jobs[0], profile)
        dedupe = deduplicate_postings(jobs)
        return {
            "sample_job_count": len(jobs),
            "deduplicated_job_count": len(dedupe.unique_postings),
            "top_job_score": score,
        }

    @app.post("/api/v1/jobs/score", response_model=JobScore)
    async def score_job_endpoint(request: ScoreJobRequest) -> JobScore:
        return score_job(request.job, request.profile)

    @app.post("/api/v1/jobs/dedupe", response_model=DedupeResult)
    async def dedupe_jobs_endpoint(request: DedupeJobsRequest) -> DedupeResult:
        return deduplicate_postings(request.jobs)

    @app.get("/app", include_in_schema=False)
    async def dashboard_index() -> HTMLResponse:
        if not WEB_INDEX.exists():
            raise HTTPException(
                status_code=status.HTTP_404_NOT_FOUND,
                detail="Web app is not available.",
            )
        return HTMLResponse(WEB_INDEX.read_text(encoding="utf-8"))

    @app.get("/app/mockups", include_in_schema=False)
    async def dashboard_mockups() -> HTMLResponse:
        if not WEB_MOCKUPS.exists():
            raise HTTPException(
                status_code=status.HTTP_404_NOT_FOUND,
                detail="Web mockups are not available.",
            )
        return HTMLResponse(WEB_MOCKUPS.read_text(encoding="utf-8"))

    @app.get("/api/v1/search-profiles", response_model=list[SearchProfileRead])
    async def list_search_profiles_endpoint(
        session: SessionDependency,
    ) -> list[SearchProfileRead]:
        profiles = list_search_profiles(session)
        return [SearchProfileRead.model_validate(profile) for profile in profiles]

    @app.post(
        "/api/v1/search-profiles",
        response_model=SearchProfileRead,
        status_code=status.HTTP_201_CREATED,
    )
    async def create_search_profile_endpoint(
        payload: SearchProfileCreate,
        session: SessionDependency,
    ) -> SearchProfileRead:
        existing = get_search_profile_by_name(session, payload.name)
        if existing is not None:
            raise HTTPException(
                status_code=status.HTTP_409_CONFLICT,
                detail="Search profile name already exists.",
            )

        profile = create_search_profile(session, payload)
        return SearchProfileRead.model_validate(profile)

    @app.get("/api/v1/search-profiles/{profile_id}", response_model=SearchProfileRead)
    async def get_search_profile_endpoint(
        profile_id: str,
        session: SessionDependency,
    ) -> SearchProfileRead:
        profile = get_search_profile(session, profile_id)
        if profile is None:
            raise HTTPException(
                status_code=status.HTTP_404_NOT_FOUND,
                detail="Search profile not found.",
            )
        return SearchProfileRead.model_validate(profile)

    @app.patch("/api/v1/search-profiles/{profile_id}", response_model=SearchProfileRead)
    async def update_search_profile_endpoint(
        profile_id: str,
        payload: SearchProfileUpdate,
        session: SessionDependency,
    ) -> SearchProfileRead:
        profile = get_search_profile(session, profile_id)
        if profile is None:
            raise HTTPException(
                status_code=status.HTTP_404_NOT_FOUND,
                detail="Search profile not found.",
            )

        if payload.name is not None:
            existing = get_search_profile_by_name(session, payload.name)
            if existing is not None and existing.id != profile_id:
                raise HTTPException(
                    status_code=status.HTTP_409_CONFLICT,
                    detail="Search profile name already exists.",
                )

        updated = update_search_profile(session, profile, payload)
        return SearchProfileRead.model_validate(updated)

    @app.get("/api/v1/search-runs", response_model=list[SearchRunRead])
    async def list_search_runs_endpoint(
        session: SessionDependency,
        search_profile_id: str | None = None,
    ) -> list[SearchRunRead]:
        runs = list_search_runs(session, search_profile_id=search_profile_id)
        return [SearchRunRead.model_validate(run) for run in runs]

    @app.post(
        "/api/v1/search-runs",
        response_model=SearchRunRead,
        status_code=status.HTTP_201_CREATED,
    )
    async def create_search_run_endpoint(
        payload: SearchRunCreate,
        session: SessionDependency,
    ) -> SearchRunRead:
        profile = get_search_profile(session, payload.search_profile_id)
        if profile is None:
            raise HTTPException(
                status_code=status.HTTP_404_NOT_FOUND,
                detail="Search profile not found.",
            )

        run = create_search_run(session, payload)
        return SearchRunRead.model_validate(run)

    @app.get("/api/v1/search-runs/{run_id}", response_model=SearchRunRead)
    async def get_search_run_endpoint(
        run_id: str,
        session: SessionDependency,
    ) -> SearchRunRead:
        run = get_search_run(session, run_id)
        if run is None:
            raise HTTPException(
                status_code=status.HTTP_404_NOT_FOUND,
                detail="Search run not found.",
            )
        return SearchRunRead.model_validate(run)

    @app.get("/api/v1/search-runs/{run_id}/results", response_model=list[SearchRunResultRead])
    async def list_search_run_results_endpoint(
        run_id: str,
        session: SessionDependency,
    ) -> list[SearchRunResultRead]:
        run = get_search_run(session, run_id)
        if run is None:
            raise HTTPException(
                status_code=status.HTTP_404_NOT_FOUND,
                detail="Search run not found.",
            )

        results = list_search_run_results(session, run_id)
        return [SearchRunResultRead.model_validate(result) for result in results]

    @app.get("/api/v1/jobs", response_model=list[SearchRunResultRead])
    async def list_jobs_endpoint(
        session: SessionDependency,
        search_run_id: str | None = None,
        review_status: str | None = None,
        fit_band: str | None = None,
        source_name: str | None = None,
    ) -> list[SearchRunResultRead]:
        results = list_jobs(
            session,
            search_run_id=search_run_id,
            review_status=review_status,
            fit_band=fit_band,
            source_name=source_name,
        )
        return [SearchRunResultRead.model_validate(result) for result in results]

    @app.get("/api/v1/jobs/{result_id}", response_model=SearchRunResultRead)
    async def get_job_endpoint(
        result_id: str,
        session: SessionDependency,
    ) -> SearchRunResultRead:
        result = get_job(session, result_id)
        if result is None:
            raise HTTPException(
                status_code=status.HTTP_404_NOT_FOUND,
                detail="Search run result not found.",
            )
        return SearchRunResultRead.model_validate(result)

    @app.get("/api/v1/search-runs/{run_id}/events", response_model=list[SearchRunEventRead])
    async def list_search_run_events_endpoint(
        run_id: str,
        session: SessionDependency,
    ) -> list[SearchRunEventRead]:
        run = get_search_run(session, run_id)
        if run is None:
            raise HTTPException(
                status_code=status.HTTP_404_NOT_FOUND,
                detail="Search run not found.",
            )

        events = list_search_run_events(session, run_id)
        return [SearchRunEventRead.model_validate(event) for event in events]

    @app.post("/api/v1/search-runs/{run_id}/execute", response_model=SearchRunRead)
    async def execute_search_run_endpoint(
        run_id: str,
        session: SessionDependency,
    ) -> SearchRunRead:
        run = get_search_run(session, run_id)
        if run is None:
            raise HTTPException(
                status_code=status.HTTP_404_NOT_FOUND,
                detail="Search run not found.",
            )

        try:
            from jobfinder_worker.main import run_search_run

            run_search_run(run_id, session=session)
        except ValueError as exc:
            detail = str(exc)
            raise HTTPException(
                status_code=status.HTTP_409_CONFLICT,
                detail=detail,
            ) from exc

        executed = get_search_run(session, run_id)
        if executed is None:
            raise HTTPException(
                status_code=status.HTTP_404_NOT_FOUND,
                detail="Search run not found.",
            )
        return SearchRunRead.model_validate(executed)

    @app.get("/api/v1/companies/{company_id}", response_model=CompanyDetailRead)
    async def get_company_endpoint(
        company_id: str,
        session: SessionDependency,
    ) -> CompanyDetailRead:
        company = get_company(session, company_id)
        if company is None:
            raise HTTPException(
                status_code=status.HTTP_404_NOT_FOUND,
                detail="Company not found.",
            )
        return CompanyDetailRead(
            **CompanySummaryRead.model_validate(company).model_dump(),
            evidence_items=[
                WebEvidenceRead.model_validate(evidence) for evidence in company.evidence_items
            ],
            outgoing_relationships=[
                _serialize_company_relationship(relationship)
                for relationship in company.outgoing_relationships
            ],
            incoming_relationships=[
                _serialize_company_relationship(relationship)
                for relationship in company.incoming_relationships
            ],
        )

    @app.get(
        "/api/v1/companies/{company_id}/relationships",
        response_model=list[CompanyRelationshipRead],
    )
    async def list_company_relationships_endpoint(
        company_id: str,
        session: SessionDependency,
    ) -> list[CompanyRelationshipRead]:
        company = get_company(session, company_id)
        if company is None:
            raise HTTPException(
                status_code=status.HTTP_404_NOT_FOUND,
                detail="Company not found.",
            )
        return [
            _serialize_company_relationship(relationship)
            for relationship in list_company_relationships(session, company_id)
        ]

    @app.post("/api/v1/results/{result_id}/save", response_model=SearchRunResultRead)
    async def save_result_endpoint(
        result_id: str,
        payload: ReviewDecisionCreate,
        session: SessionDependency,
    ) -> SearchRunResultRead:
        result = get_search_run_result(session, result_id)
        if result is None:
            raise HTTPException(
                status_code=status.HTTP_404_NOT_FOUND,
                detail="Search run result not found.",
            )
        updated = set_search_run_result_review_status(
            session,
            result,
            review_status="saved",
            review_note=payload.note,
        )
        return SearchRunResultRead.model_validate(updated)

    @app.post("/api/v1/results/{result_id}/shortlist", response_model=SearchRunResultRead)
    async def shortlist_result_endpoint(
        result_id: str,
        payload: ReviewDecisionCreate,
        session: SessionDependency,
    ) -> SearchRunResultRead:
        result = get_search_run_result(session, result_id)
        if result is None:
            raise HTTPException(
                status_code=status.HTTP_404_NOT_FOUND,
                detail="Search run result not found.",
            )
        updated = set_search_run_result_review_status(
            session,
            result,
            review_status="shortlisted",
            review_note=payload.note,
        )
        return SearchRunResultRead.model_validate(updated)

    @app.post("/api/v1/results/{result_id}/ignore", response_model=SearchRunResultRead)
    async def ignore_result_endpoint(
        result_id: str,
        payload: ReviewDecisionCreate,
        session: SessionDependency,
    ) -> SearchRunResultRead:
        result = get_search_run_result(session, result_id)
        if result is None:
            raise HTTPException(
                status_code=status.HTTP_404_NOT_FOUND,
                detail="Search run result not found.",
            )
        updated = set_search_run_result_review_status(
            session,
            result,
            review_status="ignored",
            review_note=payload.note,
        )
        return SearchRunResultRead.model_validate(updated)

    return app
