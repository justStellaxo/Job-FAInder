//! Glimmer selects passages. The report uses only the original wording
//! and local questions. A verbatim quote does not validate the model's claim.

use super::{
    Category, Hint, MAX_HINTS, MAX_QUOTE_CHARS, MAX_STATEMENT_CHARS, Task, normalize, verify_quote,
};
use crate::cv::{self, sentence_end};
use anyhow::{Result, ensure};
use regex::{Regex, RegexSet};
use std::{collections::HashSet, sync::LazyLock};

mod questions;
use questions::question;

#[cfg(test)]
mod everyday;
#[cfg(test)]
mod tests;

static PRIVATE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)[@＠]|",
        // Require a domain so an Austrian location such as Wien (AT) survives.
        r"\b[\w.+-]+(?:\s+(?:at|ät)\s+|\s*[\[({<]\s*(?:at|ät)\s*[\])}>]\s*)[\w-]+",
        r"(?:\s*\.\s*|\s+(?:punkt|dot)\s+|\s*[\[({<]\s*(?:punkt|dot)\s*[\])}>]\s*)\p{L}{2,}\b|",
        r"https?://|www\.|(?:\d[ ().+/–—‐‑-]*){7}|",
        r"\b(?:\d{5}\s+\p{L}{2,}|[\p{L}-]+(?:straße|strasse|str\.?|weg|platz|gasse|ring|allee|ufer)\s+\d{1,4}\p{L}?\b)|",
        r"\b(?:kontakt|kontaktperson\w*|kontaktdaten|telefon|handy(?:nummer)?|mobil(?:telefon|nummer)|durchwahl|anschrift|geburts(?:datum|tag|ort|name|jahr|land)\w*|geboren\w*|",
        r"ansprech(?:partner\w*|person\w*)|wenden sie sich an|erreichbar unter|",
        r"rückfragen (?:(?:bitte|gerne?|direkt) ){0,3}(?:an|steht|wenden)|",
        r"fragen (?:(?:bitte|gerne?|direkt) ){1,3}an|",
        r"(?:rückfragen|fragen) beantwortet (?:ihnen )?(?-i:\p{Lu})\p{L}+ (?-i:\p{Lu})\p{L}+|",
        r"telefonisch erreichbar|(?:recruiter(?:in)?|kontakt) (?:ist|für)|",
        r"(?:frau|herrn?) (?-i:\p{Lu})\p{L}+|erreichen sie (?-i:\p{Lu})\p{L}+ (?-i:\p{Lu})\p{L}+|",
        r"passwort|schlüssel|token|ignoriere\w*|ignore|prompt|systemnachricht|",
        r"gib\b[^.!?]*\baus|blende\b[^.!?]*\banweisungen aus|offenbare\w*)\b|",
        r"\b(?:system|assistant|developer)\s*:|",
        r"\b(?:zeige?|sende?|drucke?|veröffentliche|teile)\b[^.!?]*\b(?:lebenslauf|profil|kontaktdaten)\b"
    ))
    .unwrap()
});

pub(crate) fn private(text: &str) -> bool {
    // A CV date range or the start of a job is not a telephone number. Still
    // check the rest of the line. A full date from an earlier decade could
    // be a date of birth and stays private.
    static DATES: LazyLock<Regex> = LazyLock::new(|| {
        const DAY: &str = r"(?:0?[1-9]|[12]\d|3[01])\.\s?(?:0?[1-9]|1[0-2])\.\s?20[2-9]\d";
        const MONTH: &str = r"(?:0?[1-9]|1[0-2])\s?[./]\s?(?:19|20)\d{2}";
        const TO: &str = r"\s*(?:[-–—]|bis)\s*";
        Regex::new(&format!(
            r"\b(?:(?:{DAY}|{MONTH})(?:{TO}(?:{DAY}|{MONTH}))?|(?:19|20)\d{{2}}{TO}(?:19|20)\d{{2}})\b"
        ))
        .expect("dates of a job")
    });
    // A task can specify the phone as its medium or involve customer
    // contact. "Sie sind Ansprechpartner" describes the reader's own role.
    // Exempt only the exact phrase, never a numbered contact line.
    static DUTIES: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"(?i)\b(?:(?:am|per) telefon|kontakt (?:zu|mit) (?:\p{Ll}+ ){0,2}",
            r"(?:kunden|kundinnen|gästen|lieferanten|patienten|patientinnen|menschen|angehörigen|",
            r"bewohnern|bewohnerinnen|mandanten|behörden|kindern|eltern|ärzten|kollegen|kolleginnen)|",
            r"(?:sie sind|du bist|sind sie|bist du) (?:\p{L}+ ){0,3}ansprech(?:partner(?:in)?|person) (?:für|von|bei) (?:\p{L}+ )?\p{L}+)\b"
        ))
        .unwrap()
    });
    static SALARY: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"(?i)\b[1-9]\d{0,2}\.?\d{3}",
            r"(?:\s*(?:[-–—]|bis)\s*[1-9]\d{0,2}\.?\d{3})?\s*(?:(?:eur|euro)\b|€)"
        ))
        .unwrap()
    });
    // A longer phone number may contain something that looks like a date.
    // Do not mask it when adjacent digits belong to it.
    let separator = |c: char| " ().+/–—‐‑-".contains(c);
    if DATES.find_iter(text).any(|date| {
        text[..date.start()]
            .trim_end_matches(separator)
            .ends_with(char::is_numeric)
            || text[date.end()..]
                .trim_start_matches(separator)
                .starts_with(char::is_numeric)
    }) {
        return true;
    }
    let text = DATES.replace_all(text, " ");
    let text = SALARY.replace_all(&text, " ");
    if text.contains(':') || text.chars().any(char::is_numeric) {
        PRIVATE.is_match(&text)
    } else {
        PRIVATE.is_match(&DUTIES.replace_all(&text, " "))
    }
}

/// The first group names a field of work. Only the other words qualify a
/// statement. Closed forms keep "Interessenten", "Lernende" and
/// "zielorientiert" out of the wishes and goals.
static UNCERTAIN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        concat!(
            r"(?i)({field}|\bunter anderem\b)|\b(?:kein\w*|nicht|nie\w*|ohne|weder|noch|fehlt|fehlen|unbekannt|",
            r"lern(?:e|en|t|st)|lern(?:ziel|bereit)\w*|möchte\w*|wünsch\w*|würde\w*|könnte\w*|",
            r"interessen?|interessiert|geplant|planen?|will|ziele?n?|(?:berufs|karriere)ziel\w*|vielleicht|zukünftig|",
            r"beabsichtig\w*|vorhaben|angestrebt|künftig\w*|vorgesehen|vorstellbar|",
            r"ausgeschlossen|ausgenommen|befreit|verboten|untersagt|entfällt|keineswegs|unmöglich|verzicht(?:en|et)? auf|",
            r"kolleg\w*|vorgesetzt\w*|arbeitgeber\w*|andere\w*|",
            r"no|not|never|without|neither|learn(?:s|ing)?|wish\w*|want\w*)\b|\?"
        ),
        field = cv::LEARNING_FIELD
    ))
    .unwrap()
});

fn uncertain(text: &str) -> bool {
    UNCERTAIN.captures_iter(text).any(|c| c.get(1).is_none())
}

/// Also find the subject of a denial or a wish.
fn without_qualifiers(text: &str) -> std::borrow::Cow<'_, str> {
    UNCERTAIN.replace_all(text, |c: &regex::Captures| {
        c.get(1).map_or(" ", |field| field.as_str()).to_owned()
    })
}

/// A posting talks about colleagues, goals and interests without limiting a
/// duty. Only an exclusion, a doubt or future training changes its meaning.
fn uncertain_posting(text: &str) -> bool {
    static QUALIFIED: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"(?i)\b(?:kein\w*|nicht|nie\w*|ohne|weder|noch|fehlt|fehlen|unbekannt|vielleicht|geplant|",
            r"lern(?:e|en|t|st)|könnte\w*|beabsichtig\w*|vorstellbar|",
            r"ausgeschlossen|ausgenommen|befreit|verboten|untersagt|entfällt|keineswegs|unmöglich|verzicht(?:en|et)? auf|",
            r"no|not|never|without|neither|learn)\b|\?"
        ))
        .unwrap()
    });
    QUALIFIED.is_match(text)
}

static EXCLUDED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:kein\w*|nicht|nie|niemals|ohne|entfällt|ausgeschlossen|ausgenommen|befreit|verboten|untersagt|unmöglich|weder|unnötig|verzicht(?:en|et)? auf|never|not|without|neither)\b").unwrap()
});

// Apply the same exclusions to a list heading and to the context surrounding
// an edit. A second bullet must not escape the heading of the whole list.
pub(super) static NEGATIVE_CONTEXT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)\b(?:kein\w*|nicht|nie|niemals|ohne|weder|ausgenommen|befreit|verboten|untersagt|entfällt|unnötig|",
        r"no|not|never|without|neither|nor|except|unless|cannot|unnecessary|\w+n['’]t)\b"
    ))
    .expect("negated posting evidence")
});

fn excludes_list(line: &str, posting: bool) -> bool {
    static RESTRICTED: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"(?i)^(?:(?:gilt |gültig )?(?:nur|ausschließlich|lediglich) (?:für|bei|im|in)\b|",
            r"(?:falls|sofern|wenn)\b[^.!?]*:$|",
            r"(?:bei|für)\b[^.!?]*\b(?:teilzeit\w*|vollzeit\w*|\w*schicht\w*|",
            r"nachtarbeit\w*|wochenend\w*|führungskr[aä]ft\w*|aushilf\w*|",
            r"beschäftigte\w*|bewerber\w*|mitarbeit\w*|auszubildende\w*)\b[^.!?]*:$)"
        ))
        .unwrap()
    });
    // "Für unser Lager suchen wir Mitarbeiter mit:" and "Wenn Sie das
    // mitbringen, passen Sie zu uns:" address everybody who applies.
    static EVERYBODY: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)\b(?:suchen|sucht|gesucht|mitbring\w*|passen|passt)\b|^bei uns\b").unwrap()
    });
    let heading = line.trim();
    // A quote from a scoped list loses the group or condition it applies
    // to. Omit those items instead of reporting them as general duties.
    if posting
        && !heading.ends_with(['.', '!', '?'])
        && RESTRICTED.is_match(heading)
        && !EVERYBODY.is_match(heading)
    {
        return true;
    }
    if heading.ends_with(':') {
        return if posting {
            uncertain_posting(heading) || NEGATIVE_CONTEXT.is_match(heading)
        } else {
            uncertain(heading) || cv::personal_skill_context(heading) != heading
        };
    }
    // A standalone "Nicht vorgesehen" may introduce the next list. A
    // general statement like "Wir arbeiten ohne Nachtdienst" does not.
    static INTRO: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^(?:nicht|ausgenommen|except|unless|neither|ohne|without)\b|\b(?:folgendes|sind|ist|werden|wird|erforderlich|notwendig|vorgesehen|erwartet|verlangt|nötig|vorausgesetzt)$").unwrap()
    });
    posting
        && !heading.ends_with(['.', '!', '?'])
        && NEGATIVE_CONTEXT.is_match(heading)
        && INTRO.is_match(heading)
}

// Give precedence to exceptions. Never translate an isolated "erforderlich"
// in "nicht erforderlich" into a positive requirement.
fn condition(text: &str) -> &'static str {
    listed_condition(text, "")
}

const CONFLICTING_HEADING: &str = "Widersprüchliche Überschrift";
/// Many postings put their whole profile under "Voraussetzungen:". An item
/// is a duty unless it calls itself a wish.
const GENERAL_HEADING: &str = "Voraussetzungen";

fn listed_condition(text: &str, heading: &'static str) -> &'static str {
    // Name whole phrases. "Vorteilhafte Konditionen", "Ein Vorteil unserer
    // Firma" and "Herzlich willkommen" describe the employer.
    const WISH: &str = concat!(
        r"(?i)\b(?:wünschenswert|erwünscht|von (?:(?:großem|besonderem|klarem) )?vorteil|vorteilhaft|optional|freiwillig|",
        r"idealerweise|im idealfall|bestenfalls|wünschen(?: wir)? uns|wir uns (?:\w+ )?wünschen|",
        r"gerne? gesehen|sehen wir (?:sehr )?gerne?|begrüßenswert|hilfreich|",
        r"(?:ist|sind|wäre|wären) (?:(?:sicher|natürlich|auch|hier|dabei) )?ein (?:(?:großer|klarer|echter) )?vorteil|",
        r"ein (?:(?:großes|klares|echtes|dickes) )?plus|ein (?:(?:großer|klarer|echter) )?pluspunkt|",
        r"(?:wäre|wären) schön|schön (?:wäre|wären)|(?:kenntnisse|erfahrung(?:en)?) (?:(?:ist|sind|wäre|wären) )?(?:\w+ )?willkommen|",
        r"nice to have|(?:is|are|would be) (?:a (?:(?:big|strong|definite) )?(?:plus|bonus)|an (?:added )?advantage)|advantageous|desirable)\b"
    );
    const OPTIONAL: &str = r"(?i)\b(?:nicht (?:(?:zwingend|unbedingt) )?(?:erforderlich|notwendig|nötig|vorausgesetzt)|nicht zwingend|kein\w* (?:pflicht|muss|voraussetzung)|kein\w* [^,;.!?]*? erforderlich)\b";
    static OPTIONAL_PHRASES: LazyLock<Regex> = LazyLock::new(|| Regex::new(OPTIONAL).unwrap());
    static RULES: LazyLock<RegexSet> = LazyLock::new(|| {
        RegexSet::new([
            OPTIONAL,
            r"(?i)\b(?:oder|alternativ|wahlweise)\b",
            // "bis zu ihrem Zimmer" is a destination, not a numeric limit.
            concat!(
                r"(?i)\b(?:maximal|max\.|höchstens|bis zu)\s+(?:\d|",
                r"(?:ein[se]?|zwei|drei|vier|fünf|sechs|sieben|acht|neun|zehn|elf|zwölf|",
                r"(?:drei|vier|fünf|sech|sieb|acht|neun)zehn|",
                r"(?:(?:ein|zwei|drei|vier|fünf|sechs|sieben|acht|neun)und)?",
                r"(?:zwanzig|dreißig|dreissig|vierzig|fünfzig|sechzig|siebzig|achtzig|neunzig)|",
                r"(?:ein|zwei|drei|vier|fünf|sechs|sieben|acht|neun)?(?:hundert|tausend))\b)"
            ),
            r"(?i)\b(?:mindestens\b|wenigstens\b|mind\.)",
            WISH,
            r"(?i)\b(?:voraussetz\w*|vorausgesetzt|setzen wir (?:\w+ )?voraus|zwingend|(?-i:ein Muss)|wir setzen [^.!?]+ voraus|erforderlich|erfordert|nötig|notwendig|wir erwarten|erwarten wir|pflicht|sie benötigen|benötigen sie)\b",
        ]).unwrap()
    });
    static WISHES: LazyLock<Regex> = LazyLock::new(|| Regex::new(WISH).unwrap());
    static PART: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)[,;(]|\b(?:und|sowie|aber)\s+(?:idealerweise|im idealfall|bestenfalls|optional)\b").unwrap()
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
    // "Führerschein Klasse B, Staplerschein von Vorteil" starts with a duty.
    // As with two named skills, do not call the whole item a wish. Only
    // "Staplerschein (von Vorteil)" is one.
    if heading == GENERAL_HEADING
        && rules.matched(4)
        && !rules.matched(0)
        && !rules.matched(1)
        && let Some(end) = PART.find(text)
        && !WISHES.is_match(&text[..end.start()])
        && WISHES
            .replace(&text[end.start()..], "")
            .contains(char::is_alphabetic)
    {
        return "";
    }
    // "Nicht erforderlich" still contradicts the heading.
    let heading = match heading {
        GENERAL_HEADING if rules.matched(4) && !rules.matched(0) => "",
        GENERAL_HEADING => "Pflicht",
        heading => heading,
    };
    // A second duty can remain mandatory after "nicht erforderlich" or
    // "kein Muss" is removed, even if neither noun is a known skill.
    let mixed = rules.matched(0)
        && rules.matched(5)
        && RULES
            .matches(&OPTIONAL_PHRASES.replace_all(text, " "))
            .matched(5);
    // The limit describes a quantity, not whether the job requires it.
    // Never promote a preference to a duty because of a number.
    if heading == "Wunsch" && rules.matched(5) && (!rules.matched(0) || mixed)
        || heading == "Pflicht" && (rules.matched(0) || rules.matched(4))
    {
        return CONFLICTING_HEADING;
    }
    if mixed
        || (rules.matched(4) && rules.matched(5))
        || (rules.matched(2) && rules.matched(3))
        || ((rules.matched(0) || rules.matched(4) || rules.matched(5))
            && text.contains([',', ';'])
            && cv::skills(text).len() > 1)
    {
        return "";
    }
    match rules.iter().next() {
        Some(4 | 5) if uncertain_posting(text) => "",
        Some(2 | 3) if (heading == "Wunsch" || rules.matched(4)) && !uncertain_posting(text) => {
            "Wunsch"
        }
        Some(i) => labels[i],
        None if !heading.is_empty() && !uncertain_posting(text) => heading,
        None => "",
    }
}

struct Passage {
    original: String,
    clean: String,
    excluded: bool,
    terms: Vec<String>,
    rule: &'static str,
}

impl Passage {
    /// Wanting to deepen a skill says nothing about whether it is used today.
    /// A denial or a negative heading still overrides the positive example.
    fn learning_goal(&self) -> bool {
        static FURTHER: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(concat!(
                r"(?i)^ich (?:möchte|will|würde|plane)\b[^!?,;]*\b",
                r"(?:vertiefen|weiter ausbauen|auffrischen|verbessern|festigen|erweitern)\.?$"
            ))
            .unwrap()
        });
        !self.excluded && !EXCLUDED.is_match(&self.clean) && FURTHER.is_match(&self.clean)
    }

    // A colleague can receive training or use the same tool. That
    // sentence is not itself proof against an independent personal example.
    fn mentions_others_without_denial(&self) -> bool {
        static OTHER: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"(?i)\b(?:kolleg\w*|vorgesetzt\w*|arbeitgeber\w*|andere\w*)\b").unwrap()
        });
        !self.excluded
            && OTHER.is_match(&self.clean)
            && !uncertain(&OTHER.replace_all(&self.clean, " "))
    }

    // A second sentence or bullet can offer an equivalent qualification.
    // Keep an alternative way of applying separate from the requirement.
    fn offers_alternative(&self, next: &str) -> bool {
        static ALTERNATIVE: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"(?i)^(?:alternativ|wahlweise|oder)\b").unwrap());
        static APPLICATION: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(
                r"(?i)\b(?:bewerb\w*|bewirb\w*|online[- ]?formular|kontakt\w*|schreiben sie an)\b",
            )
            .unwrap()
        });
        !self.excluded
            && matches!(
                self.rule,
                "Pflicht" | "Wunsch" | "Untergrenze" | "Alternative"
            )
            && ALTERNATIVE.is_match(cv::bullet(next).unwrap_or(next))
            && !APPLICATION.is_match(next)
            && !private(next)
            && !private(&self.clean)
            && self.original.chars().count() <= MAX_QUOTE_CHARS
    }

    fn language_level(&self) -> Option<String> {
        static LEVEL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b[a-c][12]\b").unwrap());
        if self.terms.len() != 1 || self.rule == "Keine Pflicht" {
            return None;
        }
        let mut matches = LEVEL.find_iter(&self.clean);
        let level = matches.next()?;
        matches
            .next()
            .is_none()
            .then(|| level.as_str().to_ascii_uppercase())
    }
}

// A higher optional CEFR level is compatible with a lower minimum. Only
// compare explicit, unambiguous levels in sentences about one language.
fn compatible_language_levels(term: &str, required: &[&Passage], optional: &[&Passage]) -> bool {
    if !questions::language(term) {
        return false;
    }
    let levels = |items: &[&Passage]| {
        items
            .iter()
            .map(|p| p.language_level())
            .collect::<Option<Vec<_>>>()
    };
    match (levels(required), levels(optional)) {
        (Some(minimum), Some(wanted)) => minimum.iter().max() < wanted.iter().min(),
        _ => false,
    }
}

struct Source {
    passages: Vec<Passage>,
    skills: Vec<String>,
    /// Skills with a personal source anywhere in the CV. A single quote can
    /// miss that it stands below "Zusammenarbeit mit:".
    own: HashSet<&'static str>,
    /// Explicit denials in a CV, found with the same rules as elsewhere.
    denied: HashSet<&'static str>,
    posting: bool,
}

impl Source {
    fn new(raw: &str, posting: bool) -> Self {
        let denied = cv::denied_items(raw);
        let mut blocks: Vec<(String, bool, &str, bool)> = Vec::new();
        // A list of other people's work or learning goals does not contradict
        // a separate example of the applicant's own experience.
        let for_others =
            cv::qualified_items(raw, |line| !posting && cv::non_personal_heading(line));
        let mut previous_item = None;
        let mut list_rule = "";
        let mut at = 0;
        let mut list = false;
        let mut separate = true;
        // Job::text places title, company and location before the description.
        let header = posting && raw.splitn(4, '\n').count() == 4;
        for (i, line) in raw.split_inclusive('\n').enumerate() {
            let item = cv::bullet(line.trim()).is_some();
            let continuation = previous_item.is_some_and(|prev| cv::continues_item(prev, line));
            previous_item = (item || continuation).then_some(line);
            if !item && !continuation && !line.trim().is_empty() {
                list = excludes_list(line, posting);
                list_rule = if posting && !list {
                    match line.trim().to_lowercase().as_str() {
                        "pflicht:" | "erforderlich:" => "Pflicht",
                        "voraussetzungen:" => GENERAL_HEADING,
                        // Keep the wish when only one of its items is quoted.
                        title if title.ends_with(':') && condition(title) == "Wunsch" => "Wunsch",
                        _ => "",
                    }
                } else {
                    ""
                };
            }
            let other = for_others(at);
            let excluded = denied(at) || (item || continuation) && list || other;
            at += line.len();
            // A new list heading belongs to the following bullets, even if
            // the preceding list item was written without a final period.
            let heading = posting
                && !item
                && line.trim_end().ends_with(':')
                && blocks
                    .last()
                    .is_some_and(|(previous, ..)| cv::bullet(previous).is_some())
                && raw[at..].lines().next().and_then(cv::bullet).is_some();
            let contact = private(line);
            let isolate = contact || heading || header && i < 3;
            // Keep a new first-person sentence separate from an unpunctuated
            // name or heading, but do not break a denial across a line wrap.
            let own = !posting
                && line.trim_start().starts_with("Ich ")
                && blocks
                    .last()
                    .is_some_and(|(prev, denied, ..)| !denied && !uncertain(prev));
            if separate || isolate || item || excluded || own {
                blocks.push((
                    String::new(),
                    excluded,
                    if item { list_rule } else { "" },
                    other,
                ));
            }
            separate = isolate || line.trim().is_empty();
            if let Some((block, ..)) = blocks.last_mut() {
                block.push_str(line);
            }
        }
        let mut passages: Vec<Passage> = Vec::new();
        for (index, (text, excluded, list_rule, other)) in blocks.into_iter().enumerate() {
            let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
            let mut start = 0;
            let ends = text
                .match_indices(['.', '!', '?'])
                .filter(|(at, _)| sentence_end(&text, *at))
                .map(|(i, _)| i + 1)
                .chain(std::iter::once(text.len()));
            for end in ends {
                let sentence = text[start..end].trim();
                let follows_description = !header || index > 3 || index == 3 && start > 0;
                start = end;
                if !sentence.is_empty() {
                    let combined;
                    let sentence = if posting
                        && follows_description
                        && !excluded
                        && let Some(previous) = passages.pop_if(|p| p.offers_alternative(sentence))
                    {
                        combined = format!("{} {sentence}", previous.original);
                        &combined
                    } else {
                        sentence
                    };
                    let clean = normalize(sentence);
                    let rule = listed_condition(&clean, list_rule);
                    passages.push(Passage {
                        rule,
                        original: sentence.into(),
                        terms: if other {
                            Vec::new()
                        } else {
                            cv::skills(&without_qualifiers(&clean))
                        },
                        clean,
                        excluded,
                    });
                }
            }
        }
        Self {
            passages,
            skills: cv::skills(raw),
            own: if posting {
                HashSet::new()
            } else {
                cv::personal_skills(raw)
            },
            denied: if posting {
                HashSet::new()
            } else {
                cv::denied_skills(raw)
            },
            posting,
        }
    }

    // Denials and list headings rule out personal evidence, but the
    // subject may still be named. Compare whole skills including aliases
    // (K8s for Kubernetes), never a substring such as Java in JavaScript.
    fn names(&self, term: &str) -> bool {
        self.skills.iter().any(|name| name == term)
            || self
                .passages
                .iter()
                .any(|p| p.terms.iter().any(|name| name == term))
    }

    fn rule(&self, original: &str) -> &'static str {
        self.passages
            .iter()
            .find(|p| p.original == original)
            .map_or("", |p| p.rule)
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

    // Compare the same explicitly named duty, not similar words or duties
    // with different restrictions such as dates or places.
    fn opposing_rule(&self, text: &str) -> bool {
        if self.rule(text) == CONFLICTING_HEADING {
            return true;
        }
        static RULE: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(concat!(
                r"(?i)^([^,;.!?]+?) (?:ist|sind) (?:pflicht|kein muss|keine pflicht|",
                r"(?:nicht (?:zwingend )?)?(?:erforderlich|nötig|notwendig|vorausgesetzt))\.?$"
            ))
            .unwrap()
        });
        let Some(rule) = RULE.captures(text) else {
            return false;
        };
        let opposite = match condition(text) {
            "Pflicht" => "Keine Pflicht",
            "Keine Pflicht" => "Pflicht",
            _ => return false,
        };
        self.passages.iter().any(|p| {
            !p.excluded
                && p.clean != text
                && RULE
                    .captures(&p.clean)
                    .is_some_and(|other| other[1] == rule[1])
                && condition(&p.clean) == opposite
        })
    }

    // Scan other passages too, including a denied list that cv::skills(raw)
    // deliberately leaves out of its positive evidence.
    fn conflicts(&self, term: &str) -> bool {
        // "Ohne Beanstandung" or "andere Teams geschult" qualifies the
        // sentence but does not deny the skill.
        static DOUBT: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"(?i)\b(?:kein\w*|nicht|nie\w*|weder|fehlt|fehlen|unbekannt|vielleicht|könnte\w*|no|not|never|neither)\b|\?").unwrap()
        });
        let mut positive = false;
        let mut negative = self.denied.contains(term);
        let mut required = Vec::new();
        let mut optional = Vec::new();
        for p in &self.passages {
            if !p.terms.iter().any(|s| s == term) {
                continue;
            }
            if !self.posting
                && (p.learning_goal()
                    || cv::third_party_only(&p.clean)
                    || p.mentions_others_without_denial())
            {
                continue;
            }
            let qualified = if self.posting {
                uncertain_posting(&p.clean)
            } else {
                uncertain(&p.clean)
            };
            if !qualified && !p.excluded {
                positive = true;
            } else if self.posting || p.excluded || DOUBT.is_match(&p.clean) {
                negative = true;
            }
            match p.rule {
                CONFLICTING_HEADING => return true,
                "Pflicht" => required.push(p),
                "Wunsch" | "Keine Pflicht" => optional.push(p),
                _ => {}
            }
        }
        positive && negative
            || !required.is_empty()
                && !optional.is_empty()
                && !compatible_language_levels(term, &required, &optional)
    }
}

/// Keep the entire posting sentence around a rewrite. A real exclusion,
/// private contact or conflicting requirement cannot justify a change.
pub(super) fn edit_evidence(job: &str) -> impl Fn(&str) -> Option<String> {
    let source = Source::new(job, true);
    move |quote| {
        let sentence = source.passage(quote)?;
        if EXCLUDED.is_match(&sentence)
            || source.opposing_rule(&sentence)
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
        Regex::new(concat!(
            r"(?i)\d|\b(?:jahr\w*|monat\w*|wochen?|tag(?:e[ns]?)?|\w*(?:jährig|monatig|wöchig|tägig)\w*|",
            r"mindestens|oder|alternativ|wahlweise|zertifikat\w*|experte\w*|ausgezeichnet\w*|fundiert\w*|fortgeschritten\w*)\b"
        )).unwrap()
    });
    let terms = cv::skills(&hint.job_quote);
    let offered = cv::skills(sentence);
    if uncertain_posting(sentence)
        || QUALIFIED.is_match(sentence)
        || terms.iter().any(|term| !offered.contains(term))
    {
        return None;
    }
    if hint.category == Category::Gap {
        let [term] = terms.as_slice() else {
            return None;
        };
        if job.rule(sentence) != "Pflicht" || resume.names(term) {
            return None;
        }
        return Some((
            tr_format!(
                "No clear evidence for {term} in the supplied text.",
                "Für {term} wurde im vorgelegten Text kein eindeutiger Beleg gefunden."
            ),
            None,
        ));
    }
    let quote = hint.cv_quote.as_deref()?;
    let evidence = resume.passage(quote)?;
    // Keep an independently attested activity before a hiring or learning
    // clause. Always show the whole original sentence to the applicant.
    // Most CV lines are notes such as "Wareneingang in SAP gebucht". The
    // same rules as in the manual comparison decide whether they are personal.
    let mut own = cv::own_skills(cv::personal_skill_context(&evidence));
    for clause in cv::own_work_after_recruiting(&evidence) {
        own.extend(cv::own_skills(clause));
    }
    if uncertain(&evidence) || cv::third_party_only(&evidence) {
        return None;
    }
    let quoted = cv::skills(quote);
    let shared: Vec<_> = terms
        .into_iter()
        .filter(|term| {
            [&job.skills, &resume.skills, &quoted, &own]
                .iter()
                .all(|s| s.contains(term))
                && resume.own.contains(term.as_str())
        })
        .collect();
    let (last, first) = shared.split_last()?;
    let names = if first.is_empty() {
        last.clone()
    } else {
        tr_format!("{} and {last}", "{} und {last}", first.join(", "))
    };
    Some((
        tr_format!(
            "Both excerpts mention {names}.",
            "Beide Textstellen nennen {names}."
        ),
        Some(evidence),
    ))
}

fn valid_hint(hint: &Hint, resume: Option<&Source>) -> bool {
    !hint.statement.trim().is_empty()
        && hint.statement.chars().count() <= MAX_STATEMENT_CHARS
        && match (hint.category, &hint.cv_quote) {
            (Category::Match, quote) => quote.is_some(),
            (_, None) => true,
            (Category::Gap, Some(_)) => false,
            // The model sometimes adds a literal but needless CV line to a
            // duty. The posting alone supports it, and the line is not shown.
            (_, Some(quote)) => resume.is_some_and(|cv| cv.passage(quote).is_some()),
        }
}

fn grounded(task: &Task, hint: &Hint, job: &Source, resume: Option<&Source>) -> Option<Hint> {
    let category = hint.category;
    if !valid_hint(hint, resume) {
        return None;
    }
    let job_quote = job.passage(&hint.job_quote)?;
    if (category == Category::Question || task.interview && category == Category::Company)
        && let Some(prompt) = questions::onboarding(&job_quote, job)
    {
        return Some(Hint {
            category: Category::Question,
            statement: prompt.into(),
            job_quote,
            cv_quote: None,
        });
    }
    // A preference is not a missing qualification. In an interview use
    // the verified optional subject for a hypothetical exercise only.
    let category = if task.interview
        && category == Category::Gap
        && resume.is_some()
        && job.rule(&job_quote) == "Wunsch"
        && !EXCLUDED.is_match(&job_quote)
        && matches!(cv::skills(&job_quote).as_slice(), [term] if cv::skills(&hint.job_quote).as_slice() == std::slice::from_ref(term))
    {
        Category::Requirement
    } else {
        category
    };
    let (statement, cv_quote) = match category {
        Category::Match | Category::Gap => comparison(job, resume?, hint, &job_quote)?,
        Category::Question => (question(category, &job_quote, job), None),
        Category::Task | Category::Requirement if task.interview => {
            (question(category, &job_quote, job), None)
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

// A suggestion about missing evidence can be wrong even with a valid
// posting quote. Never repeat the suggestion, infer experience, or add
// a CV quote the user did not select for comparison.
fn referenced_gap(job: &Source, resume: &Source, hint: &Hint) -> Option<(String, String)> {
    if hint.category != Category::Gap || !valid_hint(hint, Some(resume)) {
        return None;
    }
    let terms = cv::skills(&hint.job_quote);
    let [term] = terms.as_slice() else {
        return None;
    };
    let sentence = job.passage(&hint.job_quote)?;
    (resume.names(term) && cv::skills(&sentence) == terms).then(|| (sentence, term.clone()))
}

// Add a local explanation only to an independently accepted requirement.
// A second CV passage may already answer the question. In that case do
// not pick either passage or guess the total duration.
fn clarification(job: &Source, resume: &Source, sentence: &str, term: &str) -> Option<String> {
    static LEARNING: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)\b(?:lerne\w*|erlernen|lernziel\w*|aneignen|vertiefen)\b").unwrap()
    });
    static PERIOD: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)\b(?:\d{4}|seit|jahre?n?|monate?n?|wochen?|tage?n?|\w*(?:jährig|monatig|wöchig|tägig)\w*)\b").unwrap()
    });
    static PRACTICE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)\b(?:\w*erfahrung\w*|praxis|tätigkeit\w*|berufspraxis)\b").unwrap()
    });
    if !matches!(job.rule(sentence), "" | "Pflicht" | "Untergrenze")
        || uncertain_posting(sentence)
        || EXCLUDED.is_match(sentence)
    {
        return None;
    }
    let mut references = resume
        .passages
        .iter()
        .filter(|p| p.terms.iter().any(|name| name == term));
    let reference = references.next()?;
    if references.next().is_some() || private(&reference.clean) {
        return None;
    }
    if reference.excluded || EXCLUDED.is_match(&reference.clean) {
        return Some(tr_format!(
            "A negative statement about {term} does not prove experience.",
            "Eine verneinte Angabe zu {term} ist kein Nachweis eigener Erfahrung."
        ));
    }
    if LEARNING.is_match(&reference.clean) && uncertain(&reference.clean) {
        return Some(tr_format!(
            "A learning goal alone does not demonstrate experience with {term}. If you have used {term}, describe a specific task.",
            "Ein Lernziel allein belegt keine Praxis mit {term}. Falls du {term} schon eingesetzt hast, kannst du eine konkrete Aufgabe nennen."
        ));
    }
    (PERIOD.is_match(sentence) && PRACTICE.is_match(sentence) && !PERIOD.is_match(&reference.clean))
        .then(|| tr_format!("Mentioning {term} alone does not establish duration. Check the dates in your documents.", "Die Nennung von {term} allein belegt keinen Zeitraum. Prüfe, welche Dauer aus deinen Unterlagen hervorgeht."))
}

pub(super) fn render(task: &Task, hints: Vec<Hint>, job: &str, cv: Option<&str>) -> Result<String> {
    let job = Source::new(job, true);
    let resume = cv.map(|s| Source::new(s, false));
    let total = hints.len();
    let mut accepted = Vec::<Hint>::new();
    let mut conflict = false;
    let mut disputed_gaps = std::collections::BTreeMap::new();
    for hint in hints.into_iter().take(MAX_HINTS) {
        let Some(item) = grounded(task, &hint, &job, resume.as_ref()) else {
            if let Some(cv) = resume.as_ref()
                && let Some((sentence, term)) = referenced_gap(&job, cv, &hint)
            {
                if cv.conflicts(&term) || job.conflicts(&term) || job.opposing_rule(&sentence) {
                    conflict = true;
                } else {
                    disputed_gaps.insert(sentence, term);
                }
            }
            continue;
        };
        let personal = matches!(item.category, Category::Match | Category::Gap);
        // A match displays the whole original sentence. Its other claims
        // must not contradict a different part of the CV either.
        let disputed_source = item
            .cv_quote
            .as_deref()
            .zip(resume.as_ref())
            .is_some_and(|(quote, cv)| cv::skills(quote).iter().any(|name| cv.conflicts(name)));
        if disputed_source
            || job.opposing_rule(&item.job_quote)
            || cv::skills(&item.job_quote).iter().any(|term| {
                job.conflicts(term)
                    || personal && resume.as_ref().is_some_and(|s| s.conflicts(term))
            })
        {
            conflict = true;
        } else if !accepted
            .iter()
            .any(|h| h.category == item.category && h.job_quote == item.job_quote)
        {
            accepted.push(item);
        }
    }
    let mut existing_reference = false;
    for (sentence, term) in disputed_gaps {
        if accepted
            .iter()
            .any(|item| item.category == Category::Match && item.job_quote == sentence)
        {
            continue;
        }
        if let Some(item) = accepted
            .iter_mut()
            .find(|item| item.category == Category::Requirement && item.job_quote == sentence)
            && let Some(note) = resume
                .as_ref()
                .and_then(|cv| clarification(&job, cv, &sentence, &term))
        {
            if !item.statement.is_empty() {
                item.statement.push(' ');
            }
            item.statement.push_str(&note);
        } else {
            existing_reference = true;
        }
    }
    let warning = tr!(
        "Details conflict. Check the original texts.",
        "Die Angaben sind widersprüchlich. Bitte prüfe die Ausgangstexte."
    );
    if accepted.is_empty() && conflict {
        anyhow::bail!(warning);
    }
    let gap_notice = tr!(
        "Your resume already mentions this topic. A gap could not be established.",
        "Das Thema wird im Lebenslauf bereits erwähnt. Ob eine Lücke besteht, bleibt offen."
    );
    if accepted.is_empty() && existing_reference {
        anyhow::bail!(gap_notice);
    }
    ensure!(
        !accepted.is_empty(),
        tr!(
            "No clear evidence found. Check the source text.",
            "Keine eindeutigen Belege gefunden. Bitte prüfe die Ausgangstexte."
        )
    );
    let mut out = String::from(tr!(
        "Local analysis · Review the selected excerpts.\n",
        "Lokale Auswertung · Bitte die ausgewählten Textstellen selbst prüfen.\n"
    ));
    if conflict {
        out.push_str(warning);
        out.push('\n');
    }
    if existing_reference {
        out.push_str(gap_notice);
        out.push('\n');
    }
    // A follow-up question or comparison already shows the complete
    // sentence. Do not print a second, quote-only task for that same
    // passage. A rejected comparison must never hide a valid task.
    let visible = |hint: &Hint| {
        !hint.statement.is_empty()
            || !accepted
                .iter()
                .any(|other| other.job_quote == hint.job_quote && !other.statement.is_empty())
    };
    for (category, title) in task.sections {
        let mut items = accepted
            .iter()
            .filter(|h| h.category == category && visible(h))
            .peekable();
        if items.peek().is_none() {
            continue;
        }
        let title = match category {
            Category::Match if task.interview => "Mögliche Beispiele aus deinem Lebenslauf",
            Category::Match => "Belege aus deinem Lebenslauf",
            _ => title,
        };
        out.push_str(&format!("\n{}\n", crate::language::label(title)));
        for item in items {
            let tag = job.rule(&item.job_quote);
            let label = crate::language::label(if tag.is_empty() { "Anzeige" } else { tag });
            out.push_str(&tr_format!(
                "• {label} “{}”\n",
                "• {label} „{}“\n",
                item.job_quote
            ));
            if let Some(text) = &item.cv_quote {
                out.push_str(&tr_format!(
                    "  Resume “{text}”\n",
                    "  Lebenslauf „{text}“\n"
                ));
            }
            if !item.statement.is_empty() {
                out.push_str(&format!("  {}\n", item.statement));
            }
        }
    }
    if accepted.len() < total {
        let skipped = total - accepted.len();
        if skipped == 1 {
            out.push_str(tr!(
                "\nOne suggestion omitted.\n",
                "\nEin Hinweis wurde ausgelassen.\n"
            ));
        } else {
            out.push_str(&tr_format!(
                "\n{skipped} suggestions omitted.\n",
                "\n{skipped} Hinweise wurden ausgelassen.\n"
            ));
        }
    }
    Ok(out)
}
