use crate::{cv, model::*};
use anyhow::{Result, ensure};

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
    let rows = entries.into_iter().map(|e| {
        let (job, d) = (&e.job, &e.job.details);
        let score = e.score.to_string();
        let credit = crate::sources::export_credit(&job.source);
        let row: [&str; HEADER.len()] = [
            &e.status,
            &job.title,
            &job.company,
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
            &d.contract,
            &d.language,
            &d.salary,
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
pub struct Sheet {
    pub header: Vec<String>,
    pub rows: Vec<Vec<String>>,
    /// Heading of the column for each entry of `FIELDS`; empty is not imported.
    pub map: [String; FIELDS.len()],
}

fn split(text: &str, separator: char) -> Vec<Vec<String>> {
    let (mut rows, mut row, mut value) = (Vec::new(), Vec::new(), String::new());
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
            '\r' if !quoted && chars.peek() == Some(&'\n') => (),
            '\n' | '\r' if !quoted => {
                row.push(std::mem::take(&mut value));
                rows.push(std::mem::take(&mut row));
            }
            c if c == separator && !quoted => row.push(std::mem::take(&mut value)),
            c => value.push(c),
        }
    }
    row.push(value);
    rows.push(row);
    for value in rows.iter_mut().flatten() {
        let text = value.trim();
        // The mark that `cell` puts in front of formulas.
        let text = text.strip_prefix('\'').filter(|s| risky(s)).unwrap_or(text);
        *value = text
            .chars()
            .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
            .collect();
    }
    rows.retain(|row| row.iter().any(|s| !s.is_empty()));
    rows
}

impl Sheet {
    pub fn read(data: &[u8]) -> Result<Self> {
        ensure!(data.len() <= MAX_BYTES, "Die Tabelle ist größer als 10 MB.");
        let text = cv::decode_text(data)?;
        let text = text.trim_start_matches('\u{feff}');
        let first = text.lines().next().unwrap_or_default();
        let separator = [';', ',', '\t']
            .into_iter()
            .rev()
            .max_by_key(|c| first.matches(*c).count())
            .unwrap_or(';');
        let mut rows = split(text, separator);
        ensure!(
            rows.len() > 1 && rows[0].len() > 1,
            "Keine Tabelle erkannt. Erwartet werden Überschriften in der ersten Zeile und mindestens zwei Spalten."
        );
        let mut header: Vec<String> = Vec::new();
        for (i, name) in rows.remove(0).into_iter().enumerate() {
            // The assignment refers to headings, so each needs its own.
            header.push(if name.is_empty() || header.contains(&name) {
                format!("{name} (Spalte {})", i + 1).trim().into()
            } else {
                name
            });
        }
        let map = FIELDS.map(|(_, names)| {
            names
                .iter()
                .find_map(|n| header.iter().find(|h| h.to_lowercase() == *n))
                .cloned()
                .unwrap_or_default()
        });
        Ok(Self { header, rows, map })
    }

    /// Entry for one row, still without key and score. `None` without title and employer.
    pub fn entry(&self, row: &[String]) -> Option<Entry> {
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
            let column = self.header.iter().position(|h| h == name);
            column.and_then(|c| row.get(c)).cloned().unwrap_or_default()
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
        let mut odd = |name: &str, value: &str| {
            if !e.notes.is_empty() {
                e.notes.push('\n');
            }
            e.notes.push_str(&format!("{name} laut Import: {value}"));
        };
        let mut date = |name: &str, value: &str| match parse_date(value) {
            Some(day) => day.to_string(),
            None => {
                if !value.is_empty() {
                    odd(name, value);
                }
                String::new()
            }
        };
        e.applied_on = date("Beworben am", &applied);
        e.follow_up = date("Wiedervorlage", &follow_up);
        if web_url(&url).is_some() {
            e.job.url = url;
        } else if !url.is_empty() {
            odd("Link", &url);
        }
        let known = STAGES
            .iter()
            .find(|s| s.to_lowercase() == status.to_lowercase());
        if known.is_none() && !status.is_empty() {
            odd("Status", &status);
        }
        e.status = match known {
            Some(s) => s.to_string(),
            None if e.applied_on.is_empty() => "Merkliste".into(),
            None => "Beworben".into(),
        };
        Some(e)
    }
}
