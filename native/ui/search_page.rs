mod compare;
mod portals;
mod roles;
mod saved;

use super::*;
use crate::mail::{self, Lead};
use sources::adzuna::{self, Key as Access};
use std::cell::OnceCell;

type BoardProbe = fn(&Source, &AtomicBool) -> Result<String>;

/// Inputs of the search page that are not part of the profile.
#[derive(Default)]
pub(super) struct State {
    roles: roles::Editor,
    options: bool,
    show_sources: bool,
    show_tools: bool,
    saved: saved::Editor,
    /// The name belongs only to the board being added. Store it with the
    /// profile once the check succeeds or the user accepts a failed check.
    employer: Option<(Source, String)>,
    /// A suggestion never consumes the address field. A manual check may
    /// consume only the exact address and platform submitted for that check.
    checked_input: Option<(String, String)>,
    /// Only the current check may apply a queued reply to this search.
    board_request: Option<Arc<()>>,
    #[cfg(test)]
    pub(super) sample_probe: Option<BoardProbe>,
    /// A board that did not answer the check, with the reason.
    rejected: Option<(Source, String)>,
    /// Boards seen in web results, with the state they were collected for.
    seen: (Option<[usize; 3]>, i64, Vec<Source>),
    /// Postings read from a pasted link, waiting for a decision.
    found: Vec<Job>,
    comparison: Option<compare::Pending>,
    truncated: bool,
    /// Where the user found a job entered by hand.
    origin: String,
    initiative: bool,
    leads: Vec<(bool, Lead)>,
    /// Moved to the new active page before the old draft can be parked.
    access: OnceCell<Option<Access>>,
    app_id: String,
    app_key: String,
    portal_filter: String,
    portal_title: String,
    portal_place: String,
    portal_profile: i64,
    employer_filter: String,
    employer_more: usize,
    board_filter: String,
    portal_rules: bool,
}

impl State {
    #[cfg(test)]
    pub(super) fn set_test_access(&mut self, key: Access) {
        self.access = OnceCell::from(Some(key));
    }

    /// Keep the one session credential on the active page. Neither the
    /// credential nor unfinished password inputs belong in a profile draft.
    pub(super) fn replace_inputs(&mut self, mut next: Self) -> Self {
        self.cancel_comparison();
        self.app_id = String::new();
        self.app_key = String::new();
        self.board_request = None;
        // A parked draft cannot even consult the Windows credential store.
        next.access = std::mem::replace(&mut self.access, OnceCell::from(None));
        std::mem::replace(self, next)
    }

    pub(super) fn reset_board(&mut self) {
        self.board_request = None;
        self.employer = None;
        self.checked_input = None;
        self.rejected = None;
    }

    /// The name and any rejection belong to the same decision. Leave the
    /// address field alone: the user may already be entering another board.
    fn discard_selected_board(&mut self, selected: &[Source]) {
        if self
            .rejected
            .as_ref()
            .or(self.employer.as_ref())
            .is_some_and(|(source, _)| selected.contains(source))
        {
            self.reset_board();
        }
    }

    fn name_for(&self, source: &Source) -> Option<&str> {
        self.employer
            .as_ref()
            .filter(|(s, _)| s == source)
            .map(|(_, name)| name.trim())
            .filter(|name| !name.is_empty())
    }

    pub(super) fn has_input(&self) -> bool {
        self.saved.has_input()
            || !self.leads.is_empty()
            || !self.found.is_empty()
            || !self.origin.trim().is_empty()
            || self.initiative
    }

    /// The stored Adzuna access, read once per session.
    pub(super) fn access(&self) -> Option<&Access> {
        self.access.get_or_init(adzuna::load).as_ref()
    }

    fn ready(&self, source: &Source) -> bool {
        source.name != "Adzuna" || self.access().is_some()
    }

    fn complete(&self, profile: &Profile) -> bool {
        profile.has_query() && profile.sources.iter().any(|source| self.ready(source))
    }

    /// Manual and scheduled runs must agree about what can be queried.
    pub(super) fn ready_sources(&self, sources: &[Source]) -> Vec<Source> {
        sources.iter().filter(|s| self.ready(s)).cloned().collect()
    }
}

/// A pasted address or, for the chosen platform, a plain id.
fn board(platform: &str, input: &str) -> Result<Source> {
    if let Some(source) = sources::detect(input) {
        return Ok(source);
    }
    ensure!(
        !input.contains(['/', '.', ':']),
        "{}",
        tr_format!(
            "No supported board detected. Open a job on the careers page and paste its URL. Supported boards: {}.",
            "In dieser Adresse steckt kein bekanntes Board. Öffne auf der Karriereseite eine Stelle und füge deren Adresse ein. Unterstützt werden: {}.",
            sources::BOARDS.join(", ")
        )
    );
    Ok(Source::new(platform, input))
}

fn starters() -> impl Iterator<Item = Source> {
    ["SearXNG"]
        .iter()
        .chain(sources::FEEDS)
        .map(|name| Source::new(name, ""))
}

/// The same local search for suggestions, active boards and browser links.
pub(super) fn directory_match(query: &str, name: &str, group: &str) -> bool {
    if query.is_empty() {
        return true;
    }
    let text = fold(&format!("{name} {group}"));
    query.split_whitespace().all(|word| text.contains(word))
}

#[derive(PartialEq)]
enum Jump {
    None,
    Sources,
    Employers,
    Portals,
    Manual,
}

/// Use the shared quiet secondary style for an individual button without
/// changing text inputs or adjacent controls.
pub(super) fn quiet_button(ui: &mut Ui, label: &str) -> egui::Response {
    let saved = ui.visuals().widgets.clone();
    design::quiet_actions(ui);
    let response = ui
        .add(egui::Button::new(label))
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    ui.visuals_mut().widgets = saved;
    response
}

fn shortcuts(ui: &mut Ui, show_sources: &mut bool, show_tools: &mut bool) -> Jump {
    let mut jump = Jump::None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 16.;
        ui.style_mut().override_text_style = Some(egui::TextStyle::Small);
        let sources = design::link(ui, tr!("Select live sources", "Live-Quellen wählen"));
        if sources.clicked() {
            *show_sources = !*show_sources;
            if *show_sources {
                jump = Jump::Sources;
            }
        }
        ui.ctx()
            .accesskit_node_builder(sources.id, |node| node.set_expanded(*show_sources));
        if design::link(ui, tr!("Select employer", "Arbeitgeber wählen")).clicked() {
            jump = Jump::Employers;
        }
        if design::link(
            ui,
            &tr_format!(
                "Job boards in browser ({})",
                "Portale im Browser ({})",
                *portals::COUNT
            ),
        )
        .clicked()
        {
            jump = Jump::Portals;
        }
        if design::link(ui, tr!("Add job", "Stelle erfassen")).clicked() {
            jump = Jump::Manual;
        }
        // Open the target directly, even if the infrequent tools are hidden.
        if matches!(jump, Jump::Employers | Jump::Portals | Jump::Manual) {
            *show_tools = true;
        }
        design::toggle(
            ui,
            tr!("Sources and imports", "Quellen und Importe"),
            show_tools,
        )
        .on_hover_text(tr!(
            "Companies, Adzuna, job boards and email alerts",
            "Firmenquellen, Adzuna, Portale und Jobalarm-Mails"
        ));
    });
    jump
}

/// A shortcut opens the same section as its header. Tab continues inside it.
pub(super) fn section<T>(
    ui: &mut Ui,
    title: impl Into<String>,
    jump: bool,
    body: impl FnOnce(&mut Ui) -> T,
) -> Option<T> {
    let response = egui::CollapsingHeader::new(RichText::new(title).color(design::MUTED))
        .open(jump.then_some(true))
        .show(ui, |ui| {
            ui.add_space(4.);
            let out = body(ui);
            ui.add_space(6.);
            out
        });
    ui.ctx()
        .accesskit_node_builder(response.header_response.id, |node| {
            node.set_expanded(response.body_returned.is_some());
        });
    if jump {
        response.header_response.request_focus();
        response
            .header_response
            .scroll_to_me(Some(egui::Align::TOP));
    }
    response.body_returned
}

/// Runs are newest first. A failed retry never displaces a previous successful fetch.
fn last_success(source: &Source, runs: &[Run]) -> String {
    let label = source.label();
    match runs.iter().find(|run| run.ok.contains(source)) {
        Some(run) => {
            let time = run
                .fetched
                .get(&label)
                .map(String::as_str)
                .or_else(|| {
                    // Older runs only stored the cache date in the source log.
                    // Use it as recorded, without guessing a year across New Year.
                    let prefix = format!("{label}: ");
                    run.logs.iter().find_map(|line| {
                        let (_, tail) = line
                            .strip_prefix(&prefix)?
                            .split_once(" · Zwischenspeicher vom ")?;
                        let (stamp, _) = tail.split_once(", nächster Abruf ab ")?;
                        Some(stamp)
                    })
                })
                .unwrap_or(&run.time);
            tr_format!(
                "{label} · last successful at {time}",
                "{label} · zuletzt erfolgreich {time}"
            )
        }
        None => tr_format!(
            "{label} · no successful fetch yet",
            "{label} · noch kein erfolgreicher Abruf"
        ),
    }
}

impl App {
    /// Completing an overdue, previously unusable search must leave time
    /// to finish the form and review its sources. Save the new deadline
    /// together with the edit, including when a board check just succeeded.
    fn save_search_edit(&mut self, was_complete: bool) -> Result<()> {
        self.postpone_due_search(was_complete);
        self.persist_profile()
    }

    fn postpone_due_search(&mut self, was_complete: bool) {
        let p = &mut self.w.profile;
        if !was_complete && self.finder.complete(p) {
            let now = chrono::Utc::now().timestamp();
            if schedule::due(&p.schedule, now) {
                p.schedule.last = now;
            }
        }
    }

    pub(super) fn search_page(&mut self, ui: &mut Ui) -> Result<()> {
        let compact = ui.available_width() < 680. || ui.clip_rect().height() < 620.;
        design::title(ui, tr!("Find jobs", "Stellen suchen"));
        if !compact {
            ui.add_space(24.);
        }
        // A responsive form can consume different auto IDs. Isolate it so
        // keyboard focus on a source survives a change of window width.
        if let Some(selected) = ui.scope(|ui| self.search_form(ui)).inner? {
            return self.search(selected);
        }
        ui.add_space(if compact { 6. } else { 14. });
        let jump = shortcuts(
            ui,
            &mut self.finder.show_sources,
            &mut self.finder.show_tools,
        );
        if self.finder.show_sources {
            ui.add_space(if compact { 4. } else { 8. });
            ui.separator();
            design::surface(ui, |ui| self.select_sources(ui, jump == Jump::Sources))?;
        }
        if self.daily(ui)? {
            return Ok(());
        }
        if self.schedule.has_notice() {
            ui.add_space(if compact { 4. } else { 8. });
            ui.separator();
            design::surface(ui, |ui| self.notices(ui));
        }
        if self.page != Page::Search || self.due(ui)? || !self.finder.show_tools {
            return Ok(());
        }

        ui.add_space(if compact { 8. } else { 20. });
        ui.separator();
        ui.add_space(if compact { 6. } else { 14. });

        // Leave enough room for both the directory and the manual editor.
        // Keep the column scope on resize so open sections retain their IDs.
        let columns = if ui.available_width() >= 820. { 2 } else { 1 };
        ui.columns(columns, |cols| {
            self.source_settings(&mut cols[0], jump == Jump::Employers)?;
            let extra = &mut cols[columns - 1];
            if columns == 1 {
                extra.add_space(if compact { 6. } else { 12. });
            }
            design::hint(extra, tr!("More jobs", "Weitere Stellen"));
            let capture = self.portals(extra, jump == Jump::Portals);
            self.own_job(extra, capture || jump == Jump::Manual)?;
            self.alerts(extra)
        })
    }

    fn search_form(&mut self, ui: &mut Ui) -> Result<Option<Vec<Source>>> {
        let p = &mut self.w.profile;
        let was_complete = self.finder.complete(p);
        let previous_place = p.region.clone();
        let (mut changed, radius_changed) =
            self.finder
                .roles
                .fields(ui, &mut p.query, &mut p.region, &mut p.radius);
        if p.schedule.hours > 0 {
            self.schedule.term_input(
                ui.ctx(),
                Page::Search,
                changed || p.region != previous_place,
            );
        }
        if changed || radius_changed {
            p.focus_search(p.region != previous_place);
        }
        changed |= radius_changed;
        if p.query.trim().is_empty() && p.region.trim().is_empty() {
            design::hint(
                ui,
                tr!(
                    "Separate roles or locations with commas.",
                    "Mehrere Rollen oder Orte mit Kommas trennen."
                ),
            );
        }
        let ready = self.finder.ready_sources(&p.sources);
        if ready.len() < p.sources.len() {
            ui.label(
                RichText::new(tr!(
                    "Skipping Adzuna because credentials are missing.",
                    "Adzuna wird ausgelassen, weil die Zugangsdaten fehlen."
                ))
                .color(design::Tone::Warning.colors().1),
            );
        }
        let web = ready.iter().any(|s| s.name == "SearXNG");
        let adzuna = ready.iter().any(|s| s.name == "Adzuna");
        if web || adzuna {
            design::explanation(
                ui,
                match (web, adzuna) {
                    (true, true) => {
                        tr!(
                            "SearXNG forwards up to three titles and all locations to search engines. Adzuna receives up to three titles and the first location. Your resume stays local.",
                            "SearXNG gibt bis zu drei Titel und alle Orte an Suchmaschinen weiter. Adzuna erhält bis zu drei Titel und den ersten Ort. Der Lebenslauf bleibt lokal."
                        )
                    }
                    (true, false) => {
                        tr!(
                            "SearXNG forwards up to three titles and all locations to search engines in up to three requests. Your resume stays local.",
                            "SearXNG gibt bis zu drei Titel und alle Orte an Suchmaschinen weiter (bis zu drei Anfragen). Der Lebenslauf bleibt lokal."
                        )
                    }
                    _ => {
                        tr!(
                            "Adzuna receives up to three titles and the first location. Your resume stays local.",
                            "Adzuna erhält bis zu drei Titel und den ersten Ort. Der Lebenslauf bleibt lokal."
                        )
                    }
                },
            );
        } else if ready.is_empty() {
            design::explanation(
                ui,
                tr!(
                    "Start with web search and public job boards, or choose individual sources.",
                    "Starte mit der Websuche und öffentlichen Stellenlisten oder wähle einzelne Quellen."
                ),
            );
        } else {
            design::explanation(
                ui,
                tr!(
                    "JobFINDER downloads job listings without keywords and filters them on this computer.",
                    "JobFINDER ruft die Stellenlisten ohne Suchbegriffe ab und filtert sie auf diesem Rechner."
                ),
            );
        }
        ui.add_space(4.);
        let mut selected = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 12.;
            if self.run.is_some() {
                ui.disable();
            }
            if p.sources.is_empty() {
                if primary(ui, tr!("Use starter sources", "Startquellen übernehmen")) {
                    p.sources.extend(starters());
                    changed = true;
                }
            } else if !ready.is_empty() {
                let noun = if ready.len() == 1 {
                    tr!("Source", "Quelle")
                } else {
                    tr!("Sources", "Quellen")
                };
                if primary(
                    ui,
                    &tr_format!(
                        "Search live  ·  {} {noun}",
                        "Live suchen  ·  {} {noun}",
                        ready.len()
                    ),
                ) {
                    if p.has_query() && !p.targeted {
                        p.focus_search(false);
                        // A first live search also changes the filters of a legacy
                        // profile when an empty run opens history instead of results.
                        self.view.reset_results();
                    }
                    selected = Some(ready);
                }
            }
            if quiet_button(ui, tr!("Start offline demo", "Offline-Demo starten")).clicked() {
                selected = Some(vec![Source::new("Demo", "")]);
            }
            design::toggle(
                ui,
                tr!("Search options", "Suchoptionen"),
                &mut self.finder.options,
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        });
        if self.finder.options {
            ui.add_space(4.);
            ui.separator();
            ui.add_space(2.);
            ui.horizontal_wrapped(|ui| {
                changed |= ui
                    .checkbox(
                        &mut p.require_title,
                        tr!("All keywords in title", "Alle Suchwörter im Titel"),
                    )
                    .changed();
                if ui
                    .checkbox(
                        &mut p.require_region,
                        tr!("Target region required", "Zielregion erforderlich"),
                    )
                    .changed()
                {
                    p.targeted = true;
                    changed = true;
                }
                changed |= ui
                    .checkbox(
                        &mut p.remote,
                        tr!("Hide on-site jobs", "Reine Präsenzstellen ausblenden"),
                    )
                    .changed();
            });
            changed |= design::fields(
                ui,
                (
                    tr!(
                        "Desired skills, comma-separated",
                        "Gewünschte Kenntnisse, kommagetrennt"
                    ),
                    &mut p.skills,
                ),
                (
                    tr!(
                        "Companies to exclude, comma-separated",
                        "Firmen ausschließen, kommagetrennt"
                    ),
                    &mut p.exclude,
                ),
            );
            design::explanation(
                ui,
                tr!(
                    "Future searches skip excluded companies. Saved jobs remain available.",
                    "Neue Suchläufe lassen ausgeschlossene Firmen aus. Bereits gespeicherte Stellen bleiben erhalten."
                ),
            );
        } else {
            let mut active = Vec::new();
            if p.require_title {
                active.push(tr!("All keywords in title", "Alle Suchwörter im Titel"));
            }
            if p.targeted && !p.require_region && !p.region.trim().is_empty() {
                active.push(tr!(
                    "Include other regions",
                    "Auch außerhalb der Zielregion"
                ));
            }
            if p.remote {
                active.push(tr!("Exclude on-site jobs", "Ohne reine Präsenzstellen"));
            }
            if !p.skills.trim().is_empty() {
                active.push(tr!("Skills weighted", "Kenntnisse gewichtet"));
            }
            if !p.exclude.trim().is_empty() {
                active.push(tr!("companies excluded", "Firmen ausgeschlossen"));
            }
            if !active.is_empty() {
                design::hint(ui, active.join("  ·  "));
            }
        }
        if changed {
            // A paused place or a run reopened from history should not win
            // over a new search. The applications list has its own filters.
            self.view.reset_results();
            self.postpone_due_search(was_complete);
            self.save_typing(ui.ctx(), None)?;
        }
        if selected.is_some() {
            return Ok(selected);
        }
        if self.finder.complete(&self.w.profile)
            && let Some(time) = schedule::next_time(&self.w.profile.schedule)
        {
            design::hint(
                ui,
                tr_format!(
                    "Next scheduled search from {time}",
                    "Nächste geplante Suche ab {time}"
                ),
            );
        }
        ui.add_space(2.);
        self.saved_searches(ui)?;
        Ok(None)
    }

    fn source_settings(&mut self, ui: &mut Ui, jump: bool) -> Result<()> {
        design::hint(ui, tr!("Sources", "Quellen"));
        self.boards(ui, jump)?;
        self.adzuna(ui)?;
        let p = &self.w.profile;
        section(
            ui,
            tr!(
                "Source rules and limits",
                "Regeln und Obergrenzen der Quellen"
            ),
            false,
            |ui| {
                // Include earlier runs even for boards that are not in the profile anymore.
                let known: BTreeSet<_> = p
                    .sources
                    .iter()
                    .chain(
                        self.w
                            .runs
                            .iter()
                            .flat_map(|run| run.ok.iter().chain(&run.failed)),
                    )
                    .map(|s| (s.name.as_str(), s.board.as_str()))
                    .collect();
                ui.checkbox(
                    &mut self.finder.portal_rules,
                    tr!(
                        "Show rules for browser job boards",
                        "Auch Regeln für Browser-Portale anzeigen"
                    ),
                );
                for policy in sources::POLICIES {
                    if policy.access == sources::Access::External && !self.finder.portal_rules {
                        continue;
                    }
                    ui.horizontal_wrapped(|ui| {
                        ui.strong(policy.name);
                        ui.label(format!(
                            "{} · {}",
                            policy.access.label(),
                            crate::language::label(policy.limit)
                        ));
                        if !policy.rule.is_empty() {
                            let label =
                                tr_format!("Rule checked {}", "Regel, geprüft {}", policy.checked);
                            let link = design::external(ui, &label, policy.rule);
                            ui.ctx().accesskit_node_builder(link.id, |node| {
                                node.set_label(format!("{label}: {}", policy.name));
                            });
                        }
                    });
                    if policy.access != sources::Access::External {
                        for &(name, board) in &known {
                            if name == policy.name {
                                ui.small(last_success(&Source::new(name, board), &self.w.runs));
                            }
                        }
                    }
                }
            },
        );
        Ok(())
    }

    fn select_sources(&mut self, ui: &mut Ui, focus: bool) -> Result<()> {
        let p = &mut self.w.profile;
        let was_complete = self.finder.complete(p);
        design::section(
            ui,
            tr!("Web search and job listings", "Websuche und Stellenlisten"),
        );
        design::explanation(
            ui,
            tr!(
                "SearXNG forwards keywords and locations to search engines. JobFINDER filters job boards locally.",
                "SearXNG leitet Suchbegriffe und Orte an Suchmaschinen weiter. Alle Stellenlisten filtert JobFINDER lokal."
            ),
        );
        let mut changed = false;
        let mut toggle = |ui: &mut Ui, source: Source| {
            let mut on = p.sources.contains(&source);
            let checkbox = ui.checkbox(&mut on, &source.name);
            if focus && source.name == "SearXNG" {
                checkbox.request_focus();
                checkbox.scroll_to_me(Some(egui::Align::Center));
            }
            if checkbox.changed() {
                if on {
                    p.sources.push(source);
                } else {
                    p.sources.retain(|s| s != &source);
                }
                changed = true;
            }
        };
        // A separate row distinguishes the one external query from local filters.
        toggle(ui, Source::new("SearXNG", ""));
        ui.add_space(2.);
        ui.separator();
        ui.add_space(2.);
        // A single wrapping row keeps every checkbox at the same place in
        // the widget tree when the number of visible columns changes. With
        // a separate Ui per row a resize could focus a different service.
        ui.horizontal_wrapped(|ui| {
            let count = (ui.available_width() / 190.).floor().clamp(1., 4.);
            let gap = ui.spacing().item_spacing.x;
            let width = ((ui.available_width() + gap) / count).floor() - gap;
            for name in sources::FEEDS {
                let cell = egui::vec2(width, ui.spacing().interact_size.y);
                ui.allocate_ui_with_layout(
                    cell,
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.set_min_width(width);
                        toggle(ui, Source::new(name, ""));
                    },
                );
            }
        });
        if p.sources.iter().any(|source| source.name == "Karriere.NRW") {
            ui.horizontal_wrapped(|ui| {
                ui.small(tr!(
                    "Karriere.NRW returns the first page.",
                    "Karriere.NRW liefert die erste Seite."
                ));
                design::external(
                    ui,
                    tr!(
                        "Open all jobs at Karriere.NRW",
                        "Alle Angebote bei Karriere.NRW öffnen"
                    ),
                    "https://karriere.nrw/",
                );
            });
        }
        if changed {
            self.save_search_edit(was_complete)?;
        }
        Ok(())
    }

    fn boards(&mut self, ui: &mut Ui, jump: bool) -> Result<()> {
        let mut check = None;
        let mut input = None;
        if let Some(source) = employers::choose(
            ui,
            &self.w.profile.sources,
            &mut self.finder.employer_filter,
            &mut self.finder.employer_more,
            jump,
        ) {
            check = Some(Ok(source));
        }
        section(
            ui,
            tr!("Add employer", "Arbeitgeber hinzufügen"),
            false,
            |ui| {
                let label = ui
                    .label(design::bold(
                        ui,
                        tr!(
                            "Careers page, job URL or board ID",
                            "Adresse der Karriereseite, einer Stelle oder Board-ID"
                        ),
                        16.,
                    ))
                    .id;
                ui.add(
                    egui::TextEdit::singleline(&mut self.board)
                        .id_salt("board-url")
                        .hint_text(tr!(
                            "e.g. jobs.lever.co/company",
                            "z. B. jobs.lever.co/firma"
                        ))
                        .margin(egui::Margin::symmetric(10, 7))
                        .desired_width(f32::INFINITY),
                )
                .labelled_by(label);
                ui.horizontal_wrapped(|ui| {
                    ui.label(tr!("Platform", "Plattform"));
                    let combo = row_combo(ui, "platform", &self.platform).show_ui(ui, |ui| {
                        for &name in sources::BOARDS {
                            ui.selectable_value(&mut self.platform, name.into(), name);
                        }
                        reveal_focus(ui);
                    });
                    describe_combo(
                        &combo.response,
                        tr!("Platform", "Plattform"),
                        &self.platform,
                    );
                    if quiet_button(ui, tr!("Review and add", "Prüfen und hinzufügen")).clicked()
                        && !self.board.trim().is_empty()
                    {
                        check = Some(board(&self.platform, self.board.trim()));
                        input = Some((self.platform.clone(), self.board.clone()));
                    }
                });
                match sources::detect(&self.board) {
                    Some(source) => design::hint(
                        ui,
                        tr_format!("Detected: {}", "Erkannt: {}", source.label()),
                    ),
                    None => design::hint(
                        ui,
                        tr_format!(
                            "JobFINDER detects the platform from a full URL. Example for {} with ID: {}.",
                            "Bei einer vollständigen Adresse erkennt JobFINDER die Plattform. Beispiel für {} mit ID: {}.",
                            self.platform,
                            sources::hint(&self.platform)
                        ),
                    ),
                };
            },
        );
        let mut dismiss = false;
        let mut named = true;
        if let Some((source, name)) = &mut self.finder.employer {
            ui.label(tr_format!(
                "{} sometimes omits the employer. Please add the name.",
                "{} gibt den Arbeitgeber nicht immer an. Bitte ergänze den Namen.",
                source.label()
            ));
            ui.add_enabled_ui(self.pending.is_none(), |ui| {
                field(ui, tr!("Employer name", "Name des Arbeitgebers"), name);
                named = !name.trim().is_empty();
                if self.finder.rejected.is_none() {
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .add_enabled(
                                named,
                                egui::Button::new(tr!(
                                    "Check with this name",
                                    "Mit diesem Namen prüfen"
                                )),
                            )
                            .clicked()
                        {
                            check = Some(Ok(source.clone()));
                            input = self.finder.checked_input.clone();
                        }
                        dismiss = quiet_button(ui, tr!("Don’t add", "Nicht hinzufügen")).clicked();
                    });
                }
            });
        }
        if let Some((source, reason)) = &self.finder.rejected {
            let source = source.clone();
            ui.label(
                RichText::new(format!("{}: {reason}", source.label()))
                    .color(design::Tone::Warning.colors().1),
            );
            let mut accept = false;
            ui.horizontal_wrapped(|ui| {
                accept = ui
                    .add_enabled(
                        named,
                        egui::Button::new(tr!("Add anyway", "Trotzdem hinzufügen")),
                    )
                    .clicked();
                dismiss = quiet_button(ui, tr!("Don’t add", "Nicht hinzufügen")).clicked();
            });
            if accept {
                self.add_checked_board(source)?;
            }
        }
        let runs = &self.w.runs;
        if dismiss {
            self.finder.reset_board();
        }
        let Profile {
            sources, employers, ..
        } = &mut self.w.profile;
        let mut changed = false;
        let board = |s: &Source| !s.board.is_empty() && s.name != "Adzuna";
        let count = sources.iter().filter(|s| board(s)).count();
        if count > 0 {
            section(
                ui,
                tr!("Active company sources", "Aktive Firmenquellen"),
                false,
                |ui| {
                    let filter = &mut self.finder.board_filter;
                    let name_id = ui.make_persistent_id(("board-name", self.id));
                    let query = if count > 6 || !filter.is_empty() {
                        field(
                            ui,
                            tr!(
                                "Filter active companies by name, platform or ID",
                                "Aktive Firmenquellen nach Name, Plattform oder ID filtern"
                            ),
                            filter,
                        );
                        fold(filter)
                    } else {
                        String::new()
                    };
                    let filtered = if query.is_empty() {
                        None
                    } else {
                        let shown: BTreeSet<_> = sources
                            .iter()
                            .filter(|s| board(s))
                            .filter_map(|s| {
                                let label = s.label();
                                let name = employers
                                    .get(&label)
                                    .map(String::as_str)
                                    .or_else(|| sources::employer_name(s))
                                    .unwrap_or_default();
                                // Keep the row while a name that matched the filter is edited.
                                (directory_match(&query, &label, name)
                                    || ui.memory(|m| m.has_focus(name_id.with(&label))))
                                .then_some(label)
                            })
                            .collect();
                        ui.horizontal_wrapped(|ui| {
                            design::hint(
                                ui,
                                tr_format!(
                                    "Showing {} of {count} companies · All remain active",
                                    "{} von {count} Firmenquellen angezeigt · alle bleiben aktiv",
                                    shown.len()
                                ),
                            );
                            if ui
                                .small_button(tr!(
                                    "Reset company filters",
                                    "Firmenfilter zurücksetzen"
                                ))
                                .clicked()
                            {
                                filter.clear();
                            }
                        });
                        Some(shown)
                    };
                    sources.retain(|s| {
                        if !board(s) {
                            return true;
                        }
                        let label = s.label();
                        if filtered
                            .as_ref()
                            .is_some_and(|shown| !shown.contains(&label))
                        {
                            return true;
                        }
                        let remove = ui
                            .horizontal_wrapped(|ui| {
                                if sources::NAMELESS.contains(&s.name.as_str()) {
                                    let name =
                                        employers.entry(label.clone()).or_insert_with(|| {
                                            sources::employer_name(s).unwrap_or_default().into()
                                        });
                                    let id = ui
                                        .label(tr_format!(
                                            "{label} · Employer name",
                                            "{label} · Name des Arbeitgebers"
                                        ))
                                        .id;
                                    changed |= ui
                                        .add(
                                            egui::TextEdit::singleline(name)
                                                .id(name_id.with(&label))
                                                .hint_text(
                                                    sources::employer_name(s).unwrap_or(tr!(
                                                        "Add name",
                                                        "Name ergänzen"
                                                    )),
                                                )
                                                .desired_width(180.),
                                        )
                                        .labelled_by(id)
                                        .changed();
                                }
                                ui.label(last_success(s, runs));
                                let button = ui.small_button(tr!("Remove", "Entfernen"));
                                ui.ctx().accesskit_node_builder(button.id, |node| {
                                    node.set_label(tr_format!(
                                        "Remove: {label}",
                                        "Entfernen: {label}"
                                    ));
                                });
                                button.clicked()
                            })
                            .inner;
                        if remove {
                            employers.remove(&label);
                        }
                        changed |= remove;
                        !remove
                    });
                },
            );
        }
        if changed {
            self.save_typing(ui.ctx(), None)?;
        }
        let hints = self.seen_boards();
        if !hints.is_empty() {
            section(
                ui,
                tr_format!(
                    "Boards from web search · {}",
                    "Boards aus der Websuche · {}",
                    hints.len()
                ),
                false,
                |ui| {
                    design::explanation(
                        ui,
                        tr!(
                            "These employers appeared in web results. Some boards include jobs without descriptions.",
                            "Diese Arbeitgeber kamen in Webtreffern vor. Je nach Board sind auch Anzeigen ohne Stellentext enthalten."
                        ),
                    );
                    for source in hints {
                        if quiet_button(
                            ui,
                            &tr_format!(
                                "Review and add: {}",
                                "Prüfen und hinzufügen: {}",
                                source.label()
                            ),
                        )
                        .clicked()
                        {
                            check = Some(Ok(source));
                        }
                    }
                },
            );
        }
        if let Some(source) = check {
            self.check_board(source?)?;
            self.finder.checked_input = input;
        }
        Ok(())
    }

    /// Boards behind web results that are not in the profile yet.
    fn seen_boards(&mut self) -> Vec<Source> {
        let known = &self.w.profile.sources;
        let state = [self.w.entries.len(), self.w.runs.len(), known.len()];
        let seen = &mut self.finder.seen;
        if (seen.0, seen.1) != (Some(state), self.id) {
            let mut found: Vec<Source> = Vec::new();
            let web = self
                .w
                .entries
                .values()
                .filter(|e| e.job.source == "SearXNG");
            for source in web.filter_map(|e| sources::detect(&e.job.url)) {
                if found.len() < 12 && !known.contains(&source) && !found.contains(&source) {
                    found.push(source);
                }
            }
            *seen = (Some(state), self.id, found);
        }
        seen.2.clone()
    }

    fn check_board(&mut self, source: Source) -> Result<()> {
        #[cfg(test)]
        if let Some(probe) = self.finder.sample_probe {
            return self.check_board_with(source, probe);
        }
        self.check_board_with(source, sources::probe)
    }

    fn check_board_with(&mut self, source: Source, probe: BoardProbe) -> Result<()> {
        self.task_free()?;
        ensure!(
            !self.w.profile.sources.contains(&source),
            "{}",
            tr_format!(
                "{} is already selected.",
                "{} ist bereits gewählt.",
                source.label()
            )
        );
        self.finder.board_request = None;
        self.finder.rejected = None;
        if self.finder.name_for(&source).is_none() {
            self.finder.employer = None;
            if sources::NAMELESS.contains(&source.name.as_str())
                && sources::employer_name(&source).is_none()
                && self
                    .w
                    .profile
                    .employers
                    .get(&source.label())
                    .is_none_or(|name| name.trim().is_empty())
            {
                self.finder.employer = Some((source, String::new()));
                return Ok(());
            }
        }
        let request = Arc::new(());
        self.finder.board_request = Some(request.clone());
        self.launch_cancellable(
            &tr_format!("Checking {}…", "Prüfe {} …", source.label()),
            move |cancel| {
                let result = probe(&source, cancel);
                Event::Done(Box::new(move |app| {
                    if app
                        .finder
                        .board_request
                        .take_if(|current| Arc::ptr_eq(current, &request))
                        .is_none()
                    {
                        return Ok(());
                    }
                    app.checked(source, result)
                }))
            },
        );
        Ok(())
    }

    fn board_already_selected(&mut self, source: &Source) -> bool {
        if !self.w.profile.sources.contains(source) {
            return false;
        }
        self.finder
            .discard_selected_board(std::slice::from_ref(source));
        true
    }

    fn add_checked_board(&mut self, source: Source) -> Result<()> {
        if self.board_already_selected(&source) {
            return Ok(());
        }
        let was_complete = self.finder.complete(&self.w.profile);
        if let Some(name) = self.finder.name_for(&source) {
            self.w.profile.employers.insert(source.label(), name.into());
        }
        employers::add(&mut self.w.profile, source);
        if let Some((platform, address)) = &self.finder.checked_input
            && platform == &self.platform
            && address == &self.board
        {
            self.board.clear();
        }
        self.finder.reset_board();
        self.save_search_edit(was_complete)
    }

    fn checked(&mut self, source: Source, result: Result<String>) -> Result<()> {
        if self.board_already_selected(&source) {
            return Ok(());
        }
        match result {
            Ok(text) => {
                self.add_checked_board(source)?;
                self.status = text;
            }
            Err(err) => {
                self.finder.show_tools = true;
                self.status = tr!("Board not added", "Board nicht hinzugefügt").into();
                self.finder.rejected = Some((source, err.to_string()));
            }
        }
        Ok(())
    }

    fn adzuna(&mut self, ui: &mut Ui) -> Result<()> {
        let access = self.finder.access().is_some();
        let was_complete = self.finder.complete(&self.w.profile);
        let mut changed = false;
        let mut result = Ok(());
        section(
            ui,
            tr!(
                "Search Adzuna with your own key",
                "Adzuna mit eigenem Schlüssel durchsuchen"
            ),
            false,
            |ui| {
                design::paragraph(
                    ui,
                    tr!(
                        "Adzuna receives the title, location and your credentials.",
                        "Bei einer Suche erhält Adzuna Titel, Ort und deine Zugangsdaten."
                    ),
                );
                design::explanation(
                    ui,
                    tr!(
                        "Adzuna aggregates jobs from Germany, Austria and Switzerland. Descriptions are excerpts. Estimated salaries are marked.",
                        "Adzuna bündelt Stellen aus Deutschland, Österreich und der Schweiz. Die Texte sind Auszüge. Geschätzte Gehälter sind gekennzeichnet."
                    ),
                );
                ui.horizontal_wrapped(|ui| {
                    super::adzuna::logo(ui, "de");
                    design::external(
                        ui,
                        tr!("Adzuna key", "Schlüssel bei Adzuna"),
                        "https://developer.adzuna.com",
                    );
                    design::external(
                        ui,
                        tr!("API terms", "API-Bedingungen"),
                        "https://developer.adzuna.com/docs/terms_of_service",
                    );
                });
                let state = &mut self.finder;
                if !access {
                    field(ui, "App-ID", &mut state.app_id);
                    let label = ui
                        .label(design::bold(ui, tr!("App key", "App-Schlüssel"), 16.))
                        .id;
                    ui.add(
                        egui::TextEdit::singleline(&mut state.app_key)
                            .id_salt("adzuna-key")
                            .margin(egui::Margin::symmetric(10, 7))
                            .password(true)
                            .desired_width(f32::INFINITY),
                    )
                    .labelled_by(label);
                    design::hint(
                        ui,
                        if cfg!(windows) {
                            tr!(
                                "Saved in Windows Credential Manager. Profile data and backups exclude credentials.",
                                "Gespeichert wird in der Windows-Anmeldeinformationsverwaltung, nicht in den Profildaten oder Sicherungen."
                            )
                        } else {
                            tr!(
                                "Applies to this session only. It won’t be saved.",
                                "Gilt nur für diese Sitzung und wird nicht gespeichert."
                            )
                        },
                    );
                    let shared = self.profiles.len() > 1 || self.w.profile.schedule.hours > 0;
                    let activate = if shared {
                        ui.label(tr!("Credentials apply to all profiles. Due searches with Adzuna enabled can send titles and locations immediately.", "Der Zugang gilt für alle Profile. Wo Adzuna schon ausgewählt ist, können fällige Suchen sofort Titel und Ort übermitteln."));
                        tr!(
                            "Apply to all profiles and scheduled searches",
                            "Für alle Profile und geplanten Suchen übernehmen"
                        )
                    } else {
                        tr!("Use credentials", "Zugangsdaten übernehmen")
                    };
                    if ui.button(activate).clicked() {
                        result = Access::new(&state.app_id, &state.app_key).and_then(|key| {
                            let kept = adzuna::save(&key)?;
                            state.access = OnceCell::from(Some(key));
                            state.app_id.clear();
                            state.app_key.clear();
                            self.forget_editors = true;
                            self.status = if kept {
                                tr!("Adzuna credentials saved. Select countries.", "Adzuna-Zugangsdaten gespeichert. Jetzt Länder wählen.")
                            } else {
                                tr!("Adzuna credentials apply to this session. Choose countries.", "Adzuna-Zugangsdaten gelten für diese Sitzung. Jetzt Länder wählen.")
                            }
                            .into();
                            Ok(())
                        });
                    }
                    return;
                }
                let chosen = &mut self.w.profile.sources;
                ui.label(tr!(
                    "Country selection applies to this profile.",
                    "Die Länderauswahl gilt für dieses Profil."
                ));
                ui.horizontal_wrapped(|ui| {
                    for (code, country) in adzuna::COUNTRIES {
                        let source = Source::new("Adzuna", code);
                        let mut on = chosen.contains(&source);
                        if ui.checkbox(&mut on, *country).changed() {
                            changed = true;
                            if on {
                                chosen.push(source);
                            } else {
                                chosen.retain(|s| s != &source);
                            }
                        }
                    }
                });
                design::explanation(
                    ui,
                    tr!(
                        "Deleting credentials stops Adzuna searches for all profiles. Other sources stay active.",
                        "Wenn du den Zugang löschst, endet die Adzuna-Suche in allen Profilen. Andere Quellen bleiben aktiv."
                    ),
                );
                if ui
                    .button(tr!("Delete credentials", "Zugangsdaten löschen"))
                    .clicked()
                {
                    result = adzuna::delete();
                    if result.is_ok() {
                        state.access = OnceCell::from(None);
                        self.forget_editors = true;
                        if let Some(live) = &self.live {
                            for source in live.open.iter().filter(|s| s.name == "Adzuna") {
                                live.cancel.stop(source);
                            }
                        }
                        chosen.retain(|s| s.name != "Adzuna");
                        changed = true;
                        self.status = tr!("Adzuna credentials deleted for all profiles. Requests already sent cannot be recalled.", "Adzuna-Zugangsdaten für alle Profile gelöscht. Bereits gesendete Anfragen lassen sich nicht zurückholen.").into();
                    }
                }
            },
        );
        if changed {
            self.save_search_edit(was_complete)?;
        }
        result
    }

    /// Keep a previous preview until a new page actually contains postings.
    fn show_postings(&mut self, result: Result<Vec<Job>>) -> Result<()> {
        let mut jobs = result?;
        ensure!(
            !jobs.is_empty(),
            tr!(
                "No job found. Check the link or enter the job manually.",
                "Keine Stelle gefunden. Bitte den Link prüfen oder die Stelle von Hand erfassen."
            )
        );
        self.finder.truncated = jobs.len() > sources::PREVIEW_LIMIT;
        jobs.truncate(sources::PREVIEW_LIMIT);
        self.finder.cancel_comparison();
        self.finder.found = jobs;
        self.status = tr!(
            "Job loaded. Check the details before saving.",
            "Stelle gelesen. Angaben prüfen, dann übernehmen."
        )
        .into();
        Ok(())
    }

    fn own_job(&mut self, ui: &mut Ui, jump: bool) -> Result<()> {
        let mut read = false;
        let mut add = false;
        let mut take = None;
        let mut pending = self.finder.comparison.take().filter(|p| p.current(self));
        let mut decision = None;
        section(
            ui,
            tr!(
                "Add a job by link or by hand",
                "Eigene Stelle erfassen: per Link oder von Hand"
            ),
            jump,
            |ui| {
                field(
                    ui,
                    tr!("Job link, if available", "Link zur Stelle, falls vorhanden"),
                    &mut self.manual.url,
                );
                design::explanation(
                    ui,
                    tr!(
                        "“Read job from link” checks site rules and fetches the listing only if allowed. Paste text yourself for LinkedIn, StepStone, Indeed and other browser job boards.",
                        "„Stelle aus dem Link lesen“ fragt die Website nach ihren Regeln und ruft die Anzeige nur mit Erlaubnis ab. Bei LinkedIn, StepStone, Indeed und anderen Browser-Portalen füge den Text selbst ein."
                    ),
                );
                read = ui
                    .add_enabled(
                        !self.manual.url.trim().is_empty(),
                        egui::Button::new(tr!("Read job from link", "Stelle aus dem Link lesen")),
                    )
                    .clicked();
                if self.finder.truncated && !self.finder.found.is_empty() {
                    ui.label(tr_format!("Preview limited to the first {} jobs. Add more via direct links or manually.", "Vorschau gekürzt. Nur die ersten {} Stellen werden angezeigt. Weitere Stellen bitte über den jeweiligen Direktlink oder von Hand erfassen.", sources::PREVIEW_LIMIT));
                }
                for (i, job) in self.finder.found.iter().enumerate() {
                    ui.separator();
                    ui.push_id(("posting", i), |ui| {
                        design::section(ui, &job.title);
                        if let Some(reference) = job.page_reference() {
                            ui.small(tr_format!(
                                "Job ID: {reference}",
                                "Stellenkennung: {reference}"
                            ));
                        }
                        ui.label(format!("{} · {}", job.company, job.location));
                        ui.label(job.details.summary());
                        let mut chars = job.description.chars();
                        let mut text: String = chars.by_ref().take(400).collect();
                        if chars.next().is_some() {
                            text.push('…');
                        }
                        if !text.is_empty() {
                            design::paragraph(ui, text);
                        }
                        ui.small(tr_format!("Listing: {}", "Fundort: {}", job.url));
                        if let Some(p) = pending.as_mut().filter(|p| p.preview == Some(i)) {
                            match p.show(ui) {
                                compare::Action::Wait => (),
                                compare::Action::Cancel => pending = None,
                                compare::Action::Save(choice) => {
                                    decision = Some(choice);
                                    take = Some(i);
                                }
                            }
                        } else if ui
                            .button(tr!(
                                "Save this job",
                                "Diese Stelle auf die Merkliste setzen"
                            ))
                            .clicked()
                        {
                            take = Some(i);
                        }
                    });
                }
                ui.add_space(6.);
                ui.separator();
                ui.add_space(4.);
                design::section(ui, tr!("Enter manually", "Von Hand erfassen"));
                design::hint(
                    ui,
                    tr!(
                        "You can save the link without fetching the page.",
                        "Du kannst den Link mitspeichern, ohne die Seite abzurufen."
                    ),
                );
                field(
                    ui,
                    tr!(
                        "Source, e.g. job board, flyer or referral",
                        "Fundort, z. B. Portal, Aushang oder Empfehlung"
                    ),
                    &mut self.finder.origin,
                );
                ui.checkbox(
                    &mut self.finder.initiative,
                    tr!(
                        "Speculative application without a listing",
                        "Initiativbewerbung ohne ausgeschriebene Stelle"
                    ),
                );
                design::hint(
                    ui,
                    if self.finder.initiative {
                        tr!(
                            "Only the employer is required. Blank titles become “Speculative application”.",
                            "Nur der Arbeitgeber ist erforderlich. Ohne Titel wird „Initiativbewerbung“ eingetragen."
                        )
                    } else {
                        tr!(
                            "New jobs require a job title and employer.",
                            "Für eine neue Stelle sind Stellentitel und Arbeitgeber erforderlich."
                        )
                    },
                );
                design::fields(
                    ui,
                    (tr!("Job title", "Stellentitel"), &mut self.manual.title),
                    (tr!("Employer", "Arbeitgeber"), &mut self.manual.company),
                );
                field(ui, tr!("Location", "Ort"), &mut self.manual.location);
                ui.checkbox(
                    &mut self.manual.remote,
                    tr!("Remote option", "Remote möglich"),
                );
                text_area(
                    ui,
                    tr!("Job description", "Stellentext"),
                    &mut self.manual.description,
                    4,
                );
                design::explanation(
                    ui,
                    tr!(
                        "Add the full text for a saved job lead with the same link here. Application status is preserved.",
                        "Für einen gespeicherten Suchhinweis mit demselben Link kannst du hier den vollständigen Text ergänzen. Der Bewerbungsstand bleibt erhalten."
                    ),
                );
                if let Some(p) = pending
                    .as_mut()
                    .filter(|p| p.preview.is_none() && p.current(self))
                {
                    match p.show(ui) {
                        compare::Action::Wait => (),
                        compare::Action::Cancel => pending = None,
                        compare::Action::Save(choice) => {
                            decision = Some(choice);
                            add = true;
                        }
                    }
                } else {
                    add = primary(ui, tr!("Save for later", "Auf die Merkliste setzen"));
                }
            },
        );
        self.finder.comparison = pending.filter(|p| !read && p.current(self));
        if read {
            self.task_free()?;
            let link = self.manual.url.clone();
            self.launch_cancellable(tr!("Reading page…", "Lese die Seite …"), move |cancel| {
                let result = sources::read_page(&link, cancel);
                Event::Done(Box::new(move |app| app.show_postings(result)))
            });
        }
        if let Some(i) = take {
            let job = self.finder.found[i].clone();
            let same_link = !job.url.is_empty() && job.url.trim() == self.manual.url.trim();
            let origin = self.preview_origin(&job);
            if !self.save_selection(job, &origin, false, Some(i), decision)? {
                return Ok(());
            }
            self.finder.found.remove(i);
            // A pasted address alone is consumed. Never split a partly entered manual job.
            if same_link
                && self.finder.found.is_empty()
                && self.manual.title.is_empty()
                && self.manual.company.is_empty()
                && self.manual.description.is_empty()
                && self.manual.location.is_empty()
                && !self.manual.remote
                && !self.finder.initiative
                && self.finder.origin.is_empty()
            {
                self.manual.url.clear();
            }
        }
        if add {
            let origin = self.finder.origin.clone();
            if !self.save_selection(
                self.manual.clone(),
                &origin,
                self.finder.initiative,
                None,
                decision,
            )? {
                return Ok(());
            }
            self.manual = Job::default();
            self.finder.origin.clear();
            self.finder.initiative = false;
        }
        Ok(())
    }

    fn alerts(&mut self, ui: &mut Ui) -> Result<()> {
        let mut take = false;
        section(
            ui,
            tr!(
                "Import job alert emails (.eml)",
                "Jobalarm-Mails einlesen (.eml)"
            ),
            false,
            |ui| {
                design::explanation(
                    ui,
                    tr!(
                        "Save job alerts as .eml files. JobFINDER reads titles, links, sender domains and dates without opening links.",
                        "Speichere Jobalarme als .eml-Dateien. JobFINDER liest Titel, Link, Absender-Domain und Datum aus und öffnet keinen Link."
                    ),
                );
                if quiet_button(ui, tr!("Select emails", "Mails auswählen")).clicked()
                    && let Some(paths) = self
                        .dialog
                        .clone()
                        .add_filter(tr!("Email", "E-Mail"), &["eml"])
                        .pick_files()
                {
                    self.read_alerts(paths);
                }
                if self.finder.leads.is_empty() {
                    return;
                }
                ui.add_space(4.);
                ui.separator();
                design::section(ui, tr!("Select links", "Links auswählen"));
                design::hint(
                    ui,
                    tr!(
                        "Before importing, check which links lead to jobs.",
                        "Prüfe vor der Übernahme, welche Links zu Stellen führen."
                    ),
                );
                design::explanation(
                    ui,
                    tr!(
                        "Redirect links may contain personal identifiers. Imported links are saved locally and may appear in exports and backups.",
                        "Weiterleitungslinks können persönliche Kennungen enthalten. Übernommene Links werden lokal gespeichert und können in Exporten und Sicherungen stehen."
                    ),
                );
                let leads = &mut self.finder.leads;
                for (on, lead) in leads.iter_mut() {
                    ui.checkbox(on, &lead.title);
                    let host = web_url(&lead.url).and_then(|url| url.host_str().map(str::to_owned));
                    ui.small(tr_format!(
                        "Link to {} · Email from {} {}",
                        "Link zu {} · Mail von {} {}",
                        host.unwrap_or_default(),
                        lead.sender,
                        lead.date
                    ));
                    egui::CollapsingHeader::new(tr!(
                        "Show full address",
                        "Vollständige Adresse anzeigen"
                    ))
                    .id_salt(("mail-url", &lead.url))
                    .show(ui, |ui| {
                        ui.add(egui::Label::new(egui::RichText::new(&lead.url).monospace()).wrap());
                    });
                }
                let chosen = leads.iter().filter(|(on, _)| *on).count();
                ui.horizontal_wrapped(|ui| {
                    if quiet_button(ui, tr!("Select all", "Alle auswählen")).clicked() {
                        leads.iter_mut().for_each(|(on, _)| *on = true);
                    }
                    take = ui
                        .add_enabled(
                            chosen > 0,
                            egui::Button::new(if chosen == 1 {
                                tr!("Import 1 job lead", "1 als Suchhinweis übernehmen").to_owned()
                            } else {
                                tr_format!(
                                    "Import {chosen} job leads",
                                    "{chosen} als Suchhinweise übernehmen"
                                )
                            }),
                        )
                        .clicked();
                    if quiet_button(ui, tr!("Discard list", "Liste verwerfen")).clicked() {
                        leads.clear();
                    }
                });
            },
        );
        if take {
            self.take_leads()?;
        }
        Ok(())
    }

    fn read_alerts(&mut self, paths: Vec<PathBuf>) {
        if paths.is_empty() {
            return;
        }
        self.launch_cancellable(tr!("Reading email…", "Lese Mails …"), move |cancel| {
            let results: Vec<_> = paths
                .iter()
                .take_while(|_| !cancel.load(std::sync::atomic::Ordering::Relaxed))
                .map(|path| {
                    let name = path.file_name().unwrap_or_default().to_string_lossy();
                    mail::read(path).map_err(|err| anyhow!("{name}: {err}"))
                })
                .collect();
            Event::Done(Box::new(move |app| app.offer(results)))
        });
    }

    fn offer(&mut self, results: Vec<Result<Vec<Lead>>>) -> Result<()> {
        let mut failed = Vec::new();
        for result in results {
            match result {
                Ok(leads) => {
                    for lead in leads {
                        if !self.finder.leads.iter().any(|(_, l)| l.url == lead.url) {
                            self.finder.leads.push((false, lead));
                        }
                    }
                }
                Err(err) => failed.push(err.to_string()),
            }
        }
        self.status = match self.finder.leads.len() {
            1 => tr!("1 link found", "1 Link gefunden").into(),
            count => tr_format!("{count} links found", "{count} Links gefunden"),
        };
        ensure!(failed.is_empty(), "{}", file_failures(&failed));
        Ok(())
    }

    fn take_leads(&mut self) -> Result<()> {
        let mut keys = BTreeSet::new();
        let mut added = Vec::new();
        let mut known = 0;
        for (_, lead) in self.finder.leads.iter().filter(|(on, _)| *on) {
            let mut e = Entry {
                job: lead.job(),
                status: "Neu".into(),
                origin: tr_format!("Job alert from {}", "Jobalarm von {}", lead.sender),
                ..Default::default()
            };
            let text = tr_format!(
                "From job alert by {}",
                "Aus Jobalarm von {} übernommen",
                lead.sender
            );
            details::log(&mut e, text);
            let taken = |k: &str| self.w.entries.contains_key(k) || keys.contains(k);
            if let Some((key, e)) = details::capture::outside(&self.w.profile, taken, e) {
                keys.insert(key.clone());
                added.push((key, e));
            } else {
                known += 1;
            }
        }
        self.db.add_entries(self.id, &added)?;
        let label = if added.len() == 1 {
            tr!("Job lead", "Suchhinweis")
        } else {
            tr!("Job leads", "Suchhinweise")
        };
        self.status = tr_format!(
            "{} {label} imported, {known} already present",
            "{} {label} übernommen, {known} schon vorhanden",
            added.len()
        );
        self.w.entries.extend(added);
        // The database write above must have succeeded before dismissing selected links.
        self.finder.leads.retain(|(chosen, _)| !chosen);
        self.open_profile_results(None);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    mod profile_filters;

    mod reused;

    mod directories;
    mod scheduled_input;

    #[test]
    fn cancelled_multi_file_dialogs_leave_work_and_messages_alone() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut app = App::new(Store::open(dir.path())?, false)?;
        app.new_name = "Test".into();
        app.create()?;
        for action in [App::add_documents, App::read_alerts] {
            app.status = "Gespeichert".into();
            app.answer = "Hinweis".into();
            app.approved = true;
            action(&mut app, Vec::new());
            assert!(app.pending.is_none());
            assert_eq!(app.status, "Gespeichert");
            assert_eq!(app.answer, "Hinweis");
            assert!(app.approved);
        }
        Ok(())
    }

    #[test]
    fn uncommitted_mail_links_also_need_a_close_decision() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut app = App::new(Store::open(dir.path())?, false)?;
        app.new_name = "Test".into();
        app.create()?;
        app.offer(vec![Ok(vec![Lead {
            title: "Test".into(),
            url: "https://example.org/a".into(),
            sender: "example.org".into(),
            date: String::new(),
        }])])?;
        assert!(!app.may_close());
        assert_eq!(app.finder.leads.len(), 1);
        Ok(())
    }

    use super::*;
    use egui::{Pos2, RawInput, Rect, Shape, Vec2};

    const ALL: &[&str] = &[
        "Boards aus der Websuche · 1",
        "Adzuna mit eigenem Schlüssel durchsuchen",
        "Weitere Portale im Browser öffnen",
        "Eigene Stelle erfassen: per Link oder von Hand",
        "Jobalarm-Mails einlesen (.eml)",
    ];

    /// Visible texts with their area and clip.
    fn frame(
        app: &mut App,
        ctx: &egui::Context,
        size: Vec2,
        events: Vec<egui::Event>,
    ) -> Vec<(String, Rect, Rect)> {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            events,
            ..Default::default()
        };
        let out = ctx.run(input, |ctx| app.render(ctx));
        let text = |s: egui::epaint::ClippedShape| match s.shape {
            Shape::Text(t) => Some((
                t.galley.text().to_string(),
                t.visual_bounding_rect(),
                s.clip_rect,
            )),
            _ => None,
        };
        out.shapes.into_iter().filter_map(text).collect()
    }

    const TALL: Vec2 = egui::vec2(1180., 6000.);

    fn click(app: &mut App, ctx: &egui::Context, label: &str) {
        let items = frame(app, ctx, TALL, vec![]);
        let pos = items.iter().find(|(s, ..)| s == label);
        let pos = pos
            .unwrap_or_else(|| panic!("{label} missing: {items:?}"))
            .1;
        let button = |pressed| egui::Event::PointerButton {
            pos: pos.center(),
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        let moved = egui::Event::PointerMoved(pos.center());
        frame(app, ctx, TALL, vec![moved, button(true)]);
        frame(app, ctx, TALL, vec![button(false)]);
    }

    fn sees(app: &mut App, ctx: &egui::Context, part: &str) -> bool {
        let items = frame(app, ctx, TALL, vec![]);
        items.iter().any(|(s, ..)| s.contains(part))
    }

    /// These tests exercise the individual import and directory panels.
    fn start(dir: &std::path::Path) -> Result<(App, egui::Context)> {
        let (mut app, ctx) = compact_search(dir)?;
        click(&mut app, &ctx, "Quellen und Importe");
        assert!(app.finder.show_tools);
        Ok((app, ctx))
    }

    fn compact_search(dir: &std::path::Path) -> Result<(App, egui::Context)> {
        let mut app = App::new(Store::open(dir)?, false)?;
        app.new_name = "Test".into();
        app.create()?;
        let ctx = egui::Context::default();
        style(&ctx);
        ctx.style_mut(|s| s.animation_time = 0.);
        Ok((app, ctx))
    }

    fn web_hit(app: &mut App) {
        let job = Job {
            id: "web".into(),
            source: "SearXNG".into(),
            title: "Koch".into(),
            company: "jobs.lever.co".into(),
            url: "https://jobs.lever.co/firma/1".into(),
            ..Default::default()
        };
        app.w.add(job, Some(Source::new("SearXNG", ""))).unwrap();
    }

    fn lead(url: &str) -> Lead {
        Lead {
            title: "Koch (m/w/d)".into(),
            url: url.into(),
            sender: "example.org".into(),
            date: "2026-12-26".into(),
        }
    }

    #[test]
    fn finishing_a_board_check_only_clears_the_unchanged_submitted_address() -> Result<()> {
        for (replacement, failed) in [
            (None, false),
            (Some("zweites-board"), false),
            (Some("zweites-board"), true),
        ] {
            let dir = tempfile::tempdir()?;
            let (mut app, ctx) = start(dir.path())?;
            app.platform = "Greenhouse".into();
            app.board = "erstes-board".into();
            app.finder.sample_probe = Some(if failed {
                |_, _| Err(anyhow!("Testfehler"))
            } else {
                |_, _| Ok("Gefunden".into())
            });
            click(&mut app, &ctx, "Arbeitgeber hinzufügen");
            click(&mut app, &ctx, "Prüfen und hinzufügen");
            // Do not process the queued response until after the next edit.
            if let Some(next) = replacement {
                app.board = next.into();
            }
            let reply = app
                .pending
                .take()
                .unwrap()
                .recv_timeout(Duration::from_secs(5))?;
            app.handle(reply)?;
            if failed {
                assert!(app.w.profile.sources.is_empty());
                click(&mut app, &ctx, "Trotzdem hinzufügen");
            }
            assert_eq!(app.board, replacement.unwrap_or_default());
            assert_eq!(
                app.db.load(app.id)?.profile.sources,
                [Source::new("Greenhouse", "erstes-board")]
            );
        }
        Ok(())
    }

    #[test]
    fn employer_directory_matches_multiple_terms_and_umlauts_without_web_requests() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = start(dir.path())?;
        click(
            &mut app,
            &ctx,
            &format!("Arbeitgeber auswählen · {} Vorschläge", employers::COUNT),
        );
        for (words, expected, other) in [
            ("oebb bahn", "ÖBB-Business Competence Center", "Arverio"),
            ("baeckerei handwerk", "Bäckerei Wiesender", "Lingoda"),
            (
                "pflege lebenszeit",
                "Lebenszeit Pflege",
                "Bäckerei Wiesender",
            ),
            ("medizin ARDENTIS", "Ardentis", "Lingoda"),
            ("inficon vakuum", "INFICON", "Ardentis"),
        ] {
            app.finder.employer_filter = words.into();
            assert!(sees(&mut app, &ctx, expected), "{words}");
            assert!(!sees(&mut app, &ctx, other), "{words}");
        }
        app.finder.employer_filter = "KeinMusterbetriebImVerzeichnis".into();
        assert!(sees(&mut app, &ctx, "Keine Firma gefunden"));
        assert!(!app.busy() && app.w.profile.sources.is_empty());
        Ok(())
    }

    #[test]
    fn adding_an_employer_suggestion_preserves_the_typed_address() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = start(dir.path())?;
        let (name, sector, platform, id) = sources::EMPLOYERS[0];
        app.board = "https://jobs.lever.co/anderes-board/123".into();
        let address = app.board.clone();
        app.finder.sample_probe = Some(|_, _| Ok("Gefunden".into()));
        click(
            &mut app,
            &ctx,
            &format!("Arbeitgeber auswählen · {} Vorschläge", employers::COUNT),
        );
        click(&mut app, &ctx, &format!("{name} · {sector}"));
        let reply = app
            .pending
            .take()
            .unwrap()
            .recv_timeout(Duration::from_secs(5))?;
        app.handle(reply)?;
        assert_eq!(app.board, address);
        assert_eq!(
            app.db.load(app.id)?.profile.sources,
            [Source::new(platform, id)]
        );
        Ok(())
    }

    #[test]
    fn unknown_boards_need_an_employer_before_the_check_and_keep_it_on_acceptance() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = start(dir.path())?;
        let source = board("Greenhouse", "https://jobs.lever.co/unknown-board/123")?;
        assert_eq!(source, Source::new("Lever", "unknown-board"));
        for platform in sources::NAMELESS {
            let other = Source::new(platform, "unknown-board");
            app.check_board_with(other.clone(), |_, _| panic!("unexpected check"))?;
            assert!(app.pending.is_none() && app.w.profile.sources.is_empty());
            assert_eq!(app.finder.employer.as_ref().unwrap().0, other);
            assert!(sees(&mut app, &ctx, "Name des Arbeitgebers"));
            click(&mut app, &ctx, "Nicht hinzufügen");
            assert!(app.finder.employer.is_none());
        }
        app.check_board_with(source.clone(), |_, _| panic!("missing name"))?;
        app.finder.employer.as_mut().unwrap().1 = "   ".into();
        app.check_board_with(source.clone(), |_, _| panic!("blank name"))?;
        assert!(app.pending.is_none());
        app.finder.employer.as_mut().unwrap().1 = "  Beispiel GmbH  ".into();
        app.check_board_with(source.clone(), |_, _| Ok("Eine Stelle gefunden".into()))?;
        assert!(app.db.load(app.id)?.profile.employers.is_empty());
        let reply = app
            .pending
            .take()
            .unwrap()
            .recv_timeout(Duration::from_secs(5))?;
        app.handle(reply)?;
        let p = app.db.load(app.id)?.profile;
        assert_eq!(p.sources, [source]);
        assert_eq!(p.employers["Lever unknown-board"], "Beispiel GmbH");
        assert!(app.finder.employer.is_none());
        Ok(())
    }

    #[test]
    fn accepting_a_failed_board_check_keeps_the_name_only_in_its_profile() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = start(dir.path())?;
        let source = Source::new("Ashby", "sample");
        app.check_board_with(source.clone(), |_, _| panic!("missing name"))?;
        app.finder.employer.as_mut().unwrap().1 = "Testfirma".into();
        app.check_board_with(source.clone(), |_, _| Err(anyhow!("Testfehler")))?;
        let reply = app
            .pending
            .take()
            .unwrap()
            .recv_timeout(Duration::from_secs(5))?;
        app.handle(reply)?;
        assert!(app.db.load(app.id)?.profile.employers.is_empty());
        assert!(sees(&mut app, &ctx, "Testfehler"));
        app.finder.employer.as_mut().unwrap().1.clear();
        click(&mut app, &ctx, "Trotzdem hinzufügen");
        assert!(app.w.profile.sources.is_empty());
        app.finder.employer.as_mut().unwrap().1 = "Testfirma".into();
        click(&mut app, &ctx, "Trotzdem hinzufügen");
        let p = app.db.load(app.id)?.profile;
        assert_eq!(p.sources, [source]);
        assert_eq!(p.employers["Ashby sample"], "Testfirma");
        app.check_board_with(Source::new("Personio", "new-board"), |_, _| {
            panic!("missing name")
        })?;
        app.finder.employer.as_mut().unwrap().1 = "Anderes Board".into();
        app.new_name = "Nächstes Profil".into();
        app.create()?;
        assert!(app.finder.employer.is_none() && app.w.profile.employers.is_empty());
        Ok(())
    }

    #[test]
    fn starters_and_boards_are_saved_only_after_a_decision() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = start(dir.path())?;
        click(&mut app, &ctx, "Startquellen übernehmen");
        assert_eq!(app.w.profile.sources.len(), sources::FEEDS.len() + 1);
        assert!(!sees(&mut app, &ctx, "Startquellen übernehmen"));

        assert!(board("Lever", "https://firma.de/karriere").is_err());
        assert_eq!(board("Ashby", "firma")?, Source::new("Ashby", "firma"));
        let source = board("Ashby", "https://jobs.lever.co/firma/1")?;
        assert_eq!(source, Source::new("Lever", "firma"));

        web_hit(&mut app);
        assert!(sees(&mut app, &ctx, ALL[0]));
        assert_eq!(app.w.profile.sources.len(), sources::FEEDS.len() + 1);
        app.checked(source.clone(), Err(anyhow!("HTTP 404")))?;
        assert!(sees(&mut app, &ctx, "Lever firma: HTTP 404"));
        click(&mut app, &ctx, "Nicht hinzufügen");
        assert!(!sees(&mut app, &ctx, "HTTP 404"));
        assert_eq!(app.w.profile.sources.len(), sources::FEEDS.len() + 1);
        app.checked(source.clone(), Ok("12 Stellen gefunden".into()))?;
        assert!(sees(&mut app, &ctx, "12 Stellen gefunden"));
        assert!(!sees(&mut app, &ctx, ALL[0]));
        assert!(app.check_board(source.clone()).is_err());

        let names = &mut app.w.profile.employers;
        names.insert(source.label(), "Firma GmbH".into());
        click(&mut app, &ctx, "Aktive Firmenquellen");
        click(&mut app, &ctx, "Entfernen");
        let p = app.db.load(app.id)?.profile;
        assert!(!p.sources.contains(&source) && p.employers.is_empty());
        Ok(())
    }

    #[test]
    fn filtering_portals_and_opening_suggestions_do_not_trigger_requests() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = start(dir.path())?;
        click(&mut app, &ctx, ALL[2]);
        app.finder.portal_filter = "stepstone".into();
        assert!(sees(&mut app, &ctx, "StepStone"));
        assert!(!sees(&mut app, &ctx, "hokify"));
        app.finder.portal_filter = "ÖSTERREICH".into();
        assert!(sees(&mut app, &ctx, "hokify"));
        click(&mut app, &ctx, ALL[2]);
        click(
            &mut app,
            &ctx,
            &format!("Arbeitgeber auswählen · {} Vorschläge", employers::COUNT),
        );
        assert!(sees(&mut app, &ctx, "Lingoda · Bildung"));
        app.finder.employer_filter = "  bildung ".into();
        assert!(sees(&mut app, &ctx, "Lingoda · Bildung"));
        assert!(!sees(&mut app, &ctx, "Unzer · Zahlungsverkehr"));
        app.finder.employer_filter = "UNZER".into();
        assert!(sees(&mut app, &ctx, "Unzer · Zahlungsverkehr"));
        assert!(!sees(&mut app, &ctx, "Lingoda · Bildung"));
        assert!(!app.busy() && app.w.profile.sources.is_empty());
        Ok(())
    }

    #[test]
    fn found_jobs_and_mail_links_need_a_click() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = start(dir.path())?;
        app.finder.found = vec![Job {
            source: "Manuell".into(),
            title: "Köchin".into(),
            company: "Firma GmbH".into(),
            url: "https://firma.de/1".into(),
            description: "Homeoffice möglich".into(),
            work_mode: Some(Mode::Unknown),
            ..Default::default()
        }];
        click(&mut app, &ctx, ALL[3]);
        assert!(sees(&mut app, &ctx, "Fundort: https://firma.de/1"));
        assert!(app.w.entries.is_empty());
        click(&mut app, &ctx, "Diese Stelle auf die Merkliste setzen");
        let e = &app.db.load(app.id)?.entries["https://firma.de/1"];
        assert_eq!((e.status.as_str(), e.job.remote), ("Merkliste", true));
        assert!(e.activity[0].text.ends_with("https://firma.de/1"));
        assert!(app.selected.is_some());

        app.select(None);
        app.page = Page::Search;
        app.offer(vec![Ok(vec![
            lead("https://firma.de/1"),
            lead("https://firma.de/2"),
            lead("https://firma.de/3"),
        ])])?;
        app.finder.leads[0].0 = true;
        app.finder.leads[1].0 = true;
        click(&mut app, &ctx, ALL[4]);
        click(&mut app, &ctx, "2 als Suchhinweise übernehmen");
        assert_eq!(app.status, "1 Suchhinweis übernommen, 1 schon vorhanden");
        let w = app.db.load(app.id)?;
        assert_eq!(w.entries.len(), 2);
        assert_eq!(w.entries["https://firma.de/1"].job.title, "Köchin");
        assert_eq!(w.entries["https://firma.de/2"].job.source, "Jobalarm");
        Ok(())
    }

    #[test]
    fn mail_preview_hides_identifiers_and_history_omits_them() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = start(dir.path())?;
        let url = "https://example.org/1?token=fake";
        app.offer(vec![Ok(vec![lead(url)])])?;
        assert_eq!(app.status, "1 Link gefunden");
        click(&mut app, &ctx, ALL[4]);
        assert!(sees(&mut app, &ctx, "Link zu example.org"));
        assert!(!sees(&mut app, &ctx, "token=fake"));
        click(&mut app, &ctx, "Vollständige Adresse anzeigen");
        assert!(sees(&mut app, &ctx, url));
        assert!(!app.busy() && app.db.load(app.id)?.entries.is_empty());
        click(&mut app, &ctx, "Koch (m/w/d)");
        click(&mut app, &ctx, "1 als Suchhinweis übernehmen");
        let w = app.db.load(app.id)?;
        let entry = w.entries.values().next().unwrap();
        assert_eq!(entry.job.url, url);
        assert_eq!(
            entry.activity[0].text,
            "Aus Jobalarm von example.org übernommen"
        );
        Ok(())
    }

    #[test]
    fn only_selected_alert_links_leave_the_preview_after_saving() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = start(dir.path())?;
        assert!(!app.finder.has_input());
        app.offer(vec![Ok(vec![
            lead("https://example.org/1"),
            Lead {
                title: "Andere Stelle".into(),
                ..lead("https://example.org/2")
            },
        ])])?;
        assert!(app.finder.has_input());
        click(&mut app, &ctx, ALL[4]);
        click(&mut app, &ctx, "Koch (m/w/d)");
        click(&mut app, &ctx, "1 als Suchhinweis übernehmen");
        assert_eq!(app.db.load(app.id)?.entries.len(), 1);
        assert!(app.finder.has_input());
        assert_eq!(app.finder.leads.len(), 1);
        assert_eq!(app.finder.leads[0].1.url, "https://example.org/2");
        assert!(!app.finder.leads[0].0);
        app.page = Page::Search;
        assert!(sees(&mut app, &ctx, "Andere Stelle"));
        click(&mut app, &ctx, "Andere Stelle");
        click(&mut app, &ctx, "1 als Suchhinweis übernehmen");
        assert_eq!(app.db.load(app.id)?.entries.len(), 2);
        assert!(!app.finder.has_input());
        Ok(())
    }

    fn preview_job(title: &str, url: &str) -> Job {
        Job {
            title: title.into(),
            url: url.into(),
            company: "Beispiel GmbH".into(),
            ..Default::default()
        }
    }

    #[test]
    fn preview_link_completes_the_matching_feed_without_replacing_its_details() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = start(dir.path())?;
        let url = url::Url::parse("https://example.org/stelle")?;
        let mut hint = preview_job("Service", url.as_str());
        hint.source = "Karriere.NRW".into();
        hint.id = "Karriere.NRW:latest:1".into();
        hint.details.expires = "2099-03-01".into();
        hint.location = "Bonn".into();
        let key = app
            .w
            .add(hint, Some(Source::new("Karriere.NRW", "")))
            .unwrap();
        let html = r#"<script type="application/ld+json">{"@type":"JobPosting","title":"Service",
            "description":"Im Team arbeiten Sie in Teilzeit.","employmentType":"PART_TIME"}</script>"#;
        app.manual.url = url.to_string();
        app.show_postings(Ok(sources::sample_postings(&url, html)))?;
        click(&mut app, &ctx, ALL[3]);
        click(&mut app, &ctx, "Diese Stelle auf die Merkliste setzen");
        let saved = app.db.load(app.id)?;
        assert_eq!(saved.entries.len(), 1);
        let job = &saved.entries[&key].job;
        assert!(!job.excerpt());
        assert_eq!(job.company, "Beispiel GmbH");
        assert_eq!(job.location, "Bonn");
        assert_eq!(job.source, "Karriere.NRW");
        assert_eq!(job.details.contract, "Teilzeit");
        assert_eq!(job.details.expires, "2099-03-01");
        assert!(job.description.starts_with("Im Team"));
        Ok(())
    }

    #[test]
    fn postings_sharing_a_page_keep_separate_keys_and_decisions_after_restart() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut app, _) = start(dir.path())?;
        let url = url::Url::parse("https://example.org/jobs")?;
        let html = r#"<script type="application/ld+json">[
            {"@type":"JobPosting","identifier":{"value":"123"},"title":"Koch","hiringOrganization":"Beispiel"},
            {"@type":"JobPosting","identifier":{"value":"124"},"title":"Koch","hiringOrganization":"Beispiel"},
            {"@type":"JobPosting","title":"Service","hiringOrganization":"Beispiel"},
            {"@type":"JobPosting","title":"Empfang","hiringOrganization":"Beispiel"}]</script>"#;
        let jobs = sources::sample_postings(&url, html);
        assert_eq!(jobs.len(), 4);
        assert_eq!(jobs[0].page_reference(), Some("123"));
        assert_eq!(jobs[1].page_reference(), Some("124"));
        for job in jobs {
            assert_eq!(job.url, url.as_str());
            app.capture(job, "Seite", false)?;
        }
        let key = app.selected.clone().unwrap();
        app.decide(&key, "In Arbeit")?;
        app.w = app.db.load(app.id)?;
        assert_eq!(app.w.entries.len(), 4);
        for (k, e) in &app.w.entries {
            assert_eq!(app.w.group(k).len(), 1);
            assert_eq!(e.status, if k == &key { "In Arbeit" } else { "Merkliste" });
        }
        let reversed = html
            .replace("123", "XXX")
            .replace("124", "123")
            .replace("XXX", "124");
        for job in sources::sample_postings(&url, &reversed) {
            assert!(app.capture(job, "Seite", false).is_err());
        }
        Ok(())
    }

    #[test]
    fn preview_marks_only_pages_that_exceed_the_limit() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = start(dir.path())?;
        let url = url::Url::parse("https://example.org/jobs")?;
        click(&mut app, &ctx, ALL[3]);
        for count in [21, 20] {
            let rows: Vec<_> = (0..count)
                .map(|id| serde_json::json!({"@type":"JobPosting","title":format!("Stelle {id}")}))
                .collect();
            let html = format!(
                r#"<script type="application/ld+json">{}</script>"#,
                serde_json::to_string(&rows)?
            );
            app.show_postings(Ok(sources::sample_postings(&url, &html)))?;
            assert_eq!(app.finder.found.len(), 20);
            assert_eq!(sees(&mut app, &ctx, "Vorschau gekürzt"), count > 20);
        }
        Ok(())
    }

    #[test]
    fn preview_survives_busy_reader_and_failed_replacement() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = start(dir.path())?;
        app.show_postings(Ok(vec![preview_job(
            "Erste Stelle",
            "https://example.org/1",
        )]))?;
        assert!(app.finder.has_input());
        let (_sender, receiver) = mpsc::channel();
        app.pending = Some(receiver);
        app.task.label = "Andere Aufgabe".into();
        click(&mut app, &ctx, ALL[3]);
        click(&mut app, &ctx, "Stelle aus dem Link lesen");
        assert!(app.pending.is_some());
        assert!(sees(&mut app, &ctx, "Erste Stelle"));
        app.pending = None;
        assert!(app.show_postings(Err(anyhow!("Testfehler"))).is_err());
        assert!(app.show_postings(Ok(Vec::new())).is_err());
        assert!(sees(&mut app, &ctx, "Erste Stelle"));
        app.show_postings(Ok(vec![preview_job(
            "Zweite Stelle",
            "https://example.org/2",
        )]))?;
        assert!(sees(&mut app, &ctx, "Zweite Stelle"));
        assert!(!sees(&mut app, &ctx, "Erste Stelle"));
        Ok(())
    }

    #[test]
    fn only_the_originating_profile_can_accept_a_pending_link_or_job() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut app, _) = start(dir.path())?;
        let first = app.id;
        let url = "https://example.org/stelle?token=fake";
        app.manual = preview_job("Angefangen", url);
        app.finder.initiative = true;
        app.finder.origin = "Meine Empfehlung".into();
        app.board = "profil-a".into();
        app.show_postings(Ok(vec![preview_job("Vorschau A", url)]))?;
        app.offer(vec![Ok(vec![lead(url)])])?;
        app.finder.leads[0].0 = true;
        app.new_name = "Anderes Profil".into();
        app.create()?;
        let second = app.id;
        assert_ne!(second, first);
        assert!(app.finder.leads.is_empty());
        assert!(!app.finder.has_input() && app.board.is_empty());
        assert_eq!(app.manual, Job::default());
        app.take_leads()?;
        assert!(app.db.load(second)?.entries.is_empty());
        assert!(!app.may_close(), "Auch das andere Profil hat noch Eingaben");
        app.closing = false;
        app.manual.title = "Angefangen in B".into();
        app.switch(first)?;
        assert_eq!(app.manual.title, "Angefangen");
        assert_eq!(app.board, "profil-a");
        assert!(app.finder.initiative);
        assert_eq!(app.finder.origin, "Meine Empfehlung");
        assert_eq!(app.finder.found[0].title, "Vorschau A");
        assert!(app.finder.leads[0].0);
        app.take_leads()?;
        assert!(
            app.db
                .load(first)?
                .entries
                .values()
                .any(|e| e.job.url == url)
        );
        app.switch(second)?;
        assert_eq!(app.manual.title, "Angefangen in B");
        assert!(!app.finder.has_input());
        app.delete_profile()?;
        crate::ui::tests::finish(&mut app)?;
        assert_eq!(app.id, first);
        assert_eq!(app.manual.title, "Angefangen");
        assert!(app.finder.leads.is_empty());
        Ok(())
    }

    #[test]
    fn restoring_a_backup_cannot_reuse_previews_for_the_same_profile_number() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut app, _) = start(dir.path())?;
        let original = app.id;
        let backup = dir.path().join("Original.sqlite3");
        app.create_backup(&backup)?;
        crate::ui::tests::finish(&mut app)?;
        app.offer(vec![Ok(vec![lead("https://example.org/1")])])?;
        app.finder.leads[0].0 = true;
        app.new_name = "Zweites".into();
        app.create()?;
        app.manual.title = "Nur hier".into();
        app.check_backup(&backup)?;
        crate::ui::tests::finish(&mut app)?;
        app.restore_backup()?;
        crate::ui::tests::finish(&mut app)?;
        assert_eq!(app.id, original);
        assert!(!app.unfinished_input());
        assert!(app.manual.title.is_empty() && app.finder.leads.is_empty());
        Ok(())
    }

    #[test]
    fn accepting_a_preview_preserves_manual_work_and_other_postings() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = start(dir.path())?;
        app.finder.initiative = true;
        assert!(app.finder.has_input());
        app.finder.initiative = false;
        app.finder.origin = "Empfehlung".into();
        assert!(app.finder.has_input());
        app.finder.initiative = true;
        app.manual = preview_job("Eigene Stelle", "https://example.org/eigen");
        app.manual.description = "Mein langer Stellentext".into();
        app.manual.location = "Köln".into();
        app.manual.remote = true;
        app.show_postings(Ok(vec![
            preview_job("Gelesene Stelle", "https://example.org/1"),
            preview_job("Weitere Stelle", "https://example.org/2"),
        ]))?;
        click(&mut app, &ctx, ALL[3]);
        click(&mut app, &ctx, "Diese Stelle auf die Merkliste setzen");
        let entry = &app.db.load(app.id)?.entries["https://example.org/1"];
        assert_eq!(entry.origin, "example.org");
        assert!(!entry.initiative);
        assert_eq!(app.finder.found.len(), 1);
        assert_eq!(app.finder.found[0].title, "Weitere Stelle");
        assert_eq!(app.manual.url, "https://example.org/eigen");
        assert_eq!(app.manual.title, "Eigene Stelle");
        assert_eq!(app.manual.location, "Köln");
        assert!(app.manual.remote);
        assert_eq!(app.manual.description, "Mein langer Stellentext");
        assert_eq!(app.finder.origin, "Empfehlung");
        assert!(app.finder.initiative);
        app.select(None);
        app.page = Page::Search;
        click(&mut app, &ctx, "Auf die Merkliste setzen");
        assert!(app.manual.title.is_empty() && app.finder.origin.is_empty());
        assert!(!app.finder.initiative);
        assert_eq!(app.finder.found[0].title, "Weitere Stelle");
        Ok(())
    }

    #[test]
    fn last_success_uses_the_feed_download_instead_of_the_replay_time() {
        let feed = Source::new("Jobicy", "");
        let board = Source::new("Lever", "test");
        let mut runs = [
            Run {
                time: "02.02.2026 01:15".into(),
                failed: vec![feed.clone()],
                ..Default::default()
            },
            Run {
                time: "02.02.2026 00:05".into(),
                ok: vec![feed.clone(), board.clone()],
                fetched: [(feed.label(), "01.02.2026 23:55".into())].into(),
                ..Default::default()
            },
        ];
        assert_eq!(
            last_success(&feed, &runs),
            "Jobicy · zuletzt erfolgreich 01.02.2026 23:55"
        );
        assert_eq!(
            last_success(&board, &runs),
            "Lever test · zuletzt erfolgreich 02.02.2026 00:05"
        );
        runs[1].fetched.clear();
        runs[1].logs.push(
            "Jobicy: 1 geladen · Zwischenspeicher vom 01.02. 23:55, nächster Abruf ab 02.02. 00:55"
                .into(),
        );
        assert_eq!(
            last_success(&feed, &runs),
            "Jobicy · zuletzt erfolgreich 01.02. 23:55"
        );
    }

    #[test]
    fn board_dates_and_accessible_actions_belong_to_individual_sources() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = start(dir.path())?;
        let [a, b, c] = ["alpha", "beta", "gamma"].map(|name| Source::new("Lever", name));
        app.w.profile.sources = vec![a.clone(), b.clone(), c.clone()];
        app.w.runs = vec![
            Run {
                time: "07.12.2026".into(),
                ok: vec![a],
                failed: vec![b.clone(), c],
                ..Default::default()
            },
            Run {
                time: "01.11.2026".into(),
                ok: vec![b],
                ..Default::default()
            },
        ];
        click(&mut app, &ctx, "Aktive Firmenquellen");
        for label in [
            "Lever alpha · zuletzt erfolgreich 07.12.2026",
            "Lever beta · zuletzt erfolgreich 01.11.2026",
            "Lever gamma · noch kein erfolgreicher Abruf",
        ] {
            assert!(sees(&mut app, &ctx, label), "{label}");
        }
        ctx.enable_accesskit();
        click(&mut app, &ctx, "Regeln und Obergrenzen der Quellen");
        assert!(!sees(
            &mut app,
            &ctx,
            "Lever beta · zuletzt erfolgreich 07.12.2026"
        ));
        let out = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, TALL)),
                ..Default::default()
            },
            |ctx| app.render(ctx),
        );
        let nodes = out.platform_output.accesskit_update.unwrap().nodes;
        for board in ["alpha", "beta", "gamma"] {
            let name = format!("Entfernen: Lever {board}");
            assert!(
                nodes
                    .iter()
                    .any(|(_, n)| n.role() == accesskit::Role::Button
                        && n.label() == Some(name.as_str()))
            );
        }
        let rules: Vec<_> = nodes
            .iter()
            .filter(|(_, n)| n.label().is_some_and(|s| s.starts_with("Regel, geprüft")))
            .collect();
        assert!(!rules.is_empty());
        assert!(rules.iter().all(|(_, n)| n.role() == accesskit::Role::Link));
        assert!(
            rules
                .iter()
                .any(|(_, n)| n.label().unwrap().ends_with(": Lever"))
        );
        Ok(())
    }

    #[test]
    fn external_portal_uses_selected_title_and_place_without_changing_the_profile() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = start(dir.path())?;
        app.w.profile.query = "Pflege; Rust".into();
        app.w.profile.region = "Bonn, Berlin".into();
        app.finder.portal_filter = "stepstone".into();
        click(&mut app, &ctx, ALL[2]);
        click(&mut app, &ctx, "Rust");
        click(&mut app, &ctx, "Berlin");
        assert_eq!(app.w.profile.query, "Pflege; Rust");
        assert_eq!(app.w.profile.region, "Bonn, Berlin");
        let pos = frame(&mut app, &ctx, TALL, vec![])
            .into_iter()
            .find(|(text, ..)| text == "StepStone")
            .unwrap()
            .1
            .center();
        let pointer = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        // No platform integration runs here. Inspect the requested URL without opening it.
        frame(
            &mut app,
            &ctx,
            TALL,
            vec![egui::Event::PointerMoved(pos), pointer(true)],
        );
        let out = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, TALL)),
                events: vec![pointer(false)],
                ..Default::default()
            },
            |ctx| app.render(ctx),
        );
        assert!(out.platform_output.commands.iter().any(|cmd| matches!(
            cmd, egui::OutputCommand::OpenUrl(open) if open.url == "https://www.stepstone.de/jobs/rust/in-berlin"
        )));
        app.w.profile.query = "Redaktion".into();
        app.w.profile.region.clear();
        frame(&mut app, &ctx, TALL, vec![]);
        assert_eq!(app.finder.portal_title, "Redaktion");
        assert!(app.finder.portal_place.is_empty() && !app.busy());
        Ok(())
    }

    #[test]
    fn adzuna_access_follows_the_session_even_without_a_draft() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = start(dir.path())?;
        let first = app.id;
        app.finder.set_test_access(Access::new("Test", "NurTest")?);
        app.new_name = "Zweites".into();
        app.create()?;
        assert!(app.finder.access().is_some());
        app.switch(first)?;
        assert!(app.finder.access().is_some());
        click(&mut app, &ctx, "Quellen und Importe");
        click(&mut app, &ctx, "Adzuna mit eigenem Schlüssel durchsuchen");
        click(&mut app, &ctx, "Zugangsdaten löschen");
        assert!(app.finder.access().is_none());
        assert!(sees(
            &mut app,
            &ctx,
            "Für alle Profile und geplanten Suchen übernehmen"
        ));
        assert!(!sees(&mut app, &ctx, "Zugangsdaten übernehmen"));
        Ok(())
    }

    #[test]
    fn parked_inputs_never_restore_deleted_or_unsubmitted_adzuna_credentials() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = start(dir.path())?;
        let first = app.id;
        app.w.profile.sources = vec![Source::new("Adzuna", "de")];
        app.manual.title = "Angefangene Stelle".into();
        app.finder.set_test_access(Access::new("Test", "NurTest")?);
        app.new_name = "Zweites".into();
        app.create()?;
        let second = app.id;
        assert!(
            app.parked
                .get_mut(&first)
                .unwrap()
                .finder
                .access()
                .is_none()
        );
        // Simulate the same key being available through the Windows vault.
        app.finder.set_test_access(Access::new("Test", "NurTest")?);
        click(&mut app, &ctx, "Quellen und Importe");
        click(&mut app, &ctx, "Adzuna mit eigenem Schlüssel durchsuchen");
        click(&mut app, &ctx, "Zugangsdaten löschen");
        app.switch(first)?;
        assert_eq!(app.manual.title, "Angefangene Stelle");
        assert!(app.finder.access().is_none());
        assert!(sees(&mut app, &ctx, "Adzuna wird ausgelassen"));
        app.finder.app_id = "Test".into();
        app.finder.app_key = "NichtUebernommen".into();
        app.switch(second)?;
        assert!(app.finder.app_id.is_empty() && app.finder.app_key.is_empty());
        let parked = &app.parked[&first].finder;
        assert!(parked.app_id.is_empty() && parked.app_key.is_empty());
        app.switch(first)?;
        assert!(app.finder.app_id.is_empty() && app.finder.app_key.is_empty());
        assert_eq!(app.manual.title, "Angefangene Stelle");
        Ok(())
    }

    #[test]
    fn scheduled_search_waits_for_adzuna_access_but_keeps_other_sources() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut app, _) = start(dir.path())?;
        app.w.profile.query = "Koch".into();
        app.w.profile.schedule.hours = 6;
        app.w.profile.schedule.last = 1;
        app.w.profile.sources = vec![Source::new("Adzuna", "de")];
        assert!(app.finder.access().is_none());
        app.scheduled()?;
        assert!(!app.busy());
        assert_eq!(app.w.profile.schedule.last, 1);
        let demo = Source::new("Demo", "");
        app.w.profile.sources.push(demo.clone());
        app.scheduled()?;
        assert_eq!(app.live.as_ref().unwrap().open, [demo]);
        crate::ui::tests::finish(&mut app)?;
        assert!(app.w.runs[0].failed.is_empty());
        assert_eq!(app.w.profile.sources.len(), 2);
        Ok(())
    }

    #[test]
    fn adzuna_needs_access_and_opened_sections_fit() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = start(dir.path())?;
        web_hit(&mut app);
        app.w.profile.query = "Koch, Köchin".into();
        app.w.profile.sources = vec![Source::new("Adzuna", "de"), Source::new("Lever", "a")];
        app.finder.leads = vec![(false, lead("https://firma.de/2"))];
        app.finder.rejected = Some((Source::new("Ashby", "b"), "HTTP 404".into()));
        for label in ALL {
            click(&mut app, &ctx, label);
        }
        assert!(sees(&mut app, &ctx, "Live suchen  ·  1 Quelle"));
        assert!(sees(&mut app, &ctx, "Adzuna wird ausgelassen"));
        for size in [egui::vec2(1180., 6000.), egui::vec2(425., 9000.)] {
            frame(&mut app, &ctx, size, vec![]);
            for (text, area, clip) in frame(&mut app, &ctx, size, vec![]) {
                assert!(
                    !area.is_positive()
                        || area.left() >= clip.left() - 1. && area.right() <= clip.right() + 1.,
                    "{size:?} {text}"
                );
            }
        }
        app.finder.app_id = "ab12".into();
        app.finder.app_key = "geheim34".into();
        click(&mut app, &ctx, "Zugangsdaten übernehmen");
        assert!(app.finder.app_key.is_empty() && app.finder.access().is_some());
        assert!(sees(&mut app, &ctx, "Live suchen  ·  2 Quellen"));
        app.save_all()?;
        click(&mut app, &ctx, "Zugangsdaten löschen");
        assert!(app.finder.access().is_none());
        let p = app.db.load(app.id)?.profile;
        assert!(p.sources == [Source::new("Lever", "a")]);
        assert!(!serde_json::to_string(&p)?.contains("geheim34"));
        Ok(())
    }
}
