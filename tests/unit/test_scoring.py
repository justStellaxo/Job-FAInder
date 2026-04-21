from jobfinder_core.models import CandidateProfile, JobPosting
from jobfinder_core.scoring import score_job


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
        "description_text": "FastAPI and PostgreSQL backend role",
        "required_skills": ["python", "fastapi", "postgresql", "docker"],
    }
    payload.update(overrides)
    return JobPosting(**payload)


def build_profile(**overrides: object) -> CandidateProfile:
    payload = {
        "full_name": "Stella",
        "target_titles": ["Python Backend Developer"],
        "preferred_locations": ["berlin, germany"],
        "remote_preferences": ["remote", "hybrid"],
        "must_have_skills": ["python", "fastapi", "postgresql"],
        "nice_to_have_skills": ["docker"],
        "blacklisted_companies": [],
    }
    payload.update(overrides)
    return CandidateProfile(**payload)


def test_score_job_returns_high_fit_for_strong_match() -> None:
    result = score_job(build_job(), build_profile())

    assert result.final_score >= 75.0
    assert result.fit_band == "high"
    assert result.missing_skills == []
    assert "python" in result.matching_skills


def test_score_job_drops_score_when_must_have_skills_are_missing() -> None:
    result = score_job(
        build_job(required_skills=["python"]),
        build_profile(),
    )

    assert result.final_score < 75.0
    assert set(result.missing_skills) == {"fastapi", "postgresql"}


def test_score_job_blocks_blacklisted_company() -> None:
    result = score_job(
        build_job(company_name="Spam Corp"),
        build_profile(blacklisted_companies=["spam corp"]),
    )

    assert result.final_score == 0.0
    assert result.fit_band == "low"
    assert result.reasons == ["Company is blacklisted."]

