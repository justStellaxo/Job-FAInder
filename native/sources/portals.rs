use url::form_urlencoded::{Serializer, byte_serialize};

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

/// Link targets only. INTERAMT and Y Combinator require manual search on site.
pub fn portals(query: &str, location: &str) -> Vec<(String, String)> {
    let query = query.trim();
    let location = location.trim();
    let city = location.split(',').next().unwrap_or_default().trim();
    let mut job = slug(query);
    if job.is_empty() {
        job = "jobs".into();
    }
    let place = slug(city);
    let region = if place.is_empty() {
        String::new()
    } else {
        format!("/{place}")
    };
    let mut links = Vec::with_capacity(28);
    let mut add = |name: &str, path: &str, params: &[(&str, &str)]| {
        let mut url = format!("https://{path}");
        if !params.is_empty() {
            url.push('?');
            url.push_str(&Serializer::new(String::new()).extend_pairs(params).finish());
        }
        links.push((name.into(), url));
    };
    let keywords = [("keywords", query), ("location", location)];
    let mut linkedin = keywords.to_vec();
    if location.eq_ignore_ascii_case("remote") {
        linkedin.push(("f_WT", "2"));
    }
    add("LinkedIn", "www.linkedin.com/jobs/search/", &linkedin);
    add(
        "Indeed",
        "www.indeed.com/jobs",
        &[("q", query), ("l", location)],
    );
    add("StepStone", "www.stepstone.de/jobs", &keywords);
    add("XING", "www.xing.com/jobs/search", &keywords);
    add(
        "Bundesagentur für Arbeit",
        "www.arbeitsagentur.de/jobsuche/suche",
        &[("was", query), ("wo", city)],
    );
    add(
        "Jobware",
        &format!("www.jobware.de/jobs/{job}{region}"),
        &[],
    );
    add(
        "English Jobs",
        &format!("www.englishjobs.de/jobs/{job}"),
        &[],
    );
    add("Randstad", &format!("www.randstad.de/jobs/q-{job}/"), &[]);
    add(
        "Jobijoba",
        &format!("www.jobijoba.de/Stellenangebote/{job}-Jobs"),
        &[],
    );
    add("academics", "www.academics.de/jobs", &[("q", query)]);
    add("INTERAMT", "interamt.de/koop/app/stellensuche", &[]);
    add("karriere.at", &format!("www.karriere.at/jobs/{job}"), &[]);
    add(
        "jobs.ch",
        "www.jobs.ch/de/stellenangebote/",
        &[("term", query)],
    );
    add("jobup.ch", "www.jobup.ch/fr/emplois/", &[("term", query)]);
    add(
        "JobScout24",
        &format!("www.jobscout24.ch/de/jobs/{job}/"),
        &[],
    );
    add(
        "EURES",
        "europa.eu/eures/portal/jv-se/search",
        &[("lang", "de"), ("keywordsEverywhere", query)],
    );
    let search = format!("{query} {location} jobs");
    add(
        "Google Jobs",
        "www.google.com/search",
        &[("q", &search), ("udm", "8")],
    );
    add(
        "Welcome to the Jungle",
        "www.welcometothejungle.com/en/jobs",
        &[("query", query)],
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
    add(
        "Dice",
        "www.dice.com/jobs",
        &[("q", query), ("location", location)],
    );
    add("Y Combinator", "www.ycombinator.com/jobs", &[]);
    add(
        "jobs.ac.uk",
        "www.jobs.ac.uk/search/",
        &[("keywords", query)],
    );
    add(
        "NHS Jobs",
        "www.jobs.nhs.uk/candidate/search/results",
        &[("keyword", query)],
    );
    add("Reed", &format!("www.reed.co.uk/jobs/{job}-jobs"), &[]);
    add("USAJOBS", "www.usajobs.gov/Search/Results", &[("k", query)]);
    add(
        "GovernmentJobs",
        "www.governmentjobs.com/jobs",
        &[("keyword", query)],
    );
    add("SEEK", &format!("www.seek.com.au/{job}-jobs"), &[]);
    links
}
