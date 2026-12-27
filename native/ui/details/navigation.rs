//! Move through the filtered list without making a decision about a job.
use super::*;

impl App {
    pub(super) fn posting_navigation(&mut self, ui: &mut Ui) -> bool {
        let report = self.report.back_label();
        let mut selected = None;
        let mut leave = false;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.;
            let back = ui.button(report.as_deref().unwrap_or("← Zur Liste"));
            if std::mem::take(&mut self.focus_details) {
                if !ui.clip_rect().contains_rect(back.rect) {
                    back.scroll_to_me(Some(egui::Align::TOP));
                }
                if ui.input(|i| i.pointer.time_since_last_click() > 0.5) {
                    back.request_focus();
                }
            }
            leave = back.clicked();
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
        if leave {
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
