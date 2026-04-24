from __future__ import annotations

from typing import Literal

from pydantic import BaseModel, Field, HttpUrl

RemoteType = Literal["remote", "hybrid", "onsite", "unknown"]
FitBand = Literal["low", "medium", "high"]


class JobPosting(BaseModel):
    source_name: str
    external_job_id: str
    canonical_url: HttpUrl
    company_name: str
    title: str
    location_raw: str
    location_normalized: str | None = None
    remote_type: RemoteType = "unknown"
    description_text: str
    required_skills: list[str] = Field(default_factory=list)


class CandidateProfile(BaseModel):
    full_name: str
    target_titles: list[str] = Field(default_factory=list)
    preferred_locations: list[str] = Field(default_factory=list)
    remote_preferences: list[RemoteType] = Field(default_factory=lambda: ["remote", "hybrid"])
    must_have_skills: list[str] = Field(default_factory=list)
    nice_to_have_skills: list[str] = Field(default_factory=list)
    priority_skills: list[str] = Field(default_factory=list)
    preferred_languages: list[str] = Field(default_factory=list)
    salary_min: int | None = None
    salary_max: int | None = None
    blacklisted_companies: list[str] = Field(default_factory=list)
    whitelisted_companies: list[str] = Field(default_factory=list)


class JobScore(BaseModel):
    rules_score: float
    final_score: float
    fit_band: FitBand
    matching_skills: list[str]
    missing_skills: list[str]
    reasons: list[str]


class DuplicateGroup(BaseModel):
    canonical_job_id: str
    duplicate_job_ids: list[str]


class DedupeResult(BaseModel):
    unique_postings: list[JobPosting]
    duplicate_groups: list[DuplicateGroup]
