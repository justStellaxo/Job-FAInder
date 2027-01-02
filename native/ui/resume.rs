//! CV, confirmed skills, contact details and further documents of the profile.

use super::*;
use std::path::Path;

mod pasted;
pub(super) use pasted::Paste;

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
    reminder: Option<reminders::Origin>,
    related: Option<details::Related>,
}

#[derive(Default)]
pub(super) struct State {
    /// The shell remembers each profile's scroll offset, even after leaving.
    pub(super) opened: bool,
    panel: Option<Panel>,
    replace: bool,
    skill: String,
    passage: Option<String>,
    /// Document waiting for the confirmation to delete it.
    remove: Option<i64>,
}

impl State {
    fn section_link(&self, ui: &mut Ui, panel: Panel, label: &str) -> bool {
        let active = self.panel == Some(panel);
        let button = design::panel_button(ui, label, active);
        ui.ctx()
            .accesskit_node_builder(button.id, |node| node.set_expanded(active));
        button.clicked()
    }

    pub(super) fn cancel_confirmations(&mut self) {
        self.opened = false;
        self.panel = None;
        self.replace = false;
        self.remove = None;
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Panel {
    Contact,
    Documents,
    Skills,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    None,
    Load,
    Replace,
    Open(Panel),
    Paste,
}

/// Transfer focus only after rendering the target. An Enter used to jump
/// must neither submit an editor nor open the file dialog in the same pass.
fn focus_group<T>(ui: &mut Ui, requested: bool, top: f32, render: impl FnOnce(&mut Ui) -> T) -> T {
    if !requested {
        return render(ui);
    }
    let layer = ui.layer_id();
    let start = ui
        .ctx()
        .viewport(|v| v.this_pass.widgets.get_layer(layer).count());
    let result = render(ui);
    if let Some(mut target) = focus_first(ui, start) {
        // Keep the heading and guidance in view where possible. With very
        // little height left below notices, give the editor priority.
        target.min.y =
            top.max(target.bottom() - ui.clip_rect().height() + 2. * ui.spacing().item_spacing.y);
        ui.scroll_to_rect(target, Some(egui::Align::TOP));
    }
    result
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
            reminder: self.reminders.origin.take(),
            related: self.detail.related.take(),
        };
        self.open_page(Page::Resume);
        self.detail.returning = Some(origin);
        self.focus_content = Some(PageFocus::First);
    }

    pub(super) fn resume(&mut self, ui: &mut Ui) -> Result<()> {
        self.apply.resume.opened = true;
        if let Some(origin) = self.detail.returning.take()
            && origin.profile == self.id
            && let Some(entry) = self.w.entries.get(&origin.key)
        {
            let title = if entry.job.title.trim().is_empty() {
                tr!("of the application", "der Bewerbung")
            } else {
                entry.job.title.trim()
            };
            let back = ui.button(tr_format!("← Back to {title}", "← Zurück zu {title}"));
            if back.clicked() {
                self.open_page(origin.page);
                self.select(Some(origin.key));
                self.view.cursor = origin.cursor;
                self.report.opened = origin.from_report;
                self.reminders.origin = origin.reminder;
                self.detail.related = origin.related;
                self.detail.request = Some(details::Section::Documents);
                return Ok(());
            }
            self.detail.returning = Some(origin);
        }
        let mut action = Action::None;
        ui.horizontal_wrapped(|ui| {
            design::title(ui, tr!("Resume", "Lebenslauf"));
            if self.w.profile.cv.is_empty() {
                if primary(ui, tr!("Load resume", "Lebenslauf laden")) {
                    action = Action::Load;
                }
            } else if !self.apply.resume.replace
                && primary(ui, tr!("Replace resume", "Lebenslauf ersetzen"))
            {
                action = Action::Replace;
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.;
            design::quiet_actions(ui);
            if self.apply.resume.section_link(
                ui,
                Panel::Contact,
                tr!("Go to contact", "Zum Kontakt"),
            ) {
                action = Action::Open(Panel::Contact);
            }
            let count = self.w.profile.documents.len();
            if self.apply.resume.section_link(
                ui,
                Panel::Documents,
                &tr_format!("Attachments ({count})", "Anlagen ({count})"),
            ) {
                action = Action::Open(Panel::Documents);
            }
            if self.profile_text_button(ui) {
                action = Action::Paste;
            }
            if !self.w.profile.cv.is_empty()
                && self.apply.resume.section_link(
                    ui,
                    Panel::Skills,
                    tr!("Review skills", "Kenntnisse prüfen"),
                )
            {
                action = Action::Open(Panel::Skills);
            }
        });
        if action != Action::None {
            self.cancel_resume_actions();
            match action {
                Action::Open(panel) => self.apply.resume.panel = Some(panel),
                Action::Paste => return Ok(()),
                Action::Replace => self.apply.resume.replace = true,
                _ => {}
            }
        }
        design::surface(ui, |ui| self.cv_section(ui, action))?;
        let requested = matches!(action, Action::Open(_));
        match self.apply.resume.panel {
            Some(Panel::Contact) => design::surface(ui, |ui| self.contact_section(ui, requested)),
            Some(Panel::Documents) => {
                design::surface(ui, |ui| self.documents_section(ui, requested))
            }
            Some(Panel::Skills) => design::surface(ui, |ui| {
                let top = ui.cursor().top();
                ui.horizontal_wrapped(|ui| {
                    design::section(
                        ui,
                        tr!("Skills for job search", "Kenntnisse für die Stellensuche"),
                    );
                    self.resume_top(ui);
                });
                focus_group(ui, requested, top, |ui| self.skills_section(ui))
            }),
            None => Ok(()),
        }
    }

    fn cancel_resume_actions(&mut self) {
        self.confirm_delete = false;
        self.erase = Erase::default();
        self.apply.resume.panel = None;
        self.apply.resume.replace = false;
        self.apply.resume.remove = None;
    }

    fn resume_top(&mut self, ui: &mut Ui) {
        if ui.button(tr!("Back to top", "Zum Anfang")).clicked() {
            self.cancel_resume_actions();
            self.focus_content = Some(PageFocus::First);
        }
    }

    fn cv_section(&mut self, ui: &mut Ui, action: Action) -> Result<()> {
        let top = ui.cursor().top();
        let mut choose = action == Action::Load;
        let known = !self.w.profile.cv.is_empty();
        let state = &mut self.apply.resume;
        if !known || state.replace {
            design::section(
                ui,
                if known {
                    tr!("New file", "Neue Datei")
                } else {
                    tr!("File or profile text", "Datei oder Profiltext")
                },
            );
            if !known {
                design::paragraph(
                    ui,
                    tr!(
                        "Load a file or paste text from your profile.",
                        "Lade eine Datei oder füge den Text aus deinem Profil ein."
                    ),
                );
            }
            design::explanation(
                ui,
                tr!(
                    "TXT, Markdown, DOCX or PDF. Saves text locally and keeps original PDF and DOCX files up to 10 MB.",
                    "TXT, Markdown, DOCX oder PDF. Der Text wird lokal gespeichert, bei PDF und DOCX bis 10 MB auch das Original."
                ),
            );
        }
        if state.replace {
            design::paragraph(
                ui,
                tr!(
                    "Replaces text and original file. Keeps confirmed skills, drafts, cover letters and saved versions.",
                    "Text und Originaldatei werden ersetzt. Bestätigte Kenntnisse, Entwürfe, Anschreiben und festgehaltene Fassungen bleiben."
                ),
            );
            focus_group(ui, action == Action::Replace, top, |ui| {
                ui.horizontal_wrapped(|ui| {
                    choose = primary(ui, tr!("Choose new file", "Neue Datei wählen"));
                    if ui.button(tr!("Keep original", "Nicht ersetzen")).clicked() {
                        state.replace = false;
                        self.focus_content = Some(PageFocus::First);
                    }
                });
            });
        }
        if choose
            && let Some(path) = self
                .dialog
                .clone()
                .add_filter(tr!("Resume", "Lebenslauf"), &["txt", "md", "docx", "pdf"])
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
                ui.label(design::bold(
                    ui,
                    format!("{} · {}", file.name, documents::size(file.bytes as usize)),
                    18.,
                ));
                let extension = match file
                    .name
                    .rsplit_once('.')
                    .map(|(_, ext)| ext.to_ascii_lowercase())
                    .as_deref()
                {
                    Some("pdf") => "pdf",
                    Some("docx") => "docx",
                    _ => "bin",
                };
                if ui
                    .button(tr!("Save original as", "Original speichern unter"))
                    .clicked()
                    && let Some(path) = self
                        .dialog
                        .clone()
                        .add_filter(extension.to_ascii_uppercase(), &[extension])
                        .set_file_name(&file.name)
                        .save_file()
                {
                    documents::Output::for_format(&path, extension)?
                        .write(&self.db.profile_file(self.id, &file)?)?;
                    self.saved(tr!("Original saved", "Original gespeichert"));
                }
                Ok(())
            })
            .inner?;
        }
        egui::CollapsingHeader::new(design::bold(
            ui,
            tr!("Extracted text", "Ausgelesener Text"),
            18.,
        ))
        .id_salt(("cv_text", self.id))
        .show(ui, |ui| design::paragraph(ui, &self.w.profile.cv));
        ui.horizontal_wrapped(|ui| {
            let n = self.w.profile.confirmed.len();
            if n > 0 {
                design::badge(
                    ui,
                    counted(n, tr!("Skill", "Kenntnis"), tr!("Skills", "Kenntnisse")),
                    design::Tone::Success,
                );
            }
            ui.label(tr!(
                "Resume text already confirmed.",
                "Der Lebenslauftext ist bereits bestätigt."
            ));
        });
        if self.w.profile.cv_file.is_none() && !self.apply.resume.replace {
            design::explanation(
                ui,
                tr!(
                    "No original saved. Choose a PDF or DOCX up to 10 MB to share the original.",
                    "Keine Originaldatei gespeichert. Für eine unveränderte Weitergabe PDF oder DOCX bis 10 MB wählen."
                ),
            );
        }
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
            crate::language::label(REMOVE_CV)
        } else {
            tr!(
                "Remove confirmations, all drafts and cover letters",
                "Bestätigungen, alle Entwürfe und Anschreiben entfernen"
            )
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
        design::paragraph(
            ui,
            if has_cv {
                tr!(
                    "Also removes the original file, email drafts and saved AI responses. Notes and contact details remain. Older versions may still contain these files and details.",
                    "Entfernt auch die Originaldatei, Mailentwürfe und gespeicherte KI-Antworten. Notizen und Kontaktdaten bleiben. Aufbewahrte Fassungen können diese Dateien und Angaben weiterhin enthalten."
                )
            } else {
                tr!(
                    "Also removes email drafts and saved AI responses. Notes and contact details remain. Previous versions may retain this information.",
                    "Entfernt auch Mailentwürfe und gespeicherte KI-Antworten. Notizen und Kontaktdaten bleiben. Aufbewahrte Fassungen können diese Angaben weiterhin enthalten."
                )
            },
        );
        ui.checkbox(
            &mut self.erase.versions,
            tr!(
                "Also delete exported and shared versions",
                "Auch exportierte und übergebene Fassungen entfernen"
            ),
        );
        ui.checkbox(
            &mut self.erase.documents,
            tr!(
                "Also remove certificates and other profile attachments",
                "Auch Zeugnisse und andere Anlagen des Profils entfernen"
            ),
        );
        let folder = self.db.backups();
        let subject = if has_cv {
            tr!("the resume", "den Lebenslauf")
        } else {
            tr!("the existing data", "die bisherigen Daten")
        };
        let warning = if folder.is_dir() {
            tr_format!(
                "Backups still contain {subject}, including manual copies and the folder {}.",
                "Sicherungen enthalten {subject} weiter. Das gilt für eigene Kopien und den Ordner {}.",
                folder.display()
            )
        } else {
            tr_format!(
                "Manual backups still include {subject}.",
                "Selbst erstellte Sicherungen enthalten {subject} weiter."
            )
        };
        design::paragraph(
            ui,
            design::bold(ui, warning, 16.).color(ui.visuals().warn_fg_color),
        );
        let busy = self.busy();
        if busy {
            design::hint(
                ui,
                tr!(
                    "Finish or cancel the current search or task before deleting.",
                    "Vor dem Löschen bitte die laufende Suche oder Aufgabe abschließen oder abbrechen."
                ),
            );
        }
        let delete = ui
            .horizontal_wrapped(|ui| {
                if ui.button(tr!("Cancel", "Abbrechen")).clicked() {
                    self.confirm_delete = false;
                    self.erase = Erase::default();
                }
                let caption = design::bold(ui, tr!("Delete permanently", "Endgültig löschen"), 17.)
                    .color(ui.visuals().error_fg_color);
                ui.add_enabled(!busy && self.confirm_delete, egui::Button::new(caption))
                    .clicked()
            })
            .inner;
        if delete {
            // A running search may still hold scores based on the old CV.
            self.settled()?;
            self.db.clear_cv(self.id, &mut self.w, self.erase)?;
            // An answer still waiting to be saved may quote the CV too.
            self.unsaved_reports.clear();
            self.forget_editors = true;
            self.cv_skills = None;
            self.apply = Default::default();
            self.late = None;
            self.view.basis = None;
            self.confirm_delete = false;
            self.erase = Erase::default();
            self.select(None);
            self.saved(if has_cv {
                tr!(
                    "Resume and related drafts deleted",
                    "Lebenslauf und zugehörige Entwürfe gelöscht"
                )
            } else {
                tr!(
                    "Drafts and confirmations deleted",
                    "Entwürfe und Bestätigungen gelöscht"
                )
            });
        }
        Ok(())
    }

    fn skills_section(&mut self, ui: &mut Ui) -> Result<()> {
        let p = &mut self.w.profile;
        let state = &mut self.apply.resume;
        let sources = self.cv_skills.get_or_insert_with(|| {
            // Profile change, replacement or restore. Never keep another CV's preview.
            state.skill.clear();
            state.passage = None;
            cv::skill_passages(&p.cv, &p.confirmed)
        });
        let mut confirmed = p.confirmed.clone();
        design::paragraph(
            ui,
            tr!(
                "Selection is optional and won’t change your resume.",
                "Die Auswahl ist freiwillig und ändert deinen Lebenslauf nicht."
            ),
        );
        design::explanation(
            ui,
            tr!(
                "Desired skills from your search and confirmed resume skills count toward your match.",
                "Gewünschte Kenntnisse aus der Suche und bestätigte Kenntnisse aus dem Lebenslauf zählen für die Passung."
            ),
        );
        let found = &sources.known;
        for (passage, skills) in source_groups(found) {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 3.;
                let line = passage.split_whitespace().collect::<Vec<_>>().join(" ");
                let preview: String = line.chars().take(220).collect();
                skill_boxes(ui, &skills, &mut confirmed, &preview);
                if preview.len() < line.len() {
                    design::explanation(ui, format!("{preview} …"));
                    egui::CollapsingHeader::new(tr!("Rest of excerpt", "Rest der Fundstelle"))
                        .id_salt(("cv_source", self.id, skills[0]))
                        .show(ui, |ui| design::explanation(ui, &line[preview.len()..]));
                } else {
                    design::explanation(ui, line);
                }
            });
        }
        let open = found.iter().filter(|(s, _)| !confirmed.contains(s)).count();
        if open > 0
            && ui
                .button(tr_format!(
                    "Confirm all detected skills ({open} left)",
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
        for (skills, note) in [
            (
                &sources.conflicting,
                tr!(
                    "Conflicting details in resume",
                    "Widersprüchliche Angaben im Lebenslauf"
                ),
            ),
            (
                &sources.mentioned,
                tr!(
                    "Mentioned but unverified as your skill",
                    "Erwähnt, aber nicht als eigene Kenntnis belegt"
                ),
            ),
        ] {
            let other: Vec<_> = skills
                .iter()
                .filter(|s| !p.confirmed.contains(s))
                .cloned()
                .collect();
            if !other.is_empty() {
                design::explanation(ui, format!("{note} · {}", other.join(", ")));
            }
        }
        // A replaced CV must never silently discard the user's selection.
        // Leave prior confirmations available to review and remove.
        let mut disputed = Vec::new();
        let mut indirect = Vec::new();
        let mut gone = Vec::new();
        for skill in &p.confirmed {
            if sources.conflicting.contains(skill) {
                disputed.push(skill);
            } else if sources.mentioned.contains(skill) {
                indirect.push(skill);
            } else if !found.iter().any(|(name, _)| name == skill) {
                gone.push(skill);
            }
        }
        for (previous, note) in [
            (
                disputed,
                tr!(
                    "Conflicting details in your current resume",
                    "Widersprüchliche Angaben im aktuellen Lebenslauf"
                ),
            ),
            (
                indirect,
                tr!(
                    "Not verified as your skill in the current resume",
                    "Im aktuellen Lebenslauf nicht als eigene Kenntnis belegt"
                ),
            ),
            (
                gone,
                tr!(
                    "missing from your current resume",
                    "im aktuellen Lebenslauf nicht gefunden"
                ),
            ),
        ] {
            if !previous.is_empty() {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 3.;
                    skill_boxes(ui, &previous, &mut confirmed, note);
                    ui.label(
                        RichText::new(note)
                            .small()
                            .color(ui.visuals().warn_fg_color),
                    );
                });
            }
        }
        if field(ui, tr!("Add skill", "Kenntnis ergänzen"), &mut state.skill) {
            state.passage = sources.additional(&p.cv, &state.skill);
        }
        let name = state.skill.split_whitespace().collect::<Vec<_>>().join(" ");
        if name.is_empty() {
            design::hint(
                ui,
                tr!(
                    "Enter another skill as it appears in your resume, up to 100 characters.",
                    "Gib eine weitere Kenntnis so ein, wie sie im Lebenslauf steht, bis zu 100 Zeichen."
                ),
            );
        } else {
            let lower = name.to_lowercase();
            if confirmed.iter().any(|s| s.to_lowercase() == lower) {
                design::hint(
                    ui,
                    tr!(
                        "This skill is already confirmed.",
                        "Diese Kenntnis ist schon bestätigt."
                    ),
                );
            } else if found.iter().any(|(s, _)| s.to_lowercase() == lower) {
                design::hint(
                    ui,
                    tr!(
                        "This skill is listed above. Confirm it there.",
                        "Diese Kenntnis ist oben aufgeführt. Bitte dort bestätigen."
                    ),
                );
            } else if let Some(passage) = &state.passage {
                design::paragraph(
                    ui,
                    tr_format!(
                        "Resume excerpt: {passage}",
                        "Fundstelle im Lebenslauf: {passage}"
                    ),
                );
                if ui
                    .button(tr!("Confirm this skill", "Diese Kenntnis bestätigen"))
                    .clicked()
                {
                    confirmed.push(name);
                    state.skill.clear();
                    state.passage = None;
                }
            } else {
                design::hint(
                    ui,
                    tr!(
                        "No clear claim found. Enter the skill exactly as it appears in your resume. Learning goals, negations and contradictions don’t count.",
                        "Keine eindeutige eigene Angabe. Gib die Kenntnis so ein, wie sie im Lebenslauf steht. Lernziele, Verneinungen und Widersprüche zählen nicht."
                    ),
                );
            }
        }
        if confirmed != p.confirmed {
            p.confirmed = confirmed;
            *sources = cv::skill_passages(&p.cv, &p.confirmed);
            self.assist.invalidate();
            self.approved = false;
            self.persist_profile()?;
            self.update_scores()?;
        }
        Ok(())
    }

    fn cv_replaced(&mut self) {
        self.profile_unsaved = false;
        self.cv_skills = None;
        self.comparison = None;
        self.apply.facts = None;
        self.apply.resume = State::default();
        self.apply.saved_mail = None;
        self.assist.invalidate();
        self.approved = false;
        self.include_cv = false;
        self.confirm_delete = false;
        self.erase = Erase::default();
        self.forget_editors = true;
    }

    pub(super) fn import_cv(&mut self, path: &Path) {
        let path = path.to_owned();
        self.launch(tr!("Reading document…", "Lese Dokument …"), move || {
            let import = cv::import(&path);
            Event::Done(Box::new(move |app| {
                let cv::Resume {
                    text,
                    original,
                    too_large,
                } = import?;
                app.db.replace_cv(app.id, &mut app.w, text, original)?;
                app.cv_replaced();
                // Offer one review after reading a file. Nothing is selected
                // automatically, and the next visit starts on the overview.
                app.apply.resume.panel = Some(Panel::Skills);
                app.status = if too_large {
                    tr!("Resume imported · Original over 10 MB, only text saved", "Lebenslauf importiert · Original über 10 MB, nur der Text wurde gespeichert")
                } else {
                    tr!("Resume imported", "Lebenslauf importiert")
                }
                .into();
                Ok(())
            }))
        });
    }

    fn contact_section(&mut self, ui: &mut Ui, requested: bool) -> Result<()> {
        let top = ui.cursor().top();
        ui.horizontal_wrapped(|ui| {
            design::section(ui, tr!("Contact details", "Kontaktdaten"));
            self.resume_top(ui);
        });
        design::explanation(
            ui,
            tr!(
                "Stored locally in your profile for cover letters, filenames, email and forms. Online forms may transmit data before submission.",
                "Lokal im Profil für Anschreiben, Dateinamen, E-Mails und Formulare. Online-Formulare können Daten schon vor dem Absenden übertragen."
            ),
        );
        let c = &mut self.w.profile.contact;
        let mut changed = focus_group(ui, requested, top, |ui| {
            design::fields(
                ui,
                (tr!("First name", "Vorname"), &mut c.first),
                (tr!("Last name", "Nachname"), &mut c.last),
            )
        });
        changed |= design::fields(
            ui,
            (
                tr!("Street address", "Straße und Hausnummer"),
                &mut c.street,
            ),
            (tr!("Postal code and city", "PLZ und Ort"), &mut c.city),
        );
        changed |= design::fields(
            ui,
            (tr!("Email", "E-Mail"), &mut c.email),
            (tr!("Phone", "Telefon"), &mut c.phone),
        );
        changed |= field(
            ui,
            tr!("Website or profile", "Webseite oder Profil"),
            &mut c.website,
        );
        if changed {
            self.assist.invalidate();
            self.approved = false;
            self.save_typing(ui.ctx(), None)?;
        }
        Ok(())
    }

    fn documents_section(&mut self, ui: &mut Ui, requested: bool) -> Result<()> {
        let add = ui
            .horizontal_wrapped(|ui| {
                design::section(ui, tr!("Attachments", "Anlagen"));
                self.resume_top(ui);
                design::primary_response(ui, tr!("Add attachment", "Anlage hinzufügen"))
            })
            .inner;
        if requested {
            add.request_focus();
            add.scroll_to_me(Some(egui::Align::TOP));
        }
        design::explanation(
            ui,
            tr!(
                "Certificates, photos and scans as PDFs up to 10 MB each. The order applies to every application.",
                "Zeugnisse, Fotos und Scans als PDF bis 10 MB je Datei. Die Reihenfolge gilt für jede Bewerbung."
            ),
        );
        if add.clicked()
            && let Some(paths) = self.dialog.clone().add_filter("PDF", &["pdf"]).pick_files()
        {
            self.add_documents(paths);
            return Ok(());
        }
        let list = &mut self.w.profile.documents;
        let count = list.len();
        let (mut changed, mut swap, mut delete) = (false, None, None);
        for (i, file) in list.iter_mut().enumerate() {
            if i > 0 {
                ui.add_space(6.);
            }
            let columns = if ui.available_width() >= 840. { 2 } else { 1 };
            ui.columns(columns, |cols| {
                let name = file.name.clone();
                changed |= keyed_field(
                    &mut cols[0],
                    ("attachment", file.id),
                    &tr_format!("Attachment {}", "Anlage {}", i + 1),
                    &mut file.name,
                );
                let actions = &mut cols[columns - 1];
                if columns == 2 {
                    actions.add_space(actions.text_style_height(&egui::TextStyle::Body) + 4.);
                }
                actions.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.;
                    design::hint(ui, documents::size(file.bytes as usize));
                    if row_button(ui, i > 0, tr!("Move up", "Nach oben"), &name) {
                        swap = Some((i, i - 1));
                    }
                    if row_button(ui, i + 1 < count, tr!("Move down", "Nach unten"), &name) {
                        swap = Some((i, i + 1));
                    }
                    if self.apply.resume.remove == Some(file.id) {
                        if row_button(
                            ui,
                            true,
                            tr!("Delete permanently", "Endgültig löschen"),
                            &name,
                        ) {
                            delete = Some(i);
                        }
                        if row_button(ui, true, tr!("Keep", "Behalten"), &name) {
                            self.apply.resume.remove = None;
                        }
                    } else if row_button(ui, true, tr!("Delete", "Löschen"), &name) {
                        self.confirm_delete = false;
                        self.erase = Erase::default();
                        self.apply.resume.remove = Some(file.id);
                    }
                });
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
            self.saved(tr!(
                "Attachment deleted · Backups and previous versions may still contain it",
                "Anlage gelöscht · Sicherungen und frühere Fassungen können sie weiter enthalten"
            ));
        } else if changed {
            self.apply.saved_mail = None;
            self.approved = false;
            self.save_typing(ui.ctx(), None)?;
        }
        Ok(())
    }

    /// Unusable files are reported, the others are kept.
    pub(super) fn add_documents(&mut self, paths: Vec<PathBuf>) {
        if paths.is_empty() {
            return;
        }
        self.launch(
            tr!("Checking attachments…", "Prüfe Anlagen …"),
            move || {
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
                    app.status =
                        tr_format!("Attachments added: {added}", "Anlagen hinzugefügt: {added}");
                    if !duplicates.is_empty() {
                        app.status.push_str(&tr_format!(
                            " · Already present, skipped: {}",
                            " · Bereits vorhanden, übersprungen: {}",
                            duplicates.join(", ")
                        ));
                    }
                    ensure!(errors.is_empty(), file_failures(&errors));
                    Ok(())
                }))
            },
        );
    }
}
