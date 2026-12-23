from __future__ import annotations

import hashlib
import json
import re
from collections.abc import Callable, Sequence
from dataclasses import dataclass
from html import unescape
from typing import Protocol
from urllib.parse import urlencode, urljoin, urlparse
from urllib.request import Request, urlopen

from jobfinder_api.config import settings
from jobfinder_core.models import JobPosting
from jobfinder_worker.mock_sites import (
    load_company_careers_jobs,
    load_greenhouse_jobs,
    load_lever_jobs,
    load_modern_platform_jobs,
    parse_company_careers_jobs,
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


@dataclass(frozen=True, slots=True)
class WebSearchResult:
    title: str
    url: str
    snippet: str
    source_name: str
    company_name: str | None = None
    location: str | None = None


class JobConnector(Protocol):
    metadata: ConnectorMetadata

    def fetch(self, request: FetchRequest | None = None) -> FetchResult:
        pass


Fetcher = Callable[[], list[JobPosting]]
HttpGet = Callable[[str], str]


SKILL_TERMS = (
    "python",
    "fastapi",
    "django",
    "flask",
    "sql",
    "postgresql",
    "mysql",
    "redis",
    "docker",
    "kubernetes",
    "aws",
    "gcp",
    "azure",
    "typescript",
    "javascript",
    "react",
    "node",
    "java",
    "spring",
    "go",
    "rust",
    "llm",
    "llmops",
    "machine learning",
    "data engineering",
)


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


class GreenhouseLiveConnector:
    def __init__(
        self,
        board_tokens: Sequence[str],
        *,
        http_get: HttpGet | None = None,
    ) -> None:
        self.board_tokens = tuple(board_tokens)
        self._http_get = http_get or _http_get
        self.metadata = ConnectorMetadata(
            source_name="greenhouse",
            connector_kind="live",
            rate_limit_per_minute=60,
            robots_policy="official_board_api",
            terms_policy="configured_company_boards_only",
            live=True,
            status="available" if self.board_tokens else "unconfigured",
            description="Live Greenhouse board API connector.",
        )

    def fetch(self, request: FetchRequest | None = None) -> FetchResult:
        postings: list[JobPosting] = []
        snapshots: list[SourceSnapshot] = []
        for token in self.board_tokens:
            board_token = token.strip().strip("/")
            if not board_token:
                continue
            url = f"https://boards-api.greenhouse.io/v1/boards/{board_token}/jobs?content=true"
            raw = self._http_get(url)
            snapshots.append(_snapshot("greenhouse", url, raw))
            payload = json.loads(raw)
            if not isinstance(payload, dict) or not isinstance(payload.get("jobs"), list):
                raise ValueError("Invalid Greenhouse response.")
            for job in payload.get("jobs", []):
                posting = _greenhouse_posting(board_token, job)
                if posting is not None:
                    postings.append(posting)
        return FetchResult(metadata=self.metadata, postings=postings, snapshots=snapshots)


class LeverLiveConnector:
    def __init__(
        self,
        site_names: Sequence[str],
        *,
        http_get: HttpGet | None = None,
    ) -> None:
        self.site_names = tuple(site_names)
        self._http_get = http_get or _http_get
        self.metadata = ConnectorMetadata(
            source_name="lever",
            connector_kind="live",
            rate_limit_per_minute=60,
            robots_policy="official_postings_api",
            terms_policy="configured_company_sites_only",
            live=True,
            status="available" if self.site_names else "unconfigured",
            description="Live Lever postings API connector.",
        )

    def fetch(self, request: FetchRequest | None = None) -> FetchResult:
        postings: list[JobPosting] = []
        snapshots: list[SourceSnapshot] = []
        for site in self.site_names:
            site_name = site.strip().strip("/")
            if not site_name:
                continue
            url = f"https://api.lever.co/v0/postings/{site_name}?mode=json"
            raw = self._http_get(url)
            snapshots.append(_snapshot("lever", url, raw))
            payload = json.loads(raw)
            if not isinstance(payload, list):
                raise ValueError("Invalid Lever response.")
            for job in payload:
                posting = _lever_posting(site_name, job)
                if posting is not None:
                    postings.append(posting)
        return FetchResult(metadata=self.metadata, postings=postings, snapshots=snapshots)


class CompanyCareersLiveConnector:
    def __init__(
        self,
        urls: Sequence[str],
        *,
        http_get: HttpGet | None = None,
    ) -> None:
        self.urls = tuple(urls)
        self._http_get = http_get or _http_get
        self.metadata = ConnectorMetadata(
            source_name="company-careers",
            connector_kind="live",
            rate_limit_per_minute=20,
            robots_policy="configured_pages_only",
            terms_policy="configured_company_pages_only",
            live=True,
            status="available" if self.urls else "unconfigured",
            description="Live configured company careers page connector.",
        )

    def fetch(self, request: FetchRequest | None = None) -> FetchResult:
        postings: list[JobPosting] = []
        snapshots: list[SourceSnapshot] = []
        for url in self.urls:
            raw = self._http_get(url)
            snapshots.append(_snapshot("company-careers", url, raw))
            parsed = parse_company_careers_jobs(raw)
            if parsed:
                postings.extend(parsed)
                continue
            postings.extend(_generic_company_careers_postings(url, raw, request))
        return FetchResult(metadata=self.metadata, postings=postings, snapshots=snapshots)


class WebSearchConnector:
    def __init__(
        self,
        provider: str,
        *,
        http_get: HttpGet | None = None,
        max_results: int = 10,
    ) -> None:
        self.provider = provider
        self._http_get = http_get or _web_search_http_get(provider)
        self._uses_custom_http = http_get is not None
        self.max_results = max(1, min(max_results, 20))
        self.metadata = ConnectorMetadata(
            source_name="web-search",
            connector_kind=f"search_api:{provider}",
            rate_limit_per_minute=30,
            robots_policy="search_api_result_metadata_only",
            terms_policy="configured_search_api_only",
            live=True,
            status="available" if _web_search_configured(provider) else "unconfigured",
            description=(
                "Web search API connector that imports result URLs and snippets as leads."
            ),
        )

    def fetch(self, request: FetchRequest | None = None) -> FetchResult:
        query = _build_web_search_query(request)
        raw, search_results = fetch_web_search_results(
            self.provider,
            query,
            self.max_results,
            http_get=self._http_get,
            require_config=not self._uses_custom_http,
            include_raw=True,
        )
        snapshots = [_snapshot("web-search", f"search:{self.provider}:{query}", raw)]
        postings = [
            posting
            for posting in _web_search_postings_from_results(self.provider, search_results)
            if posting is not None
        ]
        return FetchResult(
            metadata=self.metadata,
            postings=postings[: self.max_results],
            snapshots=snapshots,
        )


def fetch_board(name: str) -> list[JobPosting]:
    from jobfinder_worker.public_boards import board_url, fetch_public_board

    provider, _, slug = name.partition(":")
    board_url(provider, slug)
    if provider not in {"greenhouse", "lever"}:
        return fetch_public_board(provider, slug)
    connector = GreenhouseLiveConnector if provider == "greenhouse" else LeverLiveConnector
    return connector([slug]).fetch().postings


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


def _csv(value: str) -> list[str]:
    return [item.strip() for item in value.split(",") if item.strip()]


def _http_get(url: str) -> str:
    request = Request(
        url,
        headers={
            "Accept": "application/json,text/html;q=0.9,*/*;q=0.8",
            "User-Agent": settings.connector_user_agent,
        },
    )
    with urlopen(request, timeout=settings.connector_http_timeout_seconds) as response:
        content_type = response.headers.get_content_charset() or "utf-8"
        return response.read().decode(content_type, errors="replace")


def _http_get_json_api(url: str, headers: dict[str, str] | None = None) -> str:
    request = Request(
        url,
        headers={
            "Accept": "application/json",
            "User-Agent": settings.connector_user_agent,
            **(headers or {}),
        },
    )
    with urlopen(request, timeout=settings.connector_http_timeout_seconds) as response:
        content_type = response.headers.get_content_charset() or "utf-8"
        return response.read().decode(content_type, errors="replace")


def _snapshot(source_name: str, url: str, content: str) -> SourceSnapshot:
    return SourceSnapshot(
        source_name=source_name,
        source_url=url,
        content_hash=hashlib.sha256(content.encode("utf-8")).hexdigest(),
    )


def _strip_html(value: object) -> str:
    if value is None:
        return ""
    text = unescape(str(value))
    text = re.sub(r"(?is)<script.*?</script>|<style.*?</style>", " ", text)
    text = re.sub(r"(?s)<[^>]+>", " ", text)
    return " ".join(unescape(text).split())


def _infer_remote_type(*values: object) -> str:
    text = " ".join(str(value or "") for value in values).lower()
    if "hybrid" in text:
        return "hybrid"
    if "remote" in text or "work from home" in text:
        return "remote"
    if "onsite" in text or "on-site" in text or "office" in text:
        return "onsite"
    return "unknown"


def _extract_skills(text: str) -> list[str]:
    normalized = text.lower()
    return [term for term in SKILL_TERMS if re.search(rf"\b{re.escape(term)}\b", normalized)]


def _normalize_location(value: object) -> str:
    return " ".join(str(value or "").lower().split())


def _build_web_search_query(request: FetchRequest | None) -> str:
    title = " ".join(request.target_titles if request else ()).strip() or "software engineer"
    location = " ".join(request.locations if request else ()).strip()
    remote_preferences = {item.lower() for item in request.remote_preferences} if request else set()
    remote = "remote" if "remote" in remote_preferences else ""
    platform_sites = (
        "site:linkedin.com/jobs OR site:xing.com/jobs OR site:stepstone.de/jobs "
        "OR site:indeed.com/jobs"
    )
    parts = [title, location, remote, platform_sites]
    return " ".join(part for part in parts if part)


def _web_search_configured(provider: str) -> bool:
    if provider == "brave":
        return bool(settings.brave_search_api_key)
    if provider == "google_custom_search":
        return bool(
            settings.google_custom_search_api_key and settings.google_custom_search_engine_id
        )
    if provider == "serpapi_google_jobs":
        return bool(settings.serpapi_api_key)
    return False


def is_web_search_configured(provider: str) -> bool:
    return _web_search_configured(provider)


def fetch_web_search_results(
    provider: str,
    query: str,
    max_results: int,
    *,
    http_get: HttpGet | None = None,
    require_config: bool = True,
    include_raw: bool = False,
) -> list[WebSearchResult] | tuple[str, list[WebSearchResult]]:
    bounded_max_results = max(1, min(max_results, 20))
    effective_http_get = http_get or _web_search_http_get(provider)
    raw = effective_http_get(
        _web_search_url(
            provider,
            query,
            bounded_max_results,
            require_config=require_config,
        )
    )
    results = _web_search_results(provider, raw)[:bounded_max_results]
    if include_raw:
        return raw, results
    return results


def _web_search_url(
    provider: str,
    query: str,
    max_results: int,
    *,
    require_config: bool = True,
) -> str:
    if provider == "brave":
        if require_config and not settings.brave_search_api_key:
            msg = "Brave Search API key is not configured."
            raise ValueError(msg)
        params = urlencode({"q": query, "count": max_results})
        return f"brave://search?{params}"
    if provider == "google_custom_search":
        if require_config and (
            not settings.google_custom_search_api_key or not settings.google_custom_search_engine_id
        ):
            msg = "Google Custom Search API key and engine id are not configured."
            raise ValueError(msg)
        params = urlencode(
            {
                "key": settings.google_custom_search_api_key,
                "cx": settings.google_custom_search_engine_id,
                "q": query,
                "num": min(max_results, 10),
            }
        )
        return f"https://www.googleapis.com/customsearch/v1?{params}"
    if provider == "serpapi_google_jobs":
        if require_config and not settings.serpapi_api_key:
            msg = "SerpApi API key is not configured."
            raise ValueError(msg)
        params = urlencode(
            {
                "engine": "google_jobs",
                "api_key": settings.serpapi_api_key,
                "q": query,
            }
        )
        return f"https://serpapi.com/search.json?{params}"
    msg = f"Unsupported web search provider '{provider}'."
    raise ValueError(msg)


def _web_search_http_get(provider: str) -> HttpGet:
    if provider != "brave":
        return _http_get

    def _get(url: str) -> str:
        parsed = urlparse(url)
        if parsed.scheme != "brave":
            return _http_get(url)
        api_url = f"https://api.search.brave.com/res/v1/web/search?{parsed.query}"
        return _http_get_json_api(
            api_url,
            headers={"X-Subscription-Token": settings.brave_search_api_key},
        )

    return _get


def _web_search_postings(provider: str, raw: str) -> list[JobPosting | None]:
    return _web_search_postings_from_results(provider, _web_search_results(provider, raw))


def _web_search_results(provider: str, raw: str) -> list[WebSearchResult]:
    payload = json.loads(raw)
    if provider == "brave":
        results = payload.get("web", {}).get("results", [])
        normalized: list[WebSearchResult] = []
        for item in results:
            if not isinstance(item, dict):
                continue
            result = _web_search_result(
                source_name=provider,
                title=item.get("title"),
                url=item.get("url"),
                snippet=item.get("description"),
            )
            if result is not None:
                normalized.append(result)
        return normalized
    if provider == "google_custom_search":
        normalized = []
        for item in payload.get("items", []):
            if not isinstance(item, dict):
                continue
            result = _web_search_result(
                source_name=provider,
                title=item.get("title"),
                url=item.get("link"),
                snippet=item.get("snippet"),
            )
            if result is not None:
                normalized.append(result)
        return normalized
    if provider == "serpapi_google_jobs":
        normalized = []
        for item in payload.get("jobs_results", []):
            if not isinstance(item, dict):
                continue
            result = _web_search_result(
                source_name=provider,
                title=item.get("title"),
                url=item.get("related_links", [{}])[0].get("link")
                if isinstance(item.get("related_links"), list)
                else item.get("share_link"),
                snippet=item.get("description"),
                company=item.get("company_name"),
                location=item.get("location"),
            )
            if result is not None:
                normalized.append(result)
        return normalized
    return []


def _web_search_postings_from_results(
    provider: str,
    results: list[WebSearchResult],
) -> list[JobPosting | None]:
    return [
        _web_result_posting(
            provider,
            title=result.title,
            url=result.url,
            snippet=result.snippet,
            company=result.company_name,
            location=result.location,
        )
        for result in results
    ]


def _web_search_result(
    *,
    source_name: str,
    title: object,
    url: object,
    snippet: object,
    company: object | None = None,
    location: object | None = None,
) -> WebSearchResult | None:
    title_text = _strip_html(title)
    result_url = str(url or "").strip()
    if not title_text or not result_url:
        return None
    return WebSearchResult(
        title=title_text,
        url=result_url,
        snippet=_strip_html(snippet) or title_text,
        source_name=source_name,
        company_name=_strip_html(company) or None,
        location=_strip_html(location) or None,
    )


def _web_result_posting(
    provider: str,
    *,
    title: object,
    url: object,
    snippet: object,
    company: object | None = None,
    location: object | None = None,
) -> JobPosting | None:
    title_text = _strip_html(title)
    canonical_url = str(url or "").strip()
    if not title_text or not canonical_url:
        return None
    snippet_text = _strip_html(snippet) or title_text
    host = urlparse(canonical_url).netloc.replace("www.", "")
    company_name = _strip_html(company) or _company_from_host(host)
    location_raw = _strip_html(location) or "Unknown"
    external_id = hashlib.sha1(canonical_url.encode("utf-8")).hexdigest()[:16]
    location_normalized = _normalize_location(location_raw) if location_raw != "Unknown" else None
    return JobPosting(
        source_name="web-search",
        external_job_id=f"{provider}-{external_id}",
        canonical_url=canonical_url,
        company_name=company_name,
        title=title_text,
        location_raw=location_raw,
        location_normalized=location_normalized,
        remote_type=_infer_remote_type(title_text, snippet_text, location_raw),
        description_text=snippet_text,
        required_skills=_extract_skills(f"{title_text} {snippet_text}"),
    )


def _company_from_host(host: str) -> str:
    if "linkedin." in host:
        return "LinkedIn result"
    if "xing." in host:
        return "XING result"
    if "stepstone." in host:
        return "StepStone result"
    if "indeed." in host:
        return "Indeed result"
    return host or "Web search result"


def _greenhouse_posting(board_token: str, job: object) -> JobPosting | None:
    if not isinstance(job, dict):
        return None
    job_id = str(job.get("id") or job.get("internal_job_id") or "").strip()
    title = str(job.get("title") or "").strip()
    canonical_url = str(job.get("absolute_url") or "").strip()
    if not job_id or not title or not canonical_url:
        return None
    location = job.get("location") if isinstance(job.get("location"), dict) else {}
    location_raw = str(location.get("name") or "Unknown").strip()
    description = _strip_html(job.get("content"))
    return JobPosting(
        source_name="greenhouse",
        external_job_id=f"{board_token}-{job_id}",
        canonical_url=canonical_url,
        company_name=board_token,
        title=title,
        location_raw=location_raw,
        location_normalized=_normalize_location(location_raw),
        remote_type=_infer_remote_type(title, location_raw, description),
        description_text=description or title,
        required_skills=_extract_skills(description),
    )


def _lever_posting(site_name: str, job: object) -> JobPosting | None:
    if not isinstance(job, dict):
        return None
    job_id = str(job.get("id") or "").strip()
    title = str(job.get("text") or "").strip()
    canonical_url = str(job.get("hostedUrl") or job.get("applyUrl") or "").strip()
    if not job_id or not title or not canonical_url:
        return None
    categories = job.get("categories") if isinstance(job.get("categories"), dict) else {}
    location_raw = str(categories.get("location") or "Unknown").strip()
    description_parts = [
        job.get("openingPlain"),
        job.get("descriptionPlain"),
        job.get("description"),
        job.get("additionalPlain"),
    ]
    if isinstance(job.get("lists"), list):
        description_parts.extend(
            item.get("content", "") for item in job.get("lists", []) if isinstance(item, dict)
        )
    description = _strip_html("\n".join(str(value or "") for value in description_parts))
    return JobPosting(
        source_name="lever",
        external_job_id=f"{site_name}-{job_id}",
        canonical_url=canonical_url,
        company_name=site_name,
        title=title,
        location_raw=location_raw,
        location_normalized=_normalize_location(location_raw),
        remote_type=_infer_remote_type(
            title,
            location_raw,
            categories.get("commitment"),
            job.get("workplaceType"),
            description,
        ),
        description_text=description or title,
        required_skills=_extract_skills(description),
    )


def _generic_company_careers_postings(
    page_url: str,
    html: str,
    request: FetchRequest | None,
) -> list[JobPosting]:
    links = re.findall(r'(?is)<a[^>]+href=["\']([^"\']+)["\'][^>]*>(.*?)</a>', html)
    target_terms = [term.lower() for term in request.target_titles] if request else []
    postings: list[JobPosting] = []
    company_name = urlparse(page_url).netloc.replace("www.", "") or "company-careers"
    for href, label_html in links:
        title = _strip_html(label_html)
        if not title or len(title) > 120:
            continue
        href_lower = href.lower()
        title_lower = title.lower()
        looks_like_job = any(
            token in href_lower for token in ("job", "career", "opening", "position")
        )
        matches_target = not target_terms or any(term in title_lower for term in target_terms)
        if not looks_like_job and not matches_target:
            continue
        canonical_url = urljoin(page_url, href)
        external_id = hashlib.sha1(canonical_url.encode("utf-8")).hexdigest()[:16]
        postings.append(
            JobPosting(
                source_name="company-careers",
                external_job_id=f"{company_name}-{external_id}",
                canonical_url=canonical_url,
                company_name=company_name,
                title=title,
                location_raw="Unknown",
                location_normalized=None,
                remote_type=_infer_remote_type(title),
                description_text=title,
                required_skills=_extract_skills(title),
            )
        )
    return postings


def _fixture_connector(source_name: str, fetcher: Fetcher) -> FixtureConnector:
    return FixtureConnector(
        ConnectorMetadata(source_name=source_name, connector_kind="fixture"),
        fetcher,
    )


def build_connectors() -> dict[str, JobConnector]:
    connectors: dict[str, JobConnector] = {
        source_name: _fixture_connector(source_name, fetcher)
        for source_name, fetcher in FETCHERS.items()
    }
    if settings.web_search_enabled:
        provider = settings.web_search_provider
        connectors["web-search"] = WebSearchConnector(
            provider,
            http_get=_web_search_http_get(provider),
            max_results=settings.web_search_max_results,
        )

    if not settings.live_connectors_enabled:
        return connectors

    greenhouse_tokens = _csv(settings.greenhouse_board_tokens)
    lever_sites = _csv(settings.lever_site_names)
    career_urls = _csv(settings.company_careers_urls)
    if greenhouse_tokens:
        connectors["greenhouse"] = GreenhouseLiveConnector(greenhouse_tokens)
    if lever_sites:
        connectors["lever"] = LeverLiveConnector(lever_sites)
    if career_urls:
        connectors["company-careers"] = CompanyCareersLiveConnector(career_urls)
    return connectors


CONNECTORS: dict[str, JobConnector] = build_connectors()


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


def fetch_jobs_for_source(
    source_name: str,
    request: FetchRequest | None = None,
) -> list[JobPosting]:
    return fetch_connector_result(source_name, request=request).postings
