mod acceptance;
mod approval;
mod background;
mod backup;
mod groups;
mod offline;
mod papers;
mod reminders;
mod result_filters;
mod saving;
mod saving_paths;
mod shell;
mod skills;
mod status;
mod tracking;

use super::*;
use egui::{Event as Input, Pos2, RawInput, Rect, Shape};
use std::time::Instant;

fn frame(app: &mut App, ctx: &egui::Context, events: Vec<Input>) -> Vec<(String, Pos2)> {
    frame_of(800., app, ctx, events)
}

/// Texts below the window are not drawn, so long pages need more height.
fn frame_of(
    height: f32,
    app: &mut App,
    ctx: &egui::Context,
    events: Vec<Input>,
) -> Vec<(String, Pos2)> {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, [1180., height].into())),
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

#[track_caller]
pub(super) fn finish(app: &mut App) -> Result<()> {
    receive_until_idle(app).map(drop)
}

#[track_caller]
fn receive_until_idle(app: &mut App) -> Result<u64> {
    receive_before(app, Instant::now() + Duration::from_secs(5))
}

#[track_caller]
fn receive_before(app: &mut App, deadline: Instant) -> Result<u64> {
    let mut polls = 0;
    while app.pending.is_some() || app.live.is_some() {
        polls += 1;
        app.receive()?;
        // The last event may already have completed the task while this
        // thread was descheduled. Only time out work that is still pending.
        if app.pending.is_none() && app.live.is_none() {
            break;
        }
        ensure!(
            Instant::now() < deadline,
            "Zeitlimit in {} nach {polls} Abfragen (Suche aktiv {}, andere Aufgabe aktiv {})",
            std::panic::Location::caller(),
            app.live.is_some(),
            app.pending.is_some(),
        );
        // Like render(), process a buffered batch immediately. While waiting
        // for a worker, leave the CPU available even on a busy test runner.
        let buffered = app.live.as_ref().is_some_and(|s| s.batch.is_some());
        if !buffered {
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    Ok(polls)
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
    assert_eq!(w.runs[0].ok, vec![Source::new("Demo", "")]);
    assert!(w.runs[0].logs[0].starts_with("Demo: 3 geladen · 3 übernommen · 0 gefiltert"));
    assert_eq!(w.entries.len(), 3);
    app.w.runs[0].ok.push(Source::new("Lever", "acme"));
    let ctx = egui::Context::default();
    style(&ctx);
    app.page = Page::Search;
    let shown = |app: &mut App, needle: &str| {
        let items = frame_of(3000., app, &ctx, vec![]);
        items.iter().any(|(s, _)| s.contains(needle))
    };
    assert!(!shown(&mut app, "zuletzt erfolgreich"));
    click(&mut app, &ctx, "Quellen und Importe");
    click(&mut app, &ctx, "Regeln und Obergrenzen der Quellen");
    std::thread::sleep(Duration::from_millis(150));
    assert!(shown(&mut app, "zuletzt erfolgreich"));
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
    app.import_cv(&file);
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
        "Lebenslauf, Bestätigungen, alle Entwürfe und Anschreiben entfernen",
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

#[test]
fn single_profile_backup_uses_singular_labels() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = App::new(Store::open(dir.path())?, false)?;
    app.new_name = "Test".into();
    app.create()?;
    app.search(vec![Source::new("Demo", "")])?;
    finish(&mut app)?;
    let attachment = app.db.add_file(app.id, "Anlage.pdf", b"%PDF-1.6 test")?;
    app.w.profile.documents.push(attachment);
    app.db.save_profile(app.id, &app.w.profile)?;
    let (key, entry) = app.w.entries.iter_mut().next().unwrap();
    app.db
        .reserve(app.id, key, entry, "https://example.org/stelle")?;
    let backup = dir.path().join("test.sqlite3");
    app.db.backup(&backup)?;
    app.check_backup(&backup)?;
    assert!(app.pending.is_some());
    finish(&mut app)?;
    app.select(None);
    app.page = Page::Settings;
    let ctx = egui::Context::default();
    style(&ctx);
    frame(&mut app, &ctx, vec![]);
    let view = frame(&mut app, &ctx, vec![]);
    for label in [
        "Test: 3 Stellen, 1 Suchlauf, ohne Lebenslauf, 1 Datei",
        "1 Profil, 1 Versandsperre",
    ] {
        assert!(view.iter().any(|(s, _)| s == label), "{label}");
    }
    Ok(())
}

#[test]
fn import_report_and_restore() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let old = dir.path().join("old.db");
    let sql = include_str!("../store/legacy_0008.sql").replace("\r\n", "\n");
    rusqlite::Connection::open(&old)?.execute_batch(&sql)?;
    let mut app = App::new(Store::open(dir.path())?, false)?;
    let ctx = egui::Context::default();
    style(&ctx);
    let empty = dir.path().join("empty.sqlite3");
    app.db.backup(&empty)?;
    app.import_file(&old)?;
    assert!(app.pending.is_some());
    finish(&mut app)?;
    assert_eq!(app.page, Page::Settings);
    let shown = |app: &mut App, ctx: &egui::Context, part: &str| {
        frame(app, ctx, vec![])
            .iter()
            .any(|(s, _)| s.contains(part))
    };
    assert!(shown(
        &mut app,
        &ctx,
        "Gemerkte Quellen: 4 gelesen · 3 übernommen · 1 ausgelassen"
    ));

    let backup = dir.path().join("backup.sqlite3");
    app.db.backup(&backup)?;
    app.db.delete(app.id)?;
    app.switch(app.db.profiles()?[0].0)?;
    click(&mut app, &ctx, "Einstellungen");
    app.check_backup(&old)?;
    assert!(app.pending.is_some());
    assert!(finish(&mut app).is_err());
    app.check_backup(&backup)?;
    assert!(app.pending.is_some());
    finish(&mut app)?;
    assert!(shown(
        &mut app,
        &ctx,
        "Backend Köln (Import): 5 Stellen, 0 Suchläufe, mit Lebenslauf"
    ));
    click(&mut app, &ctx, "Jetzt wiederherstellen");
    assert!(app.pending.is_none());
    assert_eq!(app.profiles.len(), 1);
    click(
        &mut app,
        &ctx,
        "Aktuelle Daten durch diese Sicherung ersetzen",
    );
    click(&mut app, &ctx, "Jetzt wiederherstellen");
    assert!(app.pending.is_some());
    finish(&mut app)?;
    assert_eq!((app.profiles.len(), app.w.entries.len()), (2, 5));

    // An edit whose save failed must not end up in the restored data.
    let key = app.w.entries.keys().next().unwrap().clone();
    app.w.entries.get_mut(&key).unwrap().notes = "Ungespeichert".into();
    app.unsaved.insert(key.clone());
    app.check_backup(&backup)?;
    assert!(app.pending.is_some());
    finish(&mut app)?;
    app.restore_backup()?;
    assert!(app.pending.is_some());
    finish(&mut app)?;
    assert_ne!(app.w.entries[&key].notes, "Ungespeichert");
    assert_ne!(app.db.load(app.id)?.entries[&key].notes, "Ungespeichert");

    // A backup without any profile must not leave the app on a missing one.
    app.check_backup(&empty)?;
    assert!(app.pending.is_some());
    finish(&mut app)?;
    click(
        &mut app,
        &ctx,
        "Aktuelle Daten durch diese Sicherung ersetzen",
    );
    click(&mut app, &ctx, "Jetzt wiederherstellen");
    assert!(app.pending.is_some());
    finish(&mut app)?;
    assert_eq!((app.id, app.profiles.len()), (0, 0));
    frame(&mut app, &ctx, vec![]);
    Ok(())
}

#[test]
fn language_switch_preserves_input_and_saved_decisions() -> Result<()> {
    use crate::language::Preference;
    let dir = tempfile::tempdir()?;
    let ctx = egui::Context::default();
    style(&ctx);
    let mut app = App::new(Store::open(dir.path())?, false)?;
    app.new_name = "Suche".into();
    click(&mut app, &ctx, "English");
    assert_eq!(Preference::load(dir.path()), Preference::English);
    assert_eq!(app.new_name, "Suche");
    click(&mut app, &ctx, "Create profile");
    app.w.profile.query = "Rust".into();
    click(&mut app, &ctx, "Start offline demo");
    finish(&mut app)?;
    click(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    click(&mut app, &ctx, "Save →");
    assert_eq!(app.w.entries[&key].status, "Merkliste");
    click(&mut app, &ctx, "Applications");
    let view = frame(&mut app, &ctx, vec![]);
    for text in [
        "Search",
        "Results",
        "Applications",
        "Report",
        "Resume",
        "History",
        "Settings",
        "Saved",
        "Rust Developer",
    ] {
        assert!(
            view.iter().any(|(s, _)| s == text),
            "{text} missing: {view:?}"
        );
    }
    click(&mut app, &ctx, "Settings");
    click(&mut app, &ctx, "Deutsch");
    assert_eq!(Preference::load(dir.path()), Preference::German);
    drop(app);
    let mut app = App::new(Store::open(dir.path())?, false)?;
    app.language.activate();
    assert_eq!(app.w.profile.name, "Suche");
    assert_eq!(app.w.entries[&key].status, "Merkliste");
    click(&mut app, &ctx, "Bewerbungen");
    assert!(
        frame(&mut app, &ctx, vec![])
            .iter()
            .any(|(s, _)| s == "Merkliste")
    );
    Ok(())
}
