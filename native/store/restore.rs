//! Backups and their return. A chosen file is only ever read; checks and upgrades use a copy.

use super::{SCHEMA, Store, Transfer, migrate, read_profile};
use crate::model::*;
use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, OptionalExtension};
use std::{
    collections::BTreeSet,
    fs::File,
    io::{Read, Write},
    path::{Path, PathBuf},
};
use tempfile::{NamedTempFile, TempDir, TempPath};

pub(super) fn check(db: &Connection) -> Result<()> {
    let state: String = db
        .query_row("PRAGMA integrity_check(1)", [], |r| r.get(0))
        .context(tr!(
            "Cannot read SQLite database.",
            "Keine lesbare SQLite-Datenbank."
        ))?;
    ensure!(
        state == "ok",
        tr!("Damaged database.", "Die Datenbank ist beschädigt.")
    );
    Ok(())
}

/// A rescue copy preserves even unreadable rows before repair or migration.
/// A regular backup must pass the same checks as a restore preview.
pub(super) enum Purpose {
    Rescue,
    Restore,
}

/// Build and verify in the destination directory. A dropped TempPath discards
/// a partial database before it can ever appear under the requested name.
pub(super) fn snapshot(
    db: &Connection,
    path: &Path,
    transfer: &Transfer,
    purpose: Purpose,
) -> Result<TempPath> {
    transfer.check()?;
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let temporary = NamedTempFile::new_in(dir)?.into_temp_path();
    let name = temporary
        .to_str()
        .context(tr!("Cannot read path.", "Pfad nicht lesbar."))?;
    db.execute("VACUUM INTO ?1", [name])?;
    transfer.check()?;
    let mut copy =
        Connection::open_with_flags(&temporary, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    transfer.watch(&mut copy)?;
    check(&copy)?;
    if matches!(purpose, Purpose::Restore) {
        contents(&mut copy, transfer)?;
    }
    transfer.check()?;
    Ok(temporary)
}

pub(super) fn rescue(db: &Connection, dir: &Path, reason: &str) -> Result<PathBuf> {
    rescue_with(db, dir, reason, &Transfer::default(), Purpose::Rescue)
}

pub(super) fn rescue_with(
    db: &Connection,
    dir: &Path,
    reason: &str,
    transfer: &Transfer,
    purpose: Purpose,
) -> Result<PathBuf> {
    transfer.check()?;
    let dir = dir.join("backups");
    crate::private_files::create_dir_all(&dir)?;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S-%6f");
    let path = dir.join(format!("workspace-{stamp}-{reason}.sqlite3"));
    // Retaining the pre-restore safety copy does not commit the restore itself.
    snapshot(db, &path, transfer, purpose)?.persist_noclobber(&path)?;
    Ok(path)
}

/// A leftover journal means missing or half-written data.
pub(super) fn closed(source: &Path) -> Result<()> {
    ensure!(
        source.is_file(),
        tr!("File not found.", "Datei nicht gefunden.")
    );
    for suffix in ["-wal", "-journal"] {
        let mut name = source.as_os_str().to_owned();
        name.push(suffix);
        ensure!(
            std::fs::metadata(name).map_or(0, |m| m.len()) == 0,
            tr!(
                "Database still open or not closed cleanly. Close the app and copy it again.",
                "Die Datenbank ist noch geöffnet oder wurde nicht sauber geschlossen. Programm beenden und erneut kopieren."
            )
        );
    }
    Ok(())
}

fn private_copy(source: &Path, transfer: &Transfer) -> Result<(TempDir, PathBuf)> {
    transfer.check()?;
    closed(source)?;
    let temp = crate::private_files::tempdir_in(&std::env::temp_dir(), "jobfinder-restore-")?;
    let path = temp.path().join("copy.sqlite3");
    let mut input = File::open(source).context(tr!(
        "Cannot read file. Check read permissions.",
        "Datei konnte nicht gelesen werden. Bitte die Leserechte prüfen."
    ))?;
    let mut output = crate::private_files::writable()
        .create_new(true)
        .open(&path)?;
    let mut buffer = vec![0; 128 * 1024];
    loop {
        transfer.check()?;
        let n = input.read(&mut buffer).context(tr!(
            "Cannot read entire backup. Choose another copy.",
            "Sicherung konnte nicht vollständig gelesen werden. Bitte eine andere Kopie wählen."
        ))?;
        if n == 0 {
            break;
        }
        output.write_all(&buffer[..n]).context(tr!(
            "Cannot create a working copy for verification. Check free space.",
            "Für die Prüfung fehlt eine Arbeitskopie. Bitte den freien Speicher prüfen."
        ))?;
    }
    Ok((temp, path))
}

#[test]
#[cfg(unix)]
fn restore_preview_uses_a_private_copy_and_preserves_source_permissions() -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let root = tempfile::tempdir()?;
    let source = root.path().join("backup.sqlite3");
    std::fs::write(&source, b"synthetic")?;
    std::fs::set_permissions(&source, std::fs::Permissions::from_mode(0o644))?;
    let (temp, path) = private_copy(&source, &Transfer::default())?;
    assert_eq!(temp.path().metadata()?.permissions().mode() & 0o777, 0o700);
    assert_eq!(path.metadata()?.permissions().mode() & 0o777, 0o600);
    assert_eq!(std::fs::read(&path)?, b"synthetic");
    drop(temp);
    assert!(!path.exists());
    assert_eq!(source.metadata()?.permissions().mode() & 0o777, 0o644);
    Ok(())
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

#[derive(PartialEq)]
pub struct Summary {
    pub name: String,
    pub jobs: usize,
    pub runs: usize,
    pub cv: bool,
    pub(crate) scheduled: bool,
    pub(crate) unreadable: bool,
    pub files: usize,
}

/// A checked and upgraded copy of a backup, waiting for the user's decision.
pub struct Candidate {
    _temp: TempDir,
    path: PathBuf,
    pub file: PathBuf,
    pub profiles: Vec<Summary>,
    pub attempts: usize,
    /// What will be replaced. A damaged workspace may only be partly readable.
    pub(crate) current: Option<(Vec<Summary>, usize)>,
    /// Also includes deleted files and dangling selections from earlier versions.
    last_file: i64,
}

impl Candidate {
    pub(crate) fn has_schedule(&self) -> bool {
        self.profiles.iter().any(|p| p.scheduled)
    }

    /// Called in the worker at preview and again immediately before restoring.
    /// A failed local inventory must not prevent recovery from a good backup.
    pub(crate) fn refresh_current(&mut self, store: &Store) -> bool {
        let current = store.inventory().ok();
        let changed = self.current != current;
        self.current = current;
        changed
    }

    #[cfg(test)]
    pub fn open(file: &Path) -> Result<Self> {
        Self::open_with(file, &Transfer::default())
    }

    pub fn open_with(file: &Path, transfer: &Transfer) -> Result<Self> {
        let (temp, path) = private_copy(file, transfer)?;
        let mut db = Connection::open(&path)?;
        transfer.watch(&mut db)?;
        db.execute_batch("PRAGMA foreign_keys=ON; PRAGMA trusted_schema=OFF;")
            .context(tr!(
                "Cannot read SQLite database.",
                "Keine lesbare SQLite-Datenbank."
            ))?;
        check(&db)?;
        let (profiles, attempts, last_file) = contents(&mut db, transfer)?;
        Ok(Self {
            _temp: temp,
            path,
            file: file.into(),
            profiles,
            attempts,
            current: None,
            last_file,
        })
    }
}

/// Also used on the read-only, current-format snapshot before publication.
/// Validate one entry at a time instead of retaining a second workspace.
fn contents(db: &mut Connection, transfer: &Transfer) -> Result<(Vec<Summary>, usize, i64)> {
    let found = schema(db)?;
    ensure!(
        !found.iter().any(|(_, name)| name == "alembic_version"),
        tr!(
            "This database is from the previous version. Use “Import previous database”.",
            "Das ist eine Datenbank der bisherigen Version. Bitte „Alte Datenbank importieren“ verwenden."
        )
    );
    let version: usize = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    ensure!(
        version <= SCHEMA.len(),
        tr!(
            "Newer database version. Update the app.",
            "Neuere Datenbankversion: bitte App aktualisieren."
        )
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
        tr!(
            "Missing tables. Choose a JobFINDER backup.",
            "Keine JobFINDER-Sicherung: erwartete Tabellen fehlen."
        )
    );
    ensure!(
        found.iter().all(|(kind, _)| kind == "table"),
        tr!(
            "Backup contains unknown database objects.",
            "Sicherung enthält unbekannte Datenbankobjekte."
        )
    );
    transfer.check()?;
    migrate(db, SCHEMA, None).context(tr!(
        "Cannot upgrade backup.",
        "Sicherung lässt sich nicht auf den aktuellen Stand bringen."
    ))?;
    ensure!(
        db.query_row("PRAGMA foreign_key_check", [], |_| Ok(()))
            .optional()?
            .is_none(),
        tr!(
            "Backup contains jobs, searches or files without a profile.",
            "Sicherung enthält Stellen, Suchläufe oder Dateien ohne Profil."
        )
    );
    let mut last_file: i64 = db.query_row(
        "SELECT coalesce(max(seq), 0) FROM sqlite_sequence WHERE name='files'",
        [],
        |r| r.get(0),
    )?;
    let mut profiles = Vec::new();
    for (id, name) in db
        .prepare("SELECT id,name FROM profiles ORDER BY id")?
        .query_map([], |r| Ok((r.get(0)?, r.get::<_, String>(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?
    {
        transfer.check()?;
        let (mut jobs, mut runs) = (0, 0);
        let profile = read_profile(
            db,
            id,
            Some(transfer),
            |_, e| {
                jobs += 1;
                for file in e
                    .documents
                    .into_iter()
                    .chain(e.versions.into_iter().filter_map(|v| v.file.map(|f| f.id)))
                {
                    last_file = last_file.max(file);
                }
            },
            |_| runs += 1,
        )
        .with_context(|| format!("Profil „{name}“ ist nicht lesbar."))?;
        for file in profile.documents.iter().chain(&profile.cv_file) {
            last_file = last_file.max(file.id);
        }
        profiles.push(Summary {
            name,
            jobs,
            runs,
            cv: !profile.cv.is_empty() || profile.cv_file.is_some(),
            scheduled: profile.schedule.hours > 0,
            unreadable: false,
            files: db.query_row("SELECT count(*) FROM files WHERE profile=?", [id], |r| {
                r.get(0)
            })?,
        });
    }
    let attempts = locked(db)?.len();
    transfer.check()?;
    Ok((profiles, attempts, last_file))
}

impl Store {
    /// Only compare stamps taken on this same UI connection. total_changes
    /// covers local edits, data_version also covers the separate worker.
    pub(crate) fn workspace_revision(&self) -> (u64, Option<i64>) {
        (
            self.db.total_changes(),
            self.db
                .query_row("PRAGMA data_version", [], |row| row.get(0))
                .ok(),
        )
    }

    /// Count saved rows without loading job descriptions, files or search
    /// results. Profile data may be precisely what the user needs to recover.
    fn inventory(&self) -> Result<(Vec<Summary>, usize)> {
        let mut query = self.db.prepare(
            "SELECT p.name, p.data, coalesce(j.n,0), coalesce(r.n,0), coalesce(f.n,0)
             FROM profiles p
             LEFT JOIN (SELECT profile,count(*) n FROM entries GROUP BY profile) j ON j.profile=p.id
             LEFT JOIN (SELECT profile,count(*) n FROM runs GROUP BY profile) r ON r.profile=p.id
             LEFT JOIN (SELECT profile,count(*) n FROM files GROUP BY profile) f ON f.profile=p.id
             ORDER BY p.id",
        )?;
        let profiles = query
            .query_map([], |row| {
                let profile = row
                    .get_ref(1)?
                    .as_str()
                    .ok()
                    .and_then(|text| serde_json::from_str::<Profile>(text).ok());
                Ok(Summary {
                    name: row.get(0)?,
                    jobs: row.get(2)?,
                    runs: row.get(3)?,
                    files: row.get(4)?,
                    unreadable: profile.is_none(),
                    scheduled: profile.as_ref().is_some_and(|p| p.schedule.hours > 0),
                    cv: profile.is_some_and(|p| !p.cv.is_empty() || p.cv_file.is_some()),
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let attempts = self
            .db
            .query_row("SELECT count(*) FROM attempts", [], |row| row.get(0))?;
        Ok((profiles, attempts))
    }

    pub fn backups(&self) -> PathBuf {
        self.dir.join("backups")
    }

    /// Replace all profiles in one transaction. Returns the automatic backup of the previous state.
    /// Locks are only ever added; jobs locked since the backup need a manual check.
    pub fn restore(&mut self, backup: &Candidate) -> Result<PathBuf> {
        self.restore_with_choice(backup, false)
    }

    /// During recovery the user must choose even if no schedule was restored.
    pub(crate) fn restore_with_choice(
        &mut self,
        backup: &Candidate,
        recovery: bool,
    ) -> Result<PathBuf> {
        let pause = recovery || backup.has_schedule();
        let transfer = self.transfer.clone().unwrap_or_default();
        let saved = rescue_with(
            &self.db,
            &self.dir,
            "vor-wiederherstellung",
            &transfer,
            Purpose::Rescue,
        )
        .context(tr!(
            "Could not back up current state. Data unchanged.",
            "Sicherung des aktuellen Stands fehlgeschlagen. Daten unverändert."
        ))?;
        transfer.check()?;
        let path = backup
            .path
            .to_str()
            .context(tr!("Cannot read path.", "Pfad nicht lesbar."))?;
        self.db.execute("ATTACH DATABASE ?1 AS backup", [path])?;
        let result = self.replace(&transfer, backup.last_file, pause);
        let detached = self.db.execute_batch("DETACH DATABASE backup");
        result.context(tr!(
            "Restore failed. Data unchanged.",
            "Wiederherstellung fehlgeschlagen. Daten unverändert."
        ))?;
        detached?;
        Ok(saved)
    }

    fn replace(&mut self, transfer: &Transfer, last_file: i64, pause: bool) -> Result<()> {
        transfer.check()?;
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
        // Copying only live rows would let a new PDF take a deleted file's
        // number in an empty workspace. Never lower the destination counter.
        tx.execute(
            "INSERT INTO main.sqlite_sequence(name,seq) SELECT 'files', ?1
             WHERE NOT EXISTS (SELECT 1 FROM main.sqlite_sequence WHERE name='files')",
            [last_file],
        )?;
        tx.execute(
            "UPDATE main.sqlite_sequence SET seq=?1 WHERE name='files' AND seq<?1",
            [last_file],
        )?;
        // The backup is immutable during the scan. Reading it directly keeps
        // memory bounded while updating the destination in the same transaction.
        if !recent.is_empty() {
            let mut statement = tx.prepare("SELECT profile,key,data FROM backup.entries")?;
            let mut rows = statement.query([])?;
            while let Some(row) = rows.next()? {
                transfer.check()?;
                let mut e: Entry = serde_json::from_str(row.get_ref(2)?.as_str()?)?;
                if matches!(e.status.as_str(), "Neu" | "Merkliste" | "In Arbeit")
                    && recent.contains(&target(&e.job.url))
                {
                    e.status = "Versand prüfen".into();
                    Self::write(&tx, row.get(0)?, row.get_ref(1)?.as_str()?, &e)?;
                }
            }
        }
        super::commit_replacement(tx, transfer, &self.dir, pause)
    }
}
