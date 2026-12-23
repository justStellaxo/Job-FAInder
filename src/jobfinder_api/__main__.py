"""Start the single-user workspace from a source checkout."""

from contextlib import nullcontext
from pathlib import Path

import uvicorn
from alembic.config import Config
from filelock import FileLock, Timeout
from sqlalchemy.engine import make_url

from alembic import command
from jobfinder_api.config import RESOURCE_ROOT, settings


def workspace_lock():
    url = make_url(settings.database_url)
    if url.get_backend_name() != "sqlite" or not url.database or url.database == ":memory:":
        return nullcontext()
    path = Path(url.database).resolve()
    path.parent.mkdir(parents=True, exist_ok=True)
    return FileLock(str(path) + ".lock", timeout=0)


def migrate() -> None:
    url = make_url(settings.database_url)
    if url.get_backend_name() == "sqlite" and url.database:
        Path(url.database).parent.mkdir(parents=True, exist_ok=True)
    root = RESOURCE_ROOT
    config = Config(str(root / "alembic.ini"))
    config.set_main_option("script_location", str(root / "alembic"))
    command.upgrade(config, "head")


if __name__ == "__main__":
    try:
        with workspace_lock():
            migrate()
            uvicorn.run("jobfinder_api.main:app", host="127.0.0.1", port=settings.port)
    except Timeout:
        raise SystemExit("This workspace is already open. Close the other server first.") from None
