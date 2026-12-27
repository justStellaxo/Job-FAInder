use super::*;

/// Check the painted text, including vertical clipping by either fixed bar.
fn painted<'a>(out: &'a FullOutput, prefix: &str) -> &'a egui::epaint::TextShape {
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
fn welcome_explains_the_copy_before_choosing_an_old_database() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = App::new(Store::open(dir.path())?, false)?;
    let ctx = egui::Context::default();
    style(&ctx);
    let out = settled(&mut app, &ctx, MINIMUM);
    let button = painted(&out, "Alte Datenbank importieren");
    let hint = painted(
        &out,
        "Beende die alte Version und wähle eine Kopie ihrer Datenbank.",
    );
    assert!(button.visual_bounding_rect().bottom() < hint.visual_bounding_rect().top());
    Ok(())
}

#[test]
fn zoomed_settings_show_the_scope_and_warning_with_the_focused_backup_button() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    ctx.style_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
    app.status.clear();
    press(&mut app, &ctx, ZOOMED, Modifiers::COMMAND, Key::Num7);
    let out = settled(&mut app, &ctx, ZOOMED);
    assert_nothing_cut(&out, "Einstellungen");
    let button = "Sicherung aller Profile erstellen";
    assert_eq!(focused(&ctx, &out).2, button);
    let mut y = 0.;
    for label in [
        "Einstellungen",
        "JobFINDER sichert alle Profile",
        "Die Datei ist unverschlüsselt",
        "Erst nach Prüfung und Bestätigung",
        button,
    ] {
        let rect = painted(&out, label).visual_bounding_rect();
        assert!(rect.top() >= y, "{label}: {rect:?}");
        y = rect.bottom();
    }
    Ok(())
}

#[test]
fn fresh_results_emphasise_unclear_sending_like_the_application_list() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    let entry = app
        .w
        .entries
        .values_mut()
        .find(|e| e.job.title == "Rust Developer")
        .unwrap();
    entry.status = "Versand prüfen".into();
    let results = settled(&mut app, &ctx, MINIMUM);
    let warning = &painted(&results, "Versand prüfen").galley.job.sections[0].format;
    let fresh = &painted(&results, "neu gefunden").galley.job.sections[0].format;
    assert_eq!(warning.color, ctx.style().visuals.warn_fg_color);
    assert_eq!(fresh.color, design::MUTED);
    assert!(warning.font_id.size > fresh.font_id.size);
    app.open_page(Page::Applications);
    let applications = settled(&mut app, &ctx, MINIMUM);
    let reference = &painted(&applications, "Versand prüfen").galley.job.sections[0].format;
    assert_eq!(warning.font_id, reference.font_id);
    assert_eq!(warning.color, reference.color);
    Ok(())
}

#[test]
fn notice_actions_stay_together_and_zoomed_dismissal_preserves_the_page() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    let keys = app.w.runs[0].keys.clone();
    app.run = Some(Run {
        time: "27.12.2026 10:00".into(),
        scheduled: true,
        fresh: keys.clone(),
        keys,
        ..Default::default()
    });
    app.save_run(None)?;
    app.status.clear();
    let dismiss = "Hinweis ausblenden";
    for (page, size) in [(Page::Search, MINIMUM), (Page::History, ZOOMED)] {
        app.open_page(page);
        let out = settled(&mut app, &ctx, size);
        let open = painted(&out, "Neue Stellen ansehen");
        let hide = painted(&out, dismiss);
        assert_eq!(open.pos.y, hide.pos.y);
        if size == ZOOMED {
            assert_eq!(open.galley.text(), "Neue Stellen ansehen (3)");
            let action = find(&out, "Neue Stellen ansehen").unwrap();
            assert_eq!(action.live(), Some(accesskit::Live::Polite));
            assert!(action.description().unwrap().contains("27.12.2026 10:00"));
        }
    }
    press_at(&mut app, &ctx, ZOOMED, dismiss);
    assert!(find(&settled(&mut app, &ctx, ZOOMED), dismiss).is_none());
    assert_eq!(app.page, Page::History);
    assert!(!app.db.load(app.id)?.runs[0].unread);
    Ok(())
}
