use crate::model::{
    Criteria, Job, Mode, parse_date,
    salary::{self, Salary},
};
use chrono::{Days, Local, NaiveDate};
use regex::{Regex, RegexBuilder};

type Classes = &'static [(&'static str, &'static [&'static str])];

pub(super) const HOURS: Classes = &[
    ("Vollzeit", &["vollzeit", "fulltime", "volloder", "fullor"]),
    ("Teilzeit", &["teilzeit", "parttime", "minijob"]),
];
pub(super) const CONTRACTS: Classes = &[
    (
        "Unbefristet",
        &["unbefristet", "permanent", "festanstellung"],
    ),
    (
        "Befristet",
        &["befristet", "temporary", "fixedterm", "contract"],
    ),
    (
        "Praktikum oder Werkstudium",
        &["praktik", "internship", "werkstud", "workingstudent"],
    ),
    (
        "Ausbildung",
        &[
            "ausbildung",
            "auszubildend",
            "azubi",
            "apprentice",
            "trainee",
        ],
    ),
    (
        "Freie Mitarbeit",
        &["freelance", "freiberuf", "freiemitarbeit", "contractor"],
    ),
];
pub(super) const LANGUAGES: Classes = &[
    ("Deutsch", &["de", "deu", "ger", "german", "deutsch"]),
    ("Englisch", &["en", "eng", "english", "englisch"]),
    ("Französisch", &["fr", "french", "französisch"]),
    ("Italienisch", &["it", "italian", "italienisch"]),
    ("Niederländisch", &["nl", "dutch", "niederländisch"]),
    ("Polnisch", &["pl", "polish", "polnisch"]),
    ("Spanisch", &["es", "spanish", "spanisch"]),
];
pub(super) const AGES: &[(u32, &str)] = &[
    (0, "Beliebiges Datum"),
    (1, "Seit gestern"),
    (7, "Letzte 7 Tage"),
    (14, "Letzte 14 Tage"),
    (30, "Letzte 30 Tage"),
    (90, "Letzte 90 Tage"),
];

/// Whether the source names the wanted class; `None` if it names none of them.
fn classified(text: &str, wanted: &str, classes: Classes) -> Option<bool> {
    let intern = text
        .split(|c: char| !c.is_alphanumeric())
        .any(|w| w.eq_ignore_ascii_case("intern"));
    let mut text: String = text
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect();
    if intern {
        text.push_str(" internship");
    }
    let limited = text.replace("unbefristet", "");
    let mut known = false;
    for (label, words) in classes {
        let text = if *label == "Befristet" {
            &limited
        } else {
            &text
        };
        if words.iter().any(|w| text.contains(w)) {
            known = true;
            if *label == wanted {
                return Some(true);
            }
        }
    }
    known.then_some(false)
}

/// "de-AT" and "German" are German, "en-DE" is not.
fn speaks(text: &str, wanted: &str) -> Option<bool> {
    let words = LANGUAGES.iter().find(|(label, _)| *label == wanted)?.1;
    let text = text.to_lowercase();
    let mut named = text
        .split([',', ';', '/', ' '])
        .filter_map(|s| s.split(['-', '_']).next())
        .filter(|s| !s.is_empty())
        .peekable();
    named.peek()?;
    Some(named.any(|s| words.contains(&s)))
}

/// Text, status and run belong to the current view, `criteria` is kept per profile.
#[derive(Default, Clone, PartialEq)]
pub(super) struct Filter {
    pub text: String,
    pub stage: String,
    pub run: Option<usize>,
    /// Within `run`, only jobs it found for the first time.
    pub fresh: bool,
    pub page: usize,
    pub criteria: Criteria,
}

/// A filter prepared for many jobs.
pub(super) struct Matcher<'a> {
    criteria: &'a Criteria,
    words: Vec<Regex>,
    cutoff: Option<NaiveDate>,
    minimum: Option<f64>,
}

impl Filter {
    pub fn matcher(&self) -> Matcher<'_> {
        let words = self.text.split_whitespace().map(|w| {
            let mut pattern = regex::escape(w).to_lowercase();
            for (umlaut, plain) in [("ä", "ae"), ("ö", "oe"), ("ü", "ue"), ("ß", "ss")] {
                pattern = pattern
                    .replace(umlaut, plain)
                    .replace(plain, &format!("(?:{umlaut}|{plain})"));
            }
            RegexBuilder::new(&pattern)
                .case_insensitive(true)
                .size_limit(10_000_000)
                .build()
                .ok()
        });
        Matcher {
            criteria: &self.criteria,
            words: words.flatten().collect(),
            cutoff: self.cutoff(),
            minimum: salary::amount(&self.criteria.min_salary),
        }
    }

    #[cfg(test)]
    fn includes(&self, job: &Job) -> bool {
        self.matcher().includes(job)
    }

    fn cutoff(&self) -> Option<NaiveDate> {
        let c = &self.criteria;
        let recent = (c.days > 0)
            .then(|| {
                Local::now()
                    .date_naive()
                    .checked_sub_days(Days::new(c.days.into()))
            })
            .flatten();
        recent.max(parse_date(&c.since))
    }

    /// Hints for input that cannot be read and is therefore not applied.
    pub fn problems(&self) -> Vec<&'static str> {
        let c = &self.criteria;
        let mut out = Vec::new();
        if !c.since.trim().is_empty() && parse_date(&c.since).is_none() {
            out.push(
                "Datum nicht lesbar und nicht angewendet. Beispiel: 2027-01-15 oder 15.01.2027",
            );
        }
        if !c.min_salary.trim().is_empty() && salary::amount(&c.min_salary).is_none() {
            out.push("Mindestgehalt nicht lesbar und nicht angewendet. Beispiel: 50.000");
        }
        out
    }

    /// Active filters, each with the filter that remains once it is removed.
    pub fn active(&self) -> Vec<(String, Filter)> {
        let mut out = Vec::new();
        let mut chip = |label: String, clear: fn(&mut Filter)| {
            let mut rest = Filter {
                page: 0,
                ..self.clone()
            };
            clear(&mut rest);
            out.push((label, rest));
        };
        let c = &self.criteria;
        if !self.text.trim().is_empty() {
            chip(format!("Text: {}", self.text.trim()), |f| f.text.clear());
        }
        if !self.stage.is_empty() {
            chip(format!("Status: {}", self.stage), |f| f.stage.clear());
        }
        if c.remote {
            chip("Remote oder hybrid".into(), |f| f.criteria.remote = false);
        }
        if !c.source.is_empty() {
            chip(format!("Quelle: {}", c.source), |f| {
                f.criteria.source.clear()
            });
        }
        if c.days > 0 {
            let label = AGES.iter().find(|(d, _)| *d == c.days);
            chip(
                label.map_or_else(|| format!("Letzte {} Tage", c.days), |(_, s)| (*s).into()),
                |f| f.criteria.days = 0,
            );
        }
        if let Some(date) = parse_date(&c.since) {
            chip(format!("Seit {}", date.format("%d.%m.%Y")), |f| {
                f.criteria.since.clear()
            });
        }
        if !c.hours.is_empty() {
            chip(c.hours.clone(), |f| f.criteria.hours.clear());
        }
        if !c.contract.is_empty() {
            chip(c.contract.clone(), |f| f.criteria.contract.clear());
        }
        if !c.language.is_empty() {
            chip(format!("Sprache: {}", c.language), |f| {
                f.criteria.language.clear()
            });
        }
        if let Some(min) = salary::amount(&c.min_salary) {
            let label = format!("Ab {} {} pro Jahr", salary::thousands(min), currency(c));
            chip(label, |f| f.criteria.min_salary.clear());
        }
        if c.with_salary {
            chip("Nur mit Gehaltsangabe".into(), |f| {
                f.criteria.with_salary = false
            });
        }
        if c.hide_missing {
            chip("Ohne Angabe ausgeblendet".into(), |f| {
                f.criteria.hide_missing = false
            });
        }
        out
    }
}

pub(super) fn currency(c: &Criteria) -> &str {
    if c.currency.is_empty() {
        salary::CURRENCIES[0]
    } else {
        &c.currency
    }
}

impl Matcher<'_> {
    pub fn includes(&self, job: &Job) -> bool {
        let c = self.criteria;
        let d = &job.details;
        let known = |value: Option<bool>| value.unwrap_or(!c.hide_missing);
        (c.source.is_empty() || job.source.eq_ignore_ascii_case(&c.source))
            && (!c.with_salary || !d.salary.trim().is_empty())
            && (!c.remote
                || known(match job.mode() {
                    Mode::Unknown => None,
                    mode => Some(mode != Mode::Onsite),
                }))
            && self
                .cutoff
                .is_none_or(|cutoff| known(parse_date(&d.published).map(|date| date >= cutoff)))
            && (c.hours.is_empty() || known(classified(&d.contract, &c.hours, HOURS)))
            && (c.contract.is_empty() || known(classified(&d.contract, &c.contract, CONTRACTS)))
            && (c.language.is_empty() || known(speaks(&d.language, &c.language)))
            && self.minimum.is_none_or(|minimum| {
                known(Salary::parse(&d.salary).and_then(|s| s.reaches(minimum, currency(c))))
            })
            && self.words.iter().all(|w| {
                [&job.title, &job.company, &job.location, &job.description]
                    .iter()
                    .any(|s| w.is_match(s))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(change: impl Fn(&mut Criteria)) -> Filter {
        let mut f = Filter::default();
        change(&mut f.criteria);
        f
    }

    fn job(change: impl Fn(&mut Job)) -> Job {
        let mut j = Job {
            title: "Pflegefachkraft".into(),
            company: "Klinik Süd".into(),
            description: "Büro und Station".into(),
            work_mode: Some(Mode::Onsite),
            ..Default::default()
        };
        change(&mut j);
        j
    }

    #[test]
    fn missing_values_are_kept_unless_hidden() {
        let filters: [fn(&mut Criteria); 6] = [
            |c| c.remote = true,
            |c| c.days = 7,
            |c| c.hours = "Teilzeit".into(),
            |c| c.contract = "Unbefristet".into(),
            |c| c.language = "Deutsch".into(),
            |c| c.min_salary = "50.000".into(),
        ];
        let unknown = job(|j| j.work_mode = Some(Mode::Unknown));
        let other = job(|j| {
            j.details.published = "2020-01-01".into();
            j.details.contract = "Full-time, temporary".into();
            j.details.language = "en-DE".into();
            j.details.salary = "3.000 € / Monat".into();
        });
        let good = job(|j| {
            j.work_mode = Some(Mode::Hybrid);
            j.details.published = Local::now().date_naive().to_string();
            j.details.contract = "permanent, part-time".into();
            j.details.language = "de-AT".into();
            j.details.salary = "40.000–55.000 EUR / Jahr".into();
        });
        for set in filters {
            let mut f = with(set);
            assert_eq!(f.active().len(), 1);
            assert!(f.includes(&unknown) && f.includes(&good) && !f.includes(&other));
            f.criteria.hide_missing = true;
            assert!(!f.includes(&unknown) && f.includes(&good) && !f.includes(&other));
        }
        assert!(!with(|c| c.with_salary = true).includes(&unknown));
        assert!(with(|c| c.hide_missing = true).includes(&unknown));
    }

    #[test]
    fn unreadable_input_is_reported_and_not_applied() {
        for since in ["2026-13-40", "gestern", "2026"] {
            let f = with(|c| c.since = since.into());
            assert!(f.includes(&job(|_| ())) && f.active().is_empty());
            assert_eq!(f.problems().len(), 1);
        }
        let f = with(|c| c.since = "01.12.2026".into());
        assert!(f.problems().is_empty());
        assert!(!f.includes(&job(|j| j.details.published = "2026-11-30".into())));
        assert!(f.includes(&job(|j| j.details.published = "2026-12-01".into())));
        let f = with(|c| c.min_salary = "viel".into());
        assert!(f.includes(&job(|_| ())) && f.problems().len() == 1);
    }

    #[test]
    fn salaries_in_other_currencies_are_not_compared() {
        let j = job(|j| j.details.salary = "20.000 CHF pro Jahr".into());
        let mut f = with(|c| c.min_salary = "50000".into());
        assert!(f.includes(&j));
        f.criteria.hide_missing = true;
        assert!(!f.includes(&j));
        f.criteria.hide_missing = false;
        f.criteria.currency = "CHF".into();
        assert!(!f.includes(&j));
    }

    #[test]
    fn classes_and_text() {
        for (text, wanted, expected) in [
            ("unbefristet", "Befristet", Some(false)),
            ("FullTime", "Vollzeit", Some(true)),
            ("Intern", "Praktikum oder Werkstudium", Some(true)),
            ("International", "Praktikum oder Werkstudium", None),
        ] {
            let table = if wanted == "Vollzeit" {
                HOURS
            } else {
                CONTRACTS
            };
            assert_eq!(classified(text, wanted, table), expected, "{text}");
        }
        for (text, hit) in [
            ("pflege süd", true),
            ("PFLEGE sued", true),
            ("buero", true),
            ("pflege (", false),
            ("Pflege Nord", false),
        ] {
            let f = Filter {
                text: text.into(),
                ..Default::default()
            };
            assert_eq!(f.includes(&job(|_| ())), hit, "{text}");
        }
    }

    #[test]
    fn active_filters_are_removed_one_by_one() {
        let mut f = with(|c| {
            c.remote = true;
            c.days = 7;
            c.language = "Deutsch".into();
        });
        f.stage = "Neu".into();
        f.run = Some(2);
        for left in (0..4).rev() {
            let (_, rest) = f.active().remove(0);
            assert_eq!((rest.active().len(), rest.run), (left, Some(2)));
            f = rest;
        }
    }
}
