use super::shell::{demo_app, output};
use super::*;

const SIZE: egui::Vec2 = egui::vec2(1180., 800.);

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
