from __future__ import annotations

from fastapi import (
    FastAPI,
    HTTPException,
    Request,
    status,
)
from fastapi.responses import HTMLResponse, PlainTextResponse, RedirectResponse
from fastapi.staticfiles import StaticFiles
from pydantic import BaseModel
from starlette.middleware.trustedhost import TrustedHostMiddleware

from jobfinder_api import companies, jobs, profiles, resumes, runs
from jobfinder_api.ai import router as ai_router
from jobfinder_api.applications import router as applications_router
from jobfinder_api.boards import router as boards_router
from jobfinder_api.config import RESOURCE_ROOT, settings
from jobfinder_api.library import router as library_router
from jobfinder_api.schemas.sources import SourceRead
from jobfinder_core import CandidateProfile, JobPosting, deduplicate_postings, score_job
from jobfinder_core.models import DedupeResult, JobScore
from jobfinder_core.sample_data import build_sample_jobs, build_sample_profile
from jobfinder_worker.fetchers import list_connector_metadata

WEB_DIR = RESOURCE_ROOT / "apps" / "web"
WEB_INDEX = WEB_DIR / "index.html"
WEB_MOCKUPS = WEB_DIR / "mockups.html"


class HealthResponse(BaseModel):
    status: str
    environment: str


class ScoreJobRequest(BaseModel):
    job: JobPosting
    profile: CandidateProfile


class DedupeJobsRequest(BaseModel):
    jobs: list[JobPosting]


def create_app() -> FastAPI:
    app = FastAPI(title=settings.app_name)
    app.add_middleware(
        TrustedHostMiddleware, allowed_hosts=["localhost", "127.0.0.1", "testserver"]
    )
    app.include_router(ai_router)
    app.include_router(applications_router)
    app.include_router(profiles.router)
    app.include_router(runs.router)
    app.include_router(jobs.router)
    app.include_router(companies.router)
    app.include_router(resumes.router)
    app.include_router(boards_router)
    app.include_router(library_router)

    @app.middleware("http")
    async def local_requests(request: Request, call_next):
        origin = request.headers.get("origin")
        if origin and origin != f"{request.url.scheme}://{request.url.netloc}":
            return PlainTextResponse("Cross-origin requests are disabled.", status_code=403)
        response = await call_next(request)
        response.headers["X-Frame-Options"] = "DENY"
        response.headers["Cache-Control"] = "no-store"
        response.headers["X-Content-Type-Options"] = "nosniff"
        if request.url.path == "/app":
            response.headers["Content-Security-Policy"] = (
                "default-src 'self'; object-src 'none'; base-uri 'none'; form-action 'self'"
            )
        return response

    @app.get("/", include_in_schema=False)
    async def index() -> RedirectResponse:
        return RedirectResponse("/app")

    if WEB_DIR.exists():
        app.mount("/app/assets", StaticFiles(directory=str(WEB_DIR)), name="web-assets")

    @app.get("/health", response_model=HealthResponse)
    async def healthcheck() -> HealthResponse:
        return HealthResponse(
            status="ok",
            environment=settings.env,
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

    return app
