use super::filter::*;
use super::*;
use crate::model::salary::{CURRENCIES, Salary, amount};
use std::{
    cmp::Reverse,
    collections::{HashMap, HashSet},
};

mod applications;
mod toolbar;

const INITIAL_GUTTER: i8 = 50;

/// Reserve the same gutter on every wide row, including those without a
/// known employer. The initial is decoration, never a separate tab stop.
pub(super) fn posting_row(ui: &mut Ui, employer: Option<&str>, contents: impl FnOnce(&mut Ui)) {
    posting_row_with_divider(ui, employer, false, contents);
}

fn posting_row_with_divider(
    ui: &mut Ui,
    employer: Option<&str>,
    inset: bool,
    contents: impl FnOnce(&mut Ui),
) {
    let wide = ui.available_width() >= 580.;
    let padding = if wide { 10 } else { 4 };
    hairline(ui, if wide && inset { INITIAL_GUTTER } else { 0 });
    let margin = egui::Margin {
        left: if wide { INITIAL_GUTTER } else { 0 },
        ..egui::Margin::symmetric(0, padding)
    };
    egui::Frame::NONE.inner_margin(margin).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = if wide { 5. } else { 4. };
        if wide {
            ui.set_min_height(38.);
            if let Some(name) = employer {
                paint_initial(ui, name);
            }
        }
        contents(ui);
    });
}

fn hairline(ui: &mut Ui, inset: i8) {
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.), egui::Sense::hover());
    let mut x = rect.x_range();
    if inset > 0 {
        x.min = (x.min + f32::from(inset)).min(x.max);
    }
    ui.painter()
        .hline(x, rect.center().y, egui::Stroke::new(1.0_f32, design::LINE));
}

fn paint_initial(ui: &Ui, name: &str) {
    use unicode_normalization::UnicodeNormalization;
    let top = ui.next_widget_position() + egui::vec2(-f32::from(INITIAL_GUTTER), 2.);
    let rect = egui::Rect::from_min_size(top, egui::Vec2::splat(36.));
    if !ui.is_rect_visible(rect) {
        return;
    }
    let Some(c) = name.nfc().find(|c| c.is_alphanumeric()) else {
        return;
    };
    let mut upper = c.to_uppercase();
    let first = upper.next().unwrap_or(c);
    let initial = if upper.next().is_some() { c } else { first };
    let font = design::weight(ui, 18.);
    if !ui.fonts(|fonts| fonts.has_glyph(&font, initial)) {
        return;
    }
    let tone = match initial as u32 % 5 {
        0 | 1 => design::Tone::Success,
        2 => design::Tone::Neutral,
        _ => design::Tone::Accent,
    };
    let (fill, ink) = tone.colors();
    let painter = ui.painter();
    painter.rect_filled(rect, 10., fill);
    let glyph = painter.layout_no_wrap(initial.to_string(), font, ink);
    // Centre the visible ink, including accents.
    painter.galley(
        rect.center() - glyph.mesh_bounds.center().to_vec2(),
        glyph,
        ink,
    );
}

fn posting_title(job: &Job, initiative: bool) -> &str {
    if !job.title.trim().is_empty() {
        &job.title
    } else if initiative {
        tr!("Speculative application", "Initiativbewerbung")
    } else {
        tr!("Untitled job", "Stelle ohne Titel")
    }
}

fn status_badge(ui: &mut Ui, status: &str) {
    let tone = match status {
        "Versand prüfen" => design::Tone::Warning,
        "Angebot" | "Gespräch" => design::Tone::Success,
        "Beworben" | "In Arbeit" | "Merkliste" | applications::DRAFT => design::Tone::Accent,
        _ => design::Tone::Neutral,
    };
    design::badge(ui, crate::language::label(status), tone);
}

/// Pointing at the employer opens the same record as the keyboard link.
/// Keep just one tab stop per posting.
fn employer_line(ui: &mut Ui, company: &str, details: &str) -> bool {
    let mut text = egui::text::LayoutJob::default();
    text.append(
        company,
        0.,
        egui::TextFormat::simple(design::weight(ui, 15.), NAVY),
    );
    text.append(
        details,
        0.,
        egui::TextFormat::simple(egui::FontId::proportional(15.), design::MUTED),
    );
    let sense = egui::Sense::click().difference(egui::Sense::focusable_noninteractive());
    let line = ui
        .add(egui::Label::new(text).selectable(false).sense(sense))
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if line.hovered() {
        let rect = line.rect;
        ui.painter().hline(
            rect.x_range(),
            rect.bottom(),
            egui::Stroke::new(1_f32, ACCENT),
        );
    }
    line.clicked()
}

fn filter_chip(ui: &mut Ui, label: &str) -> egui::Response {
    let (fill, ink) = design::Tone::Accent.colors();
    let padding = ui.spacing().button_padding;
    let height = ui.spacing().interact_size.y;
    let original = ui.visuals().widgets.clone();
    ui.spacing_mut().button_padding = egui::vec2(10., 3.);
    ui.spacing_mut().interact_size.y = 26.;
    let widgets = &mut ui.visuals_mut().widgets;
    widgets.inactive.weak_bg_fill = fill;
    widgets.inactive.bg_stroke = egui::Stroke::NONE;
    widgets.hovered.weak_bg_fill = fill;
    widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, ink);
    let response = ui
        .add(
            egui::Button::new(RichText::new(format!("{label} ×")).small().color(ink))
                .corner_radius(13.)
                .wrap(),
        )
        .on_hover_text(tr!("Remove this filter", "Diesen Filter entfernen"))
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    ui.visuals_mut().widgets = original;
    ui.spacing_mut().button_padding = padding;
    ui.spacing_mut().interact_size.y = height;
    response
}

fn subtle_action(ui: &mut Ui, label: &str, color: Color32) -> egui::Response {
    let padding = ui.spacing().button_padding;
    let height = ui.spacing().interact_size.y;
    let original = ui.visuals().widgets.clone();
    ui.spacing_mut().button_padding = egui::vec2(8., 3.);
    ui.spacing_mut().interact_size.y = 26.;
    let widgets = &mut ui.visuals_mut().widgets;
    widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    widgets.inactive.bg_stroke = egui::Stroke::NONE;
    widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, design::LINE);
    let response = ui
        .add(
            egui::Button::new(RichText::new(label).small().color(color))
                .corner_radius(13.)
                .wrap(),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    ui.visuals_mut().widgets = original;
    ui.spacing_mut().button_padding = padding;
    ui.spacing_mut().interact_size.y = height;
    response
}

/// A stored run keeps its query even when the profile has changed since.
fn list_scope(run: Option<&Run>) -> String {
    let Some(run) = run else {
        return tr!("Saved jobs", "Gespeicherte Stellen").into();
    };
    let query = run.query.trim_matches([' ', '·']);
    let label = if query.is_empty() { &run.time } else { query };
    tr_format!("Search run · {label}", "Suchlauf · {label}")
}

fn note_preview(ui: &mut Ui, notes: &str) {
    if !notes.trim().is_empty() {
        let mut chars = notes.trim().chars();
        let mut short: String = chars.by_ref().take(170).collect();
        if chars.next().is_some() {
            short.push('…');
        }
        design::hint(
            ui,
            tr_format!(
                "Note: {}",
                "Notiz: {}",
                short.split_whitespace().collect::<Vec<_>>().join(" ")
            ),
        );
    }
}

const PER_PAGE: usize = 20;

/// The filtered list. Reused while the list stays open with the same filter and entries;
/// other pages change entries, so every return to the list computes it again.
#[derive(Default)]
pub(super) struct View {
    /// `None` computes the list again.
    pub(super) basis: Option<(i64, bool, usize, usize, Filter)>,
    pass: u64,
    day: Option<chrono::NaiveDate>,
    list: Listing,
    /// Only populated when opening a visible row. A reminder, monthly
    /// proof or newly captured job does not inherit a previous list.
    pub(super) cursor: Option<usize>,
    /// Jobs seen for the first time in the last run.
    fresh: HashSet<String>,
    /// Details and pay read from the texts of the jobs on screen.
    read: HashMap<String, (String, String)>,
    /// Filters of the lists that are not open.
    saved: HashMap<Page, Filter>,
    expanded: HashSet<Page>,
}

impl View {
    /// The newest run is inserted at position zero, even when the previous
    /// list is not visible at the time.
    pub(super) fn prepend_run(&mut self) {
        if let Some(filters) = self.saved.get_mut(&Page::Results) {
            filters.run = filters.run.map(|n| n + 1);
        }
    }

    /// A loaded search replaces the results filter, never the applications view.
    pub(super) fn reset_results(&mut self) {
        self.saved.remove(&Page::Results);
        self.basis = None;
    }
}

/// One key for each job, however many sources list it.
#[derive(Default)]
struct Listing {
    text_too_long: bool,
    keys: Vec<String>,
    counts: Counts,
    /// Position from which all entries lack a publication date.
    undated: usize,
    ignored: usize,
    /// Separate applications can concern the same vacancy.
    application_groups: usize,
}

#[derive(Default)]
pub(super) struct Counts {
    pub(super) total: usize,
    pub(super) hints: usize,
}

impl Counts {
    pub(super) fn add(&mut self, job: &Job) {
        self.total += 1;
        self.hints += usize::from(job.excerpt());
    }

    pub(super) fn plural(&self) -> &'static str {
        match self.hints {
            0 => tr!("Jobs", "Stellen"),
            n if n == self.total => tr!("Job leads", "Suchhinweise"),
            _ => tr!("Results", "Treffer"),
        }
    }

    pub(super) fn new_items(&self) -> String {
        match (self.total, self.hints) {
            (1, 0) => tr!("1 new job", "1 neue Stelle").into(),
            (1, _) => tr!("1 new job lead", "1 neuer Suchhinweis").into(),
            (n, _) => tr_format!("{n} new {}", "{n} neue {}", self.plural()),
        }
    }

    fn label(&self, shown: usize) -> String {
        let noun = match (self.hints, self.total, shown == self.total) {
            (0, 1, _) => tr!("Job", "Stelle"),
            (1, 1, _) => tr!("Job lead", "Suchhinweis"),
            (0, _, _) | (_, _, true) => self.plural(),
            (n, total, _) if n == total => tr!("job leads", "Suchhinweisen"),
            _ => tr!("results", "Treffern"),
        };
        if shown == self.total {
            format!("{shown} {noun}")
        } else {
            tr_format!("{shown} of {} {noun}", "{shown} von {} {noun}", self.total)
        }
    }
}

pub(super) fn choice<'a>(
    ui: &mut Ui,
    name: &str,
    all: &str,
    value: &mut String,
    options: impl Iterator<Item = &'a str>,
) -> egui::Response {
    choice_with(ui, name, all, value, options, crate::language::label)
}

// Imported column names are user data, even when they match a status or a filter.
pub(super) fn choice_with<'a>(
    ui: &mut Ui,
    name: &str,
    all: &str,
    value: &mut String,
    options: impl Iterator<Item = &'a str>,
    display: fn(&str) -> &str,
) -> egui::Response {
    let combo = row_combo(
        ui,
        name,
        if value.is_empty() {
            all
        } else {
            display(value)
        },
    )
    .height((ui.ctx().screen_rect().height() - 150.).clamp(125., 470.))
    .show_ui(ui, |ui| {
        ui.selectable_value(value, String::new(), all);
        for name in options {
            ui.selectable_value(value, name.into(), display(name));
        }
        reveal_focus(ui);
    });
    describe_combo(
        &combo.response,
        name,
        if value.is_empty() {
            all
        } else {
            display(value)
        },
    );
    combo.response
}

fn order_label(order: (bool, Option<Alphabetical>)) -> &'static str {
    use Alphabetical::{Company, Title};
    match order {
        (true, _) => tr!("Newest first", "Neueste zuerst"),
        (false, None) => tr!("Best match", "Beste Passung"),
        (false, Some(Title)) => tr!("Title A–Z", "Titel A–Z"),
        (false, Some(Company)) => tr!("Company A–Z", "Firma A–Z"),
    }
}

fn result_order(ui: &mut Ui, c: &mut Criteria) {
    use Alphabetical::{Company, Title};
    let mut order = (c.newest, c.alphabetical);
    let combo = row_combo(ui, "result_order", order_label(order)).show_ui(ui, |ui| {
        for value in [
            (false, None),
            (true, None),
            (false, Some(Title)),
            (false, Some(Company)),
        ] {
            ui.selectable_value(&mut order, value, order_label(value));
        }
        reveal_focus(ui);
    });
    describe_combo(
        &combo.response,
        tr!("Sort by", "Sortierung"),
        order_label(order),
    );
    (c.newest, c.alphabetical) = order;
}

/// Compute once per shown job. Sort German umlauts with the base letter,
/// keep the original spelling on screen and leave missing employers last.
fn alphabetical_key(entry: &Entry, order: Alphabetical) -> (bool, String) {
    use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};
    let name = match order {
        Alphabetical::Title => entry.job.title.as_str(),
        Alphabetical::Company => entry.employer().unwrap_or_default(),
    }
    .trim();
    let key = if name.is_ascii() {
        name.to_ascii_lowercase()
    } else {
        name.nfd()
            .filter(|&c| !is_combining_mark(c))
            .flat_map(char::to_lowercase)
            .collect::<String>()
            .replace('ß', "ss")
    };
    (name.is_empty(), key)
}

fn criteria(ui: &mut Ui, c: &mut Criteria) {
    ui.horizontal_wrapped(|ui| {
        let sources = sources::BOARDS.iter().chain(sources::FEEDS).chain(&[
            "SearXNG", "Websuche", "Adzuna", "Jobalarm", "Demo", "Manuell",
        ]);
        choice(
            ui,
            tr!("Source", "Quelle"),
            tr!("All sources", "Alle Quellen"),
            &mut c.source,
            sources.copied(),
        );
        let age = AGES
            .iter()
            .find(|(days, _)| *days == c.days)
            .map_or(tr!("Custom dates", "Eigener Zeitraum"), |(_, label)| {
                crate::language::label(label)
            });
        let combo = row_combo(ui, "age_filter", age).show_ui(ui, |ui| {
            for &(days, label) in AGES {
                ui.selectable_value(&mut c.days, days, crate::language::label(label));
            }
            reveal_focus(ui);
        });
        describe_combo(
            &combo.response,
            tr!("Listing age", "Alter der Anzeige"),
            age,
        );
        for (id, all, value, classes) in [
            (
                tr!("Hours", "Arbeitszeit"),
                tr!("Any hours", "Jede Arbeitszeit"),
                &mut c.hours,
                HOURS,
            ),
            (
                tr!("Contract", "Vertrag"),
                tr!("Any contract", "Jeder Vertrag"),
                &mut c.contract,
                CONTRACTS,
            ),
            (
                tr!("Language", "Sprache"),
                tr!("Any language", "Jede Sprache"),
                &mut c.language,
                LANGUAGES,
            ),
        ] {
            choice(ui, id, all, value, classes.iter().map(|(label, _)| *label));
        }
        choice(
            ui,
            tr!("Experience level", "Erfahrungsstufe"),
            tr!("Any level", "Jede Stufe"),
            &mut c.level,
            LEVELS.iter().copied(),
        );
    });
    hairline(ui, 0);
    design::fields(
        ui,
        (
            tr!(
                "Posted since (DD.MM.YYYY)",
                "Veröffentlicht seit (TT.MM.JJJJ)"
            ),
            &mut c.since,
        ),
        (
            tr!("Minimum annual salary", "Mindestgehalt pro Jahr"),
            &mut c.min_salary,
        ),
    );
    ui.horizontal_wrapped(|ui| {
        choice(
            ui,
            tr!("Currency", "Währung"),
            CURRENCIES[0],
            &mut c.currency,
            CURRENCIES[1..].iter().copied(),
        );
        ui.checkbox(
            &mut c.with_salary,
            tr!("Only jobs with salary", "Nur mit Gehaltsangabe"),
        );
        ui.checkbox(
            &mut c.hide_missing,
            tr!(
                "Hide jobs without matching details",
                "Stellen ohne passende Angabe ausblenden"
            ),
        );
    });
    design::explanation(
        ui,
        tr!(
            "If the source omits details, the job description is used. Missing or incomparable data stays visible. Annual pay assumes 12 months or 40 hours a week.",
            "Fehlt die Angabe der Quelle, zählt der Stellentext. Fehlende oder nicht vergleichbare Angaben bleiben sonst in der Liste. Monatsgehälter zählen zwölfmal, Stundenlöhne mit 40 Stunden pro Woche."
        ),
    );
}

impl Filter {
    pub(super) fn for_run(n: usize, fresh: bool, w: &Workspace) -> Self {
        Self {
            run: Some(n),
            fresh,
            origin: Some(history::Origin::new(&w.runs, n, fresh)),
            criteria: Criteria {
                show_ignored: true,
                ..Default::default()
            },
            region: w.profile.region.clone(),
            ..Default::default()
        }
    }

    fn from_profile(p: &Profile) -> Self {
        Self {
            query: if (p.targeted || p.require_title) && p.has_query() {
                p.query.clone()
            } else {
                String::new()
            },
            text: p.result_text.clone(),
            stage: p.result_stage.clone(),
            criteria: p.criteria.clone(),
            region: p.region.clone(),
            radius: p.radius,
            require_region: p.require_region,
            ..Default::default()
        }
    }
}

impl App {
    /// Keep the order the person actually saw, even when a scheduled search
    /// updates a score or adds a new posting in the background.
    pub(super) fn select_row(&mut self, key: String) {
        let keys = &self.view.list.keys;
        let index = keys.iter().position(|k| *k == key).or_else(|| {
            if self.page != Page::Results {
                return None;
            }
            let group = self.w.group(&key);
            keys.iter().position(|k| group.contains(k))
        });
        self.select(Some(key));
        self.view.cursor = index;
        if let Some(position) = index {
            self.filter.page = position / PER_PAGE;
            self.view.saved.insert(self.page, self.filter.clone());
        }
    }

    pub(super) fn row_at(&self, n: usize) -> Option<&str> {
        self.view
            .list
            .keys
            .get(n)
            .map(String::as_str)
            .filter(|key| self.w.entries.contains_key(*key))
    }

    pub(super) fn row_count(&self) -> usize {
        self.view.list.keys.len()
    }

    /// Entries for the open list in its order. `keep` stays in, whatever the filter says.
    fn list(&self, keep: Option<&str>) -> Listing {
        if self.page == Page::Applications {
            return self.application_list(keep);
        }
        let (w, f) = (&self.w, &self.filter);
        let matcher = f.matcher();
        let alphabetical = f.criteria.alphabetical.filter(|_| !f.criteria.newest);
        let groups = w.groups();
        let run = f.run.and_then(|n| w.runs.get(n));
        let mut out = Listing {
            text_too_long: matcher.text_too_long(),
            ..Default::default()
        };
        let mut found = Vec::new();
        for (key, entry) in &w.entries {
            let single = std::slice::from_ref(key);
            let members = groups.get(key).map_or(single, |g| g.as_slice());
            // The first posting represents the group, independent of status.
            if members.first() != Some(key) {
                continue;
            }
            // The common case is a single posting. Its entry is already at
            // hand. Only a group needs a decision across several sources.
            let grouped = members.len() > 1;
            let source = |k: &String| if k == key { entry } else { &w.entries[k] };
            let status = if grouped {
                let Some(lead) = w.leading(members) else {
                    continue;
                };
                source(lead).status.as_str()
            } else {
                &entry.status
            };
            let kept = keep.and_then(|k| members.iter().find(|m| *m == k));
            if kept.is_none()
                && run.is_some_and(|run| members.iter().all(|k| !run.lists(k, f.fresh)))
            {
                continue;
            }
            // With several submissions the status filter must open the
            // matching application, even when the employer is listed first.
            let separate = grouped && !f.stage.is_empty() && w.separate_applications(key);
            let fits = |k: &&String| {
                let e = source(k);
                let stage = if separate { e.status.as_str() } else { status };
                (f.stage.is_empty() || f.stage == stage)
                    && e.score >= f.criteria.min_score
                    && matcher.includes(e)
            };
            let shown = kept.or_else(|| {
                if f.origin.is_some()
                    && let Some(run) = run
                {
                    // A notice can be triggered by a higher-scoring second
                    // source. Prefer that entry, keeping the employer on ties.
                    members
                        .iter()
                        .rev()
                        .filter(|k| run.lists(k, false) && fits(k))
                        .max_by_key(|k| source(k).score)
                } else {
                    members.iter().find(fits)
                }
            });
            // The denominator includes filtered groups. Count the displayed source
            // where available, otherwise the group's first posting.
            let e = source(shown.unwrap_or(key));
            out.counts.add(&e.job);
            let Some(shown) = shown else {
                continue;
            };
            if kept.is_none()
                && status == "Ignoriert"
                && f.stage.is_empty()
                && !f.criteria.show_ignored
            {
                out.ignored += 1;
                continue;
            }
            let date = if f.criteria.newest {
                parse_date(&e.job.details.published)
            } else {
                None
            };
            let name = alphabetical.map(|order| alphabetical_key(e, order));
            found.push((Reverse(date), name, Reverse(e.score), shown));
        }
        // The last field is the unique entry key, so all ties are deterministic.
        found.sort_unstable();
        out.undated = if f.criteria.newest {
            found
                .iter()
                .rposition(|(date, ..)| date.0.is_some())
                .map_or(0, |n| n + 1)
        } else {
            found.len()
        };
        out.keys = found.into_iter().map(|(.., key)| key.clone()).collect();
        out
    }

    fn refresh_view(&mut self, pass: u64) {
        let filter = Filter {
            page: 0,
            ..self.filter.clone()
        };
        let basis = Some((
            self.id,
            self.page == Page::Applications,
            self.w.entries.len(),
            self.w.runs.len(),
            filter,
        ));
        let continued = self.view.pass + 1 >= pass;
        self.view.pass = pass;
        let today = chrono::Local::now().date_naive();
        if continued && self.view.day == Some(today) && self.view.basis == basis {
            return;
        }
        self.view.day = Some(today);
        self.view.basis = basis;
        self.view.list = self.list(None);
        self.view.read.clear();
        let run = self.w.runs.get(self.filter.run.unwrap_or(0));
        self.view.fresh = run.map_or_else(HashSet::new, |r| r.fresh.iter().cloned().collect());
    }

    /// The undecided job after `key` in the order of the list, then from its beginning.
    pub(super) fn next_new(&self, key: &str) -> Option<String> {
        let keys = self.list(Some(key)).keys;
        let at = keys.iter().position(|k| k == key)?;
        let groups = self.w.groups();
        let open = |k: &&String| {
            let single = std::slice::from_ref(*k);
            let members = groups.get(*k).map_or(single, |g| g.as_slice());
            let lead = self.w.leading(members).and_then(|k| self.w.entries.get(k));
            let entry = &self.w.entries[*k];
            lead.is_some_and(|e| e.status == "Neu") && !entry.closed && !entry.job.details.expired()
        };
        let mut rest = keys[at + 1..].iter().chain(&keys[..at]);
        rest.find(open).cloned()
    }

    /// Direct searches and imports start with the profile's list filters.
    /// A captured job opens in details before the list gets a chance to
    /// remember its new filter. Do not revive a previously viewed history run.
    pub(super) fn open_profile_results(&mut self, run: Option<usize>) {
        self.open_page(Page::Results);
        self.filter = Filter {
            run,
            ..Filter::from_profile(&self.w.profile)
        };
        // Only pin a run after someone has actually seen that list. A new
        // scheduled run can complete before the first frame is drawn.
        self.view.reset_results();
    }

    /// Opens a list with the filter it had before.
    pub(super) fn open_list(&mut self, page: Page) {
        self.filter = self
            .view
            .saved
            .get(&page)
            .cloned()
            .filter(|f| f.origin.is_some() || f.run.is_none_or(|n| n < self.w.runs.len()))
            .unwrap_or_else(|| {
                if page == Page::Results {
                    Filter::from_profile(&self.w.profile)
                } else {
                    Filter::default()
                }
            });
    }

    #[cfg(test)]
    pub(super) fn apply_filter(&mut self, next: Filter) -> Result<()> {
        if self.adopt_filter(next)? {
            self.persist_profile()?;
        }
        Ok(())
    }

    /// True if the profile still has to be saved.
    fn adopt_filter(&mut self, next: Filter) -> Result<bool> {
        self.filter = next;
        if self.page != Page::Results || self.filter.origin.is_some() {
            return Ok(false);
        }
        let f = &self.filter;
        let p = &mut self.w.profile;
        let changed =
            f.criteria != p.criteria || f.text != p.result_text || f.stage != p.result_stage;
        if changed {
            p.criteria.clone_from(&f.criteria);
            p.result_text.clone_from(&f.text);
            p.result_stage.clone_from(&f.stage);
        }
        if !f.radius_paused && (f.radius != p.radius || f.region != p.region) {
            let place_changed = f.region != p.region;
            p.radius = f.radius;
            p.region.clone_from(&f.region);
            if place_changed {
                // A disambiguation can be the first targeted search on a
                // legacy profile. Keep an explicitly paused role filter paused.
                let first = !p.targeted && !p.require_title;
                p.focus_search(true);
                self.filter.require_region = p.require_region;
                if first && p.has_query() {
                    self.filter.query.clone_from(&p.query);
                }
            }
            self.update_scores()?;
            return Ok(false);
        }
        Ok(changed)
    }

    pub(super) fn results(&mut self, ui: &mut Ui) -> Result<()> {
        let applications = self.page == Page::Applications;
        // Applications start unfiltered; a search filter must not hide them.
        if !applications && self.filter.origin.is_none() {
            self.filter.criteria.clone_from(&self.w.profile.criteria);
            if !self.filter.radius_paused {
                self.filter.radius = self.w.profile.radius;
                self.filter.require_region = self.w.profile.require_region;
            }
            self.filter.region.clone_from(&self.w.profile.region);
        }
        ui.spacing_mut().item_spacing = egui::vec2(10., 4.);
        let mut f = self.filter.clone();
        let narrow = ui.available_width() < 525.;
        let mut history = false;
        let mut agenda = false;
        let title_text = if applications {
            tr!("Applications", "Bewerbungen")
        } else {
            tr!("Results", "Treffer")
        };
        if applications || f.run.is_none() {
            let draw_action = |ui: &mut Ui| {
                design::quiet_actions(ui);
                if applications {
                    let button = ui.button(tr!("Tasks and appointments", "Aufgaben und Termine"));
                    if matches!(self.focus_content, Some(PageFocus::AgendaButton)) {
                        button.request_focus();
                        button.scroll_to_me(None);
                        self.focus_content = None;
                    }
                    agenda = button.clicked();
                } else if let Some(run) = self.w.runs.first().filter(|run| !run.fresh.is_empty())
                    && ui
                        .button(tr_format!(
                            "New since last run: {}",
                            "Neu seit dem letzten Lauf: {}",
                            run.fresh.len()
                        ))
                        .clicked()
                {
                    f = Filter::for_run(0, true, &self.w);
                    self.focus_content = Some(PageFocus::First);
                }
            };
            ui.horizontal_wrapped(|ui| {
                design::title(ui, title_text);
                if narrow {
                    ui.scope(draw_action);
                } else {
                    ui.with_layout(
                        egui::Layout::right_to_left(egui::Align::Center),
                        draw_action,
                    );
                }
            });
        } else {
            ui.horizontal_wrapped(|ui| {
                design::title(ui, title_text);
                if let Some(run) = f.run.and_then(|n| self.w.runs.get(n)) {
                    if !narrow {
                        ui.add_space(4.);
                    }
                    let caption = tr_format!("Run on {}", "Lauf vom {}", run.time);
                    if f.origin.is_some() {
                        let back = ui.button(tr!("← Back to history", "← Zum Verlauf"));
                        back.ctx.accesskit_node_builder(back.id, |node| {
                            node.set_description(format!("{} · {caption}", run.query));
                        });
                        history = back.clicked();
                    }
                    if !narrow {
                        design::hint(ui, &caption);
                    } else if f.origin.is_some() {
                        design::hint(ui, &run.time);
                    }
                    if ui
                        .button(tr!("All runs", "Alle Läufe"))
                        .on_hover_text(&caption)
                        .clicked()
                    {
                        if f.origin.is_some() {
                            f = Filter::from_profile(&self.w.profile);
                        } else {
                            f.run = None;
                            f.fresh = false;
                        }
                    }
                    let label = tr!("New in this run only", "Nur neu in diesem Lauf");
                    let check = ui.checkbox(
                        &mut f.fresh,
                        if narrow {
                            tr!("New only", "Nur neu")
                        } else {
                            label
                        },
                    );
                    if narrow {
                        ui.ctx().accesskit_node_builder(check.id, |node| {
                            node.set_label(label);
                            node.set_description(caption.clone());
                        });
                        check.on_hover_text(format!("{label} · {caption}"));
                    }
                    if !run.failed.is_empty() {
                        if f.origin.is_some() {
                            ui.colored_label(
                                ui.visuals().error_fg_color,
                                tr_format!(
                                    "{} source errors",
                                    "{} Quellenfehler",
                                    run.failed.len()
                                ),
                            );
                        } else {
                            history = ui
                                .button(tr!(
                                    "See source errors in history",
                                    "Quellenfehler im Verlauf ansehen"
                                ))
                                .clicked();
                        }
                    }
                }
            });
        }
        if !narrow {
            ui.add_space(4.);
        }
        if agenda {
            self.reminders.agenda = true;
            self.focus_content = Some(PageFocus::First);
            return Ok(());
        }
        if history {
            self.return_to_run();
            return Ok(());
        }
        design::surface(ui, |ui| self.filtered_rows(ui, f, applications))
    }

    fn filtered_rows(&mut self, ui: &mut Ui, mut f: Filter, applications: bool) -> Result<()> {
        let narrow = ui.available_width() < 525.;
        let toolbar::Toolbar {
            term,
            expanded,
            count_area,
        } = toolbar::filters(
            ui,
            &mut f,
            applications,
            narrow,
            self.view.expanded.contains(&self.page),
        );
        if expanded {
            self.view.expanded.insert(self.page);
        } else {
            self.view.expanded.remove(&self.page);
        }
        let radius_changed = if expanded {
            ui.add_space(4.);
            egui::Frame::NONE
                .fill(ui.visuals().faint_bg_color)
                .stroke(egui::Stroke::new(1.0_f32, design::LINE))
                .corner_radius(10)
                .inner_margin(if ui.available_width() < 600. { 8 } else { 12 })
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 8.;
                    toolbar::options(ui, &mut f.criteria, applications);
                    let changed = !applications && radius(ui, &mut f.region, &mut f.radius);
                    criteria(ui, &mut f.criteria);
                    changed
                })
                .inner
        } else {
            !applications && radius_controls(ui, &mut f.region, &mut f.radius, false)
        };
        if radius_changed {
            f.radius_paused = false;
            if f.origin.is_none() {
                f.require_region =
                    self.w.profile.require_region || f.region != self.w.profile.region;
            }
        }
        for problem in f.problems() {
            ui.colored_label(ui.visuals().error_fg_color, problem);
        }
        let p = &self.w.profile;
        let restore_query = !applications
            && f.origin.is_none()
            && f.query.is_empty()
            && (p.targeted || p.require_title)
            && p.has_query();
        let has_place = p.radius > 0 || p.require_region && !p.region.trim().is_empty();
        let restore_place = f.radius_paused && has_place;
        let active = f.active();
        if !active.is_empty() || restore_query || restore_place {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(6., 5.);
                if !active.is_empty() {
                    design::hint(ui, tr!("Active filters:", "Aktive Filter:"));
                    for (label, rest) in active {
                        if filter_chip(ui, &label).clicked() {
                            f = rest;
                        }
                    }
                    if subtle_action(
                        ui,
                        tr!("Reset filters", "Filter zurücksetzen"),
                        design::MUTED,
                    )
                    .clicked()
                    {
                        f = Filter {
                            run: f.run,
                            origin: f.origin,
                            radius_paused: !applications && f.origin.is_none() && has_place,
                            region: f.region.clone(),
                            criteria: Criteria {
                                newest: f.criteria.newest,
                                alphabetical: f.criteria.alphabetical,
                                show_ignored: f.criteria.show_ignored,
                                ..Default::default()
                            },
                            ..Default::default()
                        };
                    }
                }
                if restore_query
                    && subtle_action(
                        ui,
                        tr!("Reapply search terms", "Suchbegriffe wieder anwenden"),
                        ACCENT,
                    )
                    .clicked()
                {
                    f.query.clone_from(&p.query);
                }
                if restore_place
                    && subtle_action(
                        ui,
                        if p.radius > 0 {
                            tr!("Use search radius", "Umkreis der Suche anwenden")
                        } else {
                            tr!("Use search location", "Ort der Suche anwenden")
                        },
                        ACCENT,
                    )
                    .clicked()
                {
                    f.radius_paused = false;
                    f.radius = p.radius;
                    f.require_region = p.require_region;
                }
            });
        }
        if !applications && f.origin.is_none() && self.w.profile.schedule.hours > 0 {
            self.schedule.term_input(
                ui.ctx(),
                Page::Results,
                !f.radius_paused && f.region != self.w.profile.region,
            );
        }
        if f != self.filter {
            f.page = 0;
            if self.adopt_filter(f)? {
                self.save_typing(ui.ctx(), None)?;
            }
        }
        self.refresh_view(ui.ctx().cumulative_pass_nr());

        let v = &mut self.view;
        let count = v.list.keys.len();
        let page = &mut self.filter.page;
        // A refresh while reading the details can move the selected row to
        // another page. Restore the exact row before falling back to filters.
        if let Some(PageFocus::Posting(old)) = &self.focus_content
            && let Some(n) = v.list.keys.iter().position(|k| k == old)
        {
            *page = n / PER_PAGE;
        }
        *page = (*page).min(count.saturating_sub(1) / PER_PAGE);
        ui.spacing_mut().interact_size.y = 24.;
        let mut text = if applications && v.list.counts.total > v.list.application_groups {
            let total = v.list.counts.total;
            if count == total {
                tr_format!(
                    "{total} entries for {}",
                    "{total} Einträge für {}",
                    counted(
                        v.list.application_groups,
                        tr!("Job", "Stelle"),
                        tr!("Jobs", "Stellen")
                    )
                )
            } else {
                tr_format!(
                    "{count} of {total} entries",
                    "{count} von {total} Einträgen"
                )
            }
        } else {
            v.list.counts.label(count)
        };
        if v.list.ignored > 0 {
            text.push_str(&tr_format!(
                " · {} ignored jobs hidden",
                " · {} ignoriert ausgeblendet",
                v.list.ignored
            ));
        }
        let scope =
            (!applications).then(|| list_scope(self.filter.run.and_then(|n| self.w.runs.get(n))));
        let caption = |ui: &mut Ui| {
            if let Some(scope) = &scope {
                ui.add(
                    egui::Label::new(RichText::new(scope).small().color(design::MUTED)).truncate(),
                );
            }
        };
        let width = |ui: &Ui| {
            let measure = |label: &str, font| {
                ui.painter()
                    .layout_no_wrap(label.to_owned(), font, design::MUTED)
                    .size()
                    .x
            };
            measure(&text, design::weight(ui, 15.))
                + scope.as_ref().map_or(0., |s| {
                    ui.spacing().item_spacing.x
                        + measure(s, egui::TextStyle::Small.resolve(ui.style()))
                })
        };
        if let Some(area) = count_area
            && count <= PER_PAGE
            && width(ui).ceil() + 4. <= area.width()
        {
            let mut row = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(area)
                    .layout(egui::Layout::right_to_left(egui::Align::Center)),
            );
            caption(&mut row);
            row.label(design::bold(ui, text, 15.).color(NAVY));
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.label(design::bold(ui, text, 15.).color(NAVY));
                if page_controls(
                    ui,
                    page,
                    count.div_ceil(PER_PAGE),
                    tr!("Previous", "Vorherige"),
                    tr!("More", "Weitere"),
                ) {
                    self.focus_content =
                        Some(PageFocus::Posting(v.list.keys[*page * PER_PAGE].clone()));
                }
                caption(ui);
            });
        }
        let mut go = None;
        if count == 0 {
            hairline(ui, 0);
            ui.add_space(if narrow { 4. } else { 14. });
            if v.list.text_too_long {
                design::section(
                    ui,
                    tr!("A search term is too long.", "Ein Suchwort ist zu lang."),
                );
                design::hint(
                    ui,
                    tr!(
                        "Shorten “Filter by” or clear the text filter.",
                        "Kürze die Eingabe im Feld „Filtern nach“ oder entferne den Textfilter."
                    ),
                );
            } else if v.list.counts.total > 0 {
                design::section(
                    ui,
                    tr!(
                        "No results match these filters.",
                        "Mit diesen Filtern gibt es keine Treffer."
                    ),
                );
                design::hint(
                    ui,
                    if v.list.ignored > 0 {
                        tr!(
                            "Show ignored jobs or remove individual filters.",
                            "Du kannst ignorierte Stellen einblenden oder einzelne Filter entfernen."
                        )
                    } else {
                        tr!(
                            "Remove individual filters or reset all filters.",
                            "Entferne einzelne Filter oder setze alle Filter zurück."
                        )
                    },
                );
            } else if applications {
                design::section(ui, tr!("No applications yet", "Noch keine Bewerbungen"));
                design::paragraph(
                    ui,
                    tr!(
                        "Saved jobs and drafts appear here. After applying, add replies and appointments.",
                        "Sobald du eine Stelle merkst oder einen Entwurf beginnst, findest du sie hier. Nach dem Versand kannst du Antworten und Termine nachtragen."
                    ),
                );
                if design::primary(ui, tr!("Go to results", "Zu den Treffern")) {
                    go = Some(Page::Results);
                }
            } else if self.filter.run.is_some() {
                design::section(
                    ui,
                    if self.filter.fresh {
                        tr!(
                            "No new jobs in this run",
                            "Keine neuen Stellen in diesem Lauf"
                        )
                    } else {
                        tr!("No results in this run", "Keine Treffer in diesem Lauf")
                    },
                );
                if self.filter.origin.is_none()
                    && ui
                        .button(tr!("View search history", "Suchverlauf ansehen"))
                        .clicked()
                {
                    go = Some(Page::History);
                }
            } else {
                design::section(ui, tr!("No results yet", "Noch keine Treffer"));
                design::paragraph(
                    ui,
                    tr!(
                        "Start a search or try the app with three sample jobs.",
                        "Starte eine Suche oder probiere die App mit drei Beispielstellen aus."
                    ),
                );
                if design::primary(ui, tr!("Back to search", "Zur Suche")) {
                    go = Some(Page::Search);
                }
            }
        } else if !narrow {
            ui.add_space(2.);
        }
        let first = *page * PER_PAGE;
        if v.saved.get(&self.page) != Some(&self.filter) {
            v.saved.insert(self.page, self.filter.clone());
        }
        if let Some(page) = go {
            if page == Page::History {
                self.return_to_run();
            } else {
                self.open_page(page);
            }
            return Ok(());
        }
        if applications {
            if let Some(key) = self.application_rows(ui, first) {
                self.select_row(key);
            } else if self.focus_content.take().is_some() {
                // Initial keyboard focus and the fallback if a posting disappeared.
                term.request_focus();
                term.scroll_to_me(None);
            }
            return Ok(());
        }
        let groups = self.w.groups();
        let c = &self.filter.criteria;
        let mut select = None;
        for (n, key) in v.list.keys.iter().enumerate().skip(first).take(PER_PAGE) {
            let undated_head = n == v.list.undated.max(first);
            if undated_head {
                if n > first {
                    ui.add_space(6.);
                }
                ui.label(
                    design::bold(
                        ui,
                        tr!("No posting date", "Ohne Veröffentlichungsdatum"),
                        15.,
                    )
                    .color(design::MUTED),
                );
            }
            // The list may be one frame older than the entries.
            let Some(e) = self.w.entries.get(key) else {
                continue;
            };
            let d = &e.job.details;
            let (overview, pay) = v.read.entry(key.clone()).or_insert_with(|| {
                let facts = e.read_facts();
                let pay = d.source_salary().unwrap_or(&facts.salary).to_owned();
                (e.job.summary_for_list(&facts), pay)
            });
            let others = groups.get(key).map_or(&[][..], |g| g.as_slice());
            let tracker = &self.w.entries[&self.w.tracker(key)];
            let status = self.w.task_status(key);
            posting_row_with_divider(ui, e.employer(), n > first && !undated_head, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let help = tr!(
                        "Open job and application details",
                        "Stelle und Bewerbungsdetails öffnen"
                    );
                    let title = design::rich_link(
                        ui,
                        design::bold(ui, posting_title(&e.job, e.initiative), 19.)
                            .color(ACCENT)
                            .underline(),
                        true,
                    )
                    .on_hover_text(help);
                    ui.ctx()
                        .accesskit_node_builder(title.id, |node| node.set_description(help));
                    if matches!(&self.focus_content, Some(PageFocus::Posting(old))
                            if old == key || others.contains(old))
                    {
                        title.request_focus();
                        title.scroll_to_me(None);
                        self.focus_content = None;
                    }
                    if title.clicked() {
                        select = Some(key.clone());
                    }
                    let fresh = v.fresh.contains(key) || others.iter().any(|k| v.fresh.contains(k));
                    let unclear = status == "Versand prüfen";
                    if status != "Neu" {
                        status_badge(ui, status);
                    }
                    let draft = matches!(status, "Neu" | "Merkliste" | "In Arbeit")
                        && apply::draft_section(e).is_some();
                    if draft {
                        status_badge(ui, applications::DRAFT);
                    } else if !fresh && status == "Neu" {
                        status_badge(ui, status);
                    }
                    if fresh {
                        if unclear || draft {
                            design::hint(ui, tr!("newly found", "neu gefunden"));
                        } else {
                            design::badge(
                                ui,
                                tr!("newly found", "neu gefunden"),
                                design::Tone::Success,
                            );
                        }
                    }
                    if e.job.excerpt() {
                        design::badge(ui, tr!("Job lead", "Suchhinweis"), design::Tone::Neutral);
                    }
                    let score =
                        tr_format!("Profile match: {}%", "Passung zum Profil: {} %", e.score);
                    let font = egui::TextStyle::Small.resolve(ui.style());
                    let width = ui
                        .painter()
                        .layout_no_wrap(score.clone(), font, design::MUTED)
                        .size()
                        .x;
                    let room = ui.available_size_before_wrap().x;
                    if room > width + 1. {
                        ui.add_space(room - width - 1.);
                    } else {
                        ui.end_row();
                    }
                    ui.label(RichText::new(score).small().color(design::MUTED))
                        .on_hover_text(e.reasons.join("\n"));
                });
                let location = e.job.effective_location();
                if employer_line(
                    ui,
                    &e.employer_label(),
                    &format!(
                        "  ·  {}  ·  {}  ·  {}",
                        if location.is_empty() {
                            tr!("Location not specified", "Ort nicht angegeben")
                        } else {
                            &location
                        },
                        crate::language::label(&e.job.source),
                        crate::language::label(e.job.mode().label())
                    ),
                ) {
                    select = Some(key.clone());
                }
                if d.expired()
                    || e.closed
                    || !e.missing_since.is_empty()
                    || !e.changed_on.is_empty()
                    || !e.details_changed_on.is_empty()
                {
                    ui.horizontal_wrapped(|ui| {
                        let error = ui.visuals().error_fg_color;
                        let warn = ui.visuals().warn_fg_color;
                        if d.expired() {
                            ui.colored_label(error, tr!("expired", "abgelaufen"));
                        } else if e.closed {
                            ui.colored_label(error, tr!("closed", "geschlossen"));
                        }
                        if !e.missing_since.is_empty() {
                            ui.colored_label(
                                error,
                                tr_format!(
                                    "missing since {}",
                                    "nicht mehr gefunden seit {}",
                                    e.missing_since
                                ),
                            );
                        }
                        if !e.changed_on.is_empty() {
                            ui.colored_label(
                                warn,
                                tr_format!(
                                    "Text change detected on {}",
                                    "Textänderung erkannt am {}",
                                    e.changed_on
                                ),
                            );
                        }
                        if !e.details_changed_on.is_empty() {
                            ui.colored_label(
                                warn,
                                tr_format!(
                                    "Location, pay or deadline changed on {}",
                                    "Ort, Vergütung oder Frist geändert am {}",
                                    e.details_changed_on
                                ),
                            );
                        }
                    });
                }
                if !tracker.follow_up.is_empty() || !tracker.next_task.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        if !tracker.follow_up.is_empty() {
                            if details::date(&tracker.follow_up).is_some() {
                                ui.label(
                                    design::bold(
                                        ui,
                                        tr_format!(
                                            "Follow-up: {}",
                                            "Wiedervorlage: {}",
                                            tracker.follow_up
                                        ),
                                        15.,
                                    )
                                    .color(NAVY),
                                );
                            } else {
                                ui.colored_label(
                                    ui.visuals().warn_fg_color,
                                    tr_format!(
                                        "Check follow-up: {}",
                                        "Wiedervorlage prüfen: {}",
                                        tracker.follow_up
                                    ),
                                );
                            }
                        }
                        if !tracker.follow_up.is_empty() && !tracker.next_task.is_empty() {
                            design::hint(ui, "·");
                        }
                        if !tracker.next_task.is_empty() {
                            ui.label(
                                RichText::new(tr_format!(
                                    "Next task: {}",
                                    "Nächste Aufgabe: {}",
                                    tracker.next_task
                                ))
                                .size(15.)
                                .color(NAVY),
                            );
                        }
                    });
                }
                note_preview(ui, &tracker.notes);
                if !overview.is_empty() {
                    design::hint(ui, overview.as_str());
                }
                let salary = Salary::parse(pay);
                if let Some(s) = &salary
                    && !s.converted().is_empty()
                {
                    design::hint(ui, s.converted());
                }
                if !pay.is_empty()
                    && amount(&c.min_salary).is_some()
                    && salary.is_none_or(|s| s.currency != currency(c))
                {
                    design::hint(
                        ui,
                        tr!(
                            "Cannot compare pay with minimum salary",
                            "Vergütung nicht mit dem Mindestgehalt vergleichbar"
                        ),
                    );
                }
                attribution(ui, &e.job, e.board.as_ref());
                if !others.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        design::hint(
                            ui,
                            tr!(
                                "Possible duplicate, counted once here:",
                                "Vermutlich dieselbe Stelle, hier einmal gezählt:"
                            ),
                        );
                        for other in others {
                            let source = &self.w.entries[other];
                            let status = self.w.task_status(other);
                            let label = details::source_label(source, status);
                            if design::link(ui, &label).clicked() {
                                select = Some(other.clone());
                            }
                        }
                    });
                }
            });
        }
        drop(groups);
        if let Some(key) = select {
            self.select_row(key);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Pos2, RawInput, Rect, Shape};

    #[test]
    fn employer_initial_is_centered_decorative_and_only_shown_when_known_and_wide() {
        let ctx = egui::Context::default();
        style(&ctx);
        ctx.enable_accesskit();
        for width in [820., 425.] {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(width, 420.))),
                ..Default::default()
            };
            let out = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    for name in ["„a\u{308}hre“", "Siehe Anzeige"] {
                        let job = Job {
                            company: name.into(),
                            ..Default::default()
                        };
                        posting_row(ui, job.employer_name(None), |ui| {
                            ui.label("Stellentitel");
                            ui.label(job.reminder_employer(None));
                        });
                    }
                });
            });
            let initials: Vec<_> = out
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    Shape::Text(t) if t.galley.text().chars().count() == 1 => Some(t),
                    _ => None,
                })
                .collect();
            if width == 425. {
                assert!(initials.is_empty());
                continue;
            }
            assert_eq!(initials.len(), 1);
            assert_eq!(initials[0].galley.text(), "Ä");
            let ink = initials[0].visual_bounding_rect();
            assert!(out.shapes.iter().any(|s| matches!(&s.shape, Shape::Rect(r)
                if r.rect.width() == r.rect.height() && r.rect.contains_rect(ink)
                    && r.rect.center().distance(ink.center()) < 1.)));
            let tree = out.platform_output.accesskit_update.unwrap();
            assert!(
                !tree
                    .nodes
                    .iter()
                    .any(|(_, n)| n.value() == Some("Ä") || n.label() == Some("Ä"))
            );
        }
    }

    fn frame(app: &mut App, ctx: &egui::Context, events: Vec<egui::Event>) -> Vec<(String, Pos2)> {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, [1180., 1600.].into())),
            events,
            ..Default::default()
        };
        let out = ctx.run(input, |ctx| app.render(ctx));
        assert!(app.error.is_empty(), "{}", app.error);
        out.shapes
            .into_iter()
            .filter_map(|s| match s.shape {
                Shape::Text(t) => Some((
                    t.galley.text().to_string(),
                    t.visual_bounding_rect().center(),
                )),
                _ => None,
            })
            .collect()
    }

    fn click(app: &mut App, ctx: &egui::Context, label: &str) {
        let items = frame(app, ctx, vec![]);
        let pos = items.iter().find(|(s, _)| s == label);
        let pos = pos
            .unwrap_or_else(|| panic!("{label} missing: {items:?}"))
            .1;
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        frame(app, ctx, vec![egui::Event::PointerMoved(pos), button(true)]);
        frame(app, ctx, vec![button(false)]);
    }

    fn sees(app: &mut App, ctx: &egui::Context, label: &str) -> bool {
        frame(app, ctx, vec![]).iter().any(|(s, _)| s == label)
    }

    fn add(app: &mut App, title: &str, source: &str, change: impl Fn(&mut Job)) -> String {
        let mut job = Job {
            id: title.into(),
            source: source.into(),
            title: title.into(),
            company: "Klinik".into(),
            ..Default::default()
        };
        change(&mut job);
        app.w.add(job, Some(Source::new(source, ""))).unwrap()
    }

    #[test]
    fn a_long_text_filter_explains_the_problem_and_can_be_cleared() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let ctx = egui::Context::default();
        let mut app = App::new(Store::open(dir.path())?, false)?;
        app.new_name = "Test".into();
        app.create()?;
        let key = add(&mut app, "Pflege", "Lever", |_| ());
        app.w.entries.get_mut(&key).unwrap().status = "Beworben".into();
        for page in [Page::Results, Page::Applications] {
            app.open_page(page);
            let text = format!("Pflege {}", "ß".repeat(40_000));
            app.apply_filter(Filter {
                text: text.clone(),
                ..Default::default()
            })?;
            let active = app.filter.active();
            assert!(active[0].0.ends_with('…'));
            assert!(sees(&mut app, &ctx, "Ein Suchwort ist zu lang."));
            assert_eq!(app.row_count(), 0);
            assert_eq!(app.filter.text, text);
            click(&mut app, &ctx, &format!("{} ×", active[0].0));
            assert!(app.filter.text.is_empty());
            assert!(sees(&mut app, &ctx, "Pflege"));
            assert_eq!(app.row_count(), 1);
        }
        Ok(())
    }

    #[test]
    fn filters_survive_restart_and_never_hide_applications() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let ctx = egui::Context::default();
        let mut app = App::new(Store::open(dir.path())?, false)?;
        app.new_name = "Test".into();
        app.create()?;
        add(&mut app, "Alt", "Lever", |j| {
            j.work_mode = Some(Mode::Onsite);
            j.details.expires = "2020-01-01".into();
        });
        add(&mut app, "Unklar", "Lever", |_| ());
        app.w
            .entries
            .values_mut()
            .for_each(|e| e.status = "Beworben".into());
        app.page = Page::Results;
        assert!(sees(&mut app, &ctx, "abgelaufen"));
        assert!(sees(&mut app, &ctx, "2 Stellen"));
        click(&mut app, &ctx, "Weitere Filter");
        click(&mut app, &ctx, "Remote oder hybrid");
        assert!(sees(&mut app, &ctx, "1 von 2 Stellen"));
        assert!(sees(&mut app, &ctx, "Unklar") && !sees(&mut app, &ctx, "Alt"));
        app.page = Page::Applications;
        app.filter = Filter::default();
        assert!(sees(&mut app, &ctx, "2 Stellen"));
        app.db.save_run(
            app.id,
            &app.w,
            &Run {
                keys: app.w.entries.keys().cloned().collect(),
                ..Default::default()
            },
        )?;
        drop(app);
        let mut app = App::new(Store::open(dir.path())?, false)?;
        app.page = Page::Results;
        assert!(sees(&mut app, &ctx, "1 von 2 Stellen"));
        click(&mut app, &ctx, "Remote oder hybrid ×");
        assert!(sees(&mut app, &ctx, "2 Stellen"));
        assert!(!app.db.load(app.id)?.profile.criteria.remote);
        Ok(())
    }

    #[test]
    fn newest_first_separates_undated_and_links_repeats() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let ctx = egui::Context::default();
        let mut app = App::new(Store::open(dir.path())?, false)?;
        app.new_name = "Test".into();
        app.create()?;
        app.w.profile.criteria.newest = true;
        app.w.profile.query = "Ohne".into();
        app.w.profile.criteria.show_ignored = true;
        add(&mut app, "Ohne Datum", "Lever", |_| ());
        add(&mut app, "Alt", "Lever", |j| {
            j.details.published = "2026-01-01".into()
        });
        add(&mut app, "Neu A", "Lever", |j| {
            j.details.published = "2026-12-01".into()
        });
        let other = add(&mut app, "Neu A (m/w/d)", "Personio", |j| {
            j.details.published = "2026-11-01".into();
        });
        app.page = Page::Results;
        let items = frame(&mut app, &ctx, vec![]);
        let y = |label: &str| items.iter().find(|(s, _)| s == label).unwrap().1.y;
        // Two sources of one job share a card.
        assert!(!items.iter().any(|(s, _)| s == "Neu A (m/w/d)"));
        assert!(y("Neu A") < y("Alt"));
        assert!(y("Alt") < y("Ohne Veröffentlichungsdatum"));
        assert!(y("Ohne Veröffentlichungsdatum") < y("Ohne Datum"));
        // A status change made outside the list shows up on return.
        click(&mut app, &ctx, "Alt");
        assert!(app.selected.is_some());
        let key = app.selected.clone().unwrap();
        app.w.entries.get_mut(&key).unwrap().status = "Ignoriert".into();
        app.filter.stage = "Neu".into();
        app.select(None);
        assert!(sees(&mut app, &ctx, "2 von 3 Stellen"));
        click(&mut app, &ctx, "Personio · Neu");
        assert_eq!(app.selected, Some(other));
        Ok(())
    }

    #[test]
    fn ignored_jobs_are_counted_and_the_review_follows_the_list() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let ctx = egui::Context::default();
        let mut app = App::new(Store::open(dir.path())?, false)?;
        app.new_name = "Test".into();
        app.create()?;
        app.w.profile.criteria.newest = true;
        app.w.profile.query = "Koch".into();
        let mut keys = Vec::new();
        for (title, date, expires) in [
            ("Koch A", "2026-12-04", ""),
            ("Koch B", "2026-12-03", ""),
            ("Koch C", "2026-12-02", "2020-01-01"),
            ("Helfer", "2026-12-01", ""),
        ] {
            keys.push(add(&mut app, title, "Lever", |j| {
                j.details.published = date.into();
                j.details.expires = expires.into();
            }));
        }
        app.page = Page::Results;
        frame(&mut app, &ctx, vec![]);
        app.w.entries.get_mut(&keys[1]).unwrap().status = "Ignoriert".into();
        // Neither the expired job nor one that was already decided.
        assert_eq!(app.next_new(&keys[0]).as_ref(), Some(&keys[3]));
        assert_eq!(app.next_new(&keys[3]).as_ref(), Some(&keys[0]));
        app.view.basis = None;
        assert!(sees(
            &mut app,
            &ctx,
            "3 von 4 Stellen · 1 ignoriert ausgeblendet"
        ));
        assert!(!sees(&mut app, &ctx, "Koch B"));
        click(&mut app, &ctx, "Weitere Filter");
        click(&mut app, &ctx, "Ignorierte zeigen");
        assert!(sees(&mut app, &ctx, "4 Stellen") && sees(&mut app, &ctx, "Koch B"));
        app.w.profile.criteria.min_score = 50;
        assert!(sees(&mut app, &ctx, "3 von 4 Stellen") && !sees(&mut app, &ctx, "Helfer"));
        Ok(())
    }

    #[test]
    fn scheduled_hints_are_named_on_the_notice_list_and_history_buttons() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let ctx = egui::Context::default();
        let mut app = App::new(Store::open(dir.path())?, false)?;
        app.new_name = "Test".into();
        app.create()?;
        app.w.profile.schedule.min_score = 0;
        let a = add(&mut app, "Pflege", "SearXNG", |_| ());
        let b = add(&mut app, "Hilfe", "SearXNG", |_| ());
        let mut keys = vec![a.clone(), b.clone()];
        keys.sort();
        let run = Run {
            scheduled: true,
            fresh: keys.clone(),
            keys,
            ..Default::default()
        };
        app.schedule.finished(&run, &app.w);
        app.w.runs.push(run);
        app.page = Page::History;
        let items = frame(&mut app, &ctx, vec![]);
        assert!(
            items
                .iter()
                .any(|(s, _)| s.starts_with("2 neue Suchhinweise · geplante Suche"))
        );
        assert!(sees(&mut app, &ctx, "Nur neue Treffer anzeigen"));
        // A full posting can replace an excerpt while the notice is open.
        app.w.entries.get_mut(&b).unwrap().job.source = "Lever".into();
        assert!(sees(&mut app, &ctx, "Neue Treffer ansehen"));
        app.w.entries.get_mut(&b).unwrap().job.source = "SearXNG".into();
        click(&mut app, &ctx, "Neue Suchhinweise ansehen");
        assert!(sees(&mut app, &ctx, "2 Suchhinweise"));
        app.filter.text = "Pflege".into();
        assert!(sees(&mut app, &ctx, "1 von 2 Suchhinweisen"));
        app.w.entries.get_mut(&a).unwrap().status = "Merkliste".into();
        assert!(sees(&mut app, &ctx, "Merkliste"));
        assert!(sees(&mut app, &ctx, "neu gefunden"));

        app.w.entries.get_mut(&b).unwrap().job.source = "Lever".into();
        app.page = Page::History;
        click(&mut app, &ctx, "Nur neue Treffer anzeigen");
        assert!(sees(&mut app, &ctx, "2 Treffer"));
        Ok(())
    }

    #[test]
    fn filters_stay_with_their_list_and_marks_are_shown() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let ctx = egui::Context::default();
        let mut app = App::new(Store::open(dir.path())?, false)?;
        app.new_name = "Test".into();
        app.create()?;
        let key = add(&mut app, "Koch", "SearXNG", |_| ());
        add(&mut app, "Kellner", "Lever", |_| ());
        app.w.runs.push(Run {
            fresh: vec![key.clone()],
            ..Default::default()
        });
        let e = app.w.entries.get_mut(&key).unwrap();
        e.changed_on = "2026-12-24".into();
        e.details_changed_on = "2026-12-22".into();
        e.job.details.updated = "2026-12-23".into();
        e.missing_since = "2026-12-25".into();
        app.page = Page::Results;
        let items = frame(&mut app, &ctx, vec![]);
        // Only the second card has the ordinary status beside its title.
        assert_eq!(items.iter().filter(|(s, _)| s == "Neu").count(), 1);
        for mark in [
            "neu gefunden",
            "Textänderung erkannt am 2026-12-24",
            "Ort, Vergütung oder Frist geändert am 2026-12-22",
            "nicht mehr gefunden seit 2026-12-25",
            "Suchhinweis",
        ] {
            assert!(sees(&mut app, &ctx, mark), "{mark}");
        }
        assert!(
            frame(&mut app, &ctx, vec![])
                .iter()
                .any(|(s, _)| s.contains("Aktualisiert laut Quelle: 2026-12-23"))
        );
        app.filter.text = "Koch".into();
        app.filter.stage = "Neu".into();
        assert!(sees(&mut app, &ctx, "1 von 2 Treffern"));
        click(&mut app, &ctx, "Bewerbungen");
        assert!(app.filter.text.is_empty() && app.filter.stage.is_empty());
        click(&mut app, &ctx, "Treffer");
        assert_eq!(
            (app.filter.text.as_str(), app.filter.stage.as_str()),
            ("Koch", "Neu")
        );
        Ok(())
    }

    #[test]
    fn radius_filters_rates_and_asks_for_the_right_place() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let ctx = egui::Context::default();
        let mut app = App::new(Store::open(dir.path())?, false)?;
        app.new_name = "Test".into();
        app.create()?;
        app.w.profile.query = "Koch".into();
        app.w.profile.region = "Köln".into();
        app.w.profile.radius = 25;
        let mut keys = Vec::new();
        for place in ["Leverkusen", "Hürth", "Berlin"] {
            keys.push(add(&mut app, &format!("Koch {place}"), "Lever", |j| {
                j.location = place.into()
            }));
        }
        app.page = Page::Results;
        assert!(sees(&mut app, &ctx, "2 von 3 Stellen"));
        assert!(sees(&mut app, &ctx, "Koch Hürth") && !sees(&mut app, &ctx, "Koch Berlin"));
        assert_eq!(app.w.entries[&keys[0]].score, 100);
        app.w.profile.region = "Neustadt".into();
        for title in ["Koch vor Ort", "Bäcker vor Ort"] {
            add(&mut app, title, "Lever", |j| {
                j.location = "Neustadt an der Weinstraße".into()
            });
        }
        assert!(sees(
            &mut app,
            &ctx,
            "„Neustadt“ gibt es mehrfach. Gemeint ist:"
        ));
        click(
            &mut app,
            &ctx,
            "Neustadt an der Weinstraße · 67433, Rheinland-Pfalz",
        );
        assert_eq!(app.w.profile.region, "Neustadt an der Weinstraße");
        assert!(sees(&mut app, &ctx, "Koch vor Ort"));
        assert!(!sees(&mut app, &ctx, "Bäcker vor Ort"));
        assert!(sees(&mut app, &ctx, "Suche: Koch ×"));
        // Rated and saved with the new place.
        let saved = app.db.load(app.id)?;
        assert_eq!(saved.profile.region, "Neustadt an der Weinstraße");
        assert!(saved.entries[&keys[0]].score < 100);
        Ok(())
    }
}
