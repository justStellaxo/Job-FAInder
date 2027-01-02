//! Working hours, contract, language, pay and level read from the posting itself. Only what is
//! stated clearly; a contradiction counts as no answer.

use super::matching::negated;
use super::salary::Salary;
use super::{Entry, Job};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::LazyLock;

const HELPER: &str = "Hilfskraft";
const TRAINING: &str = "Ausbildung";
const STUDENT: &str = "Praktikum oder Werkstudium";
const ENTRY: &str = "Berufseinstieg";
const SKILLED: &str = "Berufserfahrung";
const SENIOR: &str = "Senior";
const LEAD: &str = "Leitung";
pub const LEVELS: &[&str] = &[HELPER, TRAINING, STUDENT, ENTRY, SKILLED, SENIOR, LEAD];

macro_rules! pattern {
    ($name:ident, $($part:expr),+) => {
        static $name: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(concat!("(?i)", $($part),+)).expect("fact pattern"));
    };
}

pattern!(
    IS_STUDENT,
    r"praktik(?:um|ant)|\bintern(?:ship)?s?\b|werkstud|\bworking student|\bstudentische|\bstudent assistant"
);
pattern!(
    IS_TRAINING,
    r"\bauszubildende|\bazubi|\bausbildung(?:splatz)?\b|\bapprentice|\blehrling|\blehrstelle|\blernende|\bduales studium|\bdual study"
);
pattern!(NO_LEAD, r"\bassisten|\bassistant|halbleiter");
pattern!(
    IS_LEAD,
    r"\b(?:team|gruppen|abteilungs|bereichs|filial|markt|werks?|betriebs|personal|vertriebs|verkaufs|standort|niederlassungs|regional|küchen|restaurant|pflegedienst|stations|wohnbereichs|einrichtungs|kita|schul|produktions|fertigungs|logistik|lager|entwicklungs|sachgebiets|referats|amts|it|marketing|einkaufs|finanz|haus)?-?leit(?:er|erin|ung)\b",
    r"|\bhead (?:of|chef)\b|\bdirector\b|\bdirektor|\bchief\b|\bc[efot]o\b|\bvice president\b|\bvp\b|\bgeschäftsführ|\bteam ?lead(?:er)?\b|\bküchenchef|\bvorstand\b"
);
pattern!(
    IS_MANAGER,
    r"\bmanager\b|\bexecutive\b|führungskraft|\bmanagement\b"
);
pattern!(
    IS_SENIOR,
    r"\bsenior\b|\bsr\b|\blead\b|\bprincipal\b|\bstaff engineer\b"
);
pattern!(
    IS_ENTRY,
    r"\bjunior\b|\bjr\b|\btrainee|berufseinst|berufsanfänger|\bentry\b|\bgraduate\b|absolvent|\bvolontär|\bvolontariat"
);
pattern!(
    IS_HELPER,
    r"\baushilf|hilfskraft\b|\bhilfskräfte|\bhilfsarbeiter|\b(?:lager|produktions|küchen|bau|montage|ernte|reinigungs|umzugs|verkaufs|pflege)?-?helfer(?:in|innen)?\b|\bungelernt"
);
pattern!(
    IS_SKILLED,
    r"\bmid\b|\bexperienced\b|\bprofessional\b|\bassociate\b|berufserfahr|\bmit erfahrung\b|\bintermediate\b"
);

/// `source`: the text is the level as named by the source, not a title.
fn level(text: &str, source: bool) -> Option<&'static str> {
    // "mid_senior_level"
    let text = text.replace('_', " ");
    let has = |p: &Regex| p.is_match(&text);
    [
        (has(&IS_STUDENT), STUDENT),
        (has(&IS_TRAINING), TRAINING),
        (source && has(&IS_SKILLED), SKILLED),
        (has(&IS_LEAD) && !has(&NO_LEAD), LEAD),
        (source && has(&IS_MANAGER), LEAD),
        (has(&IS_SENIOR), SENIOR),
        (has(&IS_ENTRY), ENTRY),
        (has(&IS_HELPER), HELPER),
    ]
    .into_iter()
    .find_map(|(hit, name)| hit.then_some(name))
}

pattern!(
    FULL,
    r"\bvollzeit(?:stelle|job|kraft|beschäftigung|anstellung|tätigkeit|position)?\b|\bfull[ -]?time\b|\bvoll- ?(?:/|und|oder|bzw\.?|und/oder) ?-?teilzeit"
);
pattern!(
    PART,
    r"\bteilzeit(?:stelle|job|kraft|beschäftigung|anstellung|tätigkeit|position)?\b|\bpart[ -]?time\b|\bminijob|\bgeringfügig(?:e|er|en)? beschäftig"
);
pattern!(
    PERMANENT,
    r"\bunbefristet\w*|\bfestanstellung\b|\bpermanent (?:contract|position|employment|role|job)\b"
);
pattern!(
    LIMITED,
    r"\bbefristet\w*|\bbefristung\b|\bfixed[ -]term\b|\btemporary (?:contract|position|employment|role|job)\b"
);
pattern!(
    FREE,
    r"\bfreiberuf|\bfreelanc|\bfreie mitarbeit|\bfreier mitarbeiter"
);
pattern!(
    PAY,
    r"(?:\b(?:ab|bis zu|bis|von|zwischen|up to|from|between) )?(?:(?:€|\beur|\bchf) ?)?\b\d{1,3}(?:[.,'’ ]?\d{3})*(?:[.,]\d{1,2}|,-+)? ?(?:k|tsd\.?)? ?(?:€|euro?\b|chf\b)?",
    r"(?: ?(?:-|–|—|bis|und|to|and) ?(?:€|eur|chf)? ?\d{1,3}(?:[.,'’ ]?\d{3})*(?:[.,]\d{1,2}|,-+)? ?(?:k|tsd\.?)? ?(?:€|euro?\b|chf\b)?)?",
    r" ?(?:\(?(?:brutto|gross)\)?)? ?(?:/|pro|per|im|a|je)? ?(?:jahr\b|year\b|yr\b|annum\b|annually\b|jährlich\b|monat\b|month\b|monatlich\b|stunde\b|std\b|hour\b|p\. ?a\.|jahresbrutto|monatsbrutto)"
);
pattern!(
    OTHER_MONEY,
    r"zuschuss|zuschüsse|prämie|bonus|budget|umsatz|gutschein|zulage|weiterbildung|sonderzahlung|kosten|jobrad|bahncard|fördersumme|revenue|allowance|stipend|spende|mitglied"
);

/// Mentioned at least once without a negation.
fn stated(text: &str, pattern: &Regex) -> bool {
    pattern
        .find_iter(text)
        .any(|m| !negated(text, m.start(), m.end()))
}

fn before(text: &str, at: usize, max: usize) -> &str {
    let mut from = at.saturating_sub(max);
    while !text.is_char_boundary(from) {
        from += 1;
    }
    let part = &text[from..at];
    // Only the same sentence or list item.
    part.rfind(['\n', '•', '|', '!', '?'])
        .map_or(part, |n| &part[n..])
}

/// The only plausible pay in the text. Several different ones stay unread.
fn pay(text: &str) -> Option<String> {
    let mut found: Option<(Salary, &str)> = None;
    for m in PAY.find_iter(text) {
        // A malformed amount must not restart at its fractional digits.
        let mut previous = text[..m.start()].chars().rev();
        if matches!(previous.next(), Some('.' | ','))
            && previous.next().is_some_and(|c| c.is_ascii_digit())
        {
            continue;
        }
        let snippet = m.as_str().trim();
        let Some(salary) = Salary::parse(snippet).filter(Salary::is_wage) else {
            continue;
        };
        if OTHER_MONEY.is_match(before(text, m.start(), 60)) {
            continue;
        }
        match &found {
            Some((old, _)) if *old != salary => return None,
            Some(_) => (),
            None => found = Some((salary, snippet)),
        }
    }
    found.map(|(_, s)| s.to_owned())
}

const COMMON: &[(&str, &[&str])] = &[
    (
        "Deutsch",
        &[
            "und", "der", "die", "das", "wir", "für", "mit", "sie", "eine", "zu", "du", "von",
            "bei",
        ],
    ),
    (
        "Englisch",
        &[
            "and", "the", "you", "we", "with", "our", "for", "to", "your", "of", "is", "are",
        ],
    ),
    (
        "Französisch",
        &[
            "et", "les", "des", "nous", "vous", "pour", "avec", "une", "la", "le", "du", "dans",
        ],
    ),
    (
        "Italienisch",
        &[
            "e", "di", "per", "con", "che", "della", "il", "un", "una", "sono", "nel", "la",
        ],
    ),
];

/// Language of the text by its most common words.
fn language(text: &str) -> Option<&'static str> {
    let mut hits = [0; COMMON.len()];
    for word in text.split(|c: char| !c.is_alphabetic()).take(400) {
        let word = word.to_lowercase();
        for (n, (_, words)) in hits.iter_mut().zip(COMMON) {
            *n += usize::from(words.contains(&word.as_str()));
        }
    }
    let best = (0..hits.len()).max_by_key(|&i| hits[i])?;
    let clear = |(i, n): (usize, &usize)| i == best || hits[best] >= 2 * n;
    (hits[best] >= 5 && hits.iter().enumerate().all(clear)).then_some(COMMON[best].0)
}

/// Values taken from title and text, empty where they say nothing.
#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Facts {
    pub contract: String,
    pub language: String,
    pub salary: String,
}

/// Reuse the text scan when filtering a saved workspace. The fingerprint
/// covers both inputs and the extraction revision. Never trust a stale scan.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Extracted {
    stamp: u64,
    facts: Facts,
}

impl Entry {
    fn facts_stamp(&self) -> u64 {
        let mut hash = DefaultHasher::new();
        (3_u8, &self.job.title, &self.job.description).hash(&mut hash);
        hash.finish()
    }

    pub fn prepare_facts(&mut self) {
        let stamp = self.facts_stamp();
        if self.extracted.as_ref().is_none_or(|old| old.stamp != stamp) {
            self.extracted = Some(Extracted {
                stamp,
                facts: self.job.facts(),
            });
        }
    }

    pub fn read_facts(&self) -> Cow<'_, Facts> {
        if let Some(saved) = &self.extracted
            && saved.stamp == self.facts_stamp()
        {
            Cow::Borrowed(&saved.facts)
        } else {
            Cow::Owned(self.job.facts())
        }
    }
}

impl Job {
    /// From the source's own field, otherwise from the title.
    pub fn level(&self) -> Option<&'static str> {
        level(&self.details.level, true).or_else(|| level(&self.title, false))
    }

    /// Reads title and text. Scans the whole description, so keep the result.
    pub fn facts(&self) -> Facts {
        let text = format!("{}\n{}", self.title, self.description);
        let mut contract = Vec::new();
        for (pattern, name) in [(&*FULL, "Vollzeit"), (&*PART, "Teilzeit")] {
            if stated(&text, pattern) {
                contract.push(name);
            }
        }
        match (stated(&text, &PERMANENT), stated(&text, &LIMITED)) {
            (true, false) => contract.push("Unbefristet"),
            (false, true) => contract.push("Befristet"),
            _ => (),
        }
        if FREE.is_match(&self.title) {
            contract.push("Freie Mitarbeit");
        }
        if let Some(kind @ (TRAINING | STUDENT)) = level(&self.title, false) {
            contract.push(kind);
        }
        Facts {
            contract: contract.join(", "),
            language: language(&self.description).unwrap_or_default().into(),
            salary: pay(&text).unwrap_or_default(),
        }
    }

    /// Details for people: what the source says, what was read from the text and what is missing.
    #[cfg(test)]
    pub fn overview(&self) -> String {
        self.overview_with(&self.facts())
    }

    pub fn overview_with(&self, facts: &Facts) -> String {
        self.summary_with(facts, true, self.details.summary())
    }

    /// The detail heading already includes a readable deadline. Other
    /// wording supplied by the source must stay available below the text.
    pub(crate) fn below_heading(&self, facts: &Facts) -> String {
        if super::parse_date(&self.details.expires).is_some() {
            self.summary_with(facts, true, self.details.fields(""))
        } else {
            self.overview_with(facts)
        }
    }

    /// The full posting always lists the missing data. In the compact list
    /// retain known fields, inference sources and warnings, without a repeated
    /// inventory of empty fields below every title.
    pub fn summary_for_list(&self, facts: &Facts) -> String {
        self.summary_with(facts, false, self.details.summary())
    }

    fn summary_with(&self, facts: &Facts, include_missing: bool, fields: String) -> String {
        let d = &self.details;
        let mut lines = vec![fields];
        if let Some(level) = self.level() {
            lines.push(tr_format!(
                "Level: {}",
                "Stufe: {}",
                crate::language::label(level)
            ));
        }
        let mut read = Vec::new();
        let mut missing = Vec::new();
        if d.retained_description {
            lines.push(
                tr!(
                    "Description from a previous search. Check the original listing.",
                    "Stellentext aus einem früheren Abruf. Bitte im Original prüfen."
                )
                .into(),
            );
        } else if !self.has_description() {
            missing.push(tr!("Job description", "Stellentext"));
        }
        if d.published.is_empty() {
            missing.push(tr!("Posting date", "Veröffentlichungsdatum"));
        }
        if d.updated.is_empty() {
            missing.push(tr!("Update date", "Aktualisierungsdatum"));
        }
        for (name, source, text) in [
            (
                tr!("Contract", "Vertrag"),
                d.contract.as_str(),
                &facts.contract,
            ),
            (
                tr!("Language", "Sprache"),
                d.language.as_str(),
                &facts.language,
            ),
            (
                tr!("Pay", "Vergütung"),
                d.source_salary().unwrap_or_default(),
                &facts.salary,
            ),
        ] {
            if !source.trim().is_empty() {
                continue;
            }
            if text.is_empty() {
                missing.push(name);
            } else {
                read.push(format!("{name}: {}", crate::language::label(text)));
            }
        }
        if !read.is_empty() {
            lines.push(tr_format!(
                "Detected in text: {}",
                "Aus Text erkannt: {}",
                read.join(", ")
            ));
        }
        if include_missing && !missing.is_empty() {
            lines.push(tr_format!(
                "Not specified: {}",
                "Keine Angabe: {}",
                missing.join(", ")
            ));
        }
        lines.retain(|s| !s.is_empty());
        lines.join("  ·  ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(title: &str, text: &str) -> Job {
        Job {
            title: title.into(),
            description: text.into(),
            ..Default::default()
        }
    }

    #[test]
    fn saved_text_facts_are_reused_only_for_an_unchanged_posting() {
        let mut e = Entry {
            job: job("Koch", "Teilzeit, unbefristet. Gehalt: 63.000 € pro Jahr."),
            ..Default::default()
        };
        e.prepare_facts();
        let data = serde_json::to_string(&e).unwrap();
        let mut e: Entry = serde_json::from_str(&data).unwrap();
        assert!(matches!(e.read_facts(), Cow::Borrowed(_)));
        assert!(e.read_facts().contract.contains("Teilzeit"));
        assert!(e.read_facts().salary.contains("63.000"));
        e.job.description = "Vollzeit".into();
        assert!(matches!(e.read_facts(), Cow::Owned(_)));
        assert!(e.read_facts().salary.is_empty());
        assert_eq!(e.read_facts().contract, "Vollzeit");
        e.prepare_facts();
        e.job.title = "Ausbildung zum Koch".into();
        assert!(e.read_facts().contract.contains("Ausbildung"));
        e.prepare_facts();
        assert_eq!(e.job.overview(), e.job.overview_with(&e.read_facts()));
        assert!(matches!(e.read_facts(), Cow::Borrowed(_)));
    }

    #[test]
    fn levels_from_title_and_source() {
        for (title, expected) in [
            ("Lagerhelfer (m/w/d)", Some(HELPER)),
            ("Aushilfe Verkauf", Some(HELPER)),
            ("Ausbildung zum Koch", Some(TRAINING)),
            ("Auszubildende Pflege", Some(TRAINING)),
            ("Werkstudent Marketing", Some(STUDENT)),
            ("Software Engineering Intern", Some(STUDENT)),
            ("International Sales", None),
            ("Trainee Vertrieb", Some(ENTRY)),
            ("Junior Developer", Some(ENTRY)),
            ("Senior Developer", Some(SENIOR)),
            ("Leiterin Controlling", Some(LEAD)),
            ("Head of Sales", Some(LEAD)),
            ("Assistenz der Geschäftsführung", None),
            ("Projektleiter Bau", None),
            ("Halbleiter-Techniker", None),
            ("Zahnarzthelferin", None),
            ("Product Manager", None),
            ("Koch", None),
        ] {
            assert_eq!(job(title, "").level(), expected, "{title}");
        }
        for (source, expected) in [
            ("mid_senior_level", Some(SKILLED)),
            ("Entry-level", Some(ENTRY)),
            ("Executive", Some(LEAD)),
            ("Not Applicable", Some(SENIOR)),
        ] {
            let mut j = job("Senior Koch", "");
            j.details.level = source.into();
            assert_eq!(j.level(), expected, "{source}");
        }
    }

    #[test]
    fn hours_and_contract_from_the_text() {
        for (text, expected) in [
            ("Unbefristete Stelle in Vollzeit", "Vollzeit, Unbefristet"),
            ("in Voll- oder Teilzeit", "Vollzeit, Teilzeit"),
            ("Full-time, permanent contract", "Vollzeit, Unbefristet"),
            ("Die Stelle ist auf zwei Jahre befristet.", "Befristet"),
            ("Vollzeit, Teilzeit nicht möglich", "Vollzeit"),
            // Contradictions stay open.
            ("zunächst befristet, später unbefristet", ""),
            ("Wir freuen uns auf dich", ""),
        ] {
            assert_eq!(job("Koch", text).facts().contract, expected, "{text}");
        }
        assert_eq!(job("Praktikum Küche", "").facts().contract, STUDENT);
        assert_eq!(job("Trainee", "").facts().contract, "");
    }

    #[test]
    fn hourly_pay_keeps_decimal_points_and_never_uses_the_cents_as_a_wage() {
        for value in ["19.50", "19,50", "19.5"] {
            let pay = format!("{value} EUR pro Stunde");
            let facts = job("Aushilfe", &format!("Stundenlohn: {pay}.")).facts();
            assert_eq!(facts.salary, pay);
            let salary = Salary::parse(&facts.salary).unwrap();
            assert_eq!(salary.low, Some(19.5));
            assert_eq!(salary.reaches(60_000., "EUR"), Some(false));
        }
        let range = "19.50–23.75 EUR per hour";
        assert_eq!(job("Cook", range).facts().salary, range);
        assert!(
            job("Koch", "19.0050 EUR pro Stunde")
                .facts()
                .salary
                .is_empty()
        );
    }

    #[test]
    fn pay_from_the_text_only_when_unique() {
        for (text, expected) in [
            (
                "Gehalt: 45.000 – 55.000 € pro Jahr.",
                "45.000 – 55.000 € pro Jahr",
            ),
            (
                "Wir zahlen ab 3.200 € brutto im Monat",
                "ab 3.200 € brutto im Monat",
            ),
            ("Stundenlohn 15,50 € pro Stunde", "15,50 € pro Stunde"),
            ("CHF 85'000 pro Jahr", "CHF 85'000 pro Jahr"),
            ("Fahrtkostenzuschuss von 900 € pro Monat", ""),
            ("50 € pro Monat für dein Jobrad", ""),
            ("Umsatz von 500.000 € pro Jahr", ""),
            ("1.100 € pro Monat, dann 1.200 € pro Monat", ""),
            ("30 Tage Urlaub pro Jahr", ""),
        ] {
            assert_eq!(job("Koch", text).facts().salary, expected, "{text}");
        }
    }

    #[test]
    fn overview_marks_where_a_value_comes_from() {
        let mut j = job(
            "Koch",
            "Wir suchen für die Küche und das Team eine Köchin mit Freude an der Arbeit. Vollzeit.",
        );
        let text = j.overview();
        assert!(
            text.contains("Aus Text erkannt: Vertrag: Vollzeit, Sprache: Deutsch"),
            "{text}"
        );
        assert!(
            text.ends_with("Keine Angabe: Veröffentlichungsdatum, Aktualisierungsdatum, Vergütung"),
            "{text}"
        );
        j.details.contract = "Teilzeit".into();
        assert!(j.overview().starts_with("Vertrag: Teilzeit"));
        assert!(!j.overview().contains("Vollzeit"));
    }
}
