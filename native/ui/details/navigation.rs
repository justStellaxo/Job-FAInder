//! Move through the filtered list without making a decision about a job.
use super::*;

impl App {
    pub(super) fn posting_navigation(&mut self, ui: &mut Ui) -> bool {
        let report = self.report.back_label();
        let reminder = self.reminder_back_label();
        let mut selected = None;
        let mut leave = false;
        let mut to_list = false;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.;
            let back = ui.button(
                reminder
                    .as_deref()
                    .or(report.as_deref())
                    .unwrap_or("← Zur Liste"),
            );
            if std::mem::take(&mut self.focus_details) {
                if !ui.clip_rect().contains_rect(back.rect) {
                    back.scroll_to_me(Some(egui::Align::TOP));
                }
                if ui.input(|i| i.pointer.time_since_last_click() > 0.5) {
                    back.request_focus();
                }
            }
            leave = back.clicked();
            if reminder.is_some() {
                if let Some(uid) = self.selected_appointment()
                    && design::link(ui, "Zum Termin").clicked()
                {
                    self.detail.request = Some(Section::Appointment(uid));
                }
                to_list = design::link(ui, "← Zur Liste")
                    .on_hover_text("Alle Bewerbungen des aktuellen Profils anzeigen")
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
            design::hint(ui, format!("{} von {}", at + 1, self.row_count()));
            let label = if self.page == Page::Applications {
                ["Vorheriger Eintrag", "Nächster Eintrag"]
            } else {
                ["Vorherige Stelle", "Nächste Stelle"]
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
        if leave && reminder.is_some() {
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
        super::focus_first(ui, count);
        ui.scroll_to_rect(
            egui::Rect::from_min_size(start, egui::vec2(1., 26.)).expand(8.),
            Some(egui::Align::TOP),
        );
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
        let review = if self.has_documents(entry) {
            Some("Zur Prüfung und Ausgabe")
        } else {
            entry.mail_draft.as_ref().map(|_| "Zum E-Mail-Entwurf")
        };
        let mut start = false;
        ui.horizontal_wrapped(|ui| {
            if available && matches!(status, "Neu" | "Merkliste") && !self.detail.applied_before() {
                if primary(ui, "Bewerbung vorbereiten") {
                    start = true;
                    *request = Some(Section::Documents);
                }
            } else if status == "In Arbeit" {
                if primary(ui, "Unterlagen bearbeiten") {
                    *request = Some(Section::Documents);
                }
            } else if design::link(ui, "Zu den Unterlagen").clicked() {
                *request = Some(Section::Documents);
            }
            if review.is_some_and(|label| design::link(ui, label).clicked()) {
                *request = Some(Section::Review);
            }
            if design::link(ui, "Zu Notizen und Terminen").clicked() {
                *request = Some(Section::Tracking);
            }
            if assist::has_form(entry) && design::link(ui, "Zur Formularhilfe").clicked() {
                *request = Some(Section::Form);
            }
        });
        start
    }
}
