//! Routes between related postings stay attached to their starting place.
use super::*;

#[test]
fn visiting_a_second_source_keeps_the_position_and_returns_to_the_first_source() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = app(dir.path())?;
    run(&mut app, &["Arbeitnow", "Personio"], false)?;
    let own = job("Personio").key();
    let ad = job("Arbeitnow").key();
    let next = app
        .w
        .add(
            Job {
                id: "zweite".into(),
                title: "Verkauf".into(),
                company: "Anders GmbH".into(),
                ..job("Jobicy")
            },
            None,
        )
        .unwrap();
    app.w.entries.get_mut(&own).unwrap().score = 95;
    app.w.entries.get_mut(&ad).unwrap().score = 94;
    app.w.entries.get_mut(&next).unwrap().score = 3;
    app.w.profile.criteria.alphabetical = Some(Alphabetical::Title);
    app.filter = Filter::default();
    app.view.basis = None;
    press_at(&mut app, &ctx, TALL, "Koch (m/w/d)");
    assert_eq!(app.view.cursor, Some(0));
    assert_eq!(app.row_count(), 2);
    app.approved = true;
    press_at(&mut app, &ctx, TALL, "Koch · Arbeitnow · Neu");
    assert_eq!(app.selected.as_ref(), Some(&ad));
    assert_eq!(app.view.cursor, Some(0));
    assert!(!app.approved);
    press_at(&mut app, &ctx, TALL, "Zur Ausgangsstelle");
    assert_eq!(app.selected.as_ref(), Some(&own));
    press_at(&mut app, &ctx, TALL, "Koch · Arbeitnow · Neu");
    press_at(&mut app, &ctx, TALL, "Nächste Stelle");
    assert_eq!(app.selected.as_ref(), Some(&next));
    assert!(find(&output(&mut app, &ctx, TALL, vec![]), "Zur Ausgangsstelle").is_none());
    assert!(app.w.entries.values().all(|e| e.status == "Neu"));
    Ok(())
}

#[test]
fn the_month_stays_reachable_from_a_related_posting_but_proof_fields_stay_on_the_submission()
-> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = app(dir.path())?;
    run(&mut app, &["Arbeitnow", "Personio"], false)?;
    let own = job("Personio").key();
    let feed = job("Arbeitnow").key();
    for (key, day) in [(&own, "2026-11-03"), (&feed, "2026-12-01")] {
        app.decide(key, "Beworben")?;
        let e = app.w.entries.get_mut(key).unwrap();
        e.applied_on = day.into();
        e.channel = "E-Mail".into();
        app.save(key)?;
    }
    app.open_page(Page::Report);
    press_at(&mut app, &ctx, TALL, "Monat");
    press_at(&mut app, &ctx, TALL, "11/2026");
    press_at(&mut app, &ctx, TALL, "03.11.2026 · Koch");
    assert_eq!(app.selected.as_ref(), Some(&own));
    assert!(
        shown(&mut app, &ctx)
            .iter()
            .any(|s| s == "Angaben für den Nachweis")
    );
    for via_resume in [true, false] {
        press_at(&mut app, &ctx, TALL, "Koch · Arbeitnow · Beworben");
        assert_eq!(app.selected.as_ref(), Some(&feed));
        assert!(
            find(
                &output(&mut app, &ctx, TALL, vec![]),
                "← Zum Nachweis · 11/2026"
            )
            .is_some()
        );
        assert!(
            !shown(&mut app, &ctx)
                .iter()
                .any(|s| s == "Angaben für den Nachweis")
        );
        if via_resume {
            app.resume_from_posting(&feed);
            press_at(&mut app, &ctx, TALL, "← Zurück zu Koch");
            press_at(&mut app, &ctx, TALL, "Zur Ausgangsstelle");
            assert_eq!(app.selected.as_ref(), Some(&own));
            assert!(
                shown(&mut app, &ctx)
                    .iter()
                    .any(|s| s == "Angaben für den Nachweis")
            );
        }
    }
    press_at(&mut app, &ctx, TALL, "← Zum Nachweis · 11/2026");
    let out = output(&mut app, &ctx, TALL, vec![]);
    assert!(find(&out, "03.11.2026 · Koch").is_some());
    assert!(find(&out, "01.12.2026 · Koch").is_none());
    assert!(!app.approved && !app.busy());
    Ok(())
}

#[test]
fn a_decision_keeps_the_next_results_navigation_and_a_task_has_its_own_return_path() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = app(dir.path())?;
    run(&mut app, &["Arbeitnow", "Personio"], false)?;
    let own = job("Personio").key();
    let next = app
        .w
        .add(
            Job {
                id: "zweite".into(),
                title: "Verkauf".into(),
                company: "Anders GmbH".into(),
                ..job("Jobicy")
            },
            None,
        )
        .unwrap();
    app.w.entries.get_mut(&own).unwrap().score = 95;
    app.w.profile.criteria.alphabetical = Some(Alphabetical::Title);
    app.filter = Filter::default();
    app.view.basis = None;
    press_at(&mut app, &ctx, TALL, "Koch (m/w/d)");
    press_at(&mut app, &ctx, TALL, "Merken →");
    assert_eq!(app.selected.as_ref(), Some(&next));
    assert_eq!(app.view.cursor, Some(1));
    press_at(&mut app, &ctx, TALL, "Vorherige Stelle");
    assert_eq!(app.selected.as_ref(), Some(&own));
    let entry = app.w.entries.get_mut(&own).unwrap();
    entry.next_task = "Papier besorgen".into();
    entry.follow_up = "2020-12-10".into();
    app.save(&own)?;
    app.open_page(Page::Applications);
    press_at(&mut app, &ctx, TALL, "Aufgaben und Termine");
    press_at(&mut app, &ctx, TALL, "Papier besorgen");
    press_at(&mut app, &ctx, TALL, "Koch · Arbeitnow · Merkliste");
    assert!(app.view.cursor.is_none());
    press_at(&mut app, &ctx, TALL, "← Zu Aufgaben und Terminen");
    assert!(find(&output(&mut app, &ctx, TALL, vec![]), "Papier besorgen").is_some());
    Ok(())
}
