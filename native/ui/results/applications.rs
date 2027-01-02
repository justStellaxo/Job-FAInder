//! The applications list follows a person's work, not the current search run.
//! Opening it must neither mark a draft as sent nor merge separate submissions.
use super::*;

pub(super) const DRAFT: &str = "Entwurf";

/// An enclosure is work worth returning to, but has no editable draft.
fn preparation(e: &Entry) -> Option<&'static str> {
    if apply::draft_section(e).is_some() {
        Some(DRAFT)
    } else {
        match e.documents.len() {
            0 => None,
            1 => Some(tr!("attachment selected", "Anlage ausgewählt")),
            _ => Some(tr!("attachments selected", "Anlagen ausgewählt")),
        }
    }
}

/// Re-imported listings may have changed since the application was sent.
fn posting(e: &Entry) -> &Job {
    if details::sent(&e.status) {
        e.applied_job.as_ref().unwrap_or(&e.job)
    } else {
        &e.job
    }
}

fn has_appointment(e: &Entry) -> bool {
    e.appointments.iter().any(|a| {
        !a.time.trim().is_empty() || !a.title.trim().is_empty() || !a.place.trim().is_empty()
    })
}

/// The decision is shared until a submission exists. After that, a draft
/// or meeting at a different source is not proof of a second submission.
fn stage<'a>(e: &'a Entry, decision: &'a str) -> &'a str {
    if details::sent(decision) {
        &e.status
    } else {
        decision
    }
}

impl App {
    pub(super) fn application_list(&self, keep: Option<&str>) -> Listing {
        let w = &self.w;
        let f = &self.filter;
        let matcher = f.matcher();
        let groups = w.groups();
        let mut out = Listing {
            text_too_long: matcher.text_too_long(),
            ..Default::default()
        };
        let mut rows = Vec::new();
        for key in w.entries.keys() {
            let members = groups
                .get(key)
                .map_or(std::slice::from_ref(key), |g| g.as_slice());
            if members.first() != Some(key) {
                continue;
            }
            let Some(lead) = w.leading(members) else {
                continue;
            };
            let status = w.entries[lead].status.as_str();
            let sent = details::sent(status);
            let separate = sent && w.separate_applications(key);
            // Drafts and appointments are stored at the opened source. Only
            // shared tasks can already be reached through another row.
            let work = |k: &String| {
                let e = &w.entries[k];
                preparation(e).is_some()
                    || has_appointment(e)
                    || (separate || status == "Neu") && w.task_visible(k)
            };
            let show_lead = !sent && status != "Neu" && !members.iter().any(work);
            let previous = out.counts.total;
            for k in members {
                let e = &w.entries[k];
                let kept = keep == Some(k);
                let eligible = details::sent(&e.status) || work(k) || show_lead && k == lead;
                let actual = stage(e, status);
                if !kept && (actual == "Ignoriert" || !eligible) {
                    continue;
                }
                let job = posting(e);
                out.counts.add(job);
                let matches_status = f.stage.is_empty()
                    || f.stage == actual
                    || f.stage == DRAFT && !details::sent(actual) && preparation(e) == Some(DRAFT);
                if !kept && !matches_status {
                    continue;
                }
                // Compare the visible snapshot with the selected filters. A
                // live listing can differ in employer, title and conditions.
                let old;
                let visible = if job == &e.job {
                    e
                } else {
                    old = Entry {
                        job: job.clone(),
                        closed: e.closed,
                        missing_since: e.missing_since.clone(),
                        score: w.profile.judge(job).map_or(0, |(score, _)| score),
                        ..Default::default()
                    };
                    &old
                };
                if !kept && (visible.score < f.criteria.min_score || !matcher.includes(visible)) {
                    continue;
                }
                let tracker = w.tracker(k);
                let due = w
                    .follow_up_visible(&tracker)
                    .then(|| details::date(&w.entries[&tracker].follow_up))
                    .flatten();
                let date =
                    if f.criteria.newest && details::sent(actual) && actual != "Versand prüfen" {
                        details::date(&e.applied_on)
                    } else {
                        None
                    };
                // By default, valid follow-ups come first, soonest first.
                // When requested, sort primarily by the real submission date.
                rows.push((Reverse(date), due.is_none(), due, Reverse(visible.score), k));
            }
            out.application_groups += usize::from(out.counts.total > previous);
        }
        rows.sort_unstable();
        out.undated = if f.criteria.newest {
            rows.partition_point(|(date, ..)| date.0.is_some())
        } else {
            rows.len()
        };
        out.keys = rows.into_iter().map(|(.., key)| key.clone()).collect();
        out
    }

    pub(super) fn application_rows(&mut self, ui: &mut Ui, first: usize) -> Option<String> {
        let list = &self.view.list;
        let now = chrono::Local::now().naive_local();
        ui.ctx().request_repaint_after(Duration::from_secs(60));
        let mut open = None;
        for (n, key) in list.keys.iter().enumerate().skip(first).take(PER_PAGE) {
            let undated_head = n == list.undated.max(first);
            if undated_head {
                if n > first {
                    ui.add_space(6.);
                }
                ui.label(
                    design::bold(ui, tr!("No application date", "Ohne Bewerbungsdatum"), 15.)
                        .color(design::MUTED),
                );
            }
            let Some(e) = self.w.entries.get(key) else {
                continue;
            };
            let job = posting(e);
            let owner = &self.w.entries[&self.w.status_key(key)];
            let status = stage(e, &owner.status);
            let prepared = preparation(e);
            let label = if status != "Neu" {
                status
            } else if let Some(text) = prepared {
                text
            } else if has_appointment(e) {
                tr!("Appointment", "Termin")
            } else {
                tr!("Task", "Aufgabe")
            };
            let tracker = self.w.tracker(key);
            let task = &self.w.entries[&tracker];
            let employer = job.employer_name(e.board.as_ref());
            posting_row_with_divider(ui, employer, n > first && !undated_head, |ui| {
                // Keep the title and source together. On wide screens
                // align dates and next steps across the whole work list.
                let columns = if ui.available_width() >= 710. { 2 } else { 1 };
                ui.columns(columns, |cols| {
                    let ui = &mut cols[0];
                    ui.horizontal_wrapped(|ui| {
                        let title = posting_title(job, e.initiative);
                        let link =
                            design::rich_link(ui, design::bold(ui, title, 19.).color(NAVY), true);
                        if matches!(&self.focus_content, Some(PageFocus::Posting(old)) if old == key)
                        {
                            link.request_focus();
                            link.scroll_to_me(None);
                            self.focus_content = None;
                        }
                        if link.clicked() {
                            open = Some(key.clone());
                        }
                        status_badge(ui, label);
                        if !details::sent(status)
                            && let Some(text) = prepared
                            && label != text
                        {
                            design::hint(ui, crate::language::label(text));
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        let company = employer.unwrap_or(tr!("Employer not specified", "Arbeitgeber nicht angegeben"));
                        let location = if job.location.is_empty() {
                            tr!("Location not specified", "Ort nicht angegeben")
                        } else {
                            &job.location
                        };
                        if employer_line(
                            ui,
                            company,
                            &format!("  ·  {location}  ·  {}", crate::language::label(&job.source)),
                        ) {
                            open = Some(key.clone());
                        }
                    });
                    if !details::sent(status) && details::sent(&owner.status) {
                        if self.w.separate_applications(key) {
                            design::hint(
                                ui,
                                tr!("You have multiple applications for this job.", "Zu dieser Stelle gibt es bereits mehrere Bewerbungen."),
                            );
                        } else {
                            design::hint(
                                ui,
                                tr_format!("Another listing: {} · {}", "Anderer Fundort: {} · {}", crate::language::label(&owner.job.source), crate::language::label(&owner.status)),
                            );
                        }
                    }
                    if status == "Versand prüfen" {
                        ui.colored_label(
                            ui.visuals().warn_fg_color,
                            tr!("Check receipt before applying again.", "Eingang klären, bevor du dich erneut bewirbst."),
                        );
                    } else if job != &e.job
                        && details::differs(
                            &job.with_employer(e.board.as_ref()),
                            &e.job.with_employer(e.board.as_ref()),
                        )
                    {
                        design::hint(ui, tr!("The listing has changed since you applied.", "Die Anzeige hat sich seit der Bewerbung geändert."));
                    }
                    if !details::sent(status) {
                        if e.closed || job.details.expired() || !e.missing_since.is_empty() {
                            ui.colored_label(
                                ui.visuals().warn_fg_color,
                                tr!("Check if job is still open", "Verfügbarkeit der Stelle prüfen"),
                            );
                        } else if let Some(day) = parse_date(&job.details.expires) {
                            design::hint(
                                ui,
                                tr_format!("Application deadline: {}", "Bewerbungsfrist: {}", day.format("%d.%m.%Y")),
                            );
                        }
                    }
                    if columns == 2 {
                        attribution(ui, job, e.board.as_ref());
                    }
                    let ui = &mut cols[columns - 1];
                    if !matches!(status, "Absage" | "Zurückgezogen")
                        && let Some((when, title)) = e
                            .appointments
                            .iter()
                            .filter_map(|a| Some((a.starts_at()?, a.title.trim())))
                            .filter(|(at, _)| *at > now - chrono::Duration::minutes(1))
                            .min()
                    {
                        let name = if title.is_empty() {
                            String::new()
                        } else {
                            format!(" · {title}")
                        };
                        ui.label(
                            design::bold(
                                ui,
                                tr_format!("Next appointment: {}{name}", "Nächster Termin: {}{name}", when.format("%d.%m.%Y %H:%M")),
                                15.,
                            )
                            .color(NAVY),
                        );
                    }
                    if self.w.follow_up_visible(&tracker) {
                        if let Some(day) = details::date(&task.follow_up) {
                            ui.label(
                                design::bold(
                                    ui,
                                    tr_format!("Follow-up: {}", "Wiedervorlage: {}", day.format("%d.%m.%Y")),
                                    15.,
                                )
                                .color(NAVY),
                            );
                        } else {
                            ui.colored_label(
                                ui.visuals().warn_fg_color,
                                tr_format!("Check follow-up: {}", "Wiedervorlage prüfen: {}", task.follow_up),
                            );
                        }
                    }
                    if !task.next_task.trim().is_empty() {
                        ui.label(
                            RichText::new(tr_format!("Next task: {}", "Nächste Aufgabe: {}", task.next_task))
                                .size(15.)
                                .color(NAVY),
                        );
                    }
                    note_preview(ui, &task.notes);
                    if details::sent(status) && status != "Versand prüfen" {
                        if let Some(day) = details::date(&e.applied_on) {
                            design::hint(ui, tr_format!("Applied on {}", "Beworben am {}", day.format("%d.%m.%Y")));
                        } else {
                            ui.colored_label(ui.visuals().warn_fg_color, tr!("Check application date", "Bewerbungsdatum prüfen"));
                        }
                    }
                    if columns == 1 {
                        attribution(ui, job, e.board.as_ref());
                    }
                });
            });
        }
        open
    }
}
