mod details;
mod pages;
#[cfg(test)]
mod tests;

use crate::{
    ai, browser, cv,
    model::*,
    search::{Event, Request},
    sources,
    store::Store,
};
use anyhow::{Result, ensure};
use eframe::egui::{self, Color32, RichText, Ui};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
    },
    time::Duration,
};

const ACCENT: Color32 = Color32::from_rgb(16, 106, 91);
const NAVY: Color32 = Color32::from_rgb(20, 42, 58);

pub fn style(ctx: &egui::Context) {
    let mut v = egui::Visuals::light();
    v.panel_fill = Color32::from_rgb(244, 247, 248);
    v.override_text_color = Some(NAVY);
    v.selection.bg_fill = Color32::from_rgb(180, 227, 217);
    v.widgets.inactive.bg_fill = Color32::from_rgb(224, 233, 236);
    v.hyperlink_color = ACCENT;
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
    ui.label(name);
    ui.add(egui::TextEdit::singleline(value).desired_width(f32::INFINITY))
        .changed()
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

#[derive(Default)]
struct Filter {
    text: String,
    stage: String,
    remote: bool,
    run: Option<usize>,
    page: usize,
    source: String,
    contract: String,
    language: String,
    newest: bool,
    with_salary: bool,
    since: String,
}

impl Filter {
    fn includes(&self, job: &Job) -> bool {
        let d = &job.details;
        (!self.remote || job.remote)
            && (!self.with_salary || !d.salary.is_empty())
            && (self.since.is_empty() || d.published >= self.since)
            && (self.source.is_empty() || job.source.eq_ignore_ascii_case(&self.source))
            && (self.language.is_empty()
                || d.language
                    .to_lowercase()
                    .contains(&self.language.to_lowercase()))
            && (self.contract.is_empty()
                || d.contract
                    .to_lowercase()
                    .contains(&self.contract.to_lowercase()))
            && (self.text.is_empty()
                || job
                    .text()
                    .to_lowercase()
                    .contains(&self.text.to_lowercase()))
    }
}

pub(super) struct App {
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
    smoke: bool,
    frames: u32,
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
        self.w = w;
        self.id = id;
        self.filter = Filter::default();
        self.select(None);
        self.page = Page::Search;
        self.confirm_delete = false;
        self.status.clear();
        self.new_name.clear();
        self.manual = Job::default();
        self.cv_skills = None;
        self.contact = Default::default();
        Ok(())
    }

    fn select(&mut self, key: Option<String>) {
        self.comparison = None;
        self.selected = key;
        self.answer.clear();
        self.include_cv = false;
        self.approved = false;
    }

    fn create(&mut self) -> Result<()> {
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
        let request = Request {
            sources,
            query: p.query.clone(),
            region: p.region.clone(),
            local_url: self.local_url.clone(),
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
                Event::Batch(source, result) => {
                    let run = self.run.as_mut().unwrap();
                    match result {
                        Ok(jobs) => {
                            let n = jobs.len();
                            for job in jobs {
                                if let Some(k) = self.w.add(job, Some(source.clone())) {
                                    run.keys.push(k);
                                }
                            }
                            run.logs.push(format!("{}: {n} geladen", source.label()));
                        }
                        Err(err) => {
                            run.logs.push(format!("{}: {err}", source.label()));
                            run.failed.push(source);
                        }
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
                    self.status = format!(
                        "{} Treffer · {} Quellenfehler{}",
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
                    if let Some(key) = &self.selected {
                        let entry = self.w.entries.get_mut(key).unwrap();
                        self.status = format!("{} Firmenquellen gefunden", refs.len());
                        entry.research = refs;
                        self.db.save_entry(self.id, key, entry)?;
                    }
                }
            }
        }
        Ok(())
    }

    fn navigation(&mut self, ui: &mut Ui) -> Result<()> {
        ui.add_space(18.);
        ui.label(RichText::new("JobFINDER").size(26.).strong().color(ACCENT));
        ui.small("Persönlicher Arbeitsbereich");
        ui.add_space(10.);
        if self.id != 0 {
            let mut id = self.id;
            egui::ComboBox::from_id_salt("profile")
                .width(ui.available_width())
                .selected_text(&self.w.profile.name)
                .show_ui(ui, |ui| {
                    for (i, name) in &self.profiles {
                        ui.selectable_value(&mut id, *i, name);
                    }
                });
            if id != self.id {
                self.switch(id)?;
            }
        }
        ui.separator();
        for &(page, label) in PAGES {
            let enabled = self.id != 0 || page == Page::Settings || page == Page::Search;
            if ui
                .add_enabled(
                    enabled,
                    egui::Button::new(label)
                        .selected(page == self.page)
                        .min_size([ui.available_width(), 36.].into()),
                )
                .clicked()
            {
                if self.page != page {
                    self.select(None);
                    self.confirm_delete = false;
                    if page == Page::Applications || page == Page::Results {
                        self.filter = Filter::default();
                    }
                }
                self.page = page;
            }
        }
        ui.add_space(12.);
        ui.separator();
        ui.small(if self.token.is_empty() {
            "KI aus · lokale Regeln"
        } else {
            "KI auf Einzelanfrage"
        });
        ui.small("SQLite · lokal");
        Ok(())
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
        }
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                if busy {
                    ui.spinner();
                }
                if self.error.is_empty() {
                    ui.label(if self.status.is_empty() {
                        "Bereit"
                    } else {
                        &self.status
                    });
                } else {
                    ui.colored_label(Color32::DARK_RED, &self.error);
                    if ui.button("Schließen").clicked() {
                        self.error.clear();
                    }
                }
                if self.run.is_some() && ui.button("Nach dieser Quelle abbrechen").clicked() {
                    self.cancel.store(true, Ordering::Relaxed);
                }
            });
        });
        egui::SidePanel::left("nav")
            .exact_width(205.)
            .resizable(false)
            .show(ctx, |ui| {
                if let Err(err) = ui.add_enabled_ui(!busy, |ui| self.navigation(ui)).inner {
                    self.error = err.to_string();
                }
            });
        egui::CentralPanel::default().show(ctx, |ui| {
            let id = (self.page, self.selected.clone(), self.filter.page, self.id);
            egui::ScrollArea::vertical().id_salt(id).show(ui, |ui| {
                egui::Frame::NONE.inner_margin(18.).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if let Err(err) = ui.add_enabled_ui(!busy, |ui| self.content(ui)).inner {
                        self.error = err.to_string();
                    }
                });
            });
        });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.render(ctx);
        if self.smoke {
            self.frames += 1;
            if self.frames >= 3 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            ctx.request_repaint();
        }
    }
}
