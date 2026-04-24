from __future__ import annotations

from collections.abc import Sequence

from sqlalchemy import select
from sqlalchemy.orm import Session, selectinload

from jobfinder_api.models import ResumeEnhancementRunORM, ResumeMatchORM, SearchRunResultORM


def _result_statement():
    return (
        select(SearchRunResultORM)
        .options(
            selectinload(SearchRunResultORM.company),
            selectinload(SearchRunResultORM.evidence_items),
            selectinload(SearchRunResultORM.resume_match).selectinload(
                ResumeMatchORM.requirement_matches,
            ),
            selectinload(SearchRunResultORM.evidence_claims),
            selectinload(SearchRunResultORM.enhancement_runs).selectinload(
                ResumeEnhancementRunORM.suggestions,
            ),
        )
        .order_by(
            SearchRunResultORM.final_score.desc(),
            SearchRunResultORM.created_at.asc(),
            SearchRunResultORM.id.asc(),
        )
    )


def list_jobs(
    session: Session,
    *,
    search_run_id: str | None = None,
    review_status: str | None = None,
    fit_band: str | None = None,
    source_name: str | None = None,
) -> Sequence[SearchRunResultORM]:
    statement = _result_statement()
    if search_run_id is not None:
        statement = statement.where(SearchRunResultORM.search_run_id == search_run_id)
    if review_status is not None:
        statement = statement.where(SearchRunResultORM.review_status == review_status)
    if fit_band is not None:
        statement = statement.where(SearchRunResultORM.fit_band == fit_band)
    if source_name is not None:
        statement = statement.where(SearchRunResultORM.source_name == source_name)
    return session.scalars(statement).all()


def get_job(session: Session, result_id: str) -> SearchRunResultORM | None:
    statement = _result_statement().where(SearchRunResultORM.id == result_id)
    return session.scalar(statement)
