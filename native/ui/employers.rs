//! Optional public employer boards. Opening the list never initiates a request.
use super::*;

use sources::EMPLOYERS as BOARDS;

pub(super) const COUNT: usize = BOARDS.len();

pub(super) fn choose(ui: &mut Ui, current: &[Source], filter: &mut String) -> Option<Source> {
    let mut selected = None;
    ui.collapsing(format!("Arbeitgeber auswählen · {COUNT} Vorschläge"), |ui| {
        ui.label("Ein Klick prüft das Board und fügt es bei Erfolg diesem Profil hinzu. Die Listen können internationale Stellen und Anzeigen ohne Volltext enthalten.");
        field(ui, "Arbeitgeber nach Name oder Branche filtern", filter);
        let term = filter.trim().to_lowercase();
        let mut shown = 0;
        ui.horizontal_wrapped(|ui| {
            for &(name, sector, platform, id) in BOARDS {
                if !term.is_empty() && !name.to_lowercase().contains(&term)
                    && !sector.to_lowercase().contains(&term) {
                    continue;
                }
                shown += 1;
                let source = Source::new(platform, id);
                let known = current.contains(&source);
                let mark = if known { " · aktiv" } else { "" };
                if ui.add_enabled(!known, egui::Button::new(format!("{name} · {sector}{mark}")))
                    .on_hover_text(source.label()).clicked() {
                    selected = Some(source);
                }
            }
        });
        ui.small(format!("{shown} von {COUNT} Arbeitgebern"));
    });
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
