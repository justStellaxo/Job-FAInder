use super::*;
use crate::store::Candidate;
use std::path::Path;

fn app_with_profile(path: &Path) -> Result<App> {
    let mut app = App::new(Store::open(path)?, false)?;
    app.new_name = "Nord".into();
    app.create()?;
    app.w.profile.query = "Pflege".into();
    app.w.profile.sources = vec![Source::new("Arbeitnow", "")];
    Ok(app)
}

fn save(app: &mut App, name: &str) -> Result<()> {
    app.finder.saved.name = name.into();
    app.edit_search(Action::Create)
}

#[test]
fn saved_search_restores_only_search_settings_and_invalidates_the_result_view() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = app_with_profile(dir.path())?;
    let p = &mut app.w.profile;
    p.region = "Köln".into();
    p.radius = 25;
    p.require_title = true;
    p.require_region = true;
    p.remote = true;
    p.skills = "Pflegeplanung".into();
    p.exclude = "Klinikum".into();
    p.criteria = Criteria {
        min_score: 50,
        hours: "Teilzeit".into(),
        alphabetical: Some(Alphabetical::Company),
        ..Default::default()
    };
    p.result_text = "Station".into();
    p.result_stage = "Merkliste".into();
    let source = Source::new("Personio", "beispiel");
    p.employers.insert(source.label(), "Pflegeheim".into());
    p.sources.push(source);
    p.cv = "Vertraulicher Lebenslauf".into();
    p.cv_file = Some(Attachment {
        id: 1,
        name: "Original.pdf".into(),
        bytes: 42,
    });
    p.documents.push(Attachment {
        name: "Anlage.pdf".into(),
        ..Default::default()
    });
    p.confirmed.push("Lebenslaufkenntnis".into());
    p.contact.first = "Beispielname".into();
    p.schedule.hours = 12;
    p.ranked = 314;
    let wanted = SavedSearch::capture(p);
    save(&mut app, "Pflege im Westen")?;
    let saved = app.w.profile.saved_searches.clone();
    let json = serde_json::to_value(&saved["Pflege im Westen"])?;
    for key in [
        "name",
        "cv",
        "contact",
        "confirmed",
        "cv_file",
        "documents",
        "schedule",
        "ranked",
        "saved_searches",
    ] {
        assert!(json.get(key).is_none(), "{key}");
    }
    app.w.profile = Profile {
        name: "Nord".into(),
        saved_searches: saved,
        query: "Andere Rolle".into(),
        cv: "Aktueller Lebenslauf".into(),
        confirmed: vec!["Aktuell".into()],
        contact: Contact {
            first: "Neu".into(),
            ..Default::default()
        },
        ..Default::default()
    };
    app.token = "lokaler Test".into();
    let ctx = egui::Context::default();
    for (page, text) in [(Page::Results, "Alt"), (Page::Applications, "Bewerbung")] {
        app.open_page(page);
        app.filter.text = text.into();
        let _ = ctx.run(Default::default(), |ctx| app.render(ctx));
    }
    app.open_page(Page::Search);
    let previous_rank = app.w.profile.ranked;
    app.edit_search(Action::Load { scheduled: false })?;
    assert_eq!(app.page, Page::Search);
    assert!(!app.busy() && app.w.runs.is_empty());
    assert_eq!(app.token, "lokaler Test");
    let p = app.db.load(app.id)?.profile;
    assert_eq!(SavedSearch::capture(&p), wanted);
    assert_eq!(p.cv, "Aktueller Lebenslauf");
    assert_eq!(p.confirmed, ["Aktuell"]);
    assert_eq!(p.contact.first, "Neu");
    assert!(p.cv_file.is_none() && p.documents.is_empty());
    assert_eq!(p.schedule, Schedule::default());
    assert_eq!(app.w.profile.ranked, previous_rank);
    app.open_page(Page::Results);
    assert_eq!(app.filter.text, "Station");
    assert_eq!(app.filter.stage, "Merkliste");
    app.open_page(Page::Applications);
    assert_eq!(app.filter.text, "Bewerbung");
    Ok(())
}

#[test]
fn saved_searches_survive_restart_profile_switch_and_restore() -> Result<()> {
    let old: Profile = serde_json::from_str(r#"{"name":"Vorversion","query":"Büro"}"#)?;
    assert!(old.saved_searches.is_empty());
    let dir = tempfile::tempdir()?;
    let data = dir.path().join("data");
    let mut app = app_with_profile(&data)?;
    let north = app.id;
    save(&mut app, "Früh")?;
    app.w.profile.query = "Empfang".into();
    save(&mut app, "Spät")?;
    app.new_name = "Süd".into();
    app.create()?;
    assert!(app.w.profile.saved_searches.is_empty());
    app.w.profile.query = "Handwerk".into();
    save(&mut app, "Früh")?;
    let south = app.id;
    app.switch(north)?;
    assert_eq!(app.w.profile.saved_searches["Früh"].query, "Pflege");
    drop(app);
    let mut app = App::new(Store::open(&data)?, false)?;
    assert_eq!(app.id, north);
    assert_eq!(app.w.profile.saved_searches["Spät"].query, "Empfang");
    let backup = dir.path().join("kopie.sqlite3");
    app.db.backup(&backup)?;
    app.finder.saved.selected = "Früh".into();
    app.edit_search(Action::Delete)?;
    assert_eq!(app.db.load(north)?.profile.saved_searches.len(), 1);
    app.db.restore(&Candidate::open(&backup)?)?;
    assert_eq!(app.db.load(north)?.profile.saved_searches.len(), 2);
    assert_eq!(
        app.db.load(south)?.profile.saved_searches["Früh"].query,
        "Handwerk"
    );
    Ok(())
}

#[test]
fn saved_search_names_and_updates_never_silently_overwrite() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = app_with_profile(dir.path())?;
    save(&mut app, "  Köln  ")?;
    app.w.profile.query = "Service".into();
    for invalid in [" ", "köln", "Ko\u{308}ln", "Köln ", "Zeile\numbruch"] {
        assert!(save(&mut app, invalid).is_err());
    }
    assert_eq!(app.w.profile.saved_searches["Köln"].query, "Pflege");
    save(&mut app, "Bonn")?;
    assert!(app.edit_search(Action::Rename("KÖLN".into())).is_err());
    app.w.profile.query = ", ; ".into();
    assert!(app.edit_search(Action::Update).is_err());
    app.w.profile.query = "Büro".into();
    app.w.profile.criteria.since = "unlesbar".into();
    assert!(app.edit_search(Action::Update).is_err());
    app.w.profile.criteria.since.clear();
    assert_eq!(
        app.db.load(app.id)?.profile.saved_searches["Bonn"].query,
        "Service"
    );
    app.edit_search(Action::Update)?;
    app.edit_search(Action::Rename(" Bonn Süd ".into()))?;
    let saved = app.db.load(app.id)?.profile.saved_searches;
    assert_eq!(saved.len(), 2);
    assert_eq!(saved["Bonn Süd"].query, "Büro");
    assert_eq!(saved["Köln"].query, "Pflege");
    Ok(())
}

#[test]
fn failed_saved_search_writes_keep_both_versions_and_the_retry_input() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = app_with_profile(dir.path())?;
    save(&mut app, "Früh")?;
    app.w.profile.query = "Aktuell".into();
    app.persist_profile()?;
    let before = serde_json::to_value(&app.w.profile)?;
    let conn = rusqlite::Connection::open(dir.path().join("workspace.sqlite3"))?;
    conn.execute_batch("CREATE TRIGGER full BEFORE UPDATE ON profiles BEGIN SELECT RAISE(ABORT,'raw database error'); END;")?;
    app.finder.saved.name = "Neue Suche".into();
    for action in [
        Action::Create,
        Action::Update,
        Action::Rename("Anders".into()),
        Action::Delete,
        Action::Load { scheduled: false },
    ] {
        let err = app.edit_search(action).unwrap_err().to_string();
        assert!(err.contains("Speicher") && !err.contains("raw database error"));
        assert_eq!(serde_json::to_value(&app.w.profile)?, before);
        assert_eq!(serde_json::to_value(&app.db.load(app.id)?.profile)?, before);
        assert_eq!(app.finder.saved.name, "Neue Suche");
        assert_eq!(app.finder.saved.selected, "Früh");
    }
    conn.execute_batch("DROP TRIGGER full;")?;
    app.edit_search(Action::Create)?;
    assert_eq!(app.db.load(app.id)?.profile.saved_searches.len(), 2);
    Ok(())
}

// Draw just this section. No online provider or scheduled worker is needed.
fn click(app: &mut App, ctx: &egui::Context, label: &str) {
    let mut draw = |events| {
        ctx.run(
            egui::RawInput {
                events,
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(850., 1000.),
                )),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| app.saved_searches(ui).unwrap());
            },
        )
    };
    draw(vec![]);
    let pos = draw(vec![])
        .shapes
        .into_iter()
        .find_map(|s| match s.shape {
            egui::Shape::Text(t) if t.galley.text() == label => {
                Some(t.visual_bounding_rect().center())
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("Fehlt: {label}"));
    let event = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    draw(vec![egui::Event::PointerMoved(pos), event(true)]);
    draw(vec![event(false)]);
}

#[test]
fn saved_search_controls_confirm_schedule_overwrite_and_deletion() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = app_with_profile(dir.path())?;
    let ctx = egui::Context::default();
    style(&ctx);
    ctx.style_mut(|s| s.animation_time = 0.);
    app.finder.saved.name = "Früh".into();
    click(&mut app, &ctx, "Gespeicherte Suchen");
    click(&mut app, &ctx, "Als neue Suche speichern");
    app.w.profile.query = "Büro".into();
    click(&mut app, &ctx, "Aktualisieren");
    assert_eq!(app.w.profile.saved_searches["Früh"].query, "Pflege");
    click(&mut app, &ctx, "Suche ersetzen");
    click(&mut app, &ctx, "Umbenennen");
    let Some(Confirm::Rename(name)) = &mut app.finder.saved.confirm else {
        panic!("Kein Eingabefeld für den neuen Namen");
    };
    *name = "Büro".into();
    click(&mut app, &ctx, "Namen speichern");
    app.w.profile.query.clear();
    app.w.profile.schedule = Schedule {
        hours: 6,
        min_score: 70,
        last: 1,
    };
    app.persist_profile()?;
    assert!(app.edit_search(Action::Load { scheduled: false }).is_err());
    click(&mut app, &ctx, "Suche laden");
    click(&mut app, &ctx, "Abbrechen");
    assert!(app.db.load(app.id)?.profile.query.is_empty());
    click(&mut app, &ctx, "Suche laden");
    assert!(app.w.profile.query.is_empty());
    click(&mut app, &ctx, "Laden und für geplante Suche übernehmen");
    assert_eq!(app.w.profile.query, "Büro");
    assert_eq!(app.w.profile.schedule.hours, 6);
    assert_eq!(app.w.profile.schedule.min_score, 70);
    assert!(!schedule::due(
        &app.w.profile.schedule,
        Utc::now().timestamp()
    ));
    assert!(!app.busy() && app.w.runs.is_empty());
    let unchanged = app.w.profile.schedule.clone();
    click(&mut app, &ctx, "Suche laden");
    click(&mut app, &ctx, "Laden und für geplante Suche übernehmen");
    assert_eq!(app.w.profile.schedule, unchanged);
    click(&mut app, &ctx, "Löschen");
    click(&mut app, &ctx, "Abbrechen");
    assert_eq!(app.db.load(app.id)?.profile.saved_searches.len(), 1);
    click(&mut app, &ctx, "Löschen");
    click(&mut app, &ctx, "Suche löschen");
    let profile = app.db.load(app.id)?.profile;
    assert!(profile.saved_searches.is_empty());
    assert_eq!(profile.query, "Büro");
    Ok(())
}

mod boards;
