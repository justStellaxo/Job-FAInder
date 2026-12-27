//! Exercise the real task links. Check keyboard focus as well as navigation.
use super::super::shell::{ZOOMED, output};
use super::*;
use chrono::{Days, Local};

const AGENDA: &str = "Aufgaben und Termine";
const BACK: &str = "← Zu Aufgaben und Terminen";
const TALL: egui::Vec2 = egui::vec2(1180., 1800.);

fn context() -> egui::Context {
    let ctx = egui::Context::default();
    style(&ctx);
    ctx.style_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
    ctx
}

fn assert_focus(app: &mut App, ctx: &egui::Context, size: egui::Vec2, text: &str) {
    output(app, ctx, size, vec![]);
    let out = output(app, ctx, size, vec![]);
    let update = out.platform_output.accesskit_update.as_ref().unwrap();
    let node = &update
        .nodes
        .iter()
        .find(|(id, _)| *id == update.focus)
        .unwrap()
        .1;
    assert!(
        node.label().is_some_and(|s| s.starts_with(text)),
        "{text} · {:?}",
        node.label()
    );
    let b = node.bounds().unwrap();
    assert!(
        b.y0 >= 0. && b.y1 <= f64::from(size.y) - 25.,
        "{text}: {b:?}"
    );
    assert!(app.error.is_empty(), "{}", app.error);
}

fn key(app: &mut App, ctx: &egui::Context, size: egui::Vec2, modifiers: Modifiers, key: Key) {
    for pressed in [true, false] {
        output(
            app,
            ctx,
            size,
            vec![Input::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            }],
        );
    }
}

#[test]
fn task_keyboard_round_trip_keeps_the_compact_application_list_and_filters() -> Result<()> {
    for size in [ZOOMED, egui::vec2(850., 590.)] {
        let dir = tempfile::tempdir()?;
        let ctx = context();
        let mut app = start(dir.path())?;
        create(&mut app, "Nord")?;
        let wanted = task(&mut app, 1, "2020-03-01", "Rückfrage")?;
        key(&mut app, &ctx, size, Modifiers::COMMAND, Key::Num3);
        let out = output(&mut app, &ctx, size, vec![]);
        let button = find(&out, AGENDA).unwrap().bounds().unwrap();
        let first = find(&out, "Stelle 1").unwrap().bounds().unwrap();
        assert!(button.x0 >= 0. && button.x1 <= f64::from(size.x));
        assert!(first.y1 <= f64::from(size.y) - 30., "{first:?}");
        output(
            &mut app,
            &ctx,
            size,
            vec![Input::Text("anderer Beruf".into())],
        );
        assert_eq!(app.filter.text, "anderer Beruf");
        key(&mut app, &ctx, size, Modifiers::SHIFT, Key::Tab);
        assert_focus(&mut app, &ctx, size, AGENDA);
        key(&mut app, &ctx, size, Modifiers::NONE, Key::Enter);
        assert_focus(&mut app, &ctx, size, "← Zu Bewerbungen");
        for _ in 0..5 {
            key(&mut app, &ctx, size, Modifiers::NONE, Key::Tab);
        }
        assert_focus(&mut app, &ctx, size, "Rückfrage");
        key(&mut app, &ctx, size, Modifiers::NONE, Key::Enter);
        assert_eq!(app.selected.as_ref(), Some(&wanted));
        assert_focus(&mut app, &ctx, size, BACK);
        key(&mut app, &ctx, size, Modifiers::NONE, Key::Enter);
        assert_focus(&mut app, &ctx, size, "Rückfrage");
        press_at(&mut app, &ctx, TALL, "← Zu Bewerbungen");
        assert_focus(&mut app, &ctx, TALL, AGENDA);
        assert_eq!(app.filter.text, "anderer Beruf");
        assert!(find(&screen(&mut app, &ctx), "Stelle 1").is_none());
    }
    Ok(())
}

#[test]
fn agenda_restores_the_exact_event_across_pages_and_after_reordering() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let ctx = context();
    let mut app = start(dir.path())?;
    create(&mut app, "Nord")?;
    let wanted = task(&mut app, 1, "", "Ohne Datum")?;
    let today = Local::now().date_naive();
    let e = app.w.entries.get_mut(&wanted).unwrap();
    e.job.details.expires = (today + Days::new(45)).to_string();
    for n in 1..=7 {
        e.appointments.push(Appointment {
            uid: Some(n),
            title: format!("Gespräch {n}"),
            time: format!("{} 10:30", today + Days::new(14 + n)),
            ..Default::default()
        });
    }
    app.save(&wanted)?;
    drop(app);
    let mut app = start(dir.path())?;
    app.open_page(Page::Applications);
    press_at(&mut app, &ctx, TALL, AGENDA);
    press_at(&mut app, &ctx, TALL, "Fristen");
    assert!(find(&screen(&mut app, &ctx), "Bewerbungsfrist").is_some());
    press_at(&mut app, &ctx, TALL, "Aufgaben");
    assert!(find(&screen(&mut app, &ctx), "Ohne Datum").is_some());
    press_at(&mut app, &ctx, TALL, "Termine");
    press_at(&mut app, &ctx, TALL, "Weitere Termine und Aufgaben");
    press_at(&mut app, &ctx, TALL, "Gespräch 6");
    assert_eq!(app.selected.as_ref(), Some(&wanted));
    press_at(&mut app, &ctx, TALL, BACK);
    assert_focus(&mut app, &ctx, TALL, "Gespräch 6");
    assert!(find(&screen(&mut app, &ctx), "Vorherige Termine und Aufgaben").is_some());
    press_at(&mut app, &ctx, TALL, "Gespräch 6");
    // Removing an earlier event changes both the page and the stored index.
    app.w
        .entries
        .get_mut(&wanted)
        .unwrap()
        .appointments
        .remove(0);
    app.save(&wanted)?;
    press_at(&mut app, &ctx, TALL, BACK);
    assert_focus(&mut app, &ctx, TALL, "Gespräch 6");
    assert!(find(&screen(&mut app, &ctx), "Vorherige Termine und Aufgaben").is_none());
    Ok(())
}

#[test]
fn search_reminder_returns_to_its_original_profile_and_page_without_mixing_tasks() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let ctx = context();
    let mut app = start(dir.path())?;
    let north = create(&mut app, "Nord")?;
    let same_key = task(&mut app, 1, "2020-02-01", "Rückruf Nord")?;
    let south = create(&mut app, "Süd")?;
    assert_eq!(task(&mut app, 1, "2020-01-01", "Rückruf Süd")?, same_key);
    for n in 2..=5 {
        task(&mut app, n, "2020-01-01", "Erinnerung")?;
    }
    app.switch(south)?;
    press_at(&mut app, &ctx, TALL, "Weitere Termine und Aufgaben");
    let row = "2020-02-01 · Rückruf Nord";
    press_at(&mut app, &ctx, TALL, row);
    assert_eq!((app.id, app.selected.as_ref()), (north, Some(&same_key)));
    assert_eq!(app.w.entries[&same_key].next_task, "Rückruf Nord");
    let back = "← Zur Suche · Profil „Süd“";
    let db = rusqlite::Connection::open(dir.path().join("workspace.sqlite3"))?;
    db.execute_batch(
        "CREATE TRIGGER full BEFORE INSERT ON entries BEGIN SELECT RAISE(ABORT,'voll'); END;",
    )?;
    app.w.entries.get_mut(&same_key).unwrap().notes = "Eigene Notiz Nord".into();
    app.unsaved.insert(same_key.clone());
    press_at(&mut app, &ctx, TALL, back);
    assert!(!app.error.is_empty());
    assert_eq!((app.id, app.selected.as_ref()), (north, Some(&same_key)));
    assert!(app.unsaved.contains(&same_key));
    db.execute_batch("DROP TRIGGER full;")?;
    press_at(&mut app, &ctx, TALL, back);
    assert_eq!((app.id, app.page), (south, Page::Search));
    assert_eq!(
        app.db.load(north)?.entries[&same_key].notes,
        "Eigene Notiz Nord"
    );
    assert!(app.w.entries[&same_key].notes.is_empty());
    assert_focus(&mut app, &ctx, TALL, row);
    assert_eq!(app.w.entries[&same_key].next_task, "Rückruf Süd");
    app.open_page(Page::Applications);
    press_at(&mut app, &ctx, TALL, AGENDA);
    let out = output(&mut app, &ctx, TALL, vec![]);
    assert!(find(&out, "Rückruf Süd").is_some());
    assert!(find(&out, "Weitere Termine und Aufgaben").is_none());
    assert!(
        !out.platform_output
            .accesskit_update
            .unwrap()
            .nodes
            .iter()
            .any(|(_, node)| {
                [node.label(), node.value()]
                    .into_iter()
                    .flatten()
                    .any(|s| s.contains("Rückruf Nord"))
            })
    );
    press_at(&mut app, &ctx, TALL, "Rückruf Süd");
    app.switch(north)?;
    assert_eq!(app.page, Page::Search);
    app.open_page(Page::Applications);
    press_at(&mut app, &ctx, TALL, "Stelle 1");
    assert!(find(&screen(&mut app, &ctx), "← Zur Liste").is_some());
    Ok(())
}
