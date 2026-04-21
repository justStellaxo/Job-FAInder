import pytest

from jobfinder_worker.llm_contracts import (
    FIT_EXPLANATION_PROMPT_VERSION,
    JOB_EXTRACTION_PROMPT_VERSION,
    LlmContractError,
    validate_fit_explanation_payload,
    validate_job_extraction_payload,
)


def test_validate_job_extraction_payload_normalizes_and_deduplicates() -> None:
    payload = validate_job_extraction_payload(
        {
            "company_name": "  Signal   Stack ",
            "title": " Python Backend Developer ",
            "location_raw": " Berlin,   Germany ",
            "remote_type": "hybrid",
            "required_skills": ["Python", "fastapi", " python ", "Docker"],
            "summary": " Builds backend APIs. ",
        }
    )

    assert payload.company_name == "Signal Stack"
    assert payload.title == "Python Backend Developer"
    assert payload.location_raw == "Berlin, Germany"
    assert payload.remote_type == "hybrid"
    assert payload.required_skills == ["python", "fastapi", "docker"]
    assert payload.summary == "Builds backend APIs."
    assert JOB_EXTRACTION_PROMPT_VERSION == "job_extraction_v1"


def test_validate_fit_explanation_payload_normalizes_lists() -> None:
    payload = validate_fit_explanation_payload(
        {
            "fit_band": "high",
            "strengths": ["Python", " FastAPI ", "python"],
            "gaps": [" Docker ", "kubernetes"],
            "summary": " Strong backend fit. ",
        }
    )

    assert payload.fit_band == "high"
    assert payload.strengths == ["python", "fastapi"]
    assert payload.gaps == ["docker", "kubernetes"]
    assert payload.summary == "Strong backend fit."
    assert FIT_EXPLANATION_PROMPT_VERSION == "fit_explanation_v1"


def test_validate_job_extraction_payload_rejects_invalid_remote_type() -> None:
    with pytest.raises(LlmContractError, match="Invalid job extraction payload"):
        validate_job_extraction_payload(
            {
                "company_name": "Signal Stack",
                "title": "Python Backend Developer",
                "location_raw": "Berlin, Germany",
                "remote_type": "planetary",
                "required_skills": ["python"],
            }
        )


def test_validate_fit_explanation_payload_requires_summary() -> None:
    with pytest.raises(LlmContractError, match="Invalid fit explanation payload"):
        validate_fit_explanation_payload(
            {
                "fit_band": "medium",
                "strengths": ["python"],
                "gaps": ["docker"],
                "summary": "   ",
            }
        )
