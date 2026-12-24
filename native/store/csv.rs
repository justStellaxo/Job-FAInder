use crate::model::Entry;

const HEADER: [&str; 17] = [
    "Status",
    "Titel",
    "Arbeitgeber",
    "Ort",
    "Arbeitsmodell",
    "Quelle",
    "Originallink",
    "Punkte",
    "Wiedervorlage",
    "Notizen",
    "Veröffentlicht",
    "Frist",
    "Vertrag",
    "Sprache",
    "Vergütung laut Quelle",
    "Erfasst am",
    "Zuletzt geladen",
];

/// Spreadsheets run cells starting with these characters as formulas, even inside quotes.
fn cell(value: &str) -> String {
    let risky = value
        .trim_start_matches([' ', '\u{a0}', '\n'])
        .starts_with(['=', '+', '-', '@', '\t', '\r', '＝', '＋', '－', '＠']);
    format!(
        "\"{}{}\"",
        if risky { "'" } else { "" },
        value.replace('"', "\"\"")
    )
}

/// Semicolons and a byte order mark, as German Excel expects them.
pub fn csv<'a>(entries: impl IntoIterator<Item = &'a Entry>) -> String {
    let mut out = String::from("\u{feff}");
    let mut line = |cells: &[&str]| {
        out.push_str(&cells.iter().map(|c| cell(c)).collect::<Vec<_>>().join(";"));
        out.push_str("\r\n");
    };
    line(&HEADER);
    for e in entries {
        let (job, d) = (&e.job, &e.job.details);
        line(&[
            &e.status,
            &job.title,
            &job.company,
            &job.location,
            job.mode().label(),
            &job.source,
            &job.url,
            &e.score.to_string(),
            &e.follow_up,
            &e.notes,
            &d.published,
            &d.expires,
            &d.contract,
            &d.language,
            &d.salary,
            &e.first_seen,
            &e.last_seen,
        ]);
    }
    out
}
