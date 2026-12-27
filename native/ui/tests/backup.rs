//! Backup and restoration with synthetic documents, in-memory credentials and no network calls.

use super::*;
use rusqlite::{Connection, OpenFlags, types::Value};
use std::{collections::BTreeMap, path::Path};

const DUMMY_ID: &str = "FiktiveAdzunaKennungNurFuerTests";
const DUMMY_KEY: &str = "FiktiverAdzunaSchluesselOhneZugang";
const DUMMY_TOKEN: &str = "FiktiverOpenAISchluesselOhneZugang";

#[test]
fn backup_keeps_original_files_and_excludes_both_session_keys() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = App::new(Store::open(dir.path())?, false)?;
    app.new_name = "Nur lokaler Test".into();
    app.create()?;
    app.token = DUMMY_TOKEN.into();
    app.finder
        .set_test_access(sources::adzuna::Key::new(DUMMY_ID, DUMMY_KEY)?);
    let original = documents::pdf("Lebenslauf", "Testprofil Z · Rust")?;
    let file = app.db.add_file(app.id, "Lebenslauf.pdf", &original)?;
    app.w.profile.cv = "Testprofil Z · Rust".into();
    app.w.profile.cv_file = Some(file.clone());
    app.w.profile.sources.push(Source::new("Adzuna", "de"));
    app.save_all()?;
    let backup = dir.path().join("Sicherung.sqlite3");
    app.create_backup(&backup)?;
    assert!(app.pending.is_some());
    finish(&mut app)?;
    assert_eq!(app.token, DUMMY_TOKEN);
    assert!(app.finder.access().is_some());
    let bytes = std::fs::read(&backup)?;
    assert!(bytes.starts_with(b"SQLite format 3\0"));
    for secret in [DUMMY_ID, DUMMY_KEY, DUMMY_TOKEN] {
        assert!(
            !bytes
                .windows(secret.len())
                .any(|part| part == secret.as_bytes())
        );
    }
    let db = Connection::open_with_flags(&backup, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let saved: Vec<u8> = db.query_row(
        "SELECT data FROM files WHERE profile=?1 AND id=?2 AND name=?3",
        rusqlite::params![app.id, file.id, file.name],
        |r| r.get(0),
    )?;
    assert_eq!(saved, original);
    Ok(())
}

type Records = BTreeMap<&'static str, Vec<Vec<Value>>>;

/// Compare complete database rows, including IDs, serialized content and every binary byte.
fn records(path: &Path) -> Result<Records> {
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let mut records = Records::new();
    for (name, sql) in [
        ("profiles", "SELECT * FROM profiles ORDER BY id"),
        ("entries", "SELECT * FROM entries ORDER BY profile, key"),
        ("runs", "SELECT * FROM runs ORDER BY id"),
        ("files", "SELECT * FROM files ORDER BY id"),
        ("attempts", "SELECT * FROM attempts ORDER BY target"),
    ] {
        let mut query = db.prepare(sql)?;
        let columns = query.column_count();
        let rows = query.query_map([], |row| {
            (0..columns)
                .map(|i| row.get(i))
                .collect::<rusqlite::Result<Vec<Value>>>()
        })?;
        records.insert(name, rows.collect::<rusqlite::Result<_>>()?);
    }
    Ok(records)
}

fn add_profile(app: &mut App, name: &str, address: &str) -> Result<()> {
    app.new_name = name.into();
    app.create()?;
    let id = app.id;
    let source = Source::new("Demo", "");
    let cv = format!("Beispiel {name}\nRust");
    let original = documents::pdf("Lebenslauf", &cv)?;
    let certificate = documents::pdf("Zeugnis", &format!("Projekt {name}"))?;
    let file = app.db.add_file(id, "Lebenslauf.pdf", &original)?;
    let paper = app.db.add_file(id, "Zeugnis.pdf", &certificate)?;
    let p = &mut app.w.profile;
    p.cv = cv;
    p.cv_file = Some(file);
    p.documents.push(paper.clone());
    p.confirmed.push("Rust".into());
    p.query = "Rust".into();
    p.sources.push(source.clone());
    let job = Job {
        id: name.into(),
        company: "Beispielbetrieb".into(),
        title: format!("Rust · {name}"),
        source: source.name.clone(),
        url: address.into(),
        ..Default::default()
    };
    let key = app.w.add(job, Some(source.clone())).unwrap();
    let entry = app.w.entries.get_mut(&key).unwrap();
    entry.documents.push(paper.id);
    entry.notes = format!("Notiz {name}");
    entry.mail_draft = Some(MailDraft {
        to: "team@example.invalid".into(),
        subject: format!("Stelle {name}"),
        body: "Nur ein Entwurf".into(),
    });
    details::keep_text(entry, "Lokale Testfassung", format!("Kopie {name}"));
    // Only the local lock and archive operation. No form is opened.
    app.db
        .reserve_form(id, &key, entry, address, Some(("Kopie.pdf", &original)))?;
    app.run = Some(Run {
        time: "15.12.2026 10:30".into(),
        query: "Rust".into(),
        logs: vec![format!("Demo {name}")],
        keys: vec![key.clone()],
        fresh: vec![key],
        ok: vec![source],
        ..Default::default()
    });
    app.save_all()
}

#[test]
fn empty_workspace_with_a_percent_path_restores_all_records_files_and_locks() -> Result<()> {
    let old = tempfile::tempdir()?;
    let original = old.path().join("Büro 100%");
    let addresses = [
        "https://example.invalid/job/1",
        "https://example.invalid/job/2",
    ];
    let mut app = App::new(Store::open(&original)?, false)?;
    add_profile(&mut app, "Profil A", addresses[0])?;
    add_profile(&mut app, "Profil B", addresses[1])?;
    let expected = records(&original.join("workspace.sqlite3"))?;
    for name in ["profiles", "entries", "runs", "attempts"] {
        assert_eq!(expected[name].len(), 2, "{name}");
    }
    assert_eq!(expected["files"].len(), 6);
    let fresh = tempfile::tempdir()?;
    let backup = fresh.path().join("Übertragung 100%.sqlite3");
    app.create_backup(&backup)?;
    assert!(app.pending.is_some());
    finish(&mut app)?;
    assert_eq!(records(&backup)?, expected);
    drop(app);
    drop(old);

    let new = fresh.path().join("Büro 100%");
    assert!(!new.exists());
    let mut restored = App::new(Store::open(&new)?, false)?;
    assert!(restored.db.profiles()?.is_empty());
    restored.check_backup(&backup)?;
    assert!(restored.pending.is_some());
    finish(&mut restored)?;
    restored.restore_backup()?;
    assert!(restored.pending.is_some());
    finish(&mut restored)?;
    assert_eq!(restored.profiles.len(), 2);
    for address in addresses {
        assert!(restored.db.locked(address)?);
    }
    drop(restored);
    assert_eq!(records(&new.join("workspace.sqlite3"))?, expected);
    let reopened = Store::open(&new)?;
    for (id, name) in reopened.profiles()? {
        let w = reopened.load(id)?;
        assert_eq!(w.profile.name, name);
        assert_eq!(w.entries.len(), 1);
        assert_eq!(w.runs.len(), 1);
        let entry = &w.entries[&w.runs[0].keys[0]];
        assert_eq!(entry.notes, format!("Notiz {name}"));
        let archived = entry.versions[0].file.as_ref().unwrap();
        assert_eq!(
            reopened.version_file(id, archived)?,
            reopened.file(w.profile.cv_file.unwrap().id)?
        );
    }
    Ok(())
}

#[test]
fn data_transfer_keeps_cancel_accessible_until_commit_and_blocks_edits_and_close() -> Result<()> {
    for committed in [false, true] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = shell::demo_app(dir.path())?;
        let id = app.id;
        let expected = records(&dir.path().join("workspace.sqlite3"))?;
        let (ready, waiting) = mpsc::channel();
        let (go, gate) = mpsc::channel();
        let path = dir.path().join("Test.sqlite3");
        let target = path.clone();
        let main = std::thread::current().id();
        app.run_transfer("Langer Vorgang …", move |db, token, _, _| {
            assert_ne!(std::thread::current().id(), main);
            if committed {
                db.backup(&target)?;
            }
            ready.send(())?;
            gate.recv_timeout(Duration::from_secs(8))?;
            if !committed {
                db.backup(&target)?;
            }
            assert!(!token.cancel());
            Ok(Box::new(|app| {
                app.status = "Gespeichert".into();
                Ok(())
            }))
        })?;
        assert!(app.pending.is_some() && app.task.firm);
        waiting.recv_timeout(Duration::from_secs(5))?;
        assert!(app.switch(0).is_err());
        assert!(!app.may_close());
        let size = shell::ZOOMED;
        let out = shell::output(&mut app, &ctx, size, vec![]);
        assert!(shell::find(&out, "Suchen").is_none());
        assert!(shell::find(&out, "Profil anlegen").is_none());
        let button = "Vorgang abbrechen";
        if committed {
            assert!(shell::find(&out, button).is_none());
        } else {
            assert!(!shell::find(&out, button).unwrap().is_disabled());
            shell::press_at(&mut app, &ctx, size, button);
            assert!(app.data.transfer.as_ref().unwrap().cancelled());
        }
        go.send(())?;
        finish(&mut app)?;
        assert_eq!(path.is_file(), committed);
        assert!(app.status.contains(if committed {
            "Gespeichert"
        } else {
            "abgebrochen"
        }));
        assert!(app.data.transfer.is_none() && !app.closing && app.may_close());
        assert_eq!(app.id, id);
        assert_eq!(app.w.entries.len(), 3);
        assert_eq!(records(&dir.path().join("workspace.sqlite3"))?, expected);
    }
    Ok(())
}

#[test]
fn losing_a_data_worker_reloads_the_saved_profile_without_writing_the_placeholder() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, _) = shell::demo_app(dir.path())?;
    let expected = records(&dir.path().join("workspace.sqlite3"))?;
    let id = app.id;
    let (tx, rx) = mpsc::channel();
    app.w = Workspace::default();
    app.data.transfer = Some(Default::default());
    app.pending = Some(rx);
    drop(tx);
    assert!(app.receive().is_err());
    assert_eq!(app.id, id);
    assert_eq!(app.w.entries.len(), 3);
    assert!(app.data.transfer.is_none() && app.may_close());
    assert_eq!(records(&dir.path().join("workspace.sqlite3"))?, expected);
    Ok(())
}

#[test]
fn profile_deletion_uses_a_worker_and_restores_its_original_safety_copy() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = shell::demo_app(dir.path())?;
    let expected = records(&dir.path().join("workspace.sqlite3"))?;
    app.open_page(Page::Settings);
    let size = egui::vec2(1180., 4000.);
    shell::press_at(
        &mut app,
        &ctx,
        size,
        "Profil „Test“ samt Stellen und Lebenslauf löschen",
    );
    shell::press_at(&mut app, &ctx, size, "Endgültig löschen");
    assert!(app.pending.is_some() && app.data.transfer.is_some());
    finish(&mut app)?;
    assert_eq!(app.id, 0);
    assert!(app.profiles.is_empty() && app.w.entries.is_empty());
    let saved = std::fs::read_dir(app.db.backups())?.next().unwrap()?.path();
    assert_eq!(records(&saved)?, expected);
    app.check_backup(&saved)?;
    finish(&mut app)?;
    app.restore_backup()?;
    finish(&mut app)?;
    assert_eq!(app.w.entries.len(), 3);
    assert_eq!(records(&dir.path().join("workspace.sqlite3"))?, expected);
    Ok(())
}
