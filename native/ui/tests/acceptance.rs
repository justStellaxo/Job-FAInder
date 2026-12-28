use super::shell::{demo_app, find, output, press_at};
use super::*;
use crate::browser::{Document, Outcome, Stage, Target};
use crate::ui::apply::Export;
use std::sync::Mutex;

const SIZE: egui::Vec2 = egui::vec2(1180., 800.);
const TALL: egui::Vec2 = egui::vec2(1280., 5000.);

/// Drag from the swipe hint by `delta` and release there.
fn swipe(app: &mut App, ctx: &egui::Context, delta: egui::Vec2) {
    let start = frame(app, ctx, vec![])
        .into_iter()
        .find(|(s, _)| s == "← Hier wischen →")
        .unwrap()
        .1;
    let end = start + delta;
    let button = |pos, pressed| Input::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    for events in [
        vec![Input::PointerMoved(start), button(start, true)],
        vec![Input::PointerMoved(end)],
        vec![button(end, false)],
    ] {
        frame(app, ctx, events);
    }
}

/// Neither direction may prepare, lock or record an application.
fn nothing_sent(app: &App, key: &str) -> Result<()> {
    let e = &app.db.load(app.id)?.entries[key];
    assert!(e.applied_on.is_empty() && e.applied_job.is_none());
    assert!(e.versions.is_empty() && e.form_address.is_empty());
    assert!(!app.approved && app.pending.is_none());
    assert!(!app.db.locked(&e.job.url)?);
    Ok(())
}

#[test]
fn swiping_right_keeps_and_left_ignores_without_ever_sending() -> Result<()> {
    for (x, status) in [(100., "Merkliste"), (-100., "Ignoriert")] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = demo_app(dir.path())?;
        click(&mut app, &ctx, "Rust Developer");
        let key = app.selected.clone().unwrap();
        // A short or mostly vertical movement is not a decision.
        for delta in [egui::vec2(x / 2., 0.), egui::vec2(x, 80.)] {
            swipe(&mut app, &ctx, delta);
            assert_eq!(app.selected.as_ref(), Some(&key), "{delta:?}");
            assert_eq!(app.w.entries[&key].status, "Neu", "{delta:?}");
        }
        swipe(&mut app, &ctx, egui::vec2(x, 0.));
        assert_eq!(app.w.entries[&key].status, status);
        assert_eq!(app.db.load(app.id)?.entries[&key].status, status);
        assert_ne!(app.selected.as_ref(), Some(&key));
        nothing_sent(&app, &key)?;
    }
    Ok(())
}

#[test]
fn both_decision_keys_do_the_same_as_the_swipe() -> Result<()> {
    for (key, status) in [(Key::M, "Merkliste"), (Key::I, "Ignoriert")] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = demo_app(dir.path())?;
        click(&mut app, &ctx, "Rust Developer");
        let job = app.selected.clone().unwrap();
        for pressed in [true, false] {
            let event = Input::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Modifiers::ALT,
            };
            output(&mut app, &ctx, SIZE, vec![event]);
        }
        assert_eq!(app.db.load(app.id)?.entries[&job].status, status);
        nothing_sent(&app, &job)?;
    }
    Ok(())
}

type Call = (String, String, String, String, Vec<u8>, bool);

/// The assistant runs on a worker thread. Only one test uses this list.
static CALLS: Mutex<Vec<Call>> = Mutex::new(Vec::new());

/// Stands in for Chrome: keep what was handed over, transmit nothing.
fn record(
    target: &Target,
    title: &str,
    _: &str,
    contact: &Contact,
    file: &Document,
    send: bool,
) -> Result<Outcome> {
    let (name, bytes) = file.file();
    CALLS.lock().unwrap().push((
        target.address().into(),
        title.into(),
        contact.email.clone(),
        name.into(),
        bytes.into(),
        send,
    ));
    Ok(Outcome {
        stage: if send {
            Stage::Confirmed
        } else {
            Stage::Filled
        },
        text: "Ergebnis.".into(),
        filled: vec!["E-Mail".into()],
        open: vec![],
    })
}

#[test]
fn the_chosen_action_and_exact_file_reach_the_browser_and_the_archive() -> Result<()> {
    const URL: &str = "https://job-boards.greenhouse.io/example/jobs/123";
    for (action, proceed, send, status) in [
        (
            "Nur ausfüllen",
            "Jetzt nur ausfüllen",
            false,
            "Versand prüfen",
        ),
        (
            "Diese Bewerbung einmal absenden",
            "Jetzt einmal absenden",
            true,
            "Beworben",
        ),
    ] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = demo_app(dir.path())?;
        let original = documents::pdf("CV", &format!("Alex Beispiel {send}"))?;
        let path = dir.path().join("Original.pdf");
        std::fs::write(&path, &original)?;
        app.import_cv(&path);
        finish(&mut app)?;
        let c = &mut app.w.profile.contact;
        c.first = "Alex".into();
        c.last = "Beispiel".into();
        c.email = "alex@example.invalid".into();
        let job = Job {
            id: "Greenhouse:example:123".into(),
            title: "Rust Labor".into(),
            company: "Arbeitgeber GmbH".into(),
            source: "Greenhouse".into(),
            url: URL.into(),
            ..Default::default()
        };
        let board = Source::new("Greenhouse", "example");
        let key = app.w.add(job.clone(), Some(board)).unwrap();
        app.save(&key)?;
        app.page = Page::Results;
        app.select(Some(key.clone()));
        // Drawing a newly opened posting resets the inputs of the form.
        output(&mut app, &ctx, TALL, vec![]);
        app.assist.simulated = Some(record);
        CALLS.lock().unwrap().clear();
        press_at(
            &mut app,
            &ctx,
            TALL,
            "Stelle, Kontaktdaten und Datei geprüft",
        );
        app.detail.sample_board = Some(Ok(vec![job].into()));
        press_at(&mut app, &ctx, TALL, action);
        finish(&mut app)?;
        // Checking the posting alone hands nothing over.
        assert!(CALLS.lock().unwrap().is_empty() && !app.db.locked(URL)?);
        assert!(app.w.entries[&key].versions.is_empty());
        press_at(&mut app, &ctx, TALL, proceed);
        finish(&mut app)?;
        assert!(app.error.is_empty(), "{}", app.error);
        assert_eq!(
            *CALLS.lock().unwrap(),
            [(
                URL.to_owned(),
                "Rust Labor".to_owned(),
                "alex@example.invalid".to_owned(),
                "Original.pdf".to_owned(),
                original.clone(),
                send
            )]
        );
        let e = &app.db.load(app.id)?.entries[&key];
        assert_eq!((e.status.as_str(), e.versions.len()), (status, 1));
        let file = e.versions[0].file.as_ref().expect("archivierte Datei");
        assert_eq!(file.name, "Original.pdf");
        assert_eq!(app.db.version_file(app.id, file)?, original);
        assert!(app.db.locked(URL)?);
    }
    Ok(())
}

#[test]
fn exchanged_cv_lines_block_the_export_until_confirmed() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    app.w.profile.cv =
        "Beispiel GmbH\n2015 – 2016\nSachbearbeitung\n\nMuster AG\n2016 – 2024\nTeamleitung".into();
    click(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    let approve = "Ich habe die Unterlagen";
    let path = dir.path().join("Lebenslauf.docx");
    app.w.entries.get_mut(&key).unwrap().draft =
        "Beispiel GmbH\n2016 – 2024\nTeamleitung\n\nMuster AG\n2015 – 2016\nSachbearbeitung".into();
    for n in 1..=2 {
        let out = output(&mut app, &ctx, TALL, vec![]);
        assert!(find(&out, approve).is_none());
        app.approved = true;
        assert!(
            app.export_to(&key, Export::Draft("Word"), path.clone())
                .is_err()
        );
        assert!(!path.exists());
        app.approved = false;
        press_at(&mut app, &ctx, TALL, &format!("Aussage {n} bestätigen"));
    }
    press_at(&mut app, &ctx, TALL, approve);
    app.export_to(&key, Export::Draft("Word"), path.clone())?;
    assert!(path.exists());
    // The newest job first is only another order.
    app.w.entries.get_mut(&key).unwrap().draft =
        "Muster AG\n2016 – 2024\nTeamleitung\n\nBeispiel GmbH\n2015 – 2016\nSachbearbeitung".into();
    output(&mut app, &ctx, TALL, vec![]);
    let out = output(&mut app, &ctx, TALL, vec![]);
    assert!(find(&out, "Aussage 1 bestätigen").is_none());
    assert!(find(&out, approve).is_some());
    Ok(())
}
