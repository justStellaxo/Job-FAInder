from jobfinder_core.dedupe import deduplicate_postings
from jobfinder_core.models import JobPosting


def build_job(**overrides: object) -> JobPosting:
    payload = {
        "source_name": "greenhouse",
        "external_job_id": "gh-1",
        "canonical_url": "https://example.com/jobs/gh-1",
        "company_name": "Acme",
        "title": "Python Backend Developer",
        "location_raw": "Berlin, Germany",
        "location_normalized": "berlin, germany",
        "remote_type": "hybrid",
        "description_text": "Build backend services with Python and FastAPI.",
        "required_skills": ["python", "fastapi"],
    }
    payload.update(overrides)
    return JobPosting(**payload)


def test_deduplicate_postings_handles_exact_duplicates() -> None:
    first = build_job()
    second = build_job(canonical_url="https://example.com/jobs/gh-1-duplicate")

    result = deduplicate_postings([first, second])

    assert len(result.unique_postings) == 1
    assert len(result.duplicate_groups) == 1
    assert result.duplicate_groups[0].canonical_job_id == "gh-1"


def test_deduplicate_postings_handles_fuzzy_duplicates() -> None:
    first = build_job()
    second = build_job(
        source_name="lever",
        external_job_id="lv-1",
        canonical_url="https://example.com/jobs/lv-1",
        description_text="Build backend services with Python and FastAPI for our platform.",
    )

    result = deduplicate_postings([first, second])

    assert len(result.unique_postings) == 1
    assert len(result.duplicate_groups) == 1
    assert result.duplicate_groups[0].duplicate_job_ids == ["lv-1"]


def test_deduplicate_postings_keeps_distinct_jobs() -> None:
    first = build_job()
    second = build_job(
        source_name="lever",
        external_job_id="lv-2",
        canonical_url="https://example.com/jobs/lv-2",
        title="Frontend Engineer",
        description_text="Build React applications.",
    )

    result = deduplicate_postings([first, second])

    assert len(result.unique_postings) == 2
    assert result.duplicate_groups == []

