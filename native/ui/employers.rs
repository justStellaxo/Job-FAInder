//! Optional public employer boards. Opening the list never initiates a request.
use super::*;

// Label, sector, platform and public employer ID. See docs/arbeitgeber.md.
const BOARDS: &[(&str, &str, &str, &str)] = &[
    ("Ace & Tate", "Augenoptik", "SmartRecruiters", "AceTate"),
    (
        "ALPADIA Language Schools",
        "Bildung",
        "SmartRecruiters",
        "AlpadiaLanguageSchoolsSA",
    ),
    ("Artemed", "Gesundheit", "SmartRecruiters", "ArtemedSE"),
    (
        "ATP architekten ingenieure",
        "Bau und Planung",
        "SmartRecruiters",
        "ATParchitekteningenieure",
    ),
    (
        "Austro Holding",
        "Möbel und Industrie",
        "SmartRecruiters",
        "AustroHolding",
    ),
    ("BayWa", "Agrar und Technik", "SmartRecruiters", "BayWaAG"),
    ("Bosch", "Industrie", "SmartRecruiters", "BoschGroup"),
    (
        "Breuninger",
        "Handel",
        "SmartRecruiters",
        "ebreuningergmbhco",
    ),
    (
        "COMPO EXPERT",
        "Düngemittel",
        "SmartRecruiters",
        "COMPOEXPERTGmbH",
    ),
    ("Contentful", "Software", "Greenhouse", "contentful"),
    ("Contilia", "Gesundheit", "SmartRecruiters", "Contilia1"),
    (
        "Deloitte Österreich",
        "Wirtschaftsprüfung",
        "SmartRecruiters",
        "DeloitteAT",
    ),
    ("DO & CO", "Catering", "SmartRecruiters", "DOCO1"),
    (
        "DOL Group",
        "Landwirtschaft",
        "SmartRecruiters",
        "DOLGroupGmbH",
    ),
    (
        "Drees & Sommer",
        "Bau und Planung",
        "SmartRecruiters",
        "DreesSommerSE",
    ),
    (
        "ENERTRAG",
        "Erneuerbare Energien",
        "SmartRecruiters",
        "ENERTRAG",
    ),
    (
        "European Homecare",
        "Soziales",
        "SmartRecruiters",
        "EuropeanHomecareGmbH",
    ),
    ("Flink", "Lieferdienst", "SmartRecruiters", "Flink3"),
    (
        "G.RAU",
        "Metallverarbeitung",
        "SmartRecruiters",
        "GRAUGmbHCoKG",
    ),
    (
        "Gesellschaft für Gesundheit und Pädagogik",
        "Pflege und Soziales",
        "SmartRecruiters",
        "GesellschaftFrGesundheitUndPdagogikMbH",
    ),
    ("GetYourGuide", "Tourismus", "Ashby", "GetYourGuide"),
    (
        "Greiner",
        "Kunststofftechnik",
        "SmartRecruiters",
        "GreinerAG",
    ),
    ("H&M Group", "Handel", "SmartRecruiters", "HMGroup"),
    ("Hazelcast", "Software", "Pinpoint", "hazelcast"),
    ("JYSK", "Handel", "SmartRecruiters", "JYSK"),
    ("Krombacher", "Getränke", "SmartRecruiters", "Krombacher"),
    ("Lingoda", "Bildung", "Pinpoint", "careersforyou"),
    (
        "McDonald’s Österreich",
        "Gastronomie",
        "SmartRecruiters",
        "McDonaldsOesterreich",
    ),
    ("METRO/MAKRO", "Großhandel", "SmartRecruiters", "METROMAKRO"),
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
        "Rhein Group",
        "Kfz-Handwerk",
        "SmartRecruiters",
        "RheinGroup",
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
    ("softgarden", "Software", "softgarden", "softgarden"),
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
    ("Swissquote", "Bankwesen", "SmartRecruiters", "Swissquote"),
    (
        "Umdasch Group",
        "Bau und Ladenbau",
        "SmartRecruiters",
        "UmdaschGroup",
    ),
    ("Unzer", "Zahlungsverkehr", "Lever EU", "unzer"),
    (
        "Variosystems",
        "Elektronikfertigung",
        "SmartRecruiters",
        "VariosystemsAG",
    ),
    ("Vitos", "Gesundheit", "SmartRecruiters", "VitosgGmbH"),
    ("WAREMA", "Handwerk", "SmartRecruiters", "WAREMARenkhoffSE"),
    (
        "Werner & Mertz",
        "Reinigungsmittel",
        "SmartRecruiters",
        "WernerMertzGmbH",
    ),
    ("Xeneta", "Logistik", "Pinpoint", "xeneta"),
];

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
