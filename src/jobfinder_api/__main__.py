"""Start the single-user workspace from a source checkout."""

from pathlib import Path

import uvicorn
from alembic.config import Config
from sqlalchemy.engine import make_url

from alembic import command
from jobfinder_api.config import settings


def migrate() -> None:
    url = make_url(settings.database_url)
    if url.get_backend_name() == "sqlite" and url.database:
        Path(url.database).parent.mkdir(parents=True, exist_ok=True)
    root = Path(__file__).resolve().parents[2]
    config = Config(str(root / "alembic.ini"))
    config.set_main_option("script_location", str(root / "alembic"))
    command.upgrade(config, "head")


if __name__ == "__main__":
    migrate()
    uvicorn.run("jobfinder_api.main:app", host="127.0.0.1", port=settings.port)
