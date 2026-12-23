import json
from types import SimpleNamespace

import pytest

from jobfinder_api import applications
from jobfinder_api.config import settings
from jobfinder_api.services import matches
from jobfinder_worker import fetchers

pytestmark = pytest.mark.anyio


async def setup(client, monkeypatch):
    monkeypatch.setattr(
        fetchers,
        "_http_get",
        lambda url: json.dumps(
            {
                "jobs": [
                    {
                        "id": i,
                        "title": title,
                        "location": {"name": "Berlin"},
                        "content": "Python",
                        "absolute_url": f"https://job-boards.greenhouse.io/example/jobs/{i}",
                    }
                    for i, title in enumerate(["Python Developer", "Engineer", "Manager"], 1)
                ]
            }
        ),
    )
    board = await client.post(
        "/api/v1/boards/preview?save=true", json={"provider": "greenhouse", "slug": "example"}
    )
    assert board.json()["count"] == 3
    resume = (
        await client.post(
            "/api/v1/resumes",
            json={"original_filename": "demo.txt", "raw_text": "Python APIs\nprivate@example.org"},
        )
    ).json()
    await client.post(f"/api/v1/resumes/{resume['id']}/parse")
    profile = (
        await client.post(
            "/api/v1/search-profiles/from-resume",
            json={
                "resume_id": resume["id"],
                "name": "Private profile",
                "target_titles": ["Python Developer"],
            },
        )
    ).json()
    run = (
        await client.post(
            "/api/v1/search-runs",
            json={"search_profile_id": profile["id"], "source_names": ["greenhouse:example"]},
        )
    ).json()
    path = "/api/v1/search-runs/" + run["id"]
    assert (await client.post(path + "/execute?sync=true")).json()["status"] == "completed"
    jobs = (await client.get(path + "/results")).json()
    return jobs, {
        "run_id": run["id"],
        "resume_id": resume["id"],
        "result_ids": [j["id"] for j in jobs],
        "limit": 3,
    }


async def test_bundle_consent_evidence_and_single_submission(client, monkeypatch):
    jobs, payload = await setup(client, monkeypatch)
    sent = []
    monkeypatch.setattr(applications, "_current", None)

    class Immediate:
        def __init__(self, target, args, daemon):
            self.invoke = lambda: target(*args)

        def start(self):
            self.invoke()

    def simulate(progress, target, title, contact, document, send):
        assert document.startswith(b"PK")
        sent.append((target, send))
        return "applied"

    monkeypatch.setattr(applications, "Thread", Immediate)
    monkeypatch.setattr(applications, "run_browser", simulate)
    api = "/api/v1/applications"
    (first, *_) = (await client.post(api + "/bundle", json=payload)).json()["cards"]
    job = jobs[0]
    assert first["result_id"] == job["id"]
    run = first["enhancement"]
    suggestion = run["suggestions"][0]
    assert suggestion["user_decision"] == "pending"
    path = "/api/v1/resume-enhancement-suggestions/" + suggestion["id"]
    assert (await client.patch(path, json={"user_decision": "approved"})).status_code == 200
    draft = (
        await client.post(
            f"/api/v1/resume-enhancement-runs/{run['id']}/draft", json={"approved_only": True}
        )
    ).json()
    sections = {s["section_name"]: s["section_text"] for s in draft["sections"]}
    request = {
        "draft_id": draft["id"],
        "result_id": job["id"],
        "target": first["target"],
        "company": job["company_name"],
        "title": job["title"],
        "original": sections["Original Resume Snapshot"],
        "highlights": sections["Targeted Experience"],
        "contact": {"first": "Test", "last": "Applicant", "email": "test@example.invalid"},
    }
    assert (await client.post(api + "/browser", json=request)).status_code == 422
    request["action"] = "approve_and_send"
    for key in ("result_id", "original", "highlights", "target", "company", "title"):
        bad = await client.post(api + "/browser", json={**request, key: "changed"})
        assert bad.status_code == 409
    assert not sent
    response = await client.post(api + "/browser", json=request)
    assert response.status_code == 202
    assert (await client.get(api + "/browser")).json()["state"] == "applied"
    assert (await client.post(api + "/browser", json=request)).status_code == 409
    assert sent == [(first["target"], True)]


async def test_rank_filters_caps_and_fallback(client, monkeypatch):
    jobs, payload = await setup(client, monkeypatch)
    await client.patch(
        f"/api/v1/results/{jobs[0]['id']}/review",
        json={"review_status": "applied", "note": "private note"},
    )
    monkeypatch.setattr(settings, "ai_enabled", True)
    monkeypatch.setattr(settings, "ai_job_limit", 1)
    calls = []

    def generate(task, prompt, **options):
        assert "private" not in prompt.lower()
        assert len(json.loads(prompt)["jobs"]) == 1
        calls.append(prompt)
        return SimpleNamespace(
            content=json.dumps(
                {
                    "picks": [
                        {
                            "job": 0,
                            "reason": "Fit",
                            "highlights": [
                                {"fact": 0, "text": "Python"},
                                {"fact": 99, "text": "No evidence"},
                            ],
                        }
                    ]
                }
            )
        )

    monkeypatch.setattr(
        matches, "build_default_openai_gateway", lambda: SimpleNamespace(generate=generate)
    )
    api = "/api/v1/applications/bundle"
    local = (await client.post(api, json=payload)).json()
    assert local["mode"] == "local" and len(local["cards"]) == 2 and not calls
    payload["use_ai"] = True
    ranked = (await client.post(api, json=payload)).json()
    assert len(calls) == 1 and ranked["mode"] == "ai"
    (card,) = ranked["cards"]
    assert card["result_id"] != jobs[0]["id"]
    assert len(card["enhancement"]["suggestions"]) == 1
    monkeypatch.setattr(matches, "_rank", lambda *args: (_ for _ in ()).throw(ValueError()))
    assert (await client.post(api, json=payload)).json()["mode"] == "fallback"
