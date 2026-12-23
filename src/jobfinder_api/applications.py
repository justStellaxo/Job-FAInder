"""Single-user match cards, draft review and one-at-a-time browser handoff."""

from __future__ import annotations

from threading import Lock, Thread
from typing import Annotated, Literal

from fastapi import APIRouter, Depends, HTTPException
from pydantic import BaseModel, ConfigDict, Field
from sqlalchemy import select
from sqlalchemy.exc import IntegrityError
from sqlalchemy.orm import Session

from jobfinder_api.config import settings
from jobfinder_api.db import get_session
from jobfinder_api.models import ApplicationAttemptORM, SearchRunORM, SearchRunResultORM
from jobfinder_api.schemas.resumes import ResumeEnhancementRunRead
from jobfinder_api.services.matches import prepare_matches
from jobfinder_api.services.resume_enhancement import _supported, get_draft, render_docx
from jobfinder_api.services.review import set_search_run_result_review_status
from jobfinder_worker.application_browser import Progress, application_url, run_browser

router = APIRouter(prefix="/api/v1/applications", tags=["Applications"])
DB = Annotated[Session, Depends(get_session)]
_lock = Lock()
_current: Progress | None = None
TERMINAL = {"applied", "stopped", "verify", "unavailable"}
ELIGIBLE = {"unreviewed", "saved", "shortlisted"}


class Bundle(BaseModel):
    run_id: str
    resume_id: str
    result_ids: list[str] = Field(min_length=1, max_length=20)
    limit: int = Field(ge=1, le=10)
    use_ai: bool = False


class Contact(BaseModel):
    model_config = ConfigDict(extra="forbid", str_strip_whitespace=True)
    first: str = Field(min_length=1, max_length=90)
    last: str = Field(min_length=1, max_length=90)
    email: str = Field(pattern=r"^[^\s@]+@[^\s@]+\.[^\s@]+$", max_length=254)
    phone: str = Field(default="", max_length=50)
    linkedin: str = Field(default="", max_length=255)
    portfolio: str = Field(default="", max_length=255)


class Approval(BaseModel):
    model_config = ConfigDict(extra="forbid")
    result_id: str
    draft_id: str
    target: str
    title: str
    company: str
    original: str
    highlights: str
    contact: Contact
    action: Literal["fill_only", "approve_and_send"]


def busy():
    return _current is not None and _current.state not in TERMINAL


def _eligible(job, resume_id):
    profile = job.search_run.search_profile
    return (
        job.review_status in ELIGIBLE
        and job.search_run.status in {"completed", "partial"}
        and profile.active_resume_id == resume_id
        and profile.active_resume is not None
        and job.company_name.casefold()
        not in {s.strip().casefold() for s in profile.blacklisted_companies}
    )


@router.post("/bundle")
def bundle(payload: Bundle, session: DB):
    run = session.get(SearchRunORM, payload.run_id)
    if not run or run.search_profile.active_resume_id != payload.resume_id:
        raise HTTPException(409, "Choose the current resume and a completed search.")
    row = SearchRunResultORM
    rows = session.scalars(
        select(row)
        .where(row.search_run_id == run.id, row.id.in_(payload.result_ids))
        .order_by(row.final_score.desc(), row.id)
    ).all()
    if len(rows) != len(payload.result_ids):
        raise HTTPException(409, "Selection changed. Reload the search.")
    rows = [r for r in rows if _eligible(r, payload.resume_id)]
    limit = min(payload.limit, settings.ai_job_limit) if payload.use_ai else payload.limit
    if payload.use_ai:
        rows = rows[: settings.ai_job_limit]
    mode, matches = prepare_matches(session, run.search_profile, rows, limit, payload.use_ai)
    cards = []
    for job, enhancement in matches:
        target = application_url(job)
        if settings.env == "docker" or (
            target and session.get(ApplicationAttemptORM, target.casefold())
        ):
            target = None
        cards.append(
            {
                "result_id": job.id,
                "target": target,
                "enhancement": ResumeEnhancementRunRead.model_validate(enhancement),
            }
        )
    return {"mode": mode, "cards": cards}


def _worker(progress, engine, result_id, target, title, contact, document, send):
    try:
        outcome = run_browser(progress, target, title, contact, document, send)
        if outcome == "applied":
            with Session(engine) as session:
                job = session.get(SearchRunResultORM, result_id)
                if job and job.review_status == "check_submission":
                    set_search_run_result_review_status(
                        session, job, review_status="applied", review_note=job.review_notes
                    )
        progress.state = outcome
    except Exception:
        # Browser errors can include personal form values. Never log or return those.
        progress.state = "verify"


@router.post("/browser", status_code=202)
def launch(data: Approval, session: DB):
    global _current
    if settings.env == "docker":
        raise HTTPException(409, "The application browser requires a local desktop session.")
    draft = get_draft(session, data.draft_id)
    if not draft or draft.enhancement_run.search_run_result_id != data.result_id:
        raise HTTPException(409, "Choose the draft for this job.")
    run = draft.enhancement_run
    job = run.search_run_result
    target = application_url(job)
    sections = {s.section_name: s.section_text for s in draft.sections}
    if (
        not target
        or target != data.target
        or not _eligible(job, run.resume_id)
        or job.title != data.title
        or job.company_name != data.company
        or sections.get("Original Resume Snapshot") != data.original
        or sections.get("Targeted Experience") != data.highlights
        or any(
            s.user_decision == "approved" and not _supported(session, s) for s in run.suggestions
        )
    ):
        raise HTTPException(409, "Job, resume or evidence changed. Review a new card.")
    try:
        document = render_docx(draft)
    except ValueError:
        raise HTTPException(422, "Check the Word document before continuing.") from None
    contact = data.contact.model_dump()
    contact["full"] = f"{contact['first']} {contact['last']}"
    with _lock:
        if busy():
            raise HTTPException(409, "An application is already open.")
        session.add(
            ApplicationAttemptORM(
                target=target.casefold(), profile_id=job.search_run.search_profile_id
            )
        )
        try:
            set_search_run_result_review_status(
                session, job, review_status="check_submission", review_note=job.review_notes
            )
        except IntegrityError:
            session.rollback()
            raise HTTPException(409, "Already opened. Verify the application manually.") from None
        _current = Progress()
        Thread(
            target=_worker,
            args=(
                _current,
                session.get_bind(),
                job.id,
                target,
                job.title,
                contact,
                document,
                data.action == "approve_and_send",
            ),
            daemon=True,
        ).start()
        return {"id": _current.id}


@router.get("/browser")
def status():
    current = _current
    if not current:
        return {"state": "idle", "done": True}
    state = current.state
    return {"id": current.id, "state": state, "done": state in TERMINAL}


@router.post("/browser/{key}/{command}")
def control(key: str, command: Literal["continue", "stop"]):
    current = _current
    if not current or key != current.id or current.state in TERMINAL:
        raise HTTPException(409, "Session has ended.")
    if command == "stop":
        current.stop.set()
    elif current.state == "questions" and not current.clicked:
        current.resume.set()
    return status()
