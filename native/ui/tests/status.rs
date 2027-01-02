//! User-visible messages, recovery after failed writes and keeping input focus.

use super::shell::{demo_app, find, output, press_at};
use super::*;
use crate::ui::apply::Export;

const TALL: egui::Vec2 = egui::vec2(1180., 4000.);

#[test]
fn csv_file_failures_explain_recovery_and_a_successful_retry_clears_the_error() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    app.open_page(Page::Settings);
    assert!(
        find(
            &output(&mut app, &ctx, TALL, vec![]),
            "Bewerbungen, Merkliste und „In Arbeit“ als CSV exportieren"
        )
        .is_some()
    );
    let missing = dir.path().join("fehlt").join("Tabelle.csv");
    let file = dir.path().join("Tabelle.csv");
    app.export_csv(&missing, true)?;
    assert!(app.pending.is_some());
    app.error = finish(&mut app).unwrap_err().to_string();
    assert!(app.error.contains("anderen Ordner"));
    app.export_csv(&file, true)?;
    assert!(app.pending.is_some());
    finish(&mut app)?;
    assert!(app.error.is_empty() && app.status.starts_with("CSV exportiert"));
    assert!(std::fs::read_to_string(&file)?.contains("Rust Developer"));
    app.profile_unsaved = true;
    app.error = "Profil konnte nicht gespeichert werden".into();
    app.export_csv(&dir.path().join("Andere.csv"), true)?;
    assert!(app.pending.is_some());
    finish(&mut app)?;
    assert_eq!(app.error, "Profil konnte nicht gespeichert werden");
    app.persist_profile()?;
    app.error = app
        .read_table(&missing)
        .and_then(|_| finish(&mut app))
        .unwrap_err()
        .to_string();
    assert!(app.error.contains("CSV") && app.error.contains("andere Datei wählen"));
    assert!(!app.error.contains("os error"));
    app.read_table(&file)?;
    finish(&mut app)?;
    assert!(app.error.is_empty());
    assert!(
        frame_of(TALL.y, &mut app, &ctx, vec![])
            .iter()
            .any(|(s, _)| s.starts_with("Tabelle gelesen"))
    );
    Ok(())
}

#[test]
fn successful_document_export_replaces_the_error_of_the_failed_write() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    click(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    let job = app.w.entries.get_mut(&key).unwrap();
    job.letter = "Mit freundlichen Grüßen".into();
    job.draft = "Beispiel".into();
    press_at(&mut app, &ctx, TALL, "Ich habe die Unterlagen");
    for (name, saved) in [
        ("Entwurf.pdf", "Lebenslauf exportiert"),
        ("Brief.docx", "Anschreiben exportiert"),
    ] {
        let version = app.w.entries[&key].versions.len();
        let action = || {
            if name.ends_with(".pdf") {
                Export::Draft("PDF")
            } else {
                Export::Letter("Word")
            }
        };
        let missing = dir.path().join("fehlt").join(name);
        app.error = app
            .export_to(&key, action(), missing)
            .unwrap_err()
            .to_string();
        assert!(app.error.contains("anderen Ordner"), "{}", app.error);
        assert_eq!(app.db.load(app.id)?.entries[&key].versions.len(), version);
        let path = dir.path().join(name);
        app.export_to(&key, action(), path.clone())?;
        assert!(path.is_file() && app.error.is_empty());
        assert_eq!(app.status, saved);
        assert_eq!(
            app.db.load(app.id)?.entries[&key].versions.len(),
            version + 1
        );
        assert!(
            frame_of(TALL.y, &mut app, &ctx, vec![])
                .iter()
                .any(|(s, _)| s == saved)
        );
    }
    Ok(())
}

#[test]
fn connection_test_remains_in_settings_after_changing_pages() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    for (result, open_job) in [
        ("SearXNG erreichbar", false),
        ("Testmodell erreichbar", true),
    ] {
        app.open_page(Page::Settings);
        let (tx, rx) = mpsc::channel();
        app.launch("Teste …", move || {
            let _ = rx.recv();
            Event::Message(Ok(result.into()))
        });
        app.open_page(Page::Results);
        if open_job {
            app.select(app.w.entries.keys().next().cloned());
        }
        tx.send(())?;
        finish(&mut app)?;
        assert!(app.answer.is_empty() && app.late.is_none());
        assert_eq!(app.status, result);
        app.status.clear();
        app.open_page(Page::Settings);
        let shown = frame_of(TALL.y, &mut app, &ctx, vec![]);
        assert!(shown.iter().any(|(s, _)| s == result), "{shown:?}");
    }
    Ok(())
}

#[test]
fn sixty_file_errors_leave_close_and_retry_visible_at_double_zoom() -> Result<()> {
    use super::shell::{ZOOMED, assert_nothing_cut};
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    app.page = Page::Resume;
    let files = (1..=60)
        .map(|i| dir.path().join(format!("Datei-{i}.jpg")))
        .collect();
    app.add_documents(files);
    app.error = finish(&mut app).unwrap_err().to_string();
    assert!(app.error.contains("Datei-1.jpg") && app.error.contains("Datei-3.jpg"));
    assert!(!app.error.contains("Datei-4.jpg") && app.error.contains("und 57 weitere"));
    app.profile_unsaved = true;
    for long in [false, true] {
        if long {
            // The limit on the panel also applies to a single very long diagnostic.
            app.error = "Ausführlicher Fehlertext mit weiteren Hinweisen. ".repeat(120);
        }
        for _ in 0..3 {
            output(&mut app, &ctx, ZOOMED, vec![]);
        }
        let out = output(&mut app, &ctx, ZOOMED, vec![]);
        assert_nothing_cut(&out, "Statusleiste");
        for label in ["Schließen", "Erneut speichern"] {
            let rect = find(&out, label).unwrap().bounds().unwrap();
            assert!(
                rect.y0 >= f64::from(ZOOMED.y / 2.) && rect.y1 <= f64::from(ZOOMED.y),
                "{label} {rect:?}"
            );
            assert!(
                rect.x0 >= 0. && rect.x1 <= f64::from(ZOOMED.x),
                "{label} {rect:?}"
            );
        }
    }
    press_at(&mut app, &ctx, ZOOMED, "Schließen");
    assert!(app.error.is_empty() && app.profile_unsaved);
    press_at(&mut app, &ctx, ZOOMED, "Erneut speichern");
    assert!(!app.profile_unsaved && app.error.is_empty());
    Ok(())
}

#[test]
fn finishing_a_search_preserves_typing_focus_and_offers_the_saved_run() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    app.open_page(Page::Search);
    let source = Source::new("Demo", "");
    let tx = background::running(&mut app, vec![source.clone()]);
    press_at(&mut app, &ctx, TALL, "Rolle oder Stichwörter");
    output(&mut app, &ctx, TALL, vec![Input::Text("Arbeit".into())]);
    assert!(typing(&ctx));
    let focus = ctx.memory(|m| m.focused());
    let query = app.w.profile.query.clone();
    assert!(query.contains("Arbeit"));
    tx.send(Event::Batch(
        source,
        Ok(Box::new(demo().into())),
        Duration::ZERO,
    ))
    .unwrap();
    tx.send(Event::Finished(false)).unwrap();
    output(&mut app, &ctx, TALL, vec![]);
    assert_eq!(app.page, Page::Search);
    assert_eq!(ctx.memory(|m| m.focused()), focus);
    assert_eq!(app.w.profile.query, query);
    assert!(!app.db.load(app.id)?.runs[0].keys.is_empty());
    press_at(&mut app, &ctx, TALL, "Treffer ansehen");
    assert_eq!((app.page, app.filter.run), (Page::Results, Some(0)));

    // A half-entered manual posting also survives when its field has lost focus.
    app.open_page(Page::Search);
    let tx = background::running(&mut app, vec![]);
    app.manual.description = "Schon erfasst".into();
    tx.send(Event::Finished(false)).unwrap();
    app.receive()?;
    assert_eq!(app.page, Page::Search);
    press_at(&mut app, &ctx, TALL, "Suchverlauf ansehen");
    assert_eq!(app.page, Page::History);
    assert_eq!(app.manual.description, "Schon erfasst");
    Ok(())
}

#[test]
fn disconnected_task_offers_recovery_and_frees_the_task_slot() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, _) = demo_app(dir.path())?;
    let (tx, rx) = mpsc::channel();
    app.pending = Some(rx);
    drop(tx);
    let error = app.receive().unwrap_err().to_string();
    assert!(error.contains("keine Antwort") && error.contains("wiederholen"));
    assert!(app.task_free().is_ok());
    Ok(())
}

fn block_write(db: &rusqlite::Connection, operation: &str) -> Result<()> {
    db.execute_batch(&format!(
        "CREATE TRIGGER blocked BEFORE {operation} BEGIN SELECT RAISE(ABORT,'INTERNER_TESTWERT'); END;"
    ))?;
    Ok(())
}

fn check_write_error(error: &str, action: &str) {
    assert!(error.contains(action), "{error}");
    assert!(
        error.contains("freien Speicher") && error.contains("Schreibrechte"),
        "{error}"
    );
    assert!(
        !error.contains("INTERNER_TESTWERT") && !error.contains("SQL"),
        "{error}"
    );
}

#[test]
fn refused_manual_entry_keeps_the_input_and_explains_how_to_retry() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    ctx.style_mut(|s| s.animation_time = 0.);
    app.open_page(Page::Search);
    app.manual.title = "Fiktive Stelle".into();
    app.manual.company = "Testbetrieb".into();
    let before = app.w.entries.len();
    let db = rusqlite::Connection::open(dir.path().join("workspace.sqlite3"))?;
    press_at(&mut app, &ctx, TALL, "Quellen und Importe");
    press_at(&mut app, &ctx, TALL, "Eigene Stelle erfassen");
    block_write(&db, "INSERT ON entries")?;
    press_at(&mut app, &ctx, TALL, "Auf die Merkliste setzen");
    check_write_error(&app.error, "Stelle nicht gespeichert");
    assert_eq!(app.manual.title, "Fiktive Stelle");
    assert_eq!(app.manual.company, "Testbetrieb");
    assert_eq!(app.w.entries.len(), before);
    assert_eq!(app.db.load(app.id)?.entries.len(), before);
    db.execute_batch("DROP TRIGGER blocked;")?;
    press_at(&mut app, &ctx, TALL, "Auf die Merkliste setzen");
    assert!(app.error.is_empty() && app.manual.title.is_empty());
    let saved = app.db.load(app.id)?;
    assert_eq!(saved.entries.len(), before + 1);
    assert_eq!(
        saved.entries[app.selected.as_ref().unwrap()].job.title,
        "Fiktive Stelle"
    );
    Ok(())
}

#[test]
fn archive_failure_leaves_the_target_and_versions_intact_until_retry() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    click(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    app.w.entries.get_mut(&key).unwrap().draft = "Beispiel".into();
    press_at(&mut app, &ctx, TALL, "Ich habe die Unterlagen");
    let path = dir.path().join("Entwurf.pdf");
    std::fs::write(&path, b"Vorher")?;
    let db = rusqlite::Connection::open(dir.path().join("workspace.sqlite3"))?;
    let count = app.w.entries[&key].versions.len();
    // The second failure occurs after staging the file, but before writing to disk.
    for operation in ["INSERT ON files", "INSERT ON entries"] {
        block_write(&db, operation)?;
        app.error = app
            .export_to(&key, Export::Draft("PDF"), path.clone())
            .unwrap_err()
            .to_string();
        check_write_error(&app.error, "Archivkopie");
        assert!(app.error.contains("Export wiederholen"));
        assert_eq!(std::fs::read(&path)?, b"Vorher");
        assert_eq!(app.w.entries[&key].versions.len(), count);
        assert_eq!(app.db.load(app.id)?.entries[&key].versions.len(), count);
        let files: i64 = db.query_row("SELECT count(*) FROM files", [], |row| row.get(0))?;
        assert_eq!(files, 0);
        db.execute_batch("DROP TRIGGER blocked;")?;
    }
    app.export_to(&key, Export::Draft("PDF"), path.clone())?;
    assert!(app.error.is_empty());
    let saved = app.db.load(app.id)?;
    let versions = &saved.entries[&key].versions;
    assert_eq!(versions.len(), count + 1);
    let bytes = std::fs::read(path)?;
    assert!(bytes.starts_with(b"%PDF"));
    assert_eq!(
        app.db
            .version_file(app.id, versions[count].file.as_ref().unwrap())?,
        bytes
    );
    Ok(())
}

#[test]
fn failed_cv_replacement_keeps_the_old_profile_and_file_until_retry() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, _) = demo_app(dir.path())?;
    let path = dir.path().join("CV.docx");
    let first = cv::render(&path, "Erster Lebenslauf")?;
    std::fs::write(&path, &first)?;
    app.import_cv(&path);
    finish(&mut app)?;
    let old = app.w.profile.cv_file.clone().unwrap();
    let db = rusqlite::Connection::open(dir.path().join("workspace.sqlite3"))?;
    let count = || db.query_row("SELECT count(*) FROM files", [], |row| row.get::<_, i64>(0));
    let next = cv::render(&path, "Zweiter Lebenslauf")?;
    std::fs::write(&path, &next)?;
    block_write(&db, "DELETE ON files")?;
    app.import_cv(&path);
    let error = finish(&mut app).unwrap_err().to_string();
    check_write_error(&error, "Lebenslauf nicht gespeichert");
    let saved = app.db.load(app.id)?;
    for profile in [&app.w.profile, &saved.profile] {
        assert_eq!(profile.cv, "Erster Lebenslauf");
        assert_eq!(profile.cv_file.as_ref(), Some(&old));
    }
    assert_eq!(app.db.profile_file(app.id, &old)?, first);
    assert_eq!(count()?, 1);

    db.execute_batch("DROP TRIGGER blocked")?;
    app.import_cv(&path);
    finish(&mut app)?;
    let saved = app.db.load(app.id)?;
    assert_eq!(saved.profile.cv, "Zweiter Lebenslauf");
    assert_eq!(saved.profile.cv_file, app.w.profile.cv_file);
    assert_eq!(
        app.db
            .profile_file(app.id, &saved.profile.cv_file.unwrap())?,
        next
    );
    assert!(app.db.file(old.id).is_err());
    assert_eq!(count()?, 1);
    Ok(())
}

#[test]
fn failed_profile_writes_leave_no_cv_or_attachment_even_when_delete_is_blocked() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, _) = demo_app(dir.path())?;
    let db = rusqlite::Connection::open(dir.path().join("workspace.sqlite3"))?;
    block_write(&db, "UPDATE ON profiles")?;
    db.execute_batch(
        "CREATE TRIGGER refused BEFORE DELETE ON files BEGIN SELECT RAISE(ABORT,'INTERNER_TESTWERT'); END;",
    )?;
    let path = dir.path().join("Beispiel.pdf");
    std::fs::write(&path, documents::pdf("Beispiel", "Neuer Text")?)?;
    let previous = app.w.profile.cv.clone();
    for cv in [false, true] {
        if cv {
            app.import_cv(&path);
        } else {
            app.add_documents(vec![path.clone()]);
        }
        let error = finish(&mut app).unwrap_err().to_string();
        check_write_error(&error, "Profil noch nicht gespeichert");
        let saved = app.db.load(app.id)?;
        for profile in [&app.w.profile, &saved.profile] {
            assert!(profile.cv_file.is_none() && profile.documents.is_empty());
            assert_eq!(profile.cv, previous);
        }
        let files: i64 = db.query_row("SELECT count(*) FROM files", [], |row| row.get(0))?;
        assert_eq!(files, 0);
    }
    Ok(())
}

#[test]
fn attachment_write_errors_offer_recovery_without_database_details_or_orphans() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, _) = demo_app(dir.path())?;
    let path = dir.path().join("Zeugnis.pdf");
    let bytes = documents::pdf("Zeugnis", "Testkurs")?;
    std::fs::write(&path, &bytes)?;
    let db = rusqlite::Connection::open(dir.path().join("workspace.sqlite3"))?;
    for (operation, action) in [
        ("INSERT ON files", "Datei nicht gespeichert"),
        ("UPDATE ON profiles", "Profil noch nicht gespeichert"),
    ] {
        block_write(&db, operation)?;
        app.add_documents(vec![path.clone()]);
        app.error = finish(&mut app).unwrap_err().to_string();
        check_write_error(&app.error, action);
        assert!(app.w.profile.documents.is_empty());
        assert!(app.db.load(app.id)?.profile.documents.is_empty());
        let files: i64 = db.query_row("SELECT count(*) FROM files", [], |row| row.get(0))?;
        assert_eq!(files, 0);
        db.execute_batch("DROP TRIGGER blocked;")?;
    }
    app.add_documents(vec![path]);
    finish(&mut app)?;
    assert!(app.error.is_empty());
    let saved = app.db.load(app.id)?;
    assert_eq!(saved.profile.documents.len(), 1);
    assert_eq!(app.db.file(saved.profile.documents[0].id)?, bytes);
    Ok(())
}

#[test]
fn failed_connection_tests_stay_in_settings_after_dismissal_and_a_page_change() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    app.open_page(Page::Settings);
    app.probe_result = "Testmodell erreichbar".into();
    // Both checks reject these inputs locally, before a client can be created.
    app.token.clear();
    app.local_url = "keine-url".into();
    for (button, cause) in [
        ("Verbindung testen", "Kein OpenAI-API-Schlüssel angegeben"),
        ("SearXNG mit dem Suchwort", "Lokale SearXNG-URL prüfen"),
    ] {
        press_at(&mut app, &ctx, TALL, button);
        if app.pending.is_some() {
            app.error = finish(&mut app).unwrap_err().to_string();
        }
        let failure = app.error.clone();
        assert!(
            failure.contains("fehlgeschlagen") && failure.contains(cause),
            "{failure}"
        );
        assert!(failure.contains("Test wiederholen"));
        assert!(!failure.contains("erreichbar"));
        press_at(&mut app, &ctx, TALL, "Schließen");
        app.open_page(Page::Results);
        app.open_page(Page::Settings);
        let shown = frame_of(TALL.y, &mut app, &ctx, vec![]);
        assert!(shown.iter().any(|(s, _)| s == "Letzter Verbindungstest"));
        assert!(shown.iter().any(|(s, _)| s == &failure), "{shown:?}");
    }
    app.launch("Teste …", || {
        Event::Message(Ok("Wieder erreichbar".into()))
    });
    finish(&mut app)?;
    let shown = frame_of(TALL.y, &mut app, &ctx, vec![]);
    assert!(shown.iter().any(|(s, _)| s == "Wieder erreichbar"));
    assert!(!shown.iter().any(|(s, _)| s.contains("fehlgeschlagen")));
    Ok(())
}

#[test]
fn failed_probe_is_kept_with_settings_even_if_a_job_is_opened_in_the_meantime() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    app.open_page(Page::Settings);
    let (tx, rx) = mpsc::channel();
    app.launch("Teste …", move || {
        let _ = rx.recv();
        Event::Message(Err(
            anyhow!("INTERNER_TESTWERT").context("SearXNG nicht erreichbar.")
        ))
    });
    app.open_page(Page::Results);
    app.select(app.w.entries.keys().next().cloned());
    tx.send(())?;
    let failure = finish(&mut app).unwrap_err().to_string();
    assert!(failure.contains("fehlgeschlagen") && failure.contains("SearXNG nicht erreichbar"));
    assert!(!failure.contains("INTERNER_TESTWERT"));
    assert!(app.answer.is_empty() && app.late.is_none());
    // An unrelated job task must not be recorded as the last connection test.
    app.launch("Analyse …", || {
        Event::Message(Err(anyhow!("Stellenanalyse fehlgeschlagen.")))
    });
    assert_eq!(
        finish(&mut app).unwrap_err().to_string(),
        "Stellenanalyse fehlgeschlagen."
    );
    app.open_page(Page::Settings);
    let shown = frame_of(TALL.y, &mut app, &ctx, vec![]);
    assert!(shown.iter().any(|(s, _)| s == &failure), "{shown:?}");
    Ok(())
}
