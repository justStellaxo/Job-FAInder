mod calendar;
pub(super) mod capture;
mod caution;
mod contacts;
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
}

impl State {
    /// The same posting was already applied for, here or in another profile.
    pub(super) fn applied_before(&self) -> bool {
        self.prior.iter().any(|p| p.same)
    }

    /// An application of another profile changed.
    pub(super) fn reload(&mut self) {
        *self = Self::default();
    }
}

pub(super) fn sent(status: &str) -> bool {
    matches!(
        status,
        "Versand prüfen"
            | "Beworben"
            | "Gespräch"
            | "Angebot"
            | "Absage"
            | "Zurückgezogen"
            | "Keine Antwort"
    )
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

pub(super) fn set_status(e: &mut Entry, status: &str) {
    log(e, format!("{} → {status}", e.status));
    if sent(status) && !sent(&e.status) || status == "Beworben" && e.applied_job.is_none() {
        e.applied_job = Some(e.job.clone());
    }
    e.status = status.into();
    if status == "Beworben" && e.applied_on.is_empty() {
        e.applied_on = Local::now().date_naive().to_string();
    }
}

pub(super) fn revert(e: &mut Entry, status: String, notes: String) -> Result<()> {
    ensure!(
        !sent(&e.status) || sent(&status),
        "„{}“ bleibt bestehen. Eine versandte Bewerbung lässt sich hier nicht zurückholen.",
        e.status
    );
    log(e, format!("Rückgängig: {} → {status}", e.status));
    if e.notes != notes && !e.notes.is_empty() {
        log(e, format!("Notiz vor dem Zurücknehmen: {}", e.notes));
    }
    e.status = status;
    e.notes = notes;
    Ok(())
}

/// Keep what left the app, later edits of the draft do not change it.
pub(super) fn keep_version(e: &mut Entry, label: &str) {
    keep_text(e, label, e.draft.clone());
}

pub(super) fn keep_text(e: &mut Entry, label: &str, text: String) {
    log(e, label.into());
    e.versions.push(Version {
        time: now(),
        label: label.into(),
        text,
    });
}

/// Line breaks and blanks differ between two downloads of the same posting.
fn differs(old: &Job, new: &Job) -> bool {
    let plain = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    [
        (&old.title, &new.title),
        (&old.location, &new.location),
        (&old.description, &new.description),
        (&old.details.salary, &new.details.salary),
        (&old.details.contract, &new.details.contract),
    ]
    .into_iter()
    .any(|(a, b)| plain(a) != plain(b))
}

/// Answer of the source to the question whether the job is still listed.
fn listing(found: bool, complete: bool) -> &'static str {
    match (found, complete) {
        (true, _) => "noch in der Stellenliste des Arbeitgebers",
        (false, true) => "nicht mehr in der Stellenliste des Arbeitgebers",
        (false, false) => "unklar, die Stellenliste war unvollständig",
    }
}

const SALARIES: &str = "https://web.arbeitsagentur.de/entgeltatlas/";

impl App {
    pub(super) fn decide(&mut self, key: &str, status: &str) -> Result<()> {
        let e = self.w.entries.get_mut(key).unwrap();
        // Neither sending nor correcting a sent application can be undone by one key.
        self.undo = (sent(&e.status) == sent(status)).then(|| Undo {
            key: key.into(),
            status: e.status.clone(),
            notes: e.notes.clone(),
        });
        set_status(e, status);
        self.status = format!("{}: {status}", e.job.title);
        self.approved = false;
        self.correction = None;
        self.save(key)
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
        let mut repeats = self.w.duplicates().remove(key).unwrap_or_default();
        repeats.retain(|k| !e.separate.contains(k));
        self.detail.cautions = caution::hints(&e.job);
        self.detail.repeats = repeats;
        self.detail.prior = prior;
        self.detail.key = key.into();
    }

    /// Two postings that look alike are different jobs. Remembered on both sides.
    fn separate(&mut self, key: &str, other: &str) -> Result<()> {
        for (a, b) in [(key, other), (other, key)] {
            if let Some(e) = self.w.entries.get_mut(a)
                && !e.separate.iter().any(|k| k == b)
            {
                e.separate.push(b.into());
                self.save(a)?;
            }
        }
        self.detail.repeats.retain(|k| k != other);
        Ok(())
    }

    fn ask_listing(&mut self, key: &str, board: Source) {
        let (id, key) = (self.id, key.to_owned());
        let posting = self.w.entries[&key].job.id.clone();
        self.launch(
            "Frage die Stellenliste des Arbeitgebers ab …",
            move || {
                let cancel = AtomicBool::new(false);
                let context = sources::Context {
                    query: "",
                    location: "",
                    searx_url: "",
                    feeds: None,
                    cancel: &cancel,
                };
                let answer = sources::fetch(&board.name, &board.board, &context).map(|batch| {
                    let short = batch.report(0, 0, Duration::ZERO).contains("gekürzt");
                    (
                        batch.jobs.iter().any(|job| job.id == posting),
                        batch.error.is_none() && !short,
                    )
                });
                Event::Done(Box::new(move |app| {
                    let (found, complete) = answer?;
                    app.listed(id, &key, found, complete)
                }))
            },
        );
    }

    fn listed(&mut self, id: i64, key: &str, found: bool, complete: bool) -> Result<()> {
        if id != self.id {
            return Ok(());
        }
        let Some(e) = self.w.entries.get_mut(key) else {
            return Ok(());
        };
        let today = Local::now().date_naive().to_string();
        e.checked = format!("{today}: {}", listing(found, complete));
        self.status = format!("{} · {}", e.job.title, listing(found, complete));
        if found {
            e.missing_since.clear();
        } else if complete && e.missing_since.is_empty() {
            e.missing_since = today;
        }
        self.save(key)
    }

    /// Everything that speaks for a second look before applying.
    fn warnings(&mut self, ui: &mut Ui, key: &str) -> Result<()> {
        let e = &self.w.entries[key];
        for (day, text) in [
            (&e.missing_since, "Seit diesem Tag nicht mehr gefunden"),
            (&e.changed_on, "Anzeige geändert"),
        ] {
            if !day.is_empty() {
                ui.colored_label(Color32::DARK_RED, format!("{text}: {day}"));
            }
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
        for other in self.detail.repeats.iter().take(3) {
            let Some(o) = self.w.entries.get(other) else {
                continue;
            };
            ui.horizontal_wrapped(|ui| {
                ui.small("Mögliche Dublette:");
                let text = format!("{} · {} · {}", o.job.title, o.job.source, o.status);
                if as_link(ui.link(text)).clicked() {
                    open = Some(other.clone());
                }
                if ui.small_button("Gehört nicht zusammen").clicked() {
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
        if self.focus_details || self.detail.key != key {
            self.look_up(key);
        }
        let back = ui.button("← Zur Liste");
        if std::mem::take(&mut self.focus_details)
            && ui.input(|i| i.pointer.time_since_last_click() > 0.5)
        {
            back.request_focus();
        }
        if back.clicked() {
            self.select(None);
            return Ok(());
        }
        let e = self.w.entries.get_mut(key).unwrap();
        ui.heading(&e.job.title);
        ui.strong(format!(
            "{}   /   {}   /   {}",
            e.job.company, e.job.location, e.job.source
        ));
        ui.colored_label(
            ACCENT,
            format!(
                "Passung zum Profil: {} %   ·   {}",
                e.score,
                e.reasons.join("   ·   ")
            ),
        );
        let summary = e.job.details.summary();
        if !summary.is_empty() {
            ui.label(summary);
        }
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
        let mut ask = None;
        ui.horizontal_wrapped(|ui| {
            if web_url(&e.job.url).is_some() {
                as_link(ui.hyperlink_to("Originalanzeige öffnen", &e.job.url));
            }
            as_link(ui.hyperlink_to("Gehälter im Entgeltatlas nachschlagen", SALARIES));
            // Only complete lists of one employer can answer this.
            if let Some(board) = &e.board
                && sources::BOARDS.contains(&board.name.as_str())
                && ui.button("Anzeige noch offen?").clicked()
            {
                ask = Some(board.clone());
            }
        });
        if let Some(board) = ask {
            self.ask_listing(key, board);
            return Ok(());
        }
        self.warnings(ui, key)?;
        if self.selected.as_deref() != Some(key) {
            return Ok(());
        }
        let e = self.w.entries.get_mut(key).unwrap();
        if e.board.as_ref().is_some_and(|s| s.name == "SearXNG") {
            ui.label("Webtreffer · Ausschreibung und Arbeitgeber direkt auf der Zielseite prüfen.");
        }
        let mut decision = None;
        let mut advance = false;
        ui.horizontal_wrapped(|ui| {
            let mut stage = e.status.as_str();
            let combo = egui::ComboBox::from_id_salt("review")
                .selected_text(stage)
                .show_ui(ui, |ui| {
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
                        || ui.is_enabled() && shortcut(ui.ctx(), Modifiers::ALT, key)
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
            ui.label("Das zieht keine versandte Bewerbung zurück. Eine Sperre der Browserassistenz bleibt bestehen. Der Wechsel steht im Verlauf.");
            ui.horizontal_wrapped(|ui| {
                if ui.button("Status korrigieren").clicked() {
                    decision = Some(stage);
                }
                if ui.button("Status beibehalten").clicked() {
                    self.correction = None;
                }
            });
        }
        let mut changed = text_area(ui, "Notizen", &mut e.notes, 3);
        let columns = if ui.available_width() < 420. { 1 } else { 2 };
        ui.columns(columns, |cols| {
            changed |= field(&mut cols[0], "Wiedervorlage (JJJJ-MM-TT)", &mut e.follow_up);
        });
        let follow_up = date(&e.follow_up);
        let mut calendar = None;
        if let Some(day) = follow_up
            && ui.button("Wiedervorlage als Kalenderdatei (ICS)").clicked()
        {
            calendar = Some(ics(&Meeting {
                id: key,
                when: When::Day(day),
                title: format!("Wiedervorlage: {} · {}", e.job.title, e.job.company),
                place: "",
                text: format!("Status: {}\n{}", e.status, e.job.url),
            }));
        }
        if sent(&e.status) {
            ui.columns(columns, |cols| {
                changed |= field(&mut cols[0], "Beworben am (JJJJ-MM-TT)", &mut e.applied_on);
                changed |= field(
                    &mut cols[columns - 1],
                    "Bewerbungsweg, z. B. E-Mail oder Portal",
                    &mut e.channel,
                );
            });
        }
        for (name, value) in [
            ("Wiedervorlage", &e.follow_up),
            ("Bewerbungsdatum", &e.applied_on),
        ] {
            if !value.is_empty() && date(value).is_none() {
                ui.colored_label(
                    Color32::DARK_RED,
                    format!("{name}: Datum prüfen, z. B. 2027-01-15."),
                );
            }
        }
        if let Some(old) = &e.applied_job {
            let title = if differs(old, &e.job) {
                "Anzeige bei der Bewerbung · weicht von der heutigen ab"
            } else {
                "Anzeige bei der Bewerbung · unverändert"
            };
            egui::CollapsingHeader::new(title)
                .id_salt("applied_job")
                .show(ui, |ui| {
                    ui.strong(&old.title);
                    ui.label(format!("{}   /   {}", old.company, old.location));
                    ui.label(old.details.summary());
                    ui.label(&old.description);
                });
        }
        changed |= self.contacts(ui, key)?;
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
                                if ui.button("Text kopieren").clicked() {
                                    ui.ctx().copy_text(item.text.clone());
                                }
                                ui.label(&item.text);
                            });
                    }
                });
        }
        if changed {
            self.approved = false;
            self.save(key)?;
        }
        if let Some(status) = decision {
            self.decide(key, &status)?;
        }
        if let Some(text) = calendar {
            self.save_calendar("Wiedervorlage.ics", &text)?;
        }
        if advance {
            let f = &self.filter;
            let matcher = f.matcher();
            let next = self
                .w
                .entries
                .iter()
                .filter(|(k, e)| {
                    e.status == "Neu"
                        && (f.stage.is_empty() || f.stage == e.status)
                        && matcher.includes(&e.job)
                        && f.run
                            .is_none_or(|n| self.w.runs[n].keys.binary_search(k).is_ok())
                })
                .max_by_key(|(_, e)| e.score)
                .map(|(k, _)| k.clone());
            self.select(next);
            return Ok(());
        }
        let e = self.w.entries.get_mut(key).unwrap();
        egui::CollapsingHeader::new("Stellenbeschreibung")
            .default_open(true)
            .show(ui, |ui| ui.label(&e.job.description));
        if !e.job.company.is_empty() && e.job.source != "Demo" {
            if ui.button("Firmennamen mit SearXNG recherchieren").clicked() {
                let (url, company) = (self.local_url.clone(), e.job.company.clone());
                self.launch("Firmenrecherche …", move || {
                    Event::Research(crate::search::research(&url, &company))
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
        let text = e.job.text();
        let cv = &self.w.profile.cv;
        if !self.token.is_empty() {
            ui.separator();
            ui.strong("Einzelanalyse · OpenAI");
            ui.label("Sendet die Stellenanzeige an api.openai.com. Die Antwort ist eine ungeprüfte Einschätzung.");
            if !cv.is_empty() {
                ui.checkbox(
                    &mut self.include_cv,
                    "Auch den vollständigen CV-Text einschließlich Kontaktdaten an OpenAI senden",
                );
            }
            if ui.button("Kostenpflichtige Analyse anfragen").clicked() {
                let (token, model, job, cv) = (
                    self.token.clone(),
                    self.model.clone(),
                    text.clone(),
                    self.include_cv.then(|| cv.clone()),
                );
                self.include_cv = false;
                self.launch("Analysiere …", move || {
                    Event::Message(ai::analyze(&token, &model, &job, cv.as_deref()))
                });
                return Ok(());
            }
        }
        if !self.answer.is_empty() {
            ui.group(|ui| {
                ui.label(&self.answer);
            });
        }
        self.application(ui, key)?;
        if self.selected.as_deref() == Some(key) {
            self.assist(ui, key)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
