//! Offline startup, persistence, profile changes and scheduled searches.
use super::shell::{find, press_at, screen};
use super::*;
use std::path::Path;

const WINDOW: egui::Vec2 = egui::vec2(1180., 800.);

fn start(dir: &Path) -> Result<App> {
    App::new(Store::open(dir)?, false)
}

fn create(app: &mut App, name: &str) -> Result<i64> {
    app.new_name = name.into();
    app.create()?;
    Ok(app.id)
}

fn task(app: &mut App, n: u32, day: &str, text: &str) -> Result<String> {
    let mut job = demo().remove(0);
    job.id = n.to_string();
    job.title = format!("Stelle {n}");
    let key = app.w.add(job, None).unwrap();
    let e = app.w.entries.get_mut(&key).unwrap();
    e.status = "Merkliste".into();
    e.follow_up = day.into();
    e.next_task = text.into();
    app.save(&key)?;
    Ok(key)
}

#[test]
fn startup_opens_last_profile_and_links_due_tasks_to_their_owners() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let ctx = egui::Context::default();
    style(&ctx);
    let mut app = start(dir.path())?;
    let first = create(&mut app, "Nord")?;
    let key = task(&mut app, 1, "2020-01-01", "Anrufen")?;
    let second = create(&mut app, "Süd")?;
    press_at(
        &mut app,
        &ctx,
        WINDOW,
        "Wiedervorlagen und Termine anderer Profile anzeigen",
    );
    let north = "2020-01-01 · Anrufen · Profil „Nord“ · Stelle 1";
    assert!(find(&screen(&mut app, &ctx), north).is_some());
    // Same posting key, different task and profile.
    assert_eq!(task(&mut app, 1, "2020-01-02", "Schreiben")?, key);
    let south = "2020-01-02 · Schreiben · Profil „Süd“ · Stelle 1";
    drop(app);
    assert_eq!(
        std::fs::read_to_string(dir.path().join("last-profile"))?,
        second.to_string()
    );
    let mut app = start(dir.path())?;
    assert_eq!(app.id, second);
    let out = screen(&mut app, &ctx);
    assert!(find(&out, north).is_some() && find(&out, south).is_some());
    press_at(&mut app, &ctx, WINDOW, north);
    assert_eq!((app.id, app.page), (first, Page::Applications));
    assert_eq!(app.selected.as_ref(), Some(&key));
    assert_eq!(app.w.entries[&key].next_task, "Anrufen");
    app.w.entries.get_mut(&key).unwrap().follow_up.clear();
    app.save(&key)?;
    app.switch(second)?;
    assert!(find(&screen(&mut app, &ctx), north).is_none());
    app.switch(first)?;
    drop(app);
    let mut app = start(dir.path())?;
    assert_eq!(app.id, first);
    let out = screen(&mut app, &ctx);
    assert!(find(&out, north).is_none() && find(&out, south).is_some());
    press_at(&mut app, &ctx, WINDOW, south);
    assert_eq!(app.id, second);
    assert_eq!(app.w.entries[&key].next_task, "Schreiben");
    Ok(())
}

#[test]
fn startup_pages_reach_other_profiles_and_filter_appointments() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let ctx = egui::Context::default();
    style(&ctx);
    let mut app = start(dir.path())?;
    let first = create(&mut app, "Nord")?;
    for n in 1..=5 {
        task(&mut app, n, &format!("2020-01-0{n}"), "")?;
    }
    let second = create(&mut app, "Süd")?;
    let today = chrono::Local::now().date_naive();
    for (n, status, days) in [
        (1, "Gespräch", 2),
        (2, "Gespräch", 10),
        (3, "Absage", 2),
        (4, "Zurückgezogen", 2),
        (5, "Ignoriert", 2),
    ] {
        let key = task(&mut app, n, "", "")?;
        let e = app.w.entries.get_mut(&key).unwrap();
        e.status = status.into();
        e.appointments.push(Appointment {
            title: format!("Gespräch {n}"),
            time: format!("{} 12:00", today + chrono::Days::new(days)),
            ..Default::default()
        });
        app.save(&key)?;
    }
    app.switch(first)?;
    drop(app);
    let mut app = start(dir.path())?;
    assert!(find(&screen(&mut app, &ctx), "2020-01-01 · Wiedervorlage").is_some());
    assert!(
        frame(&mut app, &ctx, vec![])
            .iter()
            .any(|(s, _)| s == "Profile mit Aufgaben oder Terminen: Nord, Süd")
    );
    press_at(&mut app, &ctx, WINDOW, "Weitere Termine und Aufgaben");
    let time = format!(
        "{} 12:00 · Gespräch 1 · Profil „Süd“",
        today + chrono::Days::new(2)
    );
    assert!(find(&screen(&mut app, &ctx), &time).is_some());
    let visible = frame(&mut app, &ctx, vec![]);
    assert!(
        visible
            .iter()
            .any(|(s, _)| s == "Fällige Wiedervorlagen und Termine: 6")
    );
    press_at(&mut app, &ctx, WINDOW, &time);
    assert_eq!(app.id, second);
    assert_eq!(
        app.w.entries[app.selected.as_ref().unwrap()].job.title,
        "Stelle 1"
    );
    Ok(())
}

#[test]
fn startup_falls_back_after_deletion_and_refreshes_on_import_and_restore() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = start(dir.path())?;
    let first = create(&mut app, "Nord")?;
    let second = create(&mut app, "Süd")?;
    task(&mut app, 2, "2020-02-02", "Rückfrage")?;
    let backup = app.db.delete(second)?;
    drop(app);
    let mut app = start(dir.path())?;
    assert_eq!(app.id, first);
    let ctx = egui::Context::default();
    style(&ctx);
    assert!(find(&screen(&mut app, &ctx), "2020-02-02").is_none());
    app.check_backup(&backup)?;
    app.restore_backup()?;
    app.page = Page::Search;
    assert!(
        find(
            &screen(&mut app, &ctx),
            "2020-02-02 · Rückfrage · Profil „Süd“"
        )
        .is_some()
    );
    let old = dir.path().join("old.db");
    rusqlite::Connection::open(&old)?
        .execute_batch(&include_str!("../../store/legacy_0008.sql").replace("\r\n", "\n"))?;
    app.import_file(&old)?;
    let imported = app.id;
    assert!(imported != first && imported != second);
    drop(app);
    let app = start(dir.path())?;
    assert_eq!(app.id, imported);
    drop(app);
    std::fs::write(dir.path().join("last-profile"), "unbekannt")?;
    assert_eq!(start(dir.path())?.id, first);
    Ok(())
}

#[test]
fn scheduled_notice_survives_restart_until_opened() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let ctx = egui::Context::default();
    style(&ctx);
    let mut app = start(dir.path())?;
    create(&mut app, "Nord")?;
    let p = &mut app.w.profile;
    p.query = "Rust".into();
    p.sources = vec![Source::new("Demo", "")];
    p.schedule = Schedule {
        hours: 6,
        min_score: 60,
        last: 1,
    };
    app.scheduled()?;
    assert!(app.live.is_some() && app.pending.is_none());
    finish(&mut app)?;
    assert!(app.w.runs[0].unread);
    // A newer manual run shifts the scheduled run's position.
    app.search(vec![Source::new("Demo", "")])?;
    finish(&mut app)?;
    drop(app);
    let mut app = start(dir.path())?;
    let items = frame(&mut app, &ctx, vec![]);
    assert_eq!(
        items
            .iter()
            .filter(|(s, _)| s.starts_with("1 neue Stelle ab 60 % · geplante Suche"))
            .count(),
        1
    );
    click(&mut app, &ctx, "Neue Stellen ansehen");
    assert_eq!(
        (app.page, app.filter.run, app.filter.fresh),
        (Page::Results, Some(1), true)
    );
    drop(app);
    let mut app = start(dir.path())?;
    assert!(find(&screen(&mut app, &ctx), "Neue Stellen ansehen").is_none());
    assert!(app.w.runs.iter().all(|r| !r.unread));
    Ok(())
}

#[test]
fn pending_notices_are_profile_local_and_never_resurrect_after_retry_or_dismissal() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let ctx = egui::Context::default();
    style(&ctx);
    let mut app = start(dir.path())?;
    let first = create(&mut app, "Nord")?;
    app.w.profile.schedule.min_score = 0;
    let db = rusqlite::Connection::open(dir.path().join("workspace.sqlite3"))?;
    for n in 1..=4 {
        let key = task(&mut app, n, "", "")?;
        app.run = Some(Run {
            time: format!("Lauf {n}"),
            scheduled: true,
            keys: vec![key.clone()],
            fresh: vec![key],
            ..Default::default()
        });
        if n == 4 {
            db.execute_batch(
                "CREATE TRIGGER full BEFORE INSERT ON runs BEGIN SELECT RAISE(ABORT,'voll'); END;",
            )?;
            assert!(app.save_run(None).is_err());
            assert_eq!(app.db.load(first)?.runs.len(), 3);
            db.execute_batch("DROP TRIGGER full;")?;
        }
        app.save_all()?;
    }
    create(&mut app, "Süd")?;
    assert!(find(&screen(&mut app, &ctx), "Hinweis ausblenden").is_none());
    app.switch(first)?;
    assert_eq!(app.w.runs.len(), 4);
    let items = frame(&mut app, &ctx, vec![]);
    assert_eq!(
        items
            .iter()
            .filter(|(s, _)| s.contains("geplante Suche vom Lauf"))
            .count(),
        3
    );
    assert!(
        !items
            .iter()
            .any(|(s, _)| s.contains("geplante Suche vom Lauf 1"))
    );
    for _ in 0..3 {
        click(&mut app, &ctx, "Hinweis ausblenden");
    }
    drop(app);
    let mut app = start(dir.path())?;
    assert!(app.w.runs.iter().all(|r| !r.unread));
    assert!(find(&screen(&mut app, &ctx), "Hinweis ausblenden").is_none());
    Ok(())
}
