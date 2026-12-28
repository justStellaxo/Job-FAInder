//! Rewording of ordinary CV bullets such as "Wareneingang in SAP gebucht".
//! Both the original and the rewrite must be read completely by the same
//! small grammar and yield the same activities. Closed lists of verbs, tools
//! and places keep every other sentence as it is. When in doubt, reject.

use super::{INSTRUMENTS, content, shared_instrument};
use crate::cv;
use chrono::{Datelike, NaiveDate};
use regex::Regex;
use std::{cell::LazyCell, sync::LazyLock};

#[cfg(test)]
mod tests;

/// Participle, simple past, infinitive and noun of the same activity. A
/// missing form is empty: "Wartete" also means waiting, "beraten" is both an
/// infinitive and a participle. "Geplant" is absent because it may announce
/// something, and "optimiert" because it claims a result.
struct Verb {
    participle: &'static str,
    past: &'static str,
    infinitive: &'static str,
    noun: &'static str,
}

const fn verb(
    participle: &'static str,
    past: &'static str,
    infinitive: &'static str,
    noun: &'static str,
) -> Verb {
    Verb {
        participle,
        past,
        infinitive,
        noun,
    }
}

const VERBS: &[Verb] = &[
    verb("abgerechnet", "", "abrechnen", "Abrechnung"),
    verb("analysiert", "analysierte", "analysieren", "Analyse"),
    verb("archiviert", "archivierte", "archivieren", "Archivierung"),
    verb("ausgeliefert", "", "ausliefern", "Auslieferung"),
    verb("ausgewertet", "", "auswerten", "Auswertung"),
    verb(
        "automatisiert",
        "automatisierte",
        "automatisieren",
        "Automatisierung",
    ),
    verb("beantwortet", "beantwortete", "beantworten", "Beantwortung"),
    verb("bearbeitet", "bearbeitete", "bearbeiten", "Bearbeitung"),
    verb("bedient", "bediente", "bedienen", "Bedienung"),
    verb("beraten", "beriet", "", "Beratung"),
    verb("berechnet", "berechnete", "berechnen", "Berechnung"),
    verb("betreut", "betreute", "betreuen", "Betreuung"),
    verb("demontiert", "demontierte", "demontieren", "Demontage"),
    verb(
        "dokumentiert",
        "dokumentierte",
        "dokumentieren",
        "Dokumentation",
    ),
    verb("eingearbeitet", "", "einarbeiten", "Einarbeitung"),
    verb("eingeräumt", "", "einräumen", ""),
    verb("entwickelt", "entwickelte", "entwickeln", "Entwicklung"),
    verb("erfasst", "erfasste", "erfassen", "Erfassung"),
    verb("erstellt", "erstellte", "erstellen", "Erstellung"),
    verb("gebucht", "buchte", "buchen", "Buchung"),
    verb("gepflegt", "pflegte", "pflegen", "Pflege"),
    verb("geprüft", "prüfte", "prüfen", "Prüfung"),
    verb("gereinigt", "reinigte", "reinigen", "Reinigung"),
    verb("geschult", "schulte", "schulen", "Schulung"),
    verb("geschweißt", "schweißte", "schweißen", ""),
    verb("gestaltet", "gestaltete", "gestalten", "Gestaltung"),
    verb("gewartet", "", "warten", "Wartung"),
    verb("gezählt", "zählte", "zählen", ""),
    verb("informiert", "informierte", "informieren", ""),
    verb(
        "installiert",
        "installierte",
        "installieren",
        "Installation",
    ),
    verb("kassiert", "kassierte", "kassieren", ""),
    verb(
        "kommissioniert",
        "kommissionierte",
        "kommissionieren",
        "Kommissionierung",
    ),
    verb(
        "konfiguriert",
        "konfigurierte",
        "konfigurieren",
        "Konfiguration",
    ),
    verb(
        "kontrolliert",
        "kontrollierte",
        "kontrollieren",
        "Kontrolle",
    ),
    verb(
        "koordiniert",
        "koordinierte",
        "koordinieren",
        "Koordination",
    ),
    verb("montiert", "montierte", "montieren", "Montage"),
    verb(
        "organisiert",
        "organisierte",
        "organisieren",
        "Organisation",
    ),
    verb(
        "programmiert",
        "programmierte",
        "programmieren",
        "Programmierung",
    ),
    verb("repariert", "reparierte", "reparieren", "Reparatur"),
    verb("serviert", "servierte", "servieren", ""),
    verb("sortiert", "sortierte", "sortieren", "Sortierung"),
    verb("übersetzt", "übersetzte", "übersetzen", "Übersetzung"),
    verb("überwacht", "überwachte", "überwachen", "Überwachung"),
    verb("unterrichtet", "unterrichtete", "unterrichten", ""),
    verb("verarbeitet", "verarbeitete", "verarbeiten", "Verarbeitung"),
    verb("vereinbart", "vereinbarte", "vereinbaren", "Vereinbarung"),
    verb("verkauft", "verkaufte", "verkaufen", "Verkauf"),
    verb("verlegt", "verlegte", "verlegen", ""),
    verb("verpackt", "verpackte", "verpacken", ""),
    verb("versorgt", "versorgte", "versorgen", "Versorgung"),
    verb("verwaltet", "verwaltete", "verwalten", "Verwaltung"),
    verb("vorbereitet", "", "vorbereiten", "Vorbereitung"),
    verb("zubereitet", "", "zubereiten", "Zubereitung"),
    // Words for a role or a share of the work are never reworded. They may
    // only move together with their own object.
    verb("angenommen", "", "", ""),
    verb("begleitet", "", "", ""),
    verb("durchgeführt", "", "", ""),
    verb("geführt", "", "", ""),
    verb("geleitet", "", "", ""),
    verb("übernommen", "", "", ""),
    verb("unterstützt", "", "", ""),
];

const ADJECTIVES: &[&str] = &[
    "ausgehend",
    "defekt",
    "digital",
    "eingehend",
    "elektrisch",
    "elektronisch",
    "extern",
    "frisch",
    "intern",
    "jährlich",
    "medizinisch",
    "neu",
    "offen",
    "schriftlich",
    "statistisch",
    "täglich",
    "technisch",
    "wöchentlich",
];

const PREPOSITIONS: &[&str] = &[
    "am", "an", "auf", "aus", "bei", "beim", "durch", "für", "gemäß", "im", "in", "ins", "mit",
    "nach", "per", "vom", "von", "vor", "zum", "zur",
];
const ARTICLES: &[&str] = &["der", "die", "das", "den", "dem", "des"];

/// People who can be advised by telephone.
const PEOPLE: &[&str] = &[
    "Anrufer",
    "Besucher",
    "Bewohner",
    "Gäste",
    "Interessenten",
    "Klienten",
    "Kunden",
    "Kundinnen",
    "Lieferanten",
    "Mandanten",
    "Mitglieder",
    "Patienten",
    "Patientinnen",
];

/// Business records that are entered with a program. A course, an error or
/// a model "in SAP" may instead describe the noun itself.
const RECORDS: &[&str] = &[
    "angebote",
    "anträge",
    "aufträge",
    "belege",
    "berichte",
    "bestände",
    "bestellungen",
    "buchungen",
    "daten",
    "eingang",
    "eingänge",
    "kennzahlen",
    "lieferscheine",
    "listen",
    "rechnungen",
    "statistiken",
    "tabellen",
    "zahlungen",
];

/// Endings of nouns that clearly stand for several things in this form.
const PLURALS: &[&str] = &[
    "abläufe",
    "angebote",
    "anträge",
    "arbeitsplätze",
    "aufträge",
    "ausgänge",
    "bauteile",
    "belege",
    "berichte",
    "bestände",
    "briefe",
    "dokumente",
    "eingänge",
    "einkäufe",
    "einsätze",
    "ergebnisse",
    "fahrzeuge",
    "fälle",
    "formulare",
    "gäste",
    "geräte",
    "gespräche",
    "konzepte",
    "kurse",
    "medikamente",
    "messwerte",
    "pakete",
    "pläne",
    "produkte",
    "programme",
    "projekte",
    "protokolle",
    "prozesse",
    "räume",
    "rohre",
    "scheine",
    "seminare",
    "systeme",
    "termine",
    "texte",
    "versuche",
    "verträge",
    "werkstücke",
    "werkzeuge",
    "zeugnisse",
];

/// People who are looked after. "Schulung von Lieferanten" or "von Kollegen"
/// may also have been given by them.
const LEARNERS_AND_CLIENTS: &[&str] = &[
    "Bewohner",
    "Eltern",
    "Familien",
    "Gäste",
    "Interessenten",
    "Kinder",
    "Klienten",
    "Kunden",
    "Kundinnen",
    "Mandanten",
    "Mitarbeiter",
    "Mitglieder",
    "Patienten",
    "Patientinnen",
    "Schüler",
    "Senioren",
    "Teilnehmer",
];

const EQUIPMENT: &[&str] = &[
    "Anlagen",
    "Bauteile",
    "Fahrzeuge",
    "Geräte",
    "Maschinen",
    "Motoren",
    "Werkzeuge",
];

const WORKPLACES: &[&str] = &[
    "im Lager",
    "im Labor",
    "im Maschinenraum",
    "im Werk",
    "in der Fabrik",
    "in der Halle",
    "in der Produktionshalle",
    "in der Werkhalle",
    "in der Werkstatt",
];

#[derive(Clone, Copy, PartialEq)]
enum Form {
    Participle,
    Past,
    Infinitive,
    Noun,
}

impl Form {
    fn completed(self) -> bool {
        matches!(self, Form::Participle | Form::Past)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Article {
    None,
    Masculine,
    Neuter,
    /// "Den" or "das" cannot be told apart in "des".
    Genitive,
    /// Feminine or plural, "die" in the accusative and "der" in the genitive.
    Other,
}

#[derive(Clone, Copy, PartialEq)]
enum Case {
    Accusative,
    Dative,
    /// Only after "des". Other genitives look like the accusative.
    Genitive,
}

struct Object<'a> {
    article: Article,
    adjective: Option<&'static str>,
    noun: &'a str,
    case: Case,
}

impl Object<'_> {
    /// "Berichten" names the same records as "Berichte".
    fn among(&self, names: &[&str], compound: bool) -> bool {
        let noun = accusative(self).to_lowercase();
        names.iter().any(|name| {
            let name = if self.case == Case::Dative {
                dative(name)
            } else {
                (*name).to_owned()
            };
            if compound {
                noun.ends_with(&name)
            } else {
                accusative(self) == name
            }
        })
    }
}

#[derive(PartialEq)]
enum Medium {
    None,
    Tool(String),
    Telephone,
    Place(String),
}

struct Activity<'a> {
    verb: &'static Verb,
    form: Form,
    objects: Vec<Object<'a>>,
    medium: Medium,
    /// The medium stands before the object.
    front: bool,
    /// Every other phrase after the object, kept word for word.
    rest: String,
}

/// Whether the rewrite states exactly the same as a complete line of the CV.
pub(super) fn same_bullet(cv: &str, from: &str, to: &str, posting: &str, today: NaiveDate) -> bool {
    let bare = |s: &str| {
        let s = s.trim();
        s.strip_suffix('.').unwrap_or(s).to_owned()
    };
    let (from, to) = (bare(from), bare(to));
    if from == to {
        return false;
    }
    let lines = cv.lines().collect::<Vec<_>>();
    let mut hits = (0..lines.len()).filter(|i| bare(content(lines[*i])) == from);
    let (Some(line), None) = (hits.next(), hits.next()) else {
        return false;
    };
    if !independent(&lines, line) {
        return false;
    }
    let (Some(source), Some(rewrite)) = (activities(&from), activities(&to)) else {
        return false;
    };
    // "Rechnungen geprüft und Angebote erstellen" mixes two styles.
    let uniform = |list: &[Activity]| list.iter().all(|a| a.form == list[0].form);
    if uniform(&source) && !uniform(&rewrite) {
        return false;
    }
    let settled = LazyCell::new(|| finished(&lines, line, today));
    matching(&source, &rewrite, |a, b| {
        same_activity(a, b, posting, || *settled)
    })
}

/// The confirmation and contact filters stop at "geprüft" and "am Telefon".
/// Only a line understood completely may use a harmless word instead.
pub(super) fn neutral(text: &str) -> String {
    static WORDS: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\bgeprüft\b|\b(?:[Aa]m|[Pp]er) Telefon\b").unwrap());
    WORDS
        .replace_all(text, |c: &regex::Captures| {
            if &c[0] == "geprüft" {
                "bearbeitet"
            } else {
                "vor Ort"
            }
        })
        .into_owned()
}

/// Every item matches exactly one other item, in any order.
fn matching<T>(left: &[T], right: &[T], same: impl Fn(&T, &T) -> bool) -> bool {
    let mut used = vec![false; right.len()];
    left.len() == right.len()
        && left.iter().all(|a| {
            let found = (0..right.len()).find(|i| !used[*i] && same(a, &right[*i]));
            found.map(|i| used[i] = true).is_some()
        })
}

fn same_activity(a: &Activity, b: &Activity, posting: &str, settled: impl Fn() -> bool) -> bool {
    std::ptr::eq(a.verb, b.verb)
        && a.medium == b.medium
        && a.rest == b.rest
        && matching(&a.objects, &b.objects, |x, y| same_object(x, y, b.form))
        && (a.front == b.front || movable(a, posting))
        && (a.form == b.form
            // "Angebote erstellen" can also be read as a task still to do.
            || b.form != Form::Infinitive
                && ((a.form == Form::Noun) == (b.form == Form::Noun)
                || [a, b]
                    .iter()
                    .all(|x| x.objects.iter().all(|o| acted_on(x, o))))
                && attached(a)
                && (a.form.completed() == b.form.completed() || settled()))
}

/// The tool and the place must also matter to the posting.
fn movable(activity: &Activity, posting: &str) -> bool {
    match &activity.medium {
        Medium::None => false,
        Medium::Telephone => true,
        Medium::Tool(phrase) => phrase
            .split_once(' ')
            .is_some_and(|(_, tool)| shared_instrument(tool, posting)),
        Medium::Place(phrase) => {
            posting.contains(&format!("{} {phrase}", activity.objects[0].noun))
        }
    }
}

/// "Kinder mit Geduld betreut" describes the work, "Betreuung von Kindern
/// mit Geduld" the children. Only exchange the forms around a phrase that
/// means the same in both places.
fn attached(activity: &Activity) -> bool {
    static CLEAR: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"^(?:|im (?:Außendienst|Büro|Einkauf|Innendienst|Kundendienst|Labor|Lager|Laden|Markt|Verkauf|Vertrieb)|",
            r"in der (?:Filiale|Buchhaltung|Produktion|Verwaltung|Werkstatt)|an der Kasse|",
            r"mit (?:Behinderung|Behinderungen|Demenz|Förderbedarf|Migrationshintergrund)|",
            r"für (?:(?:den|die|das) )?\p{Lu}[\p{L}-]+)$"
        ))
        .unwrap()
    });
    CLEAR.is_match(&activity.rest)
}

/// "Prüfung der Rechnungen" is about the invoices, "Prüfung der Kammer" was
/// held by the chamber and "Schulung von Musterfirma" given by a company.
fn acted_on(activity: &Activity, object: &Object) -> bool {
    if activity.form != Form::Noun {
        return true;
    }
    let person = matches!(
        activity.verb.participle,
        "beraten" | "betreut" | "eingearbeitet" | "gepflegt" | "geschult" | "versorgt"
    );
    object.among(LEARNERS_AND_CLIENTS, false)
        || object.among(EQUIPMENT, false)
        || object.among(RECORDS, true)
        || object.among(PLURALS, true)
        || matches!(object.noun, "Ablage" | "Ausleihe" | "Software" | "Website")
        || !person && object.case == Case::Dative && object.noun.ends_with('n')
}

fn same_object(from: &Object, to: &Object, form: Form) -> bool {
    use Article::*;
    let article = match (from.article, to.article) {
        (a, b) if a == b => true,
        (Genitive, Masculine | Neuter) | (Masculine | Neuter, Genitive) => true,
        // Without its article, "den Kunden" would become several customers.
        (Other, None) => form != Form::Noun,
        (Masculine | Neuter | Genitive, None) => {
            form != Form::Noun && !accusative(from).ends_with(['n', 'r', 'l'])
        }
        _ => false,
    };
    article
        && from.adjective == to.adjective
        && match (from.case, to.case) {
            (a, b) if a == b => from.noun == to.noun,
            (Case::Dative, _) => dative(to.noun) == from.noun,
            (_, Case::Dative) => dative(from.noun) == to.noun,
            (Case::Genitive, _) => genitive(from.noun, to.noun),
            (_, Case::Genitive) => genitive(to.noun, from.noun),
            _ => false,
        }
}

fn accusative<'a>(object: &Object<'a>) -> &'a str {
    if object.case != Case::Genitive {
        return object.noun;
    }
    let noun = object.noun.strip_suffix('s').unwrap_or(object.noun);
    noun.strip_suffix('e').unwrap_or(noun)
}

fn genitive(inflected: &str, noun: &str) -> bool {
    inflected
        .strip_prefix(noun)
        .is_some_and(|ending| matches!(ending, "s" | "es"))
}

/// The dative after "von". Never turn "Filiale" into "Filialen": without a
/// known plural, a final "e" stays as in "von Ware".
fn dative(noun: &str) -> String {
    let lower = noun.to_lowercase();
    if noun.ends_with("er") || noun.ends_with("el") || PLURALS.iter().any(|p| lower.ends_with(p)) {
        format!("{noun}n")
    } else {
        noun.to_owned()
    }
}

/// Read a whole line. `None` means that at least one word remains unclear.
fn activities(text: &str) -> Option<Vec<Activity<'_>>> {
    if !text.starts_with(char::is_uppercase)
        || !text
            .chars()
            .all(|c| c.is_alphabetic() || " ,-+#".contains(c))
    {
        return None;
    }
    let mut parts: Vec<Vec<&str>> = vec![Vec::new()];
    // "Rechnungen und Angebote, Belege geprüft" is not a proper list.
    let mut commas = vec![false];
    for word in text.split_whitespace() {
        if matches!(word, "und" | "sowie") {
            parts.push(Vec::new());
            commas.push(false);
        } else if let Some(word) = word.strip_suffix(',') {
            parts.last_mut()?.push(word);
            parts.push(Vec::new());
            commas.push(true);
        } else {
            parts.last_mut()?.push(word);
        }
    }
    if parts
        .iter()
        .any(|words| words.is_empty() || words.iter().any(|w| w.contains(',') || w.is_empty()))
    {
        return None;
    }
    let mut found: Vec<Activity> = Vec::new();
    // Nouns waiting for the verb they share, as in "Kunden und Gäste beraten".
    let mut shared: Vec<Object> = Vec::new();
    let single_noun = |words: &[&str]| words.len() == 1 && noun(words[0]);
    for (index, words) in parts.iter().enumerate() {
        let first = index == 0;
        if shared.len() > 1 && commas[index] && !commas[index - 1] {
            return None;
        }
        if let Some(mut activity) = activity(words, first) {
            if !shared.is_empty() {
                if activity.form == Form::Noun || activity.form == Form::Past || activity.front {
                    return None;
                }
                shared.append(&mut activity.objects);
                activity.objects = std::mem::take(&mut shared);
            }
            found.push(activity);
        } else if !single_noun(words) {
            return None;
        } else if let [activity] = found.as_mut_slice()
            && activity.form == Form::Noun
        {
            // "Prüfung von Rechnungen und Buchungen" may name two activities.
            // The case or a person shows that both nouns depend on "von".
            let object = Object {
                article: Article::None,
                adjective: None,
                noun: words[0],
                case: Case::Dative,
            };
            if index + 1 == parts.len()
                && !object.among(PEOPLE, false)
                && !object.among(PLURALS, true)
            {
                return None;
            }
            activity.objects.push(object);
        } else {
            shared.push(Object {
                article: Article::None,
                adjective: None,
                noun: words[0],
                case: Case::Accusative,
            });
        }
    }
    (shared.is_empty() && found.iter().all(|a| clear_scope(a, found.len()))).then_some(found)
}

/// A modifier can apply to one part of a list or to all of it. Lists are
/// only understood if every part stands on its own.
fn clear_scope(activity: &Activity, count: usize) -> bool {
    // A stage of life, supervision or a share of the work can extend to the
    // next part. In another place it may also describe the people instead.
    static LIMITED: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"(?i)(?:anleitung|aufsicht|ausbildung|aushilf|ehrenamt|elternzeit|ferien|hilfe|praktik|probezeit|",
            r"saison|schul|semester|studi|teilzeit|unterstützung|urlaub|vertretung|weiterbildung|werkstudent|",
            r"sommer|winter|zeitarbeit|zivildienst|freiwillig)"
        ))
        .unwrap()
    });
    let objects = &activity.objects;
    if LIMITED.is_match(&activity.rest) {
        return false;
    }
    if count > 1
        && (activity.front
            || objects.iter().any(|o| o.article != Article::None)
            || matches!(activity.form, Form::Noun | Form::Past)
                && (activity.medium != Medium::None || !activity.rest.is_empty()))
    {
        return false;
    }
    if objects.len() == 1 {
        return true;
    }
    activity.rest.is_empty()
        && objects
            .iter()
            .all(|o| o.article == Article::None && o.adjective.is_none())
        && (objects.iter().all(|o| o.among(PEOPLE, false))
            || objects.iter().all(|o| o.among(RECORDS, true)))
        && (activity.form != Form::Noun || count == 1 && activity.medium == Medium::None)
}

/// Undo the capital letter at the start of a line. Elsewhere a capital
/// belongs to a noun and a small letter to every other word.
fn small(word: &str, first: bool) -> Option<String> {
    let mut chars = word.chars();
    let initial = chars.next()?;
    (initial.is_uppercase() == first)
        .then(|| initial.to_lowercase().chain(chars).collect::<String>())
}

fn noun(word: &str) -> bool {
    // "Nichts verkauft" or "Täglich gekocht" at the start of a line.
    const OTHERS: &[&str] = &[
        "Alle",
        "Alles",
        "Allein",
        "Andere",
        "Anderes",
        "Beide",
        "Beides",
        "Dabei",
        "Diese",
        "Dieses",
        "Einige",
        "Einiges",
        "Einzelne",
        "Etwas",
        "Jede",
        "Jeden",
        "Jedes",
        "Manche",
        "Manches",
        "Mehrere",
        "Mehreres",
        "Meist",
        "Niemand",
        "Niemanden",
        "Nichts",
        "Oft",
        "Selbst",
        "Selten",
        "Sonstige",
        "Sonstiges",
        "Viel",
        "Viele",
        "Vieles",
        "Weitere",
        "Weiteres",
        "Wenig",
        "Wenige",
        "Weniges",
        "Gerne",
        "Zusammen",
        "Gemeinsam",
        "Teils",
        "Erfolgreich",
        "Umfangreich",
        "Zahlreiche",
        "Teilweise",
        "Zeitweise",
        "Meine",
        "Unsere",
        "Keine",
        "Ihre",
        "Seine",
        "Eine",
        "Einen",
        "Ein",
    ];
    word.chars().count() > 2
        && word.starts_with(char::is_uppercase)
        && word.chars().all(|c| c.is_alphabetic() || c == '-')
        && !word.ends_with('-')
        && !word.ends_with("lich")
        && !word.ends_with("isch")
        && !OTHERS.contains(&word)
        && small(word, true).is_some_and(|w| {
            !PREPOSITIONS.contains(&w.as_str())
                && !ARTICLES.contains(&w.as_str())
                && inflected(&w, &["", "e", "en", "er", "es"]).is_none()
                && VERBS
                    .iter()
                    .all(|v| w != v.participle && w != v.past && w != format!("{}e", v.participle))
        })
}

fn inflected(word: &str, endings: &[&str]) -> Option<&'static str> {
    ADJECTIVES.iter().copied().find(|stem| {
        word.strip_prefix(stem)
            .is_some_and(|ending| endings.contains(&ending))
    })
}

fn activity<'a>(words: &[&'a str], first: bool) -> Option<Activity<'a>> {
    let (last, before) = words.split_last()?;
    let verb = VERBS.iter().find_map(|v| match *last {
        word if word == v.participle => Some((v, Form::Participle)),
        word if word == v.infinitive => Some((v, Form::Infinitive)),
        _ => None,
    });
    if let Some((verb, form)) = verb {
        return verb_last(before, first, verb, form);
    }
    noun_phrase(words, first).or_else(|| simple_past(words, first))
}

/// "Wareneingang in SAP gebucht" or "In SAP Wareneingang gebucht".
fn verb_last<'a>(
    words: &[&'a str],
    first: bool,
    verb: &'static Verb,
    form: Form,
) -> Option<Activity<'a>> {
    let lead = small(words.first()?, first);
    let head = |n: usize| -> Option<String> {
        let rest = words.get(1..n)?;
        Some(
            std::iter::once(lead.as_deref()?)
                .chain(rest.iter().copied())
                .collect::<Vec<_>>()
                .join(" "),
        )
    };
    for size in (1..=3).rev() {
        let Some(phrase) = head(size) else { continue };
        let Some((object, after)) = object(&words[size..], false) else {
            continue;
        };
        let medium = medium(&phrase, &object, verb);
        if medium != Medium::None && after.is_empty() {
            return Some(Activity {
                verb,
                form,
                objects: vec![object],
                medium,
                front: true,
                rest: String::new(),
            });
        }
    }
    let (object, after) = object(words, first)?;
    complete(verb, form, object, after)
}

/// "Betreuung von Kunden am Telefon" or "Prüfung eingehender Rechnungen".
fn noun_phrase<'a>(words: &[&'a str], first: bool) -> Option<Activity<'a>> {
    let telephone = small(words.first()?, first).is_some_and(|w| w == "telefonische");
    let words = if telephone { &words[1..] } else { words };
    let (name, after) = words.split_first()?;
    let verb = VERBS.iter().find(|v| {
        !v.noun.is_empty() && *name == v.noun
            || !v.infinitive.is_empty()
                && name.starts_with(char::is_uppercase)
                && small(name, true).is_some_and(|w| w == v.infinitive)
    })?;
    let (article, case, endings, after): (_, _, &[&str], _) = match after {
        ["von", after @ ..] => (Article::None, Case::Dative, &["en"], after),
        ["der", after @ ..] => (Article::Other, Case::Accusative, &["en"], after),
        ["des", after @ ..] => (Article::Genitive, Case::Genitive, &["en"], after),
        // Without "von", only the adjective shows the case.
        [word, ..] if inflected(word, &["er"]).is_some() => {
            (Article::None, Case::Accusative, &["er"], after)
        }
        _ => return None,
    };
    let (adjective, after) = match after {
        [word, after @ ..] if inflected(word, endings).is_some() => {
            (inflected(word, endings), after)
        }
        _ => (None, after),
    };
    let (word, after) = after.split_first()?;
    if !noun(word) {
        return None;
    }
    let object = Object {
        article,
        adjective,
        noun: word,
        case,
    };
    if !telephone {
        return complete(verb, Form::Noun, object, after);
    }
    (after.is_empty() && medium("telefonisch", &object, verb) == Medium::Telephone).then(|| {
        Activity {
            verb,
            form: Form::Noun,
            objects: vec![object],
            medium: Medium::Telephone,
            front: true,
            rest: String::new(),
        }
    })
}

/// "Betreute die Ausleihe". Without the article, "Erstellte Berichte" could
/// describe the reports. "Prüfte Rechnungen" has only one reading.
fn simple_past<'a>(words: &[&'a str], first: bool) -> Option<Activity<'a>> {
    let (name, after) = words.split_first()?;
    let name = small(name, first)?;
    let verb = VERBS
        .iter()
        .find(|v| !v.past.is_empty() && v.past == name)?;
    let (object, after) = object(after, false)?;
    if object.article == Article::None && name == format!("{}e", verb.participle) {
        return None;
    }
    complete(verb, Form::Past, object, after)
}

fn object<'a, 'b>(words: &'b [&'a str], first: bool) -> Option<(Object<'a>, &'b [&'a str])> {
    let (mut first, mut words) = (first, words);
    let article = match small(words.first()?, first).as_deref() {
        Some("den") => Article::Masculine,
        Some("das") => Article::Neuter,
        Some("die") => Article::Other,
        _ => Article::None,
    };
    if article != Article::None {
        first = false;
        words = &words[1..];
    }
    let endings: &[&str] = if article == Article::None {
        &["e"]
    } else {
        &["e", "en"]
    };
    let adjective = small(words.first()?, first).and_then(|w| inflected(&w, endings));
    if adjective.is_some() {
        words = &words[1..];
    }
    let (word, after) = words.split_first()?;
    noun(word).then_some((
        Object {
            article,
            adjective,
            noun: word,
            case: Case::Accusative,
        },
        after,
    ))
}

fn complete<'a>(
    verb: &'static Verb,
    form: Form,
    object: Object<'a>,
    after: &[&str],
) -> Option<Activity<'a>> {
    let phrase = after.join(" ");
    let medium = medium(&phrase, &object, verb);
    let rest = if medium == Medium::None {
        phrase
    } else {
        String::new()
    };
    if !rest.is_empty() && !plain_phrase(after) {
        return None;
    }
    Some(Activity {
        verb,
        form,
        objects: vec![object],
        medium,
        front: false,
        rest,
    })
}

/// A prepositional phrase or a genitive of plain nouns. Adverbs, pronouns,
/// a second object and every unknown word end the analysis.
fn plain_phrase(words: &[&str]) -> bool {
    let known = |w: &str| PREPOSITIONS.contains(&w) || ARTICLES.contains(&w);
    words
        .first()
        .is_some_and(|w| PREPOSITIONS.contains(w) || matches!(*w, "der" | "des"))
        && words
            .last()
            .is_some_and(|w| w.starts_with(char::is_uppercase))
        && words.iter().all(|w| {
            known(w)
                || inflected(w, &["e", "en", "er", "es"]).is_some()
                || noun(w)
                || INSTRUMENTS.contains(w)
        })
}

/// Only these combinations describe how or where the work was done and
/// never the object itself.
fn medium(phrase: &str, object: &Object, verb: &Verb) -> Medium {
    if matches!(phrase, "am Telefon" | "per Telefon" | "telefonisch") {
        if object.among(PEOPLE, false)
            && matches!(verb.participle, "beraten" | "betreut" | "informiert")
        {
            return Medium::Telephone;
        }
    } else if WORKPLACES.contains(&phrase) {
        if object.among(EQUIPMENT, false)
            && matches!(
                verb.participle,
                "gewartet" | "montiert" | "demontiert" | "repariert" | "geprüft" | "gereinigt"
            )
        {
            return Medium::Place(phrase.to_owned());
        }
    } else if let Some(("in" | "mit", tool)) = phrase.split_once(' ')
        && INSTRUMENTS.contains(&tool)
        && object.among(RECORDS, true)
        && matches!(
            verb.participle,
            "analysiert"
                | "archiviert"
                | "ausgewertet"
                | "bearbeitet"
                | "berechnet"
                | "dokumentiert"
                | "erfasst"
                | "erstellt"
                | "gebucht"
                | "gepflegt"
                | "geprüft"
                | "kontrolliert"
                | "verarbeitet"
                | "verwaltet"
        )
    {
        return Medium::Tool(phrase.to_owned());
    }
    Medium::None
}

/// The line must be a complete item. A wrapped line, a heading or an item
/// that continues or qualifies its neighbour can say something else.
fn independent(lines: &[&str], at: usize) -> bool {
    let line = lines[at];
    let item = cv::bullet(line).is_some();
    if let Some(previous) = lines[..at].iter().rev().find(|l| !l.trim().is_empty()) {
        let text = previous.trim_end();
        let last = text.rsplit(' ').next().unwrap_or_default().to_lowercase();
        let open = text.ends_with([',', '-', '–', '/', '&'])
            || PREPOSITIONS.contains(&last.as_str())
            || ARTICLES.contains(&last.as_str())
            || matches!(last.as_str(), "und" | "sowie" | "oder" | "als" | "wie");
        let above = lines[at - 1].trim();
        if open || !item && !above.is_empty() && !above.ends_with(['.', '!', '?']) {
            return false;
        }
    }
    let Some(next) = lines[at + 1..].iter().find(|l| !l.trim().is_empty()) else {
        return true;
    };
    match cv::bullet(next) {
        Some(text) => item && indent(next) <= indent(line) && !text.starts_with(char::is_lowercase),
        None => !next.trim().starts_with(char::is_lowercase),
    }
}

fn indent(line: &str) -> usize {
    line.chars().take_while(|c| c.is_whitespace()).count()
}

/// Whether the lines directly above this list name one period that is over.
/// Only then does "Betreuung von Kunden" mean the same as "Kunden betreut".
fn finished(lines: &[&str], at: usize, today: NaiveDate) -> bool {
    // Learning contents, knowledge and assistance are not completed work.
    static OTHER: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"(?i)ausbildung|azubi|auszubild|bachelor|bildung|\bheute\b|hilfe|inhalt|jetzt|kenntnis|kompetenz|\bkurs|",
            r"\blaufend|lehrgang|lehre\b|\bmaster|mitarbeit(?:\s|$)|praktik|present|projektziel|schule|schulung|schwerpunkt|\bseit\b|",
            r"seminar|studi|thema|themen|umschul|universität|unterstützung|aktuell|zertifi"
        ))
        .unwrap()
    });
    let Some((start, header)) = header(lines, at) else {
        return false;
    };
    let text = header.join("\n");
    if OTHER.is_match(&text)
        || !worked(&lines[..start], &OTHER)
        || header
            .iter()
            .any(|l| l.trim_end().ends_with(':') && !duties(l))
    {
        return false;
    }
    let mut periods = PERIOD.captures_iter(&text);
    let (Some(period), None) = (periods.next(), periods.next()) else {
        return false;
    };
    if YEAR.find_iter(&text).count() != 2 {
        return false;
    }
    let number = |name| {
        period
            .name(name)
            .and_then(|m| m.as_str().parse::<i32>().ok())
    };
    let Some(year) = number("year") else {
        return false;
    };
    // Without a month, the job may still last until the end of this year.
    year < today.year()
        || year == today.year() && number("month").is_some_and(|m| m < today.month() as i32)
}

/// The section above must not be about training or skills.
fn worked(above: &[&str], other: &Regex) -> bool {
    for line in above.iter().rev() {
        let title = line.trim().trim_start_matches('#').trim();
        if matches!(
            title.trim_end_matches(':').to_lowercase().as_str(),
            "berufserfahrung"
                | "berufspraxis"
                | "beruflicher werdegang"
                | "praktische erfahrung"
                | "relevante erfahrung"
        ) {
            return true;
        }
        if cv::bullet(line).is_none()
            && !title.contains(|c: char| c.is_ascii_digit())
            && (other.is_match(title) || cv::heading(line).is_some())
        {
            return false;
        }
    }
    true
}

static YEAR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:19|20)\d{2}").unwrap());
static PERIOD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"\b(?:19|20)\d{2}\s*(?:[-–—]|bis(?: zum)?)\s*",
        r"(?:\d{1,2}\.\s?)?(?:(?P<month>\d{1,2})\s?[./]\s?|\p{L}+\.?\s+)?(?P<year>(?:19|20)\d{2})\b"
    ))
    .unwrap()
});

fn duties(line: &str) -> bool {
    matches!(
        line.trim(),
        "Aufgaben:" | "Meine Aufgaben:" | "Tätigkeiten:" | "Meine Tätigkeiten:"
    )
}

/// The lines of the position directly above the list of this item.
fn header<'a>(lines: &'a [&'a str], at: usize) -> Option<(usize, &'a [&'a str])> {
    cv::bullet(lines[at])?;
    let mut first = at;
    // Sub-items and introductions among the items could limit this one.
    while first > 0 && cv::bullet(lines[first - 1]).is_some() {
        first -= 1;
        if indent(lines[first]) != indent(lines[at]) || lines[first].trim_end().ends_with(':') {
            return None;
        }
    }
    let mut start = first;
    while start > 0 && !lines[start - 1].trim().is_empty() && cv::bullet(lines[start - 1]).is_none()
    {
        start -= 1;
    }
    let header = &lines[start..first];
    if !(1..=3).contains(&header.len()) {
        return None;
    }
    // Without blank lines, the dates may stand below each list. The first
    // job of the block shows whether its own dates come first.
    if start > 0 && cv::bullet(lines[start - 1]).is_some() {
        let block = lines[..start]
            .iter()
            .rposition(|l| l.trim().is_empty())
            .map_or(0, |blank| blank + 1);
        if cv::continues_item(lines[start - 1], header[0])
            || !lines[block..start]
                .iter()
                .take_while(|l| cv::bullet(l).is_none())
                .any(|l| YEAR.is_match(l))
        {
            return None;
        }
    }
    Some((start, header))
}
