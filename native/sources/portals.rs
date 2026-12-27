use super::terms;
use url::form_urlencoded::{Serializer, byte_serialize};

const DE: &str = "Deutschland";
const ENTRY: &str = "Einstieg & Ausbildung";
const TECH: &str = "Fachportale";
const AT: &str = "Österreich";
const CH: &str = "Schweiz & Liechtenstein";
const INTL: &str = "International";
const REMOTE: &str = "Remote";

/// A link for the browser; the app never opens it by itself.
pub struct Portal {
    pub group: &'static str,
    pub name: &'static str,
    pub url: String,
    /// The portal supports passing search terms in the address.
    pub filled: bool,
}

fn slug(text: &str) -> String {
    let words = text
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join("-");
    match words.as_str() {
        "." | ".." => String::new(),
        _ => byte_serialize(words.as_bytes()).collect(),
    }
}

/// Portals search for one title in one place, so only the first of each is used.
pub fn portals(query: &str, region: &str) -> Vec<Portal> {
    let query = terms(query).next().unwrap_or_default();
    let place = super::places(region).first().copied().unwrap_or_default();
    let remote = place.eq_ignore_ascii_case("remote");
    let city = if remote { "" } else { place };
    let title = slug(query);
    let job = if title.is_empty() { "jobs" } else { &title };
    let part = |prefix: &str| {
        if city.is_empty() {
            String::new()
        } else {
            format!("/{prefix}{}", slug(city))
        }
    };
    let site = |group, name, path: &str| Portal {
        group,
        name,
        filled: false,
        url: format!("https://{path}"),
    };
    let search = |group: &'static str, name: &'static str, path: &str, params: &[(&str, &str)]| {
        let mut url = format!("https://{path}");
        let params: Vec<_> = params.iter().filter(|p| !p.1.is_empty()).collect();
        if !params.is_empty() {
            url.push('?');
            url.push_str(
                &Serializer::new(String::new())
                    .extend_pairs(params.iter().map(|p| (p.0, p.1)))
                    .finish(),
            );
        }
        Portal {
            group,
            name,
            filled: true,
            url,
        }
    };
    let keywords = [("keywords", query), ("location", city)];
    let linkedin = [
        ("keywords", query),
        ("location", place),
        ("f_WT", if remote { "2" } else { "" }),
    ];
    let phrase = if city.is_empty() {
        query.to_owned()
    } else {
        format!("{query} in {city}")
    };
    let google = format!("{query} {place} jobs");
    let stepstone = |domain| {
        if title.is_empty() {
            format!("www.stepstone.{domain}/jobs")
        } else {
            format!("www.stepstone.{domain}/jobs/{job}{}", part("in-"))
        }
    };
    let jobware = match (title.as_str(), slug(city)) {
        ("", _) => "www.jobware.de/".to_owned(),
        (role, city) if city.is_empty() => format!("www.jobware.de/jobs--fuer-{role}"),
        (role, city) => format!("www.jobware.de/jobs--fuer-{role}--in-{city}"),
    };
    let randstad = if title.is_empty() {
        "www.randstad.de/jobs/".to_owned()
    } else {
        format!("www.randstad.de/jobs/q-{title}/")
    };
    vec![
        search(
            DE,
            "Bundesagentur für Arbeit",
            "www.arbeitsagentur.de/jobsuche/suche",
            &[("was", query), ("wo", city)],
        ),
        search(DE, "LinkedIn", "www.linkedin.com/jobs/search/", &linkedin),
        search(
            DE,
            "Indeed",
            "de.indeed.com/jobs",
            &[("q", query), ("l", place)],
        ),
        search(DE, "StepStone", &stepstone("de"), &[]),
        search(DE, "XING", "www.xing.com/jobs/search", &keywords),
        site(DE, "service.bund.de", "service.bund.de/stellenangebote"),
        site(DE, "INTERAMT", "interamt.de/koop/app/stellensuche"),
        search(DE, "Jobware", &jobware, &[]),
        site(DE, "stellenanzeigen.de", "www.stellenanzeigen.de/"),
        site(DE, "meinestadt.de", "jobs.meinestadt.de/"),
        site(DE, "kimeta", "www.kimeta.de/"),
        search(
            DE,
            "English Jobs",
            "www.englishjobs.de/search",
            &[("q", &phrase)],
        ),
        search(DE, "Randstad", &randstad, &[]),
        search(
            DE,
            "Jobijoba",
            &format!("www.jobijoba.de/Stellenangebote/{job}-Jobs"),
            &[],
        ),
        site(DE, "Karriere Bund", "karriere.bund.de/"),
        site(
            DE,
            "Make it in Germany",
            "www.make-it-in-germany.com/de/arbeiten-in-deutschland/jobboerse",
        ),
        site(DE, "Jobs beim Staat", "www.jobs-beim-staat.de/"),
        site(DE, "Karriereportal Berlin", "www.berlin.de/karriereportal/"),
        site(DE, "Jobs in Berlin", "jobsinberlin.eu/"),
        site(
            DE,
            "Karriere Südwestfalen",
            "www.karriere-suedwestfalen.de/",
        ),
        site(DE, "jobstimme", "www.jobstimme.de/"),
        site(DE, "Jobbörse-direkt", "www.jobboerse-direkt.de/"),
        site(ENTRY, "Ausbildung.de", "www.ausbildung.de/"),
        site(ENTRY, "Azubiyo", "www.azubiyo.de/"),
        site(ENTRY, "AUBI-plus", "www.aubi-plus.de/"),
        site(ENTRY, "Praktikum.info", "www.praktikum.info/"),
        site(ENTRY, "Absolventa", "www.absolventa.de/jobs"),
        site(ENTRY, "StudentJob DE", "www.studentjob.de/"),
        site(ENTRY, "jobmensa", "www.jobmensa.de/"),
        site(ENTRY, "stellenwerk", "www.stellenwerk.de/"),
        site(TECH, "jobvector", "www.jobvector.de/"),
        site(TECH, "greenjobs", "www.greenjobs.de/angebote/index.html"),
        search(
            TECH,
            "academics",
            "www.academics.de/stellenanzeigen",
            &[("q", query)],
        ),
        site(TECH, "GermanTechJobs", "germantechjobs.de/"),
        site(TECH, "DEVjobs.de", "devjobs.de/jobs/search"),
        site(TECH, "heise jobs", "jobs.heise.de/"),
        site(TECH, "Golem Jobs", "jobs.golem.de/"),
        site(TECH, "get in IT", "www.get-in-it.de/"),
        site(TECH, "get in Engineering", "www.get-in-engineering.de/"),
        site(TECH, "Berlin Startup Jobs", "berlinstartupjobs.com/"),
        site(
            TECH,
            "Ärztestellen",
            "aerztestellen.aerzteblatt.de/de/stellen",
        ),
        site(TECH, "praktischArzt", "www.praktischarzt.de/"),
        site(TECH, "Pflegia", "www.pflegia.de/"),
        site(TECH, "HandwerkerStellen", "www.handwerkerstellen.de/"),
        site(TECH, "HOGAPAGE", "www.hogapage.de/jobs/"),
        site(TECH, "TalentRocket", "www.talentrocket.de/"),
        site(TECH, "GoodJobs", "goodjobs.eu/jobs"),
        site(TECH, "NachhaltigeJobs", "www.nachhaltigejobs.de/jobs"),
        site(TECH, "JOBVERDE", "www.jobverde.de/"),
        search(AT, "StepStone AT", &stepstone("at"), &[]),
        search(
            AT,
            "AMS",
            "jobs.ams.at/public/emps/jobs",
            &[("query", query), ("location", city)],
        ),
        search(
            AT,
            "karriere.at",
            &format!("www.karriere.at/jobs/{job}{}", part("")),
            &[],
        ),
        search(
            AT,
            "jobs.at",
            &format!("www.jobs.at/j/{job}{}", part("")),
            &[],
        ),
        site(AT, "hokify", "hokify.at/"),
        site(AT, "Jobbörse Republik Österreich", "www.jobboerse.gv.at/"),
        site(AT, "Stadt Wien", "jobs.wien.gv.at/stellenangebote/"),
        site(AT, "willhaben", "www.willhaben.at/jobs/"),
        site(AT, "DER STANDARD Jobs", "jobs.derstandard.at/"),
        site(AT, "METAJob", "www.metajob.at/"),
        site(AT, "jobswype", "www.jobswype.at/"),
        site(AT, "DEVjobs.at", "devjobs.at/jobs/search"),
        site(AT, "itstellen.at", "www.itstellen.at/"),
        site(AT, "English Jobs AT", "englishjobsearch.at/"),
        site(AT, "Lehrberuf.info", "www.lehrberuf.info/"),
        site(AT, "Lehrlingsportal", "www.lehrlingsportal.at/"),
        site(AT, "StudentJob AT", "www.studentjob.at/"),
        site(AT, "Unijobs", "www.unijobs.at/"),
        site(AT, "jobwald.at", "www.jobwald.at/"),
        site(AT, "salzburgerjobs.at", "www.salzburgerjobs.at/"),
        site(AT, "tirolerjobs.at", "www.tirolerjobs.at/"),
        site(AT, "steirerjobs.at", "www.steirerjobs.at/"),
        site(AT, "wienerjobs.at", "www.wienerjobs.at/"),
        site(AT, "ländlejob.at", "www.laendlejob.at/"),
        site(CH, "Job-Room", "www.job-room.ch/job-search"),
        search(
            CH,
            "jobs.ch",
            "www.jobs.ch/de/stellenangebote/",
            &[("term", query), ("location", city)],
        ),
        search(
            CH,
            "jobup.ch",
            "www.jobup.ch/fr/emplois/",
            &[("term", query), ("location", city)],
        ),
        search(
            CH,
            "JobScout24",
            "www.jobscout24.ch/de/jobs/",
            &[("term", query), ("location", city)],
        ),
        site(CH, "Stellenportal Bund CH", "jobs.admin.ch/?lang=de"),
        site(CH, "publicjobs.ch", "publicjobs.ch/"),
        site(CH, "jobagent.ch", "www.jobagent.ch/"),
        site(CH, "Jobwinner", "www.jobwinner.ch/de/"),
        site(CH, "SwissDevJobs", "swissdevjobs.ch/"),
        site(CH, "English Jobs CH", "englishjobsearch.ch/"),
        site(CH, "Yousty", "www.yousty.ch/de-CH/lehrstellen"),
        site(CH, "StudentJob CH", "www.studentjob.ch/"),
        site(CH, "medicjobs.ch", "www.medicjobs.ch/"),
        site(CH, "Gastrojob", "www.gastrojob.ch/"),
        site(CH, "Job Watch", "www.jobwatch.ch/offres/recherche"),
        site(CH, "ostjob.ch", "www.ostjob.ch/job/alle-jobs"),
        site(CH, "zentraljob.ch", "www.zentraljob.ch/job/alle-jobs"),
        site(
            CH,
            "Liechtensteinjobs",
            "www.liechtensteinjobs.li/job/alle-jobs",
        ),
        site(CH, "Job4You", "www.job4you.ch/jobsuche"),
        search(
            INTL,
            "EURES",
            "europa.eu/eures/portal/jv-se/search",
            &[("lang", "de"), ("keywordsEverywhere", query)],
        ),
        search(
            INTL,
            "Google Jobs",
            "www.google.com/search",
            &[("q", &google), ("udm", "8")],
        ),
        site(INTL, "Startup Jobs", "startup.jobs/"),
        search(
            INTL,
            "JobTeaser",
            "www.jobteaser.com/de/job-offers",
            &[("query", query)],
        ),
        site(INTL, "Glassdoor", "www.glassdoor.de/"),
        site(INTL, "Y Combinator", "www.ycombinator.com/jobs"),
        site(INTL, "EURAXESS", "euraxess.ec.europa.eu/jobs/search"),
        site(INTL, "EU Careers", "eu-careers.europa.eu/jobs_en"),
        site(INTL, "EuroBrussels", "www.eurobrussels.com/"),
        site(REMOTE, "RemoteJobs.de", "www.remotejobs.de/"),
        site(REMOTE, "Remotely.de", "www.remotely.de/"),
        site(REMOTE, "EU Remote Jobs", "euremotejobs.com/"),
        site(REMOTE, "Euro Remote", "euroremotejobs.com/"),
        site(REMOTE, "Working Nomads", "www.workingnomads.com/jobs"),
        site(REMOTE, "NoDesk", "nodesk.co/"),
        site(REMOTE, "Remote.co", "remote.co/remote-jobs"),
        site(REMOTE, "Remote.io", "remote.io/remote-jobs"),
        site(REMOTE, "Jobspresso", "jobspresso.co/remote-work/"),
        site(REMOTE, "Remote Rocketship", "www.remoterocketship.com/"),
        site(REMOTE, "RemoteFront", "www.remotefront.com/"),
        site(
            REMOTE,
            "Real Work From Anywhere",
            "www.realworkfromanywhere.com/",
        ),
        site(REMOTE, "Jobgether", "jobgether.com/remote-jobs"),
        site(REMOTE, "RemoteJobs.org", "remotejobs.org/"),
        site(REMOTE, "FlexJobs", "www.flexjobs.com/remote-jobs"),
    ]
}
