//! Departments the author worked with: "Abstimmung mit Vertrieb und
//! Controlling" names colleagues, not the author's own field.

use regex::Regex;
use std::{ops::Range, sync::LazyLock};

/// Spellings from the skill list that a company also uses for a department
/// or a team. Tools, languages and methods such as SQL, Excel or Scrum are
/// missing on purpose, and so are activities such as "Buchführung". The last
/// row can only be a word the applicant entered by hand.
const DEPARTMENTS: &str = concat!(
    "vertrieb|b2b sales|controlling|financial controlling|",
    "buchhaltung|finanzbuchhaltung|accounting|lohnabrechnung|gehaltsabrechnung|entgeltabrechnung|payroll|",
    "einkauf|strategischer einkauf|strategischen einkauf|procurement|logistik|logistics|",
    "lagerverwaltung|warehouse management|supply chain|supply chain management|",
    "recruiting|personalbeschaffung|talent acquisition|",
    "kundenbetreuung|kundenservice|kundenberatung|customer service|customer support|customer success|",
    "online marketing|digital marketing|digitales marketing|performance marketing|content marketing|",
    "e commerce|ecommerce|onlinehandel|projektmanagement|projektleitung|project management|",
    "produktmanagement|product management|qualitätsmanagement|quality management|datenschutz|data protection|",
    "it support|helpdesk|help desk|1st level support|first level support|2nd level support|second level support|",
    "it sicherheit|informationssicherheit|it security|information security|cybersecurity|cyber security|",
    "netzwerktechnik|elektrotechnik|electrical engineering|data engineering|data science|devops|ux design|",
    "krankenpflege|altenpflege|nursing|",
    "marketing|verkauf|sales|personalwesen"
);

/// One wrapped line may continue a phrase, a blank line may not.
const GAP: &str = r"(?:[^\S\n]*\n[^\S\n]*|[^\S\n]+)";
const BULLET: &str = r"[-–*+•▪●■◦‣○➤✓·]";

fn pattern(text: &str) -> Regex {
    let text = text.replace("{GAP}", GAP).replace("{BULLET}", BULLET);
    Regex::new(&format!("(?i){text}")).expect("cooperation with a department")
}

/// Whether the words after "mit" lead to the department: an article, other
/// departments or the people who work there. The search checks one item at a
/// time, because a single pattern for the whole list is far too slow.
fn reaches(words: &str, english: bool) -> bool {
    static JOIN: LazyLock<Regex> = LazyLock::new(|| {
        pattern(concat!(
            r"\s*[,/&+]\s*(?:(?:und|sowie|oder|and|or|z\.\s?B\.|u\.\s?a\.|insbesondere|vor\s+allem|etwa|wie)\s+)?|",
            r"\s+(?:und|u\.|sowie|oder|bzw\.|als\s+auch|wie\s+auch|and|or)\s+"
        ))
    });
    // "dem", "unserer internen", "Kollegen aus dem", "Abteilungen wie"
    const QUALIFIER: &str = r"(?:(?:mit|zu[rm]?|auch|(?-i:\p{Ll}+e[mnr]))\s+)";
    const LINK: &str = concat!(
        r"(?:\s+|\s*[(:]\s*)(?:(?:aus|im|in|von|vom|für|wie|etwa|insbesondere|beispielsweise|",
        r"z\.\s?B\.|u\.\s?a\.)\s+(?:de[mnr]\s+)?|de[rs]\s+|beiden\s+)*"
    );
    const PEOPLE: &str = concat!(
        r"[\p{L}-]*(?:abteilung(?:en)?|bereiche?n?|teams?|kolleg(?:en|innen|in)|mitarbeiter(?:n|in|innen)?|mitarbeitenden|",
        r"leiter(?:n|in|innen)?|leitung(?:en)?|ansprechpartner(?:n|in|innen)?|verantwortlichen|stellen|funktionen)"
    );
    // Without an article, "Leitung Vertrieb" after a comma or "und" is
    // rather the author's own position.
    const UNIT: &str = r"[\p{L}-]*(?:abteilung(?:en)?|bereiche?n?|teams?|kolleg(?:en|innen)|mitarbeitern|mitarbeitenden|leitern|stellen)";
    const WORD: &str = r"(?-i:[\p{Lu}\d])[^\s,;:.!?|()/]*";
    static ITEM: LazyLock<Regex> = LazyLock::new(|| {
        pattern(&format!(
            r"^{QUALIFIER}*(?:{PEOPLE}{LINK})?{WORD}(?:[^\S\n]+{WORD})*(?:\s+\([^()\n]*\))?$"
        ))
    });
    static FIRST: LazyLock<Regex> =
        LazyLock::new(|| pattern(&format!(r"^\s*(?::\s*)?{QUALIFIER}*(?:{PEOPLE}{LINK})?$")));
    static NEXT: LazyLock<Regex> = LazyLock::new(|| {
        pattern(&format!(
            r"^(?:{QUALIFIER}*(?:{UNIT}{LINK})?|{QUALIFIER}+{PEOPLE}{LINK}|{WORD}[-‐‑–])$"
        ))
    });
    // The article is clear even in "mit Kunden in Wien und der Buchhaltung".
    static ARTICLE: LazyLock<Regex> = LazyLock::new(|| {
        pattern(r"^[^,;:.!?|\n]+\s(?:und|sowie)\s+(?:mit\s+)?(?:dem|der|unserem|unserer)\s+$")
    });
    // English nouns are lower case. A verb such as "managed" directly before
    // the department still ends the list.
    const TEAM: &str = concat!(
        r"(?:(?:with|the|our|their|other|internal|external|local|global|various|different|all)\s+)*",
        r"(?:[\p{L}-]*(?:teams?|departments?|colleagues|heads?|managers?|members|staff|functions|stakeholders)",
        r"(?:\s+|\s*[(:]\s*)(?:(?:from|in|of|such\s+as|like|including|the)\s+)*)?"
    );
    static ENGLISH: LazyLock<Regex> = LazyLock::new(|| pattern(&format!(r"^\s*{TEAM}$")));
    static NOUNS: LazyLock<Regex> =
        LazyLock::new(|| pattern(r"^[^\s,;:.!?|()/]+(?:\s+[^\s,;:.!?|()/]+)*$"));
    // A blank line, a new bullet or a column starts another entry.
    static BREAK: LazyLock<Regex> =
        LazyLock::new(|| pattern(r"[;|\t]|\n[^\S\n]*(?:\n|{BULLET}[^\S\n])"));
    if BREAK.is_match(words) {
        return false;
    }
    if !english && ARTICLE.is_match(words) {
        return true;
    }
    let mut start = 0;
    let mut items = Vec::new();
    for join in JOIN.find_iter(words) {
        items.push(&words[start..join.start()]);
        start = join.end();
    }
    let last = &words[start..];
    if english {
        return ENGLISH.is_match(last)
            && items
                .iter()
                .all(|item| NOUNS.is_match(item.trim()) && item.split_whitespace().count() <= 4);
    }
    if items.is_empty() {
        return FIRST.is_match(last) || NEXT.is_match(last.trim_start());
    }
    // The dative belongs to "mit". "Und den Vertrieb" is an object.
    NEXT.is_match(last)
        && !format!(" {last}").trim_end().ends_with(" den")
        && items.iter().all(|item| ITEM.is_match(item.trim()))
}

/// The words of the same statement before "mit", at most a few.
fn cooperates(before: &str, english: bool) -> bool {
    static COOPERATION: LazyLock<Regex> = LazyLock::new(|| {
        pattern(concat!(
            r"\b[\p{L}-]*(?:zusammenarbeit|kooperation(?:en)?|abstimmung(?:en)?|absprachen?|abgleich|rücksprachen?|austausch|",
            r"kommunikation|koordination|koordinierung|korrespondenz|besprechung(?:en)?|meetings?|kontakt|schnittstellen?|",
            r"schnittstellenfunktion|bindeglied|vermittlung|vermittler(?:in)?|cooperation|collaboration|liaison|coordination|",
            r"communication|interface|link)\b"
        ))
    });
    static DIRECTLY: LazyLock<Regex> =
        LazyLock::new(|| pattern(r"\b(?:gemeinsam|zusammen|together)\s+$"));
    static ENGLISH: LazyLock<Regex> = LazyLock::new(|| {
        pattern(concat!(
            r"\b(?:work(?:ed|ing|s)?|liais(?:e[sd]?|ing)|collaborat(?:e[sd]?|ing)|cooperat(?:e[sd]?|ing)|",
            r"coordinat(?:e[sd]?|ing)|communicat(?:e[sd]?|ing)|interact(?:ed|ing|s)?|partner(?:ed|ing|s)?|",
            r"align(?:ed|ing|s)?)\b"
        ))
    });
    // "Kommunikation und Erfahrung mit Vertrieb"
    static OWN: LazyLock<Regex> = LazyLock::new(|| {
        pattern(r"\b(?:\p{L}*erfahrung(?:en)?|\p{L}*kenntnisse?n?|umgang|experience|skills)\b")
    });
    let clause = statement(before);
    let near = |found: Option<regex::Match>| {
        found.is_some_and(|m| {
            let gap = &clause[m.end()..];
            gap.split_whitespace().count() <= 6 && !OWN.is_match(gap)
        })
    };
    DIRECTLY.is_match(clause)
        || near(COOPERATION.find_iter(clause).last())
        || english && near(ENGLISH.find_iter(clause).last())
}

/// The end of the text back to a comma, a new sentence or a new CV entry.
fn statement(before: &str) -> &str {
    let mut from = before
        .rfind([',', ';', ':', '.', '!', '?', '|', '\t'])
        .map_or(0, |at| at + 1);
    let mut end = before.len();
    while let Some(at) = before[from..end].rfind('\n') {
        let line = before[from + at + 1..].trim_start_matches([' ', '\r']);
        // A wrapped line goes on in lower case.
        if !line.is_empty() && !line.starts_with(char::is_lowercase) {
            from += at + 1;
            break;
        }
        end = from + at;
    }
    &before[from..]
}

pub(super) fn department(name: &str) -> bool {
    static NAME: LazyLock<Regex> = LazyLock::new(|| {
        pattern(&format!(
            "^(?:{})$",
            DEPARTMENTS.replace(' ', r"(?:\s+|[-‐‑]\s*)")
        ))
    });
    NAME.is_match(name)
}

/// Whether this hit names a department the author only worked with.
pub(super) fn cooperation(text: &str, hit: &Range<usize>) -> bool {
    // "mit Controlling-Erfahrung" and "with payroll software"
    static NO_DEPARTMENT: LazyLock<Regex> = LazyLock::new(|| {
        pattern(concat!(
            r"^(?:[-‐‑]?(?:er)?(?:kenntnis|erfahrung)|[-‐‑\s]?(?:software|system(?:en?|s)?|tools?|program(?:m|me|men|s)?)\b|",
            r"[^\S\n]+(?:experience|skills|knowledge|processes|data)\b)"
        ))
    });
    // After a comma, a complete statement is a duty of its own:
    // "Zusammenarbeit mit dem Vertrieb, Controlling der Projektkosten".
    static DUTY: LazyLock<Regex> = LazyLock::new(|| {
        pattern(concat!(
            r"^(?:{GAP}(?-i:der|des|eine[rs]|von|vom|mit|im|in|für|nach|über|of|for|",
            r"\p{Ll}*(?:ge|be|ver|er|über|unter|ent)\p{Ll}{2,}(?:t|en))\b|",
            r"[-‐‑](?:bericht|auswertung|prozess|aufgabe|projekt|tätigkeit|planung))"
        ))
    });
    // After "und" only an object of work is clear: "und Vertrieb von
    // Maschinen". "Und Controlling der Muttergesellschaft" is a department.
    static OBJECT: LazyLock<Regex> = LazyLock::new(|| {
        pattern(concat!(
            r"^{GAP}(?:(?:von|of)\b|(?:der|des)[^\S\n]+(?:\p{Ll}+[^\S\n]+)?[\p{L}-]*",
            r"(?:kosten|budgets?|ausgaben|umsätze|zahlen|projekte?s?|waren|produkte|bestände|löhne|gehälter)\b|",
            r"mit[^\S\n]+(?-i:\p{Lu}{2,}|Excel|Lexware|Salesforce)\b)"
        ))
    });
    static TOGETHER: LazyLock<Regex> = LazyLock::new(|| {
        pattern(concat!(
            r"^(?:,\s+(?:de[mr]\s+)?(?-i:\p{Lu})[\p{L}-]*)*(?:[^,;.!?\n]|\n[ \t]*\p{L})*\b(?:",
            r"zusammen(?:[^\S\n]*(?:$|[\n,;.!?)])|[^\S\n]+\p{L})|zusammengearbeitet|zusammenarbeiten|gearbeitet|",
            r"abgestimmt|abgesprochen|abgeglichen|ausgetauscht|kooperiert|ab(?:[^\S\n]*(?:$|[\n,;.!?)])|[^\S\n]+und\b))"
        ))
    });
    static WITH: LazyLock<Regex> = LazyLock::new(|| {
        pattern(r"\b(?:(?:mit|zu[rm]?|zwischen|(?P<english>with|between|alongside|to))\b|m\.)")
    });
    // "Schnittstelle Vertrieb/Logistik", "Zusammenarbeit: Einkauf"
    static LABEL: LazyLock<Regex> = LazyLock::new(|| {
        pattern(concat!(
            r"\b(?:schnittstellen?(?:[^\S\n]+von\b|[^\S\n])|",
            r"(?:schnittstellen?|zusammenarbeit|kooperation|abstimmung|absprachen?)[^\S\n]*[:(])"
        ))
    });
    // "Arbeiten mit Lagerverwaltung" is a duty. Colleagues need an article.
    static WORK: LazyLock<Regex> = LazyLock::new(|| pattern(r"\barbeite(?:te[nt]?|n|t)?\b"));
    static ARTICLE: LazyLock<Regex> =
        LazyLock::new(|| pattern(r"^\s+(?-i:(?:de|unsere|meine|eine|andere)[mnr])\s"));
    if !department(&text[hit.clone()]) {
        return false;
    }
    let (before, after) = super::nearby(text, hit, 300);
    if NO_DEPARTMENT.is_match(after) {
        return false;
    }
    if listed_below_heading(before, after) {
        return true;
    }
    // The nearest "mit" decides. Look at a few only, a line can be endless.
    let found: Vec<_> = WITH.captures_iter(before).collect();
    let named = found.iter().rev().take(8).any(|found| {
        let with = found.get(0).expect("whole match");
        let english = found.name("english").is_some();
        let (first, words) = (&before[..with.start()], &before[with.end()..]);
        reaches(words, english)
            && (cooperates(first, english && !with.as_str().eq_ignore_ascii_case("to"))
                || with.as_str().eq_ignore_ascii_case("alongside")
                || matches!(with.as_str().to_lowercase().as_str(), "mit" | "with")
                    && (TOGETHER.is_match(after)
                        || ARTICLE.is_match(words) && WORK.is_match(statement(first))))
    }) || LABEL
        .find_iter(before)
        .any(|found| reaches(&before[found.end()..], false));
    if !named {
        return false;
    }
    let last = before.trim_end();
    if last.ends_with(',') {
        return !DUTY.is_match(after);
    }
    let joined = last
        .rsplit(char::is_whitespace)
        .next()
        .is_some_and(|word| matches!(word.to_lowercase().as_str(), "und" | "sowie" | "and" | "&"));
    !(joined && OBJECT.is_match(after))
}

/// "Zusammenarbeit mit folgenden Abteilungen:" with one bullet for each.
fn listed_below_heading(before: &str, after: &str) -> bool {
    static HEADED: LazyLock<Regex> = LazyLock::new(|| {
        pattern(concat!(
            r"\b(?:zusammenarbeit|kooperation|abstimmung|absprachen?|austausch|kommunikation|koordination|schnittstellen?|",
            r"cooperation|collaboration|liaison|work(?:ed|ing))\b(?:[^:\n]{0,60}\b(?:mit|zu|zwischen|with|between|",
            r"\p{L}*(?:abteilungen|bereichen|teams|stellen|departments)))?[^\S\n]*:[^\S\n]*\n",
            r"(?:\s*{BULLET}[^\S\n]+[^\n]{1,60}\n){0,10}\s*{BULLET}[^\S\n]+(?:de[mr][^\S\n]+)?$"
        ))
    });
    static ITEM: LazyLock<Regex> =
        LazyLock::new(|| pattern(r"^[^\S\n]*(?:$|[\n,;/&(]|(?:und|sowie|and)\b)"));
    // Cheap test first. Most hits do not start a bullet.
    let line = before.rsplit('\n').next().unwrap_or_default();
    super::bullet(&format!("{line}x")).is_some() && ITEM.is_match(after) && HEADED.is_match(before)
}
