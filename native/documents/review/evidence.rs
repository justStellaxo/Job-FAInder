//! Keep a literal source beside each statement. A shared word is a lead, never proof of a sentence.

use super::{Entry, OPEN, Profile, Regex, cv, missing_skills, pattern, terms, words};
use chrono::NaiveDate;
use std::{
    collections::{HashMap, HashSet},
    ops::Range,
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

fn unfinished(after: &str) -> bool {
    static UNFINISHED: LazyLock<Regex> =
        LazyLock::new(|| pattern(r"(?i)^\s*(?:nicht\s+(?:abgeschlossen|bestanden)|abgebrochen)\b"));
    UNFINISHED.is_match(after)
}

/// A PDF line break can split the two sides of a single qualification,
/// e.g. "Ich habe über\nRust gelesen." Check only adjacent physical lines.
/// An unrelated independent line must remain available as its own source.
fn wrapped_qualification(pair: &str, boundary: usize) -> bool {
    let (first, second) = pair.split_at(boundary);
    let first = first.trim();
    let second = second.trim();
    !first.is_empty()
        && !second.is_empty()
        && !first.ends_with(['.', '!', '?', ':'])
        && !second.starts_with("Ich ")
        && cv::bullet(second).is_none()
        && cv::personal_skill_context(pair) != pair
        && cv::personal_skill_context(first) == first
        && cv::personal_skill_context(second) == second
}

/// Keep a denial and its object together when indexing and comparing literal
/// quotes. For example, neither half of "Keine Erfahrung mit\nRust" alone
/// conveys the applicant's statement. Keep independent CV entries separate.
fn review_lines(text: &str) -> impl Iterator<Item = &str> {
    document_lines(text, None)
}

/// A generated subject is a separate line of correspondence even when
/// followed directly by a CV quotation. Only exempt the exact subject in
/// the cover letter, never a similar line in the original CV.
fn document_lines<'a>(text: &'a str, subject: Option<&'a str>) -> impl Iterator<Item = &'a str> {
    let in_denial = cv::qualified_items(text, move |line| {
        Some(line) != subject && needs_context(line)
    });
    let (mut start, mut end) = (0, 0);
    text.split_inclusive('\n').filter_map(move |part| {
        end += part.len();
        let line = &text[start..end];
        let following = text[end..]
            .split_once('\n')
            .map_or(&text[end..], |(part, _)| part);
        let pair = &text[end - part.len()..end + following.len()];
        let next = &text[line.trim_end_matches(['\r', '\n']).len() + start..];
        // Check the context on either side of the break, with the omitted
        // skill represented by an empty span at the boundary.
        if Some(line.trim()) != subject
            && end < text.len()
            && (in_denial(end)
                || cv::denied(line, line.len(), line.len())
                || cv::denied(next, 0, 0)
                || unfinished(next)
                || wrapped_qualification(pair, part.len()))
        {
            return None;
        }
        start = end;
        let line = line.trim();
        (!line.is_empty()).then_some(line)
    })
}

/// Store the original lines as well as a whole-word index for names, dates and degrees.
struct Lines<'a>(Vec<(&'a str, String)>);

impl<'a> Lines<'a> {
    fn new(text: &'a str) -> Self {
        Self(
            review_lines(text)
                .filter(|line| !denied_group(line))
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
                !cv::denied(plain, start + 1, end) && !unfinished(&plain[end..])
            });
            present.then_some(*line)
        })
    }
}

fn needs_context(line: &str) -> bool {
    cv::denial_heading(line) || cv::non_personal_heading(line)
}

fn denied_group(line: &str) -> bool {
    line.split_once('\n')
        .is_some_and(|(first, _)| needs_context(first.trim()))
}

fn sentences(line: &str) -> impl Iterator<Item = &str> {
    static STOP: LazyLock<Regex> = LazyLock::new(|| pattern(r"[.!?]\s+"));
    let mut start = 0;
    // A final period on one bullet cannot make the next one a positive quote.
    let grouped = denied_group(line);
    STOP.find_iter(line)
        .filter(move |m| !grouped && cv::sentence_end(line, m.start()))
        .map(|m| m.end())
        .chain(std::iter::once(line.len()))
        .map(move |end| {
            let sentence = line[start..end].trim();
            start = end;
            sentence
        })
        .filter(|s| !s.is_empty())
}

fn personal_statements<'a>(
    text: &'a str,
    mut record_other: impl FnMut(&'a str),
) -> impl Iterator<Item = &'a str> {
    review_lines(text)
        .flat_map(sentences)
        .filter_map(move |sentence| {
            if cv::third_party_only(sentence) {
                record_other(sentence);
                return None;
            }
            if denied_group(sentence) {
                return None;
            }
            let part = cv::personal_skill_context(sentence);
            (!part.is_empty()).then_some(part)
        })
}

pub(crate) struct PersonalPositions {
    own: Vec<Range<usize>>,
    others: Vec<Range<usize>>,
}

impl PersonalPositions {
    fn covers(ranges: &[Range<usize>], hit: &Range<usize>) -> bool {
        ranges
            .get(ranges.partition_point(|part| part.end <= hit.start))
            .is_some_and(|part| part.start <= hit.start && hit.end <= part.end)
    }

    pub(crate) fn contains(&self, hit: &Range<usize>) -> bool {
        Self::covers(&self.own, hit)
    }

    pub(crate) fn belongs_to_others(&self, hit: &Range<usize>) -> bool {
        Self::covers(&self.others, hit)
    }
}

/// Keep original positions for the manual comparison. A word can occur
/// both under a supplier heading and in an independent personal entry.
pub(crate) fn personal_positions(text: &str) -> PersonalPositions {
    // All non-empty passages are borrowed slices of this exact CV.
    let range = |part: &str| {
        let start = part.as_ptr().addr() - text.as_ptr().addr();
        start..start + part.len()
    };
    let mut own: Vec<Range<usize>> = Vec::new();
    let mut others = Vec::new();
    for part in personal_statements(text, |entry| others.push(range(entry))) {
        let span = range(part);
        if let Some(last) = own.last_mut()
            && text[last.end..span.start].trim().is_empty()
        {
            // A wrapped multiword skill can occupy both lines.
            last.end = span.end;
        } else {
            own.push(span);
        }
    }
    PersonalPositions { own, others }
}

/// Literal copies are checked against the full CV. Restrict only the
/// separate evidence used to validate a new claim or interview example.
pub(super) fn experience(text: &str) -> String {
    personal_statements(text, |_| {})
        .collect::<Vec<_>>()
        .join("\n")
}

/// A separate predicate can add a fact even if no keyword is recognised
/// ("... und spreche Japanisch"). Keep noun and skill lists in their context.
fn claims(sentence: &str) -> impl Iterator<Item = &str> {
    static JOIN: LazyLock<Regex> =
        LazyLock::new(|| pattern(r"(?i)[,;]?\s+(?:und|sowie|aber|and|but)\s+|[,;]\s*"));
    static PREDICATE: LazyLock<Regex> = LazyLock::new(|| {
        pattern(concat!(
            r"(?i)^(?:ich|wir|bin|war|habe|hatte|kann|konnte|werde|wurde|verfüge|besitze|",
            r"spreche|verstehe|beherrsche|kenne|nutze|verwende|arbeite|arbeitete|leite|leitete|",
            r"führe|führte|betreue|betreute|entwickle|entwickelte|verantworte|unterrichte|",
            r"i|we|have|had|can|speak|know|use|work|worked|lead|led|manage|managed)\b"
        ))
    });
    let mut start = 0;
    JOIN.find_iter(sentence)
        .filter(move |m| PREDICATE.is_match(&sentence[m.end()..]))
        .map(|m| (m.start(), m.end()))
        .chain(std::iter::once((sentence.len(), sentence.len())))
        .map(move |(stop, next)| {
            let claim = sentence[start..stop].trim();
            start = next;
            claim
        })
        .filter(|claim| !claim.is_empty())
}

/// A simple list such as "Ich nutze Rust und Kafka" adds no further claim
/// about Rust when Kafka already has its own confirmation.
fn only_skill_list(text: &str, known: &[(String, String)], pending: &[(String, bool)]) -> bool {
    static INTRO: LazyLock<Regex> = LazyLock::new(|| {
        pattern(
            r"(?i)^(?:(?:ich )?(?:nutze|kenne|verwende|arbeite mit)|kenntnisse(?: in)?|fähigkeiten|skills)\s*:?\s+",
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
    evidence_for(e, p, today, &e.draft, e.mail_draft.as_ref())
}

/// Review only the text selected for this output. Keep the actual addressee
/// for validating the cover letter even when the message is set aside.
pub fn evidence_for(
    e: &Entry,
    p: &Profile,
    today: NaiveDate,
    draft: &str,
    message: Option<&crate::model::MailDraft>,
) -> Evidence {
    // Sender, recipient, subject and salutation are correspondence, not personal claims.
    // Exempt only entire lines of the generated frame, never words inside a new sentence.
    let frame = crate::documents::letter(&p.contact, e, today);
    let frame = frame.lines().map(str::trim).collect::<Vec<_>>();
    let mut result = Evidence::default();
    // An exact copy, including a negative statement, is the applicant's own
    // account. Never turn its individual words into new claims. The letter
    // still gets a quotation so the reader can see the source at a glance.
    let mut original = HashMap::new();
    for line in review_lines(&p.cv) {
        original.insert(line, line);
        for sentence in sentences(cv::bullet(line).unwrap_or(line)) {
            original.insert(sentence, line);
        }
    }
    let mut pieces = Vec::new();
    let mut texts = String::new();
    let template = crate::documents::mail_text(&p.contact, e);
    let subject = crate::documents::subject(e);
    let mut documents = vec![("Anschreiben", e.letter.as_str()), ("Lebenslauf", draft)];
    if let Some(mail) = message {
        if mail.subject.trim() != subject && mail.subject.trim() != "Bewerbung" {
            documents.push(("E-Mail-Betreff", &mail.subject));
        }
        documents.push(("E-Mail-Text", &mail.body));
    }
    let heading = format!("**{subject}**");
    for (document, text) in documents {
        let header = (document == "Anschreiben").then_some(heading.as_str());
        for line in document_lines(text, header) {
            // A previously neutral template remains valid when a contact is chosen later.
            if matches!(document, "Anschreiben" | "E-Mail-Text")
                && matches!(
                    line,
                    "Sehr geehrte Damen und Herren," | "Guten Tag," | "Guten Tag"
                )
            {
                continue;
            }
            if document == "E-Mail-Text"
                && (template.lines().any(|l| l.trim() == line)
                    || matches!(line, "Viele Grüße" | "Freundliche Grüße"))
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
                if quote.is_some() {
                    if document != "Lebenslauf" {
                        pieces.push((document, sentence, quote));
                    }
                    continue;
                }
                for claim in claims(sentence) {
                    let source = original.get(claim).copied();
                    if source.is_none() {
                        texts.push_str(claim);
                        texts.push('\n');
                    } else if document == "Lebenslauf" {
                        continue;
                    }
                    pieces.push((document, claim, source));
                }
            }
        }
    }
    if pieces.is_empty() {
        return result;
    }

    let job = e.job.text();
    let posting = Lines::new(&job);
    let cv = Lines::new(&p.cv);
    let experience = experience(&p.cv);
    let passages = cv::skill_passages(&p.cv, &p.confirmed);
    let known = passages.known;
    let requested = cv::sources(&job);
    let mut notes = HashMap::new();
    let skills = cv::skills(&texts);
    for term in terms(&texts) {
        if skills
            .iter()
            .chain(&passages.conflicting)
            .any(|s| s.eq_ignore_ascii_case(&term))
        {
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
    let gaps = missing_skills(&texts, &experience);
    for skill in skills {
        let quote = |sources: &[(String, String)]| {
            sources
                .iter()
                .find(|(name, _)| name == &skill)
                .filter(|(_, line)| !line.is_empty())
                .map(|(_, line)| format!(" „{line}“"))
                .unwrap_or_default()
        };
        if passages.conflicting.contains(&skill) {
            continue;
        }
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

    for name in &passages.conflicting {
        notes.insert(
            name.clone(),
            format!(
                "{name} · Widersprüchliche Angaben im Lebenslauf. Bestätige die Aussage nur, wenn sie aktuell stimmt. Sonst ändere den Text."
            ),
        );
    }
    let unchecked: HashSet<_> = result
        .missing
        .iter()
        .chain(&result.skills)
        .chain(&result.posting)
        .chain(&passages.conflicting)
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
        let skills = cv::skills(sentence);
        // Keep dictionary names in sentence order. Include custom skills
        // even when an undisputed word already supplied a different note.
        let custom = passages.conflicting.iter().filter(|name| {
            p.confirmed.contains(name)
                && !skills.contains(name)
                && cv::skill_source(sentence, name).is_some()
        });
        for term in terms(sentence)
            .into_iter()
            .chain(skills.iter().chain(custom).cloned())
        {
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
fn a_new_use_claim_checks_both_sides_of_a_contradiction_in_every_document() {
    let today = chrono::Local::now().date_naive();
    for (cv, name, claim) in [
        (
            "Keine Erfahrung mit Rust.\nIch arbeite mit Rust.",
            "Rust",
            "Ich nutze Rust.",
        ),
        (
            "Keine Erfahrung mit\n• SQL\n• K8s\n\nIch arbeite mit Kubernetes.",
            "Kubernetes",
            "Ich nutze Kubernetes.",
        ),
        (
            "Ich nutze SQL.\nIch nutze SQL nicht.",
            "SQL",
            "Ich kenne SQL.",
        ),
        (
            "Kein Korbflechten.\nSeit 2020 Korbflechten in der Werkstatt.",
            "Korbflechten",
            "Ich kenne Korbflechten.",
        ),
        (
            "Ich arbeite mit SQL.\nKein Korbflechten.\nSeit 2020 Korbflechten in der Werkstatt.",
            "Korbflechten",
            "Ich nutze SQL und Korbflechten.",
        ),
    ] {
        for confirmed in [vec![name.to_owned()], Vec::new()] {
            if name == "Korbflechten" && confirmed.is_empty() {
                continue;
            }
            let p = Profile {
                cv: cv.into(),
                confirmed,
                ..Default::default()
            };
            let mut e = Entry {
                letter: claim.into(),
                draft: claim.into(),
                mail_draft: Some(crate::model::MailDraft {
                    subject: claim.into(),
                    body: claim.into(),
                    to: String::new(),
                }),
                ..Default::default()
            };
            e.job.description = format!("{name} ist erforderlich.");
            let checked = evidence(&e, &p, today);
            for document in ["Anschreiben", "Lebenslauf", "E-Mail-Betreff", "E-Mail-Text"] {
                let s = checked
                    .statements
                    .iter()
                    .find(|s| s.document == document)
                    .unwrap();
                assert_eq!(
                    s.confirmations,
                    [(name.to_owned(), false)],
                    "{document}: {cv}, {claim}"
                );
                assert!(
                    s.notes
                        .iter()
                        .any(|n| n.contains(name) && n.to_lowercase().contains("widersprüch")),
                    "{document}: {:?}",
                    s.notes
                );
                assert!(
                    !s.notes
                        .iter()
                        .any(|n| n.contains(name) && n.contains("Nur in der Anzeige"))
                );
            }
            assert!(
                !checked
                    .posting
                    .iter()
                    .chain(&checked.skills)
                    .chain(&checked.missing)
                    .any(|s| s == name)
            );
            let questions = super::questions(&e.job, cv, &p.confirmed).join("\n");
            assert!(
                questions.contains(&format!("Welche Angabe zu {name} gilt aktuell?")),
                "{questions}"
            );
            assert!(!questions.contains("zeigt deine Erfahrung"), "{questions}");
            e.draft = cv.into();
            e.letter = cv.into();
            let mail = e.mail_draft.as_mut().unwrap();
            mail.subject = cv.lines().last().unwrap().into();
            mail.body = cv.into();
            let original = evidence(&e, &p, today);
            assert!(
                original
                    .statements
                    .iter()
                    .all(|s| s.confirmations.is_empty()),
                "{cv}"
            );
        }
    }
}

#[test]
fn someone_elses_lack_of_practice_does_not_invalidate_my_custom_skill() {
    let confirmed = vec!["Korbflechten".into()];
    for other in [
        "Meine Kollegen haben keine Erfahrung mit Korbflechten.",
        "Leistungen des Dienstleisters:\n• Keine Erfahrung mit Korbflechten",
    ] {
        let cv = format!("{other}\n\nSeit Mai übe ich Korbflechten aus.");
        let p = Profile {
            cv: cv.clone(),
            confirmed: confirmed.clone(),
            ..Default::default()
        };
        let mut e = Entry {
            letter: "Ich kenne Korbflechten.".into(),
            ..Default::default()
        };
        e.job.description = "Korbflechten ist erforderlich.".into();
        let checked = evidence(&e, &p, chrono::Local::now().date_naive());
        let statement = &checked.statements[0];
        assert!(statement.confirmations.is_empty(), "{cv}");
        assert!(
            statement
                .notes
                .iter()
                .any(|note| note.contains("Seit Mai übe ich Korbflechten aus")),
            "{cv}"
        );
        let interview = super::questions(&e.job, &cv, &confirmed).join("\n");
        assert!(
            !interview.contains("widersprüchlich") && interview.contains("Seit Mai übe ich"),
            "{interview}"
        );
    }
}

#[test]
fn a_conflicting_skill_and_a_new_one_need_two_distinct_checks() {
    let p = Profile {
        cv: "Ich arbeite mit Rust.\nKeine Erfahrung mit Rust.".into(),
        ..Default::default()
    };
    let e = Entry {
        letter: "Ich nutze Rust und Kafka.".into(),
        ..Default::default()
    };
    let checked = evidence(&e, &p, chrono::Local::now().date_naive());
    assert_eq!(
        checked.statements[0].confirmations,
        [("Rust".into(), false), ("Kafka".into(), false)]
    );
}

#[test]
fn a_wrapped_denial_is_a_quote_only_with_its_context() {
    let today = chrono::Local::now().date_naive();
    for (cv, fragment) in [
        ("Keine Erfahrung mit\nRust", "Rust"),
        ("- Keine Erfahrung mit\r\n  Docker", "Docker"),
        ("Python\nbeherrsche ich nicht.", "Python"),
        ("Kein\nMaster", "Master"),
        ("Master\nnicht abgeschlossen", "Master"),
        ("Noch nie mit Rust oder\nDocker", "Docker"),
        (
            "Ich habe noch nie mit\nDocker gearbeitet.",
            "Docker gearbeitet.",
        ),
    ] {
        let p = Profile {
            cv: cv.into(),
            ..Default::default()
        };
        let mut e = Entry {
            draft: cv.into(),
            letter: cv.into(),
            ..Default::default()
        };
        let copy = evidence(&e, &p, today);
        assert!(
            copy.statements.iter().all(|s| s.confirmations.is_empty()),
            "{cv}"
        );
        e.draft = fragment.into();
        e.letter = fragment.into();
        let changed = evidence(&e, &p, today);
        assert_eq!(changed.statements.len(), 2, "{cv}");
        for statement in changed.statements {
            assert!(!statement.confirmations.is_empty(), "{cv}");
            assert!(
                statement.notes.iter().all(|n| !n.contains("Lebenslauf")),
                "{cv}"
            );
        }
    }
}

#[test]
fn never_using_a_skill_cannot_confirm_it_or_hide_neighboring_quotes() {
    let today = chrono::Local::now().date_naive();
    let p = Profile {
        cv: "Python\nKeine Kenntnisse\nin Rust\nIch habe noch nie mit Docker gearbeitet.\nMaster"
            .into(),
        ..Default::default()
    };
    let e = Entry {
        draft: "Python\nMaster".into(),
        letter: "Ich nutze Docker.".into(),
        ..Default::default()
    };
    let review = evidence(&e, &p, today);
    assert_eq!(review.statements.len(), 1);
    assert_eq!(
        review.statements[0].confirmations,
        [("Docker".into(), false)]
    );
}

#[test]
fn independent_claims_require_separate_checks_even_without_keywords() {
    let today = chrono::Local::now().date_naive();
    for text in [
        "Ich habe einen Master und spreche fließend Japanisch.",
        "Ich spreche fließend Japanisch und habe einen Master.",
        "Ich habe einen Master, ich spreche Japanisch.",
        "Ich spiele Klavier und spreche Japanisch.",
        "Ich habe einen Master; ich spreche Japanisch.",
        "I have a Master and speak Japanese fluently.",
    ] {
        let e = Entry {
            letter: text.into(),
            ..Default::default()
        };
        let mut p = Profile {
            cv: "Alex".into(),
            ..Default::default()
        };
        let review = evidence(&e, &p, today);
        assert_eq!(review.statements.len(), 2, "{text}");
        for s in &review.statements {
            assert_eq!(s.confirmations.len(), 1, "{text}");
            assert!(!s.confirmations[0].1);
            assert_eq!(s.confirmations[0].0 == "Master", s.text.contains("Master"));
        }
        p.cv = text.into();
        let copy = evidence(&e, &p, today);
        assert!(
            copy.statements.iter().all(|s| s.confirmations.is_empty()),
            "{text}"
        );
    }
}

#[test]
fn a_new_clause_beside_a_quote_is_checked_in_each_document() {
    let p = Profile {
        cv: "Ich habe einen Master\nRust und SQL".into(),
        ..Default::default()
    };
    let text = "Ich habe einen Master und spreche fließend Japanisch.";
    let e = Entry {
        draft: text.into(),
        letter: "Ich nutze Rust und kenne SQL.".into(),
        mail_draft: Some(crate::model::MailDraft {
            to: String::new(),
            subject: text.into(),
            body: text.into(),
        }),
        ..Default::default()
    };
    let review = evidence(&e, &p, chrono::Local::now().date_naive());
    let mut pending = Vec::new();
    for s in &review.statements {
        if !s.confirmations.is_empty() {
            pending.push(s.document);
            assert_eq!(s.text, "spreche fließend Japanisch.");
            assert_eq!(s.confirmations.len(), 1);
        }
    }
    assert_eq!(pending, ["Lebenslauf", "E-Mail-Betreff", "E-Mail-Text"]);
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

#[test]
fn a_negated_bullet_is_only_confirmed_with_its_original_denial() {
    let today = chrono::Local::now().date_naive();
    for cv in [
        "Keine Erfahrung mit:\n• Docker\n• SQL\nKenntnisse\nRust",
        "Keine Erfahrung mit\nDocker.\n• SQL.\nKenntnisse\nRust",
    ] {
        let p = Profile {
            cv: cv.to_owned(),
            ..Default::default()
        };
        let mut e = Entry {
            draft: cv.to_owned(),
            ..Default::default()
        };
        assert!(evidence(&e, &p, today).statements.is_empty());
        e.draft = "Rust".into();
        assert!(evidence(&e, &p, today).statements.is_empty());
        for claim in ["SQL", "• SQL", "• SQL.", "Ich nutze SQL."] {
            e.draft = claim.into();
            let checked = evidence(&e, &p, today);
            assert!(
                checked
                    .statements
                    .iter()
                    .any(|s| !s.confirmations.is_empty()),
                "{cv}: {claim}"
            );
        }
    }
}

#[test]
fn literal_resume_is_accepted_but_a_goal_or_denial_is_not_a_skill_claim() {
    let today = chrono::Local::now().date_naive();
    for (cv, changed) in [
        ("Ich möchte Rust lernen.", "Ich nutze Rust."),
        ("Ich hätte gern Erfahrung mit Rust.", "Ich nutze Rust."),
        ("Ich erhoffe mir:\n• Erfahrung mit Rust.", "Ich nutze Rust."),
        ("Ich nutze Java-Script.", "Ich nutze Java."),
        (
            "Ich habe mich für die Entwicklung mit Rust beworben.",
            "Ich nutze Rust.",
        ),
        ("Ich möchte Rust lernen.", "Ich arbeite mit Rust."),
        ("Keine Erfahrung mit z. B. Rust.", "Rust."),
        ("Unser Dienstleister nutzt Rust.", "Ich nutze Rust."),
    ] {
        let profile = Profile {
            cv: cv.into(),
            ..Default::default()
        };
        let mut entry = Entry {
            draft: cv.into(),
            letter: cv.into(),
            ..Default::default()
        };
        let unchanged = evidence(&entry, &profile, today);
        assert!(
            unchanged
                .statements
                .iter()
                .all(|s| s.confirmations.is_empty()),
            "{cv}"
        );
        entry.draft = changed.into();
        entry.letter = changed.into();
        let review = evidence(&entry, &profile, today);
        for document in ["Lebenslauf", "Anschreiben"] {
            assert!(
                review.statements.iter().any(|s| {
                    s.document == document && s.confirmations.iter().any(|(_, checked)| !*checked)
                }),
                "{document}: {cv} -> {changed}"
            );
        }
    }
}

#[test]
fn a_new_claim_checks_both_the_original_qualifier_and_other_valid_sources() {
    let today = chrono::Local::now().date_naive();
    for (cv, needs_check) in [
        ("Ich möchte\nmit Rust arbeiten.", true),
        ("Meine Lernziele:\n• Rust\n• SQL", true),
        ("Künftig will ich mit Rust arbeiten.", true),
        ("Ich habe mich für die Entwicklung mit Rust beworben.", true),
        (
            "Ich bewarb mich um eine Stelle in der Rust-Entwicklung.",
            true,
        ),
        (
            "Ich habe mich für eine Stelle im Vertrieb beworben. Ich arbeite mit Rust.",
            false,
        ),
        ("Ich habe mit Rust Bewerbungen ausgewertet.", false),
        ("Unsere Lieferanten arbeiten mit Rust.", true),
        ("Ich möchte Go lernen.\nIch arbeite mit Rust.", false),
        (
            "Ich möchte mit Rust arbeiten.\nIch nutze Rust im Praktikum.",
            false,
        ),
        ("Rust und SQL", false),
        ("Erfahrung mit Rust.", false),
    ] {
        let p = Profile {
            cv: cv.into(),
            ..Default::default()
        };
        let e = Entry {
            draft: "Ich nutze Rust.".into(),
            ..Default::default()
        };
        let result = evidence(&e, &p, today);
        assert_eq!(
            result
                .statements
                .iter()
                .any(|s| !s.confirmations.is_empty()),
            needs_check,
            "{cv}"
        );
    }
}

#[test]
fn interview_and_mail_do_not_promote_a_learning_goal_or_supplier_skill() {
    let today = chrono::Local::now().date_naive();
    for cv in [
        "Meine Lernziele:\n• Rust\n• SQL",
        "Ich möchte Rust lernen.",
        "Unsere Lieferanten arbeiten mit Rust.",
        "Keine Erfahrung mit z. B. Rust.",
    ] {
        let p = Profile {
            cv: cv.into(),
            ..Default::default()
        };
        let e = Entry {
            job: crate::model::Job {
                description: "Erfahrung mit Rust ist erforderlich.".into(),
                ..Default::default()
            },
            mail_draft: Some(crate::model::MailDraft {
                to: String::new(),
                subject: "Bewerbung".into(),
                body: "Ich nutze Rust.".into(),
            }),
            ..Default::default()
        };
        let questions = super::questions(&e.job, &p.cv, &[]).join("\n");
        assert!(
            questions.contains("Eigene Erfahrung ist nicht belegt"),
            "{questions}"
        );
        let result = evidence(&e, &p, today);
        assert!(
            result
                .statements
                .iter()
                .any(|s| s.document == "E-Mail-Text" && !s.confirmations.is_empty()),
            "{cv}"
        );
    }
}

#[test]
fn the_generated_subject_does_not_change_the_evidence_on_the_next_line() {
    let today = chrono::Local::now().date_naive();
    let mut entry = Entry::default();
    entry.job.title = "Fachkraft ohne Nachtschicht [m/w/d]".into();
    let heading = format!("**{}**", crate::documents::subject(&entry));
    let profile = Profile {
        cv: "Englisch [C1]".into(),
        ..Default::default()
    };
    entry.letter = format!("{heading}\n{}", profile.cv);
    let known = evidence(&entry, &profile, today);
    assert!(known.open.is_empty());
    assert_eq!(known.statements.len(), 1);
    assert!(known.statements[0].confirmations.is_empty());
    entry.letter = format!("{heading}\nIch nutze Rust.");
    assert!(
        evidence(&entry, &profile, today)
            .statements
            .iter()
            .any(|s| !s.confirmations.is_empty())
    );
    entry.letter = format!("{heading} [eigener Zusatz]\n{}", profile.cv);
    assert!(
        evidence(&entry, &profile, today)
            .open
            .iter()
            .any(|x| x == "[eigener Zusatz]")
    );
}

#[test]
fn reading_or_recruiting_cannot_confirm_a_new_statement_of_own_experience() {
    let today = chrono::Local::now().date_naive();
    for (cv, skill, assertion) in [
        (
            "Ich habe Entwickler mit Rust-Erfahrung eingestellt.",
            "Rust",
            "Ich nutze Rust.",
        ),
        (
            "Ich habe über die Entwicklung mit Rust gelesen.",
            "Rust",
            "Ich nutze Rust.",
        ),
        ("Ich habe über\nRust gelesen.", "Rust", "Ich nutze Rust."),
        (
            "Ich habe Entwickler mit\r\nRust-Erfahrung eingestellt.",
            "Rust",
            "Ich nutze Rust.",
        ),
        (
            "Ich habe dokumentiert, wie der Ausbilder mit SQL arbeitet.",
            "SQL",
            "Ich nutze SQL.",
        ),
        (
            "Ich habe die SQL-Kenntnisse der Bewerber geprüft.",
            "SQL",
            "Ich kenne SQL.",
        ),
        (
            "Ich habe Dolmetscher für Polnisch vermittelt.",
            "Polnisch",
            "Kenntnisse in Polnisch.",
        ),
        (
            "Ich habe Stellen mit Personalverantwortung analysiert.",
            "Personalführung",
            "Kenntnisse in Personalführung.",
        ),
        (
            "Ich habe Stellenanzeigen für Python-Entwickler verfasst.",
            "Python",
            "Ich kenne Python.",
        ),
    ] {
        let p = Profile {
            cv: cv.into(),
            ..Default::default()
        };
        let mut e = Entry {
            draft: assertion.into(),
            letter: assertion.into(),
            mail_draft: Some(crate::model::MailDraft {
                to: String::new(),
                subject: "Bewerbung".into(),
                body: assertion.into(),
            }),
            ..Default::default()
        };
        e.job.description = format!("{skill} ist erforderlich.");
        let result = evidence(&e, &p, today);
        for kind in ["Lebenslauf", "Anschreiben", "E-Mail-Text"] {
            assert!(
                result.statements.iter().any(|s| s.document == kind
                    && s.text == assertion
                    && s.confirmations.iter().any(|(_, checked)| !*checked)),
                "{kind}: {cv} -> {assertion}"
            );
        }
        let interview = super::questions(&e.job, &p.cv, &[]).join("\n");
        assert!(
            interview.contains("Eigene Erfahrung ist nicht belegt"),
            "{cv} -> {interview}"
        );
        e.draft = cv.into();
        e.letter = cv.into();
        e.mail_draft.as_mut().unwrap().body = cv.into();
        let copy = evidence(&e, &p, today);
        assert!(
            copy.statements.iter().all(|s| s.confirmations.is_empty()),
            "{cv}"
        );
    }
}

#[test]
fn independent_work_before_a_recruiting_clause_still_counts_for_the_right_skill() {
    let today = chrono::Local::now().date_naive();
    let cv = "Ich habe mit Rust gearbeitet und Entwickler mit SQL-Erfahrung eingestellt.";
    let p = Profile {
        cv: cv.into(),
        ..Default::default()
    };
    let e = Entry {
        draft: "Ich nutze SQL.\nIch nutze Rust.".into(),
        ..Default::default()
    };
    let result = evidence(&e, &p, today);
    let skill = |text| result.statements.iter().find(|s| s.text == text).unwrap();
    assert!(!skill("Ich nutze SQL.").confirmations.is_empty());
    assert!(skill("Ich nutze Rust.").confirmations.is_empty());
    assert!(
        skill("Ich nutze Rust.")
            .notes
            .iter()
            .any(|s| s.contains("Ich habe mit Rust gearbeitet"))
    );
    for own in [
        "Ich habe mit Rust Bewerbungen ausgewertet.",
        "Ich bin Entwickler mit Rust-Erfahrung.",
        "Ich arbeite mit Rust. Ich habe über die Entwicklung mit Rust gelesen.",
        "Ich habe mit Rust Interviews ausgewertet.",
    ] {
        let p = Profile {
            cv: own.into(),
            ..Default::default()
        };
        let result = evidence(&e, &p, today);
        assert!(
            result
                .statements
                .iter()
                .any(|s| s.text == "Ich nutze Rust." && s.confirmations.is_empty()),
            "{own}"
        );
    }
}

#[test]
fn shared_word_stems_and_lists_in_recruiting_are_not_the_authors_skills() {
    let today = chrono::Local::now().date_naive();
    for cv in [
        "Ich habe Rust- und Java-Entwickler eingestellt.",
        "Ich habe die Rust- und SQL-Kenntnisse der Kandidaten bewertet.",
        "Ich suche Bewerber mit folgenden Kenntnissen:\n• SQL\n• Rust",
        "Ich habe in den Unterlagen der Bewerber gelesen:\n• SQL\n• Rust",
        "Ich suche für folgende Stellen:\n• Erfahrung mit Rust\n• SQL",
    ] {
        let p = Profile {
            cv: cv.into(),
            ..Default::default()
        };
        let mut e = Entry {
            draft: "Ich nutze Rust.".into(),
            ..Default::default()
        };
        let result = evidence(&e, &p, today);
        assert!(
            result
                .statements
                .iter()
                .any(|s| !s.confirmations.is_empty()),
            "{cv}"
        );
        e.draft = cv.into();
        assert!(
            evidence(&e, &p, today)
                .statements
                .iter()
                .all(|s| s.confirmations.is_empty())
        );
    }
}

#[test]
fn supplier_bullets_cannot_confirm_new_personal_claims_in_a_document() {
    let today = chrono::Local::now().date_naive();
    for heading in [
        "## Leistungen des externen Dienstleisters\n",
        "Leistungen des externen Dienstleisters:\n",
        "Leistungen des externen Dienstleisters:",
        "Aufgaben der Kollegin:",
        "Lernziele",
    ] {
        let cv = format!(
            "Ich koordinierte die Migration.\n\n{heading}\n• Wartung der Server\n  am Wochenende.\n• Betrieb von Kubernetes"
        );
        let p = Profile {
            cv: cv.clone(),
            ..Default::default()
        };
        let mut e = Entry {
            draft: "Ich nutze Kubernetes.".into(),
            letter: "Ich nutze Kubernetes.".into(),
            ..Default::default()
        };
        e.job.description = "Erfahrung mit Kubernetes ist erforderlich.".into();
        let result = evidence(&e, &p, today);
        for kind in ["Lebenslauf", "Anschreiben"] {
            assert!(
                result.statements.iter().any(|s| s.document == kind
                    && s.text == "Ich nutze Kubernetes."
                    && s.confirmations.iter().any(|(_, confirmed)| !*confirmed)),
                "{kind} {heading}"
            );
        }
        let interview = super::questions(&e.job, &p.cv, &[]).join("\n");
        assert!(
            interview.contains("Eigene Erfahrung ist nicht belegt"),
            "{heading} {interview}"
        );
        let own = Profile {
            cv: format!("{cv}\n\nBerufserfahrung\nIch nutze Kubernetes täglich."),
            ..Default::default()
        };
        assert!(
            evidence(&e, &own, today)
                .statements
                .iter()
                .all(|s| s.confirmations.is_empty()),
            "{heading}"
        );
        e.draft = cv.clone();
        e.letter = cv;
        assert!(
            evidence(&e, &p, today)
                .statements
                .iter()
                .all(|s| s.confirmations.is_empty()),
            "{heading}"
        );
    }
}
