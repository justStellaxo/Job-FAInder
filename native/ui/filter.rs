use super::{RichText, Ui, describe_combo, design, egui, reveal_focus, row_combo};
#[cfg(test)]
use crate::model::Job;
use crate::model::{
    Criteria, Entry, LANGUAGES, Mode, geo, parse_date,
    salary::{self, Salary},
};
use chrono::{Days, Local, NaiveDate};
use regex::{Regex, RegexBuilder};
use std::{cell::LazyCell, collections::BTreeSet};

type Classes = &'static [(&'static str, &'static [&'static str])];

pub(super) const HOURS: Classes = &[
    ("Vollzeit", &["vollzeit", "fulltime", "volloder", "fullor"]),
    ("Teilzeit", &["teilzeit", "parttime", "minijob"]),
];
pub(super) const CONTRACTS: Classes = &[
    (
        "Unbefristet",
        &["unbefristet", "permanent", "festanstellung"],
    ),
    ("Befristet", &["befristet", "temporary", "fixedterm"]),
    (
        "Praktikum oder Werkstudium",
        &["praktik", "internship", "werkstud", "workingstudent"],
    ),
    (
        "Ausbildung",
        &["ausbildung", "auszubildend", "azubi", "apprentice"],
    ),
    (
        "Freie Mitarbeit",
        &["freelance", "freiberuf", "freiemitarbeit", "contractor"],
    ),
];
pub(super) const AGES: &[(u32, &str)] = &[
    (0, "Beliebiges Datum"),
    (1, "Seit gestern"),
    (7, "Letzte 7 Tage"),
    (14, "Letzte 14 Tage"),
    (30, "Letzte 30 Tage"),
    (90, "Letzte 90 Tage"),
];

pub(super) const SCORES: &[(u32, &str)] = &[
    (0, "Jede Passung"),
    (25, "Passung ab 25 %"),
    (50, "Passung ab 50 %"),
    (70, "Passung ab 70 %"),
    (85, "Passung ab 85 %"),
];
const RADII: &[u32] = &[0, 10, 25, 50, 100, 200];

fn preview(input: &str) -> String {
    let mut chars = input.trim().chars();
    let mut preview: String = chars.by_ref().take(64).collect();
    if chars.next().is_some() {
        preview.push('…');
    }
    preview
}

fn radius_label(km: u32) -> String {
    if km == 0 {
        tr!("City name only", "Nur Ortsname").into()
    } else {
        format!("{km} km")
    }
}

/// Radius around the places of `region`, with a choice where a name is ambiguous.
/// Returns whether one of the two values changed.
pub(super) fn radius(ui: &mut Ui, region: &mut String, km: &mut u32) -> bool {
    radius_controls(ui, region, km, true)
}

/// Keep the distance editable beside an ambiguous or missing place even
/// when the rest of the filters are closed.
pub(super) fn radius_controls(
    ui: &mut Ui,
    region: &mut String,
    km: &mut u32,
    expanded: bool,
) -> bool {
    let targets = geo::targets(region);
    let needs_choice = targets.iter().any(|t| t.places.len() > 1);
    let no_center = *km > 0 && (targets.is_empty() || targets.iter().any(|t| t.places.is_empty()));
    if !expanded && !needs_choice && !no_center {
        return false;
    }
    let before = *km;
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(tr!("Radius", "Umkreis"))
                .small()
                .color(design::MUTED),
        );
        let combo = row_combo(ui, "radius", &radius_label(*km)).show_ui(ui, |ui| {
            for &value in RADII {
                ui.selectable_value(km, value, radius_label(value));
            }
            reveal_focus(ui);
        });
        describe_combo(
            &combo.response,
            tr!("Radius", "Umkreis"),
            &radius_label(*km),
        );
        design::inline_hint(
            ui,
            tr!(
                "Location data: GeoNames (CC BY 4.0)",
                "Ortsdaten: GeoNames (CC BY 4.0)"
            ),
        );
    });
    let km = *km;
    if km > 0 && targets.is_empty() {
        ui.colored_label(
            ui.visuals().warn_fg_color,
            tr!(
                "Enter a city or postal code in “Location or region” to use a radius.",
                "Für den Umkreis fehlt ein Ort oder eine Postleitzahl unter „Ort oder Region“."
            ),
        );
    }
    let mut chosen = None;
    for t in &targets {
        if km == 0 && t.places.len() < 2 {
            continue;
        }
        match t.places[..] {
            [] if t.is_area() => design::hint(
                ui,
                tr_format!(
                    "“{}” covers the full area without a radius.",
                    "„{}“ zählt als ganze Fläche, ohne Umkreis.",
                    t.name
                ),
            ),
            [] => design::hint(
                ui,
                tr_format!(
                    "“{}” is missing from the location data. Only text will be compared.",
                    "„{}“ steht nicht in den Ortsdaten und wird nur als Text verglichen.",
                    t.name
                ),
            ),
            [p] => design::hint(
                ui,
                tr_format!(
                    "Within {km} km of {}",
                    "{km} km Luftlinie um {}",
                    t.describe(p)
                ),
            ),
            _ => {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(6., 5.);
                    ui.spacing_mut().button_padding = egui::vec2(10., 3.);
                    ui.spacing_mut().interact_size.y = 26.;
                    let fill = ui.visuals().faint_bg_color;
                    let widgets = &mut ui.visuals_mut().widgets;
                    widgets.inactive.weak_bg_fill = fill;
                    widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, design::LINE);
                    ui.label(design::bold(
                        ui,
                        tr_format!(
                            "Several matches for “{}”. Choose one:",
                            "„{}“ gibt es mehrfach. Gemeint ist:",
                            t.name
                        ),
                        15.,
                    ));
                    for p in t.places.iter().take(8) {
                        if ui
                            .add(
                                egui::Button::new(RichText::new(t.describe(p)).small())
                                    .corner_radius(13.)
                                    .wrap(),
                            )
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            chosen = Some((t.range.clone(), t.choice(p)));
                        }
                    }
                    if t.places.len() > 8 {
                        design::hint(
                            ui,
                            tr!(
                                "Otherwise, add a postal code or state.",
                                "Sonst Postleitzahl oder Bundesland ergänzen."
                            ),
                        );
                    }
                });
            }
        }
    }
    if let Some((range, name)) = chosen {
        region.replace_range(range, &name);
        true
    } else {
        before != km
    }
}

/// Whether the source names the wanted class; `None` if it names none of them.
fn classified(text: &str, wanted: &str, classes: Classes) -> Option<bool> {
    let intern = text
        .split(|c: char| !c.is_alphanumeric())
        .any(|w| w.eq_ignore_ascii_case("intern"));
    // "Contract" alone is a temporary job, "permanent contract" is not.
    let contract = text
        .split([',', ';', '/', '|'])
        .any(|s| s.trim().eq_ignore_ascii_case("contract"));
    let mut text: String = text
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect();
    if intern {
        text.push_str(" internship");
    }
    if contract {
        text.push_str(" temporary");
    }
    let limited = text.replace("unbefristet", "");
    let mut known = false;
    for (label, words) in classes {
        let text = if *label == "Befristet" {
            &limited
        } else {
            &text
        };
        if words.iter().any(|w| text.contains(w)) {
            known = true;
            if *label == wanted {
                return Some(true);
            }
        }
    }
    known.then_some(false)
}

/// "de-AT" and "German" are German, "en-DE" is not.
fn speaks(text: &str, wanted: &str) -> Option<bool> {
    let words = LANGUAGES.iter().find(|(label, _)| *label == wanted)?.1;
    let text = text.to_lowercase();
    let mut named = text
        .split([',', ';', '/', '|', ' '])
        .filter_map(|s| s.split(['-', '_']).next())
        .filter(|s| !s.is_empty())
        .peekable();
    named.peek()?;
    Some(named.any(|s| words.contains(&s)))
}

/// Results retain the chosen filters per profile, applications have an independent view.
/// Only runs reopened from history or a notice start without profile filters.
#[derive(Default, Clone, PartialEq)]
pub(super) struct Filter {
    pub text: String,
    pub stage: String,
    pub run: Option<usize>,
    /// Within `run`, only jobs it found for the first time.
    pub fresh: bool,
    /// Reopened runs have their own filters. Editing these must not change the
    /// search profile or hide the jobs promised by the notice.
    pub origin: Option<super::history::Origin>,
    /// Ignoring the radius for this list does not change the next search.
    pub radius_paused: bool,
    /// The displayed search can be paused independently of role and place
    /// settings used by the next run. History and applications start empty.
    pub query: String,
    pub page: usize,
    pub criteria: Criteria,
    /// A mandatory place also filters at 0 km. When paused, only the
    /// current list is broadened. Neither the ranking nor future searches change.
    pub require_region: bool,
    pub radius: u32,
    pub region: String,
}

/// A filter prepared for many jobs.
pub(super) struct Matcher<'a> {
    criteria: &'a Criteria,
    words: Result<Vec<Regex>, regex::Error>,
    cutoff: Option<NaiveDate>,
    minimum: Option<f64>,
    region: Option<geo::Region>,
    require_region: bool,
    match_search: bool,
}

impl Filter {
    pub fn matcher(&self) -> Matcher<'_> {
        // Each term is required. Normalize spelling before removing duplicates
        // so "Süd sued SÜD" takes one search through each description.
        let patterns: BTreeSet<_> = self
            .text
            .split_whitespace()
            .map(|w| {
                let mut pattern = regex::escape(w).to_lowercase();
                for (umlaut, plain) in [("ä", "ae"), ("ö", "oe"), ("ü", "ue"), ("ß", "ss")] {
                    pattern = pattern
                        .replace(umlaut, plain)
                        .replace(plain, &format!("(?:{umlaut}|{plain})"));
                }
                pattern
            })
            .collect();
        let words = patterns
            .iter()
            .map(|pattern| {
                RegexBuilder::new(pattern)
                    .case_insensitive(true)
                    .size_limit(10_000_000)
                    .build()
            })
            .collect();
        Matcher {
            criteria: &self.criteria,
            words,
            cutoff: self.cutoff(),
            minimum: salary::amount(&self.criteria.min_salary),
            require_region: self.require_region,
            match_search: !self.query.is_empty(),
            region: (self.radius > 0 || self.require_region)
                .then(|| geo::Region::new(&self.region, self.radius))
                .flatten(),
        }
    }

    #[cfg(test)]
    fn includes(&self, job: &Job) -> bool {
        self.matcher().includes(&Entry {
            job: job.clone(),
            ..Default::default()
        })
    }

    fn cutoff(&self) -> Option<NaiveDate> {
        let c = &self.criteria;
        let recent = (c.days > 0)
            .then(|| {
                Local::now()
                    .date_naive()
                    .checked_sub_days(Days::new(c.days.into()))
            })
            .flatten();
        recent.max(parse_date(&c.since))
    }

    /// Hints for input that cannot be read and is therefore not applied.
    pub fn problems(&self) -> Vec<&'static str> {
        let c = &self.criteria;
        let mut out = Vec::new();
        if !c.since.trim().is_empty() && parse_date(&c.since).is_none() {
            out.push(tr!(
                "Invalid date. Filter skipped. Example: 2027-01-15 or 15.01.2027",
                "Datum nicht lesbar und nicht angewendet. Beispiel: 2027-01-15 oder 15.01.2027"
            ));
        }
        if !c.min_salary.trim().is_empty() && salary::amount(&c.min_salary).is_none() {
            out.push(tr!(
                "Invalid minimum salary. Filter skipped. Example: 50000",
                "Mindestgehalt nicht lesbar und nicht angewendet. Beispiel: 50.000"
            ));
        }
        out
    }

    /// Active filters, each with the filter that remains once it is removed.
    pub fn active(&self) -> Vec<(String, Filter)> {
        let mut out = Vec::new();
        let mut chip = |label: String, clear: fn(&mut Filter)| {
            let mut rest = Filter {
                page: 0,
                ..self.clone()
            };
            clear(&mut rest);
            out.push((label, rest));
        };
        let c = &self.criteria;
        if !self.text.trim().is_empty() {
            // The input retains the full text. Leave the removal control in reach.
            let preview = preview(&self.text);
            chip(format!("Text: {preview}"), |f| f.text.clear());
        }
        if !self.stage.is_empty() {
            chip(
                format!("Status: {}", crate::language::label(&self.stage)),
                |f| f.stage.clear(),
            );
        }
        if !self.query.is_empty() {
            chip(
                tr_format!("Search: {}", "Suche: {}", preview(&self.query)),
                |f| f.query.clear(),
            );
        }
        if (self.radius > 0 || self.require_region) && !self.region.trim().is_empty() {
            let label = if self.radius > 0 {
                tr_format!("Radius: {}", "Umkreis: {}", radius_label(self.radius))
            } else {
                tr_format!("Location: {}", "Ort: {}", preview(&self.region))
            };
            chip(label, |f| {
                f.require_region = false;
                f.radius = 0;
                f.radius_paused = f.origin.is_none();
            });
        }
        if c.min_score > 0 {
            chip(
                tr_format!("At least {}%", "Passung ab {} %", c.min_score),
                |f| f.criteria.min_score = 0,
            );
        }
        if !c.level.is_empty() {
            chip(
                tr_format!("Level: {}", "Stufe: {}", crate::language::label(&c.level)),
                |f| f.criteria.level.clear(),
            );
        }
        if c.remote {
            chip(tr!("Remote or hybrid", "Remote oder hybrid").into(), |f| {
                f.criteria.remote = false
            });
        }
        if c.remote_only {
            chip(
                tr!("Remote only", "Nur als remote eingestuft").into(),
                |f| f.criteria.remote_only = false,
            );
        }
        if c.active_only {
            chip(tr!("Active jobs only", "Nur aktive Stellen").into(), |f| {
                f.criteria.active_only = false
            });
        }
        if !c.source.is_empty() {
            chip(
                tr_format!(
                    "Source: {}",
                    "Quelle: {}",
                    crate::language::label(&c.source)
                ),
                |f| f.criteria.source.clear(),
            );
        }
        if c.days > 0 {
            let label = AGES.iter().find(|(d, _)| *d == c.days);
            chip(
                label.map_or_else(
                    || tr_format!("Last {} days", "Letzte {} Tage", c.days),
                    |(_, s)| crate::language::label(s).into(),
                ),
                |f| f.criteria.days = 0,
            );
        }
        if let Some(date) = parse_date(&c.since) {
            chip(
                tr_format!("Since {}", "Seit {}", date.format("%d.%m.%Y")),
                |f| f.criteria.since.clear(),
            );
        }
        if !c.hours.is_empty() {
            chip(crate::language::label(&c.hours).to_owned(), |f| {
                f.criteria.hours.clear()
            });
        }
        if !c.contract.is_empty() {
            chip(crate::language::label(&c.contract).to_owned(), |f| {
                f.criteria.contract.clear()
            });
        }
        if !c.language.is_empty() {
            chip(
                tr_format!(
                    "Language: {}",
                    "Sprache: {}",
                    crate::language::label(&c.language)
                ),
                |f| f.criteria.language.clear(),
            );
        }
        if let Some(min) = salary::amount(&c.min_salary) {
            let label = tr_format!(
                "From {} {} per year",
                "Ab {} {} pro Jahr",
                salary::thousands(min),
                currency(c)
            );
            chip(label, |f| f.criteria.min_salary.clear());
        }
        if c.with_salary {
            chip(
                tr!("Only jobs with salary", "Nur mit Gehaltsangabe").into(),
                |f| f.criteria.with_salary = false,
            );
        }
        if c.hide_missing {
            chip(
                tr!("Missing details hidden", "Ohne Angabe ausgeblendet").into(),
                |f| f.criteria.hide_missing = false,
            );
        }
        out
    }
}

pub(super) fn currency(c: &Criteria) -> &str {
    if c.currency.is_empty() {
        salary::CURRENCIES[0]
    } else {
        &c.currency
    }
}

impl Matcher<'_> {
    pub fn text_too_long(&self) -> bool {
        self.words.is_err()
    }

    pub fn includes(&self, entry: &Entry) -> bool {
        // Never omit an unsearchable term and silently return unrelated jobs.
        let Ok(words) = &self.words else { return false };
        let job = &entry.job;
        let c = self.criteria;
        let d = &job.details;
        // Only consult the inferred values when the source says nothing.
        let facts = LazyCell::new(|| entry.read_facts());
        let salary = || d.source_salary().unwrap_or_else(|| facts.salary.as_str());
        let contract = |wanted: &str, classes| {
            classified(&d.contract, wanted, classes)
                .or_else(|| classified(&facts.contract, wanted, classes))
        };
        let known = |value: Option<bool>| value.unwrap_or(!c.hide_missing);
        (!self.match_search || entry.matches_search_text())
            && (c.source.is_empty() || job.source.eq_ignore_ascii_case(&c.source))
            && (!c.active_only || (!entry.closed && entry.missing_since.is_empty() && !d.expired()))
            && (!(c.remote_only || c.remote)
                || match job.mode() {
                    Mode::Remote => true,
                    Mode::Hybrid => !c.remote_only,
                    Mode::Onsite => false,
                    Mode::Unknown => !c.remote_only && !c.hide_missing,
                })
            && self
                .cutoff
                .is_none_or(|cutoff| known(parse_date(&d.published).map(|date| date >= cutoff)))
            && self.region.as_ref().is_none_or(|r| {
                let inside = r.fit(&job.effective_location()).inside;
                if self.require_region {
                    inside == Some(true)
                } else {
                    job.mode() == Mode::Remote || known(inside)
                }
            })
            && (c.level.is_empty() || known(job.level().map(|level| level == c.level)))
            && (!c.with_salary || !salary().is_empty())
            && (c.hours.is_empty() || known(contract(&c.hours, HOURS)))
            && (c.contract.is_empty() || known(contract(&c.contract, CONTRACTS)))
            && (c.language.is_empty()
                || known(
                    speaks(&d.language, &c.language)
                        .or_else(|| speaks(&facts.language, &c.language)),
                ))
            && self.minimum.is_none_or(|minimum| {
                known(Salary::parse(salary()).and_then(|s| s.reaches(minimum, currency(c))))
            })
            && words.iter().all(|w| {
                [&job.title, &job.company, &job.location, &job.description]
                    .iter()
                    .any(|s| w.is_match(s))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(change: impl Fn(&mut Criteria)) -> Filter {
        let mut f = Filter::default();
        change(&mut f.criteria);
        f
    }

    fn job(change: impl Fn(&mut Job)) -> Job {
        let mut j = Job {
            title: "Pflegefachkraft".into(),
            company: "Klinik Süd".into(),
            description: "Büro und Station".into(),
            work_mode: Some(Mode::Onsite),
            ..Default::default()
        };
        change(&mut j);
        j
    }

    #[test]
    fn ambiguous_names_and_codes_offer_a_choice_even_without_radius() {
        use eframe::egui::{self, Event, RawInput, Shape};

        for km in [0, 25] {
            for (from, button, to) in [
                (
                    "Frankfurt",
                    "Frankfurt (Oder) · 15230, Brandenburg",
                    "Frankfurt (Oder)",
                ),
                (
                    "Köln, Neustadt",
                    "Neustadt an der Weinstraße · 67433, Rheinland-Pfalz",
                    "Köln, Neustadt an der Weinstraße",
                ),
                ("1010", "Wien, Innere Stadt · 1010, Wien (AT)", "AT-1010"),
                ("1010", "Lausanne · 1010, Waadt (CH)", "CH-1010"),
            ] {
                let ctx = egui::Context::default();
                let (mut region, mut distance) = (from.to_owned(), km);
                let mut draw = |events| {
                    let mut changed = false;
                    let output = ctx.run(
                        RawInput {
                            events,
                            ..Default::default()
                        },
                        |ctx| {
                            egui::CentralPanel::default().show(ctx, |ui| {
                                changed |= radius(ui, &mut region, &mut distance);
                            });
                        },
                    );
                    let pos = output.shapes.into_iter().find_map(|s| match s.shape {
                        Shape::Text(t) if t.galley.text() == button => {
                            Some(t.visual_bounding_rect().center())
                        }
                        _ => None,
                    });
                    (changed, pos)
                };
                let (changed, pos) = draw(vec![]);
                assert!(!changed);
                let pos = pos.unwrap_or_else(|| panic!("{button} fehlt bei {km} km"));
                let click = |pressed| Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                };
                draw(vec![Event::PointerMoved(pos), click(true)]);
                assert!(draw(vec![click(false)]).0);
                assert!(draw(vec![]).1.is_none());
                assert_eq!((region.as_str(), distance), (to, km));
            }
        }
    }

    #[test]
    fn remote_only_requires_the_remote_class_even_when_missing_values_are_allowed() {
        let mut f = with(|c| c.remote_only = true);
        for hide_missing in [false, true] {
            f.criteria.hide_missing = hide_missing;
            for mode in [Mode::Remote, Mode::Hybrid, Mode::Onsite, Mode::Unknown] {
                let j = job(|j| {
                    j.work_mode = Some(mode);
                    j.remote = matches!(mode, Mode::Hybrid | Mode::Remote);
                });
                assert_eq!(f.includes(&j), mode == Mode::Remote, "{mode:?}");
            }
        }
        f.criteria.remote = true;
        assert!(!f.includes(&job(|j| j.work_mode = Some(Mode::Hybrid))));
    }

    #[test]
    fn active_only_excludes_closed_missing_and_expired_until_reopened() {
        use crate::model::Listing;
        let all = Filter::default();
        let active = with(|c| c.active_only = true);
        let mut e = Entry::default();
        let day = Local::now().date_naive();
        assert!(active.matcher().includes(&e));
        for state in [
            Listing::Missing,
            Listing::Closed {
                expires: String::new(),
            },
        ] {
            e.record_listing(&state, &day.to_string());
            assert!(!active.matcher().includes(&e));
            assert!(all.matcher().includes(&e));
            e.record_listing(&Listing::Open, &day.to_string());
            assert!(active.matcher().includes(&e));
        }
        e.job.details.expires = day.to_string();
        assert!(active.matcher().includes(&e));
        e.job.details.expires = (day - Days::new(1)).to_string();
        assert!(!active.matcher().includes(&e));
        assert!(all.matcher().includes(&e));
    }

    #[test]
    fn remote_and_availability_filters_round_trip_and_clear_independently() {
        let old: Criteria = serde_json::from_str(r#"{"remote":true}"#).unwrap();
        assert!(old.remote && !old.remote_only && !old.active_only);
        let f = with(|c| {
            c.remote_only = true;
            c.active_only = true;
        });
        let saved = serde_json::to_string(&f.criteria).unwrap();
        assert_eq!(
            serde_json::from_str::<Criteria>(&saved).unwrap(),
            f.criteria
        );
        let chips = f.active();
        assert_eq!(chips.len(), 2);
        for (_, remaining) in chips {
            assert_ne!(
                remaining.criteria.remote_only,
                remaining.criteria.active_only
            );
            assert_eq!(remaining.active().len(), 1);
        }
    }

    #[test]
    fn missing_values_are_kept_unless_hidden() {
        let filters: [fn(&mut Criteria); 6] = [
            |c| c.remote = true,
            |c| c.days = 7,
            |c| c.hours = "Teilzeit".into(),
            |c| c.contract = "Unbefristet".into(),
            |c| c.language = "Deutsch".into(),
            |c| c.min_salary = "50.000".into(),
        ];
        let unknown = job(|j| j.work_mode = Some(Mode::Unknown));
        let other = job(|j| {
            j.details.published = "2020-01-01".into();
            j.details.contract = "Full-time, temporary".into();
            j.details.language = "en-DE".into();
            j.details.salary = "3.000 € / Monat".into();
        });
        let good = job(|j| {
            j.work_mode = Some(Mode::Hybrid);
            j.details.published = Local::now().date_naive().to_string();
            j.details.contract = "permanent, part-time".into();
            j.details.language = "de-AT".into();
            j.details.salary = "40.000–55.000 EUR / Jahr".into();
        });
        for set in filters {
            let mut f = with(set);
            assert_eq!(f.active().len(), 1);
            assert!(f.includes(&unknown) && f.includes(&good) && !f.includes(&other));
            f.criteria.hide_missing = true;
            assert!(!f.includes(&unknown) && f.includes(&good) && !f.includes(&other));
        }
        assert!(!with(|c| c.with_salary = true).includes(&unknown));
        assert!(with(|c| c.hide_missing = true).includes(&unknown));
    }

    #[test]
    fn text_level_and_radius_fill_what_the_source_leaves_out() {
        let j = job(|j| {
            j.title = "Leitung Küche".into();
            j.location = "Leverkusen".into();
            j.description = "Vollzeit, unbefristet, 60.000 € pro Jahr".into();
        });
        type Set = fn(&mut Criteria);
        let sets: [(Set, bool); 7] = [
            (|c| c.hours = "Vollzeit".into(), true),
            (|c| c.hours = "Teilzeit".into(), false),
            (|c| c.contract = "Befristet".into(), false),
            (|c| c.level = "Leitung".into(), true),
            (|c| c.level = "Senior".into(), false),
            (|c| c.with_salary = true, true),
            (|c| c.min_salary = "70.000".into(), false),
        ];
        for (n, (set, hit)) in sets.into_iter().enumerate() {
            assert_eq!(with(set).includes(&j), hit, "{n}");
        }
        let mut f = Filter {
            region: "Köln".into(),
            radius: 25,
            ..Default::default()
        };
        assert!(f.includes(&j));
        f.radius = 10;
        assert!(!f.includes(&j) && f.active().len() == 1);
        assert!(f.includes(&job(|j| j.work_mode = Some(Mode::Remote))));
        // Unknown places stay until missing values are hidden.
        let unknown = job(|j| j.location = "Musterhausen".into());
        assert!(f.includes(&unknown));
        f.criteria.hide_missing = true;
        assert!(!f.includes(&unknown));
        f.radius = 0;
        assert!(f.includes(&unknown));
    }

    #[test]
    fn unreadable_input_is_reported_and_not_applied() {
        for since in ["2026-13-40", "gestern", "2026"] {
            let f = with(|c| c.since = since.into());
            assert!(f.includes(&job(|_| ())) && f.active().is_empty());
            assert_eq!(f.problems().len(), 1);
        }
        let f = with(|c| c.since = "01.12.2026".into());
        assert!(f.problems().is_empty());
        assert!(!f.includes(&job(|j| j.details.published = "2026-11-30".into())));
        assert!(f.includes(&job(|j| j.details.published = "2026-12-01".into())));
        let f = with(|c| c.min_salary = "viel".into());
        assert!(f.includes(&job(|_| ())) && f.problems().len() == 1);
    }

    #[test]
    fn old_salary_placeholders_fall_back_to_the_posting_for_both_filters() {
        let present = with(|c| c.with_salary = true);
        let mut threshold = with(|c| c.min_salary = "50000".into());
        for marker in ["0", "0,00", "$0", "0 CHF / Monat", "n/a", "Keine Angabe"] {
            let mut j = job(|j| j.details.salary = marker.into());
            assert!(!present.includes(&j), "{marker}");
            assert!(j.details.salary_label().is_empty());
            assert!(j.overview().ends_with("Vergütung"));
            threshold.criteria.hide_missing = false;
            assert!(threshold.includes(&j));
            j.description = "Gehalt: 45.000 € pro Jahr.".into();
            assert!(present.includes(&j) && !threshold.includes(&j), "{marker}");
            assert!(
                j.overview()
                    .contains("Aus Text erkannt: Vergütung: 45.000 € pro Jahr")
            );
            threshold.criteria.hide_missing = true;
            j.description = "Gehalt: 56.000 EUR / yr.".into();
            assert!(threshold.includes(&j), "{marker}");
            assert_eq!(j.details.salary, marker);
        }
    }

    #[test]
    fn abbreviated_years_use_the_same_period_in_the_filter_and_the_label() {
        for unit in ["/yr", "/ yr", "/  YR", "/\u{a0}yr"] {
            let j = job(|j| j.details.salary = format!("45000 EUR {unit}"));
            assert_eq!(j.details.salary_label(), "45000 EUR pro Jahr");
            let mut f = with(|c| c.min_salary = "50000".into());
            assert!(!f.includes(&j), "{unit}");
            f.criteria.hide_missing = true;
            f.criteria.min_salary = "45000".into();
            assert!(f.includes(&j), "{unit}");
        }
        assert!(Salary::parse("45000 EUR / yr or 4000 EUR / month").is_none());
    }

    #[test]
    fn salaries_in_other_currencies_are_not_compared() {
        let j = job(|j| j.details.salary = "20.000 CHF pro Jahr".into());
        let mut f = with(|c| c.min_salary = "50000".into());
        assert!(f.includes(&j));
        f.criteria.hide_missing = true;
        assert!(!f.includes(&j));
        f.criteria.hide_missing = false;
        f.criteria.currency = "CHF".into();
        assert!(!f.includes(&j));
    }

    #[test]
    fn translated_language_codes_match_the_same_filter() {
        for (name, codes) in LANGUAGES {
            let f = with(|c| {
                c.language = name.to_string();
                c.hide_missing = true;
            });
            for code in *codes {
                let j = job(|j| j.details.language = format!("{}-AT|xx", code.to_uppercase()));
                assert!(j.details.language_label().starts_with(name), "{code}");
                assert!(f.includes(&j), "{code}");
                assert!(!f.includes(&job(|j| j.details.language = "xx".into())));
            }
        }
    }

    #[test]
    fn classes_and_text() {
        for (text, wanted, expected) in [
            ("unbefristet", "Befristet", Some(false)),
            ("FullTime", "Vollzeit", Some(true)),
            ("Intern", "Praktikum oder Werkstudium", Some(true)),
            ("International", "Praktikum oder Werkstudium", None),
            ("Permanent contract", "Befristet", Some(false)),
            ("Permanent contract", "Unbefristet", Some(true)),
            ("Full-time, contract", "Befristet", Some(true)),
            ("Trainee", "Ausbildung", None),
        ] {
            let table = if wanted == "Vollzeit" {
                HOURS
            } else {
                CONTRACTS
            };
            assert_eq!(classified(text, wanted, table), expected, "{text}");
        }
        for (text, hit) in [
            ("pflege süd", true),
            ("PFLEGE sued", true),
            ("buero", true),
            ("pflege (", false),
            ("Pflege Nord", false),
        ] {
            let f = Filter {
                text: text.into(),
                ..Default::default()
            };
            assert_eq!(f.includes(&job(|_| ())), hit, "{text}");
        }
    }

    #[test]
    fn repeated_terms_and_equivalent_spellings_are_checked_once() {
        let f = Filter {
            text: "PFLEGE pflege süd Sued SÜD".into(),
            ..Default::default()
        };
        assert_eq!(f.matcher().words.unwrap().len(), 2);
        assert!(f.includes(&job(|_| ())));
        assert!(!f.includes(&job(|j| j.company = "Klinik Nord".into())));
        assert!(!f.includes(&job(|j| j.title = "Fachkraft".into())));
    }

    #[test]
    fn an_unsearchable_word_cannot_silently_broaden_the_filter() {
        let f = Filter {
            text: format!("Pflege {}", "ß".repeat(40_000)),
            ..Default::default()
        };
        assert!(!f.includes(&job(|_| ())));
    }

    #[test]
    fn active_filters_are_removed_one_by_one() {
        let mut f = with(|c| {
            c.remote = true;
            c.days = 7;
            c.language = "Deutsch".into();
        });
        f.stage = "Neu".into();
        f.run = Some(2);
        for left in (0..4).rev() {
            let (_, rest) = f.active().remove(0);
            assert_eq!((rest.active().len(), rest.run), (left, Some(2)));
            f = rest;
        }
    }
}
