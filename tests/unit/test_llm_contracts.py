import pytest

from jobfinder_worker.llm_contracts import (
    FIT_EXPLANATION_PROMPT_VERSION,
    JOB_EXTRACTION_PROMPT_VERSION,
    RESUME_ENHANCEMENT_PROMPT_VERSION,
    RESUME_PARSE_PROMPT_VERSION,
    LlmContractError,
    validate_fit_explanation_payload,
    validate_job_extraction_payload,
    validate_resume_enhancement_payload,
    validate_resume_parse_payload,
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


def test_validate_resume_parse_payload_validates_fact_source_spans() -> None:
    source_text = "Built Python APIs with FastAPI at Signal Stack."
    payload = validate_resume_parse_payload(
        {
            "facts": [
                {
                    "fact_id": " Skill 1 ",
                    "category": " Skill ",
                    "text": "Python APIs with FastAPI",
                    "source_span": {
                        "start": 6,
                        "end": 30,
                        "text": "Python APIs with FastAPI",
                    },
                }
            ]
        },
        source_text=source_text,
    )

    assert payload.facts[0].fact_id == "skill_1"
    assert payload.facts[0].category == "skill"
    assert payload.facts[0].source_span.start == 6
    assert RESUME_PARSE_PROMPT_VERSION == "resume_parse_v1"


def test_validate_resume_parse_payload_rejects_source_span_mismatch() -> None:
    with pytest.raises(LlmContractError, match="source span text mismatch"):
        validate_resume_parse_payload(
            {
                "facts": [
                    {
                        "fact_id": "skill_1",
                        "category": "skill",
                        "text": "Python",
                        "source_span": {"start": 0, "end": 5, "text": "Java"},
                    }
                ]
            },
            source_text="Python developer",
        )


def test_validate_resume_enhancement_payload_requires_truthful_support_refs() -> None:
    payload = validate_resume_enhancement_payload(
        {
            "suggestions": [
                {
                    "suggestion_id": " Summary 1 ",
                    "target_section": "Summary",
                    "suggested_text": "Emphasize Python API delivery.",
                    "truthfulness_status": "supported",
                    "supporting_resume_fact_refs": [" Skill 1 ", "skill_1"],
                },
                {
                    "suggestion_id": "unsupported_1",
                    "target_section": "Experience",
                    "suggested_text": "Do not claim Kubernetes production ownership.",
                    "truthfulness_status": "unsupported_do_not_claim",
                    "supporting_resume_fact_refs": [],
                },
            ]
        },
        resume_fact_ids={"skill_1"},
    )

    assert payload.suggestions[0].suggestion_id == "summary_1"
    assert payload.suggestions[0].supporting_resume_fact_refs == ["skill_1"]
    assert RESUME_ENHANCEMENT_PROMPT_VERSION == "resume_enhancement_v1"


def test_validate_resume_enhancement_payload_rejects_supported_without_refs() -> None:
    with pytest.raises(LlmContractError, match="supporting resume fact refs"):
        validate_resume_enhancement_payload(
            {
                "suggestions": [
                    {
                        "suggestion_id": "summary_1",
                        "target_section": "Summary",
                        "suggested_text": "Emphasize Python API delivery.",
                        "truthfulness_status": "supported",
                        "supporting_resume_fact_refs": [],
                    }
                ]
            }
        )


def test_validate_resume_enhancement_payload_rejects_unknown_fact_refs() -> None:
    with pytest.raises(LlmContractError, match="unknown supporting resume fact refs"):
        validate_resume_enhancement_payload(
            {
                "suggestions": [
                    {
                        "suggestion_id": "summary_1",
                        "target_section": "Summary",
                        "suggested_text": "Emphasize Python API delivery.",
                        "truthfulness_status": "needs_verification",
                        "supporting_resume_fact_refs": ["missing_1"],
                    }
                ]
            },
            resume_fact_ids={"skill_1"},
        )
