from __future__ import annotations

import json

from jobfinder_worker.fetchers import (
    CompanyCareersLiveConnector,
    FetchRequest,
    GreenhouseLiveConnector,
    LeverLiveConnector,
)


def test_greenhouse_live_connector_normalizes_board_api_payload() -> None:
    payload = {
        "jobs": [
            {
                "id": 123,
                "title": "Python Backend Developer",
                "absolute_url": "https://boards.greenhouse.io/acme/jobs/123",
                "location": {"name": "Berlin, Germany"},
                "content": "<p>Build APIs with Python, FastAPI, PostgreSQL and Docker.</p>",
            }
        ]
    }

    connector = GreenhouseLiveConnector(["acme"], http_get=lambda _url: json.dumps(payload))
    result = connector.fetch(FetchRequest(target_titles=("Python Backend Developer",)))

    assert connector.metadata.live is True
    assert len(result.postings) == 1
    posting = result.postings[0]
    assert posting.source_name == "greenhouse"
    assert posting.external_job_id == "acme-123"
    assert posting.company_name == "acme"
    assert posting.location_raw == "Berlin, Germany"
    assert posting.remote_type == "unknown"
    assert {"python", "fastapi", "postgresql", "docker"} <= set(posting.required_skills)
    assert result.snapshots[0].content_hash is not None


def test_lever_live_connector_normalizes_postings_api_payload() -> None:
    payload = [
        {
            "id": "abc",
            "text": "Remote Platform Engineer",
            "hostedUrl": "https://jobs.lever.co/acme/abc",
            "categories": {"location": "Remote - Germany", "commitment": "Full-time"},
            "descriptionPlain": "Operate Kubernetes services with Python and Redis.",
        }
    ]

    connector = LeverLiveConnector(["acme"], http_get=lambda _url: json.dumps(payload))
    result = connector.fetch(FetchRequest(target_titles=("Platform Engineer",)))

    assert connector.metadata.live is True
    assert len(result.postings) == 1
    posting = result.postings[0]
    assert posting.source_name == "lever"
    assert posting.external_job_id == "acme-abc"
    assert posting.company_name == "acme"
    assert posting.remote_type == "remote"
    assert {"python", "kubernetes", "redis"} <= set(posting.required_skills)


def test_company_careers_live_connector_extracts_generic_job_links() -> None:
    html = """
    <html>
      <body>
        <a href="/jobs/python-backend-developer">Python Backend Developer</a>
        <a href="/about">About us</a>
      </body>
    </html>
    """

    connector = CompanyCareersLiveConnector(
        ["https://acme.example/careers"],
        http_get=lambda _url: html,
    )
    result = connector.fetch(FetchRequest(target_titles=("Python Backend Developer",)))

    assert connector.metadata.live is True
    assert len(result.postings) == 1
    posting = result.postings[0]
    assert posting.source_name == "company-careers"
    assert posting.company_name == "acme.example"
    assert str(posting.canonical_url) == "https://acme.example/jobs/python-backend-developer"
    assert posting.title == "Python Backend Developer"
    assert "python" in posting.required_skills

