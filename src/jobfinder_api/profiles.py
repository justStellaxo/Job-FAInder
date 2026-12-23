from __future__ import annotations

from typing import Annotated

from fastapi import (
    APIRouter,
    Depends,
    HTTPException,
    status,
)
from sqlalchemy import delete
from sqlalchemy.orm import Session

from jobfinder_api.db import get_session
from jobfinder_api.models import ApplicationAttemptORM
from jobfinder_api.schemas.external_search import ExternalSearchProviderRead
from jobfinder_api.schemas.resumes import (
    ActiveResumeUpdate,
    ProfileResumeRead,
    SearchProfileFromResumeCreate,
)
from jobfinder_api.schemas.search_profiles import (
    SearchProfileCreate,
    SearchProfileRead,
    SearchProfileUpdate,
)
from jobfinder_api.services.resumes import (
    build_profile_values_from_resume,
    get_resume,
    link_resume_to_profile,
    set_active_resume,
)
from jobfinder_api.services.search_profiles import (
    create_search_profile,
    get_search_profile,
    get_search_profile_by_name,
    list_search_profiles,
    update_search_profile,
)
from jobfinder_core.external_search import build_external_search_links

SessionDependency = Annotated[Session, Depends(get_session)]
router = APIRouter(tags=["Profiles"])


@router.delete("/api/v1/search-profiles/{profile_id}")
def delete_profile(profile_id: str, session: SessionDependency):
    profile = get_search_profile(session, profile_id)
    if not profile:
        raise HTTPException(404, "Profile not found.")
    if any(run.status in {"running", "queued"} for run in profile.search_runs):
        raise HTTPException(409, "Cancel running searches first.")
    from jobfinder_api.applications import busy

    if busy():
        raise HTTPException(409, "Finish the open application first.")
    session.execute(
        delete(ApplicationAttemptORM).where(ApplicationAttemptORM.profile_id == profile_id)
    )
    session.delete(profile)
    session.commit()
    return {"removed": profile_id}


@router.get("/api/v1/search-profiles", response_model=list[SearchProfileRead])
async def list_search_profiles_endpoint(
    session: SessionDependency,
) -> list[SearchProfileRead]:
    profiles = list_search_profiles(session)
    return [SearchProfileRead.model_validate(profile) for profile in profiles]


@router.post(
    "/api/v1/search-profiles",
    response_model=SearchProfileRead,
    status_code=status.HTTP_201_CREATED,
)
async def create_search_profile_endpoint(
    payload: SearchProfileCreate,
    session: SessionDependency,
) -> SearchProfileRead:
    existing = get_search_profile_by_name(session, payload.name)
    if existing is not None:
        raise HTTPException(
            status_code=status.HTTP_409_CONFLICT,
            detail="Search profile name already exists.",
        )

    profile = create_search_profile(session, payload)
    return SearchProfileRead.model_validate(profile)


@router.post(
    "/api/v1/search-profiles/from-resume",
    response_model=SearchProfileRead,
    status_code=status.HTTP_201_CREATED,
)
async def create_search_profile_from_resume_endpoint(
    payload: SearchProfileFromResumeCreate,
    session: SessionDependency,
) -> SearchProfileRead:
    resume = get_resume(session, payload.resume_id)
    if resume is None:
        raise HTTPException(
            status_code=status.HTTP_404_NOT_FOUND,
            detail="Resume not found.",
        )
    values = build_profile_values_from_resume(resume)
    name = payload.name or f"{resume.original_filename} profile"
    if get_search_profile_by_name(session, name) is not None:
        raise HTTPException(
            status_code=status.HTTP_409_CONFLICT,
            detail="Search profile name already exists.",
        )
    values.update(
        {
            key: value
            for key, value in {
                "target_titles": payload.target_titles,
                "preferred_locations": payload.preferred_locations,
                "remote_preferences": payload.remote_preferences,
                "required_skills": payload.required_skills,
            }.items()
            if value is not None
        }
    )
    profile = create_search_profile(
        session,
        SearchProfileCreate(name=name, active_resume_id=resume.id, **values),
    )
    link_resume_to_profile(session, profile, resume)
    profile = set_active_resume(session, profile, resume)
    return SearchProfileRead.model_validate(profile)


@router.get("/api/v1/search-profiles/{profile_id}", response_model=SearchProfileRead)
async def get_search_profile_endpoint(
    profile_id: str,
    session: SessionDependency,
) -> SearchProfileRead:
    profile = get_search_profile(session, profile_id)
    if profile is None:
        raise HTTPException(
            status_code=status.HTTP_404_NOT_FOUND,
            detail="Search profile not found.",
        )
    return SearchProfileRead.model_validate(profile)


@router.get(
    "/api/v1/search-profiles/{profile_id}/external-search-links",
    response_model=list[ExternalSearchProviderRead],
)
async def list_profile_external_search_links_endpoint(
    profile_id: str,
    session: SessionDependency,
) -> list[ExternalSearchProviderRead]:
    profile = get_search_profile(session, profile_id)
    if profile is None:
        raise HTTPException(
            status_code=status.HTTP_404_NOT_FOUND,
            detail="Search profile not found.",
        )
    return [
        ExternalSearchProviderRead(
            provider_id=provider.provider_id,
            name=provider.name,
            url=provider.url,
            integration_type=provider.integration_type,
            note=provider.note,
        )
        for provider in build_external_search_links(
            target_titles=profile.target_titles,
            preferred_locations=profile.preferred_locations,
            remote_preferences=profile.remote_preferences,
        )
    ]


@router.patch("/api/v1/search-profiles/{profile_id}", response_model=SearchProfileRead)
async def update_search_profile_endpoint(
    profile_id: str,
    payload: SearchProfileUpdate,
    session: SessionDependency,
) -> SearchProfileRead:
    profile = get_search_profile(session, profile_id)
    if profile is None:
        raise HTTPException(
            status_code=status.HTTP_404_NOT_FOUND,
            detail="Search profile not found.",
        )

    if payload.name is not None:
        existing = get_search_profile_by_name(session, payload.name)
        if existing is not None and existing.id != profile_id:
            raise HTTPException(
                status_code=status.HTTP_409_CONFLICT,
                detail="Search profile name already exists.",
            )

    updated = update_search_profile(session, profile, payload)
    return SearchProfileRead.model_validate(updated)


@router.post(
    "/api/v1/search-profiles/{profile_id}/resumes/{resume_id}",
    response_model=ProfileResumeRead,
)
async def link_profile_resume_endpoint(
    profile_id: str,
    resume_id: str,
    session: SessionDependency,
) -> ProfileResumeRead:
    profile = get_search_profile(session, profile_id)
    if profile is None:
        raise HTTPException(status_code=404, detail="Search profile not found.")
    resume = get_resume(session, resume_id)
    if resume is None:
        raise HTTPException(status_code=404, detail="Resume not found.")
    return ProfileResumeRead.model_validate(link_resume_to_profile(session, profile, resume))


@router.patch(
    "/api/v1/search-profiles/{profile_id}/active-resume",
    response_model=SearchProfileRead,
)
async def set_active_resume_endpoint(
    profile_id: str,
    payload: ActiveResumeUpdate,
    session: SessionDependency,
) -> SearchProfileRead:
    profile = get_search_profile(session, profile_id)
    if profile is None:
        raise HTTPException(status_code=404, detail="Search profile not found.")
    resume = None
    if payload.resume_id is not None:
        resume = get_resume(session, payload.resume_id)
        if resume is None:
            raise HTTPException(status_code=404, detail="Resume not found.")
    return SearchProfileRead.model_validate(set_active_resume(session, profile, resume))
