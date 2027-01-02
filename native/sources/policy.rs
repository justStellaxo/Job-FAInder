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
            Self::Api => tr!("API", "Schnittstelle"),
            Self::Feed => "Feed",
            Self::Search => tr!("Local search", "Lokale Suche"),
            Self::External => tr!("External only", "Nur extern"),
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

const PORTAL_REVIEW: &str = "27.12.2026";

const fn browser_only(name: &'static str, hosts: &'static str, rule: &'static str) -> Policy {
    Policy {
        checked: PORTAL_REVIEW,
        ..external(name, hosts, "JobFINDER öffnet nur den Browser", rule)
    }
}

// Where the provider's public material doesn't establish a permission, link
// the decision and its source together, without claiming a provider ban.
macro_rules! own_rule {
    ($name:literal, $hosts:literal, $anchor:literal) => {
        Policy {
            limit: "Eigene Regel von JobFINDER · keine Freigabe für automatische Abrufe belegt",
            ..browser_only(
                $name,
                $hosts,
                concat!(
                    env!("CARGO_PKG_REPOSITORY"),
                    "/blob/master/docs/zugriffsregeln.md#",
                    $anchor
                ),
            )
        }
    };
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
    browser_only(
        "XING",
        "xing.com",
        "https://www.xing.com/legal/api/pages/terms_and_conditions/xing.html",
    ),
    browser_only(
        "Jobware",
        "jobware.de",
        "https://www.jobware.de/datenschutz",
    ),
    browser_only(
        "stellenanzeigen.de",
        "stellenanzeigen.de",
        "https://www.stellenanzeigen.de/ueber-uns/agb/",
    ),
    browser_only(
        "meinestadt.de",
        "meinestadt.de",
        "https://www.meinestadt.de/agb-stellenmarkt",
    ),
    own_rule!("kimeta", "kimeta.de", "kimeta-de"),
    browser_only(
        "jobvector",
        "jobvector.de",
        "https://www.jobvector.de/agb.html",
    ),
    browser_only(
        "greenjobs",
        "greenjobs.de",
        "https://www.greenjobs.de/startseite/agb.html",
    ),
    reviewed(
        "hokify",
        "hokify.de hokify.at hokify.com",
        "kein automatisierter Zugriff",
        "https://hokify.at/disclaimer/general-terms-and-conditions",
    ),
    browser_only(
        "English Jobs",
        "englishjobs.de",
        "https://englishjobs.de/terms",
    ),
    browser_only(
        "Randstad",
        "randstad.de",
        "https://www.randstad.de/nutzungsbedingungen/",
    ),
    browser_only("Jobijoba", "jobijoba.de", "https://www.jobijoba.de/agb"),
    browser_only(
        "academics",
        "academics.de academics.com jobs.zeit.de",
        "https://www.academics.de/info/nutzungsbedingungen",
    ),
    browser_only(
        "INTERAMT",
        "interamt.de",
        "https://karriere.interamt.de/footer/nutzungsbedingungen",
    ),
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
    own_rule!("jobs.at", "jobs.at", "jobs-at"),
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
    own_rule!("Karriere Bund", "karriere.bund.de", "karriere-bund-de"),
    own_rule!(
        "Make it in Germany",
        "make-it-in-germany.com",
        "make-it-in-germany-com"
    ),
    own_rule!(
        "Jobs beim Staat",
        "jobs-beim-staat.de",
        "jobs-beim-staat-de"
    ),
    own_rule!("Karriereportal Berlin", "berlin.de", "berlin-de"),
    own_rule!("Jobs in Berlin", "jobsinberlin.eu", "jobsinberlin-eu"),
    own_rule!(
        "Karriere Südwestfalen",
        "karriere-suedwestfalen.de",
        "karriere-suedwestfalen-de"
    ),
    own_rule!("jobstimme", "jobstimme.de", "jobstimme-de"),
    own_rule!(
        "Jobbörse-direkt",
        "jobboerse-direkt.de",
        "jobboerse-direkt-de"
    ),
    browser_only(
        "Ausbildung.de",
        "ausbildung.de",
        "https://www.ausbildung.de/nutzungsbedingungen/",
    ),
    browser_only(
        "Azubiyo",
        "azubiyo.de",
        "https://www.azubiyo.de/nutzungsbedingungen/",
    ),
    browser_only(
        "AUBI-plus",
        "aubi-plus.de",
        "https://www.aubi-plus.de/nutzungsbedingungen/",
    ),
    own_rule!("Praktikum.info", "praktikum.info", "praktikum-info"),
    own_rule!("Absolventa", "absolventa.de", "absolventa-de"),
    browser_only(
        "StudentJob DE",
        "studentjob.de",
        "https://www.studentjob.de/info/allgemeine-geschaftsbedingungnen",
    ),
    browser_only("jobmensa", "jobmensa.de", "https://www.jobmensa.de/agb"),
    own_rule!("stellenwerk", "stellenwerk.de", "stellenwerk-de"),
    browser_only(
        "GermanTechJobs",
        "germantechjobs.de",
        "https://static.germantechjobs.de/documents/Terms-And-Conditions-2026.pdf",
    ),
    own_rule!("DEVjobs.de", "devjobs.de", "devjobs-de"),
    own_rule!("heise jobs", "jobs.heise.de", "jobs-heise-de"),
    own_rule!("Golem Jobs", "jobs.golem.de", "jobs-golem-de"),
    own_rule!("get in IT", "get-in-it.de", "get-in-it-de"),
    own_rule!(
        "get in Engineering",
        "get-in-engineering.de",
        "get-in-engineering-de"
    ),
    own_rule!(
        "Berlin Startup Jobs",
        "berlinstartupjobs.com",
        "berlinstartupjobs-com"
    ),
    own_rule!(
        "Ärztestellen",
        "aerztestellen.aerzteblatt.de",
        "aerztestellen-aerzteblatt-de"
    ),
    own_rule!("praktischArzt", "praktischarzt.de", "praktischarzt-de"),
    browser_only(
        "Pflegia",
        "pflegia.de",
        "https://www.pflegia.de/imprint-privacy",
    ),
    own_rule!(
        "HandwerkerStellen",
        "handwerkerstellen.de",
        "handwerkerstellen-de"
    ),
    browser_only(
        "HOGAPAGE",
        "hogapage.de",
        "https://www.hogapage.de/%C3%BCber-uns/agb",
    ),
    browser_only(
        "TalentRocket",
        "talentrocket.de",
        "https://www.talentrocket.de/nutzungsvereinbarung",
    ),
    own_rule!("GoodJobs", "goodjobs.eu", "goodjobs-eu"),
    own_rule!(
        "NachhaltigeJobs",
        "nachhaltigejobs.de",
        "nachhaltigejobs-de"
    ),
    own_rule!("JOBVERDE", "jobverde.de", "jobverde-de"),
    own_rule!(
        "Jobbörse Republik Österreich",
        "jobboerse.gv.at",
        "jobboerse-gv-at"
    ),
    own_rule!("Stadt Wien", "jobs.wien.gv.at", "jobs-wien-gv-at"),
    reviewed(
        "DER STANDARD Jobs",
        "jobs.derstandard.at",
        "kein automatisierter Abruf",
        "https://about.derstandard.at/agb/",
    ),
    own_rule!("METAJob", "metajob.at", "metajob-at"),
    own_rule!("jobswype", "jobswype.at", "jobswype-at"),
    own_rule!("DEVjobs.at", "devjobs.at", "devjobs-at"),
    browser_only(
        "itstellen.at",
        "itstellen.at",
        "https://www.itstellen.at/agb",
    ),
    browser_only(
        "English Jobs AT",
        "englishjobsearch.at",
        "https://englishjobsearch.at/terms",
    ),
    own_rule!("Lehrberuf.info", "lehrberuf.info", "lehrberuf-info"),
    own_rule!(
        "Lehrlingsportal",
        "lehrlingsportal.at",
        "lehrlingsportal-at"
    ),
    browser_only(
        "StudentJob AT",
        "studentjob.at",
        "https://www.studentjob.at/info/allgemeine-geschaftsbedingungnen",
    ),
    own_rule!("Unijobs", "unijobs.at", "unijobs-at"),
    own_rule!("jobwald.at", "jobwald.at", "jobwald-at"),
    own_rule!(
        "salzburgerjobs.at",
        "salzburgerjobs.at",
        "salzburgerjobs-at"
    ),
    own_rule!("tirolerjobs.at", "tirolerjobs.at", "tirolerjobs-at"),
    own_rule!("steirerjobs.at", "steirerjobs.at", "steirerjobs-at"),
    own_rule!("wienerjobs.at", "wienerjobs.at", "wienerjobs-at"),
    own_rule!("ländlejob.at", "laendlejob.at", "laendlejob-at"),
    own_rule!(
        "Stellenportal Bund CH",
        "jobs.admin.ch stelle.admin.ch",
        "jobs-admin-ch"
    ),
    browser_only(
        "publicjobs.ch",
        "publicjobs.ch",
        "https://publicjobs.ch/ueber-uns/agbs",
    ),
    own_rule!("Jobwinner", "jobwinner.ch", "jobwinner-ch"),
    reviewed(
        "SwissDevJobs",
        "swissdevjobs.ch",
        "keine automatisierten Abrufe oder Bewerbungstools",
        "https://static.swissdevjobs.ch/documents/Terms-And-Conditions-2026.pdf",
    ),
    browser_only(
        "English Jobs CH",
        "englishjobsearch.ch",
        "https://englishjobsearch.ch/terms",
    ),
    browser_only(
        "Yousty",
        "yousty.ch",
        "https://cf-images.yousty.ch/pages%2F25%2Fdocuments%2Fgqpjl7bic4kdrejf3d0we%2FNutzungsbestimmungen_l_Yousty_AG_l_DE_l_2019-06-01.pdf#page=1",
    ),
    own_rule!("StudentJob CH", "studentjob.ch", "studentjob-ch"),
    own_rule!("medicjobs.ch", "medicjobs.ch", "medicjobs-ch"),
    own_rule!("Gastrojob", "gastrojob.ch", "gastrojob-ch"),
    browser_only(
        "Job Watch",
        "jobwatch.ch",
        "https://www.jobwatch.ch/page/jobwatch-sa/cg",
    ),
    browser_only(
        "ostjob.ch",
        "ostjob.ch",
        "https://www.ostjob.ch/nutzungsbedingungen",
    ),
    browser_only(
        "zentraljob.ch",
        "zentraljob.ch",
        "https://www.ostjob.ch/nutzungsbedingungen",
    ),
    browser_only(
        "Liechtensteinjobs",
        "liechtensteinjobs.li",
        "https://www.liechtensteinjobs.li/ueber-uns/nutzungsbedingungen",
    ),
    own_rule!("Job4You", "job4you.ch", "job4you-ch"),
    own_rule!("EURAXESS", "euraxess.ec.europa.eu", "euraxess-ec-europa-eu"),
    own_rule!("EU Careers", "eu-careers.europa.eu", "eu-careers-europa-eu"),
    own_rule!("EuroBrussels", "eurobrussels.com", "eurobrussels-com"),
    own_rule!("RemoteJobs.de", "remotejobs.de", "remotejobs-de"),
    own_rule!("Remotely.de", "remotely.de", "remotely-de"),
    browser_only(
        "EU Remote Jobs",
        "euremotejobs.com",
        "https://euremotejobs.com/tos/",
    ),
    own_rule!("Euro Remote", "euroremotejobs.com", "euroremotejobs-com"),
    reviewed(
        "NoDesk",
        "nodesk.co",
        "nur die Startseite verlinken (§ 11)",
        "https://nodesk.co/legal/terms/",
    ),
    browser_only("Remote.co", "remote.co", "https://remote.co/tos"),
    own_rule!("Remote.io", "remote.io", "remote-io"),
    reviewed(
        "Jobspresso",
        "jobspresso.co",
        "nur zur vorübergehenden privaten, nicht gewerblichen Ansicht",
        "https://jobspresso.co/terms-and-conditions/",
    ),
    browser_only(
        "Remote Rocketship",
        "remoterocketship.com",
        "https://www.remoterocketship.com/gb/privacy-policy/",
    ),
    browser_only(
        "RemoteFront",
        "remotefront.com",
        "https://www.remotefront.com/terms-of-service",
    ),
    own_rule!(
        "Real Work From Anywhere",
        "realworkfromanywhere.com",
        "realworkfromanywhere-com"
    ),
    browser_only(
        "Jobgether",
        "jobgether.com",
        "https://jobgether.com/terms-of-use",
    ),
    browser_only(
        "RemoteJobs.org",
        "remotejobs.org",
        "https://remotejobs.org/terms",
    ),
    browser_only(
        "FlexJobs",
        "flexjobs.com",
        "https://www.flexjobs.com/termsofuse.aspx",
    ),
    // Match the more specific EU hosts above before their shared parent domain.
    browser_only(
        "EURES",
        "europa.eu",
        "https://eures.europa.eu/eures-legal-notice_en",
    ),
    browser_only(
        "Google Jobs",
        "google.com google.de",
        "https://policies.google.com/terms?hl=de",
    ),
    reviewed(
        "Startup Jobs",
        "startup.jobs",
        "nur verlinken, Anzeigen nicht auslesen",
        "https://startup.jobs/terms",
    ),
    own_rule!("JobTeaser", "jobteaser.com", "jobteaser-com"),
    reviewed(
        "Glassdoor",
        "glassdoor.de glassdoor.com",
        "keine direkten Unterseiten ohne Zustimmung",
        "https://www.glassdoor.de/about/terms",
    ),
    browser_only(
        "Y Combinator",
        "ycombinator.com",
        "https://www.ycombinator.com/legal",
    ),
];

pub(super) fn policy(name: &str) -> Option<&'static Policy> {
    POLICIES.iter().find(|p| p.name == name)
}

/// The external portal a host belongs to.
pub(super) fn portal(host: &str) -> Option<&'static Policy> {
    // A fully qualified DNS name with a final dot still names the same portal.
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    // Old saved URLs remain manual even after removal from the launcher.
    const RETIRED: &[Policy] = &[
        external(
            "Welcome to the Jungle",
            "welcometothejungle.com",
            "Früherer Portallink",
            "",
        ),
        external("Remote.com", "remote.com", "Früherer Portallink", ""),
    ];
    POLICIES
        .iter()
        .chain(RETIRED)
        .find(|p| p.access == Access::External && p.covers(&host))
        .or_else(|| country_portal(&host))
}

// The launcher links only selected countries. A pasted address can use the
// same brand under any two-letter country domain, including e.g. .co.uk.
// Match whole domain labels only, after checking exact regional policies.
fn country_portal(host: &str) -> Option<&'static Policy> {
    let mut labels = host.rsplit('.');
    let country = labels.next()?;
    if country.len() != 2 || !country.bytes().all(|b| b.is_ascii_alphabetic()) {
        return None;
    }
    let brand = match labels.next()? {
        "co" | "com" => labels.next()?,
        other => other,
    };
    policy(match brand {
        "linkedin" => "LinkedIn",
        "indeed" => "Indeed",
        "stepstone" => "StepStone",
        "xing" => "XING",
        "glassdoor" => "Glassdoor",
        "google" => "Google Jobs",
        "randstad" => "Randstad",
        "jobijoba" => "Jobijoba",
        "jobscout24" => "JobScout24",
        "jobteaser" => "JobTeaser",
        "hokify" => "hokify",
        "metajob" => "METAJob",
        "jobswype" => "jobswype",
        "studentjob" => "StudentJob DE",
        "devjobs" => "DEVjobs.de",
        _ => return None,
    })
}

#[cfg(test)]
mod tests;
