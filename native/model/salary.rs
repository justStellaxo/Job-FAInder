//! Reads provider salary texts. Anything ambiguous stays unread and is shown as is.

use regex::Regex;
use std::sync::LazyLock;

pub const CURRENCIES: &[&str] = &["EUR", "CHF", "GBP", "USD"];

/// Ignore only empty markers and zero amounts. Real but unparseable
/// descriptions must still be shown in the words of the source.
pub fn stated(text: &str) -> Option<&str> {
    static EMPTY: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"(?i)^(?:[-–—]+|null|n/?a|n\.a\.|k\. ?a\.|keine angabe|nicht angegeben|",
            r"not specified|not disclosed|not provided|",
            r"(?:(?:[€$£]|eur|usd|gbp|chf)\s*)?0+(?:[.,]0+)?",
            r"(?:\s*[-–—]\s*0+(?:[.,]0+)?)?(?:\s*(?:[€$£]|eur|usd|gbp|chf))?",
            r"(?:\s*(?:/|pro|per)\s*(?:jahr|year|yr|monat|month|stunde|hour))?)$"
        ))
        .unwrap()
    });
    let text = text.trim();
    (!text.is_empty() && !EMPTY.is_match(text)).then_some(text)
}

impl super::Metadata {
    /// Apply the same rule to values saved before the feed parser learned it.
    pub fn source_salary(&self) -> Option<&str> {
        stated(&self.salary)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Period {
    Year,
    Month,
    Hour,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Salary {
    pub low: Option<f64>,
    pub high: Option<f64>,
    pub currency: &'static str,
    pub period: Period,
}

static AMOUNT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(\d{1,3}(?:[.,'’ \u{a0}\u{202f}]\d{3})+|\d+)(?:[.,](\d{1,2}))?(?:\s?(k|tsd\.?|t€)(?:[^a-z]|$))?",
    )
    .unwrap()
});

/// Amounts in a lowercase text; "50–60k" means thousands for both.
fn amounts(text: &str) -> Vec<f64> {
    let mut found: Vec<(f64, bool)> = AMOUNT
        .captures_iter(text)
        .filter_map(|c| {
            let whole: String = c[1].chars().filter(char::is_ascii_digit).collect();
            let cents = c.get(2).map_or("0", |m| m.as_str());
            let value: f64 = format!("{whole}.{cents}").parse().ok()?;
            let thousands = c.get(3).is_some();
            Some((if thousands { value * 1000. } else { value }, thousands))
        })
        .collect();
    if let [low, (_, true)] = found.as_mut_slice()
        && !low.1
        && low.0 < 1000.
    {
        low.0 *= 1000.;
    }
    found.into_iter().map(|(v, _)| v).collect()
}

/// A single amount as typed by the user, such as "50.000" or "50k".
pub fn amount(text: &str) -> Option<f64> {
    let text = text.trim().to_lowercase();
    let text = text.trim_end_matches(['€', ' ']);
    let hit = AMOUNT.find(text)?;
    match amounts(text)[..] {
        [value] if hit.len() == text.len() && value > 0. => Some(value),
        _ => None,
    }
}

fn single<T: Copy>(text: &str, table: &[(T, &[&str])]) -> Option<T> {
    let mut hits = table
        .iter()
        .filter(|(_, words)| words.iter().any(|w| text.contains(w)));
    let (value, _) = hits.next()?;
    hits.next().is_none().then_some(*value)
}

impl Salary {
    /// Requires one currency, one period and one plausible amount or range.
    pub fn parse(text: &str) -> Option<Self> {
        static YEAR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"/\s*yr\b").unwrap());
        let text = text.to_lowercase();
        let text = YEAR.replace_all(&text, "/year");
        let currency = single(
            &text,
            &[
                (CURRENCIES[0], &["eur", "€"]),
                (CURRENCIES[1], &["chf", "sfr"]),
                (CURRENCIES[2], &["gbp", "£"]),
                (CURRENCIES[3], &["usd", "us$"]),
            ],
        )?;
        let period = single(
            &text,
            &[
                (
                    Some(Period::Year),
                    &["jahr", "jähr", "p.a", "p. a", "year", "annu"],
                ),
                (Some(Period::Month), &["monat", "month", "mtl"]),
                (
                    Some(Period::Hour),
                    &["stunde", "stündl", "hour", "std", "/h"],
                ),
                (
                    None,
                    &["woche", "wöch", "week", "tag", "tägl", "day", "daily"],
                ),
            ],
        )??;
        let plausible = match period {
            Period::Year => 5_000. ..=2_000_000.,
            Period::Month => 200. ..=100_000.,
            Period::Hour => 3. ..=1_000.,
        };
        let has = |words: &[&str]| words.iter().any(|w| text.contains(w));
        let (low, high) = match amounts(&text)[..] {
            [v] if has(&["bis ", "up to", "max"]) => (None, Some(v)),
            [v] if has(&["ab ", "from", "mind", "min", "+"]) => (Some(v), None),
            [v] => (Some(v), Some(v)),
            [low, high] if low <= high && high <= 5. * low => (Some(low), Some(high)),
            _ => return None,
        };
        [low, high]
            .iter()
            .flatten()
            .all(|v| plausible.contains(v))
            .then_some(Self {
                low,
                high,
                currency,
                period,
            })
    }

    /// Narrower than `parse`: amounts in running text are often something else.
    pub fn is_wage(&self) -> bool {
        let range = match self.period {
            Period::Year => 12_000. ..=400_000.,
            Period::Month => 500. ..=25_000.,
            Period::Hour => 8. ..=250.,
        };
        [self.low, self.high]
            .iter()
            .flatten()
            .all(|v| range.contains(v))
    }

    fn yearly_factor(&self) -> f64 {
        match self.period {
            Period::Year => 1.,
            Period::Month => 12.,
            Period::Hour => 40. * 52.,
        }
    }

    /// An open range below the requested minimum leaves the comparison
    /// undecided, just like a different currency.
    pub fn reaches(&self, minimum: f64, currency: &str) -> Option<bool> {
        if self.currency != currency {
            return None;
        }
        let reaches = |v: f64| v * self.yearly_factor() >= minimum;
        match self.high {
            Some(high) => Some(reaches(high)),
            None if self.low.is_some_and(reaches) => Some(true),
            None => None,
        }
    }

    /// Conversion with its assumption; empty for yearly amounts.
    pub fn converted(&self) -> String {
        let basis = match self.period {
            Period::Year => return String::new(),
            Period::Month => "12 Monatsgehältern",
            Period::Hour => "40 Stunden pro Woche",
        };
        let show = |v: f64| thousands(v * self.yearly_factor());
        let range = match (self.low, self.high) {
            (Some(low), Some(high)) if low < high => format!("{}–{}", show(low), show(high)),
            (Some(low), None) => format!("ab {}", show(low)),
            (None, Some(high)) => format!("bis {}", show(high)),
            (Some(v), _) => show(v),
            _ => return String::new(),
        };
        format!(
            "umgerechnet ca. {range} {} pro Jahr bei {basis}",
            self.currency
        )
    }
}

pub fn thousands(value: f64) -> String {
    let digits = format!("{value:.0}");
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clear_salaries_are_normalised() {
        use Period::*;
        for (text, low, high, currency, period) in [
            ("50.000 – 60.000 EUR / Jahr", 50_000., 60_000., "EUR", Year),
            (
                "50000–70000 EUR / per-year-salary",
                50_000.,
                70_000.,
                "EUR",
                Year,
            ),
            ("€50-60k per year", 50_000., 60_000., "EUR", Year),
            ("€80K – €95.5K annually", 80_000., 95_500., "EUR", Year),
            ("CHF 8'500 pro Monat", 8_500., 8_500., "CHF", Month),
            ("3.200,50 € monatlich", 3_200.5, 3_200.5, "EUR", Month),
            ("€20 / hour", 20., 20., "EUR", Hour),
            (
                "USD 100,000 - 120,000 a year",
                100_000.,
                120_000.,
                "USD",
                Year,
            ),
        ] {
            let expected = Salary {
                low: Some(low),
                high: Some(high),
                currency,
                period,
            };
            assert_eq!(Salary::parse(text), Some(expected), "{text}");
        }
        assert_eq!(Salary::parse("bis zu 60.000 € pro Jahr").unwrap().low, None);
        assert_eq!(Salary::parse("ab 45.000 € pro Jahr").unwrap().high, None);
    }

    #[test]
    fn ambiguous_salaries_stay_unread() {
        for text in [
            "",
            "nach Vereinbarung",
            "50.000 – 60.000 EUR",
            "$80k - $100k per year",
            "€81K – €87K • 0.75% – 1.75%",
            "60.000 € / Jahr, 30 Tage Urlaub",
            "20 € pro Stunde, 40 Stunden pro Woche",
            "3.000 € pro Monat, 13 Gehälter",
            "50.000 € oder 55.000 CHF pro Jahr",
            "300 EUR / Tag",
            "60 EUR / Jahr",
        ] {
            assert_eq!(Salary::parse(text), None, "{text}");
        }
    }

    #[test]
    fn an_open_salary_ceiling_does_not_confirm_a_higher_minimum() {
        for text in ["ab 30.000 EUR pro Jahr", "ab 2.500 EUR im Monat"] {
            let pay = Salary::parse(text).unwrap();
            assert_eq!(pay.reaches(29_000., "EUR"), Some(true));
            assert_eq!(pay.reaches(30_000., "EUR"), Some(true));
            assert_eq!(pay.reaches(100_000., "EUR"), None);
            assert_eq!(pay.reaches(30_000., "CHF"), None);
        }
        let capped = Salary::parse("bis 30.000 EUR pro Jahr").unwrap();
        assert_eq!(capped.reaches(30_000., "EUR"), Some(true));
        assert_eq!(capped.reaches(30_001., "EUR"), Some(false));
    }

    #[test]
    fn comparison_names_its_assumption() {
        let month = Salary::parse("4.000–5.000 EUR / Monat").unwrap();
        assert_eq!(month.reaches(60_000., "EUR"), Some(true));
        assert_eq!(month.reaches(60_001., "EUR"), Some(false));
        assert_eq!(month.reaches(10_000., "CHF"), None);
        assert_eq!(
            month.converted(),
            "umgerechnet ca. 48.000–60.000 EUR pro Jahr bei 12 Monatsgehältern"
        );
        let hour = Salary::parse("20 € / Stunde").unwrap();
        assert!(hour.converted().contains("41.600 EUR pro Jahr bei 40"));
        for (typed, value) in [
            ("50.000", Some(50_000.)),
            (" 50k ", Some(50_000.)),
            ("48000 €", Some(48_000.)),
            ("viel", None),
            ("50 bis 60", None),
            ("0", None),
        ] {
            assert_eq!(amount(typed), value, "{typed}");
        }
    }
}
