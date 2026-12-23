from __future__ import annotations

from collections.abc import Sequence

from sqlalchemy import select
from sqlalchemy.orm import Session, selectinload

from jobfinder_api.models import ProfileResumeORM, SearchProfileORM
from jobfinder_api.schemas.search_profiles import (
    SearchProfileBase,
    SearchProfileCreate,
    SearchProfileUpdate,
)


def profile_has_resume(profile: SearchProfileORM, resume_id: str) -> bool:
    return any(link.resume_id == resume_id for link in profile.profile_resumes)


def list_search_profiles(session: Session) -> Sequence[SearchProfileORM]:
    statement = (
        select(SearchProfileORM)
        .options(selectinload(SearchProfileORM.profile_resumes).selectinload(ProfileResumeORM.resume))
        .order_by(SearchProfileORM.created_at.desc())
    )
    return session.scalars(statement).all()


def get_search_profile(session: Session, profile_id: str) -> SearchProfileORM | None:
    statement = (
        select(SearchProfileORM)
        .options(selectinload(SearchProfileORM.profile_resumes).selectinload(ProfileResumeORM.resume))
        .where(SearchProfileORM.id == profile_id)
    )
    return session.scalar(statement)


def get_search_profile_by_name(session: Session, name: str) -> SearchProfileORM | None:
    statement = select(SearchProfileORM).where(SearchProfileORM.name == name)
    return session.scalar(statement)


def create_search_profile(
    session: Session,
    payload: SearchProfileCreate,
) -> SearchProfileORM:
    profile = SearchProfileORM(**payload.model_dump())
    session.add(profile)
    session.commit()
    session.refresh(profile)
    return profile


def update_search_profile(
    session: Session,
    profile: SearchProfileORM,
    payload: SearchProfileUpdate,
) -> SearchProfileORM:
    updates = payload.model_dump(exclude_unset=True)
    merged_values = {
        "name": profile.name,
        "target_titles": profile.target_titles,
        "required_skills": profile.required_skills,
        "nice_to_have_skills": profile.nice_to_have_skills,
        "priority_skills": profile.priority_skills,
        "preferred_locations": profile.preferred_locations,
        "remote_preferences": profile.remote_preferences,
        "preferred_languages": profile.preferred_languages,
        "salary_min": profile.salary_min,
        "salary_max": profile.salary_max,
        "blacklisted_companies": profile.blacklisted_companies,
        "whitelisted_companies": profile.whitelisted_companies,
        "active_resume_id": profile.active_resume_id,
    }
    merged_values.update(updates)
    SearchProfileBase.model_validate(merged_values)

    for field_name, value in updates.items():
        setattr(profile, field_name, value)

    session.add(profile)
    session.commit()
    session.refresh(profile)
    return profile
