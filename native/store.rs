mod archive;
mod csv;
mod forms;
mod legacy;
mod reminders;
mod restore;
mod transfer;

pub(crate) use csv::MONTHLY_REPORT;
pub use csv::{FIELDS, Sheet, csv, csv_with_scores, table};
pub(crate) use forms::FormOwner;
pub use legacy::Count;
pub use reminders::Reminder;
pub use restore::Candidate;
pub use transfer::Transfer;

use crate::model::*;
use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, OpenFlags, params};
use std::{
    fs::File,
    path::{Path, PathBuf},
    sync::Arc,
};

/// One step per schema version. Append only: existing files have already run the earlier ones.
const SCHEMA: &[&str] = &[
    "CREATE TABLE IF NOT EXISTS profiles(id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE, data TEXT NOT NULL);
    CREATE TABLE IF NOT EXISTS entries(profile INTEGER REFERENCES profiles ON DELETE CASCADE, key TEXT, data TEXT NOT NULL, PRIMARY KEY(profile,key));
    CREATE TABLE IF NOT EXISTS runs(id INTEGER PRIMARY KEY, profile INTEGER REFERENCES profiles ON DELETE CASCADE, data TEXT NOT NULL);
    CREATE TABLE IF NOT EXISTS attempts(target TEXT PRIMARY KEY);",
    "CREATE TABLE files(id INTEGER PRIMARY KEY AUTOINCREMENT, profile INTEGER NOT NULL REFERENCES profiles ON DELETE CASCADE, name TEXT NOT NULL, data BLOB NOT NULL);",
    // Version 3 protects the JSON fields added since 0.1.0. No row rewrite is
    // needed. Older programs must refuse to overwrite drafts and archived file IDs.
    "",
    // Version 4 protects targeted searches in profiles and saved searches.
    // 0.2.0 would silently discard their new matching rule on the next save.
    "",
];

pub struct Store {
    db: Connection,
    dir: PathBuf,
    // Drop after the connection to keep the workspace exclusive until SQLite closes.
    _lock: Arc<WorkspaceLock>,
    /// None for the long-lived UI connection. A worker carries one operation's token.
    transfer: Option<Transfer>,
}

struct WorkspaceLock(File);

const UNREADABLE: &str = "Die lokale Datenbank ist nicht lesbar. JobFINDER schließen und den gesamten Datenordner einschließlich der Sicherungen an einen sicheren Ort kopieren. Die Datei workspace.sqlite3 weder löschen noch ersetzen. Für die Wiederherstellung fachkundige Hilfe holen. Den Speicherort nennt die Anleitung unter „Daten und Wechsel“.";
const NOT_WRITABLE: &str =
    "Der Datenordner ist nicht zugänglich. Bitte Schreibrechte und freien Speicher prüfen.";

impl Drop for WorkspaceLock {
    fn drop(&mut self) {
        // On Unix a child between fork and exec can briefly share the descriptor.
        // Closing our copy alone would leave the next app launch locked out.
        let _ = fs2::FileExt::unlock(&self.0);
    }
}

/// What goes together with the CV, its file and the texts written from it.
#[derive(Clone, Copy, Default)]
pub struct Erase {
    /// Certificates and other documents of the profile.
    pub documents: bool,
    /// Copies of what was exported or handed over.
    pub versions: bool,
}

/// Apply missing steps in one transaction. Only an existing workspace has a
/// backup destination. New databases and disposable preview copies have none.
fn migrate(db: &mut Connection, schema: &[&str], dir: Option<&Path>) -> Result<()> {
    let version: usize = db
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .context(crate::language::label(UNREADABLE))?;
    ensure!(
        version <= schema.len(),
        tr!(
            "Newer database version. Update the app.",
            "Neuere Datenbankversion: bitte App aktualisieren."
        )
    );
    if dir.is_some() {
        // Never initialize over a truncated or unrelated database. Check only
        // the structure here. A damaged profile must not prevent opening others.
        ensure!(version > 0, crate::language::label(UNREADABLE));
        db.prepare(
            "SELECT p.id,p.name,p.data,e.profile,e.key,e.data,r.id,r.profile,r.data,a.target
                    FROM profiles p, entries e, runs r, attempts a LIMIT 0",
        )
        .context(crate::language::label(UNREADABLE))?;
        if version >= 2 {
            db.prepare("SELECT id,profile,name,data FROM files LIMIT 0")
                .context(crate::language::label(UNREADABLE))?;
        }
    }
    if version == schema.len() {
        return Ok(());
    }
    if let Some(dir) = dir {
        restore::rescue(db, dir, &format!("vor-schema-{}", schema.len()))
            .context(tr!("Backup before update failed. Data unchanged. Check write permissions and free space.", "Sicherung vor der Aktualisierung fehlgeschlagen. Daten unverändert. Bitte Schreibrechte und freien Speicher prüfen."))?;
    }
    let tx = db
        .transaction()
        .context(crate::language::label(NOT_WRITABLE))?;
    for step in &schema[version..] {
        tx.execute_batch(step).context(tr!("Could not set up database. Check write permissions and free space.", "Datenbank konnte nicht eingerichtet werden. Bitte Schreibrechte und freien Speicher prüfen."))?;
    }
    tx.pragma_update(None, "user_version", schema.len())
        .context(crate::language::label(NOT_WRITABLE))?;
    tx.commit().context(crate::language::label(NOT_WRITABLE))?;
    Ok(())
}

/// Use the same deserializers to open a profile and to validate a backup.
/// Validation can discard each item immediately, even for large workspaces.
fn read_profile(
    db: &Connection,
    id: i64,
    transfer: Option<&Transfer>,
    mut entry: impl FnMut(String, Entry),
    mut run: impl FnMut(Run),
) -> Result<Profile> {
    let json: String = db.query_row("SELECT data FROM profiles WHERE id=?", [id], |r| r.get(0))?;
    let profile = serde_json::from_str(&json)?;
    let mut st = db.prepare("SELECT key,data FROM entries WHERE profile=?")?;
    let mut rows = st.query([id])?;
    while let Some(row) = rows.next()? {
        if let Some(transfer) = transfer {
            transfer.check()?;
        }
        entry(
            row.get(0)?,
            serde_json::from_str(row.get_ref(1)?.as_str()?)?,
        );
    }
    let mut st = db.prepare("SELECT data FROM runs WHERE profile=? ORDER BY id DESC")?;
    let mut rows = st.query([id])?;
    while let Some(row) = rows.next()? {
        if let Some(transfer) = transfer {
            transfer.check()?;
        }
        run(serde_json::from_str(row.get_ref(0)?.as_str()?)?);
    }
    Ok(profile)
}

/// Leave the previous choice intact throughout the cancellable backup and
/// transaction. Once cancellation loses, persist the pause before SQLite can
/// commit. A lost result or crash must never start a different scheduled search.
fn commit_replacement(
    tx: rusqlite::Transaction<'_>,
    transfer: &Transfer,
    dir: &Path,
    pause: bool,
) -> Result<()> {
    transfer.commit()?;
    if pause {
        reminders::write_choice(dir, 0).context(tr!("Could not reset profile selection. Data unchanged. Check write permissions and free space.", "Die Profilwahl konnte nicht zurückgesetzt werden. Daten unverändert. Bitte Schreibrechte und freien Speicher prüfen."))?;
    }
    tx.commit()?;
    Ok(())
}

fn configure(db: &Connection) -> Result<()> {
    db.execute_batch(
        "PRAGMA foreign_keys=ON; PRAGMA secure_delete=ON; PRAGMA trusted_schema=OFF;",
    )?;
    Ok(())
}

fn workspace_connection(path: &Path) -> Result<Connection> {
    let db = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .context(crate::language::label(NOT_WRITABLE))?;
    configure(&db).context(crate::language::label(UNREADABLE))?;
    Ok(db)
}

impl Store {
    /// For tests that measure computing times. Waiting for the disk after each
    /// change takes far longer on some machines than the work to measure.
    #[cfg(test)]
    pub(crate) fn skip_disk_waits(&self) -> Result<()> {
        Ok(self.db.pragma_update(None, "synchronous", "OFF")?)
    }

    pub(crate) fn data_dir(&self) -> &Path {
        &self.dir
    }

    pub(crate) fn automation_file(&self) -> PathBuf {
        self.dir.join("automation.json")
    }

    pub fn open(dir: &Path) -> Result<Self> {
        crate::private_files::create_dir_all(dir).context(crate::language::label(NOT_WRITABLE))?;
        let lock = crate::private_files::writable()
            .create(true)
            .truncate(false)
            .read(true)
            .open(dir.join("workspace.lock"))
            .context(crate::language::label(NOT_WRITABLE))?;
        if let Err(error) = fs2::FileExt::try_lock_exclusive(&lock) {
            if error.kind() == std::io::ErrorKind::WouldBlock
                || error.raw_os_error() == fs2::lock_contended_error().raw_os_error()
            {
                anyhow::bail!(tr!(
                    "Workspace already open. Use or close the other JobFINDER window.",
                    "Arbeitsbereich bereits geöffnet. Bitte das andere JobFINDER-Fenster verwenden oder schließen."
                ));
            }
            anyhow::bail!(tr!(
                "Cannot lock workspace. Check write permissions and file locking support.",
                "Der Arbeitsbereich konnte nicht gesperrt werden. Bitte Schreibrechte und Unterstützung für Dateisperren prüfen."
            ));
        }
        let lock = Arc::new(WorkspaceLock(lock));
        let path = dir.join("workspace.sqlite3");
        if !path
            .try_exists()
            .context(crate::language::label(NOT_WRITABLE))?
        {
            // Create privately and publish only a complete database. A failed
            // first launch must not leave an empty file resembling data loss.
            let temp = tempfile::NamedTempFile::new_in(dir)
                .context(crate::language::label(NOT_WRITABLE))?
                .into_temp_path();
            let mut fresh = workspace_connection(&temp)?;
            migrate(&mut fresh, SCHEMA, None)?;
            drop(fresh);
            temp.persist_noclobber(&path)
                .context(crate::language::label(NOT_WRITABLE))?;
        }
        // SQLite may silently fall back to a read-only connection.
        crate::private_files::writable()
            .read(true)
            .open(&path)
            .context(crate::language::label(NOT_WRITABLE))?;
        let mut db = workspace_connection(&path)?;
        migrate(&mut db, SCHEMA, Some(dir))?;
        Ok(Self {
            db,
            dir: dir.into(),
            _lock: lock,
            transfer: None,
        })
    }

    /// Used exclusively while the UI suspends edits. Never initialize or migrate
    /// here. The workspace remains locked until the last connection is dropped.
    pub fn worker(&self, transfer: Transfer) -> Result<Self> {
        transfer.check()?;
        let mut db = Connection::open_with_flags(
            self.dir.join("workspace.sqlite3"),
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        ).context(tr!("Cannot reopen workspace. Check folder and write permissions.", "Arbeitsbereich konnte nicht erneut geöffnet werden. Bitte Ordner und Schreibrechte prüfen."))?;
        configure(&db)?;
        transfer.watch(&mut db)?;
        Ok(Self {
            db,
            dir: self.dir.clone(),
            _lock: self._lock.clone(),
            transfer: Some(transfer),
        })
    }

    pub fn profiles(&self) -> Result<Vec<(i64, String)>> {
        let mut st = self
            .db
            .prepare("SELECT id,name FROM profiles ORDER BY id")
            .context(crate::language::label(UNREADABLE))?;
        st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .context(crate::language::label(UNREADABLE))?
            .collect::<rusqlite::Result<_>>()
            .context(crate::language::label(UNREADABLE))
    }

    pub fn create(&self, p: &Profile) -> Result<i64> {
        ensure!(
            !p.name.trim().is_empty(),
            tr!("Enter a profile name.", "Profilname fehlt.")
        );
        self.db
            .execute(
                "INSERT INTO profiles(name,data) VALUES(?,?)",
                params![p.name.trim(), serde_json::to_string(p)?],
            )
            .context(tr!(
                "Could not create profile. Is the name already taken?",
                "Profil konnte nicht angelegt werden. Name bereits vergeben?"
            ))?;
        Ok(self.db.last_insert_rowid())
    }

    /// Returns the automatic backup, which still contains the profile.
    pub fn delete(&mut self, id: i64) -> Result<PathBuf> {
        let transfer = self.transfer.clone().unwrap_or_default();
        let pause = self.remaining_schedule(id)?;
        let saved = restore::rescue_with(&self.db, &self.dir, "vor-profil-loeschung", &transfer, restore::Purpose::Restore)
            .context(tr!("Profile kept. Could not read or save backup. Check all profiles and the destination folder.", "Das Profil bleibt bestehen. Die Sicherung ist nicht lesbar oder konnte nicht gespeichert werden. Bitte alle Profile und den Speicherort prüfen."))?;
        let tx = self.db.transaction()?;
        tx.execute("DELETE FROM profiles WHERE id=?", [id])?;
        commit_replacement(tx, &transfer, &self.dir, pause)?;
        Ok(saved)
    }

    pub fn backup(&self, path: &Path) -> Result<()> {
        crate::private_files::check_output(path)?;
        ensure!(
            !path.exists(),
            tr!(
                "Choose a new filename. Existing files are never overwritten.",
                "Neuen Dateinamen wählen. Bestehende Dateien werden nicht überschrieben."
            )
        );
        let transfer = self.transfer.clone().unwrap_or_default();
        let temporary = restore::snapshot(&self.db, path, &transfer, restore::Purpose::Restore)
            .context(tr!("Could not read or save backup. Check all profiles and the destination folder.", "Die Sicherung ist nicht lesbar oder konnte nicht gespeichert werden. Bitte alle Profile und den Speicherort prüfen."))?;
        transfer.commit()?;
        temporary.persist_noclobber(path).context(
            tr!("Could not save backup. Choose a new name or folder.", "Sicherung konnte nicht gespeichert werden. Bitte einen anderen Namen oder Ordner wählen."),
        )?;
        Ok(())
    }

    pub fn load(&self, id: i64) -> Result<Workspace> {
        let mut w = Workspace::default();
        w.profile = read_profile(
            &self.db,
            id,
            self.transfer.as_ref(),
            |key, mut e| {
                // Older saved postings had no precomputed text fields.
                e.prepare_facts();
                w.entries.insert(key, e);
            },
            |run| w.runs.push(run),
        ).context(tr!("Cannot read this profile. Open another profile or choose a backup.", "Dieses Profil konnte nicht gelesen werden. Bitte ein anderes Profil öffnen oder eine Sicherung wählen."))?;
        // A saved board could previously be added a second time after
        // a rejected check. Preserve first occurrence and query order.
        for sources in std::iter::once(&mut w.profile.sources).chain(
            w.profile
                .saved_searches
                .values_mut()
                .map(|s| &mut s.sources),
        ) {
            let mut seen = std::collections::HashSet::new();
            sources.retain(|source| seen.insert(source.clone()));
        }
        // A saved text rating may predate the current radius. Its inputs also
        // change on an upgrade, or if the last profile edit preceded a restart.
        w.rerank();
        Ok(w)
    }

    pub fn save_profile(&self, id: i64, p: &Profile) -> Result<()> {
        Self::write_profile(&self.db, id, p)
    }

    fn write_profile(db: &Connection, id: i64, p: &Profile) -> Result<()> {
        let changed = db.execute(
            "UPDATE profiles SET data=? WHERE id=?",
            params![serde_json::to_string(p)?, id],
        ).context(tr!("Profile not saved. Check free space and write permissions, then save again.", "Profil noch nicht gespeichert. Bitte freien Speicher und Schreibrechte prüfen und erneut speichern."))?;
        ensure!(
            changed == 1,
            tr!(
                "Profile missing. Check the backup.",
                "Das Profil fehlt. Bitte die Sicherung prüfen."
            )
        );
        Ok(())
    }

    const ENTRY_ERROR: &str = "Stelle nicht gespeichert. Bitte freien Speicher und Schreibrechte prüfen und erneut speichern.";

    fn write(db: &Connection, id: i64, key: &str, e: &Entry) -> Result<()> {
        db.prepare_cached("INSERT OR REPLACE INTO entries(profile,key,data) VALUES(?,?,?)")
            .context(crate::language::label(Self::ENTRY_ERROR))?
            .execute(params![id, key, serde_json::to_string(e)?])
            .context(crate::language::label(Self::ENTRY_ERROR))?;
        Ok(())
    }

    pub fn save_entry(&self, id: i64, key: &str, e: &Entry) -> Result<()> {
        Self::write(&self.db, id, key, e)
    }

    /// All or nothing.
    pub fn save_entries<'a>(
        &mut self,
        id: i64,
        w: &Workspace,
        keys: impl IntoIterator<Item = &'a String>,
    ) -> Result<()> {
        let tx = self.db.transaction()?;
        for k in keys {
            if let Some(e) = w.entries.get(k) {
                Self::write(&tx, id, k, e)?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Passing a workspace also commits its results atomically. Searches
    /// already committed them in small batches, so they only need the log.
    pub fn save_run<'a>(
        &mut self,
        id: i64,
        workspace: impl Into<Option<&'a Workspace>>,
        run: &Run,
    ) -> Result<()> {
        self.write_run(id, workspace.into(), run, &run.keys)
    }

    pub(crate) fn write_run<'a>(
        &mut self,
        id: i64,
        workspace: Option<&Workspace>,
        run: &Run,
        touched: impl IntoIterator<Item = &'a String>,
    ) -> Result<()> {
        let tx = self.db.transaction()?;
        if let Some(w) = workspace {
            for k in touched {
                Self::write(&tx, id, k, &w.entries[k])?;
            }
        }
        tx.execute(
            "INSERT INTO runs(profile,data) VALUES(?,?)",
            params![id, serde_json::to_string(run)?],
        )?;
        if run.unread {
            // Evicted notices must not reappear after newer ones are dismissed.
            tx.execute(
                "UPDATE runs SET data=json_remove(data,'$.unread') WHERE id IN (
                    SELECT id FROM runs WHERE profile=? AND json_extract(data,'$.unread')=1
                    ORDER BY id DESC LIMIT -1 OFFSET 3
                )",
                [id],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    #[cfg(test)]
    pub fn add_file(&self, id: i64, name: &str, data: &[u8]) -> Result<Attachment> {
        Self::insert_file(&self.db, id, name, data)
    }

    fn insert_file(db: &Connection, id: i64, name: &str, data: &[u8]) -> Result<Attachment> {
        db.execute(
            "INSERT INTO files(profile,name,data) VALUES(?,?,?)",
            params![id, name, data],
        ).context(tr!("File not saved. Check free space and write permissions, then add it again.", "Datei nicht gespeichert. Bitte freien Speicher und Schreibrechte prüfen und die Datei erneut hinzufügen."))?;
        Ok(Attachment {
            id: db.last_insert_rowid(),
            name: name.into(),
            bytes: data.len() as u64,
        })
    }

    /// Labels of profile attachments can be edited. Check ownership and length
    /// against the original file even when an older backup lost some files.
    pub fn profile_file(&self, profile: i64, file: &Attachment) -> Result<Vec<u8>> {
        self.db.query_row(
            "SELECT data FROM files WHERE id=? AND profile=? AND length(data)=?",
            params![file.id, profile, file.bytes], |row| row.get(0),
        ).context(tr!("File missing or size changed. Check backup or add the file again.", "Die Datei fehlt in diesem Profil oder hat eine andere Größe. Bitte die Sicherung prüfen oder die Datei erneut hinzufügen."))
    }

    #[cfg(test)]
    pub fn file(&self, id: i64) -> Result<Vec<u8>> {
        self.db
            .query_row("SELECT data FROM files WHERE id=?", [id], |r| r.get(0))
            .context("Die Datei ist nicht mehr gespeichert, etwa nach einer Wiederherstellung. Bitte erneut hinzufügen.")
    }

    #[cfg(test)]
    pub fn delete_file(&self, profile: i64, id: i64) -> Result<()> {
        self.db.execute("DELETE FROM files WHERE id=? AND profile=?", params![id, profile])
            .context("Die lokale Dateikopie konnte nicht gelöscht werden. Bitte freien Speicher und Schreibrechte prüfen.")?;
        Ok(())
    }

    // Older restored profiles can share a file between several references.
    fn retained(w: &Workspace, p: &Profile, file: i64) -> bool {
        p.documents.iter().chain(&p.cv_file).any(|f| f.id == file)
            || w.entries
                .values()
                .flat_map(|e| &e.versions)
                .any(|v| v.file.as_ref().is_some_and(|f| f.id == file))
    }

    /// Keep the previous text and file until the entire replacement succeeds.
    pub fn replace_cv(
        &mut self,
        id: i64,
        w: &mut Workspace,
        text: String,
        original: Option<(String, Vec<u8>)>,
    ) -> Result<()> {
        let mut p = w.profile.clone();
        p.cv = text;
        self.replace_profile_cv(id, w, p, original)
    }

    /// The reviewed profile text and any explicitly chosen suggestions
    /// form a single change. Keep the old profile and files if it fails.
    pub fn replace_profile_cv(
        &mut self,
        id: i64,
        w: &mut Workspace,
        mut p: Profile,
        original: Option<(String, Vec<u8>)>,
    ) -> Result<()> {
        const FAILED: &str = "Lebenslauf nicht gespeichert. Bitte freien Speicher und Schreibrechte prüfen und erneut versuchen.";
        let tx = self
            .db
            .transaction()
            .context(crate::language::label(FAILED))?;
        p.cv_file = original
            .map(|(name, bytes)| Self::insert_file(&tx, id, &name, &bytes))
            .transpose()?;
        Self::write_profile(&tx, id, &p)?;
        if let Some(old) = &w.profile.cv_file
            && !Self::retained(w, &p, old.id)
        {
            tx.execute(
                "DELETE FROM files WHERE id=? AND profile=?",
                params![old.id, id],
            )
            .context(crate::language::label(FAILED))?;
        }
        tx.commit().context(crate::language::label(FAILED))?;
        w.profile = p;
        Ok(())
    }

    /// Commit each usable document independently, together with its profile reference.
    pub fn add_document(
        &mut self,
        id: i64,
        profile: &mut Profile,
        name: &str,
        bytes: &[u8],
    ) -> Result<()> {
        const FAILED: &str = "Anlage nicht gespeichert. Bitte freien Speicher und Schreibrechte prüfen und erneut versuchen.";
        let tx = self
            .db
            .transaction()
            .context(crate::language::label(FAILED))?;
        let mut p = profile.clone();
        p.documents.push(Self::insert_file(&tx, id, name, bytes)?);
        Self::write_profile(&tx, id, &p)?;
        tx.commit().context(crate::language::label(FAILED))?;
        *profile = p;
        Ok(())
    }

    /// Remove the file and every selection of it together. In particular a
    /// failed write must leave the document available in the live profile.
    pub fn remove_document(&mut self, id: i64, w: &mut Workspace, index: usize) -> Result<()> {
        const FAILED: &str = "Anlage nicht gelöscht. Bitte freien Speicher und Schreibrechte prüfen und erneut versuchen.";
        let mut p = w.profile.clone();
        let file = p
            .documents
            .get(index)
            .context(tr!(
                "Attachment missing. Reopen the list.",
                "Die Anlage fehlt. Bitte die Liste erneut öffnen."
            ))?
            .id;
        p.documents.remove(index);
        let tx = self
            .db
            .transaction()
            .context(crate::language::label(FAILED))?;
        Self::write_profile(&tx, id, &p).context(crate::language::label(FAILED))?;
        for (key, e) in &w.entries {
            if e.documents.contains(&file) {
                let mut copy = e.clone();
                copy.documents.retain(|d| *d != file);
                Self::write(&tx, id, key, &copy).context(crate::language::label(FAILED))?;
            }
        }
        if !Self::retained(w, &p, file) {
            tx.execute(
                "DELETE FROM files WHERE id=? AND profile=?",
                params![file, id],
            )
            .context(crate::language::label(FAILED))?;
        }
        tx.commit().context(crate::language::label(FAILED))?;
        w.profile = p;
        for e in w.entries.values_mut() {
            e.documents.retain(|d| *d != file);
        }
        Ok(())
    }

    /// Entries of the other profiles whose status passes `keep`, with the profile name.
    pub fn elsewhere(&self, id: i64, keep: fn(&str) -> bool) -> Result<Vec<(String, Entry)>> {
        let mut st = self.db.prepare(
            "SELECT p.name, json_extract(e.data,'$.status'), e.data
            FROM entries e JOIN profiles p ON p.id=e.profile WHERE e.profile<>?",
        )?;
        let mut rows = st.query([id])?;
        let mut found = Vec::new();
        while let Some(row) = rows.next()? {
            if row.get::<_, Option<String>>(1)?.is_some_and(|s| keep(&s)) {
                found.push((
                    row.get(0)?,
                    serde_json::from_str(&row.get::<_, String>(2)?)?,
                ));
            }
        }
        Ok(found)
    }

    /// Adds new entries only: nothing is stored if one of the keys exists.
    pub fn add_entries(&mut self, id: i64, entries: &[(String, Entry)]) -> Result<()> {
        const FAILED: &str = "Stellen nicht übernommen. Bitte freien Speicher und Schreibrechte prüfen und die Übernahme wiederholen.";
        let transfer = self.transfer.clone().unwrap_or_default();
        transfer.check()?;
        let tx = self
            .db
            .transaction()
            .context(crate::language::label(FAILED))?;
        for (key, e) in entries {
            transfer.check()?;
            tx.execute(
                "INSERT INTO entries(profile,key,data) VALUES(?,?,?)",
                params![id, key, serde_json::to_string(e)?],
            )
            .context(crate::language::label(FAILED))?;
        }
        transfer.commit()?;
        tx.commit().context(crate::language::label(FAILED))?;
        Ok(())
    }

    pub fn clear_cv(&mut self, id: i64, w: &mut Workspace, what: Erase) -> Result<()> {
        let tx = self.db.transaction()?;
        let mut p = w.profile.clone();
        p.cv.clear();
        p.confirmed.clear();
        let mut files: Vec<_> = p.cv_file.take().into_iter().collect();
        if what.documents {
            files.append(&mut p.documents);
        }
        if what.versions {
            for e in w.entries.values() {
                files.extend(e.versions.iter().filter_map(|v| v.file.clone()));
            }
        }
        // A restored reference must not remove a retained document or archive.
        files.retain(|file| {
            if what.versions {
                !p.documents.iter().any(|d| d.id == file.id)
            } else {
                !Self::retained(w, &p, file.id)
            }
        });
        for file in files {
            tx.execute(
                "DELETE FROM files WHERE id=? AND profile=?",
                params![file.id, id],
            )?;
        }
        let clear = |e: &mut Entry| {
            e.draft.clear();
            e.letter.clear();
            e.mail_draft = None;
            // The answers may quote the CV.
            e.analysis.clear();
            e.analysis_source = None;
            e.interview.clear();
            e.interview_source = None;
            if what.versions {
                e.versions.clear();
            }
            if what.documents {
                e.documents.clear();
            }
        };
        tx.execute(
            "UPDATE profiles SET data=? WHERE id=?",
            params![serde_json::to_string(&p)?, id],
        )?;
        // Ranking explanations may contain skills confirmed from this CV.
        let mut scores = Vec::with_capacity(w.entries.len());
        for (key, e) in &w.entries {
            let mut copy = e.clone();
            clear(&mut copy);
            copy.matching = None;
            copy.rate(&p);
            Self::write(&tx, id, key, &copy)?;
            scores.push((copy.score, copy.reasons, copy.matching));
        }
        tx.commit()?;
        w.profile = p;
        for (e, score) in w.entries.values_mut().zip(scores) {
            clear(e);
            (e.score, e.reasons, e.matching) = score;
        }
        Ok(())
    }

    /// Legacy test fixtures have no document attached to the attempt.
    #[cfg(test)]
    pub fn reserve(&mut self, id: i64, key: &str, e: &mut Entry, posting: &str) -> Result<()> {
        self.reserve_form(id, key, e, posting, None)
    }

    /// The file, the form lock and the version become durable together, before launch.
    pub fn reserve_form(
        &mut self,
        id: i64,
        key: &str,
        e: &mut Entry,
        posting: &str,
        file: Option<(&str, &[u8])>,
    ) -> Result<()> {
        let target = target(posting);
        ensure!(
            !target.is_empty(),
            tr!("Invalid destination.", "Ungültiges Ziel.")
        );
        let tx = self.db.transaction()?;
        tx.execute("INSERT INTO attempts VALUES(?)", [target])
            .context(tr!(
                "Form already open. Verify submission manually.",
                "Formular bereits geöffnet. Versand manuell prüfen."
            ))?;
        let mut copy = e.clone();
        copy.status = "Versand prüfen".into();
        posting.clone_into(&mut copy.form_address);
        if let Some((name, bytes)) = file {
            Self::attach(&tx, id, &mut copy, name, bytes)?;
        }
        Self::write(&tx, id, key, &copy)?;
        tx.commit()?;
        *e = copy;
        Ok(())
    }

    pub fn locked(&self, posting: &str) -> Result<bool> {
        Ok(self
            .db
            .prepare_cached("SELECT 1 FROM attempts WHERE target=?")?
            .exists([target(posting)])?)
    }

    /// Only after nothing was transmitted or the user confirmed that.
    #[cfg(test)]
    pub fn unlock(&self, posting: &str) -> Result<()> {
        self.db
            .execute("DELETE FROM attempts WHERE target=?", [target(posting)])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
