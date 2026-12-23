from __future__ import annotations

from datetime import datetime

from pydantic import BaseModel, ConfigDict, Field, model_validator

from jobfinder_core.statuses import UserDecision


class ResumeCreate(BaseModel):
    original_filename: str = Field(min_length=1, max_length=255)
    content_type: str = Field(default="text/plain", min_length=1, max_length=120)
    raw_text: str = Field(min_length=1)


class ResumeRead(BaseModel):
    model_config = ConfigDict(from_attributes=True)

    id: str
    original_filename: str
    content_type: str
    storage_path: str
    checksum_sha256: str
    size_bytes: int
    raw_text: str | None
    created_at: datetime
    updated_at: datetime


class ResumeSummaryRead(BaseModel):
    model_config = ConfigDict(from_attributes=True)

    id: str
    original_filename: str
    content_type: str
    checksum_sha256: str
    size_bytes: int
    created_at: datetime
    updated_at: datetime


class ResumeDetailRead(ResumeSummaryRead):
    raw_text: str | None


class ProfileResumeRead(BaseModel):
    model_config = ConfigDict(from_attributes=True)

    id: str
    search_profile_id: str
    resume_id: str
    is_active: bool
    created_at: datetime


class ResumeVersionRead(BaseModel):
    model_config = ConfigDict(from_attributes=True)

    id: str
    resume_id: str
    version_label: str
    storage_path: str
    checksum_sha256: str
    created_at: datetime


class ResumeParseRead(BaseModel):
    model_config = ConfigDict(from_attributes=True)

    id: str
    resume_id: str
    parser_version: str
    raw_text: str
    structured_json: dict[str, object] | None
    created_at: datetime


class ResumeFactRead(BaseModel):
    model_config = ConfigDict(from_attributes=True)

    id: str
    resume_id: str
    resume_parse_id: str | None
    fact_type: str
    fact_value: str
    normalized_value: str
    source_text: str | None
    source_start: int | None
    source_end: int | None
    confidence: float
    user_confirmed: bool
    created_at: datetime


class ActiveResumeUpdate(BaseModel):
    resume_id: str | None = None


class SearchProfileFromResumeCreate(BaseModel):
    resume_id: str = Field(min_length=1, max_length=36)
    name: str | None = Field(default=None, min_length=1, max_length=120)
    target_titles: list[str] | None = None
    preferred_locations: list[str] | None = None
    remote_preferences: list[str] | None = None
    required_skills: list[str] | None = None


class ResumeEnhancementRunCreate(BaseModel):
    resume_id: str | None = Field(default=None, max_length=36)


class ResumeEnhancementSuggestionUpdate(BaseModel):
    user_decision: UserDecision


class ResumeEnhancementSuggestionRead(BaseModel):
    model_config = ConfigDict(from_attributes=True)

    id: str
    enhancement_run_id: str
    resume_fact_id: str | None
    requirement_text: str
    original_resume_text: str | None
    suggested_text: str
    reason: str
    confidence: float
    truthfulness_status: str
    user_decision: str
    created_at: datetime


class ResumeDraftSectionRead(BaseModel):
    model_config = ConfigDict(from_attributes=True)

    id: str
    resume_draft_id: str
    section_name: str
    section_text: str
    created_at: datetime


class ResumeDraftSectionUpdate(BaseModel):
    section_text: str = Field(min_length=1)


class ResumeDraftRead(BaseModel):
    model_config = ConfigDict(from_attributes=True)

    id: str
    enhancement_run_id: str
    status: str
    sections: list[ResumeDraftSectionRead]
    created_at: datetime


class ResumeEnhancementRunRead(BaseModel):
    model_config = ConfigDict(from_attributes=True)

    id: str
    search_run_result_id: str
    resume_id: str | None
    status: str
    summary: str | None
    suggestions: list[ResumeEnhancementSuggestionRead]
    drafts: list[ResumeDraftRead]
    created_at: datetime


class ResumeRequirementMatchRead(BaseModel):
    model_config = ConfigDict(from_attributes=True)

    id: str
    resume_match_id: str
    resume_fact_id: str | None
    requirement_type: str
    requirement_text: str
    match_status: str
    evidence_text: str | None
    confidence: float


class ResumeMatchRead(BaseModel):
    model_config = ConfigDict(from_attributes=True)

    id: str
    search_run_result_id: str
    resume_id: str | None
    resume_match_score: float
    summary: str | None
    requirement_matches: list[ResumeRequirementMatchRead]
    created_at: datetime


class ResumeDraftCreate(BaseModel):
    approved_only: bool = True

    @model_validator(mode="after")
    def validate_mode(self) -> ResumeDraftCreate:
        if not self.approved_only:
            raise ValueError("Only approved and supported suggestions can be exported.")
        return self
