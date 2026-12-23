from __future__ import annotations

import pytest

pytestmark = pytest.mark.anyio


def build_payload(**overrides: object) -> dict[str, object]:
    payload: dict[str, object] = {
        "name": "Backend Germany",
        "target_titles": ["Python Backend Developer", "Software Engineer"],
        "required_skills": ["python", "fastapi"],
        "nice_to_have_skills": ["postgresql", "docker"],
        "priority_skills": ["python"],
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


async def test_create_and_list_search_profiles(client) -> None:
    create_response = await client.post("/api/v1/search-profiles", json=build_payload())

    assert create_response.status_code == 201
    created = create_response.json()
    assert created["name"] == "Backend Germany"
    assert created["priority_skills"] == ["python"]

    list_response = await client.get("/api/v1/search-profiles")

    assert list_response.status_code == 200
    profiles = list_response.json()
    assert len(profiles) == 1
    assert profiles[0]["id"] == created["id"]


async def test_get_search_profile_by_id(client) -> None:
    created = (await client.post("/api/v1/search-profiles", json=build_payload())).json()

    response = await client.get(f"/api/v1/search-profiles/{created['id']}")

    assert response.status_code == 200
    assert response.json()["name"] == "Backend Germany"


async def test_get_external_search_links_for_profile(client) -> None:
    created = (
        await client.post(
            "/api/v1/search-profiles",
            json=build_payload(
                name="External Links Profile",
                target_titles=["Python Backend Developer"],
                preferred_locations=["Berlin, Germany"],
                remote_preferences=["remote", "hybrid"],
            ),
        )
    ).json()

    response = await client.get(
        f"/api/v1/search-profiles/{created['id']}/external-search-links"
    )

    assert response.status_code == 200
    links = response.json()
    assert {link["provider_id"] for link in links} >= {
        "ba",
        "karriere",
        "jobsch",
        "linkedin",
        "indeed",
        "stepstone",
        "xing",
    }
    assert all(link["integration_type"] == "linkout" for link in links)
    assert "Python+Backend+Developer" in links[0]["url"]


async def test_patch_search_profile(client) -> None:
    created = (await client.post("/api/v1/search-profiles", json=build_payload())).json()

    response = await client.patch(
        f"/api/v1/search-profiles/{created['id']}",
        json={
            "name": "Backend Europe",
            "preferred_locations": ["berlin, germany", "munich, germany"],
            "priority_skills": ["python", "fastapi"],
            "salary_max": 105000,
        },
    )

    assert response.status_code == 200
    updated = response.json()
    assert updated["name"] == "Backend Europe"
    assert updated["salary_max"] == 105000
    assert updated["priority_skills"] == ["python", "fastapi"]
    assert updated["preferred_locations"] == ["berlin, germany", "munich, germany"]


async def test_duplicate_search_profile_name_returns_conflict(client) -> None:
    await client.post("/api/v1/search-profiles", json=build_payload())

    response = await client.post("/api/v1/search-profiles", json=build_payload())

    assert response.status_code == 409
    assert response.json()["detail"] == "Search profile name already exists."


async def test_invalid_salary_range_is_rejected(client) -> None:
    response = await client.post(
        "/api/v1/search-profiles",
        json=build_payload(salary_min=100000, salary_max=90000),
    )

    assert response.status_code == 422


async def test_missing_profile_returns_not_found(client) -> None:
    response = await client.get("/api/v1/search-profiles/does-not-exist")

    assert response.status_code == 404
