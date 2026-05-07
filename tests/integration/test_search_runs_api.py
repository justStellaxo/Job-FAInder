from __future__ import annotations

import pytest

from jobfinder_api.models import (
    CompanyLocationORM,
    CompanyORM,
    EvidenceClaimORM,
    SearchRunResultORM,
    WebEvidenceORM,
)
from jobfinder_api.services.search_runs import get_search_run, replace_search_run_results

pytestmark = pytest.mark.anyio


def build_profile_payload(**overrides: object) -> dict[str, object]:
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
    assert created["summary_json"] is None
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


async def test_get_search_run_events(client) -> None:
    profile = (await client.post("/api/v1/search-profiles", json=build_profile_payload())).json()
    created = (
        await client.post("/api/v1/search-runs", json=build_run_payload(profile["id"]))
    ).json()

    response = await client.get(f"/api/v1/search-runs/{created['id']}/events")

    assert response.status_code == 200
    events = response.json()
    assert len(events) == 1
    assert events[0]["event_type"] == "created"
    assert events[0]["payload_json"] == {"source_names": ["greenhouse", "lever"]}


async def test_get_search_run_status_for_polling(client) -> None:
    profile = (await client.post("/api/v1/search-profiles", json=build_profile_payload())).json()
    created = (
        await client.post("/api/v1/search-runs", json=build_run_payload(profile["id"]))
    ).json()

    response = await client.get(f"/api/v1/search-runs/{created['id']}/status")

    assert response.status_code == 200
    payload = response.json()
    assert payload["id"] == created["id"]
    assert payload["status"] == "pending"
    assert payload["result_count"] == 0
    assert payload["latest_event"]["event_type"] == "created"
    assert [source["source_name"] for source in payload["sources"]] == ["greenhouse", "lever"]


async def test_cancel_pending_search_run(client) -> None:
    profile = (await client.post("/api/v1/search-profiles", json=build_profile_payload())).json()
    created = (
        await client.post("/api/v1/search-runs", json=build_run_payload(profile["id"]))
    ).json()

    response = await client.post(f"/api/v1/search-runs/{created['id']}/cancel")

    assert response.status_code == 200
    payload = response.json()
    assert payload["status"] == "cancelled"
    assert {source["status"] for source in payload["sources"]} == {"cancelled"}

    status_response = await client.get(f"/api/v1/search-runs/{created['id']}/status")
    assert status_response.status_code == 200
    assert status_response.json()["latest_event"]["event_type"] == "cancelled"


async def test_get_search_run_results(client, db_session) -> None:
    company = CompanyORM(
        name="NextRole Labs",
        normalized_name="nextrole labs",
        website_url="https://nextrolelabs.example.com",
        product_domain="AI platform tooling",
        headquarters="Munich, Germany",
        summary="Applied AI infrastructure company.",
    )
    db_session.add(company)
    db_session.flush()

    profile = (await client.post("/api/v1/search-profiles", json=build_profile_payload())).json()
    created = (
        await client.post("/api/v1/search-runs", json=build_run_payload(profile["id"]))
    ).json()

    db_session.add(
        SearchRunResultORM(
            search_run_id=created["id"],
            company_id=company.id,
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
            fit_band="high",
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
            company_summary="Example GmbH builds backend tooling.",
            company_domain="Developer tooling",
            company_headquarters="Berlin, Germany",
            company_relationship_summary="No confirmed parent or same-group relationship.",
        )
    )
    db_session.add(
        SearchRunResultORM(
            search_run_id=created["id"],
            company_id=company.id,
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
            company_summary="Applied AI infrastructure company.",
            company_domain="AI platform tooling",
            company_headquarters="Munich, Germany",
            company_relationship_summary="Mapped as subsidiary of NextRole Group.",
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
    assert results[0]["review_status"] == "unreviewed"
    assert results[0]["review_notes"] is None
    assert results[0]["company_id"] == company.id
    assert results[0]["company_domain"] == "AI platform tooling"
    assert results[0]["evidence_items"] == []


async def test_execute_search_run_completes_and_records_events(client) -> None:
    profile = (await client.post("/api/v1/search-profiles", json=build_profile_payload())).json()
    created = (
        await client.post(
            "/api/v1/search-runs",
            json=build_run_payload(profile["id"], source_names=["greenhouse", "modern-platform"]),
        )
    ).json()

    execute_response = await client.post(f"/api/v1/search-runs/{created['id']}/execute?sync=true")

    assert execute_response.status_code == 200
    executed = execute_response.json()
    assert executed["status"] == "completed"
    assert executed["summary_json"]["input_jobs"] == 3
    assert executed["summary_json"]["persisted_results"] == 3

    events_response = await client.get(f"/api/v1/search-runs/{created['id']}/events")

    assert events_response.status_code == 200
    event_types = [event["event_type"] for event in events_response.json()]
    assert event_types == [
        "created",
        "running",
        "source_fetched",
        "source_fetched",
        "results_upserted",
        "completed",
    ]


async def test_review_result_endpoints_update_status_and_notes(client, db_session) -> None:
    profile = (await client.post("/api/v1/search-profiles", json=build_profile_payload())).json()
    created = (
        await client.post("/api/v1/search-runs", json=build_run_payload(profile["id"]))
    ).json()

    result = SearchRunResultORM(
        search_run_id=created["id"],
        source_name="greenhouse",
        external_job_id="gh-555",
        canonical_url="https://example.com/jobs/gh-555",
        company_name="Example GmbH",
        title="Backend Engineer",
        location_raw="Berlin, Germany",
        location_normalized="berlin, germany",
        remote_type="hybrid",
        description_text="Build internal backend systems.",
        required_skills=["python"],
        rules_score=75.0,
        final_score=75.0,
        fit_band="high",
        matching_skills=["python"],
        missing_skills=[],
        reasons=["Matches target role."],
    )
    db_session.add(result)
    db_session.commit()
    db_session.refresh(result)

    save_response = await client.post(
        f"/api/v1/results/{result.id}/save",
        json={"note": "Worth following up this week."},
    )
    assert save_response.status_code == 200
    assert save_response.json()["review_status"] == "saved"
    assert save_response.json()["review_notes"] == "Worth following up this week."

    shortlist_response = await client.post(
        f"/api/v1/results/{result.id}/shortlist",
        json={"note": "Top fit after first review."},
    )
    assert shortlist_response.status_code == 200
    assert shortlist_response.json()["review_status"] == "shortlisted"

    ignore_response = await client.post(
        f"/api/v1/results/{result.id}/ignore",
        json={"note": "Compensation looks too low."},
    )
    assert ignore_response.status_code == 200
    ignored = ignore_response.json()
    assert ignored["review_status"] == "ignored"
    assert ignored["review_notes"] == "Compensation looks too low."

    events_response = await client.get(f"/api/v1/search-runs/{created['id']}/events")
    event_types = [event["event_type"] for event in events_response.json()]
    assert event_types == [
        "created",
        "result_saved",
        "result_shortlisted",
        "result_ignored",
    ]


async def test_unified_review_endpoint_updates_status_and_notes(client, db_session) -> None:
    profile = (await client.post("/api/v1/search-profiles", json=build_profile_payload())).json()
    created = (
        await client.post("/api/v1/search-runs", json=build_run_payload(profile["id"]))
    ).json()

    result = SearchRunResultORM(
        search_run_id=created["id"],
        source_name="lever",
        external_job_id="lv-777",
        canonical_url="https://example.com/jobs/lv-777",
        company_name="Example GmbH",
        title="Backend Engineer",
        location_raw="Berlin, Germany",
        location_normalized="Berlin",
        remote_type="hybrid",
        description_text="Build and operate backend systems.",
        required_skills=["python", "fastapi"],
        rules_score=82.0,
        final_score=82.0,
        fit_band="high",
        matching_skills=["python", "fastapi"],
        missing_skills=[],
        reasons=["Matches core stack"],
    )
    db_session.add(result)
    db_session.commit()

    response = await client.patch(
        f"/api/v1/results/{result.id}/review",
        json={"review_status": "shortlisted", "note": "Strong fit."},
    )

    assert response.status_code == 200
    payload = response.json()
    assert payload["review_status"] == "shortlisted"
    assert payload["review_notes"] == "Strong fit."

    events_response = await client.get(f"/api/v1/search-runs/{created['id']}/events")
    event_types = [event["event_type"] for event in events_response.json()]
    assert event_types == ["created", "result_shortlisted"]


async def test_replace_search_run_results_preserves_review_state(client, db_session) -> None:
    profile = (await client.post("/api/v1/search-profiles", json=build_profile_payload())).json()
    run = (await client.post("/api/v1/search-runs", json=build_run_payload(profile["id"]))).json()
    existing = SearchRunResultORM(
        search_run_id=run["id"],
        source_name="greenhouse",
        external_job_id="gh-preserve",
        canonical_url="https://example.com/jobs/gh-preserve",
        company_name="Example GmbH",
        title="Backend Engineer",
        location_raw="Berlin, Germany",
        location_normalized="berlin, germany",
        remote_type="hybrid",
        description_text="Build backend systems.",
        required_skills=["python"],
        rules_score=80.0,
        final_score=80.0,
        fit_band="high",
        matching_skills=["python"],
        missing_skills=[],
        reasons=["Matches target role."],
        review_status="saved",
        review_notes="Keep this one.",
    )
    db_session.add(existing)
    db_session.commit()
    search_run = get_search_run(db_session, run["id"])
    assert search_run is not None

    replace_search_run_results(
        db_session,
        search_run,
        [
            SearchRunResultORM(
                source_name="greenhouse",
                external_job_id="gh-preserve",
                canonical_url="https://example.com/jobs/gh-preserve",
                company_name="Example GmbH",
                title="Senior Backend Engineer",
                location_raw="Berlin, Germany",
                location_normalized="berlin, germany",
                remote_type="hybrid",
                description_text="Build backend systems and mentor engineers.",
                required_skills=["python", "fastapi"],
                rules_score=90.0,
                final_score=90.0,
                fit_band="high",
                matching_skills=["python", "fastapi"],
                missing_skills=[],
                reasons=["Updated match."],
            )
        ],
    )

    rows = db_session.query(SearchRunResultORM).filter_by(search_run_id=run["id"]).all()
    assert len(rows) == 1
    assert rows[0].id == existing.id
    assert rows[0].title == "Senior Backend Engineer"
    assert rows[0].review_status == "saved"
    assert rows[0].review_notes == "Keep this one."


async def test_jobs_and_company_endpoints_return_enriched_context(client, db_session) -> None:
    company = CompanyORM(
        name="NextRole Labs",
        normalized_name="nextrole labs",
        website_url="https://nextrolelabs.example.com",
        product_domain="AI platform tooling",
        headquarters="Munich, Germany",
        summary="Applied AI infrastructure company.",
        hiring_relevance_notes="Strong fit for AI platform roles.",
    )
    db_session.add(company)
    db_session.flush()

    profile = (await client.post("/api/v1/search-profiles", json=build_profile_payload())).json()
    run = (await client.post("/api/v1/search-runs", json=build_run_payload(profile["id"]))).json()

    result = SearchRunResultORM(
        search_run_id=run["id"],
        company_id=company.id,
        source_name="modern-platform",
        external_job_id="mp-010",
        canonical_url="https://example.com/jobs/mp-010",
        company_name="NextRole Labs",
        title="Applied AI Platform Engineer",
        location_raw="Munich, Germany",
        location_normalized="munich, germany",
        remote_type="hybrid",
        description_text="Build evaluation tooling.",
        required_skills=["python", "fastapi", "llmops"],
        rules_score=91.0,
        final_score=91.0,
        fit_band="high",
        matching_skills=["python", "fastapi"],
        missing_skills=[],
        reasons=["Strong AI platform match."],
        fit_explanation_summary="High fit. Matched skills: python, fastapi.",
        company_summary="Applied AI infrastructure company.",
        company_domain="AI platform tooling",
        company_headquarters="Munich, Germany",
        company_relationship_summary="Mapped as subsidiary of NextRole Group.",
        review_status="saved",
    )
    db_session.add(result)
    db_session.flush()
    evidence = WebEvidenceORM(
        company_id=company.id,
        search_run_result_id=result.id,
        evidence_kind="company_profile",
        source_url="https://nextrolelabs.example.com/platform",
        title="Platform overview",
        snippet="Evaluation tooling and retrieval systems.",
    )
    location = CompanyLocationORM(
        company_id=company.id,
        location_name="Munich, Germany",
        location_scope="job_location",
        city="Munich",
        region="Bavaria",
        country="Germany",
        confidence=0.82,
        evidence_text="The platform role is associated with Munich, Germany.",
        source_url="https://nextrolelabs.example.com/platform",
    )
    db_session.add_all([evidence, location])
    db_session.flush()
    db_session.add(
        EvidenceClaimORM(
            company_id=company.id,
            company_location_id=location.id,
            search_run_result_id=result.id,
            web_evidence_id=evidence.id,
            claim_type="job_location",
            claim_subject="NextRole Labs",
            claim_text="The platform role is associated with Munich, Germany.",
            location_scope="job_location",
            confidence=0.82,
            verification_status="verified",
        )
    )
    db_session.commit()

    jobs_response = await client.get("/api/v1/jobs?review_status=saved")
    assert jobs_response.status_code == 200
    jobs = jobs_response.json()
    assert len(jobs) == 1
    assert jobs[0]["id"] == result.id
    assert jobs[0]["company_summary"] == "Applied AI infrastructure company."
    assert jobs[0]["evidence_items"][0]["evidence_kind"] == "company_profile"

    job_detail_response = await client.get(f"/api/v1/jobs/{result.id}")
    assert job_detail_response.status_code == 200
    assert job_detail_response.json()["company_id"] == company.id

    company_response = await client.get(f"/api/v1/companies/{company.id}")
    assert company_response.status_code == 200
    company_payload = company_response.json()
    assert company_payload["name"] == "NextRole Labs"
    assert company_payload["summary"] == "Applied AI infrastructure company."
    assert company_payload["evidence_items"][0]["title"] == "Platform overview"
    assert company_payload["locations"][0]["location_name"] == "Munich, Germany"
    assert company_payload["evidence_claims"][0]["web_evidence_id"] == evidence.id
    assert company_payload["evidence_claims"][0]["company_location_id"] == location.id

    relationships_response = await client.get(f"/api/v1/companies/{company.id}/relationships")
    assert relationships_response.status_code == 200
    assert relationships_response.json() == []


async def test_dashboard_route_serves_integrated_web_app(client) -> None:
    response = await client.get("/app")

    assert response.status_code == 200
    assert "JobFINDER Workspace" in response.text
    assert "/app/assets/app.js" in response.text


async def test_dashboard_mockups_route_serves_ui_directions(client) -> None:
    response = await client.get("/app/mockups")

    assert response.status_code == 200
    assert "JobFINDER UI Mockups" in response.text
    assert "/app/assets/mockups.js" in response.text


async def test_create_search_run_requires_existing_profile(client) -> None:
    response = await client.post(
        "/api/v1/search-runs",
        json=build_run_payload("does-not-exist"),
    )

    assert response.status_code == 404
    assert response.json()["detail"] == "Search profile not found."


async def test_create_search_run_rejects_unlinked_resume(client) -> None:
    first_resume = (
        await client.post(
            "/api/v1/resumes",
            json={
                "original_filename": "first.txt",
                "content_type": "text/plain",
                "raw_text": "Senior Backend Engineer with Python.",
            },
        )
    ).json()
    second_resume = (
        await client.post(
            "/api/v1/resumes",
            json={
                "original_filename": "second.txt",
                "content_type": "text/plain",
                "raw_text": "Platform Engineer with FastAPI.",
            },
        )
    ).json()
    profile = (
        await client.post(
            "/api/v1/search-profiles/from-resume",
            json={"resume_id": first_resume["id"], "name": "Linked Resume Profile"},
        )
    ).json()

    response = await client.post(
        "/api/v1/search-runs",
        json=build_run_payload(profile["id"], resume_id=second_resume["id"]),
    )

    assert response.status_code == 409
    assert response.json()["detail"] == "Resume is not linked to the selected search profile."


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
