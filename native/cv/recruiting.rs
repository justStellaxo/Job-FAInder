//! Own work named after a recruiting clause: "Entwickler gesucht, Rust
//! nutze ich täglich". The recruited skill never counts.

use super::personal_skill_context;
use regex::Regex;
use std::sync::LazyLock;

/// A skill, a tool or an object of work. German nouns start with a capital.
const NAME: &str = r"(?-i:[\p{Lu}\d.])[\p{L}\d+#./‐‑-]*(?:\s+(?-i:[\p{Lu}\d])[\p{L}\d+#./‐‑-]*)*";
const ARTICLE: &str = r"(?:die|den|das|der|dem|meine[nrm]?|eigene[nr]?)";
/// Only words that leave the statement as it is. "Nicht", "bald", "gern"
/// and "als" are missing on purpose, and so is every unknown word.
const MANNER: &str = concat!(
    r"(?:selbst|selbstständig|selbständig|eigenständig|auch|ebenfalls|täglich|wöchentlich|regelmäßig|",
    r"häufig|oft|beruflich|fließend|sicher|sehr\s+gut|gut|heute|aktuell|derzeit|weiterhin|dabei|dagegen|",
    r"hingegen|jeden\s+Tag|(?:seit\s+)?(?:\d+|zwei|drei|vier|fünf|sechs|sieben|acht|neun|zehn|vielen|mehreren)\s+Jahren?|",
    r"seit\s+\d{4})"
);
const DONE: &str = concat!(
    r"(?:abgerechnet|gebucht|erfasst|erstellt|programmiert|entwickelt|dokumentiert|geschweißt|",
    r"verkauft|ausgewertet|gepflegt|verwaltet)"
);

/// Clauses after a recruiting clause that can only describe the author's
/// own work. Each one must be understood completely. A missed skill costs
/// a question, a wrong one would be false proof.
pub(crate) fn own_work_after_recruiting(text: &str) -> Vec<&str> {
    static ROLE: LazyLock<Regex> = LazyLock::new(|| {
        pattern(concat!(
            r"\b(?:[\p{L}#+.]+[-‐‑–])?(?:\w*entwickler\w*|programmierer\w*|mitarbeite[rn]\w*|bewerber\w*|",
            r"kandidat\w*|fachkr[aä]ft\w*|personal|auszubildende\w*|dolmetscher\w*|übersetzer\w*)\b"
        ))
    });
    static HIRING: LazyLock<Regex> = LazyLock::new(|| {
        pattern(
            r"\b(?:eingestellt|interviewt|rekrutiert|rekrutierte|angeworben|suche|suchte|gesucht)\b",
        )
    });
    // "Gesucht" may go on with further criteria.
    static HIRED: LazyLock<Regex> =
        LazyLock::new(|| pattern(r"\b(?:eingestellt|rekrutiert|angeworben)$"));
    // "Für" and "als" may introduce the duties of the new colleagues.
    // With "hat" or "wurden" somebody else is the subject of the notes.
    static UNCLEAR: LazyLock<Regex> = LazyLock::new(|| {
        pattern(concat!(
            r"\b(?:für|als|zum|zur|im|aufgabe\w*|folgende\w*|",
            r"hat|hatten?|haben|wurden?|wird|werden|von|vom|durch|wir)\b"
        ))
    });
    // The rest still talks about the selection, other people or their words.
    static SELECTION: LazyLock<Regex> = LazyLock::new(|| {
        pattern(concat!(
            r#"[:?„“”"»«()]|"#,
            r"\b(?:\w*kenntnis\w*|\w*erfahrung\w*|\w*voraus\w*|\w*pflicht\w*|\w*fordert?\w*|\w*forderlich\w*|",
            r"\w*anforderung\w*|bedingung\w*|nötig\w*|notwendig\w*|verlangt\w*|erwartet\w*|gewünscht\w*|erwünscht\w*|",
            r"wünschenswert\w*|\w*kriteri\w*|\w*auswahl\w*|schwerpunkt\w*|gesucht\w*|\w*interview\w*|\w*gespräch\w*|",
            r"bewerbung\w*|lebensl[aä]uf\w*|stellen?|\w*anzeigen?|\w*profile?n?|",
            r"kolleg\w*|team\w*|\w*dienstleister\w*|sagte\w*|meinte\w*|antwort\w*|schrieb\w*|laut|hieß|worte?n?|aussagen?)\b"
        ))
    });
    let own = personal_skill_context(text);
    // A goal or a sentence about somebody else rules out the whole text.
    if own.len() == text.len() || super::non_personal_skill(text) {
        return Vec::new();
    }
    let mut clauses = text[own.len()..].split([',', ';']);
    let start = |clause: &str| clause.as_ptr().addr() - text.as_ptr().addr();
    let (mut role, mut hiring) = (None, false);
    let recruiting = clauses.by_ref().find(|clause| {
        role = role.or_else(|| ROLE.find(clause).map(|m| start(clause) + m.start()));
        hiring |= HIRING.is_match(clause);
        role.is_some() && hiring
    });
    let (Some(clause), Some(role)) = (recruiting, role) else {
        return Vec::new();
    };
    let after = start(clause) + clause.len();
    let before = &text[own.len()..after];
    // A quotation or an introduced list can reach into the next clause.
    // The colon after a period such as "2019 – 2022:" cannot.
    if before.contains(['„', '“', '"', '»', '«', '(']) || text[role..after].contains(':') {
        return Vec::new();
    }
    let rest = text[after..].trim_start_matches([',', ';']);
    if SELECTION.is_match(rest) || ROLE.is_match(rest) || personal_skill_context(rest) != rest {
        return Vec::new();
    }
    // A note without "ich" needs the finished recruiting clause or another
    // understood note directly before it.
    let mut notes = HIRED.is_match(clause.trim_end()) && !UNCLEAR.is_match(before);
    clauses
        .map(|clause| clause.trim().trim_end_matches(['.', '!']))
        .filter(|clause| {
            first_person(clause) || {
                notes = notes && note(clause);
                notes
            }
        })
        .collect()
}

fn pattern(text: &str) -> Regex {
    Regex::new(&format!("(?i){text}")).expect("own work after recruiting")
}

/// "Rust nutze ich täglich", "ich nutze Rust", "mit SAP habe ich gearbeitet".
fn first_person(clause: &str) -> bool {
    static SENTENCE: LazyLock<Regex> = LazyLock::new(|| {
        const VERB: &str = concat!(
            r"(?:nutz(?:t)?e|benutz(?:t)?e|verwende(?:te)?|beherrsch(?:t)?e|spreche|arbeite(?:te)?|",
            r"programmier(?:t)?e|entwick(?:le|elte)|erstell(?:t)?e|pfleg(?:t)?e|buch(?:t)?e|bediene|bediente|",
            r"schweiß(?:t)?e|verkauf(?:t)?e|übernehme|übernahm|erledig(?:t)?e|dokumentier(?:t)?e)"
        );
        // Name the subject or the tool once. A second statement after
        // "und" may have a different subject: "... und SQL der Kunde".
        let part = format!(r"(?:(?:mit|in|an)\s+)?(?:{ARTICLE}\s+)?{NAME}");
        let and = r"(?:\s+(?:und|sowie)\s+(?-i:[\p{Lu}\d.])[\p{L}\d+#./‐‑-]*)?";
        let object = format!(r"{part}(?:\s+(?:mit|in)\s+{NAME})?{and}");
        let manner = format!(r"(?:\s+{MANNER})*");
        let done = format!(r"(?:gearbeitet|genutzt|benutzt|verwendet|{DONE})");
        // Name a second object only after an article or a known adverb.
        // Otherwise "Bald nutze ich Rust" would pass for a tool named Bald.
        let front = format!(r"(?:{MANNER}|{ARTICLE}\s+{NAME}(?:\s+(?:mit|in)\s+{NAME})?)");
        pattern(&format!(
            concat!(
                r"^(?:{object}\s+{VERB}\s+ich{manner}|{front}\s+{VERB}\s+ich{manner}\s+{part}{manner}|",
                r"ich\s+{VERB}{manner}\s+{object}{manner}|",
                r"{object}\s+habe\s+ich{manner}\s+{done}|{front}\s+habe\s+ich{manner}\s+{part}{manner}\s+{done}|",
                r"ich\s+habe{manner}\s+{object}{manner}\s+{done})$"
            ),
            object = object,
            front = front,
            VERB = VERB,
            manner = manner,
            part = part,
            done = done
        ))
    });
    // These read like the name of a tool but postpone or deny its use.
    static NOT_NOW: LazyLock<Regex> = LazyLock::new(|| {
        pattern(concat!(
            r"\bin\s+(?:\p{L}+\s+)?(?:\d|zukunft|kürze|planung|vorbereitung|theorie|gedanken)|",
            r"\b(?:kein\w*|nie\w*|nicht|ohne|weder|noch|ab|bald|kaum|vielleicht)\b"
        ))
    });
    SENTENCE.is_match(clause) && !NOT_NOW.is_match(clause)
}

/// The usual short notes: "Wareneingang in SAP gebucht" and "Lohnabrechnung
/// mit DATEV". A bare list of skills stays part of what was asked for.
fn note(clause: &str) -> bool {
    static NOTE: LazyLock<Regex> = LazyLock::new(|| {
        // A second noun can be the one who did it: "Steuerbüro Löhne mit
        // DATEV abgerechnet".
        const OBJECT: &str = r"(?-i:[\p{Lu}\d.])[\p{L}\d+#./‐‑-]*";
        const DUTY: &str = concat!(
            r"(?:\p{L}*(?:abrechnung|buchhaltung|buchung|pflege|erfassung|erstellung|dokumentation|verwaltung|planung|",
            r"auswertung|bearbeitung)(?:en)?|warenein(?:gang|gänge)|warenaus(?:gang|gänge)|rechnungsstellung|fakturierung)"
        );
        pattern(&format!(
            concat!(
                r"^(?:{OBJECT}(?:\s+(?:mit|in)\s+{NAME})?\s+{DONE}|",
                r"{DUTY}(?:\s+(?:der|des)\s+{NAME})?\s+(?:mit|in)\s+{NAME})$"
            ),
            OBJECT = OBJECT,
            NAME = NAME,
            DONE = DONE,
            DUTY = DUTY
        ))
    });
    NOTE.is_match(clause)
}
