//! A board check never opens a link, reserves a form or sends applicant data.
use super::*;
use std::time::Instant;

pub(in crate::ui) struct Checked {
    job: Job,
    board: Option<Source>,
    since: Instant,
    message: String,
    status: Listing,
    text_missing: bool,
    pub(in crate::ui) changed: bool,
}

impl Checked {
    pub(in crate::ui) fn valid(&self, e: &Entry) -> bool {
        self.since.elapsed() < Duration::from_secs(120)
            && self.job == e.job
            && self.board == e.board
            && self.message == e.checked
            && match self.status {
                Listing::Open => {
                    e.missing_since.is_empty() && !e.closed && !e.job.details.expired()
                }
                Listing::Closed { .. } => e.closed,
                Listing::Missing => !e.missing_since.is_empty(),
                Listing::Unknown => true,
            }
    }

    pub(in crate::ui) fn display(&self, ui: &mut Ui) {
        if self.status == Listing::Open && !self.changed && !self.text_missing {
            ui.label(&self.message);
        } else {
            ui.colored_label(ui.visuals().error_fg_color, &self.message);
            ui.label(tr!(
                "Check the listing. This check sends no application data.",
                "Bitte die Anzeige prüfen. Diese Prüfung überträgt keine Bewerbungsdaten."
            ));
        }
    }
}

impl State {
    pub(in crate::ui) fn clear_link(&mut self) {
        self.link = None;
    }
}

impl App {
    /// One explicitly selected employer only. No fallback to reading an external portal.
    pub(in crate::ui) fn ask_listing(
        &mut self,
        key: &str,
        then: impl FnOnce(&mut App, Checked) + Send + 'static,
    ) -> Result<()> {
        self.task_free()?;
        let e = &self.w.entries[key];
        let (id, key, job) = (self.id, key.to_owned(), e.job.clone());
        let board = e
            .board
            .as_ref()
            .filter(|s| sources::BOARDS.contains(&s.name.as_str()) && s.name == e.job.source)
            .cloned()
            .context(tr!(
                "No employer job board available for this job.",
                "Für diese Stelle steht keine Arbeitgeberliste zur Verfügung."
            ))?;
        #[cfg(test)]
        let sample = self.detail.sample_board.take();
        self.detail.clear_link();
        self.launch_cancellable(
            tr!(
                "Checking the employer’s job board…",
                "Frage die Stellenliste des Arbeitgebers ab …"
            ),
            move |cancel| {
                #[cfg(test)]
                let batch = sources::check(cancel).and_then(|_| {
                    sample.unwrap_or_else(|| {
                        Err(anyhow!(tr!("No test response.", "Keine Testantwort.")))
                    })
                });
                #[cfg(not(test))]
                let batch = sources::fetch(
                    &board.name,
                    &board.board,
                    &sources::Context {
                        query: "",
                        location: "",
                        searx_url: "",
                        feeds: None,
                        adzuna: None,
                        cancel,
                    },
                );
                let (status, current) = match batch {
                    Ok(batch) => {
                        let id = job.listing_id();
                        (
                            batch.listing(&board, &id),
                            batch.jobs.into_iter().find(|j| j.listing_id() == id),
                        )
                    }
                    Err(_) => (Listing::Unknown, None),
                };
                Event::Done(Box::new(move |app| {
                    if app.id != id
                        || !app
                            .w
                            .entries
                            .get(&key)
                            .is_some_and(|e| e.job == job && e.board.as_ref() == Some(&board))
                    {
                        app.status = tr!(
                            "The listing has changed. Check it again.",
                            "Die Anzeige hat sich inzwischen geändert. Bitte nochmals prüfen."
                        )
                        .into();
                        return Ok(());
                    }
                    let check = app.listed(&key, &status, current.as_ref())?;
                    if app.selected.as_deref() == Some(&key) {
                        then(app, check);
                    }
                    Ok(())
                }))
            },
        );
        Ok(())
    }

    pub(super) fn listed(
        &mut self,
        key: &str,
        status: &Listing,
        current: Option<&Job>,
    ) -> Result<Checked> {
        let today = Local::now().date_naive().to_string();
        let e = self.w.entries.get_mut(key).unwrap();
        // The last full search already recorded the omission. Another identical
        // reply does not change the stored text and cannot fix it by searching again.
        let text_missing =
            e.job.details.retained_description && current.is_some_and(|job| !job.has_description());
        let changes = if let Some(job) = current {
            // Compare against the same effective data a full search would save.
            // A raw board id must not replace the locally resolved company name.
            let mut candidate = job.clone();
            if candidate.company.trim().is_empty()
                || e.board
                    .as_ref()
                    .is_some_and(|b| candidate.company == b.board)
            {
                candidate.company.clone_from(&e.job.company);
            }
            if text_missing {
                candidate.description.clone_from(&e.job.description);
                candidate.details.retained_description = true;
            }
            candidate.settle_mode();
            let old = e.job.with_employer(e.board.as_ref());
            let new = candidate.with_employer(e.board.as_ref());
            posting_changes(&old, &new).collect::<Vec<_>>()
        } else if matches!(status, Listing::Closed { expires } if !expires.is_empty() && *expires != e.job.details.expires)
        {
            vec![tr!("Application deadline", "Bewerbungsfrist")]
        } else {
            Vec::new()
        };
        let changed = !changes.is_empty();
        let mut message = match status {
            Listing::Open if changes == ["Bewerbungsfrist"] => {
                tr!("Deadline updated. Review the application again.", "Die Frist wurde aktualisiert. Bitte die Bewerbung erneut prüfen.")
            }
            Listing::Open if changed => tr!("Search this source again and check for updates.", "Bitte die Quelle erneut durchsuchen und den neuen Stand prüfen."),
            Listing::Open if text_missing => {
                tr!("Current description unavailable. Saved text is from an earlier search. Check the original listing.", "Der aktuelle Anzeigentext fehlt. Der gespeicherte Text stammt aus einer früheren Suche. Bitte die Originalanzeige prüfen.")
            }
            Listing::Open => tr!("still on the employer’s job board", "noch in der Stellenliste des Arbeitgebers"),
            Listing::Closed { .. } => tr!("Expired listing or closed by employer", "Anzeige abgelaufen oder vom Arbeitgeber geschlossen"),
            Listing::Missing => tr!("no longer on the employer’s job board", "nicht mehr in der Stellenliste des Arbeitgebers"),
            Listing::Unknown => {
                tr!("Status unclear. Job board unavailable or incomplete. Check with the employer.", "Gültigkeit unklar. Liste nicht erreichbar oder unvollständig. Bitte direkt beim Arbeitgeber prüfen.")
            }
        }.to_owned();
        if changed {
            message = tr_format!(
                "Listing changed ({}). {message}",
                "Anzeige geändert ({}). {message}",
                changes.join(", ")
            );
            // This also applies to a separate "Anzeige noch offen?" check
            // while a previously reviewed form is waiting for its final click.
            if self.selected.as_deref() == Some(key) {
                self.assist.invalidate();
                self.approved = false;
            }
        }
        if let Some(j) = current
            && e.job.details.expires != j.details.expires
        {
            e.job.details.expires.clone_from(&j.details.expires);
            e.details_changed_on.clone_from(&today);
        }
        e.record_listing(status, &today);
        e.checked = format!("{today}: {message}");
        self.status = format!("{} · {message}", e.job.title);
        let receipt = Checked {
            since: Instant::now(),
            job: e.job.clone(),
            board: e.board.clone(),
            message: e.checked.clone(),
            status: status.clone(),
            text_missing,
            changed,
        };
        self.view.basis = None;
        self.save(key)?;
        Ok(receipt)
    }

    pub(super) fn original_link(&mut self, ui: &mut Ui, key: &str) -> Result<()> {
        let e = &self.w.entries[key];
        let supported = e
            .board
            .as_ref()
            .is_some_and(|b| sources::BOARDS.contains(&b.name.as_str()) && b.name == e.job.source);
        if self.detail.link.as_ref().is_some_and(|c| !c.valid(e)) {
            self.detail.link = None;
        }
        if let Some(check) = &self.detail.link {
            check.display(ui);
        }
        if !supported && web_url(&e.job.url).is_none() {
            return Ok(());
        }
        let mut ask = None;
        ui.horizontal_wrapped(|ui| {
            if web_url(&e.job.url).is_some() {
                if supported && self.detail.link.is_none() {
                    if design::link(
                        ui,
                        tr!(
                            "Check and open original listing",
                            "Originalanzeige prüfen und öffnen"
                        ),
                    )
                    .clicked()
                    {
                        ask = Some(true);
                    }
                } else if design::external(
                    ui,
                    tr!("Open original listing", "Originalanzeige öffnen"),
                    &e.job.url,
                )
                .clicked()
                {
                    self.detail.link = None;
                }
            }

            if supported
                && ui
                    .button(tr!("Still open?", "Anzeige noch offen?"))
                    .clicked()
            {
                ask = Some(false);
            }
        });
        if supported && self.detail.link.is_none() && web_url(&e.job.url).is_some() {
            design::hint(
                ui,
                tr!(
                    "The first click checks the job board. You can open the link in your browser afterwards.",
                    "Der erste Klick prüft die Stellenliste. Den Link zum Browser öffnest du danach selbst."
                ),
            );
        }
        if let Some(open_link) = ask {
            self.ask_listing(key, move |app, result| {
                if open_link {
                    app.detail.link = Some(result);
                }
            })?;
        }
        Ok(())
    }
}
