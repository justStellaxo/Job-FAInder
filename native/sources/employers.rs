//! Public employer directory shared by the picker, board checks and searches.
use super::Source;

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
