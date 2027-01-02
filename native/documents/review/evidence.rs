//! Keep a literal source beside each statement. A shared word is a lead, never proof of a sentence.

use super::{Entry, OPEN, Profile, Regex, cv, missing_skills, pattern, terms, words};
use chrono::NaiveDate;
use std::{
    collections::{HashMap, HashSet},
    ops::Range,
    sync::LazyLock,
};

mod facts;
pub use facts::CvFacts;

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
    fn new(lines: impl Iterator<Item = &'a str>) -> Self {
        Self(
            lines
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
        .flat_map(move |sentence| {
            if cv::third_party_only(sentence) {
                record_other(sentence);
                return Vec::new();
            }
            if denied_group(sentence) {
                return Vec::new();
            }
            // Keep every part separate. The recruiting clause between them
            // must not become evidence.
            let mut parts = cv::own_work_after_recruiting(sentence);
            parts.insert(0, cv::personal_skill_context(sentence));
            parts.retain(|part| !part.is_empty());
            parts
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

fn address(line: &str) -> usize {
    line.as_ptr().addr()
}

fn period(line: &str) -> bool {
    static PERIOD: LazyLock<Regex> = LazyLock::new(|| {
        pattern(concat!(
            r"(?i)\b(?:19|20)\d\d\s*(?:-|–|—|bis|to|until)\s*(?:\p{L}+\.?\s+|(?:\d{1,2}[./]\s*){1,2})?",
            r"(?:(?:19|20)\d\d|heute|jetzt|aktuell|dato|laufend|present|today|now)\b",
            r"|\b(?:seit|since)\s+(?:\p{L}+\.?\s+|(?:\d{1,2}[./]\s*){1,2})?(?:19|20)\d\d\b",
            r"|^(?:(?:jan|feb|mär|mar|apr|mai|may|jun|jul|aug|sep|okt|oct|nov|dez|dec)\p{L}*\.?\s+|(?:\d{1,2}[./]\s*){1,2})?(?:19|20)\d\d$"
        ))
    });
    PERIOD.is_match(line)
}

/// Lines beside each other that name an employer, a period or a role. Blank
/// lines, section titles and duties end a group. Duties stay out of it.
fn entry_heads(text: &str) -> Vec<Vec<(&str, &str)>> {
    static SECTION: LazyLock<Regex> = LazyLock::new(|| {
        pattern(
            r"(?i)^(?:berufs\w*|(?:beruflich|praktisch)e[rns]? \p{L}+|stationen|werdegang|(?:schul|aus|weiter|fort)?bildung\w*|(?:work |professional )?experience|employment(?: history)?|education)$",
        )
    });
    let mut groups = vec![Vec::new()];
    let mut item: Option<&str> = None;
    for raw in text.split_inclusive('\n') {
        let line = raw.trim();
        // Markup may change between the CV and a draft, the words may not.
        let name = line.trim_matches(['#', '*', ' ']);
        let duty =
            cv::bullet(line).is_some() || item.is_some_and(|prev| cv::continues_item(prev, raw));
        let section = matches!(cv::blocks(name)[..], [ref b] if matches!(b.style, cv::Style::Heading(_)))
            || SECTION.is_match(name.trim_end_matches(':'));
        if name.is_empty() || section || line.starts_with('#') || !duty && item.is_some() {
            groups.push(Vec::new());
        }
        item = duty.then_some(raw);
        let prose = name.ends_with(['.', '!', '?', ',', ':']) || name.chars().count() > 100;
        if !(name.is_empty() || section || duty || prose) {
            groups.last_mut().expect("one group").push((line, name));
        }
    }
    groups.retain(|group| !group.is_empty());
    groups
}

/// Employer, period and role belong together only as they do in the CV.
/// Compare whole entries, so leaving out or moving one is no new claim.
struct Stations<'a> {
    entries: Vec<Vec<&'a str>>,
    /// The original order, for an unchanged copy of an unusual layout.
    original: Vec<&'a str>,
}

impl<'a> Stations<'a> {
    fn new(cv: &'a str) -> Self {
        let mut entries = Vec::new();
        let mut original = Vec::new();
        for group in entry_heads(cv) {
            let names: Vec<_> = group.iter().map(|(_, name)| *name).collect();
            original.extend(&names);
            match names.iter().filter(|name| period(name)).count() {
                0 => (),
                1 => entries.push(names),
                // Several periods without a gap are clear only if each entry
                // starts with its own. Otherwise do not guess.
                _ if period(names[0]) => {
                    for name in names {
                        if period(name) {
                            entries.push(Vec::new());
                        }
                        entries.last_mut().expect("starts with a period").push(name);
                    }
                }
                _ => (),
            }
        }
        Self { entries, original }
    }

    /// Period, or the position among the other lines of its entry.
    fn part(&self, entry: usize, name: &str) -> Option<usize> {
        if period(name) {
            return None;
        }
        self.entries[entry]
            .iter()
            .filter(|other| !period(other))
            .position(|other| *other == name)
    }

    /// Groups of lines from different entries, with an explanation.
    fn mixed<'t>(&self, text: &'t str) -> Vec<(Vec<&'t str>, String)> {
        let mut found = Vec::new();
        if self.entries.len() < 2 {
            return found;
        }
        for group in entry_heads(text) {
            let mut lines: Vec<(&str, &str)> = Vec::new();
            let mut parts = Vec::new();
            let mut common: Vec<usize> = Vec::new();
            let mut sources: Vec<usize> = Vec::new();
            for (line, name) in group {
                let known: Vec<_> = (0..self.entries.len())
                    .filter(|i| self.entries[*i].contains(&name))
                    .collect();
                if known.is_empty() {
                    continue;
                }
                let mut shared: Vec<_> = common
                    .iter()
                    .copied()
                    .filter(|i| known.contains(i))
                    .collect();
                let part = self.part(*shared.first().unwrap_or(&known[0]), name);
                // A second employer, period or role begins the next entry.
                if parts.contains(&part) {
                    self.report(&lines, &sources, &mut found);
                    lines.clear();
                    parts.clear();
                    sources.clear();
                    shared.clear();
                }
                if lines.is_empty() {
                    common = known;
                    sources.push(common[0]);
                } else if shared.is_empty() {
                    if !sources.iter().any(|i| known.contains(i)) {
                        sources.push(known[0]);
                    }
                } else {
                    common = shared;
                    sources[0] = common[0];
                }
                parts.push(part);
                lines.push((line, name));
            }
            self.report(&lines, &sources, &mut found);
        }
        found
    }

    fn report<'t>(
        &self,
        lines: &[(&'t str, &'t str)],
        sources: &[usize],
        found: &mut Vec<(Vec<&'t str>, String)>,
    ) {
        let copied = || {
            self.original
                .windows(lines.len())
                .any(|part| part.iter().eq(lines.iter().map(|(_, name)| name)))
        };
        if sources.len() < 2 || copied() {
            return;
        }
        let entries: Vec<_> = sources
            .iter()
            .map(|i| format!("„{}“", self.entries[*i].join(" · ")))
            .collect();
        found.push((
            lines.iter().map(|(line, _)| *line).collect(),
            tr_format!("Your resume lists these details under different positions: {}. Confirm only if the grouping is correct.", "Diese Angaben stehen im Lebenslauf in verschiedenen Stationen: {}. Bestätige die Zuordnung nur, wenn sie stimmt.",
                entries.join(" und ")
            ),
        ));
    }
}

/// Words that limit a skill: a basic level, a course or an earlier time.
/// Teaching a course or introducing a system is work, not a limitation.
fn limited(sentence: &str, skill: &str) -> bool {
    static BASIC: LazyLock<Regex> = LazyLock::new(|| {
        pattern(concat!(
            r"(?i)\b(?:(?:grund|basis|schul)-?(?:kenntnis\w*|wissen|fertigkeit\w*|verständnis)|grundlagen|grundlegend\w*|",
            r"anfänger\w*|einsteiger\w*|(?:einstieg|einführung) in|ansatzweise|kaum|vereinzelt|rudimentär\w*|",
            r"(?:erste[nrs]?|gering\w*|wenig\w*|begrenzt\w*|eingeschränkt\w*|einfache\w*|theoretisch\w*|etwas|limited|little|some) ",
            r"(?:\p{L}+ )?(?:kenntnis\w*|erfahrung\w*|einblick\w*|wissen|schritte\w*|experience|knowledge|skills|exposure)|",
            r"beginner\w*|basics|basic (?:\p{L}+ )?(?:skills|knowledge|understanding|experience)|novice|elementary|introduction to)\b"
        ))
    });
    static COURSE: LazyLock<Regex> = LazyLock::new(|| {
        pattern(
            r"(?i)\b(?:\p{L}*kurse?s?|\p{L}*schulung(?:en)?|seminare?|workshops?|lehrgang|lehrgänge|weiterbildung(?:en)?|fortbildung(?:en)?|webinare?|courses?|bootcamp)\b",
        )
    });
    static TEACHING: LazyLock<Regex> = LazyLock::new(|| {
        pattern(
            r"(?i)\b(?:halte|hielt|gehalten|gebe|gab|gegeben|leite\w*|geleitet|führe|durchgeführt|durchführung|konzept\w*|konzipier\w*|entwickel\w*|erstell\w*|organisier\w*|unterricht\w*|dozent\w*|trainer\w*|referent\w*|taught|teach\w*|gave|led|delivered)\b",
        )
    });
    static EARLIER: LazyLock<Regex> = LazyLock::new(|| {
        pattern(
            r"(?i)\b(?:früher\w*|ehemals|damals|vormals|in der vergangenheit|formerly|previously|in the past)\b",
        )
    });
    static STILL: LazyLock<Regex> = LazyLock::new(|| {
        pattern(
            r"(?i)\b(?:heute|aktuell|derzeit|weiterhin|immer noch|noch immer|still|today|currently)\b",
        )
    });
    static DONE: LazyLock<Regex> = LazyLock::new(|| {
        pattern(r"(?i)\b(?:habe|hatte|war|genutzt|gearbeitet|eingesetzt|verwendet|used|worked)\b")
    });
    // A level of its own ends the reach of "Grundkenntnisse in ...".
    static OWN_LEVEL: LazyLock<Regex> = LazyLock::new(|| {
        pattern(
            r"(?i)\b(?:sehr|gut\w*|fundiert\w*|vertieft\w*|umfassend\w*|umfangreich\w*|langjährig\w*|mehrjährig\w*|fortgeschritten\w*|expert\w*|sicher\w*|kenntnisse|erfahrung\w*|nutze|arbeite\w*|entwickle\w*|advanced|proficient|good|strong|excellent|experience)\b",
        )
    });
    static JOIN: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)[,;]|\b(?:und|sowie|and)\b|&"));
    let earlier = !STILL.is_match(sentence);
    // "Ich habe Rust und SQL früher genutzt" covers the whole sentence.
    if earlier && EARLIER.is_match(sentence) && DONE.is_match(sentence) {
        return true;
    }
    let attended = !TEACHING.is_match(sentence);
    let (mut start, mut carried, mut named) = (0, false, false);
    let stops = JOIN
        .find_iter(sentence)
        .map(|m| (m.start(), m.end()))
        // "Rust (Beruf und Studium, Grundkenntnisse)" is one item.
        .filter(|(at, _)| {
            sentence[..*at].matches('(').count() <= sentence[..*at].matches(')').count()
        })
        .chain(std::iter::once((sentence.len(), sentence.len())));
    for (stop, next) in stops {
        let item = &sentence[start..stop];
        start = next;
        let level = BASIC
            .find(item)
            .or_else(|| COURSE.find(item).filter(|_| attended))
            .or_else(|| EARLIER.find(item).filter(|_| earlier));
        let first = cv::skills(item)
            .iter()
            .filter_map(|s| item.to_lowercase().find(&s.to_lowercase()))
            .min();
        let mentioned = names(item, skill);
        if mentioned && level.is_none() && (!carried || OWN_LEVEL.is_match(item)) {
            return false;
        }
        named |= mentioned;
        // Only a level in front of the first skill also covers the next ones.
        if let Some(level) = level {
            // In "Go-Kurs, Rust" the course ends with its own item.
            carried = first.map_or(!item[level.end()..].trim().is_empty(), |at| {
                level.start() < at
            });
        } else if OWN_LEVEL.is_match(item) {
            carried = false;
        }
    }
    named
}

fn names(text: &str, skill: &str) -> bool {
    cv::skills(text).iter().any(|s| s == skill) || cv::skill_source(text, skill).is_some()
}

/// Skills whose every personal source in the CV carries a limitation, with
/// the first of these lines. One plain source is enough to say "Ich nutze".
fn limited_skills<'a>(
    cv: &str,
    statements: impl Fn(&str) -> Vec<&'a str>,
    wanted: &[&String],
) -> HashMap<String, String> {
    let mut found = HashMap::new();
    let under_heading = cv::qualified_items(cv, |line| {
        let title = line.trim_matches(['#', '*', ' ']);
        (title.ends_with(':') || line.starts_with('#'))
            && cv::skills(title).is_empty()
            && limited(&format!("{title} Rust"), "Rust")
    });
    for &skill in wanted {
        let mut first = None;
        let mut plain = false;
        // "Excel statt SAP" is no plain source for SAP. The same applies to
        // a word entered by hand that is not in the dictionary.
        let documents = |s: &&str| {
            names(s, skill)
                && if cv::skills(s).contains(skill) {
                    let start = address(s) - address(cv);
                    cv::own_skill_in(cv, start..start + s.len(), skill)
                } else {
                    !cv::skill_passages(s, std::slice::from_ref(skill))
                        .mentioned
                        .contains(skill)
                }
        };
        for sentence in statements(skill).into_iter().filter(documents) {
            if limited(sentence, skill) || under_heading(address(sentence) - address(cv)) {
                first.get_or_insert(sentence);
            } else {
                plain = true;
                break;
            }
        }
        if let (false, Some(line)) = (plain, first) {
            found.insert(skill.clone(), line.to_owned());
        }
    }
    found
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

#[cfg(test)]
pub fn evidence(e: &Entry, p: &Profile, today: NaiveDate) -> Evidence {
    evidence_for(e, p, today, &e.draft, e.mail_draft.as_ref(), &mut None)
}

/// Review only the text selected for this output. Keep the actual addressee
/// for validating the cover letter even when the message is set aside.
pub fn evidence_for(
    e: &Entry,
    p: &Profile,
    today: NaiveDate,
    draft: &str,
    message: Option<&crate::model::MailDraft>,
    facts: &mut Option<CvFacts>,
) -> Evidence {
    let facts = CvFacts::of(facts, &p.cv, &p.confirmed);
    // Sender, recipient, subject and salutation are correspondence, not personal claims.
    // Exempt only entire lines of the generated frame, never words inside a new sentence.
    let frame = crate::documents::letter(&p.contact, e, today);
    let frame = frame.lines().map(str::trim).collect::<Vec<_>>();
    let mut result = Evidence::default();
    // An exact copy, including a negative statement, is the applicant's own
    // account. Never turn its individual words into new claims. The letter
    // still gets a quotation so the reader can see the source at a glance.
    let mut original = HashMap::new();
    for line in facts.lines() {
        original.insert(line, line);
        for sentence in sentences(cv::bullet(line).unwrap_or(line)) {
            original.insert(sentence, line);
        }
    }
    let stations = Stations::new(&p.cv);
    let mut mixed = Vec::new();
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
        let mut moved = HashSet::new();
        let mut explained = HashMap::new();
        for (lines, note) in stations.mixed(text) {
            moved.extend(lines.iter().map(|line| address(line)));
            explained.insert(address(lines[0]), (lines.join("\n"), note));
        }
        for line in document_lines(text, header) {
            // Each line is literal, but together they make a new claim.
            if moved.contains(&address(line)) {
                if let Some((text, note)) = explained.remove(&address(line)) {
                    let statement = Statement {
                        document,
                        text,
                        notes: vec![note],
                        confirmations: vec![(
                            tr!("How these details are grouped", "Zuordnung dieser Angaben").into(),
                            false,
                        )],
                    };
                    mixed.push((pieces.len(), statement));
                }
                continue;
            }
            // A previously neutral template remains valid when a contact is chosen later.
            if matches!(document, "Anschreiben" | "E-Mail-Text")
                && matches!(
                    line,
                    "Sehr geehrte Damen und Herren,"
                        | "Guten Tag,"
                        | "Guten Tag"
                        | "Dear Hiring Team,"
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
        result.statements.extend(mixed.into_iter().map(|(_, s)| s));
        return result;
    }

    let job = e.job.text();
    let posting = Lines::new(review_lines(&job));
    let cv = Lines::new(facts.lines());
    let passages = facts.passages();
    let known = &passages.known;
    let restricted = facts.limited_skills(&texts);
    let restriction = |skill: &str| {
        restricted.get(skill).map(|line| {
            tr_format!("{skill} · Your resume qualifies this claim: “{line}”. Confirm only if true without that qualification.", "{skill} · Im Lebenslauf nur eingeschränkt angegeben „{line}“. Bestätige die Aussage nur, wenn sie ohne diese Einschränkung stimmt."
            )
        })
    };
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
            tr_format!(
                "{term} · Resume excerpt “{line}”",
                "{term} · Fundstelle im Lebenslauf „{line}“"
            )
        } else if let Some(line) = posting.passage(&term) {
            result.posting.push(term.clone());
            tr_format!(
                "{term} · Only in listing “{line}”",
                "{term} · Nur in der Anzeige „{line}“"
            )
        } else {
            result.missing.push(term.clone());
            tr_format!("{term} · No evidence found", "{term} · Kein Beleg gefunden")
        };
        notes.insert(term, note);
    }
    let gaps = missing_skills(&texts, facts.own_skills());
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
        let note = if let Some(note) = restriction(&skill) {
            note
        } else if !gaps.contains(&skill) {
            let from = if p.confirmed.contains(&skill) {
                tr!(
                    "Confirmed in profile · Resume",
                    "Im Profil bestätigt · Lebenslauf"
                )
            } else {
                tr!("Your resume", "Eigene Angabe im Lebenslauf")
            };
            format!("{skill} · {from}{}", quote(known))
        } else if requested.iter().any(|(s, _)| s == &skill) {
            result.posting.push(skill.clone());
            tr_format!(
                "{skill} · Only in listing{}",
                "{skill} · Nur in der Anzeige{}",
                quote(&requested)
            )
        } else {
            result.skills.push(skill.clone());
            tr_format!(
                "{skill} · No evidence found",
                "{skill} · Kein Beleg gefunden"
            )
        };
        notes.insert(skill, note);
    }

    for name in &passages.conflicting {
        notes.insert(
            name.clone(),
            tr_format!("{name} · Conflicting resume details. Confirm only if currently accurate. Otherwise edit the text.", "{name} · Widersprüchliche Angaben im Lebenslauf. Bestätige die Aussage nur, wenn sie aktuell stimmt. Sonst ändere den Text."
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
    let mut mixed = mixed.into_iter().peekable();
    for (at, (document, sentence, quote)) in pieces.into_iter().enumerate() {
        while let Some((_, statement)) = mixed.next_if(|(before, _)| *before <= at) {
            result.statements.push(statement);
        }
        if let Some(line) = quote {
            result.statements.push(Statement {
                document,
                text: sentence.to_owned(),
                notes: vec![tr_format!(
                    "Quoted from resume “{line}”",
                    "Wörtlich aus dem Lebenslauf „{line}“"
                )],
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
            for (skill, line) in known {
                if !line.is_empty()
                    && p.confirmed.contains(skill)
                    && cv::skill_source(sentence, skill).is_some()
                {
                    sources.push(restriction(skill).unwrap_or_else(|| {
                        tr_format!(
                            "{skill} · Confirmed in profile · Resume “{line}”",
                            "{skill} · Im Profil bestätigt · Lebenslauf „{line}“"
                        )
                    }));
                }
            }
        }
        if sources.is_empty() {
            sources.push(
                tr!(
                    "No evidence found. Check your documents.",
                    "Keine Fundstelle erkannt. Bitte anhand deiner Unterlagen prüfen."
                )
                .into(),
            );
        }
        // A match on a single term does not prove its meaning in this sentence.
        // Confirming a new degree cannot turn "5 Projekte" into "5 Jahre".
        if only_skill_list(sentence, known, &confirmations) {
            // Nothing else is new here, but the CV says it with a limitation.
            for (skill, _) in known.iter().filter(|(s, _)| restricted.contains_key(s)) {
                if names(sentence, skill) && !confirmations.iter().any(|(s, _)| s == skill) {
                    confirmations.push((skill.clone(), false));
                }
            }
        } else if confirmations.is_empty() || !keywords.is_empty() {
            let label = if confirmations.is_empty() {
                tr!("Entire sentence", "Ganzen Satz").into()
            } else {
                tr_format!(
                    "“{}” in this context",
                    "„{}“ in diesem Zusammenhang",
                    keywords.join("“, „")
                )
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
    result.statements.extend(mixed.map(|(_, s)| s));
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

/// Labels still to be confirmed for a draft or a letter, with their notes.
#[cfg(test)]
fn pending(cv: &str, draft: &str, letter: &str) -> Vec<(String, String)> {
    let p = Profile {
        cv: cv.into(),
        ..Default::default()
    };
    let e = Entry {
        draft: draft.into(),
        letter: letter.into(),
        ..Default::default()
    };
    evidence(&e, &p, chrono::Local::now().date_naive())
        .statements
        .iter()
        .flat_map(|s| {
            let notes = s.notes.join("\n");
            s.confirmations
                .iter()
                .map(move |(label, _)| (label.clone(), notes.clone()))
        })
        .collect()
}

#[cfg(test)]
const TWO_JOBS: &str = "Alex Beispiel\nMusterstadt\n\nBerufserfahrung\n\nBeispiel GmbH\n2015 – 2016\nSachbearbeitung\n• Ablage\n• Telefon\n\nMuster AG\n2016 – 2024\nTeamleitung\n• Planung\n\nKenntnisse\nRust, SQL";

#[test]
fn employer_period_and_role_from_different_jobs_need_a_check_in_every_document() {
    for text in [
        // Periods and roles exchanged, with and without blank lines.
        "Beispiel GmbH\n2016 – 2024\nTeamleitung\n\nMuster AG\n2015 – 2016\nSachbearbeitung",
        "Beispiel GmbH\n2016 – 2024\nTeamleitung\nMuster AG\n2015 – 2016\nSachbearbeitung",
        // Only one part exchanged, or part of the entry left out.
        "Beispiel GmbH\n2016 – 2024\nSachbearbeitung",
        "Beispiel GmbH\n2015 – 2016\nTeamleitung",
        "Beispiel GmbH\nTeamleitung",
        "Teamleitung\nBeispiel GmbH",
        "2016 – 2024\n**Beispiel GmbH**",
        "Berufserfahrung\nBeispiel GmbH\n2016 – 2024\nTeamleitung\n• Planung",
    ] {
        for (draft, letter) in [(text, ""), ("", text)] {
            let open = pending(TWO_JOBS, draft, letter);
            assert!(!open.is_empty(), "{text}");
            for (label, note) in open {
                assert_eq!(
                    label,
                    tr!("How these details are grouped", "Zuordnung dieser Angaben"),
                    "{text}"
                );
                assert!(note.contains("verschiedenen Stationen"), "{note}");
                assert!(note.contains("„Beispiel GmbH · 2015 – 2016 · Sachbearbeitung“"));
                assert!(note.contains("„Muster AG · 2016 – 2024 · Teamleitung“"));
            }
        }
        let p = Profile {
            cv: TWO_JOBS.into(),
            ..Default::default()
        };
        let e = Entry {
            letter: text.into(),
            ..Default::default()
        };
        let shown = evidence(&e, &p, chrono::Local::now().date_naive());
        for s in &shown.statements {
            assert_eq!(
                s.notes.iter().any(|n| n.starts_with("Wörtlich")),
                s.confirmations.is_empty(),
                "{text}: {}",
                s.text
            );
        }
        if !text.contains("Planung") {
            assert!(
                shown.statements.iter().all(|s| !s.confirmations.is_empty()),
                "{text}"
            );
        }
    }
}

#[test]
fn omitting_reordering_and_reformatting_whole_jobs_needs_no_check() {
    let first = "Beispiel GmbH\n2015 – 2016\nSachbearbeitung\n• Ablage\n• Telefon";
    let second = "Muster AG\n2016 – 2024\nTeamleitung\n• Planung";
    for draft in [
        TWO_JOBS.to_owned(),
        format!("{second}\n\n{first}"),
        format!("{second}\n{first}"),
        format!("Kenntnisse\nRust, SQL\n\nBerufserfahrung\n{second}\n\n\n{first}"),
        "Muster AG\n2016 – 2024\nTeamleitung\nBeispiel GmbH\n2015 – 2016\nSachbearbeitung".into(),
        "Beispiel GmbH\n2015 – 2016\nSachbearbeitung\n• Telefon\n• Ablage".into(),
        "Teamleitung\nMuster AG\n2016 – 2024\n\nSachbearbeitung\nBeispiel GmbH\n2015 – 2016".into(),
        "Beispiel GmbH\n\nMuster AG\n2016 – 2024\nTeamleitung".into(),
        "Beispiel GmbH\nMuster AG".into(),
        "2015 – 2016\n2016 – 2024".into(),
        "Muster AG\nTeamleitung".into(),
        "## Berufserfahrung\n\n### Muster AG\n2016 – 2024\n**Teamleitung**".into(),
    ] {
        let moved = |open: Vec<(String, String)>| {
            open.into_iter()
                .filter(|(label, _)| {
                    label == tr!("How these details are grouped", "Zuordnung dieser Angaben")
                })
                .count()
        };
        assert_eq!(moved(pending(TWO_JOBS, &draft, "")), 0, "{draft}");
        assert_eq!(moved(pending(TWO_JOBS, "", &draft)), 0, "{draft}");
        if !draft.contains("##") {
            assert!(pending(TWO_JOBS, &draft, "").is_empty(), "{draft}");
        }
    }
}

#[test]
fn common_layouts_are_compared_and_an_unclear_one_never_asks() {
    // The same employer and the same role may occur in several entries.
    let twice = "Muster AG\n2010 – 2014\nFachkraft\n\nMuster AG\n2014 – heute\nTeamleitung\n\nWerk B\nseit 2024\nFachkraft";
    assert!(pending(twice, twice, "").is_empty());
    assert!(
        pending(
            twice,
            "Werk B\nseit 2024\nFachkraft\n\nMuster AG\nFachkraft",
            ""
        )
        .is_empty()
    );
    assert_eq!(
        pending(twice, "Muster AG\n2010 – 2014\nTeamleitung", "").len(),
        1
    );
    // Dates first and no blank lines, as in many PDF files.
    let dates = "BERUFLICHE STATIONEN\n01/2015 – 06/2016\nBeispiel GmbH\nSachbearbeitung\nseit 07/2016\nMuster AG\nTeamleitung";
    assert!(pending(dates, dates, "").is_empty());
    assert!(
        pending(
            dates,
            "BERUFLICHE STATIONEN\nseit 07/2016\nMuster AG\nTeamleitung\n01/2015 – 06/2016\nBeispiel GmbH\nSachbearbeitung",
            ""
        )
        .is_empty()
    );
    assert_eq!(
        pending(dates, "seit 07/2016\nBeispiel GmbH\nTeamleitung", "").len(),
        1
    );
    // Bullets separate entries even without blank lines.
    let bullets = "Beispiel GmbH\n2015 – 2016\nSachbearbeitung\n• Ablage\nMuster AG\n2016 – 2024\nTeamleitung\n• Planung von\nSchichten";
    assert!(pending(bullets, bullets, "").is_empty());
    assert_eq!(
        pending(bullets, "Beispiel GmbH\n2016 – 2024\nTeamleitung", "").len(),
        1
    );
    // It is not clear which employer belongs to which period. Do not guess.
    let unclear =
        "Beispiel GmbH\n2015 – 2016\nSachbearbeitung\nMuster AG\n2016 – 2024\nTeamleitung";
    assert!(pending(unclear, unclear, "").is_empty());
    assert!(pending(unclear, "Beispiel GmbH\n2016 – 2024\nTeamleitung", "").is_empty());
    // Entries of different length, copied without any change.
    let uneven = "2012 – 2013 Aushilfe, Laden C\n• Kasse\nBeispiel GmbH\nMusterstadt\n2015 – 2016\nSachbearbeitung\n• Ablage\n2016 – 2024\nMuster AG";
    assert!(pending(uneven, uneven, "").is_empty());
}

#[test]
fn a_limited_skill_cannot_silently_become_plain_use() {
    for cv in [
        "Grundkenntnisse in Rust",
        "Rust (Grundkenntnisse)",
        "Rust: Anfänger",
        "Rust – Grundlagen",
        "Rust (Einsteiger), SQL (sehr gut)",
        "Sehr gute Kenntnisse in SQL, Grundkenntnisse in Rust",
        "Grundkenntnisse in Go und Rust",
        "Grundkenntnisse:\n• Go\n• Rust",
        "## Grundkenntnisse\n• Go\n• Rust",
        "Erste Erfahrungen mit Rust",
        "Geringe Kenntnisse in Rust",
        "Kurs: Einführung in Rust",
        "Schulung zu Rust besucht",
        "Ich habe früher Rust genutzt.",
        "Früher habe ich mit Go und Rust gearbeitet.",
        "Ich habe Go und Rust früher genutzt.",
        "SQL, früher Rust",
        "SQL, Workshop zu Rust",
        "Basic knowledge of Rust",
        "Formerly used Rust.",
    ] {
        for claim in [
            "Ich nutze Rust.",
            "Ich arbeite mit Rust",
            "Kenntnisse in Rust",
        ] {
            for (draft, letter) in [(claim, ""), ("", claim)] {
                let open = pending(cv, draft, letter);
                assert_eq!(open.len(), 1, "{cv}: {claim} {open:?}");
                assert_eq!(open[0].0, "Rust", "{cv}: {claim}");
                assert!(open[0].1.contains("eingeschränkt"), "{}", open[0].1);
                assert!(open[0].1.contains("Rust") && !open[0].1.contains("Eigene Angabe"));
            }
        }
        assert!(pending(cv, cv, cv).is_empty(), "{cv}");
    }
    // The choice for ranking does not lift the limitation.
    let p = Profile {
        cv: "Grundkenntnisse in Rust".into(),
        confirmed: vec!["Rust".into()],
        ..Default::default()
    };
    let e = Entry {
        letter: "Ich nutze Rust.".into(),
        ..Default::default()
    };
    let checked = evidence(&e, &p, chrono::Local::now().date_naive());
    assert_eq!(checked.statements[0].confirmations.len(), 1);
}

#[test]
fn a_plain_or_better_source_for_a_skill_needs_no_check() {
    for cv in [
        "Rust",
        "Rust, SQL",
        "Kenntnisse: Rust, SQL",
        "Rust (sehr gut), Go (Grundkenntnisse)",
        "Grundkenntnisse in Go, sehr gute Kenntnisse in Rust",
        "Go (Anfänger), Rust und SQL",
        "Grundkenntnisse in Rust\nSeit 2020 arbeite ich mit Rust.",
        "Ich leite Schulungen zu Rust.",
        "Kurse zu Rust für Kundschaft gehalten",
        "Einführung von Rust im Betrieb",
        "Auswertung auf Grundlage von Rust",
        "Ich habe früher mit Rust gearbeitet und nutze es heute noch.",
        "Rust im Praktikum eingesetzt",
        "Rust, früher Go",
        "Rust (seit 2019), Schulung zu Go",
        "Go-Kurs, Rust",
        "Weiterbildungen\n• Kurs zu Rust\n\nBeispiel GmbH\n2015 – 2016\n• Entwicklung mit Rust",
    ] {
        assert!(pending(cv, "Ich nutze Rust.", "").is_empty(), "{cv}");
    }
}
