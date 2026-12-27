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

const fn reviewed(
    name: &'static str,
    hosts: &'static str,
    limit: &'static str,
    rule: &'static str,
) -> Policy {
    Policy {
        checked: RECHECKED,
        ..external(name, hosts, limit, rule)
    }
}

const fn unchecked(name: &'static str, hosts: &'static str) -> Policy {
    external(name, hosts, "Bedingungen nicht einzeln geprüft", "")
}

const ONE: (&str, usize) = ("", 1);

pub const NRW_CREDIT: &str = "Landesamt für Finanzen NRW / Ministerium der Finanzen des Landes NRW · Open.NRW · Daten geändert (Auswahl und Format)";
pub const NRW_LICENSE: &str = "https://www.govdata.de/dl-de/by-2-0";
pub const NRW_DATASET: &str =
    "https://open.nrw/dataset/stellenangebote_des_stellenmarkt_nrw_1568013545";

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
            "Pinpoint",
            "pinpointhq.com",
            ONE,
            "alle öffentlichen Ausschreibungen eines Boards in einer Antwort, mit Herkunftsangabe Job-FAInder",
            "https://developers.pinpointhq.com/docs/jobs-json-endpoint",
        )
    },
    Policy {
        checked: RECHECKED,
        ..api(
            "Adzuna",
            "api.adzuna.com",
            ONE,
            "eigener Schlüssel nötig; je Titel 50 Treffer (höchstens 3 Titel), lokal auf 25 Anfragen pro Minute und 250 pro 24 h begrenzt; Text nur als Ausschnitt",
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
    Policy {
        checked: RECHECKED,
        ..feed(
            "Nomado24",
            "api.nomado24.de",
            ("page", 10),
            60,
            "bis 1.000 Remote- und Hybridstellen (10 Seiten), stündlich, nur Eckdaten",
            "https://www.nomado24.de/en/developers",
        )
    },
    Policy {
        checked: RECHECKED,
        ..feed(
            "Euro Remote Talent",
            "euroremotetalent.com",
            ONE,
            60,
            "neueste 100 Stellen, 24 Stunden verzögert, nur Auszüge, höchstens stündlich",
            "https://www.euroremotetalent.com/remote-jobs-api",
        )
    },
    Policy {
        checked: RECHECKED,
        ..feed(
            "Remote Backend Jobs",
            "www.remotebackendjobs.com",
            ("offset", 5),
            60,
            "bis 250 Stellen für Europa oder weltweit (5 Seiten), stündlich, nur Auszüge",
            "https://www.remotebackendjobs.com/developers",
        )
    },
    Policy {
        checked: "27.12.2026",
        ..feed(
            "Karriere.NRW",
            "api.karriere.nrw",
            ONE,
            60,
            "erste Seite für den öffentlichen Dienst in NRW, nur Eckdaten, höchstens stündlich, dl-de/by-2-0",
            NRW_DATASET,
        )
    },
    external(
        "LinkedIn",
        "linkedin.com lnkd.in",
        "keine Bots oder Crawler",
        "https://www.linkedin.com/help/linkedin/answer/a1341387",
    ),
    reviewed(
        "Indeed",
        "indeed.com",
        "keine Automatisierung der Bewerbung (Stand 29.06.2026)",
        "https://de.indeed.com/legal",
    ),
    external(
        "StepStone",
        "stepstone.de",
        "kein Scraping (geprüft: Fassung 2022); der Link führt zur aktuellen Fassung",
        "https://www.stepstone.de/e-recruiting/rechtliches/nutzungsbedingungen-bewerber/",
    ),
    external(
        "Bundesagentur für Arbeit",
        "arbeitsagentur.de",
        "keine Robots oder Webspider",
        "https://www.arbeitsagentur.de/nutzungsbedingungen",
    ),
    reviewed(
        "service.bund.de",
        "service.bund.de",
        "robots.txt schließt Stellenangebote von automatischen Abrufen aus",
        "https://service.bund.de/robots.txt",
    ),
    reviewed(
        "Job-Room",
        "job-room.ch",
        "robots.txt schließt die Stellensuche von automatischen Abrufen aus",
        "https://www.job-room.ch/robots.txt",
    ),
    reviewed(
        "jobs.ch",
        "jobs.ch",
        "keine Crawler, Scraper oder Bots (§ 7, Stand Dezember 2025)",
        "https://www.jobs.ch/en/terms/",
    ),
    unchecked("XING", "xing.com"),
    unchecked("Jobware", "jobware.de"),
    unchecked("stellenanzeigen.de", "stellenanzeigen.de"),
    unchecked("meinestadt.de", "meinestadt.de"),
    unchecked("kimeta", "kimeta.de"),
    unchecked("jobvector", "jobvector.de"),
    unchecked("greenjobs", "greenjobs.de"),
    reviewed(
        "hokify",
        "hokify.de hokify.at hokify.com",
        "kein automatisierter Zugriff",
        "https://hokify.at/disclaimer/general-terms-and-conditions",
    ),
    unchecked("English Jobs", "englishjobs.de"),
    unchecked("Randstad", "randstad.de"),
    unchecked("Jobijoba", "jobijoba.de"),
    unchecked("academics", "academics.de"),
    unchecked("INTERAMT", "interamt.de"),
    reviewed(
        "AMS",
        "ams.at",
        "eigene Stellensuche von Hand",
        "https://www.ams.at/arbeitsuchende/arbeitslos-was-tun/jobsuche-online-und-mobil/ams-jobsuche-hilfe",
    ),
    reviewed(
        "karriere.at",
        "karriere.at",
        "einfache Suche ohne Konto möglich",
        "https://www.karriere.at/nutzungsbedingungen",
    ),
    unchecked("jobs.at", "jobs.at"),
    reviewed(
        "JobScout24",
        "jobscout24.ch",
        "kein automatisches Auslesen (§§ 1, 7)",
        "https://www.jobs.ch/en/terms/",
    ),
    reviewed(
        "jobup.ch",
        "jobup.ch",
        "keine Crawler, Scraper oder Datenextraktion (§ 7)",
        "https://www.jobup.ch/en/terms/",
    ),
    reviewed(
        "willhaben",
        "willhaben.at",
        "ab 18, keine Kopien per Robot oder Crawler ohne Zustimmung (§§ 1–2)",
        "https://www.willhaben.at/iad/nutzungsbedingungen",
    ),
    reviewed(
        "jobagent.ch",
        "jobagent.ch",
        "Inhalte nur mit Zustimmung kopieren oder verbreiten (§ 8.5)",
        "https://www.jobagent.ch/ueber-jobagent/agb",
    ),
    reviewed(
        "Working Nomads",
        "workingnomads.com",
        "einige Angebote nur mit kostenpflichtigem Abonnement",
        "https://www.workingnomads.com/terms-and-conditions",
    ),
    reviewed(
        "StepStone AT",
        "stepstone.at",
        "individuelle Suche, kein Auslesen zur Weiterveröffentlichung",
        "https://www.stepstone.at/Ueber-StepStone/Rechtliche-Hinweise/nutzungsbedingungen/",
    ),
    unchecked("Karriere Bund", "karriere.bund.de"),
    unchecked("Make it in Germany", "make-it-in-germany.com"),
    unchecked("Jobs beim Staat", "jobs-beim-staat.de"),
    unchecked("Karriereportal Berlin", "berlin.de"),
    unchecked("Jobs in Berlin", "jobsinberlin.eu"),
    unchecked("Karriere Südwestfalen", "karriere-suedwestfalen.de"),
    unchecked("jobstimme", "jobstimme.de"),
    unchecked("Jobbörse-direkt", "jobboerse-direkt.de"),
    unchecked("Ausbildung.de", "ausbildung.de"),
    unchecked("Azubiyo", "azubiyo.de"),
    unchecked("AUBI-plus", "aubi-plus.de"),
    unchecked("Praktikum.info", "praktikum.info"),
    unchecked("Absolventa", "absolventa.de"),
    unchecked("StudentJob DE", "studentjob.de"),
    unchecked("jobmensa", "jobmensa.de"),
    unchecked("stellenwerk", "stellenwerk.de"),
    unchecked("GermanTechJobs", "germantechjobs.de"),
    unchecked("DEVjobs.de", "devjobs.de"),
    unchecked("heise jobs", "jobs.heise.de"),
    unchecked("Golem Jobs", "jobs.golem.de"),
    unchecked("get in IT", "get-in-it.de"),
    unchecked("get in Engineering", "get-in-engineering.de"),
    unchecked("Berlin Startup Jobs", "berlinstartupjobs.com"),
    unchecked("Ärztestellen", "aerztestellen.aerzteblatt.de"),
    unchecked("praktischArzt", "praktischarzt.de"),
    unchecked("Pflegia", "pflegia.de"),
    unchecked("HandwerkerStellen", "handwerkerstellen.de"),
    unchecked("HOGAPAGE", "hogapage.de"),
    unchecked("TalentRocket", "talentrocket.de"),
    unchecked("GoodJobs", "goodjobs.eu"),
    unchecked("NachhaltigeJobs", "nachhaltigejobs.de"),
    unchecked("JOBVERDE", "jobverde.de"),
    unchecked("Jobbörse Republik Österreich", "jobboerse.gv.at"),
    unchecked("Stadt Wien", "jobs.wien.gv.at"),
    reviewed(
        "DER STANDARD Jobs",
        "jobs.derstandard.at",
        "kein automatisierter Abruf",
        "https://about.derstandard.at/agb/",
    ),
    unchecked("METAJob", "metajob.at"),
    unchecked("jobswype", "jobswype.at"),
    unchecked("DEVjobs.at", "devjobs.at"),
    unchecked("itstellen.at", "itstellen.at"),
    unchecked("English Jobs AT", "englishjobsearch.at"),
    unchecked("Lehrberuf.info", "lehrberuf.info"),
    unchecked("Lehrlingsportal", "lehrlingsportal.at"),
    unchecked("StudentJob AT", "studentjob.at"),
    unchecked("Unijobs", "unijobs.at"),
    unchecked("jobwald.at", "jobwald.at"),
    unchecked("salzburgerjobs.at", "salzburgerjobs.at"),
    unchecked("tirolerjobs.at", "tirolerjobs.at"),
    unchecked("steirerjobs.at", "steirerjobs.at"),
    unchecked("wienerjobs.at", "wienerjobs.at"),
    unchecked("ländlejob.at", "laendlejob.at"),
    unchecked("Stellenportal Bund CH", "jobs.admin.ch"),
    unchecked("publicjobs.ch", "publicjobs.ch"),
    unchecked("Jobwinner", "jobwinner.ch"),
    reviewed(
        "SwissDevJobs",
        "swissdevjobs.ch",
        "keine automatisierten Abrufe oder Bewerbungstools",
        "https://static.swissdevjobs.ch/documents/Terms-And-Conditions-2026.pdf",
    ),
    unchecked("English Jobs CH", "englishjobsearch.ch"),
    unchecked("Yousty", "yousty.ch"),
    unchecked("StudentJob CH", "studentjob.ch"),
    unchecked("medicjobs.ch", "medicjobs.ch"),
    unchecked("Gastrojob", "gastrojob.ch"),
    unchecked("Job Watch", "jobwatch.ch"),
    unchecked("ostjob.ch", "ostjob.ch"),
    unchecked("zentraljob.ch", "zentraljob.ch"),
    unchecked("Liechtensteinjobs", "liechtensteinjobs.li"),
    unchecked("Job4You", "job4you.ch"),
    unchecked("EURAXESS", "euraxess.ec.europa.eu"),
    unchecked("EU Careers", "eu-careers.europa.eu"),
    unchecked("EuroBrussels", "eurobrussels.com"),
    unchecked("RemoteJobs.de", "remotejobs.de"),
    unchecked("Remotely.de", "remotely.de"),
    unchecked("EU Remote Jobs", "euremotejobs.com"),
    unchecked("Euro Remote", "euroremotejobs.com"),
    reviewed(
        "NoDesk",
        "nodesk.co",
        "nur die Startseite verlinken (§ 11)",
        "https://nodesk.co/legal/terms/",
    ),
    unchecked("Remote.co", "remote.co"),
    unchecked("Remote.io", "remote.io"),
    reviewed(
        "Jobspresso",
        "jobspresso.co",
        "nur zur vorübergehenden privaten, nicht gewerblichen Ansicht",
        "https://jobspresso.co/terms-and-conditions/",
    ),
    unchecked("Remote Rocketship", "remoterocketship.com"),
    unchecked("RemoteFront", "remotefront.com"),
    unchecked("Real Work From Anywhere", "realworkfromanywhere.com"),
    unchecked("Jobgether", "jobgether.com"),
    unchecked("RemoteJobs.org", "remotejobs.org"),
    unchecked("FlexJobs", "flexjobs.com"),
    // Match the more specific EU hosts above before their shared parent domain.
    unchecked("EURES", "europa.eu"),
    unchecked("Google Jobs", "google.com google.de"),
    reviewed(
        "Startup Jobs",
        "startup.jobs",
        "nur verlinken, Anzeigen nicht auslesen",
        "https://startup.jobs/terms",
    ),
    unchecked("JobTeaser", "jobteaser.com"),
    reviewed(
        "Glassdoor",
        "glassdoor.de glassdoor.com",
        "keine direkten Unterseiten ohne Zustimmung",
        "https://www.glassdoor.de/about/terms",
    ),
    unchecked("Y Combinator", "ycombinator.com"),
];

pub(super) fn policy(name: &str) -> Option<&'static Policy> {
    POLICIES.iter().find(|p| p.name == name)
}

/// The external portal a host belongs to.
pub(super) fn portal(host: &str) -> Option<&'static Policy> {
    // A fully qualified DNS name with a final dot still names the same portal.
    let host = host.trim_end_matches('.');
    // Old saved URLs remain manual even after removal from the launcher.
    const RETIRED: &[Policy] = &[
        unchecked("Welcome to the Jungle", "welcometothejungle.com"),
        unchecked("Remote.com", "remote.com"),
    ];
    POLICIES
        .iter()
        .chain(RETIRED)
        .find(|p| p.access == Access::External && p.covers(host))
}
