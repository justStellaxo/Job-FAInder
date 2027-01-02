use super::*;
use std::time::Instant;

fn fixture(dir: &Path) -> Result<(App, i64, i64)> {
    let db = Store::open(dir)?;
    let mut profile = Profile {
        name: "Beispiel A".into(),
        query: "Eingabe bleibt".into(),
        cv: "Alex Beispiel\n2022–2026 Rust und SQL im Entwicklungsteam\nGit und Linux".into(),
        ..Default::default()
    };
    for query in ["Rust", "Analyst"] {
        profile.saved_searches.insert(
            query.into(),
            SavedSearch {
                query: query.into(),
                require_title: true,
                sources: vec![Source::new("Demo", "")],
                skills: "Rust, SQL, Git, Linux".into(),
                ..Default::default()
            },
        );
    }
    let a = db.create(&profile)?;
    profile.name = "Beispiel B".into();
    let b = db.create(&profile)?;
    db.remember_profile(a)?;
    let app = App::new(db, false)?;
    Ok((app, a, b))
}

fn approve(app: &mut App, id: i64, name: &str) -> Result<()> {
    let mut watch = Watch::new(&app.db.load(id)?.profile.saved_searches[name])?;
    watch.schedule.min_score = 0;
    app.configure(|c| {
        c.profiles
            .entry(id)
            .or_default()
            .watches
            .insert(name.into(), watch);
    })
}

fn drain(app: &mut App, now: i64) -> Result<()> {
    let limit = Instant::now() + Duration::from_secs(8);
    loop {
        app.tick(now)?;
        if app.automation.pending.is_none() && app.automation.next > now {
            return Ok(());
        }
        ensure!(Instant::now() < limit, "Auftrag nicht abgeschlossen");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn profiles_and_saved_searches_are_independent_across_restarts() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, a, b) = fixture(dir.path())?;
    let now = chrono::Utc::now().timestamp();
    drain(&mut app, now)?;
    assert!(app.w.runs.is_empty());
    assert!(!app.background_enabled());
    approve(&mut app, a, "Rust")?;
    approve(&mut app, b, "Analyst")?;
    drain(&mut app, now)?;
    assert_eq!(app.id, a);
    assert_eq!(app.w.profile.query, "Eingabe bleibt");
    assert_eq!(app.w.runs.len(), 1);
    assert_eq!(app.w.entries.len(), 1);
    let other = app.db.load(b)?;
    assert_eq!(other.runs.len(), 1);
    assert_eq!(other.entries.len(), 1);
    assert_eq!(
        other.entries.values().next().unwrap().job.title,
        "Data Analyst"
    );
    assert_eq!(
        app.w.entries.values().next().unwrap().job.title,
        "Rust Developer"
    );
    drop(app);
    let mut app = App::new(Store::open(dir.path())?, false)?;
    assert_eq!(app.id, a);
    drain(&mut app, now + 86399)?;
    assert_eq!(app.w.runs.len(), 1);
    drain(&mut app, now + 86400)?;
    assert_eq!(app.w.runs.len(), 2);
    assert!(app.w.runs[0].fresh.is_empty());
    assert_eq!(app.w.entries.len(), 1);
    approve(&mut app, a, "Analyst")?;
    drain(&mut app, now + 86400 * 5)?;
    assert_eq!(app.w.runs.len(), 4);
    assert_eq!(app.w.entries.len(), 2);
    app.forget_watch("Analyst")?;
    app.w.profile.saved_searches.get_mut("Rust").unwrap().query = "changed".into();
    app.persist_profile()?;
    app.revoke(Some(b))?;
    drain(&mut app, now + 86400 * 6)?;
    assert_eq!(app.w.runs.len(), 4);
    assert_eq!(app.db.load(b)?.runs.len(), 3);
    Ok(())
}

#[test]
fn partial_failures_retry_only_the_missing_source_then_recover() -> Result<()> {
    let good = Source::new("Demo", "");
    let bad = Source::new("Lever", "example");
    let search = SavedSearch {
        query: "Rust".into(),
        sources: vec![good.clone(), bad.clone()],
        ..Default::default()
    };
    let mut watch = Watch::new(&search)?;
    let mut w = Workspace::default();
    let mut p = Profile::default();
    search.clone().apply(&mut p);
    let now = 1_800_000_000;
    let mut run = Run::default();
    let count = incoming::automated(
        &mut w,
        &mut p,
        &mut run,
        watch.start(now, &search),
        vec![
            Event::Batch(good.clone(), Ok(Box::new(demo().into())), Duration::ZERO),
            Event::Batch(bad.clone(), Err(anyhow!("Testausfall")), Duration::ZERO),
        ],
    );
    watch.finish(now, &run, count);
    assert_eq!(run.ok, [good]);
    assert!(!run.fresh.is_empty());
    assert_eq!(count, 3);
    assert!(!watch.due(now + 299));
    let mut watch: Watch = serde_json::from_slice(&serde_json::to_vec(&watch)?)?;
    assert!(watch.due(now + 300));
    assert_eq!(watch.start(now + 300, &search), std::slice::from_ref(&bad));
    watch.finish(now + 300, &run, 0);
    assert!(!watch.due(now + 2099));
    assert!(watch.due(now + 2100));
    assert_eq!(watch.start(now + 2100, &search), std::slice::from_ref(&bad));
    watch.finish(now + 2100, &run, 0);
    assert!(!watch.due(now + 8000));
    assert_eq!(watch.start(now + 86400, &search), search.sources);
    let mut ok = Run::default();
    incoming::automated(
        &mut w,
        &mut p,
        &mut ok,
        vec![bad.clone()],
        vec![Event::Batch(bad, Ok(Box::default()), Duration::ZERO)],
    );
    watch.finish(now + 86400, &ok, 0);
    assert!(watch.failed.is_empty() && watch.retry_at.is_none());
    Ok(())
}

#[test]
fn mailbox_requires_consent_and_revocation_discards_in_flight_results() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, a, _) = fixture(dir.path())?;
    let folder = tempfile::tempdir()?;
    let msg = "From: Beispiel <kontakt@example.org>\r\nSubject: Einladung zum Vorstellungsgespräch\r\n\r\nWir laden Sie ein.";
    std::fs::write(folder.path().join("a.eml"), msg)?;
    let now = chrono::Utc::now().timestamp();
    drain(&mut app, now)?;
    assert!(app.automation.config.profiles.is_empty());
    app.configure(|c| {
        c.profiles.entry(a).or_default().mailbox = Some(Mailbox {
            dir: folder.path().to_owned(),
            ..Default::default()
        })
    })?;
    drain(&mut app, now)?;
    let check = |app: &App| {
        let mail = app.automation.config.profiles[&a].mailbox.as_ref().unwrap();
        assert_eq!(mail.messages.len(), 1);
        assert_eq!(mail.messages[0].category, "Einladung");
        assert!(mail.messages[0].key.is_none());
    };
    check(&app);
    drop(app);
    let mut app = App::new(Store::open(dir.path())?, false)?;
    drain(&mut app, now + 300)?;
    check(&app);
    std::fs::write(
        folder.path().join("b.eml"),
        msg.replace("Einladung", "Absage"),
    )?;
    app.tick(now + 600)?;
    assert!(app.automation.pending.is_some());
    app.revoke(Some(a))?;
    drain(&mut app, now + 900)?;
    assert!(app.automation.config.profiles.is_empty());
    assert!(app.w.entries.is_empty());
    Ok(())
}

#[test]
fn deadlines_are_opt_in_and_deduplicated_after_reload() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, a, _) = fixture(dir.path())?;
    let today = chrono::Local::now().date_naive();
    let key = app.w.add(demo().remove(0), None).unwrap();
    let tomorrow = today.succ_opt().unwrap();
    app.w.entries.get_mut(&key).unwrap().follow_up = tomorrow.to_string();
    assert!(!reminders::has_due(&app.w, today));
    assert!(reminders::has_due(&app.w, tomorrow));
    app.w.entries.get_mut(&key).unwrap().follow_up = today.to_string();
    app.save(&key)?;
    app.check_deadlines()?;
    assert!(app.automation.config.profiles.is_empty());
    app.configure(|c| c.notify = true)?;
    let (tx, rx) = mpsc::channel();
    app.automation.delivery = Some(rx);
    app.check_deadlines()?;
    assert_eq!(
        app.automation.config.profiles[&a].reminded,
        today.to_string()
    );
    tx.send(false)?;
    app.tick(chrono::Utc::now().timestamp())?;
    assert!(app.automation.config.delivery_failed);
    drop(app);
    let mut app = App::new(Store::open(dir.path())?, false)?;
    app.check_deadlines()?;
    assert!(app.automation.delivery.is_none());
    assert!(app.automation.config.delivery_failed);
    Ok(())
}

#[test]
fn headless_worker_yields_to_the_window_and_preserves_a_complete_run() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, a, _) = fixture(dir.path())?;
    approve(&mut app, a, "Rust")?;
    drop(app);
    background::run(dir.path())?;
    let mut app = App::new(Store::open(dir.path())?, false)?;
    assert!(app.w.runs.is_empty());
    app.configure(|c| c.background = true)?;
    drop(app);
    let path = dir.path().to_owned();
    let worker = std::thread::spawn(move || background::run(&path));
    let limit = Instant::now() + Duration::from_secs(10);
    loop {
        let state = Config::read(&dir.path().join("automation.json"))?;
        if state.profiles[&a].watches["Rust"].checked > 0 {
            break;
        }
        ensure!(
            Instant::now() < limit,
            "Hintergrundlauf nicht abgeschlossen"
        );
        std::thread::sleep(Duration::from_millis(25));
    }
    let (_claim, db) = background::foreground(dir.path())?;
    worker.join().unwrap()?;
    assert!(background::foreground(dir.path()).is_err());
    let mut app = App::new(db, false)?;
    assert_eq!(app.w.runs.len(), 1);
    assert_eq!(app.w.entries.len(), 1);
    let key = app.w.entries.keys().next().unwrap().clone();
    app.prepare_pair(&key)?;
    let after = app.db.load(a)?;
    let e = &after.entries[&key];
    assert!(!e.letter.is_empty() && !e.draft.is_empty());
    assert_eq!(e.status, "Neu");
    assert!(app.prepare_pair(&key).is_err());
    app.configure(|c| c.background = false)?;
    assert!(!app.background_enabled());
    Ok(())
}

#[test]
fn broken_profile_does_not_block_others_or_send_a_fallback_request() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, a, b) = fixture(dir.path())?;
    let mut profile = app.w.profile.clone();
    profile.name = "Beispiel C".into();
    let c = app.db.create(&profile)?;
    app.profiles = app.db.profiles()?;
    for id in [a, b, c] {
        approve(&mut app, id, "Rust")?;
    }
    rusqlite::Connection::open(dir.path().join("workspace.sqlite3"))?
        .execute("UPDATE profiles SET data='invalid' WHERE id=?", [b])?;
    app.configure(|c| c.notify = true)?;
    let (_tx, rx) = mpsc::channel();
    app.automation.delivery = Some(rx);
    drain(&mut app, chrono::Utc::now().timestamp())?;
    assert_eq!(app.db.load(a)?.runs.len(), 1);
    assert_eq!(app.db.load(c)?.runs.len(), 1);
    assert!(app.automation.unavailable.contains(&b));
    assert_eq!(
        app.automation.config.profiles[&b].watches["Rust"]
            .schedule
            .last,
        0
    );
    Ok(())
}

#[test]
fn backup_preview_preserves_consent_and_restore_revokes_it_even_for_reused_ids() -> Result<()> {
    use crate::ui::tests::finish;
    let dir = tempfile::tempdir()?;
    let (mut app, a, _) = fixture(dir.path())?;
    let backup = dir.path().join("copy.sqlite3");
    app.db.backup(&backup)?;
    approve(&mut app, a, "Rust")?;
    app.configure(|c| {
        c.profiles.entry(a).or_default().mailbox = Some(Mailbox {
            dir: dir.path().to_owned(),
            ..Default::default()
        })
    })?;
    app.check_backup(&backup)?;
    finish(&mut app)?;
    assert!(app.automation.config.profiles[&a].mailbox.is_some());
    app.restore_backup()?;
    finish(&mut app)?;
    drop(app);
    let mut app = App::new(Store::open(dir.path())?, false)?;
    assert!(app.automation.config.profiles.is_empty());
    drain(&mut app, chrono::Utc::now().timestamp())?;
    assert!(app.db.load(a)?.runs.is_empty());
    Ok(())
}
