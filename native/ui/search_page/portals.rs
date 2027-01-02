//! Browser links stay separate from the sources used by live and scheduled searches.
use super::*;

pub(super) static COUNT: std::sync::LazyLock<usize> =
    std::sync::LazyLock::new(|| sources::portals("", "").len());

/// One selection per portal search. Revert to the first option when a term disappears.
fn portal_choice<'a>(
    ui: &mut Ui,
    label: &str,
    terms: impl IntoIterator<Item = &'a str>,
    choice: &mut String,
) {
    let mut seen = BTreeSet::new();
    let options: Vec<_> = terms
        .into_iter()
        .filter(|term| seen.insert(*term))
        .collect();
    if !options.contains(&choice.as_str()) {
        *choice = options.first().copied().unwrap_or_default().into();
    }
    if options.len() <= 1 {
        let selection = if choice.is_empty() {
            tr!("unspecified", "keine Angabe")
        } else {
            choice.as_str()
        };
        design::hint(ui, format!("{label} · {selection}"));
    } else {
        ui.horizontal_wrapped(|ui| {
            ui.strong(label);
            for option in options {
                ui.radio_value(choice, option.to_owned(), option);
            }
        });
    }
}

impl App {
    /// Opening or filtering the directory has no network effect. Only the
    /// individual hyperlinks below hand an address to the browser.
    pub(super) fn portals(&mut self, ui: &mut Ui, jump: bool) -> bool {
        section(ui, tr!("Open more job boards in browser", "Weitere Portale im Browser öffnen"), jump, |ui| {
            let state = &mut self.finder;
            if state.portal_profile != self.id {
                state.portal_profile = self.id;
                state.portal_title.clear();
                state.portal_place.clear();
            }
            design::explanation(ui, tr!("Filtering is local. Opening a board may send the title, location or both. Links marked * send no keywords. Search those sites manually.", "Der Filter bleibt lokal. Erst beim Öffnen erhält das Portal je nach Anbieter Titel, Ort oder beides. Links mit * senden keine Suchbegriffe. Suche dort von Hand."));
            let profile = &self.w.profile;
            portal_choice(ui, tr!("Title for job boards", "Titel für Portale"), sources::terms(&profile.query), &mut state.portal_title);
            portal_choice(ui, tr!("Location for job boards", "Ort für Portale"), sources::places(&profile.region), &mut state.portal_place);
            let filter = &mut state.portal_filter;
            const FILTER: &str = "Portale nach Name oder Gruppe filtern";
            let search = field_response(ui, FILTER, crate::language::label(FILTER), filter);
            let query = fold(filter);
            let title = &state.portal_title;
            let place = &state.portal_place;
            let portals = sources::portals(title, place);
            let matching: Vec<_> = portals
                .iter()
                .enumerate()
                .filter(|(_, portal)| directory_match(&query, portal.name, crate::language::label(portal.group)))
                .collect();
            ui.horizontal_wrapped(|ui| {
                let count = ui.label(
                    RichText::new(tr_format!("{} of {} job boards", "{} von {} Portalen", matching.len(), portals.len()))
                        .small()
                        .color(design::MUTED),
                );
                announce(&count, accesskit::Live::Polite);
                if !filter.is_empty() && ui.small_button(tr!("Reset job board filters", "Portalfilter zurücksetzen")).clicked() {
                    filter.clear();
                    search.request_focus();
                    search.scroll_to_me(None);
                }
            });
            let capture = design::link(ui, tr!("Add a job manually", "Gefundene Stelle von Hand erfassen")).clicked();
            if matching.is_empty() {
                ui.label(tr!("No matching job board. Try a name or group such as Austria.", "Kein Portal gefunden. Versuche einen Namen oder eine Gruppe wie Österreich."));
                return capture;
            }

            // Compare generated addresses instead of maintaining another list
            // of portals that omit a place, ignore Remote or require a title.
            let no_title = (!title.is_empty()).then(|| sources::portals("", place));
            let no_place = (!place.is_empty()).then(|| sources::portals(title, ""));
            for group in matching.chunk_by(|a, b| a.1.group == b.1.group) {
                ui.add_space(6.);
                ui.label(design::bold(ui, format!("{} · {}", crate::language::label(group[0].1.group), group.len()), 17.));
                ui.horizontal_wrapped(|ui| {
                    for &(i, portal) in group {
                        let description = match (
                            no_title.as_ref().is_some_and(|links| links[i].url != portal.url),
                            no_place.as_ref().is_some_and(|links| links[i].url != portal.url),
                        ) {
                            (true, true) => tr_format!("Open in browser with title “{title}” and location “{place}”", "Im Browser mit Titel „{title}“ und Ort „{place}“ öffnen"),
                            (true, false) => tr_format!("Open in browser with title “{title}” only", "Im Browser nur mit Titel „{title}“ öffnen"),
                            (false, true) => tr_format!("Open in browser with location “{place}” only", "Im Browser nur mit Ort „{place}“ öffnen"),
                            _ => tr!("Open in browser without keywords and search manually", "Im Browser ohne Suchbegriffe öffnen und selbst suchen").into(),
                        };
                        let mark = if portal.filled { "" } else { " *" };
                        let link = design::external(ui, &format!("{}{mark}", portal.name), &portal.url);
                        ui.ctx().accesskit_node_builder(link.id, |node| {
                            node.set_label(portal.name);
                            node.set_description(description.as_str());
                        });
                        link.on_hover_text(description);
                    }
                });
            }
            capture
        }).unwrap_or_default()
    }
}
