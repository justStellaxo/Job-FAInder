use super::*;

/// Keep all timestamps identical. Time alone cannot identify a saved run.
fn save_run(app: &mut App, query: &str, title: &str, scheduled: bool) -> Result<()> {
    let key = app
        .w
        .entries
        .iter()
        .find(|(_, e)| e.job.title == title)
        .unwrap()
        .0
        .clone();
    app.run = Some(Run {
        time: "27.12.2026 10:00".into(),
        query: query.into(),
        scheduled,
        fresh: if scheduled { vec![key.clone()] } else { vec![] },
        keys: vec![key],
        ..Default::default()
    });
    app.save_run(None)
}

fn action(app: &mut App, ctx: &egui::Context, size: Vec2, label: &str, query: &str) -> NodeId {
    // Allow egui to update hit rectangles after the scroll to an older run.
    output(app, ctx, size, vec![]);
    let out = settled(app, ctx, size);
    if app.page == Page::Results && size == ZOOMED {
        assert!(out.shapes.iter().any(|s| matches!(&s.shape, Shape::Text(t)
            if t.galley.text().contains("10:00")
                && s.clip_rect.contains_rect(t.visual_bounding_rect()))));
    }
    let (id, role, name) = focused(ctx, &out);
    assert_eq!((role, name.as_str()), (Role::Button, label));
    let tree = nodes(&out);
    let description = tree[&id].description().unwrap_or_default();
    assert!(
        description.contains(query) && description.contains("10:00"),
        "{description}"
    );
    let r = ctx
        .read_response(ctx.memory(|m| m.focused().unwrap()))
        .unwrap();
    assert!(r.interact_rect.contains_rect(r.rect), "{query} · {r:?}");
    id
}

#[test]
fn empty_fresh_results_return_to_the_same_runs_available_action() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    ctx.style_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
    save_run(&mut app, "Technik", "Rust Developer", false)?;
    app.filter = Filter {
        run: Some(0),
        fresh: true,
        ..Default::default()
    };
    press(&mut app, &ctx, ZOOMED, Modifiers::COMMAND, Key::Num2);
    tab_to(&mut app, &ctx, ZOOMED, "Suchverlauf ansehen");
    press(&mut app, &ctx, ZOOMED, Modifiers::NONE, Key::Enter);
    assert_eq!(app.page, Page::History);
    action(&mut app, &ctx, ZOOMED, "Treffer anzeigen", "Technik");
    Ok(())
}

#[test]
fn older_runs_continue_at_the_first_added_run_and_return_to_the_original_action() -> Result<()> {
    for size in [ZOOMED, MINIMUM] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = demo_app(dir.path())?;
        ctx.style_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
        app.w.profile.schedule.min_score = 0;
        save_run(&mut app, "Technik", "Rust Developer", true)?;
        for n in 1..=15 {
            save_run(&mut app, &format!("Analyse {n}"), "Data Analyst", false)?;
        }
        press(&mut app, &ctx, size, Modifiers::COMMAND, Key::Num6);
        tab_to(&mut app, &ctx, size, "Ältere Läufe zeigen");
        press(&mut app, &ctx, size, Modifiers::NONE, Key::Enter);
        action(&mut app, &ctx, size, "Treffer anzeigen", "Technik");
        press(&mut app, &ctx, size, Modifiers::NONE, Key::Tab);
        let fresh = "Nur neue Treffer anzeigen";
        let original = action(&mut app, &ctx, size, fresh, "Technik");
        press(&mut app, &ctx, size, Modifiers::NONE, Key::Enter);
        assert_eq!(
            (app.page, app.filter.run, app.filter.fresh),
            (Page::Results, Some(15), true)
        );
        action(&mut app, &ctx, size, "← Zum Verlauf", "Technik");
        tab_to(&mut app, &ctx, size, "Nur neu in diesem Lauf");
        press(&mut app, &ctx, size, Modifiers::NONE, Key::Space);
        assert!(!app.filter.fresh);
        tab_to(&mut app, &ctx, size, "Rust Developer");
        press(&mut app, &ctx, size, Modifiers::NONE, Key::Enter);
        assert!(app.selected.is_some());
        press(&mut app, &ctx, size, Modifiers::NONE, Key::Enter);
        assert!(app.selected.is_none());
        assert_eq!(
            focused(&ctx, &settled(&mut app, &ctx, size)).2,
            "Rust Developer"
        );
        press(&mut app, &ctx, size, Modifiers::COMMAND, Key::Num6);
        assert_eq!(action(&mut app, &ctx, size, fresh, "Technik"), original);
        assert!(app.db.load(app.id)?.runs[15].unread);
        assert!(app.schedule.has_notice());
    }
    Ok(())
}

#[test]
fn a_scheduled_prepend_moves_the_return_target_beyond_the_first_history_page() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    ctx.style_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
    save_run(&mut app, "Technik", "Rust Developer", false)?;
    for _ in 1..15 {
        save_run(&mut app, "Analyse", "Data Analyst", false)?;
    }
    press(&mut app, &ctx, ZOOMED, Modifiers::COMMAND, Key::Num6);
    for _ in 1..15 {
        press(&mut app, &ctx, ZOOMED, Modifiers::NONE, Key::Tab);
    }
    press(&mut app, &ctx, ZOOMED, Modifiers::NONE, Key::Enter);
    assert_eq!((app.page, app.filter.run), (Page::Results, Some(14)));
    app.w.profile.schedule.min_score = 0;
    save_run(&mut app, "Technik", "Data Analyst", true)?;
    assert_eq!(app.filter.run, Some(15));
    action(&mut app, &ctx, ZOOMED, "← Zum Verlauf", "Technik");
    press(&mut app, &ctx, ZOOMED, Modifiers::NONE, Key::Enter);
    assert_eq!(app.page, Page::History);
    action(&mut app, &ctx, ZOOMED, "Treffer anzeigen", "Technik");
    press(&mut app, &ctx, ZOOMED, Modifiers::NONE, Key::Enter);
    assert_eq!(app.filter.run, Some(15));
    assert_eq!(
        app.w.entries[app.row_at(0).unwrap()].job.title,
        "Rust Developer"
    );
    assert!(app.w.runs[0].unread);
    Ok(())
}

#[test]
fn a_removed_run_never_reveals_other_jobs_and_a_profile_switch_forgets_the_target() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    ctx.style_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
    save_run(&mut app, "Technik", "Rust Developer", false)?;
    save_run(&mut app, "Analyse", "Data Analyst", false)?;
    app.show_run(1, false);
    settled(&mut app, &ctx, MINIMUM);
    app.w.runs.remove(1);
    let out = settled(&mut app, &ctx, MINIMUM);
    assert_eq!(app.page, Page::History);
    assert!(find(&out, "Data Analyst").is_none());
    assert!(app.status.contains("nicht mehr im Verlauf"));
    action(&mut app, &ctx, MINIMUM, "Treffer anzeigen", "Analyse");
    press(&mut app, &ctx, MINIMUM, Modifiers::NONE, Key::Enter);
    press_at(&mut app, &ctx, MINIMUM, "Verlauf");
    action(&mut app, &ctx, MINIMUM, "Treffer anzeigen", "Analyse");
    press(&mut app, &ctx, MINIMUM, Modifiers::NONE, Key::Enter);
    press_at(&mut app, &ctx, MINIMUM, "← Zum Verlauf");
    app.new_name = "Anderes Profil".into();
    app.create()?;
    press(&mut app, &ctx, MINIMUM, Modifiers::COMMAND, Key::Num6);
    let out = settled(&mut app, &ctx, MINIMUM);
    assert_eq!(focused(&ctx, &out).2, "Zur Suche");
    assert!(app.w.runs.is_empty() && app.filter.run.is_none());
    assert!(find(&out, "Treffer anzeigen").is_none());
    Ok(())
}

#[test]
fn an_empty_search_reveals_its_reason_after_reading_an_old_run() -> Result<()> {
    for size in [ZOOMED, MINIMUM] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = demo_app(dir.path())?;
        ctx.style_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
        save_run(&mut app, "Technik", "Rust Developer", false)?;
        for _ in 0..15 {
            save_run(&mut app, "Analyse", "Data Analyst", false)?;
        }
        app.show_run(15, false);
        app.return_to_run();
        action(&mut app, &ctx, size, "Treffer anzeigen", "Technik");

        app.open_page(Page::Search);
        app.w.profile.query = "Pflege".into();
        app.w.profile.region = "Bonn".into();
        let mut run = Run {
            query: "Pflege · Bonn".into(),
            time: "27.12.2026 10:00".into(),
            ..Default::default()
        };
        // Group the different distances before selecting the most common reason.
        for city in ["Köln", "Düsseldorf", "Berlin"] {
            run.exclude(
                format!("Außerhalb der Zielregion: {city}"),
                "Beispiel".into(),
            );
        }
        for _ in 0..2 {
            run.exclude(
                "Suchwörter nicht vollständig im Titel".into(),
                "Beispiel".into(),
            );
        }
        app.run = Some(run);
        app.save_run(Some(Page::Search))?;
        let id = action(&mut app, &ctx, size, "Suche anpassen", "Pflege");
        let out = settled(&mut app, &ctx, size);
        let reason = "3 Stellen außerhalb der Zielregion. Prüfe Ort und Umkreis.";
        assert!(nodes(&out)[&id].description().unwrap().contains(reason));
        assert!(out.shapes.iter().any(|s| matches!(&s.shape, Shape::Text(t)
            if t.galley.text() == reason && s.clip_rect.contains_rect(t.visual_bounding_rect()))));
        assert_eq!(app.filter.run, Some(16));
        let count = app.w.runs.len();
        press(&mut app, &ctx, size, Modifiers::NONE, Key::Enter);
        assert_eq!(app.page, Page::Search);
        assert_eq!(
            focused(&ctx, &settled(&mut app, &ctx, size)).2,
            "Rolle oder Stichwörter"
        );
        assert_eq!(app.w.profile.query, "Pflege");
        assert_eq!(app.w.profile.region, "Bonn");
        assert_eq!(app.w.runs.len(), count);
        assert!(!app.busy());
    }
    Ok(())
}

#[test]
fn an_empty_search_waits_for_an_explicit_jump_while_typing() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    ctx.style_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
    app.navigate(Page::Search, true);
    let original = focused(&ctx, &settled(&mut app, &ctx, NORMAL));
    assert_eq!(original.2, "Rolle oder Stichwörter");
    let tx = crate::ui::tests::background::running(&mut app, vec![]);
    let run = app.run.as_mut().unwrap();
    run.time = "27.12.2026 10:00".into();
    run.query = "Rust · Bonn".into();
    tx.send(crate::ui::Event::Finished(false)).unwrap();
    output(&mut app, &ctx, NORMAL, vec![Input::Text("Pflege".into())]);
    assert_eq!(app.page, Page::Search);
    assert_eq!(focused(&ctx, &settled(&mut app, &ctx, NORMAL)), original);
    let query = app.w.profile.query.clone();
    assert!(query.contains("Pflege"));
    press_at(&mut app, &ctx, NORMAL, "Suchverlauf ansehen");
    action(&mut app, &ctx, NORMAL, "Suche anpassen", "Rust · Bonn");
    assert_eq!(app.w.profile.query, query);
    assert!(!app.busy());
    Ok(())
}
