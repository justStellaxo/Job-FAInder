//! Jobs the user adds: from a portal, without a link, on own initiative or from a table.

use super::*;

/// Key and entry for a job from outside the sources; `None` if its link is already known.
pub fn outside(
    profile: &Profile,
    known: impl Fn(&str) -> bool,
    mut e: Entry,
) -> Option<(String, Entry)> {
    if e.job.source.is_empty() {
        e.job.source = "Manuell".into();
    }
    e.job.settle_mode();
    e.prepare_facts();
    let key = if web_url(&e.job.url).is_some() {
        if !e.job.page_item() {
            e.job.id = e.job.key();
        }
        if known(&e.job.id) {
            return None;
        }
        e.job.id.clone()
    } else {
        // Without a link nothing identifies the job, so two of them never share a key.
        e.job.url.clear();
        let mut number = Utc::now().timestamp_micros();
        loop {
            e.job.id = number.to_string();
            if !known(&e.job.key()) {
                break e.job.key();
            }
            number += 1;
        }
    };
    e.rate(profile);
    e.first_seen = Local::now().date_naive().to_string();
    if sent(&e.status) {
        e.applied_job = Some(e.job.clone());
    }
    Some((key, e))
}

const KNOWN: &str =
    "Diese Stelle ist bereits unter „Treffer“ gespeichert. Die Eingaben bleiben hier stehen.";

struct Hint<'a> {
    key: &'a String,
    old: &'a Entry,
    shared_link: bool,
}

/// Storage keys may outlive a provider's old URL. Compare current links,
/// including entries with secondary keys, before completing a search hint.
fn hint_at<'a>(w: &'a Workspace, job: &Job) -> Result<Option<Hint<'a>>> {
    if job.url.is_empty() || job.page_item() {
        return Ok(None);
    }
    let url = job.key();
    let same: Vec<_> = w
        .entries
        .iter()
        .filter(|(_, e)| e.job.key() == url)
        .collect();
    let shared_link = same.len() > 1;
    let (key, old) = match same.as_slice() {
        [] => return Ok(None),
        [only] => *only,
        _ => {
            const AMBIGUOUS: &str = "Für diesen Link sind mehrere Stellen gespeichert. Bitte Titel, Arbeitgeber und Ort prüfen oder einen eindeutigen Link verwenden. Die Eingaben bleiben hier stehen.";
            // A saved full posting can also make the choice ambiguous. Never
            // choose an excerpt just because it is the only editable entry.
            let mut matching = same
                .iter()
                .copied()
                .filter(|(_, e)| !e.job.hint_disagrees(job));
            let (key, old) = matching.next().context(crate::language::label(AMBIGUOUS))?;
            // A generic heading can be compatible without identifying a job.
            ensure!(
                matching.next().is_none()
                    && old.job.excerpt()
                    && !job.title.trim().is_empty()
                    && !job.hint_disagrees(&old.job),
                crate::language::label(AMBIGUOUS)
            );
            (key, old)
        }
    };
    Ok(Some(Hint {
        key,
        old,
        shared_link,
    }))
}

fn complete_hint(old: &Entry, mut job: Job, origin: &str, profile: &Profile) -> Result<Entry> {
    let hint = &old.job;
    ensure!(
        hint.excerpt() && !job.excerpt(),
        crate::language::label(KNOWN)
    );
    // A public page without hiringOrganization falls back to the host.
    // Never use that fallback in place of a company already named by the feed.
    let url = web_url(&job.url);
    let host = url.as_ref().and_then(|u| u.host_str()).unwrap_or_default();
    if job.source == "Manuell" && job.company == host {
        job.company.clear();
    }
    if job.company.trim().is_empty() {
        let employer = old.employer().filter(|name| {
            !name.starts_with("Siehe Anzeige")
                && *name != "latest"
                && *name != host
                && *name != host.trim_start_matches("www.")
        });
        job.company = employer
            .context(tr!(
                "Enter the employer from the full listing.",
                "Bitte den Arbeitgeber aus der vollständigen Anzeige eintragen."
            ))?
            .into();
    }
    job.fill_missing(hint);
    ensure!(
        job.has_description()
            && job
                .description
                .split_whitespace()
                .ne(hint.description.split_whitespace()),
        tr!(
            "Add the full job description. Your current job lead will be kept.",
            "Bitte den vollständigen Anzeigentext ergänzen. Der bisherige Suchhinweis bleibt erhalten."
        )
    );
    ensure!(
        !job.title.trim().is_empty() && !job.company.trim().is_empty(),
        tr!(
            "Enter title and employer.",
            "Titel und Arbeitgeber eintragen."
        )
    );
    let mut updated = old.clone();
    updated.original_hint = Some(Box::new(hint.clone()));
    let source = if old.origin.is_empty() {
        &hint.source
    } else {
        &old.origin
    };
    log(
        &mut updated,
        tr_format!(
            "Updated the job lead from “{source}” with the reviewed listing.",
            "Suchhinweis aus „{source}“ durch die geprüfte Anzeige ergänzt."
        ),
    );
    if matches!(hint.source.as_str(), "SearXNG" | "Websuche" | "Jobalarm") {
        job.source = "Manuell".into();
        job.id = job.key();
        updated.board = None;
        if !origin.is_empty() {
            origin.clone_into(&mut updated.origin);
        } else if updated.origin.is_empty() {
            updated.origin.clone_from(source);
        }
    } else {
        // Keep the provider's id, country, link and licence for display,
        // exports and matching later refreshes (including after a restart).
        job.source.clone_from(&hint.source);
        job.id.clone_from(&hint.id);
        job.url.clone_from(&hint.url);
        job.details.completed_excerpt = true;
        updated.corrected_location =
            !hint.location.trim().is_empty() && job.location != hint.location;
        if updated.origin.is_empty() {
            origin.clone_into(&mut updated.origin);
        }
    }
    job.settle_mode();
    if job.mode() == Mode::Unknown && Mode::detect(&job.description) == Mode::Unknown {
        job.work_mode = Some(hint.mode());
        job.remote = matches!(hint.mode(), Mode::Remote | Mode::Hybrid);
    }
    updated.job = job;
    updated.prepare_facts();
    updated.matching = None;
    updated.rate(profile);
    Ok(updated)
}

/// A decision is valid for one input, posting and profile only.
#[derive(Debug)]
pub(in crate::ui) struct Comparison {
    pub profile: i64,
    pub shared_link: bool,
    pub key: String,
    pub previous: Job,
    pub status: String,
    pub entered: Job,
    pub origin: String,
}

#[derive(Debug)]
pub(in crate::ui) enum Outcome {
    Saved,
    Compare(Box<Comparison>),
}

#[derive(Clone, Copy)]
pub(in crate::ui) enum Decision {
    Same,
    Separate,
}

impl Comparison {
    pub(in crate::ui) fn current(&self, app: &App) -> bool {
        self.profile == app.id
            && app
                .w
                .entries
                .get(&self.key)
                .is_some_and(|e| e.job == self.previous)
            && self.status == app.w.task_status(&self.key)
            && matches!(hint_at(&app.w, &self.entered), Ok(Some(hint))
                if hint.shared_link == self.shared_link && hint.key == &self.key)
    }
}

impl App {
    /// A new posting cannot inherit facts, drafts or notes from a former tenant of its URL.
    fn own_entry(&self, job: Job, origin: &str, initiative: bool) -> Result<(String, Entry)> {
        ensure!(
            !job.title.trim().is_empty() && !job.company.trim().is_empty(),
            tr!(
                "Enter title and employer.",
                "Titel und Arbeitgeber eintragen."
            )
        );
        let mut e = Entry {
            job,
            status: "Merkliste".into(),
            origin: origin.trim().into(),
            initiative,
            ..Default::default()
        };
        let link = if e.job.url.is_empty() {
            tr!("no link", "ohne Link")
        } else {
            &e.job.url
        };
        let text = tr_format!("Added manually: {link}", "Selbst erfasst: {link}");
        log(&mut e, text);
        outside(&self.w.profile, |k| self.w.entries.contains_key(k), e)
            .context(crate::language::label(KNOWN))
    }

    pub(in crate::ui) fn capture(
        &mut self,
        job: Job,
        origin: &str,
        initiative: bool,
    ) -> Result<Outcome> {
        self.capture_reviewed(job, origin, initiative, None)
    }

    pub(in crate::ui) fn capture_reviewed(
        &mut self,
        mut job: Job,
        origin: &str,
        initiative: bool,
        reviewed: Option<(&Comparison, Decision)>,
    ) -> Result<Outcome> {
        const CHANGED: &str = "Die Angaben haben sich geändert. Bitte die Stelle erneut prüfen.";
        if let Some((review, _)) = reviewed {
            ensure!(
                !initiative
                    && review.current(self)
                    && review.entered == job
                    && review.origin == origin,
                crate::language::label(CHANGED)
            );
        }
        let entered_url = std::mem::take(&mut job.url);
        job.url = entered_url.trim().into();
        if initiative && job.title.trim().is_empty() {
            job.title = "Initiativbewerbung".into();
        }
        ensure!(
            job.url.is_empty() || web_url(&job.url).is_some(),
            "Link vollständig mit https:// eintragen oder das Feld leer lassen."
        );
        let (key, e) = if let Some(hint) = hint_at(&self.w, &job)? {
            let Hint {
                key,
                old,
                shared_link,
            } = hint;
            ensure!(!initiative, crate::language::label(KNOWN));
            let mut updated = complete_hint(old, job.clone(), origin.trim(), &self.w.profile)?;
            let mismatch = old.job.hint_disagrees(&updated.job);
            if let Some((review, _)) = reviewed {
                ensure!(
                    (shared_link || mismatch)
                        && review.shared_link == shared_link
                        && &review.key == key,
                    crate::language::label(CHANGED)
                );
            } else if shared_link || mismatch {
                job.url = entered_url;
                return Ok(Outcome::Compare(Box::new(Comparison {
                    profile: self.id,
                    shared_link,
                    key: key.clone(),
                    previous: old.job.clone(),
                    status: self.w.task_status(key).into(),
                    entered: job,
                    origin: origin.into(),
                })));
            }
            if matches!(reviewed, Some((_, Decision::Separate))) {
                ensure!(
                    job.employer_name(None).is_some(),
                    tr!(
                        "Enter the employer for the additional job manually.",
                        "Bitte für die weitere Stelle den Arbeitgeber von Hand eintragen."
                    )
                );
                job.source = "Manuell".into();
                job.assign_page_id(&job.key(), "");
                self.own_entry(job, origin, false)?
            } else {
                if shared_link {
                    log(
                        &mut updated,
                        tr!(
                            "Confirmed the job lead among jobs with the same link.",
                            "Suchhinweis unter mehreren Stellen mit demselben Link bestätigt."
                        )
                        .into(),
                    );
                } else if mismatch {
                    log(
                        &mut updated,
                        tr!(
                            "Differences reviewed and same job confirmed.",
                            "Abweichende Angaben geprüft und dieselbe Stelle bestätigt."
                        )
                        .into(),
                    );
                }
                if old.status == "Neu" && self.w.task_status(key) == "Neu" {
                    updated.decision_revision = self
                        .w
                        .group(key)
                        .iter()
                        .map(|k| self.w.entries[k].decision_revision)
                        .max()
                        .unwrap_or_default()
                        .saturating_add(1);
                    set_status(&mut updated, "Merkliste");
                }
                (key.clone(), updated)
            }
        } else {
            ensure!(reviewed.is_none(), crate::language::label(CHANGED));
            self.own_entry(job, origin, initiative)?
        };
        self.db.save_entry(self.id, &key, &e)?;
        self.unsaved.remove(&key);
        self.w.capture(key.clone(), e);
        self.detail.invalidate();
        self.view.basis = None;
        self.error.clear();
        self.status = tr!("Job saved", "Stelle gespeichert").into();
        self.open_profile_results(None);
        self.select(Some(key));
        Ok(Outcome::Saved)
    }
}

#[test]
fn jobs_without_a_link_stay_apart() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = App::new(Store::open(dir.path())?, false)?;
    app.new_name = "Test".into();
    app.create()?;
    let job = |title: &str, url: &str| Job {
        title: title.into(),
        company: "Beispiel GmbH".into(),
        url: url.into(),
        ..Default::default()
    };
    app.capture(job("Gärtner", ""), "Aushang", false)?;
    let first = app.selected.clone().unwrap();
    app.capture(job("Gärtner", ""), "Aushang", false)?;
    app.capture(job("", ""), "", true)?;
    app.capture(job("Koch", "https://example.org/1?utm_source=a"), "", false)?;
    assert!(
        app.capture(job("Koch", "https://example.org/1"), "", false)
            .is_err()
    );
    assert!(
        app.capture(job("Koch", "example.org/1"), "", false)
            .is_err()
    );
    assert!(app.capture(job("", ""), "", false).is_err());
    let w = app.db.load(app.id)?;
    assert_eq!(w.entries.len(), 4);
    for (key, e) in &w.entries {
        assert_eq!(*key, e.job.key());
    }
    let e = &w.entries[&first];
    let today = Local::now().date_naive().to_string();
    assert_eq!((e.origin.as_str(), &e.first_seen), ("Aushang", &today));
    let initiative = w.entries.values().find(|e| e.initiative).unwrap();
    assert_eq!(initiative.job.title, "Initiativbewerbung");
    Ok(())
}

#[test]
fn completed_provider_hints_keep_their_credit_application_and_text_after_refresh() -> Result<()> {
    for source in [
        "Karriere.NRW",
        "Adzuna",
        "Nomado24",
        "Euro Remote Talent",
        "Remote Backend Jobs",
    ] {
        let dir = tempfile::tempdir()?;
        let mut app = App::new(Store::open(dir.path())?, false)?;
        app.new_name = "Test".into();
        app.create()?;
        app.w.profile.skills = "Rust".into();
        app.persist_profile()?;
        let board = Some(Source::new(
            source,
            if source == "Adzuna" { "de" } else { "" },
        ));
        let hint = Job {
            id: format!("{source}:latest:123"),
            source: source.into(),
            title: "Entwicklung".into(),
            company: "Beispiel GmbH".into(),
            location: "Bonn".into(),
            url: "https://example.org/stelle?job=123".into(),
            description: "Kurz".into(),
            details: Metadata {
                published: "2026-03-01".into(),
                expires: "2099-03-01".into(),
                salary: "58000 EUR".into(),
                contract: "Vollzeit".into(),
                ..Default::default()
            },
            ..Default::default()
        };
        let key = app.w.add(hint.clone(), board.clone()).unwrap();
        let entry = app.w.entries.get_mut(&key).unwrap();
        let original = entry.job.clone();
        entry.status = "Beworben".into();
        entry.applied_job = Some(original.clone());
        entry.applied_on = "2026-03-02".into();
        entry.notes = "Rückfrage".into();
        entry.origin = "Bisheriger Fundort".into();
        let full = Job {
            url: format!("{}&utm_source=mail", hint.url),
            description: "Sie entwickeln in Rust. Homeoffice möglich.".into(),
            ..Default::default()
        };
        app.capture(full.clone(), "", false)?;
        assert_eq!(app.selected.as_ref(), Some(&key));
        assert!(app.capture(full.clone(), "", false).is_err());
        let mut w = app.db.load(app.id)?;
        let mut next = hint.clone();
        next.description = "Neuer Ausschnitt".into();
        next.details.expires = "2099-04-01".into();
        assert_eq!(w.add(next, board.clone()).as_ref(), Some(&key));
        assert_eq!(w.entries.len(), 1);
        assert!(w.changes.fresh.is_empty());
        let e = &w.entries[&key];
        assert_eq!(e.job.source, source);
        assert_eq!(e.board, board);
        assert_eq!(e.job.id, hint.id);
        assert_eq!(e.job.location, "Bonn");
        assert_eq!(e.job.details.salary, "58000 EUR");
        assert_eq!(e.job.details.published, "2026-03-01");
        assert_eq!(e.job.details.contract, "Vollzeit");
        assert_eq!(e.job.details.expires, "2099-04-01");
        assert!(!e.job.excerpt());
        assert_eq!(e.job.description, full.description);
        assert_eq!(e.job.mode(), Mode::Remote);
        assert_eq!(e.score, 100);
        assert!(
            e.reasons
                .iter()
                .any(|r| r.starts_with("In der Anzeige: rust"))
        );
        assert_eq!(e.original_hint.as_deref(), Some(&original));
        assert_eq!(e.applied_job.as_ref(), Some(&original));
        assert_eq!(e.applied_on, "2026-03-02");
        assert_eq!(e.status, "Beworben");
        assert_eq!(e.origin, "Bisheriger Fundort");
        assert_eq!(e.notes, "Rückfrage");
        if source == "Karriere.NRW" {
            assert!(crate::store::csv([e]).contains(sources::NRW_LICENSE));
        }
    }
    Ok(())
}

#[test]
fn completing_a_moved_hint_uses_the_current_url_and_preserves_the_storage_key() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = App::new(Store::open(dir.path())?, false)?;
    app.new_name = "Test".into();
    app.create()?;
    let mut hint = Job {
        source: "Karriere.NRW".into(),
        id: "Karriere.NRW:latest:1".into(),
        title: "Koch".into(),
        company: "Küche".into(),
        url: "https://example.org/alt".into(),
        ..Default::default()
    };
    let board = Some(Source::new("Karriere.NRW", ""));
    let key = app.w.add(hint.clone(), board.clone()).unwrap();
    let mut pasted = Job {
        url: hint.url.clone(),
        description: "Wir suchen einen Koch für die Kantine.".into(),
        ..Default::default()
    };
    hint.url = "https://example.org/neu".into();
    assert_eq!(app.w.add(hint.clone(), board).as_ref(), Some(&key));
    assert!(app.capture(pasted.clone(), "", false).is_err());
    pasted.url = hint.url;
    app.capture(pasted, "", false)?;
    assert_eq!(app.selected.as_ref(), Some(&key));
    assert_eq!(app.db.load(app.id)?.entries.len(), 1);
    Ok(())
}

#[test]
fn ambiguous_links_and_unchanged_snippets_cannot_complete_a_hint() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = App::new(Store::open(dir.path())?, false)?;
    app.new_name = "Test".into();
    app.create()?;
    let mut hint = Job {
        source: "Nomado24".into(),
        id: "Nomado24:latest:1".into(),
        title: "Koch".into(),
        company: "Küche".into(),
        description: "Ein Ausschnitt".into(),
        url: "https://example.org/jobs".into(),
        ..Default::default()
    };
    let board = Some(Source::new("Nomado24", ""));
    let first = app.w.add(hint.clone(), board.clone()).unwrap();
    let mut pasted = Job {
        source: "Manuell".into(),
        description: " Ein\nAusschnitt ".into(),
        ..hint.clone()
    };
    assert!(app.capture(pasted.clone(), "", false).is_err());
    hint.id = "Nomado24:latest:2".into();
    hint.url.push_str("?utm_medium=test");
    let second = app.w.add(hint, board).unwrap();
    assert_ne!(first, second);
    pasted.description = "Wir suchen einen Koch für die Kantine.".into();
    let error = app.capture(pasted, "", false).unwrap_err();
    assert!(error.to_string().contains("mehrere"));
    assert!(app.w.entries.values().all(|e| e.job.excerpt()));
    Ok(())
}

#[test]
fn a_known_external_link_accepts_pasted_text_without_losing_its_history() -> Result<()> {
    for source in ["SearXNG", "Jobalarm", "Websuche"] {
        let dir = tempfile::tempdir()?;
        let mut app = App::new(Store::open(dir.path())?, false)?;
        app.new_name = "Test".into();
        app.create()?;
        let link = "https://www.stepstone.de/stellenangebote--beispiel.html";
        let hint = Job {
            url: link.into(),
            title: "Suche".into(),
            source: source.into(),
            company: "Siehe Anzeige".into(),
            description: "Kurz".into(),
            ..Default::default()
        };
        let key = app.w.add(hint.clone(), None).unwrap();
        app.decide(&key, "In Arbeit")?;
        let e = app.w.entries.get_mut(&key).unwrap();
        e.notes = "Telefonat".into();
        e.draft = "Meine Fassung".into();
        e.follow_up = "2028-04-04".into();
        e.origin = format!("Hinweis von {source}");
        let mut typed = Job {
            url: format!("{link}?utm_source=mail"),
            title: "Pflegefachkraft".into(),
            company: "Klinik".into(),
            ..Default::default()
        };
        assert!(app.capture(typed.clone(), "Portal", false).is_err());
        typed.description = "Du arbeitest in einem kleinen Team. Homeoffice nicht möglich.".into();
        app.capture(typed.clone(), "Portal", false)?;
        assert_eq!(app.selected.as_deref(), Some(key.as_str()));
        let w = app.db.load(app.id)?;
        assert_eq!(w.entries.len(), 1);
        let saved = &w.entries[&key];
        assert!(!saved.job.excerpt() && saved.board.is_none());
        assert_eq!(
            (&saved.job.title, &saved.job.company, &saved.job.description),
            (&typed.title, &typed.company, &typed.description)
        );
        assert_eq!(saved.job.mode(), Mode::Onsite);
        assert_eq!(saved.status, "In Arbeit");
        assert_eq!(saved.notes, "Telefonat");
        assert_eq!(saved.follow_up, "2028-04-04");
        assert_eq!(saved.draft, "Meine Fassung");
        assert_eq!(saved.origin, "Portal");
        assert!(saved.activity.iter().any(|a| a.text.contains(source)));
        assert!(saved.activity.iter().any(|a| a.text.contains("In Arbeit")));
        assert!(app.capture(typed.clone(), "Portal", false).is_err());
        app.w.add(hint, None);
        assert_eq!(app.w.entries[&key].job.description, typed.description);
    }
    Ok(())
}
