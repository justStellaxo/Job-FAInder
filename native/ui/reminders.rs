//! The active profile stays live. Other profiles are read once when the profile
//! changes, never during a redraw. Dates are compared with the current local day.
use super::*;
use crate::store::Reminder;
use chrono::{Days, Local, NaiveDate, NaiveTime};

pub(super) fn has_due(w: &Workspace, today: NaiveDate) -> bool {
    let mut rows = Vec::new();
    for item in w.reminder_entries() {
        let e = item.entry;
        Posting::local(0, w, item.key, item.status).collect(
            &mut rows,
            Window {
                today,
                agenda: false,
            },
            item.follow_up,
            &e.next_task,
            &e.appointments,
            item.deadline,
        );
        if rows.iter().any(|r| r.day.is_some_and(|day| day <= today)) {
            return true;
        }
    }
    false
}

const PER_PAGE: usize = 5;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Category {
    #[default]
    All,
    Tasks,
    Appointments,
    Deadlines,
}

/// A single posting can have several appointments. The same posting key can
/// also belong to a different profile. Never use the page number as identity.
#[derive(Clone)]
pub(super) struct Anchor {
    profile: i64,
    key: String,
    kind: Kind,
    position: usize,
}

impl Anchor {
    fn matches(&self, row: &Due<'_>) -> bool {
        if row.posting.profile != self.profile || row.posting.key != self.key {
            return false;
        }
        match (self.kind, row.kind) {
            // Moving an appointment or deleting a different one may change
            // both its time and position. Prefer its durable calendar ID.
            (Kind::Appointment(_, _, before), Kind::Appointment(_, _, after)) => before == after,
            (
                Kind::FollowUp | Kind::Undated | Kind::Invalid,
                Kind::FollowUp | Kind::Undated | Kind::Invalid,
            ) => true,
            (Kind::Deadline, Kind::Deadline) => true,
            _ => false,
        }
    }
}

#[derive(Clone)]
pub(super) struct Origin {
    profile: i64,
    page: Page,
    row: Anchor,
}

pub(super) struct State {
    others: Vec<Reminder>,
    unavailable: bool,
    pub(super) show_others: bool,
    pub(super) agenda: bool,
    pub(super) origin: Option<Origin>,
    category: Category,
    agenda_page: usize,
    search_page: usize,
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
            agenda: false,
            origin: None,
            category: Category::All,
            agenda_page: 0,
            search_page: 0,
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

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Kind {
    Appointment(NaiveTime, usize, u64),
    Deadline,
    FollowUp,
    Undated,
    Invalid,
}

#[derive(Clone, Copy)]
enum Action {
    Complete,
    Tomorrow,
}

struct Due<'a> {
    day: Option<NaiveDate>,
    kind: Kind,
    what: &'a str,
    posting: Posting<'a>,
}

/// Search announces due items at startup. The agenda covers the active
/// profile's entire planning horizon, independently of the list filters.
#[derive(Clone, Copy)]
struct Window {
    today: NaiveDate,
    agenda: bool,
}

impl<'a> Posting<'a> {
    fn local(profile: i64, w: &'a Workspace, key: &'a str, status: &'a str) -> Self {
        let (job, board) = w.task_posting(key);
        Self {
            profile,
            name: &w.profile.name,
            key,
            title: &job.title,
            company: job.reminder_employer(board),
            status,
        }
    }

    fn collect(
        self,
        out: &mut Vec<Due<'a>>,
        window: Window,
        follow_up: &'a str,
        task: &'a str,
        appointments: &'a [Appointment],
        deadline: Option<NaiveDate>,
    ) {
        if self.status == "Ignoriert" {
            return;
        }
        let today = window.today;
        if !follow_up.is_empty() {
            let day = details::date(follow_up);
            let what = match task.trim() {
                "" => tr!("Follow-up", "Wiedervorlage"),
                task => task,
            };
            if window.agenda || day.is_some_and(|d| d <= today) {
                out.push(Due {
                    day,
                    kind: if day.is_some() {
                        Kind::FollowUp
                    } else {
                        Kind::Invalid
                    },
                    what,
                    posting: self,
                });
            }
        }
        if matches!(self.status, "Absage" | "Zurückgezogen") {
            return;
        }
        let end = if window.agenda {
            NaiveDate::MAX
        } else {
            today + Days::new(7)
        };
        let horizon = today..=end;
        if let Some(day) = deadline.filter(|d| horizon.contains(d)) {
            out.push(Due {
                day: Some(day),
                kind: Kind::Deadline,
                what: tr!("Deadline in listing", "Bewerbungsfrist laut Anzeige"),
                posting: self,
            });
        }
        for (index, a) in appointments.iter().enumerate() {
            if let Some(start) = a.starts_at().filter(|t| horizon.contains(&t.date())) {
                let what = match a.title.trim() {
                    "" => tr!("Appointment", "Termin"),
                    title => title,
                };
                out.push(Due {
                    day: Some(start.date()),
                    kind: Kind::Appointment(start.time(), index, a.calendar_id(self.key, index)),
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
            "" => tr!("Follow-up", "Wiedervorlage"),
            text => text,
        };
        let prior = if entry.follow_up.is_empty() {
            task.to_owned()
        } else {
            format!("{} · {task}", entry.follow_up)
        };
        let calendar = entry.follow_up_uid.is_some();
        let message = match action {
            Action::Complete => {
                details::log(
                    &mut entry,
                    tr_format!("Done · {prior}", "Erledigt · {prior}"),
                );
                entry.next_task.clear();
                entry.follow_up.clear();
                entry.follow_up_uid = None;
                tr!(
                    "Task completed and saved to history",
                    "Aufgabe erledigt und im Verlauf gespeichert"
                )
            }
            Action::Tomorrow => {
                let day = today + Days::new(1);
                details::log(
                    &mut entry,
                    tr_format!("Moved to {day} · {prior}", "Auf {day} verschoben · {prior}"),
                );
                entry.follow_up = day.to_string();
                tr!(
                    "Follow-up moved to tomorrow",
                    "Wiedervorlage auf morgen verschoben"
                )
            }
        };
        entry.follow_up_revision = entry.follow_up_revision.saturating_add(1);
        self.db.save_entry(self.id, key, &entry)?;
        self.w.entries.insert(key.to_owned(), entry);
        self.unsaved.remove(key);
        self.view.basis = None;
        self.saved(message);
        if calendar {
            self.status.push_str(tr!(
                " · Update your external calendar if needed",
                " · Externen Kalender bei Bedarf selbst aktualisieren"
            ));
        }
        Ok(())
    }

    pub(super) fn selected_appointment(&self) -> Option<u64> {
        let row = &self.reminders.origin.as_ref()?.row;
        let Kind::Appointment(_, _, uid) = row.kind else {
            return None;
        };
        if row.profile != self.id || self.selected.as_ref() != Some(&row.key) {
            return None;
        }
        self.w
            .entries
            .get(&row.key)?
            .appointments
            .iter()
            .enumerate()
            .any(|(index, a)| a.calendar_id(&row.key, index) == uid)
            .then_some(uid)
    }

    pub(super) fn reminder_back_label(&self) -> Option<String> {
        let origin = self.reminders.origin.as_ref()?;
        if origin.page == Page::Applications {
            return Some(tr!("← Tasks and appointments", "← Zu Aufgaben und Terminen").into());
        }
        let profile = self.profiles.iter().find(|(id, _)| *id == origin.profile);
        Some(match profile {
            Some((id, name)) if *id != self.id => tr_format!(
                "← Search · Profile “{name}”",
                "← Zur Suche · Profil „{name}“"
            ),
            _ => tr!("← Back to search", "← Zur Suche").into(),
        })
    }

    pub(super) fn return_to_reminder(&mut self) -> Result<()> {
        // Keep the route available if switching or saving fails.
        let Some(origin) = self.reminders.origin.clone() else {
            return Ok(());
        };
        if origin.profile != self.id {
            self.settled()?;
            self.save_all()?;
            self.switch(origin.profile)?;
        }
        self.open_page(origin.page);
        self.reminders.agenda = origin.page == Page::Applications;
        self.focus_content = Some(PageFocus::Reminder(origin.row));
        Ok(())
    }

    pub(super) fn agenda(&mut self, ui: &mut Ui) -> Result<()> {
        ui.spacing_mut().item_spacing = egui::vec2(10., 6.);
        if ui
            .button(tr!("← Back to applications", "← Zu Bewerbungen"))
            .clicked()
        {
            self.reminders.agenda = false;
            self.focus_content = Some(PageFocus::AgendaButton);
            return Ok(());
        }
        ui.horizontal_wrapped(|ui| {
            design::title(ui, tr!("Tasks and appointments", "Aufgaben und Termine"));
            design::inline_hint(
                ui,
                tr_format!(
                    "Profile “{}” · Ignores list filters",
                    "Profil „{}“ · unabhängig von den Listenfiltern",
                    self.w.profile.name
                ),
            );
        });
        design::surface(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (category, label) in [
                    (Category::All, tr!("All", "Alle")),
                    (Category::Tasks, tr!("Tasks", "Aufgaben")),
                    (Category::Appointments, tr!("Appointments", "Termine")),
                    (Category::Deadlines, tr!("Deadlines", "Fristen")),
                ] {
                    if ui
                        .selectable_value(&mut self.reminders.category, category, label)
                        .changed()
                    {
                        self.reminders.agenda_page = 0;
                    }
                }
            });
            self.due(ui)
        })?;
        Ok(())
    }

    /// Opening a reminder can switch profiles. Stop drawing the old page afterwards.
    pub(super) fn due(&mut self, ui: &mut Ui) -> Result<bool> {
        let today = Local::now().date_naive();
        let agenda = self.reminders.agenda;
        let window = Window { today, agenda };
        let mut due = Vec::new();
        // Refresh the date even if the app stays idle with scheduled searches off.
        ui.ctx().request_repaint_after(Duration::from_secs(60));
        for item in self.w.reminder_entries() {
            let e = item.entry;
            Posting::local(self.id, &self.w, item.key, item.status).collect(
                &mut due,
                window,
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
            state.search_page = 0;
            state.agenda_page = 0;
        }
        if agenda {
            // Undated tasks aren't part of the startup reminder projection.
            // Don't resurrect a peer's task superseded by a shared edit.
            for (key, e) in &self.w.entries {
                if e.follow_up.is_empty()
                    && !e.next_task.trim().is_empty()
                    && self.w.task_visible(key)
                {
                    let status = self.w.task_status(key);
                    if status != "Ignoriert" {
                        due.push(Due {
                            day: None,
                            kind: Kind::Undated,
                            what: e.next_task.trim(),
                            posting: Posting::local(self.id, &self.w, key, status),
                        });
                    }
                }
            }
            due.retain(|r| match state.category {
                Category::All => true,
                Category::Tasks => matches!(r.kind, Kind::FollowUp | Kind::Undated | Kind::Invalid),
                Category::Appointments => matches!(r.kind, Kind::Appointment(..)),
                Category::Deadlines => r.kind == Kind::Deadline,
            });
        } else if other_profiles(
            ui,
            &state.others,
            state.unavailable,
            state.show_others,
            &mut due,
            window,
        ) {
            state.show_others = true;
        }
        let page = if agenda {
            &mut state.agenda_page
        } else {
            &mut state.search_page
        };
        if due.is_empty() {
            *page = 0;
            if agenda {
                ui.separator();
                design::section(
                    ui,
                    match state.category {
                        Category::All => tr!(
                            "No open tasks, appointments or deadlines",
                            "Keine offenen Aufgaben, Termine oder Fristen"
                        ),
                        Category::Tasks => tr!("No open tasks", "Keine offenen Aufgaben"),
                        Category::Appointments => {
                            tr!("No upcoming appointments", "Keine anstehenden Termine")
                        }
                        Category::Deadlines => tr!(
                            "No upcoming application deadlines",
                            "Keine anstehenden Bewerbungsfristen"
                        ),
                    },
                );
                design::explanation(
                    ui,
                    tr!(
                        "Add tasks and appointments under “Notes and appointments”. Deadlines come from open jobs marked “Saved” or “In progress”.",
                        "Unter „Notizen und Termine“ kannst du Aufgaben und Termine ergänzen. Fristen stammen aus offenen Anzeigen mit dem Status „Merkliste“ oder „In Arbeit“."
                    ),
                );
            }
            return Ok(false);
        }
        // Today's appointments and closing dates precede even a long backlog.
        due.sort_by_key(|r| {
            (
                r.day != Some(today),
                r.day.is_none(),
                r.day,
                r.kind,
                r.posting.profile,
                r.posting.key,
            )
        });
        let mut focus = match &self.focus_content {
            Some(PageFocus::Reminder(old)) => Some(
                due.iter()
                    .position(|r| old.matches(r))
                    .unwrap_or_else(|| old.position.min(due.len() - 1)),
            ),
            _ => None,
        };
        if let Some(position) = focus {
            *page = position / PER_PAGE;
        }
        let pages = due.len().div_ceil(PER_PAGE);
        *page = (*page).min(pages - 1);
        let mut selected = None;
        let mut rows = |ui: &mut Ui| {
            ui.spacing_mut().item_spacing.y = 5.;
            if !agenda {
                let title = if due.iter().any(|r| r.kind == Kind::Deadline) {
                    tr!(
                        "Tasks, appointments and deadlines",
                        "Aufgaben, Termine und Bewerbungsfristen"
                    )
                } else {
                    tr!(
                        "Follow-ups and appointments due",
                        "Fällige Wiedervorlagen und Termine"
                    )
                };
                design::section(ui, format!("{title}: {}", due.len()));
                if pages > 1 {
                    let profiles = due.iter().map(|r| r.posting.name).collect::<BTreeSet<_>>();
                    if profiles.len() > 1 {
                        design::hint(
                            ui,
                            tr_format!(
                                "Profiles with tasks or appointments: {}",
                                "Profile mit Aufgaben oder Terminen: {}",
                                profiles.into_iter().collect::<Vec<_>>().join(", ")
                            ),
                        );
                    }
                }
            }
            if pages > 1 {
                let before = *page;
                ui.horizontal_wrapped(|ui| {
                    ui.label(tr_format!(
                        "Page {} of {pages}",
                        "Seite {} von {pages}",
                        *page + 1
                    ));
                    if *page > 0
                        && ui
                            .button(tr!(
                                "Previous appointments and tasks",
                                "Vorherige Termine und Aufgaben"
                            ))
                            .clicked()
                    {
                        *page -= 1;
                    }
                    if *page + 1 < pages
                        && ui
                            .button(tr!(
                                "More appointments and tasks",
                                "Weitere Termine und Aufgaben"
                            ))
                            .clicked()
                    {
                        *page += 1;
                    }
                });
                if before != *page {
                    focus = Some(*page * PER_PAGE);
                }
            }
            for (index, r) in due.iter().enumerate().skip(*page * PER_PAGE).take(PER_PAGE) {
                ui.separator();
                let entry = agenda.then(|| &self.w.entries[r.posting.key]);
                let restore = focus == Some(index);
                if restore && (r.posting.profile == self.id || !busy) {
                    self.focus_content = None;
                }
                if let Some(action) = r.draw(ui, self.id, busy, today, entry, restore) {
                    let anchor = Anchor {
                        profile: r.posting.profile,
                        key: r.posting.key.into(),
                        kind: r.kind,
                        position: index,
                    };
                    selected = Some((anchor, action));
                }
            }
        };
        // The agenda already shares a surface with its category switches.
        // On the search page only allocate one when reminders are present.
        if agenda {
            rows(ui);
        } else {
            design::surface(ui, rows);
        }
        let Some((row, action)) = selected else {
            return Ok(false);
        };
        if let RowAction::Change(change) = action {
            self.change_task(&row.key, change, today)?;
            self.focus_content = Some(PageFocus::Reminder(row));
            ui.ctx().request_repaint();
            return Ok(false);
        }
        let origin = Origin {
            profile: self.id,
            page: self.page,
            row,
        };
        if origin.row.profile != self.id {
            self.save_all()?;
            self.switch(origin.row.profile)?;
        }
        ensure!(
            self.w.entries.contains_key(&origin.row.key),
            tr!(
                "Job no longer available. Reopen the overview.",
                "Stelle nicht mehr vorhanden. Bitte die Übersicht erneut öffnen."
            )
        );
        self.open_page(Page::Applications);
        self.select(Some(origin.row.key.clone()));
        self.reminders.origin = Some(origin);
        Ok(true)
    }
}

fn collect_other<'a>(r: &'a Reminder, out: &mut Vec<Due<'a>>, window: Window) {
    Posting {
        profile: r.profile,
        name: &r.name,
        key: &r.key,
        title: &r.title,
        company: &r.company,
        status: &r.status,
    }
    .collect(
        out,
        window,
        &r.follow_up,
        &r.next_task,
        &r.appointments,
        r.deadline,
    );
}

impl State {
    pub(super) fn other_due(&self, id: i64, today: NaiveDate) -> bool {
        let mut rows = Vec::new();
        for r in self.others.iter().filter(|r| r.profile == id) {
            collect_other(
                r,
                &mut rows,
                Window {
                    today,
                    agenda: false,
                },
            );
        }
        rows.iter().any(|r| r.day.is_some_and(|day| day <= today))
    }
}

fn other_profiles<'a>(
    ui: &mut Ui,
    others: &'a [Reminder],
    unavailable: bool,
    show_others: bool,
    due: &mut Vec<Due<'a>>,
    window: Window,
) -> bool {
    if unavailable {
        ui.colored_label(Color32::DARK_RED, tr!("Could not check other profiles for tasks, appointments and deadlines. Open each profile individually.", "Weitere Profile konnten nicht auf Aufgaben, Termine und Fristen geprüft werden. Bitte die Profile einzeln öffnen."));
    }
    let local = due.len();
    for r in others {
        collect_other(r, due, window);
    }
    if due.len() > local && !show_others {
        let label = if due[local..].iter().any(|r| r.kind == Kind::Deadline) {
            tr!(
                "Show tasks, appointments and deadlines in other profiles",
                "Aufgaben, Termine und Fristen anderer Profile anzeigen"
            )
        } else {
            tr!(
                "Show follow-ups and appointments in other profiles",
                "Wiedervorlagen und Termine anderer Profile anzeigen"
            )
        };
        if ui.button(label).clicked() {
            return true;
        }
        due.truncate(local);
    }
    false
}

enum RowAction {
    Open,
    Change(Action),
}

impl Due<'_> {
    fn draw(
        &self,
        ui: &mut Ui,
        current: i64,
        busy: bool,
        today: NaiveDate,
        entry: Option<&Entry>,
        restore: bool,
    ) -> Option<RowAction> {
        let p = self.posting;
        let local = p.profile == current;
        let enabled = local || !busy;
        let (text, label): (egui::WidgetText, String) = if let Some(entry) = entry {
            self.agenda_label(ui, today, entry)
        } else {
            self.search_label(ui)
        };
        let mut action = None;
        ui.push_id((p.profile, p.key, self.kind), |ui| {
            ui.horizontal_wrapped(|ui| {
                let link = design::rich_link(ui, text, enabled);
                ui.ctx()
                    .accesskit_node_builder(link.id, |node| node.set_label(label.clone()));
                if restore && enabled {
                    link.request_focus();
                    link.scroll_to_me(None);
                }
                if link
                    .on_disabled_hover_text(tr!(
                        "You can switch profiles when the current task finishes.",
                        "Profilwechsel nach Abschluss der laufenden Aufgabe möglich."
                    ))
                    .clicked()
                {
                    action = Some(RowAction::Open);
                }
                if local && matches!(self.kind, Kind::FollowUp | Kind::Undated) {
                    for (name, change) in [
                        (tr!("Done", "Erledigt"), Action::Complete),
                        (tr!("Tomorrow", "Auf morgen"), Action::Tomorrow),
                    ] {
                        if matches!(change, Action::Tomorrow) && self.day.is_some_and(|d| d > today)
                        {
                            continue;
                        }
                        let btn = ui.small_button(name);
                        ui.ctx().accesskit_node_builder(btn.id, |node| {
                            node.set_label(format!("{name} · {label}"));
                        });
                        if btn.clicked() {
                            action = Some(RowAction::Change(change));
                        }
                    }
                }
            });
        });
        action
    }

    fn search_label(&self, ui: &Ui) -> (egui::WidgetText, String) {
        let p = self.posting;
        let day = self.day.expect("Startup reminders always have a date");
        let time = match self.kind {
            Kind::Appointment(time, ..) => format!("{day} {}", time.format("%H:%M")),
            _ => day.to_string(),
        };
        let mut text = egui::text::LayoutJob::default();
        text.append(
            &format!("{time} · {}", self.what),
            0.,
            egui::TextFormat::simple(design::weight(ui, 17.), ACCENT),
        );
        text.append(
            &tr_format!(
                " · Profile “{}” · {} · {} · {}",
                " · Profil „{}“ · {} · {} · {}",
                p.name,
                p.title,
                p.company,
                crate::language::label(p.status)
            ),
            0.,
            egui::TextFormat::simple(egui::FontId::proportional(15.), design::MUTED),
        );
        let label = text.text.clone();
        (text.into(), label)
    }

    fn agenda_label(
        &self,
        ui: &mut Ui,
        today: NaiveDate,
        entry: &Entry,
    ) -> (egui::WidgetText, String) {
        let p = self.posting;
        let date = self
            .day
            .map(|day| {
                let formatted = day.format("%d.%m.%Y");
                if day == today {
                    tr_format!("Today · {formatted}", "Heute · {formatted}")
                } else if day < today {
                    tr_format!("Overdue · {formatted}", "Überfällig · {formatted}")
                } else {
                    formatted.to_string()
                }
            })
            .unwrap_or_default();
        let when = match self.kind {
            Kind::Appointment(time, ..) => {
                tr_format!(
                    "Appointment · {date} at {}",
                    "Termin · {date} um {} Uhr",
                    time.format("%H:%M")
                )
            }
            Kind::Deadline => tr_format!("Deadline · {date}", "Frist · {date}"),
            Kind::FollowUp => tr_format!("Task · {date}", "Aufgabe · {date}"),
            Kind::Undated => tr!("Task · no date", "Aufgabe · ohne Datum").into(),
            Kind::Invalid => tr!("Task · check date", "Aufgabe · Datum prüfen").into(),
        };
        let tone = if self.kind == Kind::Invalid || self.day.is_some_and(|day| day < today) {
            design::Tone::Warning
        } else if self.day == Some(today) {
            design::Tone::Accent
        } else {
            design::Tone::Neutral
        };
        let status = if entry.job.source.is_empty() {
            crate::language::label(p.status).to_owned()
        } else {
            format!(
                "{} · {}",
                crate::language::label(p.status),
                crate::language::label(&entry.job.source)
            )
        };
        ui.horizontal_wrapped(|ui| {
            design::badge(ui, &when, tone);
            design::hint(ui, &status);
        });
        let title = match p.title.trim() {
            "" if entry.initiative => tr!("Speculative application", "Initiativbewerbung"),
            "" => tr!("Untitled job", "Stelle ohne Titel"),
            title => title,
        };
        let mut text = egui::text::LayoutJob::default();
        text.append(
            self.what,
            0.,
            egui::TextFormat::simple(design::weight(ui, 19.), ACCENT),
        );
        text.append(
            &format!(" · {title} · {}", p.company),
            0.,
            egui::TextFormat::simple(egui::FontId::proportional(17.), NAVY),
        );
        let label = format!("{} · {when} · {status}", text.text);
        (text.into(), label)
    }
}
