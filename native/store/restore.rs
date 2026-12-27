//! Backups and their return. A chosen file is only ever read; checks and upgrades use a copy.

use super::{SCHEMA, Store, migrate, read_profile};
use crate::model::*;
use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, OptionalExtension};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};
use tempfile::TempDir;

pub(super) fn check(db: &Connection) -> Result<()> {
    let state: String = db
        .query_row("PRAGMA integrity_check(1)", [], |r| r.get(0))
        .context("Keine lesbare SQLite-Datenbank.")?;
    ensure!(state == "ok", "Die Datenbank ist beschädigt.");
    Ok(())
}

/// Write a new file and read it back. Never overwrites.
pub(super) fn snapshot(db: &Connection, path: &Path) -> Result<()> {
    let name = path.to_str().context("Pfad nicht lesbar.")?;
    db.execute("VACUUM INTO ?1", [name])?;
    check(&Connection::open_with_flags(
        path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )?)
}

pub(super) fn rescue(db: &Connection, dir: &Path, reason: &str) -> Result<PathBuf> {
    let dir = dir.join("backups");
    std::fs::create_dir_all(&dir)?;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S-%3f");
    let path = dir.join(format!("workspace-{stamp}-{reason}.sqlite3"));
    snapshot(db, &path)?;
    Ok(path)
}

/// A leftover journal means missing or half-written data.
pub(super) fn closed(source: &Path) -> Result<()> {
    ensure!(source.is_file(), "Datei nicht gefunden.");
    for suffix in ["-wal", "-journal"] {
        let mut name = source.as_os_str().to_owned();
        name.push(suffix);
        ensure!(
            std::fs::metadata(name).map_or(0, |m| m.len()) == 0,
            "Die Datenbank ist noch geöffnet oder wurde nicht sauber geschlossen. Programm beenden und erneut kopieren."
        );
    }
    Ok(())
}

fn private_copy(source: &Path) -> Result<(TempDir, PathBuf)> {
    closed(source)?;
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("copy.sqlite3");
    std::fs::copy(source, &path).context("Datei konnte nicht gelesen werden.")?;
    let db = Connection::open(&path)?;
    db.execute_batch("PRAGMA trusted_schema=OFF")?;
    check(&db)?;
    Ok((temp, path))
}

/// The kind of each schema object: a view or trigger in a prepared file must not take part.
pub(super) fn schema(db: &Connection) -> Result<BTreeSet<(String, String)>> {
    Ok(db
        .prepare("SELECT type,name FROM sqlite_master WHERE type<>'index'")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?)
}

fn locked(db: &Connection) -> Result<BTreeSet<String>> {
    Ok(db
        .prepare("SELECT target FROM attempts")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

pub struct Summary {
    pub name: String,
    pub jobs: usize,
    pub runs: usize,
    pub cv: bool,
    pub files: usize,
}

/// A checked and upgraded copy of a backup, waiting for the user's decision.
pub struct Candidate {
    _temp: TempDir,
    path: PathBuf,
    pub file: PathBuf,
    pub profiles: Vec<Summary>,
    pub attempts: usize,
}

impl Candidate {
    pub fn open(file: &Path) -> Result<Self> {
        let (temp, path) = private_copy(file)?;
        let mut db = Connection::open(&path)?;
        db.execute_batch("PRAGMA foreign_keys=ON; PRAGMA trusted_schema=OFF;")?;
        let found = schema(&db)?;
        ensure!(
            !found.iter().any(|(_, name)| name == "alembic_version"),
            "Das ist eine Datenbank der bisherigen Version. Bitte „Alte Datenbank importieren“ verwenden."
        );
        let version: usize = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        ensure!(
            version <= SCHEMA.len(),
            "Neuere Datenbankversion: bitte App aktualisieren."
        );
        let mut tables = vec!["profiles", "entries", "runs", "attempts"];
        if version >= 2 {
            tables.push("files");
        }
        ensure!(
            version > 0
                && tables
                    .iter()
                    .all(|t| found.contains(&("table".into(), t.to_string()))),
            "Keine JobFINDER-Sicherung: erwartete Tabellen fehlen."
        );
        ensure!(
            found.iter().all(|(kind, _)| kind == "table"),
            "Sicherung enthält unbekannte Datenbankobjekte."
        );
        migrate(&mut db, SCHEMA, None)
            .context("Sicherung lässt sich nicht auf den aktuellen Stand bringen.")?;
        ensure!(
            db.query_row("PRAGMA foreign_key_check", [], |_| Ok(()))
                .optional()?
                .is_none(),
            "Sicherung enthält Stellen, Suchläufe oder Dateien ohne Profil."
        );
        let mut profiles = Vec::new();
        for (id, name) in db
            .prepare("SELECT id,name FROM profiles ORDER BY id")?
            .query_map([], |r| Ok((r.get(0)?, r.get::<_, String>(1)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?
        {
            let (mut jobs, mut runs) = (0, 0);
            let profile = read_profile(&db, id, |_, _| jobs += 1, |_| runs += 1)
                .with_context(|| format!("Profil „{name}“ ist nicht lesbar."))?;
            profiles.push(Summary {
                name,
                jobs,
                runs,
                cv: !profile.cv.is_empty() || profile.cv_file.is_some(),
                files: db.query_row("SELECT count(*) FROM files WHERE profile=?", [id], |r| {
                    r.get(0)
                })?,
            });
        }
        let attempts = locked(&db)?.len();
        Ok(Self {
            _temp: temp,
            path,
            file: file.into(),
            profiles,
            attempts,
        })
    }
}

impl Store {
    pub fn backups(&self) -> PathBuf {
        self.dir.join("backups")
    }

    /// Replace all profiles in one transaction. Returns the automatic backup of the previous state.
    /// Locks are only ever added; jobs locked since the backup need a manual check.
    pub fn restore(&mut self, backup: &Candidate) -> Result<PathBuf> {
        let saved = rescue(&self.db, &self.dir, "vor-wiederherstellung")
            .context("Sicherung des aktuellen Stands fehlgeschlagen. Daten unverändert.")?;
        let path = backup.path.to_str().context("Pfad nicht lesbar.")?;
        self.db.execute("ATTACH DATABASE ?1 AS backup", [path])?;
        let result = self.replace();
        let detached = self.db.execute_batch("DETACH DATABASE backup");
        result.context("Wiederherstellung fehlgeschlagen. Daten unverändert.")?;
        detached?;
        Ok(saved)
    }

    fn replace(&mut self) -> Result<()> {
        let tx = self.db.transaction()?;
        let recent: BTreeSet<String> = tx
            .prepare("SELECT target FROM main.attempts EXCEPT SELECT target FROM backup.attempts")?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        tx.execute_batch(
            "DELETE FROM main.entries; DELETE FROM main.runs; DELETE FROM main.files;
            DELETE FROM main.profiles;
            INSERT INTO main.profiles(id,name,data) SELECT id,name,data FROM backup.profiles;
            INSERT INTO main.entries(profile,key,data) SELECT profile,key,data FROM backup.entries;
            INSERT INTO main.runs(id,profile,data) SELECT id,profile,data FROM backup.runs;
            INSERT INTO main.files(id,profile,name,data) SELECT id,profile,name,data FROM backup.files;
            INSERT OR IGNORE INTO main.attempts(target) SELECT target FROM backup.attempts;",
        )?;
        // The backup is immutable during the scan. Reading it directly keeps
        // memory bounded while updating the destination in the same transaction.
        if !recent.is_empty() {
            let mut statement = tx.prepare("SELECT profile,key,data FROM backup.entries")?;
            let mut rows = statement.query([])?;
            while let Some(row) = rows.next()? {
                let mut e: Entry = serde_json::from_str(row.get_ref(2)?.as_str()?)?;
                if matches!(e.status.as_str(), "Neu" | "Merkliste" | "In Arbeit")
                    && recent.contains(&target(&e.job.url))
                {
                    e.status = "Versand prüfen".into();
                    Self::write(&tx, row.get(0)?, row.get_ref(1)?.as_str()?, &e)?;
                }
            }
        }
        tx.commit()?;
        Ok(())
    }
}
