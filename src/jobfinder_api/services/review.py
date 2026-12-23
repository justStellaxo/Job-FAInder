from __future__ import annotations

from sqlalchemy import select, update
from sqlalchemy.orm import Session

from jobfinder_api.models import SearchRunORM, SearchRunResultORM
from jobfinder_api.services.jobs import get_job
from jobfinder_api.services.search_runs import append_search_run_event


def get_search_run_result(session: Session, result_id: str) -> SearchRunResultORM | None:
    return get_job(session, result_id)


def set_search_run_result_review_status(
    session: Session,
    result: SearchRunResultORM,
    *,
    review_status: str,
    review_note: str | None = None,
) -> SearchRunResultORM:
    profile_runs = select(SearchRunORM.id).where(
        SearchRunORM.search_profile_id == result.search_run.search_profile_id
    )
    session.execute(
        update(SearchRunResultORM)
        .where(
            SearchRunResultORM.search_run_id.in_(profile_runs),
            SearchRunResultORM.source_name == result.source_name,
            SearchRunResultORM.external_job_id == result.external_job_id,
        )
        .values(review_status=review_status, review_notes=review_note)
    )
    append_search_run_event(
        session,
        result.search_run,
        event_type=f"result_{review_status}",
        message=review_note,
        payload_json={
            "result_id": result.id,
            "external_job_id": result.external_job_id,
            "review_status": review_status,
        },
    )
    session.commit()
    session.refresh(result)
    return result
