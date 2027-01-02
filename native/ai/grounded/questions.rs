//! Questions are exercises, not assertions about qualifications or company policy.
//! The complete, verified sentence is already shown directly above each question.
use super::{Category, EXCLUDED, LazyLock, Regex, condition, cv};

fn general_question() -> &'static str {
    tr!(
        "How does this affect your team’s day-to-day work?",
        "Wie wirkt sich das im Arbeitsalltag Ihres Teams aus?"
    )
}

pub(super) fn question(category: Category, sentence: &str, job: &super::Source) -> String {
    let topic = cv::bullet(sentence)
        .unwrap_or(sentence)
        .trim_end_matches(['.', '!', '?']);
    let lower = topic.to_lowercase();
    if EXCLUDED.is_match(&lower) {
        if category == Category::Question
            && (lower.contains("teilzeit") || lower.contains("rufbereitschaft"))
        {
            return tr!(
                "What hours does this role involve?",
                "Welche Arbeitszeiten sind für diese Stelle vorgesehen?"
            )
            .into();
        }
        return tr!(
            "What does this constraint mean for daily work?",
            "Was bedeutet diese Einschränkung für die tägliche Arbeit?"
        )
        .into();
    }
    match category {
        Category::Question => {
            let general = follow_up(&lower, job);
            match cv::skills(topic).as_slice() {
                // "Rust is a plus" says nothing about its purpose there.
                [term]
                    if general == general_question()
                        && matches!(condition(topic), "Pflicht" | "Wunsch") =>
                {
                    tr_format!(
                        "How do you use {term} in everyday work?",
                        "Wofür wird {term} im Arbeitsalltag gebraucht?"
                    )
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
        (true, true) => tr!(
            "What tasks does onboarding start with?",
            "Mit welchen Aufgaben beginnt die Einarbeitung?"
        ),
        (true, false) => tr!(
            "Is there a mentor during onboarding? How does that work?",
            "Wird die Einarbeitung begleitet, und wenn ja, wie?"
        ),
        (false, true) => tr!(
            "How long is onboarding?",
            "Wie lange dauert die Einarbeitung?"
        ),
        (false, false) => {
            tr!(
                "How much time and support do you offer for onboarding?",
                "Wie viel Zeit und welche Unterstützung sind für die Einarbeitung vorgesehen?"
            )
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
            return tr!(
                "Which days would I work?",
                "Auf welche Tage verteilt sich die Arbeitszeit?"
            );
        }
        return tr!(
            "How many hours per week is this part-time job?",
            "Wie viele Wochenstunden sind für die Teilzeitstelle vorgesehen?"
        );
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
                return tr!(
                    "How far ahead does the team publish the on-call schedule?",
                    "Wie früh gibt das Team den Dienstplan für die Rufbereitschaft bekannt?"
                );
            }
            return tr!(
                "How do team members swap on-call shifts?",
                "Wie lässt sich ein Tausch der Rufbereitschaft im Team vereinbaren?"
            );
        }
        return tr!(
            "How often is each person on call?",
            "Wie häufig fällt die Rufbereitschaft pro Person an?"
        );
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
        return tr!(
            "How does the team agree on when and where to work remotely?",
            "Wie stimmt das Team ab, wann und wo mobil gearbeitet werden kann?"
        );
    }
    general_question()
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
        return tr!(
            "Which of these options would you choose and why?",
            "Welche der genannten Möglichkeiten würden Sie wählen und warum?"
        )
        .into();
    }
    let [term] = terms.as_slice() else {
        return tr!("How would you demonstrate this requirement in practice?", "Wie würden Sie an einer praktischen Aufgabe zeigen, dass Sie diese Anforderung erfüllen?").into();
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
                return tr_format!(
                    "How would you identify the main points in a text in {term}?",
                    "Wie würden Sie die wichtigsten Angaben in einem Text auf {term} herausarbeiten?"
                );
            }
            if lower.contains("schrift") || lower.contains("schreib") {
                return tr_format!(
                    "How would you write a message in {term} explaining a delay?",
                    "Wie würden Sie auf {term} schriftlich erklären, weshalb sich ein Termin verschiebt?"
                );
            }
            if lower.contains("verstehen") || lower.contains("hörverstehen") {
                return tr_format!(
                    "When hearing an announcement in {term}, what do you listen for first?",
                    "Wenn Sie eine Durchsage auf {term} hören, auf welche Angaben achten Sie zuerst?"
                );
            }
            if lower.contains("mündlich") || lower.contains("sprech") || lower.contains("telefon")
            {
                return tr_format!(
                    "How would you explain a work process aloud in {term}?",
                    "Wie würden Sie auf {term} einen Arbeitsablauf mündlich erklären?"
                );
            }
            tr_format!(
                "How would you ask for clarification in {term}?",
                "Wie würden Sie auf {term} nachfragen, wenn ein Arbeitsauftrag unklar ist?"
            )
        }
        "SQL" | "PostgreSQL" | "MySQL" | "SQLite" => {
            tr_format!(
                "How would you find duplicate entries with {term} and verify the result?",
                "Wie würden Sie mit {term} doppelte Einträge finden und das Ergebnis überprüfen?"
            )
        }
        "Excel" => tr_format!(
            "How would you check for incomplete rows in a table using {term}?",
            "Wie würden Sie in {term} prüfen, ob eine Tabelle unvollständige Zeilen enthält?"
        ),
        _ if condition(topic) == "Wunsch" => {
            tr_format!(
                "What would you practice first for {term}, and how would you track your progress?",
                "Was würden Sie zum Thema {term} zuerst üben und wie würden Sie Ihre Fortschritte prüfen?"
            )
        }
        _ => tr_format!(
            "How would you use {term} for a specific task and check the result?",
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
        return tr!(
            "How would you handle a discrepancy between an inventory count and the records?",
            "Wie würden Sie bei einer Abweichung zwischen Zählung und erfasstem Bestand vorgehen?"
        )
        .into();
    }
    if PLANT_CARE.is_match(lower) {
        return tr!(
            "How would you decide which plants need care first?",
            "Woran würden Sie erkennen, welche Pflanzen zuerst Pflege brauchen?"
        )
        .into();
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
            "planen" | "koordinieren" | "organisieren" => tr_format!(
                "How would you prioritize “{object} {prefix}{verb}” if two urgent requests arrived at once?",
                "Wie würden Sie {object} {prefix}{verb}, wenn zwei dringende Anfragen gleichzeitig eingehen?"
            ),
            _ => tr_format!(
                "What would you watch for when performing this task: “{object} {prefix}{verb}”?",
                "Worauf würden Sie achten, wenn Sie {object} {prefix}{verb}?"
            ),
        };
    }
    tr!(
        "What would you clarify first, and how would you know the task was complete?",
        "Was würden Sie zuerst klären und woran würden Sie erkennen, dass die Aufgabe erledigt ist?"
    )
    .into()
}
