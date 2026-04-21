from __future__ import annotations

from collections.abc import Sequence

from sqlalchemy import select
from sqlalchemy.orm import Session, selectinload

from jobfinder_api.models import SearchRunORM, SearchRunSourceORM
from jobfinder_api.schemas.search_runs import SearchRunCreate


def list_search_runs(
    session: Session,
    *,
    search_profile_id: str | None = None,
) -> Sequence[SearchRunORM]:
    statement = (
        select(SearchRunORM)
        .options(selectinload(SearchRunORM.sources))
        .order_by(SearchRunORM.started_at.desc())
    )
    if search_profile_id is not None:
        statement = statement.where(SearchRunORM.search_profile_id == search_profile_id)
    return session.scalars(statement).all()


def get_search_run(session: Session, run_id: str) -> SearchRunORM | None:
    statement = (
        select(SearchRunORM)
        .options(selectinload(SearchRunORM.sources))
        .where(SearchRunORM.id == run_id)
    )
    return session.scalar(statement)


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
