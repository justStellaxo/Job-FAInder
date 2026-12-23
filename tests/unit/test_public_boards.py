import json
from types import SimpleNamespace

import pytest

from jobfinder_worker import public_boards as feeds
from jobfinder_worker.application_browser import application_url


@pytest.mark.parametrize(
    ("provider", "field"),
    [
        ("ashby", "jobs"),
        ("arbeitnow", "data"),
        ("smartrecruiters", "content"),
        ("workable", "jobs"),
        ("recruitee", "offers"),
        ("jobicy", "jobs"),
        ("himalayas", "jobs"),
        ("remotive", "jobs"),
        ("remoteok", None),
    ],
)
def test_board_formats(provider, field):
    row = {
        "id": 15,
        "title": "Developer",
        "url": "https://example.org/jobs/15",
        "description": "<b>JavaScript</b> and Python",
        "companyName": "Example",
    }
    rows = [row, {**row, "isListed": False}, {}, {**row, "expiryDate": "2020-01-01"}]
    payload = {field: rows} if field else [{"legal": "Notice"}, *rows]
    (job,) = feeds.parse_board(provider, "latest", json.dumps(payload))
    assert job.external_job_id == "latest-15"
    assert job.source_name == provider
    assert job.required_skills == ["python", "javascript"]
    assert str(job.canonical_url).startswith("https://")


def test_xml_boards():
    xml = """<workzag-jobs><position><id>42</id><name>Developer</name>
        <office>Berlin</office><value>Python</value></position></workzag-jobs>"""
    (job,) = feeds.parse_board("personio", "example", xml)
    assert str(job.canonical_url) == "https://example.jobs.personio.de/job/42"
    rss = """<rss xmlns:tt="urn:tt"><channel><title>Example</title>
        <item><title>Foo: Developer</title><link>https://example.org/jobs/42</link>
        <tt:location><tt:city>Berlin</tt:city></tt:location></item></channel></rss>"""
    (job,) = feeds.parse_board("teamtailor", "example", rss)
    assert job.company_name == "Example" and job.location_raw == "Berlin"
    (job,) = feeds.parse_board("wwr", "latest", rss)
    assert job.title == "Developer" and job.company_name == "Foo"
    with pytest.raises(ValueError):
        feeds.parse_board("wwr", "latest", "<!DOCTYPE rss>" + rss)


def test_public_board_cache_and_allowlist(monkeypatch):
    calls = []
    monkeypatch.setattr(feeds, "_feeds", {})
    monkeypatch.setattr(feeds, "_read", lambda url: calls.append(url) or '{"data":[]}')
    for provider, slug in [("unknown", "id"), ("arbeitnow", "other"), ("personio", "../")]:
        with pytest.raises(ValueError):
            feeds.board_url(provider, slug)
    for _ in range(2):
        assert feeds.fetch_public_board("arbeitnow", "latest") == []
    assert calls == ["https://www.arbeitnow.com/api/job-board-api"]


def test_only_direct_matching_saved_board_forms_are_eligible():
    source = SimpleNamespace(source_name="greenhouse:example", status="completed")
    job = SimpleNamespace(
        source_name="greenhouse",
        external_job_id="example-123",
        search_run=SimpleNamespace(sources=[source]),
        canonical_url="https://job-boards.greenhouse.io/example/jobs/123?ref=board",
    )
    assert application_url(job) == job.canonical_url.split("?")[0]
    for url in [
        "https://job-boards.greenhouse.io.example.org/example/jobs/123",
        "https://job-boards.greenhouse.io/other/jobs/123",
        "https://job-boards.greenhouse.io/example/jobs/456",
        "https://job-boards.greenhouse.io@example.org/example/jobs/123",
    ]:
        job.canonical_url = url
        assert application_url(job) is None
    key = "11111111-2222-3333-4444-555555555555"
    job.external_job_id = f"example-{key}"
    for provider, host, suffix in [
        ("lever", "jobs.lever.co", "/apply"),
        ("ashby", "jobs.ashbyhq.com", "/application"),
    ]:
        job.source_name = source.source_name = provider
        job.canonical_url = f"https://{host}/example/{key}"
        assert application_url(job) is None
        source.source_name = f"{provider}:example"
        assert application_url(job) == job.canonical_url + suffix
