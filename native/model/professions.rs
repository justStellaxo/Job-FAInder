//! Common professions in German and English. Own list, kept narrow: a group only holds names
//! under which the same work is advertised.

use super::matching::{Term, Text, fold};
use regex::Regex;
use std::{collections::HashMap, sync::LazyLock};

/// Alternatives separated by "|". "*" also finds the name at the end of a compound
/// (Betriebselektriker), "!" excludes titles that only look alike.
const GROUPS: &[&str] = &[
    // Software and IT
    "Software Developer|Software-Entwickler|Software Engineer|Software-Ingenieur|Programmierer|Anwendungsentwickler|Application Developer",
    "Developer|*Entwickler|Programmierer|Software Engineer|!Business Developer|!Personalentwickler|!Geschäftsentwickler|!Immobilienentwickler",
    "Frontend Developer|Frontend-Entwickler|Frontend Engineer|Front-End Developer|Front-End Engineer",
    "Backend Developer|Backend-Entwickler|Backend Engineer|Back-End Developer|Back-End Engineer",
    "Fullstack Developer|Fullstack-Entwickler|Fullstack Engineer|Full-Stack Developer|Full-Stack Engineer",
    "Web Developer|Web-Entwickler|Web-Programmierer",
    "App Developer|App-Entwickler|Mobile Developer|Mobile-Entwickler|Mobile Engineer",
    "Embedded Developer|Embedded-Entwickler|Embedded Engineer|Embedded Software Engineer|Embedded Software Developer|Embedded-Software-Entwickler",
    "Machine Learning Engineer|ML Engineer|AI Engineer|KI-Entwickler|KI-Ingenieur",
    "DevOps Engineer|DevOps-Ingenieur|DevOps-Entwickler",
    "System Administrator|Systems Administrator|System-Administrator|IT-Administrator|Sysadmin|Fachinformatiker für Systemintegration|Fachinformatiker Systemintegration",
    "Network Engineer|Network Administrator|Netzwerk-Administrator|Netzwerk-Ingenieur|Netzwerk-Techniker",
    "Database Administrator|Datenbank-Administrator|DBA",
    "Data Analyst|Daten-Analyst|Datenanalytiker",
    "Data Scientist|Datenwissenschaftler",
    "Data Engineer|Daten-Ingenieur",
    "IT Support Specialist|IT-Supporter|Support-Techniker|Helpdesk-Mitarbeiter|Service Desk Agent|IT Support Engineer|Mitarbeiter IT-Support",
    "Software Tester|Test Engineer|QA Engineer|Test-Ingenieur|Testautomatisierer|QA Tester",
    "IT Project Manager|IT-Projektleiter|IT-Projektmanager",
    "IT Consultant|IT-Berater",
    "SAP Consultant|SAP-Berater",
    "Security Engineer|IT-Sicherheitsspezialist|IT Security Specialist|Cyber Security Specialist|IT Security Engineer|Cyber Security Engineer",
    "Software Architect|Software-Architekt",
    "Solution Architect|Solutions Architect|Lösungsarchitekt",
    "Business Analyst|Geschäftsanalyst",
    "UX Designer|User Experience Designer|UX/UI Designer|UI/UX Designer",
    // Design and media
    "Graphic Designer|Grafik-Designer|Grafiker|Kommunikationsdesigner",
    "Media Designer|Mediengestalter",
    "Web Designer|Web-Designer",
    "Editor|Redakteur|Content Editor|Online-Redakteur",
    "Copywriter|Texter|Werbetexter",
    "Photographer|Fotograf",
    "Translator|Übersetzer",
    "Interpreter|Dolmetscher",
    // Care and health
    "Registered Nurse|Nurse|Pflegefachkraft|Pflegefachmann|Pflegefachperson|Krankenpfleger|Gesundheits- und Krankenpfleger|Gesundheits- und Krankenpflegeperson|DGKP|Krankenschwester|Examinierte Pflegekraft|!Nursing Assistant|!Kinderkrankenpfleger",
    "Geriatric Nurse|Altenpfleger|Pflegefachkraft|Pflegefachmann|Pflegefachperson",
    "Pediatric Nurse|Kinderkrankenpfleger|Gesundheits- und Kinderkrankenpfleger|Kinderkrankenschwester",
    "Nursing Assistant|Pflegehelfer|Pflegehilfskraft|Pflegeassistent|Pflegefachassistent|Krankenpflegehelfer|Altenpflegehelfer|Caregiver|Care Assistant",
    "Physician|Arzt|Medical Doctor|Assistenzarzt|Facharzt",
    "Dentist|Zahnarzt",
    "Medical Assistant|Medizinische Fachangestellte|MFA|Arzthelfer|Ordinationsassistent|Medizinischer Praxisassistent",
    "Dental Assistant|Zahnmedizinische Fachangestellte|ZFA|Zahnarzthelfer|Dentalassistent",
    "Veterinarian|Tierarzt",
    "Veterinary Assistant|Tiermedizinische Fachangestellte|TFA|Tierarzthelfer",
    "Physiotherapist|Physiotherapeut|Physical Therapist|Krankengymnast",
    "Occupational Therapist|Ergotherapeut",
    "Speech Therapist|Logopäde|Sprachtherapeut",
    "Pharmacist|Apotheker",
    "PTA|Pharmazeutisch-technischer Assistent|Pharmazeutisch-technische Assistentin|Pharmaceutical Technical Assistant",
    "Paramedic|Notfallsanitäter|Rettungssanitäter|Rettungsassistent",
    "Midwife|Hebamme|Entbindungspfleger",
    "Psychologist|Psychologe",
    "Psychotherapist|Psychotherapeut",
    "Laboratory Technician|Lab Technician|Laborant|Chemielaborant|Biologielaborant|Labortechniker",
    "Medical Laboratory Technician|Medizinischer Technologe für Laboratoriumsanalytik|MTLA|MTL|Medizinisch-technischer Laboratoriumsassistent",
    "Radiographer|Medizinischer Technologe für Radiologie|MTRA|MTR|Medizinisch-technischer Radiologieassistent|Radiologietechnologe",
    "Optician|Augenoptiker",
    // Education and social work
    "Early Childhood Educator|Erzieher|Kindergarten Teacher|Kindheitspädagoge|Elementarpädagoge|Kindergärtner",
    "Childcare Assistant|Kinderpfleger|Kinderbetreuer|Sozialassistent",
    "Social Worker|Sozialarbeiter|Sozialpädagoge",
    "Heilerziehungspfleger|Fachmann Betreuung",
    "Teacher|Lehrer|Lehrkraft|Lehrperson|!Kindergarten Teacher",
    "Primary School Teacher|Grundschullehrer|Primarlehrer|Volksschullehrer|Grundschullehrkraft",
    "Special Education Teacher|Sonderpädagoge|Förderschullehrer",
    "Research Associate|Wissenschaftlicher Mitarbeiter|Wissenschaftliche Mitarbeiterin",
    "Librarian|Bibliothekar",
    // Office and administration
    "Office Clerk|Kaufmann für Büromanagement|Bürokaufmann|Bürokraft|Bürofachkraft|Office Assistant|Office Administrator|Büroassistent",
    "Sachbearbeiter|Clerk|!Office Clerk|!Bank Clerk",
    "Secretary|Sekretär|Teamassistent|Team Assistant|Team-Assistenz",
    "Executive Assistant|Assistenz der Geschäftsführung|Assistent der Geschäftsführung|Assistentin der Geschäftsführung|Vorstandsassistent|Direktionsassistent",
    "Receptionist|Rezeptionist|Empfangsmitarbeiter|Empfangskraft|Hotelrezeptionist|Front Desk Agent",
    "Administrative Clerk|Verwaltungsfachangestellte|Verwaltungsangestellte",
    "Data Entry Clerk|Datenerfasser|Datentypist",
    "Accountant|Buchhalter|Finanzbuchhalter|Bilanzbuchhalter",
    "Payroll Specialist|Payroll Accountant|Lohnbuchhalter|Entgeltabrechner|Lohn- und Gehaltsbuchhalter",
    "Tax Advisor|Tax Consultant|Steuerberater",
    "Tax Clerk|Steuerfachangestellte|Steuerfachwirt",
    "Auditor|Wirtschaftsprüfer",
    "Financial Controller|Finanz-Controller|Controller",
    "HR Generalist|Personalreferent|HR Specialist|HR-Referent",
    "HR Manager|Human Resources Manager|Personalmanager",
    "Recruiter|Talent Acquisition Specialist|Talent Acquisition Manager|Personalvermittler|Personalberater",
    "Lawyer|Rechtsanwalt|Attorney|Volljurist|Syndikusrechtsanwalt",
    "Legal Assistant|Paralegal|Rechtsanwaltsfachangestellte|ReFa",
    "Bank Clerk|Bankkaufmann",
    "Insurance Clerk|Versicherungskaufmann|Kaufmann für Versicherungen und Finanzen|Kaufmann für Versicherungen und Finanzanlagen",
    "Industrial Clerk|Industriekaufmann",
    "Wholesale Clerk|Groß- und Außenhandelskaufmann|Kaufmann im Groß- und Außenhandel|Kaufmann für Groß- und Außenhandelsmanagement",
    "Purchaser|Einkäufer|Buyer|Procurement Specialist|Purchasing Agent",
    "Property Manager|Immobilienverwalter|Hausverwalter",
    "Real Estate Agent|Immobilienmakler",
    "Consultant|Unternehmensberater|Management Consultant|!IT Consultant|!SAP Consultant|!Tax Consultant|!Sales Consultant",
    "Project Manager|Projekt-Leiter|Projekt-Manager|Projektleitung|!IT Project Manager",
    "Product Manager|Produkt-Manager",
    "Managing Director|Geschäftsführer|CEO|!Assistent der Geschäftsführung",
    "Team Leader|Team Lead|Team-Leiter|Teamleitung|Gruppenleiter",
    "Quality Manager|Qualitäts-Manager|Qualitätsmanagementbeauftragte",
    // Sales, marketing and service
    "Sales Assistant|Verkäufer|Shop Assistant|Retail Sales Associate|Sales Associate|Einzelhandelskaufmann|Kaufmann im Einzelhandel|Verkaufsmitarbeiter|Detailhandelsfachmann|Verkaufsberater",
    "Cashier|Kassierer|Kassenkraft|Kassenmitarbeiter",
    "Sales Representative|Vertriebsmitarbeiter|Außendienstmitarbeiter|Vertriebsrepräsentant|Handelsvertreter",
    "Sales Manager|Vertriebsmanager",
    "Head of Sales|Sales Director|Vertriebsleiter|Vertriebsleitung",
    "Key Account Manager|Großkundenbetreuer",
    "Customer Advisor|Kundenberater|Kundenbetreuer",
    "Customer Service Representative|Customer Service Agent|Customer Support Agent|Kundenservice-Mitarbeiter|Mitarbeiter Kundenservice|Mitarbeiter im Kundenservice|Call Center Agent|Callcenter-Agent",
    "Store Manager|Filialleiter|Marktleiter|Filialleitung|Branch Manager",
    "Marketing Manager|Marketing-Referent",
    "Online Marketing Manager|Digital Marketing Manager|Performance Marketing Manager",
    "Event Manager|Veranstaltungsmanager|Veranstaltungskaufmann",
    "Travel Agent|Reiseverkehrskaufmann|Tourismuskaufmann|Reiseberater",
    // Logistics and transport
    "Warehouse Worker|Lagerist|Lagermitarbeiter|Lagerarbeiter|Warehouse Operative",
    "Warehouse Assistant|Warehouse Helper|Lagerhelfer",
    "Warehouse Logistics Specialist|Fachkraft für Lagerlogistik",
    "Fachlagerist",
    "Kommissionierer|Order Picker",
    "Logistiker|Logistician",
    "Forklift Driver|Staplerfahrer|Gabelstaplerfahrer",
    "Truck Driver|Berufskraftfahrer|LKW-Fahrer|Kraftfahrer|HGV Driver|Lastwagenfahrer",
    "Delivery Driver|Auslieferungsfahrer|Lieferfahrer|Paketzusteller|Zusteller|Kurierfahrer|Courier|Kurier",
    "Bus Driver|Busfahrer|Omnibusfahrer|Buschauffeur",
    "Train Driver|Lokführer|Triebfahrzeugführer|Lokomotivführer",
    "Dispatcher|Disponent",
    "Freight Forwarder|Speditionskaufmann|Kaufmann für Spedition und Logistikdienstleistung",
    "Logistics Manager|Logistik-Leiter|Logistik-Manager",
    // Trades and production
    "Electrician|*Elektriker|Elektroniker|Elektroinstallateur|Elektromonteur",
    "Plumber|Anlagenmechaniker|Sanitärinstallateur|Klempner|Heizungsbauer|Heizungsinstallateur|SHK-Monteur|Gas- und Wasserinstallateur",
    "Joiner|Cabinetmaker|Tischler|Schreiner",
    "Carpenter|Zimmerer|Zimmermann|Tischler|Schreiner",
    "Painter|Maler|Maler und Lackierer",
    "Roofer|Dachdecker",
    "Bricklayer|Mason|Maurer",
    "Tiler|Fliesenleger|Plattenleger|Platten- und Fliesenleger",
    "Construction Worker|Bauarbeiter|Bauhelfer|Baufacharbeiter",
    "Car Mechanic|Automotive Technician|Kfz-Mechatroniker|Kfz-Mechaniker|Kfz-Techniker|Kraftfahrzeugtechniker|Kraftfahrzeugmechatroniker|Automechaniker|Automobil-Mechatroniker",
    "Mechatronics Technician|Mechatroniker|!Kfz-Mechatroniker|!Automobil-Mechatroniker",
    "Welder|Schweißer",
    "Industrial Mechanic|Industriemechaniker|Betriebsschlosser|Maschinenschlosser|Instandhaltungsmechaniker",
    "Metalworker|Metallbauer|Schlosser|Konstruktionsmechaniker",
    "CNC Machinist|CNC Operator|CNC-Fräser|CNC-Dreher|Zerspanungsmechaniker|Zerspaner|CNC-Fachkraft|Polymechaniker",
    "Toolmaker|Werkzeugmechaniker|Werkzeugmacher",
    "Machine Operator|Maschinenbediener|Maschinenführer|Anlagenführer|Anlagenbediener|Maschinen- und Anlagenführer",
    "Production Worker|Factory Worker|Produktionsmitarbeiter|Produktionshelfer|Fertigungsmitarbeiter|Mitarbeiter in der Produktion|Mitarbeiter Produktion",
    "Gardener|Landscaper|Gärtner|Landschaftsgärtner|Garten- und Landschaftsbauer",
    "Janitor|Caretaker|Hausmeister|Hauswart",
    "Cleaner|Reinigungskraft|Raumpfleger|Gebäudereiniger|Putzkraft|Reinigungsmitarbeiter",
    "Security Guard|Security Officer|Sicherheitsmitarbeiter|Sicherheitskraft|Wachmann|Fachkraft für Schutz und Sicherheit",
    "Hairdresser|Hairstylist|Friseur|Coiffeur|Coiffeuse",
    "Beautician|Kosmetiker",
    "Tailor|Schneider|Änderungsschneider",
    "Firefighter|Feuerwehrmann",
    "Police Officer|Polizist|Polizeibeamte",
    "Farmer|Landwirt",
    // Food and hotels
    "Cook|Koch|Line Cook|Chef de Partie|Jungkoch",
    "Head Chef|Executive Chef|Küchenchef|Chefkoch|Küchenleiter|Küchenleitung",
    "Kitchen Assistant|Kitchen Porter|Küchenhilfe|Kochhilfe|Küchenhelfer|Spülkraft",
    "Waiter|Waitress|Kellner|Servicekraft|Restaurantfachmann|Fachmann für Restaurants und Veranstaltungsgastronomie|Servicemitarbeiter Gastronomie",
    "Bartender|Barkeeper|Barmann",
    "Restaurant Manager|Restaurantleiter|Restaurantleitung",
    "Hotel Clerk|Hotelfachmann",
    "Housekeeper|Room Attendant|Zimmermädchen|Roomboy",
    "Baker|Bäcker",
    "Pastry Chef|Konditor",
    "Butcher|Metzger|Fleischer|Fleischhauer",
    // Engineering
    "Mechanical Engineer|Maschinenbau-Ingenieur|Ingenieur Maschinenbau",
    "Electrical Engineer|Elektro-Ingenieur|Elektrotechnik-Ingenieur|Ingenieur Elektrotechnik",
    "Civil Engineer|Bau-Ingenieur",
    "Construction Manager|Site Manager|Bauleiter|Bauleitung",
    "Architect|Architekt|!Software Architect|!Solution Architect|!Solutions Architect|!Cloud Architect|!Enterprise Architect|!Data Architect|!IT Architect|!System Architect|!Systems Architect|!Security Architect",
    "Design Engineer|Konstrukteur|Konstruktionsingenieur",
    "Drafter|Technischer Zeichner|Technische Zeichnerin|Technischer Produktdesigner|Technische Produktdesignerin|CAD-Zeichner",
    "Process Engineer|Prozess-Ingenieur|Verfahrensingenieur",
    "Automation Engineer|Automatisierungstechniker|Automatisierungsingenieur|SPS-Programmierer|PLC Programmer",
    "Service Technician|Field Service Technician|Service-Techniker|Service-Monteur|Kundendiensttechniker",
    "Maintenance Technician|Instandhalter|Instandhaltungstechniker|Wartungstechniker|Betriebstechniker",
    "Quality Engineer|Qualitäts-Ingenieur",
    "Quality Inspector|Qualitätsprüfer|Qualitätskontrolleur",
    "Production Manager|Produktionsleiter|Produktionsleitung|Fertigungsleiter",
    "Surveyor|Vermessungstechniker|Vermessungsingenieur|Geomatiker",
    "Chemist|Chemiker",
    "Biologist|Biologe",
    "Physicist|Physiker",
    "Energy Consultant|Energieberater",
    "Safety Engineer|Fachkraft für Arbeitssicherheit|Sicherheitsingenieur",
    "Flight Attendant|Flugbegleiter|Cabin Crew",
];

const FILLER: &[&str] = &[
    "und", "oder", "and", "or", "in", "im", "für", "for", "als", "mit", "the", "of", "der", "m",
    "w", "d", "f", "x",
];

/// Significant words of a role as typed by the user.
pub fn words(role: &str) -> Vec<&str> {
    let mut words: Vec<&str> = Vec::new();
    for word in role.split(|c: char| c.is_whitespace() || c == '/') {
        // "Entwickler*in" and "(Senior)"
        let word = word.split(['*', ':', '(', ')']).find(|s| !s.is_empty());
        let word = word.unwrap_or_default().trim_end_matches('.');
        let lower = word.to_lowercase();
        if word.chars().any(char::is_alphanumeric)
            && !FILLER.contains(&lower.as_str())
            && !matches!(lower.as_str(), "-in" | "-innen" | "-frau" | "-mann")
            && !words.iter().any(|w| w.to_lowercase() == lower)
        {
            words.push(word);
        }
    }
    words
}

static MARKERS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?ix)
            \(\s*(?:mwd|alle\s+geschlechter|männlich\s*/\s*weiblich\s*/\s*divers)\s*\)
            | \(?\b(?:[mwfdxi](?:\s*[/|,*-]\s*(?:[mwfdxit]|gn|diverse?))+|all\s+genders|gn)\b\)?
            | [*:_/]-?(?:in(?:nen)?|frau|mann|euse)\b|\(in(?:nen)?\)",
    )
    .expect("gender pattern")
});
/// "Angestellte/r", but not "Python/R".
static ENDING: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"([a-zäöü]e)(?:[*:_/]-?r\b|\(r\))").expect("gender pattern"));

/// The title without "(m/w/d)", "/-in", "*in" and "/-frau".
pub fn plain(title: &str) -> String {
    let title = MARKERS.replace_all(title, " ");
    let title = ENDING.replace_all(&title, "$1");
    title.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// One key for all genders, numbers and spellings of a word.
fn stem(word: &str) -> String {
    let mut s: String = fold(word).chars().filter(|c| c.is_alphanumeric()).collect();
    for (end, with) in [
        ("innen", ""),
        ("in", ""),
        ("frau", "mann"),
        ("leute", "mann"),
    ] {
        if s.len() >= end.len() + 4 && s.ends_with(end) {
            s.truncate(s.len() - end.len());
            s.push_str(with);
            break;
        }
    }
    // "Medizinischer", "Angestellter", but not Elektroniker to Elektronik.
    if let Some(short) = s.strip_suffix("er")
        && ["sch", "lich", "llt", "amt"]
            .iter()
            .any(|e| short.ends_with(e))
    {
        s.truncate(s.len() - 2);
    }
    for end in ["en", "es", "e", "n", "s"] {
        if s.len() >= end.len() + 4 && s.ends_with(end) {
            s.truncate(s.len() - end.len());
            break;
        }
    }
    s
}

fn key(words: &[&str]) -> String {
    words.iter().map(|w| stem(w)).collect()
}

struct Group {
    names: Vec<Term>,
    not: Vec<Term>,
}

impl Group {
    fn allows(&self, text: &Text) -> bool {
        !self.not.iter().any(|term| text.find(term).is_some())
    }
}

/// All groups, and their numbers by the key of each name.
type Table = (Vec<Group>, HashMap<String, Vec<usize>>);

static TABLE: LazyLock<Table> = LazyLock::new(|| {
    let mut keys: HashMap<String, Vec<usize>> = HashMap::new();
    let mut groups = Vec::new();
    for (id, line) in GROUPS.iter().enumerate() {
        let mut group = Group {
            names: Vec::new(),
            not: Vec::new(),
        };
        for name in line.split('|') {
            if let Some(name) = name.strip_prefix('!') {
                group.not.push(Term::role(name, false));
                continue;
            }
            let prefixed = name.starts_with('*');
            let name = name.trim_start_matches('*');
            group.names.push(Term::role(name, prefixed));
            // Kaufmann, Kauffrau, Kaufleute
            if name.contains("mann") {
                for other in ["frau", "leute"] {
                    group
                        .names
                        .push(Term::role(&name.replace("mann", other), false));
                }
            }
            let ids = keys.entry(key(&words(name))).or_default();
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        groups.push(group);
    }
    (groups, keys)
});

/// A known profession inside a role: "Senior Software Developer" contains one.
pub struct Profession {
    /// Position among the words of the role.
    pub words: std::ops::Range<usize>,
    pub name: String,
    groups: Vec<usize>,
}

impl Profession {
    /// The longest known names in a role, without overlaps.
    pub fn all(words: &[&str]) -> Vec<Self> {
        let mut out = Vec::new();
        let mut from = 0;
        while from < words.len() {
            let hit = (from + 1..=words.len().min(from + 6)).rev().find_map(|to| {
                let groups = TABLE.1.get(&key(&words[from..to]))?;
                Some(Self {
                    words: from..to,
                    name: words[from..to].join(" "),
                    groups: groups.clone(),
                })
            });
            from = hit.as_ref().map_or(from + 1, |h| h.words.end);
            out.extend(hit);
        }
        out
    }

    /// Also check literal matches such as "Mechatroniker" in "Kfz-Mechatroniker".
    pub fn allows(&self, text: &Text) -> bool {
        self.groups.iter().any(|&id| TABLE.0[id].allows(text))
    }

    /// Another name of the profession as written in the text.
    pub fn find<'a>(&self, text: &Text<'a>, employer: Option<&Term>) -> Option<&'a str> {
        self.groups.iter().map(|&id| &TABLE.0[id]).find_map(|g| {
            if !g.allows(text) {
                return None;
            }
            // "Line Cook" rather than "Cook".
            let hits = g.names.iter().filter_map(|t| text.role_word(t, employer));
            hits.max_by_key(|s| s.len())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(role: &str, title: &str) -> Option<String> {
        let title = plain(title);
        let words = words(role);
        let all = Profession::all(&words);
        let hit = all.first()?.find(&Text::heading(&title), None)?;
        Some(hit.to_owned())
    }

    #[test]
    fn professions_in_both_languages_and_all_genders() {
        for (role, title, expected) in [
            (
                "Software Developer",
                "Softwareentwicklerin (m/w/d)",
                "Softwareentwicklerin",
            ),
            (
                "Softwareentwickler",
                "Senior Software Engineer",
                "Software Engineer",
            ),
            (
                "Softwareentwicklerin",
                "Software-Entwickler:in",
                "Software-Entwickler",
            ),
            ("Developer", "Webentwickler", "Webentwickler"),
            (
                "Krankenschwester",
                "Pflegefachkraft (w/m/d)",
                "Pflegefachkraft",
            ),
            (
                "Pflegefachmann",
                "Gesundheits- und Krankenpfleger/-in",
                "Gesundheits- und Krankenpfleger",
            ),
            ("Pflegefachfrau", "Registered Nurse", "Registered Nurse"),
            ("Electrician", "Betriebselektriker*in", "Betriebselektriker"),
            (
                "Kauffrau für Büromanagement",
                "Office Assistant",
                "Office Assistant",
            ),
            (
                "Bürokauffrau",
                "Kaufmann/-frau für Büromanagement",
                "Kaufmann für Büromanagement",
            ),
            (
                "Verkäuferin",
                "Kaufleute im Einzelhandel",
                "Kaufleute im Einzelhandel",
            ),
            ("Logopädin", "Speech Therapist", "Speech Therapist"),
            ("Speech Therapist", "Logopädin", "Logopädin"),
            ("Ärztin", "Assistenzarzt/Assistenzärztin", "Assistenzarzt"),
            (
                "Medizinische Fachangestellte",
                "Arzthelfer/in",
                "Arzthelfer",
            ),
            (
                "MFA",
                "Medizinische/r Fachangestellte/r",
                "Medizinische Fachangestellte",
            ),
            (
                "Truck Driver",
                "Berufskraftfahrer (gn)",
                "Berufskraftfahrer",
            ),
            ("Köchin", "Line Cook", "Line Cook"),
        ] {
            assert_eq!(
                found(role, title).as_deref(),
                Some(expected),
                "{role}: {title}"
            );
        }
    }

    #[test]
    fn groups_stay_narrow() {
        for (role, title) in [
            ("Software Developer", "Software Manager"),
            ("Entwickler", "Business Developer"),
            ("Entwickler", "Product Manager"),
            ("Krankenpfleger", "Krankenpflegehelfer"),
            ("Pflegefachkraft", "Nursing Assistant"),
            ("Architekt", "Software Architect"),
            ("Koch", "Head Chef"),
            ("Lehrer", "Fahrlehrer"),
            ("Projektleiter", "IT Project Manager"),
            ("Data Engineer", "Data Analyst"),
            ("Verkäufer", "Sales Manager"),
        ] {
            assert_eq!(found(role, title), None, "{role}: {title}");
        }
        assert!(Profession::all(&["Rust", "Verwaltung"]).is_empty());
        assert!(GROUPS.len() >= 120);
    }

    #[test]
    fn longest_name_wins_inside_a_role() {
        let words = words("Senior Software Developer Rust");
        let all = Profession::all(&words);
        assert_eq!((all.len(), all[0].words.clone()), (1, 1..3));
        assert_eq!(all[0].name, "Software Developer");
        assert_eq!(
            plain("Data Scientist Python/R (m/w/d)"),
            "Data Scientist Python/R"
        );
        assert_eq!(super::words("Kaufmann/-frau (m/w/d)"), ["Kaufmann"]);
    }
}
