//! Jobs the user adds: from a portal, without a link, on own initiative or from a table.

use super::*;

/// Key and entry for a job from outside the sources; `None` if its link is already known.
pub fn manual(
    profile: &Profile,
    known: impl Fn(&str) -> bool,
    mut e: Entry,
) -> Option<(String, Entry)> {
    e.job.source = "Manuell".into();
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
    (e.score, e.reasons) = profile.rank(&e.job).unwrap_or_else(|| {
        let reason = "Erfüllt die festen Bedingungen des Suchprofils nicht";
        (0, vec![reason.into()])
    });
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
        let e = Entry {
            job,
            status: "Merkliste".into(),
            origin: origin.trim().into(),
            initiative,
            ..Default::default()
        };
        let (key, e) = manual(&self.w.profile, |k| self.w.entries.contains_key(k), e)
            .context("Diese Stelle ist bereits unter „Treffer“ gespeichert. Die Eingaben bleiben hier stehen.")?;
        self.db.save_entry(self.id, &key, &e)?;
        self.w.entries.insert(key.clone(), e);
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
