use super::*;

/// Count a paragraph only if it was painted in full inside the scrolling area.
fn visible<'a>(out: &'a FullOutput, prefix: &str) -> &'a egui::epaint::TextShape {
    out.shapes
        .iter()
        .find_map(|s| match &s.shape {
            Shape::Text(t)
                if t.galley.text().starts_with(prefix)
                    && s.clip_rect.contains_rect(t.visual_bounding_rect()) =>
            {
                Some(t)
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("Nicht vollständig sichtbar: {prefix}"))
}

#[test]
fn empty_proof_keeps_the_month_and_next_action_visible_after_the_shortcut() -> Result<()> {
    for demo in [false, true] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = demo_app(dir.path())?;
        ctx.style_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
        if demo {
            app.w.entries.values_mut().next().unwrap().status = "Beworben".into();
            app.w.runs[0].scheduled = true;
            app.w.runs[0].unread = true;
            app.schedule = schedule::State::load(&app.w);
        }
        app.status.clear();
        press(&mut app, &ctx, ZOOMED, Modifiers::COMMAND, Key::Num4);
        let out = settled(&mut app, &ctx, ZOOMED);
        assert_eq!(focused(&ctx, &out).2, "Monat");
        let heading = visible(&out, "Noch keine bestätigte Bewerbung");
        let hint = visible(&out, "Markiere eine versandte Bewerbung");
        let month = visible(&out, "Alle Monate");
        let action = visible(&out, "Bewerbungen ansehen");
        assert!(heading.pos.y < hint.pos.y && hint.pos.y < action.pos.y);
        assert!(month.visual_bounding_rect().right() < action.visual_bounding_rect().left());
        assert!(find(&out, "Als PDF speichern").is_none());
        press(&mut app, &ctx, ZOOMED, Modifiers::NONE, Key::Tab);
        assert_eq!(
            focused(&ctx, &settled(&mut app, &ctx, ZOOMED)).2,
            "Bewerbungen ansehen"
        );
        press(&mut app, &ctx, ZOOMED, Modifiers::NONE, Key::Enter);
        assert_eq!(app.page, Page::Applications);
        app.open_page(Page::Report);
        let full = settled(&mut app, &ctx, NORMAL);
        let notice = visible(&full, "Eigene Übersicht aus den Einträgen dieses Profils.");
        assert!(
            notice
                .galley
                .text()
                .contains("Welche Form eine Behörde verlangt")
        );
        if demo {
            visible(&full, "1 Beispiel aus der Offline-Demo");
        }
    }
    Ok(())
}

#[test]
fn skill_selection_is_explained_before_the_first_box_and_leaves_the_cv_intact() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    let cv = app.w.profile.cv.clone();
    app.open_page(Page::Resume);
    let size = egui::vec2(425., 1300.);
    press_at(&mut app, &ctx, size, "Kenntnisse prüfen");
    let out = settled(&mut app, &ctx, size);
    let confirmed = visible(&out, "Der Lebenslauftext ist bereits bestätigt.");
    let voluntary = visible(
        &out,
        "Die Auswahl ist freiwillig und ändert deinen Lebenslauf nicht.",
    );
    let skill = visible(&out, "Rust");
    assert!(confirmed.pos.y < voluntary.pos.y && voluntary.pos.y < skill.pos.y);
    visible(&out, "Alle erkannten Kenntnisse bestätigen (2 offen)");
    assert!(app.w.profile.confirmed.is_empty());
    press_at(&mut app, &ctx, size, "Rust");
    let profile = app.db.load(app.id)?.profile;
    assert_eq!(profile.confirmed, ["Rust"]);
    assert_eq!(profile.cv, cv);
    Ok(())
}

#[test]
fn long_cv_and_proof_details_wrap_without_losing_the_end_of_the_text() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    ctx.style_mut(|s| s.animation_time = 0.);
    let text = format!(
        "{}Schlusswort",
        "Tätigkeit im Team mit verschiedenen Aufgaben. ".repeat(9)
    );
    app.w.profile.cv.clone_from(&text);
    let entry = app.w.entries.values_mut().next().unwrap();
    entry.status = "Beworben".into();
    entry.job.source = "Manuell".into();
    entry.applied_on = "2026-12-01".into();
    entry.channel.clone_from(&text);
    entry.origin = "Aushang".into();
    for page in [Page::Resume, Page::Report] {
        app.open_page(page);
        if page == Page::Resume {
            press_at(&mut app, &ctx, NORMAL, "Ausgelesener Text");
        }
        for width in [1650., 425.] {
            let size = egui::vec2(width, 2500.);
            let out = settled(&mut app, &ctx, size);
            assert_nothing_cut(&out, "Langer Absatz");
            let paragraph = out
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    Shape::Text(t)
                        if t.galley.text().contains(&text)
                            && s.clip_rect.contains_rect(t.visual_bounding_rect()) =>
                    {
                        Some(t)
                    }
                    _ => None,
                })
                .expect("Vollständiger Absatz einschließlich Schlusswort");
            let rect = paragraph.visual_bounding_rect();
            assert!(
                rect.width() <= 752. && paragraph.galley.rows.len() > 1,
                "{page:?}: {rect:?}"
            );
        }
    }
    Ok(())
}
