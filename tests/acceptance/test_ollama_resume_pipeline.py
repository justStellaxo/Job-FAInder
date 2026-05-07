from __future__ import annotations

import os

import pytest

from jobfinder_worker.ollama_agent import build_default_ollama_gateway
from jobfinder_worker.ollama_runtime import ensure_ollama_runtime

pytestmark = pytest.mark.ollama


def test_real_ollama_resume_parse_and_enhancement() -> None:
    if os.getenv("JOBFINDER_RUN_OLLAMA_ACCEPTANCE") != "true":
        pytest.skip("Set JOBFINDER_RUN_OLLAMA_ACCEPTANCE=true to run real Ollama acceptance.")

    ensure_ollama_runtime()
    gateway = build_default_ollama_gateway()
    resume_text = (
        "Senior Backend Engineer\n"
        "Built Python APIs with FastAPI and PostgreSQL for internal platform teams.\n"
        "Improved Docker based delivery workflows in Berlin."
    )

    parse_result = gateway.parse_resume(resume_text)
    assert parse_result.validation_status == "validated"
    assert parse_result.payload.facts

    fact_ids = [fact.fact_id for fact in parse_result.payload.facts]
    enhancement = gateway.enhance_resume_for_job(
        {
            "job": {
                "title": "Backend Platform Engineer",
                "company_name": "Example GmbH",
                "description_text": "Build Python FastAPI services and Docker workflows.",
                "required_skills": ["python", "fastapi", "docker"],
                "missing_skills": [],
            },
            "company_context": {
                "summary": "Example GmbH builds internal backend tooling.",
                "product_domain": "Developer tooling",
                "headquarters": "Berlin, Germany",
            },
            "resume_fact_ids": fact_ids,
            "resume_facts": [
                {
                    "fact_id": fact.fact_id,
                    "category": fact.category,
                    "text": fact.text,
                    "source_text": fact.source_span.text,
                }
                for fact in parse_result.payload.facts
            ],
        }
    )

    assert enhancement.validation_status == "validated"
    assert enhancement.payload.suggestions
    assert all(
        suggestion.truthfulness_status
        in {"supported", "needs_verification", "unsupported_do_not_claim"}
        for suggestion in enhancement.payload.suggestions
    )
