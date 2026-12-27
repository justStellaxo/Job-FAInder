//! The active profile stays live. Other profiles are read once when the profile
//! changes, never during a redraw. Dates are compared with the current local day.
use super::*;
use crate::store::Reminder;
use chrono::{Days, Local, NaiveDate};

const PER_PAGE: usize = 5;

pub(super) struct State {
    others: Vec<Reminder>,
    unavailable: bool,
    pub(super) show_others: bool,
    page: usize,
}

impl State {
    pub(super) fn load(db: &Store, id: i64, profiles: usize) -> Self {
        let others = if profiles > 1 {
            db.other_reminders(id)
        } else {
            Ok(Vec::new())
        };
        Self {
            unavailable: others.is_err(),
            others: others.unwrap_or_default(),
            show_others: true,
            page: 0,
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

struct Due<'a> {
    day: NaiveDate,
    time: &'a str,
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
                time: follow_up.trim(),
                what,
                posting: self,
            });
        }
        if matches!(self.status, "Absage" | "Zurückgezogen") {
            return;
        }
        let week = today..=today + Days::new(7);
        for a in appointments {
            let time = a.time.trim();
            if let Some(day) = time
                .get(..10)
                .and_then(details::date)
                .filter(|d| week.contains(d))
            {
                let what = match a.title.trim() {
                    "" => "Termin",
                    title => title,
                };
                out.push(Due {
                    day,
                    time,
                    what,
                    posting: self,
                });
            }
        }
    }
}

impl App {
    /// Opening a reminder can switch profiles. Stop drawing the old page afterwards.
    pub(super) fn due(&mut self, ui: &mut Ui) -> Result<bool> {
        let today = Local::now().date_naive();
        let mut due = Vec::new();
        for (key, e) in &self.w.entries {
            if e.follow_up.is_empty() && e.appointments.is_empty() {
                continue;
            }
            let groups = self.w.groups();
            let group = groups.get(key);
            let lead = group.and_then(|g| self.w.leading(g)).unwrap_or(key);
            // Appointments belong to the individual posting, even for a shared follow-up.
            let tracker = group.and_then(|g| self.w.tracking(g)).unwrap_or(key);
            let follow_up = if tracker == key {
                e.follow_up.as_str()
            } else {
                ""
            };
            Posting {
                profile: self.id,
                name: &self.w.profile.name,
                key,
                title: &e.job.title,
                company: &e.job.company,
                status: &self.w.entries[lead].status,
            }
            .collect(&mut due, today, follow_up, &e.next_task, &e.appointments);
        }
        let busy = self.busy();
        let state = &mut self.reminders;
        if state.unavailable {
            ui.colored_label(Color32::DARK_RED, "Weitere Profile konnten nicht auf Termine geprüft werden. Bitte die Profile einzeln öffnen.");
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
            .collect(&mut due, today, &r.follow_up, &r.next_task, &r.appointments);
        }
        if due.len() > local && !state.show_others {
            if ui
                .button("Wiedervorlagen und Termine anderer Profile anzeigen")
                .clicked()
            {
                state.show_others = true;
            } else {
                due.truncate(local);
            }
        }
        if due.is_empty() {
            state.page = 0;
            return Ok(false);
        }
        due.sort_by_key(|r| (r.day, r.time, r.posting.profile, r.posting.key));
        let pages = due.len().div_ceil(PER_PAGE);
        state.page = state.page.min(pages - 1);
        let mut open = None;
        egui::Frame::group(ui.style())
            .fill(Color32::WHITE)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.strong(format!("Fällige Wiedervorlagen und Termine: {}", due.len()));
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
                    let label = format!(
                        "{} · {} · Profil „{}“ · {} · {} · {}",
                        r.time, r.what, p.name, p.title, p.company, p.status
                    );
                    let enabled = p.profile == self.id || !busy;
                    let link = as_link(ui.add_enabled(enabled, egui::Link::new(label)));
                    if link
                        .on_disabled_hover_text(
                            "Profilwechsel nach Abschluss der laufenden Aufgabe möglich.",
                        )
                        .clicked()
                    {
                        open = Some((p.profile, p.key.to_owned()));
                    }
                }
            });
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
        self.page = Page::Applications;
        self.filter = Filter::default();
        self.select(Some(key));
        Ok(true)
    }
}
