"""User-selected boards. Only public IDs are accepted; hosts stay fixed."""

from datetime import UTC, datetime
from typing import Annotated
from urllib.error import HTTPError

import httpx
from fastapi import APIRouter, Depends, HTTPException
from pydantic import BaseModel, ConfigDict, Field, field_validator
from sqlalchemy import select
from sqlalchemy.orm import Session

from jobfinder_api.db import get_session
from jobfinder_api.models import JobBoardORM, utc_now
from jobfinder_worker.fetchers import fetch_board
from jobfinder_worker.public_boards import PROVIDERS, board_url

router = APIRouter(prefix="/api/v1/boards", tags=["Boards"])
DB = Annotated[Session, Depends(get_session)]


class Board(BaseModel):
    model_config = ConfigDict(extra="forbid")
    provider: str = Field(max_length=16)
    slug: str = Field(pattern=r"^[a-zA-Z0-9][a-zA-Z0-9_-]{0,49}$")


@router.get("/providers")
def providers():
    return [
        {
            "id": key,
            "label": spec.label,
            "hint": spec.hint,
            "example": spec.example,
            "feed": spec.feed,
        }
        for key, spec in PROVIDERS.items()
    ]


class SavedBoard(BaseModel):
    name: str
    last_success: datetime
    count: int

    @field_validator("last_success")
    @classmethod
    def utc_timestamp(cls, value: datetime):
        return value if value.tzinfo else value.replace(tzinfo=UTC)


@router.get("")
def list_boards(session: DB) -> list[SavedBoard]:
    return session.scalars(select(JobBoardORM).order_by(JobBoardORM.name)).all()


@router.post("/preview")
def preview(board: Board, session: DB, save: bool = False):
    name = f"{board.provider}:{board.slug}"
    if len(name) > 64:
        raise HTTPException(422, "Company ID too long for this provider.")
    try:
        board_url(board.provider, board.slug)
    except ValueError:
        raise HTTPException(422, "Invalid provider or company ID.") from None
    try:
        jobs = fetch_board(name)
    except HTTPError as exc:
        raise HTTPException(
            422, f"Board returned HTTP {exc.code}. Check provider and ID."
        ) from None
    except (ValueError, OSError, TypeError, httpx.HTTPError):
        raise HTTPException(502, "Board unavailable or invalid. Try again later.") from None
    if save:
        session.merge(JobBoardORM(name=name, count=len(jobs), last_success=utc_now()))
        session.commit()
    return {
        "name": name,
        "count": len(jobs),
        "examples": [
            {"title": job.title, "location": job.location_raw, "url": str(job.canonical_url)}
            for job in jobs[:4]
        ],
    }


@router.delete("/{name}")
def remove_board(name: str, session: DB):
    board = session.get(JobBoardORM, name)
    if board is None:
        raise HTTPException(404, "Board not found.")
    session.delete(board)
    session.commit()
    return {"removed": name}
