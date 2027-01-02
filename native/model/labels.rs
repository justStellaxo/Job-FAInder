//! Translate known provider codes only for display and export. The source values
//! remain available for comparisons, filtering and salary calculations.

use super::Metadata;

fn compact(code: &str) -> String {
    code.to_ascii_lowercase().replace([' ', '-', '_'], "")
}

fn contract(code: &str) -> &'static str {
    match compact(code).as_str() {
        "fulltime" | "regularfulltime" => "Vollzeit",
        "parttime" | "regularparttime" => "Teilzeit",
        "regularfulltime(salary)" => "Vollzeit (Gehalt)",
        "regularparttime(salary)" => "Teilzeit (Gehalt)",
        "regularfulltime(hourly)" => "Vollzeit (Stundenlohn)",
        "regularparttime(hourly)" => "Teilzeit (Stundenlohn)",
        "fulltimepermanent" | "permanentfulltime" => "Vollzeit, unbefristet",
        "parttimepermanent" | "permanentparttime" => "Teilzeit, unbefristet",
        "fulltimetemporary" | "temporaryfulltime" | "fulltimefixedterm" => "Vollzeit, befristet",
        "parttimetemporary" | "temporaryparttime" | "parttimefixedterm" => "Teilzeit, befristet",
        "permanent" | "permanentcontract" => "Unbefristet",
        "temporary" | "fixedterm" | "fixedtermcontract" => "Befristet",
        "contract" => "Vertragsarbeit",
        "freelance" | "freelancer" | "contractor" => "Freie Mitarbeit",
        "intern" | "internship" => "Praktikum",
        "workingstudent" => "Werkstudium",
        "apprenticeship" | "apprentice" => "Ausbildung",
        _ => "",
    }
}

pub const LANGUAGES: &[(&str, &[&str])] = &[
    ("Deutsch", &["de", "deu", "ger", "german", "deutsch"]),
    ("Englisch", &["en", "eng", "english", "englisch"]),
    (
        "Französisch",
        &["fr", "fra", "fre", "french", "französisch"],
    ),
    ("Italienisch", &["it", "ita", "italian", "italienisch"]),
    (
        "Niederländisch",
        &["nl", "nld", "dut", "dutch", "niederländisch"],
    ),
    ("Polnisch", &["pl", "pol", "polish", "polnisch"]),
    ("Spanisch", &["es", "spa", "spanish", "spanisch"]),
    (
        "Portugiesisch",
        &["pt", "por", "portuguese", "portugiesisch"],
    ),
];

fn language(code: &str) -> &'static str {
    let lower = code.to_lowercase();
    LANGUAGES
        .iter()
        .find_map(|(name, codes)| codes.contains(&lower.as_str()).then_some(*name))
        .unwrap_or_default()
}

/// Preserve separators and unrecognised parts of a mixed list.
fn labels(raw: &str, lookup: impl Fn(&str) -> String) -> String {
    let separators = [',', ';', '|', '/'];
    let mut result = String::new();
    for part in raw.split_inclusive(separators) {
        let code = part.trim_end_matches(separators).trim();
        let name = lookup(code);
        let name = crate::language::label(if name.is_empty() { code } else { &name });
        if name.is_empty() {
            result.push_str(part);
        } else {
            result.push_str(&part.replacen(code, name, 1));
        }
    }
    result
}

impl Metadata {
    pub fn contract_label(&self) -> String {
        labels(&self.contract, |code| contract(code).into())
    }

    pub fn language_label(&self) -> String {
        labels(&self.language, |code| {
            if let Some((base, region)) = code.split_once(['-', '_'])
                && region.len() == 2
                && region.chars().all(|c| c.is_ascii_alphabetic())
                && !language(base).is_empty()
            {
                return format!(
                    "{} ({})",
                    crate::language::label(language(base)),
                    region.to_ascii_uppercase()
                );
            }
            language(code).into()
        })
    }

    pub fn salary_label(&self) -> String {
        let salary = self.source_salary().unwrap_or_default();
        let Some((amount, period)) = salary.rsplit_once('/') else {
            return salary.to_owned();
        };
        let unit = match compact(period.trim()).as_str() {
            "year" | "yr" | "yearly" | "annual" | "annually" | "peryear" | "peryearsalary" => {
                "Jahr"
            }
            "month" | "monthly" | "permonth" | "permonthsalary" => "Monat",
            "week" | "weekly" | "perweek" | "perweeksalary" => "Woche",
            "day" | "daily" | "perday" | "perdaysalary" => "Tag",
            "hour" | "hourly" | "perhour" | "perhoursalary" => "Stunde",
            _ => return salary.to_owned(),
        };
        tr_format!(
            "{} per {}",
            "{} pro {}",
            amount.trim_end(),
            crate::language::label(unit)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Job, salary::Salary};

    #[test]
    fn provider_codes_are_translated_only_for_display() {
        for (contract, expected) in [
            ("fulltime_permanent", "Vollzeit, unbefristet"),
            ("FullTime", "Vollzeit"),
            ("Regular Full Time (Salary)", "Vollzeit (Gehalt)"),
            ("permanent, full-time", "Unbefristet, Vollzeit"),
            ("PART_TIME, Projektarbeit", "Teilzeit, Projektarbeit"),
            ("Full-time plus bonus", "Full-time plus bonus"),
        ] {
            let job = Job {
                details: Metadata {
                    contract: contract.into(),
                    language: "en".into(),
                    salary: "85000–175000 USD / per-year-salary".into(),
                    ..Default::default()
                },
                ..Default::default()
            };
            let d = &job.details;
            let summary = d.summary();
            assert!(summary.contains(&format!("Vertrag: {expected}")));
            assert!(summary.contains("Sprache: Englisch"));
            assert!(summary.contains("Vergütung laut Quelle: 85000–175000 USD pro Jahr"));
            assert!(job.overview().contains(&summary));
            assert_eq!(d.contract, contract);
            assert_eq!(d.language, "en");
            assert_eq!(d.salary, "85000–175000 USD / per-year-salary");
            assert!(Salary::parse(&d.salary).is_some());
        }
    }

    #[test]
    fn unknown_labels_and_missing_periods_are_preserved() {
        let mut d = Metadata {
            contract: "unknown_contract".into(),
            language: "de-AT, en_DE / xy".into(),
            ..Default::default()
        };
        assert_eq!(d.contract_label(), d.contract);
        assert_eq!(d.language_label(), "Deutsch (AT), Englisch (DE) / xy");
        for (raw, expected) in [
            ("18–20 USD / hourly", "18–20 USD pro Stunde"),
            ("20 EUR/hour", "20 EUR pro Stunde"),
            ("3000 CHF / MONTH", "3000 CHF pro Monat"),
            ("50000 EUR", "50000 EUR"),
            ("120 EUR / unknown", "120 EUR / unknown"),
        ] {
            d.salary = raw.into();
            assert_eq!(d.salary_label(), expected);
        }
    }
}
