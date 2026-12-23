from __future__ import annotations

import json
import os

import pytest

from jobfinder_api.config import settings
from jobfinder_worker.main import run_search_run
from jobfinder_worker.openai_agent import build_default_openai_gateway

pytestmark = [pytest.mark.openai, pytest.mark.anyio]


def build_profile_payload() -> dict[str, object]:
    return {
        "name": "Hardware OpenAI Acceptance",
        "target_titles": [
            "Applied AI Platform Engineer",
            "Staff Platform Engineer",
            "Python Backend Developer",
        ],
        "required_skills": ["python", "fastapi", "llmops"],
        "nice_to_have_skills": ["vector search", "kubernetes"],
        "remote_preferences": ["remote", "hybrid"],
    }


async def test_real_openai_search_run_pipeline_on_modern_fixtures(
    client,
    db_session,
    tmp_path,
) -> None:
    if os.getenv("JOBFINDER_RUN_OPENAI_ACCEPTANCE") != "true":
        pytest.skip("Set JOBFINDER_RUN_OPENAI_ACCEPTANCE=true to run real OpenAI acceptance.")

    profile_response = await client.post("/api/v1/search-profiles", json=build_profile_payload())
    assert profile_response.status_code == 201
    profile = profile_response.json()

    run_response = await client.post(
        "/api/v1/search-runs",
        json={
            "search_profile_id": profile["id"],
            "source_names": ["greenhouse", "lever", "modern-platform"],
        },
    )
    assert run_response.status_code == 201
    created_run = run_response.json()

    summary = run_search_run(
        created_run["id"],
        session=db_session,
        llm_gateway=build_default_openai_gateway(),
    )
    results_response = await client.get(f"/api/v1/search-runs/{created_run['id']}/results")
    assert results_response.status_code == 200
    results = results_response.json()

    artifact = {
        "summary": summary,
        "results": results,
    }
    artifact_path = tmp_path / "openai-search-run-pipeline.json"
    artifact_path.write_text(json.dumps(artifact, indent=2, sort_keys=True), encoding="utf-8")

    assert summary["status"] == "completed"
    assert summary["input_jobs"] == 4
    assert summary["unique_jobs"] == 3
    assert summary["duplicate_groups"] == 1
    assert summary["persisted_results"] == 3
    assert summary["llm_enabled"] is True
    assert summary["llm_failed_jobs"] == 0
    assert len(results) == 3
    assert results[0]["external_job_id"] == "mp-002"
    assert [row["external_job_id"] for row in results] == ["mp-002", "gh-001", "mp-001"]
    assert results[0]["final_score"] >= results[1]["final_score"] >= results[2]["final_score"]

    for row in results:
        assert row["llm_model"] == settings.openai_model
        assert row["llm_task_type"] == "job_extraction"
        assert row["llm_route_name"] == "structured"
        assert row["llm_prompt_version"] == "job_extraction_v1"
        assert row["llm_validation_status"] == "validated"
        assert isinstance(row["llm_latency_ms"], float)
        assert row["llm_latency_ms"] > 0.0
        assert row["llm_raw_response"] is None
        assert isinstance(row["title"], str) and row["title"].strip()
        assert isinstance(row["company_name"], str) and row["company_name"].strip()
        assert isinstance(row["required_skills"], list) and row["required_skills"]

    assert artifact_path.exists()
