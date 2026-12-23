from __future__ import annotations

from dataclasses import dataclass
from urllib.parse import quote, quote_plus, urlencode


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

    links = [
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
    city = location.split(",")[0].strip()
    slug = quote("-".join(query.lower().split()), safe="") or "jobs"
    place = quote("-".join(city.lower().split()), safe="")
    region = f"/{place}" if place and place not in {".", ".."} else ""
    # Only open these searches when clicked. No personal details or resume data.
    portals = [
        (
            "ba",
            "Bundesagentur für Arbeit",
            "Germany",
            "www.arbeitsagentur.de/jobsuche/suche",
            {"was": query, "wo": city},
        ),
        ("jobware", "Jobware", "Germany", f"www.jobware.de/jobs/{slug}{region}", {}),
        ("englishjobs", "English Jobs", "Germany", f"www.englishjobs.de/jobs/{slug}", {}),
        ("randstad", "Randstad", "Germany", f"www.randstad.de/jobs/q-{slug}/", {}),
        ("jobijoba", "Jobijoba", "Germany", f"www.jobijoba.de/Stellenangebote/{slug}-Jobs", {}),
        ("academics", "academics", "Research", "www.academics.de/jobs", {"q": query}),
        (
            "interamt",
            "INTERAMT",
            "German public service · enter criteria on site",
            "interamt.de/koop/app/stellensuche",
            {},
        ),
        ("karriere", "karriere.at", "Austria", f"www.karriere.at/jobs/{slug}", {}),
        ("jobsch", "jobs.ch", "Switzerland", "www.jobs.ch/de/stellenangebote/", {"term": query}),
        ("jobup", "jobup.ch", "Switzerland", "www.jobup.ch/fr/emplois/", {"term": query}),
        ("jobscout", "JobScout24", "Switzerland", f"www.jobscout24.ch/de/jobs/{slug}/", {}),
        (
            "eures",
            "EURES",
            "European public employment services",
            "europa.eu/eures/portal/jv-se/search",
            {"lang": "de", "keywordsEverywhere": query},
        ),
        (
            "google",
            "Google Jobs",
            "Job search",
            "www.google.com/search",
            {"q": f"{query} {location} jobs", "udm": "8"},
        ),
        (
            "wttj",
            "Welcome to the Jungle",
            "Europe",
            "www.welcometothejungle.com/en/jobs",
            {"query": query},
        ),
        (
            "jobteaser",
            "JobTeaser",
            "Early careers",
            "www.jobteaser.com/de/job-offers",
            {"query": query},
        ),
        (
            "glassdoor",
            "Glassdoor",
            "International",
            "www.glassdoor.de/Job/jobs.htm",
            {"sc.keyword": query},
        ),
        ("dice", "Dice", "Tech", "www.dice.com/jobs", {"q": query, "location": location}),
        ("yc", "Y Combinator", "Startups · enter criteria on site", "www.ycombinator.com/jobs", {}),
        ("jobsac", "jobs.ac.uk", "Research", "www.jobs.ac.uk/search/", {"keywords": query}),
        (
            "nhs",
            "NHS Jobs",
            "UK healthcare",
            "www.jobs.nhs.uk/candidate/search/results",
            {"keyword": query},
        ),
        ("reed", "Reed", "UK", f"www.reed.co.uk/jobs/{slug}-jobs", {}),
        ("usajobs", "USAJOBS", "US federal", "www.usajobs.gov/Search/Results", {"k": query}),
        (
            "govjobs",
            "GovernmentJobs",
            "US public service",
            "www.governmentjobs.com/jobs",
            {"keyword": query},
        ),
        ("seek", "SEEK", "Australia", f"www.seek.com.au/{slug}-jobs", {}),
    ]
    for key, name, area, address, params in portals:
        suffix = "?" + urlencode(params) if params else ""
        links.append(
            ExternalSearchProvider(key, name, f"https://{address}{suffix}", "linkout", area)
        )
    return links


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
