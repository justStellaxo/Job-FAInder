"""Stored resumes, verified facts and previous drafts."""

from typing import Annotated

from fastapi import APIRouter, Depends, HTTPException
from pydantic import BaseModel, Field
from sqlalchemy import select
from sqlalchemy.orm import Session

from jobfinder_api.db import get_session
from jobfinder_api.models import ResumeEnhancementRunORM, ResumeFactORM, ResumeParseORM
from jobfinder_api.schemas.resumes import ResumeEnhancementRunRead, ResumeFactRead
from jobfinder_api.services.resume_enhancement import get_enhancement_run
from jobfinder_api.services.resumes import delete_resume, get_resume

router = APIRouter(prefix="/api/v1", tags=["Resume library"])
DB = Annotated[Session, Depends(get_session)]


class FactEdit(BaseModel):
    value: str = Field(min_length=1, max_length=255)
    confirmed: bool


@router.patch("/resumes/{resume_id}/facts/{fact_id}")
def edit_fact(resume_id: str, fact_id: str, edit: FactEdit, session: DB) -> ResumeFactRead:
    fact = session.get(ResumeFactORM, fact_id)
    if not fact or fact.resume_id != resume_id:
        raise HTTPException(404, "Fact not found.")
    value = edit.value.strip()
    if value != fact.fact_value:
        text = fact.resume.raw_text or ""
        start = text.lower().find(value.lower())
        if fact.fact_type != "skill" or not value or start < 0:
            raise HTTPException(422, "Use an exact skill from the original resume.")
        fact.source_start = start
        fact.source_end = start + len(value)
        fact.source_text = text[start : fact.source_end]
        fact.fact_value = value
        fact.normalized_value = " ".join(value.lower().split())
    fact.user_confirmed = edit.confirmed
    session.commit()
    return ResumeFactRead.model_validate(fact)


@router.get("/resumes/{resume_id}/analysis")
def analysis(resume_id: str, session: DB):
    latest = session.scalar(
        select(ResumeParseORM)
        .where(ResumeParseORM.resume_id == resume_id)
        .order_by(ResumeParseORM.created_at.desc())
    )
    return latest.structured_json if latest else {}


@router.delete("/resumes/{resume_id}")
def remove_resume(resume_id: str, session: DB):
    from jobfinder_api.applications import busy

    if busy():
        raise HTTPException(409, "Finish the open application first.")
    resume = get_resume(session, resume_id)
    if not resume:
        raise HTTPException(404, "Resume not found.")
    try:
        delete_resume(session, resume)
    except (ValueError, OSError):
        session.rollback()
        raise HTTPException(409, "Stop active searches and check resume file access.") from None
    return {"removed": resume_id}


@router.get("/jobs/{result_id}/enhancements")
def enhancements(result_id: str, session: DB) -> list[ResumeEnhancementRunRead]:
    ids = session.scalars(
        select(ResumeEnhancementRunORM.id)
        .where(ResumeEnhancementRunORM.search_run_result_id == result_id)
        .order_by(ResumeEnhancementRunORM.created_at.desc())
    )
    return [
        ResumeEnhancementRunRead.model_validate(get_enhancement_run(session, key)) for key in ids
    ]
