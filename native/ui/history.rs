use super::*;
use std::collections::HashMap;

const PER_PAGE: usize = 15;

#[derive(Default)]
pub(super) struct State {
    /// Runs shown beyond the first page.
    more: usize,
}

impl App {
    pub(super) fn show_run(&mut self, n: usize, fresh: bool) {
        self.select(None);
        self.page = Page::Results;
        self.filter = Filter {
            run: Some(n),
            fresh,
            ..Default::default()
        };
    }

    pub(super) fn history(&mut self, ui: &mut Ui) -> Result<()> {
        ui.heading("Suchverlauf");
        let idle = self.run.is_none();
        let mut again = self.employers(ui, idle);
        if self.w.runs.is_empty() {
            ui.label("Noch keine Suche ausgeführt.");
        }
        let shown = PER_PAGE + self.history.more;
        let mut open = None;
        for (index, run) in self.w.runs.iter().enumerate().take(shown) {
            ui.separator();
            ui.strong(format!("{}   ·   {}", run.time, run.query));
            let excluded: usize = run.excluded.iter().map(|x| x.count).sum();
            ui.label(format!(
                "{} Treffer · {} neu · {excluded} ausgeschlossen · {} Quellenfehler{}",
                run.keys.len(),
                run.fresh.len(),
                run.failed.len(),
                if run.scheduled {
                    " · geplante Suche"
                } else {
                    ""
                }
            ));
            for log in &run.logs {
                ui.label(log);
            }
            if excluded > 0 {
                egui::CollapsingHeader::new(format!("Ausgeschlossene Treffer · {excluded}"))
                    .id_salt(("excluded", index))
                    .show(ui, |ui| {
                        for group in &run.excluded {
                            ui.strong(format!("{} · {}", group.reason, group.count));
                            for title in &group.examples {
                                ui.label(title);
                            }
                            let rest = group.count.saturating_sub(group.examples.len());
                            if rest > 0 {
                                ui.small(format!("und {rest} weitere"));
                            }
                        }
                        ui.small("Die Vorgaben stehen auf der Seite „Suche“. Eine erneute Suche berücksichtigt Änderungen.");
                    });
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button("Treffer anzeigen").clicked() {
                    open = Some((index, false));
                }
                if !run.fresh.is_empty() && ui.button("Nur neue Treffer anzeigen").clicked() {
                    open = Some((index, true));
                }
                if !run.failed.is_empty()
                    && ui
                        .add_enabled(
                            idle,
                            egui::Button::new("Fehlende Quellen mit aktuellem Profil wiederholen")
                                .wrap(),
                        )
                        .clicked()
                {
                    again = Some(run.failed.clone());
                }
                if run.failed.len() > 1 {
                    for source in &run.failed {
                        let label = format!("Nur {} wiederholen", source.label());
                        if ui
                            .add_enabled(idle, egui::Button::new(label).wrap())
                            .clicked()
                        {
                            again = Some(vec![source.clone()]);
                        }
                    }
                }
            });
        }
        if self.w.runs.len() > shown && ui.button("Ältere Läufe zeigen").clicked() {
            self.history.more += PER_PAGE;
        }
        if let Some((index, fresh)) = open {
            self.show_run(index, fresh);
        }
        if let Some(sources) = again {
            self.search(sources)?;
        }
        Ok(())
    }

    /// Boards of the profile with the state of their last run; returns one to read again.
    fn employers(&self, ui: &mut Ui, idle: bool) -> Option<Vec<Source>> {
        let p = &self.w.profile;
        let boards: Vec<_> = p.sources.iter().filter(|s| !s.board.is_empty()).collect();
        if boards.is_empty() {
            return None;
        }
        let mut again = None;
        ui.collapsing(format!("Beobachtete Firmen · {}", boards.len()), |ui| {
            let mut jobs: HashMap<(&str, &str), (usize, usize)> = HashMap::new();
            for e in self.w.entries.values() {
                if let Some(s) = &e.board {
                    let count = jobs.entry((&s.name, &s.board)).or_default();
                    if e.missing_since.is_empty() {
                        count.0 += 1;
                    } else {
                        count.1 += 1;
                    }
                }
            }
            for &source in &boards {
                let label = source.label();
                let name = p.employers.get(&label).map(|name| name.trim())
                    .filter(|name| !name.is_empty())
                    .or_else(|| sources::employer_name(source));
                ui.strong(name.map_or_else(|| label.clone(), |s| format!("{s} · {label}")));
                let last = self
                    .w
                    .runs
                    .iter()
                    .find(|run| run.ok.contains(source) || run.failed.contains(source));
                let Some(run) = last else {
                    ui.label("Noch nicht abgefragt");
                    continue;
                };
                let fresh = run
                    .fresh
                    .iter()
                    .filter_map(|k| self.w.entries.get(k))
                    .filter(|e| e.board.as_ref() == Some(source))
                    .count();
                let (open, missing) = jobs
                    .get(&(source.name.as_str(), source.board.as_str()))
                    .copied()
                    .unwrap_or_default();
                let state = if run.ok.contains(source) {
                    "abgefragt"
                } else {
                    "fehlgeschlagen oder unvollständig"
                };
                ui.label(format!(
                    "{state} am {} · {open} gespeichert · {fresh} neu · {missing} nicht mehr gefunden",
                    run.time
                ));
                let button = egui::Button::new(format!("{label} abfragen")).wrap();
                if ui.add_enabled(idle, button).clicked() {
                    again = Some(vec![source.clone()]);
                }
            }
        });
        again
    }
}
