//! The applications list follows a person's work, not the current search run.
//! Opening it must neither mark a draft as sent nor merge separate submissions.
use super::*;

pub(super) const DRAFT: &str = "Entwurf";

fn has_draft(e: &Entry) -> bool {
    !e.draft.trim().is_empty()
        || !e.letter.trim().is_empty()
        || !e.documents.is_empty()
        || e.mail_draft.as_ref().is_some_and(|mail| {
            [&mail.to, &mail.subject, &mail.body]
                .iter()
                .any(|s| !s.trim().is_empty())
        })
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
        let mut out = Listing::default();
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
                has_draft(e)
                    || has_appointment(e)
                    || (separate || status == "Neu")
                        && (w.follow_up_visible(k) || !e.next_task.trim().is_empty())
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
                    || f.stage == DRAFT && !details::sent(actual) && has_draft(e);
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
            if n == list.undated.max(first) {
                ui.strong("Ohne Bewerbungsdatum");
            }
            let Some(e) = self.w.entries.get(key) else {
                continue;
            };
            let job = posting(e);
            let owner = &self.w.entries[&self.w.status_key(key)];
            let status = stage(e, &owner.status);
            let label = if status != "Neu" {
                status
            } else if has_draft(e) {
                DRAFT
            } else if has_appointment(e) {
                "Termin"
            } else {
                "Aufgabe"
            };
            let tracker = self.w.tracker(key);
            let task = &self.w.entries[&tracker];
            ui.separator();
            ui.add_space(3.);
            ui.horizontal_wrapped(|ui| {
                let title = if job.title.trim().is_empty() {
                    if e.initiative {
                        "Initiativbewerbung"
                    } else {
                        "Stelle ohne Titel"
                    }
                } else {
                    &job.title
                };
                let link = as_link(ui.link(design::bold(ui, title, 21.).color(NAVY)));
                if matches!(&self.focus_content, Some(PageFocus::Posting(old)) if old == key) {
                    link.request_focus();
                    link.scroll_to_me(None);
                    self.focus_content = None;
                }
                if link.clicked() {
                    open = Some(key.clone());
                }
                let color = if status == "Versand prüfen" {
                    ui.visuals().warn_fg_color
                } else {
                    ACCENT
                };
                ui.label(design::bold(ui, label, 16.).color(color));
                if !details::sent(status) && label != DRAFT && has_draft(e) {
                    design::hint(ui, "Entwurf");
                }
            });
            ui.horizontal_wrapped(|ui| {
                let company = job
                    .employer_name(e.board.as_ref())
                    .unwrap_or("Arbeitgeber nicht angegeben");
                let location = if job.location.is_empty() {
                    "Ort nicht angegeben"
                } else {
                    &job.location
                };
                ui.label(format!("{company}  ·  {location}  ·  {}", job.source));
                if details::sent(status) && status != "Versand prüfen" {
                    if let Some(day) = details::date(&e.applied_on) {
                        design::hint(ui, format!("Beworben am {}", day.format("%d.%m.%Y")));
                    } else {
                        ui.colored_label(ui.visuals().warn_fg_color, "Bewerbungsdatum prüfen");
                    }
                }
            });
            if !details::sent(status) && details::sent(&owner.status) {
                if self.w.separate_applications(key) {
                    design::hint(ui, "Zu dieser Stelle gibt es bereits mehrere Bewerbungen.");
                } else {
                    design::hint(
                        ui,
                        format!("Anderer Fundort: {} · {}", owner.job.source, owner.status),
                    );
                }
            }
            if status == "Versand prüfen" {
                ui.colored_label(
                    ui.visuals().warn_fg_color,
                    "Eingang klären, bevor du dich erneut bewirbst.",
                );
            } else if job != &e.job {
                design::hint(ui, "Die Anzeige hat sich seit der Bewerbung geändert.");
            }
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
                ui.label(design::bold(
                    ui,
                    format!("Nächster Termin: {}{name}", when.format("%d.%m.%Y %H:%M")),
                    16.,
                ));
            }
            if self.w.follow_up_visible(&tracker) {
                if let Some(day) = details::date(&task.follow_up) {
                    ui.label(design::bold(
                        ui,
                        format!("Wiedervorlage: {}", day.format("%d.%m.%Y")),
                        16.,
                    ));
                } else {
                    ui.colored_label(
                        ui.visuals().warn_fg_color,
                        format!("Wiedervorlage prüfen: {}", task.follow_up),
                    );
                }
            }
            if !task.next_task.trim().is_empty() {
                ui.label(format!("Nächste Aufgabe: {}", task.next_task));
            }
            if !task.notes.trim().is_empty() {
                let mut chars = task.notes.trim().chars();
                let mut short: String = chars.by_ref().take(170).collect();
                if chars.next().is_some() {
                    short.push('…');
                }
                design::hint(
                    ui,
                    format!(
                        "Notiz: {}",
                        short.split_whitespace().collect::<Vec<_>>().join(" ")
                    ),
                );
            }
            if !details::sent(status) {
                if e.closed || job.details.expired() || !e.missing_since.is_empty() {
                    ui.colored_label(
                        ui.visuals().warn_fg_color,
                        "Verfügbarkeit der Stelle prüfen",
                    );
                } else if let Some(day) = parse_date(&job.details.expires) {
                    design::hint(ui, format!("Bewerbungsfrist: {}", day.format("%d.%m.%Y")));
                }
            }
            attribution(ui, job, e.board.as_ref());
            ui.add_space(3.);
        }
        open
    }
}
