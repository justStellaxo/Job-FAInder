//! Optional public employer boards. Opening the list never initiates a request.
use super::*;

// Label, sector, platform and public employer ID. See docs/arbeitgeber.md.
const BOARDS: &[(&str, &str, &str, &str)] = &[
    ("Artemed", "Gesundheit", "SmartRecruiters", "ArtemedSE"),
    (
        "Breuninger",
        "Handel",
        "SmartRecruiters",
        "ebreuningergmbhco",
    ),
    ("Bosch", "Industrie", "SmartRecruiters", "BoschGroup"),
    ("Contentful", "Software", "Greenhouse", "contentful"),
    ("Contilia", "Gesundheit", "SmartRecruiters", "Contilia1"),
    (
        "Drees & Sommer",
        "Bau und Planung",
        "SmartRecruiters",
        "DreesSommerSE",
    ),
    (
        "European Homecare",
        "Soziales",
        "SmartRecruiters",
        "EuropeanHomecareGmbH",
    ),
    ("Flink", "Lieferdienst", "SmartRecruiters", "Flink3"),
    ("GetYourGuide", "Tourismus", "Ashby", "GetYourGuide"),
    ("H&M Group", "Handel", "SmartRecruiters", "HMGroup"),
    ("Hazelcast", "Software", "Pinpoint", "hazelcast"),
    ("JYSK", "Handel", "SmartRecruiters", "JYSK"),
    ("Lingoda", "Bildung", "Pinpoint", "careersforyou"),
    (
        "McDonald’s Österreich",
        "Gastronomie",
        "SmartRecruiters",
        "McDonaldsOesterreich",
    ),
    ("Motel One", "Hotellerie", "SmartRecruiters", "MotelOne"),
    ("Netlight", "IT-Beratung", "Lever", "netlight"),
    ("Octopus Energy", "Energie", "Lever", "octoenergy"),
    ("Personio", "Software", "Personio", "personio"),
    (
        "REWE International",
        "Handel",
        "SmartRecruiters",
        "REWEInternationalDienstleistungsgesellschaftmbH",
    ),
    (
        "Robert Bosch Krankenhaus",
        "Gesundheit",
        "SmartRecruiters",
        "RobertBoschKrankenhausGmbH",
    ),
    (
        "Schnellecke Logistics",
        "Logistik",
        "SmartRecruiters",
        "SchnelleckeLogistics",
    ),
    ("Sika", "Bauchemie", "SmartRecruiters", "SikaAG"),
    (
        "SR Technics",
        "Luftfahrt",
        "SmartRecruiters",
        "SRTechnicsSwitzerlandLtd",
    ),
    ("Stäubli", "Industrie", "SmartRecruiters", "StaubliGroup"),
    (
        "Swiss Medical Network",
        "Gesundheit",
        "SmartRecruiters",
        "SwissMedicalNetwork1",
    ),
    ("Unzer", "Zahlungsverkehr", "Lever EU", "unzer"),
    ("Vitos", "Gesundheit", "SmartRecruiters", "VitosgGmbH"),
    ("WAREMA", "Handwerk", "SmartRecruiters", "WAREMARenkhoffSE"),
    ("Xeneta", "Logistik", "Pinpoint", "xeneta"),
    ("softgarden", "Software", "softgarden", "softgarden"),
];

pub(super) fn choose(ui: &mut Ui, current: &[Source]) -> Option<Source> {
    let mut selected = None;
    ui.collapsing(format!("Arbeitgeber auswählen · {} Vorschläge", BOARDS.len()), |ui| {
        ui.label("Ein Klick prüft das Board und fügt es bei Erfolg diesem Profil hinzu. Die Listen können internationale Stellen und Anzeigen ohne Volltext enthalten.");
        ui.horizontal_wrapped(|ui| {
            for &(name, sector, platform, id) in BOARDS {
                let source = Source::new(platform, id);
                let known = current.contains(&source);
                let mark = if known { " · aktiv" } else { "" };
                if ui.add_enabled(!known, egui::Button::new(format!("{name} · {sector}{mark}")))
                    .on_hover_text(source.label()).clicked() {
                    selected = Some(source);
                }
            }
        });
    });
    selected
}

pub(super) fn add(profile: &mut Profile, source: Source) {
    if sources::NAMELESS.contains(&source.name.as_str())
        && let Some(&(name, ..)) = BOARDS
            .iter()
            .find(|&&(_, _, platform, id)| source.name == platform && source.board == id)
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
