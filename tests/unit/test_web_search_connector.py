from __future__ import annotations

import json

import pytest

from jobfinder_worker.fetchers import (
    FetchRequest,
    WebSearchConnector,
    _build_web_search_query,
    _web_search_postings,
)


def test_build_web_search_query_targets_job_platforms() -> None:
    query = _build_web_search_query(
        FetchRequest(
            target_titles=("Python Backend Developer",),
            locations=("Berlin",),
            remote_preferences=("remote", "hybrid"),
        )
    )

    assert "Python Backend Developer" in query
    assert "Berlin" in query
    assert "remote" in query
    assert "site:linkedin.com/jobs" in query
    assert "site:xing.com/jobs" in query
    assert "site:stepstone.de/jobs" in query
    assert "site:indeed.com/jobs" in query


def test_web_search_connector_imports_brave_results_as_job_leads() -> None:
    payload = {
        "web": {
            "results": [
                {
                    "title": "Python Backend Developer - Example",
                    "url": "https://www.linkedin.com/jobs/view/123",
                    "description": "Remote Python FastAPI role in Berlin.",
                }
            ]
        }
    }
    connector = WebSearchConnector(
        "brave",
        http_get=lambda _url: json.dumps(payload),
        max_results=10,
    )

    result = connector.fetch(
        FetchRequest(target_titles=("Python Backend Developer",), locations=("Berlin",))
    )

    assert result.metadata.source_name == "web-search"
    assert len(result.postings) == 1
    posting = result.postings[0]
    assert posting.company_name == "LinkedIn result"
    assert posting.title == "Python Backend Developer - Example"
    assert posting.remote_type == "remote"
    assert {"python", "fastapi"} <= set(posting.required_skills)


@pytest.mark.parametrize(
    ("provider", "payload"),
    [
        (
            "google_custom_search",
            {
                "items": [
                    {
                        "title": "Backend Engineer Job",
                        "link": "https://www.stepstone.de/jobs/backend-engineer",
                        "snippet": "Python and Docker role.",
                    }
                ]
            },
        ),
        (
            "serpapi_google_jobs",
            {
                "jobs_results": [
                    {
                        "title": "Platform Engineer",
                        "company_name": "Acme AI",
                        "location": "Berlin, Germany",
                        "description": "Kubernetes and Python.",
                        "related_links": [
                            {"link": "https://www.indeed.com/viewjob?jk=123"}
                        ],
                    }
                ]
            },
        ),
    ],
)
def test_web_search_postings_normalize_supported_provider_payloads(
    provider: str,
    payload: dict[str, object],
) -> None:
    postings = _web_search_postings(provider, json.dumps(payload))

    assert len(postings) == 1
    assert postings[0] is not None
    assert postings[0].source_name == "web-search"
    assert postings[0].canonical_url

