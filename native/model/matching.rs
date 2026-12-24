//! Word-aware search for user terms in postings, with umlaut variants and German compounds.

/// Names and English words that also start or end unrelated words
/// (Java/JavaScript, Excel/Excellence, Spark/Sparkasse, Unity/Community).
const NEVER_COMPOUND: &[&str] = &[
    "access", "care", "dart", "data", "ember", "excel", "java", "node", "office", "perl", "react",
    "rest", "ruby", "rust", "sales", "scala", "shell", "spark", "spring", "swift", "unity", "word",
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
        if c == '\u{ad}' || (vowel && matches!(c, 'e' | 'E')) {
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
            'ß' => {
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

pub fn fold(s: &str) -> String {
    normalized(s.trim()).0.into_iter().collect()
}

pub struct Term {
    chars: Vec<char>,
    compound: bool,
}

impl Term {
    pub fn new(raw: &str) -> Self {
        let raw = raw.trim();
        let mut folded = fold(raw);
        if folded.len() >= 8 && folded.ends_with("erin") {
            folded.truncate(folded.len() - 2);
        }
        let acronym = !raw.chars().any(char::is_lowercase);
        Self {
            compound: folded.chars().count() >= 4
                && folded.chars().all(char::is_alphabetic)
                && !acronym
                && !NEVER_COMPOUND.contains(&folded.as_str()),
            chars: folded.chars().collect(),
        }
    }

    /// Only the exact wording: "Essen" does not find "Hessen".
    pub fn phrase(raw: &str) -> Self {
        Self {
            chars: fold(raw).chars().collect(),
            compound: false,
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
                return Some(&self.src[self.at[start]..self.at[end]]);
            }
            if term.compound && compound.is_none() {
                compound = self.compound(start, end);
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
            if (!self.heading && found.starts_with(char::is_lowercase))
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
    fn compound(&self, start: usize, end: usize) -> Option<&'a str> {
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
        let noun = self.heading || word.starts_with(char::is_uppercase);
        let inflected = rest.is_empty() || INFLECTIONS.contains(&rest.as_str());
        let fits = match start - left {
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
            ("Büro", "Buerokaufleute", "Buerokaufleute"),
            ("Strasse", "Straße", "Straße"),
        ] {
            assert_eq!(body(term, text).as_deref(), Some(found), "{term}");
        }
        for (term, text) in [
            ("Recht", "Du bist berechtigt und gerecht"),
            ("Maler", "ein normaler Tag"),
            ("Bau", "aufbauen"),
        ] {
            assert_eq!(body(term, text), None, "{term} in {text}");
        }
        let title = Text::heading("examinierte pflegefachkraft");
        assert!(title.find(&Term::new("Pflege")).is_some());
    }
}
