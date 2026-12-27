use super::Transfer;
use crate::{cv, model::*};
use anyhow::{Context, Result, ensure};

const HEADER: [&str; 24] = [
    "Status",
    "Titel",
    "Arbeitgeber",
    "Ort",
    "Arbeitsmodell",
    "Quelle",
    "Fundort",
    "Originallink",
    "Passung zum Profil in %",
    "Beworben am",
    "Bewerbungsweg",
    "Wiedervorlage",
    "Notizen",
    "Veröffentlicht",
    "Frist",
    "Vertrag",
    "Sprache",
    "Vergütung laut Quelle",
    "Erfasst am",
    "Zuletzt geladen",
    "Aktualisiert laut Quelle",
    "Textänderung erkannt am",
    "Ort, Vergütung oder Frist geändert am",
    "Quellenhinweis",
];

/// Spreadsheets run cells starting with these characters as formulas, even inside quotes.
fn risky(value: &str) -> bool {
    value
        .trim_start_matches([' ', '\u{a0}', '\n'])
        .starts_with(['=', '+', '-', '@', '\t', '\r', '＝', '＋', '－', '＠'])
}

fn cell(value: &str) -> String {
    format!(
        "\"{}{}\"",
        if risky(value) { "'" } else { "" },
        value.replace('"', "\"\"")
    )
}

/// Semicolons and a byte order mark, as German Excel expects them.
pub fn table<const N: usize>(
    header: [&str; N],
    rows: impl IntoIterator<Item = [String; N]>,
) -> String {
    let mut out = String::from("\u{feff}");
    for row in std::iter::once(header.map(str::to_owned)).chain(rows) {
        out.push_str(&row.map(|c| cell(&c)).join(";"));
        out.push_str("\r\n");
    }
    out
}

pub fn csv<'a>(entries: impl IntoIterator<Item = &'a Entry>) -> String {
    csv_with_scores(entries, |e| e.score)
}

pub fn csv_with_scores<'a>(
    entries: impl IntoIterator<Item = &'a Entry>,
    score: impl Fn(&Entry) -> u32,
) -> String {
    let rows = entries.into_iter().map(|e| {
        let (job, d) = (&e.job, &e.job.details);
        let score = score(e).to_string();
        let credit = crate::sources::export_credit(&job.source);
        let row: [&str; HEADER.len()] = [
            &e.status,
            &job.title,
            // Retain the source field verbatim, including leading control
            // characters which cell() must escape for spreadsheet readers.
            match e.employer() {
                Some(name) if name == job.company.trim() => &job.company,
                other => other.unwrap_or_default(),
            },
            &job.location,
            job.mode().label(),
            &job.source,
            &e.origin,
            &job.url,
            &score,
            &e.applied_on,
            &e.channel,
            &e.follow_up,
            &e.notes,
            &d.published,
            &d.expires,
            &d.contract_label(),
            &d.language_label(),
            &d.salary_label(),
            &e.first_seen,
            &e.last_seen,
            &d.updated,
            &e.changed_on,
            &e.details_changed_on,
            &credit,
        ];
        row.map(str::to_owned)
    });
    table(HEADER, rows)
}

/// Fields of the import with the usual headings of other tables, in lower case.
pub const FIELDS: [(&str, &[&str]); 10] = [
    (
        "Titel",
        &[
            "titel",
            "stelle",
            "stellentitel",
            "position",
            "jobtitel",
            "job",
            "beruf",
            "title",
        ],
    ),
    (
        "Arbeitgeber",
        &["arbeitgeber", "firma", "unternehmen", "company", "employer"],
    ),
    (
        "Ort",
        &["ort", "arbeitsort", "standort", "location", "city"],
    ),
    (
        "Originallink",
        &["originallink", "link", "url", "adresse der anzeige"],
    ),
    ("Status", &["status", "stand", "ergebnis"]),
    (
        "Beworben am",
        &["beworben am", "bewerbungsdatum", "datum", "date", "applied"],
    ),
    (
        "Bewerbungsweg",
        &["bewerbungsweg", "weg", "art der bewerbung", "channel"],
    ),
    (
        "Fundort",
        &["fundort", "gefunden über", "quelle", "portal", "source"],
    ),
    (
        "Wiedervorlage",
        &["wiedervorlage", "erinnerung", "follow-up"],
    ),
    (
        "Notizen",
        &["notizen", "notiz", "bemerkung", "bemerkungen", "notes"],
    ),
];

const MAX_BYTES: usize = 10_000_000;

/// A foreign table, waiting for the user's assignment of its columns.
#[derive(Default)]
pub struct Sheet {
    pub header: Vec<String>,
    columns: std::collections::HashMap<String, usize>,
    pub rows: Vec<Vec<String>>,
    /// First physical line and index in `rows`. Empty records have no cells.
    pub records: Vec<(usize, Option<usize>)>,
    /// Heading of the column for each entry of `FIELDS`; empty is not imported.
    pub map: [String; FIELDS.len()],
}

fn clean(value: &str) -> String {
    let text = value.trim();
    // The mark that `cell` puts in front of formulas.
    let text = text.strip_prefix('\'').filter(|s| risky(s)).unwrap_or(text);
    text.chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
        .collect()
}

impl Sheet {
    fn push(&mut self, line: usize, row: Vec<String>) {
        let empty = row.iter().all(String::is_empty);
        if self.header.is_empty() {
            if !empty {
                self.header = row;
            }
            return;
        }
        let index = (!empty).then(|| {
            self.rows.push(row);
            self.rows.len() - 1
        });
        self.records.push((line, index));
    }

    fn split(&mut self, text: &str, separator: char, transfer: &Transfer) -> Result<()> {
        let (mut row, mut value) = (Vec::new(), String::new());
        let (mut line, mut start) = (1, 1);
        let mut quoted = false;
        let mut chars = text.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '"' if quoted && chars.peek() == Some(&'"') => {
                    value.push('"');
                    chars.next();
                }
                '"' if quoted => quoted = false,
                '"' if value.trim().is_empty() => {
                    value.clear();
                    quoted = true;
                }
                '\n' | '\r' => {
                    if c == '\r' && chars.peek() == Some(&'\n') {
                        chars.next();
                    }
                    transfer.check()?;
                    line += 1;
                    if quoted {
                        value.push('\n');
                    } else {
                        row.push(clean(&value));
                        value.clear();
                        self.push(start, std::mem::take(&mut row));
                        start = line;
                    }
                }
                c if c == separator && !quoted => {
                    row.push(clean(&value));
                    value.clear();
                }
                c => value.push(c),
            }
        }
        ensure!(
            !quoted,
            "Zeile {start}: Schließendes Anführungszeichen fehlt."
        );
        // A final newline ends the last record. It does not start a blank one.
        if !text.ends_with(['\r', '\n']) {
            row.push(clean(&value));
            self.push(start, row);
        }
        Ok(())
    }

    #[cfg(test)]
    pub fn read(data: &[u8]) -> Result<Self> {
        Self::parse(data, &Transfer::default())
    }

    pub fn open(path: &std::path::Path, transfer: &Transfer) -> Result<Self> {
        use std::io::Read;
        const IO: &str = "CSV konnte nicht gelesen werden. Bitte prüfen, ob die Datei noch vorhanden ist und geöffnet werden darf, oder eine andere Datei wählen.";
        let mut file = std::fs::File::open(path)
            .context(IO)?
            .take(MAX_BYTES as u64 + 1);
        let mut bytes = Vec::new();
        let mut block = [0; 32 * 1024];
        loop {
            transfer.check()?;
            let n = file.read(&mut block).context(IO)?;
            if n == 0 {
                break;
            }
            bytes.extend_from_slice(&block[..n]);
        }
        Self::parse(&bytes, transfer)
    }

    fn parse(data: &[u8], transfer: &Transfer) -> Result<Self> {
        transfer.check()?;
        ensure!(data.len() <= MAX_BYTES, "Die Tabelle ist größer als 10 MB.");
        let text = cv::decode_text(data)?;
        let text = text.trim_start_matches('\u{feff}');
        let first = text
            .split(['\r', '\n'])
            .find(|s| !s.trim().is_empty())
            .unwrap_or_default();
        let separator = [';', ',', '\t']
            .into_iter()
            .rev()
            .max_by_key(|c| first.matches(*c).count())
            .unwrap_or(';');
        let mut sheet = Self::default();
        sheet.split(text, separator, transfer)?;
        ensure!(
            !sheet.records.is_empty() && sheet.header.len() > 1,
            "Keine Tabelle erkannt. Erwartet werden Überschriften in der ersten Zeile und mindestens zwei Spalten."
        );
        for (i, name) in sheet.header.iter_mut().enumerate() {
            transfer.check()?;
            // The assignment refers to headings, so each needs its own.
            if name.is_empty() || sheet.columns.contains_key(name.as_str()) {
                *name = format!("{name} (Spalte {})", i + 1).trim().into();
                while sheet.columns.contains_key(name.as_str()) {
                    name.push('*');
                }
            }
            sheet.columns.insert(name.clone(), i);
        }
        sheet.map = FIELDS.map(|(_, names)| {
            names
                .iter()
                .find_map(|n| sheet.header.iter().find(|h| h.to_lowercase() == *n))
                .cloned()
                .unwrap_or_default()
        });
        Ok(sheet)
    }

    /// The import uses exactly the same conversions as the preview.
    pub fn entry(&self, row: &[String]) -> Option<Entry> {
        self.checked_entry(row).map(|(entry, _)| entry)
    }

    /// Entry without key or score, with the values that only fit in the notes.
    pub fn checked_entry(&self, row: &[String]) -> Option<(Entry, Vec<String>)> {
        let [
            title,
            company,
            location,
            url,
            status,
            applied,
            channel,
            origin,
            follow_up,
            notes,
        ] = self.map.each_ref().map(|name| {
            self.columns
                .get(name)
                .and_then(|&c| row.get(c))
                .cloned()
                .unwrap_or_default()
        });
        if title.is_empty() && company.is_empty() {
            return None;
        }
        let mut e = Entry {
            job: Job {
                title,
                company,
                location,
                ..Default::default()
            },
            channel,
            origin,
            notes,
            ..Default::default()
        };
        // What does not fit its field stays readable in the notes.
        let mut warnings = Vec::new();
        let mut odd = |name: &str, value: &str| {
            warnings.push(format!("{name} „{value}“"));
            if !e.notes.is_empty() {
                e.notes.push('\n');
            }
            e.notes.push_str(&format!("{name} laut Import: {value}"));
        };
        let mut date = |name: &str, value: &str| {
            if value.is_empty() {
                return String::new();
            }
            if let Some(day) = parse_date(value) {
                return day.to_string();
            }
            odd(name, value);
            String::new()
        };
        e.applied_on = date("Beworben am", &applied);
        e.follow_up = date("Wiedervorlage", &follow_up);
        if !url.is_empty() {
            if web_url(&url).is_some() {
                e.job.url = url;
            } else {
                odd("Link", &url);
            }
        }
        let known = if status.is_empty() {
            None
        } else {
            let lower = status.to_lowercase();
            STAGES.iter().find(|s| s.to_lowercase() == lower)
        };
        if known.is_none() && !status.is_empty() {
            odd("Status", &status);
        }
        e.status = match known {
            Some(s) => s.to_string(),
            // Only a missing status permits an inference from the date. An
            // unrecognised value such as "Nicht beworben" is no proof of sending.
            None if !status.is_empty() || e.applied_on.is_empty() => "Merkliste".into(),
            None => "Beworben".into(),
        };
        if !application_status(&e.status) && !e.applied_on.is_empty() {
            odd("Bewerbungsdatum ohne passenden Status", &applied);
            e.applied_on.clear();
        }
        Some((e, warnings))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_dates_cannot_override_a_conflicting_or_unknown_status() -> Result<()> {
        for (status, expected, keeps_date) in [
            ("Nicht beworben", "Merkliste", false),
            ("Neu", "Neu", false),
            ("Merkliste", "Merkliste", false),
            ("In Arbeit", "In Arbeit", false),
            ("Ignoriert", "Ignoriert", false),
            ("", "Beworben", true),
            ("beworben", "Beworben", true),
            ("Gespräch", "Gespräch", true),
            ("Versand prüfen", "Versand prüfen", true),
        ] {
            let text = format!(
                "Stelle;Firma;Datum;Status;Notizen\nKoch;Meier;01.11.2020;{status};Telefonat"
            );
            let sheet = Sheet::read(text.as_bytes())?;
            let row = &sheet.rows[0];
            let (preview, warnings) = sheet.checked_entry(row).unwrap();
            let entry = sheet.entry(row).unwrap();
            assert_eq!(preview.status, entry.status);
            assert_eq!(preview.applied_on, entry.applied_on);
            assert_eq!(preview.notes, entry.notes);
            assert_eq!(entry.status, expected, "{status}");
            if keeps_date {
                assert!(warnings.is_empty());
                assert_eq!(entry.applied_on, "2020-11-01");
                assert_eq!(entry.notes, "Telefonat");
            } else {
                assert!(entry.applied_on.is_empty());
                assert!(entry.notes.starts_with("Telefonat\n"));
                assert!(entry.notes.contains("01.11.2020"));
                assert!(
                    warnings.contains(&"Bewerbungsdatum ohne passenden Status „01.11.2020“".into())
                );
                if status == "Nicht beworben" {
                    assert!(warnings.contains(&"Status „Nicht beworben“".into()));
                    assert!(entry.notes.contains("Status laut Import: Nicht beworben"));
                }
            }
        }
        Ok(())
    }

    #[test]
    fn csv_and_job_overview_use_the_same_german_labels() -> Result<()> {
        let mut entry = Entry::default();
        let d = &mut entry.job.details;
        d.contract = "fulltime_permanent".into();
        d.language = "en".into();
        d.salary = "85000–175000 USD / per-year-salary".into();
        let overview = entry.job.overview();
        let sheet = Sheet::read(csv([&entry]).as_bytes())?;
        for (column, expected) in [
            ("Vertrag", "Vollzeit, unbefristet"),
            ("Sprache", "Englisch"),
            ("Vergütung laut Quelle", "85000–175000 USD pro Jahr"),
        ] {
            assert!(overview.contains(expected));
            assert_eq!(sheet.rows[0][sheet.columns[column]], expected);
        }
        Ok(())
    }

    #[test]
    fn csv_record_starts_follow_physical_lines() -> Result<()> {
        for end in ["\r\n", "\n", "\r"] {
            let text = [
                "",
                "Titel,Firma,Notizen",
                "Koch,Meyer,\"Text mit \"\"Zitat\"\"",
                "und zweiter Zeile\"",
                "",
                ",,",
                "Maler,Meier,",
                "",
            ]
            .join(end);
            let sheet = Sheet::read(text.as_bytes())?;
            assert_eq!(
                sheet.records,
                [(3, Some(0)), (5, None), (6, None), (7, Some(1))]
            );
            assert_eq!(sheet.rows[0][2], "Text mit \"Zitat\"\nund zweiter Zeile");
            assert_eq!(sheet.rows[1][0], "Maler");
        }
        let broken = Sheet::read(b"Titel;Firma\n\nKoch;\"Meyer\nMaler;Meier")
            .err()
            .unwrap();
        assert!(broken.to_string().contains("Zeile 3"));
        Ok(())
    }
}
