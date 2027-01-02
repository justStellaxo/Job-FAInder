use super::*;

impl App {
    pub(super) fn settings(&mut self, ui: &mut Ui) -> Result<()> {
        if !self.settings_in_bar(ui.ctx()) {
            design::title(ui, "Einstellungen");
            ui.add_space(6.);
        }
        let free = !self.busy();
        if !free {
            ui.label("Profile und Daten kannst du wieder ändern, sobald die laufende Aufgabe oder Suche beendet ist.");
        }
        let editing_first =
            self.id == 0 && self.profile_text.as_ref().is_some_and(|p| p.has_input());
        if editing_first {
            design::hint(
                ui,
                "Prüfe oder verwirf den eingefügten Text vor dem Anlegen oder Importieren eines Profils.",
            );
            if primary(ui, "Zurück zum eingefügten Profil") {
                self.navigate(Page::Search, true);
                return Ok(());
            }
        }
        let profiles_free = free && !editing_first;
        if ui.add_enabled_ui(profiles_free, |ui| self.data(ui)).inner? {
            return Ok(());
        }
        if self.id != 0 {
            design::disclosure(ui, "Automatik", false, |ui| self.automation_settings(ui))
                .transpose()?;
        }
        let new_profile = |ui: &mut Ui| {
            design::hint(
                ui,
                "Jedes Profil hat eigene Stellen, Bewerbungen und Unterlagen. Deine anderen Profile bleiben erhalten.",
            );
            ui.add_enabled_ui(profiles_free, |ui| {
                ui.set_max_width(ui.available_width().min(540.));
                field(ui, "Neuer Profilname", &mut self.new_name);
                ui.button("Profil anlegen").clicked()
            })
            .inner
        };
        let create = if self.id == 0 {
            design::surface(ui, new_profile)
        } else {
            design::disclosure(ui, "Weiteres Suchprofil anlegen", false, new_profile)
                .unwrap_or(false)
        };
        if create {
            self.create()?;
            return Ok(());
        }
        if self.id != 0 {
            design::surface(ui, |ui| self.schedule_settings(ui))?;
        }
        // Keep the tested values fixed until a pending test returns or is cancelled.
        ui.add_enabled_ui(self.pending.is_none(), |ui| {
            design::surface(ui, |ui| self.search_connection(ui));
            design::surface(ui, |ui| self.ai_connection(ui));
        });
        design::surface(ui, |ui| {
            design::section(ui, "Schriftgröße");
            design::hint(
                ui,
                if cfg!(target_os = "macos") {
                    "Mit ⌘ und + oder − vergrößern oder verkleinern. Mit ⌘ und 0 zurücksetzen."
                } else {
                    "Mit Strg und + oder − vergrößern oder verkleinern. Mit Strg und 0 zurücksetzen."
                },
            );
            ui.separator();
            self.local_data(ui);
        });
        design::disclosure(ui, "Version und Lizenz", false, |ui| self.about(ui)).transpose()?;
        // Separate irreversible actions from setup and ordinary profile changes.
        if self.id != 0
            && design::surface(ui, |ui| {
                ui.add_enabled_ui(free, |ui| self.profile_removal(ui)).inner
            })
        {
            self.delete_profile()?;
        }
        Ok(())
    }

    fn local_data(&self, ui: &mut Ui) {
        design::section(ui, "Lokale Daten");
        let backups = self.db.backups();
        if let Some(dir) = backups.parent() {
            ui.label(format!(
                "Datenbank · {}",
                dir.join("workspace.sqlite3").display()
            ));
        }
        ui.label(format!("Automatische Sicherungen · {}", backups.display()));
        design::hint(
            ui,
            "Die Dateien sind unverschlüsselt. Ältere Sicherungen können auch später gelöschte Daten enthalten.",
        );
    }

    fn search_connection(&mut self, ui: &mut Ui) {
        design::section(ui, "Websuche mit SearXNG");
        design::hint(
            ui,
            "Für die mitgelieferte Suche das Feld leer lassen. Die Adresse gilt nur für diese Sitzung. SearXNG leitet Suchbegriffe an Suchmaschinen weiter.",
        );
        if field(ui, "Lokale Basis-URL", &mut self.local_url) {
            self.clear_probe();
        }
        if ui
            .button("SearXNG mit dem Suchwort „jobs“ testen")
            .clicked()
        {
            self.clear_probe();
            let local_url = self.local_url.clone();
            self.launch_cancellable("Teste Websuche …", move |cancel| {
                Event::Message(crate::search::probe(&local_url, cancel))
            });
        }
    }

    fn ai_connection(&mut self, ui: &mut Ui) {
        design::section(ui, "KI · optional");
        let mut local = self.glimmer.is_some();
        ui.horizontal_wrapped(|ui| {
            ui.radio_value(&mut local, true, "Glimmer auf diesem Rechner");
            ui.radio_value(&mut local, false, "OpenAI");
        });
        if local != self.glimmer.is_some() {
            self.glimmer = local.then(ai::Glimmer::default);
            self.token.clear();
            self.include_cv = false;
            self.clear_probe();
            ui.data_mut(|d| {
                for id in ["openai-key", "glimmer-key"] {
                    d.remove::<egui::text_edit::TextEditState>(egui::Id::new(id));
                }
            });
        }
        if local {
            self.glimmer_settings(ui);
        } else {
            self.openai_settings(ui);
        }
        if !self.probe_result.is_empty() {
            ui.label(design::bold(ui, "Letzter Verbindungstest", 17.));
            let result = ui.label(&self.probe_result);
            announce(&result, accesskit::Live::Polite);
        }
    }

    fn glimmer_settings(&mut self, ui: &mut Ui) {
        ui.label("Glimmer verarbeitet Texte auf diesem Rechner. Starte zuerst deinen lokalen Dienst und teste die Verbindung ohne Bewerbungsdaten.");
        design::hint(
            ui,
            "Der Zugang für JobFINDER gilt für diese Sitzung. Verwende 24 bis 512 Zeichen ohne Leerzeichen und Umlaute.",
        );
        self.glimmer_key(ui);
        ui.horizontal_wrapped(|ui| {
            self.glimmer_test_button(ui);
            if ui.button("Zugang entfernen").clicked() {
                self.glimmer = Some(ai::Glimmer::default());
                self.include_cv = false;
                self.clear_probe();
                ui.data_mut(|d| {
                    d.remove::<egui::text_edit::TextEditState>(egui::Id::new("glimmer-key"))
                });
            }
        });
    }

    fn glimmer_key(&mut self, ui: &mut Ui) {
        let local = self.glimmer.as_mut().unwrap();
        let id = egui::Id::new("glimmer-key");
        let label = ui
            .label(design::bold(ui, "Lokaler Zugang für JobFINDER", 16.))
            .id;
        let changed = ui
            .add(
                egui::TextEdit::singleline(&mut local.token)
                    .id(id)
                    .password(true)
                    .margin(egui::Margin::symmetric(10, 7))
                    .desired_width(f32::INFINITY),
            )
            .labelled_by(label)
            .changed();
        if changed {
            local.session = None;
            self.include_cv = false;
            self.clear_probe();
        }
    }

    /// The public probe is the only request available before a connection
    /// is ready. It never uses the currently selected posting or CV.
    fn glimmer_test_button(&mut self, ui: &mut Ui) {
        let free = self.pending.is_none() && self.ai_running.upgrade().is_none();
        let test = ui
            .push_id("glimmer-probe", |ui| {
                ui.add_enabled(free, egui::Button::new("Glimmer testen"))
            })
            .inner;
        self.ai_winding_down(ui);
        if !test.clicked() {
            return;
        }
        if self.selected.is_some() && test.has_focus() {
            self.apply.glimmer_focus = Some(test.id);
        }
        self.clear_probe();
        if self.ai_ready() {
            self.glimmer.as_mut().unwrap().session = None;
        }
        self.include_cv = false;
        let initial = self.ai_provider();
        self.launch_ai("Teste Glimmer …", move |cancel| {
            let mut provider = initial.clone();
            let result = provider.probe(cancel);
            Event::Done(Box::new(move |app| {
                if app.ai_provider() == initial
                    && let ai::Provider::Glimmer(tested) = provider
                {
                    app.glimmer = Some(tested);
                    app.glimmer_probe = result.is_ok();
                    // A connection test is global even if launched in a job.
                    app.task.key = None;
                    app.handle(Event::Message(result))?;
                }
                Ok(())
            }))
        });
    }

    pub(super) fn reconnect_glimmer(&mut self, ui: &mut Ui) {
        let expired = self
            .glimmer
            .as_ref()
            .is_some_and(|local| local.session.is_some());
        if expired {
            design::hint(
                ui,
                "Die Sitzung endet bald. Starte Glimmer erneut und teste die Verbindung ohne Bewerbungsdaten.",
            );
        } else {
            design::hint(
                ui,
                "Teste Glimmer zuerst ohne Bewerbungsdaten. Der lokale Zugang gilt für diese Sitzung und lässt sich auch in den Einstellungen ändern.",
            );
        }
        ui.add_enabled_ui(self.pending.is_none(), |ui| self.glimmer_key(ui));
        self.glimmer_test_button(ui);
    }

    fn openai_settings(&mut self, ui: &mut Ui) {
        ui.label(
            "Der API-Schlüssel gilt nur für diese Sitzung und ist in keinem Profil gespeichert.",
        );
        design::hint(
            ui,
            "Verbindungstest, Analysen und Lebenslaufvorschläge senden Anfragen an api.openai.com und können Kosten verursachen. Der Test verwendet weder Stellen noch Lebensläufe.",
        );
        let model_changed = field(ui, "Modell", &mut self.model);
        let token_id = egui::Id::new("openai-key");
        self.openai_key(ui);
        if model_changed {
            self.include_cv = false;
            self.clear_probe();
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button("Verbindung testen").clicked() {
                self.clear_probe();
                let mut provider = self.ai_provider();
                self.launch_ai("Teste OpenAI …", move |cancel| {
                    Event::Message(provider.probe(cancel))
                });
            }
            if ui.button("Schlüssel entfernen").clicked() {
                self.include_cv = false;
                self.token.clear();
                ui.data_mut(|d| d.remove::<egui::text_edit::TextEditState>(token_id));
                self.clear_probe();
            }
        });
    }

    /// Settings and the optional CV panel edit the same session key.
    pub(super) fn openai_key(&mut self, ui: &mut Ui) -> bool {
        let token_id = egui::Id::new("openai-key");
        let token_changed = ui
            .vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 4.;
                let label = ui.label(design::bold(ui, "API-Schlüssel", 16.)).id;
                ui.add(
                    egui::TextEdit::singleline(&mut self.token)
                        .id(token_id)
                        .password(true)
                        .margin(egui::Margin::symmetric(10, 7))
                        .desired_width(f32::INFINITY),
                )
                .labelled_by(label)
                .changed()
            })
            .inner;
        if token_changed {
            self.include_cv = false;
            self.clear_probe();
        }
        token_changed
    }

    pub(super) fn clear_probe(&mut self) {
        self.glimmer_probe = false;
        if self.error == self.probe_result {
            self.error.clear();
        }
        if self.status == self.probe_result {
            self.status.clear();
        }
        self.probe_result.clear();
    }

    fn profile_removal(&mut self, ui: &mut Ui) -> bool {
        ui.heading(
            design::bold(ui, "Aktuelles Profil löschen", 20.).color(ui.visuals().error_fg_color),
        );
        ui.label("Damit entfernst du auch die Bewerbungen, Suchläufe und Unterlagen dieses Profils. Andere Profile und Versandsperren bleiben erhalten.");
        design::hint(
            ui,
            "JobFINDER legt vorher automatisch eine unverschlüsselte Sicherung aller Profile an. Sie enthält auch das gelöschte Profil.",
        );
        if self.profiles.len() > 1 {
            design::hint(
                ui,
                "Wenn ein anderes Profil eine geplante Suche hat, wählst du danach selbst ein Profil aus. Bis dahin bleiben die Suchen aus.",
            );
        }
        ui.checkbox(
            &mut self.confirm_delete,
            format!(
                "Profil „{}“ samt Stellen und Lebenslauf löschen",
                self.w.profile.name
            ),
        );
        if !self.confirm_delete {
            return false;
        }
        if self.current_input() {
            ui.label(design::bold(ui, "Unfertige Eingaben und Vorschauen in diesem Profil gehen verloren. Sie sind in keiner Sicherung enthalten.",17.));
        }
        ui.button(design::bold(ui, "Endgültig löschen", 17.).color(ui.visuals().error_fg_color))
            .clicked()
    }
}
