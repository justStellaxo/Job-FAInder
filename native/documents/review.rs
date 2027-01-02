//! Text checks and interview preparation. A posting cannot substantiate the applicant’s experience.

use crate::cv;
use crate::model::{Entry, Job, Mode, Profile};
use regex::Regex;
use std::sync::LazyLock;

fn pattern(text: &str) -> Regex {
    Regex::new(text).expect("review pattern")
}

/// Lower-case words between single blanks, so that `contains` compares whole words.
fn words(text: &str) -> String {
    let text = text.to_lowercase();
    let words = text.split(|c: char| !c.is_alphanumeric());
    let mut out = String::from(" ");
    for word in words.filter(|w| !w.is_empty()) {
        out.push_str(word);
        out.push(' ');
    }
    out
}

static OPEN: LazyLock<Regex> = LazyLock::new(|| pattern(r"\[[^\[\]]*\]"));

/// Passages in square brackets that still have to be written.
pub fn placeholders(text: &str) -> Vec<String> {
    OPEN.find_iter(text).map(|m| m.as_str().into()).collect()
}

/// Numbers, degrees and names worth checking, in order of category.
fn terms(text: &str) -> Vec<String> {
    static NUMBER: LazyLock<Regex> = LazyLock::new(|| pattern(r"\d+(?:[.,:/]\d+)*"));
    static DEGREE: LazyLock<Regex> = LazyLock::new(|| {
        pattern(
            r"(?i)\b(?:(bachelor|master|magister|diplom|promotion|promovier|staatsexamen|abitur|fachabitur|matura|meisterbrief|meisterprüfung|gesellenbrief|facharbeiter|fachwirt|betriebswirt|approbation|habilitation|zertifi)\w*|(?:mba|phd|dr|[bm]\. ?(?:sc|eng))\b)",
        )
    });
    static COMPANY: LazyLock<Regex> = LazyLock::new(|| {
        pattern(
            r"(\p{Lu}[\p{L}\d&-]*(?: (?:& )?\p{Lu}[\p{L}\d&-]*){0,4}) (?:GmbH|AG|SE|KG|UG|OHG|Ltd|Inc|e\. ?V\.|Sàrl|SA)\b",
        )
    });
    static PLACE: LazyLock<Regex> = LazyLock::new(|| {
        pattern(
            r"\b(?:bei|Firma|Unternehmen|Universität|Uni|Hochschule|FH|TU)(?: der| dem| den| einem| einer)? (\p{Lu}[\p{L}\d&-]+)",
        )
    });
    // Only inside a sentence: its first word is always capitalised.
    static NAME: LazyLock<Regex> =
        LazyLock::new(|| pattern(r"[\p{Ll}\d,] (\p{Lu}\p{L}+(?: \p{Lu}\p{L}+)+)"));
    static ACRONYM: LazyLock<Regex> =
        LazyLock::new(|| pattern(r"\b\p{Lu}[\p{L}\d]*[\p{Lu}\d][\p{L}\d]*\b"));
    const COMMON: &[&str] = &[
        "Sie",
        "Ihr",
        "Ihre",
        "Ihrem",
        "Ihren",
        "Ihrer",
        "Ihres",
        "Ihnen",
        "Du",
        "Dein",
        "Deine",
        "Euch",
        "Euer",
        "Eure",
        "Bedarf",
        "Fragen",
        "Interesse",
        "Rückfragen",
        "Damen",
        "Herren",
        "GmbH",
        "AG",
        "KG",
        "UG",
        "SE",
        "PDF",
        "IT",
        "EDV",
        "CV",
    ];
    let text = OPEN.replace_all(text, " ");
    let text = cv::normalize(&text);
    let mut found: Vec<String> = Vec::new();
    let mut note = |hit: &str| {
        let hit = hit.trim_matches(|c: char| !c.is_alphanumeric());
        let plain = words(hit);
        if plain.trim().is_empty() || found.iter().any(|f| words(f).contains(&plain)) {
            return;
        }
        found.push(hit.into());
    };
    for hit in NUMBER.find_iter(&text) {
        note(hit.as_str());
    }
    for hit in DEGREE.captures_iter(&text) {
        if !hit[0].to_lowercase().starts_with("diplomat") {
            note(&hit[0]);
        }
    }
    for line in text.lines() {
        let names = COMPANY.captures_iter(line).chain(PLACE.captures_iter(line));
        for hit in names.chain(NAME.captures_iter(line)) {
            let mut parts: Vec<_> = hit[1]
                .split(' ')
                .skip_while(|p| COMMON.contains(p))
                .collect();
            if parts.last().is_some_and(|p| COMMON.contains(p)) {
                parts.pop();
            }
            // "Ihre Firma" is no name, "Beispielwerke" is one.
            if parts.len() > 1 || !hit[1].contains(' ') {
                note(&parts.join(" "));
            }
        }
        // Headings in capitals are no abbreviations.
        if !line.chars().any(char::is_lowercase) {
            continue;
        }
        for hit in ACRONYM.find_iter(line) {
            let hit = hit.as_str();
            if !COMMON.contains(&hit) && !hit.ends_with("Innen") && !hit.ends_with("In") {
                note(hit);
            }
        }
    }
    found
}

/// Known skills the documents mention but the CV does not, even if the posting asks for them.
fn missing_skills(text: &str, own: &[String]) -> Vec<String> {
    let mut skills = cv::skills(&OPEN.replace_all(text, " "));
    skills.retain(|skill| !own.contains(skill));
    skills
}

mod evidence;
#[cfg(test)]
pub use evidence::evidence;
pub use evidence::{CvFacts, Evidence, evidence_for};
pub(crate) use evidence::{PersonalPositions, personal_positions};

/// What the posting asks for, with the passage. Whether it is mandatory is for the reader.
pub fn requirements(job: &str) -> Vec<(&'static str, String)> {
    static ITEMS: LazyLock<Vec<(&'static str, Regex)>> = LazyLock::new(|| {
        [
            ("Anschreiben", r"(?i)\b(?:anschreiben|motivationsschreiben|cover letter)"),
            (
                "Zeugnisse",
                r"(?i)\b(?:arbeits|schul|abschluss|ausbildungs|hochschul)?zeugniss?e?n?\b|\bcertificates\b",
            ),
            (
                "Gehaltsvorstellung",
                r"(?i)\b(?:gehalts|lohn|vergütungs)(?:vorstellung|wunsch|erwartung)|\bsalary (?:expectation|requirement)",
            ),
            (
                "Eintrittstermin",
                r"(?i)\b(?:frühest\w*|mögliche\w*|gewünschte\w*)\s+(?:eintritt|start|beginn)|\beintritts(?:termin|datum)|\bkündigungsfrist|\b(?:earliest|possible) (?:start|starting) date|\bnotice period",
            ),
            (
                "Führerschein",
                r"(?i)\b(?:pkw-)?(?:führerschein|fahrerlaubnis)|\bdriv(?:ing|er['’]?s) licen[cs]e",
            ),
            (
                "Arbeitsproben",
                r"(?i)\barbeitsprobe|\bportfolio(?:link|mappe)?\b|\bwork samples?\b",
            ),
            ("Führungszeugnis", r"(?i)\bführungszeugnis|\bcriminal record"),
        ]
        .map(|(name, text)| (name, pattern(text)))
        .into()
    });
    ITEMS
        .iter()
        .filter_map(|(name, item)| {
            let hit = item.find(job)?;
            Some((*name, around(job, hit.start(), hit.end())))
        })
        .collect()
}

/// The sentence or line around a hit, shortened to about 160 characters.
fn around(text: &str, start: usize, end: usize) -> String {
    const SIDE: usize = 80;
    let before = &text[..start];
    let from = before
        .rfind(['\n', '!', '?'])
        .max(before.rfind(". ").map(|i| i + 1))
        .map_or(0, |i| i + 1);
    let to = text[end..]
        .find(['\n', '!', '?'])
        .into_iter()
        .chain(text[end..].find(". "))
        .min()
        .map_or(text.len(), |i| end + i);
    let left: Vec<char> = text[from..start].chars().rev().take(SIDE).collect();
    let right: String = text[end..to].chars().take(SIDE).collect();
    let cut = |whole: &str, kept: usize| {
        if whole.chars().count() > kept {
            "…"
        } else {
            ""
        }
    };
    format!(
        "{}{}{}{right}{}",
        cut(&text[from..start], SIDE),
        left.into_iter().rev().collect::<String>().trim_start(),
        &text[start..end],
        cut(&text[end..to], SIDE)
    )
    .trim()
    .into()
}

/// Lines below headings such as "Dein Profil" or "Anforderungen".
fn asked(job: &str) -> Vec<&str> {
    static TITLE: LazyLock<Regex> = LazyLock::new(|| {
        pattern(
            r"(?i)anforderung|qualifikation|\b(?:dein|ihr)\s+profil|bring(?:st|en)\b.{0,12}\bmit\b|voraussetzung|requirements|your profile|what you bring",
        )
    });
    let mut out = Vec::new();
    let mut inside = false;
    let mut listed = false;
    for line in job.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let item = cv::bullet(line);
        if item.is_none() && line.chars().count() <= 60 && TITLE.is_match(line) {
            (inside, listed) = (true, false);
        } else if inside {
            // After a list any other line starts the next section.
            if item.is_none() && (listed || line.ends_with(':')) {
                inside = false;
                continue;
            }
            listed |= item.is_some();
            out.push(item.unwrap_or(line));
        }
    }
    out.retain(|l| (10..=200).contains(&l.chars().count()));
    out.truncate(8);
    out
}

#[cfg(test)]
pub fn questions(job: &Job, cv: &str, confirmed: &[String]) -> Vec<String> {
    questions_for(job, cv, confirmed, &mut None)
}

/// Questions for preparing an interview, built from the texts without any service.
pub fn questions_for(
    job: &Job,
    cv: &str,
    confirmed: &[String],
    facts: &mut Option<CvFacts>,
) -> Vec<String> {
    let text = job.text();
    let sources = CvFacts::of(facts, cv, confirmed).passages();
    let mut skills = cv::skills(&text);
    for name in confirmed {
        if !skills.contains(name) && cv::skill_source(&text, name).is_some() {
            skills.push(name.clone());
        }
    }
    let mut out: Vec<String> = asked(&job.description)
        .into_iter()
        .map(|line| {
            tr_format!(
                "What evidence supports “{line}”?",
                "Womit belegst du „{line}“?"
            )
        })
        .collect();
    for skill in skills.into_iter().take(20 - out.len()) {
        if sources.conflicting.contains(&skill) {
            out.push(tr_format!(
                "Conflicting resume details. Which statement about {skill} is current?",
                "Widersprüchliche Angaben im Lebenslauf. Welche Angabe zu {skill} gilt aktuell?"
            ));
            continue;
        }
        let quote = sources
            .known
            .iter()
            .find(|(s, _)| s == &skill)
            .map(|(_, line)| line.as_str())
            .filter(|line| !line.is_empty());
        match (confirmed.contains(&skill), quote) {
            (true, Some(line)) => {
                out.push(tr_format!("{skill} · Confirmed in profile · Resume “{line}”", "{skill} · Im Profil bestätigt · Lebenslauf „{line}“"));
                out.push(tr_format!("What example shows your experience with {skill}?", "Welches Beispiel zeigt deine Erfahrung mit {skill}?"));
            }
            (true, None) => out.push(tr_format!("{skill} · Confirmed in profile, no current source. Which example fits the job?", "{skill} · Im Profil bestätigt, ohne aktuelle Fundstelle. Welches Beispiel passt zur Stelle?")),
            (false, Some(line)) => out.push(tr_format!("{skill} · Your resume says “{line}”. What example fits this job?", "{skill} · Eigene Angabe im Lebenslauf „{line}“. Welches Beispiel passt zur Stelle?")),
            (false, None) => out.push(tr_format!("The listing mentions {skill}. Your experience is unverified. What training is available?", "{skill} steht in der Anzeige. Eigene Erfahrung ist nicht belegt. Welche Einarbeitung ist vorgesehen?")),
        }
    }
    out.push(tr_format!(
        "Why {}?",
        "Warum {}?",
        if job.company.trim().is_empty() {
            tr!("this company", "dieses Unternehmen")
        } else {
            job.company.trim()
        }
    ));
    // Open points of the posting are questions to the employer.
    let details = &job.details;
    for (open, question) in [
        (
            details.salary.is_empty(),
            tr!(
                "What is the salary range?",
                "Rückfrage: Welcher Gehaltsrahmen ist vorgesehen?"
            ),
        ),
        (
            details.contract.is_empty(),
            tr!(
                "Is this a permanent position? How many hours per week?",
                "Rückfrage: Ist die Stelle unbefristet, mit wie vielen Stunden?"
            ),
        ),
        (
            job.mode() == Mode::Unknown,
            tr!(
                "How much of the work is on-site and how much can be remote?",
                "Rückfrage: Wie viel Arbeit ist vor Ort nötig, wie viel mobil möglich?"
            ),
        ),
    ] {
        if open {
            out.push(question.into());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const CV: &str = "Alex Muster\n2019 – 2024 Entwicklerin, Beispiel Werke GmbH\nBachelor of Science, Hochschule Musterstadt\nRust, PostgreSQL, 30 Projekte";

    #[test]
    fn unsupported_claims_are_listed_once() {
        let job = "Nordlicht Beispiel GmbH sucht Rust Developer mit 5 Jahren Erfahrung";
        let letter = "Guten Tag,\n\nseit 2019 arbeite ich bei Beispiel Werke an 30 Projekten. Meinen Bachelorabschluss habe ich an der Hochschule Musterstadt gemacht, die 5 Jahre erfülle ich.\n[Noch 99 offen]";
        let claims = |text: &str, cv: &str| {
            let e = Entry {
                letter: text.into(),
                job: Job {
                    description: job.into(),
                    ..Default::default()
                },
                ..Default::default()
            };
            let p = Profile {
                cv: cv.into(),
                ..Default::default()
            };
            evidence(&e, &p, chrono::Local::now().date_naive())
        };
        let report = claims(letter, CV);
        assert_eq!(report.posting, ["5"]);
        assert!(report.missing.is_empty());
        let letter = "Seit 2017 leite ich 45 Personen bei Erfunden AG. Als Master of Arts habe ich mit Kim Neumann gearbeitet, davor bei Phantasia. Das SCADA-System kenne ich seit 2017. Bei Fragen melden Sie sich, bei Bedarf rufe ich an. Meine Arbeit überzeugt Ihre Firma.";
        assert_eq!(
            claims(letter, CV).missing,
            [
                "2017",
                "45",
                "Master",
                "Erfunden",
                "Phantasia",
                "Kim Neumann",
                "SCADA"
            ]
        );
        // Part of a number or name is no evidence.
        assert_eq!(claims("Rund 300 Projekte", CV).missing, ["300"]);
        assert!(
            claims("diplomatisch, promptes Handeln, Drucker", CV)
                .missing
                .is_empty()
        );
        assert!(claims("BERUFSERFAHRUNG\nPROJEKTE", "").missing.is_empty());
    }

    #[test]
    fn exact_cv_sentences_are_accepted_but_a_number_in_a_different_context_is_not() {
        let p = Profile {
            cv: "5 Projekte abgeschlossen. Master in Informatik.\nRust und SQL\nKeine Erfahrung mit Docker".into(),
            ..Default::default()
        };
        let mut e = Entry {
            draft: p.cv.clone(),
            letter: "Master in Informatik. Ich nutze Rust und SQL.".into(),
            ..Default::default()
        };
        let review = |e: &Entry| evidence(e, &p, chrono::Local::now().date_naive());
        let original = review(&e);
        assert!(
            original
                .statements
                .iter()
                .all(|s| s.confirmations.is_empty()),
            "{:?} {:?}",
            cv::sources(&p.cv),
            original
                .statements
                .iter()
                .map(|s| (&s.text, &s.notes, &s.confirmations))
                .collect::<Vec<_>>()
        );
        assert!(original.posting.is_empty() && original.missing.is_empty());
        e.letter
            .push_str(" Ich habe 5 Jahre Erfahrung mit Rust. Ich nutze Docker.");
        let changed = review(&e);
        let pending: Vec<_> = changed
            .statements
            .iter()
            .filter(|s| !s.confirmations.is_empty())
            .map(|s| s.text.as_str())
            .collect();
        assert_eq!(
            pending,
            ["Ich habe 5 Jahre Erfahrung mit Rust.", "Ich nutze Docker."]
        );
        assert_eq!(changed.skills, ["Docker"]);
    }

    #[test]
    fn skills_the_posting_wants_are_no_evidence() {
        assert_eq!(
            missing_skills("Rust und Docker [Kafka?]", &cv::own_skills(CV)),
            ["Docker"]
        );
    }

    #[test]
    fn requirements_come_with_their_passage() {
        let job = "Wir freuen uns auf dich. Bitte sende uns Lebenslauf, Zeugnisse und deine Gehaltsvorstellung bis Mai. Danke!\nFührerschein Klasse B\nEin erweitertes Führungszeugnis ist nötig";
        let found = requirements(job);
        let names: Vec<_> = found.iter().map(|f| f.0).collect();
        assert_eq!(
            names,
            [
                "Zeugnisse",
                "Gehaltsvorstellung",
                "Führerschein",
                "Führungszeugnis"
            ]
        );
        assert_eq!(
            found[0].1,
            "Bitte sende uns Lebenslauf, Zeugnisse und deine Gehaltsvorstellung bis Mai"
        );
        assert_eq!(found[2].1, "Führerschein Klasse B");
        assert!(requirements("Start zum nächstmöglichen Zeitpunkt. Faire Vergütung.").is_empty());
        let long = format!("{} Portfolio {}", "ä".repeat(300), "ö".repeat(300));
        let quote = &requirements(&long)[0].1;
        assert!(quote.starts_with('…') && quote.ends_with('…') && quote.chars().count() < 180);
    }

    #[test]
    fn questions_come_from_gaps_and_requirements() {
        let job = Job {
            company: "Beispiel GmbH".into(),
            description: "Aufgaben:\n- Dienste betreuen\nDein Profil\n- Erfahrung mit Rust und Docker\n- Freude an Teamarbeit\nWir bieten\n- Obstkorb für alle".into(),
            ..Default::default()
        };
        let all = questions(&job, CV, &["Rust".into()]);
        assert_eq!(all[0], "Womit belegst du „Erfahrung mit Rust und Docker“?");
        assert!(
            !all.iter()
                .any(|q| q.contains("Obstkorb") || q.contains("betreuen"))
        );
        assert!(all.contains(&"Welches Beispiel zeigt deine Erfahrung mit Rust?".into()));
        assert!(
            all.iter()
                .any(|q| q.starts_with("Docker steht in der Anzeige"))
        );
        assert!(all.iter().any(|q| q.contains("Gehaltsrahmen")));
        assert!(
            questions(&job, "", &[])
                .iter()
                .all(|q| !q.contains("nicht im Lebenslauf"))
        );
    }

    #[test]
    fn interview_never_assumes_unconfirmed_experience() {
        let job = Job {
            description: "Rust und Kafka".into(),
            ..Default::default()
        };
        for cv in ["", "Rust"] {
            let text = questions(&job, cv, &[]).join("\n");
            assert!(!text.contains("deine Erfahrung mit"));
            assert!(text.contains("Kafka steht in der Anzeige. Eigene Erfahrung ist nicht belegt"));
            if !cv.is_empty() {
                assert!(text.contains("Rust · Eigene Angabe im Lebenslauf „Rust“"));
            }
        }
        let text = questions(&job, "", &["Rust".into()]).join("\n");
        assert!(text.contains("Rust · Im Profil bestätigt, ohne aktuelle Fundstelle"));
        assert!(!text.contains("deine Erfahrung mit"));
    }
}
