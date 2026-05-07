from __future__ import annotations

from collections.abc import Callable, Sequence
from dataclasses import dataclass
from typing import Protocol

from jobfinder_core.models import JobPosting
from jobfinder_worker.mock_sites import (
    load_company_careers_jobs,
    load_greenhouse_jobs,
    load_lever_jobs,
    load_modern_platform_jobs,
)


@dataclass(frozen=True, slots=True)
class ConnectorMetadata:
    source_name: str
    connector_kind: str
    rate_limit_per_minute: int | None = None
    robots_policy: str = "not_applicable"
    terms_policy: str = "fixture_or_internal_source"
    live: bool = False
    status: str = "available"
    description: str = "Local deterministic fixture source."


@dataclass(frozen=True, slots=True)
class FetchRequest:
    target_titles: Sequence[str] = ()
    locations: Sequence[str] = ()
    remote_preferences: Sequence[str] = ()


@dataclass(frozen=True, slots=True)
class SourceSnapshot:
    source_name: str
    source_url: str
    content_hash: str | None = None
    fetched_at_iso: str | None = None


@dataclass(frozen=True, slots=True)
class FetchResult:
    metadata: ConnectorMetadata
    postings: list[JobPosting]
    snapshots: list[SourceSnapshot]


class JobConnector(Protocol):
    metadata: ConnectorMetadata

    def fetch(self, request: FetchRequest | None = None) -> FetchResult:
        pass


Fetcher = Callable[[], list[JobPosting]]


class FixtureConnector:
    def __init__(self, metadata: ConnectorMetadata, fetcher: Fetcher) -> None:
        self.metadata = metadata
        self._fetcher = fetcher

    def fetch(self, request: FetchRequest | None = None) -> FetchResult:
        postings = self._fetcher()
        snapshots = [
            SourceSnapshot(
                source_name=self.metadata.source_name,
                source_url=str(posting.canonical_url),
            )
            for posting in postings
        ]
        return FetchResult(metadata=self.metadata, postings=postings, snapshots=snapshots)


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

CONNECTORS: dict[str, JobConnector] = {
    source_name: FixtureConnector(
        ConnectorMetadata(source_name=source_name, connector_kind="fixture"),
        fetcher,
    )
    for source_name, fetcher in FETCHERS.items()
}


def list_connector_metadata() -> list[ConnectorMetadata]:
    return [connector.metadata for connector in CONNECTORS.values()]


def get_fetcher(source_name: str) -> Fetcher:
    try:
        return FETCHERS[source_name]
    except KeyError as exc:
        msg = f"Unsupported source '{source_name}'."
        raise ValueError(msg) from exc


def get_connector(source_name: str) -> JobConnector:
    try:
        return CONNECTORS[source_name]
    except KeyError as exc:
        msg = f"Unsupported source '{source_name}'."
        raise ValueError(msg) from exc


def fetch_connector_result(
    source_name: str,
    request: FetchRequest | None = None,
) -> FetchResult:
    return get_connector(source_name).fetch(request)


def fetch_jobs_for_source(source_name: str) -> list[JobPosting]:
    return fetch_connector_result(source_name).postings
