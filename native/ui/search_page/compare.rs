//! A single job link can point to a different position months later.
use super::*;
use details::capture::{Comparison, Decision, Outcome};

pub(super) struct Pending {
    pub preview: Option<usize>,
    review: Box<Comparison>,
    reveal: bool,
}

pub(super) enum Action {
    Wait,
    Cancel,
    Save(Decision),
}

impl Pending {
    pub fn current(&self, app: &App) -> bool {
        let r = &self.review;
        r.current(app)
            && match self.preview {
                Some(i) => app
                    .finder
                    .found
                    .get(i)
                    .is_some_and(|job| r.entered == *job && r.origin == app.preview_origin(job)),
                None => {
                    !app.finder.initiative
                        && r.entered == app.manual
                        && r.origin == app.finder.origin
                }
            }
    }

    pub fn show(&mut self, ui: &mut Ui) -> Action {
        let r = &self.review;
        let mut action = Action::Wait;
        let heading = if r.shared_link {
            tr!(
                "Multiple jobs with the same link",
                "Mehrere Stellen mit demselben Link"
            )
        } else {
            tr!(
                "Same link, different details",
                "Gleicher Link, andere Angaben"
            )
        };
        let label = ui.label(design::bold(ui, heading, 18.));
        announce(&label, accesskit::Live::Polite);
        if std::mem::take(&mut self.reveal) {
            label.scroll_to_me(Some(egui::Align::TOP));
        }
        let describe = |job: &Job| {
            [
                job.title.trim(),
                job.employer_name(None).unwrap_or_default(),
                job.location.trim(),
            ]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" · ")
        };
        if r.shared_link {
            ui.label(tr_format!("Your details match a job lead from “{}”. Check whether you want to update it.", "Deine Angaben passen zu einem Suchhinweis aus „{}“. Prüfe, ob du diesen Hinweis ergänzen möchtest.",
                r.previous.source
            ));
        }
        ui.label(tr_format!(
            "Saved as “{}” · {}",
            "Gespeichert als „{}“ · {}",
            r.status,
            describe(&r.previous)
        ));
        ui.label(tr_format!(
            "New details · {}",
            "Neue Angaben · {}",
            describe(&r.entered)
        ));
        design::hint(
            ui,
            tr!(
                "A separate job gets its own notes and drafts. Update the existing job only for the same application.",
                "Eine weitere Stelle erhält eigene Notizen und Entwürfe. Ergänze die bisherige Stelle nur, wenn es um dieselbe Bewerbung geht."
            ),
        );
        let separate = !r.entered.title.trim().is_empty()
            && r.entered
                .employer_name(None)
                .is_some_and(|s| !s.trim().is_empty());
        if !separate {
            ui.label(tr!(
                "For another job, enter the title and employer manually.",
                "Für eine weitere Stelle bitte Titel und Arbeitgeber von Hand eintragen."
            ));
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    separate,
                    egui::Button::new(tr!("Save as another job", "Als weitere Stelle speichern")),
                )
                .clicked()
            {
                action = Action::Save(Decision::Separate);
            }
            if ui
                .button(tr!("Update the same job", "Dieselbe Stelle ergänzen"))
                .clicked()
            {
                action = Action::Save(Decision::Same);
            }
            if quiet_button(ui, tr!("Back to input", "Zurück zur Eingabe")).clicked() {
                action = Action::Cancel;
            }
        });
        action
    }
}

impl State {
    pub(in crate::ui) fn cancel_comparison(&mut self) {
        self.comparison = None;
    }
}

impl App {
    pub(super) fn preview_origin(&self, job: &Job) -> String {
        if !job.url.is_empty()
            && job.url.trim() == self.manual.url.trim()
            && !self.finder.origin.trim().is_empty()
        {
            self.finder.origin.clone()
        } else {
            web_url(&job.url)
                .and_then(|u| u.host_str().map(str::to_owned))
                .unwrap_or_default()
        }
    }

    /// Keep the preview or form until saving has actually succeeded.
    pub(super) fn save_selection(
        &mut self,
        job: Job,
        origin: &str,
        initiative: bool,
        preview: Option<usize>,
        decision: Option<Decision>,
    ) -> Result<bool> {
        let outcome = if let Some(choice) = decision {
            let Some(pending) = self
                .finder
                .comparison
                .take()
                .filter(|p| p.preview == preview && p.current(self))
            else {
                return Err(anyhow!(tr!(
                    "Details changed. Review the job again.",
                    "Die Angaben haben sich geändert. Bitte die Stelle erneut prüfen."
                )));
            };
            self.capture_reviewed(job, origin, initiative, Some((&pending.review, choice)))?
        } else {
            self.capture(job, origin, initiative)?
        };
        match outcome {
            Outcome::Saved => Ok(true),
            Outcome::Compare(review) => {
                self.finder.comparison = Some(Pending {
                    preview,
                    review,
                    reveal: true,
                });
                Ok(false)
            }
        }
    }
}
