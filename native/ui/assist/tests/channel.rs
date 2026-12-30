//! Exercise the real handover and the monthly report without opening a browser.
use super::*;

fn screen(
    app: &mut App,
    ctx: &egui::Context,
    events: Vec<egui::Event>,
) -> Vec<(String, egui::Pos2)> {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1180., 5000.),
        )),
        events,
        ..Default::default()
    };
    let out = ctx.run(input, |ctx| app.render(ctx));
    assert!(app.error.is_empty(), "{}", app.error);
    out.shapes
        .into_iter()
        .filter_map(|s| match s.shape {
            egui::Shape::Text(t) => Some((
                t.galley.text().to_owned(),
                t.visual_bounding_rect().center(),
            )),
            _ => None,
        })
        .collect()
}

fn press(app: &mut App, ctx: &egui::Context, text: &str) {
    screen(app, ctx, vec![]);
    let pos = screen(app, ctx, vec![])
        .into_iter()
        .find(|(s, _)| s == text)
        .unwrap_or_else(|| panic!("Fehlt: {text}"))
        .1;
    let button = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    screen(app, ctx, vec![egui::Event::PointerMoved(pos), button(true)]);
    screen(app, ctx, vec![button(false)]);
}

#[test]
fn releasing_a_filled_form_leaves_the_next_manual_application_without_a_channel() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, key, before, address) = app(dir.path())?;
    let e = app.w.entries.get_mut(&key).unwrap();
    e.origin = "Hinweis aus dem Team".into();
    let job = e.applied_job.as_mut().unwrap();
    job.title = "Fachkraft".into();
    job.source = "Greenhouse".into();
    job.company = "Beispiel GmbH".into();
    e.job = job.clone();
    app.assisted(
        app.id,
        &key,
        &before,
        &address,
        &Contact::default(),
        outcome(Stage::Filled),
    )?;
    app.open_page(Page::Applications);
    app.select(Some(key.clone()));
    let ctx = egui::Context::default();
    style(&ctx);
    press(
        &mut app,
        &ctx,
        "Geprüft: Es wurde keine Bewerbung abgesendet",
    );
    press(&mut app, &ctx, "Sperre aufheben");
    assert!(!app.db.locked(&address)?);
    drop(app);
    let mut app = App::new(Store::open(dir.path())?, false)?;
    let e = &app.w.entries[&key];
    assert_eq!(e.status, "In Arbeit");
    assert!(e.channel.is_empty());
    assert_eq!(e.origin, "Hinweis aus dem Team");
    assert!(
        e.activity
            .iter()
            .any(|a| a.text.contains("Bewerbungsweg") && a.text.contains("Browserassistenz"))
    );
    app.decide(&key, "Beworben")?;
    app.open_page(Page::Report);
    let hint = "Fachkraft · Beispiel GmbH: Bewerbungsweg";
    press(&mut app, &ctx, hint);
    screen(&mut app, &ctx, vec![]);
    screen(&mut app, &ctx, vec![egui::Event::Text("E-Mail".into())]);
    app.finish_typing();
    assert_eq!(app.db.load(app.id)?.entries[&key].channel, "E-Mail");
    app.open_page(Page::Report);
    let report = screen(&mut app, &ctx, vec![]);
    assert!(
        report
            .iter()
            .any(|(s, _)| s.contains("Bewerbungsweg: E-Mail"))
    );
    assert!(!report.iter().any(|(s, _)| s.contains("Browserassistenz")));
    Ok(())
}

#[test]
fn a_status_correction_archives_the_last_channel_once_and_a_new_handover_uses_its_own() -> Result<()>
{
    let dir = tempfile::tempdir()?;
    let (mut app, key, before, address) = app(dir.path())?;
    app.assisted(
        app.id,
        &key,
        &before,
        &address,
        &Contact::default(),
        outcome(Stage::Nothing),
    )?;
    let e = app.w.entries.get_mut(&key).unwrap();
    e.channel = "Einschreiben".into();
    app.decide(&key, "Beworben")?;
    assert_eq!(app.w.entries[&key].channel, "Einschreiben");
    app.decide(&key, "Gespräch")?;
    app.w.entries.get_mut(&key).unwrap().channel = "Persönlich".into();
    app.undo()?;
    assert_eq!(app.w.entries[&key].channel, "Persönlich");
    app.decide(&key, "Merkliste")?;
    assert!(app.undo.is_none());
    app.decide(&key, "In Arbeit")?;
    app.undo()?;
    let e = &app.db.load(app.id)?.entries[&key];
    assert_eq!(e.status, "Merkliste");
    assert!(e.channel.is_empty());
    assert_eq!(
        e.activity
            .iter()
            .filter(|a| a.text.contains("Persönlich"))
            .count(),
        1
    );
    let mut next = e.clone();
    hand_over(&mut next, "Test.docx", "Test".into(), true);
    assert_eq!(next.channel, "Browserassistenz");
    app.db.reserve(app.id, &key, &mut next, &address)?;
    app.w.entries.insert(key.clone(), next);
    app.decide_with_form(&key, "Beworben", Some(&address))?;
    assert_eq!(
        app.db.load(app.id)?.entries[&key].channel,
        "Browserassistenz"
    );
    app.undo()?;
    assert_eq!(app.w.entries[&key].status, "Versand prüfen");
    assert_eq!(app.w.entries[&key].channel, "Browserassistenz");
    assert!(app.db.locked(&address)?);
    Ok(())
}

#[test]
fn a_failed_handover_preserves_a_deliberate_channel_until_the_application_is_corrected() {
    for channel in ["Portal", "Browserassistenz"] {
        let mut before = Entry {
            status: "In Arbeit".into(),
            channel: channel.into(),
            ..Default::default()
        };
        for result in [Stage::Nothing, Stage::Confirmed] {
            let mut attempted = before.clone();
            hand_over(&mut attempted, "Test.pdf", "Test".into(), true);
            attempted.status = "Versand prüfen".into();
            settle(
                &mut attempted,
                &before,
                &Contact::default(),
                &outcome(result),
            );
            assert_eq!(attempted.channel, channel);
            before = attempted;
        }
        assert_eq!(before.status, "Beworben");
        set_status(&mut before, "Zurückgezogen");
        assert_eq!(before.channel, channel);
        set_status(&mut before, "Neu");
        set_status(&mut before, "Gespräch");
        assert!(before.channel.is_empty());
        assert!(
            before
                .activity
                .iter()
                .any(|a| a.text.contains("Bewerbungsweg") && a.text.contains(channel))
        );
    }
}

#[test]
fn older_corrected_entries_do_not_lend_their_channel_to_a_new_application() {
    let old = Entry {
        status: "Merkliste".into(),
        channel: "E-Mail".into(),
        origin: "Aushang".into(),
        applied_job: Some(Job::default()),
        activity: vec![Activity {
            text: "Beworben → Merkliste".into(),
            time: "2026-03-01 15:00".into(),
        }],
        ..Default::default()
    };
    let mut manual = old.clone();
    set_status(&mut manual, "Beworben");
    assert!(manual.channel.is_empty());
    assert_eq!(manual.origin, "Aushang");
    let mut assisted = old;
    hand_over(&mut assisted, "Test.pdf", "Test".into(), false);
    assert_eq!(assisted.channel, "Browserassistenz");
    for e in [manual, assisted] {
        assert_eq!(
            e.activity
                .iter()
                .filter(|a| a.text.contains("E-Mail"))
                .count(),
            1
        );
    }
}

#[test]
fn retrying_a_corrected_legacy_entry_without_handover_cannot_invent_a_channel() {
    for stale in ["E-Mail", "Browserassistenz"] {
        let old = Entry {
            status: "In Arbeit".into(),
            channel: stale.into(),
            applied_job: Some(Job::default()),
            activity: vec![Activity {
                text: "Versand prüfen → In Arbeit".into(),
                time: "2026-03-01 15:00".into(),
            }],
            ..Default::default()
        };
        let mut attempted = old.clone();
        hand_over(&mut attempted, "Test.pdf", "Test".into(), false);
        attempted.status = "Versand prüfen".into();
        settle(
            &mut attempted,
            &old,
            &Contact::default(),
            &outcome(Stage::Nothing),
        );
        assert_eq!(attempted.status, "In Arbeit");
        assert!(attempted.channel.is_empty());
        assert!(
            attempted
                .activity
                .iter()
                .any(|a| a.text.contains(stale) && a.text.contains("Korrektur"))
        );
    }
}
