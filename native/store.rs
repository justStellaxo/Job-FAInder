use crate::model::*;
use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, OpenFlags, params};
use std::{
    fs::{File, OpenOptions},
    path::Path,
};

pub struct Store {
    db: Connection,
    _lock: File,
}

impl Store {
    pub fn open(dir: &Path) -> Result<Self> {
        std::fs::create_dir_all(dir)?;
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(dir.join("workspace.lock"))?;
        fs2::FileExt::try_lock_exclusive(&lock).context("Arbeitsbereich bereits geöffnet")?;
        let db = Connection::open(dir.join("workspace.sqlite3"))?;
        let version: i32 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        ensure!(
            version <= 1,
            "Neuere Datenbankversion: bitte App aktualisieren."
        );
        db.execute_batch("PRAGMA foreign_keys=ON;
            PRAGMA secure_delete=ON;
            BEGIN;
            CREATE TABLE IF NOT EXISTS profiles(id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE, data TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS entries(profile INTEGER REFERENCES profiles ON DELETE CASCADE, key TEXT, data TEXT NOT NULL, PRIMARY KEY(profile,key));
            CREATE TABLE IF NOT EXISTS runs(id INTEGER PRIMARY KEY, profile INTEGER REFERENCES profiles ON DELETE CASCADE, data TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS attempts(target TEXT PRIMARY KEY);
            PRAGMA user_version=1;
            COMMIT;")?;
        Ok(Self { db, _lock: lock })
    }

    pub fn profiles(&self) -> Result<Vec<(i64, String)>> {
        let mut st = self
            .db
            .prepare("SELECT id,name FROM profiles ORDER BY id")?;
        Ok(st
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub fn create(&self, p: &Profile) -> Result<i64> {
        ensure!(!p.name.trim().is_empty(), "Profilname fehlt.");
        self.db
            .execute(
                "INSERT INTO profiles(name,data) VALUES(?,?)",
                params![p.name.trim(), serde_json::to_string(p)?],
            )
            .context("Profil konnte nicht angelegt werden. Name bereits vergeben?")?;
        Ok(self.db.last_insert_rowid())
    }

    pub fn delete(&self, id: i64) -> Result<()> {
        self.db.execute("DELETE FROM profiles WHERE id=?", [id])?;
        Ok(())
    }

    pub fn backup(&self, path: &Path) -> Result<()> {
        ensure!(
            !path.exists(),
            "Neuen Dateinamen wählen. Bestehende Dateien werden nicht überschrieben."
        );
        let path = path.to_str().context("Pfad nicht lesbar.")?;
        self.db.execute("VACUUM INTO ?1", [path])?;
        Ok(())
    }

    pub fn load(&self, id: i64) -> Result<Workspace> {
        let json: String =
            self.db
                .query_row("SELECT data FROM profiles WHERE id=?", [id], |r| r.get(0))?;
        let mut w = Workspace {
            profile: serde_json::from_str(&json)?,
            ..Default::default()
        };
        let mut st = self
            .db
            .prepare("SELECT key,data FROM entries WHERE profile=?")?;
        let mut rows = st.query([id])?;
        while let Some(row) = rows.next()? {
            w.entries.insert(
                row.get(0)?,
                serde_json::from_str(&row.get::<_, String>(1)?)?,
            );
        }
        let mut st = self
            .db
            .prepare("SELECT data FROM runs WHERE profile=? ORDER BY id DESC")?;
        for r in st.query_map([id], |r| r.get::<_, String>(0))? {
            w.runs.push(serde_json::from_str(&r?)?);
        }
        Ok(w)
    }

    pub fn save_profile(&self, id: i64, p: &Profile) -> Result<()> {
        self.db.execute(
            "UPDATE profiles SET data=? WHERE id=?",
            params![serde_json::to_string(p)?, id],
        )?;
        Ok(())
    }

    fn write(db: &Connection, id: i64, key: &str, e: &Entry) -> Result<()> {
        db.prepare_cached("INSERT OR REPLACE INTO entries(profile,key,data) VALUES(?,?,?)")?
            .execute(params![id, key, serde_json::to_string(e)?])?;
        Ok(())
    }

    pub fn save_entry(&self, id: i64, key: &str, e: &Entry) -> Result<()> {
        Self::write(&self.db, id, key, e)
    }

    pub fn save_run(&mut self, id: i64, w: &Workspace, run: &Run) -> Result<()> {
        let tx = self.db.transaction()?;
        for k in &run.keys {
            Self::write(&tx, id, k, &w.entries[k])?;
        }
        tx.execute(
            "INSERT INTO runs(profile,data) VALUES(?,?)",
            params![id, serde_json::to_string(run)?],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn clear_cv(&mut self, id: i64, w: &mut Workspace) -> Result<()> {
        let tx = self.db.transaction()?;
        let mut p = w.profile.clone();
        p.cv.clear();
        p.confirmed.clear();
        tx.execute(
            "UPDATE profiles SET data=? WHERE id=?",
            params![serde_json::to_string(&p)?, id],
        )?;
        // Ranking explanations may contain skills confirmed from this CV.
        let mut scores = Vec::with_capacity(w.entries.len());
        for (key, e) in &w.entries {
            let mut copy = e.clone();
            copy.draft.clear();
            (copy.score, copy.reasons) = p.rank(&copy.job).unwrap_or_default();
            Self::write(&tx, id, key, &copy)?;
            scores.push((copy.score, copy.reasons));
        }
        tx.commit()?;
        w.profile = p;
        for (e, score) in w.entries.values_mut().zip(scores) {
            e.draft.clear();
            (e.score, e.reasons) = score;
        }
        Ok(())
    }

    pub fn reserve(&mut self, id: i64, key: &str, e: &mut Entry) -> Result<()> {
        let target = target(&e.job.url);
        ensure!(!target.is_empty(), "Ungültiges Ziel.");
        let tx = self.db.transaction()?;
        tx.execute("INSERT INTO attempts VALUES(?)", [target])
            .context("Formular bereits geöffnet. Versand manuell prüfen.")?;
        let mut copy = e.clone();
        copy.status = "Versand prüfen".into();
        Self::write(&tx, id, key, &copy)?;
        tx.commit()?;
        *e = copy;
        Ok(())
    }

    /// Read only a user-selected copy. Import everything or roll back the whole batch.
    pub fn import(&mut self, path: &Path) -> Result<usize> {
        let old = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        old.execute_batch("PRAGMA trusted_schema=OFF; BEGIN;")?;
        let mut profiles=old.prepare("SELECT p.id,p.name,target_titles,preferred_locations,required_skills,
            blacklisted_companies,coalesce(r.raw_text,'') FROM search_profiles p LEFT JOIN resumes r ON p.active_resume_id=r.id")?;
        let mut jobs=old.prepare("SELECT source_name, external_job_id, canonical_url,company_name,title,location_raw,
            remote_type,description_text,review_status,coalesce(review_notes,'') FROM search_run_results j JOIN search_runs r
            ON j.search_run_id=r.id WHERE r.search_profile_id=? ORDER BY j.created_at")?;
        let mut rows = profiles.query([])?;
        let tx = self.db.transaction()?;
        let mut count = 0;
        while let Some(row) = rows.next()? {
            let list = |i| -> Result<String> {
                Ok(serde_json::from_str::<Vec<String>>(&row.get::<_, String>(i)?)?.join(", "))
            };
            let mut w = Workspace::default();
            let p = Profile {
                name: format!("{} (Import)", row.get::<_, String>(1)?),
                query: list(2)?,
                region: list(3)?,
                skills: list(4)?,
                exclude: list(5)?,
                cv: row.get(6)?,
                ..Default::default()
            };
            tx.execute(
                "INSERT INTO profiles(name,data) VALUES(?,?)",
                params![p.name, serde_json::to_string(&p)?],
            )?;
            let id = tx.last_insert_rowid();
            w.profile = p;
            let excluded = std::mem::take(&mut w.profile.exclude);
            let mut results = jobs.query([row.get::<_, String>(0)?])?;
            while let Some(j) = results.next()? {
                let job = Job {
                    details: Default::default(),
                    source: j.get(0)?,
                    id: j.get(1)?,
                    url: j.get(2)?,
                    company: j.get(3)?,
                    title: j.get(4)?,
                    location: j.get(5)?,
                    remote: j.get::<_, String>(6)? == "remote",
                    work_mode: match j.get::<_, String>(6)?.as_str() {
                        "remote" => Some(Mode::Remote),
                        "hybrid" => Some(Mode::Hybrid),
                        "onsite" => Some(Mode::Onsite),
                        _ => None,
                    },
                    description: j.get(7)?,
                };
                let Some(k) = w.add(job, None) else { continue };
                let e = w.entries.get_mut(&k).unwrap();
                e.status = match j.get::<_, String>(8)?.as_str() {
                    "saved" | "shortlisted" => "Merkliste",
                    "ignored" => "Ignoriert",
                    "applied" => "Beworben",
                    "interview" => "Gespräch",
                    "offer" => "Angebot",
                    "rejected" => "Absage",
                    "check_submission" => "Versand prüfen",
                    _ => "Neu",
                }
                .into();
                e.notes = j.get(9)?;
            }
            w.profile.exclude = excluded;
            for (k, e) in &w.entries {
                Self::write(&tx, id, k, e)?;
            }
            count += 1;
        }
        let mut attempts = old.prepare("SELECT target FROM application_attempts")?;
        for url in attempts.query_map([], |r| r.get::<_, String>(0))? {
            tx.execute("INSERT OR IGNORE INTO attempts VALUES(?)", [target(&url?)])?;
        }
        tx.commit()?;
        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_copy_is_read_only_and_import_is_atomic() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("old.db");
        let old = Connection::open(&path)?;
        old.execute_batch(r#"
            CREATE TABLE search_profiles(id,name,target_titles,preferred_locations,required_skills,blacklisted_companies,active_resume_id);
            INSERT INTO search_profiles VALUES ('p','Dev','["Rust"]','["Berlin"]','["SQL"]','[]','cv');
            CREATE TABLE resumes(id,raw_text);
            INSERT INTO resumes VALUES ('cv','Rust SQL');
            CREATE TABLE search_runs(id,search_profile_id);
            INSERT INTO search_runs VALUES ('r','p');
            CREATE TABLE search_run_results(search_run_id,source_name,external_job_id,canonical_url,company_name,title,location_raw,remote_type,description_text,review_status,review_notes,created_at);
            INSERT INTO search_run_results VALUES ('r','lever','1','https://jobs.lever.co/company/1','Company','Rust','Berlin','remote','Rust SQL','interview','Tuesday',1);
            CREATE TABLE application_attempts(target);
            INSERT INTO application_attempts VALUES ('https://jobs.lever.co/company/1/apply');
        "#)?;
        drop(old);
        let before = std::fs::read(&path)?;
        let mut db = Store::open(dir.path())?;
        assert_eq!(db.import(&path)?, 1);
        assert!(db.import(&path).is_err());
        assert_eq!(db.profiles()?.len(), 1);
        let mut w = db.load(1)?;
        assert_eq!(w.profile.cv, "Rust SQL");
        let (k, e) = w.entries.iter_mut().next().unwrap();
        assert_eq!(e.status, "Gespräch");
        assert_eq!(e.notes, "Tuesday");
        assert!(db.reserve(1, k, e).is_err());
        assert_eq!(before, std::fs::read(path)?);
        Ok(())
    }
    #[test]
    fn workflow_survives_restart_and_isolates_profiles() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut db = Store::open(dir.path())?;
        assert!(Store::open(dir.path()).is_err());
        let mut w = Workspace::default();
        w.profile.name = "A".into();
        w.profile.cv = "Example".into();
        w.profile.confirmed.push("SQL".into());
        let a = db.create(&w.profile)?;
        let b = db.create(&Profile {
            name: "B".into(),
            ..Default::default()
        })?;
        let mut job = demo().remove(0);
        job.url = "https://jobs.lever.co/test/1".into();
        let k = w.add(job, None).unwrap();
        let e = w.entries.get_mut(&k).unwrap();
        e.notes = "Call".into();
        e.draft = "CV".into();
        db.save_run(
            a,
            &w,
            &Run {
                keys: vec![k.clone()],
                ..Default::default()
            },
        )?;
        drop(db);
        let mut db = Store::open(dir.path())?;
        let mut loaded = db.load(a)?;
        assert!(loaded.entries[&k].reasons.join(" ").contains("sql"));
        assert_eq!(loaded.runs.len(), 1);
        assert_eq!(loaded.entries[&k].notes, "Call");
        let backup = dir.path().join("snapshot.sqlite3");
        db.backup(&backup)?;
        assert!(db.backup(&backup).is_err());
        let snapshot = Connection::open(&backup)?;
        assert_eq!(
            snapshot.query_row("SELECT count(*) FROM entries", [], |row| row
                .get::<_, usize>(0))?,
            1
        );
        assert!(db.load(b)?.entries.is_empty());
        db.clear_cv(a, &mut loaded)?;
        assert!(db.load(a)?.entries[&k].draft.is_empty());
        assert!(!db.load(a)?.entries[&k].reasons.join(" ").contains("sql"));
        let e = loaded.entries.get_mut(&k).unwrap();
        db.reserve(a, &k, e)?;
        assert!(db.reserve(b, &k, e).is_err());
        db.delete(a)?;
        assert!(db.load(a).is_err());
        assert!(db.reserve(b, &k, e).is_err());
        Ok(())
    }
}
