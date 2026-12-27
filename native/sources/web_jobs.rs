//! SearXNG returns snippets, not verified postings. Work only with those
//! snippets and their links. No requests to the sites in the results.

use super::policy::portal;
use crate::model::{geo, names_job, web_url};
use regex::Regex;
use std::sync::LazyLock;

pub(super) fn query(title: &str, location: &str) -> String {
    let places = super::places(location);
    // Keep qualifiers ("Halle, NRW") together, but don't require a job to
    // mention every city when several alternatives have been entered.
    let location = if places.len() > 1 {
        format!("({})", places.join(" OR "))
    } else {
        places.first().copied().unwrap_or_default().to_owned()
    };
    [
        "Stellenausschreibung",
        title.trim(),
        &location,
        r#"("jetzt bewerben" OR "m/w/d") -site:indeed.com -site:indeed.de"#,
    ]
    .into_iter()
    .filter(|s| !s.is_empty())
    .collect::<Vec<_>>()
    .join(" ")
}

fn indeed(host: &str) -> bool {
    portal(host).is_some_and(|p| p.name == "Indeed")
        || host == "indeedjobs.com"
        || host.ends_with(".indeedjobs.com")
        || host == "indeed.jobs"
        || host.ends_with(".indeed.jobs")
}

/// Search engines can ignore exclusions. Distinguish an individual job on a
/// board from the board's directory. Unknown employers use arbitrary URLs,
/// so don't require a particular domain, path or gender marker from them.
pub(crate) fn is_listing(url: &str, title: &str, body: &str) -> bool {
    let Some(link) = web_url(url) else {
        return false;
    };
    let host = link.host_str().unwrap_or_default().trim_end_matches('.');
    let title = title.trim();
    if link.scheme() != "https" || title.is_empty() || title == url || indeed(host) {
        return false;
    }

    static LIST: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"(?ix)
            \b(?:\d[\d.,]*\+?\s*(?:(?:offene|neue|aktuelle|freie|open|new)\s+)?
                (?:jobs|stellen|stellenangebote|treffer|vacancies|openings|results)
            |(?:alle|offene|aktuelle|freie|passende|weitere|neue|unsere|all|open|available)\s+
                (?:jobs|stellen|stellenangebote|positionen|positions|vacancies|openings)
            |(?:jobs|stellenangebote|stellenanzeigen)\s+(?:in|bei|für|finden|suchen|near|at|for)
            |jobsuche|stellensuche|suchergebnisse|stellenmarkt|jobbörse|stellenbörse
            |search\s+(?:jobs|results)|job\s+search)\b",
        )
        .unwrap()
    });
    // A numeric slug may also identify a saved query. Reject unambiguous
    // counts before looking for IDs. Plurals without a count need a second
    // signal, since a portal name can follow an individual job title.
    static COUNTED_ROLES: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"(?ix)\b\d[\d.,]*\+?\s+(?:[\p{L}\d+.&/\#-]+\s+){1,6}
            (?:jobs|stellen|stellenangebote|stellenanzeigen|positions|vacancies|openings)\b",
        )
        .unwrap()
    });
    static CATEGORY: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^[^|·–—]{1,90}\s(?:jobs|stellen|stellenangebote|stellenanzeigen|vacancies|openings)\b").unwrap()
    });
    static SUBSCRIBE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)\b(?:suchauftrag|jobalarm|job[- ]?alert|suchagent|suche speichern|treffer filtern)\b").unwrap()
    });
    static SINGLE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)\b(?:[mwdxf]\s*[/|:]\s*[mwdxf]|gesucht|stellenausschreibung|stellenangebot|job\s*id|kennziffer|referenznummer)\b").unwrap()
    });
    static DETAIL: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?x)
            /(?:jobdetail|job-details?|stellenangebot|stellenausschreibung|jobs/view|viewjob|job|detail)/[^/]+
            |/stellenangebote--[^/]+").unwrap()
    });
    static NUMBERED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"/[^/]*\d{6,}[^/]*$").unwrap());
    // An individual posting can end in a portal's name. Keep the list
    // check on the actual headline, and never rely on the suffix alone.
    static PORTAL_SUFFIX: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)(?:\s+[-–—]\s+|\s*[|·]\s*)(?:jobsuche(?:\s+der\s+bundesagentur\s+für\s+arbeit)?|jobs\s+bei\s+[^|·]{1,80})$").unwrap()
    });
    let path = link.path().trim_end_matches('/').to_ascii_lowercase();
    if COUNTED_ROLES.is_match(title) {
        return false;
    }
    if CATEGORY.is_match(title)
        && !SINGLE.is_match(title)
        && (path.split('/').any(|p| {
            matches!(
                p,
                "jobs"
                    | "stellen"
                    | "stellenangebote"
                    | "stellenanzeigen"
                    | "offene-stellen"
                    | "vacancies"
            )
        }) || SUBSCRIBE.is_match(body))
    {
        return false;
    }
    if LIST.is_match(title) {
        let Some(suffix) = PORTAL_SUFFIX.find(title) else {
            return false;
        };
        let headline = &title[..suffix.start()];
        if !DETAIL.is_match(&path) || !SINGLE.is_match(headline) || LIST.is_match(headline) {
            return false;
        }
    }
    let mut id = link.fragment().is_some_and(names_job);
    let mut search = false;
    for (name, value) in link.query_pairs().filter(|(_, v)| !v.is_empty()) {
        match name.to_ascii_lowercase().as_str() {
            "job" | "jobid" | "job_id" | "gh_jid" | "postingid" | "stellenid" => id = true,
            "query" | "keywords" | "search" | "what" | "q" | "suchbegriff" => search = true,
            _ => (),
        }
        if (value.contains("://") || value.starts_with("//"))
            && link
                .join(&value)
                .ok()
                .is_some_and(|u| indeed(u.host_str().unwrap_or_default().trim_end_matches('.')))
        {
            return false;
        }
    }
    if path.split('/').any(|p| {
        matches!(
            p,
            "ratgeber"
                | "karrieretipps"
                | "berufslexikon"
                | "salaries"
                | "career-advice"
                | "search-results"
                | "jobsuche"
                | "stellensuche"
                | "search"
                | "suche"
        )
    }) && !path.contains("/jobdetail/")
    {
        return false;
    }
    if id || DETAIL.is_match(&path) || NUMBERED.is_match(&path) {
        return true;
    }
    if portal(host).is_some() || search || LIST.is_match(body) && !SINGLE.is_match(title) {
        return false;
    }
    // A company's root on a hosted board lists all its openings.
    if super::detect(url).is_some_and(|source| match source.name.as_str() {
        "Lever" | "Lever EU" | "Ashby" | "Greenhouse" | "SmartRecruiters" | "Workable" => {
            path.matches('/').count() <= 1
        }
        _ => path.is_empty(),
    }) {
        return false;
    }
    let last = path.rsplit('/').next().unwrap_or_default();
    let index = matches!(
        last,
        "jobs"
            | "karriere"
            | "careers"
            | "stellen"
            | "stellenangebote"
            | "offene-stellen"
            | "vacancies"
            | "stellenanzeigen"
            | "suchergebnisse"
    );
    let heading = matches!(
        title.to_lowercase().as_str(),
        "jobs" | "stellenangebote" | "karriere" | "careers" | "suche"
    );
    !heading && (!index || SINGLE.is_match(title))
}

/// Accept only a complete place field. The atlas can find a city *inside*
/// arbitrary text, but "Berlin GmbH" and "Berlin office equipment" are not
/// themselves locations. Keep the original spelling, including postal codes.
fn city(value: &str) -> Option<&str> {
    // A trailing work schedule is common in snippets. Strip only complete
    // labels at the end, preserving city qualifiers and conflicting cities.
    static SCHEDULE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)(?:,\s*(?:vollzeit|teilzeit|full[ -]?time|part[ -]?time)\s*)+$").unwrap()
    });
    let value = value.trim().trim_end_matches(['.', '!', '…']).trim();
    let value = SCHEDULE
        .find(value)
        .map_or(value, |m| value[..m.start()].trim_end());
    if value.is_empty() || value.len() > 96 {
        return None;
    }
    let targets = geo::targets(value);
    let [target] = targets.as_slice() else {
        return None;
    };
    let prefix = value[..target.range.start].trim();
    if !prefix.is_empty() {
        // A shared postal code such as 1010 must keep its country. The
        // atlas leaves only one target if the prefix agrees with the city.
        let code = match prefix.split_once('-') {
            Some(("DE" | "CH" | "AT" | "LI", code)) => code,
            _ => prefix,
        };
        let digits = |s: &str| (4..=5).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit());
        if code.is_empty() {
            if !digits(&target.name) {
                return None;
            }
        } else {
            let town = *target.places.first()?;
            if !digits(code)
                || !geo::targets(prefix)
                    .iter()
                    .flat_map(|t| &t.places)
                    .any(|p| std::ptr::eq(*p, town))
            {
                return None;
            }
        }
    }
    let rest = value[target.range.end..].trim_start_matches(')').trim();
    if !rest.is_empty() && !rest.starts_with(',') {
        return None;
    }
    geo::canonical(value).map(|_| value)
}

/// A city in the snippet could be the head office, a client or a commute.
/// Only accept labelled fields there. A headline can also say "Koch in Bonn"
/// or "Koch (m/w/d) – Bonn". Never fill in the user's requested city.
pub(crate) fn place(title: &str, body: &str) -> Option<String> {
    static LABEL: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)\b(?:(?:arbeitsort|einsatzort|dienstort|standort|ort|location)\s*:\s*|(?:arbeitsort|einsatzort|dienstort|standort)\s+in\s+)").unwrap()
    });
    static TITLE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)(?:\s+in\s+|\s+[-–—|·]\s+|\([mwdxf]/[mwdxf]/[mwdxf]\))").unwrap()
    });
    static END: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)[\n;|·•…]|\s+[-–—]\s+|\.\s+|\s+\([mwdxf]/[mwdxf]/[mwdxf]\)").unwrap()
    });
    let mut result: Option<&str> = None;
    let mut constraints = Vec::new();
    for (pattern, text, labeled) in [
        (&*LABEL, body, true),
        (&*LABEL, title, true),
        (&*TITLE, title, false),
    ] {
        for marker in pattern.find_iter(text).take(8) {
            let tail = &text[marker.end()..];
            // The period in "St. Gallen" or "Freiburg i. Br." belongs
            // to the name. A subsequent sentence still ends the field.
            let boundary = END.find_iter(tail).find(|m| {
                !m.as_str().starts_with('.')
                    || !matches!(
                        tail[..m.start()].split_whitespace().next_back(),
                        Some("St" | "st" | "ST" | "i" | "a" | "d")
                    )
            });
            let field = &tail[..boundary.map_or(tail.len(), |m| m.start())];
            let Some(name) = city(field) else {
                // Don't infer Vienna, Austria from a short heading when
                // the job itself names Vienna, VA. A bare ambiguous name
                // can still agree with a more precise heading (Frankfurt).
                if field.len() <= 96
                    && (labeled
                        || marker.as_str().trim().eq_ignore_ascii_case("in")
                        || field.contains(','))
                {
                    if geo::explicit_foreign(field) {
                        return None;
                    }
                    if let [target] = geo::targets(field).as_slice()
                        && (target.places.len() > 1 || target.is_area())
                    {
                        constraints.push(field);
                    }
                }
                continue;
            };
            if let Some(previous) = result {
                // "Halle, NRW" is more precise than "Halle", whose usual
                // default is the namesake in Sachsen-Anhalt.
                let qualifies = |full: &str, short: &str| {
                    full.split_once(',').is_some_and(|(first, _)| {
                        crate::model::fold(first.trim()) == crate::model::fold(short)
                    })
                };
                if qualifies(name, previous) {
                    result = Some(name);
                } else if !qualifies(previous, name)
                    && geo::canonical(previous) != geo::canonical(name)
                {
                    return None;
                }
            } else {
                result = Some(name);
            }
        }
    }
    for field in constraints {
        if geo::Region::new(field, 0)?.fit(result?).inside != Some(true) {
            return None;
        }
    }
    result.map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_targets_vacancies_and_preserves_choices_and_qualifiers() {
        assert_eq!(
            query(" C++ & Rust ", " Köln, Hamburg "),
            r#"Stellenausschreibung C++ & Rust (Köln OR Hamburg) ("jetzt bewerben" OR "m/w/d") -site:indeed.com -site:indeed.de"#
        );
        assert!(query("Koch", "Halle, NRW").contains("Koch Halle, NRW ("));
        assert!(query("Koch", "").contains("Koch ("));
    }

    #[test]
    fn foreign_country_suffixes_are_never_separate_web_searches() {
        for name in [
            "Paris, France",
            "Vienna, VA, USA",
            "Berlin, Vereinigte Staaten",
        ] {
            assert_eq!(super::super::places(name), [name]);
            assert!(query("Koch", name).contains(&format!("Koch {name} (")));
        }
        let region = "Köln, NRW; Paris, Frankreich, Vienna, VA, USA; Basel, Schweiz";
        assert!(query("Koch", region).contains(
            "Koch (Köln, NRW OR Paris, Frankreich OR Vienna, VA, USA OR Basel, Schweiz)"
        ));
    }

    #[test]
    fn an_explicit_foreign_location_never_falls_back_to_a_domestic_namesake() {
        for (title, body) in [
            ("Software Engineer in Vienna", "Location: Vienna, VA, USA"),
            (
                "Software Engineer in Vienna",
                "Job location: Vienna, VA, United States · Full time",
            ),
            ("Koch in Berlin", "Arbeitsort: Berlin, USA"),
            ("Koch – Berlin", "Dienstort: Berlin, Vereinigte Staaten"),
            ("Koch in Berlin", "Arbeitsort: Paris, Frankreich"),
            ("Cook in Vienna, VA, USA", "Location: Wien"),
            ("Koch in Berlin", "Arbeitsort: Frankfurt"),
        ] {
            assert_eq!(place(title, body), None, "{title} / {body}");
        }
        for (title, body, expected) in [
            (
                "Cook in Vienna",
                "Location: Vienna, Austria",
                "Vienna, Austria",
            ),
            (
                "Koch in Wien",
                "Location: Vienna, Österreich",
                "Vienna, Österreich",
            ),
            (
                "Koch in Frankfurt am Main",
                "Standort: Frankfurt",
                "Frankfurt am Main",
            ),
            (
                "Koch in Frankfurt",
                "Arbeitsort: Frankfurt (Oder)",
                "Frankfurt (Oder)",
            ),
            (
                "Koch in Berlin",
                "Wir beliefern Kunden in den USA.",
                "Berlin",
            ),
            (
                "Koch in Köln",
                "Arbeitsort: Cologne, Germany",
                "Cologne, Germany",
            ),
            ("Koch in Halle", "Arbeitsort: Halle, NRW", "Halle, NRW"),
            (
                "Koch in Freiburg",
                "Arbeitsort: Freiburg, Schweiz",
                "Freiburg, Schweiz",
            ),
        ] {
            assert_eq!(
                place(title, body).as_deref(),
                Some(expected),
                "{title} / {body}"
            );
        }
    }

    #[test]
    fn web_postcodes_must_agree_with_the_country_and_city() {
        for (field, city) in [
            ("AT-1010 Wien", "Wien"),
            ("CH-1010 Lausanne", "Lausanne"),
            ("DE-50667 Köln", "Köln"),
            ("AT-1010", "Wien"),
        ] {
            let actual = place("Koch", &format!("Arbeitsort: {field}"));
            assert_eq!(actual.as_deref(), Some(field), "{field}");
            assert_eq!(
                geo::Region::new(city, 0).unwrap().fit(field).inside,
                Some(true),
                "{field}"
            );
        }
        for field in [
            "AT-1010 Lausanne",
            "CH-1010 Wien",
            "DE-50667 Berlin",
            "1010",
        ] {
            assert_eq!(
                place("Koch", &format!("Arbeitsort: {field}")),
                None,
                "{field}"
            );
        }
    }

    #[test]
    fn even_individual_indeed_hits_and_wrapped_links_are_skipped() {
        for address in [
            "https://de.indeed.com/jobs?q=pflege",
            "https://www.indeed.de/viewjob?jk=1",
            "https://UK.Indeed.co.uk./job/pflege",
            "https://at.indeed.com/viewjob?jk=12345678",
            "https://firma.indeedjobs.com/job/1",
            "https://www.indeed.jobs/job/1",
            "https://example.org/job/1?next=%2F%2Fde.indeed.com%2Fjob%2F1",
            "https://example.org/out?url=https%3A%2F%2Fde.indeed.com%2Fviewjob%3Fjk%3D1",
        ] {
            assert!(
                !is_listing(address, "Pflege (m/w/d)", "Jetzt bewerben"),
                "{address}"
            );
        }
    }

    #[test]
    fn role_and_city_headings_on_job_indexes_are_not_individual_postings() {
        for (path, title, body) in [
            (
                "/stellenangebote/berlin",
                "124 Pflege Jobs – Berlin",
                "Jetzt bewerben oder Suchauftrag anlegen",
            ),
            (
                "/angebote/17354123",
                "120 Nursing Jobs – Berlin",
                "Apply now",
            ),
            (
                "/pflege/berlin",
                "1.243+ Altenpflege Stellenangebote | Berlin",
                "Agentur",
            ),
            (
                "/stellenangebote/berlin",
                "Pflege Jobs – Berlin",
                "Jetzt bewerben",
            ),
            (
                "/pflege/berlin",
                "Pflege Jobs – Berlin",
                "Suchauftrag anlegen",
            ),
            ("/jobs/koeln", "IT Support Jobs (Köln)", "Jetzt bewerben"),
            (
                "/offene-stellen/berlin",
                "Pflege Stellenanzeigen | Berlin",
                "Karrierechancen",
            ),
        ] {
            assert!(
                !is_listing(&format!("https://jobs.example.org{path}"), title, body),
                "{title} · {path}"
            );
        }
        for (path, title) in [
            ("/job/42", "Pflegefachkraft (m/w/d) – Berlin"),
            ("/stellenangebote/it", "IT-Support (m/w/d) – Köln"),
            ("/job/42", "Pflegefachkraft (m/w/d) | Pflege Jobs – Berlin"),
            ("/career/rust", "Backend Developer | Jobs – Berlin"),
            ("/stellenangebote/berlin", "Pflegefachkraft (m/w/d)"),
        ] {
            assert!(
                is_listing(
                    &format!("https://jobs.example.org{path}"),
                    title,
                    "Suchauftrag anlegen"
                ),
                "{title}"
            );
        }
    }

    #[test]
    fn directories_and_search_results_are_not_individual_vacancies() {
        for (address, title, body) in [
            (
                "https://www.stepstone.de/jobs/pflege/in-berlin",
                "Pflege",
                "",
            ),
            (
                "https://www.linkedin.com/jobs/search/?keywords=koch",
                "Koch (m/w/d)",
                "",
            ),
            ("https://jobs.lever.co/kueche", "Küche", ""),
            ("https://haus.jobs.personio.de/", "Pflege", ""),
            ("https://example.org/jobs?q=koch", "Koch", ""),
            ("https://example.org/karriere", "Arbeiten bei uns", ""),
            (
                "https://example.org/jobs/berlin",
                "1.340 offene Stellen in Berlin",
                "",
            ),
            ("https://example.org/suche", "Pflege Jobs in Berlin", ""),
            (
                "https://example.org/jobs/koch",
                "Koch",
                "Alle Jobs im Überblick",
            ),
        ] {
            assert!(!is_listing(address, title, body), "{address}");
        }
    }

    #[test]
    fn individual_board_links_and_unfamiliar_employers_survive() {
        for address in [
            "https://haus.jobs.personio.de/job/246",
            "https://jobs.lever.co/kueche/koechin",
            "https://web.arbeitsagentur.de/jobsuche/jobdetail/1",
            "https://www.stepstone.de/stellenangebote--koch--123.html",
            "https://www.linkedin.com/jobs/view/42",
            "https://example.org/karriere?gh_jid=100",
            "https://example.org/jobs#/job/123",
            "https://example.org/neu",
            "https://indeed.example.co.uk/stelle",
            "https://notindeed.com/job/1",
        ] {
            assert!(
                is_listing(address, "Koch", "Gehalt und Aufgaben"),
                "{address}"
            );
        }
    }

    #[test]
    fn portal_branding_needs_an_individual_headline_and_a_detail_link() {
        let detail = "https://web.arbeitsagentur.de/jobsuche/jobdetail/1";
        let title = "Koch (m/w/d) in Bonn | Jobsuche der Bundesagentur für Arbeit";
        assert!(is_listing(detail, title, ""));
        assert!(is_listing(
            "https://example.org/job/42",
            "Koch (m/w/d) in Bonn – Jobs bei Firma",
            ""
        ));
        for (link, headline) in [
            ("https://example.org/karriere", title),
            ("https://example.org/karriere-123456", title),
            (detail, "Koch (m/w/d) – 34 Jobs in Berlin | Jobsuche"),
            (detail, "Koch | Jobsuche"),
            ("https://de.indeed.com/job/42", title),
            (
                "https://example.org/job/42?url=https%3A%2F%2Fde.indeed.com%2Fjob%2F1",
                title,
            ),
        ] {
            assert!(!is_listing(link, headline, ""), "{link}, {headline}");
        }
    }

    #[test]
    fn abbreviated_cities_and_trailing_schedules_preserve_the_place() {
        for (title, body, expected) in [
            ("Koch", "Arbeitsort: St. Gallen · Vollzeit", "St. Gallen"),
            ("Koch in St. Gallen. Jetzt bewerben", "", "St. Gallen"),
            ("Koch", "Arbeitsort: Köln, Vollzeit", "Köln"),
            ("Koch", "Dienstort: Hürth, NRW, Teilzeit.", "Hürth, NRW"),
        ] {
            assert_eq!(
                place(title, body).as_deref(),
                Some(expected),
                "{title}, {body}"
            );
        }
        for body in [
            "Arbeitsort: Köln, Berlin, Vollzeit",
            "Arbeitsort: Köln, Vollzeit, Berlin",
            "Standort: St. Gallen | Arbeitsort: Berlin",
            "Standort: Frankfurt, Teilzeit",
        ] {
            assert_eq!(place("Koch", body), None, "{body}");
        }
    }

    #[test]
    fn explicit_web_locations_are_usable_for_local_filtering() {
        for (title, body, expected) in [
            ("Koch (m/w/d) in Köln", "Hauptsitz in Berlin.", "Köln"),
            ("Koch – Leverkusen | Küche", "", "Leverkusen"),
            (
                "Koch",
                "Arbeitsort: 50667 Köln. Jetzt bewerben!",
                "50667 Köln",
            ),
            (
                "Koch",
                "Für unseren Standort in Hürth, NRW · Vollzeit",
                "Hürth, NRW",
            ),
            ("Cook", "Job location: Cologne, Germany", "Cologne, Germany"),
        ] {
            let found = place(title, body).unwrap();
            assert_eq!(found, expected);
            assert_eq!(
                geo::Region::new("Köln", 25).unwrap().fit(&found).inside,
                Some(true)
            );
        }
    }

    #[test]
    fn unrelated_ambiguous_and_conflicting_cities_do_not_establish_a_job_location() {
        for (title, body) in [
            ("Koch", "Kunden in Köln. Unsere Zentrale ist in Bonn."),
            ("Koch | Berlin GmbH", "Mehr über uns"),
            ("Koch", "Arbeitsort: Frankfurt"),
            ("Koch", "Arbeitsort: 50667 Berlin"),
            ("Koch in Berlin", "Dienstort: Hamburg"),
            ("Koch", "Location: Vienna, VA, USA"),
            ("Koch", "Standort: Remote"),
        ] {
            assert_eq!(place(title, body), None, "{title} / {body}");
        }
    }
}
