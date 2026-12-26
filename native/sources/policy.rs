//! Access rules per source. Only the listed host of a non-external source is
//! ever contacted; portals without a checked permission stay external.

use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    Api,
    Feed,
    Search,
    External,
}

impl Access {
    pub fn label(self) -> &'static str {
        match self {
            Self::Api => "Schnittstelle",
            Self::Feed => "Feed",
            Self::Search => "Lokale Suche",
            Self::External => "Nur extern",
        }
    }
}

#[derive(Clone, Copy)]
pub struct Policy {
    pub name: &'static str,
    pub access: Access,
    /// Host or parent domain of the only permitted endpoint. For external portals
    /// the domains, separated by spaces, that are never contacted.
    pub(super) host: &'static str,
    /// Query parameter for follow-up pages; empty without pagination.
    pub(super) param: &'static str,
    pub(super) pages: usize,
    pub(super) minutes: u64,
    pub limit: &'static str,
    pub rule: &'static str,
    /// Date of the last manual check of `rule`; empty if never checked.
    pub checked: &'static str,
}

impl Policy {
    /// Minimum age before a feed is requested again.
    pub(super) fn ttl(&self) -> Duration {
        Duration::from_secs(self.minutes * 60)
    }
    pub(super) fn permits(&self, url: &url::Url) -> bool {
        self.access != Access::External
            && url.scheme() == "https"
            && url.port().is_none()
            && url.host_str().is_some_and(|h| self.covers(h))
    }
    fn covers(&self, host: &str) -> bool {
        self.host.split(' ').any(|own| {
            !own.is_empty()
                && host
                    .strip_suffix(own)
                    .is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
        })
    }
}

const CHECKED: &str = "24.12.2026";
const RECHECKED: &str = "26.12.2026";

const fn api(
    name: &'static str,
    host: &'static str,
    (param, pages): (&'static str, usize),
    limit: &'static str,
    rule: &'static str,
) -> Policy {
    Policy {
        name,
        access: Access::Api,
        host,
        param,
        pages,
        minutes: 0,
        limit,
        rule,
        checked: CHECKED,
    }
}

const fn feed(
    name: &'static str,
    host: &'static str,
    paging: (&'static str, usize),
    minutes: u64,
    limit: &'static str,
    rule: &'static str,
) -> Policy {
    Policy {
        access: Access::Feed,
        minutes,
        ..api(name, host, paging, limit, rule)
    }
}

const fn external(
    name: &'static str,
    hosts: &'static str,
    limit: &'static str,
    rule: &'static str,
) -> Policy {
    Policy {
        access: Access::External,
        checked: if rule.is_empty() { "" } else { CHECKED },
        ..api(name, hosts, ("", 0), limit, rule)
    }
}

const fn unchecked(name: &'static str, hosts: &'static str) -> Policy {
    external(name, hosts, "Bedingungen nicht einzeln geprüft", "")
}

const ONE: (&str, usize) = ("", 1);

pub const POLICIES: &[Policy] = &[
    Policy {
        access: Access::Search,
        ..api(
            "SearXNG",
            "",
            ("pageno", 3),
            "höchstens 3 Anfragen: je Titel eine oder bis 3 Seiten für einen Titel; Treffer sind Suchhinweise",
            "https://docs.searxng.org/dev/search_api.html",
        )
    },
    api(
        "Greenhouse",
        "boards-api.greenhouse.io",
        ONE,
        "ganzes Board in einer Antwort",
        "https://docs.greenhouse.io/job-board.html",
    ),
    api(
        "Lever",
        "api.lever.co",
        ONE,
        "ganzes Board in einer Antwort",
        "https://github.com/lever/postings-api",
    ),
    Policy {
        checked: RECHECKED,
        ..api(
            "Lever EU",
            "api.eu.lever.co",
            ONE,
            "ganzes Board in einer Antwort",
            "https://github.com/lever/postings-api",
        )
    },
    api(
        "Ashby",
        "api.ashbyhq.com",
        ONE,
        "ganzes Board in einer Antwort",
        "https://developers.ashbyhq.com/docs/public-job-posting-api",
    ),
    api(
        "SmartRecruiters",
        "api.smartrecruiters.com",
        ("offset", 10),
        "bis 1.000 Stellen (10 Seiten), ohne Stellentext",
        "https://developers.smartrecruiters.com/reference/v1listpostings",
    ),
    api(
        "Personio",
        "jobs.personio.de",
        ONE,
        "ganzes Board in einer Antwort",
        "https://developer.personio.de/docs/retrieving-open-job-positions",
    ),
    api(
        "Recruitee",
        "recruitee.com",
        ONE,
        "ganzes Board in einer Antwort; ab 10.02.2027 nur noch mit Token des Arbeitgebers",
        "https://docs.recruitee.com/reference/authentication-1",
    ),
    api(
        "Workable",
        "apply.workable.com",
        ONE,
        "ganzes Board in einer Antwort",
        "https://help.workable.com/hc/en-us/articles/115012771647",
    ),
    api(
        "Teamtailor",
        "teamtailor.com",
        ("offset", 10),
        "bis 1.000 Stellen (10 Seiten)",
        "https://support.teamtailor.com/en/articles/11171756-rss-feed-how-to-guide",
    ),
    Policy {
        checked: RECHECKED,
        ..api(
            "softgarden",
            "career.softgarden.de",
            ONE,
            "ganzes Board in einer Antwort",
            "https://demo.career.softgarden.de/llms.txt",
        )
    },
    Policy {
        checked: RECHECKED,
        ..api(
            "Adzuna",
            "api.adzuna.com",
            ONE,
            "eigener Schlüssel nötig; je Titel 50 Treffer (höchstens 3 Titel), 25 Anfragen pro Minute, 250 pro Tag; Text nur als Ausschnitt",
            "https://developer.adzuna.com/docs/terms_of_service",
        )
    },
    feed(
        "Arbeitnow",
        "arbeitnow.com",
        ("page", 3),
        60,
        "neueste 900 Stellen (3 Seiten), höchstens stündlich",
        "https://www.arbeitnow.com/blog/job-board-api",
    ),
    feed(
        "Jobicy",
        "jobicy.com",
        ("cursor", 3),
        60,
        "neueste 300 Stellen (3 Seiten), höchstens stündlich",
        "https://jobicy.com/jobs-rss-feed",
    ),
    feed(
        "Remote OK",
        "remoteok.com",
        ONE,
        60,
        "neueste Stellen laut Feed, höchstens stündlich",
        "https://remoteok.com/api",
    ),
    feed(
        "Remotive",
        "remotive.com",
        ONE,
        360,
        "höchstens alle 6 Stunden; Stellen erscheinen 24 Stunden verzögert",
        "https://github.com/remotive-com/remote-jobs-api",
    ),
    feed(
        "We Work Remotely",
        "weworkremotely.com",
        ONE,
        60,
        "neueste Stellen laut Feed, höchstens stündlich",
        "https://weworkremotely.com/remote-job-rss-feed",
    ),
    feed(
        "Himalayas",
        "himalayas.app",
        ("cursor", 10),
        60,
        "neueste 200 Stellen (10 Seiten), höchstens stündlich",
        "https://himalayas.app/api",
    ),
    external(
        "LinkedIn",
        "linkedin.com lnkd.in",
        "keine Bots oder Crawler",
        "https://www.linkedin.com/help/linkedin/answer/a1341387",
    ),
    Policy {
        checked: RECHECKED,
        ..external(
            "Indeed",
            "indeed.com",
            "keine Automatisierung der Bewerbung (Stand 29.06.2026)",
            "https://de.indeed.com/legal",
        )
    },
    external(
        "StepStone",
        "stepstone.de stepstone.at",
        "kein Scraping (geprüft: Fassung 2022); der Link führt zur aktuellen Fassung",
        "https://www.stepstone.de/e-recruiting/rechtliches/nutzungsbedingungen-bewerber/",
    ),
    external(
        "Bundesagentur für Arbeit",
        "arbeitsagentur.de",
        "keine Robots oder Webspider",
        "https://www.arbeitsagentur.de/nutzungsbedingungen",
    ),
    Policy {
        checked: RECHECKED,
        ..external(
            "service.bund.de",
            "service.bund.de",
            "robots.txt schließt Stellenangebote von automatischen Abrufen aus",
            "https://service.bund.de/robots.txt",
        )
    },
    Policy {
        checked: RECHECKED,
        ..external(
            "Job-Room",
            "job-room.ch",
            "robots.txt schließt die Stellensuche von automatischen Abrufen aus",
            "https://www.job-room.ch/robots.txt",
        )
    },
    Policy {
        checked: RECHECKED,
        ..external(
            "jobs.ch",
            "jobs.ch",
            "keine Crawler, Scraper oder Bots (§ 7, Stand Dezember 2025)",
            "https://www.jobs.ch/en/terms/",
        )
    },
    unchecked("XING", "xing.com"),
    unchecked("Jobware", "jobware.de"),
    unchecked("stellenanzeigen.de", "stellenanzeigen.de"),
    unchecked("meinestadt.de", "meinestadt.de"),
    unchecked("kimeta", "kimeta.de"),
    unchecked("jobvector", "jobvector.de"),
    unchecked("greenjobs", "greenjobs.de"),
    unchecked("hokify", "hokify.de hokify.at hokify.com"),
    unchecked("English Jobs", "englishjobs.de"),
    unchecked("Randstad", "randstad.de"),
    unchecked("Jobijoba", "jobijoba.de"),
    unchecked("academics", "academics.de"),
    unchecked("INTERAMT", "interamt.de"),
    unchecked("AMS", "ams.at"),
    unchecked("karriere.at", "karriere.at"),
    unchecked("jobs.at", "jobs.at"),
    unchecked("jobup.ch", "jobup.ch"),
    unchecked("JobScout24", "jobscout24.ch"),
    unchecked("EURES", "europa.eu"),
    unchecked("Google Jobs", "google.com google.de"),
    unchecked("Welcome to the Jungle", "welcometothejungle.com"),
    unchecked("JobTeaser", "jobteaser.com"),
    unchecked("Glassdoor", "glassdoor.de glassdoor.com"),
    unchecked("Y Combinator", "ycombinator.com"),
];

pub(super) fn policy(name: &str) -> Option<&'static Policy> {
    POLICIES.iter().find(|p| p.name == name)
}

/// The external portal a host belongs to.
pub(super) fn portal(host: &str) -> Option<&'static Policy> {
    POLICIES
        .iter()
        .find(|p| p.access == Access::External && p.covers(host))
}
