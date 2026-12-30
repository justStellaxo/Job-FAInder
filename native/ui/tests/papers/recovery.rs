//! Obstacles between an AI request and its saved answer. An answer may have
//! been paid for, and every disabled control must say what it is waiting for.
//! All persons and texts are fictional.
use super::*;
use std::time::Duration;

const SHUT: &str = "wird noch beendet";
const ANALYSE: &str = "Kostenpflichtige Analyse anfragen";
const DRAFT: &str = "Eigener Entwurf für diese Stelle";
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

fn repaints_soon(out: &egui::FullOutput) -> bool {
    out.viewport_output
        .values()
        .any(|v| v.repaint_delay <= Duration::from_secs(1))
}

#[test]
fn a_cancelled_request_explains_the_wait_and_frees_the_controls_without_input() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, _) = posting(dir.path())?;
    app.token = "local-key".into();
    let (release, resume) = mpsc::channel::<()>();
    app.launch_ai("Analysiere die Stelle …", move |_| {
        let _ = resume.recv_timeout(Duration::from_secs(20));
        Event::Done(Box::new(|_| panic!("late answer applied")))
    });
    press_named(&mut app, &ctx, "Aufgabe abbrechen");
    assert!(app.pending.is_none());
    assert!(
        find(&screen(&mut app, &ctx), ANALYSE)
            .unwrap()
            .is_disabled()
    );
    assert!(shown(&mut app, &ctx).join(" ").contains(SHUT));
    press_named(&mut app, &ctx, "Lebenslauf mit KI anpassen");
    press_named(&mut app, &ctx, "Für diese Anfrage");
    let out = screen(&mut app, &ctx);
    assert!(
        find(&out, "Kostenpflichtig anpassen")
            .unwrap()
            .is_disabled()
    );
    // The waiting request keeps its own provider after a change in Settings.
    app.open_page(Page::Settings);
    press_named(&mut app, &ctx, "Glimmer auf diesem Rechner");
    let visible = shown(&mut app, &ctx).join(" ");
    assert!(visible.contains("OpenAI-Anfrage wird noch beendet"));
    app.launch_ai("Teste Glimmer …", |_| panic!("second request"));
    assert!(app.error.contains("OpenAI-Anfrage"), "{}", app.error);
    app.error.clear();
    let out = output(&mut app, &ctx, TALL, vec![]);
    assert!(find(&out, "Glimmer testen").unwrap().is_disabled());
    assert!(
        repaints_soon(&out),
        "the end of the request goes unnoticed without any input"
    );
    release.send(())?;
    let deadline = Instant::now() + Duration::from_secs(5);
    while app.ai_running.upgrade().is_some() {
        ensure!(Instant::now() < deadline, "KI-Aufgabe blockiert");
        std::thread::sleep(Duration::from_millis(1));
    }
    let out = screen(&mut app, &ctx);
    assert!(!find(&out, "Glimmer testen").unwrap().is_disabled());
    assert!(!shown(&mut app, &ctx).join(" ").contains(SHUT));
    Ok(())
}

#[test]
fn cancelling_a_sent_openai_request_closes_it_and_soon_frees_the_controls() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, _) = posting(dir.path())?;
    let silent = std::net::TcpListener::bind("127.0.0.1:0")?;
    app.tailor_endpoint = format!("http://{}/v1/responses", silent.local_addr()?);
    app.token = "local-key".into();
    press_named(&mut app, &ctx, "Lebenslauf mit KI anpassen");
    press_named(&mut app, &ctx, "Für diese Anfrage");
    press_named(&mut app, &ctx, "Kostenpflichtig anpassen");
    let (mut request, _) = silent.accept()?;
    ai::tests::read_request(&request);
    let start = Instant::now();
    press_named(&mut app, &ctx, "Aufgabe abbrechen");
    // The connection ends, but work already done may still be charged.
    assert!(app.status.contains("können beim Anbieter zählen"));
    assert!(ai::tests::until_closed(&mut request).is_empty());
    while app.ai_running.upgrade().is_some() {
        ensure!(start.elapsed() < Duration::from_secs(10), "noch gesperrt");
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(
        !find(&screen(&mut app, &ctx), ANALYSE)
            .unwrap()
            .is_disabled()
    );
    silent.set_nonblocking(true)?;
    assert!(silent.accept().is_err(), "second request");
    Ok(())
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

#[test]
fn typing_in_the_draft_cannot_throw_away_a_paid_proposal_on_its_way() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, key) = posting(dir.path())?;
    app.w.entries.get_mut(&key).unwrap().draft = "Mein Entwurf".into();
    app.save(&key)?;
    let plan = serde_json::json!({"edits":[{
        "cv_quote":"Ich habe mit Rust Tests automatisiert.",
        "job_quote":"Tests für Rust",
        "rewrite":"Tests mit Rust automatisiert."
    }]});
    let (url, server) = ai::tests::mock(200, "", ai::tests::completed(&plan.to_string()));
    app.tailor_endpoint = url;
    app.token = "local-key".into();
    press_named(&mut app, &ctx, "Lebenslauf mit KI anpassen");
    press_named(&mut app, &ctx, "Für diese Anfrage");
    press_named(&mut app, &ctx, "Kostenpflichtig anpassen");
    server.join().unwrap();
    // The reply is only applied by the next redraw. Hold it back to draw
    // the page as it looks for the whole duration of the request.
    let reply = app.pending.take().unwrap();
    let (_waiting, pending) = mpsc::channel();
    app.pending = Some(pending);
    let out = screen(&mut app, &ctx);
    let editor = find(&out, DRAFT).unwrap();
    let locked = editor.is_disabled();
    press_named(&mut app, &ctx, DRAFT);
    output(&mut app, &ctx, TALL, vec![Input::Text("Nachtrag".into())]);
    app.pending = Some(reply);
    finish(&mut app)?;
    let out = screen(&mut app, &ctx);
    assert!(
        find(&out, "Änderung 1 auswählen").is_some(),
        "{}",
        app.status
    );
    assert!(locked);
    assert_eq!(app.w.entries[&key].draft, "Mein Entwurf");
    press_named(&mut app, &ctx, "Vorschau verwerfen");
    let out = screen(&mut app, &ctx);
    assert!(!find(&out, DRAFT).unwrap().is_disabled());
    Ok(())
}

#[test]
fn a_missing_model_name_is_reported_where_the_controls_are_missing() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, _) = posting(dir.path())?;
    app.token = "local-key".into();
    app.model.clear();
    let hint = "fehlt das Modell";
    assert!(find(&screen(&mut app, &ctx), ANALYSE).is_none());
    assert!(shown(&mut app, &ctx).join(" ").contains(hint));
    press_named(&mut app, &ctx, "Lebenslauf mit KI anpassen");
    assert_eq!(
        shown(&mut app, &ctx).join(" ").matches(hint).count(),
        2,
        "both the analysis and the proposal explain their disabled controls"
    );
    app.model = "Beispielmodell".into();
    assert!(!shown(&mut app, &ctx).join(" ").contains(hint));
    Ok(())
}
