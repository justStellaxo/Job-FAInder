from __future__ import annotations

from typing import Annotated

from fastapi import (
    APIRouter,
    BackgroundTasks,
    Depends,
    HTTPException,
    status,
)
from sqlalchemy.orm import Session

from jobfinder_api.db import SessionLocal, get_session
from jobfinder_api.models import SearchRunORM
from jobfinder_api.schemas.search_runs import (
    SearchRunCreate,
    SearchRunEventRead,
    SearchRunRead,
    SearchRunResultRead,
    SearchRunStatusRead,
)
from jobfinder_api.services.resumes import (
    get_resume,
)
from jobfinder_api.services.search_profiles import (
    get_search_profile,
)
from jobfinder_api.services.search_profiles import profile_has_resume as _profile_has_resume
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

SessionDependency = Annotated[Session, Depends(get_session)]
router = APIRouter(tags=["Runs"])


def execute_queued(run_id: str):
    from jobfinder_worker.main import run_search_run

    with SessionLocal() as session:
        run = session.get(SearchRunORM, run_id)
        if run and run.status == "queued":
            try:
                run_search_run(run_id, session=session)
            except ValueError:
                # Either another executor claimed the run, or failure was persisted.
                session.rollback()


@router.get("/api/v1/search-runs", response_model=list[SearchRunRead])
async def list_search_runs_endpoint(
    session: SessionDependency,
    search_profile_id: str | None = None,
) -> list[SearchRunRead]:
    runs = list_search_runs(session, search_profile_id=search_profile_id)
    return [SearchRunRead.model_validate(run) for run in runs]


@router.post(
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


@router.get("/api/v1/search-runs/{run_id}", response_model=SearchRunRead)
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


@router.get("/api/v1/search-runs/{run_id}/results", response_model=list[SearchRunResultRead])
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


@router.get("/api/v1/search-runs/{run_id}/status", response_model=SearchRunStatusRead)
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
            SearchRunEventRead.model_validate(latest_event) if latest_event is not None else None
        ),
    )


@router.get("/api/v1/search-runs/{run_id}/events", response_model=list[SearchRunEventRead])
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


@router.post("/api/v1/search-runs/{run_id}/execute", response_model=SearchRunRead)
def execute_search_run_endpoint(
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
        try:
            mark_search_run_queued(session, run)
        except ValueError as exc:
            raise HTTPException(409, str(exc)) from None
        background_tasks.add_task(execute_queued, run_id)

    executed = get_search_run(session, run_id)
    if executed is None:
        raise HTTPException(
            status_code=status.HTTP_404_NOT_FOUND,
            detail="Search run not found.",
        )
    return SearchRunRead.model_validate(executed)


@router.post("/api/v1/search-runs/{run_id}/cancel", response_model=SearchRunRead)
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
    try:
        return SearchRunRead.model_validate(mark_search_run_cancelled(session, run))
    except ValueError as exc:
        raise HTTPException(409, str(exc)) from None
