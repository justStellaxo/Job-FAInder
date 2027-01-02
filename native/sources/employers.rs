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
    (
        "Alterszentrum Haus Tabea",
        "Altenpflege",
        "Personio",
        "haus-tabea",
    ),
    ("Ardentis", "Zahnmedizin", "SmartRecruiters", "Ardentis1"),
    ("Artemed", "Gesundheit", "SmartRecruiters", "ArtemedSE"),
    (
        "Arverio",
        "Schienenpersonennahverkehr",
        "Personio",
        "arverio",
    ),
    (
        "ASB RV Bergisch Land e.V.",
        "Pflege und Soziales",
        "Personio",
        "asb-rv-bergisch-land",
    ),
    (
        "ATP architekten ingenieure",
        "Bau und Planung",
        "SmartRecruiters",
        "ATParchitekteningenieure",
    ),
    (
        "A.T.U Auto-Teile-Unger",
        "Kfz-Handwerk und Handel",
        "SmartRecruiters",
        "ATUAuto-Teile-Unger",
    ),
    (
        "Austro Holding",
        "Möbel und Industrie",
        "SmartRecruiters",
        "AustroHolding",
    ),
    (
        "Bäckerei Wiesender",
        "Bäckerhandwerk und Einzelhandel",
        "Personio",
        "wiesender",
    ),
    ("BayWa", "Agrar und Technik", "SmartRecruiters", "BayWaAG"),
    ("Bosch", "Industrie", "SmartRecruiters", "BoschGroup"),
    (
        "Bremer Pflegekreis GmbH & Co. KG",
        "Ambulante Pflege",
        "Personio",
        "bremer-pflegekreis",
    ),
    (
        "Breuninger",
        "Handel",
        "SmartRecruiters",
        "ebreuningergmbhco",
    ),
    ("Celsion Bank AG", "Bankwesen", "Personio", "celsion"),
    (
        "COMPO EXPERT",
        "Düngemittel",
        "SmartRecruiters",
        "COMPOEXPERTGmbH",
    ),
    ("Contentful", "Software", "Greenhouse", "contentful"),
    ("Contilia", "Gesundheit", "SmartRecruiters", "Contilia1"),
    (
        "Continental",
        "Automobiltechnik und Kfz-Ausbildung",
        "SmartRecruiters",
        "Continental",
    ),
    (
        "Deloitte Österreich",
        "Wirtschaftsprüfung",
        "SmartRecruiters",
        "DeloitteAT",
    ),
    ("Denzel Gruppe", "Autohandel", "Personio", "denzel-gruppe"),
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
        "DRK im Kreis Gütersloh",
        "Ambulante Pflege und Soziales",
        "Personio",
        "drk",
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
    (
        "everience Germany GmbH",
        "IT-Dienstleistungen",
        "Personio",
        "everience",
    ),
    ("Flink", "Lieferdienst", "SmartRecruiters", "Flink3"),
    (
        "Gesellschaft für Gesundheit und Pädagogik",
        "Pflege und Soziales",
        "SmartRecruiters",
        "GesellschaftFrGesundheitUndPdagogikMbH",
    ),
    ("GetYourGuide", "Tourismus", "Ashby", "GetYourGuide"),
    (
        "G.RAU",
        "Metallverarbeitung",
        "SmartRecruiters",
        "GRAUGmbHCoKG",
    ),
    (
        "Greiner",
        "Kunststofftechnik",
        "SmartRecruiters",
        "GreinerAG",
    ),
    ("Hazelcast", "Software", "Pinpoint", "hazelcast"),
    ("H&M Group", "Handel", "SmartRecruiters", "HMGroup"),
    (
        "INFICON",
        "Vakuummesstechnik",
        "SmartRecruiters",
        "INFICON2",
    ),
    (
        "Intuitive",
        "Medizintechnik und Lagerlogistik",
        "SmartRecruiters",
        "Intuitive",
    ),
    ("JYSK", "Handel", "SmartRecruiters", "JYSK"),
    (
        "Kanadevia Inova",
        "Anlagenbau und Umwelttechnik",
        "SmartRecruiters",
        "KanadeviaInova",
    ),
    (
        "Konecranes",
        "Kran- und Hafentechnik",
        "SmartRecruiters",
        "Konecranes",
    ),
    ("Krombacher", "Getränke", "SmartRecruiters", "Krombacher"),
    (
        "Kronospan",
        "Holzwerkstoffe und Betriebstechnik",
        "SmartRecruiters",
        "Kronospan",
    ),
    (
        "Lebenszeit Pflege GmbH",
        "Häusliche Intensivpflege",
        "Personio",
        "lebenszeit-pflege",
    ),
    ("Lingoda", "Bildung", "Pinpoint", "careersforyou"),
    (
        "McDonald’s Österreich",
        "Gastronomie",
        "SmartRecruiters",
        "McDonaldsOesterreich",
    ),
    ("METRO/MAKRO", "Großhandel", "SmartRecruiters", "METROMAKRO"),
    (
        "montamo GmbH",
        "Elektrohandwerk und Montage",
        "SmartRecruiters",
        "MontamoGmbH",
    ),
    ("Motel One", "Hotellerie", "SmartRecruiters", "MotelOne"),
    ("Netlight", "IT-Beratung", "Lever", "netlight"),
    ("NUSSLI Group", "Veranstaltungsbau", "Personio", "nussli"),
    (
        "ÖBB-Business Competence Center GmbH",
        "Bahn und Mobilität",
        "SmartRecruiters",
        "OBB-BusinessCompetenceCenterGmbH",
    ),
    ("Octopus Energy", "Energie", "Lever", "octoenergy"),
    (
        "Oetiker",
        "Verbindungstechnik",
        "SmartRecruiters",
        "Oetiker",
    ),
    (
        "O-I",
        "Glasindustrie und Betriebstechnik",
        "SmartRecruiters",
        "O-I",
    ),
    (
        "OTTO FUCHS KG",
        "Metallverarbeitung und Betriebstechnik",
        "SmartRecruiters",
        "OTTOFUCHSKG",
    ),
    ("Personio", "Software", "Personio", "personio"),
    (
        "Red Bull",
        "Getränke, Sport und Medien",
        "SmartRecruiters",
        "redbull",
    ),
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
    ("Rivella Group", "Getränke", "Personio", "rivella"),
    (
        "Robert Bosch Krankenhaus",
        "Gesundheit",
        "SmartRecruiters",
        "RobertBoschKrankenhausGmbH",
    ),
    (
        "SBB Cargo Deutschland GmbH",
        "Schienengüterverkehr und Logistik",
        "SmartRecruiters",
        "SBBCargoDeutschlandGmbH",
    ),
    (
        "Schnellecke Logistics",
        "Logistik",
        "SmartRecruiters",
        "SchnelleckeLogistics",
    ),
    ("Sika", "Bauchemie", "SmartRecruiters", "SikaAG"),
    ("SMCP", "Mode und Einzelhandel", "SmartRecruiters", "SMCP"),
    ("softgarden", "Software", "softgarden", "softgarden"),
    (
        "SOMFY Group",
        "Antriebstechnik und Lagerlogistik",
        "SmartRecruiters",
        "somfygroup",
    ),
    (
        "SR Technics",
        "Luftfahrt",
        "SmartRecruiters",
        "SRTechnicsSwitzerlandLtd",
    ),
    ("Stäubli", "Industrie", "SmartRecruiters", "StaubliGroup"),
    (
        "Stiftung Alterswohnen Muttenz",
        "Altenpflege",
        "Personio",
        "alterswohnenmuttenz",
    ),
    (
        "SWARCO",
        "Verkehrstechnik und Elektroausbildung",
        "SmartRecruiters",
        "SWARCO",
    ),
    (
        "Swiss Medical Network",
        "Gesundheit",
        "SmartRecruiters",
        "SwissMedicalNetwork1",
    ),
    ("Swissquote", "Bankwesen", "SmartRecruiters", "Swissquote"),
    (
        "Syngenta Group",
        "Pflanzenschutz",
        "SmartRecruiters",
        "SyngentaGroup",
    ),
    (
        "System Industrie Electronic GmbH",
        "Elektronikentwicklung",
        "Personio",
        "sie",
    ),
    (
        "Thalia Bücher GmbH",
        "Buchhandel und Einzelhandel",
        "SmartRecruiters",
        "ThaliaBcherGmbH1",
    ),
    (
        "The Prosperity Company AG",
        "Versicherungen und Vorsorge",
        "Personio",
        "prosperity",
    ),
    (
        "TRI Train Rental GmbH",
        "Schienenpersonennahverkehr",
        "Personio",
        "tri-train-rental-gmbh",
    ),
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
    (
        "Vattenfall",
        "Energie und Elektrohandwerk",
        "SmartRecruiters",
        "vattenfall",
    ),
    ("Vitos", "Gesundheit", "SmartRecruiters", "VitosgGmbH"),
    ("WAREMA", "Handwerk", "SmartRecruiters", "WAREMARenkhoffSE"),
    (
        "Werner & Mertz",
        "Reinigungsmittel",
        "SmartRecruiters",
        "WernerMertzGmbH",
    ),
    (
        "Wiegel",
        "Metallverarbeitung und Transport",
        "SmartRecruiters",
        "Wiegel",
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
            || (name == "Websuche" && company.eq_ignore_ascii_case("LinkedIn result"))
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

    pub fn reminder_employer(&self, board: Option<&Source>) -> &str {
        self.employer_name(board)
            .unwrap_or(tr!("Employer not specified", "Arbeitgeber nicht angegeben"))
    }
}

impl Entry {
    pub fn employer(&self) -> Option<&str> {
        self.job.employer_name(self.board.as_ref())
    }

    pub fn employer_label(&self) -> Cow<'_, str> {
        match self.employer() {
            Some(company) => Cow::Borrowed(company),
            None if self.job.company.trim().is_empty()
                || !BOARDS.contains(&self.job.source.as_str()) =>
            {
                Cow::Borrowed(tr!("Employer not specified", "Arbeitgeber nicht angegeben"))
            }
            None => Cow::Owned(tr_format!(
                "Board ID {}",
                "Board-Kennung {}",
                self.job.company.trim()
            )),
        }
    }
}
