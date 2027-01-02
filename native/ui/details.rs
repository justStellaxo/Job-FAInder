mod calendar;
pub(super) mod capture;
mod caution;
mod contacts;
mod listing;
mod navigation;
pub(super) use navigation::Section;
mod overview;
pub(super) use listing::Checked;
mod pay;
mod prior;

use super::*;
use anyhow::Context;
use calendar::{Event as Meeting, When, ics};
use chrono::{Local, NaiveDate, Utc};

/// Only one origin is needed. Following a cycle of related ads must not
/// create an ever-growing back stack.
pub(super) struct Related {
    key: String,
    cursor: Option<usize>,
}

/// What is known about the open job beyond its entry.
#[derive(Default)]
pub(super) struct State {
    key: String,
    pub(super) returning: Option<resume::Origin>,
    pub(super) related: Option<Related>,
    pub(super) request: Option<Section>,
    /// Applications of the other profiles. They change only with the profile.
    others: Option<Vec<(String, Entry)>>,
    prior: Vec<prior::Prior>,
    /// A form address can have been used for a different vacancy.
    form_used: bool,
    pub(super) lookup_failed: bool,
    cautions: Vec<caution::Hint>,
    repeats: Vec<String>,
    pay_region: Option<usize>,
    /// Only the first change while this editor has focus archives the previous note.
    editing_notes: bool,
    link: Option<Checked>,
    #[cfg(test)]
    pub(super) sample_board: Option<Result<sources::Batch>>,
}

impl State {
    /// The same posting was already applied for, here or in another profile.
    pub(super) fn applied_before(&self) -> bool {
        self.prior.iter().any(|p| p.same)
    }

    pub(super) fn restrict_submission(&self) -> bool {
        self.lookup_failed || self.form_used || self.applied_before()
    }

    /// Recompute hints and groups on the next frame, keeping the other profiles.
    pub(super) fn invalidate(&mut self) {
        self.key.clear();
    }

    /// An application of another profile changed.
    pub(super) fn reload(&mut self) {
        *self = Self::default();
    }
}

pub(super) fn sent(status: &str) -> bool {
    application_status(status)
}

/// Only the posting that owns the text may advertise a draft. A shared
/// submission status can belong to another posting in the same group.
pub(super) fn source_label(entry: &Entry, status: &str) -> String {
    let source = crate::language::label(&entry.job.source);
    let local = if sent(status) {
        entry.status.as_str()
    } else {
        status
    };
    let was_sent = sent(status);
    let status = crate::language::label(status);
    if !matches!(local, "Neu" | "Merkliste" | "In Arbeit") || apply::draft_section(entry).is_none()
    {
        format!("{source} · {status}")
    } else if was_sent {
        tr_format!(
            "{source} · Draft · “{status}” on another listing",
            "{source} · Entwurf · „{status}“ am anderen Fundort"
        )
    } else {
        tr_format!(
            "{source} · {status} · Draft",
            "{source} · {status} · Entwurf"
        )
    }
}

pub(super) fn date(text: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(text.trim(), "%Y-%m-%d").ok()
}

/// A manual status change and a browser handoff record the same day.
pub(super) fn proposed_date(ui: &mut Ui, e: &Entry, prefix: &str) -> bool {
    if e.applied_on.is_empty() {
        let today = Local::now().format("%d.%m.%Y");
        ui.label(tr_format!(
            "{prefix} {today} (today).",
            "{prefix} {today} (heute)."
        ));
    } else if let Some(day) = date(&e.applied_on) {
        ui.label(format!("{prefix} {}.", day.format("%d.%m.%Y")));
    } else {
        ui.colored_label(
            ui.visuals().error_fg_color,
            tr!(
                "Correct the application date first.",
                "Bitte korrigiere zuerst das Bewerbungsdatum."
            ),
        );
        return false;
    }
    true
}

pub(super) fn now() -> String {
    Local::now().format("%Y-%m-%d %H:%M").to_string()
}

pub(super) fn log(e: &mut Entry, text: String) {
    e.activity.push(Activity { time: now(), text });
}

fn notes(ui: &mut Ui, e: &mut Entry, editing: &mut bool, owner: (i64, &str)) -> bool {
    // Keep the text available for the history without copying it on every redraw.
    let mut text = std::borrow::Cow::Borrowed(e.notes.as_str());
    let label = ui.label(design::bold(ui, tr!("Notes", "Notizen"), 16.)).id;
    let response = ui
        .add(
            egui::TextEdit::multiline(&mut text)
                .id_salt(("notes", owner))
                .desired_width(f32::INFINITY)
                .desired_rows(3),
        )
        .labelled_by(label);
    let changed = response.changed() && text.as_ref() != e.notes;
    if changed {
        let current = text.into_owned();
        if !*editing && !e.notes.is_empty() {
            log(
                e,
                tr_format!("Previous note: {}", "Vorherige Notiz: {}", e.notes),
            );
        }
        e.notes = current;
    }
    *editing = response.has_focus() && (*editing || changed);
    changed
}

fn archive_channel(e: &mut Entry) {
    let prior = std::mem::take(&mut e.channel);
    if !prior.trim().is_empty() {
        log(
            e,
            tr_format!(
                "Previous application method: {prior}",
                "Bewerbungsweg vor der Korrektur: {prior}"
            ),
        );
    }
}

/// An older version of the app could leave a previous application's
/// channel in an unsubmitted entry. A deliberate import has no correction.
pub(super) fn previous_channel(e: &Entry) -> bool {
    !sent(&e.status)
        && !e.channel.is_empty()
        && e.applied_job.is_some()
        && e.activity.iter().any(|a| {
            a.text
                .split_once(" → ")
                .is_some_and(|(from, to)| sent(from) && STAGES.contains(&to) && !sent(to))
        })
}

pub(super) fn retain_unsent_details(e: &mut Entry) {
    if sent(&e.status) {
        return;
    }
    if previous_channel(e) {
        archive_channel(e);
    }
    if !e.applied_on.is_empty() {
        let prior = std::mem::take(&mut e.applied_on);
        if !e.notes.is_empty() {
            e.notes.push('\n');
        }
        e.notes.push_str(&tr_format!(
            "Application date with status “{}”: {prior}",
            "Bewerbungsdatum beim Status „{}“: {prior}",
            e.status
        ));
    }
}

pub(super) fn set_status(e: &mut Entry, status: &str) {
    retain_unsent_details(e);
    if sent(&e.status) && !sent(status) {
        if !e.applied_on.is_empty() {
            let prior = std::mem::take(&mut e.applied_on);
            log(
                e,
                tr_format!(
                    "Previous application date: {prior}",
                    "Bewerbungsdatum vor der Korrektur: {prior}"
                ),
            );
        }
        archive_channel(e);
        if !e.proof_company.is_empty() || !e.proof_title.is_empty() {
            log(
                e,
                tr_format!(
                    "Report before status correction · Employer “{}” · Job “{}”",
                    "Nachweis vor der Statuskorrektur · Arbeitgeber „{}“ · Stelle „{}“",
                    e.proof_company,
                    e.proof_title
                ),
            );
            e.proof_company.clear();
            e.proof_title.clear();
        }
    }
    log(e, format!("{} → {status}", e.status));
    if sent(status) && !sent(&e.status) || status == "Beworben" && e.applied_job.is_none() {
        e.applied_job = Some(e.job.clone());
    }
    e.status = status.into();
    if status == "Beworben" && e.applied_on.is_empty() {
        e.applied_on = Local::now().date_naive().to_string();
    }
}

pub(super) fn revert(e: &mut Entry, status: String) -> Result<()> {
    ensure!(
        !sent(&e.status) || sent(&status),
        "{}",
        tr_format!(
            "“{}” stays in place. You can’t recall a submitted application here.",
            "„{}“ bleibt bestehen. Eine versandte Bewerbung lässt sich hier nicht zurückholen.",
            e.status
        )
    );
    log(e, format!("Rückgängig: {} → {status}", e.status));
    e.status = status;
    Ok(())
}

pub(super) fn restore_notes(e: &mut Entry, notes: String) {
    if e.notes != notes && !e.notes.is_empty() {
        log(
            e,
            tr_format!(
                "Note before undo: {}",
                "Notiz vor dem Zurücknehmen: {}",
                e.notes
            ),
        );
    }
    e.notes = notes;
}

/// Keep what left the app, later edits of the draft do not change it.
pub(super) fn keep_text(e: &mut Entry, label: &str, text: String) {
    log(e, label.into());
    e.versions.push(Version {
        file: None,
        time: now(),
        label: label.into(),
        text,
    });
}

fn changed_text(before: &str, after: &str) -> bool {
    before.split_whitespace().ne(after.split_whitespace())
}

/// The live board check and the saved application snapshot must agree on
/// what changed. Compare the effective workplace, not the provider's raw flag.
fn posting_changes(old: &Job, new: &Job) -> impl Iterator<Item = &'static str> {
    let (a, b) = (&old.details, &new.details);
    [
        (
            tr!("Title", "Titel"),
            old.title.as_str(),
            new.title.as_str(),
        ),
        (tr!("Employer", "Arbeitgeber"), &old.company, &new.company),
        (tr!("Location", "Ort"), &old.location, &new.location),
        (
            tr!("Work model", "Arbeitsmodell"),
            old.mode().label(),
            new.mode().label(),
        ),
        (
            tr!("Job description", "Anzeigentext"),
            &old.description,
            &new.description,
        ),
        (tr!("Pay", "Vergütung"), &a.salary, &b.salary),
        (tr!("Contract", "Vertrag"), &a.contract, &b.contract),
        (
            tr!("Application deadline", "Bewerbungsfrist"),
            &a.expires,
            &b.expires,
        ),
        (tr!("Language", "Sprache"), &a.language, &b.language),
        (
            tr!("Experience level", "Erfahrungsstufe"),
            &a.level,
            &b.level,
        ),
        (
            tr!("Application address", "Bewerbungsadresse"),
            &a.email,
            &b.email,
        ),
        (
            tr!("Date posted", "Veröffentlichungsdatum"),
            &a.published,
            &b.published,
        ),
        (
            tr!("Last updated", "Aktualisierungsdatum"),
            &a.updated,
            &b.updated,
        ),
        (tr!("Source", "Quelle"), &old.source, &new.source),
        (tr!("Job ID", "Stellenkennung"), &old.id, &new.id),
    ]
    .into_iter()
    // Line breaks and blanks vary between downloads of the same posting.
    .filter_map(|(name, before, after)| changed_text(before, after).then_some(name))
    .chain((old.url != new.url).then_some(tr!("Destination", "Zieladresse")))
    .chain(
        (a.retained_description != b.retained_description).then_some(tr!(
            "Job description availability",
            "Verfügbarkeit des Anzeigentexts"
        )),
    )
}

pub(super) fn differs(old: &Job, new: &Job) -> bool {
    posting_changes(old, new).next().is_some()
}

/// A feed can move to another application while a confirmation is on screen.
pub(super) struct Correction {
    opened: String,
    owner: String,
    previous: String,
    revision: u64,
    stage: String,
}

impl Correction {
    pub(super) fn new(w: &Workspace, key: &str, stage: &str) -> Self {
        let owner = w.status_key(key);
        let e = &w.entries[&owner];
        Self {
            opened: key.into(),
            owner,
            previous: e.status.clone(),
            revision: e.decision_revision,
            stage: stage.into(),
        }
    }

    fn valid(&self, w: &Workspace, key: &str) -> bool {
        self.opened == key
            && self.owner == w.status_key(key)
            && w.entries
                .get(&self.owner)
                .is_some_and(|e| self.previous == e.status && self.revision == e.decision_revision)
    }
}

const SALARIES: &str = "https://web.arbeitsagentur.de/entgeltatlas/";

impl App {
    pub(super) fn decide(&mut self, key: &str, status: &str) -> Result<()> {
        self.decide_with_form(key, status, None)
    }

    pub(super) fn decide_with_form(
        &mut self,
        key: &str,
        status: &str,
        address: Option<&str>,
    ) -> Result<()> {
        let mut owner = self.w.status_key(key);
        ensure!(
            owner == key || !self.w.separate_applications(key),
            tr!(
                "Open the application whose status you want to change.",
                "Bitte öffne die Bewerbung, deren Status du ändern möchtest."
            )
        );
        let tracker = self.w.tracker(key);
        let revision = self
            .w
            .group(key)
            .iter()
            .map(|k| self.w.entries[k].decision_revision)
            .max()
            .unwrap_or_default()
            .saturating_add(1);
        // A new application belongs to the posting the applicant actually opened.
        // Subsequent updates and corrections belong to the existing application.
        if sent(status) && !sent(&self.w.entries[&owner].status) {
            key.clone_into(&mut owner);
        }
        ensure!(
            !self.handing_over(&owner),
            tr!(
                "Wait for the browser assistant to respond before changing status.",
                "Bitte vor der Statusänderung die Rückmeldung der Browserassistenz abwarten."
            )
        );
        let e = self.w.entries.get_mut(&owner).unwrap();
        let previous = e.status.clone();
        let undated = e.applied_on.is_empty();
        if previous == "Versand prüfen" && status == "Beworben" {
            ensure!(
                undated || date(&e.applied_on).is_some(),
                tr!(
                    "Correct the application date first.",
                    "Bitte korrigiere zuerst das Bewerbungsdatum."
                )
            );
        }
        if let Some(address) = address {
            // Validate against the stored reservation before changing the live
            // entry, the undo buffer or the list. A failed check is not retryable
            // through the general save button.
            ensure!(
                owner == key && e.status == "Versand prüfen" && status == "Beworben",
                tr!(
                    "Open the original application.",
                    "Bitte die ursprüngliche Bewerbung öffnen."
                )
            );
            let mut copy = e.clone();
            copy.decision_revision = revision;
            address.clone_into(&mut copy.form_address);
            set_status(&mut copy, status);
            self.db.confirm_form(self.id, key, &copy, address)?;
            *e = copy;
            self.unsaved.remove(key);
        } else {
            e.decision_revision = revision;
            set_status(e, status);
        }
        let automatic_date = (undated && !e.applied_on.is_empty()).then(|| e.applied_on.clone());
        self.status = format!("{}: {}", e.job.title, crate::language::label(status));
        // A date rescued from older data must survive undoing the decision.
        self.undo = (sent(&previous) == sent(status)).then(|| Undo {
            key: owner.clone(),
            opened: key.into(),
            notes: self.w.entries[&tracker].notes.clone(),
            tracker,
            status: previous,
            automatic_date,
        });
        self.approved = false;
        self.correction = None;
        self.view.basis = None;
        self.detail.invalidate();
        if address.is_none() {
            self.save(&owner)?;
        }
        Ok(())
    }

    fn look_up(&mut self, key: &str) {
        if self.detail.others.is_none() {
            // Cache a successful empty result, never a failed read. Reopening
            // the posting retries the check before a new send can be offered.
            match self.db.elsewhere(self.id, sent) {
                Ok(found) => {
                    self.detail.others = Some(found);
                    self.detail.lookup_failed = false;
                }
                Err(err) => {
                    self.error = tr_format!(
                        "Cannot read other profiles’ applications: {err}",
                        "Bewerbungen anderer Profile nicht lesbar: {err}"
                    );
                    self.detail.lookup_failed = true;
                }
            }
        }
        let e = &self.w.entries[key];
        let own = self
            .w
            .entries
            .iter()
            .filter(|(k, e)| *k != key && sent(&e.status))
            .map(|(k, e)| (Some(k.as_str()), self.w.profile.name.as_str(), e));
        let others = self.detail.others.iter().flatten();
        let others = others.map(|(profile, e)| (None, profile.as_str(), e));
        let form = e
            .board
            .as_ref()
            .and_then(|board| browser::posting_target(board, &e.job))
            .map(|form| target(form.address()));
        let mut used = false;
        let sent = own.chain(others).inspect(|(_, _, old)| {
            if let Some(address) = &form {
                let snapshot = old.applied_job.as_ref().unwrap_or(&old.job);
                used |= target(&snapshot.url) == *address || target(&old.form_address) == *address;
            }
        });
        let prior = prior::find(&e.job, sent);
        self.detail.form_used = used;
        let mut repeats = self.w.group(key);
        repeats.retain(|k| k != key);
        self.detail.cautions = caution::hints(&e.job);
        self.detail.repeats = repeats;
        self.detail.prior = prior;
        self.detail.pay_region = pay::region(&e.job.location);
        self.detail.key = key.into();
    }

    /// Two postings that look alike are different jobs. Remembered on both sides.
    fn separate(&mut self, key: &str, other: &str) -> Result<()> {
        self.w.separate(key, other);
        self.correction = None;
        self.unsaved.extend([key.to_owned(), other.to_owned()]);
        self.detail.invalidate();
        self.view.basis = None;
        self.save_entries()
    }

    /// Everything that speaks for a second look before applying.
    fn cautions(&mut self, ui: &mut Ui, key: &str) -> Result<()> {
        let e = &self.w.entries[key];
        for (day, text) in [
            (
                &e.missing_since,
                tr!(
                    "Missing since this date",
                    "Seit diesem Tag nicht mehr gefunden"
                ),
            ),
            (
                &e.changed_on,
                tr!("Text change detected on", "Textänderung erkannt am"),
            ),
            (
                &e.details_changed_on,
                tr!(
                    "Location, pay or deadline changed on",
                    "Ort, Vergütung oder Frist geändert am"
                ),
            ),
        ] {
            if !day.is_empty() {
                ui.colored_label(ui.visuals().error_fg_color, format!("{text}: {day}"));
            }
        }
        if e.closed && !e.job.details.expired() {
            ui.colored_label(
                ui.visuals().error_fg_color,
                tr!(
                    "The employer closed this listing.",
                    "Der Arbeitgeber hat die Anzeige geschlossen."
                ),
            );
        }
        let mut open = None;
        if !self.detail.prior.is_empty() {
            ui.scope(|ui| {
                design::badge(
                    ui,
                    if self.detail.applied_before() {
                        tr!(
                            "You already applied for this job",
                            "Für diese Stelle gibt es schon eine Bewerbung"
                        )
                    } else {
                        tr!(
                            "Similar application at this employer",
                            "Ähnliche Bewerbung bei diesem Arbeitgeber"
                        )
                    },
                    design::Tone::Warning,
                );
                for p in self.detail.prior.iter().take(5) {
                    if let Some(k) = &p.key {
                        if design::link(ui, &p.text).clicked() {
                            open = Some(k.clone());
                        }
                    } else {
                        ui.label(tr_format!(
                            "{} · Profile “{}”",
                            "{} · Profil „{}“",
                            p.text,
                            p.profile
                        ));
                    }
                }
                if self.detail.prior.len() > 5 {
                    ui.small(tr_format!(
                        "and {} more",
                        "und {} weitere",
                        self.detail.prior.len() - 5
                    ));
                }
            });
        }
        let mut separate = None;
        for (index, other) in self.detail.repeats.iter().enumerate() {
            let Some(o) = self.w.entries.get(other) else {
                continue;
            };
            ui.horizontal_wrapped(|ui| {
                ui.small(tr!("Possible duplicate:", "Mögliche Dublette:"));
                let status = self.w.task_status(other);
                let text = format!("{} · {}", o.job.title, source_label(o, status));
                if design::link(ui, &text).clicked() {
                    open = Some(other.clone());
                }
                let split = ui.small_button(tr!("Separate jobs", "Gehört nicht zusammen"));
                ui.ctx().accesskit_node_builder(split.id, |node| {
                    node.set_label(tr_format!(
                        "Separate jobs: {} · Listing {}",
                        "Gehört nicht zusammen: {} · Fundort {}",
                        o.job.source,
                        index + 1
                    ));
                });
                if split.clicked() {
                    separate = Some(other.clone());
                }
            });
        }
        if !self.detail.cautions.is_empty() {
            ui.scope(|ui| {
                design::badge(ui, tr!("Review before applying", "Vor der Bewerbung genauer prüfen"), design::Tone::Warning);
                for hint in &self.detail.cautions {
                    ui.label(design::bold(ui, hint.label, 17.));
                    design::explanation(ui, format!("„{}“", hint.passage));
                }
                design::explanation(ui, tr!("Automated text scan. Matches are inconclusive, and no matches do not guarantee a safe listing.", "Automatische Textsuche. Ein Treffer beweist nichts, und ohne Treffer ist eine Anzeige nicht geprüft."));
            });
        }
        if let Some(other) = separate {
            self.separate(key, &other)?;
        }
        if let Some(other) = open {
            self.select_related(other);
        }
        Ok(())
    }

    pub(super) fn details(&mut self, ui: &mut Ui, key: &str) -> Result<()> {
        if self.focus_details {
            self.detail.editing_notes = false;
        }
        if self.focus_details || self.detail.key != key {
            self.look_up(key);
        }
        ui.spacing_mut().item_spacing.y = 5.;
        if self.posting_navigation(ui) {
            return Ok(());
        }
        let (original, board) = self.w.task_posting(key);
        overview::heading(ui, &self.w.entries[key], original, board);
        let proof_at_top = self.proof_fields(ui, key)?;
        self.original_link(ui, key)?;
        self.cautions(ui, key)?;
        if self.selected.as_deref() != Some(key) {
            return Ok(());
        }
        let owner = self.w.status_key(key);
        let e = &self.w.entries[&owner];
        let independent = self.w.separate_applications(key);
        let ambiguous = independent && owner != key;
        if !self.detail.repeats.is_empty() {
            if ambiguous {
                design::hint(
                    ui,
                    tr!(
                        "Here you can edit documents, notes and appointments for this listing. For status and application date, open the relevant application above.",
                        "Hier bearbeitest du nur die Unterlagen, Notizen und Termine dieses Fundorts. Für Status und Bewerbungsdatum öffne oben die jeweilige Bewerbung."
                    ),
                );
            } else if independent {
                design::hint(
                    ui,
                    tr!(
                        "This job has separate applications. Status, notes and tasks apply to the selected application.",
                        "Zu dieser Stelle gibt es getrennte Bewerbungen. Status, Notiz und Aufgabe gehören jeweils zur ausgewählten Bewerbung."
                    ),
                );
            } else {
                design::hint(
                    ui,
                    tr!(
                        "These listings share status, notes, tasks and follow-ups. Choose “Separate jobs” to split unrelated listings.",
                        "Status, Notiz, Aufgabe und Wiedervorlage gelten für diese Fundorte gemeinsam. Mit „Gehört nicht zusammen“ lassen sich verschiedene Stellen trennen."
                    ),
                );
            }
            if !ambiguous && owner != key && sent(&e.status) {
                ui.strong(tr_format!(
                    "Applied via {} · Status and date belong to this application",
                    "Bewerbung über {} · Status und Bewerbungsdatum gehören zu dieser Bewerbung",
                    e.job.source
                ));
            }
        }
        let (decision, advance, request) = design::surface(ui, |ui| {
            let actions = self.posting_actions(ui, key, &owner, ambiguous);
            ui.add_space(5.);
            overview::description(ui, key, &self.w.entries[key], &mut self.detail.pay_region);
            actions
        });
        let application = if ambiguous { key } else { &owner };
        ui.spacing_mut().item_spacing.y = 8.;
        let (export_follow_up, appointment) = design::surface(ui, |ui| {
            self.tracking(ui, key, application, independent, proof_at_top, request)
        })?;
        if let Some(status) = decision
            && self.correction.take().is_none_or(|c| c.valid(&self.w, key))
        {
            self.decide(key, &status)?;
        }
        if let Some(day) = export_follow_up {
            let text = self.follow_up_calendar(key, day)?;
            self.save_calendar(tr!("Follow-up.ics", "Wiedervorlage.ics"), &text)?;
        }
        if let Some(text) = appointment {
            self.save_calendar(tr!("Appointment.ics", "Termin.ics"), &text)?;
        }
        if advance && self.reminders.origin.is_none() && !self.report.opened {
            if let Some(next) = self.next_new(key) {
                self.select_row(next);
            } else {
                self.navigate(self.page, true);
            }
            return Ok(());
        }
        let e = self.w.entries.get_mut(key).unwrap();
        if e.job.source != "Demo"
            && let Some(company) = e.employer()
        {
            if ui
                .button(tr!(
                    "Look up company name with SearXNG",
                    "Firmennamen mit SearXNG recherchieren"
                ))
                .clicked()
            {
                let (url, company) = (self.local_url.clone(), company.to_owned());
                self.launch_cancellable(
                    tr!("Researching company…", "Firmenrecherche …"),
                    move |cancel| Event::Research(crate::search::research(&url, &company, cancel)),
                );
                return Ok(());
            }
            for item in &e.research {
                if web_url(&item.url).is_some() {
                    let title = if item.title.trim().is_empty() {
                        &item.url
                    } else {
                        &item.title
                    };
                    design::external(ui, title, &item.url);
                    design::explanation(ui, &item.snippet);
                }
            }
        }
        self.application(ui, key, request)?;
        if self.selected.as_deref() == Some(key) {
            Section::Form.show(ui, request, |ui| self.assist(ui, key))?;
        }
        Ok(())
    }

    fn posting_actions(
        &mut self,
        ui: &mut Ui,
        key: &str,
        owner: &str,
        ambiguous: bool,
    ) -> (Option<String>, bool, Option<Section>) {
        let e = &self.w.entries[owner];
        let mut decision = None;
        let mut advance = false;
        let mut request = self.detail.request.take();
        let start = self.jump_links(ui, key, &e.status, &mut request);
        let handing_over = self.handing_over(owner);
        if handing_over {
            ui.label(tr!(
                "You can change the status once the browser assistant finishes.",
                "Die Browserassistenz läuft. Danach kannst du den Status ändern."
            ));
        }
        if self
            .correction
            .as_ref()
            .is_some_and(|c| ambiguous || handing_over || !c.valid(&self.w, key))
        {
            self.correction = None;
            self.status = tr!(
                "Application changed. Check the status again.",
                "Die Bewerbung hat sich geändert. Bitte den Status erneut prüfen."
            )
            .into();
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.;
            if ambiguous {
                return;
            }
            if handing_over {
                ui.disable();
            }
            let mut stage = e.status.as_str();
            let combo = row_combo(ui, "review", crate::language::label(stage))
                .height((ui.ctx().screen_rect().height() - 110.).clamp(170., 520.))
                .show_ui(ui, |ui| {
                    ui.spacing_mut().interact_size.y = 30.;
                    ui.spacing_mut().item_spacing.y = 3.;
                    for &name in STAGES {
                        ui.selectable_value(&mut stage, name, crate::language::label(name));
                    }
                    reveal_focus(ui);
                });
            describe_combo(&combo.response, "Status", crate::language::label(&e.status));
            if stage != e.status {
                if sent(&e.status) && !sent(stage) {
                    self.correction = Some(Correction::new(&self.w, key, stage));
                } else {
                    self.correction = None;
                    decision = Some(stage.to_owned());
                }
            }
            if e.status == "Neu" {
                let zone = ui.add_sized(
                    [180., 32.],
                    egui::Label::new(
                        RichText::new(tr!("← Swipe here →", "← Hier wischen →"))
                            .color(design::MUTED),
                    )
                    .sense(egui::Sense::DRAG),
                );
                if zone.drag_started()
                    && let Some(start) = ui.input(|i| i.pointer.press_origin())
                {
                    ui.data_mut(|data| data.insert_temp(zone.id, start));
                }
                if zone.drag_stopped()
                    && let Some(start) = ui.data_mut(|data| data.remove_temp::<egui::Pos2>(zone.id))
                    && let Some(end) = ui.input(|i| i.pointer.latest_pos())
                {
                    let delta = end - start;
                    if delta.x.abs() >= 75. && delta.x.abs() > 2. * delta.y.abs() {
                        decision = Some(
                            if delta.x > 0. {
                                "Merkliste"
                            } else {
                                "Ignoriert"
                            }
                            .into(),
                        );
                        advance = true;
                    }
                }
                for (label, status, key) in [
                    (tr!("← Ignore", "← Ignorieren"), "Ignoriert", Key::I),
                    (tr!("Save →", "Merken →"), "Merkliste", Key::M),
                ] {
                    if ui.button(label).clicked()
                        || !self.closing
                            && ui.is_enabled()
                            && shortcut(ui.ctx(), Modifiers::ALT, key)
                    {
                        decision = Some(status.into());
                        advance = true;
                    }
                }
            }
            if e.status == "Ignoriert" && ui.button(tr!("Restore", "Wiederherstellen")).clicked() {
                decision = Some("Neu".into());
            }
        });
        if e.status == "Neu" {
            design::hint(
                ui,
                tr_format!(
                    "Alt+I ignore  ·  Alt+M save  ·  {UNDO_KEY} undo",
                    "Alt+I ignorieren  ·  Alt+M merken  ·  {UNDO_KEY} rückgängig",
                    UNDO_KEY = crate::language::label(UNDO_KEY)
                ),
            );
        }
        if !ambiguous
            && !handing_over
            && e.status == "Versand prüfen"
            && report::posting(e).source != "Demo"
        {
            ui.horizontal_wrapped(|ui| {
                proposed_date(ui, e, tr!("“Applied” uses the", "Bei „Beworben“ gilt der"));
                if design::link(ui, tr!("Edit submission date", "Versanddatum bearbeiten"))
                    .clicked()
                {
                    request = Some(Section::ProofDate);
                }
            });
        }
        if start {
            decision = Some("In Arbeit".into());
        }
        if let Some(stage) = self.correction.as_ref().map(|c| c.stage.clone()) {
            design::section(
                ui,
                tr_format!(
                    "Change status to “{}”?",
                    "Status auf „{}“ korrigieren?",
                    crate::language::label(&stage)
                ),
            );
            design::paragraph(
                ui,
                tr!(
                    "This does not withdraw a submitted application. Browser assistant blocks remain active. Previous date and application method move to history.",
                    "Das zieht keine versandte Bewerbung zurück. Eine Sperre der Browserassistenz bleibt bestehen. Bisherige Angaben zu Datum und Bewerbungsweg werden in den Verlauf verschoben."
                ),
            );
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button(tr!("Correct status", "Status korrigieren"))
                    .clicked()
                {
                    decision = Some(stage);
                }
                if ui
                    .button(tr!("Keep status", "Status beibehalten"))
                    .clicked()
                {
                    self.correction = None;
                }
            });
        }
        (decision, advance, request)
    }

    fn tracking(
        &mut self,
        ui: &mut Ui,
        key: &str,
        application: &str,
        independent: bool,
        proof_at_top: bool,
        request: Option<Section>,
    ) -> Result<(Option<NaiveDate>, Option<String>)> {
        let tracker = self.w.tracker(key);
        // A newly discovered duplicate may already have its own task. Preserve
        // both until the person edits the shared task, even if they edit notes.
        for other in self
            .w
            .group(key)
            .iter()
            .filter(|k| !independent && **k != tracker)
        {
            let item = &self.w.entries[other];
            if self.w.task_visible(other) {
                if item.follow_up.is_empty() {
                    ui.small(tr_format!(
                        "Another task at {} · undated · {}",
                        "Weitere Aufgabe bei {} · ohne Datum · {}",
                        item.job.source,
                        item.next_task
                    ));
                } else {
                    ui.small(tr_format!(
                        "Another follow-up at {} · {} · {}",
                        "Weitere Wiedervorlage bei {} · {} · {}",
                        item.job.source,
                        item.follow_up,
                        item.next_task
                    ));
                }
                ui.small(tr!("Changing date or task replaces all previous tasks with a shared one. Choose “Separate jobs” to edit the previous tasks individually.", "Änderst du Datum oder Aufgabe, ersetzt die gemeinsame Aufgabe alle bisherigen. Mit „Gehört nicht zusammen“ kannst du die bisherigen Aufgaben wieder einzeln bearbeiten."));
            }
        }
        let e = self.w.entries.get_mut(&tracker).unwrap();
        let split = if ui.available_width() >= 840. { 2 } else { 1 };
        let mut task_changed = false;
        let note_changed = Section::Tracking.show(ui, request, |ui| {
            design::section(ui, tr!("Notes and appointments", "Notizen und Termine"));
            ui.columns(split, |cols| {
                let changed = notes(
                    &mut cols[0],
                    e,
                    &mut self.detail.editing_notes,
                    (self.id, &tracker),
                );
                let ui = &mut cols[split - 1];
                let fields = if ui.available_width() < 410. { 1 } else { 2 };
                ui.columns(fields, |cols| {
                    task_changed |= keyed_field(
                        &mut cols[0],
                        ("follow-up", &tracker),
                        tr!("Follow-up (YYYY-MM-DD)", "Wiedervorlage (JJJJ-MM-TT)"),
                        &mut e.follow_up,
                    );
                    task_changed |= keyed_field(
                        &mut cols[fields - 1],
                        ("task", &tracker),
                        tr!("Next task", "Nächste Aufgabe"),
                        &mut e.next_task,
                    );
                });
                changed
            })
        });
        let follow_up = date(&e.follow_up);
        if follow_up.is_some() {
            design::explanation(
                ui,
                tr!(
                    "The calendar file includes task, date, job, employer, status and full job link.",
                    "Die Kalenderdatei enthält die Aufgabe mit Datum, Stelle, Arbeitgeber, Status und vollständigem Stellenlink."
                ),
            );
        }
        let export_follow_up = follow_up.filter(|_| {
            ui.button(tr!(
                "Follow-up as calendar file (ICS)",
                "Wiedervorlage als Kalenderdatei (ICS)"
            ))
            .clicked()
        });
        if !e.follow_up.is_empty() && follow_up.is_none() {
            ui.colored_label(
                ui.visuals().error_fg_color,
                tr!(
                    "Check follow-up date, e.g. 2027-01-15.",
                    "Wiedervorlage: Datum prüfen, z. B. 2027-01-15."
                ),
            );
        }
        if note_changed || task_changed {
            e.tracking_revision = e.tracking_revision.saturating_add(1);
            if task_changed {
                self.w.edited_follow_up(&tracker);
            }
            self.view.basis = None;
            self.approved = false;
            self.save_typing(ui.ctx(), Some(&tracker))?;
        }
        let e = self.w.entries.get_mut(application).unwrap();
        let application_changed = !proof_at_top
            && report::application_fields(ui, e, request, application, &mut self.undo);
        if let Some(old) = &e.applied_job {
            let old = old.with_employer(e.board.as_ref());
            let current = e.job.with_employer(e.board.as_ref());
            let changes = posting_changes(&old, &current).collect::<Vec<_>>();
            let title = if changes.is_empty() {
                tr!(
                    "Listing at application · unchanged",
                    "Anzeige bei der Bewerbung · unverändert"
                )
                .into()
            } else {
                tr_format!(
                    "Listing at application · {} changed",
                    "Anzeige bei der Bewerbung · {} geändert",
                    changes.join(", ")
                )
            };
            egui::CollapsingHeader::new(title)
                .id_salt("applied_job")
                .show(ui, |ui| {
                    ui.strong(&old.title);
                    ui.label(format!(
                        "{}   /   {}   /   {}",
                        old.company,
                        old.location,
                        crate::language::label(old.mode().label())
                    ));
                    ui.label(old.details.summary());
                    attribution(ui, &old, e.board.as_ref());
                    if old.has_description() {
                        design::paragraph(ui, &old.description);
                    } else {
                        ui.label(tr!(
                            "No job description saved.",
                            "Kein Anzeigentext gespeichert."
                        ));
                    }
                });
        }
        if application_changed {
            self.approved = false;
            self.save_typing(ui.ctx(), Some(application))?;
        }
        let (contact_changed, appointment) = self.contacts(ui, key, request);
        let e = self.w.entries.get_mut(key).unwrap();
        if !e.activity.is_empty() {
            egui::CollapsingHeader::new(tr_format!(
                "History · {}",
                "Verlauf · {}",
                e.activity.len()
            ))
            .id_salt("activity")
            .show(ui, |ui| {
                for item in e.activity.iter().rev() {
                    ui.label(format!("{}  ·  {}", item.time, item.text));
                }
            });
        }
        let mut retrieve = None;
        if !e.versions.is_empty() {
            let title = tr_format!(
                "Exported and shared versions · {}",
                "Exportierte und übergebene Fassungen · {}",
                e.versions.len()
            );
            egui::CollapsingHeader::new(title)
                .id_salt("versions")
                .show(ui, |ui| {
                    ui.small(tr!("Unchanged copies. When you delete your resume, the app asks whether to keep them.", "Unveränderte Kopien. Beim Löschen des Lebenslaufs fragt die App, ob sie bleiben sollen."));
                    for (i, item) in e.versions.iter().enumerate().rev() {
                        egui::CollapsingHeader::new(format!("{}  ·  {}", item.time, item.label))
                            .id_salt(i)
                            .show(ui, |ui| {
                                if let Some(file) = &item.file {
                                    let label = tr_format!("Save version as · {} · {}", "Fassung speichern unter · {} · {}", file.name, documents::size(file.bytes as usize));
                                    if ui.button(label).clicked() {
                                        retrieve = Some(file.clone());
                                    }
                                } else {
                                    ui.small(tr!("Older version · text only.", "Ältere Fassung · nur Text gespeichert."));
                                }
                                if ui.button(tr!("Copy text", "Text kopieren")).clicked() {
                                    ui.ctx().copy_text(item.text.clone());
                                }
                                design::paragraph(ui, &item.text);
                            });
                    }
                });
        }
        if contact_changed {
            self.approved = false;
            self.save_typing(ui.ctx(), Some(key))?;
        }
        if let Some(file) = retrieve {
            let suffix = file
                .name
                .rsplit('.')
                .next()
                .unwrap_or_default()
                .to_ascii_lowercase();
            let safe = match suffix.as_str() {
                "pdf" | "docx" | "eml" | "txt" | "md" | "markdown" | "text" => &suffix,
                _ => "bin",
            };
            let name = documents::file_name(&[tr!("Version", "Fassung")], safe);
            if let Some(path) = self
                .dialog
                .clone()
                .add_filter(safe.to_ascii_uppercase(), &[safe])
                .set_file_name(name)
                .save_file()
            {
                let output = documents::Output::for_format(&path, safe)?;
                let bytes = self.db.version_file(self.id, &file)?;
                output.write(&bytes)?;
                self.saved(tr!(
                    "Unchanged version saved",
                    "Unveränderte Fassung gespeichert"
                ));
            }
        }
        Ok((export_follow_up, appointment))
    }
}

#[test]
fn comparison_covers_structured_posting_changes_and_ignores_layout() {
    let old = Job {
        title: "Rust Developer".into(),
        ..Default::default()
    };
    let mut new = old.clone();
    new.title = "Rust  \n Developer".into();
    assert!(!differs(&old, &new));
    new.company = "Beispiel GmbH".into();
    new.url = "https://example.invalid/job".into();
    new.work_mode = Some(Mode::Hybrid);
    new.details.language = "de".into();
    new.details.level = "Senior".into();
    new.details.email = "jobs@example.invalid".into();
    new.details.expires = "2099-03-15".into();
    let fields = posting_changes(&old, &new).collect::<Vec<_>>();
    for field in [
        "Arbeitgeber",
        "Zieladresse",
        "Arbeitsmodell",
        "Sprache",
        "Erfahrungsstufe",
        "Bewerbungsadresse",
        "Bewerbungsfrist",
    ] {
        assert!(fields.contains(&field), "{field} fehlt in {fields:?}");
    }
}

#[cfg(test)]
mod tests;
