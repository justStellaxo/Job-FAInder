use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub struct Job {
    pub id: String,
    pub source: String,
    pub title: String,
    pub company: String,
    pub location: String,
    pub description: String,
    pub url: String,
    pub remote: bool,
    #[serde(default)]
    pub work_mode: Option<Mode>,
    #[serde(default)]
    pub details: Metadata,
}

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Metadata {
    pub published: String,
    pub expires: String,
    pub contract: String,
    pub language: String,
    pub salary: String,
}

impl Metadata {
    pub fn summary(&self) -> String {
        [
            ("Veröffentlicht", &self.published),
            ("Frist", &self.expires),
            ("Vertrag", &self.contract),
            ("Sprache", &self.language),
            ("Vergütung laut Quelle", &self.salary),
        ]
        .into_iter()
        .filter(|(_, s)| !s.is_empty())
        .map(|(k, v)| format!("{k}: {v}"))
        .collect::<Vec<_>>()
        .join("  ·  ")
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Source {
    pub name: String,
    pub board: String,
}

impl Source {
    pub fn new(name: &str, board: &str) -> Self {
        Self {
            name: name.into(),
            board: board.trim().into(),
        }
    }
    pub fn label(&self) -> String {
        format!("{} {}", self.name, self.board).trim().into()
    }
}

#[derive(Default, Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub name: String,
    pub query: String,
    pub region: String,
    pub skills: String,
    pub exclude: String,
    pub require_title: bool,
    pub require_region: bool,
    pub remote: bool,
    pub sources: Vec<Source>,
    pub cv: String,
    pub confirmed: Vec<String>,
}

#[derive(Default, Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Entry {
    pub job: Job,
    pub status: String,
    pub notes: String,
    pub draft: String,
    pub follow_up: String,
    pub score: u32,
    pub reasons: Vec<String>,
    pub board: Option<Source>,
    pub research: Vec<Reference>,
    pub first_seen: String,
    pub last_seen: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Reference {
    pub title: String,
    pub url: String,
    pub snippet: String,
}

pub const STAGES: &[&str] = &[
    "Neu",
    "Merkliste",
    "In Arbeit",
    "Versand prüfen",
    "Beworben",
    "Gespräch",
    "Angebot",
    "Absage",
    "Ignoriert",
];

#[derive(Default, Debug, Serialize, Deserialize)]
pub struct Run {
    pub time: String,
    pub query: String,
    pub logs: Vec<String>,
    pub failed: Vec<Source>,
    pub keys: Vec<String>,
}

#[derive(Default)]
pub struct Workspace {
    pub profile: Profile,
    pub entries: BTreeMap<String, Entry>,
    pub runs: Vec<Run>,
}

pub fn web_url(s: &str) -> Option<url::Url> {
    let url = url::Url::parse(s).ok()?;
    (matches!(url.scheme(), "https" | "http")
        && url.host_str().is_some()
        && url.username().is_empty()
        && url.password().is_none())
    .then_some(url)
}

pub fn target(s: &str) -> String {
    let Some(url) = web_url(s) else {
        return String::new();
    };
    let host = url.host_str().unwrap().trim_start_matches("job-");
    let path = url
        .path()
        .trim_end_matches('/')
        .trim_end_matches("/apply")
        .trim_end_matches("/application");
    format!("{host}{path}").to_lowercase()
}

fn terms(s: &str) -> impl Iterator<Item = String> + '_ {
    s.split([',', ';'])
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Mode {
    Remote,
    Hybrid,
    Onsite,
    Unknown,
}

impl Mode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Remote => "Remote möglich",
            Self::Hybrid => "Hybrid",
            Self::Onsite => "Vor Ort",
            Self::Unknown => "Arbeitsort offen",
        }
    }

    pub fn detect(text: &str) -> Self {
        use regex::Regex;
        use std::sync::LazyLock;
        static NEG: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(
            r"\b(?:kein[e]?|no|not|nicht|ohne) (?:fully )?(?:remote|home ?office|mobiles arbeiten)\b|\b(?:home ?office|remote[ -]?(?:work)?) (?:is |ist )?(?:not (?:possible|available|allowed)|nicht möglich|ausgeschlossen)\b").unwrap()
        });
        static MIX: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(
            r"\b(?:hybrid\w*|teilweise remote|partly remote|teilweise im home ?office|[1-4] (?:tage?|days?) (?:im )?(?:home ?office|remote)|(?:home ?office|remote) [1-4] (?:tage?|days?))\b").unwrap()
        });
        static HOME: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(
            r"\b(?:home ?office|remote|mobiles arbeiten|work from home|telecommute|telework|ortsunabhängig)\b").unwrap()
        });
        static OFFICE: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"\b(?:vor ort|präsenz\w*|on ?site|in office|büropflicht)\b").unwrap()
        });
        let text = text.to_lowercase().replace(['-', '–', '‑'], " ");
        if NEG.is_match(&text) {
            return Self::Onsite;
        }
        if MIX.is_match(&text) {
            return Self::Hybrid;
        }
        match (HOME.is_match(&text), OFFICE.is_match(&text)) {
            (true, true) => Self::Hybrid,
            (true, false) => Self::Remote,
            (false, true) => Self::Onsite,
            (false, false) => Self::Unknown,
        }
    }
}

fn folded(text: &str) -> String {
    text.to_lowercase()
        .replace('ä', "ae")
        .replace('ö', "oe")
        .replace('ü', "ue")
        .replace('ß', "ss")
}

impl Job {
    pub fn mode(&self) -> Mode {
        if let Some(mode) = self.work_mode {
            return mode;
        }
        let value = Mode::detect(&format!(
            "{} {} {}",
            self.title, self.location, self.description
        ));
        if self.remote && value != Mode::Hybrid {
            Mode::Remote
        } else {
            value
        }
    }
    pub fn key(&self) -> String {
        if let Some(mut url) = web_url(&self.url) {
            url.set_fragment(None);
            let keep = url
                .query_pairs()
                .filter(|(k, _)| !k.starts_with("utm_") && k != "gh_src")
                .map(|(k, v)| (k.into_owned(), v.into_owned()))
                .collect::<Vec<_>>();
            url.set_query(None);
            if !keep.is_empty() {
                url.query_pairs_mut().extend_pairs(keep);
            }
            return url.to_string();
        }
        format!("{}:{}", self.source, self.id)
    }
    pub fn text(&self) -> String {
        format!(
            "{}\n{}\n{}\n{}",
            self.title, self.company, self.location, self.description
        )
    }
}

impl Profile {
    pub fn rank(&self, job: &Job) -> Option<(u32, Vec<String>)> {
        let company = job.company.to_lowercase();
        if (self.remote && !job.remote) || terms(&self.exclude).any(|s| company.contains(&s)) {
            return None;
        }
        let title = folded(&job.title);
        let text = folded(&job.text());
        let mut score = 0;
        let mut reasons = Vec::new();
        let words: Vec<_> = self.query.split_whitespace().map(folded).collect();
        let hits = words.iter().filter(|w| title.contains(*w)).count();
        if self.require_title && hits != words.len() {
            return None;
        }
        if hits > 0 {
            score += (50 * hits / words.len()) as u32;
            reasons.push(format!("Titel: {hits}/{} Begriffe", words.len()));
        } else if words.iter().any(|w| text.contains(w)) {
            score += 10;
            reasons.push("Suchbegriff im Text".into());
        }
        if terms(&self.region).any(|r| folded(&job.location).contains(&folded(&r))) {
            score += 20;
            reasons.push("Zielregion".into());
        } else if self.require_region && !self.region.trim().is_empty() {
            return None;
        } else if job.remote && !self.region.trim().is_empty() {
            score += 10;
            reasons.push("Remote".into());
        }
        let mut skills: Vec<_> = terms(&self.skills)
            .chain(self.confirmed.iter().map(|s| s.to_lowercase()))
            .collect();
        skills.sort();
        skills.dedup();
        let found: Vec<_> = skills
            .iter()
            .filter(|s| text.contains(&folded(s)))
            .cloned()
            .collect();
        if !found.is_empty() {
            score += (30 * found.len() / skills.len()) as u32;
            reasons.push(format!("Begriffe: {}", found.join(", ")));
        }
        let maximum = 50
            + if self.region.trim().is_empty() { 0 } else { 20 }
            + if skills.is_empty() { 0 } else { 30 };
        Some((score * 100 / maximum, reasons))
    }
}

impl Workspace {
    pub fn add(&mut self, mut job: Job, source: Option<Source>) -> Option<String> {
        let mode = job.mode();
        job.work_mode = Some(mode);
        job.remote = matches!(mode, Mode::Hybrid | Mode::Remote);
        let (score, reasons) = self.profile.rank(&job)?;
        let key = job.key();
        let key = if self.entries.contains_key(&key) {
            key
        } else {
            self.entries
                .iter()
                .find(|(_, e)| {
                    e.job.source == job.source && !job.id.is_empty() && e.job.id == job.id
                })
                .map(|(k, _)| k.clone())
                .unwrap_or(key)
        };
        let entry = self.entries.entry(key.clone()).or_insert_with(|| Entry {
            status: "Neu".into(),
            ..Default::default()
        });
        // A web snippet must never replace a board's verified posting.
        if source.as_ref().is_some_and(|s| s.name == "SearXNG")
            && entry.board.as_ref().is_some_and(|s| s.name != "SearXNG")
        {
            return Some(key);
        }
        entry.job = job;
        entry.last_seen = chrono::Local::now().date_naive().to_string();
        if entry.first_seen.is_empty() {
            entry.first_seen = entry.last_seen.clone();
        }
        entry.board = source;
        entry.score = score;
        entry.reasons = reasons;
        Some(key)
    }
}

pub fn demo() -> Vec<Job> {
    [
        (
            "Rust Developer",
            "Nordlicht Beispiel GmbH",
            "Berlin",
            true,
            "Rust, SQL, Git, PostgreSQL und Linux. Flexible Arbeitszeiten.",
        ),
        (
            "Data Analyst",
            "Beispiel Labor",
            "Hamburg",
            false,
            "Python, SQL und Excel. Vollzeit vor Ort.",
        ),
        (
            "Frontend Engineer",
            "Muster Studio",
            "München",
            true,
            "TypeScript und React. Erfahrung mit Designsystemen.",
        ),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (title, company, location, remote, description))| Job {
        id: i.to_string(),
        source: "Demo".into(),
        title: title.into(),
        company: company.into(),
        location: location.into(),
        description: description.into(),
        remote,
        work_mode: None,
        details: Default::default(),
        url: String::new(),
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn optional_hard_filters_exclude_wrong_city_or_title() {
        let p = Profile {
            query: "Rust Developer".into(),
            region: "Berlin, Hamburg".into(),
            require_title: true,
            require_region: true,
            ..Default::default()
        };
        let mut job = demo().remove(0);
        assert!(p.rank(&job).is_some());
        job.location = "Sydney".into();
        assert!(p.rank(&job).is_none());
        job.location = "Hamburg".into();
        job.title = "Python Developer".into();
        assert!(p.rank(&job).is_none());
    }

    #[test]
    fn local_language_and_professions() {
        for (role, skill, variant) in [
            ("Pflege", "Wundversorgung", "Wundversorgung"),
            ("Elektriker", "Prüfung", "Pruefung"),
            ("Verwaltung", "Büro", "Buero"),
            ("Verkauf", "Kasse", "Kasse"),
            ("Entwickler", "Rust", "Rust"),
        ] {
            let mut p = Profile {
                query: role.into(),
                ..Default::default()
            };
            let j = Job {
                title: role.into(),
                description: variant.into(),
                ..Default::default()
            };
            assert_eq!(p.rank(&j).unwrap().0, 100);
            p.skills = skill.into();
            assert_eq!(p.rank(&j).unwrap().0, 100);
        }
    }
    #[test]
    fn bilingual_work_modes() {
        use Mode::*;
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
    fn rank_filter_and_repeat() {
        let mut w = Workspace::default();
        w.profile.query = "Rust".into();
        w.profile.remote = true;
        w.profile.region = "Berlin".into();
        w.profile.confirmed.push("SQL".into());
        let jobs = demo();
        assert!(w.add(jobs[1].clone(), None).is_none());
        let k = w.add(jobs[0].clone(), None).unwrap();
        assert_eq!(w.entries[&k].score, 100);
        w.entries.get_mut(&k).unwrap().notes = "Test".into();
        w.add(jobs[0].clone(), None);
        assert_eq!(w.entries[&k].notes, "Test");
        assert_eq!(w.entries.len(), 1);
    }
    #[test]
    fn links() {
        assert!(web_url("file:///secret").is_none());
        assert!(web_url("https://user@example.org").is_none());
        assert_eq!(
            target("https://jobs.lever.co/X/12/apply/?t=1"),
            target("https://jobs.lever.co/x/12")
        );
        assert_eq!(
            target("https://job-boards.greenhouse.io/X/jobs/1"),
            target("https://boards.greenhouse.io/x/jobs/1")
        );
    }
}
