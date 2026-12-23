from __future__ import annotations

from datetime import datetime
from typing import Any

from pydantic import BaseModel, ConfigDict, Field, field_validator

from jobfinder_api.schemas.company import EvidenceClaimRead, WebEvidenceRead
from jobfinder_api.schemas.resumes import ResumeMatchRead
from jobfinder_core.models import FitBand
from jobfinder_core.statuses import ReviewStatus, SearchRunStatus


class SearchRunCreate(BaseModel):
    search_profile_id: str = Field(min_length=1, max_length=36)
    resume_id: str | None = Field(default=None, max_length=36)
    source_names: list[str] = Field(min_length=1, max_length=40)

    @field_validator("source_names")
    @classmethod
    def validate_source_names(cls, value: list[str]) -> list[str]:
        normalized = [source_name.strip() for source_name in value]
        if any(not source_name or len(source_name) > 64 for source_name in normalized):
            msg = "source_names must not contain blank values"
            raise ValueError(msg)
        if len(set(normalized)) != len(normalized):
            msg = "source_names must be unique"
            raise ValueError(msg)
        return normalized


class SearchRunSourceRead(BaseModel):
    model_config = ConfigDict(from_attributes=True)

    id: str
    source_name: str
    status: str
    fetched_count: int
    error_message: str | None


class SearchRunResultRead(BaseModel):
    model_config = ConfigDict(from_attributes=True)

    id: str
    search_run_id: str
    company_id: str | None
    source_name: str
    external_job_id: str
    canonical_url: str
    company_name: str
    title: str
    location_raw: str
    location_normalized: str | None
    remote_type: str
    description_text: str
    required_skills: list[str]
    rules_score: float
    final_score: float
    fit_band: FitBand
    matching_skills: list[str]
    missing_skills: list[str]
    reasons: list[str]
    llm_model: str | None
    llm_task_type: str | None
    llm_route_name: str | None
    llm_prompt_version: str | None
    llm_latency_ms: float | None
    llm_validation_status: str | None
    llm_raw_response: dict[str, Any] | None
    fit_explanation_summary: str | None
    company_summary: str | None
    company_domain: str | None
    company_headquarters: str | None
    company_relationship_summary: str | None
    review_status: ReviewStatus
    review_notes: str | None
    evidence_items: list[WebEvidenceRead]
    evidence_claims: list[EvidenceClaimRead] = Field(default_factory=list)
    resume_match: ResumeMatchRead | None = None
    created_at: datetime


class SearchRunEventRead(BaseModel):
    model_config = ConfigDict(from_attributes=True)

    id: str
    search_run_id: str
    event_type: str
    message: str | None
    payload_json: dict[str, Any] | None
    created_at: datetime


class SearchRunRead(BaseModel):
    model_config = ConfigDict(from_attributes=True)

    id: str
    search_profile_id: str
    resume_id: str | None
    status: SearchRunStatus
    started_at: datetime
    completed_at: datetime | None
    error_message: str | None
    summary_json: dict[str, Any] | None
    sources: list[SearchRunSourceRead]


class SearchRunStatusRead(BaseModel):
    id: str
    status: SearchRunStatus
    completed_at: datetime | None
    error_message: str | None
    summary_json: dict[str, Any] | None
    sources: list[SearchRunSourceRead]
    result_count: int
    latest_event: SearchRunEventRead | None = None
