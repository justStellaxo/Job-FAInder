mod apply;
mod assist;
mod data;
mod details;
mod filter;
mod history;
#[cfg(test)]
mod load;
mod report;
mod results;
mod resume;
mod schedule;
mod search_page;
mod settings;
#[cfg(test)]
mod tests;

use crate::{
    ai, browser, cv,
    model::*,
    search::{Event, Request},
    sources,
    store::Store,
};
use anyhow::{Result, anyhow, ensure};
use eframe::egui::{self, Color32, Key, Modifiers, RichText, Ui, accesskit};
use filter::Filter;
use std::{
    collections::BTreeSet,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
    },
    time::Duration,
};

const ACCENT: Color32 = Color32::from_rgb(16, 106, 91);
const NAVY: Color32 = Color32::from_rgb(20, 42, 58);
const UNDO_KEY: &str = if cfg!(target_os = "macos") {
    "⌘Z"
} else {
    "Strg+Z"
};

pub fn style(ctx: &egui::Context) {
    let mut v = egui::Visuals::light();
    v.panel_fill = Color32::from_rgb(244, 247, 248);
    v.override_text_color = Some(NAVY);
    v.selection.bg_fill = Color32::from_rgb(180, 227, 217);
    v.widgets.inactive.bg_fill = Color32::from_rgb(224, 233, 236);
    v.hyperlink_color = ACCENT;
    // Without an outline white text fields disappear on the light panel.
    v.widgets.inactive.bg_stroke = egui::Stroke::new(1_f32, Color32::from_rgb(110, 128, 138));
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(10., 9.);
        s.spacing.button_padding = egui::vec2(11., 7.);
        s.spacing.interact_size.y = 29.;
        for font in s.text_styles.values_mut() {
            font.size += 2.;
        }
    });
}

fn primary(ui: &mut Ui, label: &str) -> bool {
    ui.add(egui::Button::new(RichText::new(label).strong().color(Color32::WHITE)).fill(ACCENT))
        .clicked()
}

fn field(ui: &mut Ui, name: &str, value: &mut String) -> bool {
    let label = ui.label(name).id;
    ui.add(egui::TextEdit::singleline(value).desired_width(f32::INFINITY))
        .labelled_by(label)
        .changed()
}

fn text_area(ui: &mut Ui, name: &str, value: &mut String, rows: usize) -> bool {
    let label = ui.label(name).id;
    ui.add(
        egui::TextEdit::multiline(value)
            .desired_rows(rows)
            .desired_width(f32::INFINITY),
    )
    .labelled_by(label)
    .changed()
}

/// egui exposes neither the name nor the value of a combo box without a visible label.
fn describe_combo(combo: &egui::Response, name: &str, value: &str) {
    combo.ctx.accesskit_node_builder(combo.id, |node| {
        node.set_label(name);
        node.set_value(value);
    });
}

/// egui reports a link with selectable text as plain text.
fn as_link(link: egui::Response) -> egui::Response {
    link.ctx
        .accesskit_node_builder(link.id, |node| node.set_role(accesskit::Role::Link));
    link
}

fn announce(label: &egui::Response, live: accesskit::Live) {
    label
        .ctx
        .accesskit_node_builder(label.id, |node| node.set_live(live));
}

fn typing(ctx: &egui::Context) -> bool {
    ctx.memory(|m| m.focused())
        .is_some_and(|id| egui::TextEdit::load_state(ctx, id).is_some())
}

/// A held key must not decide on several jobs, text input always wins.
fn shortcut(ctx: &egui::Context, modifiers: Modifiers, key: Key) -> bool {
    !typing(ctx)
        && ctx.input(|i| {
            i.events.iter().any(|event| {
                matches!(event, egui::Event::Key { key: k, pressed: true, repeat: false, modifiers: m, .. }
                    if *k == key && m.matches_exact(modifiers))
            })
        })
}

/// egui does not scroll to a control reached by keyboard.
fn reveal_focus(ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let state = ui.id().with("focus");
    let seen = ui.data(|d| d.get_temp::<Option<egui::Id>>(state).flatten());
    let focus = ctx.memory(|m| m.focused());
    let pointer = ui.input(|i| i.pointer.any_down() || i.pointer.any_released());
    if focus != seen
        && !pointer
        && let Some(r) = focus.and_then(|id| ctx.read_response(id))
        && !r.interact_rect.contains_rect(r.rect)
        && ui.min_rect().contains(r.rect.center())
    {
        ui.scroll_to_rect(r.rect.expand(8.), None);
    }
    ui.data_mut(|d| d.insert_temp(state, focus));
}

fn page_keys(ui: &mut Ui) {
    if !typing(ui.ctx()) {
        let step = 0.8 * ui.clip_rect().height();
        for (key, y) in [(Key::PageDown, -step), (Key::PageUp, step)] {
            if ui.input(|i| i.key_pressed(key)) {
                ui.scroll_with_delta(egui::vec2(0., y));
            }
        }
    }
}

fn focus_ring(ctx: &egui::Context) {
    if let Some(r) = ctx
        .memory(|m| m.focused())
        .and_then(|id| ctx.read_response(id))
        && r.interact_rect.is_positive()
    {
        ctx.layer_painter(r.layer_id).rect_stroke(
            r.interact_rect.expand(2.),
            4.,
            egui::Stroke::new(2_f32, NAVY),
            egui::StrokeKind::Outside,
        );
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Page {
    Search,
    Results,
    Applications,
    Resume,
    History,
    Settings,
}

const PAGES: &[(Page, &str)] = &[
    (Page::Search, "Suche"),
    (Page::Results, "Treffer"),
    (Page::Applications, "Bewerbungen"),
    (Page::Resume, "Lebenslauf"),
    (Page::History, "Verlauf"),
    (Page::Settings, "Einstellungen"),
];

pub(super) struct App {
    pub(super) feeds: Option<PathBuf>,
    db: Store,
    profiles: Vec<(i64, String)>,
    id: i64,
    w: Workspace,
    page: Page,
    new_name: String,
    board: String,
    manual: Job,
    cv_skills: Option<Vec<String>>,
    comparison: Option<Comparison>,
    platform: String,
    local_url: String,
    selected: Option<String>,
    filter: Filter,
    view: results::View,
    pending: Option<Receiver<Event>>,
    cancel: Arc<AtomicBool>,
    run: Option<Run>,
    status: String,
    error: String,
    model: String,
    token: String,
    include_cv: bool,
    answer: String,
    contact: browser::Contact,
    approved: bool,
    confirm_delete: bool,
    undo: Option<Undo>,
    /// Stage chosen for an application already sent, waiting for confirmation.
    correction: Option<String>,
    unsaved: BTreeSet<String>,
    close_unsaved: bool,
    focus_details: bool,
    data: data::Data,
    finder: search_page::State,
    apply: apply::State,
    assist: assist::State,
    report: report::State,
    schedule: schedule::State,
    smoke: bool,
    frames: u32,
}

struct Undo {
    key: String,
    status: String,
    notes: String,
}

struct Comparison {
    matched: Vec<String>,
    missing: Vec<String>,
    evidence: Vec<String>,
}

impl App {
    pub(super) fn new(db: Store, smoke: bool) -> Result<Self> {
        let profiles = db.profiles()?;
        let id = profiles.first().map_or(0, |p| p.0);
        let w = if id == 0 {
            Workspace::default()
        } else {
            db.load(id)?
        };
        Ok(Self {
            feeds: None,
            db,
            profiles,
            id,
            w,
            page: Page::Search,
            new_name: String::new(),
            board: String::new(),
            manual: Job::default(),
            cv_skills: None,
            comparison: None,
            platform: sources::BOARDS[0].into(),
            local_url: String::new(),
            selected: None,
            filter: Filter::default(),
            view: Default::default(),
            pending: None,
            cancel: Arc::default(),
            run: None,
            status: String::new(),
            error: String::new(),
            model: "gpt-6.2-sol".into(),
            token: String::new(),
            include_cv: false,
            answer: String::new(),
            contact: Default::default(),
            approved: false,
            confirm_delete: false,
            undo: None,
            correction: None,
            unsaved: BTreeSet::new(),
            close_unsaved: false,
            focus_details: false,
            data: Default::default(),
            finder: Default::default(),
            apply: Default::default(),
            assist: Default::default(),
            report: Default::default(),
            schedule: Default::default(),
            smoke,
            frames: 0,
        })
    }

    fn switch(&mut self, id: i64) -> Result<()> {
        let w = if id == 0 {
            Workspace::default()
        } else {
            self.db.load(id)?
        };
        self.profiles = self.db.profiles()?;
        if self.profiles.iter().any(|p| p.0 == self.id) {
            self.save_entries()?;
        }
        self.w = w;
        self.id = id;
        self.filter = Filter::default();
        self.view = Default::default();
        self.select(None);
        self.page = Page::Search;
        self.confirm_delete = false;
        self.status.clear();
        self.new_name.clear();
        self.undo = None;
        self.unsaved.clear();
        self.cv_skills = None;
        self.contact = Default::default();
        Ok(())
    }

    fn select(&mut self, key: Option<String>) {
        self.comparison = None;
        self.correction = None;
        self.focus_details = key.is_some();
        self.selected = key;
        self.answer.clear();
        self.include_cv = false;
        self.approved = false;
    }

    fn save(&mut self, key: &str) -> Result<()> {
        if let Some(e) = self.w.entries.get(key)
            && let Err(err) = self.db.save_entry(self.id, key, e)
        {
            self.unsaved.insert(key.into());
            self.close_unsaved = false;
            return Err(anyhow!("Änderung noch nicht gespeichert: {err}"));
        }
        self.unsaved.remove(key);
        Ok(())
    }

    fn save_all(&mut self) -> Result<()> {
        if self.id != 0 {
            self.db.save_profile(self.id, &self.w.profile)?;
        }
        self.save_entries()
    }

    fn save_entries(&mut self) -> Result<()> {
        for key in self.unsaved.clone() {
            self.save(&key)?;
        }
        Ok(())
    }

    fn create(&mut self) -> Result<()> {
        self.save_all()?;
        let id = self.db.create(&Profile {
            name: self.new_name.trim().into(),
            ..Default::default()
        })?;
        self.switch(id)
    }

    fn launch(&mut self, label: &str, f: impl FnOnce() -> Event + Send + 'static) {
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        self.status = label.into();
        self.error.clear();
        self.answer.clear();
        std::thread::spawn(move || {
            let _ = tx.send(f());
        });
    }

    fn search(&mut self, sources: Vec<Source>) -> Result<()> {
        ensure!(
            !sources.is_empty(),
            "Mindestens eine Quelle auswählen oder Demo starten."
        );
        let p = &self.w.profile;
        ensure!(
            !p.query.trim().is_empty() || sources[0].name == "Demo",
            "Bitte Suchbegriff eintragen."
        );
        self.db.save_profile(self.id, p)?;
        let adzuna = self.finder.access();
        let request = Request {
            sources,
            query: p.query.clone(),
            region: p.region.clone(),
            local_url: self.local_url.clone(),
            feeds: self.feeds.clone(),
            employers: p.employers.clone(),
            adzuna,
        };
        self.run = Some(Run {
            time: chrono::Local::now().format("%d.%m.%Y %H:%M").to_string(),
            query: format!("{} · {}", p.query, p.region),
            ..Default::default()
        });
        self.error.clear();
        self.select(None);
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        self.cancel = Arc::default();
        let cancel = self.cancel.clone();
        std::thread::spawn(move || request.execute(tx, cancel));
        Ok(())
    }

    fn receive(&mut self) -> Result<()> {
        while let Some(rx) = &self.pending {
            let event = match rx.try_recv() {
                Ok(e) => e,
                Err(mpsc::TryRecvError::Empty) => break,
                Err(_) => {
                    self.pending = None;
                    self.status.clear();
                    if self.run.is_some() {
                        Event::Finished(true)
                    } else {
                        anyhow::bail!("Vorgang unerwartet beendet.")
                    }
                }
            };
            match event {
                Event::Progress(name) => self.status = format!("Suche bei {name} …"),
                Event::Batch(source, result, time) => {
                    let run = self.run.as_mut().unwrap();
                    let (log, complete) = match result {
                        Ok(mut batch) => {
                            let jobs = std::mem::take(&mut batch.jobs);
                            let count = jobs.len();
                            let before = run.keys.len();
                            for job in jobs {
                                if let Some(k) = self.w.add(job, Some(source.clone())) {
                                    run.keys.push(k);
                                }
                            }
                            let accepted = run.keys.len() - before;
                            (
                                batch.report(accepted, count - accepted, time),
                                batch.error.is_none(),
                            )
                        }
                        Err(err) => (format!("Fehler: {err}"), false),
                    };
                    run.logs.push(format!("{}: {log}", source.label()));
                    if complete {
                        run.ok.push(source);
                    } else {
                        run.failed.push(source);
                    }
                }
                Event::Finished(cancelled) => {
                    self.pending = None;
                    let mut run = self.run.take().unwrap();
                    run.keys.sort();
                    run.keys.dedup();
                    if cancelled {
                        run.logs.push("Suche abgebrochen".into());
                    }
                    self.db.save_run(self.id, &self.w, &run)?;
                    let short = run.logs.iter().filter(|s| s.contains("gekürzt")).count();
                    self.status = format!(
                        "{} Treffer · {} Quellenfehler · {short} gekürzt{}",
                        run.keys.len(),
                        run.failed.len(),
                        if cancelled { " · abgebrochen" } else { "" }
                    );
                    self.page = if run.keys.is_empty() {
                        Page::History
                    } else {
                        Page::Results
                    };
                    self.w.runs.insert(0, run);
                    self.filter = Filter {
                        run: Some(0),
                        ..Default::default()
                    };
                }
                Event::Done(apply) => {
                    self.pending = None;
                    self.status.clear();
                    apply(self)?;
                }
                Event::Message(result) => {
                    self.pending = None;
                    self.status.clear();
                    self.answer = result?;
                }
                Event::Resume(result) => {
                    self.pending = None;
                    self.status.clear();
                    let text = result?;
                    ensure!(!text.trim().is_empty(), "Keine lesbare Textebene.");
                    self.w.profile.cv = text;
                    self.cv_skills = None;
                    self.db.save_profile(self.id, &self.w.profile)?;
                    self.status = "Lebenslauf importiert".into();
                }
                Event::Research(result) => {
                    self.pending = None;
                    self.status.clear();
                    let refs = result?;
                    if let Some(key) = self.selected.clone() {
                        self.status = format!("{} Firmenquellen gefunden", refs.len());
                        self.w.entries.get_mut(&key).unwrap().research = refs;
                        self.save(&key)?;
                    }
                }
            }
        }
        Ok(())
    }

    fn navigation(&mut self, ui: &mut Ui, compact: bool) -> Result<()> {
        if !compact {
            ui.add_space(18.);
        }
        ui.label(RichText::new("JobFINDER").size(26.).strong().color(ACCENT));
        if !compact {
            ui.small("Persönlicher Arbeitsbereich");
            ui.add_space(10.);
        }
        if self.id != 0 {
            let mut id = self.id;
            let combo = egui::ComboBox::from_id_salt("profile")
                .width(ui.available_width())
                .selected_text(&self.w.profile.name)
                .show_ui(ui, |ui| {
                    for (i, name) in &self.profiles {
                        ui.selectable_value(&mut id, *i, name);
                    }
                    reveal_focus(ui);
                });
            describe_combo(&combo.response, "Suchprofil", &self.w.profile.name);
            if id != self.id {
                self.save_all()?;
                self.switch(id)?;
            }
        }
        ui.separator();
        if compact {
            ui.horizontal_wrapped(|ui| self.page_buttons(ui, 0.));
        } else {
            self.page_buttons(ui, ui.available_width());
            ui.add_space(12.);
        }
        ui.separator();
        ui.small(if self.token.is_empty() {
            "KI aus · lokale Regeln"
        } else {
            "KI auf Einzelanfrage"
        });
        ui.small("SQLite · lokal");
        ui.small(if cfg!(target_os = "macos") {
            "Schriftgröße: ⌘ mit +, − oder 0"
        } else {
            "Schriftgröße: Strg mit +, − oder 0"
        });
        Ok(())
    }

    fn page_buttons(&mut self, ui: &mut Ui, width: f32) {
        for &(page, label) in PAGES {
            let enabled = self.id != 0 || page == Page::Settings || page == Page::Search;
            let current = page == self.page;
            let mut button = egui::Button::new(label)
                .selected(current)
                .min_size([width, 36.].into());
            if current {
                button = button.stroke(egui::Stroke::new(2_f32, ACCENT));
            }
            let button = ui.add_enabled(enabled, button);
            ui.ctx().accesskit_node_builder(button.id, |node| {
                node.set_toggled(if current {
                    accesskit::Toggled::True
                } else {
                    accesskit::Toggled::False
                });
            });
            if button.clicked() {
                if !current {
                    self.select(None);
                    self.confirm_delete = false;
                    if page == Page::Applications || page == Page::Results {
                        self.filter = Filter::default();
                    }
                }
                self.page = page;
            }
        }
    }

    fn undo(&mut self) -> Result<()> {
        let Some(undo) = self.undo.take() else {
            self.status = "Keine Entscheidung zum Zurücknehmen. Eine versandte Bewerbung lässt sich hier nicht zurückholen.".into();
            return Ok(());
        };
        let Some(e) = self.w.entries.get_mut(&undo.key) else {
            return Ok(());
        };
        details::revert(e, undo.status, undo.notes)?;
        self.status = format!("Zurückgenommen: {} ist wieder „{}“", e.job.title, e.status);
        if !matches!(self.page, Page::Results | Page::Applications) {
            self.page = Page::Results;
        }
        self.select(Some(undo.key.clone()));
        self.save(&undo.key)
    }

    fn due(&mut self, ui: &mut Ui) {
        let today = chrono::Local::now().date_naive();
        let mut due: Vec<_> = self
            .w
            .entries
            .iter()
            .filter(|(_, e)| e.status != "Ignoriert")
            .filter_map(|(k, e)| {
                let date = details::date(&e.follow_up).filter(|d| *d <= today)?;
                Some((date, k, e))
            })
            .collect();
        if due.is_empty() {
            return;
        }
        due.sort_by_key(|(date, ..)| *date);
        let mut open = None;
        egui::Frame::group(ui.style())
            .fill(Color32::WHITE)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.strong(format!("Fällige Wiedervorlagen: {}", due.len()));
                for (date, key, e) in due.iter().take(5) {
                    let text = format!(
                        "{date} · {} · {} · {}",
                        e.job.title, e.job.company, e.status
                    );
                    if as_link(ui.link(text)).clicked() {
                        open = Some((*key).clone());
                    }
                }
                if due.len() > 5 {
                    ui.label("Weitere stehen unter Bewerbungen, nach Datum sortiert.");
                }
            });
        if open.is_some() {
            self.page = Page::Applications;
            self.filter = Filter::default();
            self.select(open);
        }
    }

    fn content(&mut self, ui: &mut Ui) -> Result<()> {
        if self.id == 0 && self.page != Page::Settings {
            ui.heading("Erstes Suchprofil einrichten");
            ui.label("Ein Profil trennt Treffer, Bewerbungen und Lebenslauf. Du kannst weitere Profile in den Einstellungen anlegen.");
            field(ui, "Profilname", &mut self.new_name);
            if primary(ui, "Profil anlegen") {
                self.create()?;
            }
            if ui.button("Vorhandene SQLite-Daten importieren").clicked() {
                self.page = Page::Settings;
            }
            return Ok(());
        }
        if let Some(key) = self.selected.clone() {
            return self.details(ui, &key);
        }
        if self.page == Page::Search {
            self.due(ui);
        }
        match self.page {
            Page::Search => self.search_page(ui),
            Page::Results | Page::Applications => self.results(ui),
            Page::History => self.history(ui),
            Page::Resume => self.resume(ui),
            Page::Settings => self.settings(ui),
        }
    }

    fn render(&mut self, ctx: &egui::Context) {
        if let Err(e) = self.receive() {
            self.error = e.to_string();
        }
        let busy = self.pending.is_some();
        if busy {
            ctx.request_repaint_after(Duration::from_millis(100));
        } else if shortcut(ctx, Modifiers::COMMAND, Key::Z)
            && let Err(err) = self.undo()
        {
            self.error = err.to_string();
        }
        let compact = ctx.screen_rect().width() < 640.;
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                if busy {
                    ui.spinner();
                }
                if self.error.is_empty() {
                    let label = ui.label(if self.status.is_empty() {
                        "Bereit"
                    } else {
                        &self.status
                    });
                    announce(&label, accesskit::Live::Polite);
                } else {
                    let label =
                        ui.colored_label(Color32::DARK_RED, format!("Fehler: {}", self.error));
                    announce(&label, accesskit::Live::Assertive);
                    if ui.button("Schließen").clicked() {
                        self.error.clear();
                    }
                }
                if self.run.is_some() && ui.button("Nach dieser Seite abbrechen").clicked() {
                    self.cancel.store(true, Ordering::Relaxed);
                }
                let mut result = Ok(());
                if !busy && !self.unsaved.is_empty() {
                    ui.strong(format!(
                        "Nicht gespeicherte Stellen: {}",
                        self.unsaved.len()
                    ));
                    if ui.button("Erneut speichern").clicked() {
                        self.error.clear();
                        result = self.save_all();
                    }
                }
                if let Some(undo) = self.undo.as_ref().filter(|_| !busy)
                    && let Some(e) = self.w.entries.get(&undo.key)
                {
                    let title: String = e.job.title.chars().take(40).collect();
                    if ui
                        .button(format!("Rückgängig: {title} → {}", undo.status))
                        .on_hover_text(UNDO_KEY)
                        .clicked()
                    {
                        result = self.undo();
                    }
                }
                if let Err(err) = result {
                    self.error = err.to_string();
                }
            });
        });
        if !compact {
            egui::SidePanel::left("nav")
                .exact_width(205.)
                .resizable(false)
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        if let Err(err) = ui
                            .add_enabled_ui(!busy, |ui| self.navigation(ui, false))
                            .inner
                        {
                            self.error = err.to_string();
                        }
                        reveal_focus(ui);
                    });
                });
        }
        egui::CentralPanel::default().show(ctx, |ui| {
            let id = (self.page, self.selected.clone(), self.filter.page, self.id);
            egui::ScrollArea::vertical().id_salt(id).show(ui, |ui| {
                let margin = if compact { 8. } else { 18. };
                egui::Frame::NONE.inner_margin(margin).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let result = ui
                        .add_enabled_ui(!busy, |ui| {
                            if compact {
                                self.navigation(ui, true)?;
                                ui.separator();
                            }
                            self.content(ui)
                        })
                        .inner;
                    if let Err(err) = result {
                        self.error = err.to_string();
                    }
                });
                reveal_focus(ui);
                page_keys(ui);
            });
        });
        focus_ring(ctx);
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.render(ctx);
        if ctx.input(|i| i.viewport().close_requested())
            && !self.unsaved.is_empty()
            && !self.close_unsaved
            && let Err(err) = self.save_all()
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.error = format!("{err} · Erneutes Schließen verwirft die Änderung.");
            self.close_unsaved = true;
        }
        if self.smoke {
            self.frames += 1;
            if self.frames >= 3 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            ctx.request_repaint();
        }
    }
}
