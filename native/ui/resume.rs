//! CV, confirmed skills, contact details and further documents of the profile.

use super::*;
use std::path::Path;

#[cfg(test)]
mod tests;

/// Only valid while visiting the CV page from this exact posting.
/// Importing a new file replaces the CV editor, not the return route.
pub(super) struct Origin {
    profile: i64,
    page: Page,
    key: String,
    cursor: Option<usize>,
    from_report: bool,
}

#[derive(Default)]
pub(super) struct State {
    replace: bool,
    skill: String,
    passage: Option<String>,
    /// Document waiting for the confirmation to delete it.
    remove: Option<i64>,
}

impl State {
    pub(super) fn cancel_confirmations(&mut self) {
        self.replace = false;
        self.remove = None;
    }
}

/// Buttons repeated per document need their own name for screen readers.
fn row_button(ui: &mut Ui, enabled: bool, label: &str, name: &str) -> bool {
    let button = ui.add_enabled(enabled, egui::Button::new(label));
    ui.ctx().accesskit_node_builder(button.id, |node| {
        node.set_label(format!("{label}: {name}"));
    });
    button.clicked()
}

const REMOVE_CV: &str = "Lebenslauf, Bestätigungen, alle Entwürfe und Anschreiben entfernen";

/// Several skills can refer to the same entry, even when a confirmed custom
/// skill was appended later. Preserve both the passage and the skill order.
fn source_groups(found: &[(String, String)]) -> Vec<(&str, Vec<&String>)> {
    let mut groups: Vec<(&str, Vec<&String>)> = Vec::new();
    let mut index = std::collections::HashMap::new();
    for (skill, passage) in found {
        let i = index.entry(passage.as_str()).or_insert_with(|| {
            groups.push((passage, Vec::new()));
            groups.len() - 1
        });
        groups[*i].1.push(skill);
    }
    groups
}

fn skill_boxes(ui: &mut Ui, skills: &[&String], confirmed: &mut Vec<String>, source: &str) {
    ui.horizontal_wrapped(|ui| {
        for &skill in skills {
            let mut active = confirmed.contains(skill);
            let checkbox = ui.checkbox(&mut active, skill);
            ui.ctx()
                .accesskit_node_builder(checkbox.id, |node| node.set_description(source));
            if checkbox.changed() {
                if active {
                    confirmed.push(skill.clone());
                } else {
                    confirmed.retain(|s| s != skill);
                }
            }
        }
    });
}

impl App {
    pub(super) fn resume_from_posting(&mut self, key: &str) {
        let origin = Origin {
            profile: self.id,
            page: self.page,
            key: key.into(),
            cursor: self.view.cursor,
            from_report: self.report.opened,
        };
        self.open_page(Page::Resume);
        self.detail.returning = Some(origin);
        self.focus_content = Some(PageFocus::First);
    }

    pub(super) fn resume(&mut self, ui: &mut Ui) -> Result<()> {
        if let Some(origin) = self.detail.returning.take()
            && origin.profile == self.id
            && let Some(entry) = self.w.entries.get(&origin.key)
        {
            let title = if entry.job.title.trim().is_empty() {
                "der Bewerbung"
            } else {
                entry.job.title.trim()
            };
            let back = ui.button(format!("← Zurück zu {title}"));
            if back.clicked() {
                self.open_page(origin.page);
                self.select(Some(origin.key));
                self.view.cursor = origin.cursor;
                self.report.opened = origin.from_report;
                self.detail.request = Some(details::Section::Documents);
                return Ok(());
            }
            self.detail.returning = Some(origin);
        }
        self.cv_section(ui)?;
        ui.separator();
        self.contact_section(ui)?;
        ui.separator();
        self.documents_section(ui)
    }

    fn cv_section(&mut self, ui: &mut Ui) -> Result<()> {
        let known = !self.w.profile.cv.is_empty();
        let state = &mut self.apply.resume;
        let mut choose = false;
        ui.horizontal_wrapped(|ui| {
            design::title(ui, "Lebenslauf");
            if !known {
                choose = primary(ui, "Lebenslauf laden");
            } else if !state.replace && primary(ui, "Lebenslauf ersetzen") {
                state.replace = true;
                self.confirm_delete = false;
                self.erase = Erase::default();
            }
        });
        if !known || state.replace {
            design::hint(
                ui,
                "TXT, Markdown, DOCX oder PDF wählen. Der Text wird lokal gespeichert, bei PDF und DOCX bis 10 MB auch das Original.",
            );
        }
        if state.replace {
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
            // A draft, cover letter or imported archive can predate the first CV.
            if !self.w.profile.confirmed.is_empty()
                || self.w.profile.cv_file.is_some()
                || self.w.entries.values().any(|e| {
                    !e.draft.is_empty()
                        || !e.letter.is_empty()
                        || e.mail_draft.is_some()
                        || !e.analysis.is_empty()
                        || !e.interview.is_empty()
                        || !e.versions.is_empty()
                })
            {
                self.remove_cv_section(ui)?;
            }
            return Ok(());
        }
        if let Some(file) = self.w.profile.cv_file.clone() {
            ui.horizontal_wrapped(|ui| -> Result<()> {
                ui.label(format!(
                    "{} · {}",
                    file.name,
                    documents::size(file.bytes as usize)
                ));
                if ui.button("Original speichern unter").clicked()
                    && let Some(path) = self.dialog.clone().set_file_name(&file.name).save_file()
                {
                    documents::write(&path, &self.db.profile_file(self.id, &file)?)?;
                    self.saved("Original gespeichert");
                }
                Ok(())
            })
            .inner?;
        } else if !state.replace {
            design::hint(
                ui,
                "Keine Originaldatei gespeichert. Für eine unveränderte Weitergabe PDF oder DOCX bis 10 MB wählen.",
            );
        }
        egui::CollapsingHeader::new(design::bold(ui, "Ausgelesener Text", 17.))
            .id_salt(("cv_text", self.id))
            .show(ui, |ui| ui.label(&self.w.profile.cv));
        design::hint(
            ui,
            "Der Text gilt für deine Unterlagen als bestätigt. Deine Auswahl für die Stellensuche ändert den Lebenslauf nicht.",
        );
        ui.separator();
        self.skills_section(ui)?;
        ui.separator();
        self.remove_cv_section(ui)
    }

    fn remove_cv_section(&mut self, ui: &mut Ui) -> Result<()> {
        // Leaving the page also cancels the confirmation. Never carry the
        // extra choices into a subsequent request to delete a CV.
        if !self.confirm_delete {
            self.erase = Erase::default();
        }
        let has_cv = !self.w.profile.cv.is_empty() || self.w.profile.cv_file.is_some();
        let caption = if has_cv {
            REMOVE_CV
        } else {
            "Bestätigungen, alle Entwürfe und Anschreiben entfernen"
        };
        if ui
            .checkbox(
                &mut self.confirm_delete,
                RichText::new(caption).small().color(design::MUTED),
            )
            .changed()
        {
            self.erase = Erase::default();
            self.apply.resume.replace = false;
            self.apply.resume.remove = None;
        }
        if !self.confirm_delete {
            return Ok(());
        }
        ui.label(if has_cv {
            "Entfernt auch die Originaldatei, Mailentwürfe und gespeicherte KI-Antworten. Notizen und Kontaktdaten bleiben. Aufbewahrte Fassungen können diese Dateien und Angaben weiterhin enthalten."
        } else {
            "Entfernt auch Mailentwürfe und gespeicherte KI-Antworten. Notizen und Kontaktdaten bleiben. Aufbewahrte Fassungen können diese Angaben weiterhin enthalten."
        });
        ui.checkbox(
            &mut self.erase.versions,
            "Auch exportierte und übergebene Fassungen entfernen",
        );
        ui.checkbox(
            &mut self.erase.documents,
            "Auch Zeugnisse und andere Anlagen des Profils entfernen",
        );
        let folder = self.db.backups();
        let subject = if has_cv {
            "den Lebenslauf"
        } else {
            "die bisherigen Daten"
        };
        let warning = if folder.is_dir() {
            format!(
                "Sicherungen enthalten {subject} weiter. Das gilt für eigene Kopien und den Ordner {}.",
                folder.display()
            )
        } else {
            format!("Selbst erstellte Sicherungen enthalten {subject} weiter.")
        };
        ui.label(design::bold(ui, warning, 16.).color(ui.visuals().warn_fg_color));
        let busy = self.busy();
        if busy {
            design::hint(
                ui,
                "Vor dem Löschen bitte die laufende Suche oder Aufgabe abschließen oder abbrechen.",
            );
        }
        let delete = ui
            .horizontal_wrapped(|ui| {
                if ui.button("Abbrechen").clicked() {
                    self.confirm_delete = false;
                    self.erase = Erase::default();
                }
                let caption =
                    design::bold(ui, "Endgültig löschen", 17.).color(ui.visuals().error_fg_color);
                ui.add_enabled(!busy && self.confirm_delete, egui::Button::new(caption))
                    .clicked()
            })
            .inner;
        if delete {
            // A running search may still hold scores based on the old CV.
            self.settled()?;
            self.db.clear_cv(self.id, &mut self.w, self.erase)?;
            self.forget_editors = true;
            self.cv_skills = None;
            self.apply = Default::default();
            self.late = None;
            self.view.basis = None;
            self.confirm_delete = false;
            self.erase = Erase::default();
            self.select(None);
            self.saved(if has_cv {
                "Lebenslauf und zugehörige Entwürfe gelöscht"
            } else {
                "Entwürfe und Bestätigungen gelöscht"
            });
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
        ui.heading("Kenntnisse für die Stellensuche");
        design::hint(
            ui,
            "Gewünschte Kenntnisse aus der Suche und bestätigte Kenntnisse aus dem Lebenslauf zählen für die Passung.",
        );
        for (passage, skills) in source_groups(found) {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 3.;
                let line = passage.split_whitespace().collect::<Vec<_>>().join(" ");
                let preview: String = line.chars().take(220).collect();
                skill_boxes(ui, &skills, &mut confirmed, &preview);
                if preview.len() < line.len() {
                    design::hint(ui, format!("{preview} …"));
                    egui::CollapsingHeader::new("Rest der Fundstelle")
                        .id_salt(("cv_source", self.id, skills[0]))
                        .show(ui, |ui| design::hint(ui, &line[preview.len()..]));
                } else {
                    design::hint(ui, line);
                }
            });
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
            .collect();
        if !gone.is_empty() {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 3.;
                let note = "im aktuellen Lebenslauf nicht gefunden";
                skill_boxes(ui, &gone, &mut confirmed, note);
                ui.label(
                    RichText::new(note)
                        .small()
                        .color(ui.visuals().warn_fg_color),
                );
            });
        }
        if field(ui, "Kenntnis ergänzen", &mut state.skill) {
            state.passage = cv::skill_source(&p.cv, &state.skill);
        }
        let name = state.skill.split_whitespace().collect::<Vec<_>>().join(" ");
        if name.is_empty() {
            design::hint(
                ui,
                "Gib eine weitere Kenntnis so ein, wie sie im Lebenslauf steht, bis zu 100 Zeichen.",
            );
        } else {
            let lower = name.to_lowercase();
            if confirmed.iter().any(|s| s.to_lowercase() == lower) {
                design::hint(ui, "Diese Kenntnis ist schon bestätigt.");
            } else if found.iter().any(|(s, _)| s.to_lowercase() == lower) {
                design::hint(
                    ui,
                    "Diese Kenntnis ist oben aufgeführt. Bitte dort bestätigen.",
                );
            } else if let Some(passage) = &state.passage {
                ui.label(format!("Fundstelle im Lebenslauf: {passage}"));
                if ui.button("Diese Kenntnis bestätigen").clicked() {
                    confirmed.push(name);
                    state.skill.clear();
                    state.passage = None;
                }
            } else {
                design::hint(
                    ui,
                    "Keine passende Fundstelle. Bitte eine einzelne Kenntnis so eingeben, wie sie im Lebenslauf steht. Verneinte Angaben zählen nicht.",
                );
            }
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
            let import = cv::import(&path);
            Event::Done(Box::new(move |app| {
                let cv::Resume {
                    text,
                    original,
                    too_large,
                } = import?;
                app.db.replace_cv(app.id, &mut app.w, text, original)?;
                app.profile_unsaved = false;
                app.cv_skills = None;
                app.comparison = None;
                app.apply.resume = State::default();
                app.apply.saved_mail = None;
                app.assist.invalidate();
                app.approved = false;
                app.include_cv = false;
                app.confirm_delete = false;
                app.erase = Erase::default();
                app.status = if too_large {
                    "Lebenslauf importiert · Original über 10 MB, nur der Text wurde gespeichert"
                } else {
                    "Lebenslauf importiert"
                }
                .into();
                Ok(())
            }))
        });
    }

    fn contact_section(&mut self, ui: &mut Ui) -> Result<()> {
        ui.heading("Kontaktdaten");
        design::hint(
            ui,
            "Für Anschreiben, Dateinamen, E-Mail-Entwürfe und Formulare. Lokal in diesem Profil gespeichert. Beim Ausfüllen eines Online-Formulars können die Angaben bereits vor dem Absenden übertragen werden.",
        );
        let c = &mut self.w.profile.contact;
        let mut changed = design::fields(ui, ("Vorname", &mut c.first), ("Nachname", &mut c.last));
        changed |= design::fields(
            ui,
            ("Straße und Hausnummer", &mut c.street),
            ("PLZ und Ort", &mut c.city),
        );
        changed |= design::fields(ui, ("E-Mail", &mut c.email), ("Telefon", &mut c.phone));
        changed |= field(ui, "Webseite oder Profil", &mut c.website);
        if changed {
            self.assist.invalidate();
            self.approved = false;
            self.persist_profile()?;
        }
        Ok(())
    }

    fn documents_section(&mut self, ui: &mut Ui) -> Result<()> {
        let add = ui
            .horizontal_wrapped(|ui| {
                ui.heading("Zeugnisse und weitere Anlagen");
                ui.button("Anlage hinzufügen").clicked()
            })
            .inner;
        design::hint(
            ui,
            "PDF-Dateien bis 10 MB stehen bei jeder Stelle in dieser Reihenfolge zur Auswahl. Fotos und Scans vorher als PDF speichern.",
        );
        if add && let Some(paths) = self.dialog.clone().add_filter("PDF", &["pdf"]).pick_files() {
            self.add_documents(paths);
            return Ok(());
        }
        let list = &mut self.w.profile.documents;
        let count = list.len();
        let (mut changed, mut swap, mut delete) = (false, None, None);
        for (i, file) in list.iter_mut().enumerate() {
            let name = file.name.clone();
            changed |= keyed_field(
                ui,
                ("attachment", file.id),
                &format!("Anlage {}", i + 1),
                &mut file.name,
            );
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
                    self.confirm_delete = false;
                    self.erase = Erase::default();
                    self.apply.resume.remove = Some(file.id);
                }
            });
        }
        if let Some((a, b)) = swap {
            list.swap(a, b);
            changed = true;
        }
        if let Some(i) = delete {
            self.db.remove_document(self.id, &mut self.w, i)?;
            self.forget_editors = true;
            self.apply.resume.remove = None;
            self.apply.saved_mail = None;
            self.approved = false;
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
                            if known.bytes == bytes.len() as u64
                                && app.db.profile_file(app.id, known)? == bytes
                            {
                                return Ok(Some(name));
                            }
                        }
                        app.db
                            .add_document(app.id, &mut app.w.profile, &name, &bytes)?;
                        app.profile_unsaved = false;
                        Ok(None)
                    });
                    match result {
                        Ok(None) => added += 1,
                        Ok(Some(name)) => duplicates.push(name),
                        Err(err) => errors.push(err.to_string()),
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
