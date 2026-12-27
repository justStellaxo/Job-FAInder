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

fn stage<'a>(w: &'a Workspace, key: &str) -> &'a str {
    let owner = w.status_key(key);
    let status = &w.entries[&owner].status;
    if status == "Neu" && has_draft(&w.entries[key]) {
        DRAFT
    } else {
        status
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
            // Once sent, the actual application and its lock stay at the
            // original source. Before that, reopen the exact draft being edited.
            let drafts = !sent && members.iter().any(|k| has_draft(&w.entries[k]));
            let previous = out.counts.total;
            for k in members {
                let e = &w.entries[k];
                let kept = keep == Some(k);
                let eligible = if sent {
                    details::sent(&e.status)
                } else if drafts {
                    has_draft(e)
                } else {
                    status != "Neu" && k == lead
                };
                if !kept && (status == "Ignoriert" || !eligible) {
                    continue;
                }
                let job = posting(e);
                out.counts.add(job);
                let actual = if sent { e.status.as_str() } else { status };
                let matches_status =
                    f.stage.is_empty() || f.stage == actual || f.stage == DRAFT && drafts;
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
                let date = if f.criteria.newest && sent && actual != "Versand prüfen" {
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
            let status = stage(&self.w, key);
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
                ui.label(design::bold(ui, status, 16.).color(color));
                if !details::sent(status) && status != DRAFT && has_draft(e) {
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
