//! Obstacles between an AI request and its saved answer. An answer may have
//! been paid for, and every disabled control must say what it is waiting for.
//! All persons and texts are fictional.
use super::*;

const BLOCK: &str = "CREATE TRIGGER blocked BEFORE INSERT ON entries BEGIN SELECT RAISE(ABORT,'MARKER-DATENBANK'); END;";

fn posting(dir: &std::path::Path) -> Result<(App, egui::Context, String)> {
    let (mut app, ctx) = demo_app(dir)?;
    click(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    app.w.profile.cv = "Alex Beispiel\n• Ich habe mit Rust Tests automatisiert.\n".into();
    app.persist_profile()?;
    let e = app.w.entries.get_mut(&key).unwrap();
    e.job.description = "Tests für Rust. Vollzeit.".into();
    e.analysis = "Bisherige Analyse".into();
    app.save(&key)?;
    Ok((app, ctx, key))
}

#[test]
fn an_answer_that_could_not_be_saved_stays_readable_and_can_be_saved_later() -> Result<()> {
    for interview in [false, true] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx, key) = posting(dir.path())?;
        let db = rusqlite::Connection::open(dir.path().join("workspace.sqlite3"))?;
        db.execute_batch(BLOCK)?;
        let error = app
            .keep_answer(app.id, &key, interview, true, "Bezahlte Antwort".into())
            .unwrap_err()
            .to_string();
        assert!(!error.contains("MARKER-DATENBANK"));
        assert_eq!(app.w.entries[&key].analysis, "Bisherige Analyse");
        let visible = shown(&mut app, &ctx).join(" ");
        assert!(visible.contains("Bezahlte Antwort") && visible.contains("noch nicht gespeichert"));
        assert!(visible.contains("Bisherige Analyse"));
        let out = screen(&mut app, &ctx);
        assert!(unnamed(&out).is_empty());
        output(&mut app, &ctx, ZOOMED, vec![]);
        assert_nothing_cut(&output(&mut app, &ctx, ZOOMED, vec![]), "KI-Antwort");
        // Leaving the posting or closing the window never drops it silently.
        app.select(None);
        assert!(!shown(&mut app, &ctx).join(" ").contains("Bezahlte Antwort"));
        assert!(!app.may_close());
        assert!(app.switch(0).is_err());
        app.select(Some(key.clone()));
        press_named(&mut app, &ctx, "Erneut speichern");
        assert!(!app.error.is_empty());
        assert!(shown(&mut app, &ctx).join(" ").contains("Bezahlte Antwort"));
        db.execute_batch("DROP TRIGGER blocked")?;
        press_named(&mut app, &ctx, "Erneut speichern");
        assert!(app.error.is_empty(), "{}", app.error);
        let saved = &app.db.load(app.id)?.entries[&key];
        let (text, source) = if interview {
            assert_eq!(saved.analysis, "Bisherige Analyse");
            (&saved.interview, &saved.interview_source)
        } else {
            (&saved.analysis, &saved.analysis_source)
        };
        assert!(text.contains("Bezahlte Antwort"));
        assert!(source.as_ref().is_some_and(|s| s.used_cv()));
        assert!(find(&screen(&mut app, &ctx), "Erneut speichern").is_none());
        assert!(app.may_close());
    }
    Ok(())
}

#[test]
fn an_unsaved_answer_ends_with_the_cv_or_an_explicit_choice() -> Result<()> {
    for erase in [false, true] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx, key) = posting(dir.path())?;
        let db = rusqlite::Connection::open(dir.path().join("workspace.sqlite3"))?;
        db.execute_batch(BLOCK)?;
        let _ = app.keep_answer(app.id, &key, false, true, "Zitat aus dem CV".into());
        db.execute_batch("DROP TRIGGER blocked")?;
        app.error.clear();
        if erase {
            app.open_page(Page::Resume);
            press_named(&mut app, &ctx, "Lebenslauf, Bestätigungen");
            press_named(&mut app, &ctx, "Endgültig löschen");
            app.open_page(Page::Results);
            app.select(Some(key.clone()));
        } else {
            press_named(&mut app, &ctx, "Neue Stellenanalyse verwerfen");
        }
        assert!(!shown(&mut app, &ctx).join(" ").contains("Zitat aus dem CV"));
        app.save_all()?;
        let saved = &app.db.load(app.id)?.entries[&key].analysis;
        assert_eq!(saved, if erase { "" } else { "Bisherige Analyse" });
        assert!(app.may_close());
    }
    Ok(())
}
