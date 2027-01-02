//! Small import from a copy of the previous version's SQLite database.

use super::{Store, Transfer, restore};
use crate::{model::*, sources};
use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, OpenFlags, Row, params};
use std::{collections::HashMap, path::Path};

const REVISION: &str = "0008_application_attempts";

pub struct Count {
    pub name: &'static str,
    pub read: usize,
    pub imported: usize,
    pub note: &'static str,
}

/// "provider:board" as saved by the previous version.
fn board(name: &str) -> Option<Source> {
    let (id, slug) = name.split_once(':')?;
    let name = provider(id)?;
    if sources::FEEDS.contains(&name) {
        return Some(Source::new(name, ""));
    }
    (!slug.is_empty()).then(|| Source::new(name, slug))
}

fn provider(id: &str) -> Option<&'static str> {
    if id == "wwr" {
        return Some("We Work Remotely");
    }
    sources::BOARDS
        .iter()
        .chain(sources::FEEDS)
        .copied()
        .find(|name| name.replace(' ', "").eq_ignore_ascii_case(id))
}

/// Label and progress. The higher progress wins when a job occurs more than once.
fn stage(status: &str) -> (&'static str, u8) {
    match status {
        "ignored" => ("Ignoriert", 1),
        "saved" | "shortlisted" => ("Merkliste", 2),
        "check_submission" => ("Versand prüfen", 3),
        "applied" => ("Beworben", 4),
        "interview" => ("Gespräch", 5),
        "offer" => ("Angebot", 6),
        "rejected" => ("Absage", 7),
        _ => ("Neu", 0),
    }
}

fn verify(db: &Connection) -> Result<()> {
    let tables = restore::schema(db).context(tr!(
        "Cannot read SQLite database.",
        "Keine lesbare SQLite-Datenbank."
    ))?;
    let has = |name: &str| tables.contains(&("table".into(), name.into()));
    ensure!(
        !(has("profiles") && has("attempts")),
        tr!(
            "This backup is from the current version. Use “Restore backup”.",
            "Das ist eine Sicherung dieser Version. Bitte „Sicherung wiederherstellen“ verwenden."
        )
    );
    ensure!(
        has("alembic_version") && has("search_profiles"),
        tr!(
            "Expected a database from the previous JobFINDER version.",
            "Keine Datenbank der bisherigen JobFINDER-Version."
        )
    );
    let versions: Vec<String> = db
        .prepare("SELECT version_num FROM alembic_version")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    ensure!(
        versions == [REVISION],
        "{}",
        tr_format!(
            "Database version “{}” unsupported. Requires “{REVISION}”.",
            "Datenbankstand „{}“ wird nicht unterstützt, benötigt wird „{REVISION}“.",
            versions.join(", ")
        )
    );
    restore::check(db)
}

fn profile(row: &Row) -> Result<Profile> {
    let list = |column: &str| -> Result<Vec<String>> {
        serde_json::from_str(&row.get::<_, String>(column)?)
            .with_context(|| format!("Feld {column} ist nicht lesbar."))
    };
    // The search splits this list at commas: "Example, Inc." would exclude every "Inc.".
    let exclude: Vec<_> = list("blacklisted_companies")?
        .iter()
        .filter_map(|s| s.split([',', ';']).map(str::trim).max_by_key(|s| s.len()))
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect();
    Ok(Profile {
        name: format!("{} (Import)", row.get::<_, String>("name")?),
        // Commas separate alternatives here as well.
        query: list("target_titles")?
            .iter()
            .map(|s| {
                s.split([',', ';'])
                    .map(str::trim)
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .filter(|s| !s.trim().is_empty())
            .collect::<Vec<_>>()
            .join(", "),
        region: list("preferred_locations")?.join(", "),
        skills: list("required_skills")?.join(", "),
        exclude: exclude.join(", "),
        cv: row.get("cv")?,
        ..Default::default()
    })
}

#[derive(Default)]
struct Totals {
    jobs: usize,
    stages: usize,
    notes: usize,
}

/// Put each job once into the workspace. A repeated, unreviewed row never undoes a decision.
fn jobs(
    rows: &mut rusqlite::Rows,
    w: &mut Workspace,
    totals: &mut Totals,
    transfer: &Transfer,
) -> Result<()> {
    let exclude = std::mem::take(&mut w.profile.exclude);
    let mut progress: HashMap<String, u8> = HashMap::new();
    while let Some(r) = rows.next()? {
        transfer.check()?;
        let source: String = r.get("source_name")?;
        let web = source == "web-search";
        let mode = match r.get::<_, String>("remote_type")?.as_str() {
            "remote" => Some(Mode::Remote),
            "hybrid" => Some(Mode::Hybrid),
            // The old application routinely classified missing data as onsite.
            _ => None,
        };
        let mut job = Job {
            source: match provider(&source) {
                Some(name) => name.into(),
                None if web => "Websuche".into(),
                None => source,
            },
            id: r.get("external_job_id")?,
            url: r.get("canonical_url")?,
            company: r.get("company_name")?,
            title: r.get("title")?,
            location: r.get("location_raw")?,
            description: r.get("description_text")?,
            ..Default::default()
        };
        // The text takes precedence over the old, error-prone classification.
        if job.mode() == Mode::Unknown {
            job.work_mode = mode;
        }
        // Use the live search rules: compatible web hits protect board text,
        // incompatible titles at the same link keep their own decision.
        let Some(key) = w.add(job, None) else {
            continue;
        };
        totals.jobs += 1;
        let e = w.entries.get_mut(&key).unwrap();
        let day: String = r.get("day")?;
        let best = progress.entry(key).or_insert_with(|| {
            e.first_seen = day.clone();
            0
        });
        e.last_seen = day;
        let (label, rank) = stage(&r.get::<_, String>("review_status")?);
        totals.stages += usize::from(rank > 0);
        if rank > *best {
            *best = rank;
            e.status = label.into();
        }
        let notes: String = r.get("notes")?;
        let notes = notes.trim();
        totals.notes += usize::from(!notes.is_empty());
        if !e.notes.contains(notes) {
            if !e.notes.is_empty() {
                e.notes.push_str(" / ");
            }
            e.notes.push_str(notes);
        }
    }
    w.profile.exclude = exclude;
    Ok(())
}

fn add_sources(p: &mut Profile, boards: &[Source], transfer: &Transfer) -> Result<()> {
    for source in boards {
        transfer.check()?;
        if !p.sources.contains(source) {
            p.sources.push(source.clone());
        }
    }
    Ok(())
}

impl Store {
    /// Read only a user-selected copy. Import everything or roll back the whole batch.
    /// Boards of a database without profiles go to `current`, or to a new profile.
    /// Returns the profile to show and the totals.
    pub fn import(&mut self, path: &Path, current: Option<i64>) -> Result<(i64, Vec<Count>)> {
        let transfer = self.transfer.clone().unwrap_or_default();
        transfer.check()?;
        restore::closed(path)?;
        let mut old = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        transfer.watch(&mut old)?;
        old.execute_batch("PRAGMA trusted_schema=OFF; BEGIN;")
            .context(tr!(
                "Cannot read SQLite database.",
                "Keine lesbare SQLite-Datenbank."
            ))?;
        verify(&old)?;
        let total = |sql: &str| -> Result<usize> {
            Ok(old.query_row(&format!("SELECT count(*) FROM {sql}"), [], |r| r.get(0))?)
        };
        let mut boards = Vec::new();
        for name in old
            .prepare("SELECT name FROM job_boards ORDER BY name")?
            .query_map([], |r| r.get::<_, String>(0))?
        {
            transfer.check()?;
            boards.extend(board(&name?));
        }
        let mut profiles = old.prepare(
            "SELECT p.*, coalesce(r.raw_text,'') AS cv FROM search_profiles p
            LEFT JOIN resumes r ON p.active_resume_id=r.id ORDER BY p.created_at, p.rowid",
        )?;
        let mut results = old.prepare(
            "SELECT j.*, substr(j.created_at,1,10) AS day, coalesce(j.review_notes,'') AS notes
            FROM search_run_results j JOIN search_runs r ON j.search_run_id=r.id
            WHERE r.search_profile_id=? ORDER BY j.created_at, j.rowid",
        )?;
        let tx = self.db.transaction()?;
        let insert = |p: &Profile| -> Result<i64> {
            let taken: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM profiles WHERE name=?)",
                [&p.name],
                |r| r.get(0),
            )?;
            ensure!(
                !taken,
                "{}",
                tr_format!(
                    "Profile “{}” already exists. Nothing imported.",
                    "Profil „{}“ ist bereits vorhanden. Es wurde nichts importiert.",
                    p.name
                )
            );
            tx.execute(
                "INSERT INTO profiles(name,data) VALUES(?,?)",
                params![p.name, serde_json::to_string(p)?],
            )?;
            Ok(tx.last_insert_rowid())
        };
        let (mut first, mut count, mut cvs, mut totals) = (None, 0, 0, Totals::default());
        let mut rows = profiles.query([])?;
        while let Some(row) = rows.next()? {
            transfer.check()?;
            let mut w = Workspace {
                profile: profile(row)?,
                ..Default::default()
            };
            add_sources(&mut w.profile, &boards, &transfer)?;
            let id = insert(&w.profile)?;
            jobs(
                &mut results.query([row.get::<_, String>("id")?])?,
                &mut w,
                &mut totals,
                &transfer,
            )?;
            for (k, e) in &w.entries {
                transfer.check()?;
                Self::write(&tx, id, k, e)?;
            }
            first.get_or_insert(id);
            count += 1;
            cvs += usize::from(!w.profile.cv.is_empty());
        }
        let shown = match (first, current) {
            (Some(id), _) => id,
            (None, Some(id)) => {
                let json: String =
                    tx.query_row("SELECT data FROM profiles WHERE id=?", [id], |r| r.get(0))?;
                let mut p: Profile = serde_json::from_str(&json)?;
                add_sources(&mut p, &boards, &transfer)?;
                tx.execute(
                    "UPDATE profiles SET data=? WHERE id=?",
                    params![serde_json::to_string(&p)?, id],
                )?;
                id
            }
            (None, None) => insert(&Profile {
                name: "Import".into(),
                sources: boards.clone(),
                ..Default::default()
            })?,
        };
        let mut locks = 0;
        for url in old
            .prepare("SELECT target FROM application_attempts")?
            .query_map([], |r| r.get::<_, String>(0))?
        {
            transfer.check()?;
            let target = target(&url?);
            // Without its lock a form could be sent twice. Better no import at all.
            ensure!(
                !target.is_empty(),
                tr!(
                    "Unreadable submission block. Nothing imported.",
                    "Eine Versandsperre ist nicht lesbar. Es wurde nichts importiert."
                )
            );
            tx.execute("INSERT OR IGNORE INTO attempts VALUES(?)", [target])?;
            locks += 1;
        }
        let mut report = Vec::new();
        for (name, sql, imported, note) in [
            (
                "Profile",
                "search_profiles",
                count,
                "Zieltitel, Orte, Pflichtkenntnisse und Firmenausschlüsse.",
            ),
            (
                "Gemerkte Quellen",
                "job_boards",
                boards.len(),
                "In den importierten Profilen ausgewählt, ohne diese im aktuellen Profil. Die alte Einstellung google_custom_search entfällt. Für die Websuche SearXNG wählen.",
            ),
            (
                "Stellenanzeigen",
                "search_run_results",
                totals.jobs,
                "Wiederholungen sind zusammengeführt.",
            ),
            (
                "Status",
                "search_run_results WHERE review_status<>'unreviewed'",
                totals.stages,
                "Bei Wiederholungen gilt der weiter fortgeschrittene.",
            ),
            (
                "Notizen",
                "search_run_results WHERE trim(review_notes)<>''",
                totals.notes,
                "",
            ),
            (
                "Versandsperren",
                "application_attempts",
                locks,
                "Gelten für alle Profile.",
            ),
            ("Lebensläufe", "resumes", cvs, "Nur aktive Texte."),
            (
                "Angaben aus Lebensläufen",
                "resume_facts",
                0,
                "Bitte neu bestätigen.",
            ),
            ("Entwürfe", "resume_drafts", 0, "Nicht übernommen."),
            (
                "Suchläufe",
                "search_runs",
                0,
                "Stellen sind ohne Laufzuordnung übernommen.",
            ),
        ] {
            transfer.check()?;
            report.push(Count {
                name,
                read: total(sql)?,
                imported,
                note,
            });
        }
        transfer.commit()?;
        tx.commit()?;
        Ok((shown, report))
    }
}
