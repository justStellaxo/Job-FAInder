import pytest

from jobfinder_core.sample_data import build_sample_jobs, build_sample_profile

pytestmark = pytest.mark.anyio


async def test_healthcheck(client) -> None:
    response = await client.get("/health")

    assert response.status_code == 200
    assert response.json()["status"] == "ok"


async def test_score_endpoint(client) -> None:
    response = await client.post(
        "/api/v1/jobs/score",
        json={
            "job": build_sample_jobs()[0].model_dump(mode="json"),
            "profile": build_sample_profile().model_dump(mode="json"),
        },
    )

    assert response.status_code == 200
    assert response.json()["fit_band"] == "high"


async def test_dedupe_endpoint(client) -> None:
    response = await client.post(
        "/api/v1/jobs/dedupe",
        json={"jobs": [job.model_dump(mode="json") for job in build_sample_jobs()]},
    )

    assert response.status_code == 200
    assert len(response.json()["unique_postings"]) == 1


async def test_demo_plan_endpoint(client) -> None:
    response = await client.get("/api/v1/demo/plan")

    assert response.status_code == 200
    payload = response.json()
    assert payload["sample_job_count"] == 2
    assert payload["deduplicated_job_count"] == 1


async def test_sources_endpoint_lists_configured_connectors(client) -> None:
    response = await client.get("/api/v1/sources")

    assert response.status_code == 200
    sources = response.json()
    assert {source["source_name"] for source in sources} >= {
        "greenhouse",
        "lever",
        "modern-platform",
        "company-careers",
    }
    assert all(source["connector_kind"] == "fixture" for source in sources)
    assert all(source["live"] is False for source in sources)
