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
    pub unconfirmed: Vec<String>,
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
        Self(text.lines().map(|line| (line, words(line))).collect())
    }

    fn passage(&self, term: &str) -> Option<&str> {
        let lower = term.to_lowercase();
        let needle = words(lower.strip_suffix("abschluss").unwrap_or(&lower));
        self.0
            .iter()
            .find_map(|(line, plain)| plain.contains(&needle).then_some(*line))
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
    let texts = format!("{letter}\n{draft}");
    let mut result = Evidence::default();
    if texts.trim().is_empty() {
        return result;
    }

    let job = e.job.text();
    let posting = Lines::new(&job);
    let cv = Lines::new(&p.cv);
    let known = cv::sources(&p.cv);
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
        let note = if p.confirmed.contains(&skill) {
            let line = quote(&known);
            if line.is_empty() {
                format!("{skill} · Im Profil bestätigt, ohne aktuelle Fundstelle")
            } else {
                format!("{skill} · Im Profil bestätigt · Lebenslauf{line}")
            }
        } else if !gaps.contains(&skill) {
            result.unconfirmed.push(skill.clone());
            format!(
                "{skill} · Im Lebenslauf erwähnt, unbestätigt{}",
                quote(&known)
            )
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
        .chain(&result.unconfirmed)
        .collect();
    let original: HashSet<_> = p.cv.lines().map(str::trim).collect();
    for (document, text) in [("Anschreiben", &letter), ("Lebenslauf", &draft)] {
        for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
            let unchanged = original.contains(line);
            if document == "Lebenslauf"
                && unchanged
                && cv::skills(line).iter().all(|s| p.confirmed.contains(s))
            {
                continue;
            }
            for sentence in sentences(line) {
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
                    sources.push(if unchanged {
                        format!("Wörtlich im Lebenslauf „{line}“")
                    } else {
                        "Keine Fundstelle erkannt. Bitte anhand deiner Unterlagen prüfen.".into()
                    });
                }
                if confirmations.is_empty() {
                    confirmations.push(("Ganzen Satz".into(), false));
                }
                result.statements.push(Statement {
                    document,
                    text: sentence.to_owned(),
                    notes: sources,
                    confirmations,
                });
            }
        }
    }
    result
}
