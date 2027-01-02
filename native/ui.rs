mod about;
mod adzuna;
mod apply;
mod assist;
mod automation;
mod data;
mod design;
use design::primary;
pub use design::style;
mod details;
mod employers;
mod filter;
mod history;
mod incoming;
#[cfg(test)]
mod load;
mod reminders;
mod report;
mod results;
mod resume;
mod schedule;
mod search_page;
mod settings;
#[cfg(test)]
mod tests;

use crate::{
    ai, browser, cv, documents,
    model::*,
    search::{Cancellation, Event, Request},
    sources,
    store::{Erase, Store},
};
use anyhow::{Result, anyhow, ensure};
use eframe::egui::{self, Color32, Key, Modifiers, RichText, Ui, accesskit};
use filter::Filter;
use std::{
    collections::BTreeSet,
    path::PathBuf,
    sync::{
        Arc,
        atomic::AtomicBool,
        mpsc::{self, Receiver},
    },
    time::Duration,
};

const ACCENT: Color32 = Color32::from_rgb(0, 96, 191);
const NAVY: Color32 = Color32::from_rgb(29, 29, 31);

fn counted(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// Keep bulk import errors short enough to identify the first failed files.
fn file_failures(messages: &[String]) -> String {
    let count = messages.len().min(3);
    let mut text = messages[..count].join(" · ");
    if messages.len() > count {
        text.push_str(&tr_format!(
            " · and {} more",
            " · und {} weitere",
            messages.len() - count
        ));
    }
    text
}

/// Keep credits with the listing, including snapshots saved for an application.
fn attribution(ui: &mut Ui, job: &Job, board: Option<&Source>) {
    if job.source == "Adzuna" {
        adzuna::attribution(ui, job, board);
    } else if sources::FEEDS.contains(&job.source.as_str()) && web_url(&job.url).is_some() {
        ui.horizontal_wrapped(|ui| {
            let label = match job.source.as_str() {
                "Euro Remote Talent" => "Jobs by Euro Remote Talent".into(),
                _ => tr_format!("Job at {}", "Stelle bei {}", job.source),
            };
            design::external(ui, &label, &job.url);
            if job.source == "Nomado24" {
                design::external(ui, "Powered by Nomado24", "https://www.nomado24.de");
            }
            if job.source == "Karriere.NRW" {
                design::external(
                    ui,
                    tr!("Dataset on Open.NRW", "Datensatz bei Open.NRW"),
                    sources::NRW_DATASET,
                );
                design::external(ui, "dl-de/by-2-0", sources::NRW_LICENSE);
            }
        });
        if job.source == "Karriere.NRW" {
            ui.small(sources::NRW_CREDIT);
        }
    }
}
const UNDO_KEY: &str = if cfg!(target_os = "macos") {
    "⌘Z"
} else {
    "Strg+Z"
};

fn field(ui: &mut Ui, name: &str, value: &mut String) -> bool {
    keyed_field(ui, name, name, value)
}

fn keyed_field(ui: &mut Ui, id: impl std::hash::Hash, name: &str, value: &mut String) -> bool {
    field_response(ui, id, name, value).changed()
}

fn field_response(
    ui: &mut Ui,
    id: impl std::hash::Hash,
    name: &str,
    value: &mut String,
) -> egui::Response {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 4.;
        let label = ui.label(design::bold(ui, name, 16.)).id;
        ui.add(
            egui::TextEdit::singleline(value)
                .id_salt(("field", id))
                .margin(egui::Margin::symmetric(10, 7))
                .desired_width(f32::INFINITY),
        )
        .labelled_by(label)
    })
    .inner
}

fn text_area(ui: &mut Ui, name: &str, value: &mut String, rows: usize) -> bool {
    text_area_output(ui, name, value, rows).response.changed()
}

fn text_area_output(
    ui: &mut Ui,
    name: &str,
    value: &mut String,
    rows: usize,
) -> egui::text_edit::TextEditOutput {
    let label = ui.label(name).id;
    let mut output = egui::TextEdit::multiline(value)
        .id_salt(("area", name))
        .margin(egui::Margin::same(9))
        .desired_rows(rows)
        .desired_width(f32::INFINITY)
        .show(ui);
    output.response = output.response.labelled_by(label);
    output
}

/// Keep both buttons in the same keyboard order throughout a list. When
/// the chosen direction runs out, focus should move to the first visible item.
fn page_controls(ui: &mut Ui, page: &mut usize, pages: usize, previous: &str, next: &str) -> bool {
    if pages <= 1 {
        return false;
    }
    ui.label(tr_format!(
        "Page {} of {pages}",
        "Seite {} von {pages}",
        *page + 1
    ));
    let back = ui.add_enabled(*page > 0, egui::Button::new(previous));
    let forward = ui.add_enabled(*page + 1 < pages, egui::Button::new(next));
    if back.clicked() {
        *page -= 1;
        *page == 0
    } else if forward.clicked() {
        *page += 1;
        *page + 1 == pages
    } else {
        false
    }
}

/// egui lays out a ComboBox in a nested row. Wrap before creating that
/// row, while its parent can still move the entire button to the next line.
fn row_combo(ui: &mut Ui, id: &str, value: &str) -> egui::ComboBox {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let text = ui.painter().layout_no_wrap(value.into(), font, NAVY);
    let s = ui.spacing();
    let width = (text.size().x + s.icon_width + s.icon_spacing + 2. * s.button_padding.x)
        .max(s.combo_width);
    let room = ui.available_size_before_wrap().x;
    if room < width.ceil() && room < ui.max_rect().width() {
        ui.end_row();
    }
    egui::ComboBox::from_id_salt(id).selected_text(value).wrap()
}

/// egui exposes neither the name nor the value of a combo box without a visible label.
fn describe_combo(combo: &egui::Response, name: &str, value: &str) {
    combo.ctx.accesskit_node_builder(combo.id, |node| {
        node.set_label(name);
        node.set_value(value);
        // The AT-SPI backend only exposes numeric values. Give Orca the
        // selection in a property it can announce when focus enters the box.
        #[cfg(target_os = "linux")]
        node.set_description(value);
    });
}

/// egui gives the scroll surface and its vertical bar separate keyboard stops.
fn describe_scroll(ctx: &egui::Context, area: egui::Id, label: &str) {
    for (id, role) in [
        (area.with("area"), accesskit::Role::ScrollView),
        (area.with(1_usize), accesskit::Role::ScrollBar),
    ] {
        if ctx.read_response(id).is_some() {
            ctx.accesskit_node_builder(id, |node| {
                node.set_role(role);
                node.set_label(label);
            });
        }
    }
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

/// Anything but further typing ends the wait for a pause, before it can act
/// on the text or lead away from it.
/// Whole passages are pasted or cut once, not letter by letter.
fn typing_interrupted(ctx: &egui::Context) -> bool {
    !typing(ctx)
        || ctx.input(|i| {
            !i.focused
                || i.viewport().close_requested()
                || i.events.iter().any(|event| {
                    matches!(
                        event,
                        egui::Event::PointerButton { .. }
                            | egui::Event::Touch { .. }
                            | egui::Event::Paste(_)
                            | egui::Event::Cut
                            | egui::Event::AccessKitActionRequest(_)
                            | egui::Event::WindowFocused(false)
                    )
                })
        })
}

fn pressed_once(ctx: &egui::Context, modifiers: Modifiers, key: Key) -> bool {
    ctx.input(|i| {
        i.events.iter().any(|event| {
            matches!(event, egui::Event::Key { key: k, pressed: true, repeat: false, modifiers: m, .. }
                if *k == key && m.matches_exact(modifiers))
        })
    })
}

/// A held key must not decide on several jobs, text input always wins.
fn shortcut(ctx: &egui::Context, modifiers: Modifiers, key: Key) -> bool {
    !typing(ctx) && pressed_once(ctx, modifiers, key)
}

enum PageFocus {
    First,
    Posting(String),
    Run(history::Origin),
    AgendaButton,
    Reminder(reminders::Anchor),
    Data(data::Anchor),
}

/// Use egui's actual Tab order. The first enabled control depends on the
/// profile and the current search. Skip navigation even in the compact layout.
fn focus_first(ui: &Ui, start: usize) -> Option<egui::Rect> {
    let layer = ui.layer_id();
    let first = ui.ctx().viewport(|v| {
        v.this_pass
            .widgets
            .get_layer(layer)
            .skip(start)
            .find(|w| w.enabled && w.sense.is_focusable() && w.sense.interactive())
            .copied()
    })?;
    ui.memory_mut(|m| m.request_focus(first.id));
    ui.scroll_to_rect(first.rect, None);
    Some(first.rect)
}

/// Reveal keyboard focus when it moves or a resize or zoom reflows the page.
/// Scrolling alone must still let the reader move away from the focused control.
fn reveal_focus(ui: &mut Ui) {
    reveal_page_focus(ui, 0);
}

// A page may have its own saved scroll offset even if the focused
// control and the window size are unchanged. Compare the page whose
// scroll area is actually being drawn, before any navigation inside it.
fn reveal_page_focus(ui: &mut Ui, page: usize) {
    let ctx = ui.ctx().clone();
    let state = ui.id().with("focus");
    let focus = ctx.memory(|m| m.focused());
    let current = (focus, ctx.screen_rect().size(), page);
    let previous = ui.data_mut(|d| std::mem::replace(d.get_temp_mut_or_default(state), current));
    let pointer = ui.input(|i| i.pointer.any_down() || i.pointer.any_released());
    if current != previous
        && !pointer
        && let Some(r) = focus.and_then(|id| ctx.read_response(id))
        && !r.interact_rect.contains_rect(r.rect)
        && ui.min_rect().contains(r.rect.center())
    {
        // The footer may wrap and reduce the viewport once more on the
        // following pass. Leave room on both sides when resizing.
        let align = (previous.0 == focus).then_some(egui::Align::Center);
        ui.scroll_to_rect(r.rect.expand(8.), align);
    }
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
    // Reading a Response processes pointer events again. A quick press and
    // release on a jump link could otherwise unfocus the destination here.
    if let Some(r) = ctx
        .memory(|m| m.focused())
        .and_then(|id| ctx.viewport(|v| v.this_pass.widgets.get(id).copied()))
        && r.interact_rect.is_positive()
    {
        ctx.layer_painter(r.layer_id).rect_stroke(
            r.interact_rect.expand(2.),
            9.,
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
    Report,
    Resume,
    History,
    Settings,
}

/// Strg or ⌘ and the position open a page.
const PAGE_KEYS: [Key; 7] = [
    Key::Num1,
    Key::Num2,
    Key::Num3,
    Key::Num4,
    Key::Num5,
    Key::Num6,
    Key::Num7,
];

const PAGES: &[(Page, &str)] = &[
    (Page::Search, "Suche"),
    (Page::Results, "Treffer"),
    (Page::Applications, "Bewerbungen"),
    (Page::Report, "Nachweis"),
    (Page::Resume, "Lebenslauf"),
    (Page::History, "Verlauf"),
    (Page::Settings, "Einstellungen"),
];

pub(super) struct App {
    language: crate::language::Preference,
    automation: automation::State,
    pub(super) feeds: Option<PathBuf>,
    /// Parent for modal file pickers, set only while rendering the current frame.
    dialog: rfd::FileDialog,
    db: Store,
    profiles: Vec<(i64, String)>,
    id: i64,
    w: Workspace,
    page: Page,
    new_name: String,
    board: String,
    manual: Job,
    profile_text: Option<Box<resume::Paste>>,
    /// Unsubmitted inputs belong to one profile and only to this session.
    parked: std::collections::BTreeMap<i64, Inputs>,
    /// Recognised skills with the passage that names them.
    cv_skills: Option<cv::SkillPassages>,
    comparison: Option<cv::Comparison>,
    platform: String,
    local_url: String,
    selected: Option<String>,
    filter: Filter,
    view: results::View,
    /// Result of the single task beside a search, described by `task`.
    pending: Option<Receiver<Event>>,
    task: Task,
    /// A worker can outlive its cancelled UI task. Names its provider, which
    /// may no longer be the selected one.
    ai_running: std::sync::Weak<&'static str>,
    #[cfg(test)]
    tailor_endpoint: String,
    /// Answer to a task whose job is no longer open.
    late: Option<(Option<String>, String)>,
    live: Option<Search>,
    /// A finished search should not interrupt an edit on the search page.
    run_notice: bool,
    /// Kept until it is saved, also after the search has ended.
    run: Option<Run>,
    status: String,
    error: String,
    model: String,
    token: String,
    glimmer: Option<ai::Glimmer>,
    include_cv: bool,
    answer: String,
    /// The last connection test belongs to Settings, never to the selected job.
    probe_result: String,
    glimmer_probe: bool,
    detail: details::State,
    erase: Erase,
    approved: bool,
    confirm_delete: bool,
    undo: Option<Undo>,
    /// Stage chosen for an application already sent, waiting for confirmation.
    correction: Option<details::Correction>,
    /// Failed saves, shown until they succeed. Text still being typed is in `typed`.
    unsaved: BTreeSet<String>,
    typed: Typed,
    /// Focus before drawing. A button may hand it to a text field.
    entered: Option<egui::Id>,
    /// AI answers that arrived but could not be written yet.
    unsaved_reports: apply::Reports,
    profile_unsaved: bool,
    /// Deletions and restores can reuse a numeric ID. Do not retain earlier text.
    forget_editors: bool,
    close_unsaved: bool,
    /// Asking whether to end running work and close.
    closing: bool,
    focus_details: bool,
    focus_content: Option<PageFocus>,
    data: data::Data,
    finder: search_page::State,
    apply: apply::State,
    assist: assist::State,
    report: report::State,
    schedule: schedule::State,
    reminders: reminders::State,
    history: history::State,
    about: about::State,
    smoke: bool,
    frames: u32,
}

#[derive(Default)]
struct Task {
    label: String,
    cancel: Arc<AtomicBool>,
    /// The job it was started for.
    key: Option<String>,
    /// Must run to its end, for example a form that may already be sent.
    firm: bool,
}

/// Seconds without a key before typed text is written.
const TYPING_PAUSE: f64 = 0.5;
/// Longest wait while the typing goes on.
const TYPING_LIMIT: f64 = 2.;

/// Text that is already in the workspace but not on the disk, because waiting
/// for the disk after every key slows down typing. Only names what to write:
/// a save always takes the current text, never an earlier copy.
#[derive(Default)]
struct Typed {
    entries: BTreeSet<String>,
    profile: bool,
    /// Time of the first and of the latest key since the last save.
    since: f64,
    last: f64,
    focus: Option<egui::Id>,
}

impl Typed {
    fn is_empty(&self) -> bool {
        self.entries.is_empty() && !self.profile
    }

    /// Seconds left until the text has to be written.
    fn left(&self, now: f64) -> f64 {
        (self.last + TYPING_PAUSE).min(self.since + TYPING_LIMIT) - now
    }
}

struct Search {
    events: Receiver<Event>,
    cancel: Arc<Cancellation>,
    batch: Option<incoming::Incoming>,
    /// Rules of this run. The user may edit the profile meanwhile.
    profile: Profile,
    /// Sources without an answer so far.
    open: Vec<Source>,
    label: String,
    /// A finished run leads to its results if the user is still here.
    from: Option<Page>,
}

struct Undo {
    key: String,
    opened: String,
    tracker: String,
    status: String,
    automatic_date: Option<String>,
    notes: String,
}

struct Inputs {
    profile_text: Option<Box<resume::Paste>>,
    manual: Job,
    board: String,
    platform: String,
    finder: search_page::State,
    table: Option<data::Table>,
}

impl App {
    pub(super) fn new(db: Store, smoke: bool) -> Result<Self> {
        let profiles = db.profiles()?;
        let last = db.last_profile(&profiles);
        let (id, w, error) = if last == 0 {
            (0, Workspace::default(), String::new())
        } else {
            match db.load(last) {
                Ok(w) => (last, w, String::new()),
                Err(_) => (0, Workspace::default(), tr!("Cannot read the last profile. Open another profile or choose a backup.", "Das zuletzt verwendete Profil ist nicht lesbar. Bitte ein anderes Profil öffnen oder eine Sicherung wählen.").into()),
            }
        };
        let reminders = reminders::State::load(&db, id, profiles.len());
        let schedule = schedule::State::load(&w);
        Ok(Self {
            language: crate::language::Preference::load(db.data_dir()),
            automation: automation::State::load(&db),
            feeds: None,
            dialog: Default::default(),
            db,
            profiles,
            id,
            w,
            page: Page::Search,
            new_name: String::new(),
            board: String::new(),
            manual: Job::default(),
            profile_text: None,
            parked: Default::default(),
            cv_skills: None,
            comparison: None,
            platform: sources::BOARDS[0].into(),
            local_url: String::new(),
            selected: None,
            filter: Filter::default(),
            view: Default::default(),
            pending: None,
            task: Default::default(),
            ai_running: Default::default(),
            #[cfg(test)]
            tailor_endpoint: String::new(),
            late: None,
            live: None,
            run_notice: false,
            run: None,
            status: String::new(),
            error,
            model: "gpt-6.2-sol".into(),
            token: String::new(),
            glimmer: None,
            include_cv: false,
            answer: String::new(),
            probe_result: String::new(),
            glimmer_probe: false,
            detail: Default::default(),
            erase: Default::default(),
            approved: false,
            confirm_delete: false,
            undo: None,
            correction: None,
            unsaved: BTreeSet::new(),
            typed: Default::default(),
            entered: None,
            unsaved_reports: Default::default(),
            profile_unsaved: false,
            forget_editors: false,
            close_unsaved: false,
            closing: false,
            focus_details: false,
            focus_content: None,
            data: Default::default(),
            finder: Default::default(),
            apply: Default::default(),
            assist: Default::default(),
            report: Default::default(),
            schedule,
            reminders,
            history: Default::default(),
            about: Default::default(),
            smoke,
            frames: 0,
        })
    }

    fn busy(&self) -> bool {
        self.pending.is_some() || self.run.is_some()
    }

    /// An existing workspace without an active profile is awaiting an explicit
    /// choice. The empty placeholder must never be treated as a saved profile.
    fn choosing_profile(&self) -> bool {
        self.id == 0 && !self.profiles.is_empty()
    }

    /// Results belong to the open profile, so it cannot be exchanged meanwhile.
    fn settled(&self) -> Result<()> {
        ensure!(
            !self.busy(),
            tr!(
                "Wait for the current search or task to finish, or cancel it.",
                "Während einer Suche oder Aufgabe nicht möglich. Erst abwarten oder abbrechen."
            )
        );
        Ok(())
    }

    /// Before steps that cannot be taken back if `launch` refuses.
    fn task_free(&self) -> Result<()> {
        ensure!(
            self.pending.is_none(),
            "{}",
            tr_format!(
                "“{}” is running. Wait or cancel it first.",
                "„{}“ läuft noch. Erst abwarten oder abbrechen.",
                self.task.label
            )
        );
        Ok(())
    }

    fn switch(&mut self, id: i64) -> Result<()> {
        self.settled()?;
        self.profiles = self.db.profiles()?;
        if self.profiles.iter().any(|p| p.0 == self.id) {
            if self.profile_unsaved || self.typed.profile {
                self.persist_profile()?;
            }
            self.save_entries()?;
        }
        let w = if id == 0 {
            Workspace::default()
        } else {
            self.db.load(id)?
        };
        let reminders = reminders::State::load(&self.db, id, self.profiles.len());
        self.install(id, w, reminders);
        Ok(())
    }

    fn switch_inputs(&mut self, id: i64) {
        let exists = |id| self.profiles.iter().any(|p| p.0 == id);
        self.parked.retain(|&id, _| exists(id));
        let park = exists(self.id) && self.current_input();
        let profile_text = self.profile_text.take();
        let finder = self.finder.replace_inputs(Default::default());
        if park {
            self.parked.insert(
                self.id,
                Inputs {
                    profile_text,
                    manual: std::mem::take(&mut self.manual),
                    board: std::mem::take(&mut self.board),
                    platform: std::mem::take(&mut self.platform),
                    finder,
                    table: self.data.table.take(),
                },
            );
        }
        // Never carry authorisations, a backup candidate or a result from another profile.
        self.data = Default::default();
        self.apply = Default::default();
        self.late = None;
        self.manual = Job::default();
        self.board.clear();
        self.platform = sources::BOARDS[0].into();
        if let Some(inputs) = self.parked.remove(&id) {
            self.profile_text = inputs.profile_text;
            self.manual = inputs.manual;
            self.finder.replace_inputs(inputs.finder);
            self.board = inputs.board;
            self.platform = inputs.platform;
            self.data.table = inputs.table;
        }
    }

    fn discard_inputs(&mut self) {
        self.forget_editors = true;
        self.parked.clear();
        self.unsaved_reports.clear();
        self.apply.leave_entry();
        self.profile_text = None;
        self.finder.replace_inputs(Default::default());
        self.manual = Job::default();
        self.board.clear();
        self.data.table = None;
    }

    /// The new workspace and its reminders may have been prepared on a worker.
    fn install(&mut self, id: i64, w: Workspace, reminders: reminders::State) {
        // Saved by the caller. It must never reach the new profile.
        self.typed = Typed::default();
        self.profile_unsaved = false;
        self.close_unsaved = false;
        self.switch_inputs(id);
        self.forget_editors = true;
        self.w = w;
        self.id = id;
        self.filter = Filter::default();
        self.view = Default::default();
        self.select(None);
        self.page = Page::Search;
        self.confirm_delete = false;
        self.status.clear();
        self.error.clear();
        self.new_name.clear();
        self.undo = None;
        self.unsaved.clear();
        self.unsaved_reports.clear();
        self.cv_skills = None;
        self.detail = Default::default();
        self.erase = Default::default();
        self.schedule = schedule::State::load(&self.w);
        self.reminders = reminders;
        if self.db.remember_profile(id).is_err() {
            self.error = tr!("Could not save your last opened profile. Check write permissions in the data folder.", "Zuletzt geöffnetes Profil konnte nicht gespeichert werden. Schreibrechte im Datenordner prüfen.").into();
        }
        self.run_notice = false;
        self.history = Default::default();
        self.report = Default::default();
    }

    fn select(&mut self, key: Option<String>) {
        self.finish_typing();
        self.view.cursor = None;
        self.detail.returning = None;
        self.detail.related = None;
        self.detail.request = None;
        self.report.leave_details();
        self.reminders.origin = None;
        self.apply.leave_entry();
        self.assist = self.assist.for_selection();
        self.detail.clear_link();
        self.comparison = None;
        self.correction = None;
        self.focus_details = key.is_some();
        self.focus_content = None;
        self.answer = self
            .late
            .take_if(|(owner, _)| *owner == key)
            .map(|(_, text)| text)
            .unwrap_or_default();
        self.selected = key;
        self.include_cv = false;
        self.approved = false;
    }

    /// Only explicit user actions can supersede an error. A scheduled search,
    /// an unrelated background result or a redraw must not dismiss it.
    fn saved(&mut self, message: &str) {
        if !self.profile_unsaved
            && self.unsaved.is_empty()
            && self.unsaved_reports.is_empty()
            && (self.run.is_none() || self.live.is_some())
        {
            self.error.clear();
        }
        message.clone_into(&mut self.status);
    }

    /// For text fields: write now, or once the typing pauses. Buttons and
    /// checkboxes sharing a form with text are saved at once.
    fn save_typing(&mut self, ctx: &egui::Context, key: Option<&str>) -> Result<()> {
        if typing_interrupted(ctx) || ctx.memory(|m| m.focused()) != self.entered {
            return match key {
                Some(key) => self.save(key),
                None => self.persist_profile(),
            };
        }
        let now = ctx.input(|i| i.time);
        if self.typed.is_empty() {
            self.typed.since = now;
        }
        self.typed.last = now;
        self.typed.focus = ctx.memory(|m| m.focused());
        match key {
            Some(key) => {
                self.typed.entries.insert(key.into());
            }
            None => self.typed.profile = true,
        }
        // An earlier success message would now claim too much. Anything that
        // goes on after it, such as what to check next, stays.
        let status = self.status.trim_end_matches('.');
        if status.ends_with("gespeichert") && !status.ends_with("nicht gespeichert") {
            self.status.clear();
        }
        Ok(())
    }

    /// Write typed text now. A failure is reported and kept for another try
    /// exactly like any other failed save.
    fn finish_typing(&mut self) {
        let typed = std::mem::take(&mut self.typed);
        if typed.profile
            && let Err(err) = self.persist_profile()
        {
            self.error = err.to_string();
        }
        for key in &typed.entries {
            if let Err(err) = self.save(key) {
                self.error = err.to_string();
            }
        }
    }

    /// Called before and after drawing: before, so that no action can work
    /// with an older state on the disk, and after for what the frame changed.
    fn check_typing(&mut self, ctx: &egui::Context) {
        if !self.typed.is_empty()
            && (typing_interrupted(ctx)
                || ctx.memory(|m| m.focused()) != self.typed.focus
                || self.typed.left(ctx.input(|i| i.time)) <= 0.)
        {
            self.finish_typing();
            // The status bar may already be drawn.
            ctx.request_repaint();
        }
    }

    fn save(&mut self, key: &str) -> Result<()> {
        self.typed.entries.remove(key);
        if let Some(e) = self.w.entries.get(key)
            && let Err(err) = self.db.save_entry(self.id, key, e)
        {
            self.unsaved.insert(key.into());
            self.close_unsaved = false;
            return Err(err.context(tr!("Change not saved. Check free space and write permissions, then save again.", "Änderung noch nicht gespeichert. Bitte freien Speicher und Schreibrechte prüfen und erneut speichern.")));
        }
        self.unsaved.remove(key);
        Ok(())
    }

    /// Only changes made directly to the live profile need a retry. Operations
    /// that prepare a new copy (such as CV replacement) roll back on failure.
    fn persist_profile(&mut self) -> Result<()> {
        self.typed.profile = false;
        if let Err(error) = self.db.save_profile(self.id, &self.w.profile) {
            self.profile_unsaved = true;
            self.close_unsaved = false;
            return Err(error);
        }
        if std::mem::take(&mut self.profile_unsaved) {
            self.error.clear();
            self.status = tr!("Profile saved", "Profil gespeichert").into();
        }
        Ok(())
    }

    fn save_all(&mut self) -> Result<()> {
        if self.id != 0 {
            self.persist_profile()?;
        }
        self.save_entries()?;
        if self.live.is_none() {
            self.save_run(None)?;
        }
        Ok(())
    }

    fn save_entries(&mut self) -> Result<()> {
        self.save_reports()?;
        self.unsaved.append(&mut self.typed.entries);
        if self.unsaved.is_empty() {
            return Ok(());
        }
        if let Err(err) = self.db.save_entries(self.id, &self.w, &self.unsaved) {
            self.close_unsaved = false;
            return Err(err.context(tr!("Change not saved. Check free space and write permissions, then save again.", "Änderung noch nicht gespeichert. Bitte freien Speicher und Schreibrechte prüfen und erneut speichern.")));
        }
        self.unsaved.clear();
        Ok(())
    }

    /// Scores follow the profile. Called where they are shown, so that typing stays fast.
    fn update_scores(&mut self) -> Result<()> {
        let rules = rules(&self.w.profile);
        if self.w.profile.ranked == rules {
            return Ok(());
        }
        self.w.profile.ranked = rules;
        self.view.basis = None;
        self.unsaved.extend(self.w.rerank());
        self.save_all()
    }

    fn create(&mut self) -> Result<()> {
        self.settled()?;
        self.save_all()?;
        let id = self.db.create(&Profile {
            name: self.new_name.trim().into(),
            ..Default::default()
        })?;
        self.switch(id)?;
        self.reminders.show_others = false;
        self.status = tr!("Profile created", "Profil angelegt").into();
        Ok(())
    }

    /// One task beside a search; the user can call it off, which drops its result.
    fn launch(&mut self, label: &str, f: impl FnOnce() -> Event + Send + 'static) {
        self.launch_cancellable(label, move |_| f());
    }

    fn launch_cancellable(
        &mut self,
        label: &str,
        f: impl FnOnce(&AtomicBool) -> Event + Send + 'static,
    ) {
        self.start_task(label, false, f);
    }

    fn ai_provider(&self) -> ai::Provider {
        match &self.glimmer {
            Some(local) => ai::Provider::Glimmer(local.clone()),
            None => ai::Provider::OpenAI {
                key: self.token.clone(),
                model: self.model.clone(),
            },
        }
    }

    fn ai_ready(&self) -> bool {
        match &self.glimmer {
            Some(local) => local.request_window().is_some_and(|left| !left.is_zero()),
            None => !self.token.trim().is_empty() && !self.model.trim().is_empty(),
        }
    }

    // Expiration belongs to the tested connection even if the user closed the
    // original view. Never invalidate a replacement connection or a web probe.
    fn check_glimmer_access<T>(&mut self, initial: &ai::Glimmer, result: &Result<T>) {
        if result
            .as_ref()
            .is_err_and(|e| e.is::<ai::glimmer::AccessRejected>())
            && let Some(local) = self.glimmer.as_mut()
            && local == initial
        {
            local.session = None;
            self.include_cv = false;
            if self.glimmer_probe {
                self.clear_probe();
            }
        }
    }

    fn launch_ai(&mut self, label: &str, f: impl FnOnce(&AtomicBool) -> Event + Send + 'static) {
        if let Some(provider) = self.ai_running.upgrade() {
            self.error = tr_format!(
                "Wait for the current {provider} request to finish before starting another.",
                "Eine {provider}-Anfrage läuft noch. Bitte vor einer weiteren Anfrage den Abschluss abwarten."
            );
            return;
        }
        let running = Arc::new(if self.glimmer.is_some() {
            "Glimmer"
        } else {
            "OpenAI"
        });
        self.ai_running = Arc::downgrade(&running);
        self.launch_cancellable(label, move |cancel| {
            // Hold the guard until the worker returns, even if its receiver is gone.
            let _guard = running;
            f(cancel)
        });
    }

    /// A cancelled request is gone from the status line but can still occupy
    /// the provider. Explain why the buttons for the next one are disabled.
    fn ai_winding_down(&self, ui: &mut Ui) {
        if self.pending.is_none()
            && let Some(provider) = self.ai_running.upgrade()
        {
            let hint = ui.small(tr_format!("Wait for the canceled {provider} request to finish before starting a new one.", "Die abgebrochene {provider}-Anfrage wird noch beendet. Danach ist hier eine neue Anfrage möglich."
            ));
            announce(&hint, accesskit::Live::Polite);
        }
    }

    /// Like `launch`, but the result must be seen.
    fn launch_firm(&mut self, label: &str, f: impl FnOnce() -> Event + Send + 'static) {
        self.start_task(label, true, move |_| f());
    }

    fn start_task(
        &mut self,
        label: &str,
        firm: bool,
        f: impl FnOnce(&AtomicBool) -> Event + Send + 'static,
    ) {
        if let Err(err) = self.task_free() {
            self.error = err.to_string();
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        let cancel = Arc::new(AtomicBool::new(false));
        self.task = Task {
            label: label.into(),
            cancel: cancel.clone(),
            key: self.selected.clone(),
            firm,
        };
        self.status.clear();
        self.error.clear();
        self.answer.clear();
        self.finish_typing();
        std::thread::spawn(move || {
            if !cancel.load(std::sync::atomic::Ordering::Relaxed) {
                let _ = tx.send(f(&cancel));
            }
        });
    }

    fn cancel_task(&mut self) {
        if self.pending.is_some() && !self.task.firm {
            self.task
                .cancel
                .store(true, std::sync::atomic::Ordering::Relaxed);
            self.pending = None;
        }
    }

    fn search(&mut self, sources: Vec<Source>) -> Result<()> {
        self.start_search(sources, false)
    }

    fn start_search(&mut self, sources: Vec<Source>, scheduled: bool) -> Result<()> {
        ensure!(
            self.live.is_none(),
            tr!(
                "A search is already running.",
                "Es läuft bereits eine Suche."
            )
        );
        ensure!(
            self.run.is_none(),
            tr!(
                "The latest search is unsaved. Select “Save again” first.",
                "Der letzte Suchlauf ist noch nicht gespeichert. Erst „Erneut speichern“ wählen."
            )
        );
        ensure!(
            !sources.is_empty(),
            tr!(
                "Select a source or start the demo.",
                "Mindestens eine Quelle auswählen oder Demo starten."
            )
        );
        let p = &self.w.profile;
        ensure!(
            p.has_query() || sources[0].name == "Demo",
            tr!("Enter a search term.", "Bitte Suchbegriff eintragen.")
        );
        self.persist_profile()?;
        let p = &self.w.profile;
        self.history.cancel_retry();
        let adzuna = if sources.iter().any(|s| s.name == "Adzuna") {
            self.finder.access().cloned()
        } else {
            None
        };
        let request = Request {
            sources: sources.clone(),
            query: p.query.clone(),
            region: p.region.clone(),
            local_url: self.local_url.clone(),
            feeds: self.feeds.clone(),
            employers: p.employers.clone(),
            adzuna,
        };
        self.run_notice = false;
        self.run = Some(Run {
            time: chrono::Local::now().format("%d.%m.%Y %H:%M").to_string(),
            query: format!("{} · {}", p.query, p.region),
            scheduled,
            ..Default::default()
        });
        let (tx, events) = mpsc::channel();
        let cancel = Arc::new(Cancellation::new(&sources));
        self.live = Some(Search {
            events,
            cancel: cancel.clone(),
            batch: None,
            profile: p.clone(),
            open: sources,
            label: tr!("Starting search…", "Suche startet …").into(),
            from: (!scheduled).then_some(self.page),
        });
        if !scheduled {
            self.status.clear();
            self.error.clear();
        }
        self.finish_typing();
        std::thread::spawn(move || request.execute(tx, cancel));
        Ok(())
    }

    fn receive(&mut self) -> Result<()> {
        let search = self.receive_search();
        while let Some(rx) = &self.pending {
            let event = match rx.try_recv() {
                Ok(event) => event,
                Err(mpsc::TryRecvError::Empty) => break,
                Err(_) => {
                    self.pending = None;
                    if self.data.transfer.take().is_some() {
                        // A worker terminated before handing the workspace back.
                        // Reload the committed state, never save a blank placeholder.
                        self.recover_transfer();
                    }
                    anyhow::bail!(tr!(
                        "The background task returned no response. Check your input and try again.",
                        "Die Hintergrundaufgabe hat keine Antwort geliefert. Bitte die Eingaben prüfen und den Vorgang wiederholen."
                    ))
                }
            };
            self.pending = None;
            self.status.clear();
            self.handle(event)?;
        }
        search
    }

    fn handle(&mut self, event: Event) -> Result<()> {
        match event {
            Event::Progress(name) => {
                if let Some(live) = &mut self.live {
                    live.label = tr_format!("Searching {name}…", "Suche bei {name} …");
                }
            }
            Event::Batch(source, result, time) => self.add_batch(source, result, time),
            Event::Finished(cancelled) => self.end_search(cancelled)?,
            Event::Done(apply) => {
                self.finish_typing();
                apply(self)?;
            }
            Event::Message(result) => {
                let key = self.task.key.take();
                let text = match result {
                    Err(error) if key.is_none() => {
                        // Glimmer already includes the recovery options in this error.
                        self.probe_result = tr_format!(
                            "Connection test failed. {error}",
                            "Verbindungstest fehlgeschlagen. {error}"
                        );
                        if !error.is::<ai::glimmer::AccessRejected>() {
                            self.probe_result.push_str(tr!(
                                " Check your details and retry the test.",
                                " Bitte die Angaben prüfen und den Test wiederholen."
                            ));
                        }
                        return Err(anyhow!(self.probe_result.clone()));
                    }
                    other => other?,
                };
                if key.is_none() {
                    if self.page != Page::Settings || self.selected.is_some() {
                        self.status.clone_from(&text);
                    }
                    self.probe_result = text;
                } else if self.selected == key {
                    self.answer = text;
                } else {
                    let title = key.as_ref().and_then(|k| self.w.entries.get(k));
                    self.status = title.map_or_else(
                        || text.clone(),
                        |e| {
                            tr_format!(
                                "Result available on the job: {}",
                                "Ergebnis liegt bei der Stelle bereit: {}",
                                e.job.title
                            )
                        },
                    );
                    self.late = Some((key, text));
                }
            }
            Event::Research(result) => {
                let refs = result?;
                if let Some(key) = self.task.key.take()
                    && let Some(e) = self.w.entries.get_mut(&key)
                {
                    self.status = tr_format!(
                        "{} company sources found",
                        "{} Firmenquellen gefunden",
                        refs.len()
                    );
                    e.research = refs;
                    self.save(&key)?;
                }
            }
        }
        Ok(())
    }

    fn end_search(&mut self, cancelled: bool) -> Result<()> {
        let (Some(mut live), Some(run)) = (self.live.take(), &mut self.run) else {
            return Ok(());
        };
        let cancelled = cancelled || live.cancel.all();
        if cancelled {
            live.cancel.stop_all();
            live.interrupt_batch(run);
        }
        for source in live.open {
            run.logs.push(tr_format!(
                "{}: Error: not queried",
                "{}: Fehler: nicht abgefragt",
                source.label()
            ));
            run.failed.push(source);
        }
        for keys in [&mut run.keys, &mut run.fresh] {
            keys.sort();
            keys.dedup();
        }
        run.fresh = self.w.fresh_groups(&run.fresh);
        if cancelled {
            run.logs.push("Suche abgebrochen".into());
        }
        let edited = rules(&live.profile) != rules(&self.w.profile);
        if run.scheduled {
            run.notice = Some(schedule::original(run, &self.w, &live.profile, edited));
        }
        if edited {
            self.w.profile.ranked = 0;
            self.persist_profile()?;
        }
        let from = live
            .from
            .filter(|page| *page != Page::Search || !(edited || self.unfinished_input()));
        self.save_run(from)
    }

    fn save_run(&mut self, from: Option<Page>) -> Result<()> {
        self.save_entries()?;
        let Some(run) = &mut self.run else {
            return Ok(());
        };
        // Keep the notice and its run together even after a failed save and retry.
        let mut schedule = self.schedule.clone();
        let update = if run.notice.is_some() {
            schedule.record(run.notice)
        } else {
            schedule.finished(run, &self.w)
        };
        run.unread = update.notify;
        run.notice = update.summary;
        self.db
            .save_run(self.id, None, run)
            .map_err(|err| err.context(tr!("Search not saved. Check free space and write permissions, then save again.", "Suchlauf noch nicht gespeichert. Bitte freien Speicher und Schreibrechte prüfen und erneut speichern.")))?;
        let short = run
            .logs
            .iter()
            .filter(|s| s.contains("gekürzt") || s.contains("shortened"))
            .count();
        self.status = tr_format!(
            "{} results · {} new · {} source errors · {short} shortened{}",
            "{} Treffer · {} neu · {} Quellenfehler · {short} gekürzt{}",
            self.w.represented(&run.keys).count(),
            run.fresh.len(),
            run.failed.len(),
            if run.logs.last().is_some_and(|s| s == "Suche abgebrochen") {
                tr!(" · canceled", " · abgebrochen")
            } else {
                ""
            }
        );
        let empty = run.keys.is_empty();
        self.run_notice = from.is_none() && !run.scheduled && self.page == Page::Search;
        // The open list and the notices count runs from the newest one.
        self.filter.run = self.filter.run.map(|n| n + 1);
        self.view.prepend_run();
        if let Some(index) = update.expired {
            self.w.runs[index].unread = false;
        }
        self.schedule = schedule;
        self.w.runs.extend(self.run.take());
        self.w.runs.rotate_right(1);
        // Do not navigate away automatically while a destructive choice
        // is on screen. Explicit navigation cancels it in open_page.
        if from == Some(self.page)
            && self.selected.is_none()
            && !self.confirm_delete
            && !self.data.confirmed
        {
            if empty {
                self.open_empty_run();
            } else {
                self.open_profile_results(Some(0));
            }
        }
        Ok(())
    }

    fn profile_chooser(&mut self, ui: &mut Ui) -> Result<()> {
        if self.id == 0 {
            return Ok(());
        }
        let mut id = self.id;
        let width = ui.available_width();
        let combo = ui
            .add_enabled_ui(!self.busy(), |ui| {
                ui.set_width(width);
                design::quiet_actions(ui);
                ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::WHITE;
                egui::ComboBox::from_id_salt("profile")
                    .width(width)
                    .selected_text(&self.w.profile.name)
                    .truncate()
                    .show_ui(ui, |ui| {
                        for (i, name) in &self.profiles {
                            ui.selectable_value(&mut id, *i, name);
                        }
                        reveal_focus(ui);
                    })
            })
            .inner;
        describe_combo(
            &combo.response,
            tr!("Search profile", "Suchprofil"),
            &self.w.profile.name,
        );
        if id != self.id {
            self.save_all()?;
            self.switch(id)?;
        }
        Ok(())
    }

    fn navigation(&mut self, ui: &mut Ui) -> Result<()> {
        ui.add_space(7.);
        design::brand(ui);
        ui.add_space(18.);
        if self.id != 0 {
            self.profile_chooser(ui)?;
            ui.add_space(10.);
        }
        ui.add_space(4.);
        self.page_buttons(ui, false);
        Ok(())
    }

    // At double zoom the first backup button must fit together with its warnings.
    fn settings_in_bar(&self, ctx: &egui::Context) -> bool {
        let screen = ctx.screen_rect();
        self.page == Page::Settings
            && !self.choosing_profile()
            && screen.width() < 760.
            && screen.height() < 390.
    }

    fn compact_bar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let menu = ui.menu_button(tr!("Menu", "Menü"), |ui| {
                // At twice the usual scale a single column would put Settings
                // below the screen. Keep the same targets and reading order.
                let screen = ui.ctx().screen_rect();
                let paired = screen.height() < 390. && screen.width() >= 396.;
                ui.set_width(if paired { 360. } else { 190. });
                let menu = egui::ScrollArea::vertical()
                    .max_height((screen.height() - 76.).max(40.))
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 4.;
                        if paired {
                            for i in (0..PAGES.len()).step_by(2) {
                                ui.columns(2, |cols| {
                                    self.page_button(&mut cols[0], i, true);
                                    if i + 1 < PAGES.len() {
                                        self.page_button(&mut cols[1], i + 1, true);
                                    }
                                });
                            }
                        } else {
                            self.page_buttons(ui, true);
                        }
                        reveal_focus(ui);
                    });
                describe_scroll(
                    ui.ctx(),
                    menu.id,
                    tr!("Page navigation", "Seitennavigation"),
                );
            });
            if self.focus_content.is_some() {
                menu.response.request_focus();
            }
            if self.settings_in_bar(ui.ctx()) {
                ui.heading(design::bold(ui, tr!("Settings", "Einstellungen"), 18.));
            }
            if self.id == 0 {
                design::brand(ui);
            } else if let Err(err) = self.profile_chooser(ui) {
                self.error = err.to_string();
            }
        });
    }

    fn page_enabled(&self, page: Page) -> bool {
        self.id != 0 || matches!(page, Page::Settings | Page::Search)
    }

    fn page_buttons(&mut self, ui: &mut Ui, popup: bool) {
        ui.spacing_mut().item_spacing.y = 4.;
        for i in 0..PAGES.len() {
            self.page_button(ui, i, popup);
        }
    }

    fn page_button(&mut self, ui: &mut Ui, i: usize, popup: bool) {
        const NEED_PROFILE: &str = "Zuerst unter „Suche“ ein Profil anlegen.";
        let (page, label) = PAGES[i];
        let label = crate::language::label(label);
        if page == Page::Settings && !popup {
            let bottom = ui.clip_rect().bottom();
            let gap = (bottom - ui.cursor().top() - 70.).max(12.);
            ui.add_space(gap);
        }
        let enabled = self.page_enabled(page);
        let current = page == self.page;
        let button = ui
            .add_enabled_ui(enabled, |ui| design::page_button(ui, page, label, current))
            .inner
            .on_disabled_hover_text(crate::language::label(NEED_PROFILE))
            .on_hover_text(format!(
                "{label}  ·  {}+{}",
                if cfg!(target_os = "macos") {
                    "⌘"
                } else {
                    tr!("Ctrl", "Strg")
                },
                i + 1
            ));
        if !enabled {
            ui.ctx().accesskit_node_builder(button.id, |node| {
                node.set_description(crate::language::label(NEED_PROFILE));
            });
        }
        if current && self.focus_content.is_some() {
            button.request_focus();
        }
        if button.clicked() {
            self.navigate(page, !button.clicked_by(egui::PointerButton::Primary));
            if popup {
                ui.close_menu();
            }
        }
    }

    fn navigate(&mut self, page: Page, keyboard: bool) {
        if self.page == Page::Results && page == Page::History && self.filter.origin.is_some() {
            self.return_to_run();
            return;
        }
        let target = keyboard.then(|| match &self.selected {
            Some(key) if page == self.page => PageFocus::Posting(self.list_return_key(key)),
            _ => PageFocus::First,
        });
        self.open_page(page);
        self.focus_content = target;
    }

    fn open_page(&mut self, page: Page) {
        self.reminders.agenda = false;
        if page != self.page {
            self.finder.cancel_comparison();
            self.history.cancel_retry();
            self.data.confirmed = false;
            self.run_notice = false;
            if self.page == Page::Resume {
                self.erase = Erase::default();
                self.apply.resume.cancel_confirmations();
            }
        }
        if page != self.page || self.selected.is_some() {
            self.select(None);
            self.confirm_delete = false;
            if page != self.page && matches!(page, Page::Applications | Page::Results) {
                self.open_list(page);
            }
        }
        self.page = page;
    }

    fn undo(&mut self) -> Result<()> {
        let Some(undo) = self.undo.take() else {
            self.status = tr!("No decision to undo. Submitted applications cannot be recalled here.", "Keine Entscheidung zum Zurücknehmen. Eine versandte Bewerbung lässt sich hier nicht zurückholen.").into();
            return Ok(());
        };
        let Some(e) = self.w.entries.get_mut(&undo.key) else {
            return Ok(());
        };
        details::revert(e, undo.status)?;
        if undo.automatic_date.as_ref() == Some(&e.applied_on) {
            e.applied_on.clear();
        }
        self.status = tr_format!(
            "Undone: {} is back to “{}”",
            "Zurückgenommen: {} ist wieder „{}“",
            e.job.title,
            crate::language::label(&e.status)
        );
        let group = self.w.group(&undo.key);
        if group.contains(&undo.tracker)
            && let Some(notes) = self.w.entries.get_mut(&undo.tracker)
        {
            details::restore_notes(notes, undo.notes);
            self.unsaved.insert(undo.tracker);
        }
        if !matches!(self.page, Page::Results | Page::Applications) {
            self.open_page(Page::Results);
        }
        let opened = if group.contains(&undo.opened) {
            undo.opened
        } else {
            undo.key.clone()
        };
        self.unsaved.insert(undo.key);
        self.detail.invalidate();
        self.view.basis = None;
        self.select(Some(opened));
        self.save_entries()
    }

    fn welcome(&mut self, ui: &mut Ui) -> Result<()> {
        let width = ui.available_width().min(496.);
        let offset = (ui.available_width() - width) / 2.;
        ui.add_space(((ui.clip_rect().height() - 510.) * 0.4).max(0.));
        ui.horizontal_top(|ui| {
            ui.add_space(offset);
            ui.vertical(|ui| {
                ui.set_width(width);
                self.first_profile(ui)
            })
            .inner
        })
        .inner
    }

    fn first_profile(&mut self, ui: &mut Ui) -> Result<()> {
        design::welcome_header(ui);
        ui.add_space(20.);
        let label = ui
            .label(design::bold(ui, tr!("Profile name", "Profilname"), 16.))
            .id;
        let name = ui
            .add(
                egui::TextEdit::singleline(&mut self.new_name)
                    .id_salt("first-profile")
                    .hint_text(
                        RichText::new(tr!(
                            "e.g. Entry-level jobs in Cologne",
                            "z. B. Berufseinstieg Köln"
                        ))
                        .color(design::MUTED),
                    )
                    .margin(egui::Margin::symmetric(12, 9))
                    .desired_width(f32::INFINITY),
            )
            .labelled_by(label);
        let create = ui
            .vertical_centered(|ui| {
                ui.add_space(6.);
                primary(ui, tr!("Create profile", "Profil anlegen"))
            })
            .inner;
        if create || (name.lost_focus() && pressed_once(ui.ctx(), Modifiers::NONE, Key::Enter)) {
            return self.create();
        }
        ui.add_space(if ui.clip_rect().height() >= 660. {
            30.
        } else {
            12.
        });
        ui.separator();
        ui.add_space(6.);
        ui.vertical_centered(|ui| {
            design::hint(
                ui,
                tr!(
                    "Already have a profile or backup?",
                    "Du hast bereits ein Profil oder eine Sicherung?"
                ),
            );
        });
        ui.horizontal_wrapped(|ui| -> Result<()> {
            design::quiet_actions(ui);
            ui.style_mut().override_text_style = Some(egui::TextStyle::Small);
            ui.visuals_mut().override_text_color = Some(ACCENT);
            ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
            ui.spacing_mut().button_padding.x = 10.;
            ui.spacing_mut().item_spacing.x = 8.;
            if !self.profile_text_button(ui) {
                self.choose_backup(ui)?;
                self.choose_legacy(ui)?;
            }
            Ok(())
        })
        .inner?;
        ui.vertical_centered(|ui| {
            design::hint(
                ui,
                tr!(
                    "Close the old version and choose a copy of its database.",
                    "Beende die alte Version und wähle eine Kopie ihrer Datenbank."
                ),
            );
        });
        ui.add_space(10.);
        self.language_switch(ui)
    }

    fn content(&mut self, ui: &mut Ui) -> Result<()> {
        if self.choosing_profile() {
            return self.recovery(ui);
        }
        if self.profile_text.is_some()
            && (self.id == 0 && self.page == Page::Search || self.page == Page::Resume)
        {
            return self.profile_text_page(ui);
        }
        if self.id == 0 && self.page != Page::Settings {
            return self.welcome(ui);
        }
        if self.page == Page::Applications && self.selected.is_none() && self.reminders.agenda {
            return self.agenda(ui);
        }
        if self.selected.is_some() || matches!(self.page, Page::Results | Page::Applications) {
            self.update_scores()?;
        }
        if let Some(key) = self.selected.clone() {
            return self.details(ui, &key);
        }
        match self.page {
            Page::Search => self.search_page(ui),
            Page::Results | Page::Applications => self.results(ui),
            Page::Report => self.report(ui),
            Page::History => self.history(ui),
            Page::Resume => self.resume(ui),
            Page::Settings => self.settings(ui),
        }
    }

    fn render(&mut self, ctx: &egui::Context) {
        self.check_typing(ctx);
        self.entered = ctx.memory(|m| m.focused());
        self.draw(ctx);
        self.check_typing(ctx);
        if !self.typed.is_empty() {
            let left = self.typed.left(ctx.input(|i| i.time));
            ctx.request_repaint_after(Duration::from_secs_f64(left.max(0.)));
        }
    }

    fn draw(&mut self, ctx: &egui::Context) {
        // egui treats repeated Enter and Space as clicks, including on a
        // new button that took the previous one's place. One press must
        // never start a second action. Preserve repeats inside text edits.
        let editing = typing(ctx);
        if editing && ctx.os() == egui::os::OperatingSystem::Mac {
            // egui on macOS reserves Control for Emacs-style editing and
            // ignores Ctrl+Home/End. Support full-size keyboards alongside
            // the usual Command+Up/Down, without changing unrelated keys.
            ctx.input_mut(|input| {
                for event in &mut input.events {
                    if let egui::Event::Key { key, modifiers, .. } = event
                        && modifiers.ctrl
                        && !modifiers.alt
                        && !modifiers.mac_cmd
                    {
                        *key = match *key {
                            Key::Home => Key::ArrowUp,
                            Key::End => Key::ArrowDown,
                            _ => continue,
                        };
                        *modifiers = Modifiers {
                            shift: modifiers.shift,
                            ..Modifiers::MAC_CMD | Modifiers::COMMAND
                        };
                    }
                }
            });
        }
        if !editing {
            ctx.input_mut(|input| {
                input.events.retain(|event| {
                    !matches!(
                        event,
                        egui::Event::Key {
                            key: Key::Enter | Key::Space,
                            pressed: true,
                            repeat: true,
                            ..
                        }
                    )
                })
            });
        }
        ctx.accesskit_node_builder(egui::accesskit_root_id(), |window| {
            window.set_label("JobFINDER");
        });
        if let Some(search) = &mut self.live
            && typing(ctx)
        {
            // Remember an edit even when the user has left the field by the last batch.
            search.from = None;
        }
        if let Err(e) = self.receive() {
            self.error = e.to_string();
        }
        if let Some(left) = self.glimmer.as_ref().and_then(ai::Glimmer::request_window) {
            if left.is_zero() {
                self.include_cv = false;
                if self.glimmer_probe {
                    self.clear_probe();
                    self.probe_result = ai::glimmer::AccessRejected::Ending.to_string();
                }
            } else {
                ctx.request_repaint_after(left);
            }
        }
        if self.transfer_panel(ctx) {
            return;
        }
        self.automatic_tick();
        self.automation.wake(ctx);
        if !self.smoke
            && let Err(err) = self.scheduled()
        {
            self.error = err.to_string();
        }
        if self.live.as_ref().is_some_and(|s| s.batch.is_some()) && self.unsaved.is_empty() {
            ctx.request_repaint();
        } else if self.live.is_some() || self.pending.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        } else if self.ai_running.upgrade().is_some() {
            // No event announces the end of a cancelled request. It closes
            // its connection at once, so the controls soon return.
            ctx.request_repaint_after(Duration::from_millis(100));
        } else if let Some(delay) =
            schedule::wake_after(&self.w.profile.schedule, chrono::Utc::now().timestamp())
        {
            ctx.request_repaint_after(delay);
        }
        if self.tailoring_preview(ctx) {
            if self.closing {
                self.ask_to_close(ctx);
            }
            focus_ring(ctx);
            return;
        }
        let choosing = self.choosing_profile();
        if !self.closing && !choosing {
            if shortcut(ctx, Modifiers::COMMAND, Key::Z)
                && let Err(err) = self.undo()
            {
                self.error = err.to_string();
            }
            for (&key, &(page, _)) in PAGE_KEYS.iter().zip(PAGES) {
                // Page shortcuts must keep working when a page opens on a text field.
                if self.page_enabled(page) && pressed_once(ctx, Modifiers::COMMAND, key) {
                    self.navigate(page, true);
                }
            }
        }
        let compact = ctx.screen_rect().width() < 760.;
        self.status_bar(ctx);
        if choosing {
            egui::TopBottomPanel::top("recovery")
                .frame(egui::Frame::NONE.fill(design::RAIL).inner_margin(12))
                .show(ctx, design::brand);
        } else if compact {
            egui::TopBottomPanel::top("compact")
                .frame(
                    egui::Frame::NONE
                        .fill(design::RAIL)
                        .inner_margin(egui::Margin::symmetric(12, 5)),
                )
                .show(ctx, |ui| self.compact_bar(ui));
        } else {
            egui::SidePanel::left("nav")
                .frame(
                    egui::Frame::NONE
                        .fill(design::RAIL)
                        .inner_margin(egui::Margin::symmetric(14, 14)),
                )
                .exact_width(if ctx.screen_rect().width() >= 1120. {
                    226.
                } else {
                    210.
                })
                .resizable(false)
                .show(ctx, |ui| {
                    let nav = egui::ScrollArea::vertical().show(ui, |ui| {
                        if let Err(err) = self.navigation(ui) {
                            self.error = err.to_string();
                        }
                        reveal_focus(ui);
                    });
                    describe_scroll(ctx, nav.id, tr!("Page navigation", "Seitennavigation"));
                });
        }
        if std::mem::take(&mut self.forget_editors) {
            if let Some(id) = ctx.memory(|m| m.focused())
                && egui::TextEdit::load_state(ctx, id).is_some()
            {
                ctx.memory_mut(|m| m.surrender_focus(id));
            }
            ctx.data_mut(|d| d.remove_by_type::<egui::text_edit::TextEditState>());
        }
        if self.page == Page::Results && self.selected.is_none() {
            self.check_run();
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(design::CANVAS))
            .show(ctx, |ui| {
                let page = if self.page == Page::History {
                    0
                } else {
                    self.filter.page
                };
                let id = (
                    self.page,
                    self.selected.clone(),
                    page,
                    self.id,
                    self.reminders.agenda,
                );
                // Mouse presses over disabled controls must not drag the page.
                // Keep egui's keyboard stop even without the touch gesture.
                let touch = ctx.input(|i| i.any_touches());
                let area = ui.make_persistent_id(egui::Id::new(id.clone()));
                if !touch && ctx.read_response(area.with(1_usize)).is_some() {
                    ui.interact(
                        ui.available_rect_before_wrap(),
                        area.with("area"),
                        egui::Sense::focusable_noninteractive(),
                    );
                }
                // A data preview or a previously read history page can leave
                // the offset far from the target. Honor its explicit scroll.
                let returning = matches!(
                    self.focus_content,
                    Some(PageFocus::Data(_) | PageFocus::Run(_))
                );
                let resume_top = self.page == Page::Resume
                    && self.profile_text.is_none()
                    && (matches!(self.focus_content, Some(PageFocus::First))
                        || !self.apply.resume.opened);
                if resume_top {
                    // A previously focused editor can still have a scroll
                    // animation queued. Reset that target as well as the offset.
                    egui::scroll_area::State::default().store(ctx, area);
                    if let Some(id) = ctx.memory(|m| m.focused()) {
                        ctx.memory_mut(|m| m.surrender_focus(id));
                    }
                }
                let content = egui::ScrollArea::vertical()
                    .animated(!returning)
                    .drag_to_scroll(touch)
                    .id_salt(id)
                    .show(ui, |ui| {
                        // Cap the line length on large displays while retaining the
                        // same editor scope at every window size and zoom level.
                        let margin = if compact {
                            24
                        } else if ui.available_width() < 850. {
                            16
                        } else {
                            44
                        };
                        let top = if compact {
                            8
                        } else if ui.clip_rect().height() < 720. {
                            14
                        } else {
                            38
                        };
                        let width = ui.available_width().min(1180.);
                        let inset = (ui.available_width() - width) / 2.;
                        let frame =
                            egui::Frame::NONE.inner_margin(egui::Margin::symmetric(margin, top));
                        let mut bounds = ui.available_rect_before_wrap();
                        bounds.min.x += inset;
                        bounds.max.x -= inset;
                        ui.scope_builder(egui::UiBuilder::new().max_rect(bounds), |ui| {
                            frame.show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                let start = self.focus_content.as_ref().map(|_| {
                                    let layer = ui.layer_id();
                                    ctx.viewport(|v| v.this_pass.widgets.get_layer(layer).count())
                                });
                                // ScrollArea only scopes scroll position. Editors also
                                // need their own IDs for cursor and undo history.
                                let scope = (
                                    self.id,
                                    self.page,
                                    self.selected.clone(),
                                    self.reminders.agenda,
                                );
                                if let Err(err) = ui.push_id(scope, |ui| self.content(ui)).inner {
                                    self.error = err.to_string();
                                }
                                // The list consumes the request if it can restore a matching link.
                                if let Some(start) = start
                                    && self.focus_content.take().is_some()
                                {
                                    focus_first(ui, start);
                                }
                            });
                        });
                        if !returning {
                            reveal_page_focus(ui, page);
                        }
                        // Keep the draft heading when it fits. For a taller editor,
                        // leave space below the caret in the actual page viewport.
                        if let Some(mut target) = self.apply.draft_scroll.take() {
                            target.min.y = target
                                .top()
                                .max(target.bottom() - ui.clip_rect().height() * 0.75);
                            ui.scroll_to_rect(target.expand(8.), Some(egui::Align::TOP));
                        }
                        page_keys(ui);
                    });
                describe_scroll(ctx, content.id, tr!("Page content", "Seiteninhalt"));
            });
        if self.closing && self.data.transfer.is_none() {
            self.ask_to_close(ctx);
        }
        focus_ring(ctx);
    }

    fn status_bar(&mut self, ctx: &egui::Context) {
        let height = (ctx.screen_rect().height() / 3.).clamp(72., 160.);
        egui::TopBottomPanel::bottom("status")
            .frame(
                egui::Frame::NONE
                    .inner_margin(egui::Margin::symmetric(16, 5))
                    .fill(Color32::WHITE),
            )
            .show(ctx, |ui| {
                ui.style_mut().override_text_style = Some(egui::TextStyle::Small);
                ui.spacing_mut().interact_size.y = 23.;
                // The previous frame may have needed only one line.
                ui.set_max_height(height);
                let scroll = egui::ScrollArea::vertical()
                    .max_height(height)
                    .min_scrolled_height(0.)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            if let Err(err) = self.status_controls(ui) {
                                self.error = err.to_string();
                            }
                        });
                        reveal_focus(ui);
                    });
                describe_scroll(
                    ctx,
                    scroll.id,
                    tr!("Status and messages", "Status und Meldungen"),
                );
            });
    }

    fn status_controls(&mut self, ui: &mut Ui) -> Result<()> {
        // Put recovery actions before any potentially long text.
        if !self.error.is_empty() && ui.button(tr!("Close", "Schließen")).clicked() {
            self.error.clear();
        }
        let lost_run = self.run.is_some() && self.live.is_none();
        if lost_run
            || !self.unsaved.is_empty()
            || !self.unsaved_reports.is_empty()
            || self.profile_unsaved
        {
            if ui.button(tr!("Save again", "Erneut speichern")).clicked() {
                self.save_all()?;
                self.error.clear();
            } else {
                if self.profile_unsaved {
                    ui.strong(tr!("Profile not saved", "Profil nicht gespeichert"));
                }
                if lost_run {
                    ui.strong(tr!("Search run not saved", "Suchlauf nicht gespeichert"));
                }
                if !self.unsaved.is_empty() {
                    ui.strong(tr_format!(
                        "Unsaved jobs: {}",
                        "Nicht gespeicherte Stellen: {}",
                        self.unsaved.len()
                    ));
                }
                if !self.unsaved_reports.is_empty() {
                    ui.strong(tr_format!(
                        "Unsaved AI responses: {}",
                        "Nicht gespeicherte KI-Antworten: {}",
                        self.unsaved_reports.len()
                    ));
                }
            }
        }
        self.running(ui);
        if self.run_notice
            && self.page == Page::Search
            && self.selected.is_none()
            && let Some(run) = self.w.runs.first()
        {
            if run.keys.is_empty() {
                if ui
                    .button(tr!("View search history", "Suchverlauf ansehen"))
                    .clicked()
                {
                    self.open_empty_run();
                }
            } else if ui.button(tr!("View results", "Treffer ansehen")).clicked() {
                self.run_notice = false;
                self.show_run(0, false);
            }
        }
        if self.error.is_empty() {
            let idle = self.live.is_none() && self.pending.is_none();
            let notice_here = self.schedule.has_notice()
                && (self.page != Page::Search || self.selected.is_some());
            if !self.status.is_empty() || idle && !notice_here {
                let label = if self.status.is_empty() {
                    // A decorative widget would consume the live region's
                    // ID and silence Orca when the message returns to ready.
                    ui.add_space(18.);
                    let label =
                        ui.label(RichText::new(tr!("Ready", "Bereit")).color(design::MUTED));
                    ui.painter().circle_filled(
                        label.rect.left_center() - egui::vec2(14., 0.),
                        3.5,
                        design::Tone::Success.colors().1,
                    );
                    label
                } else {
                    ui.label(&self.status)
                };
                announce(&label, accesskit::Live::Polite);
            }
        } else {
            let label = ui.colored_label(
                Color32::DARK_RED,
                tr_format!("Error: {}", "Fehler: {}", self.error),
            );
            announce(&label, accesskit::Live::Assertive);
        }
        if self.page != Page::Search || self.selected.is_some() {
            self.notices(ui);
        }
        if let Some(undo) = &self.undo
            && let Some(e) = self.w.entries.get(&undo.key)
        {
            let title: String = e.job.title.chars().take(40).collect();
            if ui
                .button(tr_format!(
                    "Undo: {title} → {}",
                    "Rückgängig: {title} → {}",
                    crate::language::label(&undo.status)
                ))
                .on_hover_text(crate::language::label(UNDO_KEY))
                .clicked()
            {
                self.undo()?;
            }
        }
        Ok(())
    }

    fn running(&mut self, ui: &mut Ui) {
        if let Some(live) = &self.live {
            ui.spinner();
            announce(&ui.label(&live.label), accesskit::Live::Polite);
            live.stop_controls(ui);
        }
        if self.pending.is_some() {
            ui.spinner();
            announce(&ui.label(&self.task.label), accesskit::Live::Polite);
            if !self.task.firm && ui.button(tr!("Cancel task", "Aufgabe abbrechen")).clicked() {
                self.cancel_task();
                self.status = tr!("Task canceled. Unfinished packets or emails are discarded. Providers may count requests already sent.", "Aufgabe abgebrochen. Eine angefangene Mappe oder Maildatei wird nicht gespeichert. Bereits gesendete Anfragen können beim Anbieter zählen.").into();
            }
        }
    }

    fn current_input(&self) -> bool {
        self.profile_text.as_ref().is_some_and(|p| p.has_input())
            || self.manual != Job::default()
            || self.finder.has_input()
            || !self.board.trim().is_empty()
            || self.data.table.is_some()
    }

    fn unfinished_input(&self) -> bool {
        self.current_input() || !self.parked.is_empty() || self.apply.has_preview()
    }

    fn ask_to_close(&mut self, ctx: &egui::Context) {
        if self.live.is_none() && self.pending.is_none() && !self.unfinished_input() {
            self.closing = false;
            return;
        }
        // The receiver owns the only result of a handover to the browser or a
        // protected write. A subsequent save error must never leave it detached.
        let must_wait = self.pending.is_some() && self.task.firm;
        // The confirmation must be legible from the first frame, even
        // over a dark action on the underlying page.
        let closing = egui::Id::new("closing");
        let dialog =
            egui::Modal::new(closing).area(egui::Modal::default_area(closing).fade_in(false));
        let answer = dialog.show(ctx, |ui| {
            ui.set_max_width(ctx.screen_rect().width().min(460.) - 40.);
            ui.heading(tr!("Close JobFINDER?", "JobFINDER schließen?"));
            if self.unfinished_input() {
                ui.label(tr!("Closing will discard unfinished jobs, input, previews and job alert links across all profiles.", "Angefangene Stellen, Eingaben, Vorschauen und Jobalarm-Links in allen Profilen gehen beim Schließen verloren."));
            }
            if self.live.is_some() {
                ui.label(tr!("Search still running. All results so far are saved. Retry unfinished sources in History.", "Die Suche läuft noch. Alle bisherigen Treffer bleiben gespeichert. Offene Quellen lassen sich im Verlauf wiederholen."));
            }
            if must_wait {
                ui.label(&self.task.label);
                ui.label(tr!("Wait for the task to finish before closing the window.", "Bitte den Abschluss abwarten. Danach können Sie das Fenster schließen."));
            } else if self.pending.is_some() {
                ui.label(tr_format!("Still running: {} The result will be lost.", "Noch nicht fertig: {} Das Ergebnis geht verloren.",
                    self.task.label
                ));
            }
            ui.horizontal_wrapped(|ui| {
                let stay = ui.button(tr!("Keep open", "Geöffnet lassen"));
                if ui.memory(|m| m.focused()).is_none() {
                    stay.request_focus();
                }
                if stay.clicked() {
                    Some(false)
                } else if !must_wait && ui.button(tr!("Stop and close", "Beenden und schließen")).clicked() {
                    Some(true)
                } else {
                    None
                }
            })
            .inner
        });
        if answer.inner == Some(true) {
            self.cancel_task();
            match self.end_search(true).and_then(|_| self.save_all()) {
                Ok(()) => {
                    self.discard_inputs();
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                Err(err) => self.error = err.to_string(),
            }
        }
        self.closing = answer.inner.is_none() && !answer.should_close();
    }

    /// Nothing that is still running or unsaved may end silently.
    fn may_close(&mut self) -> bool {
        if self.data.transfer.is_some() {
            self.closing = true;
            return false;
        }
        self.finish_typing();
        if self.live.is_some() || self.pending.is_some() || self.unfinished_input() {
            self.closing = true;
            return false;
        }
        if (self.run.is_some()
            || !self.unsaved.is_empty()
            || !self.unsaved_reports.is_empty()
            || self.profile_unsaved)
            && !self.close_unsaved
            && let Err(err) = self.save_all()
        {
            self.error = tr_format!(
                "{err} · Closing again will discard the change.",
                "{err} · Erneutes Schließen verwirft die Änderung."
            );
            self.close_unsaved = true;
            return false;
        }
        true
    }
}

/// However the app ends, short of a crash, the last letter is written.
impl Drop for App {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            self.finish_typing();
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.dialog = rfd::FileDialog::new().set_parent(frame);
        self.render(ctx);
        self.dialog = Default::default();
        if ctx.input(|i| i.viewport().close_requested()) && !self.may_close() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        if self.smoke {
            self.frames += 1;
            if self.frames >= 3 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            ctx.request_repaint();
        }
    }

    /// Not every system returns from the event loop and drops the app.
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.finish_typing();
        if !self.smoke && self.background_enabled() && crate::background::spawn().is_err() {
            rfd::MessageDialog::new()
                .set_title("JobFINDER")
                .set_description(tr!(
                    "Could not start background mode. Reopen JobFINDER.",
                    "Hintergrundbetrieb konnte nicht starten. Bitte JobFINDER erneut öffnen."
                ))
                .show();
        }
    }
}
