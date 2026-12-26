use super::terms;
use url::form_urlencoded::{Serializer, byte_serialize};

/// Their search takes no terms from an address, or the format is not known.
const MANUAL: &[&str] = &[
    "service.bund.de",
    "INTERAMT",
    "stellenanzeigen.de",
    "meinestadt.de",
    "kimeta",
    "jobvector",
    "greenjobs",
    "hokify",
    "Job-Room",
    "Y Combinator",
];

/// A link for the browser; the app never opens it by itself.
pub struct Portal {
    pub name: &'static str,
    pub url: String,
    /// The address carries the search term.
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
    let place = terms(region).next().unwrap_or_default();
    let remote = place.eq_ignore_ascii_case("remote");
    let city = if remote { "" } else { place };
    let mut job = slug(query);
    if job.is_empty() {
        job = "jobs".into();
    }
    let part = |prefix: &str| {
        if city.is_empty() {
            String::new()
        } else {
            format!("/{prefix}{}", slug(city))
        }
    };
    let mut links = Vec::new();
    let mut add = |name: &'static str, path: &str, params: &[(&str, &str)]| {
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
        links.push(Portal {
            name,
            filled: !MANUAL.contains(&name),
            url,
        });
    };
    let keywords = [("keywords", query), ("location", city)];
    let linkedin = [
        ("keywords", query),
        ("location", place),
        ("f_WT", if remote { "2" } else { "" }),
    ];
    add(
        "Bundesagentur für Arbeit",
        "www.arbeitsagentur.de/jobsuche/suche",
        &[("was", query), ("wo", city)],
    );
    add("LinkedIn", "www.linkedin.com/jobs/search/", &linkedin);
    add(
        "Indeed",
        "de.indeed.com/jobs",
        &[("q", query), ("l", place)],
    );
    add(
        "StepStone",
        &format!("www.stepstone.de/jobs/{job}{}", part("in-")),
        &[],
    );
    add("XING", "www.xing.com/jobs/search", &keywords);
    add("service.bund.de", "service.bund.de/stellenangebote", &[]);
    add("INTERAMT", "interamt.de/koop/app/stellensuche", &[]);
    add(
        "Jobware",
        &format!("www.jobware.de/jobs/{job}{}", part("")),
        &[],
    );
    add("stellenanzeigen.de", "www.stellenanzeigen.de/", &[]);
    add("meinestadt.de", "jobs.meinestadt.de/", &[]);
    add("kimeta", "www.kimeta.de/", &[]);
    add("jobvector", "www.jobvector.de/", &[]);
    add("greenjobs", "www.greenjobs.de/angebote/index.html", &[]);
    let phrase = if city.is_empty() {
        query.to_owned()
    } else {
        format!("{query} in {city}")
    };
    add(
        "English Jobs",
        "www.englishjobs.de/search",
        &[("q", &phrase)],
    );
    add(
        "Randstad",
        &format!("www.randstad.de/jobs/q-{job}{}/", part("")),
        &[],
    );
    add(
        "Jobijoba",
        &format!("www.jobijoba.de/Stellenangebote/{job}-Jobs"),
        &[],
    );
    add(
        "academics",
        "www.academics.de/stellenanzeigen",
        &[("q", query)],
    );
    add(
        "AMS",
        "jobs.ams.at/public/emps/jobs",
        &[("query", query), ("location", city)],
    );
    add(
        "karriere.at",
        &format!("www.karriere.at/jobs/{job}{}", part("")),
        &[],
    );
    add("jobs.at", &format!("www.jobs.at/j/{job}{}", part("")), &[]);
    add("hokify", "hokify.at/", &[]);
    add("Job-Room", "www.job-room.ch/job-search", &[]);
    add(
        "jobs.ch",
        "www.jobs.ch/de/stellenangebote/",
        &[("term", query), ("location", city)],
    );
    add(
        "jobup.ch",
        "www.jobup.ch/fr/emplois/",
        &[("term", query), ("location", city)],
    );
    add(
        "JobScout24",
        "www.jobscout24.ch/de/jobs/",
        &[("term", query), ("location", city)],
    );
    // EURES only accepts location codes.
    add(
        "EURES",
        "europa.eu/eures/portal/jv-se/search",
        &[("lang", "de"), ("keywordsEverywhere", query)],
    );
    let search = format!("{query} {place} jobs");
    add(
        "Google Jobs",
        "www.google.com/search",
        &[("q", &search), ("udm", "8")],
    );
    add(
        "Welcome to the Jungle",
        "www.welcometothejungle.com/en/jobs",
        &[("query", query), ("aroundQuery", city)],
    );
    add(
        "JobTeaser",
        "www.jobteaser.com/de/job-offers",
        &[("query", query)],
    );
    add(
        "Glassdoor",
        "www.glassdoor.de/Job/jobs.htm",
        &[("sc.keyword", query)],
    );
    add("Y Combinator", "www.ycombinator.com/jobs", &[]);
    links
}
