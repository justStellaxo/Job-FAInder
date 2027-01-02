//! Searches and tasks beside each other, saving, closing and the schedule.

mod stream;

use super::*;
use std::sync::mpsc::Sender;

fn app(dir: &std::path::Path) -> Result<(App, egui::Context)> {
    let mut app = App::new(Store::open(dir)?, false)?;
    app.new_name = "Test".into();
    app.create()?;
    app.w.profile.query = "Rust".into();
    let ctx = egui::Context::default();
    style(&ctx);
    Ok((app, ctx))
}

/// A search whose events the test sends itself.
pub(super) fn running(app: &mut App, sources: Vec<Source>) -> Sender<Event> {
    let (tx, events) = mpsc::channel();
    app.run = Some(Run::default());
    app.live = Some(Search {
        events,
        cancel: Arc::new(Cancellation::new(&sources)),
        batch: None,
        profile: app.w.profile.clone(),
        open: sources,
        label: "Suche läuft".into(),
        from: Some(app.page),
    });
    tx
}

fn batch(source: &Source, jobs: Vec<Job>) -> Event {
    Event::Batch(source.clone(), Ok(Box::new(jobs.into())), Duration::ZERO)
}

fn refuse(dir: &std::path::Path, table: &str) -> Result<rusqlite::Connection> {
    let db = rusqlite::Connection::open(dir.join("workspace.sqlite3"))?;
    db.execute_batch(&format!(
        "CREATE TRIGGER full BEFORE INSERT ON {table} BEGIN SELECT RAISE(ABORT,'voll'); END;"
    ))?;
    Ok(db)
}

#[test]
fn removing_the_adzuna_key_stops_only_its_pending_countries() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = app(dir.path())?;
    app.finder
        .set_test_access(sources::adzuna::Key::new("Test", "NurTest")?);
    let de = Source::new("Adzuna", "de");
    let at = Source::new("Adzuna", "at");
    let demo = Source::new("Demo", "");
    let tx = running(&mut app, vec![de.clone(), at.clone(), demo.clone()]);
    ctx.style_mut(|s| s.animation_time = 0.);
    for label in [
        "Quellen und Importe",
        "Adzuna mit eigenem Schlüssel durchsuchen",
        "Zugangsdaten löschen",
    ] {
        shell::press_at(&mut app, &ctx, egui::vec2(1180., 6000.), label);
    }
    let cancel = &app.live.as_ref().unwrap().cancel;
    assert!(cancel.stopped(&de) && cancel.stopped(&at));
    assert!(!cancel.stopped(&demo));
    assert!(app.finder.access().is_none());
    tx.send(Event::Finished(false)).unwrap();
    finish(&mut app)
}

#[test]
fn cached_feed_keeps_its_download_date_when_saved_in_a_later_run() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, _) = app(dir.path())?;
    let feed = Source::new("Arbeitnow", "");
    let tx = running(&mut app, vec![feed.clone()]);
    app.run.as_mut().unwrap().time = "02.02.2026 00:05".into();
    let mut batch = sources::Batch::from(demo());
    batch.fetched = Some(
        chrono::NaiveDate::from_ymd_opt(2026, 2, 1)
            .unwrap()
            .and_hms_opt(23, 55, 0)
            .unwrap()
            .and_local_timezone(chrono::Local)
            .unwrap(),
    );
    tx.send(Event::Batch(
        feed.clone(),
        Ok(Box::new(batch)),
        Duration::ZERO,
    ))
    .unwrap();
    tx.send(Event::Finished(false)).unwrap();
    app.receive()?;
    let w = app.db.load(app.id)?;
    let run = &w.runs[0];
    assert_eq!(run.time, "02.02.2026 00:05");
    assert_eq!(run.fetched[&feed.label()], "01.02.2026 23:55");
    assert_eq!(run.keys.len(), 3);
    for key in &run.keys {
        assert_eq!(w.entries[key].last_seen, "2026-02-01");
    }
    Ok(())
}

#[test]
fn closing_during_a_search_asks_and_keeps_every_job() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = app(dir.path())?;
    let demo_source = Source::new("Demo", "");
    let open = Source::new("Lever", "acme");
    let tx = running(&mut app, vec![demo_source.clone(), open.clone()]);
    tx.send(batch(&demo_source, demo())).unwrap();
    app.receive()?;
    // Saved although the run goes on.
    let w = app.db.load(app.id)?;
    assert_eq!((w.entries.len(), w.runs.len()), (3, 0));

    assert!(!app.may_close());
    // A new window is measured in its first frame and visible from the second.
    frame(&mut app, &ctx, vec![]);
    click(&mut app, &ctx, "Geöffnet lassen");
    assert!(app.live.is_some() && !app.closing);
    assert!(!app.may_close());
    frame(&mut app, &ctx, vec![]);
    click(&mut app, &ctx, "Beenden und schließen");
    let w = app.db.load(app.id)?;
    assert_eq!((w.runs[0].keys.len(), w.runs[0].fresh.len()), (3, 3));
    assert_eq!(
        (&w.runs[0].ok, &w.runs[0].failed),
        (&vec![demo_source], &vec![open])
    );
    assert!(app.may_close());
    Ok(())
}

#[test]
fn a_run_stays_until_it_is_saved() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = app(dir.path())?;
    let source = Source::new("Demo", "");
    let tx = running(&mut app, vec![source.clone()]);
    let full = refuse(dir.path(), "entries")?;
    tx.send(batch(&source, demo())).unwrap();
    let error = app.receive().unwrap_err().to_string();
    assert!(
        error.contains("Änderung") && error.contains("freien Speicher") && !error.contains("voll")
    );
    assert_eq!((app.unsaved.len(), app.w.entries.len()), (3, 3));
    full.execute_batch("DROP TRIGGER full;")?;
    let full = refuse(dir.path(), "runs")?;
    tx.send(Event::Finished(false)).unwrap();
    let error = app.receive().unwrap_err().to_string();
    assert!(
        error.contains("Suchlauf") && error.contains("freien Speicher") && !error.contains("voll")
    );
    assert_eq!(app.run.as_ref().unwrap().keys.len(), 3);
    assert!(app.search(vec![source]).is_err());
    let id = app.id;
    assert!(app.switch(0).is_err() && app.create().is_err());
    // The second attempt to close would discard it.
    assert!(!app.may_close());
    assert!(app.error.contains("Erneutes Schließen"));
    app.error.clear();
    full.execute_batch("DROP TRIGGER full;")?;
    click(&mut app, &ctx, "Erneut speichern");
    assert!(app.run.is_none() && app.unsaved.is_empty());
    let w = app.db.load(id)?;
    assert_eq!((w.runs.len(), w.entries.len()), (1, 3));
    Ok(())
}

#[test]
fn a_completed_answer_is_not_still_waiting_at_the_poll_deadline() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, _) = app(dir.path())?;
    let (tx, rx) = std::sync::mpsc::channel();
    app.pending = Some(rx);
    let deadline = Instant::now();
    let err = receive_before(&mut app, deadline).unwrap_err();
    assert!(err.to_string().contains("Zeitlimit") && app.pending.is_some());
    tx.send(Event::Done(Box::new(|app| {
        app.status = "Übernommen".into();
        Ok(())
    })))
    .unwrap();
    assert_eq!(receive_before(&mut app, deadline)?, 1);
    assert_eq!(app.status, "Übernommen");
    assert!(app.pending.is_none());
    Ok(())
}

#[test]
fn a_delayed_answer_is_applied_without_busy_polling() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, _) = app(dir.path())?;
    app.launch("Eingang testen", || {
        std::thread::sleep(Duration::from_millis(25));
        Event::Done(Box::new(|app| {
            app.status = "Übernommen".into();
            Ok(())
        }))
    });
    let started = Instant::now();
    let polls = receive_until_idle(&mut app)?;
    let elapsed = started.elapsed();
    assert_eq!(app.status, "Übernommen");
    assert!(app.pending.is_none());
    // Each further poll while waiting for the worker must yield at least 1 ms.
    assert!(
        u128::from(polls) <= elapsed.as_millis() + 1,
        "{polls} in {elapsed:?}"
    );
    Ok(())
}

#[test]
fn the_app_stays_usable_during_a_search() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = app(dir.path())?;
    let source = Source::new("Demo", "");
    app.search(vec![source.clone()])?;
    finish(&mut app)?;
    assert_eq!(app.filter.run, Some(0));

    app.w.profile.require_title = true;
    let tx = running(&mut app, vec![source.clone()]);
    click(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    click(&mut app, &ctx, "Merken →");
    assert_eq!(app.db.load(app.id)?.entries[&key].status, "Merkliste");
    // Half typed: the running search keeps the rules it started with.
    app.w.profile.query = "Pfle".into();
    let mut job = demo().remove(0);
    job.id = "neu".into();
    job.title = "Rust Entwicklung".into();
    let mut other = job.clone();
    other.id = "anders".into();
    other.title = "Buchhaltung".into();
    tx.send(batch(&source, vec![job, other])).unwrap();
    app.receive()?;
    let run = app.run.as_ref().unwrap();
    assert_eq!((run.keys.len(), run.excluded[0].count), (1, 1));
    assert_eq!(run.excluded[0].examples, ["Buchhaltung"]);
    assert!(app.switch(app.id).is_err());

    // Reading elsewhere is not interrupted by the end of the run.
    click(&mut app, &ctx, "Bewerbungen");
    tx.send(Event::Finished(false)).unwrap();
    app.receive()?;
    assert_eq!((app.page, app.w.runs.len()), (Page::Applications, 2));
    app.show_run(1, false);
    let tx = running(&mut app, vec![]);
    app.live.as_mut().unwrap().from = None;
    tx.send(Event::Finished(false)).unwrap();
    app.receive()?;
    assert_eq!(app.filter.run, Some(2), "derselbe Lauf bleibt offen");
    Ok(())
}

#[test]
fn cancelling_or_closing_a_board_check_prevents_the_next_request() -> Result<()> {
    for close in [false, true] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = app(dir.path())?;
        let (started, ready) = mpsc::channel();
        let (release, resume) = mpsc::channel();
        let (finished, result) = mpsc::channel();
        let timeout = Duration::from_secs(5);
        app.launch_cancellable("Prüfe Stellenliste …", move |cancel| {
            let mut calls = 0;
            let batch = sources::sample_pages("SmartRecruiters", cancel, |_| {
                calls += 1;
                if calls == 1 {
                    started.send(())?;
                    resume.recv_timeout(timeout)?;
                }
                Ok(SMART_NEXT.into())
            });
            let _ = finished.send((calls, batch));
            Event::Done(Box::new(|_| panic!("cancelled result applied")))
        });
        ready.recv_timeout(timeout)?;
        if close {
            assert!(!app.may_close());
            frame(&mut app, &ctx, vec![]);
            click(&mut app, &ctx, "Beenden und schließen");
        } else {
            click(&mut app, &ctx, "Aufgabe abbrechen");
        }
        assert!(app.pending.is_none());
        release.send(())?;
        let (calls, batch) = result.recv_timeout(timeout)?;
        assert_eq!(calls, 1);
        let batch = batch?;
        assert_eq!(batch.jobs.len(), 1);
        assert!(batch.error.unwrap().contains("Abgebrochen"));
        app.receive()?;
    }
    Ok(())
}

#[test]
fn cancelled_ai_still_blocks_paid_requests_until_the_worker_returns() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = app(dir.path())?;
    let (started, ready) = mpsc::channel();
    let (release, resume) = mpsc::channel();
    let (observed, stopped) = mpsc::channel();
    app.launch_ai("Analysiere …", move |cancel| {
        started.send(()).unwrap();
        resume.recv_timeout(Duration::from_secs(5)).unwrap();
        observed
            .send(cancel.load(std::sync::atomic::Ordering::Relaxed))
            .unwrap();
        Event::Done(Box::new(|_| panic!("late AI answer applied")))
    });
    ready.recv_timeout(Duration::from_secs(5))?;
    click(&mut app, &ctx, "Aufgabe abbrechen");
    app.launch("Andere Aufgabe", || Event::Done(Box::new(|_| Ok(()))));
    finish(&mut app)?;
    app.launch_ai("Teste OpenAI …", |_| panic!("duplicate AI request"));
    assert!(app.pending.is_none() && app.error.contains("OpenAI"));
    release.send(())?;
    assert!(stopped.recv_timeout(Duration::from_secs(5))?);
    let deadline = Instant::now() + Duration::from_secs(5);
    while app.ai_running.upgrade().is_some() {
        ensure!(Instant::now() < deadline, "KI-Aufgabe blockiert");
        std::thread::yield_now();
    }
    app.launch_ai("Teste OpenAI …", |_| Event::Message(Ok("Fertig".into())));
    finish(&mut app)?;
    assert_eq!(app.probe_result, "Fertig");
    Ok(())
}

#[test]
fn failed_research_keeps_existing_company_references() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, _) = app(dir.path())?;
    app.search(vec![Source::new("Demo", "")])?;
    finish(&mut app)?;
    let key = app.w.entries.keys().next().unwrap().clone();
    app.w.entries.get_mut(&key).unwrap().research = vec![Reference {
        title: "Firmenprofil".into(),
        url: "https://example.org/".into(),
        snippet: String::new(),
    }];
    app.save(&key)?;
    app.task.key = Some(key.clone());
    let url = crate::search::tests::fixture(
        200,
        r#"{"results":[],"unresponsive_engines":[["demo","timeout"]]}"#,
    );
    let response = crate::search::research(&url, "Beispiel", &AtomicBool::new(false));
    let error = app.handle(Event::Research(response)).unwrap_err();
    assert!(error.to_string().contains("Suchmaschinen"));
    assert_eq!(app.w.entries[&key].research[0].title, "Firmenprofil");
    assert_eq!(
        app.db.load(app.id)?.entries[&key].research[0].title,
        "Firmenprofil"
    );
    Ok(())
}

#[test]
fn tasks_run_one_at_a_time_and_answer_the_right_job() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = app(dir.path())?;
    app.search(vec![Source::new("Demo", "")])?;
    finish(&mut app)?;
    let mut keys = app.w.entries.keys().cloned();
    let (first, second) = (keys.next().unwrap(), keys.next().unwrap());
    let (tx, rx) = mpsc::channel::<()>();
    app.select(Some(first.clone()));
    app.launch("Analysiere …", move || {
        let _ = rx.recv();
        Event::Message(Ok("Antwort".into()))
    });
    app.launch("Zweite Aufgabe", || Event::Message(Ok("Falsch".into())));
    assert!(app.error.contains("Analysiere"));
    app.error.clear();
    app.select(Some(second));
    tx.send(())?;
    finish(&mut app)?;
    assert_eq!(app.answer, "");
    assert!(app.status.starts_with("Ergebnis liegt bei der Stelle"));
    app.select(Some(first));
    assert_eq!(app.answer, "Antwort");

    let (tx, rx) = mpsc::channel::<()>();
    app.launch("Recherche …", move || {
        let _ = rx.recv();
        Event::Message(Ok("Zu spät".into()))
    });
    click(&mut app, &ctx, "Aufgabe abbrechen");
    assert!(app.pending.is_none() && app.status.starts_with("Aufgabe abgebrochen"));
    drop(tx);
    let (tx, rx) = mpsc::channel::<()>();
    app.launch_firm("Browser läuft", move || {
        let _ = rx.recv();
        Event::Message(Ok("Fertig".into()))
    });
    let items = frame(&mut app, &ctx, vec![]);
    assert!(!items.iter().any(|(s, _)| s == "Aufgabe abbrechen"));
    assert!(!app.may_close());
    drop(tx);
    finish(&mut app)?;
    assert_eq!(app.answer, "Fertig");
    Ok(())
}

#[test]
fn scores_follow_the_profile() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = app(dir.path())?;
    app.search(vec![Source::new("Demo", "")])?;
    finish(&mut app)?;
    let of = |w: &Workspace, title: &str| {
        let e = w.entries.values().find(|e| e.job.title == title).unwrap();
        (e.score, e.reasons.join(" "))
    };
    frame(&mut app, &ctx, vec![]);
    assert_eq!(of(&app.w, "Data Analyst").0, 0);
    app.w.profile.query = "Data Analyst".into();
    app.w.profile.exclude = "Nordlicht".into();
    frame(&mut app, &ctx, vec![]);
    let w = app.db.load(app.id)?;
    assert_eq!(of(&w, "Data Analyst").0, 100);
    // Excluded by now, but neither deleted nor hidden.
    let (score, reason) = of(&w, "Rust Developer");
    assert!(score == 0 && reason.starts_with("Vom Profil ausgeschlossen"));
    // The next start does not rank everything again without a reason.
    assert_eq!(w.profile.ranked, rules(&w.profile));
    Ok(())
}

#[test]
fn radius_changes_survive_restart_without_rewriting_postings() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = app(dir.path())?;
    app.w.profile.region = "Köln".into();
    app.w.profile.radius = 25;
    app.w.profile.require_region = true;
    let key = app
        .w
        .add(
            Job {
                title: "Rust Developer".into(),
                location: "Leverkusen".into(),
                description: "Erfahrung mit Rust".into(),
                ..Default::default()
            },
            None,
        )
        .unwrap();
    app.db.save_entry(app.id, &key, &app.w.entries[&key])?;
    app.open_page(Page::Results);
    frame(&mut app, &ctx, vec![]);
    let id = app.id;
    assert_eq!(app.w.entries[&key].score, 100);
    drop(app);

    // Reopen a completed list. Only profile writes are still possible.
    let locked = refuse(dir.path(), "entries")?;
    for (radius, expected) in [(1, 0), (25, 100)] {
        let mut app = App::new(Store::open(dir.path())?, false)?;
        app.open_page(Page::Results);
        frame(&mut app, &ctx, vec![]);
        assert_ne!(app.w.entries[&key].score, expected);
        let mut next = app.filter.clone();
        next.radius = radius;
        app.apply_filter(next)?;
        let current = &app.w.entries[&key];
        assert_eq!(current.score, expected);
        let reasons = current.reasons.clone();
        assert!(app.unsaved.is_empty());
        drop(app);
        let loaded = Store::open(dir.path())?.load(id)?;
        assert_eq!(loaded.profile.radius, radius);
        assert_eq!(loaded.entries[&key].score, expected);
        assert_eq!(loaded.entries[&key].reasons, reasons);
    }
    drop(locked);
    Ok(())
}

#[test]
fn open_results_refresh_before_the_search_finishes() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = app(dir.path())?;
    let source = Source::new("Demo", "");
    let mut job = demo().remove(0);
    app.w.add(job.clone(), Some(source.clone()));
    app.open_page(Page::Results);
    let tx = running(&mut app, vec![source.clone()]);
    let items = frame(&mut app, &ctx, vec![]);
    assert!(items.iter().any(|(s, _)| s == "1 Stelle"));
    job.details.updated = "2026-12-24".into();
    tx.send(batch(&source, vec![job])).unwrap();
    let items = frame(&mut app, &ctx, vec![]);
    assert!(app.live.is_some());
    assert!(
        items
            .iter()
            .any(|(s, _)| s.contains("Aktualisiert laut Quelle: 2026-12-24"))
    );
    assert!(
        !items
            .iter()
            .any(|(s, _)| s.contains("Textänderung erkannt"))
    );
    let w = app.db.load(app.id)?;
    assert_eq!(
        w.entries.values().next().unwrap().job.details.updated,
        "2026-12-24"
    );
    Ok(())
}

#[test]
fn a_complete_board_marks_missing_jobs() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = app(dir.path())?;
    let source = Source::new("Lever", "acme");
    app.w.profile.sources.push(source.clone());
    let jobs = |ids: &[&str]| {
        let job = |id: &&str| Job {
            id: (*id).into(),
            source: "Lever".into(),
            title: format!("Stelle {id}"),
            ..Default::default()
        };
        ids.iter().map(job).collect::<Vec<_>>()
    };
    for ids in [&["1", "2"][..], &["1", "3"]] {
        let tx = running(&mut app, vec![source.clone()]);
        tx.send(batch(&source, jobs(ids))).unwrap();
        tx.send(Event::Finished(false)).unwrap();
        finish(&mut app)?;
    }
    let w = app.db.load(app.id)?;
    let gone: Vec<_> = w
        .entries
        .values()
        .filter(|e| !e.missing_since.is_empty())
        .map(|e| e.job.id.as_str())
        .collect();
    assert_eq!(gone, ["2"]);
    assert_eq!(w.runs[0].fresh.len(), 1);

    app.open_page(Page::Applications);
    app.open_page(Page::Results);
    click(&mut app, &ctx, "Neu seit dem letzten Lauf: 1");
    let items = frame(&mut app, &ctx, vec![]);
    let sees = |s: &str| items.iter().any(|(text, _)| text == s);
    assert!(sees("Stelle 3") && !sees("Stelle 1"));
    app.open_page(Page::History);
    click(&mut app, &ctx, "Beobachtete Firmen · 1");
    std::thread::sleep(Duration::from_millis(150));
    frame(&mut app, &ctx, vec![]);
    let items = frame(&mut app, &ctx, vec![]);
    let part = "2 gespeichert · 1 neu · 1 nicht mehr gefunden";
    assert!(items.iter().any(|(s, _)| s.contains(part)), "{items:?}");
    Ok(())
}

#[test]
fn a_due_schedule_searches_once_and_reports_new_jobs() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = app(dir.path())?;
    let p = &mut app.w.profile;
    p.sources = vec![Source::new("Demo", "")];
    p.schedule = Schedule {
        hours: 6,
        min_score: 60,
        last: 1_000_000,
    };
    // Never beside another task.
    let (tx, rx) = mpsc::channel();
    app.pending = Some(rx);
    frame(&mut app, &ctx, vec![]);
    assert!(app.live.is_none());
    tx.send(Event::Message(Ok(String::new()))).unwrap();
    app.page = Page::Resume;
    frame(&mut app, &ctx, vec![]);
    assert!(app.live.is_some());
    finish(&mut app)?;
    assert_eq!(app.page, Page::Resume);
    let w = app.db.load(app.id)?;
    assert!(w.runs[0].scheduled && w.profile.schedule.last > 1_000_000);
    let items = frame(&mut app, &ctx, vec![]);
    let text = "1 neue Stelle ab 60 % · geplante Suche";
    assert!(items.iter().any(|(s, _)| s.starts_with(text)), "{items:?}");
    assert!(app.live.is_none() && app.w.runs.len() == 1);
    click(&mut app, &ctx, "Neue Stellen ansehen");
    assert_eq!((app.page, app.filter.fresh), (Page::Results, true));
    let items = frame(&mut app, &ctx, vec![]);
    assert!(!items.iter().any(|(s, _)| s.starts_with(text)));
    Ok(())
}

#[test]
fn an_unsaved_profile_survives_close_switch_and_retry() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = app(dir.path())?;
    let id = app.id;
    let other = app.db.create(&Profile {
        name: "Weiteres".into(),
        ..Default::default()
    })?;
    let db = rusqlite::Connection::open(dir.path().join("workspace.sqlite3"))?;
    db.execute_batch("CREATE TRIGGER full BEFORE UPDATE ON profiles BEGIN SELECT RAISE(ABORT,'raw database error'); END;")?;
    app.w.profile.contact.first = "Alex".into();
    let message = app.persist_profile().unwrap_err().to_string();
    assert!(message.contains("freien Speicher") && !message.contains("raw database error"));
    assert!(app.profile_unsaved);
    assert!(!app.may_close());
    assert!(app.error.contains("Erneutes Schließen"));
    assert!(app.switch(other).is_err());
    assert_eq!(app.id, id);
    assert_eq!(app.w.profile.contact.first, "Alex");
    assert!(app.db.load(id)?.profile.contact.first.is_empty());
    assert!(shell::find(&shell::screen(&mut app, &ctx), "Erneut speichern").is_some());
    db.execute_batch("DROP TRIGGER full;")?;
    shell::press_at(&mut app, &ctx, egui::vec2(1180., 800.), "Erneut speichern");
    assert!(!app.profile_unsaved && app.error.is_empty() && app.may_close());
    app.switch(other)?;
    app.switch(id)?;
    assert_eq!(app.w.profile.contact.first, "Alex");
    Ok(())
}

#[test]
fn successful_profile_creation_clears_an_old_error_but_a_schedule_does_not() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = App::new(Store::open(dir.path())?, false)?;
    let ctx = egui::Context::default();
    let size = egui::vec2(1180., 800.);
    style(&ctx);
    shell::press_at(&mut app, &ctx, size, "Profil anlegen");
    assert!(app.error.contains("Profilname"), "{}", app.error);
    app.new_name = "Test".into();
    shell::press_at(&mut app, &ctx, size, "Profil anlegen");
    assert!(app.id != 0 && app.error.is_empty());
    app.error = "Bitte die letzte Eingabe prüfen".into();
    app.start_search(vec![Source::new("Demo", "")], true)?;
    finish(&mut app)?;
    assert_eq!(app.error, "Bitte die letzte Eingabe prüfen");
    Ok(())
}

#[test]
fn closing_with_a_half_entered_job_requires_an_explicit_choice() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = app(dir.path())?;
    app.manual.description = "Schon eingegebener Text".into();
    assert!(!app.may_close());
    frame(&mut app, &ctx, vec![]);
    click(&mut app, &ctx, "Geöffnet lassen");
    assert_eq!(app.manual.description, "Schon eingegebener Text");
    assert!(!app.may_close());
    frame(&mut app, &ctx, vec![]);
    click(&mut app, &ctx, "Beenden und schließen");
    assert!(app.may_close());
    Ok(())
}

const SMART_JOB: &str = r#"{"totalFound":1,"content":[{
    "id":1,"name":"Rust Developer","company":{"name":"Acme"},"location":{"city":"Bonn"},
    "description":"Rust und SQL im Entwicklungsteam","releasedDate":"2024-06-01","expiryDate":"2099-12-31"
}]}"#;
const SMART_NEXT: &str = r#"{"totalFound":2,"content":[{"id":2,"name":"Koch"}]}"#;
const SMART_OTHER: &str = r#"{"totalFound":1,"content":[{"id":2,"name":"Koch"}]}"#;

/// Replay the real page parser and polling loop. A missing next page simulates a failed request.
fn smart(pages: &[&str]) -> Result<sources::Batch> {
    let mut replies = pages.iter();
    sources::sample_pages("SmartRecruiters", &AtomicBool::new(false), |_| {
        replies
            .next()
            .map(|s| s.to_string())
            .ok_or_else(|| anyhow!("Verbindungsfehler"))
    })
}

fn deliver(app: &mut App, result: Result<sources::Batch>) -> Result<()> {
    let source = Source::new("SmartRecruiters", "acme");
    let tx = running(app, vec![source.clone()]);
    tx.send(Event::Batch(source, result.map(Box::new), Duration::ZERO))
        .unwrap();
    tx.send(Event::Finished(false)).unwrap();
    app.receive()?;
    assert!(app.live.is_none());
    Ok(())
}

#[test]
fn incomplete_boards_and_empty_smartrecruiters_never_remove_a_saved_job() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, _) = app(dir.path())?;
    deliver(&mut app, smart(&[SMART_JOB]))?;
    let key = app.w.entries.keys().next().unwrap().clone();
    let e = app.w.entries.get_mut(&key).unwrap();
    e.status = "Merkliste".into();
    e.notes = "Im März nachfragen".into();
    e.first_seen = "2024-06-04".into();
    e.last_seen = "2024-06-05".into();
    let original = e.clone();
    app.save(&key)?;
    assert_eq!(original.job.details.published, "2024-06-01");
    assert_eq!(original.job.description, "Rust und SQL im Entwicklungsteam");
    assert_eq!(original.board, Some(Source::new("SmartRecruiters", "acme")));

    let empty = smart(&[r#"{"totalFound":0,"content":[]}"#])?;
    assert!(!empty.complete());
    assert!(empty.error.as_deref().unwrap().contains("falschen ID"));
    let partial = smart(&[SMART_NEXT])?;
    assert!(partial.error.is_some() && partial.jobs.len() == 1);
    let shortened = smart(&[SMART_NEXT, r#"{"totalFound":2,"content":[]}"#])?;
    assert!(shortened.error.is_none());
    assert!(shortened.report(1, 0, Duration::ZERO).contains("gekürzt"));
    let rejected = smart(&[r#"{"totalFound":1,"content":[{"name":"ohne ID"}]}"#])?;
    let failure = smart(&[]);
    assert!(failure.is_err());
    for result in [failure, Ok(empty), Ok(partial), Ok(shortened), Ok(rejected)] {
        deliver(&mut app, result)?;
        let saved = app.db.load(app.id)?;
        let e = &saved.entries[&key];
        assert!(!e.closed && e.missing_since.is_empty());
        assert_eq!(e.job, original.job);
        assert_eq!(e.last_seen, original.last_seen);
    }

    deliver(&mut app, smart(&[SMART_OTHER]))?;
    let saved = app.db.load(app.id)?;
    let e = &saved.entries[&key];
    assert_eq!(
        e.missing_since,
        chrono::Local::now().date_naive().to_string()
    );
    assert!(!e.closed);
    assert_eq!(e.job, original.job);
    assert_eq!(e.board, original.board);
    assert_eq!(e.first_seen, original.first_seen);
    assert_eq!(e.last_seen, original.last_seen);
    assert_eq!(e.status, original.status);
    assert_eq!(e.notes, original.notes);
    deliver(&mut app, smart(&[SMART_NEXT]))?;
    assert_eq!(
        app.db.load(app.id)?.entries[&key].missing_since,
        e.missing_since
    );
    deliver(&mut app, smart(&[SMART_JOB]))?;
    assert!(app.db.load(app.id)?.entries[&key].missing_since.is_empty());
    Ok(())
}

#[test]
fn closed_and_expired_postings_are_distinct_from_missing_jobs() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = app(dir.path())?;
    let board = Source::new("SmartRecruiters", "acme");
    deliver(&mut app, smart(&[SMART_JOB]))?;
    let key = app.w.entries.keys().next().unwrap().clone();
    let original = app.w.entries[&key].clone();
    deliver(&mut app, smart(&[SMART_OTHER]))?;
    assert!(!app.w.entries[&key].missing_since.is_empty());
    let closed = smart(&[r#"{"totalFound":2,"content":[
        {"id":1,"name":"Archiviert","status":"closed"},
        {"id":3,"name":"Vergriffen","isListed":false}
    ]}"#])?;
    assert!(closed.complete() && closed.jobs.is_empty());
    assert_eq!(
        closed.listing(&board, &original.job.id),
        Listing::Closed {
            expires: String::new()
        }
    );
    deliver(&mut app, Ok(closed))?;
    let saved = app.db.load(app.id)?;
    let e = &saved.entries[&key];
    assert!(e.closed && e.missing_since.is_empty());
    assert_eq!(e.job, original.job);
    assert_eq!(saved.entries.len(), 2);
    app.open_page(Page::Results);
    let mark = |app: &mut App, text: &str| {
        frame_of(2400., app, &ctx, vec![])
            .iter()
            .any(|(s, _)| s == text)
    };
    assert!(mark(&mut app, "geschlossen"));
    deliver(&mut app, smart(&[SMART_NEXT]))?;
    assert!(app.db.load(app.id)?.entries[&key].closed);

    let expired = smart(&[r#"{"totalFound":1,"content":[
        {"id":1,"name":"Archiviert","expiryDate":"2024-06-30"}
    ]}"#])?;
    assert!(expired.complete() && expired.jobs.is_empty());
    deliver(&mut app, Ok(expired))?;
    let saved = app.db.load(app.id)?;
    let e = &saved.entries[&key];
    assert!(e.job.details.expired() && e.missing_since.is_empty());
    assert_eq!(e.job.details.expires, "2024-06-30");
    assert_eq!(
        e.details_changed_on,
        chrono::Local::now().date_naive().to_string()
    );
    assert_eq!(e.job.description, original.job.description);
    assert_eq!(e.job.details.published, original.job.details.published);
    assert_eq!(e.board, original.board);
    app.open_page(Page::Results);
    assert!(mark(&mut app, "abgelaufen"));

    deliver(&mut app, smart(&[SMART_JOB]))?;
    let saved = app.db.load(app.id)?;
    let e = &saved.entries[&key];
    assert!(!e.closed && !e.job.details.expired() && e.missing_since.is_empty());
    assert_eq!(e.job, original.job);
    assert!(!mark(&mut app, "geschlossen"));
    Ok(())
}

#[test]
fn empty_separated_terms_do_not_trigger_manual_or_scheduled_requests() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = App::new(Store::open(dir.path())?, false)?;
    app.new_name = "Test".into();
    app.create()?;
    let source = Source::new("SearXNG", "");
    app.local_url = "https://example.invalid".into();
    app.w.profile.sources.push(source.clone());
    app.w.profile.query = " , ; , ".into();
    app.w.profile.schedule.hours = 6;
    app.w.profile.schedule.last = 1;
    app.scheduled()?;
    assert!(app.live.is_none());
    assert_eq!(app.w.profile.schedule.last, 1);
    assert!(
        app.search(vec![source])
            .unwrap_err()
            .to_string()
            .contains("Suchbegriff")
    );
    assert!(app.live.is_none());
    Ok(())
}

#[test]
fn a_search_refreshes_the_cv_comparison_of_the_open_job() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = shell::demo_app(dir.path())?;
    click(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    frame_of(5000., &mut app, &ctx, vec![]);
    let before = app.comparison.as_ref().unwrap();
    assert!(before.matched.iter().any(|name| name == "SQL"));
    assert!(before.missing.iter().any(|name| name == "Git"));

    let source = Source::new("Demo", "");
    let tx = running(&mut app, vec![source.clone()]);
    let mut updated = app.w.entries[&key].job.clone();
    updated.description = "Rust und Kafka".into();
    tx.send(batch(&source, vec![updated])).unwrap();
    tx.send(Event::Finished(false)).unwrap();
    finish(&mut app)?;
    assert_eq!(app.selected.as_ref(), Some(&key));
    assert_eq!(app.w.entries[&key].job.description, "Rust und Kafka");
    frame_of(5000., &mut app, &ctx, vec![]);
    let after = app.comparison.as_ref().unwrap();
    assert_eq!(after.matched, ["Rust"]);
    assert_eq!(after.missing, ["Kafka"]);
    Ok(())
}

#[test]
fn schedule_uses_the_starting_profile_even_after_reranking_during_the_run() -> Result<()> {
    for qualifies in [true, false] {
        let dir = tempfile::tempdir()?;
        let (mut app, _) = app(dir.path())?;
        let p = &mut app.w.profile;
        p.query = "Rust".into();
        p.region = "Berlin".into();
        p.focus_search(true);
        p.schedule.min_score = if qualifies { 60 } else { 90 };
        if !qualifies {
            p.skills = "Cobol, Fortran, Prolog".into();
        }
        let source = Source::new("Demo", "");
        let tx = running(&mut app, vec![source.clone()]);
        app.live.as_mut().unwrap().from = None;
        app.run.as_mut().unwrap().scheduled = true;
        tx.send(batch(&source, demo())).unwrap();
        app.receive()?;
        assert_eq!(app.w.entries.len(), 1);
        let score = || app.w.entries.values().next().unwrap().score;
        assert_eq!(
            score() >= app.w.profile.schedule.min_score,
            qualifies,
            "score {}",
            score()
        );
        app.w.profile.query = "Pflege".into();
        app.w.profile.region = "Bonn".into();
        app.w.profile.schedule.min_score = if qualifies { 90 } else { 0 };
        app.update_scores()?;
        assert!(app.w.entries.values().all(|e| e.score == 0));
        tx.send(Event::Finished(false)).unwrap();
        finish(&mut app)?;
        assert_eq!(app.w.runs[0].unread, qualifies);
        assert_eq!(app.schedule.has_notice(), qualifies);
        assert_eq!(app.db.load(app.id)?.runs[0].unread, qualifies);
        assert_eq!(app.w.profile.query, "Pflege");
    }
    Ok(())
}

#[test]
fn scheduled_posting_refresh_expires_cv_permission_only_for_the_changed_selection() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, _) = app(dir.path())?;
    let source = Source::new("Demo", "");
    let mut jobs = demo();
    let tx = running(&mut app, vec![source.clone()]);
    tx.send(batch(&source, jobs.clone())).unwrap();
    tx.send(Event::Finished(false)).unwrap();
    finish(&mut app)?;
    let key = app
        .w
        .entries
        .iter()
        .find(|(_, e)| e.job.title == jobs[0].title)
        .unwrap()
        .0
        .clone();
    app.select(Some(key.clone()));
    app.w.profile.cv = "Lebenslauf-Marker".into();
    app.include_cv = true;
    let tx = running(&mut app, vec![source.clone()]);
    app.run.as_mut().unwrap().scheduled = true;
    jobs[1].description.push_str(" Neue Aufgabe.");
    tx.send(batch(&source, vec![jobs[1].clone()])).unwrap();
    app.receive()?;
    assert!(app.include_cv);
    jobs[0].description.push_str(" Neue Aufgabe.");
    tx.send(batch(&source, vec![jobs[0].clone()])).unwrap();
    tx.send(Event::Finished(false)).unwrap();
    finish(&mut app)?;
    assert_eq!(app.w.entries[&key].job.description, jobs[0].description);
    assert!(!app.include_cv);
    Ok(())
}

#[test]
fn automation_from_settings_to_review_and_opt_out() -> Result<()> {
    use super::shell::{find, output, press_at};
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = app(dir.path())?;
    ctx.style_mut(|s| s.animation_time = 0.);
    app.w.profile.cv = "Alex Beispiel\nKenntnisse: Rust und SQL".into();
    app.w.profile.saved_searches.insert(
        "Entwicklung".into(),
        SavedSearch {
            query: "Rust".into(),
            require_title: true,
            sources: vec![Source::new("Demo", "")],
            ..Default::default()
        },
    );
    app.persist_profile()?;
    let size = egui::vec2(1180., 2400.);
    app.open_page(Page::Settings);
    press_at(&mut app, &ctx, size, "Automatik");
    press_at(&mut app, &ctx, size, "Entwicklung");
    let limit = Instant::now() + Duration::from_secs(8);
    while app.w.runs.is_empty() {
        output(&mut app, &ctx, size, vec![]);
        ensure!(
            Instant::now() < limit,
            "Automatik startet nicht · {}",
            app.error
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    app.open_page(Page::Search);
    press_at(&mut app, &ctx, size, "Heute");
    let out = output(&mut app, &ctx, size, vec![]);
    assert!(find(&out, "Rust Developer").is_some());
    press_at(&mut app, &ctx, size, "Bewerbung vorbereiten");
    assert!(app.error.is_empty(), "{}", app.error);
    let key = app.selected.clone().unwrap();
    let saved = app.db.load(app.id)?;
    assert!(!saved.entries[&key].draft.is_empty());
    assert!(!saved.entries[&key].letter.is_empty());
    assert_eq!(saved.entries[&key].status, "Neu");
    app.open_page(Page::Settings);
    if find(&output(&mut app, &ctx, size, vec![]), "Entwicklung").is_none() {
        press_at(&mut app, &ctx, size, "Automatik");
    }
    press_at(&mut app, &ctx, size, "Entwicklung");
    drop(app);
    let mut app = App::new(Store::open(dir.path())?, false)?;
    assert!(find(&output(&mut app, &ctx, size, vec![]), "Heute").is_none());
    Ok(())
}

#[test]
fn automation_opens_the_other_profiles_news_only_on_request() -> Result<()> {
    use super::shell::{find, output, press_at};
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = app(dir.path())?;
    ctx.style_mut(|s| s.animation_time = 0.);
    let first = app.id;
    let mut profile = Profile {
        name: "Beispiel B".into(),
        ..Default::default()
    };
    profile.saved_searches.insert(
        "Entwicklung".into(),
        SavedSearch {
            query: "Rust".into(),
            require_title: true,
            sources: vec![Source::new("Demo", "")],
            ..Default::default()
        },
    );
    let second = app.db.create(&profile)?;
    app.switch(second)?;
    let size = egui::vec2(1180., 2400.);
    app.open_page(Page::Settings);
    press_at(&mut app, &ctx, size, "Automatik");
    press_at(&mut app, &ctx, size, "Entwicklung");
    app.switch(first)?;
    let limit = Instant::now() + Duration::from_secs(8);
    loop {
        let out = output(&mut app, &ctx, size, vec![]);
        assert_eq!(app.id, first);
        if find(&out, "Neuigkeiten in Beispiel B").is_some() {
            break;
        }
        ensure!(Instant::now() < limit, "Hinweis auf Profil fehlt");
        std::thread::sleep(Duration::from_millis(10));
    }
    press_at(&mut app, &ctx, size, "Neuigkeiten in Beispiel B");
    assert_eq!(app.id, second);
    assert!(find(&output(&mut app, &ctx, size, vec![]), "Rust Developer").is_some());
    Ok(())
}
