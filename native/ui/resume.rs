//! CV, confirmed skills, contact details and further documents of the profile.

use super::*;
use std::path::Path;

#[derive(Default)]
pub(super) struct State {
    replace: bool,
    skill: String,
    passage: Option<String>,
    /// Document waiting for the confirmation to delete it.
    remove: Option<i64>,
}

/// Text and, for PDF and DOCX, name and content of a chosen CV.
type Import = (String, Option<(String, Vec<u8>)>);

/// Buttons repeated per document need their own name for screen readers.
fn row_button(ui: &mut Ui, enabled: bool, label: &str, name: &str) -> bool {
    let button = ui.add_enabled(enabled, egui::Button::new(label));
    ui.ctx().accesskit_node_builder(button.id, |node| {
        node.set_label(format!("{label}: {name}"));
    });
    button.clicked()
}

impl App {
    pub(super) fn resume(&mut self, ui: &mut Ui) -> Result<()> {
        ui.heading("Lebenslauf");
        self.cv_section(ui)?;
        ui.separator();
        self.contact_section(ui)?;
        ui.separator();
        self.documents_section(ui)
    }

    fn cv_section(&mut self, ui: &mut Ui) -> Result<()> {
        let known = !self.w.profile.cv.is_empty();
        ui.label("PDF und DOCX bleiben als Original unverändert gespeichert, dazu der ausgelesene Text für Abgleich und Entwürfe. Alles bleibt auf diesem Rechner.");
        let state = &mut self.apply.resume;
        let mut choose = false;
        if !known {
            choose = primary(ui, "TXT, Markdown, DOCX oder PDF wählen");
        } else if !state.replace {
            state.replace = ui.button("Lebenslauf ersetzen").clicked();
        } else {
            ui.label("Text und Originaldatei werden ersetzt. Bestätigte Kenntnisse, Entwürfe, Anschreiben und festgehaltene Fassungen bleiben.");
            ui.horizontal_wrapped(|ui| {
                choose = primary(ui, "Neue Datei wählen");
                if ui.button("Nicht ersetzen").clicked() {
                    state.replace = false;
                }
            });
        }
        if choose
            && let Some(path) = self
                .dialog
                .clone()
                .add_filter("Lebenslauf", &["txt", "md", "docx", "pdf"])
                .pick_file()
        {
            self.import_cv(&path);
            return Ok(());
        }
        if !known {
            return Ok(());
        }
        if let Some(file) = self.w.profile.cv_file.clone() {
            ui.horizontal_wrapped(|ui| -> Result<()> {
                ui.label(format!(
                    "Original: {} · {}",
                    file.name,
                    documents::size(file.bytes as usize)
                ));
                if ui.button("Original speichern unter").clicked()
                    && let Some(path) = self.dialog.clone().set_file_name(&file.name).save_file()
                {
                    documents::write(&path, &self.db.file(file.id)?)?;
                    self.saved("Original gespeichert");
                }
                Ok(())
            })
            .inner?;
        } else {
            ui.label("Keine Originaldatei gespeichert. Für eine unveränderte Weitergabe PDF oder DOCX bis 10 MB wählen.");
        }
        self.skills_section(ui)?;
        egui::CollapsingHeader::new("Ausgelesener Text")
            .default_open(true)
            .show(ui, |ui| ui.label(&self.w.profile.cv));
        ui.checkbox(
            &mut self.confirm_delete,
            "Lebenslauf, Bestätigungen, alle Entwürfe und Anschreiben entfernen",
        );
        if self.confirm_delete {
            ui.label("Entfernt auch die Originaldatei, Mailentwürfe und gespeicherte KI-Antworten. Kontaktdaten bleiben. Aufbewahrte Fassungen können diese Dateien und Angaben weiterhin enthalten.");
            ui.checkbox(
                &mut self.erase.versions,
                "Auch exportierte und übergebene Fassungen entfernen",
            );
            ui.checkbox(
                &mut self.erase.documents,
                "Auch Zeugnisse und andere Anlagen des Profils entfernen",
            );
            let folder = self.db.backups();
            ui.strong(if folder.is_dir() {
                format!(
                    "Sicherungen enthalten den Lebenslauf weiter: eigene Kopien und der Ordner {}",
                    folder.display()
                )
            } else {
                "Selbst erstellte Sicherungen enthalten den Lebenslauf weiter.".into()
            });
            if self.busy() {
                ui.small("Vor dem Löschen bitte die laufende Suche oder Aufgabe abschließen oder abbrechen.");
            }
            if ui
                .add_enabled(!self.busy(), egui::Button::new("Endgültig löschen"))
                .clicked()
            {
                // A running search may still hold scores based on the old CV.
                self.settled()?;
                self.db.clear_cv(self.id, &mut self.w, self.erase)?;
                self.cv_skills = None;
                self.apply.resume = State::default();
                self.confirm_delete = false;
                self.erase = Erase::default();
                self.select(None);
            }
        }
        Ok(())
    }

    fn skills_section(&mut self, ui: &mut Ui) -> Result<()> {
        let p = &mut self.w.profile;
        let state = &mut self.apply.resume;
        let found = self.cv_skills.get_or_insert_with(|| {
            // Profile change, replacement or restore. Never keep another CV's preview.
            state.skill.clear();
            state.passage = None;
            cv::skill_passages(&p.cv, &p.confirmed)
        });
        let mut confirmed = p.confirmed.clone();
        ui.strong("Kenntnisse bestätigen");
        ui.label("Gewünschte Kenntnisse aus der Suche und bestätigte Kenntnisse aus dem Lebenslauf zählen für die Passung. Bitte die Fundstellen prüfen. Ein erwähnter Begriff kann etwas anderes meinen.");
        ui.small(
            "Fehlt eine Kenntnis in der Liste? Gib sie wie im Lebenslauf ein, bis zu 100 Zeichen.",
        );
        if field(ui, "Kenntnis ergänzen", &mut state.skill) {
            state.passage = cv::skill_source(&p.cv, &state.skill);
        }
        let name = state.skill.split_whitespace().collect::<Vec<_>>().join(" ");
        if !name.is_empty() {
            let lower = name.to_lowercase();
            if confirmed.iter().any(|s| s.to_lowercase() == lower) {
                ui.small("Diese Kenntnis ist schon bestätigt.");
            } else if found.iter().any(|(s, _)| s.to_lowercase() == lower) {
                ui.small("Diese Kenntnis ist unten aufgeführt. Bitte dort bestätigen.");
            } else if let Some(passage) = &state.passage {
                ui.label(format!("Fundstelle im Lebenslauf: {passage}"));
                if ui.button("Diese Kenntnis bestätigen").clicked() {
                    confirmed.push(name);
                    state.skill.clear();
                    state.passage = None;
                }
            } else {
                ui.small("Keine passende Fundstelle. Bitte eine einzelne Kenntnis so eingeben, wie sie im Lebenslauf steht. Verneinte Angaben zählen nicht.");
            }
        }
        let open = found.iter().filter(|(s, _)| !confirmed.contains(s)).count();
        if open > 0
            && ui
                .button(format!(
                    "Alle erkannten Kenntnisse bestätigen ({open} offen)"
                ))
                .clicked()
        {
            for (skill, _) in found.iter() {
                if !confirmed.contains(skill) {
                    confirmed.push(skill.clone());
                }
            }
        }
        let gone: Vec<_> = p
            .confirmed
            .iter()
            .filter(|s| !found.iter().any(|(f, _)| f == *s))
            .map(|s| {
                (
                    s.clone(),
                    "im aktuellen Lebenslauf nicht gefunden".to_owned(),
                )
            })
            .collect();
        for (skill, passage) in found.iter().chain(&gone) {
            let mut active = confirmed.contains(skill);
            ui.horizontal_wrapped(|ui| {
                if ui.checkbox(&mut active, skill).changed() {
                    if active {
                        confirmed.push(skill.clone());
                    } else {
                        confirmed.retain(|s| s != skill);
                    }
                }
                let line = passage.split_whitespace().collect::<Vec<_>>().join(" ");
                let short: String = line.chars().take(220).collect();
                let more = if short.len() < line.len() { " …" } else { "" };
                ui.small(format!("{short}{more}"));
            });
        }
        if confirmed != p.confirmed {
            p.confirmed = confirmed;
            *found = cv::skill_passages(&p.cv, &p.confirmed);
            self.assist.invalidate();
            self.approved = false;
            self.persist_profile()?;
            self.update_scores()?;
        }
        Ok(())
    }

    pub(super) fn import_cv(&mut self, path: &Path) {
        let path = path.to_owned();
        self.launch("Lese Dokument …", move || {
            let import = cv::read(&path).and_then(|text| Ok((text, documents::original(&path)?)));
            let large = matches!(&import, Ok((_, None)))
                && std::fs::metadata(&path).is_ok_and(|m| m.len() > documents::MAX_FILE as u64);
            Event::Done(Box::new(move |app| {
                app.adopt_cv(import?)?;
                app.status = if large {
                    "Lebenslauf importiert · Original über 10 MB, nur der Text wurde gespeichert"
                } else {
                    "Lebenslauf importiert"
                }
                .into();
                Ok(())
            }))
        });
    }

    /// The previous file is deleted only after the new state is saved.
    fn adopt_cv(&mut self, (text, file): Import) -> Result<()> {
        let mut p = self.w.profile.clone();
        p.cv = text;
        p.cv_file = match file {
            Some((name, bytes)) => Some(self.db.add_file(self.id, &name, &bytes)?),
            None => None,
        };
        let new = p.cv_file.clone();
        if let Err(err) = self.db.save_profile(self.id, &p) {
            if let Some(file) = new {
                self.db.delete_file(file.id)?;
            }
            return Err(err);
        }
        let old = std::mem::replace(&mut self.w.profile, p).cv_file;
        self.cv_skills = None;
        self.comparison = None;
        self.apply.resume = State::default();
        self.assist.invalidate();
        self.approved = false;
        if let Some(file) = old {
            self.db.delete_file(file.id)?;
        }
        Ok(())
    }

    fn contact_section(&mut self, ui: &mut Ui) -> Result<()> {
        ui.strong("Kontaktdaten");
        ui.label("Für Anschreiben, Dateinamen, E-Mail-Entwurf und Formulare. Nur in diesem Profil auf diesem Rechner gespeichert; weitergegeben wird erst, was du exportierst oder abschickst.");
        let c = &mut self.w.profile.contact;
        let columns = if ui.available_width() < 420. { 1 } else { 2 };
        let mut changed = false;
        ui.columns(columns, |cols| {
            for (i, (name, value)) in [
                ("Vorname", &mut c.first),
                ("Nachname", &mut c.last),
                ("Straße und Hausnummer", &mut c.street),
                ("PLZ und Ort", &mut c.city),
                ("E-Mail", &mut c.email),
                ("Telefon", &mut c.phone),
                ("Webseite oder Profil", &mut c.website),
            ]
            .into_iter()
            .enumerate()
            {
                changed |= field(&mut cols[i % columns], name, value);
            }
        });
        if changed {
            self.assist.invalidate();
            self.approved = false;
            self.persist_profile()?;
        }
        Ok(())
    }

    fn documents_section(&mut self, ui: &mut Ui) -> Result<()> {
        ui.strong("Zeugnisse und weitere Anlagen");
        ui.label("PDF-Dateien bis 10 MB. Sie stehen bei jeder Stelle in dieser Reihenfolge zur Auswahl. Fotos und Scans vorher als PDF speichern.");
        if ui.button("Anlage hinzufügen").clicked()
            && let Some(paths) = self.dialog.clone().add_filter("PDF", &["pdf"]).pick_files()
        {
            self.add_documents(paths);
            return Ok(());
        }
        let list = &mut self.w.profile.documents;
        let count = list.len();
        let (mut changed, mut swap, mut delete) = (false, None, None);
        for (i, file) in list.iter_mut().enumerate() {
            let name = file.name.clone();
            changed |= field(ui, &format!("Anlage {}", i + 1), &mut file.name);
            ui.horizontal_wrapped(|ui| {
                ui.small(documents::size(file.bytes as usize));
                if row_button(ui, i > 0, "Nach oben", &name) {
                    swap = Some((i, i - 1));
                }
                if row_button(ui, i + 1 < count, "Nach unten", &name) {
                    swap = Some((i, i + 1));
                }
                if self.apply.resume.remove == Some(file.id) {
                    if row_button(ui, true, "Endgültig löschen", &name) {
                        delete = Some(i);
                    }
                    if row_button(ui, true, "Behalten", &name) {
                        self.apply.resume.remove = None;
                    }
                } else if row_button(ui, true, "Löschen", &name) {
                    self.apply.resume.remove = Some(file.id);
                }
            });
        }
        if let Some((a, b)) = swap {
            list.swap(a, b);
            changed = true;
        }
        if let Some(i) = delete {
            let mut p = self.w.profile.clone();
            let file = p.documents.remove(i);
            self.db.save_profile(self.id, &p)?;
            self.w.profile = p;
            self.apply.resume.remove = None;
            self.apply.saved_mail = None;
            self.approved = false;
            self.db.delete_file(file.id)?;
            self.saved(
                "Anlage gelöscht · Sicherungen und frühere Fassungen können sie weiter enthalten",
            );
        } else if changed {
            self.apply.saved_mail = None;
            self.approved = false;
            self.persist_profile()?;
        }
        Ok(())
    }

    /// Unusable files are reported, the others are kept.
    pub(super) fn add_documents(&mut self, paths: Vec<PathBuf>) {
        self.launch("Prüfe Anlagen …", move || {
            let files: Vec<_> = paths.iter().map(|p| documents::attachment(p)).collect();
            Event::Done(Box::new(move |app| {
                let (mut added, mut errors) = (0, Vec::new());
                let mut duplicates = Vec::new();
                for file in files {
                    let result = file.and_then(|(name, bytes)| {
                        // This list already includes earlier choices from the same dialog.
                        for known in &app.w.profile.documents {
                            if known.bytes == bytes.len() as u64 && app.db.file(known.id)? == bytes
                            {
                                return Ok(Some(name));
                            }
                        }
                        let file = app.db.add_file(app.id, &name, &bytes)?;
                        app.w.profile.documents.push(file.clone());
                        if let Err(err) = app.db.save_profile(app.id, &app.w.profile) {
                            app.w.profile.documents.pop();
                            app.db.delete_file(file.id)?;
                            return Err(err);
                        }
                        Ok(None)
                    });
                    match result {
                        Ok(None) => added += 1,
                        Ok(Some(name)) => duplicates.push(name),
                        Err(err) => errors.push(format!("{err:#}")),
                    }
                }
                app.status = format!("Anlagen hinzugefügt: {added}");
                if !duplicates.is_empty() {
                    app.status.push_str(&format!(
                        " · Bereits vorhanden, übersprungen: {}",
                        duplicates.join(", ")
                    ));
                }
                ensure!(errors.is_empty(), file_failures(&errors));
                Ok(())
            }))
        });
    }
}
