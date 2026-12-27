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
        self.filter = Filter::for_run(n, fresh, &self.w.profile);
    }

    pub(super) fn history(&mut self, ui: &mut Ui) -> Result<()> {
        ui.spacing_mut().item_spacing.y = 6.;
        let runs = &self.w.runs;
        ui.horizontal_wrapped(|ui| {
            design::title(ui, "Suchverlauf");
            if !runs.is_empty() {
                design::hint(ui, counted(runs.len(), "Suchlauf", "Suchläufe"));
            }
        });
        let idle = self.run.is_none();
        let mut again = None;
        let mut open = None;
        let mut adjust = false;
        if runs.is_empty() {
            ui.add_space(16.);
            if idle {
                ui.heading("Noch keine Suche ausgeführt.");
                ui.label(
                    "Hier kannst du frühere Treffer öffnen und fehlende Quellen erneut abfragen.",
                );
                adjust = primary(ui, "Zur Suche");
            } else if self.live.is_none() {
                ui.heading("Die erste Suche ist noch nicht gespeichert");
                design::hint(
                    ui,
                    "Wähle unten „Erneut speichern“, um sie in den Verlauf zu übernehmen.",
                );
            } else {
                ui.heading("Die erste Suche läuft noch");
                design::hint(
                    ui,
                    "Nach dem Speichern erscheint hier das Ergebnis jeder Quelle.",
                );
            }
            again = self.employers(ui, idle);
        }
        let shown = PER_PAGE + self.history.more;
        for (index, run) in runs.iter().enumerate().take(shown) {
            ui.separator();
            // The newest run is prepended. Anchor toggles to the same run
            // when a scheduled search finishes while its report is open.
            ui.push_id(("history", self.id, runs.len() - index), |ui| {
                let excluded: usize = run.excluded.iter().map(|x| x.count).sum();
                summary(ui, &self.w, run, excluded);
                ui.horizontal_wrapped(|ui| {
                    if run.keys.is_empty() {
                        adjust |= ui.button("Suche anpassen").clicked();
                    } else {
                        let clicked = if index == 0 {
                            primary(ui, "Treffer anzeigen")
                        } else {
                            ui.button("Treffer anzeigen").clicked()
                        };
                        if clicked {
                            open = Some((index, false));
                        }
                    }
                    if !run.fresh.is_empty() && ui.button("Nur neue Treffer anzeigen").clicked() {
                        open = Some((index, true));
                    }
                    if !run.failed.is_empty()
                        && ui
                            .add_enabled(
                                idle,
                                egui::Button::new(
                                    "Fehlende Quellen mit aktuellem Profil wiederholen",
                                )
                                .wrap(),
                            )
                            .clicked()
                    {
                        again = Some(run.failed.clone());
                    }
                });
                if let Some(source) = retry_one(ui, &run.failed, idle) {
                    again = Some(vec![source]);
                }
                report(ui, run);
                if excluded > 0 {
                    exclusions(ui, run, excluded);
                }
            });
            if index == 0
                && let Some(sources) = self.employers(ui, idle)
            {
                again = Some(sources);
            }
        }
        if runs.len() > shown && ui.button("Ältere Läufe zeigen").clicked() {
            self.history.more += PER_PAGE;
        }
        if adjust {
            self.open_page(Page::Search);
        } else if let Some((index, fresh)) = open {
            self.show_run(index, fresh);
        } else if let Some(sources) = again {
            self.search(sources)?;
        }
        Ok(())
    }

    /// Boards of the profile with the state of their last run; returns one to read again.
    fn employers(&self, ui: &mut Ui, idle: bool) -> Option<Vec<Source>> {
        let p = &self.w.profile;
        // Adzuna stores a country code in the board field.
        let boards: Vec<_> = p
            .sources
            .iter()
            .filter(|s| !s.board.trim().is_empty() && sources::BOARDS.contains(&s.name.as_str()))
            .collect();
        if boards.is_empty() {
            return None;
        }
        let mut again = None;
        ui.separator();
        let title = format!("Beobachtete Firmen · {}", boards.len());
        egui::CollapsingHeader::new(design::bold(ui, title, 17.))
            .id_salt(("employers", self.id))
            .show(ui, |ui| {
                again = self.employer_list(ui, &boards, idle);
            });
        again
    }

    fn employer_list(&self, ui: &mut Ui, boards: &[&Source], idle: bool) -> Option<Vec<Source>> {
        let p = &self.w.profile;
        let mut again = None;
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
        for (i, &source) in boards.iter().enumerate() {
            if i > 0 {
                ui.separator();
            }
            let label = source.label();
            let name = p
                .employers
                .get(&label)
                .map(|name| name.trim())
                .filter(|name| !name.is_empty())
                .or_else(|| sources::employer_name(source));
            ui.label(design::bold(
                ui,
                name.map_or_else(|| label.clone(), |s| format!("{s} · {label}")),
                17.,
            ));
            let last = self
                .w
                .runs
                .iter()
                .find(|run| run.ok.contains(source) || run.failed.contains(source));
            let Some(run) = last else {
                design::hint(ui, "Noch nicht abgefragt");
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
            design::hint(
                ui,
                format!(
                    "{state} am {} · {open} gespeichert · {fresh} neu · {missing} nicht mehr gefunden",
                    run.time
                ),
            );
            let button = egui::Button::new(format!("{label} abfragen")).wrap();
            if ui.add_enabled(idle, button).clicked() {
                again = Some(vec![source.clone()]);
            }
        }
        again
    }
}

fn summary(ui: &mut Ui, w: &Workspace, run: &Run, excluded: usize) {
    // Older runs also use "role · place" when either or both fields are blank.
    let query = run
        .query
        .trim_matches(|c: char| c == '·' || c.is_whitespace());
    let title = match query {
        "" if !run.ok.is_empty() && run.ok.iter().all(|s| s.name == "Demo") => "Offline-Demo",
        "" => "Suche ohne Stichwort",
        query => query,
    };
    ui.horizontal_wrapped(|ui| {
        ui.label(design::bold(ui, title, 21.));
        let mut when = run.time.clone();
        if run.scheduled {
            when.push_str(" · geplante Suche");
        }
        design::hint(ui, when);
    });
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().interact_size.y = 22.;
        let hits = w.represented(&run.keys).count();
        let fresh = w.represented(&run.fresh).count();
        ui.label(design::bold(
            ui,
            format!("{hits} Treffer · {fresh} neu"),
            17.,
        ));
        design::hint(ui, format!("{excluded} ausgeschlossen"));
        let failed = run.failed.len();
        if failed == 0 {
            design::hint(ui, "0 Quellenfehler");
        } else {
            ui.label(
                design::bold(ui, format!("{failed} Quellenfehler"), 16.)
                    .color(ui.visuals().error_fg_color),
            );
        }
        if run.logs.last().is_some_and(|s| s == "Suche abgebrochen") {
            ui.label(design::bold(ui, "Suche abgebrochen", 16.).color(ui.visuals().warn_fg_color));
        }
    });
}

fn retry_one(ui: &mut Ui, failed: &[Source], idle: bool) -> Option<Source> {
    if failed.len() < 2 {
        return None;
    }
    let mut again = None;
    let mut buttons = |ui: &mut Ui| {
        ui.horizontal_wrapped(|ui| {
            for source in failed {
                let label = format!("Nur {} wiederholen", source.label());
                if ui
                    .add_enabled(idle, egui::Button::new(label).wrap())
                    .clicked()
                {
                    again = Some(source.clone());
                }
            }
        });
    };
    if failed.len() <= 3 {
        buttons(ui);
    } else {
        ui.collapsing("Einzelne Quelle wiederholen", buttons);
    }
    again
}

/// Preserve every original line and its order within each section. Lead with
/// sources the user can retry, even if they were the last to answer.
fn report(ui: &mut Ui, run: &Run) {
    if run.logs.is_empty() {
        return;
    }
    egui::CollapsingHeader::new(format!("Quellenprotokoll · {}", run.logs.len()))
        .id_salt("source_log")
        .show(ui, |ui| {
            let failed: BTreeSet<_> = run.failed.iter().map(Source::label).collect();
            let (problems, other): (Vec<_>, Vec<_>) = run.logs.iter().partition(|line| {
                line.split_once(": ")
                    .is_some_and(|(source, _)| failed.contains(source))
            });
            let has_problems = !problems.is_empty();
            if has_problems {
                ui.label(
                    design::bold(ui, "Fehlende oder unvollständige Quellen", 17.)
                        .color(ui.visuals().error_fg_color),
                );
                for line in problems {
                    log_line(ui, line);
                }
            }
            if has_problems && !other.is_empty() {
                ui.separator();
                ui.label(design::bold(ui, "Weitere Meldungen", 17.));
            }
            for line in other {
                log_line(ui, line);
            }
        });
}

fn log_line(ui: &mut Ui, line: &str) {
    let Some((source, message)) = line.split_once(": ") else {
        ui.label(line);
        return;
    };
    let mut job = egui::text::LayoutJob::default();
    for text in [
        design::bold(ui, format!("{source}: "), 16.).color(NAVY),
        RichText::new(message).size(16.).color(design::MUTED),
    ] {
        text.append_to(
            &mut job,
            ui.style(),
            egui::FontSelection::Default,
            egui::Align::Center,
        );
    }
    ui.label(job);
}

fn exclusions(ui: &mut Ui, run: &Run, excluded: usize) {
    egui::CollapsingHeader::new(format!("Ausgeschlossene Treffer · {excluded}"))
        .id_salt("excluded")
        .show(ui, |ui| {
            for group in &run.excluded {
                ui.label(design::bold(ui, format!("{} · {}", group.reason, group.count), 17.));
                for title in &group.examples {
                    ui.label(title);
                }
                let rest = group.count.saturating_sub(group.examples.len());
                if rest > 0 {
                    design::hint(ui, format!("und {rest} weitere"));
                }
            }
            design::hint(
                ui,
                "Die Vorgaben stehen auf der Seite „Suche“. Eine erneute Suche berücksichtigt Änderungen.",
            );
        });
}

#[cfg(test)]
mod tests;
