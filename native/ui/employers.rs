//! Optional public employer boards. Opening the list never initiates a request.
use super::*;

use sources::EMPLOYERS as BOARDS;

pub(super) const COUNT: usize = BOARDS.len();

pub(super) fn choose(
    ui: &mut Ui,
    current: &[Source],
    filter: &mut String,
    more: &mut usize,
) -> Option<Source> {
    ui.collapsing(
        format!("Arbeitgeber auswählen · {COUNT} Vorschläge"),
        |ui| directory(ui, current, filter, more),
    )
    .body_returned
    .flatten()
}

fn directory(
    ui: &mut Ui,
    current: &[Source],
    filter: &mut String,
    more: &mut usize,
) -> Option<Source> {
    let mut selected = None;
    design::hint(
        ui,
        "Ein Klick prüft die Stellenliste und fügt sie bei Erfolg diesem Profil hinzu. Die Listen können internationale Stellen und Anzeigen ohne Volltext enthalten.",
    );
    if field(ui, "Arbeitgeber nach Name oder Branche filtern", filter) {
        *more = 0;
    }
    let query = fold(filter);
    let matches: Vec<_> = BOARDS
        .iter()
        .filter(|(name, sector, ..)| {
            if query.is_empty() {
                return true;
            }
            let terms = fold(&format!("{name} {sector}"));
            query.split_whitespace().all(|word| terms.contains(word))
        })
        .collect();
    if matches.is_empty() {
        ui.label(
            "Keine Firma gefunden. Ändere den Filter oder füge oben eine Karriereadresse ein.",
        );
        return None;
    }
    let columns = if ui.available_width() >= 745. { 2 } else { 1 };
    let batch = columns * ((ui.ctx().screen_rect().height() / 72.) as usize).max(5);
    let limit = matches.len().min(batch + *more);
    ui.horizontal_wrapped(|ui| {
        design::hint(ui, format!("{limit} von {} Arbeitgebern", matches.len()));
        if !filter.is_empty() && ui.small_button("Auswahl zurücksetzen").clicked() {
            filter.clear();
            *more = 0;
        }
    });
    for row in matches[..limit].chunks(columns) {
        ui.columns(columns, |cols| {
            for (col, &&(name, sector, platform, id)) in cols.iter_mut().zip(row) {
                let source = Source::new(platform, id);
                let known = current.contains(&source);
                let mark = if known { " · aktiv" } else { "" };
                let mut job = egui::text::LayoutJob::default();
                for text in [
                    design::bold(col, name, 17.),
                    RichText::new(format!(" · {sector}{mark}"))
                        .size(15.)
                        .color(design::MUTED),
                ] {
                    text.append_to(
                        &mut job,
                        col.style(),
                        egui::FontSelection::Default,
                        egui::Align::Center,
                    );
                }
                let button = egui::Button::new(job)
                    .wrap()
                    .min_size(egui::vec2(col.available_width(), 36.));
                if col
                    .add_enabled(!known, button)
                    .on_hover_text(source.label())
                    .clicked()
                {
                    selected = Some(source);
                }
            }
        });
    }
    if limit < matches.len() && ui.button("Weitere Arbeitgeber anzeigen").clicked() {
        *more += batch;
    }

    selected
}

pub(super) fn add(profile: &mut Profile, source: Source) {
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
