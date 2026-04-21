from pathlib import Path

from jobfinder_worker.mock_sites import (
    load_company_careers_jobs,
    load_greenhouse_jobs,
    load_lever_jobs,
    parse_greenhouse_jobs,
    parse_lever_jobs,
)

FIXTURE_DIR = Path(__file__).resolve().parents[1] / "fixtures" / "mock_sites"


def read_fixture(name: str) -> str:
    return (FIXTURE_DIR / name).read_text(encoding="utf-8")


def test_load_greenhouse_jobs_from_fixture() -> None:
    jobs = load_greenhouse_jobs()

    assert len(jobs) == 1
    job = jobs[0]
    assert job.source_name == "greenhouse"
    assert job.external_job_id == "gh-001"
    assert str(job.canonical_url) == "https://example.com/jobs/gh-001"
    assert job.company_name == "Signal Stack"
    assert job.title == "Python Backend Developer"
    assert job.location_raw == "Berlin, Germany"
    assert job.location_normalized == "berlin, germany"
    assert job.remote_type == "hybrid"
    assert "python" in job.required_skills


def test_load_lever_jobs_from_fixture() -> None:
    jobs = load_lever_jobs()

    assert len(jobs) == 1
    job = jobs[0]
    assert job.source_name == "lever"
    assert job.external_job_id == "lv-001"
    assert str(job.canonical_url) == "https://example.com/jobs/lv-001"
    assert job.company_name == "Signal Stack"
    assert job.title == "Python Backend Developer"
    assert job.location_raw == "Berlin, Germany"
    assert job.remote_type == "hybrid"
    assert set(job.required_skills) == {"python", "fastapi", "postgresql", "docker"}


def test_load_company_careers_jobs_handles_empty_listing() -> None:
    assert load_company_careers_jobs() == []


def test_parse_greenhouse_jobs_is_tolerant_to_small_markup_changes() -> None:
    html = read_fixture("greenhouse.html")
    html = html.replace("article", "div")
    html = html.replace('class="job-title"', 'class="title"')
    html = html.replace("data-url=\"https://example.com/jobs/gh-001\"", "")
    html = html.replace("Hybrid", "hybrid")
    jobs = parse_greenhouse_jobs(html)

    assert len(jobs) == 1
    assert jobs[0].external_job_id == "gh-001"
    assert jobs[0].title == "Python Backend Developer"
    assert jobs[0].remote_type == "hybrid"


def test_parse_lever_jobs_is_tolerant_to_small_markup_changes() -> None:
    html = read_fixture("lever.html")
    html = html.replace('class="posting-card"', 'class="posting-card promoted"')
    html = html.replace("Python Backend Developer", "Python Backend Developer ")
    html = html.replace("data-url=\"https://example.com/jobs/lv-001\"", "")
    html = html.replace("Hybrid", "Remote")
    jobs = parse_lever_jobs(html)

    assert len(jobs) == 1
    assert jobs[0].external_job_id == "lv-001"
    assert jobs[0].remote_type == "remote"
    assert jobs[0].company_name == "Signal Stack"
