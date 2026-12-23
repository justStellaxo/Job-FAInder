from __future__ import annotations

from typing import Annotated

from fastapi import (
    APIRouter,
    Depends,
    File,
    HTTPException,
    UploadFile,
    status,
)
from fastapi.responses import PlainTextResponse, Response
from sqlalchemy.orm import Session

from jobfinder_api.config import settings
from jobfinder_api.db import get_session
from jobfinder_api.schemas.resumes import (
    ResumeCreate,
    ResumeDetailRead,
    ResumeDraftCreate,
    ResumeDraftRead,
    ResumeDraftSectionRead,
    ResumeDraftSectionUpdate,
    ResumeEnhancementRunCreate,
    ResumeEnhancementRunRead,
    ResumeEnhancementSuggestionRead,
    ResumeEnhancementSuggestionUpdate,
    ResumeFactRead,
    ResumeParseRead,
    ResumeSummaryRead,
)
from jobfinder_api.services.jobs import get_job
from jobfinder_api.services.resume_enhancement import (
    create_draft,
    create_enhancement_run,
    get_draft,
    get_enhancement_run,
    render_docx,
    render_draft_export,
    update_draft_section,
    update_suggestion_decision,
)
from jobfinder_api.services.resumes import (
    create_resume_from_bytes,
    create_resume_from_text,
    get_resume,
    list_resume_facts,
    list_resumes,
    parse_resume,
)
from jobfinder_api.services.search_profiles import profile_has_resume as _profile_has_resume

SessionDependency = Annotated[Session, Depends(get_session)]
router = APIRouter(tags=["Resumes"])


def _result_profile_has_resume(result, resume_id: str) -> bool:
    search_run = result.search_run
    profile = search_run.search_profile
    return _profile_has_resume(profile, resume_id)


@router.post(
    "/api/v1/resumes",
    response_model=ResumeDetailRead,
    status_code=status.HTTP_201_CREATED,
)
async def create_resume_endpoint(
    payload: ResumeCreate,
    session: SessionDependency,
) -> ResumeDetailRead:
    try:
        resume = create_resume_from_text(session, payload)
    except ValueError as exc:
        raise HTTPException(status_code=400, detail=str(exc)) from exc
    return ResumeDetailRead.model_validate(resume)


@router.post(
    "/api/v1/resumes/upload",
    response_model=ResumeDetailRead,
    status_code=status.HTTP_201_CREATED,
)
async def upload_resume_endpoint(
    file: Annotated[UploadFile, File()],
    session: SessionDependency,
) -> ResumeDetailRead:
    filename = file.filename or "resume"
    content_type = file.content_type or "application/octet-stream"
    content = await file.read(settings.resume_max_upload_bytes + 1)
    try:
        resume = create_resume_from_bytes(
            session,
            filename=filename,
            content_type=content_type,
            content=content,
        )
    except ValueError as exc:
        raise HTTPException(status_code=400, detail=str(exc)) from exc
    return ResumeDetailRead.model_validate(resume)


@router.get("/api/v1/resumes", response_model=list[ResumeSummaryRead])
async def list_resumes_endpoint(session: SessionDependency) -> list[ResumeSummaryRead]:
    return [ResumeSummaryRead.model_validate(resume) for resume in list_resumes(session)]


@router.get("/api/v1/resumes/{resume_id}", response_model=ResumeDetailRead)
async def get_resume_endpoint(resume_id: str, session: SessionDependency) -> ResumeDetailRead:
    resume = get_resume(session, resume_id)
    if resume is None:
        raise HTTPException(status_code=404, detail="Resume not found.")
    return ResumeDetailRead.model_validate(resume)


@router.post("/api/v1/resumes/{resume_id}/parse", response_model=ResumeParseRead)
def parse_resume_endpoint(
    resume_id: str,
    session: SessionDependency,
    refresh: bool = False,
) -> ResumeParseRead:
    resume = get_resume(session, resume_id)
    if resume is None:
        raise HTTPException(status_code=404, detail="Resume not found.")
    try:
        return ResumeParseRead.model_validate(parse_resume(session, resume, refresh=refresh))
    except (ValueError, OSError):
        raise HTTPException(422, "Cannot read original resume. Check its file.") from None


@router.get("/api/v1/resumes/{resume_id}/facts", response_model=list[ResumeFactRead])
async def list_resume_facts_endpoint(
    resume_id: str,
    session: SessionDependency,
) -> list[ResumeFactRead]:
    if get_resume(session, resume_id) is None:
        raise HTTPException(status_code=404, detail="Resume not found.")
    return [ResumeFactRead.model_validate(fact) for fact in list_resume_facts(session, resume_id)]


@router.post(
    "/api/v1/jobs/{result_id}/resume-enhancement-runs",
    response_model=ResumeEnhancementRunRead,
)
def create_resume_enhancement_run_endpoint(
    result_id: str,
    payload: ResumeEnhancementRunCreate,
    session: SessionDependency,
) -> ResumeEnhancementRunRead:
    result = get_job(session, result_id)
    if result is None:
        raise HTTPException(status_code=404, detail="Search run result not found.")
    resume_id = payload.resume_id
    if resume_id is None and result.resume_match is not None:
        resume_id = result.resume_match.resume_id
    if resume_id is not None:
        if get_resume(session, resume_id) is None:
            raise HTTPException(status_code=404, detail="Resume not found.")
        if not _result_profile_has_resume(result, resume_id):
            raise HTTPException(
                status_code=status.HTTP_409_CONFLICT,
                detail="Resume is not linked to the result search profile.",
            )
    run = create_enhancement_run(session, result, resume_id=resume_id)
    return ResumeEnhancementRunRead.model_validate(run)


@router.get(
    "/api/v1/resume-enhancement-runs/{run_id}",
    response_model=ResumeEnhancementRunRead,
)
async def get_resume_enhancement_run_endpoint(
    run_id: str,
    session: SessionDependency,
) -> ResumeEnhancementRunRead:
    run = get_enhancement_run(session, run_id)
    if run is None:
        raise HTTPException(status_code=404, detail="Resume enhancement run not found.")
    return ResumeEnhancementRunRead.model_validate(run)


@router.patch(
    "/api/v1/resume-enhancement-suggestions/{suggestion_id}",
    response_model=ResumeEnhancementSuggestionRead,
)
async def update_resume_enhancement_suggestion_endpoint(
    suggestion_id: str,
    payload: ResumeEnhancementSuggestionUpdate,
    session: SessionDependency,
) -> ResumeEnhancementSuggestionRead:
    try:
        suggestion = update_suggestion_decision(
            session,
            suggestion_id,
            user_decision=payload.user_decision,
        )
    except ValueError as exc:
        raise HTTPException(status_code=409, detail=str(exc)) from exc
    if suggestion is None:
        raise HTTPException(status_code=404, detail="Resume enhancement suggestion not found.")
    return ResumeEnhancementSuggestionRead.model_validate(suggestion)


@router.post(
    "/api/v1/resume-enhancement-runs/{run_id}/draft",
    response_model=ResumeDraftRead,
)
async def create_resume_draft_endpoint(
    run_id: str,
    payload: ResumeDraftCreate,
    session: SessionDependency,
) -> ResumeDraftRead:
    run = get_enhancement_run(session, run_id)
    if run is None:
        raise HTTPException(status_code=404, detail="Resume enhancement run not found.")
    return ResumeDraftRead.model_validate(
        create_draft(session, run, approved_only=payload.approved_only)
    )


@router.patch(
    "/api/v1/resume-draft-sections/{section_id}",
    response_model=ResumeDraftSectionRead,
)
async def update_resume_draft_section_endpoint(
    section_id: str,
    payload: ResumeDraftSectionUpdate,
    session: SessionDependency,
) -> ResumeDraftSectionRead:
    section = update_draft_section(
        session,
        section_id,
        section_text=payload.section_text,
    )
    if section is None:
        raise HTTPException(status_code=404, detail="Resume draft section not found.")
    return ResumeDraftSectionRead.model_validate(section)


@router.get("/api/v1/resume-drafts/{draft_id}/export")
def export_resume_draft_endpoint(
    draft_id: str,
    session: SessionDependency,
    format: str = "markdown",
) -> Response:
    draft = get_draft(session, draft_id)
    if draft is None:
        raise HTTPException(status_code=404, detail="Resume draft not found.")
    try:
        if format == "docx":
            return Response(
                render_docx(draft),
                media_type="application/vnd.openxmlformats-officedocument.wordprocessingml.document",
                headers={"Content-Disposition": 'attachment; filename="resume.docx"'},
            )
        body = render_draft_export(draft, export_format=format)
    except ValueError as exc:
        raise HTTPException(status_code=400, detail=str(exc)) from exc
    media_type = "text/markdown; charset=utf-8" if format == "markdown" else "text/plain"
    extension = "md" if format == "markdown" else "txt"
    return PlainTextResponse(
        body,
        media_type=media_type,
        headers={
            "Content-Disposition": f'attachment; filename="resume-draft-{draft.id}.{extension}"'
        },
    )
