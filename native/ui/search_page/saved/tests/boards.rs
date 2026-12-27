use super::*;

fn store_board(app: &mut App, source: &Source) -> Result<()> {
    app.w.profile.sources = vec![source.clone()];
    app.w
        .profile
        .employers
        .insert(source.label(), "Gespeicherte Firma".into());
    save(app, "Firmen")?;
    app.w.profile.sources.clear();
    app.w.profile.employers.clear();
    app.persist_profile()
}

fn reject(app: &mut App, source: &Source) -> Result<()> {
    app.platform = source.name.clone();
    app.board = source.board.clone();
    app.check_board_with(source.clone(), |_, _| panic!("Name fehlt"))?;
    app.finder.employer.as_mut().unwrap().1 = "Andere Firma".into();
    app.finder.checked_input = Some((app.platform.clone(), app.board.clone()));
    app.check_board_with(source.clone(), |_, _| Err(anyhow!("Testfehler")))?;
    crate::ui::tests::finish(app)?;
    assert_eq!(app.finder.rejected.as_ref().unwrap().0, *source);
    Ok(())
}

#[test]
fn confirmed_load_retires_only_the_overlapping_warning_and_keeps_the_interval() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = app_with_profile(dir.path())?;
    let source = Source::new("Ashby", "sample");
    store_board(&mut app, &source)?;
    reject(&mut app, &source)?;
    app.board = "zweite-firma".into();
    app.manual.title = "Eigene Stelle".into();
    app.finder.saved.name = "Neue Suche".into();
    app.w.profile.schedule = Schedule {
        hours: 12,
        min_score: 70,
        last: 1,
    };
    app.persist_profile()?;

    let ctx = egui::Context::default();
    style(&ctx);
    ctx.style_mut(|s| s.animation_time = 0.);
    click(&mut app, &ctx, "Gespeicherte Suchen");
    click(&mut app, &ctx, "Suche laden");
    click(&mut app, &ctx, "Abbrechen");
    assert!(app.finder.rejected.is_some());
    assert_eq!(app.finder.name_for(&source), Some("Andere Firma"));
    assert_eq!(app.w.profile.schedule.last, 1);
    click(&mut app, &ctx, "Suche laden");
    click(&mut app, &ctx, "Laden und für geplante Suche übernehmen");

    let p = app.db.load(app.id)?.profile;
    assert_eq!(p.sources, std::slice::from_ref(&source));
    assert_eq!(p.employers[&source.label()], "Gespeicherte Firma");
    assert_eq!(p.schedule.hours, 12);
    assert_eq!(p.schedule.min_score, 70);
    assert!(!schedule::due(&p.schedule, Utc::now().timestamp()));
    assert!(!app.busy() && app.w.runs.is_empty());
    assert!(app.finder.rejected.is_none());
    assert!(app.finder.employer.is_none() && app.finder.checked_input.is_none());
    assert_eq!(app.board, "zweite-firma");
    assert_eq!(app.manual.title, "Eigene Stelle");
    assert_eq!(app.finder.saved.name, "Neue Suche");
    Ok(())
}

#[test]
fn stale_acceptance_and_results_cannot_change_an_active_board() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = app_with_profile(dir.path())?;
    let source = Source::new("Ashby", "sample");
    store_board(&mut app, &source)?;
    app.edit_search(Action::Load { scheduled: false })?;
    let revision = app.db.workspace_revision();
    let status = app.status.clone();
    app.finder.employer = Some((source.clone(), "Alt".into()));
    app.finder.rejected = Some((source.clone(), "Testfehler".into()));
    app.add_checked_board(source.clone())?;
    assert_eq!(
        app.w.profile.employers[&source.label()],
        "Gespeicherte Firma"
    );
    assert_eq!(app.w.profile.sources, std::slice::from_ref(&source));
    assert!(app.finder.rejected.is_none() && app.finder.employer.is_none());
    app.checked(source.clone(), Err(anyhow!("Verspätet")))?;
    assert!(app.finder.rejected.is_none());
    app.checked(source, Ok("Veraltet".into()))?;
    assert_eq!(app.status, status);
    assert_eq!(app.db.workspace_revision(), revision);
    Ok(())
}

#[test]
fn adding_a_known_board_twice_does_not_even_restore_a_removed_default_name() {
    let mut profile = Profile::default();
    let board = Source::new("Lever EU", "unzer");
    employers::add(&mut profile, board.clone());
    assert_eq!(
        profile.employers.remove(&board.label()).as_deref(),
        Some("Unzer")
    );
    employers::add(&mut profile, board.clone());
    assert_eq!(profile.sources, [board]);
    assert!(profile.employers.is_empty());
}

#[test]
fn running_check_blocks_loading_and_detached_replies_cannot_modify_a_loaded_search() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = app_with_profile(dir.path())?;
    save(&mut app, "Pflege")?;
    for fails in [false, true] {
        let probe: BoardProbe = if fails {
            |_, _| Err(anyhow!("Verspätet"))
        } else {
            |_, _| Ok("Veraltet".into())
        };
        app.check_board_with(Source::new("Greenhouse", "erste-firma"), probe)?;
        assert!(app.edit_search(Action::Load { scheduled: false }).is_err());
        let reply = app
            .pending
            .take()
            .unwrap()
            .recv_timeout(Duration::from_secs(5))?;
        app.edit_search(Action::Load { scheduled: false })?;
        let other = Source::new("Ashby", "sample");
        if fails {
            reject(&mut app, &other)?;
        }
        let revision = app.db.workspace_revision();
        let status = app.status.clone();
        app.handle(reply)?;
        assert_eq!(app.w.profile.sources, [Source::new("Arbeitnow", "")]);
        if fails {
            assert_eq!(app.finder.rejected.as_ref().unwrap().0, other);
            assert_eq!(app.finder.name_for(&other), Some("Andere Firma"));
        }
        assert_eq!(app.status, status);
        assert_eq!(app.db.workspace_revision(), revision);
        app.finder.reset_board();
    }
    Ok(())
}

#[test]
fn failed_and_unrelated_loads_leave_the_decision_available() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = app_with_profile(dir.path())?;
    save(&mut app, "Pflege")?;
    let board = Source::new("Ashby", "sample");
    store_board(&mut app, &board)?;
    reject(&mut app, &board)?;
    let conn = rusqlite::Connection::open(dir.path().join("workspace.sqlite3"))?;
    conn.execute_batch(
        "CREATE TRIGGER full BEFORE UPDATE ON profiles BEGIN SELECT RAISE(ABORT,'full'); END;",
    )?;
    assert!(app.edit_search(Action::Load { scheduled: false }).is_err());
    conn.execute_batch("DROP TRIGGER full;")?;
    app.finder.saved.selected = "Pflege".into();
    app.edit_search(Action::Load { scheduled: false })?;
    assert_eq!(app.finder.rejected.as_ref().unwrap().0, board);
    assert_eq!(app.finder.name_for(&board), Some("Andere Firma"));
    app.add_checked_board(board.clone())?;
    let p = app.db.load(app.id)?.profile;
    assert_eq!(p.sources, [Source::new("Arbeitnow", ""), board.clone()]);
    assert_eq!(p.employers[&board.label()], "Andere Firma");
    assert!(app.board.is_empty());
    Ok(())
}

#[test]
fn existing_duplicate_sources_are_queried_once_in_their_original_order() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = app_with_profile(dir.path())?;
    let one = Source::new("Ashby", "erste");
    let two = Source::new("Lever", "zweite");
    let three = Source::new("Lever EU", "zweite");
    let profile = &mut app.w.profile;
    profile.sources = vec![
        one.clone(),
        two.clone(),
        one.clone(),
        three.clone(),
        two.clone(),
    ];
    profile
        .employers
        .insert(two.label(), "Vertragspartner".into());
    let saved = SavedSearch::capture(profile);
    profile.saved_searches.insert("Vorher".into(), saved);
    app.persist_profile()?;
    let prior = app.db.workspace_revision();
    let reopened = app.db.load(app.id)?;
    let wanted = [one, two.clone(), three];
    let search = &reopened.profile.saved_searches["Vorher"];
    assert_eq!(app.finder.ready_sources(&reopened.profile.sources), wanted);
    assert_eq!(search.sources, wanted);
    assert_eq!(search.employers[&two.label()], "Vertragspartner");
    assert_eq!(search.employers, reopened.profile.employers);
    // Opening the old search must not silently write back to the profile.
    assert_eq!(app.w.profile.sources.len(), 5);
    assert_eq!(prior, app.db.workspace_revision());
    Ok(())
}
