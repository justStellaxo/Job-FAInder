//! Passages that also occur in fraudulent postings. A hit is a reason to look, no verdict.

use crate::model::Job;
use regex::Regex;
use std::sync::LazyLock;

pub struct Hint {
    pub label: &'static str,
    pub passage: String,
}

const RULES: [(&str, &str); 5] = [
    (
        "Zahlung oder Kaution vor Arbeitsbeginn",
        r"(?i)\b(?:kaution|vorkasse|(?:start|anmelde|registrierungs|schulungs|bearbeitungs)gebühr|(?:registration|training) fee|security deposit)\b[^.!?\n]{0,80}\b(?:zahl|bezahl|überweis|hinterleg|leiste|entricht|fällig|pay|transfer)|\b(?:zahl|bezahl|überweis|hinterleg|leiste|entricht|pay)\w*[^.!?\n]{0,60}\b(?:kaution|vorkasse|(?:start|anmelde|registrierungs|schulungs|bearbeitungs)gebühr|(?:registration|training) fee|security deposit)\b",
    ),
    (
        "Kontakt nur über einen Messenger",
        r"(?i)\b(?:nur|ausschließlich|only|exclusively)\b[^.!?\n]{0,50}\b(?:whatsapp|telegram|signal|messenger)\b|\b(?:schreib|kontaktier|melde|contact|text|message)\w*[^.!?\n]{0,50}\btelegram\b",
    ),
    (
        "Ausweiskopie oder Bankdaten schon mit der Bewerbung",
        r"(?i)\b(?:send|schick|übermittl|übermittel|sende|einreich|benötig|upload)\w*[^.!?\n]{0,80}\b(?:ausweiskopie|passkopie|kopie (?:deines|ihres|des) (?:personal)?ausweis\w*|bankdaten|kontodaten|iban|copy of your (?:id|passport)|bank details)\b|\b(?:ausweiskopie|passkopie|kopie (?:deines|ihres|des) (?:personal)?ausweis\w*|bankdaten|kontodaten|iban|copy of your (?:id|passport)|bank details)\b[^.!?\n]{0,80}\b(?:send|schick|zusend|zuschick|übermittel|mitschick|einreich|vorab|upload)",
    ),
    (
        "Identitätsprüfung oder Kontoeröffnung als Test",
        r"(?i)\b(?:video-?ident|post-?ident|ident-?verfahren)\w*[^.!?\n]{0,80}\btest|\btest\w*[^.!?\n]{0,80}\b(?:video-?ident|post-?ident|ident-?verfahren)|\b(?:eröffn|open)\w*[^.!?\n]{0,40}\b(?:test-?konto|test-?konten|test account)\b|\b(?:test-?konto|test-?konten|test account)\b[^.!?\n]{0,40}\b(?:eröffn|open)",
    ),
    (
        "Kostenlose E-Mail-Adresse bei einer Firma. Bei kleinen Betrieben üblich, bei größeren ungewöhnlich",
        r"(?i)\b[\w.+-]+@(?:gmail\.com|googlemail\.com|gmx\.\w+|web\.de|outlook\.\w+|hotmail\.\w+|yahoo\.\w+|freenet\.de|mail\.com|aol\.com|proton(?:mail)?\.\w+|icloud\.com)\b",
    ),
];

static PATTERNS: LazyLock<Vec<(&str, Regex)>> = LazyLock::new(|| {
    RULES
        .iter()
        .map(|(label, rule)| (*label, Regex::new(rule).unwrap()))
        .collect()
});

/// "Wir verlangen niemals eine Kaution" warns against fraud itself.
static DENIED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:kein\w*|nicht|nie|niemals|ohne|never|not|no|don't)\b").unwrap()
});

/// The sentence around a hit. Dots only end it before a space, so addresses stay whole.
fn sentence(text: &str, start: usize, end: usize) -> &str {
    let stop = |s: &str, i: usize, c: char| {
        c == '\n' || matches!(c, '.' | '!' | '?') && s[i + 1..].starts_with(char::is_whitespace)
    };
    let from = text[..start]
        .char_indices()
        .rev()
        .find(|&(i, c)| stop(text, i, c))
        .map_or(0, |(i, c)| i + c.len_utf8());
    let to = text[end..]
        .char_indices()
        .find(|&(i, c)| stop(text, end + i, c))
        .map_or(text.len(), |(i, c)| end + i + c.len_utf8());
    text[from..to].trim()
}

pub fn hints(job: &Job) -> Vec<Hint> {
    let text = format!("{}\n{}", job.description, job.details.email);
    PATTERNS
        .iter()
        .enumerate()
        .filter_map(|(n, (label, rule))| {
            let mail = n == RULES.len() - 1;
            if mail && job.company.trim().is_empty() {
                return None;
            }
            let passage = rule
                .find_iter(&text)
                .map(|m| sentence(&text, m.start(), m.end()))
                .find(|s| mail || !DENIED.is_match(s))?;
            let mut short: String = passage.chars().take(240).collect();
            if short.len() < passage.len() {
                short.push('…');
            }
            Some(Hint {
                label,
                passage: short,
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
                let n = RULES.iter().position(|(l, _)| *l == h.label).unwrap();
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
            (1, "Bewerbungen ausschließlich per WhatsApp."),
            (1, "Schreib uns auf Telegram!"),
            (
                2,
                "Bitte senden Sie uns eine Ausweiskopie und Ihre Bankdaten.",
            ),
            (3, "Sie testen für uns das VideoIdent-Verfahren einer Bank."),
            (3, "Zur Probe eröffnen Sie ein Testkonto."),
            (4, "Bewerbung an beispiel.gmbh@gmail.com"),
        ] {
            let found = labels(&format!("Gute Stelle. {text}\nDanke."));
            assert_eq!(found.len(), 1, "{text} {found:?}");
            assert_eq!((found[0].0, found[0].1.trim()), (n, text), "{text}");
        }
    }

    #[test]
    fn ordinary_postings_stay_without_hint() {
        for text in [
            "Wir verlangen niemals eine Kaution oder Vorauszahlung.",
            "Du buchst Zahlungen und pflegst Bankdaten unserer Kunden.",
            "Bewirb dich gerne per WhatsApp oder E-Mail an jobs@example.org.",
            "Bitte senden Sie uns keine Ausweiskopie.",
            "Ein gültiger Personalausweis ist am ersten Tag mitzubringen.",
            "Du schreibst automatisierte Tests und hinterlegst Testkonten im System.",
            "Die Anmeldung läuft über unser Portal, das Signal kommt später.",
        ] {
            assert!(labels(text).is_empty(), "{text}");
        }
    }
}
