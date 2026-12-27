use super::*;

impl App {
    pub(super) fn settings(&mut self, ui: &mut Ui) -> Result<()> {
        ui.heading("Profile und Daten");
        let free = !self.busy();
        if !free {
            ui.label(
                "Während einer Suche oder Aufgabe gesperrt, weil das Ergebnis zu diesem Profil gehört.",
            );
        }
        if ui.add_enabled_ui(free, |ui| self.profiles(ui)).inner? {
            return Ok(());
        }
        if self.id != 0 {
            ui.separator();
            self.schedule_settings(ui)?;
        }
        ui.separator();
        ui.heading("Darstellung und Speicherort");
        ui.label(if cfg!(target_os = "macos") {
            "Schriftgröße mit ⌘ und + oder − ändern. ⌘ und 0 setzt sie zurück."
        } else {
            "Schriftgröße mit Strg und + oder − ändern. Strg und 0 setzt sie zurück."
        });
        ui.label("Profile, Stellen und Unterlagen liegen lokal in einer SQLite-Datenbank.");
        ui.separator();
        ui.heading("SearXNG");
        field(
            ui,
            "Lokale Basis-URL für diese Sitzung · leer = mitgelieferte Suche",
            &mut self.local_url,
        );
        if ui
            .button("SearXNG mit dem Suchwort „jobs“ testen")
            .clicked()
        {
            let local_url = self.local_url.clone();
            self.launch_cancellable("Teste Websuche …", move |cancel| {
                Event::Message(crate::search::probe(&local_url, cancel))
            });
        }
        ui.separator();
        ui.heading("OpenAI · optional");
        ui.label("Nur für diese Sitzung. Test und Einzelanalysen senden Daten an api.openai.com und können Kosten verursachen.");
        field(ui, "Modell", &mut self.model);
        let label = ui.label("API-Schlüssel").id;
        ui.add(
            egui::TextEdit::singleline(&mut self.token)
                .password(true)
                .desired_width(f32::INFINITY),
        )
        .labelled_by(label);
        ui.horizontal(|ui| {
            if ui.button("Verbindung testen").clicked() {
                let (key, model) = (self.token.clone(), self.model.clone());
                self.launch_ai("Teste OpenAI …", move |cancel| {
                    Event::Message(ai::probe(&key, &model, cancel))
                });
            }
            if ui.button("Schlüssel entfernen").clicked() {
                self.token.clear();
                self.probe_result.clear();
            }
        });
        if !self.probe_result.is_empty() {
            ui.strong("Letzter Verbindungstest");
            ui.label(&self.probe_result);
        }
        ui.separator();
        self.about(ui)
    }

    /// True after the profile was replaced: the caller must not go on drawing.
    fn profiles(&mut self, ui: &mut Ui) -> Result<bool> {
        if self.data(ui)? {
            return Ok(true);
        }
        ui.separator();
        field(ui, "Neuer Profilname", &mut self.new_name);
        if ui.button("Profil anlegen").clicked() {
            self.create()?;
            return Ok(true);
        }
        if self.id != 0 {
            ui.checkbox(
                &mut self.confirm_delete,
                format!(
                    "Profil „{}“ samt Stellen und Lebenslauf löschen",
                    self.w.profile.name
                ),
            );
            if self.confirm_delete && self.current_input() {
                ui.strong("Unfertige Eingaben und Vorschauen in diesem Profil gehen verloren. Sie sind in keiner Sicherung enthalten.");
            }
            if self.confirm_delete && ui.button("Endgültig löschen").clicked() {
                self.delete_profile()?;
                return Ok(true);
            }
        }
        Ok(false)
    }
}
