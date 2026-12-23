from pathlib import Path

import pytest
from sqlalchemy.orm import Session

from jobfinder_api.models import ResumeORM
from jobfinder_api.services.search_runs import (
    get_search_run,
    mark_search_run_cancelled,
    mark_search_run_running,
)
from jobfinder_worker import fetchers

pytestmark = pytest.mark.anyio


async def test_saved_boards_partial_results_and_tracker(client, monkeypatch):
    def fetch(url):
        assert url.startswith("https://boards-api.greenhouse.io/")
        if "/offline/" in url:
            raise OSError("sensitive upstream details")
        return """{"jobs":[{"id":1,"title":"Engineer","location":{"name":"Berlin"},
            "absolute_url":"https://example.org/jobs/1","content":"Python"}]}"""

    monkeypatch.setattr(fetchers, "_http_get", fetch)
    path = "/api/v1/boards/preview"
    board = {"provider": "greenhouse", "slug": "example"}
    for invalid in ["../private", "x?token=abc", "https://example.org", "a/b"]:
        assert (await client.post(path, json={**board, "slug": invalid})).status_code == 422
    assert (await client.post(path, json=board)).json()["count"] == 1
    assert (await client.get("/api/v1/boards")).json() == []
    await client.post(path + "?save=true", json=board)
    saved = (await client.get("/api/v1/boards")).json()[0]
    assert saved["last_success"] and saved["name"] == "greenhouse:example"
    profile = (await client.post("/api/v1/search-profiles", json={"name": "Berlin"})).json()
    data = {"search_profile_id": profile["id"], "source_names": [saved["name"], "lever:missing"]}
    for step in range(2):
        run = (await client.post("/api/v1/search-runs", json=data)).json()
        base = "/api/v1/search-runs/" + run["id"]
        completed = (await client.post(base + "/execute?sync=true")).json()
        assert completed["status"] == "partial"
        assert {s["status"] for s in completed["sources"]} == {"completed", "failed"}
        (result,) = (await client.get(base + "/results")).json()
        assert result["canonical_url"] == "https://example.org/jobs/1"
        if step == 0:
            response = await client.patch(
                f"/api/v1/results/{result['id']}/review",
                json={"review_status": "applied", "note": "Sent Monday"},
            )
            assert response.status_code == 200
        else:
            assert result["review_status"] == "applied"
            assert result["review_notes"] == "Sent Monday"
    tracked = (await client.get("/api/v1/tracker/" + profile["id"])).json()
    assert len(tracked) == 1 and tracked[0]["id"] == result["id"]
    assert (await client.delete("/api/v1/boards/" + saved["name"])).status_code == 200
    assert (await client.delete("/api/v1/search-profiles/" + profile["id"])).status_code == 200
    assert (await client.get(base)).status_code == 404
    bad = await client.post(path, json={**board, "slug": "offline"})
    assert bad.status_code == 502 and "sensitive" not in bad.text


async def test_resume_fact_review_and_shared_file(client, db_session):
    data = {"original_filename": "same.txt", "raw_text": "Python and Kotlin"}
    first = (await client.post("/api/v1/resumes", json=data)).json()
    other = (await client.post("/api/v1/resumes", json=data)).json()
    path = Path(db_session.get(ResumeORM, first["id"]).storage_path)
    url = f"/api/v1/resumes/{first['id']}"
    await client.post(url + "/parse")
    facts = (await client.get(url + "/facts")).json()
    skill = next(item for item in facts if item["fact_type"] == "skill")
    endpoint = url + "/facts/" + skill["id"]
    edit = {"value": "Unsupported", "confirmed": True}
    assert (await client.patch(endpoint, json=edit)).status_code == 422
    changed = await client.patch(endpoint, json={"value": "Kotlin", "confirmed": False})
    assert changed.json()["source_start"] == 11
    assert not changed.json()["user_confirmed"]
    assert (await client.delete(url)).status_code == 200
    assert path.exists()
    assert (await client.delete("/api/v1/resumes/" + other["id"])).status_code == 200
    assert not path.exists()


async def test_stale_worker_cannot_restart_cancelled_run(client, db_session):
    profile = (await client.post("/api/v1/search-profiles", json={"name": "Race"})).json()
    payload = {"search_profile_id": profile["id"], "source_names": ["greenhouse"]}
    run = (await client.post("/api/v1/search-runs", json=payload)).json()
    with Session(db_session.bind) as worker:
        stale = get_search_run(worker, run["id"])
        mark_search_run_cancelled(db_session, get_search_run(db_session, run["id"]))
        with pytest.raises(ValueError, match="Run changed"):
            mark_search_run_running(worker, stale)
