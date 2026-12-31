use super::*;
use std::collections::HashMap;

const PER_PAGE: usize = 15;

/// Runs are prepended. Remember the original button independently of any
/// subsequent edits to "Nur neu" and of egui's position-dependent widget IDs.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Origin {
    number: usize,
    stamp: egui::Id,
    fresh: bool,
}

impl Origin {
    pub(super) fn new(runs: &[Run], index: usize, fresh: bool) -> Self {
        let run = &runs[index];
        // Two searches can have the same query and time. A dismissed notice
        // changes only 'unread', which must not invalidate the return path.
        let stamp = egui::Id::new((
            &run.time,
            &run.query,
            run.scheduled,
            &run.keys,
            &run.fresh,
            &run.logs,
        ));
        Self {
            number: runs.len() - index,
            stamp,
            fresh,
        }
    }

    fn index(self, runs: &[Run]) -> Option<usize> {
        let index = runs.len().checked_sub(self.number)?;
        (self == Self::new(runs, index, self.fresh)).then_some(index)
    }
}

#[derive(Default)]
pub(super) struct State {
    /// Runs shown beyond the first page.
    more: usize,
    retry: Option<retry::Retry>,
}

mod retry;

/// The latest result stands on its own. Older searches share one list,
/// with a stable parent ID when a new run moves the previous one down.
fn run_list(ui: &mut Ui, runs: &[Run], mut row: impl FnMut(&mut Ui, usize, &Run)) {
    let Some((latest, earlier)) = runs.split_first() else {
        return;
    };
    design::surface(ui, |ui| row(ui, 0, latest));
    if !earlier.is_empty() {
        design::surface(ui, |ui| {
            for (index, run) in earlier.iter().enumerate() {
                if index > 0 {
                    ui.separator();
                }
                row(ui, index + 1, run);
            }
        });
    }
}

impl App {
    pub(super) fn show_run(&mut self, n: usize, fresh: bool) {
        if n >= self.w.runs.len() {
            self.missing_run();
            return;
        }
        self.open_page(Page::Results);
        self.filter = Filter::for_run(n, fresh, &self.w);
        self.focus_content = Some(PageFocus::First);
    }

    fn missing_run(&mut self) {
        self.view.reset_results();
        self.filter = Filter::default();
        self.open_page(Page::History);
        self.focus_content = Some(PageFocus::First);
        self.status = "Dieser Suchlauf ist nicht mehr im Verlauf.".into();
    }

    /// Never interpret an unavailable run as an unrestricted list of jobs.
    pub(super) fn check_run(&mut self) {
        if let Some(origin) = self.filter.origin
            && self.w.runs.len().checked_sub(origin.number) != self.filter.run
        {
            let Some(index) = origin.index(&self.w.runs) else {
                self.missing_run();
                return;
            };
            self.filter.run = Some(index);
        }
    }

    pub(super) fn return_to_run(&mut self) {
        let origin = self.filter.origin.or_else(|| {
            let index = self.filter.run.filter(|&n| n < self.w.runs.len())?;
            Some(Origin::new(&self.w.runs, index, self.filter.fresh))
        });
        self.open_page(Page::History);
        self.focus_content = Some(origin.map_or(PageFocus::First, PageFocus::Run));
    }

    /// An empty manual search leaves the previous list and its filters intact.
    pub(super) fn open_empty_run(&mut self) {
        self.open_page(Page::History);
        self.focus_content = Some(PageFocus::Run(Origin::new(&self.w.runs, 0, false)));
    }

    pub(super) fn history(&mut self, ui: &mut Ui) -> Result<()> {
        ui.spacing_mut().item_spacing.y = 6.;
        let target = if let Some(PageFocus::Run(origin)) = self.focus_content {
            if let Some(index) = origin.index(&self.w.runs) {
                self.history.more = self.history.more.max(index / PER_PAGE * PER_PAGE);
                // In the regular results view "Nur neu" is also available
                // when this run has no new jobs and no matching second button.
                Some((index, origin.fresh && !self.w.runs[index].fresh.is_empty()))
            } else {
                self.missing_run();
                None
            }
        } else {
            None
        };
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
            design::surface(ui, |ui| {
                if idle {
                    design::section(ui, "Noch keine Suche ausgeführt.");
                    design::hint(
                        ui,
                        "Nach deiner ersten Suche kannst du hier Treffer öffnen und fehlende Quellen erneut abfragen.",
                    );
                    adjust = primary(ui, "Zur Suche");
                } else if self.live.is_none() {
                    design::section(ui, "Die erste Suche ist noch nicht gespeichert");
                    design::hint(
                        ui,
                        "Wähle unten „Erneut speichern“, um sie in den Verlauf zu übernehmen.",
                    );
                } else {
                    design::section(ui, "Die erste Suche läuft noch");
                    design::hint(
                        ui,
                        "Nach dem Speichern erscheint hier das Ergebnis jeder Quelle.",
                    );
                }
            });
            again = Self::employers(ui, self.id, &self.w, idle);
        }
        let shown = (PER_PAGE + self.history.more).min(runs.len());
        run_list(ui, &runs[..shown], |ui, index, run| {
            // The newest run is prepended. Anchor toggles to the same run
            // when a scheduled search finishes while its report is open.
            ui.push_id(("history", self.id, runs.len() - index), |ui| {
                let excluded: usize = run.excluded.iter().map(|x| x.count).sum();
                let mut context = summary(ui, &self.w, run, excluded);
                let empty = index == 0 && run.keys.is_empty();
                if empty {
                    let reason = empty_hint(run);
                    design::paragraph(ui, &reason);
                    context.push_str(" · ");
                    context.push_str(&reason);
                }
                ui.horizontal_wrapped(|ui| {
                    let action = |button: egui::Response, fresh| {
                        button.ctx.accesskit_node_builder(button.id, |node| {
                            node.set_description(context.clone())
                        });
                        if target == Some((index, fresh)) {
                            button.request_focus();
                            // Leave room for the reason above the focused button.
                            button.scroll_to_me(empty.then_some(egui::Align::BOTTOM));
                        }
                        button.clicked()
                    };
                    if run.keys.is_empty() {
                        let button = if empty {
                            design::primary_response(ui, "Suche anpassen")
                        } else {
                            ui.button("Suche anpassen")
                        };
                        adjust |= action(button, false);
                    } else {
                        let button = if index == 0 {
                            design::primary_response(ui, "Treffer anzeigen")
                        } else {
                            ui.button("Treffer anzeigen")
                        };
                        if action(button, false) {
                            open = Some((index, false));
                        }
                    }
                    if !run.fresh.is_empty() && action(ui.button("Nur neue Treffer anzeigen"), true)
                    {
                        open = Some((index, true));
                    }
                });
                if !run.failed.is_empty()
                    && let Some(sources) =
                        self.history
                            .retry(ui, &self.w.profile, index, &run.failed, idle)
                {
                    again = Some(sources);
                }
                report(ui, run);
                if excluded > 0 {
                    exclusions(ui, run, excluded);
                }
            });
            if index == 0
                && let Some(sources) = Self::employers(ui, self.id, &self.w, idle)
            {
                again = Some(sources);
            }
        });
        if target.is_some() {
            self.focus_content = None;
        }
        if runs.len() > shown && ui.button("Ältere Läufe zeigen").clicked() {
            self.history.more += PER_PAGE;
            self.focus_content = Some(PageFocus::Run(Origin::new(runs, shown, false)));
        }
        if adjust {
            self.navigate(Page::Search, true);
        } else if let Some((index, fresh)) = open {
            self.show_run(index, fresh);
        } else if let Some(sources) = again {
            self.search(sources)?;
        }
        Ok(())
    }

    /// Boards of the profile with the state of their last run; returns one to read again.
    fn employers(ui: &mut Ui, id: i64, w: &Workspace, idle: bool) -> Option<Vec<Source>> {
        let p = &w.profile;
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
        let title = format!("Beobachtete Firmen · {}", boards.len());
        egui::CollapsingHeader::new(design::bold(ui, title, 17.))
            .id_salt(("employers", id))
            .show(ui, |ui| {
                again = Self::employer_list(ui, w, &boards, idle);
            });
        again
    }

    fn employer_list(
        ui: &mut Ui,
        w: &Workspace,
        boards: &[&Source],
        idle: bool,
    ) -> Option<Vec<Source>> {
        let p = &w.profile;
        let mut again = None;
        let mut jobs: HashMap<(&str, &str), (usize, usize)> = HashMap::new();
        for e in w.entries.values() {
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
            let last = w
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
                .filter_map(|k| w.entries.get(k))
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

/// A separate exclusion can be recorded for each city, distance or employer.
/// Combine them before choosing one suggestion. Use only this run's reasons,
/// since the person may already have changed the current search.
fn empty_hint(run: &Run) -> String {
    if run.logs.last().is_some_and(|s| s == "Suche abgebrochen") {
        return "Die Suche blieb unvollständig. Du kannst sie erneut starten.".into();
    }
    if !run.failed.is_empty() && run.ok.is_empty() {
        return "Keine Quelle hat vollständig geantwortet. Wiederhole die Abfrage.".into();
    }
    let reasons = [
        (
            "Außerhalb der Zielregion",
            "außerhalb der Zielregion. Prüfe Ort und Umkreis.",
        ),
        (
            "Arbeitsort ungeklärt",
            "ohne eindeutigen Arbeitsort. Prüfe die Zielregion in den Suchoptionen.",
        ),
        (
            "Keine gesuchte Rolle vollständig",
            "ohne passende Rolle. Versuche weniger Suchwörter.",
        ),
        (
            "Suchwörter nicht vollständig im Titel",
            "ohne passenden Titel. Prüfe die Titelvorgabe in den Suchoptionen.",
        ),
        (
            "Reine Präsenzstelle",
            "nur vor Ort. Prüfe die Suchoptionen.",
        ),
        (
            "Firma ausgeschlossen",
            "wegen der Firma ausgeschlossen. Prüfe die Suchoptionen.",
        ),
    ];
    let mut most = 0;
    let mut suggestion = "";
    for (prefix, hint) in reasons {
        let count = run
            .excluded
            .iter()
            .filter(|e| e.reason.starts_with(prefix))
            .map(|e| e.count)
            .sum::<usize>();
        if count > most {
            most = count;
            suggestion = hint;
        }
    }
    if most > 0 {
        format!("{} {suggestion}", counted(most, "Stelle", "Stellen"))
    } else if !run.failed.is_empty() {
        "Einige Quellen fehlen. Wiederhole die Abfrage.".into()
    } else {
        "Keine passenden Stellen gefunden. Versuche ein anderes Stichwort.".into()
    }
}

fn summary(ui: &mut Ui, w: &Workspace, run: &Run, excluded: usize) -> String {
    // Older runs also use "role · place" when either or both fields are blank.
    let query = run
        .query
        .trim_matches(|c: char| c == '·' || c.is_whitespace());
    let title = match query {
        "" if !run.ok.is_empty() && run.ok.iter().all(|s| s.name == "Demo") => "Offline-Demo",
        "" => "Suche ohne Stichwort",
        query => query,
    };
    let mut when = run.time.clone();
    if run.scheduled {
        when.push_str(" · geplante Suche");
    }
    ui.horizontal_wrapped(|ui| {
        design::section(ui, title);
        design::hint(ui, &when);
    });
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().interact_size.y = 22.;
        let hits = w.represented(&run.keys).count();
        let fresh = w.represented(&run.fresh).count();
        let count = format!("{hits} Treffer · {fresh} neu");
        if fresh > 0 {
            design::badge(ui, count, design::Tone::Success);
        } else {
            ui.label(design::bold(ui, count, 17.));
        }
        let failed = run.failed.len();
        if failed > 0 {
            design::hint(ui, format!("{excluded} ausgeschlossen"));
            design::badge(ui, format!("{failed} Quellenfehler"), design::Tone::Warning);
        } else {
            design::hint(ui, format!("{excluded} ausgeschlossen · 0 Quellenfehler"));
        }
        if run.logs.last().is_some_and(|s| s == "Suche abgebrochen") {
            design::badge(ui, "Suche abgebrochen", design::Tone::Warning);
        }
    });
    format!("{title} · {when}")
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
