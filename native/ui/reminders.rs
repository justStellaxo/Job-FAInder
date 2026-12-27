//! The active profile stays live. Other profiles are read once when the profile
//! changes, never during a redraw. Dates are compared with the current local day.
use super::*;
use crate::store::Reminder;
use chrono::{Days, Local, NaiveDate, NaiveTime};

const PER_PAGE: usize = 5;

pub(super) struct State {
    others: Vec<Reminder>,
    unavailable: bool,
    pub(super) show_others: bool,
    page: usize,
    day: Option<NaiveDate>,
}

impl State {
    pub(super) fn load(db: &Store, id: i64, profiles: usize) -> Self {
        let others = if id != 0 && profiles > 1 {
            db.other_reminders(id)
        } else {
            Ok(Vec::new())
        };
        Self {
            unavailable: others.is_err(),
            others: others.unwrap_or_default(),
            show_others: true,
            page: 0,
            day: None,
        }
    }
}

#[derive(Clone, Copy)]
struct Posting<'a> {
    profile: i64,
    name: &'a str,
    key: &'a str,
    title: &'a str,
    company: &'a str,
    status: &'a str,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Appointment(NaiveTime),
    Deadline,
    FollowUp,
}

#[derive(Clone, Copy)]
enum Action {
    Complete,
    Tomorrow,
}

struct Due<'a> {
    day: NaiveDate,
    kind: Kind,
    what: &'a str,
    posting: Posting<'a>,
}

impl<'a> Posting<'a> {
    fn collect(
        self,
        out: &mut Vec<Due<'a>>,
        today: NaiveDate,
        follow_up: &'a str,
        task: &'a str,
        appointments: &'a [Appointment],
        deadline: Option<NaiveDate>,
    ) {
        if self.status == "Ignoriert" {
            return;
        }
        if !follow_up.is_empty()
            && let Some(day) = details::date(follow_up).filter(|d| *d <= today)
        {
            let what = match task.trim() {
                "" => "Wiedervorlage",
                task => task,
            };
            out.push(Due {
                day,
                kind: Kind::FollowUp,
                what,
                posting: self,
            });
        }
        if matches!(self.status, "Absage" | "Zurückgezogen") {
            return;
        }
        let week = today..=today + Days::new(7);
        if let Some(day) = deadline.filter(|d| week.contains(d)) {
            out.push(Due {
                day,
                kind: Kind::Deadline,
                what: "Bewerbungsfrist laut Anzeige",
                posting: self,
            });
        }
        for a in appointments {
            if let Some(start) = a.starts_at().filter(|t| week.contains(&t.date())) {
                let what = match a.title.trim() {
                    "" => "Termin",
                    title => title,
                };
                out.push(Due {
                    day: start.date(),
                    kind: Kind::Appointment(start.time()),
                    what,
                    posting: self,
                });
            }
        }
    }
}

impl App {
    /// Change only this reminder. Editing the shared task in Details supersedes
    /// peer tasks, whereas a single row here represents exactly one source.
    fn change_task(&mut self, key: &str, action: Action, today: NaiveDate) -> Result<()> {
        let mut entry = self.w.entries[key].clone();
        let task = match entry.next_task.trim() {
            "" => "Wiedervorlage",
            text => text,
        };
        let prior = format!("{} · {task}", entry.follow_up);
        let calendar = entry.follow_up_uid.is_some();
        let message = match action {
            Action::Complete => {
                details::log(&mut entry, format!("Erledigt · {prior}"));
                entry.next_task.clear();
                entry.follow_up.clear();
                entry.follow_up_uid = None;
                "Aufgabe erledigt und im Verlauf gespeichert"
            }
            Action::Tomorrow => {
                let day = today + Days::new(1);
                details::log(&mut entry, format!("Auf {day} verschoben · {prior}"));
                entry.follow_up = day.to_string();
                "Wiedervorlage auf morgen verschoben"
            }
        };
        entry.follow_up_revision = entry.follow_up_revision.saturating_add(1);
        self.db.save_entry(self.id, key, &entry)?;
        self.w.entries.insert(key.to_owned(), entry);
        self.unsaved.remove(key);
        self.view.basis = None;
        self.saved(message);
        if calendar {
            self.status
                .push_str(" · Externen Kalender bei Bedarf selbst aktualisieren");
        }
        Ok(())
    }

    /// Opening a reminder can switch profiles. Stop drawing the old page afterwards.
    pub(super) fn due(&mut self, ui: &mut Ui) -> Result<bool> {
        let today = Local::now().date_naive();
        let mut due = Vec::new();
        // Refresh the date even if the app stays idle with scheduled searches off.
        ui.ctx().request_repaint_after(Duration::from_secs(60));
        for item in self.w.reminder_entries() {
            let e = item.entry;
            Posting {
                profile: self.id,
                name: &self.w.profile.name,
                key: item.key,
                title: &e.job.title,
                company: e.reminder_employer(),
                status: item.status,
            }
            .collect(
                &mut due,
                today,
                item.follow_up,
                &e.next_task,
                &e.appointments,
                item.deadline,
            );
        }
        let busy = self.busy();
        let state = &mut self.reminders;
        if state.day != Some(today) {
            state.day = Some(today);
            state.page = 0;
        }
        if state.unavailable {
            ui.colored_label(Color32::DARK_RED, "Weitere Profile konnten nicht auf Aufgaben, Termine und Fristen geprüft werden. Bitte die Profile einzeln öffnen.");
        }
        let local = due.len();
        for r in &state.others {
            Posting {
                profile: r.profile,
                name: &r.name,
                key: &r.key,
                title: &r.title,
                company: &r.company,
                status: &r.status,
            }
            .collect(
                &mut due,
                today,
                &r.follow_up,
                &r.next_task,
                &r.appointments,
                r.deadline,
            );
        }
        if due.len() > local && !state.show_others {
            let label = if due[local..].iter().any(|r| r.kind == Kind::Deadline) {
                "Aufgaben, Termine und Fristen anderer Profile anzeigen"
            } else {
                "Wiedervorlagen und Termine anderer Profile anzeigen"
            };
            if ui.button(label).clicked() {
                state.show_others = true;
            } else {
                due.truncate(local);
            }
        }
        if due.is_empty() {
            state.page = 0;
            return Ok(false);
        }
        // Today's appointments and closing dates precede even a long backlog.
        due.sort_by_key(|r| {
            (
                r.day != today,
                r.day,
                r.kind,
                r.posting.profile,
                r.posting.key,
            )
        });
        let deadlines = due.iter().any(|r| r.kind == Kind::Deadline);
        let pages = due.len().div_ceil(PER_PAGE);
        state.page = state.page.min(pages - 1);
        let mut open = None;
        let mut action = None;
        egui::Frame::group(ui.style())
            .fill(Color32::WHITE)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let title = if deadlines {
                    "Aufgaben, Termine und Bewerbungsfristen"
                } else {
                    "Fällige Wiedervorlagen und Termine"
                };
                ui.strong(format!("{title}: {}", due.len()));
                if pages > 1 {
                    let profiles = due.iter().map(|r| r.posting.name).collect::<BTreeSet<_>>();
                    if profiles.len() > 1 {
                        ui.small(format!(
                            "Profile mit Aufgaben oder Terminen: {}",
                            profiles.into_iter().collect::<Vec<_>>().join(", ")
                        ));
                    }
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("Seite {} von {pages}", state.page + 1));
                        if state.page > 0 && ui.button("Vorherige Termine und Aufgaben").clicked() {
                            state.page -= 1;
                        }
                        if state.page + 1 < pages
                            && ui.button("Weitere Termine und Aufgaben").clicked()
                        {
                            state.page += 1;
                        }
                    });
                }
                for r in due.iter().skip(state.page * PER_PAGE).take(PER_PAGE) {
                    let p = r.posting;
                    let time = match r.kind {
                        Kind::Appointment(time) => format!("{} {}", r.day, time.format("%H:%M")),
                        _ => r.day.to_string(),
                    };
                    let label = format!(
                        "{time} · {} · Profil „{}“ · {} · {} · {}",
                        r.what, p.name, p.title, p.company, p.status
                    );
                    ui.horizontal_wrapped(|ui| {
                        let enabled = p.profile == self.id || !busy;
                        let link = as_link(ui.add_enabled(enabled, egui::Link::new(&label)));
                        if link
                            .on_disabled_hover_text(
                                "Profilwechsel nach Abschluss der laufenden Aufgabe möglich.",
                            )
                            .clicked()
                        {
                            open = Some((p.profile, p.key.to_owned()));
                        }
                        if r.kind == Kind::FollowUp && p.profile == self.id {
                            ui.push_id((p.profile, p.key), |ui| {
                                for (name, change) in [
                                    ("Erledigt", Action::Complete),
                                    ("Auf morgen", Action::Tomorrow),
                                ] {
                                    let btn = ui.small_button(name);
                                    ui.ctx().accesskit_node_builder(btn.id, |node| {
                                        node.set_label(format!("{name} · {label}"));
                                    });
                                    if btn.clicked() {
                                        action = Some((p.key.to_owned(), change));
                                    }
                                }
                            });
                        }
                    });
                }
            });
        if let Some((key, change)) = action {
            self.change_task(&key, change, today)?;
            ui.ctx().request_repaint();
        }
        let Some((id, key)) = open else {
            return Ok(false);
        };
        if id != self.id {
            self.save_all()?;
            self.switch(id)?;
        }
        ensure!(
            self.w.entries.contains_key(&key),
            "Stelle nicht mehr vorhanden. Bitte die Übersicht erneut öffnen."
        );
        self.open_page(Page::Applications);
        self.filter = Filter::default();
        self.select(Some(key));
        Ok(true)
    }
}
