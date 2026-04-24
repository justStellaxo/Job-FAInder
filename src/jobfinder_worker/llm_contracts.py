from __future__ import annotations

from collections.abc import Mapping
from typing import Any

from pydantic import (
    BaseModel,
    Field,
    ValidationError,
    ValidationInfo,
    field_validator,
    model_validator,
)

from jobfinder_core.models import FitBand, RemoteType

JOB_EXTRACTION_PROMPT_VERSION = "job_extraction_v1"
FIT_EXPLANATION_PROMPT_VERSION = "fit_explanation_v1"
RESUME_PARSE_PROMPT_VERSION = "resume_parse_v1"
RESUME_ENHANCEMENT_PROMPT_VERSION = "resume_enhancement_v1"


class LlmContractError(ValueError):
    pass


def _normalize_identifier(value: str) -> str:
    return "_".join(value.strip().lower().split())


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


class SourceSpan(BaseModel):
    start: int = Field(ge=0)
    end: int = Field(gt=0)
    text: str = Field(min_length=1, max_length=2000)

    @field_validator("text", mode="before")
    @classmethod
    def normalize_text(cls, value: Any) -> str:
        if not isinstance(value, str):
            msg = "source span text must be a string"
            raise ValueError(msg)
        return " ".join(value.strip().split())

    @model_validator(mode="after")
    def validate_ordered_span(self) -> SourceSpan:
        if self.end <= self.start:
            msg = "source span end must be greater than start"
            raise ValueError(msg)
        return self


class ResumeFact(BaseModel):
    fact_id: str = Field(min_length=1, max_length=80)
    category: str = Field(min_length=1, max_length=80)
    text: str = Field(min_length=1, max_length=2000)
    source_span: SourceSpan

    @field_validator("fact_id", "category", mode="before")
    @classmethod
    def normalize_identifier(cls, value: Any) -> str:
        if not isinstance(value, str):
            msg = "identifier fields must be strings"
            raise ValueError(msg)
        normalized = _normalize_identifier(value)
        if not normalized:
            msg = "identifier fields must not be blank"
            raise ValueError(msg)
        return normalized

    @field_validator("text", mode="before")
    @classmethod
    def normalize_text(cls, value: Any) -> str:
        if not isinstance(value, str):
            msg = "resume fact text must be a string"
            raise ValueError(msg)
        return " ".join(value.strip().split())


class ResumeParsePayload(BaseModel):
    facts: list[ResumeFact] = Field(min_length=1)

    @model_validator(mode="after")
    def validate_unique_fact_ids(self) -> ResumeParsePayload:
        fact_ids = [fact.fact_id for fact in self.facts]
        if len(fact_ids) != len(set(fact_ids)):
            msg = "resume fact ids must be unique"
            raise ValueError(msg)
        return self


class ResumeSuggestion(BaseModel):
    suggestion_id: str = Field(min_length=1, max_length=80)
    target_section: str = Field(min_length=1, max_length=120)
    suggested_text: str = Field(min_length=1, max_length=4000)
    rationale: str | None = Field(default=None, max_length=2000)
    truthfulness_status: str = Field(
        pattern="^(supported|needs_verification|unsupported_do_not_claim)$"
    )
    supporting_resume_fact_refs: list[str] = Field(default_factory=list)

    @field_validator("suggestion_id", mode="before")
    @classmethod
    def normalize_identifier(cls, value: Any) -> str:
        if not isinstance(value, str):
            msg = "suggestion_id must be a string"
            raise ValueError(msg)
        normalized = _normalize_identifier(value)
        if not normalized:
            msg = "suggestion_id must not be blank"
            raise ValueError(msg)
        return normalized

    @field_validator("target_section", "suggested_text", "rationale", mode="before")
    @classmethod
    def normalize_text(cls, value: Any) -> str | None:
        if value is None:
            return None
        if not isinstance(value, str):
            msg = "text fields must be strings"
            raise ValueError(msg)
        normalized = " ".join(value.strip().split())
        return normalized or None

    @field_validator("supporting_resume_fact_refs", mode="before")
    @classmethod
    def normalize_supporting_refs(cls, value: Any) -> list[str]:
        if value is None:
            return []
        if not isinstance(value, list):
            msg = "supporting_resume_fact_refs must be a list"
            raise ValueError(msg)
        if not all(isinstance(item, str) for item in value):
            msg = "supporting_resume_fact_refs must contain only strings"
            raise ValueError(msg)
        normalized: list[str] = []
        seen: set[str] = set()
        for item in value:
            candidate = _normalize_identifier(item)
            if not candidate or candidate in seen:
                continue
            normalized.append(candidate)
            seen.add(candidate)
        return normalized

    @model_validator(mode="after")
    def validate_truthfulness_support(self) -> ResumeSuggestion:
        if (
            self.truthfulness_status != "unsupported_do_not_claim"
            and not self.supporting_resume_fact_refs
        ):
            msg = "supported resume suggestions require supporting resume fact refs"
            raise ValueError(msg)
        return self


class ResumeEnhancementPayload(BaseModel):
    suggestions: list[ResumeSuggestion] = Field(min_length=1)

    @model_validator(mode="after")
    def validate_suggestion_refs(self, info: ValidationInfo) -> ResumeEnhancementPayload:
        suggestion_ids = [suggestion.suggestion_id for suggestion in self.suggestions]
        if len(suggestion_ids) != len(set(suggestion_ids)):
            msg = "resume suggestion ids must be unique"
            raise ValueError(msg)

        allowed_fact_ids = None
        if isinstance(info.context, Mapping):
            raw_allowed_fact_ids = info.context.get("resume_fact_ids")
            if raw_allowed_fact_ids is not None:
                allowed_fact_ids = {
                    _normalize_identifier(str(item)) for item in raw_allowed_fact_ids
                }

        if allowed_fact_ids is not None:
            unknown_refs = sorted(
                {
                    ref
                    for suggestion in self.suggestions
                    for ref in suggestion.supporting_resume_fact_refs
                    if ref not in allowed_fact_ids
                }
            )
            if unknown_refs:
                msg = f"unknown supporting resume fact refs: {', '.join(unknown_refs)}"
                raise ValueError(msg)
        return self


def validate_job_extraction_payload(payload: Mapping[str, Any]) -> JobExtractionPayload:
    return _validate_payload(JobExtractionPayload, payload, "job extraction")


def validate_fit_explanation_payload(payload: Mapping[str, Any]) -> FitExplanationPayload:
    return _validate_payload(FitExplanationPayload, payload, "fit explanation")


def validate_resume_parse_payload(
    payload: Mapping[str, Any],
    *,
    source_text: str | None = None,
) -> ResumeParsePayload:
    parsed = _validate_payload(ResumeParsePayload, payload, "resume parse")
    if source_text is not None:
        _validate_resume_fact_source_spans(parsed, source_text)
    return parsed


def validate_resume_enhancement_payload(
    payload: Mapping[str, Any],
    *,
    resume_fact_ids: set[str] | None = None,
) -> ResumeEnhancementPayload:
    try:
        return ResumeEnhancementPayload.model_validate(
            payload,
            context={"resume_fact_ids": resume_fact_ids} if resume_fact_ids is not None else None,
        )
    except ValidationError as exc:
        msg = f"Invalid resume enhancement payload: {exc}"
        raise LlmContractError(msg) from exc


def _validate_resume_fact_source_spans(payload: ResumeParsePayload, source_text: str) -> None:
    normalized_source_text = " ".join(source_text.split())
    for fact in payload.facts:
        if fact.source_span.end > len(source_text):
            msg = f"Invalid resume parse payload: source span out of range for {fact.fact_id}"
            raise LlmContractError(msg)
        span_text = source_text[fact.source_span.start : fact.source_span.end]
        normalized_span_text = " ".join(span_text.split())
        if normalized_span_text != fact.source_span.text:
            msg = f"Invalid resume parse payload: source span text mismatch for {fact.fact_id}"
            raise LlmContractError(msg)
        if fact.source_span.text not in normalized_source_text:
            msg = f"Invalid resume parse payload: source span text not found for {fact.fact_id}"
            raise LlmContractError(msg)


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
