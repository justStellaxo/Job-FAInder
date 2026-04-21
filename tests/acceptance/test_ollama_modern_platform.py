from __future__ import annotations

import os

import pytest

from jobfinder_worker.mock_sites import load_modern_platform_jobs
from jobfinder_worker.model_eval import (
    FitExplanationCase,
    OllamaModelEvalClient,
    StructuredExtractionCase,
    evaluate_model_client,
    write_benchmark_report,
)
from jobfinder_worker.ollama_agent import build_default_ollama_gateway

pytestmark = pytest.mark.ollama


def test_real_ollama_acceptance_on_modern_platform_fixture(tmp_path) -> None:
    if os.getenv("JOBFINDER_RUN_OLLAMA_ACCEPTANCE") != "true":
        pytest.skip("Set JOBFINDER_RUN_OLLAMA_ACCEPTANCE=true to run real Ollama acceptance.")

    jobs = load_modern_platform_jobs()
    gateway = build_default_ollama_gateway()
    client = OllamaModelEvalClient(gateway)
    report = evaluate_model_client(
        client,
        [
            StructuredExtractionCase(
                case_id="mp-001-extraction",
                input_text=(
                    "Extract a JSON object with title, company_name, skills, and remote_type "
                    "from this job posting:\n"
                    f"title: {jobs[0].title}\n"
                    f"company_name: {jobs[0].company_name}\n"
                    f"location_raw: {jobs[0].location_raw}\n"
                    f"description_text: {jobs[0].description_text}\n"
                    f"skills: {', '.join(jobs[0].required_skills)}\n"
                ),
                expected={
                    "title": jobs[0].title,
                    "company_name": jobs[0].company_name,
                    "skills": ["python", "kubernetes"],
                    "remote_type": jobs[0].remote_type,
                },
            ),
            StructuredExtractionCase(
                case_id="mp-002-extraction",
                input_text=(
                    "Extract a JSON object with title, company_name, skills, and remote_type "
                    "from this job posting:\n"
                    f"title: {jobs[1].title}\n"
                    f"company_name: {jobs[1].company_name}\n"
                    f"location_raw: {jobs[1].location_raw}\n"
                    f"description_text: {jobs[1].description_text}\n"
                    f"skills: {', '.join(jobs[1].required_skills)}\n"
                ),
                expected={
                    "title": jobs[1].title,
                    "company_name": jobs[1].company_name,
                    "skills": ["python", "fastapi", "llmops"],
                    "remote_type": jobs[1].remote_type,
                },
            ),
            FitExplanationCase(
                case_id="mp-002-fit",
                input_text=(
                    "Candidate profile:\n"
                    "skills: python, fastapi, llmops, vector search\n"
                    "location preference: germany\n"
                    "remote preferences: remote, hybrid\n\n"
                    "Role:\n"
                    f"title: {jobs[1].title}\n"
                    f"description_text: {jobs[1].description_text}\n"
                    f"required_skills: {', '.join(jobs[1].required_skills)}\n"
                    "Explain the fit."
                ),
                expected_fit_band="high",
                expected_strengths=("python", "llmops"),
                expected_signals=("vector search",),
            ),
        ],
    )
    write_benchmark_report(report, tmp_path / "ollama-modern-platform-report.json")

    assert report.latency_ms.count == 3
    assert report.quality_by_case["mp-001-extraction"] >= 50.0
    assert report.quality_by_case["mp-002-extraction"] >= 60.0
    assert report.quality_by_case["mp-002-fit"] >= 50.0
    assert report.quality_score.mean >= 55.0
