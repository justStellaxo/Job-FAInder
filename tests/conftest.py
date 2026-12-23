from __future__ import annotations

from collections.abc import AsyncGenerator, Generator
from pathlib import Path

import pytest
from alembic.config import Config
from httpx import ASGITransport, AsyncClient
from pydantic import SecretStr
from sqlalchemy import create_engine
from sqlalchemy.orm import Session, sessionmaker

from alembic import command
from jobfinder_api.app import create_app
from jobfinder_api.config import settings
from jobfinder_api.db import get_session

ROOT = Path(__file__).resolve().parents[1]


@pytest.fixture(autouse=True)
def disable_live_ai_and_search_by_default(
    monkeypatch: pytest.MonkeyPatch, request, tmp_path
) -> None:
    monkeypatch.setattr(settings, "resume_storage_path", str(tmp_path / "resumes"))
    if request.node.get_closest_marker("openai") is None:
        monkeypatch.setattr(settings, "windows_vault", False)
        monkeypatch.setattr(settings, "openai_api_key", SecretStr("test"))
        monkeypatch.setattr(settings, "standard_key", SecretStr(""))
        monkeypatch.setattr(settings, "openai_base_url", "https://api.openai.com/v1")
        monkeypatch.setattr(settings, "ai_job_limit", 5)
    monkeypatch.setattr(settings, "ai_enabled", False)
    monkeypatch.setattr(settings, "web_search_enabled", False)
    monkeypatch.setattr(settings, "live_connectors_enabled", False)
    from jobfinder_worker import fetchers

    monkeypatch.setattr(fetchers, "CONNECTORS", fetchers.build_connectors())
    monkeypatch.setattr(settings, "company_research_web_enabled", False)


@pytest.fixture
def migrated_sqlite_url(tmp_path: Path) -> str:
    database_path = tmp_path / "test.db"
    database_url = f"sqlite:///{database_path}"

    alembic_config = Config(str(ROOT / "alembic.ini"))
    alembic_config.set_main_option("script_location", str(ROOT / "alembic"))
    alembic_config.set_main_option("sqlalchemy.url", database_url)
    command.upgrade(alembic_config, "head")

    return database_url


@pytest.fixture
def db_session(migrated_sqlite_url: str) -> Generator[Session, None, None]:
    engine = create_engine(
        migrated_sqlite_url,
        future=True,
        connect_args={"check_same_thread": False},
    )
    testing_session_local = sessionmaker(bind=engine, expire_on_commit=False, autoflush=False)

    with testing_session_local() as session:
        yield session

    engine.dispose()


@pytest.fixture
async def client(db_session: Session) -> AsyncGenerator[AsyncClient, None]:
    app = create_app()

    async def override_get_session() -> AsyncGenerator[Session, None]:
        yield db_session

    app.dependency_overrides[get_session] = override_get_session

    transport = ASGITransport(app=app)
    async with AsyncClient(transport=transport, base_url="http://testserver") as test_client:
        yield test_client

    app.dependency_overrides.clear()
