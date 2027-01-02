//! Earlier applications for the same job or for a similar one at the same employer.

use crate::model::{Entry, Job, target};

pub struct Prior {
    /// Set if the entry belongs to the open profile.
    pub key: Option<String>,
    pub profile: String,
    /// The same posting, not just a similar title.
    pub same: bool,
    pub text: String,
}

const LEGAL_FORMS: &[&str] = &[
    "ag", "co", "ev", "gbr", "ggmbh", "gmbh", "inc", "kg", "kgaa", "ltd", "mbh", "ohg", "se", "ug",
];

fn words(s: &str) -> Vec<String> {
    s.to_lowercase()
        .replace('ä', "ae")
        .replace('ö', "oe")
        .replace('ü', "ue")
        .replace('ß', "ss")
        .replace("e.v.", " ")
        .split(|c: char| !c.is_alphanumeric() && !matches!(c, '+' | '#'))
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect()
}

fn company(name: &str) -> Vec<String> {
    let mut words = words(name);
    words.retain(|w| !LEGAL_FORMS.contains(&w.as_str()));
    words
}

/// Words of the title without "(m/w/d)", "/in" and similar endings.
fn title(job: &Job) -> Vec<String> {
    let mut words = words(&job.title);
    words.retain(|w| {
        (w.len() > 1 || w.chars().all(|c| c.is_ascii_digit()))
            && !matches!(w.as_str(), "in" | "innen" | "gn" | "all" | "genders")
    });
    words
}

/// "Entwickler" and "Entwicklerin"
fn alike(a: &str, b: &str) -> bool {
    let (short, long) = if a.len() < b.len() { (a, b) } else { (b, a) };
    short == long || short.len() >= 5 && long.len() - short.len() <= 3 && long.starts_with(short)
}

fn same(a: &Job, b: &Job) -> bool {
    if a.generic_heading() != b.generic_heading() {
        return false;
    }
    if a.page_item() && b.page_item() {
        return a.id == b.id;
    }
    if let Some(matches) = a.same_board_posting(b) {
        return matches;
    }
    let (x, y) = (a.key(), b.key());
    let shared = x == y && !a.url.is_empty()
        || !x.contains(['?', '#']) && !y.contains(['?', '#']) && {
            let (x, y) = (target(&a.url), target(&b.url));
            !x.is_empty() && x == y
        };
    shared && (a.source.is_empty() && b.source.is_empty() || !a.link_conflicts(b))
}

fn similar(a: &Job, b: &Job, employer: &str) -> bool {
    let (x, y) = (
        company(a.employer_name(None).unwrap_or_default()),
        company(employer),
    );
    if x.is_empty() || x != y {
        return false;
    }
    let (x, y) = (title(a), title(b));
    let shared = x.iter().filter(|w| y.iter().any(|v| alike(w, v))).count();
    shared * 2 > x.len().max(y.len())
}

/// `sent` holds applications only: key in the open profile, profile name and entry.
pub fn find<'a>(
    job: &Job,
    sent: impl Iterator<Item = (Option<&'a str>, &'a str, &'a Entry)>,
) -> Vec<Prior> {
    let mut found: Vec<_> = sent
        .filter_map(|(key, profile, e)| {
            let applied = e.applied_job.as_ref().unwrap_or(&e.job);
            let employer = applied.employer_name(e.board.as_ref());
            let same = same(job, applied);
            (same || employer.is_some_and(|name| similar(job, applied, name))).then(|| Prior {
                key: key.map(str::to_owned),
                profile: profile.into(),
                same,
                text: format!(
                    "{} · {} · {} · {}",
                    if e.applied_on.is_empty() {
                        tr!("no date", "ohne Datum")
                    } else {
                        &e.applied_on
                    },
                    e.status,
                    applied.title,
                    employer
                        .unwrap_or(tr!("Employer not specified", "Arbeitgeber nicht angegeben"))
                ),
            })
        })
        .collect();
    found.sort_by_key(|p| !p.same);
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(title: &str, company: &str, url: &str) -> Entry {
        Entry {
            job: Job {
                title: title.into(),
                company: company.into(),
                url: url.into(),
                ..Default::default()
            },
            status: "Beworben".into(),
            applied_on: "2026-12-01".into(),
            ..Default::default()
        }
    }

    #[test]
    fn earlier_applications_use_the_original_fragment_and_snapshot() {
        let first = "https://example.org/jobs#/job/101";
        let second = "https://example.org/jobs#/job/102";
        let mut saved = entry("Vertrieb", "Heute", second);
        saved.applied_job = Some(entry("Koch", "Nord", first).job);
        let hits = |job: Job| find(&job, [(None, "Alt", &saved)].into_iter());
        let exact = hits(entry("Koch", "Nord", first).job);
        assert_eq!(exact.len(), 1);
        assert!(exact[0].same && exact[0].text.ends_with("Koch · Nord"));
        let another = hits(entry("Koch", "Nord", second).job);
        assert_eq!(another.len(), 1);
        assert!(!another[0].same);
        assert!(hits(entry("Vertrieb", "Heute", second).job).is_empty());
    }

    #[test]
    fn two_postings_on_the_same_list_are_not_the_same_application() {
        let mut a = entry("Koch", "Küche", "https://example.org/jobs").job;
        a.source = "Manuell".into();
        a.id = "page:abc:1".into();
        let mut b = a.clone();
        assert!(same(&a, &b));
        b.id = "page:def:2".into();
        assert!(!same(&a, &b));
        assert!(similar(&a, &b, "Küche"));
    }

    #[test]
    fn a_previous_page_heading_is_not_evidence_of_an_application_for_a_specific_role() {
        let url = "https://example.org/stelle";
        let mut old = entry("Stellenangebote", "example.org", url);
        old.job.source = "SearXNG".into();
        let mut current = entry("Koch", "Nord", url).job;
        current.source = "Lever".into();
        current.id = "Lever:test:1".into();
        assert!(find(&current, [(None, "Zweites", &old)].into_iter()).is_empty());
    }

    #[test]
    fn repeated_applications_are_found_across_spellings() {
        let job = entry(
            "Softwareentwickler (m/w/d) Rust",
            "Müller GmbH",
            "https://example.org/jobs/1",
        )
        .job;
        let hits = |e: Entry| {
            let found = find(&job, [(None, "Zweites", &e)].into_iter());
            found.first().map(|p| (p.same, p.text.clone()))
        };
        let similar = hits(entry("Softwareentwicklerin Rust", "Mueller", "")).unwrap();
        assert!(!similar.0 && similar.1.starts_with("2026-12-01 · Beworben"));
        // The same page, whatever title and employer say.
        let same = hits(entry("Dev", "", "https://example.org/jobs/1/?utm_source=x"));
        assert!(same.unwrap().0);
        for other in [
            entry("Softwareentwickler Rust", "Meier GmbH", ""),
            entry("Buchhalter", "Müller GmbH", ""),
            entry("Softwareentwickler Rust", "", ""),
            entry(
                "Leitung Buchhaltung",
                "Müller",
                "https://example.org/jobs/2",
            ),
        ] {
            assert!(hits(other.clone()).is_none(), "{:?}", other.job.title);
        }
        // Addresses that need their query may hold different jobs.
        let a = entry("A", "", "https://example.org/jobs?id=1").job;
        assert!(!super::same(
            &a,
            &entry("A", "", "https://example.org/jobs?id=2").job
        ));
        assert!(super::same(
            &a,
            &entry("B", "", "https://example.org/jobs?id=1").job
        ));
    }
}
