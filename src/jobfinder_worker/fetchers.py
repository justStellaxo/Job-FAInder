from __future__ import annotations

from collections.abc import Callable

from jobfinder_core.models import JobPosting
from jobfinder_worker.mock_sites import (
    load_company_careers_jobs,
    load_greenhouse_jobs,
    load_lever_jobs,
    load_modern_platform_jobs,
)

Fetcher = Callable[[], list[JobPosting]]


def fetch_greenhouse_jobs() -> list[JobPosting]:
    return load_greenhouse_jobs()


def fetch_lever_jobs() -> list[JobPosting]:
    return load_lever_jobs()


def fetch_company_careers_jobs() -> list[JobPosting]:
    return load_company_careers_jobs()


def fetch_modern_platform_jobs() -> list[JobPosting]:
    return load_modern_platform_jobs()


FETCHERS: dict[str, Fetcher] = {
    "greenhouse": fetch_greenhouse_jobs,
    "lever": fetch_lever_jobs,
    "modern-platform": fetch_modern_platform_jobs,
    "company-careers": fetch_company_careers_jobs,
}


def get_fetcher(source_name: str) -> Fetcher:
    try:
        return FETCHERS[source_name]
    except KeyError as exc:
        msg = f"Unsupported source '{source_name}'."
        raise ValueError(msg) from exc


def fetch_jobs_for_source(source_name: str) -> list[JobPosting]:
    return get_fetcher(source_name)()
