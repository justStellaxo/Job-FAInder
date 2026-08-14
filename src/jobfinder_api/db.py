from __future__ import annotations

from collections.abc import AsyncGenerator

from sqlalchemy import create_engine
from sqlalchemy.orm import DeclarativeBase, Session, sessionmaker

from jobfinder_api.config import settings


def _build_engine(database_url: str):
    """Create a SQLAlchemy engine with appropriate settings for the database type."""
    kwargs: dict = {"future": True}
    if database_url.startswith("sqlite"):
        kwargs["connect_args"] = {"check_same_thread": False}
        kwargs["pool_pre_ping"] = True
    else:
        kwargs["pool_pre_ping"] = True
    return create_engine(database_url, **kwargs)


class Base(DeclarativeBase):
    pass


engine = _build_engine(settings.database_url)
SessionLocal = sessionmaker(bind=engine, autoflush=False, autocommit=False, expire_on_commit=False)


async def get_session() -> AsyncGenerator[Session, None]:
    with SessionLocal() as session:
        yield session