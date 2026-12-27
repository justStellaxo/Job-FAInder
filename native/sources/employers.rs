//! Public employer directory shared by the picker, board checks and searches.
use super::{BOARDS, FEEDS, Source, detect};
use crate::model::Entry;
use std::borrow::Cow;

// Label, sector, platform and public employer ID. See docs/arbeitgeber.md.
pub const EMPLOYERS: &[(&str, &str, &str, &str)] = &[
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

/// Only use a directory label when the source didn't provide a company.
pub fn employer_name(source: &Source) -> Option<&'static str> {
    EMPLOYERS.iter().find_map(|&(name, _, platform, id)| {
        (source.name == platform && source.board == id).then_some(name)
    })
}

impl crate::model::Job {
    /// Pass a job to an output that has no board context of its own.
    /// Only old postings with unresolved board names need a temporary copy.
    pub fn with_employer(&self, board: Option<&Source>) -> Cow<'_, Self> {
        let company = self.employer_name(board).unwrap_or_default();
        if company == self.company {
            Cow::Borrowed(self)
        } else {
            Cow::Owned(Self {
                company: company.into(),
                ..self.clone()
            })
        }
    }

    /// Earlier searches kept the board id if the provider had no company
    /// name. Keep the saved data intact, but never address a letter to an id.
    pub fn employer_name(&self, board: Option<&Source>) -> Option<&str> {
        let company = self.company.trim();
        // A saved application can predate the current entry's provider.
        let board = board.filter(|s| self.source.is_empty() || s.name == self.source);
        let name = board.map_or(self.source.as_str(), |s| s.name.as_str());
        // Old feeds and search hints kept transport details in the raw
        // company field. They identify a source, never an employer.
        if company.eq_ignore_ascii_case("Siehe Anzeige")
            || (name == "Jobalarm" && company.starts_with("Siehe Anzeige (Mail von "))
            || (FEEDS.contains(&name) && company == "latest")
            || (matches!(name, "Websuche" | "SearXNG" | "Jobalarm")
                && company.contains('.')
                && company
                    .chars()
                    .all(|c| c.is_alphanumeric() || matches!(c, '-' | '.')))
            || (company.contains('.')
                && crate::model::web_url(&self.url).is_some_and(|url| {
                    url.host_str().is_some_and(|host| {
                        company
                            .trim_start_matches("www.")
                            .eq_ignore_ascii_case(host.trim_start_matches("www."))
                    })
                }))
        {
            return None;
        }
        if BOARDS.contains(&name) {
            let inferred;
            let source = if let Some(s) = board {
                Some(s)
            } else {
                // Older imports may retain only a provider URL or a namespaced id.
                inferred = detect(&self.url).filter(|s| s.name == name).or_else(|| {
                    let (platform, rest) = self.id.split_once(':')?;
                    let (board, _) = rest.split_once(':')?;
                    (platform == name).then(|| Source::new(name, board))
                });
                inferred.as_ref()
            };
            if let Some(s) = source
                && (company.is_empty() || company == s.board)
            {
                return employer_name(s);
            }
        }
        (!company.is_empty()).then_some(company)
    }
}

impl Entry {
    pub fn employer(&self) -> Option<&str> {
        self.job.employer_name(self.board.as_ref())
    }

    pub fn reminder_employer(&self) -> &str {
        self.employer().unwrap_or("Arbeitgeber nicht angegeben")
    }

    pub fn employer_label(&self) -> Cow<'_, str> {
        match self.employer() {
            Some(company) => Cow::Borrowed(company),
            None if self.job.company.trim().is_empty()
                || !BOARDS.contains(&self.job.source.as_str()) =>
            {
                Cow::Borrowed("Arbeitgeber nicht angegeben")
            }
            None => Cow::Owned(format!("Board-Kennung {}", self.job.company.trim())),
        }
    }
}
