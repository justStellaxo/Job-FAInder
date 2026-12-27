//! Passages that also occur in fraudulent postings. A hit is a reason to look, no verdict.

use crate::model::Job;
use regex::Regex;
use std::sync::LazyLock;

pub struct Hint {
    pub label: &'static str,
    pub passage: String,
}

/// A named "request" group needs an action in the immediate context.
/// Other words, for example Vorkasse, already warrant a closer look on their own.
struct Rule {
    label: &'static str,
    feature: Regex,
    action: Option<Regex>,
}

impl Rule {
    fn new(label: &'static str, feature: &str, action: Option<&str>) -> Self {
        let pattern = |s: &str| Regex::new(&format!(r"(?i)\b(?:{s})\b")).unwrap();
        Self {
            label,
            feature: pattern(feature),
            action: action.map(pattern),
        }
    }
}

static RULES: LazyLock<[Rule; 5]> = LazyLock::new(|| {
    [
        Rule::new(
            "Vorkasse, Kaution oder Gebühr",
            r"vorkasse|vorauskasse|(?P<request>kaution|(?:start|anmelde|registrierungs|schulungs|bearbeitungs)gebühr|(?:registration|training) fee|security deposit)",
            Some(
                r"(?:zahl|bezahl|überweis|hinterleg|leist|entricht|fällig|verlang|pay|transfer)\w*",
            ),
        ),
        Rule::new(
            "Kontakt über einen Messenger",
            r"(?:nur|ausschließlich|only|exclusively)\b[^.!?\n]{0,50}\b(?:whatsapp|telegram|signal|messenger)|(?:schreib|kontaktier|melde|contact|text|message)\w*[^.!?\n]{0,50}\btelegram",
            None,
        ),
        Rule::new(
            "Ausweiskopie, Ausweisfoto oder Bankdaten",
            concat!(
                r"(?:personal)?ausweis[ -]?(?:foto|bild|kopie|scan)|passkopie|",
                r"(?:foto|scan|kopie) (?:von )?(?:deine[mns]|ihre[mns]|des|dem|vom) (?:personal)?ausweis\w*|",
                r"(?:personal)?ausweis als (?:foto|bild|scan|kopie)|copy of your (?:id|passport)|",
                r"(?P<request>bankdaten|kontodaten|iban|bank details)"
            ),
            Some(
                r"(?:(?:zu|mit|ein)?(?:send|schick)|übermittl|übermittel|einreich|benötig|upload|vorab)\w*",
            ),
        ),
        Rule::new(
            "Identitätsprüfung per Video oder Post, Ident-Verfahren oder Testkonto",
            concat!(
                r"(?:video|post)[ ‐‑–-]?ident(?:[ ‐‑–-]?verfahren|ifizierung|ifikation)?|ident[ ‐‑–-]?verfahren|",
                r"(?P<request>test[ -]?kont(?:o|en)|test account)"
            ),
            Some(r"(?:eröffn|open)\w*"),
        ),
        Rule::new(
            "Kostenlose E-Mail-Adresse bei einer Firma. Bei kleinen Betrieben üblich, bei größeren ungewöhnlich",
            r"[\w.+-]+@(?:gmail\.com|googlemail\.com|gmx\.\w+|web\.de|outlook\.\w+|hotmail\.\w+|yahoo\.\w+|freenet\.de|mail\.com|aol\.com|proton(?:mail)?\.\w+|icloud\.com)",
            None,
        ),
    ]
});

/// Only a denial of this request matters. "Keine Erfahrung nötig" elsewhere is unrelated.
static DENIED_BEFORE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)\b(?:kein(?:e[nrms]?)?|nicht|nie|niemals|ohne|never|not|no|don['’]t)\s+",
        r"(?:(?:ein(?:e[nrms]?)?|ihre?[nrms]?|deine?[nrms]?|die|den|das|per|via|in|mit|",
        r"send\w*|schick\w*|zahl\w*|überweis\w*|sie|uns|a|an|your|any|pay)\s+){0,5}",
        r"(?:(?:vorkasse|kaution|ausweiskopie|ausweisfoto|bankdaten|kontodaten)\s+(?:und|oder)\s+)?$",
    ))
    .unwrap()
});

static DENIED_AFTER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)^\s+(?:(?:ist|sind|wird|werden|is|are)\s+)?",
        r"(?:nicht|nie|niemals|not|never)\s+",
        r"(?:nötig|notwendig|erforderlich|verlangt|gefordert|benötigt|erhoben|vorgesehen|",
        r"fällig|bezahlen|zahlen|senden|schicken|needed|required|requested)\b",
    ))
    .unwrap()
});

const QUOTE_LENGTH: usize = 240;

/// Dots only end a sentence before whitespace, so addresses stay whole.
/// Bound both scans even for a long list of repeated, negated terms without punctuation.
fn sentence(text: &str, start: usize, end: usize) -> (&str, &str) {
    let stop = |i: usize, c: char| {
        c == '\n' || matches!(c, '.' | '!' | '?') && text[i + 1..].starts_with(char::is_whitespace)
    };
    let from = text[..start]
        .char_indices()
        .rev()
        .enumerate()
        .find(|&(n, (i, c))| n > QUOTE_LENGTH || stop(i, c))
        .map_or(0, |(_, (i, c))| i + c.len_utf8());
    let to = text[end..]
        .char_indices()
        .enumerate()
        .find(|&(n, (i, c))| n >= QUOTE_LENGTH || stop(end + i, c))
        .map_or(text.len(), |(_, (i, c))| end + i + c.len_utf8());
    (text[from..start].trim_start(), text[end..to].trim_end())
}

/// Shorten long passages on either side, always keeping the actual feature visible.
fn quote(before: &str, feature: &str, after: &str) -> String {
    let budget = QUOTE_LENGTH.saturating_sub(feature.chars().count());
    let left = before.chars().count();
    let right = after.chars().count();
    let keep = left.min((budget / 2).max(budget.saturating_sub(right)));
    let mut out = String::new();
    if keep < left {
        out.push('…');
    }
    out.extend(before.chars().skip(left - keep));
    out.push_str(feature);
    out.extend(after.chars().take(budget - keep));
    if right > budget - keep {
        out.push('…');
    }
    out
}

pub fn hints(job: &Job) -> Vec<Hint> {
    let text = format!("{}\n{}", job.description, job.details.email);
    RULES
        .iter()
        .enumerate()
        .filter_map(|(n, rule)| {
            let mail = n == RULES.len() - 1;
            if mail && job.company.trim().is_empty() {
                return None;
            }
            rule.feature.captures_iter(&text).find_map(|hit| {
                let m = hit.get(0)?;
                let (before, after) = sentence(&text, m.start(), m.end());
                if !mail && (DENIED_BEFORE.is_match(before) || DENIED_AFTER.is_match(after)) {
                    return None;
                }
                if let Some(action) = &rule.action
                    && hit.name("request").is_some()
                {
                    let start = before.char_indices().rev().nth(79).map_or(0, |(i, _)| i);
                    let end = after.char_indices().nth(80).map_or(after.len(), |(i, _)| i);
                    if !action.is_match(&before[start..]) && !action.is_match(&after[..end]) {
                        return None;
                    }
                }
                Some(Hint {
                    label: rule.label,
                    passage: quote(before, m.as_str(), after),
                })
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(text: &str) -> Vec<(usize, String)> {
        let job = Job {
            company: "Beispiel GmbH".into(),
            description: text.into(),
            ..Default::default()
        };
        hints(&job)
            .into_iter()
            .map(|h| {
                let n = RULES.iter().position(|rule| rule.label == h.label).unwrap();
                (n, h.passage)
            })
            .collect()
    }

    #[test]
    fn suspicious_passages_are_quoted() {
        for (n, text) in [
            (
                0,
                "Vor dem Start überweisen Sie bitte eine Kaution von 200 Euro.",
            ),
            (0, "Die Schulungsgebühr ist vorab fällig."),
            (0, "Für das Arbeitsmaterial treten Sie bitte in Vorkasse."),
            (
                0,
                "Keine Erfahrung nötig, Sie zahlen lediglich eine Kaution von 150 Euro.",
            ),
            (0, "Keine Vorkasse, aber eine Kaution ist fällig."),
            (1, "Bewerbungen ausschließlich per WhatsApp."),
            (1, "Schreib uns auf Telegram!"),
            (
                2,
                "Bitte senden Sie uns eine Ausweiskopie und Ihre Bankdaten.",
            ),
            (2, "Schicken Sie uns Ihren Personalausweis als Foto."),
            (2, "Ein Foto Ihres Personalausweises genügt."),
            (2, "Bitte ein Ausweisfoto beifügen."),
            (3, "Sie testen für uns das VideoIdent-Verfahren einer Bank."),
            (
                3,
                "Zur Identifizierung führen Sie vor Vertragsabschluss bitte ein VideoIdent-Verfahren durch.",
            ),
            (3, "Bitte vorab Video Ident durchführen."),
            (3, "Kein Termin nötig, Video-Ident genügt."),
            (3, "Zur Probe eröffnen Sie ein Testkonto."),
            (4, "Bewerbung an beispiel.gmbh@gmail.com"),
        ] {
            let found = labels(&format!("Gute Stelle. {text}\nDanke."));
            assert_eq!(found.len(), 1, "{text} {found:?}");
            assert_eq!((found[0].0, found[0].1.trim()), (n, text), "{text}");
        }
    }

    #[test]
    fn long_passages_keep_the_warning_in_view() {
        let text = format!(
            "{} bitte in Vorkasse treten {}",
            "Öffnungszeiten ".repeat(30),
            "und mehr ".repeat(50)
        );
        let found = labels(&text);
        assert_eq!(found.len(), 1);
        assert!(found[0].1.contains("in Vorkasse treten"));
        assert!(found[0].1.chars().count() <= 242);
    }

    #[test]
    fn ordinary_postings_stay_without_hint() {
        for text in [
            "Wir verlangen niemals eine Kaution oder Vorauszahlung.",
            "Sie zahlen keine Kaution.",
            "Wir verlangen keine Vorkasse.",
            "Bitte niemals in Vorkasse treten.",
            "Die Kaution ist nicht erforderlich.",
            "Video-Ident wird nicht verlangt.",
            "Wir fordern kein Video Ident und kein Ausweisfoto.",
            "Schicken Sie uns niemals Ihren Personalausweis als Foto.",
            "Du buchst Zahlungen und pflegst Bankdaten unserer Kunden.",
            "Bewirb dich gerne per WhatsApp oder E-Mail an jobs@example.org.",
            "Bitte senden Sie uns keine Ausweiskopie.",
            "Bitte senden Sie uns keine Ausweiskopie oder Bankdaten.",
            "Wir verlangen keine Vorkasse oder Kaution.",
            "Ein gültiger Personalausweis ist am ersten Tag mitzubringen.",
            "Du schreibst automatisierte Tests und hinterlegst Testkonten im System.",
            "Die Anmeldung läuft über unser Portal, das Signal kommt später.",
        ] {
            assert!(labels(text).is_empty(), "{text}");
        }
    }
}
