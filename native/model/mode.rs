use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Mode {
    Remote,
    Hybrid,
    Onsite,
    Unknown,
}

macro_rules! pattern {
    ($name:ident, $($part:expr),+) => {
        static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new(concat!($($part),+)).unwrap());
    };
}

pattern!(
    LIMITED,
    r"\b(?:(?:kein|nicht|not|no|non)(?:e|en|es|er|em)? (?:fully|100 ?%|ganz|voll|vollständig\w*|komplett\w*|rein\w*|ausschließlich|nur|only|just) (?:im |a )?(?:remote|home ?office)",
    // "Vollständiges Homeoffice ist nicht möglich" leaves some of it open.
    r"|(?:100 ?%|voll\w*|komplett\w*|rein\w*|ausschließlich\w*|fully|full) (?:home ?office|remote)(?: \w+){0,4} (?:nicht|not) (?:möglich|vorgesehen|possible|available))\b"
);
// The same terms can be ruled out before or after the work arrangement.
macro_rules! flexible {
    () => {
        r"(?:remote|hybrid\w*|home ?office\w*|mobil(?:e[rns]?)? ?arbeit\w*|telearbeit|telework|telecommut\w*|work(?:ing)? from home|arbeit\w* von zu ?hause)"
    };
}
// End an explicit offer before a second clause about another benefit.
// Leave joint denials such as "Homeoffice und Teilzeit nicht möglich" intact.
pattern!(
    OFFER_END,
    r"\b(?:möglich|vorgesehen|gestattet|erlaubt|angeboten|verfügbar|zulässig|possible|available|allowed|offered|permitted) ",
    r"(?:und|aber|jedoch|and|but)\b"
);
pattern!(
    NEGATED,
    r"\b(?:(?:kein(?:e|en|es|er|em|erlei)?|nicht|no|not|ohne|without) (?:möglichkeit (?:zum|zur|für|auf|von) |im |in |für |a |any |eligible for )?",
    flexible!(),
    r"|0 ?(?:%|prozent|percent|tage?|days?) ",
    flexible!(),
    // Never cross a sentence, comma or the end of a list item.
    r"|",
    flexible!(),
    r"(?: \w+){0,7}(?: | *[:(] *)(?:nicht|not) (?:möglich|vorgesehen|gestattet|erlaubt|angeboten|anbieten|an|umsetzbar|realisierbar|machbar|verfügbar|zulässig|geeignet|possible|available|allowed|offered|offer|permitted|an option)",
    r"|",
    flexible!(),
    r"(?: \w+){0,3} (?:besteht|gibt es) (?:leider |hier )?nicht",
    r"|",
    flexible!(),
    r"(?: work| arbeit\w*)?(?: is| ist| option)?(?: (?:leider|derzeit|hier|aktuell|generell|grundsätzlich|bei uns|für diese stelle|in dieser position)){0,3}(?: | *[:(] *)(?:ausgeschlossen|entfällt|nein|no|0 ?(?:tage?|days?|prozent|percent)))\b",
    r"|\b",
    flexible!(),
    r"(?: ?anteil\w*| quote)? *[:(]? *0 ?%",
    r"|\bremote(?: ?anteil\w*| quote) *[:(] *(?:nein|no|kein\w*|0 ?(?:prozent|percent))\b"
);
pattern!(
    HYBRID,
    r"\b(?:hybrid\w*(?: \w+)? (?:arbeit\w*|work\w*|model\w*|office|büro|remote|home ?office|role|position|policy|setup|schedule|team\w*|möglich)",
    r"|(?:teilweise|partly|partially|teils|gelegentlich|occasional\w*|anteilig) (?:im )?(?:remote|home ?office)",
    r"|(?:[1-4]|ein(?:en|em)?|zwei|drei|vier|one|two|three|four) (?:tage?n?|days?)(?: ?(?:pro|die|per|a|in der|/) ?(?:woche|week))? (?:im |in |from |of |the |in the |working )?(?:home ?office|remote|mobil\w*|office|büro|vor ort|on ?site|in person|von zu ?hause|from home)",
    // "2 Homeoffice-Tage", "60 % Homeoffice", "alternierende Telearbeit"
    r"|(?:[1-46-9]|1\d|zwei|drei|vier|two|three|four) (?:home ?office|remote) ?(?:tage?n?|days?)",
    r"|[1-9]\d? ?(?:%|prozent|percent) (?:im |in |der arbeitszeit im )?(?:home ?office|remote|mobil\w*)",
    r"|(?:home ?office|remote)(?: ?anteil\w*| quote)?(?: von)?(?: bis zu| up to)? \(?[1-9]\d? ?(?:prozent|percent)",
    r"|alternierende telearbeit",
    r"|(?:home ?office|remote) *[:(] *(?:ja|yes)[ ,;:(]+(?:bis zu |up to )?(?:[1-4]|ein(?:en|em)?|zwei|drei|vier|one|two|three|four) (?:tage?n?|days?)",
    r"|(?:home ?office|remote):? (?:an |bis zu |up to |for )?(?:[1-4]|ein(?:en|em)?|zwei|drei|vier|one|two|three|four) (?:tage?n?|days?))\b"
);
// A percent sign ends no word, so this needs its own pattern.
pattern!(
    SHARE,
    r"\b(?:home ?office|remote)(?: ?anteil\w*| quote)?(?: von)?:? ?\(?(?:bis zu |up to |ca\.? )?[1-9]\d? ?%"
);
pattern!(
    REMOTE,
    r"(?:\b(?:home ?office(?:möglichkeit(?:en)?|regelung(?:en)?)?|mobil(?:e[rns]?)? ?arbeit\w*|mobile ?office|mobile work\w*|telearbeit\w*|work(?:ing)? from home|arbeit\w* von zu ?hause|telecommut\w*|telework\w*|ortsunabhängig\w*",
    r"|(?:fully|full|completely|voll(?:ständig)?|komplett|rein|ausschließlich|deutschlandweit|europaweit|auch|oder|or|gerne|work|working|arbeite\w*) remote(?:ly)?",
    r"|remote (?:möglich|arbeit\w*|work|working|first|only|role|job|jobs|position|option|options|stelle|oder|or|innerhalb|within|deutschlandweit|europaweit|friendly))\b",
    r"|100 ?% ?remote\b|\bremote (?:is |ist )(?:possible|möglich)\b|(?:location|ort) ?: ?remote\b|\b(?:role|position|job|stelle|tätigkeit) (?:is|will be|ist) remote\b|\barbeite\w* von überall\b)"
);
// "Remote-Anteil: 100 %" and "Remote: ja" as fields of a posting.
pattern!(
    FIELD,
    r"\b(?:remote|home ?office)(?: ?anteil\w*| quote)? *[:(]? *(?:100 ?(?:%|prozent\b|percent\b)|[:(] *(?:ja|yes)\b)"
);
pattern!(
    WAIVED_PRESENCE,
    r"\b(?:(?:kein(?:e|en|er|es|em)?|ohne) (?:präsenz(?:pflicht)?|büropflicht)(?: vor ort)?",
    r"|(?:präsenz(?:pflicht)?|büropflicht)(?: im büro| vor ort)?(?: ist)? nicht (?:erforderlich|nötig|notwendig|vorgeschrieben))\b"
);
pattern!(
    OFFICE,
    r"(?:\b(?:präsenz(?:pflicht|arbeit|stelle|kultur)|büropflicht|(?:ausschließlich|nur|vollzeit|teilzeit|präsenz|arbeit\w*|tätigkeit|mitarbeit|fully|only|work|working|100 ?%) (?:on ?site|in office|vor ort|in präsenz)",
    r"|(?:on ?site|in office) (?:role|position|work|working|only|job|required|presence|\d days?))\b)"
);
// Single words decide only in titles, places and other short statements.
pattern!(BARE_HYBRID, r"\bhybrid\w*\b");
pattern!(BARE_REMOTE, r"\bremote\b");
pattern!(
    BARE_OFFICE,
    r"\b(?:vor ort|präsenz\w*|on ?site|in office)\b"
);
pattern!(
    UNRELATED,
    r"\b(?:(?:home ?office|work from home) (?:set ?up|stipend|equipment|budget|allowance|essentials|ausstattung)|remote (?:sensing|access|desktop|zugriff\w*|support|wartung|server\w*|control|monitoring|diagnos\w*|hands|shell|system\w*|device\w*|teams?|colleagues|kolleg\w*|procedure\w*|verbindung\w*|zugang|sites?|locations?|standort\w*)",
    r"|hybrid(?:e|er|es|en)? ?(?:cloud\w*|app\w*|it|infra\w*|fahrzeug\w*|antrieb\w*|motor\w*|vehicle\w*|mobile|system\w*)",
    r"|[/:*]in office|in office (?:management|manager\w*|365|anwendungen)",
    r"|(?:online|web|markt|digitale?|social media|marken) präsenz\w*",
    r"|(?:kunden|kundinnen|customers?|clients?) (?:vor ort|on ?site)|vor ort (?:beim|bei|service)|on ?site (?:at|gym|parking|service))\b"
);

// "Remote: ja/nein" is a form without an answer.
pattern!(
    UNANSWERED,
    r"\b(?:remote|home ?office) *[:(] *(?:ja|yes) ?/ ?(?:nein|no)\b"
);
// Setting up home offices or serving people there is a duty, not an offer.
// ADDRESSED keeps "Wir richten dir einen Homeoffice-Arbeitsplatz ein".
pattern!(
    DUTY,
    r"\b(?:(?:einricht\w*|richte\w*|ausstatt\w*|statte\w*|betreu\w*|wartung|warte\w*|installi\w*|installation|konfigur\w*|administr\w*|support|set up|setup|equip\w*|maintain\w*)(?: \w+){0,4} (?:home ?office|remote) ?(?:arbeits)?(?:pl[aä]tz\w*|workplaces?)(?: \w+){0,3}",
    r"|(?:home ?office|remote) ?(?:arbeits)?pl[aä]tz\w*(?: \w+){0,3} (?:einricht\w*|einzurichten|ausstatt\w*|auszustatten|betreu\w*|wart\w*|install\w*|konfigur\w*)",
    r"|(?:kunden|kundinnen|kundschaft|mandanten|mandantinnen|customers|clients)(?:, (?:die|who))?(?: \w+){0,4} (?:(?:im |in |from )?(?:home ?office|home)|remote)(?: \w+)?)\b"
);
pattern!(
    ADDRESSED,
    r"\b(?:dir|dich|dein\w*|ihnen|ihr\w*|wir|ich|you|your|we|möglich|vorhanden|verfügbar|available)\b"
);

// Normalize horizontal space and dashes without joining separate statements.
pattern!(SPACING, r"[\p{Zs}\t\-–‑—]{2,}|[\t\-–‑—\u{a0}]");

/// Bytes at the start of a long text that are treated like a title.
const HEAD: usize = 120;

impl Mode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Remote => "Remote möglich",
            Self::Hybrid => "Hybrid",
            Self::Onsite => "Vor Ort",
            Self::Unknown => "Arbeitsmodell unklar",
        }
    }

    pub fn detect(text: &str) -> Self {
        // Short statements are read as a whole, long ones by their beginning.
        let mut cut = if text.len() <= 2 * HEAD {
            text.len()
        } else {
            HEAD
        };
        while !text.is_char_boundary(cut) {
            cut += 1;
        }
        Self::from_parts(&text[..cut], text)
    }

    /// `head` is a title, place or short statement, `text` everything known. A lone
    /// "remote" somewhere in a long text decides nothing; contradictions stay unknown.
    pub fn from_parts(head: &str, text: &str) -> Self {
        let clean = |s: &str| {
            let lower = s.to_lowercase();
            let s = SPACING.replace_all(&lower, " ");
            let s = OFFER_END.replace_all(&s, "$0 ·");
            let s = WAIVED_PRESENCE.replace_all(&s, " · ");
            let s = UNRELATED.replace_all(&s, " · ");
            let s = UNANSWERED.replace_all(&s, " · ");
            DUTY.replace_all(&s, |hit: &regex::Captures| {
                if ADDRESSED.is_match(&hit[0]) {
                    hit[0].to_owned()
                } else {
                    " · ".into()
                }
            })
            .into_owned()
        };
        let (head, text) = (clean(head), clean(text));
        let limited = LIMITED.is_match(&text);
        let text = LIMITED.replace_all(&text, " · ");
        let negated = NEGATED.is_match(&text);
        let text = NEGATED.replace_all(&text, " · ");
        let head = LIMITED.replace_all(&head, " · ");
        let head = NEGATED.replace_all(&head, " · ");
        // A pasted posting may consist of a label alone. Only full lines
        // count here, never a passing mention such as "Kunden vor Ort".
        pattern!(
            LABEL,
            r"(?m)^[ \t]*(?:(?:arbeitsmodell|arbeitsort|workplace|work model) *: *)?",
            r"(vor ort|präsenz|on ?site|in office|remote|hybrid)[. \t\r]*$"
        );
        let (mut remote_line, mut hybrid_line, mut office_line) = (false, false, false);
        for found in LABEL.captures_iter(&text) {
            match &found[1] {
                "remote" => remote_line = true,
                "hybrid" => hybrid_line = true,
                _ => office_line = true,
            }
        }
        let hybrid = hybrid_line
            || limited
            || HYBRID.is_match(&text)
            || SHARE.is_match(&text)
            || BARE_HYBRID.is_match(&head);
        let remote = remote_line
            || REMOTE.is_match(&text)
            || FIELD.is_match(&text)
            || BARE_REMOTE.is_match(&head);
        let office = office_line || OFFICE.is_match(&text) || BARE_OFFICE.is_match(&head);
        match (hybrid, remote, office, negated) {
            (true, ..) => Self::Hybrid,
            (_, true, _, true) => Self::Unknown,
            (_, true, true, _) => Self::Hybrid,
            (_, true, ..) => Self::Remote,
            (_, _, true, _) | (.., true) => Self::Onsite,
            _ => Self::Unknown,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Mode::*, *};

    fn check(cases: &[(Mode, &[&str])], wrap: impl Fn(&str) -> String) {
        for (expected, examples) in cases {
            for s in *examples {
                assert_eq!(Mode::detect(&wrap(s)), *expected, "{s}");
            }
        }
    }

    #[test]
    fn bilingual_work_modes() {
        for (expected, examples) in [
            (
                Remote,
                vec![
                    "Homeoffice möglich",
                    "Home Office",
                    "Home-Office",
                    "mobiles Arbeiten",
                    "Remote",
                    "100% remote",
                    "work from home",
                    "telecommute",
                    "telework",
                    "ortsunabhängig",
                ],
            ),
            (
                Hybrid,
                vec![
                    "2 Tage Homeoffice",
                    "3 Tage im Home-Office",
                    "Hybrid",
                    "Hybrides Modell",
                    "teilweise remote",
                    "partly remote",
                    "1 day remote",
                    "remote 2 days",
                    "vor Ort und Homeoffice",
                ],
            ),
            (
                Onsite,
                vec![
                    "kein Homeoffice",
                    "Homeoffice nicht möglich",
                    "no remote",
                    "not remote",
                    "vor Ort",
                    "Präsenz",
                    "Präsenzpflicht",
                    "On-site",
                    "onsite",
                    "in-office",
                    "Büropflicht",
                ],
            ),
            (
                Unknown,
                vec!["Office Manager", "MS Office", "Berlin", "Vollzeit", ""],
            ),
        ] {
            for s in examples {
                assert_eq!(Mode::detect(s), expected, "{s}");
            }
        }
    }

    #[test]
    fn contradictions_and_limits() {
        check(
            &[
                (
                    Hybrid,
                    &[
                        "nicht vollständig remote",
                        "not fully remote",
                        "kein reines Remote",
                        "nicht nur im Homeoffice",
                        "Kein Homeoffice in der Einarbeitung, danach 2 Tage Homeoffice",
                        "bis zu 3 Tage pro Woche Homeoffice",
                        "2-3 Tage/Woche remote",
                        "two days a week in the office",
                        "Homeoffice an zwei Tagen",
                        "einen Tag pro Woche im Homeoffice",
                        "2 Homeoffice-Tage pro Woche",
                        "60 % Homeoffice",
                        "Homeoffice-Anteil von 60 %",
                        "Homeoffice (bis zu 50%)",
                        "bis zu 3 Tage mobil",
                        "bis zu 3 Tage pro Woche mobil arbeiten",
                        "alternierende Telearbeit",
                        "Vollständiges Homeoffice ist nicht möglich",
                    ],
                ),
                (
                    Onsite,
                    &[
                        "Homeoffice ist leider nicht möglich",
                        "keine Remote-Arbeit",
                        "ohne Homeoffice",
                        "Remote work is not available",
                        "Homeoffice: nein",
                        "Remote: no",
                        "not a remote position",
                        "ausschließlich vor Ort",
                        "Homeoffice kann nicht angeboten werden",
                        "Homeoffice kann für diese Stelle leider nicht angeboten werden",
                        "Homeoffice ist bei dieser Position nicht möglich",
                        "Homeoffice können wir leider nicht anbieten",
                        "Leider kein Homeoffice",
                        "leider keine Möglichkeit zur Telearbeit",
                        "Mobiles Arbeiten ist in dieser Rolle nicht vorgesehen",
                    ],
                ),
                (
                    Unknown,
                    &[
                        "Homeoffice möglich. Kein Homeoffice.",
                        "Remote Sensing Engineer",
                        "Remote-Support von Kunden",
                        "Hybrid-Cloud-Architekt",
                        "Hybridfahrzeuge",
                        "Online-Präsenz",
                        "Betreuung unserer Kunden vor Ort",
                    ],
                ),
            ],
            str::to_owned,
        );
    }

    #[test]
    fn denied_remote_and_hybrid_work_in_short_and_long_postings() {
        let cases: &[(Mode, &[&str])] = &[
            (
                Onsite,
                &[
                    "Homeoffice: nicht möglich",
                    "Homeoffice (nicht möglich)",
                    "Homeoffice - nicht möglich",
                    "Homeoffice –   nicht möglich",
                    "Homeoffice bieten wir leider nicht an",
                    "Homeoffice nicht verfügbar",
                    "nicht für Homeoffice geeignet",
                    "Homeoffice ist nicht zulässig",
                    "keinerlei Homeoffice",
                    "Homeoffice: 0 Tage",
                    "0 % Homeoffice",
                    "Homeoffice entfällt",
                    "Working from home is not possible",
                    "not eligible for remote work",
                    "Remote work is not permitted",
                    "Kein hybrides Arbeiten möglich.",
                    "Hybrides Arbeiten ist leider nicht möglich.",
                    "Hybrid work is not possible.",
                    "no hybrid, onsite",
                ],
            ),
            (
                Remote,
                &[
                    "Homeoffice möglich\nSchichtarbeit nicht vorgesehen",
                    "Homeoffice möglich\r\nTeilzeit nicht möglich",
                    "Mobilarbeit möglich",
                    "Arbeiten von zu Hause",
                    "Homeofficeregelung",
                    "Homeofficemöglichkeit",
                ],
            ),
            (
                Unknown,
                &[
                    "Mitarbeiter/in Office Management",
                    "Assistent:in Office Manager",
                    "Mitarbeiter*in Office",
                    "Kenntnisse in Office 365",
                    "Erfahrung in Office-Anwendungen",
                ],
            ),
        ];
        check(cases, str::to_owned);
        let filler = "Wir suchen Verstärkung für unser Team. ".repeat(10);
        check(cases, |s| format!("{filler}{s}. {filler}"));
    }

    #[test]
    fn home_office_exclusions_and_other_benefits_stay_in_their_clause() {
        let cases: &[(Mode, &[&str])] = &[
            (
                Onsite,
                &[
                    "Homeoffice ist leider ausgeschlossen.",
                    "Homeoffice ist bei uns grundsätzlich ausgeschlossen.",
                    "Mobiles Arbeiten ist für diese Stelle leider ausgeschlossen.",
                    "Homeoffice und Teilzeit sind nicht möglich.",
                ],
            ),
            (
                Remote,
                &[
                    "Homeoffice ist möglich und Teilzeit ist nicht möglich.",
                    "Mobiles Arbeiten ist erlaubt aber Teilzeit ist nicht vorgesehen.",
                    "Working from home is permitted but part time is not possible.",
                ],
            ),
            (
                Hybrid,
                &["2 Tage Homeoffice sind möglich und Teilzeit ist nicht möglich."],
            ),
        ];
        check(cases, str::to_owned);
        let filler = "Wir suchen Verstärkung für unser Team. ".repeat(10);
        check(cases, |s| format!("{filler}{s} {filler}"));
    }

    #[test]
    fn long_texts_need_a_clear_statement() {
        let filler = "Wir suchen Verstärkung für unser Team und bieten 30 Tage Urlaub. ".repeat(20);
        check(
            &[
                (
                    Unknown,
                    &[
                        "Der Zugriff erfolgt remote über das VPN.",
                        "You coordinate with remote teams.",
                        "We offer a home office stipend.",
                        "Benefits include a work from home budget.",
                        "Work from anywhere for four weeks per year.",
                        "Unsere Ansprechpartner vor Ort helfen dir.",
                        "Wir betreiben eine hybride Infrastruktur.",
                    ],
                ),
                (
                    Remote,
                    &[
                        "Homeoffice möglich.",
                        "Du kannst vollständig remote arbeiten.",
                        "This is a fully remote role.",
                        "You can work remotely.",
                        "This role will be remote.",
                        "Arbeitsort: Remote, Start sofort.",
                        "Telearbeit ist möglich.",
                        "Wir bieten Telearbeit und mobiles Arbeiten.",
                        "Homeoffice ist möglich, Reisen sind nicht vorgesehen.",
                        "Mobiles Arbeiten ist möglich, die Kantine vor Ort steht offen.",
                    ],
                ),
                (
                    Hybrid,
                    &[
                        "Hybrides Arbeiten ist selbstverständlich.",
                        "Du arbeitest 2 Tage im Homeoffice.",
                        "Arbeiten vor Ort und im Homeoffice.",
                    ],
                ),
                (
                    Onsite,
                    &["Kein Homeoffice möglich.", "Es gilt Präsenzpflicht."],
                ),
            ],
            |s| format!("{filler}{s} {filler}"),
        );
        let text = format!("Koch (Remote) No experience needed. {filler}");
        assert_eq!(Mode::detect(&text), Remote);
        // The title counts even when the text says nothing.
        assert_eq!(
            Mode::detect(&format!("Buchhalter (Remote) Berlin {filler}")),
            Remote
        );
    }

    /// Outside the first characters, which are read like a title.
    fn in_the_middle(s: &str) -> String {
        format!(
            "{}\n{s}\nWir freuen uns auf dich.",
            "Mehr über unseren Betrieb. ".repeat(20)
        )
    }

    #[test]
    fn labelled_shares_and_answers_are_read_in_either_order() {
        check(
            &[
                (
                    Remote,
                    &[
                        "Remote: 100 %",
                        "Remote: 100%",
                        "Remote (100 %)",
                        "Remote-Anteil: 100 %",
                        "Remote-Anteil 100 Prozent",
                        "Homeoffice-Anteil: 100 %",
                        "Remote: ja",
                        "Remote: Ja, nach Absprache",
                        "Remote (ja)",
                        "Homeoffice: ja",
                    ],
                ),
                (
                    Hybrid,
                    &[
                        "Remote-Anteil: 40 %",
                        "Remote: 40 %",
                        "Remote (40 %)",
                        "Remote-Anteil: bis zu 60 %",
                        "Homeoffice-Anteil: 10 %",
                        "Remote: ja, 2 Tage pro Woche",
                    ],
                ),
                (
                    Onsite,
                    &[
                        "Remote: nein",
                        "Remote (nein)",
                        "Remote-Anteil: 0 %",
                        "Remote-Anteil: nein",
                        "Homeoffice-Anteil: 0 %",
                        "Homeoffice: nein",
                    ],
                ),
                (Unknown, &["Remote: ja/nein", "Remote: 1000 Kunden"]),
            ],
            in_the_middle,
        );
    }

    #[test]
    fn equipping_or_serving_other_home_offices_is_not_an_offer() {
        check(
            &[
                (
                    Unknown,
                    &[
                        "Du richtest Homeoffice-Arbeitsplätze ein.",
                        "Einrichtung von Homeoffice-Arbeitsplätzen für unsere Kunden",
                        "Homeoffice-Arbeitsplätze einrichten und betreuen",
                        "Betreuung der Home-Office-Arbeitsplätze",
                        "Unsere Kunden arbeiten im Homeoffice.",
                        "Kunden, die im Homeoffice arbeiten, hilfst du am Telefon.",
                        "Our customers work from home.",
                    ],
                ),
                (
                    Remote,
                    &[
                        "Homeoffice-Arbeitsplätze sind vorhanden.",
                        "Wir richten dir einen Homeoffice-Arbeitsplatz ein.",
                        "Einrichtung deines Homeoffice-Arbeitsplatzes",
                        "Für unsere Kunden arbeiten wir im Homeoffice.",
                        "Kundenbetreuung im Homeoffice",
                        "Du richtest Homeoffice-Arbeitsplätze ein. Homeoffice möglich.",
                    ],
                ),
                (
                    Onsite,
                    &["Du richtest Homeoffice-Arbeitsplätze ein. Kein Homeoffice möglich."],
                ),
            ],
            in_the_middle,
        );
    }
}
