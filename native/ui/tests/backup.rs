//! Backup and restoration with synthetic documents, in-memory credentials and no network calls.

use super::*;
use rusqlite::{Connection, OpenFlags, types::Value};
use std::{collections::BTreeMap, path::Path};

const DUMMY_ID: &str = "FiktiveAdzunaKennungNurFuerTests";
const DUMMY_KEY: &str = "FiktiverAdzunaSchluesselOhneZugang";
const DUMMY_TOKEN: &str = "FiktiverOpenAISchluesselOhneZugang";

#[test]
fn comparison_keeps_unreadable_local_profile_visible_without_exposing_its_contents() -> Result<()> {
    let dir = tempfile::tempdir()?;
    damaged_active_profile(dir.path(), true)?;
    let mut app = App::new(Store::open(dir.path())?, false)?;
    app.check_backup(&dir.path().join("vorher.sqlite3"))?;
    finish(&mut app)?;
    let ctx = egui::Context::default();
    style(&ctx);
    let view = frame(&mut app, &ctx, vec![]);
    for label in [
        "Süd: 0 Stellen, 0 Suchläufe, Profil nicht lesbar",
        "Süd: 0 Stellen, 0 Suchläufe, ohne Lebenslauf",
    ] {
        assert!(view.iter().any(|(s, _)| s.starts_with(label)), "{label}");
    }
    assert!(view.iter().all(|(s, _)| !s.contains("FiktivePrivatnotiz")));
    assert!(app.choosing_profile());
    click(
        &mut app,
        &ctx,
        "Aktuelle Daten durch diese Sicherung ersetzen",
    );
    let out = shell::screen(&mut app, &ctx);
    assert!(
        !shell::find(&out, "Jetzt wiederherstellen")
            .unwrap()
            .is_disabled()
    );
    Ok(())
}

#[test]
fn settings_explain_scope_and_privacy_before_export_and_fit_at_double_zoom() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = shell::demo_app(dir.path())?;
    app.open_page(Page::Settings);
    app.token = DUMMY_TOKEN.into();
    let view = frame_of(4000., &mut app, &ctx, vec![]);
    let y = |needle: &str| {
        view.iter()
            .find(|(text, _)| text.contains(needle))
            .unwrap_or_else(|| panic!("missing {needle}"))
            .1
            .y
    };
    let backup = y("Sicherung aller Profile erstellen");
    for label in [
        "alle Profile mit Stellen",
        "API-Schlüssel und unfertige Eingaben",
        "Die Datei ist unverschlüsselt",
        "alle lokalen Profile ersetzt",
    ] {
        assert!(y(label) < backup, "{label}");
    }
    assert!(y("Notizen und Bewerbungsstatus") < y("Stellen als CSV exportieren"));
    assert!(y("auch das gelöschte Profil") < y("Profil „Test“ samt Stellen"));
    assert!(
        view.iter()
            .any(|(s, _)| s.contains(&dir.path().join("workspace.sqlite3").display().to_string()))
    );
    assert!(
        view.iter()
            .any(|(s, _)| s.contains(&app.db.backups().display().to_string()))
    );
    for width in [425., 850., 1180.] {
        let size = egui::vec2(width, 4000.);
        shell::output(&mut app, &ctx, size, vec![]);
        let out = shell::output(&mut app, &ctx, size, vec![]);
        shell::assert_nothing_cut(&out, "Einstellungen");
        assert!(shell::unnamed(&out).is_empty());
        assert!(
            out.shapes.iter().all(
                |s| !matches!(&s.shape, Shape::Text(t) if t.galley.text().contains(DUMMY_TOKEN))
            )
        );
        let update = out.platform_output.accesskit_update.as_ref().unwrap();
        assert!(
            update
                .nodes
                .iter()
                .all(|(_, n)| !n.value().unwrap_or_default().contains(DUMMY_TOKEN))
        );
    }
    Ok(())
}

#[test]
fn editing_connection_inputs_dismisses_only_the_old_test_result() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = shell::demo_app(dir.path())?;
    app.open_page(Page::Settings);
    let size = egui::vec2(1180., 4000.);
    for field in ["Modell", "API-Schlüssel", "Lokale Basis-URL"] {
        app.probe_result = "Test mit vorherigen Einstellungen".into();
        app.status.clone_from(&app.probe_result);
        app.error = "Andere Meldung".into();
        shell::press_at(&mut app, &ctx, size, field);
        shell::output(&mut app, &ctx, size, vec![Input::Text("x".into())]);
        assert!(
            app.probe_result.is_empty() && app.status.is_empty(),
            "{field}"
        );
        assert_eq!(app.error, "Andere Meldung");
    }
    assert_eq!(app.token, "x");
    assert_eq!(app.local_url, "x");
    app.probe_result = "Verbindungstest fehlgeschlagen".into();
    app.error.clone_from(&app.probe_result);
    shell::press_at(&mut app, &ctx, size, "Schlüssel entfernen");
    assert!(app.error.is_empty() && app.probe_result.is_empty() && app.token.is_empty());
    Ok(())
}

#[test]
fn recovery_compares_saved_profiles_and_requires_review_after_a_local_change() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = App::new(Store::open(dir.path())?, false)?;
    add_profile(&mut app, "Nord", "https://example.invalid/1")?;
    let backup = dir.path().join("Nord.sqlite3");
    app.db.backup(&backup)?;
    add_profile(&mut app, "Süd", "https://example.invalid/2")?;
    app.open_page(Page::Settings);
    app.check_backup(&backup)?;
    finish(&mut app)?;
    let ctx = egui::Context::default();
    style(&ctx);
    let view = frame(&mut app, &ctx, vec![]);
    for label in [
        "Auf diesem Rechner",
        "2 Profile, 2 Versandsperren",
        "Geprüfte Sicherung",
        "1 Profil, 1 Versandsperre",
        "Süd: 1 Stelle, 1 Suchlauf, mit Lebenslauf, 3 Dateien",
    ] {
        assert!(view.iter().any(|(s, _)| s == label), "{label} in {view:?}");
    }
    assert_eq!(
        view.iter()
            .filter(|(s, _)| s.starts_with("Nord: 1 Stelle"))
            .count(),
        2
    );
    let narrow = egui::vec2(425., 2500.);
    shell::output(&mut app, &ctx, narrow, vec![]);
    shell::assert_nothing_cut(&shell::output(&mut app, &ctx, narrow, vec![]), "Vergleich");
    shell::screen(&mut app, &ctx);
    click(
        &mut app,
        &ctx,
        "Aktuelle Daten durch diese Sicherung ersetzen",
    );
    app.db.add_file(app.id, "Zusatz.pdf", b"Zusatz")?;
    click(&mut app, &ctx, "Jetzt wiederherstellen");
    finish(&mut app)?;
    assert!(app.status.contains("erneut prüfen"));
    assert_eq!(app.db.profiles()?.len(), 2);
    assert!(!app.db.backups().exists());
    let out = shell::screen(&mut app, &ctx);
    assert!(
        shell::find(&out, "Jetzt wiederherstellen")
            .unwrap()
            .is_disabled()
    );
    assert!(
        frame(&mut app, &ctx, vec![])
            .iter()
            .any(|(s, _)| s.contains("Süd: 1 Stelle, 1 Suchlauf, mit Lebenslauf, 4 Dateien"))
    );
    click(
        &mut app,
        &ctx,
        "Aktuelle Daten durch diese Sicherung ersetzen",
    );
    click(&mut app, &ctx, "Jetzt wiederherstellen");
    finish(&mut app)?;
    assert_eq!(app.db.profiles()?.len(), 1);
    assert!(app.db.locked("https://example.invalid/2")?);
    Ok(())
}

#[test]
fn cancelling_an_empty_backup_keeps_the_existing_csv_preview() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = App::new(Store::open(dir.path())?, false)?;
    let backup = dir.path().join("Leer.sqlite3");
    app.db.backup(&backup)?;
    app.new_name = "Nur hier".into();
    app.create()?;
    let csv = dir.path().join("Stellen.csv");
    std::fs::write(&csv, "Titel;Firma\nBeispiel;Test")?;
    app.read_table(&csv)?;
    finish(&mut app)?;
    app.open_page(Page::Settings);
    app.check_backup(&backup)?;
    finish(&mut app)?;
    let ctx = egui::Context::default();
    style(&ctx);
    let view = frame(&mut app, &ctx, vec![]);
    assert!(
        view.iter()
            .any(|(s, _)| s.contains("Danach ist die Profilliste leer"))
    );
    assert!(
        view.iter()
            .any(|(s, _)| s.contains("Vorschauen aller Profile gehen verloren"))
    );
    click(&mut app, &ctx, "Wiederherstellung abbrechen");
    assert!(app.data.table.is_some());
    assert_eq!(app.w.profile.name, "Nur hier");
    assert!(shell::find(&shell::screen(&mut app, &ctx), "Zeilen übernehmen").is_some());
    Ok(())
}

fn damaged_active_profile(dir: &Path, another: bool) -> Result<i64> {
    let db = Store::open(dir)?;
    let mut profile = Profile {
        name: "Nord".into(),
        query: "Rust".into(),
        sources: vec![Source::new("Demo", "")],
        schedule: Schedule {
            hours: 6,
            last: 1,
            min_score: 0,
        },
        ..Default::default()
    };
    if another {
        db.create(&profile)?;
    }
    profile.name = "Süd".into();
    let id = db.create(&profile)?;
    db.remember_profile(id)?;
    db.backup(&dir.join("vorher.sqlite3"))?;
    drop(db);
    let db = Connection::open(dir.join("workspace.sqlite3"))?;
    db.execute(
        "UPDATE profiles SET data=? WHERE id=?",
        rusqlite::params![
            r#"{"name":"Süd","schedule":{"hours":"FiktivePrivatnotiz"}}"#,
            id
        ],
    )?;
    Ok(id)
}

#[test]
fn unreadable_active_profile_waits_for_explicit_choice_without_saving_or_searching() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let damaged = damaged_active_profile(dir.path(), true)?;
    let workspace = dir.path().join("workspace.sqlite3");
    let original = records(&workspace)?;
    let mut app = App::new(Store::open(dir.path())?, false)?;
    assert!(app.choosing_profile());
    assert!(app.error.contains("nicht lesbar"));
    assert!(!app.error.contains("FiktivePrivatnotiz") && !app.error.contains("Süd"));
    let ctx = egui::Context::default();
    style(&ctx);
    let screen = shell::screen(&mut app, &ctx);
    assert!(shell::find(&screen, "Sicherung wiederherstellen").is_some());
    for label in [
        "Suchen",
        "Profil anlegen",
        "Alte Datenbank importieren",
        "Profil löschen",
    ] {
        assert!(shell::find(&screen, label).is_none());
    }
    let size = egui::vec2(1180., 800.);
    shell::press_at(&mut app, &ctx, size, "Profil öffnen · Süd");
    assert!(app.error.contains("Dieses Profil"));
    assert!(!app.error.contains("FiktivePrivatnotiz") && !app.error.contains("Süd"));
    assert!(app.choosing_profile() && !app.busy() && app.live.is_none());
    assert_eq!(app.db.last_profile(&app.profiles), damaged);
    app.save_all()?;
    assert!(app.may_close());
    assert_eq!(records(&workspace)?, original);

    shell::press_at(&mut app, &ctx, size, "Profil öffnen · Nord");
    assert!(app.error.is_empty() && app.id != 0 && app.id != damaged);
    assert_eq!(app.w.profile.name, "Nord");
    app.scheduled()?;
    assert!(app.live.is_some());
    finish(&mut app)?;
    assert!(app.w.runs[0].scheduled);
    let active = app.id;
    let error = app.switch(damaged).unwrap_err().to_string();
    assert!(!error.contains("FiktivePrivatnotiz"));
    assert_eq!(app.id, active);
    assert_eq!(records(&workspace)?["profiles"][1], original["profiles"][1]);
    drop(app);
    assert_eq!(App::new(Store::open(dir.path())?, false)?.id, active);
    Ok(())
}

#[test]
fn unreadable_entries_and_runs_never_publish_a_partial_profile() -> Result<()> {
    for sql in [
        "INSERT INTO entries(profile,key,data) VALUES(?,'test','{')",
        "INSERT INTO runs(profile,data) VALUES(?,'{')",
    ] {
        let dir = tempfile::tempdir()?;
        let db = Store::open(dir.path())?;
        let id = db.create(&Profile {
            name: "Test".into(),
            query: "FiktivePrivatnotiz".into(),
            ..Default::default()
        })?;
        db.remember_profile(id)?;
        db.save_entry(id, "a", &Entry::default())?;
        let path = dir.path().join("workspace.sqlite3");
        Connection::open(&path)?.execute(sql, [id])?;
        let before = records(&path)?;
        let mut app = App::new(db, false)?;
        assert!(app.choosing_profile());
        assert!(
            app.w.profile.query.is_empty() && app.w.entries.is_empty() && app.w.runs.is_empty()
        );
        assert!(!app.error.contains("FiktivePrivatnotiz"));
        assert!(app.may_close());
        assert_eq!(records(&path)?, before);
    }
    Ok(())
}

#[test]
fn recovery_keeps_the_damaged_copy_and_pauses_restored_schedules_across_restart() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let id = damaged_active_profile(dir.path(), false)?;
    let workspace = dir.path().join("workspace.sqlite3");
    let damaged = records(&workspace)?;
    let backup = dir.path().join("vorher.sqlite3");
    let mut app = App::new(Store::open(dir.path())?, false)?;
    let ctx = egui::Context::default();
    style(&ctx);
    app.check_backup(&workspace)?;
    let error = finish(&mut app).unwrap_err().to_string();
    assert!(!error.contains("Süd") && !error.contains("FiktivePrivatnotiz"));
    assert!(app.choosing_profile());
    app.check_backup(&backup)?;
    finish(&mut app)?;
    let screen = shell::screen(&mut app, &ctx);
    assert!(
        shell::find(&screen, "Jetzt wiederherstellen")
            .unwrap()
            .is_disabled()
    );
    assert!(shell::find(&screen, "Profil öffnen · Süd").is_none());
    assert_eq!(records(&workspace)?, damaged);
    click(
        &mut app,
        &ctx,
        "Aktuelle Daten durch diese Sicherung ersetzen",
    );
    click(&mut app, &ctx, "Jetzt wiederherstellen");
    assert!(app.pending.is_some());
    finish(&mut app)?;
    assert!(app.choosing_profile());
    shell::screen(&mut app, &ctx);
    assert!(app.live.is_none() && !app.busy());
    let saved = std::fs::read_dir(app.db.backups())?.next().unwrap()?.path();
    assert_eq!(records(&saved)?, damaged);
    assert_eq!(records(&workspace)?, records(&backup)?);
    drop(app);
    let mut app = App::new(Store::open(dir.path())?, false)?;
    shell::screen(&mut app, &ctx);
    assert!(app.choosing_profile() && !app.busy() && app.live.is_none());
    assert_eq!(records(&workspace)?, records(&backup)?);
    click(&mut app, &ctx, "Profil öffnen · Süd");
    assert_eq!(app.id, id);
    app.scheduled()?;
    assert!(app.live.is_some());
    finish(&mut app)?;
    assert!(app.w.runs[0].scheduled);
    Ok(())
}

pub(super) fn scheduled_backup(path: &Path, other_first: bool) -> Result<()> {
    let dir = tempfile::tempdir()?;
    let db = Store::open(dir.path())?;
    if other_first {
        db.create(&Profile {
            name: "Manuell".into(),
            ..Default::default()
        })?;
    }
    db.create(&Profile {
        name: "Geplant".into(),
        query: "Rust".into(),
        sources: vec![Source::new("Demo", "")],
        schedule: Schedule {
            hours: 6,
            last: 1,
            min_score: 0,
        },
        ..Default::default()
    })?;
    db.backup(path)
}

#[test]
fn restoring_a_due_schedule_waits_for_a_profile_even_after_restart() -> Result<()> {
    for empty in [true, false] {
        let dir = tempfile::tempdir()?;
        let backup = dir.path().join("Geplant.sqlite3");
        scheduled_backup(&backup, false)?;
        let mut app = App::new(Store::open(dir.path())?, false)?;
        if !empty {
            app.new_name = "Bisher".into();
            app.create()?;
        }
        app.check_backup(&backup)?;
        finish(&mut app)?;
        app.restore_backup()?;
        finish(&mut app)?;
        let ctx = egui::Context::default();
        style(&ctx);
        shell::screen(&mut app, &ctx);
        assert!(app.choosing_profile() && !app.busy() && app.live.is_none());
        assert!(app.may_close());
        drop(app);
        let mut app = App::new(Store::open(dir.path())?, false)?;
        shell::screen(&mut app, &ctx);
        assert!(app.choosing_profile() && !app.busy() && app.live.is_none());
        assert_eq!(
            records(&dir.path().join("workspace.sqlite3"))?,
            records(&backup)?
        );
        click(&mut app, &ctx, "Profil öffnen · Geplant");
        assert_eq!(app.w.profile.schedule.hours, 6);
        app.scheduled()?;
        finish(&mut app)?;
        assert_eq!(app.w.runs.len(), 1);
        assert!(app.w.runs[0].scheduled);
    }
    Ok(())
}

#[test]
fn restore_comparison_warns_about_a_schedule_in_a_later_profile() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let backup = dir.path().join("Geplant.sqlite3");
    scheduled_backup(&backup, true)?;
    let mut app = App::new(Store::open(dir.path())?, false)?;
    app.page = Page::Settings;
    app.check_backup(&backup)?;
    finish(&mut app)?;
    let ctx = egui::Context::default();
    style(&ctx);
    let view = frame_of(1600., &mut app, &ctx, vec![]);
    let row = |name: &str| &view.iter().find(|(s, _)| s.starts_with(name)).unwrap().0;
    assert!(row("Geplant:").contains("geplante Suche aktiv"));
    assert!(!row("Manuell:").contains("geplante Suche aktiv"));
    let y = |part: &str| view.iter().find(|(s, _)| s.contains(part)).unwrap().1.y;
    assert!(y("sofort online starten") < y("Aktuelle Daten durch diese Sicherung ersetzen"));
    app.restore_backup()?;
    finish(&mut app)?;
    assert!(app.choosing_profile());
    click(&mut app, &ctx, "Profil öffnen · Manuell");
    shell::screen(&mut app, &ctx);
    assert_eq!(app.w.profile.name, "Manuell");
    assert!(app.live.is_none() && !app.busy());
    Ok(())
}

#[test]
fn lost_restore_result_respects_the_saved_pause_even_when_profile_ids_match() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let backup = dir.path().join("Geplant.sqlite3");
    scheduled_backup(&backup, false)?;
    let mut app = App::new(Store::open(dir.path())?, false)?;
    app.new_name = "Bisher".into();
    app.create()?;
    app.db.remember_profile(0)?;
    app.db.restore(&crate::store::Candidate::open(&backup)?)?;
    assert_eq!(app.db.profiles()?[0].0, app.id);
    app.recover_transfer();
    assert!(app.choosing_profile());
    assert_eq!(app.db.last_profile(&app.profiles), 0);
    Ok(())
}

#[test]
fn recovery_requires_a_persistent_pause_before_replacing_profiles() -> Result<()> {
    let dir = tempfile::tempdir()?;
    damaged_active_profile(dir.path(), false)?;
    let workspace = dir.path().join("workspace.sqlite3");
    let damaged = records(&workspace)?;
    let mut app = App::new(Store::open(dir.path())?, false)?;
    app.check_backup(&dir.path().join("vorher.sqlite3"))?;
    finish(&mut app)?;
    // Saving a choice must fail even when the test user has elevated rights.
    std::fs::create_dir(
        dir.path()
            .join(format!("last-profile.{}.tmp", std::process::id())),
    )?;
    app.restore_backup()?;
    assert!(
        finish(&mut app)
            .unwrap_err()
            .to_string()
            .contains("Schreibrechte")
    );
    assert!(app.choosing_profile());
    assert_eq!(records(&workspace)?, damaged);
    Ok(())
}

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
        app.run_transfer(
            "Langer Vorgang …",
            data::Anchor::Backup,
            move |db, token, _, _| {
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
            },
        )?;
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

/// The CV kept to speed up typing must go together with its profile.
#[test]
fn an_unreadable_workspace_after_a_replacement_leaves_no_earlier_cv_behind() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = shell::demo_app(dir.path())?;
    app.w.profile.cv = "Ich arbeite mit Rust.".into();
    app.persist_profile()?;
    click(&mut app, &ctx, "Rust Developer");
    shell::screen(&mut app, &ctx);
    assert!(app.apply.facts.is_some());
    rusqlite::Connection::open(dir.path().join("workspace.sqlite3"))?
        .execute_batch("DROP TABLE profiles")?;
    app.recover_transfer();
    assert!(app.profiles.is_empty());
    assert!(app.apply.facts.is_none() && app.cv_skills.is_none());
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

#[test]
fn editing_only_a_note_requires_a_new_restore_confirmation() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = shell::demo_app(dir.path())?;
    let backup = dir.path().join("Alt.sqlite3");
    app.db.backup(&backup)?;
    app.open_page(Page::Settings);
    app.check_backup(&backup)?;
    finish(&mut app)?;
    let confirm = "Aktuelle Daten durch diese Sicherung ersetzen";
    let restore = "Jetzt wiederherstellen";
    click(&mut app, &ctx, confirm);
    let key = app.w.entries.keys().next().unwrap().clone();
    app.w.entries.get_mut(&key).unwrap().notes = "Neue Rückfrage".into();
    app.save(&key)?;
    click(&mut app, &ctx, restore);
    finish(&mut app)?;
    assert_eq!(app.db.load(app.id)?.entries[&key].notes, "Neue Rückfrage");
    assert!(!app.db.backups().exists());
    assert!(app.status.contains("erneut prüfen"));
    assert!(
        shell::find(&shell::screen(&mut app, &ctx), restore)
            .unwrap()
            .is_disabled()
    );
    click(&mut app, &ctx, confirm);
    app.open_page(Page::Search);
    app.open_page(Page::Settings);
    assert!(
        shell::find(&shell::screen(&mut app, &ctx), restore)
            .unwrap()
            .is_disabled()
    );
    click(&mut app, &ctx, confirm);
    click(&mut app, &ctx, restore);
    finish(&mut app)?;
    assert!(app.db.load(app.id)?.entries[&key].notes.is_empty());
    assert!(app.db.backups().exists());
    Ok(())
}

#[test]
fn deleting_the_open_profile_never_runs_another_profiles_scheduled_search() -> Result<()> {
    for due in [true, false] {
        let dir = tempfile::tempdir()?;
        let db = Store::open(dir.path())?;
        let planned = db.create(&Profile {
            name: "Geplant".into(),
            query: "Rust".into(),
            sources: vec![Source::new("Demo", "")],
            schedule: Schedule {
                hours: 6,
                min_score: 40,
                last: if due {
                    1
                } else {
                    chrono::Utc::now().timestamp()
                },
            },
            ..Default::default()
        })?;
        let current = db.create(&Profile {
            name: "Manuell".into(),
            ..Default::default()
        })?;
        db.remember_profile(current)?;
        let mut app = App::new(db, false)?;
        let ctx = egui::Context::default();
        style(&ctx);
        assert_eq!(app.id, current);
        app.delete_profile()?;
        finish(&mut app)?;
        let first = frame(&mut app, &ctx, vec![]);
        assert!(
            app.live.is_none() && app.run.is_none(),
            "Ungewollter Suchlauf"
        );
        assert!(
            app.choosing_profile()
                && first
                    .iter()
                    .any(|(s, _)| s.contains("sofort online starten"))
        );
        assert_eq!(app.db.last_profile(&app.profiles), 0);
        assert_eq!(app.profiles, [(planned, "Geplant".into())]);
        drop(app);
        let mut app = App::new(Store::open(dir.path())?, false)?;
        assert!(app.choosing_profile());
        assert!(app.db.load(planned)?.runs.is_empty());
        click(&mut app, &ctx, "Profil öffnen · Geplant");
        assert_eq!(app.id, planned);
        frame(&mut app, &ctx, vec![]);
        finish(&mut app)?;
        assert_eq!(app.w.runs.len(), usize::from(due));
        assert_eq!(app.w.profile.schedule.min_score, 40);
    }
    Ok(())
}

#[test]
fn deleting_a_profile_requires_a_durable_pause_when_another_search_is_scheduled() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let db = Store::open(dir.path())?;
    db.create(&Profile {
        name: "Geplant".into(),
        schedule: Schedule {
            hours: 12,
            ..Default::default()
        },
        ..Default::default()
    })?;
    let current = db.create(&Profile {
        name: "Mein Profil".into(),
        ..Default::default()
    })?;
    db.remember_profile(current)?;
    let mut app = App::new(db, false)?;
    std::fs::create_dir(
        dir.path()
            .join(format!("last-profile.{}.tmp", std::process::id())),
    )?;
    app.delete_profile()?;
    assert!(finish(&mut app).is_err());
    assert_eq!(app.id, current);
    assert_eq!(app.db.profiles()?.len(), 2);
    assert_eq!(app.db.load(current)?.profile.name, "Mein Profil");
    assert_eq!(app.db.last_profile(&app.profiles), current);
    Ok(())
}

#[test]
fn the_backup_notice_includes_unfinished_drafts_but_excludes_import_previews() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = shell::demo_app(dir.path())?;
    let key = app.w.entries.keys().next().unwrap().clone();
    let entry = app.w.entries.get_mut(&key).unwrap();
    entry.draft = "Beginn eines Entwurfs".into();
    entry.letter = "Sehr geehrte".into();
    entry.mail_draft = Some(MailDraft {
        body: "Hiermit bewerbe".into(),
        ..Default::default()
    });
    app.save(&key)?;
    let table = dir.path().join("Import.csv");
    std::fs::write(&table, "Titel;Firma\nUnbestätigteVorschau;Test")?;
    app.read_table(&table)?;
    finish(&mut app)?;
    app.open_page(Page::Settings);
    let view = frame_of(4000., &mut app, &ctx, vec![]);
    assert!(app.data.table.is_some());
    let button = view
        .iter()
        .find(|(s, _)| s == "Sicherung aller Profile erstellen")
        .unwrap()
        .1
        .y;
    let backup = dir.path().join("Kopie.sqlite3");
    app.create_backup(&backup)?;
    finish(&mut app)?;
    let saved = std::fs::read(&backup)?;
    for item in [
        "Beginn eines Entwurfs",
        "Sehr geehrte",
        "Hiermit bewerbe",
        "UnbestätigteVorschau",
    ] {
        assert_eq!(
            saved
                .windows(item.len())
                .any(|part| part == item.as_bytes()),
            item != "UnbestätigteVorschau",
            "{item}"
        );
    }
    for text in ["Entwürfen", "unfertige Eingaben beim Import"] {
        assert!(
            view.iter()
                .any(|(s, pos)| s.contains(text) && pos.y < button),
            "{text}"
        );
    }
    Ok(())
}

#[test]
fn an_unreadable_neighbour_blocks_an_unusable_backup_of_the_selected_profile() -> Result<()> {
    protect_readable_profile(false)
}

#[test]
fn deleting_requires_a_readable_copy_of_every_profile() -> Result<()> {
    protect_readable_profile(true)
}

fn protect_readable_profile(delete: bool) -> Result<()> {
    let dir = tempfile::tempdir()?;
    damaged_active_profile(dir.path(), true)?;
    let mut app = App::new(Store::open(dir.path())?, false)?;
    let id = app.profiles.iter().find(|p| p.1 == "Nord").unwrap().0;
    app.switch(id)?;
    let selected = dir.path().join("Auswahl.sqlite3");
    if delete {
        app.delete_profile()?;
    } else {
        app.create_backup(&selected)?;
    }
    let error = finish(&mut app)
        .expect_err("Eine unlesbare Sicherung darf nicht genügen")
        .to_string();
    assert!(error.contains("nicht lesbar"), "{error}");
    assert!(!error.contains("FiktivePrivatnotiz"));
    assert!(!selected.exists());
    assert_eq!(app.db.load(id)?.profile.name, "Nord");
    assert_eq!(app.db.profiles()?.len(), 2);
    // Keep the unmodified original for technical recovery, including
    // unreadable records. Never rely on it for intentional deletion.
    app.check_backup(&dir.path().join("vorher.sqlite3"))?;
    finish(&mut app)?;
    app.restore_backup()?;
    finish(&mut app)?;
    assert_eq!(app.db.profiles()?.len(), 2);
    assert!(app.choosing_profile());
    Ok(())
}

#[test]
fn a_failed_safety_copy_keeps_the_current_profile_when_other_searches_are_scheduled() -> Result<()>
{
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
        let saved = dir.path().join("Quelle.sqlite3");
        db.backup(&saved)?;
        let current = db.create(&Profile {
            name: "Meine Auswahl".into(),
            ..Default::default()
        })?;
        db.remember_profile(current)?;
        std::fs::write(db.backups(), "Kein Verzeichnis")?;
        let mut app = App::new(db, false)?;
        if restore {
            app.check_backup(&saved)?;
            finish(&mut app)?;
            app.restore_backup()?;
        } else {
            app.delete_profile()?;
        }
        assert!(finish(&mut app).is_err());
        assert_eq!(app.db.profiles()?.len(), 2);
        drop(app);
        let reopened = App::new(Store::open(dir.path())?, false)?;
        assert_eq!(reopened.id, current);
        assert!(reopened.live.is_none());
    }
    Ok(())
}

#[test]
fn restore_uses_the_reviewed_copy_even_when_the_selected_file_changes() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = App::new(Store::open(dir.path())?, false)?;
    let source = dir.path().join("Auswahl.sqlite3");
    app.new_name = "Aus Vorschau".into();
    app.create()?;
    app.db.backup(&source)?;
    app.new_name = "Bisher".into();
    app.create()?;
    app.open_page(Page::Settings);
    app.check_backup(&source)?;
    finish(&mut app)?;
    app.manual.title = "Angefangene Stelle".into();
    // Replace the source after the comparison, without touching the working copy.
    std::fs::rename(&source, dir.path().join("Alt.sqlite3"))?;
    app.db.backup(&source)?;
    let ctx = egui::Context::default();
    style(&ctx);
    let view = frame_of(4000., &mut app, &ctx, vec![]);
    click(
        &mut app,
        &ctx,
        "Aktuelle Daten durch diese Sicherung ersetzen",
    );
    click(&mut app, &ctx, "Jetzt wiederherstellen");
    finish(&mut app)?;
    let profiles = app.db.profiles()?;
    assert_eq!(profiles.len(), 1);
    assert_eq!(profiles[0].1, "Aus Vorschau");
    assert!(
        view.iter()
            .any(|(s, _)| s.contains("Noch nicht übernommene Stellen, Links und Vorschauen"))
    );
    assert!(
        view.iter()
            .any(|(s, _)| s.contains("geprüfte Kopie aus der Vorschau")
                && s.contains("erneut auswählen"))
    );
    Ok(())
}
