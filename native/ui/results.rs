use super::filter::*;
use super::*;
use crate::model::salary::{CURRENCIES, Salary, amount};
use std::{cmp::Reverse, collections::HashMap};

const PER_PAGE: usize = 20;

/// The filtered list. Reused while the list stays open with the same filter and entries;
/// other pages change entries, so every return to the list computes it again.
#[derive(Default)]
pub(super) struct View {
    basis: Option<(i64, bool, usize, usize, Filter)>,
    pass: u64,
    keys: Vec<String>,
    total: usize,
    /// Position from which all entries lack a publication date.
    undated: usize,
    repeats: HashMap<String, Vec<String>>,
    repeats_basis: (i64, usize, usize),
}

fn choice<'a>(
    ui: &mut Ui,
    name: &str,
    all: &str,
    value: &mut String,
    options: impl Iterator<Item = &'a str>,
) {
    let combo = egui::ComboBox::from_id_salt(name)
        .selected_text(if value.is_empty() {
            all
        } else {
            value.as_str()
        })
        .show_ui(ui, |ui| {
            ui.selectable_value(value, String::new(), all);
            for name in options {
                ui.selectable_value(value, name.into(), name);
            }
            reveal_focus(ui);
        });
    describe_combo(
        &combo.response,
        name,
        if value.is_empty() { all } else { value },
    );
}

fn criteria(ui: &mut Ui, c: &mut Criteria) {
    ui.horizontal_wrapped(|ui| {
        let sources = sources::BOARDS
            .iter()
            .chain(sources::FEEDS)
            .chain(&["SearXNG", "Demo", "Manuell"]);
        choice(
            ui,
            "Quelle",
            "Alle Quellen",
            &mut c.source,
            sources.copied(),
        );
        let age = AGES
            .iter()
            .find(|(days, _)| *days == c.days)
            .map_or("Eigener Zeitraum", |(_, label)| label);
        let combo = egui::ComboBox::from_id_salt("age_filter")
            .selected_text(age)
            .show_ui(ui, |ui| {
                for &(days, label) in AGES {
                    ui.selectable_value(&mut c.days, days, label);
                }
                reveal_focus(ui);
            });
        describe_combo(&combo.response, "Alter der Anzeige", age);
        for (id, all, value, classes) in [
            ("Arbeitszeit", "Jede Arbeitszeit", &mut c.hours, HOURS),
            ("Vertrag", "Jeder Vertrag", &mut c.contract, CONTRACTS),
            ("Sprache", "Jede Sprache", &mut c.language, LANGUAGES),
        ] {
            choice(ui, id, all, value, classes.iter().map(|(label, _)| *label));
        }
    });
    ui.columns(2, |cols| {
        field(
            &mut cols[0],
            "Veröffentlicht seit (TT.MM.JJJJ)",
            &mut c.since,
        );
        field(&mut cols[1], "Mindestgehalt pro Jahr", &mut c.min_salary);
    });
    ui.horizontal_wrapped(|ui| {
        choice(
            ui,
            "Währung",
            CURRENCIES[0],
            &mut c.currency,
            CURRENCIES[1..].iter().copied(),
        );
        ui.checkbox(&mut c.with_salary, "Nur mit Gehaltsangabe");
        ui.checkbox(
            &mut c.hide_missing,
            "Stellen ohne passende Angabe ausblenden",
        );
    });
    ui.small("Fehlende oder nicht vergleichbare Angaben bleiben sonst in der Liste. Monatsgehälter zählen zwölfmal, Stundenlöhne mit 40 Stunden pro Woche.");
}

impl App {
    fn refresh_view(&mut self, pass: u64) {
        let applications = self.page == Page::Applications;
        let w = &self.w;
        let v = &mut self.view;
        let repeats_basis = (self.id, w.entries.len(), w.runs.len());
        if v.repeats_basis != repeats_basis {
            v.repeats = w.duplicates();
            v.repeats_basis = repeats_basis;
        }
        let filter = Filter {
            page: 0,
            ..self.filter.clone()
        };
        let basis = Some((self.id, applications, w.entries.len(), w.runs.len(), filter));
        let continued = v.pass + 1 >= pass;
        v.pass = pass;
        if continued && v.basis == basis {
            return;
        }
        v.basis = basis;
        let f = &self.filter;
        let matcher = f.matcher();
        v.total = 0;
        let mut found = Vec::new();
        for (key, e) in &w.entries {
            if (applications && matches!(e.status.as_str(), "Neu" | "Ignoriert"))
                || f.run.is_some_and(|n| !w.runs[n].lists(key, f.fresh))
            {
                continue;
            }
            v.total += 1;
            if (f.stage.is_empty() || e.status == f.stage) && matcher.includes(&e.job) {
                let date = parse_date(&e.job.details.published).filter(|_| f.criteria.newest);
                let due = if applications && !e.follow_up.is_empty() {
                    e.follow_up.as_str()
                } else {
                    "~"
                };
                found.push((due, Reverse(date), Reverse(e.score), key));
            }
        }
        found.sort();
        v.undated = if f.criteria.newest {
            found
                .iter()
                .rposition(|(_, date, ..)| date.0.is_some())
                .map_or(0, |n| n + 1)
        } else {
            found.len()
        };
        v.keys = found.into_iter().map(|(.., key)| key.clone()).collect();
    }

    pub(super) fn results(&mut self, ui: &mut Ui) -> Result<()> {
        let applications = self.page == Page::Applications;
        // Applications start unfiltered; a search filter must not hide them.
        if !applications {
            self.filter.criteria.clone_from(&self.w.profile.criteria);
        }
        ui.heading(if applications {
            "Bewerbungen"
        } else {
            "Treffer"
        });
        let mut f = self.filter.clone();
        if let Some(n) = f.run {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("Lauf vom {}", self.w.runs[n].time));
                if ui.button("Alle Läufe").clicked() {
                    f.run = None;
                    f.fresh = false;
                }
                ui.checkbox(&mut f.fresh, "Nur neu in diesem Lauf");
            });
            if !self.w.runs[n].failed.is_empty()
                && ui.button("Quellenfehler im Verlauf ansehen").clicked()
            {
                self.page = Page::History;
                return Ok(());
            }
        } else if !applications
            && let Some(run) = self.w.runs.first().filter(|run| !run.fresh.is_empty())
            && ui
                .button(format!("Neu seit dem letzten Lauf: {}", run.fresh.len()))
                .clicked()
        {
            f.run = Some(0);
            f.fresh = true;
        }
        ui.horizontal_wrapped(|ui| {
            let label = ui.label("Filtern nach").id;
            ui.add(
                egui::TextEdit::singleline(&mut f.text).hint_text("Rolle, Firma, Ort, Kenntnis"),
            )
            .labelled_by(label);
            ui.checkbox(&mut f.criteria.remote, "Remote oder hybrid");
            choice(
                ui,
                "Status",
                "Alle Status",
                &mut f.stage,
                STAGES.iter().copied(),
            );
            ui.checkbox(&mut f.criteria.newest, "Neueste zuerst");
        });
        ui.collapsing("Quelle, Datum, Vertrag, Sprache und Gehalt", |ui| {
            criteria(ui, &mut f.criteria)
        });
        for problem in f.problems() {
            ui.colored_label(Color32::DARK_RED, problem);
        }
        let active = f.active();
        if !active.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.label("Aktive Filter:");
                for (label, rest) in active {
                    if ui
                        .small_button(format!("{label} ×"))
                        .on_hover_text("Diesen Filter entfernen")
                        .clicked()
                    {
                        f = rest;
                    }
                }
                if ui.small_button("Filter zurücksetzen").clicked() {
                    f = Filter {
                        run: f.run,
                        criteria: Criteria {
                            newest: f.criteria.newest,
                            ..Default::default()
                        },
                        ..Default::default()
                    };
                }
            });
        }
        if f != self.filter {
            f.page = 0;
            if !applications && f.criteria != self.w.profile.criteria {
                self.w.profile.criteria.clone_from(&f.criteria);
                self.db.save_profile(self.id, &self.w.profile)?;
            }
            self.filter = f;
        }
        self.refresh_view(ui.ctx().cumulative_pass_nr());

        let v = &self.view;
        let count = v.keys.len();
        let page = &mut self.filter.page;
        *page = (*page).min(count.saturating_sub(1) / PER_PAGE);
        ui.horizontal(|ui| {
            ui.label(if count == v.total {
                format!("{count} Stellen")
            } else {
                format!("{count} von {} Stellen", v.total)
            });
            if count > PER_PAGE {
                ui.label(format!(
                    "Seite {} von {}",
                    *page + 1,
                    count.div_ceil(PER_PAGE)
                ));
            }
            if *page > 0 && ui.button("Vorherige").clicked() {
                *page -= 1;
            }
            if count > PER_PAGE * (*page + 1) && ui.button("Weitere").clicked() {
                *page += 1;
            }
        });
        if count == 0 {
            ui.label("Keine passenden Stellen. Filter oder Suchquellen prüfen.");
        }
        let first = *page * PER_PAGE;
        let c = &self.filter.criteria;
        let mut select = None;
        for (n, key) in v.keys.iter().enumerate().skip(first).take(PER_PAGE) {
            if n == v.undated.max(first) {
                ui.strong("Ohne Veröffentlichungsdatum");
            }
            // The list may be one frame older than the entries.
            let Some(e) = self.w.entries.get(key) else {
                continue;
            };
            let d = &e.job.details;
            egui::Frame::group(ui.style())
                .fill(Color32::WHITE)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        if as_link(ui.link(RichText::new(&e.job.title).size(18.).strong()))
                            .clicked()
                        {
                            select = Some(key.clone());
                        }
                        ui.label(&e.status);
                        if d.expired() {
                            ui.colored_label(Color32::DARK_RED, "abgelaufen");
                        }
                    });
                    ui.colored_label(
                        ACCENT,
                        RichText::new(format!("Passung zum Profil: {} %", e.score)).strong(),
                    );
                    ui.label(format!(
                        "{}  ·  {}  ·  {}  ·  {}",
                        e.job.company,
                        if e.job.location.is_empty() {
                            "Ort nicht angegeben"
                        } else {
                            &e.job.location
                        },
                        e.job.source,
                        e.job.mode().label()
                    ));
                    if !e.follow_up.is_empty() {
                        ui.strong(format!("Wiedervorlage: {}", e.follow_up));
                    }
                    let summary = d.summary();
                    if !summary.is_empty() {
                        ui.small(summary);
                    }
                    let salary = Salary::parse(&d.salary);
                    if let Some(s) = &salary
                        && !s.converted().is_empty()
                    {
                        ui.small(s.converted());
                    }
                    if !d.salary.is_empty()
                        && amount(&c.min_salary).is_some()
                        && salary.is_none_or(|s| s.currency != currency(c))
                    {
                        ui.small("Vergütung nicht mit dem Mindestgehalt vergleichbar");
                    }
                    if !e.reasons.is_empty() {
                        ui.small(e.reasons.join("   /   "));
                    }
                    if let Some(repeats) = v.repeats.get(key) {
                        ui.horizontal_wrapped(|ui| {
                            ui.small("Mögliche Dublette:");
                            for other in repeats.iter().take(3) {
                                if let Some(e) = self.w.entries.get(other)
                                    && as_link(ui.link(format!("{} · {}", e.job.source, e.status)))
                                        .clicked()
                                {
                                    select = Some(other.clone());
                                }
                            }
                            if repeats.len() > 3 {
                                ui.small(format!("und {} weitere", repeats.len() - 3));
                            }
                        });
                    }
                });
        }
        if select.is_some() {
            self.select(select);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Pos2, RawInput, Rect, Shape};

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
        assert!(y("Neu A") < y("Neu A (m/w/d)") && y("Neu A (m/w/d)") < y("Alt"));
        assert!(y("Alt") < y("Ohne Veröffentlichungsdatum"));
        assert!(y("Ohne Veröffentlichungsdatum") < y("Ohne Datum"));
        // A status change made outside the list shows up on return.
        click(&mut app, &ctx, "Alt");
        assert!(app.selected.is_some());
        let key = app.selected.clone().unwrap();
        app.w.entries.get_mut(&key).unwrap().status = "Ignoriert".into();
        app.filter.stage = "Neu".into();
        app.select(None);
        assert!(sees(&mut app, &ctx, "3 von 4 Stellen"));
        click(&mut app, &ctx, "Personio · Neu");
        assert_eq!(app.selected, Some(other));
        Ok(())
    }
}
