from __future__ import annotations

import pytest

from jobfinder_api.models import SearchRunResultORM

pytestmark = pytest.mark.anyio


def build_profile_payload(**overrides: object) -> dict[str, object]:
    payload: dict[str, object] = {
        "name": "Backend Germany",
        "target_titles": ["Python Backend Developer", "Software Engineer"],
        "required_skills": ["python", "fastapi"],
        "nice_to_have_skills": ["postgresql", "docker"],
        "preferred_locations": ["berlin, germany"],
        "remote_preferences": ["remote", "hybrid"],
        "preferred_languages": ["english", "german"],
        "salary_min": 65000,
        "salary_max": 95000,
        "blacklisted_companies": ["Spam Corp"],
        "whitelisted_companies": ["Signal Stack"],
    }
    payload.update(overrides)
    return payload


def build_run_payload(search_profile_id: str, **overrides: object) -> dict[str, object]:
    payload: dict[str, object] = {
        "search_profile_id": search_profile_id,
        "source_names": ["greenhouse", "lever"],
    }
    payload.update(overrides)
    return payload


async def test_create_and_list_search_runs(client) -> None:
    profile = (
        await client.post("/api/v1/search-profiles", json=build_profile_payload(name="Backend EU"))
    ).json()

    create_response = await client.post(
        "/api/v1/search-runs",
        json=build_run_payload(profile["id"]),
    )

    assert create_response.status_code == 201
    created = create_response.json()
    assert created["search_profile_id"] == profile["id"]
    assert created["status"] == "pending"
    assert [source["source_name"] for source in created["sources"]] == ["greenhouse", "lever"]

    list_response = await client.get("/api/v1/search-runs")

    assert list_response.status_code == 200
    runs = list_response.json()
    assert len(runs) == 1
    assert runs[0]["id"] == created["id"]

    filtered_response = await client.get(f"/api/v1/search-runs?search_profile_id={profile['id']}")

    assert filtered_response.status_code == 200
    assert filtered_response.json()[0]["id"] == created["id"]


async def test_get_search_run_by_id(client) -> None:
    profile = (await client.post("/api/v1/search-profiles", json=build_profile_payload())).json()
    created = (
        await client.post("/api/v1/search-runs", json=build_run_payload(profile["id"]))
    ).json()

    response = await client.get(f"/api/v1/search-runs/{created['id']}")

    assert response.status_code == 200
    assert response.json()["id"] == created["id"]


async def test_get_search_run_results(client, db_session) -> None:
    profile = (await client.post("/api/v1/search-profiles", json=build_profile_payload())).json()
    created = (
        await client.post("/api/v1/search-runs", json=build_run_payload(profile["id"]))
    ).json()

    db_session.add(
        SearchRunResultORM(
            search_run_id=created["id"],
            source_name="greenhouse",
            external_job_id="gh-123",
            canonical_url="https://example.com/jobs/gh-123",
            company_name="Example GmbH",
            title="Senior Backend Engineer",
            location_raw="Berlin, Germany",
            location_normalized="Berlin",
            remote_type="hybrid",
            description_text="Build and operate backend systems.",
            required_skills=["python", "fastapi"],
            rules_score=0.8,
            final_score=0.92,
            fit_band="strong",
            matching_skills=["python", "fastapi"],
            missing_skills=["kubernetes"],
            reasons=["Matches core stack", "Location aligned"],
            llm_model="batiai/qwen3.6-35b:iq4",
            llm_task_type="job_extraction",
            llm_route_name="structured",
            llm_prompt_version="job_extraction_v1",
            llm_latency_ms=187.5,
            llm_validation_status="validated",
            llm_raw_response={"response": '{"company_name":"Example GmbH"}'},
        )
    )
    db_session.add(
        SearchRunResultORM(
            search_run_id=created["id"],
            source_name="modern-platform",
            external_job_id="mp-002",
            canonical_url="https://example.com/jobs/mp-002",
            company_name="NextRole Labs",
            title="Applied AI Platform Engineer",
            location_raw="Munich, Germany",
            location_normalized="munich, germany",
            remote_type="hybrid",
            description_text="Build retrieval and evaluation systems.",
            required_skills=["python", "fastapi", "llmops", "vector search"],
            rules_score=87.5,
            final_score=87.5,
            fit_band="high",
            matching_skills=["python", "fastapi"],
            missing_skills=[],
            reasons=["Title matches target role.", "Remote mode 'hybrid' fits preferences."],
            llm_model="batiai/qwen3.6-35b:iq4",
            llm_task_type="job_extraction",
            llm_route_name="structured",
            llm_prompt_version="job_extraction_v1",
            llm_latency_ms=160.0,
            llm_validation_status="validated",
            llm_raw_response={
                "response": (
                    '{"company_name":"NextRole Labs","title":"Applied AI Platform Engineer"}'
                )
            },
        )
    )
    db_session.commit()

    response = await client.get(f"/api/v1/search-runs/{created['id']}/results")

    assert response.status_code == 200
    results = response.json()
    assert len(results) == 2
    assert [row["external_job_id"] for row in results] == ["mp-002", "gh-123"]
    assert results[0]["search_run_id"] == created["id"]
    assert results[0]["title"] == "Applied AI Platform Engineer"
    assert results[0]["llm_task_type"] == "job_extraction"
    assert results[0]["llm_route_name"] == "structured"
    assert results[0]["llm_latency_ms"] == 160.0
    assert results[0]["llm_raw_response"] == {
        "response": '{"company_name":"NextRole Labs","title":"Applied AI Platform Engineer"}'
    }
    assert results[1]["external_job_id"] == "gh-123"
    assert results[1]["title"] == "Senior Backend Engineer"
    assert results[0]["llm_model"] == "batiai/qwen3.6-35b:iq4"
    assert results[0]["llm_prompt_version"] == "job_extraction_v1"
    assert results[0]["llm_validation_status"] == "validated"


async def test_create_search_run_requires_existing_profile(client) -> None:
    response = await client.post(
        "/api/v1/search-runs",
        json=build_run_payload("does-not-exist"),
    )

    assert response.status_code == 404
    assert response.json()["detail"] == "Search profile not found."


async def test_create_search_run_rejects_duplicate_sources(client) -> None:
    profile = (await client.post("/api/v1/search-profiles", json=build_profile_payload())).json()

    response = await client.post(
        "/api/v1/search-runs",
        json=build_run_payload(profile["id"], source_names=["greenhouse", "greenhouse"]),
    )

    assert response.status_code == 422


async def test_missing_search_run_returns_not_found(client) -> None:
    response = await client.get("/api/v1/search-runs/does-not-exist")

    assert response.status_code == 404
    assert response.json()["detail"] == "Search run not found."


async def test_missing_search_run_results_returns_not_found(client) -> None:
    response = await client.get("/api/v1/search-runs/does-not-exist/results")

    assert response.status_code == 404
    assert response.json()["detail"] == "Search run not found."
