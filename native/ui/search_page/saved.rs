//! Named searches are snapshots of the search and results controls, not jobs.
use super::*;
use chrono::Utc;
use unicode_normalization::UnicodeNormalization;

#[cfg(test)]
mod tests;

#[derive(Default)]
pub(super) struct Editor {
    name: String,
    selected: String,
    confirm: Option<Confirm>,
}

enum Confirm {
    Rename(String),
    Delete,
    Update,
    Schedule,
}

enum Action {
    Create,
    Rename(String),
    Delete,
    Update,
    Load { scheduled: bool },
}

fn available_name(profile: &Profile, input: &str, except: Option<&str>) -> Result<String> {
    let name = input.trim();
    ensure!(!name.is_empty(), "Bitte der Suche einen Namen geben.");
    ensure!(
        !name.chars().any(char::is_control),
        "Bitte den Namen in einer Zeile eingeben."
    );
    let fold = |s: &str| s.nfc().collect::<String>().to_lowercase();
    let key = fold(name);
    ensure!(
        !profile
            .saved_searches
            .keys()
            .any(|other| Some(other.as_str()) != except && fold(other) == key),
        "Diesen Namen gibt es schon. Anderen Namen wählen oder die gespeicherte Suche gezielt aktualisieren."
    );
    Ok(name.into())
}

fn capture(profile: &Profile) -> Result<SavedSearch> {
    ensure!(
        profile.has_query(),
        "Bitte zuerst eine Rolle oder ein Stichwort eintragen."
    );
    let filter = Filter {
        criteria: profile.criteria.clone(),
        ..Default::default()
    };
    if let Some(problem) = filter.problems().first() {
        anyhow::bail!("Bitte die Trefferfilter prüfen. {problem}");
    }
    Ok(SavedSearch::capture(profile))
}

impl Editor {
    pub(super) fn has_input(&self) -> bool {
        !self.name.trim().is_empty()
            || matches!(&self.confirm, Some(Confirm::Rename(name)) if name != &self.selected)
    }

    fn controls(&mut self, ui: &mut Ui, profile: &Profile) -> Option<Action> {
        let saved = &profile.saved_searches;
        if !saved.contains_key(&self.selected) {
            self.selected = saved.keys().next().cloned().unwrap_or_default();
            self.confirm = None;
        }
        let mut action = None;
        if !saved.is_empty() {
            action = self.existing(ui, profile);
            ui.separator();
        }
        field(ui, "Name der neuen Suche", &mut self.name);
        design::explanation(
            ui,
            "Du speicherst Suchfelder, Quellen und Trefferfilter in diesem Profil.",
        );
        let create = if saved.is_empty() {
            primary(ui, "Als neue Suche speichern")
        } else {
            quiet_button(ui, "Als neue Suche speichern").clicked()
        };
        if create { Some(Action::Create) } else { action }
    }

    fn existing(&mut self, ui: &mut Ui, profile: &Profile) -> Option<Action> {
        let saved = &profile.saved_searches;
        let mut action = None;
        let combo = egui::ComboBox::from_id_salt("saved_search")
            .selected_text(&self.selected)
            .width(ui.available_width().min(360.))
            .truncate()
            .show_ui(ui, |ui| {
                for name in saved.keys() {
                    if ui
                        .selectable_value(&mut self.selected, name.clone(), name)
                        .changed()
                    {
                        self.confirm = None;
                    }
                }
                reveal_focus(ui);
            });
        describe_combo(&combo.response, "Gespeicherte Suche", &self.selected);
        let name = &self.selected;
        let search = &saved[name];
        let mut summary = vec![search.query.clone()];
        if !search.region.trim().is_empty() {
            summary.push(search.region.clone());
            if search.radius > 0 {
                summary.push(format!("{} km", search.radius));
            }
        }
        summary.push(counted(search.sources.len(), "Quelle", "Quellen"));
        ui.label(design::bold(ui, summary.join(" · "), 17.));
        design::explanation(
            ui,
            "Laden ersetzt die aktuellen Suchfelder, Quellen und Trefferfilter. Es startet keine Suche.",
        );
        ui.horizontal_wrapped(|ui| {
            if primary(ui, "Suche laden") {
                if profile.schedule.hours > 0 {
                    self.confirm = Some(Confirm::Schedule);
                } else {
                    action = Some(Action::Load { scheduled: false });
                }
            }
            if quiet_button(ui, "Aktualisieren").clicked() {
                self.confirm = Some(Confirm::Update);
            }
            if quiet_button(ui, "Umbenennen").clicked() {
                self.confirm = Some(Confirm::Rename(name.clone()));
            }
            if quiet_button(ui, "Löschen").clicked() {
                self.confirm = Some(Confirm::Delete);
            }
        });
        let Some(confirm) = &mut self.confirm else {
            return action;
        };
        ui.add_space(4.);
        let (button, choice) = match confirm {
            Confirm::Rename(new_name) => {
                field(ui, "Neuer Name der Suche", new_name);
                ("Namen speichern", Action::Rename(new_name.clone()))
            }
            Confirm::Delete => {
                ui.label(format!(
                    "„{name}“ löschen? Treffer und aktuelle Suchfelder bleiben erhalten."
                ));
                ("Suche löschen", Action::Delete)
            }
            Confirm::Update => {
                ui.label(format!(
                    "„{name}“ durch die aktuellen Suchfelder, Quellen und Trefferfilter ersetzen?"
                ));
                ("Suche ersetzen", Action::Update)
            }
            Confirm::Schedule if profile.schedule.hours > 0 => {
                let schedule = &profile.schedule;
                ui.label(design::bold(
                    ui,
                    format!(
                        "„{name}“ für die geplante Suche alle {} Stunden übernehmen?",
                        schedule.hours
                    ),
                    17.,
                ));
                if schedule::due(schedule, Utc::now().timestamp()) {
                    ui.label("Der nächste Lauf beginnt erst nach einem vollen Intervall.");
                }
                let targets = search.sources.iter().map(Source::label).collect::<Vec<_>>();
                if targets.is_empty() {
                    ui.label("Ohne Quellen kann die geplante Suche nicht laufen.");
                } else {
                    ui.label(format!("Quellen: {}", targets.join(", ")));
                }
                if search
                    .sources
                    .iter()
                    .any(|s| matches!(s.name.as_str(), "SearXNG" | "Adzuna"))
                {
                    design::explanation(
                        ui,
                        "Websuche und Adzuna erhalten bei Auswahl Suchbegriffe und Ort. Die Websuche leitet beides an Suchmaschinen weiter.",
                    );
                }
                (
                    "Laden und für geplante Suche übernehmen",
                    Action::Load { scheduled: true },
                )
            }
            Confirm::Schedule => {
                self.confirm = None;
                return action;
            }
        };
        ui.horizontal_wrapped(|ui| {
            if ui.button(button).clicked() {
                action = Some(choice);
            }
            if quiet_button(ui, "Abbrechen").clicked() {
                self.confirm = None;
            }
        });
        action
    }
}

impl App {
    pub(super) fn saved_searches(&mut self, ui: &mut Ui) -> Result<()> {
        let enabled = !self.busy();
        let action = section(ui, "Gespeicherte Suchen", false, |ui| {
            if !enabled {
                ui.label("Nach Abschluss der laufenden Aufgabe wieder verfügbar.");
            }
            ui.add_enabled_ui(enabled, |ui| {
                design::hint(
                    ui,
                    "Gespeicherte Suchen lassen sich unter Einstellungen › Automatik überwachen.",
                );
                self.finder.saved.controls(ui, &self.w.profile)
            })
            .inner
        });
        if let Some(action) = action.flatten() {
            self.edit_search(action)?;
        }
        Ok(())
    }

    /// Prepare a copy. Until SQLite accepts the update both the stored search
    /// and the live fields (including unsaved edits) stay available for retry.
    fn edit_search(&mut self, action: Action) -> Result<()> {
        self.settled()?;
        let mut profile = self.w.profile.clone();
        let mut name = self.finder.saved.selected.clone();
        if !matches!(action, Action::Create) {
            ensure!(
                profile.saved_searches.contains_key(&name),
                "Bitte eine gespeicherte Suche wählen."
            );
        }
        let load = matches!(action, Action::Load { .. });
        let create = matches!(action, Action::Create);
        let message = match action {
            Action::Create => {
                name = available_name(&profile, &self.finder.saved.name, None)?;
                let saved = capture(&profile)?;
                profile.saved_searches.insert(name.clone(), saved);
                format!("Suche „{name}“ gespeichert")
            }
            Action::Rename(new) => {
                let new = available_name(&profile, &new, Some(&name))?;
                let saved = profile.saved_searches.remove(&name).unwrap();
                name = new;
                profile.saved_searches.insert(name.clone(), saved);
                format!("Suche in „{name}“ umbenannt")
            }
            Action::Delete => {
                profile.saved_searches.remove(&name);
                format!("Suche „{name}“ gelöscht")
            }
            Action::Update => {
                let saved = capture(&profile)?;
                profile.saved_searches.insert(name.clone(), saved);
                format!("Suche „{name}“ aktualisiert")
            }
            Action::Load { scheduled } => {
                ensure!(
                    profile.schedule.hours == 0 || scheduled,
                    "Bitte die Übernahme für die geplante Suche bestätigen."
                );
                ensure!(
                    !self.profile_unsaved,
                    "Bitte das Profil zuerst erneut speichern."
                );
                let now = Utc::now().timestamp();
                if schedule::due(&profile.schedule, now) {
                    // A previously incomplete search might otherwise go online
                    // in the very next frame, before the user sees the settings.
                    profile.schedule.last = now;
                }
                profile.saved_searches[&name].clone().apply(&mut profile);
                format!("Suche „{name}“ geladen. Noch keine Abfrage gestartet.")
            }
        };
        if !load && !create {
            self.forget_watch(&self.finder.saved.selected.clone())?;
        }
        self.db.save_profile(self.id, &profile)?;
        self.w.profile = profile;
        self.profile_unsaved = false;
        self.finder.saved.selected = name;
        self.finder.saved.confirm = None;
        if create {
            self.finder.saved.name.clear();
        }
        if load {
            self.finder.board_request = None;
            self.finder.discard_selected_board(&self.w.profile.sources);
            self.view.reset_results();
            self.open_list(Page::Results);
            self.finder.seen = Default::default();
            self.run_notice = false;
        }
        self.saved(&message);
        Ok(())
    }
}
