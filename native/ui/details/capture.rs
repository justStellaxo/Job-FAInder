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
        e.job.id = e.job.key();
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
    (e.score, e.reasons) = profile.judge(&e.job).unwrap_or_else(excluded);
    e.first_seen = Local::now().date_naive().to_string();
    if sent(&e.status) {
        e.applied_job = Some(e.job.clone());
    }
    Some((key, e))
}

impl App {
    /// Puts a job on the watch list and opens it. `origin` names where it was found.
    pub fn capture(&mut self, mut job: Job, origin: &str, initiative: bool) -> Result<()> {
        job.url = job.url.trim().into();
        if initiative && job.title.trim().is_empty() {
            job.title = "Initiativbewerbung".into();
        }
        ensure!(
            !job.title.trim().is_empty() && !job.company.trim().is_empty(),
            "Titel und Arbeitgeber eintragen."
        );
        ensure!(
            job.url.is_empty() || web_url(&job.url).is_some(),
            "Link vollständig mit https:// eintragen oder das Feld leer lassen."
        );
        let mut e = Entry {
            job,
            status: "Merkliste".into(),
            origin: origin.trim().into(),
            initiative,
            ..Default::default()
        };
        let link = if e.job.url.is_empty() {
            "ohne Link"
        } else {
            &e.job.url
        };
        let text = format!("Selbst erfasst: {link}");
        log(&mut e, text);
        // Only a new full description may complete a search or mail excerpt.
        // Leave an existing posting, and all prior tracking data, untouched.
        let complete = !initiative && e.job.has_description() && !e.job.excerpt();
        let taken = |k: &str| {
            self.w.entries.get(k).is_some_and(|old| {
                !complete || !matches!(old.job.source.as_str(), "SearXNG" | "Websuche" | "Jobalarm")
            })
        };
        let (key, mut e) = outside(&self.w.profile, taken, e)
            .context("Diese Stelle ist bereits unter „Treffer“ gespeichert. Die Eingaben bleiben hier stehen.")?;
        if let Some(old) = self.w.entries.get(&key) {
            let source = if old.origin.is_empty() {
                &old.job.source
            } else {
                &old.origin
            };
            let mut updated = old.clone();
            log(
                &mut updated,
                format!("Suchhinweis aus „{source}“ durch die geprüfte Anzeige ergänzt."),
            );
            if !e.origin.is_empty() {
                updated.origin = e.origin;
            } else if updated.origin.is_empty() {
                updated.origin.clone_from(source);
            }
            updated.board = None;
            updated.job = e.job;
            updated.extracted = e.extracted;
            updated.score = e.score;
            updated.reasons = e.reasons;
            e = updated;
        }
        self.db.save_entry(self.id, &key, &e)?;
        self.unsaved.remove(&key);
        self.w.capture(key.clone(), e);
        self.detail.invalidate();
        self.view.basis = None;
        self.error.clear();
        self.status = "Stelle gespeichert".into();
        self.page = Page::Results;
        self.filter = Filter::default();
        self.select(Some(key));
        Ok(())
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
