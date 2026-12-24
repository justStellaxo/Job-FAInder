//! Points out probable repeats of one vacancy. Nothing is merged, so status, notes and
//! drafts always stay with the entry they were written for.

use super::matching::fold;
use super::{Job, Workspace, target};
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

static MARKERS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\(?\b(?:[mwfdxi](?:\s?[/|,*]\s?(?:[mwfdxi]|gn|divers))+|all genders|gn)\b\)?|[*:_/]-?in(?:nen)?\b|\(in(?:nen)?\)",
    )
    .unwrap()
});
const LEGAL_FORMS: &[&str] = &[
    "ab",
    "ag",
    "bv",
    "co",
    "corp",
    "corporation",
    "ek",
    "ev",
    "gbr",
    "ggmbh",
    "gmbh",
    "inc",
    "kg",
    "kgaa",
    "limited",
    "llc",
    "llp",
    "ltd",
    "mbh",
    "ohg",
    "oy",
    "plc",
    "sa",
    "sarl",
    "se",
    "srl",
    "ug",
];
const NO_PLACE: &[&str] = &["de", "deutschland", "germany", "hybrid", "remote"];

fn tokens(s: &str) -> Vec<String> {
    s.split(|c: char| !c.is_alphanumeric() && !matches!(c, '+' | '#'))
        .map(str::to_owned)
        .filter(|s| !s.is_empty())
        .collect()
}

/// Title, employer and place without spelling differences. `None` without title or employer.
fn identity(job: &Job) -> Option<String> {
    let title = tokens(&fold(&MARKERS.replace_all(&job.title, " "))).join(" ");
    let mut company = tokens(&fold(&job.company).replace("e.v.", " ").replace("e.k.", " "));
    let name = company
        .iter()
        .rposition(|w| !LEGAL_FORMS.contains(&w.as_str()))?;
    company.truncate(name + 1);
    // "GmbH & Co. KG" ends with several forms, "Co" inside a name stays.
    let mut place = tokens(&fold(&job.location));
    place.retain(|w| !NO_PLACE.contains(&w.as_str()));
    place.sort();
    place.dedup();
    (!title.is_empty()).then(|| format!("{title}|{}|{}", company.join(" "), place.join(" ")))
}

/// The same page under another host or with "/apply". Addresses that need their query
/// may hold different jobs.
fn page(job: &Job) -> Option<String> {
    let page = target(&job.url);
    (!page.is_empty() && !job.key().contains('?')).then_some(page)
}

fn vocabulary(text: &str) -> HashSet<String> {
    tokens(&text.to_lowercase())
        .into_iter()
        .filter(|w| w.chars().count() > 3)
        .collect()
}

/// Snippets are too short to contradict; longer texts must share most of their words.
fn similar(a: &HashSet<String>, b: &HashSet<String>) -> bool {
    let shorter = a.len().min(b.len());
    shorter < 20 || a.intersection(b).count() * 10 >= shorter * 6
}

impl Workspace {
    /// Keys of probable repeats for every affected entry.
    pub fn duplicates(&self) -> HashMap<String, Vec<String>> {
        let mut groups: HashMap<String, Vec<&String>> = HashMap::new();
        for (key, e) in &self.entries {
            for identity in [identity(&e.job), page(&e.job)].into_iter().flatten() {
                groups.entry(identity).or_default().push(key);
            }
        }
        let mut found: HashMap<String, Vec<String>> = HashMap::new();
        for keys in groups.values_mut().filter(|keys| keys.len() > 1) {
            // Mass postings of one employer: a few links are enough.
            keys.truncate(20);
            let texts: Vec<_> = keys
                .iter()
                .map(|k| vocabulary(&self.entries[*k].job.description))
                .collect();
            for (i, a) in keys.iter().enumerate() {
                for (j, b) in keys.iter().enumerate() {
                    if i != j && similar(&texts[i], &texts[j]) {
                        let links = found.entry((*a).clone()).or_default();
                        if !links.contains(b) {
                            links.push((*b).clone());
                        }
                    }
                }
            }
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(source: &str, title: &str, company: &str, location: &str, text: &str) -> Job {
        Job {
            id: format!("{source}:{title}:{location}:{}", text.len()),
            source: source.into(),
            title: title.into(),
            company: company.into(),
            location: location.into(),
            description: text.into(),
            ..Default::default()
        }
    }

    #[test]
    fn repeats_are_linked_and_different_jobs_stay_separate() {
        let text = "Wundversorgung Medikamente Dokumentation Angehörige Schichtdienst Zuschläge Einarbeitung Fortbildung Betriebsrente Kantine Parkplatz Urlaub Teamleitung Station Klinik Geriatrie Examen Ausbildung Freude Verantwortung Hygiene Visite";
        let other = "Operationssaal Instrumente Narkose Anästhesie Chirurgie Bereitschaft Rufdienst Sterilgut Lagerung Patienten Vorbereitung Nachbereitung Assistenz Fachweiterbildung Tarifvertrag Kinderbetreuung Jobticket Wohnraum Umzug Notfall Schockraum Ambulanz";
        let mut w = Workspace::default();
        let mut add = |j: Job| w.add(j, None).unwrap();
        let a = add(job(
            "Personio",
            "Pflegefachkraft (m/w/d)",
            "Klinik Nord GmbH & Co. KG",
            "Köln",
            text,
        ));
        let b = add(job(
            "Arbeitnow",
            "PFLEGEFACHKRAFT",
            "klinik nord",
            "Koeln, Deutschland",
            text,
        ));
        for j in [
            job("Arbeitnow", "Pflegefachkraft", "Klinik Nord", "Bonn", text),
            job("Arbeitnow", "Pflegefachkraft", "Klinik Süd", "Köln", text),
            job(
                "Arbeitnow",
                "Pflegefachkraft Nachtdienst",
                "Klinik Nord",
                "Köln",
                text,
            ),
            job("Jobicy", "Pflegefachkraft", "Klinik Nord", "Köln", other),
            job("Jobicy", "Pflegefachkraft", "", "Köln", text),
        ] {
            add(j);
        }
        let found = w.duplicates();
        assert_eq!(found.len(), 2, "{found:?}");
        assert_eq!(found[&a], std::slice::from_ref(&b));
        assert_eq!(found[&b], std::slice::from_ref(&a));
        assert_eq!(w.entries.len(), 7);
    }

    #[test]
    fn web_hits_point_to_the_same_posting() {
        let mut w = Workspace::default();
        for (source, url) in [
            ("Greenhouse", "https://job-boards.greenhouse.io/x/jobs/1"),
            (
                "SearXNG",
                "https://boards.greenhouse.io/x/jobs/1?gh_src=abc",
            ),
            ("SearXNG", "https://boards.greenhouse.io/x/jobs/2"),
            ("Lever", "https://example.org/jobs?id=1"),
            ("Lever", "https://example.org/jobs?id=2"),
        ] {
            let mut j = job(source, url, "", "", "Kurz");
            j.url = url.into();
            w.add(j, None);
        }
        assert_eq!((w.entries.len(), w.duplicates().len()), (5, 2));
    }

    #[test]
    fn titles_and_employers_are_normalised() {
        let same = |a: (&str, &str), b: (&str, &str)| {
            let id = |(t, c)| identity(&job("", t, c, "", ""));
            assert_eq!(id(a), id(b), "{a:?} {b:?}");
        };
        same(
            ("Entwickler*in (w/m/d)", "Müller AG"),
            ("Entwickler", "Mueller"),
        );
        same(("Koch / m/w/x", "Hilfe e.V."), ("Koch", "Hilfe"));
        same(("Koch (all genders)", "X Inc."), ("Koch:in", "X"));
        assert_ne!(
            identity(&job("", "C++ Entwickler", "X", "", "")),
            identity(&job("", "C# Entwickler", "X", "", ""))
        );
    }
}
