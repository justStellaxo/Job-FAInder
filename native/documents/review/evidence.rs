//! Keep a literal source beside each statement. A shared word is a lead, never proof of a sentence.

use super::{Entry, OPEN, Profile, Regex, cv, missing_skills, pattern, terms, words};
use chrono::NaiveDate;
use std::{
    collections::{HashMap, HashSet},
    sync::LazyLock,
};

#[derive(Default)]
pub struct Evidence {
    pub missing: Vec<String>,
    pub posting: Vec<String>,
    pub skills: Vec<String>,
    pub statements: Vec<Statement>,
}

pub struct Statement {
    pub document: &'static str,
    pub text: String,
    pub notes: Vec<String>,
    /// Confirmation is local to this exact set of documents and sources.
    pub confirmations: Vec<(String, bool)>,
}

/// Store the original lines as well as a whole-word index for names, dates and degrees.
struct Lines<'a>(Vec<(&'a str, String)>);

impl<'a> Lines<'a> {
    fn new(text: &'a str) -> Self {
        Self(
            text.lines()
                .flat_map(sentences)
                .map(|line| (line, words(line)))
                .collect(),
        )
    }

    fn passage(&self, term: &str) -> Option<&str> {
        let lower = term.to_lowercase();
        let needle = words(lower.strip_suffix("abschluss").unwrap_or(&lower));
        if needle.trim().is_empty() {
            return None;
        }
        self.0.iter().find_map(|(line, plain)| {
            let present = plain.match_indices(&needle).any(|(start, hit)| {
                let end = start + hit.len() - 1;
                !crate::model::negated(plain, start + 1, end)
                    && !plain[end..].starts_with(" nicht abgeschlossen ")
                    && !plain[end..].starts_with(" abgebrochen ")
                    && !plain[end..].starts_with(" nicht bestanden ")
            });
            present.then_some(*line)
        })
    }
}

fn sentences(line: &str) -> impl Iterator<Item = &str> {
    static STOP: LazyLock<Regex> = LazyLock::new(|| pattern(r"[.!?]\s+"));
    let mut start = 0;
    STOP.find_iter(line)
        .map(|m| m.end())
        .chain(std::iter::once(line.len()))
        .map(move |end| {
            let sentence = line[start..end].trim();
            start = end;
            sentence
        })
        .filter(|s| !s.is_empty())
}

fn only_known_skills(text: &str, known: &[(String, String)]) -> bool {
    static INTRO: LazyLock<Regex> = LazyLock::new(|| {
        pattern(
            r"(?i)^(?:ich (?:nutze|kenne|verwende|arbeite mit)|kenntnisse(?: in)?|fähigkeiten|skills)\s*:?\s+",
        )
    });
    static JOIN: LazyLock<Regex> =
        LazyLock::new(|| pattern(r"(?i)\s*(?:[,;]|\bund\b|\band\b|&)\s*"));
    let text = cv::bullet(text).unwrap_or(text).trim_end_matches('.');
    let list = INTRO.replace(text, "");
    JOIN.split(&list).all(|item| {
        let item = item.trim().trim_matches('*');
        known
            .iter()
            .any(|(s, line)| !line.is_empty() && s.eq_ignore_ascii_case(item))
    })
}

pub fn evidence(e: &Entry, p: &Profile, today: NaiveDate) -> Evidence {
    // Sender, recipient, subject and salutation are correspondence, not personal claims.
    // Exempt only entire lines of the generated frame, never words inside a new sentence.
    let frame = crate::documents::letter(&p.contact, e, today);
    let frame = frame.lines().map(str::trim).collect::<Vec<_>>();
    let letter = e
        .letter
        .lines()
        .filter(|l| !frame.contains(&l.trim()))
        .collect::<Vec<_>>()
        .join("\n");
    let letter = OPEN.replace_all(&letter, " ");
    let draft = OPEN.replace_all(&e.draft, " ");
    let mut result = Evidence::default();
    // An exact copy, including a negative statement, is the applicant's own
    // account. Never turn its individual words into new claims. The letter
    // still gets a quotation so the reader can see the source at a glance.
    let mut original = HashMap::new();
    for line in p.cv.lines().map(str::trim).filter(|l| !l.is_empty()) {
        original.insert(line, line);
        for sentence in sentences(cv::bullet(line).unwrap_or(line)) {
            original.insert(sentence, line);
        }
    }
    let mut pieces = Vec::new();
    let mut texts = String::new();
    for (document, text) in [("Anschreiben", &letter), ("Lebenslauf", &draft)] {
        for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
            if document == "Lebenslauf" && original.contains_key(line) {
                continue;
            }
            for sentence in sentences(line) {
                let quote = original
                    .get(sentence)
                    .or_else(|| original.get(line))
                    .copied();
                if quote.is_none() {
                    texts.push_str(sentence);
                    texts.push('\n');
                } else if document == "Lebenslauf" {
                    continue;
                }
                pieces.push((document, sentence, quote));
            }
        }
    }
    if pieces.is_empty() {
        return result;
    }

    let job = e.job.text();
    let posting = Lines::new(&job);
    let cv = Lines::new(&p.cv);
    let known = cv::skill_passages(&p.cv, &p.confirmed);
    let requested = cv::sources(&job);
    let mut notes = HashMap::new();
    let skills = cv::skills(&texts);
    for term in terms(&texts) {
        if skills.iter().any(|s| s.eq_ignore_ascii_case(&term)) {
            continue;
        }
        let note = if let Some(line) = cv.passage(&term) {
            format!("{term} · Fundstelle im Lebenslauf „{line}“")
        } else if let Some(line) = posting.passage(&term) {
            result.posting.push(term.clone());
            format!("{term} · Nur in der Anzeige „{line}“")
        } else {
            result.missing.push(term.clone());
            format!("{term} · Kein Beleg gefunden")
        };
        notes.insert(term, note);
    }
    let gaps = missing_skills(&texts, &p.cv);
    for skill in skills {
        let quote = |sources: &[(String, String)]| {
            sources
                .iter()
                .find(|(name, _)| name == &skill)
                .filter(|(_, line)| !line.is_empty())
                .map(|(_, line)| format!(" „{line}“"))
                .unwrap_or_default()
        };
        let note = if !gaps.contains(&skill) {
            let from = if p.confirmed.contains(&skill) {
                "Im Profil bestätigt · Lebenslauf"
            } else {
                "Eigene Angabe im Lebenslauf"
            };
            format!("{skill} · {from}{}", quote(&known))
        } else if requested.iter().any(|(s, _)| s == &skill) {
            result.posting.push(skill.clone());
            format!("{skill} · Nur in der Anzeige{}", quote(&requested))
        } else {
            result.skills.push(skill.clone());
            format!("{skill} · Kein Beleg gefunden")
        };
        notes.insert(skill, note);
    }

    let unchecked: HashSet<_> = result
        .missing
        .iter()
        .chain(&result.skills)
        .chain(&result.posting)
        .collect();
    for (document, sentence, quote) in pieces {
        if let Some(line) = quote {
            result.statements.push(Statement {
                document,
                text: sentence.to_owned(),
                notes: vec![format!("Wörtlich aus dem Lebenslauf „{line}“")],
                confirmations: vec![],
            });
            continue;
        }
        let mut sources = Vec::new();
        let mut confirmations = Vec::new();
        for term in terms(sentence).into_iter().chain(cv::skills(sentence)) {
            if let Some(note) = notes.get(&term)
                && !sources.contains(note)
            {
                sources.push(note.clone());
                if unchecked.contains(&term) {
                    confirmations.push((term, false));
                }
            }
        }
        if sources.is_empty() {
            for (skill, line) in &known {
                if !line.is_empty()
                    && p.confirmed.contains(skill)
                    && cv::skill_source(sentence, skill).is_some()
                {
                    sources.push(format!(
                        "{skill} · Im Profil bestätigt · Lebenslauf „{line}“"
                    ));
                }
            }
        }
        if sources.is_empty() {
            sources.push("Keine Fundstelle erkannt. Bitte anhand deiner Unterlagen prüfen.".into());
        }
        // A section headed "Rust" and "Ich nutze Rust." repeat the same skill.
        // New numbers, qualifications or changed context still need a separate check.
        if confirmations.is_empty() && !only_known_skills(sentence, &known) {
            confirmations.push(("Ganzen Satz".into(), false));
        }
        result.statements.push(Statement {
            document,
            text: sentence.to_owned(),
            notes: sources,
            confirmations,
        });
    }
    result
}
