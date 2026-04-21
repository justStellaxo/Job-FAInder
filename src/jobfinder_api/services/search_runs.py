from __future__ import annotations

from collections.abc import Sequence

from sqlalchemy import delete, select
from sqlalchemy.orm import Session, selectinload

from jobfinder_api.models import SearchRunORM, SearchRunResultORM, SearchRunSourceORM, utc_now
from jobfinder_api.schemas.search_runs import SearchRunCreate


def list_search_runs(
    session: Session,
    *,
    search_profile_id: str | None = None,
) -> Sequence[SearchRunORM]:
    statement = (
        select(SearchRunORM)
        .options(
            selectinload(SearchRunORM.search_profile),
            selectinload(SearchRunORM.sources),
            selectinload(SearchRunORM.results),
        )
        .order_by(SearchRunORM.started_at.desc())
    )
    if search_profile_id is not None:
        statement = statement.where(SearchRunORM.search_profile_id == search_profile_id)
    return session.scalars(statement).all()


def get_search_run(session: Session, run_id: str) -> SearchRunORM | None:
    statement = (
        select(SearchRunORM)
        .options(
            selectinload(SearchRunORM.search_profile),
            selectinload(SearchRunORM.sources),
            selectinload(SearchRunORM.results),
        )
        .where(SearchRunORM.id == run_id)
    )
    return session.scalar(statement)


def list_search_run_results(session: Session, run_id: str) -> Sequence[SearchRunResultORM]:
    statement = (
        select(SearchRunResultORM)
        .where(SearchRunResultORM.search_run_id == run_id)
        .order_by(
            SearchRunResultORM.final_score.desc(),
            SearchRunResultORM.created_at.asc(),
            SearchRunResultORM.id.asc(),
        )
    )
    return session.scalars(statement).all()


def create_search_run(session: Session, payload: SearchRunCreate) -> SearchRunORM:
    search_run = SearchRunORM(
        search_profile_id=payload.search_profile_id,
        sources=[
            SearchRunSourceORM(source_name=source_name) for source_name in payload.source_names
        ],
    )
    session.add(search_run)
    session.commit()

    created = get_search_run(session, search_run.id)
    if created is None:
        msg = "Created search run could not be reloaded."
        raise RuntimeError(msg)
    return created


def replace_search_run_results(
    session: Session,
    search_run: SearchRunORM,
    results: Sequence[SearchRunResultORM],
) -> Sequence[SearchRunResultORM]:
    session.execute(
        delete(SearchRunResultORM).where(SearchRunResultORM.search_run_id == search_run.id),
    )
    for result in results:
        result.search_run_id = search_run.id
    session.add_all(results)
    session.commit()

    return list_search_run_results(session, search_run.id)


def mark_search_run_running(session: Session, search_run: SearchRunORM) -> SearchRunORM:
    search_run.status = "running"
    search_run.started_at = utc_now()
    search_run.completed_at = None
    search_run.error_message = None
    for source in search_run.sources:
        source.status = "running"
        source.error_message = None
        source.fetched_count = 0

    session.add(search_run)
    session.commit()

    updated = get_search_run(session, search_run.id)
    if updated is None:
        msg = "Running search run could not be reloaded."
        raise RuntimeError(msg)
    return updated


def mark_search_run_completed(
    session: Session,
    search_run: SearchRunORM,
    *,
    fetched_counts: dict[str, int],
) -> SearchRunORM:
    search_run.status = "completed"
    search_run.completed_at = utc_now()
    search_run.error_message = None
    for source in search_run.sources:
        source.status = "completed"
        source.error_message = None
        source.fetched_count = fetched_counts.get(source.source_name, 0)

    session.add(search_run)
    session.commit()

    updated = get_search_run(session, search_run.id)
    if updated is None:
        msg = "Completed search run could not be reloaded."
        raise RuntimeError(msg)
    return updated


def mark_search_run_failed(
    session: Session,
    search_run: SearchRunORM,
    *,
    error_message: str,
) -> SearchRunORM:
    search_run.status = "failed"
    search_run.completed_at = utc_now()
    search_run.error_message = error_message
    for source in search_run.sources:
        if source.status == "completed":
            continue
        source.status = "failed"
        source.error_message = error_message

    session.add(search_run)
    session.commit()

    updated = get_search_run(session, search_run.id)
    if updated is None:
        msg = "Failed search run could not be reloaded."
        raise RuntimeError(msg)
    return updated
