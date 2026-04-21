from __future__ import annotations

from jobfinder_core.models import CandidateProfile, JobPosting


def build_sample_profile() -> CandidateProfile:
    return CandidateProfile(
        full_name="Stella Example",
        target_titles=["Python Backend Developer", "Software Engineer"],
        preferred_locations=["berlin, germany"],
        remote_preferences=["remote", "hybrid"],
        must_have_skills=["python", "fastapi", "postgresql"],
        nice_to_have_skills=["docker", "playwright"],
        blacklisted_companies=["spam corp"],
    )


def build_greenhouse_sample_jobs() -> list[JobPosting]:
    return [
        JobPosting(
            source_name="greenhouse",
            external_job_id="gh-001",
            canonical_url="https://example.com/jobs/gh-001",
            company_name="Signal Stack",
            title="Python Backend Developer",
            location_raw="Berlin, Germany",
            location_normalized="berlin, germany",
            remote_type="hybrid",
            description_text="Build backend services with Python, FastAPI and PostgreSQL.",
            required_skills=["python", "fastapi", "postgresql", "docker"],
        )
    ]


def build_lever_sample_jobs() -> list[JobPosting]:
    return [
        JobPosting(
            source_name="lever",
            external_job_id="lv-001",
            canonical_url="https://example.com/jobs/lv-001",
            company_name="Signal Stack",
            title="Python Backend Developer",
            location_raw="Berlin, Germany",
            location_normalized="berlin, germany",
            remote_type="hybrid",
            description_text=(
                "Build backend services with Python, FastAPI and PostgreSQL "
                "for our platform."
            ),
            required_skills=["python", "fastapi", "postgresql", "docker"],
        )
    ]


def build_company_careers_sample_jobs() -> list[JobPosting]:
    return []


def build_sample_jobs() -> list[JobPosting]:
    return [
        *build_greenhouse_sample_jobs(),
        *build_lever_sample_jobs(),
        *build_company_careers_sample_jobs(),
    ]
