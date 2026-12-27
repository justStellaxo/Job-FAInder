//! Visible browser: fill in one application form, submit only on an explicit click.
//! The form is locked before it opens. The lock goes only if nothing was transmitted
//! or the user states that nothing was submitted.

use super::details::*;
use super::*;
use browser::{Document, Outcome, Stage, Target};

/// Inputs of the form assistant that are not saved with the entry.
#[derive(Default)]
pub(super) struct State {
    key: String,
    /// Hand over the draft instead of the original CV.
    draft: Option<bool>,
    checked: bool,
    reviewed: Option<Review>,
    offer: Option<(bool, Checked)>,
    unsent: bool,
    /// Bind the answer to both the original attempt and the current destination.
    release: Option<(String, Option<Target>)>,
    last: Option<Outcome>,
    /// The browser was started. No lock may be released before its result is known.
    running: bool,
    #[cfg(test)]
    pub(super) simulate_missing_browser: bool,
}

/// The consent is for these exact inputs, including the immutable file ID.
/// This stays in memory only. Checking just the posting key misses updates from a search.
#[derive(Clone, PartialEq)]
struct Review {
    profile: i64,
    key: String,
    job: Job,
    employer: String,
    target: Target,
    contact: Contact,
    original: Option<Attachment>,
    cv: String,
    confirmed: Vec<String>,
    draft: Option<String>,
}

/// A board id alone cannot authenticate a confirmation naming a company.
fn receipt_company(e: &Entry) -> &str {
    e.employer().unwrap_or_default()
}

impl State {
    fn browser_installed(&self) -> bool {
        #[cfg(test)]
        if self.simulate_missing_browser {
            return false;
        }
        browser::installed()
    }

    pub(super) fn for_selection(&self) -> Self {
        Self {
            running: self.running,
            ..Default::default()
        }
    }

    pub(super) fn invalidate(&mut self) {
        self.checked = false;
        self.reviewed = None;
        self.offer = None;
        self.unsent = false;
        self.release = None;
    }

    fn show(&mut self, current: Review) {
        if self.reviewed.as_ref() != Some(&current) {
            self.invalidate();
            self.reviewed = Some(current);
        }
    }
}

/// The form must belong to the board and the posting that were loaded.
fn target(e: &Entry) -> Option<Target> {
    let board = e.board.as_ref()?;
    posting_target(board, &e.job)
}

fn posting_target(board: &Source, job: &Job) -> Option<Target> {
    let prefix = format!("{}:{}:", board.name, board.board);
    let posting = job
        .id
        .get(..prefix.len())
        .filter(|s| s.eq_ignore_ascii_case(&prefix))
        .map(|_| &job.id[prefix.len()..])?;
    Target::posting(&job.url)
        .filter(|t| t.belongs(&board.name, &board.board, posting))
        .or_else(|| {
            // Employers often link to their own page, the form is hosted all the same.
            let known = web_url(&job.url)?.host_str()?.ends_with("greenhouse.io");
            (board.name == "Greenhouse" && !known)
                .then(|| Target::greenhouse(&board.board, posting))?
        })
}

/// Older workspaces stored the original posting but no separate form address.
/// In that case recover the target from that snapshot, not from a newer listing.
fn reserved_address(e: &Entry) -> Option<String> {
    if !e.form_address.is_empty() {
        return Some(e.form_address.clone());
    }
    let old = e.applied_job.as_ref()?;
    posting_target(e.board.as_ref()?, old).map(|t| t.address().to_owned())
}

/// The browser result is unknown at this point, so the label claims no submission.
fn hand_over(e: &mut Entry, file: &str, text: String, send: bool) {
    let mode = if send {
        "Absenden freigegeben"
    } else {
        "nur ausfüllen"
    };
    keep_text(
        e,
        &format!("Für Browserassistenz bereitgestellt · {file} · {mode}"),
        text,
    );
    retain_unsent_date(e);
    log(e, format!("{} → Versand prüfen", e.status));
    if e.channel.is_empty() {
        e.channel = "Browserassistenz".into();
    }
    e.applied_job = Some(e.job.clone());
}

/// Takes over the result. Notes and decisions made in the meantime stay.
fn settle(e: &mut Entry, before: &Entry, contact: &Contact, outcome: &Outcome) {
    // Capture only known answers the form confirmed. Nothing the user typed in
    // the browser belongs here. Use the submitted contact, never the current profile.
    if outcome.stage != Stage::Nothing
        && let Some(v) = e.versions.get_mut(before.versions.len())
    {
        let full = format!("{} {}", contact.first.trim(), contact.last.trim());
        let mut answers = vec![];
        for (label, value) in [
            ("Vorname", contact.first.trim()),
            ("Nachname", contact.last.trim()),
            ("Name", &full),
            ("E-Mail", contact.email.trim()),
            ("Telefon", contact.phone.trim()),
        ] {
            if !value.is_empty() && outcome.filled.iter().any(|name| label == name) {
                answers.push(format!("{label}: {value}"));
            }
        }
        if !answers.is_empty() {
            v.text.push_str("\n\nVon der App ausgefüllt\n");
            v.text.push_str(&answers.join("\n"));
        }
    }

    let mut text = format!("Browserassistenz: {}", outcome.text);
    for (label, list) in [("Ausgefüllt", &outcome.filled), ("Offen", &outcome.open)] {
        if !list.is_empty() {
            text.push_str(&format!(" {label}: {}.", list.join("; ")));
        }
    }
    log(e, text);
    let waiting = e.status == "Versand prüfen";
    match outcome.stage {
        Stage::Nothing => {
            e.form_address.clone_from(&before.form_address);
            if e.versions.len() > before.versions.len() {
                e.versions.remove(before.versions.len());
            }
            if waiting {
                log(e, format!("{} → {}", e.status, before.status));
                e.status.clone_from(&before.status);
                e.applied_job.clone_from(&before.applied_job);
                if before.channel.is_empty() && e.channel == "Browserassistenz" {
                    e.channel.clear();
                }
            }
        }
        Stage::Confirmed if waiting => set_status(e, "Beworben"),
        _ => (),
    }
}

impl App {
    fn review_form(&self, key: &str, target: &Target, draft: bool) -> Review {
        let p = &self.w.profile;
        let e = &self.w.entries[key];
        Review {
            profile: self.id,
            key: key.into(),
            job: e.job.clone(),
            employer: receipt_company(e).into(),
            target: target.clone(),
            contact: p.contact.clone(),
            original: p.cv_file.clone(),
            cv: p.cv.clone(),
            confirmed: p.confirmed.clone(),
            draft: draft.then(|| e.draft.clone()),
        }
    }

    pub(super) fn assist(&mut self, ui: &mut Ui, key: &str) -> Result<()> {
        // A task that ended without a result leaves the form locked, but not the page.
        self.assist.running &= self.pending.is_some();
        if self.assist.key != key {
            self.assist = State {
                key: key.into(),
                running: self.assist.running,
                ..Default::default()
            };
        }
        let e = &self.w.entries[key];
        let owner = self.w.status_key(key);
        let status = &self.w.entries[&owner].status;
        if owner != key && sent(status) {
            self.assist.invalidate();
            ui.small("Für einen anderen Fundort dieser Stelle gibt es schon eine Bewerbung oder einen ungeklärten Versand. Bitte dort prüfen.");
            return Ok(());
        }
        let open = matches!(status.as_str(), "Neu" | "Merkliste" | "In Arbeit");
        let current = target(e);
        let reservation = (e.status == "Versand prüfen")
            .then(|| reserved_address(e))
            .flatten();
        if current.is_none() && reservation.is_none() {
            self.assist.invalidate();
            if open {
                ui.small("Bewerbung über die Originalanzeige abschließen. Danach den Status hier aktualisieren.");
            }
            return Ok(());
        }
        ui.separator();
        ui.strong("Einzelbewerbung im sichtbaren Browser");
        if self.assist.running {
            ui.label("Die Assistenz arbeitet gerade im Browser.");
            return Ok(());
        }
        if let Some(outcome) = &self.assist.last {
            ui.label(outcome.text.as_str());
            if !outcome.filled.is_empty() {
                ui.label(format!("Ausgefüllt: {}", outcome.filled.join(", ")));
            }
            if !outcome.open.is_empty() {
                ui.label("Im Browser noch offen:");
                for question in &outcome.open {
                    ui.label(format!("•  {question}"));
                }
            }
        }
        if let Some(address) = reservation {
            return self.unresolved(ui, key, address, current);
        }
        let Some(target) = current else { return Ok(()) };
        if (e.status == "Versand prüfen" && e.applied_job.is_none() || open)
            && self.db.locked(target.address())?
        {
            return self.unresolved(ui, key, target.address().to_owned(), Some(target));
        }
        self.assist.release = None;
        self.assist.unsent = false;
        if !open {
            self.assist.invalidate();
            ui.small(
                "Diese Bewerbung ist als versandt eingetragen. Die Assistenz bleibt gesperrt.",
            );
            return Ok(());
        }
        ui.label(format!("{}   /   {}", e.job.title, e.employer_label()));
        ui.label(target.address());
        ui.label("Auch beim Ausfüllen können Kontakt und Dokument bereits an den Anbieter gehen. Weitere Fragen und Sicherheitsabfragen beantwortest du im Browser selbst.");
        let columns = if ui.available_width() < 420. { 1 } else { 2 };
        let contact = &mut self.w.profile.contact;
        let mut changed = false;
        ui.columns(columns, |cols| {
            let last = columns - 1;
            changed |= field(&mut cols[0], "Vorname", &mut contact.first);
            changed |= field(&mut cols[last], "Nachname", &mut contact.last);
            changed |= field(&mut cols[0], "E-Mail", &mut contact.email);
            changed |= field(&mut cols[last], "Telefon", &mut contact.phone);
        });
        if changed {
            self.assist.invalidate();
            self.persist_profile()?;
        }
        ui.small("Die Kontaktdaten gelten für das ganze Profil und bleiben lokal gespeichert.");

        let p = &self.w.profile;
        let e = &self.w.entries[key];
        let ready = self.approved && !e.draft.trim().is_empty();
        let mut draft = match &p.cv_file {
            Some(_) => ready && self.assist.draft.unwrap_or_default(),
            None => true,
        };
        ui.horizontal_wrapped(|ui| {
            if let Some(file) = &p.cv_file {
                ui.radio_value(
                    &mut draft,
                    false,
                    format!("Original „{}“, unverändert", file.name),
                );
            }
            ui.add_enabled_ui(ready, |ui| {
                ui.radio_value(&mut draft, true, "Entwurf für diese Stelle als Word-Datei")
            });
        });
        if !ready {
            ui.small(
                "Der Entwurf ist wählbar, sobald er oben ausgefüllt und als geprüft bestätigt ist.",
            );
        }
        if self.assist.draft != Some(draft) && p.cv_file.is_some() {
            self.assist.draft = Some(draft);
            self.assist.checked = false;
        }
        if draft && !ready {
            self.assist.invalidate();
            return Ok(());
        }
        self.assist.show(self.review_form(key, &target, draft));
        let repeated = self.detail.applied_before();
        ui.checkbox(
            &mut self.assist.checked,
            "Stelle, Kontaktdaten und Datei geprüft",
        );
        if !self.assist.checked
            || self.assist.offer.as_ref().is_some_and(|(send, check)| {
                !check.valid(e) || *send && (repeated || !target.submits())
            })
        {
            self.assist.offer = None;
        }
        let mut action = None;
        if let Some((send, check)) = &self.assist.offer {
            check.display(ui);
            let label = if *send {
                "Jetzt einmal absenden"
            } else {
                "Jetzt nur ausfüllen"
            };
            let mut cancel = false;
            ui.horizontal_wrapped(|ui| {
                if ui.button(label).clicked() {
                    action = Some(*send);
                }
                cancel = ui.button("Zurück zur Prüfung").clicked();
            });
            if cancel {
                self.assist.offer = None;
            }
        } else {
            ui.small("Vor dem Öffnen fragt die App die Stellenliste erneut ab. Erst der nächste Klick öffnet das Formular.");
            ui.horizontal_wrapped(|ui| {
                ui.add_enabled_ui(self.assist.checked, |ui| {
                    if ui.button("Nur ausfüllen").clicked() {
                        action = Some(false);
                    }
                    if target.submits()
                        && !repeated
                        && ui.button("Diese Bewerbung einmal absenden").clicked()
                    {
                        action = Some(true);
                    }
                });
            });
        }
        if repeated {
            ui.small("Kein automatisches Absenden: Für diese Stelle gibt es schon eine Bewerbung.");
        } else if !target.submits() {
            ui.small("Die Anzeige liegt auf der Seite des Arbeitgebers. Das zugehörige Greenhouse-Formular wird nur ausgefüllt, absenden musst du selbst.");
        }
        if let Some(send) = action {
            self.start(key, target, draft, send)?;
        }
        Ok(())
    }

    /// The form was open, but the app cannot see what happened in the browser afterwards.
    fn unresolved(
        &mut self,
        ui: &mut Ui,
        key: &str,
        address: String,
        current: Option<Target>,
    ) -> Result<()> {
        self.assist.checked = false;
        let release = (address.clone(), current);
        if self.assist.release.as_ref() != Some(&release) {
            self.assist.invalidate();
            self.assist.release = Some(release);
        }
        ui.label(format!("Bisheriges Formular: {address}"));
        ui.label("Das Formular war bereits geöffnet. Ob eine Bewerbung abgesendet wurde, kann die App nicht erkennen. Bitte Browser und Postfach prüfen.");
        if ui.button("Ich habe die Bewerbung abgesendet").clicked() {
            return self.decide(key, "Beworben");
        }
        ui.checkbox(
            &mut self.assist.unsent,
            "Geprüft: Es wurde keine Bewerbung abgesendet",
        );
        ui.small("Eine zu Unrecht aufgehobene Sperre kann zu einer doppelten Bewerbung führen.");
        if ui
            .add_enabled(self.assist.unsent, egui::Button::new("Sperre aufheben"))
            .clicked()
        {
            let mut e = self.w.entries[key].clone();
            log(
                &mut e,
                "Versandsperre aufgehoben · laut Nutzer nichts abgesendet".into(),
            );
            if e.status == "Versand prüfen" {
                set_status(&mut e, "In Arbeit");
            }
            e.form_address.clear();
            self.db.withdraw_form(self.id, key, &e, None, &address)
                .map_err(|err| err.context("Sperre bleibt erhalten. Bitte Schreibrechte und Speicherplatz prüfen und erneut versuchen."))?;
            self.assist.invalidate();
            self.assist.last = None;
            self.w.entries.insert(key.to_owned(), e);
            self.unsaved.remove(key);
            self.undo = None;
            self.view.basis = None;
            self.detail.invalidate();
        }
        Ok(())
    }

    fn start(&mut self, key: &str, target: Target, draft: bool, send: bool) -> Result<()> {
        // Repeat the check at the boundary, before creating a document or taking a lock.
        ensure!(
            matches!(
                self.w.entries[&self.w.status_key(key)].status.as_str(),
                "Neu" | "Merkliste" | "In Arbeit"
            ) && self.assist.checked
                && self.assist.reviewed.as_ref() == Some(&self.review_form(key, &target, draft))
                && (!draft || self.approved)
                && (!send || target.submits() && !self.detail.applied_before()),
            "Bitte die Stelle, Kontaktdaten und Datei erneut prüfen."
        );
        let p = &self.w.profile;
        let contact = p.contact.clone();
        ensure!(
            !contact.first.trim().is_empty()
                && !contact.last.trim().is_empty()
                && contact.email.contains('@'),
            "Name und E-Mail prüfen."
        );
        let e = &self.w.entries[key];
        self.task_free()?;
        ensure!(
            self.selected.as_deref() == Some(key) && !self.db.locked(target.address())?,
            "Diese Bewerbung ist bereits gesperrt. Bitte den Versand prüfen."
        );
        if !self
            .assist
            .offer
            .take()
            .is_some_and(|(action, check)| action == send && check.valid(e))
        {
            let reviewed = self.assist.reviewed.clone();
            return self.ask_listing(key, move |app, result| {
                if result.changed {
                    app.assist.invalidate();
                } else if app.assist.checked && app.assist.reviewed == reviewed {
                    app.assist.offer = Some((send, result));
                }
            });
        }
        ensure!(
            self.assist.browser_installed(),
            "Chrome oder Chromium fehlt. Die Stelle bleibt für die Assistenz verfügbar."
        );
        let (name, bytes, text) = match &p.cv_file {
            Some(file) if !draft => (
                file.name.clone(),
                self.db.profile_file(self.id, file)?,
                p.cv.clone(),
            ),
            _ => (
                "Lebenslauf.docx".into(),
                cv::render(std::path::Path::new("Lebenslauf.docx"), &e.draft)?,
                e.draft.clone(),
            ),
        };
        let document = Document::new(&name, bytes)?;
        let before = e.clone();
        let mut copy = e.clone();
        hand_over(&mut copy, &name, text, send);
        self.db.reserve_form(
            self.id,
            key,
            &mut copy,
            target.address(),
            Some(document.file()),
        )?;
        self.w.entries.insert(key.into(), copy);
        self.undo = None;
        self.approved = false;
        self.assist.invalidate();
        self.assist.last = None;
        self.assist.running = true;
        let (id, key) = (self.id, key.to_owned());
        self.launch_firm(
            "Browser läuft · Bitte das Formular dort prüfen",
            move || {
                let title = &before.job.title;
                let outcome = browser::assist(
                    &target,
                    title,
                    receipt_company(&before),
                    &contact,
                    &document,
                    send,
                )
                .unwrap_or_else(|err| Outcome::nothing(err.to_string()));
                Event::Done(Box::new(move |app| {
                    app.assisted(id, &key, &before, target.address(), &contact, outcome)
                }))
            },
        );
        Ok(())
    }

    fn assisted(
        &mut self,
        id: i64,
        key: &str,
        before: &Entry,
        address: &str,
        contact: &Contact,
        outcome: Outcome,
    ) -> Result<()> {
        self.assist.running = false;
        self.status.clone_from(&outcome.text);
        let mut loaded;
        let entries = if id == self.id {
            &mut self.w.entries
        } else {
            loaded = self.db.load(id)?;
            &mut loaded.entries
        };
        let Some(entry) = entries.get_mut(key) else {
            return Ok(());
        };
        if outcome.stage == Stage::Nothing {
            let file = entry
                .versions
                .get(before.versions.len())
                .and_then(|v| v.file.as_ref());
            let mut copy = entry.clone();
            settle(&mut copy, before, contact, &outcome);
            self.db.withdraw_form(id, key, &copy, file, address)?;
            *entry = copy;
            if id == self.id {
                self.unsaved.remove(key);
            }
        } else {
            settle(entry, before, contact, &outcome);
            if id == self.id {
                self.save(key)?;
            } else {
                self.db.save_entry(id, key, entry)?;
            }
        }
        if id == self.id && self.assist.key == key {
            self.assist.last = Some(outcome);
        }
        self.detail.reload();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Erase;

    fn entry(board: &str, id: &str, url: &str) -> Entry {
        let mut e = Entry {
            board: Some(Source::new(board, "example")),
            status: "Merkliste".into(),
            draft: "Fassung 1".into(),
            ..Default::default()
        };
        e.job.id = id.into();
        e.job.url = url.into();
        e
    }

    #[test]
    fn receipt_company_never_uses_an_unresolved_board_id() {
        for (board, company, expected) in [
            ("id-only", "id-only", ""),
            ("netlight", "netlight", "Netlight"),
            ("id-only", "Beispiel GmbH", "Beispiel GmbH"),
        ] {
            let mut e = entry("Lever", "", "");
            e.board = Some(Source::new("Lever", board));
            e.job.source = "Lever".into();
            e.job.company = company.into();
            assert_eq!(receipt_company(&e), expected);
        }
    }

    #[test]
    fn form_must_match_the_board_and_its_posting() {
        let hosted = "https://job-boards.greenhouse.io/example/jobs/123";
        let found = target(&entry("Greenhouse", "Greenhouse:example:123", hosted)).unwrap();
        assert!(found.submits() && found.address() == hosted);
        for id in [
            "Greenhouse:example:124",
            "Greenhouse:other:123",
            "Greenhouse:example:",
            "123",
            "",
        ] {
            assert!(target(&entry("Greenhouse", id, hosted)).is_none(), "{id}");
        }
        // The employer's own page: same form, but never submitted automatically.
        let own = "https://example.org/karriere?gh_jid=123";
        let found = target(&entry("Greenhouse", "Greenhouse:example:123", own)).unwrap();
        assert!(!found.submits() && found.address() == hosted);
        assert!(target(&entry("Greenhouse", "Greenhouse:example:1a", own)).is_none());
        assert!(target(&entry("Lever", "Lever:example:123", own)).is_none());
        let id = "33538a2f-d27d-4a96-8f05-fa4b0e4d940e";
        for (board, host, matches) in [
            ("Lever", "jobs.lever.co", true),
            ("Lever EU", "jobs.eu.lever.co", true),
            ("Lever EU", "jobs.lever.co", false),
            ("Lever", "jobs.eu.lever.co", false),
        ] {
            let e = entry(
                board,
                &format!("{board}:example:{id}"),
                &format!("https://{host}/example/{id}"),
            );
            assert_eq!(target(&e).is_some(), matches, "{board} {host}");
        }
        assert!(target(&Entry::default()).is_none());
    }

    fn outcome(stage: Stage) -> Outcome {
        Outcome {
            stage,
            text: "Ergebnis.".into(),
            filled: vec!["E-Mail".into()],
            open: vec!["Gehaltswunsch".into()],
        }
    }

    fn app(dir: &std::path::Path) -> Result<(App, String, Entry, String)> {
        let mut app = App::new(Store::open(dir)?, false)?;
        app.new_name = "Test".into();
        app.create()?;
        let hosted = "https://job-boards.greenhouse.io/example/jobs/123";
        let before = entry("Greenhouse", "Greenhouse:example:123", hosted);
        let mut e = before.clone();
        hand_over(&mut e, "Lebenslauf.docx", before.draft.clone(), true);
        app.db.reserve_form(
            app.id,
            hosted,
            &mut e,
            hosted,
            Some(("Lebenslauf.docx", b"PK\x03\x04Test")),
        )?;
        app.w.entries.insert(hosted.into(), e);
        Ok((app, hosted.into(), before, hosted.into()))
    }

    #[test]
    fn browser_confirmation_uses_a_new_date_after_an_old_unsent_entry() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut app = App::new(Store::open(dir.path())?, false)?;
        app.new_name = "Test".into();
        app.create()?;
        let url = "https://job-boards.greenhouse.io/example/jobs/123";
        let mut before = entry("Greenhouse", "Greenhouse:example:123", url);
        before.applied_on = "2020-11-01".into();
        before.notes = "Telefonat".into();
        let mut e = before.clone();
        hand_over(&mut e, "Lebenslauf.docx", before.draft.clone(), true);
        app.db.reserve(app.id, url, &mut e, url)?;
        let reserved = app.db.load(app.id)?;
        assert_eq!(reserved.entries[url].status, "Versand prüfen");
        assert!(reserved.entries[url].applied_on.is_empty());
        assert!(reserved.entries[url].notes.contains("2020-11-01"));
        app.w.entries.insert(url.into(), e);
        app.assisted(
            app.id,
            url,
            &before,
            url,
            &Contact::default(),
            outcome(Stage::Confirmed),
        )?;
        let saved = app.db.load(app.id)?;
        let e = &saved.entries[url];
        assert_eq!(e.status, "Beworben");
        assert_eq!(e.applied_on, chrono::Local::now().date_naive().to_string());
        assert!(e.notes.starts_with("Telefonat\n"));
        assert_eq!(e.notes.matches("2020-11-01").count(), 1);
        assert!(app.db.locked(url)?);
        Ok(())
    }

    #[test]
    fn lock_and_status_follow_the_result() -> Result<()> {
        for (stage, status, locked, versions) in [
            (Stage::Nothing, "Merkliste", false, 0),
            (Stage::Filled, "Versand prüfen", true, 1),
            (Stage::Unclear, "Versand prüfen", true, 1),
            (Stage::Confirmed, "Beworben", true, 1),
        ] {
            let dir = tempfile::tempdir()?;
            let (mut app, key, before, address) = app(dir.path())?;
            // Typed while the browser was open.
            app.w.entries.get_mut(&key).unwrap().notes = "Notiz".into();
            app.assisted(
                app.id,
                &key,
                &before,
                &address,
                &Contact::default(),
                outcome(stage),
            )?;
            let e = &app.db.load(app.id)?.entries[&key];
            assert_eq!((e.status.as_str(), e.versions.len()), (status, versions));
            assert_eq!(app.db.locked(&address)?, locked, "{stage:?}");
            assert_eq!(e.applied_job.is_some(), locked);
            assert_eq!(e.applied_on.is_empty(), stage != Stage::Confirmed);
            assert_eq!((e.notes.as_str(), e.channel.is_empty()), ("Notiz", !locked));
            assert!(e.activity.iter().any(|a| a.text
                == "Browserassistenz: Ergebnis. Ausgefüllt: E-Mail. Offen: Gehaltswunsch."));
        }
        Ok(())
    }

    #[test]
    fn browser_archive_keeps_the_file_and_only_the_answers_actually_filled() -> Result<()> {
        for stage in [
            Stage::Nothing,
            Stage::Filled,
            Stage::Unclear,
            Stage::Confirmed,
        ] {
            let dir = tempfile::tempdir()?;
            let (mut app, key, before, address) = app(dir.path())?;
            let sent = Contact {
                email: "  demo@example.org  ".into(),
                phone: "999999".into(),
                ..Default::default()
            };
            let file = app.db.load(app.id)?.entries[&key].versions[0]
                .file
                .clone()
                .unwrap();
            app.w.profile.contact.email = "changed@example.org".into();
            app.assisted(app.id, &key, &before, &address, &sent, outcome(stage))?;
            let mut w = app.db.load(app.id)?;
            if stage == Stage::Nothing {
                assert!(w.entries[&key].versions.is_empty());
                assert!(app.db.file(file.id).is_err());
                continue;
            }
            let v = &w.entries[&key].versions[0];
            assert_eq!(
                app.db.version_file(app.id, v.file.as_ref().unwrap())?,
                b"PK\x03\x04Test"
            );
            assert!(app.db.version_file(app.id + 1, &file).is_err());
            assert!(v.text.contains("E-Mail: demo@example.org"));
            assert!(!v.text.contains("changed") && !v.text.contains("999999"));
            app.db.clear_cv(app.id, &mut w, Erase::default())?;
            assert!(app.db.file(file.id).is_ok());
            app.db.clear_cv(
                app.id,
                &mut w,
                Erase {
                    versions: true,
                    ..Erase::default()
                },
            )?;
            assert!(app.db.file(file.id).is_err());
        }
        Ok(())
    }

    #[test]
    fn lost_submit_reply_keeps_confirmed_fields_and_lock_after_restart() -> Result<()> {
        for reply in [None, Some("unknown")] {
            let dir = tempfile::tempdir()?;
            let (mut app, key, before, address) = app(dir.path())?;
            let contact = Contact {
                email: "known@example.invalid".into(),
                phone: "999999".into(),
                ..Default::default()
            };
            let mut answer = outcome(Stage::Filled);
            assert!(!answer.check_submit_reply(reply));
            assert_eq!(answer.stage, Stage::Unclear);
            app.assisted(app.id, &key, &before, &address, &contact, answer)?;
            drop(app);
            let reopened = App::new(Store::open(dir.path())?, false)?;
            let e = &reopened.w.entries[&key];
            assert_eq!(e.status, "Versand prüfen");
            assert!(reopened.db.locked(&address)?);
            assert_eq!(e.form_address, address);
            assert!(e.applied_on.is_empty());
            assert!(e.versions[0].text.contains("E-Mail: known@example.invalid"));
            assert!(!e.versions[0].text.contains("999999"));
            assert!(e.activity.last().unwrap().text.contains("Versand unklar"));
        }
        Ok(())
    }

    #[test]
    fn result_reaches_the_profile_that_started_it() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut app, key, before, address) = app(dir.path())?;
        let first = app.id;
        app.new_name = "Zweites".into();
        app.create()?;
        app.assisted(
            first,
            &key,
            &before,
            &address,
            &Contact::default(),
            outcome(Stage::Confirmed),
        )?;
        assert_eq!(app.db.load(first)?.entries[&key].status, "Beworben");
        assert!(app.w.entries.is_empty());
        Ok(())
    }

    #[test]
    fn handed_over_version_is_unchanged_and_kept_only_on_request() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut app, key, ..) = app(dir.path())?;
        let e = app.w.entries.get_mut(&key).unwrap();
        e.draft = "Fassung 2".into();
        e.letter = "Anschreiben".into();
        app.save(&key)?;
        let mut w = app.db.load(app.id)?;
        let e = &w.entries[&key];
        assert_eq!(e.versions[0].text, "Fassung 1");
        assert_eq!(e.activity[1].text, "Merkliste → Versand prüfen");
        assert_eq!(e.applied_on, "");
        let mut erase = Erase::default();
        for left in [1, 0] {
            erase.versions = left == 0;
            app.db.clear_cv(app.id, &mut w, erase)?;
            let e = &app.db.load(app.id)?.entries[&key];
            assert_eq!(
                (e.versions.len(), w.entries[&key].versions.len()),
                (left, left)
            );
            assert!(e.draft.is_empty() && e.letter.is_empty());
            assert_eq!(e.activity.len(), 2);
        }
        Ok(())
    }
}
