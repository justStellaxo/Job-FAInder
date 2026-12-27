//! Word-aware search for user terms in postings, with umlaut variants and German compounds.

use regex::Regex;
use std::sync::LazyLock;

/// Names and English words that also start or end unrelated words
/// (Java/JavaScript, Spark/Sparkasse, Unity/Community).
const NEVER_COMPOUND: &[&str] = &[
    "access", "care", "dart", "data", "ember", "java", "node", "perl", "react", "rest", "ruby",
    "rust", "sales", "scala", "shell", "spark", "spring", "swift", "unity",
];
const INFLECTIONS: &[&str] = &["e", "en", "er", "ern", "es", "in", "innen", "n", "s"];

fn separator(c: char) -> bool {
    matches!(c, ' ' | '-' | '.' | '/')
}

/// "Büro", "Buero" and "BÜRO" share one form. `at` maps each character to its source byte.
fn normalized(src: &str) -> (Vec<char>, Vec<usize>) {
    let mut chars = Vec::with_capacity(src.len());
    let mut at = Vec::with_capacity(src.len() + 1);
    let mut vowel = false;
    for (i, c) in src.char_indices() {
        if c == '\u{ad}' || (vowel && matches!(c, 'e' | 'E' | '\u{308}')) {
            vowel = false;
            continue;
        }
        vowel = matches!(c, 'a' | 'o' | 'u' | 'A' | 'O' | 'U');
        let spaced = chars.last() == Some(&' ');
        let mut push = |c| {
            chars.push(c);
            at.push(i);
        };
        match c {
            _ if c.is_ascii_alphanumeric() => push(c.to_ascii_lowercase()),
            'ä' | 'Ä' | 'á' | 'à' | 'â' => push('a'),
            'ö' | 'Ö' | 'ó' | 'ô' => push('o'),
            'ü' | 'Ü' | 'ú' | 'û' => push('u'),
            'é' | 'É' | 'è' | 'ê' => push('e'),
            'ß' | 'ẞ' => {
                push('s');
                push('s');
            }
            '–' | '‑' | '‐' => push('-'),
            _ if c.is_whitespace() => {
                if !spaced {
                    push(' ');
                }
            }
            _ => c.to_lowercase().for_each(push),
        }
    }
    at.push(src.len());
    (chars, at)
}

static NEGATED_BEFORE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(?:^|[^\p{Alphabetic}])(?:kein(?:e[nrms]?)?|no|without|ohne|not|nicht|lack|lacking|lacks|fehlende[nr]?)\s+(?:(?:praktische[nr]?|berufliche[nr]?|tiefe[nr]?|tieferen?|fundierte[nr]?|vorherige[nr]?|relevante[nr]?|experience|experienced|knowledge|hands-on|professional|commercial|practical|prior|previous|erfahrung(?:en)?|kenntnisse[n]?|expertise|skills|vertraut|familiar|with|in|of|mit|von|im|bereich|any|yet|noch)\s+)*$",
    )
    .expect("negation pattern")
});

static NEGATED_AFTER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^(?:[\s-]*(?:kenntnissen?|erfahrung|programmierung|experience|skills|knowledge))?\s*(?:(?:is|are|ist|sind)\s+|[:(–-]\s*)?(?:(?:noch\s+)?(?:keine?|nicht|not|no)\s+(?:erforderlich|notwendig|nötig|möglich|vorgesehen|required|possible|needed|necessary|vorhanden|erfahrung|experience|kenntnisse)|(?:keine?|none)\s*(?:$|[\n,;)]))",
    )
    .expect("negation pattern")
});

/// "keine Erfahrung mit Docker, Helm oder": everything listed after it is negated as well.
static NEGATED_LIST: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)(?:^|[^\p{Alphabetic}])(?:kein(?:e[nrms]?)?|ohne|no|without)\s+",
        r"(?:\p{Alphabetic}+\s+)?(?:erfahrung(?:en)?|kenntnisse|experience|knowledge)",
        r"(?:\s+(?:mit|in|with|of|im\s+bereich)(?:\s*[:：]\s*|\s+)|\s*[:：]\s*)",
        r"(?:[\w+#./-]+(?:\s*,\s*|\s+(?:und|oder|and|or|nor)\s+|\s*/\s*)){0,6}$",
    ))
    .expect("negation pattern")
});

fn tail(text: &str, max: usize) -> &str {
    let mut start = text.len().saturating_sub(max);
    while !text.is_char_boundary(start) {
        start += 1;
    }
    &text[start..]
}

/// Whether the words around `text[start..end]` say that it is not there or not needed.
pub fn negated(text: &str, start: usize, end: usize) -> bool {
    // "SQL\nKeine Erfahrung mit Docker" says nothing negative about SQL.
    // Keep wrapping within "SQL\nnicht erforderlich" and "SQL: keine Erfahrung".
    static NEXT_SUBJECT: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"(?i)^\s*(?:keine?|no)\s+(?:erfahrung|kenntnisse|experience|knowledge)",
            r"(?:\s+(?:mit|in|with|of|im\s+bereich)(?:\s*[:：]\s*|\s+)|\s*[:：]\s*)\S",
        ))
        .expect("negation belongs to a following skill")
    });
    let before = tail(&text[..start], 120);
    NEGATED_BEFORE.is_match(before)
        || NEGATED_LIST.is_match(before)
        || NEGATED_AFTER.is_match(&text[end..]) && !NEXT_SUBJECT.is_match(&text[end..])
}

pub fn fold(s: &str) -> String {
    normalized(s.trim()).0.into_iter().collect()
}

#[derive(Clone, Copy, PartialEq)]
enum Compound {
    No,
    /// Only explicit skill suffixes, never e.g. "Excellence" or "WordPress".
    Office,
    /// Any German compound with the term.
    Free,
    /// Only other endings of a profession; `true` also finds "Betriebselektriker".
    Role(bool),
}

pub struct Term {
    chars: Vec<char>,
    compound: Compound,
}

impl Term {
    pub fn new(raw: &str) -> Self {
        let raw = raw.trim();
        let mut folded = fold(raw);
        if folded.len() >= 8 && folded.ends_with("erin") {
            folded.truncate(folded.len() - 2);
        }
        let acronym = !raw.chars().any(char::is_lowercase);
        let compound = folded.chars().count() >= 4
            && folded.chars().all(char::is_alphabetic)
            && !acronym
            && !NEVER_COMPOUND.contains(&folded.as_str());
        Self {
            compound: if matches!(folded.as_str(), "excel" | "office" | "word") {
                Compound::Office
            } else if compound {
                Compound::Free
            } else {
                Compound::No
            },
            chars: folded.chars().collect(),
        }
    }

    /// Only the exact wording: "Essen" does not find "Hessen".
    pub fn phrase(raw: &str) -> Self {
        Self {
            chars: fold(raw).chars().collect(),
            compound: Compound::No,
        }
    }

    /// A profession in any gender or number, but never as part of another profession:
    /// "Krankenpfleger" finds Krankenpflegerin, not Krankenpflegehelfer.
    pub fn role(raw: &str, prefixed: bool) -> Self {
        let mut chars: Vec<char> = fold(raw).chars().collect();
        // Logopäde/Logopädin, Fachangestellte/Fachangestellter
        if chars.len() > 5 && chars.last() == Some(&'e') {
            chars.pop();
        }
        Self {
            chars,
            compound: Compound::Role(prefixed),
        }
    }
}

pub struct Text<'a> {
    src: &'a str,
    chars: Vec<char>,
    at: Vec<usize>,
    heading: bool,
}

impl<'a> Text<'a> {
    /// Running text: capitalisation separates nouns and names from other words.
    pub fn body(src: &'a str) -> Self {
        let (chars, at) = normalized(src);
        Self {
            src,
            chars,
            at,
            heading: false,
        }
    }

    /// Titles, companies and places, where capitalisation is not reliable.
    pub fn heading(src: &'a str) -> Self {
        Self {
            heading: true,
            ..Self::body(src)
        }
    }

    /// The word or phrase that matched, in its original spelling. Whole words win over compounds.
    pub fn find(&self, term: &Term) -> Option<&'a str> {
        self.search(term, |_, _| true)
    }

    /// Targeted searches pass the employer to exclude both employer names
    /// and negated requirements. Apply the same rule to every profession alias.
    pub fn role_word(&self, term: &Term, employer: Option<&Term>) -> Option<&'a str> {
        match employer {
            Some(company) => self.stated(term, company),
            None => self.find(term),
        }
    }

    /// Digits belong to the company name, unlike a skill's version number.
    pub fn names_company(&self, name: &Term) -> bool {
        self.search(name, |_, end| !self.letter(end)).is_some()
    }

    /// Like `find`, but skips negated mentions and those inside the employer's name.
    pub fn stated(&self, term: &Term, employer: &Term) -> Option<&'a str> {
        // The plural verb in "Python, SQL und Java sind nicht nötig"
        // connects the denial to each item of this list.
        static JOINT_SUBJECT: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(
                r"(?i)^(?:[ \t]*,[ \t]*[\w+#./-]+){0,5},?[ \t]+(?:und|oder|and|or|nor)[ \t]+[\w+#./-]+[ \t]+(?:sind|are)[ \t]+",
            )
            .expect("joint skill subject")
        });
        // A single name can refer to the company ("bei SAP") or to
        // the tool ("Erfahrung mit SAP") even in the same posting.
        static COMPANY_BEFORE: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"(?i)\b(?:bei|at|join|wir sind|wir von|we are)[ \t]+$")
                .expect("employer introduction")
        });
        static COMPANY_AFTER: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"(?i)^[ \t]+(?:sucht|suchen|stellt ein|is hiring|is looking for)\b")
                .expect("employer action")
        });
        self.search(term, |start, end| {
            let after = &self.src[self.at[end]..];
            if negated(self.src, self.at[start], self.at[end])
                || JOINT_SUBJECT
                    .find(after)
                    .is_some_and(|m| NEGATED_AFTER.is_match(&after[m.end()..]))
            {
                return false;
            }
            if term.chars == employer.chars {
                return !COMPANY_BEFORE.is_match(tail(&self.src[..self.at[start]], 80))
                    && !COMPANY_AFTER.is_match(after);
            }
            employer.chars.len() <= term.chars.len()
                || !(0..=start.min(employer.chars.len())).any(|n| {
                    self.end(start - n, &employer.chars)
                        .is_some_and(|last| last >= end)
                })
        })
    }

    fn search(&self, term: &Term, accept: impl Fn(usize, usize) -> bool) -> Option<&'a str> {
        let &first = term.chars.first()?;
        let mut compound = None;
        for start in 0..self.chars.len() {
            if self.chars[start] != first {
                continue;
            }
            let Some(end) = self.end(start, &term.chars) else {
                continue;
            };
            if self.whole(start, end, term.chars.len()) {
                if !accept(start, end) {
                    continue;
                }
                return Some(&self.src[self.at[start]..self.at[end]]);
            }
            if term.compound != Compound::No && compound.is_none() {
                compound = self
                    .compound(start, end, term.compound)
                    .filter(|_| accept(start, end));
            }
        }
        compound
    }

    /// "Node.js" also finds "NodeJS" and "Node JS", "Fullstack" also "Full-Stack".
    fn end(&self, start: usize, term: &[char]) -> Option<usize> {
        let mut i = start;
        for (n, &c) in term.iter().enumerate() {
            let here = self.chars.get(i).copied();
            if n > 0 && separator(c) {
                i += usize::from(here.is_some_and(separator));
            } else if here == Some(c) {
                i += 1;
            } else if n > 0
                && term.len() >= 6
                && matches!(here, Some('-' | '.'))
                && self.chars.get(i + 1) == Some(&c)
            {
                i += 2;
            } else {
                return None;
            }
        }
        Some(i)
    }

    fn letter(&self, i: usize) -> bool {
        self.chars.get(i).is_some_and(|c| c.is_alphanumeric())
    }

    fn whole(&self, start: usize, end: usize, len: usize) -> bool {
        let found = &self.src[self.at[start]..self.at[end]];
        if start > 0 && self.letter(start - 1) && found != ".NET" {
            return false;
        }
        let mut next = end;
        if len > 2 {
            // Versions: Python3, HTML5, C++17
            while self.chars.get(next).is_some_and(char::is_ascii_digit) {
                next += 1;
            }
        } else {
            // Go, R, C: not in "go", "R&D", "C++" or "Go-to-Market".
            let rest: String = self.chars[end..].iter().take(8).collect();
            let word = rest
                .trim_start_matches(separator)
                .split(|c: char| !c.is_alphanumeric())
                .next()
                .unwrap_or_default();
            // In English prose, sentence-initial "It" is a pronoun. Keep
            // "IT" and hyphenated technical terms such as "It-Sicherheit".
            if (!self.heading
                && (found.starts_with(char::is_lowercase)
                    || found == "It" && !rest.starts_with('-')))
                || rest.starts_with(['+', '#'])
                || rest.trim_start().starts_with('&')
                || self.src[..self.at[start]].trim_end().ends_with(['&', '°'])
                || matches!(word, "to" | "live" | "level" | "suite")
            {
                return false;
            }
        }
        !self.letter(next)
    }

    /// "Pflege" finds Pflegefachkraft, Altenpflege and Pflegerin. In running text the
    /// compound must be capitalised like a noun, so "Recht" does not find "berechtigt".
    fn compound(&self, start: usize, end: usize, kind: Compound) -> Option<&'a str> {
        let left = (0..start)
            .rev()
            .find(|&i| !self.letter(i))
            .map_or(0, |i| i + 1);
        let right = (end..).find(|&i| !self.letter(i))?;
        let rest: String = self.chars[end..right].iter().collect();
        // Product/Production, Produkt/Produktion
        if rest.starts_with("ion") || rest.starts_with("iv") {
            return None;
        }
        let word = &self.src[self.at[left]..self.at[right]];
        if kind == Compound::Office {
            return (left == start
                && matches!(
                    rest.as_str(),
                    "kenntnisse" | "kenntnissen" | "erfahrung" | "programmierung"
                ))
            .then_some(word);
        }
        let noun = self.heading || word.starts_with(char::is_uppercase);
        let inflected = rest.is_empty() || INFLECTIONS.contains(&rest.as_str());
        let fits = match start - left {
            _ if matches!(kind, Compound::Role(prefixed) if !inflected || (start > left && !prefixed)) => {
                false
            }
            0 => inflected || noun,
            1 => false,
            _ => noun && (inflected || end - start >= 6),
        };
        fits.then_some(word)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(term: &str, text: &str) -> Option<String> {
        Text::body(text).find(&Term::new(term)).map(str::to_owned)
    }

    #[test]
    fn whole_words_and_technical_names() {
        for (term, text) in [
            ("Java", "Erfahrung mit Java, Kotlin"),
            ("java", "Java17 und Spring"),
            ("Go", "Backend in Go."),
            ("R", "Statistik mit R oder Python"),
            ("R", "R-Kenntnisse"),
            ("C", "C/C++"),
            ("C++", "Kenntnisse in C++."),
            ("c++", "C++17/20"),
            ("C#", "C#, .NET"),
            (".NET", "C# und .NET 8"),
            (".net", "ASP.NET Core"),
            ("Node.js", "NodeJS oder Bun"),
            ("NodeJS", "Node.js"),
            ("Node.js", "node js"),
            ("CI/CD", "CI/CD-Pipelines"),
            ("Machine Learning", "Machine-Learning-Modelle"),
            ("Fullstack", "Full-Stack Entwicklung"),
            ("SQL", "SQL-Kenntnisse"),
            ("IT", "unsere IT betreuen"),
        ] {
            assert!(body(term, text).is_some(), "{term} fehlt in {text}");
        }
        for (term, text) in [
            ("Java", "JavaScript"),
            ("Go", "go the extra mile, Google, Go-to-Market"),
            ("R", "Forschung (R&D), R & D, für, HR"),
            ("C", "C++ und C#, 20 °C"),
            ("IT", "we love it"),
            ("Excel", "Operational Excellence"),
            ("Rust", "Rustikal, Trust"),
            ("REST", "Restaurant"),
            ("Scala", "Scalable systems"),
            ("Spark", "Sparkasse"),
            ("Unity", "Community"),
            ("Produkt", "Produktion"),
            (".NET", "www.example.net"),
            ("SAP", "SAPERLOT"),
        ] {
            assert_eq!(body(term, text), None, "{term} in {text}");
        }
    }

    #[test]
    fn negation_of_a_following_skill_does_not_consume_the_previous_one() {
        for suffix in [
            "\nKeine Erfahrung mit Docker",
            "\nno experience with Docker",
            " keine Kenntnisse in Docker",
        ] {
            let text = format!("SQL{suffix}");
            assert!(!negated(&text, 0, 3));
            assert!(negated(&text, text.len() - 6, text.len()));
        }
        for suffix in [": keine Erfahrung", "\nnicht erforderlich", " not required"] {
            assert!(negated(&format!("SQL{suffix}"), 0, 3));
        }
    }

    #[test]
    fn negated_mentions_and_employer_names_do_not_count() {
        let employer = Term::phrase("Rust Consulting");
        for (term, text, found) in [
            ("Docker", "Keine Erfahrung mit Docker nötig", false),
            (
                "Helm",
                "keine Erfahrung mit Docker, Kubernetes oder Helm",
                false,
            ),
            ("SAP", "SAP-Kenntnisse sind nicht erforderlich", false),
            ("Java", "Java nicht erforderlich. Gut: Java", true),
            ("Java", "nicht nur Java", true),
            ("Excel", "ohne Berufserfahrung, Excel erwünscht", true),
            ("Excel", "Excelkenntnisse sind nicht erforderlich", false),
            ("Word", "keine Worderfahrung", false),
            ("Rust", "Die Rust Consulting sucht Köche", false),
            ("Rust", "Rust Consulting arbeitet mit Rust", true),
        ] {
            let hit = Text::body(text).stated(&Term::new(term), &employer);
            assert_eq!(hit.is_some(), found, "{term} in {text}");
        }
    }

    #[test]
    fn professions_only_change_their_ending() {
        for (term, prefixed, title, found) in [
            ("Krankenpfleger", false, "Krankenpflegerinnen", true),
            ("Krankenpfleger", false, "Krankenpflegehelfer", false),
            ("Logopäde", false, "Logopädin", true),
            ("Elektriker", true, "Betriebselektrikerin", true),
            ("Lehrer", false, "Fahrlehrer", false),
        ] {
            let hit = Text::heading(title).find(&Term::role(term, prefixed));
            assert_eq!(hit, found.then_some(title), "{term} in {title}");
        }
    }

    #[test]
    fn german_compounds_and_spellings() {
        for (term, text, found) in [
            ("Pflege", "Pflegefachkraft gesucht", "Pflegefachkraft"),
            ("Pflege", "in der Altenpflege tätig", "Altenpflege"),
            ("Pflege", "als Krankenpflegerin", "Krankenpflegerin"),
            ("Entwickler", "Softwareentwickler*in", "Softwareentwickler"),
            ("Entwicklerin", "Entwickler", "Entwickler"),
            ("Arzt", "Zahnärztin", "Zahnärztin"),
            ("Verkauf", "Verkäuferin", "Verkäuferin"),
            ("Prüfung", "Pruefungen", "Pruefungen"),
            ("Pruefung", "PRÜFUNG", "PRÜFUNG"),
            ("Prüfung", "Pru\u{308}fung", "Pru\u{308}fung"),
            ("Schweissen", "SCHWEIẞEN", "SCHWEIẞEN"),
            ("Büro", "Buerokaufleute", "Buerokaufleute"),
            ("Strasse", "Straße", "Straße"),
            ("Excel", "Gute Excelkenntnisse", "Excelkenntnisse"),
            ("Office", "mit Officekenntnissen", "Officekenntnissen"),
            ("Office", "Officekenntnisse", "Officekenntnisse"),
            ("Word", "Wordkenntnisse", "Wordkenntnisse"),
            ("WORD", "Worderfahrung", "Worderfahrung"),
            ("Excel", "Excelprogrammierung", "Excelprogrammierung"),
        ] {
            assert_eq!(body(term, text).as_deref(), Some(found), "{term}");
        }
        for (term, text) in [
            ("Recht", "Du bist berechtigt und gerecht"),
            ("Maler", "ein normaler Tag"),
            ("Bau", "aufbauen"),
            ("Excel", "Operational Excellence"),
            ("Word", "WordPress und Passwort"),
            ("Office", "Homeofficekenntnisse"),
        ] {
            assert_eq!(body(term, text), None, "{term} in {text}");
        }
        let title = Text::heading("examinierte pflegefachkraft");
        assert!(title.find(&Term::new("Pflege")).is_some());
    }
}
