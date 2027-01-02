//! Visible browser: fill in one application form, submit only on an explicit click.
//! The form is locked before it opens. The lock goes only if nothing was transmitted
//! or the user states that nothing was submitted.

use super::details::*;
use super::*;
use browser::{Document, Outcome, Stage, Target, posting_target, reserved_address};

mod locks;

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
    release: Option<locks::Review>,
    last: Option<Outcome>,
    /// The browser was started. No lock may be released before its result is known.
    running: bool,
    #[cfg(test)]
    pub(super) simulate_missing_browser: bool,
    /// Stands in for Chrome, after every check of the real handover.
    #[cfg(test)]
    pub(super) simulated: Option<Assistant>,
}

/// Fill in one form, with the final click only if the last argument is set.
pub(super) type Assistant = fn(&Target, &str, &str, &Contact, &Document, bool) -> Result<Outcome>;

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
        #[cfg(test)]
        if self.simulated.is_some() {
            return true;
        }
        browser::installed()
    }

    fn assistant(&self) -> Assistant {
        #[cfg(test)]
        if let Some(simulated) = self.simulated {
            return simulated;
        }
        browser::assist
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
pub(super) fn has_form(e: &Entry) -> bool {
    target(e).is_some()
        || !e.form_address.is_empty()
        || e.status == "Versand prüfen" && reserved_address(e).is_some()
}

fn target(e: &Entry) -> Option<Target> {
    let board = e.board.as_ref()?;
    posting_target(board, &e.job)
}

/// The browser result is unknown at this point, so the label claims no submission.
fn hand_over(e: &mut Entry, file: &str, text: String, send: bool) {
    let mode = if send {
        tr!("Submission approved", "Absenden freigegeben")
    } else {
        tr!("fill only", "nur ausfüllen")
    };
    keep_text(
        e,
        &tr_format!(
            "Ready for browser assistant · {file} · {mode}",
            "Für Browserassistenz bereitgestellt · {file} · {mode}"
        ),
        text,
    );
    retain_unsent_details(e);
    log(
        e,
        tr_format!("{} → Check submission", "{} → Versand prüfen", e.status),
    );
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
            (tr!("First name", "Vorname"), contact.first.trim()),
            (tr!("Last name", "Nachname"), contact.last.trim()),
            ("Name", &full),
            (tr!("Email", "E-Mail"), contact.email.trim()),
            (tr!("Phone", "Telefon"), contact.phone.trim()),
        ] {
            if !value.is_empty() && outcome.filled.iter().any(|name| label == name) {
                answers.push(format!("{label}: {value}"));
            }
        }
        if !answers.is_empty() {
            v.text.push_str(tr!(
                "\n\nFilled in by the app\n",
                "\n\nVon der App ausgefüllt\n"
            ));
            v.text.push_str(&answers.join("\n"));
        }
    }

    let mut text = tr_format!(
        "Browser assistant: {}",
        "Browserassistenz: {}",
        outcome.text
    );
    for (label, list) in [
        (tr!("Filled in", "Ausgefüllt"), &outcome.filled),
        (tr!("Open", "Offen"), &outcome.open),
    ] {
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
                if (before.channel.is_empty() || previous_channel(before))
                    && e.channel == "Browserassistenz"
                {
                    e.channel.clear();
                }
            }
        }
        Stage::Confirmed if waiting => set_status(e, "Beworben"),
        _ => (),
    }
}

fn browser_result(ui: &mut Ui, outcome: &Outcome) {
    design::paragraph(ui, &outcome.text);
    if !outcome.filled.is_empty() {
        ui.label(tr_format!(
            "Filled in: {}",
            "Ausgefüllt: {}",
            outcome.filled.join(", ")
        ));
    }
    if !outcome.open.is_empty() {
        ui.label(design::bold(
            ui,
            tr!("Still open in browser", "Im Browser noch offen"),
            17.,
        ));
        if outcome.open.len() >= 30 {
            ui.label(tr!(
                "Up to 30 notices shown. Review all questions in your browser.",
                "Hier stehen höchstens 30 Hinweise. Prüfe alle Fragen im Browser."
            ));
        }
        for question in &outcome.open {
            design::paragraph(ui, format!("•  {question}"));
        }
    }
}

fn check_delivery(ui: &mut Ui, locked: bool) {
    design::badge(
        ui,
        tr!("Check submission", "Versand prüfen"),
        design::Tone::Warning,
    );
    design::paragraph(
        ui,
        tr!(
            "Check your browser and inbox for confirmation. If in doubt, don’t submit again.",
            "Prüfe im Browser und im Postfach, ob die Bewerbung eingegangen ist. Sende sie bei Unsicherheit nicht erneut ab."
        ),
    );
    if !locked {
        design::hint(
            ui,
            tr!(
                "Once you’re sure, update the application status above.",
                "Sobald du sicher bist, ändere oben den Status der Bewerbung."
            ),
        );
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

    pub(super) fn handing_over(&self, key: &str) -> bool {
        self.assist.running && self.pending.is_some() && self.task.key.as_deref() == Some(key)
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
            ui.small(tr!("Check the other listing for this job. An application or unconfirmed submission already exists there.", "Für einen anderen Fundort dieser Stelle gibt es schon eine Bewerbung oder einen ungeklärten Versand. Bitte dort prüfen."));
            return Ok(());
        }
        let open = matches!(status.as_str(), "Neu" | "Merkliste" | "In Arbeit");
        let current = target(e);
        let reservation = (e.status == "Versand prüfen" || open && !e.form_address.is_empty())
            .then(|| reserved_address(e))
            .flatten();
        if current.is_none() && reservation.is_none() {
            self.assist.invalidate();
            if status == "Versand prüfen" {
                check_delivery(ui, false);
            } else if open {
                design::hint(
                    ui,
                    tr!(
                        "Apply through the original listing, then update the status here.",
                        "Bewerbung über die Originalanzeige abschließen. Danach den Status hier aktualisieren."
                    ),
                );
            }
            return Ok(());
        }
        design::surface(ui, |ui| {
            self.form_panel(ui, key, &owner, open, current, reservation)
        })
    }

    fn form_panel(
        &mut self,
        ui: &mut Ui,
        key: &str,
        owner: &str,
        open: bool,
        current: Option<Target>,
        reservation: Option<String>,
    ) -> Result<()> {
        design::section(
            ui,
            tr!(
                "Single application in a visible browser",
                "Einzelbewerbung im sichtbaren Browser"
            ),
        );
        let e = &self.w.entries[key];
        let status = &self.w.entries[owner].status;
        if self.assist.running {
            ui.label(tr!(
                "The assistant is working in the browser.",
                "Die Assistenz arbeitet gerade im Browser."
            ));
            return Ok(());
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
            // A saved decision supersedes any instruction to finish in the browser.
            if status == "Versand prüfen" {
                check_delivery(ui, false);
            } else if sent(status) {
                if let Some(result) = &self.assist.last
                    && result.stage == Stage::Confirmed
                {
                    browser_result(ui, result);
                }
                ui.label(tr_format!(
                    "Status “{status}” · Assistant remains locked.",
                    "Status „{status}“ · Die Assistenz bleibt gesperrt."
                ));
            } else {
                design::hint(
                    ui,
                    tr!(
                        "You ignored this job. Select “Restore” to edit it again.",
                        "Diese Stelle ist ignoriert. Über „Wiederherstellen“ kannst du sie erneut bearbeiten."
                    ),
                );
            }
            return Ok(());
        }
        if let Some(result) = &self.assist.last
            && result.stage == Stage::Nothing
        {
            browser_result(ui, result);
        }
        ui.label(design::bold(
            ui,
            format!("{} · {}", e.job.title, e.employer_label()),
            18.,
        ));
        design::hint(ui, target.form_url());
        design::paragraph(
            ui,
            design::bold(
                ui,
                tr!("Filling the form may already send contact details and your resume to the provider.", "Schon beim Ausfüllen können Kontaktdaten und Lebenslauf an den Anbieter gehen."),
                17.,
            )
            .color(ui.visuals().warn_fg_color),
        );
        design::explanation(
            ui,
            tr!(
                "The app fills nothing unless the job title clearly matches. Handle logins, security prompts and other questions yourself.",
                "Ohne eindeutig passenden Stellentitel füllt die App nichts aus. Anmeldung, Sicherheitsabfragen und weitere Fragen übernimmst du selbst."
            ),
        );
        ui.add_space(4.);
        // Keep the contact fields first in the tab order at either width.
        let columns = if ui.available_width() >= 1040. { 2 } else { 1 };
        let selection = ui.columns(columns, |cols| -> Result<_> {
            self.form_contact(&mut cols[0])?;
            Ok(self.form_document(&mut cols[columns - 1], key))
        })?;
        let Some(draft) = selection else {
            return Ok(());
        };
        let e = &self.w.entries[key];
        self.assist.show(self.review_form(key, &target, draft));
        let repeated = self.detail.restrict_submission();
        ui.separator();
        if self.detail.applied_before() {
            ui.label(tr!("An application already exists. The app can only fill in fields. Check whether you want to apply again.", "Für diese Stelle gibt es schon eine Bewerbung. Die App kann nur ausfüllen. Prüfe, ob du dich erneut bewerben möchtest."));
        } else if self.detail.lookup_failed {
            ui.label(tr!("Could not check previous applications. The app can only fill in fields. Reopen this job to check again.", "Frühere Bewerbungen konnten nicht geprüft werden. Die App kann nur ausfüllen. Öffne die Stelle für eine neue Prüfung erneut."));
        } else if repeated {
            ui.label(tr!("This form link already has an application. The app can only fill in fields. Check that the link opens the new job in your browser.", "Für diesen Formularlink ist bereits eine Bewerbung vermerkt. Die App kann nur ausfüllen. Prüfe im Browser, ob der Link zur neuen Stelle führt."));
        } else if !target.submits() {
            ui.label(tr!("This listing is on the employer’s website. The assistant can fill the Greenhouse form for you to submit in the browser.", "Die Anzeige liegt auf der Seite des Arbeitgebers. Das Greenhouse-Formular kannst du ausfüllen lassen und im Browser selbst absenden."));
        }
        ui.checkbox(
            &mut self.assist.checked,
            tr!(
                "Job, contact details and file checked",
                "Stelle, Kontaktdaten und Datei geprüft"
            ),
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
            let (title, hint) = if *send {
                (
                    tr!(
                        "2 · Allow one submission",
                        "2 · Einmaligen Versand freigeben"
                    ),
                    tr!(
                        "Only “Submit once now” lets the app submit this application. Answer remaining questions yourself in the browser.",
                        "Nur „Jetzt einmal absenden“ erlaubt der App, diese Bewerbung zu versenden. Offene Fragen beantwortest du selbst im Browser."
                    ),
                )
            } else {
                (
                    tr!("2 · Continue in browser", "2 · Im Browser weiterarbeiten"),
                    tr!(
                        "The app fills known fields. You review the details and submit in your browser.",
                        "Die App füllt bekannte Felder aus. Du prüfst die Angaben und sendest selbst im Browser ab."
                    ),
                )
            };
            design::section(ui, title);
            design::paragraph(ui, hint);
            let mut cancel = false;
            ui.horizontal_wrapped(|ui| {
                let proceed = if *send {
                    ui.button(tr!("Submit once now", "Jetzt einmal absenden"))
                        .clicked()
                } else {
                    primary(ui, tr!("Fill only now", "Jetzt nur ausfüllen"))
                };
                if proceed {
                    action = Some(*send);
                }
                cancel = ui
                    .button(tr!("Back to review", "Zurück zur Prüfung"))
                    .clicked();
            });
            if cancel {
                self.assist.offer = None;
            }
        } else {
            design::section(ui, tr!("1 · Review listing", "1 · Anzeige prüfen"));
            design::paragraph(
                ui,
                tr!(
                    "First the app checks the job board without sending application data. You then decide whether to continue.",
                    "Die App prüft zuerst die Stellenliste, ohne Bewerbungsdaten zu übertragen. Erst danach entscheidest du, ob du fortfährst."
                ),
            );
            ui.add_enabled_ui(self.assist.checked, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if primary(ui, tr!("Fill only", "Nur ausfüllen")) {
                        action = Some(false);
                    }
                    if target.submits()
                        && !repeated
                        && ui
                            .button(tr!(
                                "Submit this application once",
                                "Diese Bewerbung einmal absenden"
                            ))
                            .clicked()
                    {
                        action = Some(true);
                    }
                });
            });
        }
        if let Some(send) = action {
            self.start(key, target, draft, send)?;
        }
        Ok(())
    }

    fn form_contact(&mut self, ui: &mut Ui) -> Result<()> {
        ui.label(design::bold(
            ui,
            tr!("Contact details", "Kontaktdaten"),
            18.,
        ));
        design::hint(
            ui,
            tr!(
                "First name, last name and email are required. Changes are saved locally for this profile.",
                "Vorname, Nachname und E-Mail sind erforderlich. Änderungen werden lokal für das ganze Profil gespeichert."
            ),
        );
        let contact = &mut self.w.profile.contact;
        let mut changed = design::fields(
            ui,
            (tr!("First name", "Vorname"), &mut contact.first),
            (tr!("Last name", "Nachname"), &mut contact.last),
        );
        changed |= design::fields(
            ui,
            (tr!("Email", "E-Mail"), &mut contact.email),
            (tr!("Phone", "Telefon"), &mut contact.phone),
        );
        if changed {
            self.assist.invalidate();
            self.save_typing(ui.ctx(), None)?;
        }
        Ok(())
    }

    fn form_document(&mut self, ui: &mut Ui, key: &str) -> Option<bool> {
        ui.label(design::bold(
            ui,
            tr!("Resume for the form", "Lebenslauf für das Formular"),
            18.,
        ));

        let p = &self.w.profile;
        let e = &self.w.entries[key];
        let ready = self.approved && self.selected_draft(e);
        let mut draft = match &p.cv_file {
            Some(_) => ready && self.assist.draft.unwrap_or_default(),
            None => true,
        };
        ui.vertical(|ui| {
            if let Some(file) = &p.cv_file {
                ui.radio_value(
                    &mut draft,
                    false,
                    tr_format!(
                        "Original “{}”, unchanged",
                        "Original „{}“, unverändert",
                        file.name
                    ),
                );
            }
            ui.add_enabled_ui(ready, |ui| {
                ui.radio_value(
                    &mut draft,
                    true,
                    tr!(
                        "Draft for this job as a Word file",
                        "Entwurf für diese Stelle als Word-Datei"
                    ),
                )
            });
        });
        if !ready {
            design::hint(
                ui,
                if !e.draft.trim().is_empty() && !self.selected_draft(e) {
                    tr!(
                        "To create a Word file, deselect the original PDF above and review the draft.",
                        "Für die Word-Datei oben das Original-PDF abwählen und den Entwurf prüfen."
                    )
                } else if p.cv_file.is_none() {
                    tr!(
                        "Import a PDF or Word resume, or create and confirm the draft above.",
                        "Importiere einen Lebenslauf als PDF oder Word-Datei oder erstelle und bestätige oben den Entwurf."
                    )
                } else {
                    tr!(
                        "For a tailored version, create and confirm the draft above.",
                        "Für eine angepasste Fassung erstelle und bestätige oben den Entwurf."
                    )
                },
            );
        }
        if self.assist.draft != Some(draft) && p.cv_file.is_some() {
            self.assist.draft = Some(draft);
            self.assist.checked = false;
        }
        if draft && !ready {
            self.assist.invalidate();
            return None;
        }
        Some(draft)
    }

    /// The form is reserved. Only the user can resolve an uncertain handover.
    fn unresolved(
        &mut self,
        ui: &mut Ui,
        key: &str,
        address: String,
        current: Option<Target>,
    ) -> Result<()> {
        if !self.review_lock(ui, key, &address, current)? {
            return Ok(());
        }
        let last = self
            .assist
            .last
            .as_ref()
            .filter(|result| matches!(result.stage, Stage::Filled | Stage::Unclear));
        if last.is_some_and(|result| result.stage == Stage::Filled) {
            design::section(ui, tr!("Continue in browser", "Im Browser weiterarbeiten"));
        } else {
            check_delivery(ui, true);
        }
        if let Some(result) = last {
            browser_result(ui, result);
        }
        design::hint(
            ui,
            tr_format!(
                "Submission blocked for {address}",
                "Versandsperre für: {address}"
            ),
        );
        design::section(ui, tr!("Record outcome", "Ergebnis festhalten"));
        design::paragraph(
            ui,
            tr!(
                "The app cannot track later browser actions. Record the outcome here without submitting anything.",
                "Die App erkennt spätere Schritte im Browser nicht. Hier vermerkst du das Ergebnis, ohne etwas zu versenden."
            ),
        );
        let entry = &self.w.entries[key];
        if entry.status == "Versand prüfen" {
            let valid = proposed_date(
                ui,
                entry,
                tr!("This report uses the", "Für den Nachweis gilt der"),
            );
            if entry.applied_on.is_empty() {
                design::hint(
                    ui,
                    tr!(
                        "If you applied earlier, change the date first.",
                        "Wenn du die Bewerbung früher abgeschickt hast, ändere zuerst das Datum."
                    ),
                );
            }
            if design::link(ui, tr!("Edit application date", "Bewerbungsdatum ändern")).clicked() {
                self.detail.request = Some(Section::ProofDate);
            }
            if ui
                .add_enabled(
                    !self.assist.unsent && valid,
                    egui::Button::new(tr!(
                        "I submitted the application",
                        "Ich habe die Bewerbung abgesendet"
                    )),
                )
                .clicked()
            {
                self.decide_with_form(key, "Beworben", Some(&address))?;
                self.detail.request = Some(Section::ProofDate);
                return Ok(());
            }
        }
        ui.separator();
        ui.checkbox(
            &mut self.assist.unsent,
            tr!(
                "Verified: no application was submitted",
                "Geprüft: Es wurde keine Bewerbung abgesendet"
            ),
        );
        design::explanation(
            ui,
            tr!(
                "If in doubt, keep the block to prevent duplicate applications. Removing it saves the previous date and application method in history.",
                "Lass die Sperre bei Unsicherheit bestehen, um eine doppelte Bewerbung zu vermeiden. Beim Aufheben speichert die App bisherige Angaben zu Datum und Bewerbungsweg im Verlauf."
            ),
        );
        if ui
            .add_enabled(
                self.assist.unsent,
                egui::Button::new(tr!("Unblock", "Sperre aufheben")),
            )
            .clicked()
        {
            let mut e = self.w.entries[key].clone();
            log(
                &mut e,
                tr!(
                    "Unblocked · You confirmed nothing was submitted.",
                    "Versandsperre aufgehoben · laut Nutzer nichts abgesendet"
                )
                .into(),
            );
            if e.status == "Versand prüfen" {
                set_status(&mut e, "In Arbeit");
            }
            e.form_address.clear();
            self.db.withdraw_form(self.id, key, &e, None, &address)
                .map_err(|err| err.context(tr!("Submission remains blocked. Check write permissions and free space, then try again.", "Sperre bleibt erhalten. Bitte Schreibrechte und Speicherplatz prüfen und erneut versuchen.")))?;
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
                && (!draft || self.approved && self.selected_draft(&self.w.entries[key]))
                && (!send || target.submits() && !self.detail.restrict_submission()),
            tr!(
                "Review the job, contact details and file again.",
                "Bitte die Stelle, Kontaktdaten und Datei erneut prüfen."
            )
        );
        let p = &self.w.profile;
        let contact = p.contact.clone();
        ensure!(
            !contact.first.trim().is_empty()
                && !contact.last.trim().is_empty()
                && contact.email.contains('@'),
            tr!("Check name and email.", "Name und E-Mail prüfen.")
        );
        let e = &self.w.entries[key];
        self.task_free()?;
        ensure!(
            self.selected.as_deref() == Some(key) && !self.db.locked(target.address())?,
            tr!(
                "This application is already locked. Check submission.",
                "Diese Bewerbung ist bereits gesperrt. Bitte den Versand prüfen."
            )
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
            tr!(
                "Chrome or Chromium is missing. You can still use the assistant later.",
                "Chrome oder Chromium fehlt. Die Stelle bleibt für die Assistenz verfügbar."
            )
        );
        let (name, bytes, text) = match &p.cv_file {
            Some(file) if !draft => (
                file.name.clone(),
                self.db.profile_file(self.id, file)?,
                p.cv.clone(),
            ),
            _ => (
                tr!("Resume.docx", "Lebenslauf.docx").into(),
                cv::render(
                    std::path::Path::new(tr!("Resume.docx", "Lebenslauf.docx")),
                    &e.draft,
                )?,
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
        let assist = self.assist.assistant();
        let (id, key) = (self.id, key.to_owned());
        self.launch_firm(
            tr!(
                "Browser open · Check the form there",
                "Browser läuft · Bitte das Formular dort prüfen"
            ),
            move || {
                let title = &before.job.title;
                let outcome = assist(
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
    mod channel;
    mod previous;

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

    /// Draw just the form at a narrow width, without opening any page.
    fn form_view(app: &mut App, key: &str) -> (String, Vec<String>) {
        let ctx = egui::Context::default();
        style(&ctx);
        ctx.enable_accesskit();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(350., 2400.),
            )),
            ..Default::default()
        };
        let out = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| app.assist(ui, key).unwrap());
        });
        let mut text = String::new();
        for shape in out.shapes {
            if let egui::Shape::Text(t) = shape.shape {
                text.push_str(t.galley.text());
                text.push('\n');
            }
        }
        let disabled = out
            .platform_output
            .accesskit_update
            .unwrap()
            .nodes
            .into_iter()
            .filter(|(_, n)| n.role() == accesskit::Role::Button && n.is_disabled())
            .filter_map(|(_, n)| n.label().map(str::to_owned))
            .collect();
        (text, disabled)
    }

    #[test]
    fn the_form_explains_which_title_can_receive_personal_data_before_consent() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut app, key, before, address) = app(dir.path())?;
        app.assisted(
            app.id,
            &key,
            &before,
            &address,
            &Contact::default(),
            outcome(Stage::Nothing),
        )?;
        app.w.entries.get_mut(&key).unwrap().job.title = "Fachkraft".into();
        app.select(Some(key.clone()));
        app.approved = true;
        let (start, _) = form_view(&mut app, &key);
        let consent = start
            .find("Stelle, Kontaktdaten und Datei geprüft")
            .unwrap();
        assert!(start[..consent].contains("eindeutig passenden Stellentitel"));
        assert!(start[..consent].contains("Schon beim Ausfüllen"));
        assert!(start[..consent].contains("Fachkraft"));
        assert!(!app.assist.checked && !app.db.locked(&address)?);
        Ok(())
    }

    #[test]
    fn the_form_prompts_a_full_browser_review_when_thirty_questions_are_shown() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut app, key, before, address) = app(dir.path())?;
        app.assist.key.clone_from(&key);
        let mut result = outcome(Stage::Filled);
        result.open = (1..=30).map(|id| format!("Frage {id}")).collect();
        app.assisted(app.id, &key, &before, &address, &Contact::default(), result)?;
        let (pending, _) = form_view(&mut app, &key);
        let first = pending.find("Frage 1").unwrap();
        assert!(pending[..first].contains("höchstens 30 Hinweise"));
        assert!(pending.contains("Frage 30"));
        assert!(app.db.locked(&address)?);
        Ok(())
    }

    #[test]
    fn form_review_distinguishes_the_board_check_from_each_final_action() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut app = App::new(Store::open(dir.path())?, false)?;
        app.new_name = "Test".into();
        app.create()?;
        let key = "https://job-boards.greenhouse.io/example/jobs/123";
        let mut e = entry("Greenhouse", "Greenhouse:example:123", key);
        e.job.source = "Greenhouse".into();
        e.job.title = "Labor".into();
        app.w.entries.insert(key.into(), e);
        app.select(Some(key.into()));
        app.w.profile.contact = Contact {
            first: "Alex".into(),
            last: "Beispiel".into(),
            email: "alex@example.invalid".into(),
            ..Default::default()
        };
        let (empty, _) = form_view(&mut app, key);
        assert!(empty.contains("Importiere einen Lebenslauf"));
        assert!(!empty.contains("Nur ausfüllen"));
        app.approved = true;
        app.assist.simulate_missing_browser = true;
        for send in [false, true] {
            app.assist.checked = false;
            let (start, _) = form_view(&mut app, key);
            assert!(start.contains("1 · Anzeige prüfen"));
            assert!(start.contains("ohne Bewerbungsdaten zu übertragen"));
            assert!(start.contains("für das ganze Profil"));
            assert!(!start.contains("Jetzt einmal absenden"));
            assert!(app.assist.offer.is_none());
            app.assist.checked = true;
            app.detail.sample_board = Some(Ok(vec![app.w.entries[key].job.clone()].into()));
            app.start(key, target(&app.w.entries[key]).unwrap(), true, send)?;
            crate::ui::tests::finish(&mut app)?;
            let (review, _) = form_view(&mut app, key);
            assert_eq!(review.contains("2 · Im Browser weiterarbeiten"), !send);
            assert_eq!(review.contains("2 · Einmaligen Versand freigeben"), send);
            assert_eq!(review.contains("Jetzt einmal absenden"), send);
            assert_eq!(review.contains("Jetzt nur ausfüllen"), !send);
            assert!(review.contains("Zurück zur Prüfung"));
            assert!(!app.db.locked(key)?);
        }
        Ok(())
    }

    #[test]
    fn recording_a_manual_submission_replaces_the_browser_instructions() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut app, key, before, address) = app(dir.path())?;
        app.assist.key.clone_from(&key);
        let mut result = outcome(Stage::Filled);
        result.text = "Bitte selbst absenden.".into();
        app.assisted(app.id, &key, &before, &address, &Contact::default(), result)?;
        let (pending, disabled) = form_view(&mut app, &key);
        assert!(pending.contains("Im Browser weiterarbeiten"));
        assert!(pending.contains("Gehaltswunsch"));
        assert!(pending.contains("ohne etwas zu versenden"));
        assert!(disabled.iter().any(|label| label == "Sperre aufheben"));
        app.assist.unsent = true;
        let (_, disabled) = form_view(&mut app, &key);
        assert!(
            disabled
                .iter()
                .any(|label| label == "Ich habe die Bewerbung abgesendet")
        );
        app.assist.unsent = false;
        app.decide(&key, "Beworben")?;
        let (done, _) = form_view(&mut app, &key);
        assert!(done.contains("Status „Beworben“"));
        assert!(!done.contains("selbst absenden") && !done.contains("Gehaltswunsch"));
        assert!(app.db.locked(&address)?);
        Ok(())
    }

    #[test]
    fn unknown_delivery_and_ignored_jobs_are_never_shown_as_sent() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut app, key, _, address) = app(dir.path())?;
        for stage in [Some(Stage::Unclear), None] {
            app.assist.key.clone_from(&key);
            app.assist.last = stage.map(outcome);
            let (pending, _) = form_view(&mut app, &key);
            assert!(pending.contains("Browser und im Postfach"));
            assert!(pending.contains("nicht erneut ab"));
            assert!(!pending.contains("Im Browser weiterarbeiten"));
            assert!(app.db.locked(&address)?);
        }
        let other = "https://job-boards.greenhouse.io/example/jobs/456";
        let mut e = entry("Greenhouse", "Greenhouse:example:456", other);
        e.status = "Versand prüfen".into();
        app.w.entries.insert(other.into(), e);
        let (pending, _) = form_view(&mut app, other);
        assert!(pending.contains("Versand prüfen") && pending.contains("ändere oben den Status"));
        assert!(!pending.contains("als versandt"));
        app.w.entries.get_mut(other).unwrap().board = None;
        let (manual, _) = form_view(&mut app, other);
        assert!(manual.contains("Versand prüfen") && manual.contains("ändere oben den Status"));
        let e = app.w.entries.get_mut(other).unwrap();
        e.board = Some(Source::new("Greenhouse", "example"));
        e.status = "Ignoriert".into();
        let (ignored, _) = form_view(&mut app, other);
        assert!(ignored.contains("Wiederherstellen") && !ignored.contains("als versandt"));
        Ok(())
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

    #[test]
    fn a_running_handover_keeps_its_status_until_the_browser_answers() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut app, key, before, address) = app(dir.path())?;
        app.select(Some(key.clone()));
        let (_tx, rx) = mpsc::channel();
        app.pending = Some(rx);
        app.task.key = Some(key.clone());
        app.task.firm = true;
        app.assist.running = true;
        assert!(app.decide(&key, "Merkliste").is_err());
        assert_eq!(app.db.load(app.id)?.entries[&key].status, "Versand prüfen");
        app.pending = None;
        app.assisted(
            app.id,
            &key,
            &before,
            &address,
            &Contact::default(),
            outcome(Stage::Confirmed),
        )?;
        assert_eq!(app.db.load(app.id)?.entries[&key].status, "Beworben");
        app.decide(&key, "Gespräch")?;
        assert_eq!(app.db.load(app.id)?.entries[&key].status, "Gespräch");
        Ok(())
    }
}
