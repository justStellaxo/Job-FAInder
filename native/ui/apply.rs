//! Comparing the CV with one posting, documents for it and the form assistant.

use super::details::*;
use super::*;

/// Inputs of the application section that are not saved with the entry.
#[derive(Default)]
pub(super) struct State {}

impl App {
    pub(super) fn application(&mut self, ui: &mut Ui, key: &str) -> Result<()> {
        let e = self.w.entries.get_mut(key).unwrap();
        let text = e.job.text();
        let cv = &self.w.profile.cv;
        ui.separator();
        ui.heading("Lebenslauf abgleichen");
        if cv.is_empty() {
            if ui.button("Lebenslauf importieren").clicked() {
                self.select(None);
                self.page = Page::Resume;
            }
            return Ok(());
        }
        let comparison = self.comparison.get_or_insert_with(|| {
            let missing = cv::gaps(cv, &text);
            let matched = cv::skills(&text)
                .into_iter()
                .filter(|s| !missing.contains(s))
                .collect();
            Comparison {
                matched,
                missing,
                evidence: cv::evidence(cv, &text),
            }
        });
        ui.label(format!("Im CV gefunden: {}", comparison.matched.join(", ")));
        ui.label(format!(
            "Im CV nicht erkannt: {}",
            comparison.missing.join(", ")
        ));
        ui.small("Lokaler Textvergleich. Ein erwähnter Begriff ist keine bestätigte Anforderung.");
        let mut edit = false;
        ui.collapsing("Belegte Passagen für den Entwurf auswählen", |ui| {
            for passage in &comparison.evidence {
                if !cv.contains(passage) {
                    continue;
                }
                ui.label(passage);
                if !e.draft.contains(passage) && ui.small_button("Passage übernehmen").clicked() {
                    if !e.draft.is_empty() {
                        e.draft.push_str("\n\n");
                    }
                    e.draft.push_str(passage);
                    edit = true;
                }
            }
        });
        if e.draft.is_empty()
            && ui
                .button("Vollständigen CV als Entwurf übernehmen")
                .clicked()
        {
            e.draft = cv.clone();
            edit = true;
        }
        edit |= text_area(
            ui,
            "Eigener Entwurf für diese Stelle · Änderungen werden lokal gespeichert",
            &mut e.draft,
            8,
        );
        if edit {
            self.approved = false;
            self.save(key)?;
        }
        let e = self.w.entries.get_mut(key).unwrap();
        if e.draft.trim().is_empty() {
            return Ok(());
        }
        ui.checkbox(
            &mut self.approved,
            "Ich habe den Entwurf und seine Aussagen für diese Stelle geprüft.",
        );
        if !self.approved {
            return Ok(());
        }
        let mut export = None;
        ui.horizontal_wrapped(|ui| {
            for (name, ext) in [("Word", "docx"), ("Markdown", "md"), ("Text", "txt")] {
                if ui.button(format!("{name} exportieren")).clicked() {
                    export = Some((name, ext));
                }
            }
        });
        if let Some((name, ext)) = export
            && let Some(path) = rfd::FileDialog::new()
                .set_file_name(format!("Lebenslauf.{ext}"))
                .save_file()
        {
            cv::export(&path, &e.draft)?;
            keep_version(e, &format!("{name}-Export"));
            self.save(key)?;
            self.status = "Entwurf exportiert".into();
            return Ok(());
        }
        self.assist(ui, key)
    }
}
