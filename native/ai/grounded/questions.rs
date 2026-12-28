//! Questions are exercises, not assertions about qualifications or company policy.
//! The complete, verified sentence is already shown directly above each question.
use super::{Category, EXCLUDED, LazyLock, Regex, condition, cv};

const GENERAL: &str = "Wie wirkt sich das im Arbeitsalltag Ihres Teams aus?";

pub(super) fn question(category: Category, sentence: &str, job: &super::Source) -> String {
    let topic = cv::bullet(sentence)
        .unwrap_or(sentence)
        .trim_end_matches(['.', '!', '?']);
    let lower = topic.to_lowercase();
    if EXCLUDED.is_match(&lower) {
        if category == Category::Question
            && (lower.contains("teilzeit") || lower.contains("rufbereitschaft"))
        {
            return "Welche Arbeitszeiten sind für diese Stelle vorgesehen?".into();
        }
        return "Was bedeutet diese Einschränkung für die tägliche Arbeit?".into();
    }
    match category {
        Category::Question => {
            let general = follow_up(&lower, job);
            match cv::skills(topic).as_slice() {
                // "Rust is a plus" says nothing about its purpose there.
                [term]
                    if general == GENERAL && matches!(condition(topic), "Pflicht" | "Wunsch") =>
                {
                    format!("Wofür wird {term} im Arbeitsalltag gebraucht?")
                }
                _ => general.into(),
            }
        }
        Category::Requirement => skill_exercise(topic, &lower),
        _ => task_exercise(topic, &lower),
    }
}

/// A company description can contain a concrete offer. Ask only about an
/// explicit introduction for the new hire, never a product or a duty to
/// train others. The verified source, not a model's wording, decides.
pub(super) fn onboarding(sentence: &str, job: &super::Source) -> Option<&'static str> {
    let lower = cv::bullet(sentence)
        .unwrap_or(sentence)
        .trim_end_matches(['.', '!'])
        .to_lowercase();
    if !lower.contains("einarbeitung") || EXCLUDED.is_match(&lower) {
        return None;
    }
    static OFFER: LazyLock<Regex> = LazyLock::new(|| {
        let recipient = r"für (?:sie|(?:alle )?neue (?:mitarbeitende|teammitglieder|beschäftigte|mitarbeiter(?:innen)?))";
        let training = r"eine (?:[\p{L}-]+e ){0,2}einarbeitung";
        Regex::new(&format!(
            concat!(
                r"^(?:{recipient} ist {training} vorgesehen|{training} ist vorgesehen|",
                r"(?:wir bieten ihnen|sie erhalten) {training}(?: an)?|",
                r"die einarbeitung (?:dauert|erfolgt|beginnt) [^,;?]+|",
                r"während der einarbeitung begleitet sie [^,;?]+)$"
            ),
            recipient = recipient,
            training = training,
        ))
        .unwrap()
    });
    if !OFFER.is_match(&lower) {
        return None;
    }

    static DURATION: LazyLock<Regex> = LazyLock::new(|| {
        // A start "in two weeks" is not a two-week duration.
        let unit = r"(?:stunden?|tage?n?|wochen?|monate?n?)";
        Regex::new(&format!(
            r"\b(?:\w+(?:tägig|wöchig|monatig)\w*|(?:dauert|dauer von|über) [^,;.!?]*{unit}|{unit} lang)\b"
        )).unwrap()
    });
    static SUPPORT: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\b(?:begleitet|begleitung|mentor(?:in)?|betreut|patin|pate|selbststudium|eigenständig)\b").unwrap()
    });
    let mut time_known = DURATION.is_match(&lower);
    let mut support_known = SUPPORT.is_match(&lower);
    // Look only at related, adjacent details. A probation period or course
    // length elsewhere in the posting does not answer either question.
    for next in job
        .passages
        .iter()
        .skip_while(|p| p.original != sentence)
        .skip(1)
        .take(2)
    {
        if next.excluded || super::private(&next.clean) {
            break;
        }
        let text = next.clean.to_lowercase();
        if !(text.starts_with("die einarbeitung ")
            || text.starts_with("sie dauert ")
            || text.starts_with("sie erfolgt ")
            || text.starts_with("sie findet ")
            || text.starts_with("sie wird ")
            || text.contains("begleitet sie dabei"))
        {
            break;
        }
        if EXCLUDED.is_match(&text) {
            return None;
        }
        time_known |= DURATION.is_match(&text);
        support_known |= SUPPORT.is_match(&text);
    }
    Some(match (time_known, support_known) {
        (true, true) => "Mit welchen Aufgaben beginnt die Einarbeitung?",
        (true, false) => "Wird die Einarbeitung begleitet, und wenn ja, wie?",
        (false, true) => "Wie lange dauert die Einarbeitung?",
        (false, false) => {
            "Wie viel Zeit und welche Unterstützung sind für die Einarbeitung vorgesehen?"
        }
    })
}

fn follow_up(lower: &str, job: &super::Source) -> &'static str {
    if lower.contains("teilzeit") {
        static HOURS: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"\b(?:\d+\s*(?:h|std|(?:wochen)?stunden)|(?:wochen)?stunden\s*(?:betragen|von|ab)?\s*\d+)\b").unwrap()
        });
        static WEEK: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"\b(?:teilzeit\w*|wochenstunden|wöchentlich\w*|(?:pro|in der|je) woche)\b")
                .unwrap()
        });
        static OTHER_HOURS: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"\b(?:fortbildung\w*|weiterbildung\w*|überstunden?|pause\w*|schulung\w*|freistellung\w*|unterricht\w*)\b").unwrap()
        });
        let working_hours = |text: &str| {
            HOURS.is_match(text)
                && (!OTHER_HOURS.is_match(text)
                    || text.contains("wochenstunden")
                    || text.contains("arbeitszeit"))
        };
        let known_elsewhere = || {
            job.passages.iter().any(|other| {
                if other.excluded {
                    return false;
                }
                let text = other.clean.to_lowercase();
                !text.contains("vollzeit")
                    && WEEK.is_match(&text)
                    && working_hours(&text)
                    && !EXCLUDED.is_match(&text)
                    && !super::private(&text)
            })
        };
        if working_hours(lower) || known_elsewhere() {
            return "Auf welche Tage verteilt sich die Arbeitszeit?";
        }
        return "Wie viele Wochenstunden sind für die Teilzeitstelle vorgesehen?";
    }
    if lower.contains("rufbereitschaft") {
        static CYCLE: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(concat!(
                r"\b(?:(?:täg|wöchent|monat|jähr)lich\w*|(?:pro|im|je)\s+(?:tag|woche|monat|jahr)|",
                r"(?:alle|jede\w*|einmal|zweimal|\d+\s*mal)\s+(?:\w+\s+)?(?:tag\w*|woche\w*|monat\w*|jahr\w*))\b"
            )).unwrap()
        });
        if CYCLE.is_match(lower) {
            if job.passages.iter().any(|passage| {
                let text = passage.clean.to_lowercase();
                (text.contains("tausch") || text.contains("vertretung"))
                    && (passage.excluded || EXCLUDED.is_match(&text))
            }) {
                return "Wie früh gibt das Team den Dienstplan für die Rufbereitschaft bekannt?";
            }
            return "Wie lässt sich ein Tausch der Rufbereitschaft im Team vereinbaren?";
        }
        return "Wie häufig fällt die Rufbereitschaft pro Person an?";
    }
    static MOBILE_WORK: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"\b(?:im|ins) home-?office(?:$|[ ,])|",
            r"\b(?:mobiles arbeiten|mobil arbeiten|remote arbeiten|remote ausgeübt|",
            r"remote-arbeit|remote work|arbeiten remote|",
            r"home-?office (?:ist|sind|möglich|nach|an|für|ab|kann|wird|erlaubt|optional))\b"
        ))
        .unwrap()
    });
    if MOBILE_WORK.is_match(lower) {
        return "Wie stimmt das Team ab, wann und wo mobil gearbeitet werden kann?";
    }
    GENERAL
}

pub(super) fn language(term: &str) -> bool {
    matches!(
        term,
        "Deutsch"
            | "Englisch"
            | "Französisch"
            | "Spanisch"
            | "Italienisch"
            | "Niederländisch"
            | "Polnisch"
            | "Türkisch"
            | "Russisch"
            | "Arabisch"
    )
}

fn skill_exercise(topic: &str, lower: &str) -> String {
    let terms = cv::skills(topic);
    if lower.contains(" oder ") || condition(topic) == "Alternative" {
        return "Welche der genannten Möglichkeiten würden Sie wählen und warum?".into();
    }
    let [term] = terms.as_slice() else {
        return "Wie würden Sie an einer praktischen Aufgabe zeigen, dass Sie diese Anforderung erfüllen?".into();
    };
    match term.as_str() {
        _ if language(term) => {
            if lower.contains("lesen")
                || lower.contains("leseverständnis")
                || (lower.contains("verstehen")
                    && ["schriftlich", "anweisung", "texte", "dokument"]
                        .iter()
                        .any(|s| lower.contains(s)))
            {
                return format!(
                    "Wie würden Sie die wichtigsten Angaben in einem Text auf {term} herausarbeiten?"
                );
            }
            if lower.contains("schrift") || lower.contains("schreib") {
                return format!(
                    "Wie würden Sie auf {term} schriftlich erklären, weshalb sich ein Termin verschiebt?"
                );
            }
            if lower.contains("verstehen") || lower.contains("hörverstehen") {
                return format!(
                    "Wenn Sie eine Durchsage auf {term} hören, auf welche Angaben achten Sie zuerst?"
                );
            }
            if lower.contains("mündlich") || lower.contains("sprech") || lower.contains("telefon")
            {
                return format!("Wie würden Sie auf {term} einen Arbeitsablauf mündlich erklären?");
            }
            format!("Wie würden Sie auf {term} nachfragen, wenn ein Arbeitsauftrag unklar ist?")
        }
        "SQL" | "PostgreSQL" | "MySQL" | "SQLite" => {
            format!(
                "Wie würden Sie mit {term} doppelte Einträge finden und das Ergebnis überprüfen?"
            )
        }
        "Excel" => format!(
            "Wie würden Sie in {term} prüfen, ob eine Tabelle unvollständige Zeilen enthält?"
        ),
        _ if condition(topic) == "Wunsch" => {
            format!(
                "Was würden Sie zum Thema {term} zuerst üben und wie würden Sie Ihre Fortschritte prüfen?"
            )
        }
        _ => format!(
            "Wie würden Sie {term} für eine konkrete Aufgabe einsetzen und das Ergebnis prüfen?"
        ),
    }
}

fn task_exercise(topic: &str, lower: &str) -> String {
    // A reference to an inventory or to care can also be the topic
    // of a training course, a manual or a data entry task.
    static COUNT: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(?:bei der inventur zählen sie|sie zählen) (?:die )?bestände\b").unwrap()
    });
    static PLANT_CARE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"^(?:sie pflegen (?:die )?pflanzen|",
            r"(?:zu (?:den|ihren) aufgaben gehört )?(?:die )?pflege (?:von|der) pflanzen)\b"
        ))
        .unwrap()
    });
    if COUNT.is_match(lower) {
        return "Wie würden Sie bei einer Abweichung zwischen Zählung und erfasstem Bestand vorgehen?".into();
    }
    if PLANT_CARE.is_match(lower) {
        return "Woran würden Sie erkennen, welche Pflanzen zuerst Pflege brauchen?".into();
    }

    // Only move the verb in a simple clause with an unambiguous object.
    if let Some((verb, object)) = topic.strip_prefix("Sie ").and_then(|s| s.split_once(' '))
        && verb.ends_with("en")
        && !matches!(
            verb,
            "sollen" | "müssen" | "werden" | "können" | "dürfen" | "möchten"
        )
        && !object.contains([',', ';', ':'])
        && !object.contains(" und ")
        && !object.contains(" oder ")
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
        return match verb {
            "planen" | "koordinieren" | "organisieren" => format!(
                "Wie würden Sie {object} {prefix}{verb}, wenn zwei dringende Anfragen gleichzeitig eingehen?"
            ),
            _ => format!("Worauf würden Sie achten, wenn Sie {object} {prefix}{verb}?"),
        };
    }
    "Was würden Sie zuerst klären und woran würden Sie erkennen, dass die Aufgabe erledigt ist?"
        .into()
}
