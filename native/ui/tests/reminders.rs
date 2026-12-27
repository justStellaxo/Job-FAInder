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
    assert!(app.pending.is_some());
    finish(&mut app)?;
    app.restore_backup()?;
    assert!(app.pending.is_some());
    finish(&mut app)?;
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
    assert!(app.pending.is_some());
    finish(&mut app)?;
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

/// Two independently tracked postings which a later search can bring together.
fn two_sources(app: &mut App) -> Result<[String; 2]> {
    let mut keys = [String::new(), String::new()];
    for (i, source) in ["Personio", "Arbeitnow"].into_iter().enumerate() {
        let job = Job {
            id: format!("{source}:test:8"),
            source: source.into(),
            title: "Assistenz".into(),
            company: "Beispiel GmbH".into(),
            location: "Bonn".into(),
            url: format!("https://example.invalid/{source}/8"),
            ..Default::default()
        };
        let key = app.w.add(job, None).unwrap();
        let e = app.w.entries.get_mut(&key).unwrap();
        e.status = "Merkliste".into();
        e.tracking_revision = [10, 4][i];
        e.notes = format!("Notiz {source}");
        e.next_task = ["Rückruf", "Unterlagen"][i].into();
        e.follow_up = ["2020-03-01", "2020-03-02"][i].into();
        app.save(&key)?;
        keys[i] = key;
    }
    assert_eq!(app.w.group(&keys[0]).len(), 2);
    assert_eq!(app.w.tracker(&keys[1]), keys[0]);
    Ok(keys)
}

fn replace_field(app: &mut App, ctx: &egui::Context, label: &str, value: &str) {
    use super::shell::output;
    let size = egui::vec2(1180., 4400.);
    press_at(app, ctx, size, label);
    let mut keystrokes = vec![(Key::A, Modifiers::COMMAND)];
    if value.is_empty() {
        keystrokes.push((Key::Backspace, Modifiers::default()));
    }
    for (key, modifiers) in keystrokes {
        for pressed in [true, false] {
            output(
                app,
                ctx,
                size,
                vec![Input::Key {
                    key,
                    modifiers,
                    pressed,
                    physical_key: None,
                    repeat: false,
                }],
            );
        }
    }
    if !value.is_empty() {
        output(app, ctx, size, vec![Input::Text(value.into())]);
    }
}

#[test]
fn independent_tasks_survive_notes_but_shared_deletion_applies_in_every_profile() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let ctx = egui::Context::default();
    style(&ctx);
    let mut app = start(dir.path())?;
    let south = create(&mut app, "Süd")?;
    let north = create(&mut app, "Nord")?;
    let [a, b] = two_sources(&mut app)?;
    let first = "2020-03-01 · Rückruf · Profil „Nord“";
    let second = "2020-03-02 · Unterlagen · Profil „Nord“";
    let out = screen(&mut app, &ctx);
    assert!(find(&out, first).is_some() && find(&out, second).is_some());
    press_at(&mut app, &ctx, WINDOW, second);
    assert_eq!(app.selected.as_ref(), Some(&b));
    replace_field(&mut app, &ctx, "Notizen", "Gemeinsame Notiz");
    assert_eq!(app.w.entries[&a].notes, "Gemeinsame Notiz");
    app.switch(south)?;
    let out = screen(&mut app, &ctx);
    assert!(find(&out, first).is_some() && find(&out, second).is_some());
    press_at(&mut app, &ctx, WINDOW, second);
    assert_eq!(app.id, north);
    assert_eq!(app.selected.as_ref(), Some(&b));
    assert!(
        frame_of(4400., &mut app, &ctx, vec![])
            .iter()
            .any(|(s, _)| s.contains("Weitere Wiedervorlage bei Arbeitnow")
                && s.contains("Unterlagen"))
    );
    replace_field(&mut app, &ctx, "Wiedervorlage (", "");
    assert!(app.w.entries[&a].follow_up.is_empty());
    assert_eq!(app.w.entries[&b].follow_up, "2020-03-02");
    app.open_page(Page::Search);
    assert!(find(&screen(&mut app, &ctx), "2020-03-").is_none());
    app.switch(south)?;
    drop(app);
    let mut app = start(dir.path())?;
    assert_eq!(app.id, south);
    assert!(find(&screen(&mut app, &ctx), "2020-03-").is_none());
    assert!(app.db.other_reminders(south)?.is_empty());
    app.switch(north)?;
    app.page = Page::Results;
    app.select(Some(b.clone()));
    press_at(
        &mut app,
        &ctx,
        egui::vec2(1180., 4400.),
        "Gehört nicht zusammen",
    );
    app.switch(south)?;
    let out = screen(&mut app, &ctx);
    assert!(find(&out, first).is_none() && find(&out, second).is_some());
    press_at(&mut app, &ctx, WINDOW, second);
    assert_eq!(app.selected.as_ref(), Some(&b));
    assert_eq!(app.w.entries[&b].notes, "Notiz Arbeitnow");
    assert_eq!(app.w.entries[&b].next_task, "Unterlagen");
    Ok(())
}

#[test]
fn a_new_independent_task_survives_regrouping_after_a_shared_edit() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let ctx = egui::Context::default();
    style(&ctx);
    let mut app = start(dir.path())?;
    let south = create(&mut app, "Süd")?;
    create(&mut app, "Nord")?;
    let [a, b] = two_sources(&mut app)?;
    app.page = Page::Results;
    app.select(Some(b.clone()));
    replace_field(&mut app, &ctx, "Nächste Aufgabe", "Anruf");
    assert_eq!(app.w.entries[&a].next_task, "Anruf");
    assert!(!app.w.follow_up_visible(&b));
    let original = app.w.entries[&b].job.clone();
    let mut changed = original.clone();
    changed.title = "Buchhaltung".into();
    app.w.add(changed.clone(), None);
    assert_eq!(app.w.tracker(&b), b);
    assert!(app.w.follow_up_visible(&b));
    // While separated the second posting receives many note edits.
    app.w.entries.get_mut(&b).unwrap().tracking_revision = 30;
    app.select(Some(b.clone()));
    replace_field(&mut app, &ctx, "Notizen", "Neuer Kontakt");
    app.w.add(original.clone(), None);
    assert_eq!(app.w.tracker(&b), a);
    assert!(!app.w.follow_up_visible(&b));
    app.w.add(changed, None);
    app.select(Some(b.clone()));
    replace_field(&mut app, &ctx, "Nächste Aufgabe", "Nachricht");
    app.w.add(original, None);
    app.save(&b)?;
    assert_eq!(app.w.tracker(&b), b);
    assert_eq!(app.w.entries[&b].notes, "Neuer Kontakt");
    let first = "2020-03-01 · Anruf";
    let second = "2020-03-02 · Nachricht";
    app.open_page(Page::Search);
    let out = screen(&mut app, &ctx);
    assert!(find(&out, first).is_some() && find(&out, second).is_some());
    app.switch(south)?;
    let out = screen(&mut app, &ctx);
    assert!(find(&out, first).is_some() && find(&out, second).is_some());
    Ok(())
}

#[test]
fn grouped_appointments_keep_each_applications_own_status_across_profiles() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let ctx = egui::Context::default();
    style(&ctx);
    let mut app = start(dir.path())?;
    let south = create(&mut app, "Süd")?;
    let north = create(&mut app, "Nord")?;
    let [a, b] = two_sources(&mut app)?;
    let time = format!("{} 12:00", chrono::Local::now().date_naive());
    for (key, status, title, revision) in [
        (&a, "Gespräch", "Erstgespräch", 1),
        (&b, "Absage", "Zweitgespräch", 2),
    ] {
        let e = app.w.entries.get_mut(key).unwrap();
        e.follow_up.clear();
        details::set_status(e, status);
        e.decision_revision = revision;
        e.appointments.push(Appointment {
            title: title.into(),
            time: time.clone(),
            place: "Privater Einwahllink".into(),
            ..Default::default()
        });
        app.save(key)?;
    }
    let first =
        format!("{time} · Erstgespräch · Profil „Nord“ · Assistenz · Beispiel GmbH · Gespräch");
    let second = format!("{time} · Zweitgespräch");
    for id in [north, south] {
        app.switch(id)?;
        let out = screen(&mut app, &ctx);
        assert!(find(&out, &first).is_some() && find(&out, &second).is_none());
    }
    let reminders = app.db.other_reminders(south)?;
    assert!(
        reminders
            .iter()
            .flat_map(|r| &r.appointments)
            .all(|a| a.place.is_empty())
    );
    press_at(&mut app, &ctx, WINDOW, &first);
    assert_eq!(app.id, north);
    assert_eq!(app.selected.as_ref(), Some(&a));
    app.decide(&b, "Gespräch")?;
    for id in [north, south] {
        app.switch(id)?;
        let out = screen(&mut app, &ctx);
        assert!(find(&out, &first).is_some() && find(&out, &second).is_some());
    }
    press_at(&mut app, &ctx, WINDOW, &second);
    assert_eq!(app.selected.as_ref(), Some(&b));
    Ok(())
}

#[test]
fn inactive_profile_checks_the_group_status_and_distinct_job_descriptions() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let ctx = egui::Context::default();
    style(&ctx);
    let mut app = start(dir.path())?;
    let south = create(&mut app, "Süd")?;
    let north = create(&mut app, "Nord")?;
    let [a, b] = two_sources(&mut app)?;
    let e = app.w.entries.get_mut(&b).unwrap();
    e.status = "Ignoriert".into();
    e.decision_revision = 2;
    e.follow_up.clear();
    app.save(&b)?;
    let first = "2020-03-01 · Rückruf";
    for id in [north, south] {
        app.switch(id)?;
        assert!(find(&screen(&mut app, &ctx), first).is_none());
    }
    app.switch(north)?;
    for (key, prefix) in [(&a, "Anforderung"), (&b, "Aufgabenfeld")] {
        let mut job = app.w.entries[key].job.clone();
        job.description = (0..25)
            .map(|i| format!("{prefix}{i}"))
            .collect::<Vec<_>>()
            .join(" ");
        app.w.add(job, None);
        app.save(key)?;
    }
    for id in [north, south] {
        app.switch(id)?;
        assert!(find(&screen(&mut app, &ctx), first).is_some());
    }
    Ok(())
}

#[test]
fn shared_follow_up_uses_the_snapshot_of_the_only_application() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = start(dir.path())?;
    let south = create(&mut app, "Süd")?;
    create(&mut app, "Nord")?;
    let [tracker, owner] = two_sources(&mut app)?;
    app.decide(&owner, "Beworben")?;
    let e = app.w.entries.get_mut(&owner).unwrap();
    e.follow_up.clear();
    e.next_task.clear();
    let original = e.applied_job.as_mut().unwrap();
    original.title = "Büroassistenz".into();
    original.url = "https://example.invalid/alt".into();
    app.save(&owner)?;
    let day = details::date(&app.w.entries[&tracker].follow_up).unwrap();
    for key in [&tracker, &owner] {
        let text = app.follow_up_calendar(key, day)?.replace("\r\n ", "");
        assert!(text.contains("SUMMARY:Rückruf: Büroassistenz · Beispiel GmbH"));
        assert!(text.contains("https://example.invalid/alt"));
    }
    let reminders = app.db.other_reminders(south)?;
    assert_eq!(reminders.len(), 1);
    assert_eq!(reminders[0].key, tracker);
    assert_eq!(reminders[0].title, "Büroassistenz");
    Ok(())
}

#[test]
fn reminders_keep_the_application_after_a_refresh_in_both_profiles() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let ctx = egui::Context::default();
    style(&ctx);
    let mut app = start(dir.path())?;
    let south = create(&mut app, "Süd")?;
    let north = create(&mut app, "Nord")?;
    let key = task(&mut app, 1, "2020-03-01", "Anrufen")?;
    let e = app.w.entries.get_mut(&key).unwrap();
    e.job.title = "Bauplanung".into();
    e.job.source = "Lever".into();
    e.job.id = "Lever:netlight:1".into();
    e.board = Some(Source::new("Lever", "netlight"));
    // Older postings sometimes contain only the employer's board identifier.
    e.job.company = "netlight".into();
    details::set_status(e, "Gespräch");
    e.job.title = "Bauleitung".into();
    e.job.company = "Büro Mitte".into();
    let tomorrow = chrono::Local::now().date_naive() + chrono::Days::new(1);
    e.appointments.push(Appointment {
        title: "Vorstellung".into(),
        time: format!("{tomorrow} 12:00"),
        place: "Privater Raum".into(),
        ..Default::default()
    });
    app.save(&key)?;
    for (status, label) in [
        ("Gespräch", "Bauplanung · Netlight"),
        ("In Arbeit", "Bauleitung · Büro Mitte"),
    ] {
        if status == "In Arbeit" {
            let e = app.w.entries.get_mut(&key).unwrap();
            details::set_status(e, status);
            assert!(e.applied_job.is_some());
            app.save(&key)?;
        }
        for id in [south, north] {
            app.switch(id)?;
            let out = screen(&mut app, &ctx);
            for when in [
                "2020-03-01 · Anrufen".to_owned(),
                format!("{tomorrow} 12:00 · Vorstellung"),
            ] {
                let expected = format!("{when} · Profil „Nord“ · {label} · {status}");
                assert!(find(&out, &expected).is_some(), "{id}: {expected}");
            }
        }
        let others = app.db.other_reminders(south)?;
        assert!(others[0].appointments[0].place.is_empty());
        app.open_page(Page::Applications);
        app.reminders.agenda = true;
        let out = screen(&mut app, &ctx);
        for event in ["Anrufen", "Vorstellung"] {
            assert!(find(&out, &format!("{event} · {label}")).is_some());
        }
    }
    Ok(())
}

#[test]
fn reminders_use_resolved_names_in_the_current_and_other_profiles() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let ctx = egui::Context::default();
    style(&ctx);
    let mut app = start(dir.path())?;
    create(&mut app, "Nord")?;
    for (n, board, company) in [
        (1, "id-only", "Arbeitgeber nicht angegeben"),
        (2, "netlight", "Netlight"),
    ] {
        let key = task(&mut app, n, "2020-01-01", "Anrufen")?;
        let e = app.w.entries.get_mut(&key).unwrap();
        e.board = Some(Source::new("Lever", board));
        e.job.source = "Lever".into();
        e.job.company = board.into();
        e.job.id = format!("Lever:{board}:{n}");
        let day = details::date(&e.follow_up).unwrap();
        let appointment = Appointment {
            time: "2027-01-05 10:00".into(),
            uid: Some(u64::from(n)),
            ..Default::default()
        };
        let meeting = appointment.calendar(&e.job, &e.people).unwrap();
        let follow_up = app.follow_up_calendar(&key, day)?.replace("\r\n ", "");
        for event in [follow_up, meeting.replace("\r\n ", "")] {
            assert!(
                event.contains(&format!("Stelle {n} · {company}\r\n")),
                "{event}"
            );
        }
        app.save(&key)?;
        let title = format!("2020-01-01 · Anrufen · Profil „Nord“ · Stelle {n} · {company}");
        assert!(find(&screen(&mut app, &ctx), &title).is_some());
    }
    let south = create(&mut app, "Süd")?;
    let reminders = app.db.other_reminders(south)?;
    assert_eq!(reminders.len(), 2);
    assert!(
        reminders
            .iter()
            .any(|r| r.company == "Arbeitgeber nicht angegeben")
    );
    assert!(reminders.iter().any(|r| r.company == "Netlight"));
    Ok(())
}

#[test]
fn today_precedes_backlog_and_invalid_times_are_never_announced() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let ctx = egui::Context::default();
    style(&ctx);
    let mut app = start(dir.path())?;
    let first = create(&mut app, "Nord")?;
    for n in 1..=5 {
        task(&mut app, n, &format!("2020-01-0{n}"), "Alt")?;
    }
    let second = create(&mut app, "Süd")?;
    let today = chrono::Local::now().date_naive();
    let key = task(&mut app, 8, "", "")?;
    let entry = app.w.entries.get_mut(&key).unwrap();
    entry.job.details.expires = today.to_string();
    for (time, title) in [
        ("16:30", "Vorstellung"),
        ("25:00", "Falsche Zeit"),
        ("", "Uhrzeit fehlt"),
        ("09:00", "Rückruf"),
    ] {
        entry.appointments.push(Appointment {
            time: format!("{today} {time}"),
            title: title.into(),
            ..Default::default()
        });
    }
    app.save(&key)?;
    for id in [second, first] {
        app.switch(id)?;
        let visible = frame(&mut app, &ctx, vec![]);
        let pos = |text: &str| visible.iter().position(|(s, _)| s.contains(text)).unwrap();
        assert!(pos("09:00 · Rückruf") < pos("16:30 · Vorstellung"));
        assert!(pos("16:30 · Vorstellung") < pos("Bewerbungsfrist laut Anzeige"));
        assert!(pos("Bewerbungsfrist laut Anzeige") < pos("2020-01-01 · Alt"));
        assert!(
            !visible
                .iter()
                .any(|(s, _)| s.contains("Falsche Zeit") || s.contains("Uhrzeit fehlt"))
        );
        assert!(
            visible
                .iter()
                .any(|(s, _)| s == "Aufgaben, Termine und Bewerbungsfristen: 8")
        );
    }
    press_at(&mut app, &ctx, WINDOW, &format!("{today} 09:00 · Rückruf"));
    assert_eq!(app.id, second);
    assert_eq!(app.selected, Some(key));
    Ok(())
}

#[test]
fn deadlines_use_the_saved_group_status_and_link_to_the_authoritative_source() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let ctx = egui::Context::default();
    style(&ctx);
    let mut app = start(dir.path())?;
    let south = create(&mut app, "Süd")?;
    let north = create(&mut app, "Nord")?;
    let [board, feed] = two_sources(&mut app)?;
    let today = chrono::Local::now().date_naive();
    let last = today + chrono::Days::new(7);
    for (key, status, date) in [
        (&board, "Neu", last.format("%d.%m.%Y").to_string()),
        (&feed, "In Arbeit", today.to_string()),
    ] {
        let e = app.w.entries.get_mut(key).unwrap();
        e.follow_up.clear();
        e.next_task.clear();
        e.status = status.into();
        e.job.details.expires = date;
        app.save(key)?;
    }
    let label = format!("{last} · Bewerbungsfrist laut Anzeige · Profil „Nord“ · Assistenz");
    for id in [north, south] {
        app.switch(id)?;
        let visible = frame(&mut app, &ctx, vec![]);
        assert_eq!(
            visible
                .iter()
                .filter(|(s, _)| s.contains("Bewerbungsfrist laut Anzeige"))
                .count(),
            1
        );
        assert!(
            visible
                .iter()
                .any(|(s, _)| s.starts_with(&label) && s.ends_with("In Arbeit"))
        );
    }
    press_at(&mut app, &ctx, WINDOW, &label);
    assert_eq!(app.id, north);
    assert_eq!(app.selected.as_ref(), Some(&board));
    app.decide(&feed, "Beworben")?;
    for id in [north, south] {
        app.switch(id)?;
        assert!(find(&screen(&mut app, &ctx), &label).is_none());
        assert!(app.db.other_reminders(south)?.is_empty());
    }
    Ok(())
}

#[test]
fn only_open_saved_jobs_with_a_real_deadline_within_a_week_are_due() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let ctx = egui::Context::default();
    style(&ctx);
    let mut app = start(dir.path())?;
    let south = create(&mut app, "Süd")?;
    let north = create(&mut app, "Nord")?;
    let today = chrono::Local::now().date_naive();
    for n in 1..=10 {
        let key = task(&mut app, n, "", "")?;
        let e = app.w.entries.get_mut(&key).unwrap();
        e.job.details.expires = today.to_string();
        match n {
            1 => e.closed = true,
            2 => e.missing_since = today.to_string(),
            3 => e.initiative = true,
            4 => e.status = "Versand prüfen".into(),
            5 => e.status = "Neu".into(),
            6 => e.status = "Ignoriert".into(),
            7 => e.job.details.expires = (today - chrono::Days::new(1)).to_string(),
            8 => e.job.details.expires = (today + chrono::Days::new(8)).to_string(),
            9 => {
                e.job.details.expires = "bald".into();
                e.job.details.published = today.to_string();
            }
            _ => (),
        }
        app.save(&key)?;
    }
    for id in [north, south] {
        app.switch(id)?;
        let visible = frame(&mut app, &ctx, vec![]);
        let dates = visible
            .iter()
            .filter(|(s, _)| s.contains("Bewerbungsfrist laut Anzeige"))
            .collect::<Vec<_>>();
        assert_eq!(dates.len(), 1);
        assert!(dates[0].0.contains("Stelle 10 ·"));
    }
    Ok(())
}

#[test]
fn quick_actions_touch_only_the_selected_task_and_keep_calendar_identity_until_done() -> Result<()>
{
    let dir = tempfile::tempdir()?;
    let ctx = egui::Context::default();
    style(&ctx);
    let mut app = start(dir.path())?;
    let south = create(&mut app, "Süd")?;
    let north = create(&mut app, "Nord")?;
    let [a, b] = two_sources(&mut app)?;
    app.w.entries.get_mut(&b).unwrap().follow_up_uid = Some(2);
    app.save(&b)?;
    let day = details::date(&app.w.entries[&a].follow_up).unwrap();
    let before = app.follow_up_calendar(&a, day)?;
    let uid = before
        .lines()
        .find(|line| line.starts_with("UID:"))
        .unwrap();
    let finish = "Erledigt · 2020-03-02 · Unterlagen";
    let move_day = "Auf morgen · 2020-03-01 · Rückruf";
    app.switch(south)?;
    let out = screen(&mut app, &ctx);
    assert!(find(&out, finish).is_none() && find(&out, move_day).is_none());
    app.switch(north)?;
    let db = rusqlite::Connection::open(dir.path().join("workspace.sqlite3"))?;
    db.execute_batch(
        "CREATE TRIGGER full BEFORE INSERT ON entries BEGIN SELECT RAISE(ABORT,'voll'); END;",
    )?;
    press_at(&mut app, &ctx, WINDOW, finish);
    assert!(!app.error.is_empty());
    assert_eq!(app.w.entries[&b].next_task, "Unterlagen");
    assert!(app.w.entries[&b].activity.is_empty());
    db.execute_batch("DROP TRIGGER full;")?;
    drop(db);
    press_at(&mut app, &ctx, WINDOW, finish);
    assert!(app.error.is_empty());
    assert_eq!(app.w.entries[&a].next_task, "Rückruf");
    assert_eq!(app.w.entries[&a].follow_up, "2020-03-01");
    press_at(&mut app, &ctx, WINDOW, move_day);
    let tomorrow = chrono::Local::now().date_naive() + chrono::Days::new(1);
    drop(app);
    let mut app = start(dir.path())?;
    assert_eq!(app.id, north);
    let done = &app.w.entries[&b];
    assert!(done.follow_up.is_empty() && done.next_task.is_empty());
    assert_eq!(done.notes, "Notiz Arbeitnow");
    assert_eq!(done.status, "Merkliste");
    assert_eq!(done.follow_up_uid, None);
    assert_eq!(done.activity.last().unwrap().text, finish);
    let moved = &app.w.entries[&a];
    assert_eq!(moved.follow_up, tomorrow.to_string());
    assert_eq!(moved.next_task, "Rückruf");
    assert_eq!(
        moved.activity.last().unwrap().text,
        format!("Auf {tomorrow} verschoben · 2020-03-01 · Rückruf")
    );
    assert!(
        app.follow_up_calendar(&a, tomorrow)?
            .lines()
            .any(|line| line == uid)
    );
    let out = screen(&mut app, &ctx);
    assert!(find(&out, "2020-03-").is_none());
    Ok(())
}

mod agenda;

mod grouped_tasks;

#[test]
fn unread_notice_keeps_its_original_search_and_threshold_after_restart() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let ctx = egui::Context::default();
    style(&ctx);
    let mut app = start(dir.path())?;
    create(&mut app, "Technik")?;
    let p = &mut app.w.profile;
    p.query = "Rust, Python".into();
    p.region = "Berlin; Hamburg".into();
    p.focus_search(true);
    p.sources = vec![Source::new("Demo", "")];
    p.schedule = Schedule {
        hours: 6,
        min_score: 60,
        last: 1,
    };
    app.scheduled()?;
    finish(&mut app)?;
    let run = &app.w.runs[0];
    assert!(run.unread);
    // The Rust title qualifies, Python in the description scores only 30/70.
    assert_eq!(run.fresh.len(), 2);
    let original = "1 neue Stelle ab 60 % · geplante Suche";
    let notice = |app: &mut App| {
        let items = frame(app, &ctx, vec![]);
        assert!(
            items.iter().any(|(s, _)| s.starts_with(original)),
            "{items:?}"
        );
    };
    notice(&mut app);
    app.w.profile.schedule.min_score = 0;
    app.persist_profile()?;
    notice(&mut app);

    let mut other = SavedSearch::capture(&app.w.profile);
    other.query = "Pflege".into();
    other.region = "Bonn".into();
    other.apply(&mut app.w.profile);
    app.w.profile.schedule.min_score = 90;
    app.update_scores()?;
    assert!(app.w.entries.values().all(|e| e.score == 0));
    notice(&mut app);
    drop(app);
    let mut app = start(dir.path())?;
    notice(&mut app);
    click(&mut app, &ctx, "Neue Stellen ansehen");
    assert_eq!((app.filter.run, app.filter.fresh), (Some(0), true));
    frame(&mut app, &ctx, vec![]);
    assert_eq!(app.row_count(), 2);
    assert_eq!(app.w.profile.query, "Pflege");
    assert_eq!(app.w.profile.schedule.min_score, 90);
    assert!(!app.db.load(app.id)?.runs[0].unread);
    Ok(())
}

#[test]
fn a_legacy_unread_notice_does_not_invent_a_threshold_or_disappear() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let ctx = egui::Context::default();
    style(&ctx);
    let mut app = start(dir.path())?;
    let id = create(&mut app, "Altprofil")?;
    let key = task(&mut app, 1, "", "")?;
    app.db.save_run(
        id,
        None,
        &Run {
            scheduled: true,
            unread: true,
            fresh: vec![key.clone()],
            keys: vec![key],
            ..Default::default()
        },
    )?;
    app.w.profile.query = "Pflege".into();
    app.w.profile.focus_search(false);
    app.w.profile.schedule.min_score = 90;
    app.persist_profile()?;
    drop(app);
    let mut app = start(dir.path())?;
    let items = frame(&mut app, &ctx, vec![]);
    assert!(
        items
            .iter()
            .any(|(s, _)| s.starts_with("1 neue Stelle · geplante Suche")),
        "{items:?}"
    );
    click(&mut app, &ctx, "Hinweis ausblenden");
    assert!(!app.db.load(id)?.runs[0].unread);
    Ok(())
}
