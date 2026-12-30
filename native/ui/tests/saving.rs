//! Typed text is written after a pause and before anything could lose it or
//! work with an older state. The time comes from the test, never from a clock.
use super::shell::{demo_app, find, press_at};
use super::*;
use egui::{FullOutput, ViewportEvent, ViewportId};

const TALL: egui::Vec2 = egui::vec2(1180., 5000.);

fn letter() -> Vec<Input> {
    vec![Input::Text("x".into())]
}

/// One frame, `seconds` after the previous one.
fn after(app: &mut App, ctx: &egui::Context, seconds: f64, events: Vec<Input>) -> FullOutput {
    frame_with(app, ctx, seconds, events, |_| ())
}

fn frame_with(
    app: &mut App,
    ctx: &egui::Context,
    seconds: f64,
    events: Vec<Input>,
    adjust: impl FnOnce(&mut RawInput),
) -> FullOutput {
    ctx.enable_accesskit();
    let mut input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, TALL)),
        time: Some(ctx.input(|i| i.time) + seconds),
        events,
        ..Default::default()
    };
    adjust(&mut input);
    ctx.run(input, |ctx| app.render(ctx))
}

fn request_close(input: &mut RawInput) {
    let window = input.viewports.entry(ViewportId::ROOT).or_default();
    window.events.push(ViewportEvent::Close);
}

fn repaint_delay(out: &FullOutput) -> Duration {
    out.viewport_output[&ViewportId::ROOT].repaint_delay
}

fn writes(app: &App) -> u64 {
    app.db.workspace_revision().0
}

/// An open job with every kind of text field, and a second profile.
fn workspace(dir: &std::path::Path) -> Result<(App, egui::Context, String)> {
    let (mut app, ctx) = demo_app(dir)?;
    ctx.style_mut(|s| {
        s.animation_time = 0.;
        // A blinking caret would wake the app on its own.
        s.visuals.text_cursor.blink = false;
    });
    app.db.create(&Profile {
        name: "Weiteres".into(),
        ..Default::default()
    })?;
    app.profiles = app.db.profiles()?;
    let key = app
        .w
        .entries
        .iter()
        .find(|(_, e)| e.job.title == "Rust Developer")
        .unwrap()
        .0
        .clone();
    let e = app.w.entries.get_mut(&key).unwrap();
    e.status = "Beworben".into();
    e.applied_on = "2026-12-01".into();
    e.letter = "Guten Tag".into();
    e.people.push(Default::default());
    e.mail_draft = Some(crate::model::MailDraft {
        to: "jobs@example.org".into(),
        subject: "Bewerbung".into(),
        body: "Guten Tag".into(),
    });
    app.save_all()?;
    app.save(&key)?;
    app.open_page(Page::Applications);
    app.select(Some(key.clone()));
    Ok((app, ctx, key))
}

fn write_note(app: &mut App, ctx: &egui::Context) {
    // A second click too soon would select the previous text.
    after(app, ctx, 1., vec![]);
    press_at(app, ctx, TALL, "Notizen");
    after(app, ctx, 0.1, letter());
    assert!(
        app.typed.entries.len() == 1,
        "the note has to wait: {} {}",
        app.status,
        app.error
    );
}

/// What the disk has for this job.
fn stored(app: &App, id: i64, key: &str) -> Result<Entry> {
    Ok(app.db.load(id)?.entries.remove(key).unwrap())
}

#[track_caller]
fn assert_all_stored(app: &App) -> Result<()> {
    // Loading compares the postings with the current profile again.
    let plain = |entries: &std::collections::BTreeMap<String, Entry>| {
        let mut value = serde_json::to_value(entries).unwrap();
        for e in value.as_object_mut().unwrap().values_mut() {
            for computed in ["matching", "score", "reasons"] {
                e.as_object_mut().unwrap().remove(computed);
            }
        }
        value
    };
    let mut disk = app.db.load(app.id)?;
    disk.profile.ranked = app.w.profile.ranked;
    assert_eq!(
        serde_json::to_value(&disk.profile)?,
        serde_json::to_value(&app.w.profile)?
    );
    assert_eq!(plain(&disk.entries), plain(&app.w.entries));
    Ok(())
}

#[test]
fn every_text_field_is_written_once_after_the_typing_pauses() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, key) = workspace(dir.path())?;
    let job = Some(key);
    for (page, selected, path) in [
        (Page::Applications, &job, &["Eigener Entwurf"][..]),
        (Page::Applications, &job, &["Text des Anschreibens"]),
        (Page::Applications, &job, &["Notizen"]),
        (Page::Applications, &job, &["Nächste Aufgabe"]),
        (Page::Applications, &job, &["Bewerbungsweg"]),
        (
            Page::Applications,
            &job,
            &["Kontakte und Termine", "Funktion"],
        ),
        (Page::Applications, &job, &["E-Mail-Entwurf", "Betreff"]),
        (Page::Applications, &job, &["Text der E-Mail"]),
        (Page::Resume, &None, &["Zum Kontakt", "Vorname"]),
        (Page::Search, &None, &["Ort oder Region"]),
        (
            Page::Search,
            &None,
            &["Suchoptionen", "Gewünschte Kenntnisse"],
        ),
        (Page::Results, &None, &["Filtern nach"]),
    ] {
        app.open_page(page);
        if selected.is_some() {
            app.select(selected.clone());
        }
        for name in path {
            press_at(&mut app, &ctx, TALL, name);
        }
        assert!(typing(&ctx), "{path:?} needs focus");
        after(&mut app, &ctx, 0.1, vec![]);
        let before = writes(&app);
        for _ in 0..5 {
            after(&mut app, &ctx, 0.1, letter());
        }
        // Once egui has settled, only the wait itself may wake the app.
        let out = [0.1; 4].map(|s| after(&mut app, &ctx, s, vec![]));
        let delay = repaint_delay(&out[3]);
        assert!(!delay.is_zero() && delay <= Duration::from_millis(100));
        assert_eq!(writes(&app), before, "{path:?} saved during the typing");
        after(&mut app, &ctx, 0.11, vec![]);
        assert_eq!(writes(&app), before + 1, "{path:?} not saved once");
        assert!(app.error.is_empty(), "{}", app.error);
        assert_all_stored(&app)?;
        after(&mut app, &ctx, 5., vec![]);
        assert_eq!(writes(&app), before + 1, "{path:?} saved again");
    }
    Ok(())
}

#[test]
fn typing_without_a_pause_is_written_after_two_seconds() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, key) = workspace(dir.path())?;
    press_at(&mut app, &ctx, TALL, "Notizen");
    let before = writes(&app);
    // Steps of a quarter second add up without rounding only from a whole one.
    let start = ctx.input(|i| i.time).ceil() - ctx.input(|i| i.time);
    after(&mut app, &ctx, start, letter());
    for _ in 1..8 {
        after(&mut app, &ctx, 0.25, letter());
        assert_eq!(writes(&app), before);
    }
    after(&mut app, &ctx, 0.25, letter());
    assert_eq!(writes(&app), before + 1);
    assert_eq!(stored(&app, app.id, &key)?.notes, "x".repeat(8));
    // The ninth letter starts the next wait.
    after(&mut app, &ctx, 0.5, vec![]);
    assert_eq!(writes(&app), before + 2);
    assert_eq!(stored(&app, app.id, &key)?.notes, "x".repeat(9));
    Ok(())
}

type Occasion = fn(&mut App, &egui::Context, &std::path::Path) -> Result<()>;

/// None of these lets the waiting time pass.
const OCCASIONS: &[(&str, Occasion)] = &[
    ("other field", |app, ctx, _| {
        press_at(app, ctx, TALL, "Nächste Aufgabe");
        Ok(())
    }),
    ("tab key", |app, ctx, _| {
        after(app, ctx, 0.01, vec![key(Key::Tab)]);
        Ok(())
    }),
    ("jump to another field", |app, ctx, _| {
        app.detail.request = Some(details::Section::Draft);
        after(app, ctx, 0.01, vec![]);
        assert!(typing(ctx));
        Ok(())
    }),
    ("click into the same field", |app, ctx, _| {
        press_at(app, ctx, TALL, "Notizen");
        assert!(typing(ctx));
        Ok(())
    }),
    ("lost focus", |app, ctx, _| {
        let id = ctx.memory(|m| m.focused()).unwrap();
        ctx.memory_mut(|m| m.surrender_focus(id));
        after(app, ctx, 0.01, vec![]);
        Ok(())
    }),
    ("mouse button", |app, ctx, _| {
        let event = Input::PointerButton {
            pos: Pos2::new(2., 2.),
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: Default::default(),
        };
        after(app, ctx, 0.01, vec![event]);
        Ok(())
    }),
    ("touch", |app, ctx, _| {
        let event = Input::Touch {
            device_id: egui::TouchDeviceId(1),
            id: egui::TouchId(1),
            phase: egui::TouchPhase::Start,
            pos: Pos2::new(2., 2.),
            force: None,
        };
        after(app, ctx, 0.01, vec![event]);
        Ok(())
    }),
    ("action from a screen reader", |app, ctx, _| {
        let request = accesskit::ActionRequest {
            action: accesskit::Action::Click,
            target: accesskit::NodeId(0),
            data: None,
        };
        let event = Input::AccessKitActionRequest(request);
        after(app, ctx, 0.01, vec![event]);
        Ok(())
    }),
    ("window in the background", |app, ctx, _| {
        frame_with(app, ctx, 0.01, vec![], |input| input.focused = false);
        Ok(())
    }),
    ("closing the window", |app, ctx, _| {
        frame_with(app, ctx, 0.01, vec![], request_close);
        Ok(())
    }),
    ("closing check", |app, _, _| {
        assert!(app.may_close());
        Ok(())
    }),
    ("end of the event loop", |app, _, _| {
        eframe::App::on_exit(app, None);
        Ok(())
    }),
    ("other job", |app, _, _| {
        app.select(None);
        Ok(())
    }),
    ("other page", |app, _, _| {
        app.open_page(Page::Settings);
        Ok(())
    }),
    ("page shortcut", |app, ctx, _| {
        let modifiers = Modifiers::COMMAND;
        let event = Input::Key {
            key: Key::Num1,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        };
        frame_with(app, ctx, 0.01, vec![event], |i| i.modifiers = modifiers);
        assert_eq!(app.page, Page::Search);
        Ok(())
    }),
    ("other profile", |app, _, _| {
        let other = app.profiles.iter().find(|p| p.0 != app.id).unwrap().0;
        app.switch(other)
    }),
    ("new profile", |app, _, _| {
        app.new_name = "Drittes".into();
        app.create()
    }),
    ("search", |app, _, _| {
        app.start_search(vec![Source::new("Demo", "")], true)
    }),
    ("AI request", |app, _, _| {
        app.launch_ai("Test", |_| Event::Message(Ok("Fertig".into())));
        Ok(())
    }),
    ("finished task", |app, _, _| {
        app.handle(Event::Done(Box::new(|_| Ok(()))))
    }),
    ("export", |app, _, dir| {
        // Refused without approval, but only after the text is safe.
        let key = app.selected.clone().unwrap();
        let export = apply::Export::Letter("Text");
        assert!(app.export_to(&key, export, dir.join("Brief.txt")).is_err());
        Ok(())
    }),
    ("backup", |app, _, dir| {
        app.create_backup(&dir.join("sicherung.sqlite3"))
    }),
    ("check of a backup", |app, _, dir| {
        app.check_backup(&dir.join("fehlt.sqlite3"))
    }),
    ("import", |app, _, dir| {
        app.import_file(&dir.join("fehlt.db"))
    }),
    ("status", |app, ctx, _| {
        press_at(app, ctx, TALL, "Status");
        Ok(())
    }),
    ("same data saved elsewhere", |app, _, _| app.save_entries()),
];

#[test]
fn every_occasion_writes_the_last_letter_at_once() -> Result<()> {
    for (name, occasion) in OCCASIONS {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx, key) = workspace(dir.path())?;
        let id = app.id;
        write_note(&mut app, &ctx);
        assert!(stored(&app, id, &key)?.notes.is_empty());
        occasion(&mut app, &ctx, dir.path())?;
        assert_eq!(stored(&app, id, &key)?.notes, "x", "{name}");
        assert!(app.typed.is_empty(), "{name}");
    }
    Ok(())
}

#[test]
fn profile_text_is_written_before_leaving_the_profile() -> Result<()> {
    let occasions: [(&str, Occasion); 5] = [
        ("switch", |app, _, _| {
            let other = app.profiles.iter().find(|p| p.0 != app.id).unwrap().0;
            app.switch(other)
        }),
        ("page", |app, _, _| {
            app.open_page(Page::Settings);
            Ok(())
        }),
        ("search", |app, _, _| {
            app.start_search(vec![Source::new("Demo", "")], true)
        }),
        ("close", |app, _, _| {
            assert!(app.may_close());
            Ok(())
        }),
        ("backup", |app, _, dir| {
            app.create_backup(&dir.join("sicherung.sqlite3"))
        }),
    ];
    for (name, occasion) in occasions {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx, _) = workspace(dir.path())?;
        let id = app.id;
        app.open_page(Page::Resume);
        press_at(&mut app, &ctx, TALL, "Zum Kontakt");
        press_at(&mut app, &ctx, TALL, "Vorname");
        after(&mut app, &ctx, 0.1, letter());
        assert!(app.typed.profile && app.db.load(id)?.profile.contact.first.is_empty());
        occasion(&mut app, &ctx, dir.path())?;
        assert_eq!(app.db.load(id)?.profile.contact.first, "x", "{name}");
        assert!(app.typed.is_empty(), "{name}");
    }
    Ok(())
}

#[test]
fn a_backup_and_a_deleted_profile_keep_the_last_letter_in_the_copy() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, key) = workspace(dir.path())?;
    let file = dir.path().join("sicherung.sqlite3");
    let note = |file: &std::path::Path| -> Result<String> {
        let db = rusqlite::Connection::open(file)?;
        let data: String =
            db.query_row("SELECT data FROM entries WHERE key=?", [&key], |r| r.get(0))?;
        Ok(serde_json::from_str::<Entry>(&data)?.notes)
    };
    write_note(&mut app, &ctx);
    app.create_backup(&file)?;
    finish(&mut app)?;
    assert_eq!(note(&file)?, "x");
    // The comparison before a restore must notice a letter still waiting.
    app.check_backup(&file)?;
    finish(&mut app)?;
    app.open_page(Page::Applications);
    app.select(Some(key.clone()));
    write_note(&mut app, &ctx);
    app.restore_backup()?;
    finish(&mut app)?;
    assert!(app.status.contains("Lokale Daten geändert"));
    assert_eq!(stored(&app, app.id, &key)?.notes, "xx");
    app.open_page(Page::Applications);
    app.select(Some(key.clone()));
    write_note(&mut app, &ctx);
    app.delete_profile()?;
    finish(&mut app)?;
    let copies = std::fs::read_dir(app.db.backups())?
        .map(|f| note(&f?.path()))
        .collect::<Result<Vec<_>>>()?;
    assert_eq!(copies, ["xxx"]);
    Ok(())
}

#[test]
fn a_waiting_letter_never_reaches_another_job_or_profile() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, key) = workspace(dir.path())?;
    let (first, other) = (app.id, app.db.profiles()?[1].0);
    // The same posting exists in both profiles.
    let mut copy = app.w.entries[&key].clone();
    copy.notes = "Fremd".into();
    app.db.save_entry(other, &key, &copy)?;
    let next = app.w.entries.keys().find(|k| **k != key).unwrap().clone();
    write_note(&mut app, &ctx);
    app.select(Some(next.clone()));
    after(&mut app, &ctx, 3., vec![]);
    assert_eq!(stored(&app, first, &key)?.notes, "x");
    assert!(stored(&app, first, &next)?.notes.is_empty());
    app.select(Some(key.clone()));
    write_note(&mut app, &ctx);
    app.switch(other)?;
    after(&mut app, &ctx, 3., vec![]);
    assert_eq!(stored(&app, first, &key)?.notes, "xx");
    assert_eq!(stored(&app, other, &key)?.notes, "Fremd");
    // Replacing the open data without a save discards the wait as well. It
    // must not even repeat what the other profile already has.
    let replace = |app: &mut App, id| -> Result<u64> {
        let before = writes(app);
        let state = crate::ui::reminders::State::load(&app.db, id, 2);
        app.install(id, app.db.load(id)?, state);
        after(app, &ctx, 3., vec![]);
        Ok(writes(app) - before)
    };
    let usual = replace(&mut app, first)?;
    app.open_page(Page::Applications);
    app.select(Some(key.clone()));
    write_note(&mut app, &ctx);
    assert_eq!(replace(&mut app, other)?, usual);
    assert_eq!(stored(&app, other, &key)?.notes, "Fremd");
    Ok(())
}

#[test]
fn a_waiting_letter_never_overwrites_a_newer_state() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, key) = workspace(dir.path())?;
    write_note(&mut app, &ctx);
    app.keep_answer(app.id, &key, false, false, "Neue Antwort".into())?;
    after(&mut app, &ctx, 3., vec![]);
    let saved = stored(&app, app.id, &key)?;
    assert_eq!(saved.notes, "x");
    assert!(saved.analysis.contains("Neue Antwort"));
    assert_all_stored(&app)
}

#[test]
fn undoing_a_decision_keeps_a_note_typed_just_before() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, _) = workspace(dir.path())?;
    let key = app
        .w
        .entries
        .iter()
        .find(|(_, e)| e.status == "Neu")
        .unwrap()
        .0
        .clone();
    app.select(Some(key.clone()));
    write_note(&mut app, &ctx);
    app.decide(&key, "Merkliste")?;
    app.undo()?;
    let saved = stored(&app, app.id, &key)?;
    assert_eq!((saved.status.as_str(), saved.notes.as_str()), ("Neu", "x"));
    assert_all_stored(&app)
}

fn key(key: Key) -> Input {
    Input::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Default::default(),
    }
}

#[test]
fn a_pasted_or_cut_passage_is_written_at_once() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, key) = workspace(dir.path())?;
    press_at(&mut app, &ctx, TALL, "Notizen");
    let paste = Input::Paste("Ganzer Absatz".into());
    after(&mut app, &ctx, 0.1, vec![paste]);
    assert_eq!(stored(&app, app.id, &key)?.notes, "Ganzer Absatz");
    let select = Input::Key {
        key: Key::A,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::COMMAND,
    };
    after(&mut app, &ctx, 0.1, vec![select, Input::Cut]);
    assert!(stored(&app, app.id, &key)?.notes.is_empty());
    Ok(())
}

#[test]
fn checkboxes_beside_text_fields_are_written_at_once() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, _) = workspace(dir.path())?;
    app.open_page(Page::Search);
    press_at(&mut app, &ctx, TALL, "Suchoptionen");
    press_at(&mut app, &ctx, TALL, "Ort oder Region");
    let before = app.w.profile.require_title;
    press_at(&mut app, &ctx, TALL, "Alle Suchwörter im Titel");
    assert_ne!(app.w.profile.require_title, before);
    assert!(app.typed.is_empty());
    assert_all_stored(&app)?;
    // The same with the keyboard.
    for _ in 0..50 {
        after(&mut app, &ctx, 0.01, vec![key(Key::Tab)]);
        let out = after(&mut app, &ctx, 0.01, vec![]);
        let update = out.platform_output.accesskit_update.unwrap();
        let focused = update.nodes.iter().find(|(id, _)| *id == update.focus);
        if focused.is_some_and(|(_, n)| n.label() == Some("Alle Suchwörter im Titel")) {
            break;
        }
    }
    after(&mut app, &ctx, 0.01, vec![key(Key::Space)]);
    assert_eq!(app.w.profile.require_title, before);
    assert!(app.typed.is_empty());
    assert_all_stored(&app)
}

#[test]
fn closing_right_after_the_last_letter_loses_nothing() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, key) = workspace(dir.path())?;
    let id = app.id;
    press_at(&mut app, &ctx, TALL, "Notizen");
    after(&mut app, &ctx, 0.1, letter());
    // The letter and the request arrive in the very same frame.
    frame_with(&mut app, &ctx, 0.01, letter(), request_close);
    assert!(app.may_close());
    drop(app);
    let mut app = App::new(Store::open(dir.path())?, false)?;
    assert_eq!(stored(&app, id, &key)?.notes, "xx");
    // Even an end nobody asked for, for example when the system logs out.
    app.open_page(Page::Applications);
    app.select(Some(key.clone()));
    write_note(&mut app, &ctx);
    drop(app);
    let app = App::new(Store::open(dir.path())?, false)?;
    assert_eq!(stored(&app, id, &key)?.notes, "xxx");
    Ok(())
}

#[test]
fn typing_removes_only_plain_messages_about_an_earlier_save() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, _) = workspace(dir.path())?;
    for (message, stays) in [
        ("Profil gespeichert", false),
        ("PDF-Mappe gespeichert.", false),
        (
            "Stellenentwurf gespeichert. Bitte neue Angaben prüfen.",
            true,
        ),
        ("Noch nicht gespeichert", true),
    ] {
        app.status = message.into();
        write_note(&mut app, &ctx);
        assert_eq!(app.status == message, stays, "{message}: {}", app.status);
        after(&mut app, &ctx, 0.5, vec![]);
    }
    Ok(())
}

#[test]
fn a_failed_late_save_is_reported_and_keeps_the_text() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, key) = workspace(dir.path())?;
    after(&mut app, &ctx, 0.1, vec![]);
    let db = rusqlite::Connection::open(dir.path().join("workspace.sqlite3"))?;
    db.execute_batch(
        "CREATE TRIGGER full BEFORE INSERT ON entries BEGIN SELECT RAISE(ABORT,'voll'); END;
         CREATE TRIGGER full_profile BEFORE UPDATE ON profiles BEGIN SELECT RAISE(ABORT,'voll'); END;",
    )?;
    app.status = "Stellenentwurf gespeichert.".into();
    write_note(&mut app, &ctx);
    // Waiting is neither an error nor already saved.
    assert_eq!((app.error.as_str(), app.status.as_str()), ("", ""));
    assert!(app.unsaved.is_empty());
    let out = after(&mut app, &ctx, 0.1, vec![]);
    assert!(find(&out, "Erneut speichern").is_none());
    let out = after(&mut app, &ctx, 0.5, vec![]);
    assert!(app.error.starts_with("Änderung noch nicht gespeichert"));
    assert!(app.unsaved.contains(&key));
    assert!(find(&out, "Erneut speichern").is_some());
    assert_eq!(app.w.entries[&key].notes, "x");
    // More typing leads to another try and closing still asks first.
    after(&mut app, &ctx, 0.1, letter());
    assert!(!app.may_close());
    assert!(app.error.contains("Erneutes Schließen verwirft"));
    app.open_page(Page::Resume);
    press_at(&mut app, &ctx, TALL, "Zum Kontakt");
    press_at(&mut app, &ctx, TALL, "Vorname");
    after(&mut app, &ctx, 0.1, letter());
    assert!(app.typed.profile);
    after(&mut app, &ctx, 0.5, vec![]);
    assert!(app.profile_unsaved && app.error.starts_with("Profil noch nicht gespeichert"));
    db.execute_batch("DROP TRIGGER full; DROP TRIGGER full_profile;")?;
    press_at(&mut app, &ctx, TALL, "Erneut speichern");
    assert!(app.error.is_empty() && app.unsaved.is_empty() && !app.profile_unsaved);
    assert_eq!(app.w.entries[&key].notes, "xx");
    assert_eq!(app.w.profile.contact.first, "x");
    assert_all_stored(&app)
}
