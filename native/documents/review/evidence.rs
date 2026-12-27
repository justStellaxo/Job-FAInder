//! Keep a literal source beside each statement. A shared word is a lead, never proof of a sentence.

use super::{Entry, OPEN, Profile, Regex, cv, missing_skills, pattern, terms, words};
use chrono::NaiveDate;
use std::{
    collections::{HashMap, HashSet},
    sync::LazyLock,
};

#[derive(Default)]
pub struct Evidence {
    pub open: Vec<String>,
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

/// A simple list such as "Ich nutze Rust und Kafka" adds no further claim
/// about Rust when Kafka already has its own confirmation.
fn only_skill_list(text: &str, known: &[(String, String)], pending: &[(String, bool)]) -> bool {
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
            || pending.iter().any(|(s, _)| s.eq_ignore_ascii_case(item))
    })
}

pub fn evidence(e: &Entry, p: &Profile, today: NaiveDate) -> Evidence {
    // Sender, recipient, subject and salutation are correspondence, not personal claims.
    // Exempt only entire lines of the generated frame, never words inside a new sentence.
    let frame = crate::documents::letter(&p.contact, e, today);
    let frame = frame.lines().map(str::trim).collect::<Vec<_>>();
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
    let template = crate::documents::mail_text(&p.contact, e);
    let subject = crate::documents::subject(e);
    let mut documents = vec![("Anschreiben", &e.letter), ("Lebenslauf", &e.draft)];
    if let Some(mail) = &e.mail_draft {
        if mail.subject.trim() != subject && mail.subject.trim() != "Bewerbung" {
            documents.push(("E-Mail-Betreff", &mail.subject));
        }
        documents.push(("E-Mail-Text", &mail.body));
    }
    for (document, text) in documents {
        for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
            if document == "E-Mail-Text"
                && (template.lines().any(|l| l.trim() == line)
                    || matches!(
                        line,
                        "Guten Tag" | "Guten Tag," | "Viele Grüße" | "Freundliche Grüße"
                    ))
            {
                continue;
            }
            if document == "Anschreiben" && frame.contains(&line) {
                // Template prompts occupy their own line. Literal brackets
                // in the actual subject (e.g. "[m/w/d]") are part of the title.
                if line.starts_with('[') && line.ends_with(']') && Some(line) != e.employer() {
                    result.open.extend(crate::documents::placeholders(line));
                }
                continue;
            }
            if document == "Lebenslauf" && original.contains_key(line) {
                continue;
            }
            // Inspect the unmodified text first. "[C1]" in an exact quotation
            // from the CV is a language level, not an unfinished template.
            if !original.contains_key(line) && line.contains('[') {
                let start = result.open.len();
                // Appending a prompt to a quoted line should flag just the prompt.
                for hit in OPEN.find_iter(line) {
                    if !original.contains_key(line[..hit.end()].trim()) {
                        result.open.push(hit.as_str().into());
                    }
                }
                if result.open.len() > start {
                    continue;
                }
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
        let mut keywords = Vec::new();
        for term in terms(sentence).into_iter().chain(cv::skills(sentence)) {
            if let Some(note) = notes.get(&term)
                && !sources.contains(note)
            {
                sources.push(note.clone());
                if unchecked.contains(&term) {
                    confirmations.push((term, false));
                } else {
                    keywords.push(term);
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
        // A match on a single term does not prove its meaning in this sentence.
        // Confirming a new degree cannot turn "5 Projekte" into "5 Jahre".
        if (confirmations.is_empty() || !keywords.is_empty())
            && !only_skill_list(sentence, &known, &confirmations)
        {
            let label = if confirmations.is_empty() {
                "Ganzen Satz".into()
            } else {
                format!("„{}“ in diesem Zusammenhang", keywords.join("“, „"))
            };
            confirmations.push((label, false));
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

#[test]
fn a_mixed_skill_list_only_needs_context_when_the_claim_changes() {
    let p = Profile {
        cv: "Rust und SQL".into(),
        ..Default::default()
    };
    let checks = |text: &str| {
        let entry = Entry {
            draft: text.into(),
            ..Default::default()
        };
        let report = evidence(&entry, &p, chrono::Local::now().date_naive());
        assert_eq!(report.statements.len(), 1);
        report.statements.into_iter().next().unwrap().confirmations
    };
    assert_eq!(
        checks("Ich nutze Rust und Kafka."),
        [("Kafka".into(), false)]
    );
    assert_eq!(
        checks("Ich unterrichte Rust und Kafka."),
        [
            ("Kafka".into(), false),
            ("„Rust“ in diesem Zusammenhang".into(), false)
        ]
    );
}

#[test]
fn denying_a_skill_is_not_evidence_for_a_new_claim_or_an_interview_answer() {
    let today = chrono::Local::now().date_naive();
    let mut profile = Profile {
        cv: "Rust beherrsche ich nicht.\nPython, aber nicht Docker".into(),
        ..Default::default()
    };
    let entry = Entry {
        job: crate::model::Job {
            description: "Rust, Python, Docker".into(),
            ..Default::default()
        },
        letter: "Ich nutze Rust. Ich nutze Python.".into(),
        draft: "Ich kenne Docker.".into(),
        ..Default::default()
    };
    for previously_confirmed in [false, true] {
        if previously_confirmed {
            profile.confirmed = vec!["Rust".into(), "Docker".into()];
        }
        let review = evidence(&entry, &profile, today);
        assert_eq!(review.posting, ["Rust", "Docker"]);
        let checks = &review.statements;
        assert_eq!(checks[0].confirmations, [("Rust".into(), false)]);
        assert!(checks[1].confirmations.is_empty());
        assert_eq!(checks[2].confirmations, [("Docker".into(), false)]);
        let prep = super::questions(&entry.job, &profile.cv, &profile.confirmed).join("\n");
        assert!(prep.contains("Python · Eigene Angabe im Lebenslauf"));
        assert!(!prep.contains("deine Erfahrung mit"));
        for skill in ["Rust", "Docker"] {
            let warning = if previously_confirmed {
                format!("{skill} · Im Profil bestätigt, ohne aktuelle Fundstelle")
            } else {
                format!("{skill} steht in der Anzeige. Eigene Erfahrung ist nicht belegt")
            };
            assert!(prep.contains(&warning), "{prep}");
        }
    }
    let copy = Entry {
        letter: profile.cv.clone(),
        draft: profile.cv.clone(),
        ..Default::default()
    };
    assert!(
        evidence(&copy, &profile, today)
            .statements
            .iter()
            .all(|s| s.confirmations.is_empty())
    );
}
