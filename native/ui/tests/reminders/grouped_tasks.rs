//! A second task can predate the grouping, even without a reminder date.
use super::*;
use chrono::{Days, Local};

const TALL: egui::Vec2 = egui::vec2(1180., 4400.);
const BACK: &str = "← Zu Aufgaben und Terminen";

fn grouped(app: &mut App) -> Result<[String; 2]> {
    create(app, "Mitte")?;
    let keys = two_sources(app)?;
    for key in &keys {
        app.w.entries.get_mut(key).unwrap().follow_up.clear();
        app.save(key)?;
    }
    Ok(keys)
}

fn agenda(app: &mut App, ctx: &egui::Context) {
    app.open_page(Page::Applications);
    press_at(app, ctx, TALL, "Aufgaben und Termine");
    press_at(app, ctx, TALL, "Aufgaben");
}

fn visible(app: &mut App, ctx: &egui::Context, first: &str, second: bool) {
    let out = screen(app, ctx);
    assert!(find(&out, first).is_some());
    assert_eq!(find(&out, "Unterlagen · Assistenz").is_some(), second);
    assert!(app.error.is_empty(), "{}", app.error);
}

#[test]
fn undated_tasks_survive_notes_and_a_split_but_yield_to_a_shared_edit() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let ctx = egui::Context::default();
    style(&ctx);
    let mut app = start(dir.path())?;
    let [a, b] = grouped(&mut app)?;
    assert!(find(&screen(&mut app, &ctx), "Unterlagen · Assistenz").is_none());
    agenda(&mut app, &ctx);
    visible(&mut app, &ctx, "Rückruf · Assistenz", true);
    press_at(&mut app, &ctx, TALL, "Unterlagen · Assistenz");
    assert_eq!(app.selected.as_ref(), Some(&b));
    assert!(
        frame_of(TALL.y, &mut app, &ctx, vec![])
            .iter()
            .any(|(s, _)| s.contains("Weitere Aufgabe bei Arbeitnow")
                && s.contains("ohne Datum · Unterlagen"))
    );
    replace_field(&mut app, &ctx, "Notizen", "Gemeinsame Notiz");
    assert_eq!(app.w.entries[&a].notes, "Gemeinsame Notiz");
    press_at(&mut app, &ctx, TALL, BACK);
    visible(&mut app, &ctx, "Rückruf · Assistenz", true);
    let update = screen(&mut app, &ctx)
        .platform_output
        .accesskit_update
        .unwrap();
    assert!(update.nodes.iter().any(|(id, node)| {
        *id == update.focus
            && node
                .label()
                .is_some_and(|s| s.starts_with("Unterlagen · Assistenz"))
    }));
    press_at(&mut app, &ctx, TALL, "Rückruf · Assistenz");
    replace_field(&mut app, &ctx, "Nächste Aufgabe", "Vertrag prüfen");
    app.finish_typing();
    let saved = app.db.load(app.id)?;
    assert_eq!(saved.entries[&a].next_task, "Vertrag prüfen");
    assert_eq!(saved.entries[&b].next_task, "Unterlagen");
    assert_eq!(
        saved.entries[&a].shared_follow_up.get(&b),
        Some(&saved.entries[&b].follow_up_revision)
    );
    drop(app);
    let mut app = start(dir.path())?;
    agenda(&mut app, &ctx);
    visible(&mut app, &ctx, "Vertrag prüfen · Assistenz", false);
    press_at(&mut app, &ctx, TALL, "Vertrag prüfen · Assistenz");
    press_at(&mut app, &ctx, TALL, "Gehört nicht zusammen");
    press_at(&mut app, &ctx, TALL, BACK);
    visible(&mut app, &ctx, "Vertrag prüfen · Assistenz", true);
    let saved = app.db.load(app.id)?;
    assert_eq!(saved.group(&b).len(), 1);
    assert_eq!(saved.entries[&b].notes, "Notiz Arbeitnow");
    Ok(())
}

#[test]
fn moving_and_completing_a_second_undated_task_never_changes_the_first() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let ctx = egui::Context::default();
    style(&ctx);
    let mut app = start(dir.path())?;
    let [a, b] = grouped(&mut app)?;
    agenda(&mut app, &ctx);
    press_at(&mut app, &ctx, TALL, "Auf morgen · Unterlagen · Assistenz");
    visible(&mut app, &ctx, "Rückruf · Assistenz", true);
    let tomorrow = Local::now().date_naive() + Days::new(1);
    let saved = app.db.load(app.id)?;
    assert_eq!(saved.entries[&b].follow_up, tomorrow.to_string());
    assert!(saved.entries[&a].follow_up.is_empty());
    press_at(&mut app, &ctx, TALL, "Erledigt · Unterlagen · Assistenz");
    visible(&mut app, &ctx, "Rückruf · Assistenz", false);
    let saved = app.db.load(app.id)?;
    assert!(saved.entries[&b].follow_up.is_empty() && saved.entries[&b].next_task.is_empty());
    assert_eq!(saved.entries[&a].next_task, "Rückruf");
    assert!(saved.entries[&a].activity.is_empty());
    Ok(())
}

#[test]
fn a_superseded_undated_task_never_leaves_a_phantom_application() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let ctx = egui::Context::default();
    style(&ctx);
    let mut app = start(dir.path())?;
    let [a, b] = grouped(&mut app)?;
    // Neither entry has a saved application, a draft or an appointment.
    for key in [&a, &b] {
        app.w.entries.get_mut(key).unwrap().status = "Neu".into();
        app.save(key)?;
    }
    app.open_page(Page::Results);
    app.select(Some(a.clone()));
    replace_field(&mut app, &ctx, "Nächste Aufgabe", "");
    drop(app);
    let mut app = start(dir.path())?;
    app.open_page(Page::Applications);
    screen(&mut app, &ctx);
    assert_eq!(app.row_count(), 0);
    assert_eq!(app.w.entries[&b].next_task, "Unterlagen");
    agenda(&mut app, &ctx);
    assert!(
        frame_of(TALL.y, &mut app, &ctx, vec![])
            .iter()
            .any(|(s, _)| s == "Keine offenen Aufgaben")
    );
    Ok(())
}

#[test]
fn a_note_cannot_revive_an_undated_task_but_an_independent_application_can() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let ctx = egui::Context::default();
    style(&ctx);
    let mut app = start(dir.path())?;
    let [a, b] = grouped(&mut app)?;
    app.open_page(Page::Results);
    app.select(Some(a.clone()));
    replace_field(&mut app, &ctx, "Nächste Aufgabe", "Vertrag prüfen");
    let original = app.w.entries[&b].job.clone();
    let mut other = original.clone();
    other.title = "Buchhaltung".into();
    app.w.add(other, None);
    assert_eq!(app.w.group(&b).len(), 1);
    app.w.entries.get_mut(&b).unwrap().tracking_revision = 30;
    app.select(Some(b.clone()));
    replace_field(&mut app, &ctx, "Notizen", "Eigene Notiz");
    app.w.add(original, None);
    assert_eq!(app.w.tracker(&b), a);
    // Both postings turn out to refer to real submissions. From now on
    // their tasks are independent even if a past shared edit exists.
    for key in [&a, &b] {
        details::set_status(app.w.entries.get_mut(key).unwrap(), "Beworben");
        app.save(key)?;
    }
    drop(app);
    let mut app = start(dir.path())?;
    assert!(app.w.separate_applications(&a));
    agenda(&mut app, &ctx);
    visible(&mut app, &ctx, "Vertrag prüfen · Assistenz", true);
    press_at(&mut app, &ctx, TALL, "Unterlagen · Assistenz");
    replace_field(&mut app, &ctx, "Nächste Aufgabe", "Rückmeldung prüfen");
    press_at(&mut app, &ctx, TALL, BACK);
    visible(&mut app, &ctx, "Vertrag prüfen · Assistenz", false);
    assert!(find(&screen(&mut app, &ctx), "Rückmeldung prüfen · Assistenz").is_some());
    let saved = app.db.load(app.id)?;
    assert_eq!(saved.entries[&b].next_task, "Rückmeldung prüfen");
    assert_eq!(saved.entries[&a].next_task, "Vertrag prüfen");
    Ok(())
}
