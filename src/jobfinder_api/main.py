from contextlib import asynccontextmanager

from sqlalchemy import select

from jobfinder_api.app import create_app
from jobfinder_api.db import SessionLocal
from jobfinder_api.models import SearchRunORM
from jobfinder_api.services.search_runs import mark_search_run_failed


@asynccontextmanager
async def lifespan(app):
    # This entry point exclusively owns execution for a single-user database.
    with SessionLocal() as session:
        interrupted = session.scalars(
            select(SearchRunORM).where(SearchRunORM.status.in_(["queued", "running"]))
        ).all()
        for run in interrupted:
            mark_search_run_failed(session, run, error_message="Server restarted. Retry search.")
    yield


app = create_app()
app.router.lifespan_context = lifespan
