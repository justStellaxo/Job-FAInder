use super::*;
use egui::{Event as Input, Pos2, RawInput, Rect, Shape};
use std::time::Instant;

fn frame(app: &mut App, ctx: &egui::Context, events: Vec<Input>) -> Vec<(String, Pos2)> {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, [1180., 800.].into())),
        events,
        ..Default::default()
    };
    let out = ctx.run(input, |ctx| app.render(ctx));
    assert!(app.error.is_empty(), "{}", app.error);
    out.shapes
        .into_iter()
        .filter_map(|s| {
            if let Shape::Text(t) = s.shape {
                Some((
                    t.galley.text().to_string(),
                    t.visual_bounding_rect().center(),
                ))
            } else {
                None
            }
        })
        .collect()
}

fn click(app: &mut App, ctx: &egui::Context, label: &str) {
    let items = frame(app, ctx, vec![]);
    let pos = items
        .iter()
        .find(|(s, _)| s == label)
        .unwrap_or_else(|| panic!("{label} missing: {items:?}"))
        .1;
    let button = |pressed| Input::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    frame(app, ctx, vec![Input::PointerMoved(pos), button(true)]);
    frame(app, ctx, vec![button(false)]);
}

fn finish(app: &mut App) -> Result<()> {
    let deadline = Instant::now() + Duration::from_secs(5);
    while app.pending.is_some() {
        app.receive()?;
        ensure!(Instant::now() < deadline, "Suchlauf blockiert");
        std::thread::yield_now();
    }
    Ok(())
}

#[test]
fn click_through_offline_workflow() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = App::new(Store::open(dir.path())?, false)?;
    let ctx = egui::Context::default();
    style(&ctx);
    app.new_name = "Test".into();
    click(&mut app, &ctx, "Profil anlegen");
    assert_ne!(app.id, 0);
    app.w.profile.query = "Rust".into();
    click(&mut app, &ctx, "Offline-Demo starten");
    finish(&mut app)?;
    assert_eq!(app.page, Page::Results);
    assert_eq!(app.w.entries.len(), 3);
    click(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    click(&mut app, &ctx, "Merken →");
    assert_eq!(app.w.entries[&key].status, "Merkliste");
    let next = app.selected.clone().unwrap();
    let start = frame(&mut app, &ctx, vec![])
        .into_iter()
        .find(|(s, _)| s == "← Hier wischen →")
        .unwrap()
        .1;
    let end = start - egui::vec2(100., 0.);
    let button = |pos, pressed| Input::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    frame(
        &mut app,
        &ctx,
        vec![Input::PointerMoved(start), button(start, true)],
    );
    frame(&mut app, &ctx, vec![Input::PointerMoved(end)]);
    frame(&mut app, &ctx, vec![button(end, false)]);
    assert_eq!(app.w.entries[&next].status, "Ignoriert");
    click(&mut app, &ctx, "Bewerbungen");
    assert!(
        frame(&mut app, &ctx, vec![])
            .iter()
            .any(|(s, _)| s == "Rust Developer")
    );
    drop(app);
    let mut app = App::new(Store::open(dir.path())?, false)?;
    assert_eq!(app.w.entries[&key].status, "Merkliste");
    for &(page, _) in PAGES {
        app.page = page;
        frame(&mut app, &ctx, vec![]);
    }
    Ok(())
}

#[test]
fn partial_results_do_not_disappear_on_error() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = App::new(Store::open(dir.path())?, false)?;
    app.new_name = "Test".into();
    app.create()?;
    app.local_url = "https://example.org".into();
    app.search(vec![Source::new("Demo", ""), Source::new("SearXNG", "")])?;
    finish(&mut app)?;
    let w = app.db.load(app.id)?;
    assert_eq!(w.runs[0].failed, vec![Source::new("SearXNG", "")]);
    assert_eq!(w.entries.len(), 3);
    Ok(())
}

#[test]
fn resume_to_reviewed_draft_and_delete() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("test.txt");
    let sample = "Beispiel\nRust und SQL";
    std::fs::write(&file, sample)?;
    let mut app = App::new(Store::open(dir.path())?, false)?;
    app.new_name = "Demo".into();
    app.create()?;
    app.launch("Import", move || Event::Resume(cv::read(&file)));
    finish(&mut app)?;
    let ctx = egui::Context::default();
    style(&ctx);
    app.page = Page::Resume;
    click(&mut app, &ctx, "Rust");
    assert!(app.w.profile.confirmed.iter().any(|x| x == "Rust"));
    app.search(vec![Source::new("Demo", "")])?;
    finish(&mut app)?;
    click(&mut app, &ctx, "Rust Developer");
    click(&mut app, &ctx, "Vollständigen CV als Entwurf übernehmen");
    let key = app.selected.clone().unwrap();
    let w = app.db.load(app.id)?;
    assert_eq!(w.entries[&key].draft.trim(), sample);
    assert!(!app.approved);
    let output = dir.path().join("export.docx");
    cv::export(&output, &w.entries[&key].draft)?;
    assert!(cv::read(&output)?.contains("Rust und SQL"));
    click(&mut app, &ctx, "Lebenslauf");
    click(
        &mut app,
        &ctx,
        "Lebenslauf, Bestätigungen und alle zugehörigen Entwürfe entfernen",
    );
    click(&mut app, &ctx, "Endgültig löschen");
    let w = app.db.load(app.id)?;
    assert!(
        w.profile.cv.is_empty()
            && w.profile.confirmed.is_empty()
            && w.entries[&key].draft.is_empty()
    );
    assert!(output.exists());
    Ok(())
}
