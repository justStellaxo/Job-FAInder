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
