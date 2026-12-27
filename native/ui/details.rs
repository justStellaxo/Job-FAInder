mod calendar;
pub(super) mod capture;
mod caution;
mod contacts;
mod listing;
pub(super) use listing::Checked;
mod pay;
mod prior;

use super::*;
use anyhow::Context;
use calendar::{Event as Meeting, When, ics};
use chrono::{Local, NaiveDate, Utc};

/// What is known about the open job beyond its entry.
#[derive(Default)]
pub(super) struct State {
    key: String,
    /// Applications of the other profiles. They change only with the profile.
    others: Option<Vec<(String, Entry)>>,
    prior: Vec<prior::Prior>,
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

pub(super) fn date(text: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(text.trim(), "%Y-%m-%d").ok()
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
    let label = ui.label("Notizen").id;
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
            log(e, format!("Vorherige Notiz: {}", e.notes));
        }
        e.notes = current;
    }
    *editing = response.has_focus() && (*editing || changed);
    changed
}

/// Older workspaces can contain a date beside an unsent job. It is not
/// evidence for a new application, but the original date must stay readable.
pub(super) fn retain_unsent_date(e: &mut Entry) {
    if !sent(&e.status) && !e.applied_on.is_empty() {
        let prior = std::mem::take(&mut e.applied_on);
        if !e.notes.is_empty() {
            e.notes.push('\n');
        }
        e.notes.push_str(&format!(
            "Bewerbungsdatum beim Status „{}“: {prior}",
            e.status
        ));
    }
}

pub(super) fn set_status(e: &mut Entry, status: &str) {
    retain_unsent_date(e);
    if sent(&e.status) && !sent(status) && !e.applied_on.is_empty() {
        let prior = std::mem::take(&mut e.applied_on);
        log(e, format!("Bewerbungsdatum vor der Korrektur: {prior}"));
    }
    if sent(&e.status)
        && !sent(status)
        && (!e.proof_company.is_empty() || !e.proof_title.is_empty())
    {
        log(
            e,
            format!(
                "Nachweis vor der Statuskorrektur · Arbeitgeber „{}“ · Stelle „{}“",
                e.proof_company, e.proof_title
            ),
        );
        e.proof_company.clear();
        e.proof_title.clear();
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
        "„{}“ bleibt bestehen. Eine versandte Bewerbung lässt sich hier nicht zurückholen.",
        e.status
    );
    log(e, format!("Rückgängig: {} → {status}", e.status));
    e.status = status;
    Ok(())
}

pub(super) fn restore_notes(e: &mut Entry, notes: String) {
    if e.notes != notes && !e.notes.is_empty() {
        log(e, format!("Notiz vor dem Zurücknehmen: {}", e.notes));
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

/// The live board check and the saved application snapshot must agree on
/// what changed. Compare the effective workplace, not the provider's raw flag.
fn posting_changes(old: &Job, new: &Job) -> impl Iterator<Item = &'static str> {
    let (a, b) = (&old.details, &new.details);
    [
        ("Titel", old.title.as_str(), new.title.as_str()),
        ("Arbeitgeber", &old.company, &new.company),
        ("Ort", &old.location, &new.location),
        ("Arbeitsmodell", old.mode().label(), new.mode().label()),
        ("Anzeigentext", &old.description, &new.description),
        ("Vergütung", &a.salary, &b.salary),
        ("Vertrag", &a.contract, &b.contract),
        ("Bewerbungsfrist", &a.expires, &b.expires),
        ("Sprache", &a.language, &b.language),
        ("Erfahrungsstufe", &a.level, &b.level),
        ("Bewerbungsadresse", &a.email, &b.email),
        ("Veröffentlichungsdatum", &a.published, &b.published),
        ("Aktualisierungsdatum", &a.updated, &b.updated),
        ("Quelle", &old.source, &new.source),
        ("Stellenkennung", &old.id, &new.id),
    ]
    .into_iter()
    // Line breaks and blanks vary between downloads of the same posting.
    .filter_map(|(name, before, after)| {
        before
            .split_whitespace()
            .ne(after.split_whitespace())
            .then_some(name)
    })
    .chain((old.url != new.url).then_some("Zieladresse"))
    .chain(
        (a.retained_description != b.retained_description)
            .then_some("Verfügbarkeit des Anzeigentexts"),
    )
}

#[cfg(test)]
fn differs(old: &Job, new: &Job) -> bool {
    posting_changes(old, new).next().is_some()
}

const SALARIES: &str = "https://web.arbeitsagentur.de/entgeltatlas/";

impl App {
    pub(super) fn decide(&mut self, key: &str, status: &str) -> Result<()> {
        let mut owner = self.w.status_key(key);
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
        let e = self.w.entries.get_mut(&owner).unwrap();
        let previous = e.status.clone();
        e.decision_revision = revision;
        set_status(e, status);
        self.status = format!("{}: {status}", e.job.title);
        // A date rescued from older data must survive undoing the decision.
        self.undo = (sent(&previous) == sent(status)).then(|| Undo {
            key: owner.clone(),
            opened: key.into(),
            notes: self.w.entries[&tracker].notes.clone(),
            tracker,
            status: previous,
        });
        self.approved = false;
        self.correction = None;
        self.view.basis = None;
        self.detail.invalidate();
        self.save(&owner)
    }

    fn look_up(&mut self, key: &str) {
        if self.detail.others.is_none() {
            let found = self.db.elsewhere(self.id, sent);
            self.detail.others = Some(found.unwrap_or_else(|err| {
                self.error = format!("Bewerbungen anderer Profile nicht lesbar: {err}");
                Vec::new()
            }));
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
        let prior = prior::find(&e.job, own.chain(others));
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
            (&e.missing_since, "Seit diesem Tag nicht mehr gefunden"),
            (&e.changed_on, "Textänderung erkannt am"),
            (
                &e.details_changed_on,
                "Ort, Vergütung oder Frist geändert am",
            ),
        ] {
            if !day.is_empty() {
                ui.colored_label(Color32::DARK_RED, format!("{text}: {day}"));
            }
        }
        if e.closed && !e.job.details.expired() {
            ui.colored_label(
                Color32::DARK_RED,
                "Der Arbeitgeber hat die Anzeige geschlossen.",
            );
        }
        let mut open = None;
        if !self.detail.prior.is_empty() {
            ui.group(|ui| {
                ui.strong(if self.detail.applied_before() {
                    "Für diese Stelle gibt es schon eine Bewerbung"
                } else {
                    "Ähnliche Bewerbung bei diesem Arbeitgeber"
                });
                for p in self.detail.prior.iter().take(5) {
                    if let Some(k) = &p.key {
                        if as_link(ui.link(&p.text)).clicked() {
                            open = Some(k.clone());
                        }
                    } else {
                        ui.label(format!("{} · Profil „{}“", p.text, p.profile));
                    }
                }
                if self.detail.prior.len() > 5 {
                    ui.small(format!("und {} weitere", self.detail.prior.len() - 5));
                }
            });
        }
        let mut separate = None;
        let owner = self.w.status_key(key);
        let status = &self.w.entries[&owner].status;
        for (index, other) in self.detail.repeats.iter().enumerate() {
            let Some(o) = self.w.entries.get(other) else {
                continue;
            };
            ui.horizontal_wrapped(|ui| {
                ui.small("Mögliche Dublette:");
                let status = if sent(&o.status) { &o.status } else { status };
                let text = format!("{} · {} · {status}", o.job.title, o.job.source);
                if as_link(ui.link(text)).clicked() {
                    open = Some(other.clone());
                }
                let split = ui.small_button("Gehört nicht zusammen");
                ui.ctx().accesskit_node_builder(split.id, |node| {
                    node.set_label(format!(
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
            ui.group(|ui| {
                ui.strong("Vor der Bewerbung genauer prüfen");
                for hint in &self.detail.cautions {
                    ui.label(format!("{}:", hint.label));
                    ui.small(format!("„{}“", hint.passage));
                }
                ui.small("Automatische Textsuche. Ein Treffer beweist nichts, und ohne Treffer ist eine Anzeige nicht geprüft.");
            });
        }
        if let Some(other) = separate {
            self.separate(key, &other)?;
        }
        if open.is_some() {
            self.select(open);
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
        let report = self.report.back_label();
        let back = ui.button(report.as_deref().unwrap_or("← Zur Liste"));
        if std::mem::take(&mut self.focus_details)
            && ui.input(|i| i.pointer.time_since_last_click() > 0.5)
        {
            back.request_focus();
        }
        if back.clicked() {
            let page = if report.is_some() {
                Page::Report
            } else {
                self.page
            };
            self.navigate(page, !back.clicked_by(egui::PointerButton::Primary));
            return Ok(());
        }
        self.proof_fields(ui, key)?;
        let e = self.w.entries.get_mut(key).unwrap();
        ui.heading(&e.job.title);
        if let Some(reference) = e.job.page_reference() {
            ui.small(format!("Stellenkennung: {reference}"));
        }
        ui.strong(format!(
            "{}   /   {}   /   {}   /   {}",
            e.employer_label(),
            e.job.location,
            e.job.mode().label(),
            e.job.source
        ));
        ui.colored_label(
            ACCENT,
            format!(
                "Passung zum Profil: {} %   ·   {}",
                e.score,
                e.reasons.join("   ·   ")
            ),
        );
        let summary = e.job.overview();
        if !summary.is_empty() {
            ui.label(summary);
        }
        attribution(ui, &e.job, e.board.as_ref());
        let known: Vec<_> = [
            ("Erfasst am", &e.first_seen),
            ("Zuletzt geladen", &e.last_seen),
            ("Fundort", &e.origin),
            ("Geprüft", &e.checked),
        ]
        .into_iter()
        .filter(|(_, s)| !s.is_empty())
        .map(|(k, v)| format!("{k}: {v}"))
        .collect();
        if !known.is_empty() {
            ui.small(known.join("  ·  "));
        }
        if e.initiative {
            ui.label("Initiativbewerbung ohne ausgeschriebene Stelle");
        }
        self.original_link(ui, key)?;
        pay::comparison(ui, &mut self.detail.pay_region);
        self.cautions(ui, key)?;
        if self.selected.as_deref() != Some(key) {
            return Ok(());
        }
        let e = self.w.entries.get_mut(key).unwrap();
        if !e.job.has_description() && web_url(&e.job.url).is_some() {
            ui.label("Kein Anzeigentext vorhanden. Bitte die Originalanzeige öffnen und prüfen.");
        } else if e.job.excerpt() {
            ui.label("Suchhinweis · Der Text ist nur ein Ausschnitt. Ausschreibung und Arbeitgeber direkt auf der Zielseite prüfen.");
        }
        if let Some(hint) = &e.original_hint {
            ui.collapsing("Ursprünglicher Suchhinweis", |ui| {
                ui.label(&hint.source);
                ui.label(hint.text());
                ui.small(hint.details.summary());
            });
        }
        let owner = self.w.status_key(key);
        let tracker = self.w.tracker(key);
        let e = &self.w.entries[&owner];
        let independent = self.w.separate_applications(key);
        if !self.detail.repeats.is_empty() {
            if independent {
                design::hint(
                    ui,
                    "Zu dieser Stelle gibt es getrennte Bewerbungen. Status, Notiz und Aufgabe gehören jeweils zur ausgewählten Bewerbung.",
                );
            } else {
                design::hint(
                    ui,
                    "Status, Notiz, Aufgabe und Wiedervorlage gelten für diese Fundorte gemeinsam. Mit „Gehört nicht zusammen“ lassen sich verschiedene Stellen trennen.",
                );
            }
            if owner != key && sent(&e.status) {
                ui.strong(format!(
                    "Bewerbung über {} · Änderungen gelten für diese Bewerbung",
                    e.job.source
                ));
            }
        }
        let mut decision = None;
        let mut advance = false;
        ui.horizontal_wrapped(|ui| {
            let mut stage = e.status.as_str();
            let combo = row_combo(ui, "review", stage)
                .height((ui.ctx().screen_rect().height() - 110.).clamp(170., 520.))
                .show_ui(ui, |ui| {
                    ui.spacing_mut().interact_size.y = 30.;
                    ui.spacing_mut().item_spacing.y = 3.;
                    for &name in STAGES {
                        ui.selectable_value(&mut stage, name, name);
                    }
                    reveal_focus(ui);
                });
            describe_combo(&combo.response, "Status", &e.status);
            if stage != e.status {
                if sent(&e.status) && !sent(stage) {
                    self.correction = Some(stage.into());
                } else {
                    self.correction = None;
                    decision = Some(stage.to_owned());
                }
            }
            if e.status == "Neu" {
                let zone = ui.add_sized(
                    [180., 32.],
                    egui::Label::new("← Hier wischen →").sense(egui::Sense::DRAG),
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
                    ("← Ignorieren", "Ignoriert", Key::I),
                    ("Merken →", "Merkliste", Key::M),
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
                ui.small(format!(
                    "Alt+I ignorieren · Alt+M merken · {UNDO_KEY} rückgängig"
                ));
            }
            if e.status == "Ignoriert" && ui.button("Wiederherstellen").clicked() {
                decision = Some("Neu".into());
            }
        });
        if let Some(stage) = self.correction.clone() {
            ui.strong(format!("Status auf „{stage}“ korrigieren?"));
            ui.label("Das zieht keine versandte Bewerbung zurück. Eine Sperre der Browserassistenz bleibt bestehen. Das bisherige Bewerbungsdatum wird in den Verlauf verschoben.");
            ui.horizontal_wrapped(|ui| {
                if ui.button("Status korrigieren").clicked() {
                    decision = Some(stage);
                }
                if ui.button("Status beibehalten").clicked() {
                    self.correction = None;
                }
            });
        }
        // A newly discovered duplicate may already have its own task. Preserve
        // both until the person edits the shared task, even if they edit notes.
        for other in self
            .w
            .group(key)
            .iter()
            .filter(|k| !independent && **k != tracker)
        {
            let item = &self.w.entries[other];
            if !item.follow_up.is_empty() && self.w.follow_up_visible(other) {
                ui.small(format!(
                    "Weitere Wiedervorlage bei {} · {} · {}",
                    item.job.source, item.follow_up, item.next_task
                ));
                ui.small("Änderst du Datum oder Aufgabe, gilt die neue Wiedervorlage für alle Fundorte. Mit „Gehört nicht zusammen“ kannst du die bisherigen Aufgaben wieder einzeln bearbeiten.");
            }
        }
        let e = self.w.entries.get_mut(&tracker).unwrap();
        let note_changed = notes(ui, e, &mut self.detail.editing_notes, (self.id, &tracker));
        let mut task_changed = false;
        let columns = if ui.available_width() < 420. { 1 } else { 2 };
        ui.columns(columns, |cols| {
            task_changed |= field(&mut cols[0], "Wiedervorlage (JJJJ-MM-TT)", &mut e.follow_up);
            task_changed |= field(&mut cols[columns - 1], "Nächste Aufgabe", &mut e.next_task);
        });
        let follow_up = date(&e.follow_up);
        let export_follow_up =
            follow_up.filter(|_| ui.button("Wiedervorlage als Kalenderdatei (ICS)").clicked());
        if !e.follow_up.is_empty() && follow_up.is_none() {
            ui.colored_label(
                Color32::DARK_RED,
                "Wiedervorlage: Datum prüfen, z. B. 2027-01-15.",
            );
        }
        if note_changed || task_changed {
            e.tracking_revision = e.tracking_revision.saturating_add(1);
            if task_changed {
                self.w.edited_follow_up(&tracker);
            }
            self.view.basis = None;
            self.approved = false;
            self.save(&tracker)?;
        }
        let e = self.w.entries.get_mut(&owner).unwrap();
        let mut application_changed = false;
        if sent(&e.status) {
            ui.columns(columns, |cols| {
                application_changed |=
                    field(&mut cols[0], "Beworben am (JJJJ-MM-TT)", &mut e.applied_on);
                application_changed |= field(
                    &mut cols[columns - 1],
                    "Bewerbungsweg, z. B. E-Mail oder Portal",
                    &mut e.channel,
                );
                application_changed |= field(
                    &mut cols[0],
                    "Fundort, z. B. Portal, Aushang oder Empfehlung",
                    &mut e.origin,
                );
            });
        }
        if !e.applied_on.is_empty() && date(&e.applied_on).is_none() {
            ui.colored_label(
                Color32::DARK_RED,
                "Bewerbungsdatum: Datum prüfen, z. B. 2027-01-15.",
            );
        }
        if let Some(old) = &e.applied_job {
            let old = old.with_employer(e.board.as_ref());
            let current = e.job.with_employer(e.board.as_ref());
            let changes = posting_changes(&old, &current).collect::<Vec<_>>();
            let title = if changes.is_empty() {
                "Anzeige bei der Bewerbung · unverändert".into()
            } else {
                format!(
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
                        old.mode().label()
                    ));
                    ui.label(old.details.summary());
                    attribution(ui, &old, e.board.as_ref());
                    if old.has_description() {
                        ui.label(&old.description);
                    } else {
                        ui.label("Kein Anzeigentext gespeichert.");
                    }
                });
        }
        if application_changed {
            self.approved = false;
            self.save(&owner)?;
        }
        let (contact_changed, appointment) = self.contacts(ui, key);
        let e = self.w.entries.get_mut(key).unwrap();
        if !e.activity.is_empty() {
            egui::CollapsingHeader::new(format!("Verlauf · {}", e.activity.len()))
                .id_salt("activity")
                .show(ui, |ui| {
                    for item in e.activity.iter().rev() {
                        ui.label(format!("{}  ·  {}", item.time, item.text));
                    }
                });
        }
        let mut retrieve = None;
        if !e.versions.is_empty() {
            let title = format!(
                "Exportierte und übergebene Fassungen · {}",
                e.versions.len()
            );
            egui::CollapsingHeader::new(title)
                .id_salt("versions")
                .show(ui, |ui| {
                    ui.small("Unveränderte Kopien. Beim Löschen des Lebenslaufs fragt die App, ob sie bleiben sollen.");
                    for (i, item) in e.versions.iter().enumerate().rev() {
                        egui::CollapsingHeader::new(format!("{}  ·  {}", item.time, item.label))
                            .id_salt(i)
                            .show(ui, |ui| {
                                if let Some(file) = &item.file {
                                    let label = format!("Fassung speichern unter · {} · {}", file.name, documents::size(file.bytes as usize));
                                    if ui.button(label).clicked() {
                                        retrieve = Some(file.clone());
                                    }
                                } else {
                                    ui.small("Ältere Fassung · nur Text gespeichert.");
                                }
                                if ui.button("Text kopieren").clicked() {
                                    ui.ctx().copy_text(item.text.clone());
                                }
                                ui.label(&item.text);
                            });
                    }
                });
        }
        if contact_changed {
            self.approved = false;
            self.save(key)?;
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
            let name = documents::file_name(&["Fassung"], safe);
            if let Some(path) = self.dialog.clone().set_file_name(name).save_file() {
                let bytes = self.db.version_file(self.id, &file)?;
                documents::write(&path, &bytes)?;
                self.saved("Unveränderte Fassung gespeichert");
            }
        }
        if let Some(status) = decision {
            self.decide(key, &status)?;
        }
        if let Some(day) = export_follow_up {
            let text = self.follow_up_calendar(key, day)?;
            self.save_calendar("Wiedervorlage.ics", &text)?;
        }
        if let Some(text) = appointment {
            self.save_calendar("Termin.ics", &text)?;
        }
        if advance {
            let next = self.next_new(key);
            self.select(next);
            return Ok(());
        }
        let e = self.w.entries.get_mut(key).unwrap();
        if e.job.has_description() {
            egui::CollapsingHeader::new("Stellenbeschreibung")
                .default_open(true)
                .show(ui, |ui| ui.label(&e.job.description));
        }
        if e.job.source != "Demo"
            && let Some(company) = e.employer()
        {
            if ui.button("Firmennamen mit SearXNG recherchieren").clicked() {
                let (url, company) = (self.local_url.clone(), company.to_owned());
                self.launch_cancellable("Firmenrecherche …", move |cancel| {
                    Event::Research(crate::search::research(&url, &company, cancel))
                });
                return Ok(());
            }
            for item in &e.research {
                if web_url(&item.url).is_some() {
                    as_link(ui.hyperlink_to(&item.title, &item.url));
                    ui.small(&item.snippet);
                }
            }
        }
        self.application(ui, key)?;
        if self.selected.as_deref() == Some(key) {
            self.assist(ui, key)?;
        }
        Ok(())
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
