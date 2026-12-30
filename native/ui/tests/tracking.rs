//! Saved application details, editable notes and calendars. No system calendar is opened.

use super::shell::{demo_app, output, press_at};
use super::*;
use std::hash::{DefaultHasher, Hash, Hasher};

const TALL: egui::Vec2 = egui::vec2(1180., 3600.);

fn open(folder: &std::path::Path) -> Result<(App, egui::Context, String)> {
    let (mut app, ctx) = demo_app(folder)?;
    ctx.style_mut(|s| {
        s.animation_time = 0.;
        s.spacing.combo_height = 600.;
    });
    click(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    Ok((app, ctx, key))
}

fn edit(app: &mut App, ctx: &egui::Context, label: &str, text: &str) {
    press_at(app, ctx, TALL, label);
    for pressed in [true, false] {
        let select = Input::Key {
            key: Key::A,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::COMMAND,
        };
        output(app, ctx, TALL, vec![select]);
    }
    output(app, ctx, TALL, vec![Input::Text(text.into())]);
}

#[test]
fn old_dates_on_unsent_jobs_survive_as_notes_and_never_date_a_new_application() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, _, key) = open(dir.path())?;
    let e = app.w.entries.get_mut(&key).unwrap();
    e.status = "Merkliste".into();
    e.notes = "Kontaktdaten prüfen".into();
    e.applied_on = "2020-11-01".into();
    app.save(&key)?;
    drop(app);
    let mut app = App::new(Store::open(dir.path())?, false)?;
    app.decide(&key, "In Arbeit")?;
    app.undo()?;
    let saved = app.db.load(app.id)?;
    let e = &saved.entries[&key];
    assert_eq!(e.status, "Merkliste");
    assert!(e.applied_on.is_empty());
    assert_eq!(
        e.notes,
        "Kontaktdaten prüfen\nBewerbungsdatum beim Status „Merkliste“: 2020-11-01"
    );
    app.decide(&key, "Beworben")?;
    let saved = app.db.load(app.id)?;
    let e = &saved.entries[&key];
    assert_eq!(e.applied_on, chrono::Local::now().date_naive().to_string());
    assert_eq!(e.notes.matches("2020-11-01").count(), 1);
    for status in ["Neu", "Merkliste", "In Arbeit", "Ignoriert"] {
        let mut old = Entry {
            status: status.into(),
            applied_on: "2020-11-01".into(),
            ..Default::default()
        };
        details::set_status(&mut old, "Beworben");
        assert_eq!(old.applied_on, e.applied_on);
        assert!(old.notes.contains("2020-11-01"));
        old.applied_on = "2026-02-13".into();
        details::set_status(&mut old, "Gespräch");
        assert_eq!(old.applied_on, "2026-02-13");
        assert!(!old.notes.contains("2026-02-13"));
    }
    Ok(())
}

#[test]
fn report_pages_every_missing_field_and_opens_the_right_application() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    ctx.style_mut(|s| s.animation_time = 0.);
    for n in 1..=21 {
        let e = Entry {
            job: Job {
                title: format!("Stelle {n:02}"),
                company: "Beispiel GmbH".into(),
                source: "Manuell".into(),
                ..Default::default()
            },
            status: "Beworben".into(),
            applied_on: "2026-12-01".into(),
            channel: if n < 21 {
                "E-Mail".into()
            } else {
                String::new()
            },
            origin: if n == 21 {
                "Portal".into()
            } else {
                String::new()
            },
            ..Default::default()
        };
        app.w.entries.insert(format!("test-{n:02}"), e);
    }
    app.open_page(Page::Report);
    let visible = |app: &mut App| {
        frame_of(TALL.y, app, &ctx, vec![]);
        frame_of(TALL.y, app, &ctx, vec![])
            .into_iter()
            .map(|(s, _)| s)
            .collect::<Vec<_>>()
    };
    let first = visible(&mut app);
    assert!(first.iter().any(|s| s == "Seite 1 von 2"));
    for n in 1..=20 {
        assert!(first.contains(&format!("Stelle {n:02} · Beispiel GmbH: Fundort")));
    }
    let last = "Stelle 21 · Beispiel GmbH: Bewerbungsweg";
    assert!(!first.iter().any(|s| s == last));
    press_at(&mut app, &ctx, TALL, "Weitere Hinweise");
    let second = visible(&mut app);
    assert!(second.iter().any(|s| s == "Seite 2 von 2"));
    assert!(second.iter().any(|s| s == last));
    assert!(!second.iter().any(|s| s.ends_with("GmbH: Fundort")));
    press_at(&mut app, &ctx, TALL, "Vorherige Hinweise");
    assert!(visible(&mut app).iter().any(|s| s == "Seite 1 von 2"));
    press_at(&mut app, &ctx, TALL, "Weitere Hinweise");
    press_at(&mut app, &ctx, TALL, "Monat");
    press_at(&mut app, &ctx, TALL, "Alle Monate");
    assert!(visible(&mut app).iter().any(|s| s == "Seite 1 von 2"));
    press_at(&mut app, &ctx, TALL, "Weitere Hinweise");
    press_at(&mut app, &ctx, TALL, last);
    assert_eq!(app.page, Page::Applications);
    assert_eq!(app.selected.as_deref(), Some("test-21"));
    app.w.entries.get_mut("test-21").unwrap().channel = "Portal".into();
    app.open_page(Page::Report);
    let fixed = visible(&mut app);
    assert!(fixed.iter().any(|s| s == "Angaben fehlen bei 20"));
    assert!(
        fixed
            .iter()
            .any(|s| s == "Stelle 20 · Beispiel GmbH: Fundort")
    );
    assert!(!fixed.iter().any(|s| s == last || s == "Vorherige Hinweise"));
    Ok(())
}

#[test]
fn previous_notes_and_next_task_survive_restart() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, key) = open(dir.path())?;
    app.w.entries.get_mut(&key).unwrap().notes = "Erste Notiz".into();
    app.save(&key)?;
    press_at(&mut app, &ctx, TALL, "Notizen");
    edit(&mut app, &ctx, "Nächste Aufgabe", "Anrufen, Termin klären");
    assert!(app.w.entries[&key].activity.is_empty());
    edit(&mut app, &ctx, "Notizen", "Rück");
    for letter in ["r", "u", "f"] {
        output(&mut app, &ctx, TALL, vec![Input::Text(letter.into())]);
    }
    edit(&mut app, &ctx, "Wiedervorlage (", "2029-03-14");
    edit(&mut app, &ctx, "Notizen", "Erledigt");
    // No focus change before closing. Both older versions must already be on disk.
    drop(app);
    let mut app = App::new(Store::open(dir.path())?, false)?;
    let e = &app.w.entries[&key];
    assert_eq!(e.notes, "Erledigt");
    assert_eq!(e.next_task, "Anrufen, Termin klären");
    assert_eq!(e.follow_up, "2029-03-14");
    assert_eq!(e.activity.len(), 2);
    assert_eq!(e.activity[0].text, "Vorherige Notiz: Erste Notiz");
    assert_eq!(e.activity[1].text, "Vorherige Notiz: Rückruf");
    assert!(e.activity.iter().all(|a| !a.time.is_empty()));
    let day = details::date(&e.follow_up).unwrap();
    let calendar = app.follow_up_calendar(&key, day)?.replace("\r\n ", "");
    assert!(calendar.contains("SUMMARY:Anrufen\\, Termin klären: Rust Developer"));
    assert!(calendar.contains("DTSTART;VALUE=DATE:20290314\r\n"));
    app.page = Page::Results;
    app.select(Some(key));
    press_at(&mut app, &ctx, TALL, "Verlauf · 2");
    let visible = frame_of(TALL.y, &mut app, &ctx, vec![]);
    for text in ["Vorherige Notiz: Erste Notiz", "Vorherige Notiz: Rückruf"] {
        assert!(visible.iter().any(|(s, _)| s.contains(text)), "{text}");
    }
    Ok(())
}

#[test]
fn both_final_statuses_can_be_chosen_with_application_details() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, key) = open(dir.path())?;
    for status in ["Beworben", "Keine Antwort", "Zurückgezogen"] {
        press_at(&mut app, &ctx, TALL, "Status");
        press_at(&mut app, &ctx, TALL, status);
        let saved = app.db.load(app.id)?;
        let e = &saved.entries[&key];
        assert_eq!(e.status, status);
        assert!(
            e.activity
                .last()
                .unwrap()
                .text
                .ends_with(&format!("→ {status}"))
        );
        assert!(details::date(&e.applied_on).is_some());
    }
    edit(&mut app, &ctx, "Bewerbungsweg", "Portal");
    press_at(&mut app, &ctx, TALL, "Kontakte und Termine");
    press_at(&mut app, &ctx, TALL, "Kontakt hinzufügen");
    edit(&mut app, &ctx, "Name", "Alex Beispiel");
    press_at(&mut app, &ctx, TALL, "Termin hinzufügen");
    edit(&mut app, &ctx, "Termin (", "2029-03-18 10:30");
    edit(&mut app, &ctx, "Anlass", "Rückfrage");
    app.finish_typing();
    let e = &app.db.load(app.id)?.entries[&key];
    assert_eq!(e.channel, "Portal");
    assert_eq!(e.people[0].name, "Alex Beispiel");
    assert_eq!(e.appointments[0].time, "2029-03-18 10:30");
    let text = e.appointments[0].calendar(&e.job, &e.people).unwrap();
    assert!(text.contains("SUMMARY:Rückfrage: Rust Developer"));
    assert!(text.contains("DTSTART;TZID=Europe/Berlin:20290318T103000"));
    assert!(text.replace("\r\n ", "").contains("Alex Beispiel"));
    let file = dir.path().join("Termin.ics");
    App::write_calendar(&file, &text)?;
    assert_eq!(std::fs::read_to_string(file)?, text);
    Ok(())
}

fn remove_first(app: &mut App, ctx: &egui::Context) {
    let items = frame_of(TALL.y, app, ctx, vec![]);
    let pos = items
        .iter()
        .filter(|(s, _)| s == "Termin entfernen")
        .map(|(_, pos)| *pos)
        .min_by(|a, b| a.y.total_cmp(&b.y))
        .unwrap();
    let click = |pressed| Input::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    frame_of(
        TALL.y,
        app,
        ctx,
        vec![Input::PointerMoved(pos), click(true)],
    );
    frame_of(TALL.y, app, ctx, vec![click(false)]);
}

#[test]
fn deleting_appointments_preserves_old_calendar_ids_and_never_reuses_them() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, key) = open(dir.path())?;
    let e = app.w.entries.get_mut(&key).unwrap();
    e.appointments = serde_json::from_str(
        r#"[
        {"title":"Erster","time":"2029-01-11 08:30"},
        {"title":"Zweiter","time":"2029-02-11 09:30"}
    ]"#,
    )?;
    assert!(e.appointments.iter().all(|a| a.uid.is_none()));
    app.save(&key)?;
    let legacy = |index| {
        let mut hash = DefaultHasher::new();
        format!("{key} {index}").hash(&mut hash);
        hash.finish()
    };
    press_at(&mut app, &ctx, TALL, "Kontakte und Termine");
    output(&mut app, &ctx, TALL, vec![]);
    remove_first(&mut app, &ctx);
    let saved = app.db.load(app.id)?;
    let e = &saved.entries[&key];
    assert_eq!(e.appointments.len(), 1);
    assert_eq!(e.appointments[0].title, "Zweiter");
    let text = e.appointments[0].calendar(&e.job, &e.people).unwrap();
    assert!(text.contains(&format!("UID:{:016x}@jobfinder\r\n", legacy(2))));
    assert!(!text.contains(&format!("UID:{:016x}@jobfinder", legacy(1))));
    edit(&mut app, &ctx, "Termin (", "2029-02-12 11:30");
    press_at(&mut app, &ctx, TALL, "Termin hinzufügen");
    let added = app.w.entries[&key].appointments[1].uid.unwrap();
    assert_ne!(added, legacy(2));
    assert_ne!(added, legacy(1));
    let saved = app.db.load(app.id)?;
    assert_eq!(saved.entries[&key].appointments[0].uid, Some(legacy(2)));
    remove_first(&mut app, &ctx);
    drop(app);
    let app = App::new(Store::open(dir.path())?, false)?;
    let e = &app.w.entries[&key];
    assert_eq!(e.appointments.len(), 1);
    assert_eq!(e.appointments[0].uid, Some(added));
    Ok(())
}

#[test]
fn calendar_write_failure_names_a_remedy_without_personal_details() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("fehlt").join("Vorstellung.ics");
    let message = App::write_calendar(&file, "Vertraulicher Inhalt")
        .unwrap_err()
        .to_string();
    assert!(message.contains("Kalenderdatei") && message.contains("anderen Ordner"));
    assert!(!message.contains("Vertraulicher Inhalt") && !message.contains("Vorstellung.ics"));
    Ok(())
}

#[test]
fn monthly_proof_links_back_to_selected_month_and_logs_each_supplement() -> Result<()> {
    use super::shell::find;
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    ctx.style_mut(|s| s.animation_time = 0.);
    let snapshot = Job {
        company: "Siehe Anzeige (Mail von example.invalid)".into(),
        source: "Jobalarm".into(),
        ..Default::default()
    };
    let current = Job {
        title: "Aktueller Titel".into(),
        company: "Aktuelle Firma".into(),
        source: "Manuell".into(),
        ..Default::default()
    };
    for (key, date) in [("früher", "2026-11-02"), ("später", "2026-12-01")] {
        app.w.entries.insert(
            key.into(),
            Entry {
                job: current.clone(),
                applied_job: Some(if key == "früher" {
                    snapshot.clone()
                } else {
                    current.clone()
                }),
                status: "Beworben".into(),
                channel: "E-Mail".into(),
                origin: "Empfehlung".into(),
                applied_on: date.into(),
                ..Default::default()
            },
        );
        app.save(key)?;
    }
    app.open_page(Page::Report);
    press_at(&mut app, &ctx, TALL, "Monat");
    press_at(&mut app, &ctx, TALL, "11/2026");
    press_at(
        &mut app,
        &ctx,
        TALL,
        "Ohne Stellentitel · Keine Angabe: Arbeitgeber, Stelle",
    );
    assert_eq!(app.selected.as_deref(), Some("früher"));
    edit(&mut app, &ctx, "Arbeitgeber im Nachweis", "Muster");
    output(&mut app, &ctx, TALL, vec![Input::Text(" GmbH".into())]);
    edit(&mut app, &ctx, "Stellentitel im Nachweis", "Küchenhilfe");
    press_at(&mut app, &ctx, TALL, "← Zum Nachweis · 11/2026");
    assert_eq!(app.page, Page::Report);
    let list = output(&mut app, &ctx, TALL, vec![]);
    let row = "02.11.2026 · Küchenhilfe · Muster GmbH";
    assert!(find(&list, row).is_some());
    assert!(find(&list, "01.12.2026").is_none());
    assert!(
        !frame_of(TALL.y, &mut app, &ctx, vec![])
            .iter()
            .any(|(s, _)| s.starts_with("Angaben fehlen bei"))
    );
    press_at(&mut app, &ctx, TALL, row);
    edit(
        &mut app,
        &ctx,
        "Arbeitgeber im Nachweis",
        "Neue Muster GmbH",
    );
    app.open_page(Page::Applications);
    app.select(Some("früher".into()));
    let details = output(&mut app, &ctx, TALL, vec![]);
    assert!(find(&details, "← Zur Liste").is_some());
    assert!(find(&details, "← Zum Nachweis").is_none());
    drop(app);
    let app = App::new(Store::open(dir.path())?, false)?;
    let e = &app.w.entries["früher"];
    assert_eq!(e.job, current);
    assert_eq!(e.applied_job.as_ref(), Some(&snapshot));
    assert_eq!(e.proof_title, "Küchenhilfe");
    assert_eq!(e.proof_company, "Neue Muster GmbH");
    assert_eq!(e.activity.len(), 3);
    assert!(e.activity[0].text.contains("Muster GmbH"));
    assert!(e.activity[1].text.contains("Küchenhilfe"));
    assert!(
        e.activity[2]
            .text
            .contains("von „Muster GmbH“ auf „Neue Muster GmbH“")
    );
    assert!(app.w.entries["später"].proof_company.is_empty());
    Ok(())
}

#[test]
fn report_explains_empty_demo_and_leads_back_to_applications() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    let key = app.w.entries.keys().next().unwrap().clone();
    app.decide(&key, "Beworben")?;
    app.open_page(Page::Report);
    let list = frame_of(TALL.y, &mut app, &ctx, vec![]);
    assert!(
        list.iter()
            .any(|(s, _)| s.starts_with("1 Beispiel aus der Offline-Demo"))
    );
    assert!(
        list.iter()
            .any(|(s, _)| s == "Noch keine bestätigte Bewerbung")
    );
    assert!(!list.iter().any(|(s, _)| s.contains("Als PDF speichern")));
    press_at(&mut app, &ctx, TALL, "Bewerbungen ansehen");
    assert_eq!(app.page, Page::Applications);
    assert_eq!(app.w.entries[&key].status, "Beworben");
    Ok(())
}

#[test]
fn undo_removes_only_the_application_date_added_by_that_decision() -> Result<()> {
    for previous in ["Gespräch", "Versand prüfen"] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx, key) = open(dir.path())?;
        app.decide(&key, previous)?;
        assert!(app.w.entries[&key].applied_on.is_empty());
        app.decide(&key, "Beworben")?;
        let automatic = app.w.entries[&key].applied_on.clone();
        assert!(details::date(&automatic).is_some());
        app.undo()?;
        let saved = app.db.load(app.id)?;
        assert_eq!(saved.entries[&key].status, previous);
        assert!(saved.entries[&key].applied_on.is_empty());

        app.decide(&key, "Beworben")?;
        edit(&mut app, &ctx, "Beworben am", "2019-10-03");
        app.undo()?;
        assert_eq!(app.db.load(app.id)?.entries[&key].applied_on, "2019-10-03");
        app.decide(&key, "Beworben")?;
        app.undo()?;
        assert_eq!(app.db.load(app.id)?.entries[&key].applied_on, "2019-10-03");

        // A date explicitly re-entered by the user can even be today's date.
        app.w.entries.get_mut(&key).unwrap().applied_on.clear();
        app.decide(&key, "Beworben")?;
        edit(&mut app, &ctx, "Beworben am", "2019-10-03");
        edit(&mut app, &ctx, "Beworben am", &automatic);
        app.undo()?;
        assert_eq!(app.db.load(app.id)?.entries[&key].applied_on, automatic);
    }
    Ok(())
}

#[test]
fn an_open_correction_expires_when_the_status_or_its_revision_changes() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, key) = open(dir.path())?;
    app.decide(&key, "Versand prüfen")?;
    for change_status in [true, false] {
        press_at(&mut app, &ctx, TALL, "Status");
        press_at(&mut app, &ctx, TALL, "Merkliste");
        assert!(app.correction.is_some());
        let e = app.w.entries.get_mut(&key).unwrap();
        if change_status {
            details::set_status(e, "Beworben");
        } else {
            e.decision_revision += 1;
        }
        let out = output(&mut app, &ctx, TALL, vec![]);
        assert!(shell::find(&out, "Status korrigieren").is_none());
        assert!(app.correction.is_none());
        assert_eq!(app.w.entries[&key].status, "Beworben");
    }
    Ok(())
}
