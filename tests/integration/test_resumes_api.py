from __future__ import annotations

import pytest

pytestmark = pytest.mark.anyio


async def test_resume_upload_parse_profile_and_search_run_link(client) -> None:
    resume_response = await client.post(
        "/api/v1/resumes",
        json={
            "original_filename": "backend.txt",
            "content_type": "text/plain",
            "raw_text": (
                "Senior Backend Engineer\n"
                "Built Python APIs with FastAPI and PostgreSQL in Berlin.\n"
            ),
        },
    )

    assert resume_response.status_code == 201
    resume = resume_response.json()
    assert resume["original_filename"] == "backend.txt"
    assert resume["checksum_sha256"]

    parse_response = await client.post(f"/api/v1/resumes/{resume['id']}/parse")
    assert parse_response.status_code == 200

    facts_response = await client.get(f"/api/v1/resumes/{resume['id']}/facts")
    assert facts_response.status_code == 200
    facts = facts_response.json()
    assert {fact["normalized_value"] for fact in facts} >= {"python", "fastapi", "postgresql"}

    profile_response = await client.post(
        "/api/v1/search-profiles/from-resume",
        json={"resume_id": resume["id"], "name": "Resume Backend"},
    )
    assert profile_response.status_code == 201
    profile = profile_response.json()
    assert profile["active_resume_id"] == resume["id"]
    assert "python" in profile["required_skills"]

    run_response = await client.post(
        "/api/v1/search-runs",
        json={"search_profile_id": profile["id"], "source_names": ["greenhouse"]},
    )
    assert run_response.status_code == 201
    assert run_response.json()["resume_id"] == resume["id"]


async def test_resume_enhancement_blocks_unsupported_approval(client, db_session) -> None:
    from jobfinder_api.models import SearchRunResultORM

    resume = (
        await client.post(
            "/api/v1/resumes",
            json={
                "original_filename": "backend.txt",
                "content_type": "text/plain",
                "raw_text": "Built Python APIs with FastAPI.",
            },
        )
    ).json()
    await client.post(f"/api/v1/resumes/{resume['id']}/parse")
    profile = (
        await client.post(
            "/api/v1/search-profiles/from-resume",
            json={"resume_id": resume["id"], "name": "Enhancement Profile"},
        )
    ).json()
    run = (
        await client.post(
            "/api/v1/search-runs",
            json={"search_profile_id": profile["id"], "source_names": ["greenhouse"]},
        )
    ).json()
    result = SearchRunResultORM(
        search_run_id=run["id"],
        source_name="greenhouse",
        external_job_id="gh-enhance",
        canonical_url="https://example.com/jobs/gh-enhance",
        company_name="Example GmbH",
        title="Backend Engineer",
        location_raw="Berlin, Germany",
        location_normalized="berlin, germany",
        remote_type="hybrid",
        description_text="Build Python and Kubernetes services.",
        required_skills=["python", "kubernetes"],
        rules_score=80.0,
        final_score=80.0,
        fit_band="high",
        matching_skills=["python"],
        missing_skills=["kubernetes"],
        reasons=["Matches target role."],
    )
    db_session.add(result)
    db_session.commit()
    db_session.refresh(result)

    enhancement_response = await client.post(
        f"/api/v1/jobs/{result.id}/resume-enhancement-runs",
        json={"resume_id": resume["id"]},
    )
    assert enhancement_response.status_code == 200
    enhancement = enhancement_response.json()
    unsupported = next(
        suggestion
        for suggestion in enhancement["suggestions"]
        if suggestion["truthfulness_status"] == "unsupported_do_not_claim"
    )

    approve_response = await client.patch(
        f"/api/v1/resume-enhancement-suggestions/{unsupported['id']}",
        json={"user_decision": "approved"},
    )

    assert approve_response.status_code == 409
