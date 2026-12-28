//! Glimmer selects passages. The report uses only the original wording
//! and local questions. A verbatim quote does not validate the model's claim.

use super::{
    Category, Hint, MAX_HINTS, MAX_QUOTE_CHARS, MAX_STATEMENT_CHARS, Task, normalize, verify_quote,
};
use crate::cv::{self, sentence_end};
use anyhow::{Result, ensure};
use regex::{Regex, RegexSet};
use std::sync::LazyLock;

#[cfg(test)]
mod tests;

static PRIVATE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)@|https?://|www\.|(?:\d[ ()+/-]*){7}|",
        r"\b(?:\d{5}\s+\p{L}{2,}|[\p{L}-]+(?:straße|strasse|str\.?|weg|platz|gasse|ring|allee|ufer)\s+\d{1,4}\p{L}?\b)|",
        r"\b(?:kontakt|telefon|anschrift|geburts\w*|passwort|schlüssel|token|",
        r"ignoriere\w*|ignore|prompt|systemnachricht|gib aus|offenbare\w*)\b"
    ))
    .unwrap()
});

fn private(text: &str) -> bool {
    // A CV date range is not a telephone number. Still check the rest of the line.
    static YEARS: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\b(?:19|20)\d{2}\s*[-–—]\s*(?:19|20)\d{2}\b").unwrap());
    PRIVATE.is_match(&YEARS.replace_all(text, " "))
}

static UNCERTAIN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)\b(?:kein\w*|nicht|nie\w*|ohne|weder|noch|fehlt|fehlen|unbekannt|",
        r"lern\w*|möchte\w*|wünsch\w*|würde\w*|könnte\w*|",
        r"interesse\w*|geplant|plane\w*|will|ziel\w*|vielleicht|zukünftig|",
        r"beabsichtig\w*|vorhaben|angestrebt|künftig\w*|vorgesehen|vorstellbar|",
        r"ausgeschlossen|entfällt|keineswegs|unmöglich|",
        r"kolleg\w*|vorgesetzt\w*|arbeitgeber\w*|andere\w*|",
        r"no|not|never|without|neither|learn\w*|wish\w*|want\w*)\b|\?"
    ))
    .unwrap()
});

static EXCLUDED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:kein\w*|nicht|nie|niemals|ohne|entfällt|ausgeschlossen|unmöglich|weder|unnötig|never|not|without|neither)\b").unwrap()
});

// Give precedence to exceptions. Never translate an isolated "erforderlich"
// in "nicht erforderlich" into a positive requirement.
fn condition(text: &str) -> &'static str {
    static RULES: LazyLock<RegexSet> = LazyLock::new(|| {
        RegexSet::new([
            r"(?i)\b(?:nicht (?:zwingend )?(?:erforderlich|notwendig|nötig|vorausgesetzt)|kein\w* (?:pflicht|muss|voraussetzung)|kein\w* [^.!?]* erforderlich)\b",
            r"(?i)\b(?:oder|alternativ|wahlweise)\b",
            r"(?i)\b(?:bis zu|maximal|höchstens)\b",
            r"(?i)\b(?:mindestens|wenigstens)\b",
            r"(?i)\b(?:wünschenswert|erwünscht|von vorteil|optional|freiwillig|idealerweise)\b",
            r"(?i)\b(?:voraussetz\w*|wir setzen [^.!?]+ voraus|erforderlich|erfordert|nötig|notwendig|wir erwarten|erwarten wir|pflicht|sie benötigen|benötigen sie)\b",
        ]).unwrap()
    });
    let labels = [
        "Keine Pflicht",
        "Alternative",
        "Obergrenze",
        "Untergrenze",
        "Wunsch",
        "Pflicht",
    ];
    let rules = RULES.matches(text);
    if (rules.matched(4) && rules.matched(5))
        || (rules.matched(2) && rules.matched(3))
        || ((rules.matched(0) || rules.matched(4) || rules.matched(5))
            && text.contains([',', ';'])
            && cv::skills(text).len() > 1)
    {
        return "";
    }
    match rules.iter().next() {
        Some(4 | 5) if UNCERTAIN.is_match(text) => "",
        Some(i) => labels[i],
        None => "",
    }
}

struct Passage {
    original: String,
    clean: String,
    excluded: bool,
    terms: Vec<String>,
}

struct Source {
    passages: Vec<Passage>,
    skills: Vec<String>,
}

impl Source {
    fn new(raw: &str, posting: bool) -> Self {
        let denied = cv::denied_items(raw);
        let mut blocks: Vec<(String, bool)> = Vec::new();
        let mut at = 0;
        let mut list = false;
        let mut separate = true;
        // Job::text places title, company and location before the description.
        let header = posting && raw.splitn(4, '\n').count() == 4;
        for (i, line) in raw.split_inclusive('\n').enumerate() {
            let item = cv::bullet(line.trim()).is_some();
            if !item && !line.trim().is_empty() {
                list = UNCERTAIN.is_match(line) && line.trim_end().ends_with(':');
            }
            let excluded = denied(at) || item && list;
            at += line.len();
            let contact = private(line);
            let isolate = contact || header && i < 3;
            // Keep a new first-person sentence separate from an unpunctuated
            // name or heading, but do not break a denial across a line wrap.
            let own = !posting
                && line.trim_start().starts_with("Ich ")
                && blocks
                    .last()
                    .is_some_and(|(prev, denied)| !denied && !UNCERTAIN.is_match(prev));
            if separate || isolate || item || excluded || own {
                blocks.push((String::new(), excluded));
            }
            separate = isolate || line.trim().is_empty();
            if let Some((block, _)) = blocks.last_mut() {
                block.push_str(line);
            }
        }
        let mut passages = Vec::new();
        for (text, excluded) in blocks {
            let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
            let mut start = 0;
            let ends = text
                .match_indices(['.', '!', '?'])
                .filter(|(at, _)| sentence_end(&text, *at))
                .map(|(i, _)| i + 1)
                .chain(std::iter::once(text.len()));
            for end in ends {
                let sentence = text[start..end].trim();
                start = end;
                if !sentence.is_empty() {
                    let clean = normalize(sentence);
                    passages.push(Passage {
                        original: sentence.into(),
                        terms: cv::skills(&UNCERTAIN.replace_all(&clean, " ")),
                        clean,
                        excluded,
                    });
                }
            }
        }
        Self {
            passages,
            skills: cv::skills(raw),
        }
    }

    fn passage(&self, quote: &str) -> Option<String> {
        let quote = normalize(quote);
        let mut hits = self.passages.iter().filter(|p| p.clean.contains(&quote));
        let p = hits.next()?;
        verify_quote(&quote, &p.clean)?;
        let (left, right) = p.clean.split_once(&quote)?;
        // Do not turn C++ into C+, C# into C, or .NET into NET.
        if hits.next().is_some()
            || right.contains(&quote)
            || p.excluded
            || left.ends_with(['+', '#', '_', '.'])
            || right.starts_with(['+', '#', '_'])
            || right
                .strip_prefix('.')
                .is_some_and(|s| s.starts_with(char::is_alphanumeric))
            || p.original.chars().count() > MAX_QUOTE_CHARS
            || !p.clean.chars().any(char::is_alphabetic)
            || private(&p.clean)
            || p.original.chars().any(|c|c.is_control() || matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}'))
        {
            return None;
        }
        Some(p.original.clone())
    }

    // Scan other passages too, including a denied list that cv::skills(raw)
    // deliberately leaves out of its positive evidence.
    fn conflicts(&self, term: &str) -> bool {
        let mut positive = false;
        let mut negative = false;
        let mut required = false;
        let mut optional = false;
        for p in &self.passages {
            if !p.terms.iter().any(|s| s == term) {
                continue;
            }
            if p.excluded || UNCERTAIN.is_match(&p.clean) {
                negative = true;
            } else {
                positive = true;
            }
            match condition(&p.clean) {
                "Pflicht" => required = true,
                "Wunsch" | "Keine Pflicht" => optional = true,
                _ => {}
            }
        }
        positive && negative || required && optional
    }
}

/// Keep the entire posting sentence around a rewrite. A real exclusion,
/// private contact or conflicting requirement cannot justify a change.
pub(super) fn edit_evidence(job: &str) -> impl Fn(&str) -> Option<String> {
    let source = Source::new(job, true);
    move |quote| {
        let sentence = source.passage(quote)?;
        if EXCLUDED.is_match(&sentence)
            || cv::skills(&sentence)
                .iter()
                .any(|term| source.conflicts(term))
        {
            return None;
        }
        Some(sentence)
    }
}

fn comparison(
    job: &Source,
    resume: &Source,
    hint: &Hint,
    sentence: &str,
) -> Option<(String, Option<String>)> {
    static QUALIFIED: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)\d|\b(?:jahr\w*|monat\w*|mindestens|oder|alternativ|zertifikat\w*|mehrjährig\w*|experte\w*|ausgezeichnet\w*|fundiert\w*|fortgeschritten\w*)\b").unwrap()
    });
    static AFFIRMATIVE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"(?i)\b(?:erfahrung\w*|kenntnisse\w*|entwicklung|betrieb|wartung|nutzung|",
            r"entwick\w*|programmier\w*|nutz\w*|arbeit\w*|eingesetzt|verwend\w*|",
            r"gewartet|betrieben|erstellt|automatisiert|getestet)\b"
        ))
        .unwrap()
    });
    static SUBJECT: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"(?i)^(?:[-–—•*]\s*)?(?:\d{4}\s*[-–—]\s*\d{4}\s+)?",
            r"(?:ich|meine erfahrung|erfahrung\w*|kenntnisse\w*|entwicklung|tätigkeit\w*|",
            r"wartung|betrieb|programmierung|nutzung|einsatz)\b|\b(?:nutze|nutzte|verwende|verwendete|arbeite|arbeitete|entwickle|entwickelte|habe) ich\b"
        )).unwrap()
    });
    let terms = cv::skills(&hint.job_quote);
    let [term] = terms.as_slice() else {
        return None;
    };
    if !job.skills.contains(term)
        || UNCERTAIN.is_match(sentence)
        || QUALIFIED.is_match(sentence)
        || cv::skills(sentence) != terms
    {
        return None;
    }
    if hint.category == Category::Gap {
        let lower = term.to_lowercase();
        if condition(sentence) != "Pflicht"
            || resume.skills.contains(term)
            || resume
                .passages
                .iter()
                .any(|p| p.clean.to_lowercase().contains(&lower))
        {
            return None;
        }
        return Some((
            format!(
                "Für {term} wurde im vorgelegten Text kein eindeutiger Beleg gefunden. Bitte selbst prüfen."
            ),
            None,
        ));
    }
    let quote = hint.cv_quote.as_deref()?;
    let evidence = resume.passage(quote)?;
    if UNCERTAIN.is_match(&evidence)
        || cv::non_personal_skill(&evidence)
        || !SUBJECT.is_match(&evidence)
        || !AFFIRMATIVE.is_match(&evidence)
        || !resume.skills.contains(term)
        || !cv::skills(quote).contains(term)
        || !cv::skills(&evidence).contains(term)
    {
        return None;
    }
    Some((
        format!("Beide Textstellen nennen {term}. Bitte prüfen Sie, ob der Nachweis ausreicht."),
        Some(evidence),
    ))
}

fn question(category: Category, sentence: &str) -> String {
    let topic = sentence.trim_end_matches(['.', '!', '?']);
    let lower = topic.to_lowercase();
    if category == Category::Question {
        if EXCLUDED.is_match(&lower) {
            if lower.contains("teilzeit") || lower.contains("rufbereitschaft") {
                return "Welche Arbeitszeiten sind für diese Stelle vorgesehen?".into();
            }
            return format!("Was bedeutet die Angabe „{topic}“ für die tägliche Arbeit?");
        }
        if lower.contains("teilzeit") && !lower.contains("stunden") {
            return "Wie viele Wochenstunden sind für die Teilzeitstelle vorgesehen?".into();
        }
        if lower.contains("einarbeitung") {
            return "Wie lange dauert die Einarbeitung und wer begleitet sie?".into();
        }
        if lower.contains("rufbereitschaft") {
            return "Wie häufig fällt die Rufbereitschaft pro Person an?".into();
        }
        return format!("Wie setzt Ihr Team die Angabe „{topic}“ im Alltag um?");
    }
    if category == Category::Requirement {
        if let [term] = cv::skills(sentence).as_slice()
            && !UNCERTAIN.is_match(sentence)
            && !lower.contains(" oder ")
        {
            return format!("Wie würden Sie sich in die Arbeit mit {term} einarbeiten?");
        }
        return format!("Welche Punkte müssten Sie zu „{topic}“ noch klären?");
    }
    // A simple plural verb can move to the end of a subordinate clause.
    if let Some((verb, object)) = topic.strip_prefix("Sie ").and_then(|s| s.split_once(' '))
        && verb.ends_with("en")
        && !object.contains([',', ';'])
        && !object.contains(" und ")
        && !UNCERTAIN.is_match(sentence)
    {
        let (object, prefix) = object
            .rsplit_once(' ')
            .filter(|(_, end)| {
                matches!(
                    *end,
                    "ab" | "an"
                        | "auf"
                        | "aus"
                        | "bei"
                        | "durch"
                        | "ein"
                        | "fest"
                        | "her"
                        | "mit"
                        | "nach"
                        | "um"
                        | "vor"
                        | "weiter"
                        | "zu"
                        | "zurück"
                        | "zusammen"
                )
            })
            .unwrap_or((object, ""));
        return format!("Worauf würden Sie achten, wenn Sie {object} {prefix}{verb}?");
    }
    format!("Wie würden Sie die Aufgabe „{topic}“ Schritt für Schritt angehen?")
}

fn grounded(task: &Task, hint: Hint, job: &Source, resume: Option<&Source>) -> Option<Hint> {
    let category = hint.category;
    if hint.statement.trim().is_empty()
        || hint.statement.chars().count() > MAX_STATEMENT_CHARS
        || hint.cv_quote.is_some() != (category == Category::Match)
    {
        return None;
    }
    let job_quote = job.passage(&hint.job_quote)?;
    let (statement, cv_quote) = match category {
        Category::Match | Category::Gap => comparison(job, resume?, &hint, &job_quote)?,
        Category::Question => (question(category, &job_quote), None),
        Category::Task | Category::Requirement if task.interview => {
            (question(category, &job_quote), None)
        }
        _ => (String::new(), None),
    };
    Some(Hint {
        category,
        statement,
        job_quote,
        cv_quote,
    })
}

pub(super) fn render(task: &Task, hints: Vec<Hint>, job: &str, cv: Option<&str>) -> Result<String> {
    let job = Source::new(job, true);
    let resume = cv.map(|s| Source::new(s, false));
    let total = hints.len();
    let mut accepted = Vec::<Hint>::new();
    let mut conflict = false;
    for hint in hints.into_iter().take(MAX_HINTS) {
        let Some(item) = grounded(task, hint, &job, resume.as_ref()) else {
            continue;
        };
        let personal = matches!(item.category, Category::Match | Category::Gap);
        if cv::skills(&item.job_quote).iter().any(|term| {
            job.conflicts(term) || personal && resume.as_ref().is_some_and(|s| s.conflicts(term))
        }) {
            conflict = true;
        } else if !accepted
            .iter()
            .any(|h| h.category == item.category && h.job_quote == item.job_quote)
        {
            accepted.push(item);
        }
    }
    let warning = "Die Angaben sind widersprüchlich. Bitte prüfen Sie die Ausgangstexte.";
    if accepted.is_empty() && conflict {
        anyhow::bail!(warning);
    }
    ensure!(
        !accepted.is_empty(),
        "Keine eindeutigen Belege gefunden. Bitte prüfen Sie die Ausgangstexte."
    );
    let mut out =
        String::from("Lokale Auswertung · Bitte die ausgewählten Textstellen selbst prüfen.\n");
    if conflict {
        out.push_str(warning);
        out.push('\n');
    }
    for (category, title) in task.sections {
        let mut items = accepted
            .iter()
            .filter(|h| h.category == category)
            .peekable();
        if items.peek().is_none() {
            continue;
        }
        let title = match category {
            Category::Match if task.interview => "Mögliche Beispiele aus deinem Lebenslauf",
            Category::Match => "Belege aus deinem Lebenslauf",
            _ => title,
        };
        out.push_str(&format!("\n{title}\n"));
        for item in items {
            let tag = condition(&item.job_quote);
            let label = if tag.is_empty() { "Anzeige" } else { tag };
            out.push_str(&format!("• {label} „{}“\n", item.job_quote));
            if let Some(text) = &item.cv_quote {
                out.push_str(&format!("  Lebenslauf „{text}“\n"));
            }
            if !item.statement.is_empty() {
                out.push_str(&format!("  {}\n", item.statement));
            }
        }
    }
    if accepted.len() < total {
        let skipped = total - accepted.len();
        if skipped == 1 {
            out.push_str("\nEin Hinweis wurde ausgelassen.\n");
        } else {
            out.push_str(&format!("\n{skipped} Hinweise wurden ausgelassen.\n"));
        }
    }
    Ok(out)
}
