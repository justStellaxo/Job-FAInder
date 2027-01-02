//! Move through the filtered list without making a decision about a job.
use super::*;

impl App {
    /// Reuse a list position only when we actually came from that list.
    /// A related posting has its own files, proof fields and approvals.
    pub(super) fn select_related(&mut self, other: String) {
        let Some(key) = &self.selected else { return };
        let original = self.detail.related.take().unwrap_or_else(|| Related {
            key: key.clone(),
            cursor: self.view.cursor,
        });
        let returning = other == original.key;
        let report = self.report.opened;
        let reminder = self.reminders.origin.take();
        if original.cursor.is_some() {
            self.select_row(other);
        } else {
            self.select(Some(other));
        }
        self.report.opened = report;
        self.reminders.origin = reminder;
        if !returning {
            self.detail.related = Some(original);
        }
    }

    pub(in crate::ui) fn list_return_key(&self, selected: &str) -> String {
        self.view
            .cursor
            .or_else(|| self.detail.related.as_ref()?.cursor)
            .and_then(|at| self.row_at(at))
            .unwrap_or(selected)
            .to_owned()
    }

    pub(super) fn posting_navigation(&mut self, ui: &mut Ui) -> bool {
        let report = self.report.back_label();
        let reminder = self.reminder_back_label();
        let mut selected = None;
        let mut leave = false;
        let mut original = None;
        let mut to_list = false;
        ui.horizontal_wrapped(|ui| {
            design::quiet_actions(ui);
            ui.spacing_mut().item_spacing.x = 8.;
            let back = ui.button(
                reminder
                    .as_deref()
                    .or(report.as_deref())
                    .unwrap_or(tr!("← Back to list", "← Zur Liste")),
            );
            if std::mem::take(&mut self.focus_details) {
                if !ui.clip_rect().contains_rect(back.rect) {
                    back.scroll_to_me(Some(egui::Align::TOP));
                }
                // Mouse users can continue with the keyboard immediately. A
                // recent pointer event is unrelated to the new page's focus.
                back.request_focus();
            }
            leave = back.clicked();
            if let Some(first) = &self.detail.related
                && let Some(entry) = self.w.entries.get(&first.key)
            {
                let first_link =
                    design::link(ui, tr!("Back to original job", "Zur Ausgangsstelle"));
                let source = format!("{} · {}", entry.job.title, entry.job.source);
                ui.ctx().accesskit_node_builder(first_link.id, |node| {
                    node.set_description(source.as_str())
                });
                if first_link.on_hover_text(source).clicked() {
                    original = Some(first.key.clone());
                }
            }
            if reminder.is_some() {
                if let Some(uid) = self.selected_appointment()
                    && design::link(ui, tr!("Go to appointment", "Zum Termin")).clicked()
                {
                    self.detail.request = Some(Section::Appointment(uid));
                }
                to_list = design::link(ui, tr!("← Back to list", "← Zur Liste"))
                    .on_hover_text(tr!(
                        "Show all applications for this profile",
                        "Alle Bewerbungen des aktuellen Profils anzeigen"
                    ))
                    .clicked();
                return;
            }
            let Some(at) = self
                .view
                .cursor
                .filter(|_| report.is_none() && self.row_count() > 1)
            else {
                return;
            };
            design::hint(
                ui,
                tr_format!("{} of {}", "{} von {}", at + 1, self.row_count()),
            );
            let label = if self.page == Page::Applications {
                [
                    tr!("Previous entry", "Vorheriger Eintrag"),
                    tr!("Next entry", "Nächster Eintrag"),
                ]
            } else {
                [
                    tr!("Previous job", "Vorherige Stelle"),
                    tr!("Next job", "Nächste Stelle"),
                ]
            };
            for (index, title) in [at.checked_sub(1), at.checked_add(1)]
                .into_iter()
                .zip(label)
            {
                let key = index.and_then(|i| self.row_at(i));
                let button = ui.add_enabled(key.is_some(), egui::Button::new(title));
                if button.clicked() {
                    selected = key.map(str::to_owned);
                }
            }
        });
        if let Some(key) = original {
            self.select_related(key);
            true
        } else if leave && reminder.is_some() {
            if let Err(err) = self.return_to_reminder() {
                self.error = err.to_string();
            }
            true
        } else if leave || to_list {
            let page = if report.is_some() {
                Page::Report
            } else {
                self.page
            };
            self.navigate(page, true);
            true
        } else if let Some(key) = selected {
            self.select_row(key);
            true
        } else {
            false
        }
    }
}

/// A jump is scoped to one drawing of one posting. It does not activate a
/// control, change an application, start a browser or release an export.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::ui) enum Section {
    Tracking,
    Appointment(u64),
    ProofDate,
    ProofEmployer,
    ProofTitle,
    ProofChannel,
    ProofOrigin,
    Documents,
    Draft,
    Letter,
    Mail,
    Review,
    Form,
}

impl Section {
    pub(in crate::ui) fn show<T>(
        self,
        ui: &mut Ui,
        requested: Option<Self>,
        render: impl FnOnce(&mut Ui) -> T,
    ) -> T {
        if requested != Some(self) {
            return render(ui);
        }
        let start = ui.cursor().min;
        let layer = ui.layer_id();
        let count = ui
            .ctx()
            .viewport(|v| v.this_pass.widgets.get_layer(layer).count());
        let result = render(ui);
        // The review may have explicitly chosen the first outstanding
        // statement. Only honor a target inside the requested section.
        let preferred = ui.memory(|m| m.focused()).and_then(|id| {
            ui.ctx().viewport(|v| {
                v.this_pass
                    .widgets
                    .get_layer(layer)
                    .skip(count)
                    .find(|w| w.id == id && w.enabled && w.sense.is_focusable())
                    .map(|w| w.rect)
            })
        });
        let mut target = preferred
            .or_else(|| super::focus_first(ui, count))
            .unwrap_or_else(|| egui::Rect::from_min_size(start, egui::vec2(1., 26.)));
        // Prefer the section heading but keep the focused control visible
        // when there are long statements or only a few lines fit at 200%.
        target.min.y = start
            .y
            .max(target.bottom() - ui.clip_rect().height() * 0.75);
        ui.scroll_to_rect(target.expand(8.), Some(egui::Align::TOP));
        result
    }
}

impl App {
    pub(super) fn jump_links(
        &self,
        ui: &mut Ui,
        key: &str,
        status: &str,
        request: &mut Option<Section>,
    ) -> bool {
        let entry = &self.w.entries[key];
        let available =
            !entry.closed && entry.missing_since.is_empty() && !entry.job.details.expired();
        let draft = apply::draft_section(entry);
        let prepare = available && !self.detail.applied_before();
        let resume =
            draft.filter(|_| prepare && matches!(status, "Neu" | "Merkliste" | "In Arbeit"));
        let documents = self.has_documents(entry);
        let review = if documents {
            Some(tr!("Review and export", "Zur Prüfung und Ausgabe"))
        } else if draft == Some(Section::Mail) && resume.is_none() {
            Some(tr!("Go to email draft", "Zum E-Mail-Entwurf"))
        } else {
            None
        };
        let mut start = false;
        ui.horizontal_wrapped(|ui| {
            if let Some(editor) = resume {
                let label = if editor == Section::Mail {
                    tr!("Go to email draft", "Zum E-Mail-Entwurf")
                } else {
                    tr!("Continue editing draft", "Entwurf weiterbearbeiten")
                };
                if primary(ui, label) {
                    // Without a packet, also show why the email cannot be exported.
                    *request = Some(if documents { editor } else { Section::Review });
                }
                if editor == Section::Mail
                    && design::link(ui, tr!("Go to documents", "Zu den Unterlagen")).clicked()
                {
                    *request = Some(Section::Documents);
                }
            } else if prepare && matches!(status, "Neu" | "Merkliste") {
                if primary(ui, tr!("Prepare application", "Bewerbung vorbereiten")) {
                    start = true;
                    *request = Some(Section::Documents);
                }
            } else if status == "In Arbeit" {
                if primary(ui, tr!("Edit documents", "Unterlagen bearbeiten")) {
                    *request = Some(Section::Documents);
                }
            } else if design::link(ui, tr!("Go to documents", "Zu den Unterlagen")).clicked() {
                *request = Some(Section::Documents);
            }
            if review.is_some_and(|label| design::link(ui, label).clicked()) {
                *request = Some(Section::Review);
            }
            if design::link(ui, tr!("Notes and appointments", "Zu Notizen und Terminen")).clicked()
            {
                *request = Some(Section::Tracking);
            }
            if assist::has_form(entry)
                && design::link(ui, tr!("Form assistant", "Zur Formularhilfe")).clicked()
            {
                *request = Some(Section::Form);
            }
        });
        start
    }
}
