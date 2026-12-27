use super::*;

/// The schema as written by the first native version.
const V1: &str = r#"
    CREATE TABLE profiles(id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE, data TEXT NOT NULL);
    CREATE TABLE entries(profile INTEGER REFERENCES profiles ON DELETE CASCADE, key TEXT, data TEXT NOT NULL, PRIMARY KEY(profile,key));
    CREATE TABLE runs(id INTEGER PRIMARY KEY, profile INTEGER REFERENCES profiles ON DELETE CASCADE, data TEXT NOT NULL);
    CREATE TABLE attempts(target TEXT PRIMARY KEY);
    INSERT INTO profiles VALUES(3,'Alt','{"name":"Alt","query":"Rust","confirmed":["SQL"]}');
    INSERT INTO entries VALUES(3,'https://jobs.lever.co/a/1','{"job":{"id":"1","source":"Lever","title":"Rust","company":"A","location":"","description":"","url":"https://jobs.lever.co/a/1","remote":false},"status":"Merkliste","notes":"Ü"}');
    INSERT INTO runs VALUES(1,3,'{"time":"t","query":"q","logs":[],"failed":[],"keys":["https://jobs.lever.co/a/1"]}');
    INSERT INTO attempts VALUES('jobs.lever.co/b/2');
    PRAGMA user_version=1;"#;

fn sql_file(path: &Path, sql: &str) -> Result<()> {
    let db = Connection::open(path)?;
    db.execute_batch("PRAGMA foreign_keys=OFF;")?;
    db.execute_batch(sql)?;
    Ok(())
}

/// Dump of a workspace created by the real migrations and API of the previous version.
fn legacy(path: &Path, change: &str) -> Result<()> {
    let sql = include_str!("legacy_0008.sql").replace("\r\n", "\n");
    sql_file(path, &format!("{sql}\n{change}"))
}

fn total(db: &Store) -> Result<usize> {
    Ok(db.db.query_row(
        "SELECT (SELECT count(*) FROM profiles)+(SELECT count(*) FROM entries)
        +(SELECT count(*) FROM runs)+(SELECT count(*) FROM attempts)",
        [],
        |r| r.get(0),
    )?)
}

fn message<T>(result: Result<T>) -> String {
    format!("{:#}", result.err().expect("Fehler erwartet"))
}

#[test]
fn legacy_application_is_not_new_when_its_board_returns_it_again() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("old.db");
    legacy(&path, "")?;
    let mut db = Store::open(&dir.path().join("new"))?;
    let (id, _) = db.import(&path, None)?;
    let mut w = db.load(id)?;
    let key = "https://job-boards.greenhouse.io/muster/jobs/2";
    let old = &w.entries[key];
    assert_eq!(old.status, "Beworben");
    let mut job = old.job.clone();
    job.id = "Greenhouse:muster:2".into();
    job.title = "Backend Engineer (m/w/d)".into();
    let board = Source::new("Greenhouse", "muster");
    let count = w.entries.len();
    assert_eq!(
        w.add(job.clone(), Some(board.clone())).as_deref(),
        Some(key)
    );
    assert_eq!(w.entries.len(), count);
    assert!(w.changes.fresh.is_empty());
    assert_eq!(w.entries[key].status, "Beworben");
    assert_eq!(w.entries[key].job.id, job.id);
    assert_eq!(
        w.entries[key].applied_job.as_ref().unwrap().title,
        "Backend Engineer"
    );
    let lever = "https://jobs.lever.co/bei-spiel/00000000-0000-4000-8000-000000000001";
    let mut pending = w.entries[lever].job.clone();
    pending.id = "Lever:bei-spiel:00000000-0000-4000-8000-000000000001".into();
    // The sample profile initially excludes this employer. Refreshing the
    // stored record is allowed, but it must stay out of the results.
    assert_eq!(w.profile.exclude, "Beispiel");
    assert!(
        w.add(pending.clone(), Some(Source::new("Lever", "bei-spiel")))
            .is_none()
    );
    assert_eq!(w.entries[lever].job.id, pending.id);
    assert_eq!(w.entries.len(), count);
    assert!(w.changes.fresh.is_empty());
    assert!(db.locked(lever)?);
    w.profile.exclude.clear();
    assert_eq!(
        w.add(pending, Some(Source::new("Lever", "bei-spiel")))
            .as_deref(),
        Some(lever)
    );
    assert_eq!(w.entries[lever].status, "Versand prüfen");
    assert!(w.entries[lever].applied_job.is_none());
    assert!(db.locked(lever)?);
    db.save_entry(id, key, &w.entries[key])?;
    let mut w = db.load(id)?;
    assert_eq!(
        w.add(job.clone(), Some(board.clone())).as_deref(),
        Some(key)
    );
    assert!(w.changes.fresh.is_empty());
    job.id = "Greenhouse:muster:42".into();
    let other = w.add(job, Some(board)).unwrap();
    assert_ne!(other, key);
    assert_eq!(w.entries[&other].status, "Neu");
    assert_eq!(w.status_key(&other), other);
    Ok(())
}

#[test]
fn startup_distinguishes_workspace_contention_from_unwritable_paths() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let locked = dir.path().join("gesperrt");
    let db = Store::open(&locked)?;
    let blocked = message(Store::open(&locked));
    assert!(blocked.contains("Arbeitsbereich bereits geöffnet"));
    assert!(!blocked.contains("Schreibrechte"));
    drop(db);
    drop(Store::open(&locked)?);

    let bad_dir = dir.path().join("Ordner");
    std::fs::write(&bad_dir, "Testdatei")?;
    let bad_lock = dir.path().join("Sperre");
    std::fs::create_dir_all(bad_lock.join("workspace.lock"))?;
    let bad_file = dir.path().join("Datei");
    std::fs::create_dir_all(bad_file.join("workspace.sqlite3"))?;
    for path in [&bad_dir, &bad_lock, &bad_file] {
        let error = message(Store::open(path));
        assert!(error.contains("Schreibrechte"));
        assert!(!error.contains("bereits geöffnet") && !error.contains("nicht lesbar"));
    }
    assert!(!bad_lock.join("workspace.sqlite3").exists());
    Ok(())
}

#[test]
fn startup_never_initializes_or_migrates_over_unreadable_existing_files() -> Result<()> {
    for sample in [
        "",
        "FiktivePrivatnotiz",
        "CREATE TABLE fremd(x);",
        "PRAGMA user_version=1;",
        "PRAGMA user_version=3;",
    ] {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("workspace.sqlite3");
        if sample.ends_with(';') {
            sql_file(&path, sample)?;
        } else {
            std::fs::write(&path, sample)?;
        }
        let before = std::fs::read(&path)?;
        let error = Store::open(dir.path())
            .err()
            .expect("Fehler erwartet")
            .to_string();
        assert!(error.contains("nicht lesbar") && error.contains("Datenordner"));
        assert!(!error.contains("FiktivePrivatnotiz"));
        assert_eq!(std::fs::read(&path)?, before);
        assert!(!dir.path().join("backups").exists());
    }
    Ok(())
}

#[test]
fn legacy_import_keeps_decisions_notes_and_locks() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("old.db");
    legacy(&path, "")?;
    let before = std::fs::read(&path)?;
    let mut db = Store::open(&dir.path().join("new"))?;
    let (id, report) = db.import(&path, None)?;
    assert_eq!(before, std::fs::read(&path)?);
    let counts: Vec<_> = report
        .iter()
        .map(|c| (c.name, c.read, c.imported))
        .collect();
    assert_eq!(
        counts,
        [
            ("Profile", 2, 2),
            ("Gemerkte Quellen", 4, 3),
            ("Stellenanzeigen", 12, 11),
            ("Status", 8, 8),
            ("Notizen", 3, 3),
            ("Versandsperren", 2, 2),
            ("Lebensläufe", 4, 1),
            ("Angaben aus Lebensläufen", 4, 0),
            ("Entwürfe", 4, 0),
            ("Suchläufe", 5, 0),
        ]
    );

    let ids = db.profiles()?;
    assert_eq!(ids[0], (id, "Backend Köln (Import)".to_string()));
    let mut w = db.load(id)?;
    let p = &w.profile;
    assert_eq!(
        (p.query.as_str(), p.region.as_str(), p.skills.as_str()),
        (
            "Python Developer, Backend Engineer",
            "Berlin, Köln",
            "python, sql"
        )
    );
    assert_eq!(p.exclude, "Beispiel");
    assert_eq!(p.cv, "Test Person\nPython und SQL\nDocker\nKöln");
    assert!(p.confirmed.is_empty());
    assert_eq!(
        p.sources,
        [
            Source::new("Arbeitnow", ""),
            Source::new("Greenhouse", "muster"),
            Source::new("Lever", "bei-spiel")
        ]
    );

    // Found again later by the old web search, as an unreviewed row of another source.
    assert_eq!(w.entries.len(), 5);
    let first = &w.entries["https://job-boards.greenhouse.io/muster/jobs/1"];
    assert_eq!(first.status, "Gespräch");
    assert_eq!(first.notes, "Gespräch; Unterlagen mitbringen");
    assert_eq!(first.job.source, "Greenhouse");
    assert!(first.job.description.contains("Homeoffice möglich"));
    assert_eq!(first.job.mode(), Mode::Remote);
    assert!(
        report
            .iter()
            .any(|c| c.note.contains("google_custom_search") && c.note.contains("SearXNG"))
    );
    assert_eq!(first.first_seen, "2026-12-24");

    // The other profile saw the job as new, yet the lock applies to it too.
    let key = "https://jobs.lever.co/bei-spiel/00000000-0000-4000-8000-000000000001";
    assert_eq!(w.entries[key].status, "Versand prüfen");
    let mut care = db.load(ids[1].0)?;
    let e = care.entries.get_mut(key).unwrap();
    assert_eq!(e.status, "Neu");
    assert!(db.reserve(ids[1].0, key, e, key).is_err());
    let sent = w
        .entries
        .values_mut()
        .filter(|e| matches!(e.status.as_str(), "Beworben" | "Versand prüfen"));
    for e in sent {
        let url = e.job.url.clone();
        assert!(db.reserve(id, "x", e, &url).is_err());
    }

    let rows = total(&db)?;
    assert!(message(db.import(&path, None)).contains("bereits vorhanden"));
    assert_eq!(total(&db)?, rows);
    Ok(())
}

#[test]
fn boards_survive_without_any_old_profile() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("old.db");
    legacy(
        &path,
        "DELETE FROM search_profiles; DELETE FROM search_runs; DELETE FROM search_run_results; DELETE FROM search_run_sources;
        DELETE FROM resumes; DELETE FROM application_attempts;",
    )?;
    let mut db = Store::open(dir.path())?;
    let (id, report) = db.import(&path, None)?;
    assert_eq!(db.profiles()?, [(id, "Import".to_string())]);
    assert_eq!((report[1].read, report[1].imported), (4, 3));
    let mut p = db.load(id)?.profile;
    assert_eq!(p.sources.len(), 3);
    // Into the current profile, without duplicates or other changes.
    p.sources.truncate(1);
    p.query = "Rust".into();
    db.save_profile(id, &p)?;
    assert_eq!(db.import(&path, Some(id))?.0, id);
    let p = db.load(id)?.profile;
    assert_eq!((p.sources.len(), p.query.as_str()), (3, "Rust"));
    assert_eq!(db.profiles()?.len(), 1);
    Ok(())
}

#[test]
fn unusable_legacy_files_change_nothing() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut db = Store::open(&dir.path().join("new"))?;
    let mut case = 0;
    let mut fails = |db: &mut Store, change: &str, expected: &str| -> Result<()> {
        case += 1;
        let path = dir.path().join(format!("{case}.db"));
        legacy(&path, change)?;
        let text = message(db.import(&path, None));
        assert!(text.contains(expected), "{text}");
        assert_eq!(total(db)?, 0);
        Ok(())
    };
    fails(
        &mut db,
        "UPDATE alembic_version SET version_num='0007_workspace';",
        "0007_workspace",
    )?;
    fails(
        &mut db,
        "UPDATE alembic_version SET version_num='0009_future';",
        "0009_future",
    )?;
    fails(
        &mut db,
        "DELETE FROM alembic_version;",
        "wird nicht unterstützt",
    )?;
    fails(
        &mut db,
        "DROP TABLE alembic_version;",
        "Keine Datenbank der bisherigen",
    )?;
    // Discovered last, after profiles and jobs were written.
    fails(
        &mut db,
        "INSERT INTO application_attempts VALUES('kaputt','p','x');",
        "Versandsperre",
    )?;
    fails(
        &mut db,
        "UPDATE search_profiles SET target_titles='{' WHERE name='Pflege';",
        "target_titles",
    )?;

    let native = dir.path().join("native.db");
    sql_file(&native, V1)?;
    assert!(message(db.import(&native, None)).contains("Sicherung wiederherstellen"));
    let text = dir.path().join("text.db");
    std::fs::write(&text, "kein SQLite".repeat(200))?;
    assert!(
        message(db.import(&text, None)).contains("nicht lesbar")
            || message(db.import(&text, None)).contains("Keine lesbare")
    );
    let open = dir.path().join("open.db");
    legacy(&open, "")?;
    std::fs::write(dir.path().join("open.db-wal"), "x")?;
    assert!(message(db.import(&open, None)).contains("noch geöffnet"));
    assert_eq!(total(&db)?, 0);

    let good = dir.path().join("good.db");
    legacy(&good, "")?;
    db.import(&good, None)?;
    Ok(())
}

#[test]
#[cfg(unix)]
fn new_workspace_and_backups_are_private_without_changing_existing_directories() -> Result<()> {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    let mode = |path: &Path| -> Result<u32> { Ok(path.metadata()?.permissions().mode() & 0o777) };
    let root = tempfile::tempdir()?;
    let existing = root.path().join("existing");
    fs::create_dir(&existing)?;
    fs::set_permissions(&existing, fs::Permissions::from_mode(0o750))?;
    let dir = existing.join("new").join("workspace");
    let db = Store::open(&dir)?;
    db.remember_profile(0)?;
    let saved = restore::rescue(&db.db, &dir, "test")?;
    let manual = existing.join("manual.sqlite3");
    db.backup(&manual)?;
    for folder in [&dir, &existing.join("new"), &db.backups()] {
        assert_eq!(mode(folder)?, 0o700);
    }
    for file in [
        dir.join("workspace.sqlite3"),
        dir.join("workspace.lock"),
        dir.join("last-profile"),
        saved,
        manual,
    ] {
        assert_eq!(mode(&file)?, 0o600, "{file:?}");
    }
    drop(db);
    drop(Store::open(&existing)?);
    assert_eq!(mode(&existing)?, 0o750);
    assert_eq!(mode(&existing.join("workspace.sqlite3"))?, 0o600);
    Ok(())
}

#[test]
fn json_upgrade_backs_up_version_two_and_blocks_older_writers() -> Result<()> {
    let root = tempfile::tempdir()?;
    let dir = root.path();
    let path = dir.join("workspace.sqlite3");
    let backups = dir.join("backups");
    let previous = &SCHEMA[..2];
    let key = "https://jobs.lever.co/a/1";
    let version =
        |db: &Connection| db.query_row("PRAGMA user_version", [], |row| row.get::<_, usize>(0));
    sql_file(&path, V1)?;
    let mut old = Connection::open(&path)?;
    migrate(&mut old, previous, None)?;
    assert_eq!(version(&old)?, 2);
    old.execute(
        "INSERT INTO files(profile,name,data) VALUES(3,'old.pdf',?1)",
        [b"old".as_slice()],
    )?;
    drop(old);

    // Even a version-only migration must leave the entire old workspace alone
    // if its automatic backup cannot be created.
    let before = std::fs::read(&path)?;
    std::fs::write(&backups, b"blocked")?;
    assert!(message(Store::open(dir)).contains("Daten unverändert"));
    assert_eq!(std::fs::read(&path)?, before);
    std::fs::remove_file(&backups)?;
    let db = Store::open(dir)?;
    assert_eq!(version(&db.db)?, SCHEMA.len());
    let saved = std::fs::read_dir(&backups)?.next().unwrap()?.path();
    let copy = Connection::open(&saved)?;
    assert_eq!(version(&copy)?, 2);
    assert_eq!(
        copy.query_row("SELECT data FROM files", [], |r| r.get::<_, Vec<u8>>(0))?,
        b"old"
    );
    drop(copy);
    let preview = Candidate::open(&saved)?;
    assert_eq!(
        (
            preview.profiles[0].jobs,
            preview.profiles[0].files,
            preview.attempts
        ),
        (1, 1, 1)
    );
    assert_eq!(version(&Connection::open(&saved)?)?, 2);

    let mut w = db.load(3)?;
    let e = w.entries.get_mut(key).unwrap();
    assert_eq!(e.notes, "Ü");
    e.next_task = "Anrufen".into();
    e.mail_draft = Some(MailDraft {
        body: "Testentwurf".into(),
        ..Default::default()
    });
    e.versions.push(Version {
        file: Some(db.add_file(3, "new.pdf", b"new")?),
        time: "2026-01-02".into(),
        label: "PDF".into(),
        text: "Test".into(),
    });
    db.save_entry(3, key, e)?;
    drop(db);

    // The old application uses this same version check before reading JSON.
    let upgraded = std::fs::read(&path)?;
    let mut old = Connection::open(&path)?;
    assert!(message(migrate(&mut old, previous, Some(dir))).contains("Neuere"));
    drop(old);
    assert_eq!(std::fs::read(&path)?, upgraded);
    let db = Store::open(dir)?;
    let w = db.load(3)?;
    let e = &w.entries[key];
    assert_eq!(e.next_task, "Anrufen");
    assert_eq!(e.mail_draft.as_ref().unwrap().body, "Testentwurf");
    assert_eq!(
        db.version_file(3, e.versions[0].file.as_ref().unwrap())?,
        b"new"
    );
    assert_eq!(std::fs::read_dir(backups)?.count(), 1);
    Ok(())
}

#[test]
fn targeted_search_upgrade_protects_profile_and_named_search_from_version_three() -> Result<()> {
    let root = tempfile::tempdir()?;
    let dir = root.path();
    let path = dir.join("workspace.sqlite3");
    let previous = &SCHEMA[..3];
    sql_file(&path, V1)?;
    let mut old = Connection::open(&path)?;
    migrate(&mut old, previous, None)?;
    drop(old);

    let db = Store::open(dir)?;
    let mut profile = db.load(3)?.profile;
    assert!(!profile.targeted);
    assert_eq!(profile.query, "Rust");
    profile.region = "Berlin".into();
    profile.focus_search(true);
    let search = SavedSearch::capture(&profile);
    profile
        .saved_searches
        .insert("Berlin".into(), search.clone());
    db.save_profile(3, &profile)?;
    drop(db);

    // A client from 0.2.0 cannot round-trip the new fields on save.
    let upgraded = std::fs::read(&path)?;
    let mut old = Connection::open(&path)?;
    assert!(message(migrate(&mut old, previous, Some(dir))).contains("Neuere"));
    drop(old);
    assert_eq!(std::fs::read(&path)?, upgraded);
    let db = Store::open(dir)?;
    let active = db.load(3)?;
    assert!(active.profile.targeted && active.profile.require_region);
    assert_eq!(active.profile.saved_searches["Berlin"], search);
    assert!(search.targeted && search.require_region);
    assert_eq!(active.entries.values().next().unwrap().notes, "Ü");

    let mut backups = std::fs::read_dir(db.backups())?;
    let saved = backups.next().unwrap()?.path();
    assert!(backups.next().is_none());
    let preview = Candidate::open(&saved)?;
    assert_eq!((preview.profiles[0].jobs, preview.attempts), (1, 1));
    let backup = Connection::open(&saved)?;
    let version: usize = backup.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    assert_eq!(version, 3);
    let original: String =
        backup.query_row("SELECT data FROM profiles WHERE id=3", [], |row| row.get(0))?;
    let original: Profile = serde_json::from_str(&original)?;
    assert!(original.saved_searches.is_empty() && original.region.is_empty());
    assert_eq!(original.query, "Rust");
    Ok(())
}

#[test]
fn existing_data_is_saved_before_a_schema_upgrade() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("workspace.sqlite3");
    sql_file(&file, V1)?;
    let version = |path: &Path| -> Result<i32> {
        Ok(Connection::open(path)?.query_row("PRAGMA user_version", [], |r| r.get(0))?)
    };
    let backups = dir.path().join("backups");
    let mut db = Connection::open(&file)?;
    // No backup, no upgrade.
    std::fs::write(&backups, "")?;
    assert!(message(migrate(&mut db, SCHEMA, Some(dir.path()))).contains("Daten unverändert"));
    assert_eq!(version(&file)?, 1);
    std::fs::remove_file(&backups)?;
    // A failing step leaves version 1 untouched.
    let broken = [SCHEMA[0], "CREATE TABLE later(x); SELECT nonsense;"];
    assert!(migrate(&mut db, &broken, Some(dir.path())).is_err());
    assert!(
        !restore::schema(&db)?
            .iter()
            .any(|(_, name)| name == "later")
    );
    assert_eq!(version(&file)?, 1);

    drop(db);
    let db = Store::open(dir.path())?;
    assert_eq!(version(&file)? as usize, SCHEMA.len());
    let w = db.load(3)?;
    assert_eq!(w.entries["https://jobs.lever.co/a/1"].notes, "Ü");
    assert_eq!(w.runs.len(), 1);
    // The failed upgrade targeted version 2. The real upgrade targets the
    // current version. Require one pre-upgrade backup for each attempt.
    let mut expected = vec![broken.len(), SCHEMA.len()];
    for saved in std::fs::read_dir(&backups)? {
        let saved = saved?;
        let name = saved.file_name();
        let index = expected
            .iter()
            .position(|v| {
                name.to_string_lossy()
                    .ends_with(&format!("vor-schema-{v}.sqlite3"))
            })
            .expect("Unerwartete Sicherung");
        expected.remove(index);
        assert_eq!(version(&saved.path())?, 1);
        assert_eq!(Candidate::open(&saved.path())?.profiles[0].jobs, 1);
    }
    assert!(expected.is_empty());
    assert_eq!(std::fs::read_dir(&backups)?.count(), 2);
    drop(db);
    // The current version opens without another backup.
    drop(Store::open(dir.path())?);
    assert_eq!(std::fs::read_dir(&backups)?.count(), 2);
    Connection::open(&file)?.pragma_update(None, "user_version", SCHEMA.len() + 1)?;
    let error = message(Store::open(dir.path()));
    assert!(error.contains("Neuere"), "{error}");
    Ok(())
}

#[test]
#[cfg(unix)]
fn closing_releases_the_workspace_even_during_process_start() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let open = Store::open(dir.path())?;
    // A parallel child process can hold a duplicate between fork and exec.
    let duplicate = open._lock.0.try_clone()?;
    assert!(Store::open(dir.path()).is_err());
    drop(open);
    let reopened = Store::open(dir.path())?;
    drop(duplicate);
    assert!(Store::open(dir.path()).is_err());
    drop(reopened);
    Ok(())
}

#[test]
fn restore_replaces_data_but_never_a_lock() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut db = Store::open(&dir.path().join("data"))?;
    let v1 = dir.path().join("v1.sqlite3");
    sql_file(&v1, V1)?;
    let original = std::fs::read(&v1)?;
    let old = Candidate::open(&v1)?;
    assert_eq!(
        (
            old.profiles[0].name.as_str(),
            old.profiles[0].jobs,
            old.attempts
        ),
        ("Alt", 1, 1)
    );
    db.restore(&old)?;
    assert_eq!(original, std::fs::read(&v1)?);

    // Apply and go on working after the backup.
    let backup = dir.path().join("backup.sqlite3");
    db.backup(&backup)?;
    let mut w = db.load(3)?;
    let (key, e) = w.entries.iter_mut().next().unwrap();
    db.reserve(3, key, e, key)?;
    db.create(&Profile {
        name: "Später".into(),
        ..Default::default()
    })?;
    let saved = db.restore(&Candidate::open(&backup)?)?;
    assert_eq!(db.profiles()?, [(3, "Alt".to_string())]);
    let mut w = db.load(3)?;
    let (key, e) = w.entries.iter_mut().next().unwrap();
    assert_eq!(
        (e.status.as_str(), e.notes.as_str()),
        ("Versand prüfen", "Ü")
    );
    assert!(db.reserve(3, key, e, key).is_err());
    let locks: usize = db
        .db
        .query_row("SELECT count(*) FROM attempts", [], |r| r.get(0))?;
    assert_eq!(locks, 2);

    // The automatic backup leads back to the state before the restore.
    let undo = Candidate::open(&saved)?;
    assert_eq!((undo.profiles.len(), undo.attempts), (2, 2));
    db.restore(&undo)?;
    assert_eq!(db.profiles()?.len(), 2);
    drop(db);
    assert_eq!(
        Store::open(&dir.path().join("data"))?.load(3)?.runs.len(),
        1
    );
    Ok(())
}

#[test]
fn unusable_backups_and_failures_leave_the_workspace_alone() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut db = Store::open(&dir.path().join("data"))?;
    db.create(&Profile {
        name: "Aktuell".into(),
        ..Default::default()
    })?;
    let mut case = 0;
    let mut fails = |sql: &str, expected: &str| -> Result<()> {
        case += 1;
        let path = dir.path().join(format!("{case}.sqlite3"));
        sql_file(&path, sql)?;
        let text = message(Candidate::open(&path));
        assert!(text.contains(expected), "{text}");
        Ok(())
    };
    fails("CREATE TABLE x(y);", "Keine JobFINDER-Sicherung")?;
    fails(
        &format!("{V1} DROP TABLE attempts;"),
        "Keine JobFINDER-Sicherung",
    )?;
    fails(&format!("{V1} PRAGMA user_version=9;"), "Neuere")?;
    fails(
        &format!("{V1} PRAGMA user_version=2;"),
        "Keine JobFINDER-Sicherung",
    )?;
    fails(
        &format!("{V1} CREATE TABLE files(x);"),
        "nicht auf den aktuellen Stand",
    )?;
    fails(
        &format!("{V1} UPDATE entries SET data='{{';"),
        "„Alt“ ist nicht lesbar",
    )?;
    fails(
        &format!("{V1} INSERT INTO runs VALUES(9,99,'x');"),
        "ohne Profil",
    )?;
    fails(
        &format!("{V1} CREATE TRIGGER t AFTER INSERT ON runs BEGIN DELETE FROM attempts; END;"),
        "unbekannte",
    )?;
    fails(
        include_str!("legacy_0008.sql"),
        "Alte Datenbank importieren",
    )?;

    let broken = dir.path().join("broken.sqlite3");
    let whole = dir.path().join("whole.sqlite3");
    db.backup(&whole)?;
    let mut bytes = std::fs::read(&whole)?;
    let half = bytes.len() / 2;
    bytes[half..].fill(0xa5);
    std::fs::write(&broken, bytes)?;
    assert!(Candidate::open(&broken).is_err());
    std::fs::write(&broken, "kein SQLite")?;
    assert!(message(Candidate::open(&broken)).contains("Keine lesbare"));

    // Fail in the middle of the replacement, after the old rows are gone.
    let good = Candidate::open(&whole)?;
    db.db.execute_batch("CREATE TEMP TRIGGER stop BEFORE INSERT ON main.profiles BEGIN SELECT RAISE(ABORT,'stop'); END;")?;
    assert!(message(db.restore(&good)).contains("Daten unverändert"));
    assert_eq!(db.profiles()?, [(1, "Aktuell".to_string())]);
    db.db.execute_batch("DROP TRIGGER stop;")?;
    db.restore(&good)?;
    Ok(())
}

#[test]
fn csv_distinguishes_source_updates_from_observed_changes() -> Result<()> {
    let mut entry = Entry::default();
    entry.job.details.published = "2026-12-01".into();
    entry.job.details.updated = "2026-12-11".into();
    entry.changed_on = "2026-12-13".into();
    entry.details_changed_on = "2026-12-15".into();
    let sheet = Sheet::read(csv([&entry, &Entry::default()]).as_bytes())?;
    for (label, expected) in [
        ("Veröffentlicht", "2026-12-01"),
        ("Aktualisiert laut Quelle", "2026-12-11"),
        ("Textänderung erkannt am", "2026-12-13"),
        ("Ort, Vergütung oder Frist geändert am", "2026-12-15"),
    ] {
        let col = sheet.header.iter().position(|name| name == label).unwrap();
        assert_eq!(sheet.rows[0][col], expected);
        assert!(sheet.rows[1][col].is_empty());
    }
    Ok(())
}

#[test]
fn csv_is_safe_for_spreadsheets() {
    let mut e = Entry {
        status: "Beworben".into(),
        notes: "=HYPERLINK(\"https://example.org\";\"x\")".into(),
        ..Default::default()
    };
    e.job.title = "Müller; \"Söhne\"\nzweite Zeile".into();
    e.job.url = "https://example.org/1".into();
    e.job.source = "Lever".into();
    let text = csv([&e]);
    assert!(text.starts_with("\u{feff}\"Status\";\"Titel\""));
    let header = text.lines().next().unwrap();
    assert!(header.contains("\"Passung zum Profil in %\";\"Beworben am\";\"Bewerbungsweg\""));
    assert!(text.contains("\"Müller; \"\"Söhne\"\"\nzweite Zeile\""));
    assert!(text.contains("\"'=HYPERLINK(\"\"https"));
    assert!(text.contains(";\"Lever\";\"\";\"https://example.org/1\";"));
    assert!(text.ends_with("\r\n"));
    for risky in ["=1", "+1", "-1", "@A", "\tx", "\rx", " =1", "\n=1", "＝1"] {
        e.job.company = risky.into();
        assert!(csv([&e]).contains(&format!("\"'{risky}\"")), "{risky:?}");
    }
    e.job.company = "A-B = C".into();
    assert!(csv([&e]).contains("\"A-B = C\""));
}

#[test]
fn erasing_a_cv_also_discards_the_cached_skill_explanations() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut store = Store::open(dir.path())?;
    let mut w = Workspace::default();
    w.profile.name = "Beispiel".into();
    w.profile.confirmed.push("Sonderkenntnis".into());
    let id = store.create(&w.profile)?;
    let key = w.add(demo().remove(0), None).unwrap();
    let raw = |db: &Store| -> Result<String> {
        Ok(db.db.query_row(
            "SELECT data FROM entries WHERE profile=? AND key=?",
            params![id, key],
            |row| row.get::<_, String>(0),
        )?)
    };
    store.save_entry(id, &key, &w.entries[&key])?;
    assert!(raw(&store)?.to_lowercase().contains("sonderkenntnis"));
    store.clear_cv(id, &mut w, Erase::default())?;
    assert!(!raw(&store)?.to_lowercase().contains("sonderkenntnis"));
    for current in [w, store.load(id)?] {
        let value = serde_json::to_string(&current.entries[&key])?;
        assert!(!value.to_lowercase().contains("sonderkenntnis"));
        assert!(current.profile.confirmed.is_empty());
    }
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
    db.clear_cv(a, &mut loaded, Erase::default())?;
    assert!(db.load(a)?.entries[&k].draft.is_empty());
    assert!(!db.load(a)?.entries[&k].reasons.join(" ").contains("sql"));
    let e = loaded.entries.get_mut(&k).unwrap();
    db.reserve(a, &k, e, &k)?;
    assert!(db.reserve(b, &k, e, &k).is_err());
    // The lock outlives the profile, the profile is in the automatic backup.
    let saved = db.delete(a)?;
    assert!(db.load(a).is_err());
    assert!(db.reserve(b, &k, e, &k).is_err());
    assert_eq!(Candidate::open(&saved)?.profiles[0].jobs, 1);
    // Without a backup nothing is deleted.
    std::fs::remove_dir_all(db.backups())?;
    std::fs::write(db.backups(), "")?;
    assert!(message(db.delete(b)).contains("bleibt bestehen"));
    assert!(db.load(b).is_ok() && db.locked(&k)?);
    db.unlock(&k)?;
    db.reserve(b, &k, e, &k)?;
    Ok(())
}

#[test]
fn files_survive_backup_and_restore_and_go_with_their_profile() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut db = Store::open(dir.path())?;
    let id = db.create(&Profile {
        name: "Mit Datei".into(),
        ..Default::default()
    })?;
    let cv = db.add_file(id, "Lebenslauf.pdf", b"%PDF-1.4 Test")?;
    assert_eq!((cv.name.as_str(), cv.bytes), ("Lebenslauf.pdf", 13));
    let saved = dir.path().join("sicherung.sqlite3");
    db.backup(&saved)?;
    db.delete_file(id, cv.id)?;
    assert!(db.file(cv.id).is_err());
    db.restore(&Candidate::open(&saved)?)?;
    assert_eq!(db.file(cv.id)?, b"%PDF-1.4 Test");
    db.delete(id)?;
    assert!(db.file(cv.id).is_err());
    Ok(())
}

#[test]
fn files_are_deleted_with_the_cv_and_lost_ones_are_tolerated() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut db = Store::open(dir.path())?;
    let mut w = Workspace::default();
    w.profile.name = "Mit Dateien".into();
    let id = db.create(&w.profile)?;
    let cv = db.add_file(id, "Lebenslauf.pdf", b"%PDF-1.4 Test")?;
    let paper = db.add_file(id, "Zeugnis.pdf", b"%PDF-1.4 Zeugnis")?;
    w.profile.cv = "Text".into();
    w.profile.cv_file = Some(cv.clone());
    w.profile.documents = vec![paper.clone()];
    w.entries.insert(
        "k".into(),
        Entry {
            status: "Beworben".into(),
            letter: "Anschreiben".into(),
            analysis: "Nennt den Lebenslauf".into(),
            documents: vec![paper.id],
            ..Default::default()
        },
    );
    db.save_profile(id, &w.profile)?;
    db.save_entry(id, "k", &w.entries["k"])?;
    let saved = dir.path().join("sicherung.sqlite3");
    db.backup(&saved)?;

    db.clear_cv(id, &mut w, Erase::default())?;
    assert!(db.file(cv.id).is_err() && db.file(paper.id).is_ok());
    let left = db.load(id)?;
    assert!(left.profile.cv_file.is_none() && left.entries["k"].letter.is_empty());
    assert!(left.entries["k"].analysis.is_empty());
    assert_eq!(left.entries["k"].documents, [paper.id]);
    let what = Erase {
        documents: true,
        versions: true,
    };
    db.clear_cv(id, &mut w, what)?;
    let left = db.load(id)?;
    assert!(left.profile.documents.is_empty() && left.entries["k"].documents.is_empty());
    assert!(db.file(paper.id).is_err());

    // The backup has both files again; new files never reuse their ids.
    let backup = Candidate::open(&saved)?;
    assert_eq!((backup.profiles[0].files, backup.profiles[0].cv), (2, true));
    db.restore(&backup)?;
    assert_eq!(db.file(paper.id)?, b"%PDF-1.4 Zeugnis");
    let next = db.add_file(id, "Neu.pdf", b"%PDF-")?;
    assert!(next.id > paper.id);

    // A reference without its file must not keep the profile from opening.
    let broken = dir.path().join("ohne-datei.sqlite3");
    db.backup(&broken)?;
    Connection::open(&broken)?.execute_batch("DELETE FROM files;")?;
    db.restore(&Candidate::open(&broken)?)?;
    let w = db.load(id)?;
    assert_eq!(w.profile.cv_file, Some(cv.clone()));
    assert!(message(db.file(cv.id)).contains("nicht mehr gespeichert"));
    Ok(())
}

#[test]
fn restored_file_numbers_never_reuse_deleted_or_missing_attachments() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let db = Store::open(dir.path())?;
    let mut p = Profile {
        name: "Beispiel".into(),
        ..Default::default()
    };
    let id = db.create(&p)?;
    let first = db.add_file(id, "weg.pdf", b"alte Anlage")?;
    let second = db.add_file(id, "auch-weg.pdf", b"anderes Dokument")?;
    db.delete_file(id, first.id)?;
    db.delete_file(id, second.id)?;
    // Historical backups may contain a selection or an original without the bytes.
    p.cv_file = Some(first.clone());
    db.save_profile(id, &p)?;
    db.save_entry(
        id,
        "alt",
        &Entry {
            documents: vec![first.id],
            ..Default::default()
        },
    )?;
    let saved = dir.path().join("leer.sqlite3");
    db.backup(&saved)?;

    let destination = tempfile::tempdir()?;
    let mut fresh = Store::open(destination.path())?;
    fresh.restore(&Candidate::open(&saved)?)?;
    let other = fresh.create(&Profile {
        name: "Zweites".into(),
        ..Default::default()
    })?;
    let new = fresh.add_file(other, "weg.pdf", b"neue Anlage")?;
    assert!(new.id > second.id);
    assert!(fresh.profile_file(id, &first).is_err());
    assert!(fresh.profile_file(id, &new).is_err());
    fresh.delete_file(id, new.id)?;
    assert_eq!(fresh.profile_file(other, &new)?, b"neue Anlage");

    // Earlier restores could already have dropped sqlite_sequence. Respect
    // missing references and the destination's own highest number, too.
    let mut e = db.load(id)?.entries.remove("alt").unwrap();
    e.documents.push(new.id + 4);
    db.save_entry(id, "alt", &e)?;
    let saved = dir.path().join("fehlende-datei.sqlite3");
    db.backup(&saved)?;
    Connection::open(&saved)?.execute_batch("DELETE FROM sqlite_sequence")?;
    let candidate = Candidate::open(&saved)?;
    fresh.restore(&candidate)?;
    let next = fresh.add_file(id, "neu.pdf", b"Anlage")?;
    assert!(next.id > new.id + 4);
    fresh.restore(&candidate)?;
    assert!(fresh.add_file(id, "neu2.pdf", b"B")?.id > next.id);
    Ok(())
}

#[test]
fn cv_changes_preserve_archives_documents_and_files_owned_by_other_profiles() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut store = Store::open(dir.path())?;
    let mut w = Workspace::default();
    w.profile.name = "Profil A".into();
    let id = store.create(&w.profile)?;
    let other = store.create(&Profile {
        name: "Profil B".into(),
        ..Default::default()
    })?;
    let archived = store.add_file(id, "Fassung.pdf", b"Fassung")?;
    let paper = store.add_file(id, "Zeugnis.pdf", b"Zeugnis")?;
    let foreign = store.add_file(other, "Original.pdf", b"Original")?;
    w.profile.documents.push(paper.clone());
    let entry = Entry {
        documents: vec![paper.id],
        versions: vec![Version {
            file: Some(archived.clone()),
            time: "2026-12-01".into(),
            label: "Fassung".into(),
            text: "Text".into(),
        }],
        ..Default::default()
    };
    store.save_entry(id, "Stelle", &entry)?;
    // Older backups may contain an original pointing to an existing reference.
    for shared in [&archived, &paper, &foreign] {
        w.profile.cv_file = Some(shared.clone());
        store.save_profile(id, &w.profile)?;
        w = store.load(id)?;
        store.replace_cv(id, &mut w, "Neuer Text".into(), None)?;
        let saved = store.load(id)?;
        assert!(saved.profile.cv_file.is_none());
        assert_eq!(saved.profile.cv, "Neuer Text");
        assert_eq!(saved.profile.documents, std::slice::from_ref(&paper));
        assert_eq!(saved.entries["Stelle"].documents, [paper.id]);
        assert_eq!(store.version_file(id, &archived)?, b"Fassung");
        assert_eq!(store.profile_file(id, &paper)?, b"Zeugnis");
        assert_eq!(store.profile_file(other, &foreign)?, b"Original");
    }
    w.profile.cv_file = Some(archived.clone());
    store.save_profile(id, &w.profile)?;
    store.clear_cv(id, &mut w, Erase::default())?;
    assert_eq!(store.version_file(id, &archived)?, b"Fassung");
    Ok(())
}

#[test]
fn document_deletion_rolls_back_the_profile_file_and_every_selection_together() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut store = Store::open(dir.path())?;
    let mut w = Workspace::default();
    w.profile.name = "Beispiel".into();
    let id = store.create(&w.profile)?;
    let kept = store.add_file(id, "behalten.pdf", b"Dokument")?;
    let file = store.add_file(id, "entfernen.pdf", b"Anlage")?;
    w.profile.documents = vec![kept.clone(), file.clone()];
    store.save_profile(id, &w.profile)?;
    for key in ["a", "b"] {
        let e = Entry {
            documents: vec![file.id, kept.id],
            notes: key.into(),
            ..Default::default()
        };
        store.save_entry(id, key, &e)?;
        w.entries.insert(key.into(), e);
    }
    store.db.execute_batch(
        "CREATE TRIGGER refused BEFORE DELETE ON files BEGIN SELECT RAISE(ABORT,'voll'); END;",
    )?;
    assert!(message(store.remove_document(id, &mut w, 1)).contains("Anlage nicht gelöscht"));
    for state in [&w, &store.load(id)?] {
        assert_eq!(state.profile.documents, [kept.clone(), file.clone()]);
        assert!(
            state
                .entries
                .values()
                .all(|e| e.documents == [file.id, kept.id])
        );
    }
    assert_eq!(store.profile_file(id, &file)?, b"Anlage");
    store.db.execute_batch("DROP TRIGGER refused")?;
    store.remove_document(id, &mut w, 1)?;
    for state in [&w, &store.load(id)?] {
        assert_eq!(state.profile.documents, std::slice::from_ref(&kept));
        for (k, e) in &state.entries {
            assert_eq!(e.documents, [kept.id]);
            assert_eq!(e.notes, *k);
        }
    }
    assert!(store.profile_file(id, &file).is_err());
    assert_eq!(store.profile_file(id, &kept)?, b"Dokument");
    Ok(())
}

#[test]
fn applications_of_other_profiles_are_visible() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let db = Store::open(dir.path())?;
    let mut ids = vec![];
    for name in ["A", "B"] {
        ids.push(db.create(&Profile {
            name: name.into(),
            ..Default::default()
        })?);
    }
    for (id, status) in [(ids[0], "Beworben"), (ids[1], "Beworben"), (ids[1], "Neu")] {
        let e = Entry {
            status: status.into(),
            ..Default::default()
        };
        db.save_entry(id, status, &e)?;
    }
    let found = db.elsewhere(ids[0], |s| s == "Beworben")?;
    assert_eq!(found.len(), 1);
    assert_eq!(
        (found[0].0.as_str(), found[0].1.status.as_str()),
        ("B", "Beworben")
    );
    Ok(())
}

#[test]
fn tables_are_read_without_losing_anything() -> Result<()> {
    let text = "Firma;Position;Datum;Status;Link;Status\r\n\
        \"Müller; \"\"Söhne\"\"\";'=Koch;03.12.2026;Absage;https://example.org/1;x\r\n\
        Meier;Gärtner;bald;läuft;www.example.org;\r\n;;;;;\r\nNur Firma\r\n";
    let sheet = Sheet::read(text.as_bytes())?;
    assert_eq!(sheet.header[5], "Status (Spalte 6)");
    assert_eq!(sheet.rows.len(), 3);
    assert_eq!(sheet.map[..3], ["Position", "Firma", ""]);
    let entries: Vec<_> = sheet.rows.iter().filter_map(|r| sheet.entry(r)).collect();
    let e = &entries[0];
    assert_eq!(
        (e.job.company.as_str(), e.job.title.as_str()),
        ("Müller; \"Söhne\"", "=Koch")
    );
    assert_eq!(
        (e.status.as_str(), e.applied_on.as_str()),
        ("Absage", "2026-12-03")
    );
    assert_eq!(e.job.url, "https://example.org/1");
    let e = &entries[1];
    assert_eq!(
        (e.status.as_str(), e.applied_on.as_str()),
        ("Merkliste", "")
    );
    assert_eq!(
        e.notes,
        "Beworben am laut Import: bald\nLink laut Import: www.example.org\nStatus laut Import: läuft"
    );
    assert_eq!(entries[2].job.company, "Nur Firma");
    // Going out again a formula is defused.
    assert!(csv(&entries).contains("\"'=Koch\""));

    // Older Excel versions write Windows-1252 and tabs or commas.
    let sheet = Sheet::read(b"Titel,Firma,Ort\nKoch,M\xfcller,K\xf6ln\n")?;
    assert_eq!(sheet.rows[0], ["Koch", "Müller", "Köln"]);
    for bad in ["", "Titel;Firma\n", "Titel\nKoch\n"] {
        assert!(Sheet::read(bad.as_bytes()).is_err(), "{bad:?}");
    }
    Ok(())
}

#[test]
fn legacy_web_excerpts_only_become_postings_after_an_original_arrives() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let old = dir.path().join("old.db");
    legacy(
        &old,
        "UPDATE search_run_results SET canonical_url='https://example.org/hinweis' WHERE source_name='web-search';",
    )?;
    let mut db = Store::open(&dir.path().join("import"))?;
    let (id, _) = db.import(&old, None)?;
    let mut w = db.load(id)?;
    let key = "https://example.org/hinweis";
    let hint = &w.entries[key];
    assert!(hint.job.excerpt());
    assert_eq!(hint.job.source, "Websuche");
    assert_eq!(hint.job.mode(), Mode::Unknown);
    let first = hint.first_seen.clone();
    let mut job = hint.job.clone();
    job.id = "Greenhouse:example:2".into();
    job.source = "Greenhouse".into();
    job.description = "Neue vollständige Ausschreibung".into();
    job.company = "Nordlicht GmbH".into();
    assert_eq!(
        w.add(job, Some(Source::new("Greenhouse", "example")))
            .as_deref(),
        Some(key)
    );
    let full = &w.entries[key];
    assert!(!full.job.excerpt());
    assert_eq!(full.job.company, "Nordlicht GmbH");
    assert_eq!(full.first_seen, first);
    Ok(())
}

#[test]
fn transfer_has_one_winner_between_cancellation_and_commit() -> Result<()> {
    let transfer = Transfer::default();
    let worker = transfer.clone();
    assert!(transfer.can_cancel());
    assert!(transfer.cancel());
    assert!(worker.cancelled() && worker.check().is_err());
    assert!(worker.commit().is_err() && !transfer.can_cancel());

    let transfer = Transfer::default();
    let worker = transfer.clone();
    worker.commit()?;
    assert!(!transfer.cancel() && !transfer.cancelled() && !transfer.can_cancel());
    assert!(worker.commit().is_err());
    transfer.check()?;

    let transfer = Transfer::default();
    let worker = transfer.clone();
    let thread = std::thread::spawn(move || worker.commit().is_ok());
    let cancelled = transfer.cancel();
    assert_ne!(thread.join().unwrap(), cancelled);
    assert_eq!(transfer.cancelled(), cancelled);
    assert!(!transfer.can_cancel());
    Ok(())
}

#[test]
fn worker_shares_the_workspace_lock_and_interrupts_only_its_own_sql() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let db = Store::open(dir.path())?;
    let transfer = Transfer::default();
    let worker = db.worker(transfer.clone())?;
    for (name, value) in [
        ("foreign_keys", 1),
        ("trusted_schema", 0),
        ("secure_delete", 1),
    ] {
        let actual: i64 = worker
            .db
            .query_row(&format!("PRAGMA {name}"), [], |r| r.get(0))?;
        assert_eq!(actual, value);
    }
    assert!(transfer.cancel());
    let long = "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<5000) SELECT sum(i) FROM n";
    let query = |db: &Store| db.db.query_row(long, [], |r| r.get::<_, i64>(0));
    assert!(query(&worker).is_err());
    assert_eq!(query(&db)?, 12_502_500);
    drop(db);
    assert!(Store::open(dir.path()).is_err());
    drop(worker);
    drop(Store::open(dir.path())?);
    Ok(())
}

/// Trigger cancellation from the first affected row, with the transaction
/// still open. No wall-clock delays and no assumptions about machine speed.
fn cancel_on_write(
    worker: &mut Store,
    transfer: &Transfer,
    table: &'static str,
) -> rusqlite::Result<()> {
    let transfer = transfer.clone();
    worker
        .db
        .update_hook(Some(move |_, schema: &str, updated: &str, _: i64| {
            if schema == "main" && updated == table {
                transfer.cancel();
            }
        }))
}

#[test]
fn cancelled_import_and_csv_insert_rollback_rows_already_written() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("Alt.sqlite3");
    legacy(&file, "")?;
    let bytes = std::fs::read(&file)?;
    let db = Store::open(&dir.path().join("Büro 100%"))?;
    let id = db.create(&Profile {
        name: "Lokal".into(),
        ..Default::default()
    })?;
    let transfer = Transfer::default();
    let mut worker = db.worker(transfer.clone())?;
    cancel_on_write(&mut worker, &transfer, "entries")?;
    assert!(worker.import(&file, None).is_err());
    assert!(transfer.cancelled());
    drop(worker);
    assert_eq!(std::fs::read(&file)?, bytes);
    assert_eq!(total(&db)?, 1);
    let transfer = Transfer::default();
    let mut worker = db.worker(transfer.clone())?;
    cancel_on_write(&mut worker, &transfer, "entries")?;
    // A one-row operation has no second loop iteration to catch cancellation.
    let rows = [("a".to_owned(), Entry::default())];
    assert!(worker.add_entries(id, &rows).is_err());
    assert!(transfer.cancelled());
    drop(worker);
    assert_eq!(total(&db)?, 1);
    let transfer = Transfer::default();
    db.worker(transfer.clone())?.add_entries(id, &rows)?;
    assert!(!transfer.cancel());
    assert_eq!(total(&db)?, 2);
    let transfer = Transfer::default();
    db.worker(transfer.clone())?.import(&file, None)?;
    assert!(!transfer.cancel());
    assert_eq!(db.profiles()?.len(), 3);
    Ok(())
}

#[test]
fn cancelled_candidate_and_restore_preserve_source_workspace_and_safety_copy() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("Alt.sqlite3");
    sql_file(&file, V1)?;
    let original = std::fs::read(&file)?;
    let cancelled = Transfer::default();
    assert!(cancelled.cancel());
    assert!(Candidate::open_with(&file, &cancelled).is_err());
    let check = Transfer::default();
    let candidate = Candidate::open_with(&file, &check)?;
    assert!(check.can_cancel());
    assert_eq!(candidate.profiles[0].jobs, 1);
    let mut db = Store::open(&dir.path().join("Lokal"))?;
    let id = db.create(&Profile {
        name: "Vorher".into(),
        ..Default::default()
    })?;
    let attachment = db.add_file(id, "Test.pdf", b"Fiktive Anlage")?;
    let address = "https://example.invalid/job/1";
    db.reserve(id, "vorher", &mut Entry::default(), address)?;
    let transfer = Transfer::default();
    let mut worker = db.worker(transfer.clone())?;
    cancel_on_write(&mut worker, &transfer, "profiles")?;
    assert!(worker.restore(&candidate).is_err());
    assert!(transfer.cancelled());
    drop(worker);
    assert_eq!(db.profiles()?, [(id, "Vorher".to_owned())]);
    assert_eq!(db.load(id)?.entries["vorher"].status, "Versand prüfen");
    assert_eq!(db.file(attachment.id)?, b"Fiktive Anlage");
    assert!(db.locked(address)?);
    let rescue = std::fs::read_dir(db.backups())?.next().unwrap()?.path();
    let saved = Candidate::open(&rescue)?;
    assert_eq!(
        (
            saved.profiles[0].jobs,
            saved.profiles[0].files,
            saved.attempts
        ),
        (1, 1, 1)
    );
    let transfer = Transfer::default();
    db.worker(transfer.clone())?.restore(&candidate)?;
    assert!(!transfer.cancel());
    assert_eq!(db.profiles()?, [(3, "Alt".to_owned())]);
    assert!(db.locked(address)?);
    assert_eq!(std::fs::read(&file)?, original);
    Ok(())
}

#[test]
fn worker_backup_discards_partial_output_and_never_overwrites_a_late_file() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let db = Store::open(&dir.path().join("Lokal"))?;
    db.create(&Profile {
        name: "Test".into(),
        ..Default::default()
    })?;
    let output = dir.path().join("Büro 100%");
    std::fs::create_dir(&output)?;
    let file = output.join("Sicherung.sqlite3");
    let transfer = Transfer::default();
    let mut worker = db.worker(transfer.clone())?;
    let cancel = transfer.clone();
    worker.db.progress_handler(
        1,
        Some(move || {
            cancel.cancel();
            true
        }),
    )?;
    assert!(worker.backup(&file).is_err());
    assert!(transfer.cancelled());
    assert_eq!(std::fs::read_dir(&output)?.count(), 0);
    drop(worker);

    // Another program creates the target after the initial existence check.
    let mut worker = db.worker(Transfer::default())?;
    let mut target = Some(file.clone());
    worker.db.progress_handler(
        1,
        Some(move || {
            if let Some(path) = target.take() {
                let _ = std::fs::write(path, b"Vorhanden");
            }
            false
        }),
    )?;
    assert!(worker.backup(&file).is_err());
    assert_eq!(std::fs::read(&file)?, b"Vorhanden");
    assert_eq!(std::fs::read_dir(&output)?.count(), 1);
    drop(worker);

    let file = output.join("Neue Sicherung.sqlite3");
    let transfer = Transfer::default();
    let worker = db.worker(transfer.clone())?;
    std::thread::spawn(move || worker.backup(&file))
        .join()
        .unwrap()?;
    assert!(!transfer.cancel());
    assert_eq!(
        Candidate::open(&output.join("Neue Sicherung.sqlite3"))?
            .profiles
            .len(),
        1
    );
    assert_eq!(std::fs::read_dir(&output)?.count(), 2);
    Ok(())
}

#[test]
fn opening_a_worker_never_creates_or_migrates_a_workspace() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut db = Store::open(dir.path())?;
    db.db.pragma_update(None, "user_version", 1)?;
    let worker = db.worker(Transfer::default())?;
    let version: usize = worker
        .db
        .query_row("PRAGMA user_version", [], |row| row.get(0))?;
    assert_eq!(version, 1);
    assert!(!db.backups().exists());
    drop(worker);

    // Simulate a vanished database without moving a file held open by SQLite.
    let empty = tempfile::tempdir()?;
    db.dir = empty.path().into();
    assert!(db.worker(Transfer::default()).is_err());
    assert_eq!(std::fs::read_dir(empty.path())?.count(), 0);
    Ok(())
}

#[test]
fn cancel_during_profile_deletion_rolls_back_even_after_the_safety_copy() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let db = Store::open(dir.path())?;
    let id = db.create(&Profile {
        name: "Lokal".into(),
        ..Default::default()
    })?;
    db.save_entry(id, "key", &Entry::default())?;
    let transfer = Transfer::default();
    let mut worker = db.worker(transfer.clone())?;
    cancel_on_write(&mut worker, &transfer, "profiles")?;
    assert!(worker.delete(id).is_err());
    assert!(transfer.cancelled());
    drop(worker);
    assert_eq!(db.load(id)?.entries.len(), 1);
    assert_eq!(std::fs::read_dir(db.backups())?.count(), 1);
    Ok(())
}

impl Store {
    /// Observe actual SQLite authorization requests, including statements
    /// that might be hidden behind a store helper.
    pub(crate) fn watch_entry_reads(
        &mut self,
    ) -> Result<std::sync::Arc<std::sync::atomic::AtomicUsize>> {
        use rusqlite::hooks::{AuthAction, AuthContext, Authorization};
        use std::sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
        };
        let reads = Arc::new(AtomicUsize::new(0));
        let counter = reads.clone();
        self.db.authorizer(Some(move |ctx: AuthContext<'_>| {
            if matches!(
                ctx.action,
                AuthAction::Read {
                    table_name: "entries",
                    ..
                }
            ) {
                counter.fetch_add(1, Ordering::Relaxed);
            }
            Authorization::Allow
        }))?;
        Ok(reads)
    }
}

#[test]
fn export_cannot_replace_the_database_or_any_of_its_control_files() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let db = Store::open(dir.path())?;
    db.create(&Profile {
        name: "Beispiel".into(),
        ..Default::default()
    })?;
    let path = dir.path().join("workspace.sqlite3");
    let before = std::fs::read(&path)?;
    for name in [
        "workspace.lock",
        "workspace.sqlite3",
        "workspace.sqlite3-journal",
        "workspace.sqlite3-shm",
        "workspace.sqlite3-wal",
        "WORKSPACE.SQLITE3",
    ] {
        let target = dir.path().join(name);
        let mut publish = false;
        let result = crate::documents::write_when(&target, b"synthetic", || {
            publish = true;
            Ok(())
        });
        assert!(message(result).contains("Arbeitsbereich"), "{name}");
        assert!(!publish);
        assert!(db.backup(&target).is_err(), "{name}");
        assert_eq!(std::fs::read(&path)?, before);
    }
    let other = tempfile::tempdir()?;
    db.backup(&other.path().join("workspace.sqlite3"))?;
    let ordinary = dir.path().join("Bewerbungen.csv");
    crate::documents::write(&ordinary, b"week")?;
    crate::documents::write(&ordinary, b"month")?;
    assert_eq!(std::fs::read(&ordinary)?, b"month");
    assert_eq!(db.profiles()?[0].1, "Beispiel");
    assert!(Store::open(dir.path()).is_err());
    Ok(())
}

#[test]
fn a_different_legacy_web_result_at_the_same_url_keeps_its_own_notes() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let old = dir.path().join("old.db");
    legacy(
        &old,
        "UPDATE search_run_results SET title='Gärtner', review_notes='Gartenschau' WHERE source_name='web-search';",
    )?;
    let mut db = Store::open(&dir.path().join("import"))?;
    let (id, _) = db.import(&old, None)?;
    let w = db.load(id)?;
    let key = "https://job-boards.greenhouse.io/muster/jobs/1";
    assert!(!w.entries[key].notes.contains("Gartenschau"));
    let hint = w
        .entries
        .values()
        .find(|e| e.job.title == "Gärtner")
        .unwrap();
    assert_eq!(hint.job.source, "Websuche");
    assert_eq!(hint.notes, "Gartenschau");
    assert_eq!(w.group(key), [key]);
    Ok(())
}

#[test]
fn an_unreadable_saved_job_or_run_prevents_publication_and_deletion() -> Result<()> {
    for statement in [
        "INSERT INTO entries(profile,key,data) VALUES(?,'test','{')",
        "INSERT INTO runs(profile,data) VALUES(?,'{')",
    ] {
        let dir = tempfile::tempdir()?;
        let mut db = Store::open(dir.path())?;
        let id = db.create(&Profile {
            name: "Nord".into(),
            ..Default::default()
        })?;
        let good = db.create(&Profile {
            name: "Süd".into(),
            ..Default::default()
        })?;
        db.db.execute(statement, [id])?;
        let path = dir.path().join("Kopie.sqlite3");
        assert!(db.backup(&path).is_err());
        assert!(!path.exists());
        assert!(db.delete(good).is_err());
        assert_eq!(db.load(good)?.profile.name, "Süd");
        assert_eq!(std::fs::read_dir(db.backups())?.count(), 0);
    }
    Ok(())
}

#[test]
fn only_the_committed_change_pauses_selection_before_a_different_scheduled_profile() -> Result<()> {
    for restore in [true, false] {
        let dir = tempfile::tempdir()?;
        let db = Store::open(dir.path())?;
        db.create(&Profile {
            name: "Geplant".into(),
            schedule: Schedule {
                hours: 6,
                ..Default::default()
            },
            ..Default::default()
        })?;
        let path = dir.path().join("Auswahl.sqlite3");
        db.backup(&path)?;
        let backup = Candidate::open(&path)?;
        let id = db.create(&Profile {
            name: "Bisher".into(),
            ..Default::default()
        })?;
        db.remember_profile(id)?;
        let change = |worker: &mut Store| {
            if restore {
                worker.restore(&backup)
            } else {
                worker.delete(id)
            }
        };
        let transfer = Transfer::default();
        let mut worker = db.worker(transfer.clone())?;
        cancel_on_write(&mut worker, &transfer, "profiles")?;
        assert!(change(&mut worker).is_err() && transfer.cancelled());
        drop(worker);
        assert_eq!(db.profiles()?.len(), 2);
        assert_eq!(db.last_profile(&db.profiles()?), id);
        change(&mut db.worker(Transfer::default())?)?;
        assert_eq!(db.profiles()?.len(), 1);
        assert_eq!(db.last_profile(&db.profiles()?), 0);
    }
    Ok(())
}
