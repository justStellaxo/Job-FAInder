from __future__ import annotations

from typing import Annotated

from fastapi import Depends, FastAPI, HTTPException, status
from pydantic import BaseModel
from sqlalchemy.orm import Session

from jobfinder_api.config import settings
from jobfinder_api.db import get_session
from jobfinder_api.schemas.search_profiles import (
    SearchProfileCreate,
    SearchProfileRead,
    SearchProfileUpdate,
)
from jobfinder_api.schemas.search_runs import (
    SearchRunCreate,
    SearchRunRead,
    SearchRunResultRead,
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
    list_search_run_results,
    list_search_runs,
)
from jobfinder_core import CandidateProfile, JobPosting, deduplicate_postings, score_job
from jobfinder_core.models import DedupeResult, JobScore
from jobfinder_core.sample_data import build_sample_jobs, build_sample_profile

SessionDependency = Annotated[Session, Depends(get_session)]


class HealthResponse(BaseModel):
    status: str
    environment: str
    ollama_host: str


class ScoreJobRequest(BaseModel):
    job: JobPosting
    profile: CandidateProfile


class DedupeJobsRequest(BaseModel):
    jobs: list[JobPosting]


def create_app() -> FastAPI:
    app = FastAPI(title=settings.app_name)

    @app.get("/health", response_model=HealthResponse)
    def healthcheck() -> HealthResponse:
        return HealthResponse(
            status="ok",
            environment=settings.env,
            ollama_host=settings.ollama_host,
        )

    @app.get("/api/v1/demo/plan")
    def demo_plan() -> dict[str, object]:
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
    def score_job_endpoint(request: ScoreJobRequest) -> JobScore:
        return score_job(request.job, request.profile)

    @app.post("/api/v1/jobs/dedupe", response_model=DedupeResult)
    def dedupe_jobs_endpoint(request: DedupeJobsRequest) -> DedupeResult:
        return deduplicate_postings(request.jobs)

    @app.get("/api/v1/search-profiles", response_model=list[SearchProfileRead])
    def list_search_profiles_endpoint(
        session: SessionDependency,
    ) -> list[SearchProfileRead]:
        profiles = list_search_profiles(session)
        return [SearchProfileRead.model_validate(profile) for profile in profiles]

    @app.post(
        "/api/v1/search-profiles",
        response_model=SearchProfileRead,
        status_code=status.HTTP_201_CREATED,
    )
    def create_search_profile_endpoint(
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
    def get_search_profile_endpoint(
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
    def update_search_profile_endpoint(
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
    def list_search_runs_endpoint(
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
    def create_search_run_endpoint(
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
    def get_search_run_endpoint(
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
    def list_search_run_results_endpoint(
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

    return app
