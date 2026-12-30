use super::*;
use crate::ui::tests::finish;
use chrono::Utc;

fn overdue() -> Schedule {
    Schedule {
        hours: 12,
        last: 1,
        min_score: 70,
    }
}

fn check_deadline(app: &App, before: i64) -> Result<()> {
    let saved = app.db.load(app.id)?;
    let plan = &saved.profile.schedule;
    assert_eq!(*plan, app.w.profile.schedule);
    assert_eq!((plan.hours, plan.min_score), (12, 70));
    assert!((before..=Utc::now().timestamp()).contains(&plan.last));
    assert!(!schedule::due(plan, plan.last + 12 * 3600 - 1));
    assert!(schedule::due(plan, plan.last + 12 * 3600));
    assert!(app.live.is_none() && saved.runs.is_empty());
    Ok(())
}

#[test]
fn an_overdue_search_never_uses_the_first_letter_of_a_missing_role() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = start(dir.path())?;
    app.w.profile.schedule = overdue();
    app.w.profile.sources.push(Source::new("Demo", ""));
    app.navigate(Page::Search, true);
    frame(&mut app, &ctx, TALL, vec![]);
    let type_text = |app: &mut App, text: &str| {
        frame(app, &ctx, TALL, vec![egui::Event::Text(text.into())]);
    };
    type_text(&mut app, ", ; ");
    assert_eq!(app.w.profile.schedule.last, 1);
    let before = Utc::now().timestamp();
    type_text(&mut app, "P");
    type_text(&mut app, "flege");
    assert_eq!(app.w.profile.query, ", ; Pflege");
    app.finish_typing();
    check_deadline(&app, before)?;
    let next = chrono::DateTime::from_timestamp(app.w.profile.schedule.last + 12 * 3600, 0)
        .unwrap()
        .with_timezone(&chrono::Local);
    assert!(sees(
        &mut app,
        &ctx,
        &format!(
            "Nächste geplante Suche ab {}",
            next.format("%d.%m.%Y %H:%M")
        )
    ));
    // A profile change must not let an input pause leak into another schedule.
    let first = app.id;
    let other = app.db.create(&Profile {
        name: "Zweites".into(),
        query: "Rust".into(),
        sources: vec![Source::new("Demo", "")],
        schedule: overdue(),
        ..Default::default()
    })?;
    app.switch(other)?;
    app.scheduled()?;
    finish(&mut app)?;
    assert_eq!(app.w.runs.len(), 1);
    assert!(app.w.runs[0].scheduled && app.w.runs[0].query.starts_with("Rust"));
    app.switch(first)?;
    app.scheduled()?;
    check_deadline(&app, before)?;
    app.w.profile.schedule.last -= 12 * 3600;
    app.scheduled()?;
    finish(&mut app)?;
    app.scheduled()?;
    assert!(app.live.is_none() && app.w.runs.len() == 1);
    assert!(app.w.runs[0].scheduled && app.w.runs[0].query.contains("Pflege"));
    Ok(())
}

#[test]
fn choosing_an_ambiguous_place_pauses_a_due_search_but_changing_km_does_not() -> Result<()> {
    for (page, choose_place) in [
        (Page::Search, true),
        (Page::Search, false),
        (Page::Results, true),
        (Page::Results, false),
    ] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = start(dir.path())?;
        let p = &mut app.w.profile;
        p.query = "Pflege".into();
        p.region = "Neustadt".into();
        p.radius = 25;
        p.sources.push(Source::new("Demo", ""));
        p.schedule = Schedule {
            last: Utc::now().timestamp(),
            ..overdue()
        };
        app.open_page(page);
        if choose_place {
            click(
                &mut app,
                &ctx,
                "Neustadt an der Weinstraße · 67433, Rheinland-Pfalz",
            );
        } else {
            click(&mut app, &ctx, "25 km");
            click(&mut app, &ctx, "50 km");
        }
        app.w.profile.schedule.last = 1;
        app.scheduled()?;
        if choose_place {
            assert!(app.live.is_none() && app.w.runs.is_empty());
            assert_eq!(app.w.profile.schedule.last, 1);
            app.open_page(Page::Settings);
            app.scheduled()?;
        } else {
            assert_eq!(app.w.profile.radius, 50);
        }
        finish(&mut app)?;
        assert_eq!(app.w.runs.len(), 1);
        let run = &app.w.runs[0];
        assert!(run.scheduled);
        assert_eq!(
            run.query.contains("Neustadt an der Weinstraße"),
            choose_place
        );
    }
    Ok(())
}

#[test]
fn notices_for_every_new_job_survive_turning_the_schedule_off_and_back_on() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = start(dir.path())?;
    app.open_page(Page::Settings);
    click(&mut app, &ctx, "Aus");
    click(&mut app, &ctx, "Alle 6 Stunden");
    assert_eq!(app.w.profile.schedule.min_score, 60);
    click(&mut app, &ctx, "neuen Stellen ab 60 %");
    click(&mut app, &ctx, "jeder neuen Stelle");
    assert_eq!(app.w.profile.schedule.min_score, 0);
    click(&mut app, &ctx, "Alle 6 Stunden");
    click(&mut app, &ctx, "Aus");
    drop(app);

    let mut app = App::new(Store::open(dir.path())?, false)?;
    app.open_page(Page::Settings);
    assert_eq!(app.w.profile.schedule.hours, 0);
    click(&mut app, &ctx, "Aus");
    click(&mut app, &ctx, "Alle 12 Stunden");
    let saved = app.db.load(app.id)?.profile.schedule;
    assert_eq!(saved.hours, 12);
    assert_eq!(saved.min_score, 0);
    assert!(sees(&mut app, &ctx, "jeder neuen Stelle"));
    Ok(())
}

#[test]
fn selecting_the_first_usable_source_leaves_time_to_review_it() -> Result<()> {
    for action in ["Startquellen übernehmen", "SearXNG", "Deutschland"] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = start(dir.path())?;
        // Never allow an actual provider request, even on regression.
        app.smoke = true;
        app.w.profile.query = "Pflege".into();
        app.w.profile.schedule = overdue();
        if action == "SearXNG" {
            app.finder.access = OnceCell::from(None);
            app.w.profile.sources.push(Source::new("Adzuna", "de"));
            click(&mut app, &ctx, "Live-Quellen wählen");
        } else if action == "Deutschland" {
            app.finder.set_test_access(Access::new("Test", "NurTest")?);
            click(&mut app, &ctx, ALL[1]);
        }
        let before = Utc::now().timestamp();
        click(&mut app, &ctx, action);
        check_deadline(&app, before)?;
    }
    Ok(())
}

#[test]
fn only_an_accepted_first_board_restarts_an_overdue_interval() -> Result<()> {
    for accepted_after_failure in [false, true] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = start(dir.path())?;
        app.smoke = true;
        app.w.profile.query = "Büro".into();
        app.w.profile.schedule = overdue();
        let source = Source::new("Greenhouse", "beispiel");
        app.check_board_with(source.clone(), |_, _| Ok("Test".into()))?;
        app.cancel_task();
        assert_eq!(app.w.profile.schedule.last, 1);
        assert!(app.w.profile.sources.is_empty());
        app.checked(source.clone(), Err(anyhow!("Testfehler")))?;
        assert_eq!(app.w.profile.schedule.last, 1);
        let before = Utc::now().timestamp();
        if accepted_after_failure {
            click(&mut app, &ctx, "Trotzdem hinzufügen");
        } else {
            click(&mut app, &ctx, "Nicht hinzufügen");
            assert_eq!(app.w.profile.schedule.last, 1);
            app.check_board_with(source.clone(), |_, _| Ok("Gefunden".into()))?;
            finish(&mut app)?;
        }
        assert_eq!(app.w.profile.sources, [source]);
        check_deadline(&app, before)?;
    }
    Ok(())
}

#[test]
fn a_regular_deadline_waits_for_an_edit_without_skipping_an_interval() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = start(dir.path())?;
    let last = Utc::now().timestamp() - 3600;
    app.w.profile.schedule = Schedule { last, ..overdue() };
    app.w.profile.sources.push(Source::new("Demo", ""));
    app.navigate(Page::Search, true);
    frame(&mut app, &ctx, TALL, vec![]);
    frame(&mut app, &ctx, TALL, vec![egui::Event::Text("Pf".into())]);
    app.finish_typing();
    assert_eq!(app.db.load(app.id)?.profile.schedule.last, last);
    app.w.profile.schedule.last = 1;
    frame(&mut app, &ctx, TALL, vec![egui::Event::Text("lege".into())]);
    assert_eq!(app.w.profile.schedule.last, 1);
    assert!(app.live.is_none() && app.w.runs.is_empty());
    app.open_page(Page::Settings);
    app.scheduled()?;
    finish(&mut app)?;
    assert_eq!(app.w.runs.len(), 1);
    assert!(app.w.runs[0].scheduled && app.w.runs[0].query.contains("Pflege"));
    Ok(())
}
