//! Exercise the real page, focus order and clipping, including a very long CV.
use super::*;

fn visible_actions(out: &FullOutput, primary: &str, documents: &str) {
    for label in [primary, "Zum Kontakt", documents] {
        let button = find(out, label).unwrap_or_else(|| panic!("{label} fehlt"));
        assert_eq!(button.role(), Role::Button, "{label}");
        assert!(!button.is_disabled(), "{label}");
        let b = button.bounds().unwrap();
        let bounds = Rect::from_min_max(
            egui::pos2(b.x0 as f32, b.y0 as f32),
            egui::pos2(b.x1 as f32, b.y1 as f32),
        );
        assert!(
            out.shapes.iter().any(|s| matches!(&s.shape, Shape::Text(t)
            if t.galley.text() == label && s.clip_rect.contains_rect(bounds))),
            "{label} abgeschnitten: {bounds:?}"
        );
    }
}

fn expect_focus(app: &mut App, ctx: &egui::Context, size: Vec2, expected: &str) {
    // After a scroll, egui stores the new hit rectangles one frame later.
    output(app, ctx, size, vec![]);
    let out = settled(app, ctx, size);
    let (_, _, label) = focused(ctx, &out);
    assert_eq!(label, expected, "{size:?}");
    let id = ctx.memory(|m| m.focused()).unwrap();
    let control = ctx.read_response(id).unwrap();
    assert_eq!(control.interact_rect, control.rect, "{expected} · {size:?}");
}

#[test]
fn resume_links_bypass_expanded_text_and_keep_edits_in_the_active_profile() -> Result<()> {
    for size in [ZOOMED, MINIMUM, NORMAL] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = demo_app(dir.path())?;
        ctx.style_mut(|s| {
            s.scroll_animation = egui::style::ScrollAnimation::none();
            s.animation_time = 0.;
        });
        let owner = app.id;
        let cv = "Rust und SQL\n".repeat(90);
        app.w.profile.cv = cv.clone();
        app.persist_profile()?;
        app.db
            .add_document(owner, &mut app.w.profile, "Kurs.pdf", b"A")?;
        app.open_page(Page::Resume);
        // Open the contact editor, then return to the header without closing it.
        press_at(&mut app, &ctx, size, "Zum Kontakt");
        press(&mut app, &ctx, size, Modifiers::COMMAND, Key::Num5);
        expect_focus(&mut app, &ctx, size, "Lebenslauf ersetzen");
        press_at(&mut app, &ctx, size, "Ausgelesener Text");
        let out = settled(&mut app, &ctx, size);
        visible_actions(&out, "Lebenslauf ersetzen", "Anlagen (1)");
        assert!(find(&out, "Vorname").unwrap().bounds().unwrap().y0 > 1000.);
        press_at(&mut app, &ctx, size, "Zum Kontakt");
        expect_focus(&mut app, &ctx, size, "Vorname");
        assert!(typing(&ctx));
        app.approved = true;
        output(&mut app, &ctx, size, vec![Input::Text("Alex".into())]);
        assert!(!app.approved);
        app.finish_typing();
        assert_eq!(app.db.load(owner)?.profile.contact.first, "Alex");

        press(&mut app, &ctx, size, Modifiers::SHIFT, Key::Tab);
        expect_focus(&mut app, &ctx, size, "Zum Anfang");
        press(&mut app, &ctx, size, Modifiers::NONE, Key::Enter);
        expect_focus(&mut app, &ctx, size, "Lebenslauf ersetzen");
        press_at(&mut app, &ctx, size, "Anlagen (1)");
        expect_focus(&mut app, &ctx, size, "Anlage hinzufügen");
        assert!(!app.busy());
        press(&mut app, &ctx, size, Modifiers::NONE, Key::Tab);
        expect_focus(&mut app, &ctx, size, "Anlage 1");
        output(&mut app, &ctx, size, vec![Input::Text("Neu".into())]);
        app.finish_typing();
        assert!(
            app.db.load(owner)?.profile.documents[0]
                .name
                .contains("Neu")
        );

        app.new_name = "Zweites Profil".into();
        app.create()?;
        app.open_page(Page::Resume);
        let out = settled(&mut app, &ctx, size);
        visible_actions(&out, "Lebenslauf laden", "Anlagen (0)");
        assert!(app.w.profile.contact.first.is_empty());
        assert!(!typing(&ctx));
        app.switch(owner)?;
        app.open_page(Page::Resume);
        // The first pass requests the start position for this returning profile.
        output(&mut app, &ctx, size, vec![]);
        let out = settled(&mut app, &ctx, size);
        visible_actions(&out, "Lebenslauf ersetzen", "Anlagen (1)");
        assert_eq!(app.w.profile.cv, cv);
        assert_eq!(app.w.profile.contact.first, "Alex");
    }
    Ok(())
}

#[test]
fn resume_jumps_by_keyboard_need_no_cv_and_preserve_the_posting_return() -> Result<()> {
    for size in [ZOOMED, MINIMUM] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = demo_app(dir.path())?;
        ctx.style_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
        app.w.profile.cv.clear();
        app.persist_profile()?;
        press_at(&mut app, &ctx, NORMAL, "Rust Developer");
        let key = app.selected.clone().unwrap();
        app.resume_from_posting(&key);
        let back = "← Zurück zu Rust Developer";
        expect_focus(&mut app, &ctx, size, back);
        for (tabs, link, target) in [
            (2, "Zum Kontakt", "Vorname"),
            (3, "Anlagen (0)", "Anlage hinzufügen"),
        ] {
            for _ in 0..tabs {
                press(&mut app, &ctx, size, Modifiers::NONE, Key::Tab);
            }
            expect_focus(&mut app, &ctx, size, link);
            press(&mut app, &ctx, size, Modifiers::NONE, Key::Enter);
            expect_focus(&mut app, &ctx, size, target);
            assert!(!app.approved && !app.busy());
            press(&mut app, &ctx, size, Modifiers::SHIFT, Key::Tab);
            expect_focus(&mut app, &ctx, size, "Zum Anfang");
            press(&mut app, &ctx, size, Modifiers::NONE, Key::Enter);
            expect_focus(&mut app, &ctx, size, back);
        }
        press(&mut app, &ctx, size, Modifiers::NONE, Key::Enter);
        assert_eq!(app.selected.as_ref(), Some(&key));
        assert_eq!(app.w.entries[&key].status, "Neu");
        assert!(app.w.entries[&key].draft.is_empty() && app.w.profile.cv.is_empty());
    }
    Ok(())
}

#[test]
fn moving_between_resume_sections_cancels_destructive_choices() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    ctx.style_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
    app.db
        .add_document(app.id, &mut app.w.profile, "Kurs.pdf", b"A")?;
    let cv = app.w.profile.cv.clone();
    press(&mut app, &ctx, ZOOMED, Modifiers::COMMAND, Key::Num5);
    expect_focus(&mut app, &ctx, ZOOMED, "Lebenslauf ersetzen");
    press(&mut app, &ctx, ZOOMED, Modifiers::NONE, Key::Enter);
    expect_focus(&mut app, &ctx, ZOOMED, "Neue Datei wählen");
    press(&mut app, &ctx, ZOOMED, Modifiers::NONE, Key::Tab);
    expect_focus(&mut app, &ctx, ZOOMED, "Nicht ersetzen");
    press(&mut app, &ctx, ZOOMED, Modifiers::NONE, Key::Enter);
    expect_focus(&mut app, &ctx, ZOOMED, "Lebenslauf ersetzen");

    let size = egui::vec2(1180., 3000.);
    press_at(&mut app, &ctx, size, "Lebenslauf, Bestätigungen");
    press_at(&mut app, &ctx, size, "Auch Zeugnisse");
    assert!(app.confirm_delete && app.erase.documents);
    press_at(&mut app, &ctx, size, "Anlagen (1)");
    assert!(!app.confirm_delete && !app.erase.documents);
    press_at(&mut app, &ctx, size, "Löschen: Kurs.pdf");
    assert!(
        find(
            &settled(&mut app, &ctx, size),
            "Endgültig löschen: Kurs.pdf"
        )
        .is_some()
    );
    press_at(&mut app, &ctx, size, "Zum Kontakt");
    expect_focus(&mut app, &ctx, size, "Vorname");
    assert!(find(&settled(&mut app, &ctx, size), "Endgültig löschen").is_none());
    let saved = app.db.load(app.id)?;
    assert_eq!(saved.profile.cv, cv);
    assert_eq!(saved.profile.documents[0].name, "Kurs.pdf");
    Ok(())
}

fn compact_resume(out: &FullOutput, has_cv: bool) {
    for label in ["Zum Kontakt", "Anlagen (", "Profil einfügen"] {
        assert_eq!(find(out, label).unwrap().role(), Role::Button, "{label}");
    }
    assert_eq!(find(out, "Kenntnisse prüfen").is_some(), has_cv);
    assert!(find(out, "Anlage hinzufügen").is_none());
    assert!(find(out, "Rust").is_none());
    assert!(find(out, "Zum Anfang").is_none());
    assert!(
        nodes(out)
            .values()
            .all(|n| !matches!(n.role(), Role::TextInput | Role::MultilineTextInput))
    );
    assert!(unnamed(out).is_empty());
}

#[test]
fn compact_resume_only_opens_the_requested_fields_and_returns_by_keyboard() -> Result<()> {
    for size in [ZOOMED, MINIMUM, NORMAL] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = demo_app(dir.path())?;
        ctx.style_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
        app.db
            .add_document(app.id, &mut app.w.profile, "Kurs.pdf", b"A")?;
        press(&mut app, &ctx, size, Modifiers::COMMAND, Key::Num5);
        for (link, target, hidden) in [
            (
                "Zum Kontakt",
                "Vorname",
                ["Anlage hinzufügen", "Kenntnis ergänzen"],
            ),
            (
                "Anlagen (1)",
                "Anlage hinzufügen",
                ["Vorname", "Kenntnis ergänzen"],
            ),
            (
                "Kenntnisse prüfen",
                "Rust",
                ["Vorname", "Anlage hinzufügen"],
            ),
        ] {
            expect_focus(&mut app, &ctx, size, "Lebenslauf ersetzen");
            compact_resume(&settled(&mut app, &ctx, size), true);
            assert_eq!(
                find(&settled(&mut app, &ctx, size), link)
                    .unwrap()
                    .is_expanded(),
                Some(false)
            );
            tab_to(&mut app, &ctx, size, link);
            press(&mut app, &ctx, size, Modifiers::NONE, Key::Enter);
            expect_focus(&mut app, &ctx, size, target);
            let out = settled(&mut app, &ctx, size);
            assert!(unnamed(&out).is_empty());
            assert_eq!(find(&out, link).unwrap().is_expanded(), Some(true));
            for label in hidden {
                assert!(find(&out, label).is_none(), "{label}");
            }
            assert!(app.w.profile.confirmed.is_empty() && !app.busy());
            press(&mut app, &ctx, size, Modifiers::SHIFT, Key::Tab);
            expect_focus(&mut app, &ctx, size, "Zum Anfang");
            press(&mut app, &ctx, size, Modifiers::NONE, Key::Enter);
        }
        expect_focus(&mut app, &ctx, size, "Lebenslauf ersetzen");
        compact_resume(&settled(&mut app, &ctx, size), true);
        let profile = app.db.load(app.id)?.profile;
        assert!(profile.confirmed.is_empty() && profile.contact.first.is_empty());
        assert_eq!(profile.documents[0].name, "Kurs.pdf");
    }
    Ok(())
}

#[test]
fn compact_resume_keeps_paste_and_manual_skills_reachable_without_any_suggestions() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    ctx.style_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
    app.w.profile.cv.clear();
    app.persist_profile()?;
    app.navigate(Page::Resume, true);
    compact_resume(&settled(&mut app, &ctx, NORMAL), false);
    press_at(&mut app, &ctx, NORMAL, "Zum Kontakt");
    expect_focus(&mut app, &ctx, NORMAL, "Vorname");
    press_at(&mut app, &ctx, NORMAL, "Profil einfügen");
    expect_focus(&mut app, &ctx, NORMAL, "Profiltext");
    press_at(&mut app, &ctx, NORMAL, "Abbrechen");
    expect_focus(&mut app, &ctx, NORMAL, "Lebenslauf laden");
    compact_resume(&settled(&mut app, &ctx, NORMAL), false);

    app.w.profile.cv = "Seit 2018 Korbflechten in der Werkstatt".into();
    app.persist_profile()?;
    tab_to(&mut app, &ctx, ZOOMED, "Kenntnisse prüfen");
    press(&mut app, &ctx, ZOOMED, Modifiers::NONE, Key::Enter);
    expect_focus(&mut app, &ctx, ZOOMED, "Kenntnis ergänzen");
    output(
        &mut app,
        &ctx,
        ZOOMED,
        vec![Input::Text("Korbflechten".into())],
    );
    assert!(
        find(
            &settled(&mut app, &ctx, ZOOMED),
            "Diese Kenntnis bestätigen"
        )
        .is_some()
    );
    app.open_page(Page::Search);
    app.navigate(Page::Resume, true);
    expect_focus(&mut app, &ctx, ZOOMED, "Lebenslauf ersetzen");
    compact_resume(&settled(&mut app, &ctx, ZOOMED), true);
    assert!(app.db.load(app.id)?.profile.confirmed.is_empty());
    Ok(())
}

#[test]
fn compact_resume_offers_skill_review_once_after_a_file_import() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    app.open_page(Page::Resume);
    let path = dir.path().join("Kurzprofil.txt");
    std::fs::write(&path, "Entwicklung mit Rust und SQL")?;
    app.import_cv(&path);
    finish(&mut app)?;
    let out = settled(&mut app, &ctx, NORMAL);
    assert_eq!(find(&out, "Rust").unwrap().role(), Role::CheckBox);
    assert!(find(&out, "Vorname").is_none());
    assert!(find(&out, "Anlage hinzufügen").is_none());
    app.open_page(Page::Results);
    app.open_page(Page::Resume);
    compact_resume(&settled(&mut app, &ctx, NORMAL), true);
    assert!(app.db.load(app.id)?.profile.confirmed.is_empty());
    Ok(())
}
