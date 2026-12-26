use super::*;

impl App {
    pub(super) fn resume(&mut self, ui: &mut Ui) -> Result<()> {
        ui.heading("Lebenslauf");
        ui.label("Gespeichert wird der ausgelesene Text. Bestätigte Kenntnisse zählen ab der nächsten Suche.");
        if self.w.profile.cv.is_empty() {
            if primary(ui, "TXT, Markdown, DOCX oder PDF wählen")
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("Lebenslauf", &["txt", "md", "docx", "pdf"])
                    .pick_file()
            {
                self.launch("Lese Dokument …", move || Event::Resume(cv::read(&path)));
            }
            return Ok(());
        }
        let p = &mut self.w.profile;
        let mut changed = false;
        ui.strong("Kenntnisse bestätigen");
        ui.horizontal_wrapped(|ui| {
            for skill in self
                .cv_skills
                .get_or_insert_with(|| cv::skills(&p.cv))
                .iter()
                .cloned()
            {
                let mut active = p.confirmed.contains(&skill);
                if ui.checkbox(&mut active, &skill).changed() {
                    if active {
                        p.confirmed.push(skill);
                    } else {
                        p.confirmed.retain(|s| s != &skill);
                    }
                    changed = true;
                }
            }
        });
        if changed {
            self.db.save_profile(self.id, p)?;
        }
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.label(&p.cv);
        });
        ui.checkbox(
            &mut self.confirm_delete,
            "Lebenslauf, Bestätigungen, alle Entwürfe und Anschreiben entfernen",
        );
        if self.confirm_delete {
            ui.checkbox(
                &mut self.erase.versions,
                "Auch exportierte und übergebene Fassungen entfernen",
            );
            ui.checkbox(
                &mut self.erase.documents,
                "Auch Zeugnisse und andere Anlagen des Profils entfernen",
            );
            ui.small("Sicherungen enthalten den Lebenslauf weiterhin.");
        }
        if self.confirm_delete && ui.button("Endgültig löschen").clicked() {
            self.db.clear_cv(self.id, &mut self.w, self.erase)?;
            self.cv_skills = None;
            self.confirm_delete = false;
            self.select(None);
        }
        Ok(())
    }
}
