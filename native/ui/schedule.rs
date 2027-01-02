//! Repeated searches while the app is open. They read sources and never apply for a job.

use super::results::Counts;
use super::*;
use std::time::Instant;

const HOURS: &[(u32, &str)] = &[
    (0, "Aus"),
    (6, "Alle 6 Stunden"),
    (12, "Alle 12 Stunden"),
    (24, "Alle 24 Stunden"),
];
const SCORES: &[u32] = &[0, 40, 50, 60, 70, 80, 90];

#[derive(Clone, Default)]
pub(super) struct State {
    /// Positions of scheduled runs with news, newest first.
    unseen: Vec<usize>,
    /// Original cutoffs and counts in the same order. Only run indices shift.
    summaries: Vec<RunNotice>,
    /// A regular deadline can fall in the middle of editing a valid search.
    last_input: Option<(Page, Instant)>,
}

pub(super) struct Update {
    pub notify: bool,
    pub summary: Option<RunNotice>,
    pub expired: Option<usize>,
}

struct Notice {
    min_score: u32,
    all: Counts,
    matching: Counts,
}

impl State {
    fn input_pause(&self, page: Page) -> Option<Duration> {
        let (_, edited) = self.last_input.filter(|(origin, _)| *origin == page)?;
        Duration::from_secs(3).checked_sub(edited.elapsed())
    }

    /// Only actual changes to the role or place count. Focus alone must
    /// never prevent a due search, even if the app stays open for hours.
    pub(super) fn term_input(&mut self, ctx: &egui::Context, page: Page, changed: bool) {
        if changed {
            self.last_input = Some((page, Instant::now()));
        }
        if let Some(wait) = self.input_pause(page) {
            ctx.request_repaint_after(wait);
        }
    }

    pub(super) fn has_notice(&self) -> bool {
        !self.unseen.is_empty()
    }

    pub(super) fn load(w: &Workspace) -> Self {
        let (unseen, summaries) = w
            .runs
            .iter()
            .enumerate()
            .filter(|(_, run)| run.scheduled && run.unread)
            .take(3)
            // Older unread notices prove there were new matches but don't
            // record the cutoff. Show the run's new jobs without guessing one.
            .map(|(index, run)| (index, run.notice.unwrap_or_default()))
            .unzip();
        Self {
            unseen,
            summaries,
            last_input: None,
        }
    }

    /// Returns whether to notify, and the old index of a notice displaced by this one.
    pub(super) fn finished(&mut self, run: &Run, w: &Workspace) -> Update {
        let summary = if run.scheduled {
            Notice::for_run(run, w).map(Notice::summary)
        } else {
            None
        };
        self.record(summary)
    }

    pub(super) fn record(&mut self, summary: Option<RunNotice>) -> Update {
        let shown = summary.filter(|s| s.matching > 0);
        let notify = shown.is_some();
        let expired = if notify && self.unseen.len() == 3 {
            self.summaries.pop();
            self.unseen.pop()
        } else {
            None
        };
        for n in &mut self.unseen {
            *n += 1;
        }
        if let Some(summary) = shown {
            self.unseen.insert(0, 0);
            self.summaries.insert(0, summary);
        }
        Update {
            notify,
            summary,
            expired,
        }
    }
}

/// A changed search may already have reranked some of the rows while the
/// remaining sources were downloading. Use the original rules for those rows.
/// A zero count also freezes a negative decision until a failed save is retried.
pub(super) fn original(run: &Run, w: &Workspace, profile: &Profile, edited: bool) -> RunNotice {
    Notice::count(
        run,
        w,
        profile.schedule.min_score,
        edited.then_some(profile),
    )
    .map(Notice::summary)
    .unwrap_or_default()
}

impl Notice {
    fn summary(self) -> RunNotice {
        RunNotice {
            min_score: self.min_score,
            matching: self.matching.total,
            hints: self.matching.hints,
        }
    }

    fn for_run(run: &Run, w: &Workspace) -> Option<Self> {
        Self::count(run, w, w.profile.schedule.min_score, None)
    }

    fn count(run: &Run, w: &Workspace, min_score: u32, original: Option<&Profile>) -> Option<Self> {
        let judge = original.map(Profile::judge_many);
        let score = |e: &Entry| {
            judge
                .as_ref()
                .map_or(e.score, |rate| rate(&e.job).map_or(0, |(score, _)| score))
        };
        let mut all = Counts::default();
        let mut matching = Counts::default();
        // Opening the run shows all fresh results, even below the notice threshold.
        let groups = w.groups();
        for key in w.represented(&run.fresh) {
            let (best, value) = groups
                .get(key)
                .and_then(|members| {
                    members
                        .iter()
                        .rev()
                        .filter(|m| run.lists(m, false))
                        .filter_map(|m| w.entries.get(m))
                        .map(|e| (e, score(e)))
                        .max_by_key(|(_, value)| *value)
                })
                .unwrap_or_else(|| {
                    let entry = &w.entries[key];
                    (entry, score(entry))
                });
            all.add(&best.job);
            if value >= min_score {
                matching.add(&best.job);
            }
        }
        (matching.total > 0).then_some(Self {
            min_score,
            all,
            matching,
        })
    }

    fn text(&self) -> String {
        let mut text = self.matching.new_items();
        if self.min_score > 0 {
            text.push_str(&tr_format!(" from {}%", " ab {} %", self.min_score));
        }
        text
    }
}

fn next(s: &Schedule) -> Option<i64> {
    (s.hours > 0).then(|| s.last.saturating_add(i64::from(s.hours) * 3600))
}

/// However many runs were missed, starting one sets `last` and thereby settles all of them.
pub(super) fn due(s: &Schedule, now: i64) -> bool {
    // A clock that was set back must not stop the schedule for good.
    next(s).is_some_and(|time| now >= time || s.last > now + 3600)
}

/// Wake at the next deadline, and at least once a minute for clock changes.
/// A due search can be blocked by another task or an incomplete profile.
pub(super) fn wake_after(s: &Schedule, now: i64) -> Option<Duration> {
    let remaining = next(s)?.saturating_sub(now);
    let seconds = if remaining > 0 { remaining.min(60) } else { 60 };
    Some(Duration::from_secs(seconds as u64))
}

fn day_and_time(stamp: i64) -> String {
    chrono::DateTime::from_timestamp(stamp, 0)
        .map(|t| t.with_timezone(&chrono::Local))
        .map(|t| t.format("%d.%m.%Y %H:%M").to_string())
        .unwrap_or_default()
}

pub(super) fn next_time(s: &Schedule) -> Option<String> {
    next(s).map(day_and_time)
}

impl App {
    /// Called once per frame; starts a due run.
    pub(super) fn scheduled(&mut self) -> Result<()> {
        if self.id == 0 {
            return Ok(());
        }
        let now = chrono::Utc::now().timestamp();
        let p = &self.w.profile;
        if !due(&p.schedule, now) || p.sources.is_empty() || !p.has_query() {
            return Ok(());
        }
        if self.busy() || self.closing || self.schedule.input_pause(self.page).is_some() {
            return Ok(());
        }
        let sources = self.finder.ready_sources(&p.sources);
        if sources.is_empty() {
            return Ok(());
        }
        // Set first: a run that cannot start must not be tried again in every frame.
        self.w.profile.schedule.last = now;
        self.start_search(sources, true)
    }

    pub(super) fn notices(&mut self, ui: &mut Ui) {
        let mut open = None;
        let mut done = None;
        for (at, &n) in self.schedule.unseen.iter().enumerate() {
            let Some(run) = self.w.runs.get(n) else {
                continue;
            };
            // The button still opens every new job. Recount their current
            // types because a web hint may have become a complete posting.
            let Some(mut notice) = Notice::count(run, &self.w, 0, None) else {
                continue;
            };
            let summary = self.schedule.summaries[at];
            if summary.min_score > 0 {
                notice.min_score = summary.min_score;
                notice.matching = Counts {
                    total: summary.matching,
                    hints: summary.hints,
                };
            }
            let text = notice.text();
            let mut description = tr_format!(
                "{text} · scheduled search on {}",
                "{text} · geplante Suche vom {}",
                run.time
            );
            if notice.matching.total < notice.all.total {
                description.push_str(&tr_format!(
                    " · {} total",
                    " · insgesamt {}",
                    notice.all.new_items()
                ));
            }
            let on_search = self.page == Page::Search && self.selected.is_none();
            let mut line = |ui: &mut Ui| {
                let compact = ui.max_rect().width() < 700. && !on_search;
                let mut caption = tr_format!("View new {}", "Neue {} ansehen", notice.all.plural());
                if compact {
                    // This action opens all fresh results, even below the threshold.
                    caption.push_str(&format!(" ({})", notice.all.total));
                } else {
                    let label = ui.label(design::bold(ui, &description, 15.));
                    announce(&label, accesskit::Live::Polite);
                    // Keep the two actions together below a long search notice.
                    if on_search && ui.available_size_before_wrap().x < 400. {
                        ui.end_row();
                    }
                }
                let show = ui.button(caption).on_hover_text(&description);
                if compact {
                    ui.ctx().accesskit_node_builder(show.id, |node| {
                        node.set_description(description.clone());
                        node.set_live(accesskit::Live::Polite);
                    });
                }
                if show.clicked() {
                    open = Some(n);
                    done = Some(at);
                }
                if ui
                    .button(tr!("Dismiss notice", "Hinweis ausblenden"))
                    .clicked()
                {
                    done = Some(at);
                }
            };
            if on_search {
                ui.horizontal_wrapped(line);
            } else {
                // A notification must never push the posting or the user's work
                // out of sight. All pending runs remain available on Search.
                line(ui);
                break;
            }
        }
        if let Some(at) = done {
            let n = self.schedule.unseen[at];
            if self.w.runs[n].unread && self.db.dismiss_notice(self.id, n).is_err() {
                self.error = tr!("Could not dismiss this notice. Check free space and write permissions, then try again.", "Hinweis konnte nicht ausgeblendet werden. Bitte freien Speicher und Schreibrechte prüfen und erneut versuchen.").into();
                return;
            }
            self.w.runs[n].unread = false;
            self.schedule.unseen.remove(at);
            self.schedule.summaries.remove(at);
        }
        if let Some(n) = open {
            self.show_run(n, true);
        }
    }

    pub(super) fn schedule_settings(&mut self, ui: &mut Ui) -> Result<()> {
        design::section(ui, tr!("Scheduled search", "Geplante Suche"));
        design::explanation(
            ui,
            tr!(
                "Search runs while JobFINDER is open with this profile selected. After closing, at most one missed search runs on return. Applications are never submitted automatically.",
                "Die Suche läuft, solange JobFINDER geöffnet und dieses Profil gewählt ist. War die App geschlossen, wird höchstens eine Suche nachgeholt. Es wird nie automatisch beworben."
            ),
        );
        let s = &mut self.w.profile.schedule;
        let before = s.clone();
        ui.horizontal_wrapped(|ui| {
            let label = |hours| {
                let known = HOURS.iter().find(|(h, _)| *h == hours);
                known.map_or_else(
                    || tr_format!("Every {hours} hours", "Alle {hours} Stunden"),
                    |(_, l)| crate::language::label(l).into(),
                )
            };
            ui.label(tr!("Interval", "Abstand"));
            let text = label(s.hours);
            let combo = row_combo(ui, "schedule_hours", &text).show_ui(ui, |ui| {
                for &(hours, name) in HOURS {
                    ui.selectable_value(&mut s.hours, hours, crate::language::label(name));
                }
                reveal_focus(ui);
            });
            describe_combo(
                &combo.response,
                tr!("Scheduled search interval", "Abstand der geplanten Suche"),
                &text,
            );
            if s.hours > 0 {
                ui.label(tr!("Notify me about", "Hinweis bei"));
                let label = |score| match score {
                    0 => tr!("every new job", "jeder neuen Stelle").into(),
                    n => tr_format!("new jobs matching at least {n}%", "neuen Stellen ab {n} %"),
                };
                let text = label(s.min_score);
                let combo = row_combo(ui, "schedule_score", &text).show_ui(ui, |ui| {
                    for &score in SCORES {
                        ui.selectable_value(&mut s.min_score, score, label(score));
                    }
                    reveal_focus(ui);
                });
                describe_combo(
                    &combo.response,
                    tr!("Notify me about", "Hinweis bei"),
                    &text,
                );
            }
        });
        if *s != before {
            if before.hours == 0 {
                // The first run comes after one interval, not at the moment of the choice.
                s.last = chrono::Utc::now().timestamp();
                // After first activation, zero means the user wants every new job.
                if before.last == 0 && s.min_score == 0 {
                    s.min_score = 60;
                }
            }
            self.persist_profile()?;
        }
        let p = &self.w.profile;
        if let Some(time) = next_time(&p.schedule) {
            let missing_access =
                p.sources.iter().any(|s| s.name == "Adzuna") && self.finder.access().is_none();
            if missing_access {
                ui.label(tr!(
                    "Skipping Adzuna because credentials are missing.",
                    "Adzuna wird ausgelassen, weil die Zugangsdaten fehlen."
                ));
                if p.sources.iter().all(|s| s.name == "Adzuna") {
                    ui.label(tr!(
                        "Scheduled search waiting for credentials or another source.",
                        "Die geplante Suche wartet auf einen Zugang oder eine andere Quelle."
                    ));
                    return Ok(());
                }
            }
            if p.sources.is_empty() || !p.has_query() {
                ui.label(tr!(
                    "Add the missing keywords or sources under “Search”.",
                    "Ergänze unter „Suche“ die fehlenden Suchbegriffe oder Quellen."
                ));
            } else {
                design::badge(
                    ui,
                    tr_format!("Next search from {time}", "Nächste Suche ab {time}"),
                    design::Tone::Accent,
                );
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn due_after_the_interval_and_missed_runs_count_once() {
        let hour = 3600;
        let mut s = Schedule {
            last: 100 * hour,
            ..Default::default()
        };
        assert!(!due(&s, i64::MAX), "aus");
        assert_eq!(wake_after(&s, 0), None);
        s.hours = 6;
        assert_eq!(wake_after(&s, 100 * hour), Some(Duration::from_secs(60)));
        assert_eq!(wake_after(&s, 106 * hour - 4), Some(Duration::from_secs(4)));
        assert_eq!(wake_after(&s, 106 * hour), Some(Duration::from_secs(60)));
        assert!(!due(&s, 106 * hour - 1));
        assert!(due(&s, 106 * hour));
        // Three days later one run settles everything.
        let now = 172 * hour;
        assert!(due(&s, now));
        s.last = now;
        assert!(!due(&s, now) && !due(&s, now + 5 * hour));
        // Small corrections of the clock are ignored, large ones are not.
        assert!(!due(&s, now - 60));
        assert!(due(&s, now - 48 * hour));
    }

    #[test]
    fn notice_counts_new_jobs_from_the_chosen_score() {
        let mut w = Workspace::default();
        w.profile.schedule.min_score = 60;
        let mut run = Run {
            scheduled: true,
            ..Default::default()
        };
        for (key, score) in [("a", 80), ("b", 60), ("c", 59)] {
            let e = Entry {
                score,
                ..Default::default()
            };
            w.entries.insert(key.into(), e);
            run.fresh.push(key.into());
        }
        let text = |w: &Workspace| Notice::for_run(&run, w).unwrap().text();
        assert_eq!(text(&w), "2 neue Stellen ab 60 %");
        let mut state = State::default();
        state.finished(&run, &w);
        state.finished(&Run::default(), &w);
        assert_eq!(state.unseen, [1]);
        w.profile.schedule.min_score = 90;
        state.finished(&run, &w);
        assert_eq!(state.unseen, [2]);
        w.profile.schedule.min_score = 0;
        assert_eq!(text(&w), "3 neue Stellen");
        w.entries.get_mut("a").unwrap().job.source = "SearXNG".into();
        assert_eq!(text(&w), "3 neue Treffer");
        w.profile.schedule.min_score = 80;
        let notice = Notice::for_run(&run, &w).unwrap();
        assert_eq!(notice.text(), "1 neuer Suchhinweis ab 80 %");
        assert_eq!(notice.all.plural(), "Treffer");
        w.profile.schedule.min_score = 90;
        assert!(Notice::for_run(&run, &w).is_none());
    }
}
