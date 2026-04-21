from __future__ import annotations

from collections.abc import Mapping
from typing import Any

from pydantic import BaseModel, Field, ValidationError, field_validator

from jobfinder_core.models import FitBand, RemoteType

JOB_EXTRACTION_PROMPT_VERSION = "job_extraction_v1"
FIT_EXPLANATION_PROMPT_VERSION = "fit_explanation_v1"

class LlmContractError(ValueError):
    pass


def _normalize_string_list(values: list[str]) -> list[str]:
    normalized: list[str] = []
    seen: set[str] = set()
    for value in values:
        candidate = " ".join(value.strip().lower().split())
        if not candidate or candidate in seen:
            continue
        normalized.append(candidate)
        seen.add(candidate)
    return normalized


class JobExtractionPayload(BaseModel):
    company_name: str = Field(min_length=1, max_length=255)
    title: str = Field(min_length=1, max_length=255)
    location_raw: str = Field(min_length=1, max_length=255)
    remote_type: RemoteType
    required_skills: list[str] = Field(default_factory=list)
    summary: str | None = Field(default=None, max_length=2000)

    @field_validator("company_name", "title", "location_raw", mode="before")
    @classmethod
    def normalize_text_fields(cls, value: Any) -> str:
        if not isinstance(value, str):
            msg = "value must be a string"
            raise ValueError(msg)
        return " ".join(value.strip().split())

    @field_validator("required_skills", mode="before")
    @classmethod
    def normalize_required_skills(cls, value: Any) -> list[str]:
        if value is None:
            return []
        if not isinstance(value, list):
            msg = "required_skills must be a list"
            raise ValueError(msg)
        if not all(isinstance(item, str) for item in value):
            msg = "required_skills must contain only strings"
            raise ValueError(msg)
        return _normalize_string_list(value)

    @field_validator("summary", mode="before")
    @classmethod
    def normalize_summary(cls, value: Any) -> str | None:
        if value is None:
            return None
        if not isinstance(value, str):
            msg = "summary must be a string"
            raise ValueError(msg)
        normalized = " ".join(value.strip().split())
        return normalized or None


class FitExplanationPayload(BaseModel):
    fit_band: FitBand
    strengths: list[str] = Field(default_factory=list)
    gaps: list[str] = Field(default_factory=list)
    summary: str = Field(min_length=1, max_length=2000)

    @field_validator("strengths", "gaps", mode="before")
    @classmethod
    def normalize_signal_lists(cls, value: Any) -> list[str]:
        if value is None:
            return []
        if not isinstance(value, list):
            msg = "signal lists must be lists"
            raise ValueError(msg)
        if not all(isinstance(item, str) for item in value):
            msg = "signal lists must contain only strings"
            raise ValueError(msg)
        return _normalize_string_list(value)

    @field_validator("summary", mode="before")
    @classmethod
    def normalize_summary(cls, value: Any) -> str:
        if not isinstance(value, str):
            msg = "summary must be a string"
            raise ValueError(msg)
        return " ".join(value.strip().split())


def validate_job_extraction_payload(payload: Mapping[str, Any]) -> JobExtractionPayload:
    return _validate_payload(JobExtractionPayload, payload, "job extraction")


def validate_fit_explanation_payload(payload: Mapping[str, Any]) -> FitExplanationPayload:
    return _validate_payload(FitExplanationPayload, payload, "fit explanation")


def _validate_payload[T: BaseModel](
    model_type: type[T],
    payload: Mapping[str, Any],
    label: str,
) -> T:
    try:
        return model_type.model_validate(payload)
    except ValidationError as exc:
        msg = f"Invalid {label} payload: {exc}"
        raise LlmContractError(msg) from exc
