from __future__ import annotations

from io import BytesIO
from types import SimpleNamespace

import pytest
from docx import Document

from jobfinder_api.config import settings
from jobfinder_api.schemas.resumes import ResumeDetailRead, ResumeSummaryRead

pytestmark = pytest.mark.anyio


def _docx_bytes() -> bytes:
    buffer = BytesIO()
    document = Document()
    document.add_paragraph("Senior Backend Engineer")
    document.add_paragraph("Built Python APIs with FastAPI and PostgreSQL in Berlin.")
    document.save(buffer)
    return buffer.getvalue()


def _pdf_bytes() -> bytes:
    text = b"BT /F1 12 Tf 72 720 Td (Senior Backend Engineer Python FastAPI Berlin) Tj ET"
    return (
        b"%PDF-1.4\n"
        b"1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n"
        b"2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 >> endobj\n"
        b"3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] "
        b"/Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >> endobj\n"
        b"4 0 obj << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> endobj\n"
        + f"5 0 obj << /Length {len(text)} >> stream\n".encode()
        + text
        + b"\nendstream endobj\n"
        b"xref\n0 6\n0000000000 65535 f \n"
        b"trailer << /Root 1 0 R /Size 6 >>\nstartxref\n0\n%%EOF\n"
    )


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


async def test_resume_parse_is_idempotent(client) -> None:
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

    first_parse_response = await client.post(f"/api/v1/resumes/{resume['id']}/parse")
    assert first_parse_response.status_code == 200
    first_parse = first_parse_response.json()
    first_facts_response = await client.get(f"/api/v1/resumes/{resume['id']}/facts")
    assert first_facts_response.status_code == 200
    first_facts = first_facts_response.json()

    second_parse_response = await client.post(f"/api/v1/resumes/{resume['id']}/parse")
    assert second_parse_response.status_code == 200
    second_parse = second_parse_response.json()
    second_facts_response = await client.get(f"/api/v1/resumes/{resume['id']}/facts")
    assert second_facts_response.status_code == 200
    second_facts = second_facts_response.json()

    assert second_parse["id"] == first_parse["id"]
    assert [(fact["fact_type"], fact["normalized_value"]) for fact in second_facts] == [
        (fact["fact_type"], fact["normalized_value"]) for fact in first_facts
    ]


async def test_resume_parse_uses_openai_when_enabled(client, monkeypatch) -> None:
    from jobfinder_worker import openai_agent

    calls = []

    class FakeGateway:
        def parse_resume(self, raw_text):
            calls.append(raw_text)
            return SimpleNamespace(
                payload=SimpleNamespace(
                    facts=[
                        SimpleNamespace(
                            category="skill",
                            text="Python",
                            source_span=SimpleNamespace(start=0, end=6, text="Python"),
                        )
                    ]
                ),
                prompt_version="resume_parse_test",
                validation_status="validated",
                gateway_result=SimpleNamespace(
                    model="fake-model",
                    route_name="structured",
                    timing=SimpleNamespace(latency_ms=1.0),
                ),
            )

    monkeypatch.setattr(settings, "ai_enabled", True)
    monkeypatch.setattr(openai_agent, "build_default_openai_gateway", lambda: FakeGateway())
    resume = (
        await client.post(
            "/api/v1/resumes",
            json={
                "original_filename": "ai.txt",
                "content_type": "text/plain",
                "raw_text": "Python APIs",
            },
        )
    ).json()

    parse_response = await client.post(f"/api/v1/resumes/{resume['id']}/parse")

    assert parse_response.status_code == 200
    payload = parse_response.json()
    assert payload["structured_json"]["parser_mode"] == "openai"
    assert payload["structured_json"]["llm_model"] == "fake-model"
    repeated = await client.post(f"/api/v1/resumes/{resume['id']}/parse")
    assert repeated.json()["id"] == payload["id"]
    assert calls == ["Python APIs"]
    monkeypatch.setattr(settings, "openai_model", "other-model")
    changed = await client.post(f"/api/v1/resumes/{resume['id']}/parse")
    assert changed.json()["id"] != payload["id"]
    assert calls == ["Python APIs"] * 2
    refreshed = await client.post(f"/api/v1/resumes/{resume['id']}/parse?refresh=true")
    assert refreshed.json()["id"] != changed.json()["id"]
    assert calls == ["Python APIs"] * 3


async def test_safe_resume_schemas_omit_storage_path_from_api_models(client) -> None:
    resume_response = await client.post(
        "/api/v1/resumes",
        json={
            "original_filename": "backend.txt",
            "content_type": "text/plain",
            "raw_text": "Senior Backend Engineer\nBuilt Python APIs with FastAPI.",
        },
    )
    assert resume_response.status_code == 201
    resume = resume_response.json()

    summary = ResumeSummaryRead.model_validate(resume).model_dump()
    detail = ResumeDetailRead.model_validate(resume).model_dump()

    assert "storage_path" not in summary
    assert "raw_text" not in summary
    assert "storage_path" not in detail
    assert detail["raw_text"] == resume["raw_text"]


@pytest.mark.parametrize(
    ("filename", "content_type", "content", "document_parser"),
    [
        (
            "backend.docx",
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
            _docx_bytes(),
            "python-docx",
        ),
        ("backend.pdf", "application/pdf", _pdf_bytes(), "pypdf"),
    ],
    ids=["docx", "pdf"],
)
async def test_binary_resume_upload_parse_and_profile_creation(
    client,
    filename: str,
    content_type: str,
    content: bytes,
    document_parser: str,
) -> None:
    upload_response = await client.post(
        "/api/v1/resumes/upload",
        files={"file": (filename, content, content_type)},
    )

    assert upload_response.status_code == 201
    resume = upload_response.json()
    assert resume["original_filename"] == filename
    assert "Python" in resume["raw_text"]

    parse_response = await client.post(f"/api/v1/resumes/{resume['id']}/parse")
    assert parse_response.status_code == 200
    assert parse_response.json()["structured_json"]["document_parser"] == document_parser

    facts_response = await client.get(f"/api/v1/resumes/{resume['id']}/facts")
    assert facts_response.status_code == 200
    assert "python" in {fact["normalized_value"] for fact in facts_response.json()}

    profile_response = await client.post(
        "/api/v1/search-profiles/from-resume",
        json={"resume_id": resume["id"], "name": f"{filename} profile"},
    )
    assert profile_response.status_code == 201
    assert profile_response.json()["active_resume_id"] == resume["id"]


@pytest.mark.parametrize(
    ("filename", "content_type", "content", "expected_detail"),
    [
        (
            "broken.docx",
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
            b"not a valid docx package",
            "DOCX could not be parsed",
        ),
        (
            "broken.pdf",
            "application/pdf",
            b"%PDF-1.4\nnot a valid pdf",
            "PDF could not be parsed",
        ),
    ],
)
async def test_malformed_binary_resume_upload_returns_400(
    client,
    tmp_path,
    monkeypatch,
    filename: str,
    content_type: str,
    content: bytes,
    expected_detail: str,
) -> None:
    storage_path = tmp_path / "resume-storage"
    monkeypatch.setattr(settings, "resume_storage_path", str(storage_path))

    upload_response = await client.post(
        "/api/v1/resumes/upload",
        files={"file": (filename, content, content_type)},
    )

    assert upload_response.status_code == 400
    assert expected_detail in upload_response.json()["detail"]
    assert not storage_path.exists() or not list(storage_path.iterdir())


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

    supported = next(
        suggestion
        for suggestion in enhancement["suggestions"]
        if suggestion["truthfulness_status"] == "supported"
    )
    approve_supported_response = await client.patch(
        f"/api/v1/resume-enhancement-suggestions/{supported['id']}",
        json={"user_decision": "approved"},
    )
    assert approve_supported_response.status_code == 200

    draft_response = await client.post(
        f"/api/v1/resume-enhancement-runs/{enhancement['id']}/draft",
        json={"approved_only": True},
    )
    assert draft_response.status_code == 200
    draft = draft_response.json()
    section_names = {section["section_name"] for section in draft["sections"]}
    assert {
        "Target Role",
        "Company Context",
        "Targeted Experience",
        "Skills Alignment",
        "Truthfulness Review",
        "Original Resume Snapshot",
    } <= section_names

    experience = next(
        section for section in draft["sections"] if section["section_name"] == "Targeted Experience"
    )
    assert experience["section_text"] == "- Python"
    update_section_response = await client.patch(
        f"/api/v1/resume-draft-sections/{experience['id']}",
        json={"section_text": "- Edited supported Python bullet."},
    )
    assert update_section_response.status_code == 200
    assert update_section_response.json()["section_text"] == "- Edited supported Python bullet."

    export_response = await client.get(f"/api/v1/resume-drafts/{draft['id']}/export")
    assert export_response.status_code == 200
    assert "## Targeted Experience" in export_response.text
    assert "- Edited supported Python bullet." in export_response.text
    from io import BytesIO

    from docx import Document

    word = await client.get(f"/api/v1/resume-drafts/{draft['id']}/export?format=docx")
    text = "\n".join(p.text for p in Document(BytesIO(word.content)).paragraphs)
    assert "Built Python APIs with FastAPI." in text
    assert "Edited supported Python bullet." in text
    assert "Company Context" not in text
    assert unsupported["suggested_text"] not in text
    unapproved = await client.post(
        f"/api/v1/resume-enhancement-runs/{enhancement['id']}/draft",
        json={"approved_only": False},
    )
    assert unapproved.status_code == 422


async def test_resume_enhancement_rejects_unlinked_resume(client, db_session) -> None:
    from jobfinder_api.models import SearchRunResultORM

    linked_resume = (
        await client.post(
            "/api/v1/resumes",
            json={
                "original_filename": "linked.txt",
                "content_type": "text/plain",
                "raw_text": "Built Python APIs with FastAPI.",
            },
        )
    ).json()
    other_resume = (
        await client.post(
            "/api/v1/resumes",
            json={
                "original_filename": "other.txt",
                "content_type": "text/plain",
                "raw_text": "Worked on Kubernetes services.",
            },
        )
    ).json()
    await client.post(f"/api/v1/resumes/{linked_resume['id']}/parse")
    profile = (
        await client.post(
            "/api/v1/search-profiles/from-resume",
            json={"resume_id": linked_resume["id"], "name": "Enhancement Link Profile"},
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
        external_job_id="gh-unlinked-enhance",
        canonical_url="https://example.com/jobs/gh-unlinked-enhance",
        company_name="Example GmbH",
        title="Backend Engineer",
        location_raw="Berlin, Germany",
        location_normalized="berlin, germany",
        remote_type="hybrid",
        description_text="Build Python services.",
        required_skills=["python"],
        rules_score=80.0,
        final_score=80.0,
        fit_band="high",
        matching_skills=["python"],
        missing_skills=[],
        reasons=["Matches target role."],
    )
    db_session.add(result)
    db_session.commit()
    db_session.refresh(result)

    response = await client.post(
        f"/api/v1/jobs/{result.id}/resume-enhancement-runs",
        json={"resume_id": other_resume["id"]},
    )

    assert response.status_code == 409
    assert response.json()["detail"] == "Resume is not linked to the result search profile."


async def test_resume_enhancement_uses_openai_when_enabled(
    client,
    db_session,
    monkeypatch,
) -> None:
    from jobfinder_api.models import SearchRunResultORM
    from jobfinder_worker import openai_agent

    class FakeGateway:
        def enhance_resume_for_job(self, context):
            assert context["company_context"]["summary"] == "Example builds backend tools."
            fact_id = context["resume_fact_ids"][0]
            return SimpleNamespace(
                payload=SimpleNamespace(
                    suggestions=[
                        SimpleNamespace(
                            target_section="Experience",
                            suggested_text="Surface Python API work for this backend role.",
                            rationale="Python is supported by a parsed resume fact.",
                            truthfulness_status="supported",
                            supporting_resume_fact_refs=[fact_id],
                        )
                    ]
                )
            )

    resume = (
        await client.post(
            "/api/v1/resumes",
            json={
                "original_filename": "enhance-ai.txt",
                "content_type": "text/plain",
                "raw_text": "Built Python APIs with FastAPI.",
            },
        )
    ).json()
    await client.post(f"/api/v1/resumes/{resume['id']}/parse")
    profile = (
        await client.post(
            "/api/v1/search-profiles/from-resume",
            json={"resume_id": resume["id"], "name": "AI Enhancement Profile"},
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
        external_job_id="gh-ai-enhance",
        canonical_url="https://example.com/jobs/gh-ai-enhance",
        company_name="Example GmbH",
        title="Backend Engineer",
        location_raw="Berlin, Germany",
        location_normalized="berlin, germany",
        remote_type="hybrid",
        description_text="Build Python services.",
        required_skills=["python"],
        rules_score=80.0,
        final_score=80.0,
        fit_band="high",
        matching_skills=["python"],
        missing_skills=[],
        reasons=["Matches target role."],
        company_summary="Example builds backend tools.",
        company_domain="Backend tooling",
        company_headquarters="Berlin, Germany",
    )
    db_session.add(result)
    db_session.commit()
    db_session.refresh(result)

    monkeypatch.setattr(settings, "ai_enabled", True)
    monkeypatch.setattr(openai_agent, "build_default_openai_gateway", lambda: FakeGateway())

    response = await client.post(
        f"/api/v1/jobs/{result.id}/resume-enhancement-runs",
        json={"resume_id": resume["id"]},
    )

    assert response.status_code == 200
    payload = response.json()
    assert payload["summary"] == "AI-generated suggestions constrained to parsed resume facts."
    assert payload["suggestions"][0]["suggested_text"] == (
        "Surface Python API work for this backend role."
    )
