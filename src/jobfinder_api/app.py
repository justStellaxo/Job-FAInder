from __future__ import annotations

from pathlib import Path
from typing import Annotated

from fastapi import BackgroundTasks, Depends, FastAPI, File, HTTPException, UploadFile, status
from fastapi.responses import HTMLResponse, PlainTextResponse
from fastapi.staticfiles import StaticFiles
from pydantic import BaseModel
from sqlalchemy.orm import Session

from jobfinder_api.config import settings
from jobfinder_api.db import get_session


# ---------------------------------------------------------------------------
# Inline request models (used by cookbook endpoints)
# ---------------------------------------------------------------------------


class CustomModelCreate(BaseModel):
    name: str
    base_model: str
    system_prompt: str
    temperature: float = 0.2
    num_ctx: int = 8192
    top_p: float = 0.9


class ModelTestRequest(BaseModel):
    prompt: str
from jobfinder_api.schemas.company import (
    CompanyDetailRead,
    CompanyLocationRead,
    CompanyRelationshipRead,
    CompanySummaryRead,
    EvidenceClaimRead,
    WebEvidenceRead,
)
from jobfinder_api.schemas.external_search import ExternalSearchProviderRead
from jobfinder_api.schemas.resumes import (
    ActiveResumeUpdate,
    ProfileResumeRead,
    ResumeCreate,
    ResumeDetailRead,
    ResumeDraftCreate,
    ResumeDraftRead,
    ResumeDraftSectionRead,
    ResumeDraftSectionUpdate,
    ResumeEnhancementRunCreate,
    ResumeEnhancementRunRead,
    ResumeEnhancementSuggestionRead,
    ResumeEnhancementSuggestionUpdate,
    ResumeFactRead,
    ResumeParseRead,
    ResumeSummaryRead,
    SearchProfileFromResumeCreate,
)
from jobfinder_api.schemas.review import ReviewDecisionCreate, ReviewDecisionUpdate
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
    SearchRunStatusRead,
)
from jobfinder_api.schemas.sources import SourceRead
from jobfinder_api.services.companies import get_company, list_company_relationships
from jobfinder_api.services.jobs import get_job, list_jobs
from jobfinder_api.services.resume_enhancement import (
    create_draft,
    create_enhancement_run,
    get_draft,
    get_enhancement_run,
    render_draft_export,
    update_draft_section,
    update_suggestion_decision,
)
from jobfinder_api.services.resumes import (
    build_profile_values_from_resume,
    create_resume_from_bytes,
    create_resume_from_text,
    get_resume,
    link_resume_to_profile,
    list_resume_facts,
    list_resumes,
    parse_resume,
    set_active_resume,
)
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
    get_latest_search_run_event,
    get_search_run,
    list_search_run_events,
    list_search_run_results,
    list_search_runs,
    mark_search_run_cancelled,
    mark_search_run_queued,
)
from jobfinder_core import CandidateProfile, JobPosting, deduplicate_postings, score_job
from jobfinder_core.external_search import build_external_search_links
from jobfinder_core.models import DedupeResult, JobScore
from jobfinder_core.sample_data import build_sample_jobs, build_sample_profile
from jobfinder_worker.fetchers import list_connector_metadata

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


def _profile_has_resume(profile, resume_id: str) -> bool:
    return any(link.resume_id == resume_id for link in profile.profile_resumes)


def _result_profile_has_resume(result, resume_id: str) -> bool:
    search_run = result.search_run
    profile = search_run.search_profile
    return _profile_has_resume(profile, resume_id)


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

    @app.get("/api/v1/sources", response_model=list[SourceRead])
    async def list_sources_endpoint() -> list[SourceRead]:
        return [
            SourceRead(
                source_name=metadata.source_name,
                connector_kind=metadata.connector_kind,
                live=metadata.live,
                rate_limit_per_minute=metadata.rate_limit_per_minute,
                robots_policy=metadata.robots_policy,
                terms_policy=metadata.terms_policy,
                status=metadata.status,
                description=metadata.description,
            )
            for metadata in list_connector_metadata()
        ]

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

    @app.post(
        "/api/v1/search-profiles/from-resume",
        response_model=SearchProfileRead,
        status_code=status.HTTP_201_CREATED,
    )
    async def create_search_profile_from_resume_endpoint(
        payload: SearchProfileFromResumeCreate,
        session: SessionDependency,
    ) -> SearchProfileRead:
        resume = get_resume(session, payload.resume_id)
        if resume is None:
            raise HTTPException(
                status_code=status.HTTP_404_NOT_FOUND,
                detail="Resume not found.",
            )
        values = build_profile_values_from_resume(resume)
        name = payload.name or f"{resume.original_filename} profile"
        if get_search_profile_by_name(session, name) is not None:
            raise HTTPException(
                status_code=status.HTTP_409_CONFLICT,
                detail="Search profile name already exists.",
            )
        values.update(
            {
                key: value
                for key, value in {
                    "target_titles": payload.target_titles,
                    "preferred_locations": payload.preferred_locations,
                    "remote_preferences": payload.remote_preferences,
                    "required_skills": payload.required_skills,
                }.items()
                if value is not None
            }
        )
        profile = create_search_profile(
            session,
            SearchProfileCreate(name=name, active_resume_id=resume.id, **values),
        )
        link_resume_to_profile(session, profile, resume)
        profile = set_active_resume(session, profile, resume)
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

    @app.get(
        "/api/v1/search-profiles/{profile_id}/external-search-links",
        response_model=list[ExternalSearchProviderRead],
    )
    async def list_profile_external_search_links_endpoint(
        profile_id: str,
        session: SessionDependency,
    ) -> list[ExternalSearchProviderRead]:
        profile = get_search_profile(session, profile_id)
        if profile is None:
            raise HTTPException(
                status_code=status.HTTP_404_NOT_FOUND,
                detail="Search profile not found.",
            )
        return [
            ExternalSearchProviderRead(
                provider_id=provider.provider_id,
                name=provider.name,
                url=provider.url,
                integration_type=provider.integration_type,
                note=provider.note,
            )
            for provider in build_external_search_links(
                target_titles=profile.target_titles,
                preferred_locations=profile.preferred_locations,
                remote_preferences=profile.remote_preferences,
            )
        ]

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

    @app.post(
        "/api/v1/search-profiles/{profile_id}/resumes/{resume_id}",
        response_model=ProfileResumeRead,
    )
    async def link_profile_resume_endpoint(
        profile_id: str,
        resume_id: str,
        session: SessionDependency,
    ) -> ProfileResumeRead:
        profile = get_search_profile(session, profile_id)
        if profile is None:
            raise HTTPException(status_code=404, detail="Search profile not found.")
        resume = get_resume(session, resume_id)
        if resume is None:
            raise HTTPException(status_code=404, detail="Resume not found.")
        return ProfileResumeRead.model_validate(link_resume_to_profile(session, profile, resume))

    @app.patch(
        "/api/v1/search-profiles/{profile_id}/active-resume",
        response_model=SearchProfileRead,
    )
    async def set_active_resume_endpoint(
        profile_id: str,
        payload: ActiveResumeUpdate,
        session: SessionDependency,
    ) -> SearchProfileRead:
        profile = get_search_profile(session, profile_id)
        if profile is None:
            raise HTTPException(status_code=404, detail="Search profile not found.")
        resume = None
        if payload.resume_id is not None:
            resume = get_resume(session, payload.resume_id)
            if resume is None:
                raise HTTPException(status_code=404, detail="Resume not found.")
        return SearchProfileRead.model_validate(set_active_resume(session, profile, resume))

    @app.post(
        "/api/v1/resumes",
        response_model=ResumeDetailRead,
        status_code=status.HTTP_201_CREATED,
    )
    async def create_resume_endpoint(
        payload: ResumeCreate,
        session: SessionDependency,
    ) -> ResumeDetailRead:
        try:
            resume = create_resume_from_text(session, payload)
        except ValueError as exc:
            raise HTTPException(status_code=400, detail=str(exc)) from exc
        return ResumeDetailRead.model_validate(resume)

    @app.post(
        "/api/v1/resumes/upload",
        response_model=ResumeDetailRead,
        status_code=status.HTTP_201_CREATED,
    )
    async def upload_resume_endpoint(
        file: Annotated[UploadFile, File()],
        session: SessionDependency,
    ) -> ResumeDetailRead:
        filename = file.filename or "resume"
        content_type = file.content_type or "application/octet-stream"
        content = await file.read()
        try:
            resume = create_resume_from_bytes(
                session,
                filename=filename,
                content_type=content_type,
                content=content,
            )
        except ValueError as exc:
            raise HTTPException(status_code=400, detail=str(exc)) from exc
        return ResumeDetailRead.model_validate(resume)

    @app.get("/api/v1/resumes", response_model=list[ResumeSummaryRead])
    async def list_resumes_endpoint(session: SessionDependency) -> list[ResumeSummaryRead]:
        return [ResumeSummaryRead.model_validate(resume) for resume in list_resumes(session)]

    @app.get("/api/v1/resumes/{resume_id}", response_model=ResumeDetailRead)
    async def get_resume_endpoint(resume_id: str, session: SessionDependency) -> ResumeDetailRead:
        resume = get_resume(session, resume_id)
        if resume is None:
            raise HTTPException(status_code=404, detail="Resume not found.")
        return ResumeDetailRead.model_validate(resume)

    @app.post("/api/v1/resumes/{resume_id}/parse", response_model=ResumeParseRead)
    async def parse_resume_endpoint(
        resume_id: str,
        session: SessionDependency,
    ) -> ResumeParseRead:
        resume = get_resume(session, resume_id)
        if resume is None:
            raise HTTPException(status_code=404, detail="Resume not found.")
        return ResumeParseRead.model_validate(parse_resume(session, resume))

    @app.get("/api/v1/resumes/{resume_id}/facts", response_model=list[ResumeFactRead])
    async def list_resume_facts_endpoint(
        resume_id: str,
        session: SessionDependency,
    ) -> list[ResumeFactRead]:
        if get_resume(session, resume_id) is None:
            raise HTTPException(status_code=404, detail="Resume not found.")
        return [
            ResumeFactRead.model_validate(fact) for fact in list_resume_facts(session, resume_id)
        ]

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
        if payload.resume_id is None and profile.active_resume_id is not None:
            payload = payload.model_copy(update={"resume_id": profile.active_resume_id})
        if payload.resume_id is not None and get_resume(session, payload.resume_id) is None:
            raise HTTPException(
                status_code=status.HTTP_404_NOT_FOUND,
                detail="Resume not found.",
            )
        if payload.resume_id is not None and not _profile_has_resume(profile, payload.resume_id):
            raise HTTPException(
                status_code=status.HTTP_409_CONFLICT,
                detail="Resume is not linked to the selected search profile.",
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

    @app.get("/api/v1/search-runs/{run_id}/status", response_model=SearchRunStatusRead)
    async def get_search_run_status_endpoint(
        run_id: str,
        session: SessionDependency,
    ) -> SearchRunStatusRead:
        run = get_search_run(session, run_id)
        if run is None:
            raise HTTPException(
                status_code=status.HTTP_404_NOT_FOUND,
                detail="Search run not found.",
            )
        latest_event = get_latest_search_run_event(session, run_id)
        return SearchRunStatusRead(
            id=run.id,
            status=run.status,
            completed_at=run.completed_at,
            error_message=run.error_message,
            summary_json=run.summary_json,
            sources=run.sources,
            result_count=len(run.results),
            latest_event=(
                SearchRunEventRead.model_validate(latest_event)
                if latest_event is not None
                else None
            ),
        )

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

    @app.get("/api/v1/jobs/{result_id}/resume-match")
    async def get_job_resume_match_endpoint(
        result_id: str,
        session: SessionDependency,
    ) -> object:
        result = get_job(session, result_id)
        if result is None:
            raise HTTPException(status_code=404, detail="Search run result not found.")
        return result.resume_match

    @app.post(
        "/api/v1/jobs/{result_id}/resume-enhancement-runs",
        response_model=ResumeEnhancementRunRead,
    )
    async def create_resume_enhancement_run_endpoint(
        result_id: str,
        payload: ResumeEnhancementRunCreate,
        session: SessionDependency,
    ) -> ResumeEnhancementRunRead:
        result = get_job(session, result_id)
        if result is None:
            raise HTTPException(status_code=404, detail="Search run result not found.")
        resume_id = payload.resume_id
        if resume_id is None and result.resume_match is not None:
            resume_id = result.resume_match.resume_id
        if resume_id is not None:
            if get_resume(session, resume_id) is None:
                raise HTTPException(status_code=404, detail="Resume not found.")
            if not _result_profile_has_resume(result, resume_id):
                raise HTTPException(
                    status_code=status.HTTP_409_CONFLICT,
                    detail="Resume is not linked to the result search profile.",
                )
        run = create_enhancement_run(session, result, resume_id=resume_id)
        return ResumeEnhancementRunRead.model_validate(run)

    @app.get(
        "/api/v1/resume-enhancement-runs/{run_id}",
        response_model=ResumeEnhancementRunRead,
    )
    async def get_resume_enhancement_run_endpoint(
        run_id: str,
        session: SessionDependency,
    ) -> ResumeEnhancementRunRead:
        run = get_enhancement_run(session, run_id)
        if run is None:
            raise HTTPException(status_code=404, detail="Resume enhancement run not found.")
        return ResumeEnhancementRunRead.model_validate(run)

    @app.patch(
        "/api/v1/resume-enhancement-suggestions/{suggestion_id}",
        response_model=ResumeEnhancementSuggestionRead,
    )
    async def update_resume_enhancement_suggestion_endpoint(
        suggestion_id: str,
        payload: ResumeEnhancementSuggestionUpdate,
        session: SessionDependency,
    ) -> ResumeEnhancementSuggestionRead:
        try:
            suggestion = update_suggestion_decision(
                session,
                suggestion_id,
                user_decision=payload.user_decision,
            )
        except ValueError as exc:
            raise HTTPException(status_code=409, detail=str(exc)) from exc
        if suggestion is None:
            raise HTTPException(status_code=404, detail="Resume enhancement suggestion not found.")
        return ResumeEnhancementSuggestionRead.model_validate(suggestion)

    @app.post(
        "/api/v1/resume-enhancement-runs/{run_id}/draft",
        response_model=ResumeDraftRead,
    )
    async def create_resume_draft_endpoint(
        run_id: str,
        payload: ResumeDraftCreate,
        session: SessionDependency,
    ) -> ResumeDraftRead:
        run = get_enhancement_run(session, run_id)
        if run is None:
            raise HTTPException(status_code=404, detail="Resume enhancement run not found.")
        return ResumeDraftRead.model_validate(
            create_draft(session, run, approved_only=payload.approved_only)
        )

    @app.patch(
        "/api/v1/resume-draft-sections/{section_id}",
        response_model=ResumeDraftSectionRead,
    )
    async def update_resume_draft_section_endpoint(
        section_id: str,
        payload: ResumeDraftSectionUpdate,
        session: SessionDependency,
    ) -> ResumeDraftSectionRead:
        section = update_draft_section(
            session,
            section_id,
            section_text=payload.section_text,
        )
        if section is None:
            raise HTTPException(status_code=404, detail="Resume draft section not found.")
        return ResumeDraftSectionRead.model_validate(section)

    @app.get("/api/v1/resume-drafts/{draft_id}/export")
    async def export_resume_draft_endpoint(
        draft_id: str,
        session: SessionDependency,
        format: str = "markdown",
    ) -> PlainTextResponse:
        draft = get_draft(session, draft_id)
        if draft is None:
            raise HTTPException(status_code=404, detail="Resume draft not found.")
        try:
            body = render_draft_export(draft, export_format=format)
        except ValueError as exc:
            raise HTTPException(status_code=400, detail=str(exc)) from exc
        media_type = "text/markdown; charset=utf-8" if format == "markdown" else "text/plain"
        extension = "md" if format == "markdown" else "txt"
        return PlainTextResponse(
            body,
            media_type=media_type,
            headers={
                "Content-Disposition": f'attachment; filename="resume-draft-{draft.id}.{extension}"'
            },
        )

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
        background_tasks: BackgroundTasks,
        session: SessionDependency,
        sync: bool = False,
    ) -> SearchRunRead:
        run = get_search_run(session, run_id)
        if run is None:
            raise HTTPException(
                status_code=status.HTTP_404_NOT_FOUND,
                detail="Search run not found.",
            )

        if run.status not in {"pending", "failed", "cancelled"}:
            raise HTTPException(
                status_code=status.HTTP_409_CONFLICT,
                detail=f"Search run {run_id} is not executable from status '{run.status}'.",
            )

        from jobfinder_worker.main import run_search_run

        if sync:
            try:
                run_search_run(run_id, session=session)
            except ValueError as exc:
                detail = str(exc)
                raise HTTPException(
                    status_code=status.HTTP_409_CONFLICT,
                    detail=detail,
                ) from exc
        else:
            mark_search_run_queued(session, run)
            background_tasks.add_task(run_search_run, run_id)

        executed = get_search_run(session, run_id)
        if executed is None:
            raise HTTPException(
                status_code=status.HTTP_404_NOT_FOUND,
                detail="Search run not found.",
            )
        return SearchRunRead.model_validate(executed)

    @app.post("/api/v1/search-runs/{run_id}/cancel", response_model=SearchRunRead)
    async def cancel_search_run_endpoint(
        run_id: str,
        session: SessionDependency,
    ) -> SearchRunRead:
        run = get_search_run(session, run_id)
        if run is None:
            raise HTTPException(
                status_code=status.HTTP_404_NOT_FOUND,
                detail="Search run not found.",
            )
        if run.status not in {"pending", "queued", "running", "failed"}:
            raise HTTPException(
                status_code=status.HTTP_409_CONFLICT,
                detail=f"Search run {run_id} cannot be cancelled from status '{run.status}'.",
            )
        return SearchRunRead.model_validate(mark_search_run_cancelled(session, run))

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
            locations=[
                CompanyLocationRead.model_validate(location) for location in company.locations
            ],
            evidence_claims=[
                EvidenceClaimRead.model_validate(claim) for claim in company.evidence_claims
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

    @app.patch("/api/v1/results/{result_id}/review", response_model=SearchRunResultRead)
    async def update_result_review_endpoint(
        result_id: str,
        payload: ReviewDecisionUpdate,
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
            review_status=payload.review_status,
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

    # ------------------------------------------------------------------
    # Ollama model cookbook endpoints
    # ------------------------------------------------------------------

    @app.get("/api/v1/ollama/recipes")
    async def list_ollama_recipes() -> list[dict[str, object]]:
        from jobfinder_worker.ollama_cookbook import RECIPES

        return [
            {
                "recipe_id": r.recipe_id,
                "name": r.name,
                "description": r.description,
                "base_model": r.base_model,
                "temperature": r.temperature,
                "num_ctx": r.num_ctx,
                "system_prompt": r.system_prompt,
                "default_model_name": r.model_name(),
            }
            for r in RECIPES
        ]

    @app.get("/api/v1/ollama/recipes/{recipe_id}")
    async def get_ollama_recipe(recipe_id: str) -> dict[str, object]:
        from jobfinder_worker.ollama_cookbook import RECIPES_BY_ID

        recipe = RECIPES_BY_ID.get(recipe_id)
        if recipe is None:
            raise HTTPException(
                status_code=status.HTTP_404_NOT_FOUND,
                detail=f"Recipe '{recipe_id}' not found.",
            )
        return {
            "recipe_id": recipe.recipe_id,
            "name": recipe.name,
            "description": recipe.description,
            "base_model": recipe.base_model,
            "temperature": recipe.temperature,
            "num_ctx": recipe.num_ctx,
            "system_prompt": recipe.system_prompt,
            "default_model_name": recipe.model_name(),
            "modelfile": recipe.build_modelfile(),
        }

    @app.get("/api/v1/ollama/models")
    async def list_ollama_models() -> dict[str, object]:
        from jobfinder_worker.ollama_runtime import OllamaRuntimeHttpClient

        client = OllamaRuntimeHttpClient(base_url=settings.ollama_host)
        try:
            available = client.list_models(timeout_s=settings.ollama_timeout_seconds)
        except Exception as exc:
            raise HTTPException(
                status_code=status.HTTP_503_SERVICE_UNAVAILABLE,
                detail=f"Ollama runtime unavailable: {exc}",
            ) from exc
        prefix = settings.ollama_custom_model_prefix
        custom = [m for m in available if m.startswith(prefix)]
        return {
            "available_models": list(available),
            "custom_models": custom,
            "custom_model_prefix": prefix,
        }

    @app.post("/api/v1/ollama/models/from-recipe/{recipe_id}")
    async def create_model_from_recipe(recipe_id: str) -> dict[str, object]:
        if not settings.ollama_cookbook_enabled:
            raise HTTPException(
                status_code=status.HTTP_403_FORBIDDEN,
                detail="Ollama cookbook is disabled.",
            )
        from jobfinder_worker.ollama_cookbook import CookbookError, CookbookManager

        manager = CookbookManager()
        try:
            info = manager.create_from_recipe(
                recipe_id,
                timeout_s=settings.ollama_timeout_seconds,
            )
        except CookbookError as exc:
            raise HTTPException(
                status_code=status.HTTP_404_NOT_FOUND,
                detail=str(exc),
            ) from exc
        except Exception as exc:
            raise HTTPException(
                status_code=status.HTTP_502_BAD_GATEWAY,
                detail=f"Ollama model creation failed: {exc}",
            ) from exc
        return {
            "name": info.name,
            "recipe_id": info.recipe_id,
            "base_model": info.base_model,
            "system_prompt": info.system_prompt,
            "modelfile": info.modelfile,
        }

    @app.post("/api/v1/ollama/models/custom")
    async def create_custom_model(payload: CustomModelCreate) -> dict[str, object]:
        if not settings.ollama_cookbook_enabled:
            raise HTTPException(
                status_code=status.HTTP_403_FORBIDDEN,
                detail="Ollama cookbook is disabled.",
            )
        from jobfinder_worker.ollama_cookbook import CookbookManager

        manager = CookbookManager()
        try:
            info = manager.create_custom(
                name=payload.name,
                base_model=payload.base_model,
                system_prompt=payload.system_prompt,
                temperature=payload.temperature,
                num_ctx=payload.num_ctx,
                top_p=payload.top_p,
                timeout_s=settings.ollama_timeout_seconds,
            )
        except Exception as exc:
            raise HTTPException(
                status_code=status.HTTP_502_BAD_GATEWAY,
                detail=f"Ollama model creation failed: {exc}",
            ) from exc
        return {
            "name": info.name,
            "base_model": info.base_model,
            "system_prompt": info.system_prompt,
            "modelfile": info.modelfile,
        }

    @app.delete("/api/v1/ollama/models/{model_name}")
    async def delete_ollama_model(model_name: str) -> dict[str, object]:
        if not settings.ollama_cookbook_enabled:
            raise HTTPException(
                status_code=status.HTTP_403_FORBIDDEN,
                detail="Ollama cookbook is disabled.",
            )
        from jobfinder_worker.ollama_cookbook import CookbookManager

        manager = CookbookManager()
        try:
            manager.delete_model(model_name, timeout_s=settings.ollama_timeout_seconds)
        except Exception as exc:
            raise HTTPException(
                status_code=status.HTTP_502_BAD_GATEWAY,
                detail=f"Ollama model deletion failed: {exc}",
            ) from exc
        return {"deleted": model_name}

    @app.post("/api/v1/ollama/models/{model_name}/test")
    async def test_ollama_model(
        model_name: str,
        payload: ModelTestRequest,
    ) -> dict[str, object]:
        from jobfinder_worker.ollama_cookbook import CookbookManager

        manager = CookbookManager()
        result = manager.test_model(
            model_name,
            payload.prompt,
            timeout_s=settings.ollama_timeout_seconds,
        )
        return {
            "model_name": result.model_name,
            "prompt": result.prompt,
            "response": result.response,
            "success": result.success,
            "error": result.error,
        }

    @app.get("/api/v1/ollama/status")
    async def ollama_status() -> dict[str, object]:
        from jobfinder_worker.ollama_runtime import OllamaRuntimeHttpClient

        client = OllamaRuntimeHttpClient(base_url=settings.ollama_host)
        try:
            available = client.list_models(timeout_s=settings.ollama_timeout_seconds)
            running = client.list_running_models(timeout_s=settings.ollama_timeout_seconds)
        except Exception as exc:
            return {
                "online": False,
                "error": str(exc),
                "host": settings.ollama_host,
            }
        prefix = settings.ollama_custom_model_prefix
        return {
            "online": True,
            "host": settings.ollama_host,
            "available_models": list(available),
            "running_models": list(running),
            "structured_model": settings.ollama_structured_model,
            "reasoning_model": settings.ollama_reasoning_model,
            "custom_model_prefix": prefix,
            "custom_models": [m for m in available if m.startswith(prefix)],
        }

    return app
