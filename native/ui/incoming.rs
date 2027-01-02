//! Apply results to the current workspace a little at a time. The reader
//! never owns entries or personal edits. Only the search rules are frozen.

use super::*;

const LIMIT: usize = 100;

pub(super) struct Incoming {
    source: Source,
    time: Duration,
    batch: Box<sources::Batch>,
    jobs: std::vec::IntoIter<Job>,
    total: usize,
    accepted: usize,
    compare: bool,
    after: Option<String>,
    /// A stop during a download may still yield usable earlier pages.
    keep_pages: bool,
}

impl Incoming {
    fn done(self, run: &mut Run, interrupted: bool) {
        let processed = self.total - self.jobs.len();
        let mut report = self
            .batch
            .report(self.accepted, processed - self.accepted, self.time);
        if interrupted {
            report.push_str(&tr_format!(
                " · canceled · {} unprocessed",
                " · abgebrochen · {} nicht bearbeitet",
                self.jobs.len()
            ));
        }
        run.logs.push(format!("{}: {report}", self.source.label()));
        if interrupted || self.batch.error.is_some() {
            run.failed.push(self.source);
        } else {
            if let Some(time) = self.batch.fetched {
                run.fetched.insert(
                    self.source.label(),
                    time.format("%d.%m.%Y %H:%M").to_string(),
                );
            }
            run.ok.push(self.source);
        }
    }

    /// True only once the entire list and the availability check are finished.
    fn apply(
        &mut self,
        w: &mut Workspace,
        profile: &mut Profile,
        run: &mut Run,
        left: &mut usize,
    ) -> bool {
        let before = run.keys.len();
        let fetched = self.batch.fetched.map(|time| time.date_naive().to_string());
        std::mem::swap(&mut w.profile, profile);
        for job in self.jobs.by_ref().take(*left) {
            run.keys
                .extend(w.add_as_of(job, Some(self.source.clone()), fetched.as_deref()));
            *left -= 1;
        }
        std::mem::swap(&mut w.profile, profile);
        self.accepted += run.keys.len() - before;
        if self.jobs.len() != 0 {
            return false;
        }
        // Never compare against one chunk. The parser retains the IDs of all
        // pages and knows when a missing posting really means "gone".
        if self.compare {
            if *left == 0 {
                return false;
            }
            let (checked, next) = w.compare_part(
                &self.source,
                |id| self.batch.listing(&self.source, id),
                self.after.take(),
                *left,
            );
            *left -= checked;
            self.after = next;
            self.compare = self.after.is_some();
        }
        !self.compare
    }
}

impl Search {
    fn answered(&mut self, source: &Source) {
        if let Some(at) = self.open.iter().position(|s| s == source) {
            self.open.remove(at);
        }
    }

    pub(super) fn interrupt_batch(&mut self, run: &mut Run) {
        if let Some(part) = self.batch.take() {
            self.answered(&part.source);
            part.done(run, true);
        }
    }

    pub(super) fn stop_controls(&self, ui: &mut Ui) {
        if self.cancel.all() {
            ui.label(tr!("Canceling…", "Abbruch läuft …"));
            return;
        }
        if ui
            .button(tr!("Cancel entire search", "Gesamte Suche abbrechen"))
            .clicked()
        {
            self.cancel.stop_all();
        }
        if self.open.len() > 1 {
            let label = tr!("Stop source", "Quelle abbrechen");
            let combo = row_combo(ui, "stop_source", label).show_ui(ui, |ui| {
                for source in &self.open {
                    let stopped = self.cancel.stopped(source);
                    let action = if stopped {
                        tr!("canceled", "abgebrochen")
                    } else {
                        tr!("cancel", "abbrechen")
                    };
                    let text = format!("{} {action}", source.label());
                    if ui
                        .add_enabled(!stopped, egui::Button::new(text).wrap())
                        .clicked()
                    {
                        self.cancel.stop(source);
                    }
                }
                reveal_focus(ui);
            });
            describe_combo(&combo.response, label, label);
        }
    }
}

impl App {
    /// Share the limit between all sources. A queued Finished event must wait
    /// until the last chunk was consumed and written successfully.
    pub(super) fn receive_search(&mut self) -> Result<()> {
        let mut left = LIMIT;
        if self.live.is_some() && !self.unsaved.is_empty() {
            left = left.saturating_sub(self.unsaved.len());
            self.save_entries()?;
        }
        while left > 0 {
            let Some(live) = &self.live else {
                break;
            };
            if live.batch.is_some() {
                self.apply_part(&mut left)?;
                continue;
            }
            match live.events.try_recv() {
                Ok(event) => self.handle(event)?,
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => self.end_search(true)?,
            }
        }
        Ok(())
    }

    pub(super) fn add_batch(
        &mut self,
        source: Source,
        result: Result<Box<sources::Batch>>,
        time: Duration,
    ) {
        let (Some(live), Some(run)) = (&mut self.live, &mut self.run) else {
            return;
        };
        let mut batch = match result {
            Ok(batch) => batch,
            Err(err) => {
                live.answered(&source);
                let report = sources::Batch::default().report(0, 0, time);
                run.logs.push(tr_format!(
                    "{}: {report} · Error: {err}",
                    "{}: {report} · Fehler: {err}",
                    source.label()
                ));
                run.failed.push(source);
                return;
            }
        };
        let jobs = std::mem::take(&mut batch.jobs).into_iter();
        let compare = sources::BOARDS.contains(&source.name.as_str())
            && self
                .w
                .entries
                .values()
                .any(|e| e.board.as_ref() == Some(&source));
        live.batch = Some(Incoming {
            keep_pages: live.cancel.stopped(&source) && batch.error.is_some(),
            source,
            time,
            batch,
            total: jobs.len(),
            jobs,
            accepted: 0,
            compare,
            after: None,
        });
    }

    fn apply_part(&mut self, left: &mut usize) -> Result<()> {
        let live = self.live.as_mut().unwrap();
        let run = self.run.as_mut().unwrap();
        let mut part = live.batch.take().unwrap();
        if live.cancel.stopped(&part.source) && !part.keep_pages {
            live.answered(&part.source);
            part.done(run, true);
            return Ok(());
        }
        self.w.changes = Changes::default();
        if part.apply(&mut self.w, &mut live.profile, run, left) {
            live.answered(&part.source);
            part.done(run, false);
        } else {
            let label = part.source.label();
            live.label = if part.jobs.len() == 0 {
                tr_format!(
                    "Checking saved jobs at {label}…",
                    "Gespeicherte Stellen bei {label} abgleichen …"
                )
            } else {
                tr_format!(
                    "{label} · {} of {} processed",
                    "{label} · {} von {} bearbeitet",
                    part.total - part.jobs.len(),
                    part.total
                )
            };
            live.batch = Some(part);
        }
        let changes = std::mem::take(&mut self.w.changes);
        run.fresh.extend(changes.fresh);
        for (reason, title) in changes.excluded {
            run.exclude(reason, title);
        }
        if !changes.touched.is_empty() {
            self.view.basis = None;
            self.detail.invalidate();
        }
        if self
            .selected
            .as_ref()
            .is_some_and(|key| changes.touched.contains(key))
        {
            self.comparison = None;
            self.include_cv = false;
        }
        self.unsaved.extend(changes.touched);
        self.save_entries()
    }
}

/// Process completed requests from a named search in a private workspace.
/// A disconnected worker also leaves a visible failure for each missing source.
pub(super) fn automated(
    w: &mut Workspace,
    p: &mut Profile,
    run: &mut Run,
    mut open: Vec<Source>,
    batches: Vec<Event>,
) -> usize {
    let mut checked = 0;
    for event in batches {
        let Event::Batch(source, result, time) = event else {
            continue;
        };
        open.retain(|s| s != &source);
        match result {
            Err(e) => {
                run.logs.push(tr_format!(
                    "{}: Error: {e}",
                    "{}: Fehler: {e}",
                    source.label()
                ));
                run.failed.push(source);
            }
            Ok(mut batch) => {
                let jobs = std::mem::take(&mut batch.jobs).into_iter();
                checked += jobs.len();
                let compare = sources::BOARDS.contains(&source.name.as_str());
                let mut part = Incoming {
                    source,
                    batch,
                    total: jobs.len(),
                    jobs,
                    time,
                    accepted: 0,
                    compare,
                    after: None,
                    keep_pages: false,
                };
                let mut left = usize::MAX;
                part.apply(w, p, run, &mut left);
                part.done(run, false);
            }
        }
    }
    for source in open {
        run.logs.push(tr_format!(
            "{}: Error: interrupted",
            "{}: Fehler: unterbrochen",
            source.label()
        ));
        run.failed.push(source);
    }
    for (reason, title) in std::mem::take(&mut w.changes.excluded) {
        run.exclude(reason, title);
    }
    run.keys.sort();
    run.keys.dedup();
    run.fresh = w.fresh_groups(&w.changes.fresh);
    checked
}
