use super::*;

impl App {
    pub(super) fn history(&mut self, ui: &mut Ui) -> Result<()> {
        ui.heading("Suchverlauf");
        if self.w.runs.is_empty() {
            ui.label("Noch keine Suche ausgeführt.");
        }
        let mut retry = None;
        for (index, run) in self.w.runs.iter().enumerate() {
            ui.separator();
            ui.strong(format!(
                "{}   ·   {}   ·   {} Treffer",
                run.time,
                run.query,
                run.keys.len()
            ));
            for log in &run.logs {
                ui.label(log);
            }
            ui.horizontal(|ui| {
                if ui.button("Treffer anzeigen").clicked() {
                    self.filter = Filter {
                        run: Some(index),
                        ..Default::default()
                    };
                    self.page = Page::Results;
                }
                if !run.failed.is_empty()
                    && ui
                        .button("Fehlende Quellen mit aktuellem Profil wiederholen")
                        .clicked()
                {
                    retry = Some(run.failed.clone());
                }
            });
        }
        if let Some(s) = retry {
            self.search(s)?;
        }
        Ok(())
    }
}
