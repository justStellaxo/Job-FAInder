//! Real controls, local test data and a loopback Responses fixture.
use super::*;

const START: &str = "Lebenslauf mit KI anpassen";
const SEND: &str = "Kostenpflichtig anpassen";
const ALLOW: &str = "Für diese Anfrage";
const ADOPT: &str = "Als Stellenentwurf übernehmen";
const ORIGINAL: &str = "Alex Beispiel\n• Ich habe mit Rust Tests automatisiert.\n• Ich habe Berichte mit SQL erstellt.\n";
const RUST: &str = "Tests mit Rust automatisiert.";
const SQL: &str = "Mit SQL erstellte ich Berichte.";

fn posting(dir: &std::path::Path) -> Result<(App, egui::Context, String)> {
    let (mut app, ctx) = demo_app(dir)?;
    click(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    app.w.profile.cv = ORIGINAL.into();
    app.w.profile.confirmed = vec!["SQL".into()];
    app.w.profile.contact.email = "privat@example.invalid".into();
    app.persist_profile()?;
    let e = app.w.entries.get_mut(&key).unwrap();
    e.job.description = "Tests für Rust und Berichte mit SQL. Vollzeit.".into();
    e.notes = "Lokale Notiz".into();
    app.save(&key)?;
    Ok((app, ctx, key))
}

#[test]
fn changing_the_session_key_in_a_proposal_revokes_both_cv_permissions() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, key) = posting(dir.path())?;
    press_named(&mut app, &ctx, START);
    press_named(&mut app, &ctx, "API-Schlüssel");
    output(&mut app, &ctx, TALL, vec![Input::Text("A".into())]);
    assert_eq!(app.token, "A");
    press_named(&mut app, &ctx, ALLOW);
    press_named(&mut app, &ctx, "Auch den vollständigen CV-Text");
    assert!(app.include_cv);
    assert!(!find(&screen(&mut app, &ctx), SEND).unwrap().is_disabled());

    press_named(&mut app, &ctx, "API-Schlüssel");
    let keypress = |key| Input::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::default(),
    };
    output(
        &mut app,
        &ctx,
        TALL,
        vec![keypress(Key::End), keypress(Key::Backspace)],
    );
    assert!(app.token.is_empty());
    assert!(!app.include_cv);
    output(&mut app, &ctx, TALL, vec![Input::Text("B".into())]);
    assert_eq!(app.token, "B");
    assert!(!app.include_cv);
    assert!(find(&screen(&mut app, &ctx), SEND).unwrap().is_disabled());
    assert!(app.pending.is_none() && app.w.entries[&key].draft.is_empty());
    Ok(())
}

#[test]
fn tailoring_requires_its_own_click_and_a_description_even_with_prior_cv_consent() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, key) = posting(dir.path())?;
    let out = screen(&mut app, &ctx);
    assert!(find(&out, START).is_some());
    assert!(find(&out, ALLOW).is_none());
    press_named(&mut app, &ctx, START);
    assert!(find(&screen(&mut app, &ctx), "API-Schlüssel").is_some());
    assert!(find(&screen(&mut app, &ctx), SEND).unwrap().is_disabled());
    assert!(!app.busy());
    press_named(&mut app, &ctx, "Abbrechen");
    app.token = "local-key".into();
    app.include_cv = true;
    press_named(&mut app, &ctx, START);
    assert!(!app.include_cv);
    assert!(find(&screen(&mut app, &ctx), SEND).unwrap().is_disabled());
    let visible = shown(&mut app, &ctx).join(" ");
    for label in [
        "api.openai.com",
        "Kontaktdaten",
        "Stellenanzeige",
        "Kosten",
        "gpt-6.2-sol",
    ] {
        assert!(visible.contains(label), "{label}");
    }
    press_named(&mut app, &ctx, ALLOW);
    assert!(!find(&screen(&mut app, &ctx), SEND).unwrap().is_disabled());
    app.w.entries.get_mut(&key).unwrap().job.description.clear();
    assert!(find(&screen(&mut app, &ctx), SEND).is_none());
    assert!(!app.busy());
    assert!(app.w.entries[&key].draft.is_empty());
    assert!(shown(&mut app, &ctx).join(" ").contains("Anzeigentext"));
    Ok(())
}

fn request(app: &mut App, ctx: &egui::Context) -> std::thread::JoinHandle<ai::tests::Captured> {
    let plan = serde_json::json!({"edits":[
        {"cv_quote":"Ich habe mit Rust Tests automatisiert.", "job_quote":"Tests für Rust", "rewrite":RUST},
        {"cv_quote":"Ich habe Berichte mit SQL erstellt.", "job_quote":"Berichte mit SQL", "rewrite":SQL}
    ]});
    let (url, server) = ai::tests::mock(200, "", ai::tests::completed(&plan.to_string()));
    app.tailor_endpoint = url;
    app.token = "local-key".into();
    press_named(app, ctx, START);
    press_named(app, ctx, ALLOW);
    assert!(!app.busy());
    press_named(app, ctx, SEND);
    assert!(app.pending.is_some());
    server
}

#[test]
fn tailoring_uses_only_ad_and_cv_and_selected_edits_need_a_fresh_review() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, key) = posting(dir.path())?;
    let saved_file = app
        .db
        .add_file(app.id, "CV.pdf", &pdf("CV", "Unveränderte Datei")?)?;
    app.w.profile.cv_file = Some(saved_file.clone());
    app.persist_profile()?;
    let expected_job = app.w.entries[&key].job.text();
    let server = request(&mut app, &ctx);
    finish(&mut app)?;
    let sent = server.join().unwrap();
    let data: serde_json::Value = serde_json::from_str(sent.body["input"].as_str().unwrap())?;
    assert_eq!(
        data,
        serde_json::json!({"job":expected_job,"cv":ORIGINAL.trim()})
    );
    assert_eq!(sent.body["store"], false);
    assert!(!sent.body.to_string().contains("privat@example.invalid"));
    assert!(!sent.body.to_string().contains("Lokale Notiz"));
    assert!(!app.include_cv);
    assert!(app.w.entries[&key].draft.is_empty());
    assert!(app.db.load(app.id)?.entries[&key].draft.is_empty());
    let visible = shown(&mut app, &ctx).join(" ");
    for label in [
        "Anzeige · „Tests für Rust“",
        RUST,
        SQL,
        "Bisher · • Ich habe mit Rust",
    ] {
        assert!(visible.contains(label), "{label}");
    }
    assert!(
        find(&screen(&mut app, &ctx), "Vorschau bearbeiten")
            .unwrap()
            .is_disabled()
    );
    press_named(&mut app, &ctx, "Änderung 1 auswählen");
    press_named(&mut app, &ctx, "Vorschau bearbeiten");
    let edit = find(&screen(&mut app, &ctx), "Bearbeitbare Vorschau").unwrap();
    let selected = ORIGINAL.replace("Ich habe mit Rust Tests automatisiert.", RUST);
    assert_eq!(edit.value(), Some(selected.as_str()));
    assert!(!selected.contains(SQL));
    assert!(app.db.load(app.id)?.entries[&key].draft.is_empty());
    assert!(typing(&ctx));
    output(
        &mut app,
        &ctx,
        TALL,
        vec![Input::Text("Einzelne Ergänzung".into())],
    );
    let edited = find(&screen(&mut app, &ctx), "Bearbeitbare Vorschau")
        .unwrap()
        .value()
        .unwrap()
        .to_string();
    assert!(edited.contains("Einzelne Ergänzung"));
    app.approved = true;
    press_named(&mut app, &ctx, ADOPT);
    let out = screen(&mut app, &ctx);
    assert!(app.error.is_empty(), "{}", app.error);
    assert!(find(&out, ADOPT).is_none());
    assert!(!app.approved);
    assert!(find(&out, "Aussage 1 bestätigen").is_some());
    assert!(find(&out, "Ich habe die Unterlagen").is_none());
    assert!(find(&out, "Lebenslauf als Word").is_none());
    let stored = app.db.load(app.id)?;
    assert_eq!(stored.profile.cv, ORIGINAL);
    assert_eq!(stored.profile.cv_file, Some(saved_file));
    assert_eq!(stored.profile.confirmed, ["SQL"]);
    assert_eq!(stored.entries[&key].draft, edited);
    assert_eq!(stored.entries[&key].notes, "Lokale Notiz");
    assert_eq!(stored.entries[&key].status, "Neu");
    assert!(stored.entries[&key].analysis.is_empty());
    assert!(
        stored
            .entries
            .iter()
            .all(|(k, e)| k == &key || e.draft.is_empty())
    );
    assert!(
        app.export_to(
            &key,
            Export::Draft("Word"),
            dir.path().join("unbestätigt.docx")
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn overwriting_a_draft_is_explicit_and_a_failed_save_keeps_both_versions() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, key) = posting(dir.path())?;
    let previous = "Mein früherer Entwurf";
    app.w.entries.get_mut(&key).unwrap().draft = previous.into();
    app.save(&key)?;
    let server = request(&mut app, &ctx);
    finish(&mut app)?;
    server.join().unwrap();
    press_named(&mut app, &ctx, "Änderung 2 auswählen");
    press_named(&mut app, &ctx, "Vorschau bearbeiten");
    assert!(find(&screen(&mut app, &ctx), ADOPT).unwrap().is_disabled());
    press_named(&mut app, &ctx, "Bisherigen Stellenentwurf ersetzen");
    assert!(!find(&screen(&mut app, &ctx), ADOPT).unwrap().is_disabled());
    let db = rusqlite::Connection::open(dir.path().join("workspace.sqlite3"))?;
    db.execute_batch("CREATE TRIGGER blocked BEFORE INSERT ON entries BEGIN SELECT RAISE(ABORT,'INTERNER_TESTWERT'); END;")?;
    press_named(&mut app, &ctx, ADOPT);
    assert!(app.error.contains("Vorschau"), "{}", app.error);
    assert!(!app.error.contains("INTERNER_TESTWERT"));
    assert_eq!(app.db.load(app.id)?.entries[&key].draft, previous);
    assert_eq!(app.w.entries[&key].draft, previous);
    assert!(find(&screen(&mut app, &ctx), ADOPT).is_some());
    assert!(!app.may_close());
    app.closing = false;
    db.execute_batch("DROP TRIGGER blocked")?;
    press_named(&mut app, &ctx, ADOPT);
    assert!(app.error.is_empty());
    assert!(app.db.load(app.id)?.entries[&key].draft.contains(SQL));
    Ok(())
}

#[test]
fn a_new_ad_or_reopened_job_never_accepts_a_late_cv_proposal() -> Result<()> {
    for case in 0..5 {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx, key) = posting(dir.path())?;
        let server = request(&mut app, &ctx);
        match case {
            0 => app
                .w
                .entries
                .get_mut(&key)
                .unwrap()
                .job
                .url
                .push_str("/neu"),
            1 => {
                app.select(None);
                app.select(Some(key.clone()));
            }
            2 => app.w.profile.cv.push_str("Zusatz"),
            3 => app.w.profile.contact.last = "Anderer Name".into(),
            _ => app.w.entries.get_mut(&key).unwrap().draft = "Manuell".into(),
        }
        finish(&mut app)?;
        server.join().unwrap();
        let out = screen(&mut app, &ctx);
        assert!(find(&out, "Änderung 1 auswählen").is_none());
        assert!(find(&out, ALLOW).is_none());
        assert!(find(&out, START).is_some());
        assert!(app.answer.is_empty());
        assert!(app.db.load(app.id)?.entries[&key].draft.is_empty());
        assert_eq!(
            app.w.entries[&key].draft,
            if case == 4 { "Manuell" } else { "" }
        );
    }
    Ok(())
}

#[test]
fn changed_source_and_cancellation_discard_unaccepted_changes_and_permission() -> Result<()> {
    for case in 0..3 {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx, key) = posting(dir.path())?;
        let server = request(&mut app, &ctx);
        if case == 0 {
            server.join().unwrap();
            app.cancel_task();
        } else {
            finish(&mut app)?;
            server.join().unwrap();
            press_named(&mut app, &ctx, "Änderung 1 auswählen");
            press_named(&mut app, &ctx, "Vorschau bearbeiten");
            if case == 1 {
                screen(&mut app, &ctx);
                output(
                    &mut app,
                    &ctx,
                    TALL,
                    vec![Input::Text("Sicher behalten".into())],
                );
                app.w.entries.get_mut(&key).unwrap().draft = "Geändert".into();
                let changed = screen(&mut app, &ctx);
                assert!(find(&changed, ADOPT).is_none());
                assert!(
                    find(&changed, "Bearbeitbare Vorschau")
                        .unwrap()
                        .value()
                        .unwrap()
                        .contains("Sicher behalten")
                );
                assert!(find(&changed, "Text kopieren").is_some());
                press_named(&mut app, &ctx, "Vorschau verwerfen");
            } else {
                press_named(&mut app, &ctx, "Vorschau verwerfen");
            }
        }
        let out = screen(&mut app, &ctx);
        assert!(find(&out, ADOPT).is_none());
        assert!(find(&out, START).is_some());
        assert!(app.db.load(app.id)?.entries[&key].draft.is_empty());
        press_named(&mut app, &ctx, START);
        assert!(find(&screen(&mut app, &ctx), SEND).unwrap().is_disabled());
    }
    Ok(())
}

#[test]
fn tailoring_keeps_the_choice_to_defer_mail_but_revokes_packet_consent() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, key) = posting(dir.path())?;
    let entry = app.w.entries.get_mut(&key).unwrap();
    entry.draft = ORIGINAL.into();
    entry.mail_draft = Some(MailDraft {
        body: "[Noch offen]".into(),
        ..Default::default()
    });
    app.save(&key)?;
    press_named(&mut app, &ctx, "E-Mail später prüfen");
    press_named(&mut app, &ctx, "Ich habe die Unterlagen");
    assert!(app.approved);
    let server = request(&mut app, &ctx);
    finish(&mut app)?;
    server.join().unwrap();
    press_named(&mut app, &ctx, "Änderung 2 auswählen");
    press_named(&mut app, &ctx, "Vorschau bearbeiten");
    let out = screen(&mut app, &ctx);
    assert!(find(&out, "Vollständigen CV").is_none());
    assert!(find(&out, "Eigener Entwurf").is_none());
    press_named(&mut app, &ctx, "Bisherigen Stellenentwurf ersetzen");
    press_named(&mut app, &ctx, ADOPT);
    let out = screen(&mut app, &ctx);
    assert!(app.w.entries[&key].draft.contains(SQL));
    assert!(!app.approved);
    assert_eq!(
        find(&out, "E-Mail später prüfen").unwrap().toggled(),
        Some(accesskit::Toggled::True)
    );
    assert_eq!(
        app.db.load(app.id)?.entries[&key]
            .mail_draft
            .as_ref()
            .unwrap()
            .body,
        "[Noch offen]"
    );
    Ok(())
}

#[test]
fn cv_proposal_has_named_controls_and_wraps_at_double_size() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, _) = posting(dir.path())?;
    let server = request(&mut app, &ctx);
    finish(&mut app)?;
    server.join().unwrap();
    for editing in [false, true] {
        if editing {
            press_named(&mut app, &ctx, "Änderung 1 auswählen");
            press_named(&mut app, &ctx, "Vorschau bearbeiten");
        }
        let out = screen(&mut app, &ctx);
        assert!(unnamed(&out).is_empty());
        assert!(find(&out, "Vorschau verwerfen").is_some());
        assert!(!app.may_close());
        app.closing = false;
        output(&mut app, &ctx, ZOOMED, vec![]);
        let out = output(&mut app, &ctx, ZOOMED, vec![]);
        assert_nothing_cut(&out, "KI-Vorschläge");
    }
    press_named(&mut app, &ctx, "Vorschau verwerfen");
    assert!(app.may_close());
    Ok(())
}

#[test]
fn tailoring_shows_qualifiers_from_the_posting_even_after_a_line_break() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, key) = posting(dir.path())?;
    app.w.entries.get_mut(&key).unwrap().job.description =
        "Was du mitbringst. Tests für Rust sind\nnur von Vorteil. Berichte mit SQL sind optional."
            .into();
    let server = request(&mut app, &ctx);
    finish(&mut app)?;
    server.join().unwrap();
    let visible = shown(&mut app, &ctx).join(" ");
    assert!(
        visible.contains("Tests für Rust sind nur von Vorteil"),
        "{visible}"
    );
    assert!(
        visible.contains("Berichte mit SQL sind optional"),
        "{visible}"
    );
    assert!(
        find(&screen(&mut app, &ctx), "Vorschau bearbeiten")
            .unwrap()
            .is_disabled()
    );
    assert!(app.w.entries[&key].draft.is_empty());
    Ok(())
}

#[test]
fn a_save_error_stays_in_view_at_the_bottom_of_a_long_cv_preview() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, key) = posting(dir.path())?;
    ctx.style_mut(|s| s.animation_time = 0.);
    app.w
        .profile
        .cv
        .push_str(&"Tätigkeit im Lager.\n".repeat(120));
    app.persist_profile()?;
    let server = request(&mut app, &ctx);
    finish(&mut app)?;
    server.join().unwrap();
    press_named(&mut app, &ctx, "Änderung 2 auswählen");
    press_named(&mut app, &ctx, "Vorschau bearbeiten");
    let size = egui::vec2(850., 590.);
    output(&mut app, &ctx, size, vec![]);
    let down = Input::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0., -4000.),
        modifiers: Modifiers::default(),
    };
    output(
        &mut app,
        &ctx,
        size,
        vec![Input::PointerMoved(egui::pos2(350., 300.)), down],
    );
    for _ in 0..15 {
        output(&mut app, &ctx, size, vec![]);
    }
    let out = output(&mut app, &ctx, size, vec![]);
    let bounds = find(&out, ADOPT).unwrap().bounds().unwrap();
    assert!(
        bounds.y0 > 0. && bounds.y1 <= f64::from(size.y),
        "{bounds:?}"
    );
    let db = rusqlite::Connection::open(dir.path().join("workspace.sqlite3"))?;
    db.execute_batch(
        "CREATE TRIGGER blocked BEFORE INSERT ON entries BEGIN SELECT RAISE(ABORT,'Intern'); END;",
    )?;
    press_at(&mut app, &ctx, size, ADOPT);
    assert!(app.error.contains("Vorschau"), "{}", app.error);
    let out = output(&mut app, &ctx, size, vec![]);
    assert!(
        out.shapes
            .iter()
            .any(|s| matches!(&s.shape, egui::Shape::Text(t)
        if t.galley.text() == app.error && s.clip_rect.contains_rect(t.visual_bounding_rect()))),
        "The save error must stay visible after scrolling"
    );
    assert!(app.w.entries[&key].draft.is_empty() && app.apply.has_preview());
    Ok(())
}

#[test]
fn changing_openai_settings_expires_consent_without_starting_a_request() -> Result<()> {
    for label in ["API-Schlüssel", "Modell", "Schlüssel entfernen"] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = demo_app(dir.path())?;
        app.open_page(Page::Settings);
        app.token = "A".into();
        app.include_cv = true;
        press_named(&mut app, &ctx, label);
        if label != "Schlüssel entfernen" {
            output(&mut app, &ctx, TALL, vec![Input::Text("B".into())]);
        }
        assert!(!app.include_cv && app.pending.is_none(), "{label}");
    }
    Ok(())
}
