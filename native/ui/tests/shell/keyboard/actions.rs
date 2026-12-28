//! A jump, click or key repeat must never approve a second action.
use super::*;

fn check_claim_navigation(size: Vec2, fast_click: bool) -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    ctx.style_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
    let key = app
        .w
        .entries
        .iter()
        .find(|(_, e)| e.job.title == "Rust Developer")
        .unwrap()
        .0
        .clone();
    let entry = app.w.entries.get_mut(&key).unwrap();
    entry.letter = "Rust und SQL\nIch habe 5 Jahre Erfahrung und einen Master.".into();
    entry.job.description = "5 Jahre Erfahrung und ein Master erforderlich".into();
    app.select(Some(key.clone()));
    let review = "Zur Prüfung und Ausgabe";
    let general = "Ich habe die Unterlagen und ihre Aussagen für diese Stelle geprüft.";
    let _ = settled(&mut app, &ctx, size);
    if fast_click {
        let out = settled(&mut app, &ctx, size);
        let b = find(&out, review).unwrap().bounds().unwrap();
        let pos = Pos2::new((b.x0 + b.x1) as f32 / 2., (b.y0 + b.y1) as f32 / 2.);
        let button = |pressed| Input::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        output(
            &mut app,
            &ctx,
            size,
            vec![Input::PointerMoved(pos), button(true), button(false)],
        );
    } else {
        tab_to(&mut app, &ctx, size, review);
        press(&mut app, &ctx, size, Modifiers::NONE, Key::Enter);
    }
    for _ in 0..4 {
        output(&mut app, &ctx, size, vec![]);
    }
    for (n, term) in ["5", "Master", "Jahre Erfahrung"].iter().enumerate() {
        let out = settled(&mut app, &ctx, size);

        let (id, _, label) = focused(&ctx, &out);
        assert_eq!(label, format!("Aussage {} bestätigen · {term}", n + 1));
        assert_eq!(nodes(&out)[&id].toggled(), Some(accesskit::Toggled::False));
        assert!(!app.approved && find(&out, general).is_none());
        press(&mut app, &ctx, size, Modifiers::NONE, Key::Space);
        let out = settled(&mut app, &ctx, size);

        assert_eq!(focused(&ctx, &out).0, id, "{label}");
        assert_eq!(nodes(&out)[&id].toggled(), Some(accesskit::Toggled::True));
        press(&mut app, &ctx, size, Modifiers::NONE, Key::Tab);
    }
    let out = settled(&mut app, &ctx, size);
    assert_eq!(focused(&ctx, &out).2, general);
    assert!(!app.approved);
    press(&mut app, &ctx, size, Modifiers::NONE, Key::Space);
    assert!(app.approved);
    assert_eq!(app.w.entries[&key].status, "Neu");
    assert!(!app.busy());
    Ok(())
}

#[test]
fn a_quick_review_click_puts_the_first_unconfirmed_claim_in_focus() -> Result<()> {
    check_claim_navigation(egui::vec2(1024., 697.), true)
}

#[test]
fn the_keyboard_can_confirm_each_claim_and_then_reach_the_separate_approval() -> Result<()> {
    for size in [NORMAL, ZOOMED] {
        check_claim_navigation(size, false)?;
    }
    Ok(())
}

fn key_state(key: Key, pressed: bool) -> Input {
    Input::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false, // egui detects repeats from the missing key-up.
        modifiers: Modifiers::NONE,
    }
}

#[test]
fn holding_the_key_on_starter_sources_cannot_launch_a_search() -> Result<()> {
    for key in [Key::Enter, Key::Space] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = demo_app(dir.path())?;
        app.w.profile.sources.clear();
        // Empty query makes even a mistaken invocation stop at validation, before I/O.
        app.w.profile.query.clear();
        app.navigate(Page::Search, true);
        ctx.style_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
        let _ = settled(&mut app, &ctx, NORMAL);
        tab_to(&mut app, &ctx, NORMAL, "Startquellen übernehmen");
        output(&mut app, &ctx, NORMAL, vec![key_state(key, true)]);
        let out = settled(&mut app, &ctx, NORMAL);
        assert!(app.w.profile.sources.iter().any(|s| s.name == "SearXNG"));
        assert!(focused(&ctx, &out).2.starts_with("Live suchen"));
        for down in [true, true, false] {
            output(&mut app, &ctx, NORMAL, vec![key_state(key, down)]);
            assert!(
                app.error.is_empty(),
                "{key:?} started a search: {}",
                app.error
            );
            assert!(app.live.is_none());
        }
        press(&mut app, &ctx, NORMAL, Modifiers::NONE, key);
        assert!(
            app.error.contains("Suchbegriff"),
            "a new press must reach search validation"
        );
    }
    Ok(())
}

#[test]
fn entering_the_review_never_counts_as_approving_the_packet() -> Result<()> {
    for key in [Key::Enter, Key::Space] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = demo_app(dir.path())?;
        ctx.style_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
        let posting = app.w.entries.keys().next().unwrap().clone();
        app.w.entries.get_mut(&posting).unwrap().letter = "Rust und SQL".into();
        app.select(Some(posting));
        let _ = settled(&mut app, &ctx, NORMAL);
        tab_to(&mut app, &ctx, NORMAL, "Zur Prüfung und Ausgabe");
        output(&mut app, &ctx, NORMAL, vec![key_state(key, true)]);
        let out = settled(&mut app, &ctx, NORMAL);
        assert!(find(&out, "Ich habe die Unterlagen").is_some());
        let out = settled(&mut app, &ctx, NORMAL);
        assert!(focused(&ctx, &out).2.starts_with("Ich habe die Unterlagen"));
        for down in [true, true, false] {
            output(&mut app, &ctx, NORMAL, vec![key_state(key, down)]);
            assert!(!app.approved, "{key:?} selected the general approval");
        }
        press(&mut app, &ctx, NORMAL, Modifiers::NONE, key);
        assert!(app.approved);
    }
    Ok(())
}

#[test]
fn returning_to_the_review_finds_the_next_unchecked_claim_with_its_context() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    ctx.style_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
    let key = app.w.entries.keys().next().unwrap().clone();
    app.w.entries.get_mut(&key).unwrap().letter =
        "Ich habe einen Master. Mein zweiter Master ist abgeschlossen.".into();
    app.select(Some(key));
    let _ = settled(&mut app, &ctx, NORMAL);
    for expected in [
        "Aussage 1 bestätigen · Master",
        "Aussage 2 bestätigen · Master",
    ] {
        app.detail.request = Some(details::Section::Review);
        for _ in 0..4 {
            output(&mut app, &ctx, ZOOMED, vec![]);
        }
        let out = settled(&mut app, &ctx, ZOOMED);
        let (id, _, label) = focused(&ctx, &out);
        assert_eq!(label, expected);
        if label.starts_with("Aussage 2") {
            assert_eq!(
                nodes(&out)[&id].description(),
                Some("Anschreiben · Mein zweiter Master ist abgeschlossen.")
            );
        }
        assert_eq!(nodes(&out)[&id].toggled(), Some(accesskit::Toggled::False));
        press(&mut app, &ctx, ZOOMED, Modifiers::NONE, Key::Space);
        assert!(!app.approved);
    }
    app.detail.request = Some(details::Section::Review);
    for _ in 0..4 {
        output(&mut app, &ctx, ZOOMED, vec![]);
    }
    let out = settled(&mut app, &ctx, ZOOMED);
    assert!(focused(&ctx, &out).2.starts_with("Ich habe die Unterlagen"));
    assert!(!app.approved);
    Ok(())
}

const PREPARE: &str = "E-Mail vorbereiten · optional";

fn ready_letter(path: &std::path::Path) -> Result<(App, egui::Context, String)> {
    let (mut app, ctx) = demo_app(path)?;
    ctx.style_mut(|s| {
        s.animation_time = 0.;
        s.scroll_animation = egui::style::ScrollAnimation::none();
    });
    let key = app.w.entries.keys().next().unwrap().clone();
    app.w.entries.get_mut(&key).unwrap().letter = "Rust und SQL".into();
    app.select(Some(key.clone()));
    Ok((app, ctx, key))
}

#[test]
fn a_fast_second_click_on_prepare_email_does_not_approve_the_application() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, key) = ready_letter(dir.path())?;
    let size = egui::vec2(1180., 5500.);
    let out = settled(&mut app, &ctx, size);
    let b = find(&out, PREPARE).unwrap().bounds().unwrap();
    let pos = Pos2::new((b.x0 + b.x1) as f32 / 2., (b.y0 + b.y1) as f32 / 2.);
    let button = |pressed| Input::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    for _ in 0..2 {
        let out = output(
            &mut app,
            &ctx,
            size,
            vec![Input::PointerMoved(pos), button(true), button(false)],
        );
        assert!(app.w.entries[&key].mail_draft.is_some());
        assert!(
            !app.approved,
            "A click on the previous mail button cannot grant approval"
        );
        assert!(find(&out, "Anschreiben als PDF").is_none());
    }
    let out = settled(&mut app, &ctx, size);
    assert_eq!(
        find(&out, "Ich habe die Unterlagen").unwrap().toggled(),
        Some(accesskit::Toggled::False)
    );
    assert!(app.db.load(app.id)?.entries[&key].mail_draft.is_some());
    assert!(app.w.entries[&key].versions.is_empty() && !app.busy());
    Ok(())
}

#[test]
fn creating_optional_mail_with_the_keyboard_continues_in_the_recipient_field() -> Result<()> {
    for size in [NORMAL, ZOOMED] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx, key) = ready_letter(dir.path())?;
        settled(&mut app, &ctx, size);
        app.detail.request = Some(details::Section::Review);
        settled(&mut app, &ctx, size);
        settled(&mut app, &ctx, size);
        tab_to(&mut app, &ctx, size, PREPARE);
        press(&mut app, &ctx, size, Modifiers::NONE, Key::Enter);
        settled(&mut app, &ctx, size);
        let out = settled(&mut app, &ctx, size);
        let (_, role, name) = focused(&ctx, &out);
        assert_eq!((role, name.as_str()), (Role::TextInput, "Empfänger"));
        assert!(!app.approved && !app.busy() && find(&out, "Anschreiben als PDF").is_none());
        assert!(app.db.load(app.id)?.entries[&key].mail_draft.is_some());
    }
    Ok(())
}
#[test]
fn after_editing_mail_a_click_on_the_previous_claim_can_never_confirm_the_replacement() -> Result<()>
{
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, key) = ready_letter(dir.path())?;
    let size = egui::vec2(1180., 5500.);
    app.w.entries.get_mut(&key).unwrap().mail_draft = Some(MailDraft {
        to: "team@example.invalid".into(),
        subject: "Bewerbung".into(),
        body: "Ich habe einen Master.".into(),
    });
    let _ = settled(&mut app, &ctx, size);
    app.detail.request = Some(details::Section::Mail);
    settled(&mut app, &ctx, size);
    press_at(&mut app, &ctx, size, "Text der E-Mail");
    press(&mut app, &ctx, size, Modifiers::COMMAND, Key::A);
    let text = "Ich habe einen Bachelorabschluss.";
    let out = output(&mut app, &ctx, size, vec![Input::Paste(text.into())]);
    assert_eq!(
        app.db.load(app.id)?.entries[&key]
            .mail_draft
            .as_ref()
            .unwrap()
            .body,
        text
    );
    let old = find(&out, "Aussage 1 bestätigen · Master").unwrap();
    assert_eq!(old.toggled(), Some(accesskit::Toggled::False));
    let b = old.bounds().unwrap();
    let pos = Pos2::new((b.x0 + 8.) as f32, (b.y0 + b.y1) as f32 / 2.);
    let button = |pressed| Input::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    output(
        &mut app,
        &ctx,
        size,
        vec![Input::PointerMoved(pos), button(true), button(false)],
    );
    let out = settled(&mut app, &ctx, size);
    let replacement = "Aussage 1 bestätigen · Bachelor";
    assert_eq!(
        find(&out, replacement).unwrap().toggled(),
        Some(accesskit::Toggled::False)
    );
    assert!(find(&out, "Ich habe die Unterlagen").is_none() && !app.approved);
    press_at(&mut app, &ctx, size, replacement);
    let out = settled(&mut app, &ctx, size);
    assert_eq!(
        find(&out, replacement).unwrap().toggled(),
        Some(accesskit::Toggled::True)
    );
    assert!(find(&out, "Ich habe die Unterlagen").is_some() && !app.approved);
    Ok(())
}

#[test]
fn keyboard_probe_reaches_unchecked_consent_without_sending_the_selected_job() -> Result<()> {
    for (size, tailoring, action) in [
        (MINIMUM, false, Key::Enter),
        (ZOOMED, true, Key::Space),
        (MINIMUM, true, Key::Enter),
        (ZOOMED, false, Key::Space),
    ] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = demo_app(dir.path())?;
        ctx.style_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
        let (mut local, server) =
            crate::ai::glimmer::tests::fixture(200, serde_json::json!({"ok":true}));
        crate::ai::glimmer::tests::expire(&mut local);
        app.glimmer = Some(local);
        app.w.profile.cv = "MARKER-ZEDER".into();
        let key = app
            .w
            .entries
            .iter()
            .find(|(_, e)| e.job.title == "Rust Developer")
            .unwrap()
            .0
            .clone();
        app.select(Some(key.clone()));
        let _ = settled(&mut app, &ctx, size);
        if tailoring {
            tab_to(&mut app, &ctx, size, "Lebenslauf mit KI anpassen");
            press(&mut app, &ctx, size, Modifiers::NONE, Key::Enter);
        }
        let button = tab_to(&mut app, &ctx, size, "Glimmer testen");
        assert!(!app.include_cv && app.pending.is_none());
        output(&mut app, &ctx, size, vec![key_state(action, true)]);
        if action == Key::Space {
            // Hold the real result for two redraws without relying on network timing.
            let (_tx, rx) = std::sync::mpsc::channel();
            let pending = app.pending.replace(rx).unwrap();
            let _ = settled(&mut app, &ctx, size);
            assert!(!app.ai_ready() && !app.include_cv);
            app.pending = Some(pending);
        }
        finish(&mut app)?;
        let sent = server.join().unwrap();
        assert_eq!(sent.body["max_tokens"], 64);
        assert!(!sent.body.to_string().contains("MARKER-ZEDER"));
        let out = settled(&mut app, &ctx, size);
        assert_nothing_cut(&out, "Glimmer-Verbindung");
        let (id, role, label) = focused(&ctx, &out);
        assert_ne!(id, button);
        assert_eq!(role, Role::CheckBox);
        let expected = if tailoring {
            "Für diese Anfrage beide Texte lokal verarbeiten"
        } else {
            "Vollständigen Lebenslauf mit Kontaktdaten lokal einbeziehen"
        };
        assert_eq!(label, expected);
        for down in [true, true, false] {
            let frame = output(&mut app, &ctx, size, vec![key_state(action, down)]);
            assert_eq!(
                nodes(&frame)[&id].toggled(),
                Some(accesskit::Toggled::False)
            );
        }
        assert!(app.ai_ready() && !app.include_cv && app.pending.is_none());
        assert_eq!(app.selected, Some(key));
    }
    Ok(())
}

#[test]
fn deliberately_scrolling_during_a_probe_keeps_the_reading_position() -> Result<()> {
    for by_page in [true, false] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = demo_app(dir.path())?;
        ctx.style_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
        let (mut local, server) =
            crate::ai::glimmer::tests::fixture(200, serde_json::json!({"ok":true}));
        crate::ai::glimmer::tests::expire(&mut local);
        app.glimmer = Some(local);
        let (key, entry) = app
            .w
            .entries
            .iter_mut()
            .find(|(_, e)| e.job.title == "Rust Developer")
            .unwrap();
        entry.interview = "Gespeichertes Gespräch.\n".repeat(75);
        let key = key.clone();
        app.select(Some(key));
        let _ = settled(&mut app, &ctx, MINIMUM);
        tab_to(&mut app, &ctx, MINIMUM, "Glimmer testen");
        output(&mut app, &ctx, MINIMUM, vec![key_state(Key::Enter, true)]);
        let (_tx, rx) = std::sync::mpsc::channel();
        let pending = app.pending.replace(rx).unwrap();
        output(&mut app, &ctx, MINIMUM, vec![key_state(Key::Enter, false)]);
        assert!(app.apply.glimmer_focus.is_some());
        if by_page {
            for _ in 0..2 {
                press(&mut app, &ctx, MINIMUM, Modifiers::NONE, Key::PageDown);
            }
        } else {
            let down = Input::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0., -850.),
                modifiers: Modifiers::default(),
            };
            output(
                &mut app,
                &ctx,
                MINIMUM,
                vec![Input::PointerMoved(egui::pos2(350., 300.)), down],
            );
        }
        for _ in 0..15 {
            output(&mut app, &ctx, MINIMUM, vec![]);
        }
        assert!(app.apply.glimmer_focus.is_none());
        app.pending = Some(pending);
        finish(&mut app)?;
        server.join().unwrap();
        let out = settled(&mut app, &ctx, MINIMUM);
        let consent = find(&out, "Vollständigen Lebenslauf mit Kontaktdaten").unwrap();
        assert!(consent.bounds().unwrap().y1 < 0.);
        assert!(app.ai_ready() && !app.include_cv && app.pending.is_none());
    }
    Ok(())
}
