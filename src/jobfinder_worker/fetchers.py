from __future__ import annotations

from collections.abc import Callable

from jobfinder_core.models import JobPosting
from jobfinder_core.sample_data import (
    build_company_careers_sample_jobs,
    build_greenhouse_sample_jobs,
    build_lever_sample_jobs,
)

Fetcher = Callable[[], list[JobPosting]]


def fetch_greenhouse_jobs() -> list[JobPosting]:
    return build_greenhouse_sample_jobs()


def fetch_lever_jobs() -> list[JobPosting]:
    return build_lever_sample_jobs()


def fetch_company_careers_jobs() -> list[JobPosting]:
    return build_company_careers_sample_jobs()


FETCHERS: dict[str, Fetcher] = {
    "greenhouse": fetch_greenhouse_jobs,
    "lever": fetch_lever_jobs,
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
