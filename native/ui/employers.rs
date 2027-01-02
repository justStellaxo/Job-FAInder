//! Optional public employer boards. Opening the list never initiates a request.
use super::*;

use sources::EMPLOYERS as BOARDS;

pub(super) const COUNT: usize = BOARDS.len();

pub(super) fn choose(
    ui: &mut Ui,
    current: &[Source],
    filter: &mut String,
    more: &mut usize,
    jump: bool,
) -> Option<Source> {
    search_page::section(
        ui,
        tr_format!(
            "Select employer · {COUNT} suggestions",
            "Arbeitgeber auswählen · {COUNT} Vorschläge"
        ),
        jump,
        |ui| directory(ui, current, filter, more),
    )
    .flatten()
}

fn directory(
    ui: &mut Ui,
    current: &[Source],
    filter: &mut String,
    more: &mut usize,
) -> Option<Source> {
    let mut selected = None;
    const FILTER: &str = "Arbeitgeber nach Name oder Branche filtern";
    let search = field_response(ui, FILTER, crate::language::label(FILTER), filter);
    design::explanation(
        ui,
        tr!(
            "Filters stay local. Clicking fetches listings without keywords. Successful boards become live sources. Lists may include international jobs and excerpts.",
            "Der Filter bleibt lokal. Mit einem Klick rufst du die Stellenliste ohne Suchbegriffe ab. Bei Erfolg kommt sie als Live-Quelle hinzu. Listen können internationale Stellen und Anzeigen ohne Volltext enthalten."
        ),
    );
    if search.changed() {
        *more = 0;
    }
    let query = fold(filter);
    let matches: Vec<_> = BOARDS
        .iter()
        .filter(|(name, sector, ..)| search_page::directory_match(&query, name, sector))
        .collect();
    let columns = if ui.available_width() >= 745. { 2 } else { 1 };
    let batch = columns * ((ui.ctx().screen_rect().height() / 72.) as usize).max(5);
    let limit = matches.len().min(batch + *more);
    ui.horizontal_wrapped(|ui| {
        let count = matches.len();
        let count = ui.label(design::bold(
            ui,
            tr_format!(
                "{count} of {COUNT} employers · {limit} shown",
                "{count} von {COUNT} Arbeitgebern · {limit} angezeigt"
            ),
            16.,
        ));
        announce(&count, accesskit::Live::Polite);
        if !filter.is_empty()
            && ui
                .small_button(tr!("Reset selection", "Auswahl zurücksetzen"))
                .clicked()
        {
            filter.clear();
            *more = 0;
            search.request_focus();
            search.scroll_to_me(None);
        }
    });
    if matches.is_empty() {
        ui.label(
            tr!("No company found. Change filters or use “Add employer” with a careers URL.", "Keine Firma gefunden. Ändere den Filter oder nutze „Arbeitgeber hinzufügen“ für eine Karriereadresse."),
        );
    }
    // A request to reveal more belongs only to the next pass of this directory.
    let reveal = ui.make_persistent_id("reveal employers");
    let pass = ui.ctx().cumulative_pass_nr();
    let mut focus = ui
        .data_mut(|d| d.remove_temp::<(u64, usize)>(reveal))
        .filter(|&(when, _)| when == pass)
        .map(|(_, index)| index);
    let mut index = 0;
    for row in matches[..limit].chunks(columns) {
        ui.columns(columns, |cols| {
            for (col, &&(name, sector, platform, id)) in cols.iter_mut().zip(row) {
                let source = Source::new(platform, id);
                let known = current.contains(&source);
                let mark = if known { tr!(" · active", " · aktiv") } else { "" };
                let mut job = egui::text::LayoutJob::default();
                for text in [
                    design::bold(col, name, 17.),
                    RichText::new(format!(" · {sector}{mark}"))
                        .small()
                        .color(design::MUTED),
                ] {
                    text.append_to(
                        &mut job,
                        col.style(),
                        egui::FontSelection::Default,
                        egui::Align::Center,
                    );
                }
                // Keep the focus outline while removing the grid of idle borders.
                let fill = col.visuals().faint_bg_color;
                let inactive = &mut col.visuals_mut().widgets.inactive;
                inactive.weak_bg_fill = fill;
                inactive.bg_stroke = egui::Stroke::NONE;
                let button = egui::Button::new(job)
                    .wrap()
                    .min_size(egui::vec2(col.available_width(), 36.));
                // A reply may arrive while the user is already typing. Move
                // only if this exact button still has focus as it is disabled.
                if known && col.memory(|m| m.has_focus(col.next_auto_id())) {
                    focus = Some(index + 1);
                }
                let response = col
                    .add_enabled(!known, button)
                    .on_hover_text(source.label());
                if !known {
                    col.ctx().accesskit_node_builder(response.id, |node| {
                        node.set_description(tr!("Fetch listings without keywords and add as a live source on success", "Stellenliste ohne Suchbegriffe abrufen und bei Erfolg als Live-Quelle hinzufügen"));
                    });
                }
                if !known && focus.is_some_and(|start| index >= start) {
                    focus = None;
                    response.request_focus();
                    response.scroll_to_me(None);
                }
                if response.clicked() {
                    selected = Some(source);
                }
                index += 1;
            }
        });
    }
    if limit < matches.len() {
        let next = ui.button(tr!("Show more employers", "Weitere Arbeitgeber anzeigen"));
        if focus.is_some() {
            next.request_focus();
            next.scroll_to_me(None);
        }
        if next.clicked() {
            *more += batch;
            ui.data_mut(|d| d.insert_temp(reveal, (pass + 1, limit)));
        }
    } else if focus.is_some() {
        search.request_focus();
        search.scroll_to_me(None);
    }

    selected
}

pub(super) fn add(profile: &mut Profile, source: Source) {
    if profile.sources.contains(&source) {
        return;
    }
    if sources::NAMELESS.contains(&source.name.as_str())
        && let Some(name) = sources::employer_name(&source)
    {
        profile
            .employers
            .entry(source.label())
            .or_insert_with(|| name.into());
    }
    profile.sources.push(source);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn employer_options_are_unique_and_respect_custom_names() {
        let mut profile = Profile::default();
        for &(_, _, platform, id) in BOARDS {
            let source = Source::new(platform, id);
            assert!(sources::BOARDS.contains(&platform));
            assert!(!profile.sources.contains(&source));
            add(&mut profile, source);
        }
        assert_eq!(profile.employers["Lever EU unzer"], "Unzer");
        let mut custom = Profile::default();
        custom
            .employers
            .insert("Lever EU unzer".into(), "Eigene Angabe".into());
        add(&mut custom, Source::new("Lever EU", "unzer"));
        assert_eq!(custom.employers["Lever EU unzer"], "Eigene Angabe");
    }

    #[test]
    #[ignore = "one public request per listed employer"]
    fn live_employer_choices() {
        let mut failures = Vec::new();
        for &(name, _, platform, id) in BOARDS {
            let answer = sources::probe(&Source::new(platform, id), &AtomicBool::new(false));
            match answer {
                Ok(text) if text.contains("zum Beispiel") => println!("{name}: {text}"),
                other => failures.push((name, other)),
            }
            std::thread::sleep(Duration::from_secs(1));
        }
        assert!(failures.is_empty(), "{failures:?}");
    }
}
