from __future__ import annotations

from typing import Annotated

from fastapi import (
    APIRouter,
    Depends,
    HTTPException,
    status,
)
from sqlalchemy.orm import Session

from jobfinder_api.db import get_session
from jobfinder_api.models import SearchRunORM, SearchRunResultORM
from jobfinder_api.schemas.review import ReviewDecisionCreate, ReviewDecisionUpdate
from jobfinder_api.schemas.search_runs import (
    SearchRunResultRead,
)
from jobfinder_api.services.jobs import get_job, list_jobs
from jobfinder_api.services.review import (
    get_search_run_result,
    set_search_run_result_review_status,
)

SessionDependency = Annotated[Session, Depends(get_session)]
router = APIRouter(tags=["Jobs"])


@router.get("/api/v1/tracker/{profile_id}", response_model=list[SearchRunResultRead])
def tracker(profile_id: str, session: SessionDependency):
    from jobfinder_api.services.jobs import result_statement

    row = SearchRunResultORM
    reviewed = session.scalars(
        result_statement()
        .join(SearchRunORM)
        .where(
            SearchRunORM.search_profile_id == profile_id,
            row.review_status.not_in(["unreviewed", "ignored"]),
        )
        .order_by(None)
        .order_by(row.created_at.desc())
    )
    newest = {}
    for result in reviewed:
        newest.setdefault((result.source_name, result.external_job_id), result)
    return list(newest.values())


@router.get("/api/v1/jobs", response_model=list[SearchRunResultRead])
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


@router.get("/api/v1/jobs/{result_id}", response_model=SearchRunResultRead)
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


@router.get("/api/v1/jobs/{result_id}/resume-match")
async def get_job_resume_match_endpoint(
    result_id: str,
    session: SessionDependency,
) -> object:
    result = get_job(session, result_id)
    if result is None:
        raise HTTPException(status_code=404, detail="Search run result not found.")
    return result.resume_match


@router.post("/api/v1/results/{result_id}/save", response_model=SearchRunResultRead)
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


@router.patch("/api/v1/results/{result_id}/review", response_model=SearchRunResultRead)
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


@router.post("/api/v1/results/{result_id}/shortlist", response_model=SearchRunResultRead)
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


@router.post("/api/v1/results/{result_id}/ignore", response_model=SearchRunResultRead)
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
