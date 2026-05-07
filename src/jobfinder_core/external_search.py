from __future__ import annotations

from dataclasses import dataclass
from urllib.parse import quote_plus, urlencode


@dataclass(frozen=True, slots=True)
class ExternalSearchProvider:
    provider_id: str
    name: str
    url: str
    integration_type: str
    note: str


def build_external_search_links(
    *,
    target_titles: list[str],
    preferred_locations: list[str],
    remote_preferences: list[str],
) -> list[ExternalSearchProvider]:
    query = _query(target_titles)
    location = _location(preferred_locations, remote_preferences)
    remote = any(value.lower() == "remote" for value in remote_preferences)

    return [
        ExternalSearchProvider(
            provider_id="linkedin",
            name="LinkedIn",
            url=_linkedin_url(query, location, remote),
            integration_type="linkout",
            note="Opens LinkedIn Jobs search. API access requires LinkedIn approval.",
        ),
        ExternalSearchProvider(
            provider_id="indeed",
            name="Indeed",
            url=_indeed_url(query, location, remote),
            integration_type="linkout",
            note="Opens Indeed search. Results are reviewed on Indeed.",
        ),
        ExternalSearchProvider(
            provider_id="stepstone",
            name="StepStone",
            url=_stepstone_url(query, location, remote),
            integration_type="linkout",
            note="Opens StepStone search. API/feed integrations require StepStone setup.",
        ),
        ExternalSearchProvider(
            provider_id="xing",
            name="XING",
            url=_xing_url(query, location, remote),
            integration_type="linkout",
            note="Opens XING Jobs search. API access requires XING developer approval.",
        ),
    ]


def _query(target_titles: list[str]) -> str:
    query = " ".join(title.strip() for title in target_titles if title.strip())
    return query or "software engineer"


def _location(preferred_locations: list[str], remote_preferences: list[str]) -> str:
    for location in preferred_locations:
        if location.strip():
            return location.strip()
    if any(value.lower() == "remote" for value in remote_preferences):
        return "Remote"
    return ""


def _linkedin_url(query: str, location: str, remote: bool) -> str:
    params = {
        "keywords": query,
        "location": location,
    }
    if remote:
        params["f_WT"] = "2"
    return f"https://www.linkedin.com/jobs/search/?{urlencode(params)}"


def _indeed_url(query: str, location: str, remote: bool) -> str:
    params = {
        "q": query,
        "l": "Remote" if remote and not location else location,
    }
    return f"https://www.indeed.com/jobs?{urlencode(params)}"


def _stepstone_url(query: str, location: str, remote: bool) -> str:
    params = {
        "keywords": query,
        "location": "Remote" if remote and not location else location,
    }
    return f"https://www.stepstone.de/jobs?{urlencode(params)}"


def _xing_url(query: str, location: str, remote: bool) -> str:
    params = {
        "keywords": query,
        "location": "Remote" if remote and not location else location,
    }
    return f"https://www.xing.com/jobs/search?{urlencode(params)}"


def encoded_search_fragment(query: str, location: str) -> str:
    parts = [query, location]
    return quote_plus(" ".join(part for part in parts if part))
