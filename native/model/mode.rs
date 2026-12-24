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
    r"\b(?:(?:kein|nicht|not|no|non)(?:e|en|es|er|em)? (?:fully|100 ?%|ganz|voll|vollständig\w*|komplett\w*|rein\w*|ausschließlich|nur|only|just) (?:im |a )?(?:remote|home ?office))\b"
);
pattern!(
    NEGATED,
    r"\b(?:(?:kein|nicht|no|not|ohne|without)(?:e|en|es|er|em)? (?:möglichkeit (?:zum|für|auf) |im |in |a |any )?(?:remote|home ?office|mobil\w* arbeit\w*|telework|telecommut\w*)",
    r"|(?:home ?office|remote|mobiles arbeiten)(?:[ -]?(?:work|arbeit))?(?: is| ist| option)?(?: leider| currently| derzeit| aktuell)? (?:not (?:possible|available|allowed|offered|an option)|nicht (?:möglich|vorgesehen|gestattet)|ausgeschlossen)|(?:home ?office|remote)(?: work)?: ?(?:nein|no))\b"
);
pattern!(
    HYBRID,
    r"\b(?:hybrid\w*(?: \w+)? (?:arbeit\w*|work\w*|model\w*|office|büro|remote|home ?office|role|position|policy|setup|schedule|team\w*|möglich)",
    r"|(?:teilweise|partly|partially|teils|gelegentlich|occasional\w*|anteilig) (?:im )?(?:remote|home ?office)",
    r"|(?:[1-4]|ein(?:en|em)?|zwei|drei|vier|one|two|three|four) (?:tage?n?|days?)(?: ?(?:pro|die|per|a|in der|/) ?(?:woche|week))? (?:im |in |from |of |the |in the |working )?(?:home ?office|remote|mobil\w*|office|büro|vor ort|on ?site|in person)",
    r"|(?:home ?office|remote):? (?:an |bis zu |up to |for )?(?:[1-4]|ein(?:en|em)?|zwei|drei|vier|one|two|three|four) (?:tage?n?|days?))\b"
);
pattern!(
    REMOTE,
    r"(?:\b(?:home ?office|mobil\w* arbeit\w*|work(?:ing)? from home|telecommut\w*|telework\w*|ortsunabhängig\w*",
    r"|(?:fully|full|completely|voll(?:ständig)?|komplett|rein|ausschließlich|deutschlandweit|europaweit|auch|oder|or|gerne|work|working|arbeite\w*) remote(?:ly)?",
    r"|remote (?:möglich|arbeit\w*|work|working|first|only|role|job|jobs|position|option|options|stelle|oder|or|innerhalb|within|deutschlandweit|europaweit|friendly))\b",
    r"|100 ?% ?remote\b|\bremote (?:is |ist )(?:possible|möglich)\b|(?:location|ort) ?: ?remote\b|\b(?:role|position|job|stelle|tätigkeit) (?:is|will be|ist) remote\b|\barbeite\w* von überall\b)"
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
    r"|(?:online|web|markt|digitale?|social media|marken) präsenz\w*",
    r"|(?:kunden|kundinnen|customers?|clients?) (?:vor ort|on ?site)|vor ort (?:beim|bei|service)|on ?site (?:at|gym|parking|service))\b"
);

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
            let s = s.to_lowercase().replace(['-', '–', '‑', '\n'], " ");
            UNRELATED.replace_all(&s, " · ").into_owned()
        };
        let (head, text) = (clean(head), clean(text));
        let limited = LIMITED.is_match(&text);
        let text = LIMITED.replace_all(&text, " · ");
        let negated = NEGATED.is_match(&text);
        let text = NEGATED.replace_all(&text, " · ");
        let head = LIMITED.replace_all(&head, " · ");
        let head = NEGATED.replace_all(&head, " · ");
        let hybrid = limited || HYBRID.is_match(&text) || BARE_HYBRID.is_match(&head);
        let remote = REMOTE.is_match(&text) || BARE_REMOTE.is_match(&head);
        let office = OFFICE.is_match(&text) || BARE_OFFICE.is_match(&head);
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
}
