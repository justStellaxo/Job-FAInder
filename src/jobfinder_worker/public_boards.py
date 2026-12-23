"""Public employer feeds and recent job listings, for a personal workspace."""

from __future__ import annotations

import json
import re
import time
from dataclasses import dataclass
from datetime import UTC, datetime
from threading import Lock
from urllib.parse import urlsplit
from xml.etree.ElementTree import ParseError

import httpx
from defusedxml.ElementTree import fromstring

from jobfinder_api.config import settings
from jobfinder_core.models import JobPosting


@dataclass(frozen=True)
class Provider:
    label: str
    example: str
    hint: str
    url: str = ""
    feed: bool = False


PROVIDERS = {
    "greenhouse": Provider("Greenhouse", "hellofresh", "job-boards.greenhouse.io/ID"),
    "lever": Provider("Lever", "palantir", "jobs.lever.co/ID"),
    "ashby": Provider(
        "Ashby",
        "Linear",
        "jobs.ashbyhq.com/ID",
        "https://api.ashbyhq.com/posting-api/job-board/{id}",
    ),
    "smartrecruiters": Provider(
        "SmartRecruiters",
        "BoschGroup",
        "careers.smartrecruiters.com/ID · first 100 summaries",
        "https://api.smartrecruiters.com/v1/companies/{id}/postings?limit=100",
    ),
    "personio": Provider(
        "Personio",
        "personio",
        "ID.jobs.personio.de · requires public XML",
        "https://{id}.jobs.personio.de/xml",
    ),
    "recruitee": Provider(
        "Recruitee",
        "helloprint",
        "ID.recruitee.com · public offers only",
        "https://{id}.recruitee.com/api/offers/",
    ),
    "workable": Provider(
        "Workable",
        "huggingface",
        "apply.workable.com/ID",
        "https://apply.workable.com/api/v1/widget/accounts/{id}?details=true",
    ),
    "teamtailor": Provider(
        "Teamtailor",
        "career",
        "ID.teamtailor.com · public RSS",
        "https://{id}.teamtailor.com/jobs.rss",
    ),
    "arbeitnow": Provider(
        "Arbeitnow",
        "latest",
        "Europe and Germany · first page",
        "https://www.arbeitnow.com/api/job-board-api",
        True,
    ),
    "jobicy": Provider(
        "Jobicy",
        "latest",
        "Remote jobs · up to 100 recent listings",
        "https://jobicy.com/api/jobs?count=100",
        True,
    ),
    "remoteok": Provider(
        "Remote OK",
        "latest",
        "Remote jobs · latest public feed",
        "https://remoteok.com/api",
        True,
    ),
    "remotive": Provider(
        "Remotive",
        "latest",
        "Remote jobs · delayed by 24 hours, refreshed every 6 hours",
        "https://remotive.com/api/remote-jobs?limit=50",
        True,
    ),
    "wwr": Provider(
        "We Work Remotely",
        "latest",
        "Remote jobs · latest RSS listings",
        "https://weworkremotely.com/remote-jobs.rss",
        True,
    ),
    "himalayas": Provider(
        "Himalayas",
        "latest",
        "Remote jobs · latest 20 openings",
        "https://himalayas.app/jobs/api?limit=20",
        True,
    ),
}


def board_url(provider: str, slug: str) -> str:
    spec = PROVIDERS.get(provider)
    if not spec or not re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9_-]{0,49}", slug):
        raise ValueError("Invalid board ID.")
    if spec.feed and slug != "latest":
        raise ValueError("Use latest for public feeds.")
    if provider in {"teamtailor", "personio", "recruitee"} and "_" in slug:
        raise ValueError("Invalid employer subdomain.")
    return spec.url.format(id=slug)


def _read(url: str) -> str:
    with httpx.stream(
        "GET",
        url,
        timeout=settings.connector_http_timeout_seconds,
        follow_redirects=False,
        headers={"User-Agent": settings.connector_user_agent},
    ) as response:
        response.raise_for_status()
        payload = bytearray()
        for chunk in response.iter_bytes():
            payload.extend(chunk)
            if len(payload) > 20_000_000:
                raise ValueError("Board response too large.")
        return payload.decode("utf-8-sig")


# Only fixed public feeds are cached. Keep user data and API keys out of this cache.
_feeds: dict[str, tuple[float, str]] = {}
_locks = {key: Lock() for key, spec in PROVIDERS.items() if spec.feed}


def fetch_public_board(provider: str, slug: str) -> list[JobPosting]:
    url = board_url(provider, slug)
    if not PROVIDERS[provider].feed:
        return parse_board(provider, slug, _read(url))
    with _locks[provider]:
        expires, raw = _feeds.get(provider, (0, ""))
        if expires <= time.monotonic():
            raw = _read(url)
            jobs = parse_board(provider, slug, raw)
            ttl = 21600 if provider == "remotive" else 3600
            _feeds[provider] = (time.monotonic() + ttl, raw)
            return jobs
        return parse_board(provider, slug, raw)


def _xml_rows(provider: str, slug: str, raw: str):
    try:
        root = fromstring(raw, forbid_dtd=True)
    except ParseError as exc:
        raise ValueError("Invalid XML feed.") from exc
    if provider == "personio" and root.tag == "workzag-jobs":
        for job in root.findall("position"):
            key = job.findtext("id")
            yield {
                "id": key,
                "company": job.findtext("subcompany") or slug,
                "title": job.findtext("name"),
                "location": ", ".join(i.text for i in job.iter("office") if i.text),
                "url": f"https://{slug}.jobs.personio.de/job/{key}",
                "description": " ".join(i.text for i in job.iter("value") if i.text),
            }
    elif provider != "personio" and root.find("channel") is not None:
        for item in root.findall("./channel/item"):
            title = item.findtext("title") or ""
            company = root.findtext("channel/title") or slug
            if provider == "wwr":
                company, _, title = title.partition(": ")
                if not title:
                    title, company = company, "See posting"
            yield {
                "id": item.findtext("guid") or item.findtext("link"),
                "title": title,
                "company": company,
                "url": item.findtext("link"),
                "description": item.findtext("description"),
                "location": item.findtext("region")
                or ", ".join(
                    i.findtext("{*}city") or i.findtext("{*}name") or (i.text or "").strip()
                    for i in item.findall(".//{*}location")
                ),
                "workplaceType": item.findtext("remoteStatus"),
            }
    else:
        raise ValueError("Unexpected XML feed.")


def _locations(row):
    locations = row.get("locations") or []
    return "; ".join(
        ", ".join(str(place[k]) for k in ("city", "country") if place.get(k))
        for place in locations
        if isinstance(place, dict) and not place.get("hidden")
    )


def _posting(provider, slug, row, employer):
    from jobfinder_worker.fetchers import _extract_skills, _infer_remote_type, _strip_html

    if row.get("isListed") is False or row.get("status") in {"closed", "draft", "archived"}:
        return None
    expiry = row.get("expiryDate")
    if expiry:
        stamp = (
            float(expiry) if str(expiry).isdigit() else datetime.fromisoformat(expiry).timestamp()
        )
        if stamp <= datetime.now(UTC).timestamp():
            return None
    key = row.get("id") or row.get("guid") or row.get("shortcode") or row.get("slug")
    title = row.get("title") or row.get("position") or row.get("jobTitle") or row.get("name")
    url = (
        row.get("jobUrl")
        or row.get("careers_url")
        or row.get("applicationLink")
        or row.get("shortlink")
        or row.get("url")
    )
    company = (
        row.get("company_name") or row.get("companyName") or row.get("company") or employer or slug
    )
    location = (
        _locations(row)
        or row.get("location")
        or row.get("jobGeo")
        or row.get("candidate_required_location")
        or row.get("locationRestrictions")
    )
    mode = row.get("workplaceType") or ""
    if provider == "smartrecruiters":
        company = (row.get("company") or {}).get("name") or slug
        place = row.get("location") or {}
        location = place.get("fullLocation") or place.get("city")
        mode = "hybrid" if place.get("hybrid") else "remote" if place.get("remote") else ""
        url = f"https://jobs.smartrecruiters.com/{slug}/{key}"
    if not key or not title or not url or urlsplit(url).scheme != "https":
        return None
    if isinstance(location, list):
        location = ", ".join(
            str(place.get("name", "") if isinstance(place, dict) else place) for place in location
        )
    location = str(location or "Unspecified")[:255]
    text = _strip_html(
        row.get("descriptionPlain") or row.get("jobDescription") or row.get("description") or title
    )
    if row.get("hybrid"):
        mode = "hybrid"
    elif provider in {"remoteok", "remotive", "wwr", "jobicy", "himalayas"} or any(
        row.get(flag) is True for flag in ("remote", "isRemote", "telecommuting")
    ):
        mode = "remote"
    if not _strip_html(title) or not _strip_html(company):
        return None
    return JobPosting(
        source_name=provider,
        external_job_id=f"{slug}-{key}"[:255],
        canonical_url=url,
        company_name=_strip_html(company)[:255],
        title=_strip_html(title)[:255],
        location_raw=location,
        location_normalized=location.lower(),
        remote_type=_infer_remote_type(mode or f"{title} {location}"),
        description_text=text,
        required_skills=_extract_skills(text),
    )


def parse_board(provider: str, slug: str, raw: str) -> list[JobPosting]:
    employer = None
    if provider in {"teamtailor", "personio", "wwr"}:
        rows = list(_xml_rows(provider, slug, raw))
    else:
        data = json.loads(raw)
        if provider == "remoteok" and isinstance(data, list):
            rows = [item for item in data if isinstance(item, dict) and "legal" not in item]
        elif isinstance(data, dict):
            field = {"smartrecruiters": "content", "arbeitnow": "data", "recruitee": "offers"}
            rows = data.get(field.get(provider, "jobs"))
            employer = data.get("name")
        else:
            raise ValueError("Unexpected public board response.")
    if not isinstance(rows, list):
        raise ValueError("Missing job list.")
    jobs = []
    for row in rows:
        if isinstance(row, dict):
            try:
                job = _posting(provider, slug, row, employer)
            except (ValueError, TypeError, AttributeError, OverflowError):
                continue
            if job:
                jobs.append(job)
    return jobs
