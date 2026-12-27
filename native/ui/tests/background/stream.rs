use super::*;

fn jobs(n: usize) -> Vec<Job> {
    (0..n)
        .map(|id| Job {
            id: id.to_string(),
            source: "Lever".into(),
            title: format!("Rust {id}"),
            work_mode: Some(Mode::Remote),
            ..Default::default()
        })
        .collect()
}

#[test]
fn five_thousand_jobs_are_saved_in_chunks_and_never_rewritten_at_the_end() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, _) = app(dir.path())?;
    let source = Source::new("Lever", "acme");
    app.w.profile.require_title = true;
    let tx = running(&mut app, vec![source.clone()]);
    tx.send(batch(&source, jobs(5_000))).unwrap();
    tx.send(Event::Finished(false)).unwrap();
    app.receive()?;
    assert_eq!(app.db.load(app.id)?.entries.len(), 100);
    assert!(app.live.is_some() && app.w.runs.is_empty());
    let key = app.w.entries.keys().next().unwrap().clone();
    app.w.entries.get_mut(&key).unwrap().notes = "Behalten".into();
    app.decide(&key, "Merkliste")?;
    app.w.profile.query = "Buchhaltung".into();

    for part in 2..=50 {
        app.receive()?;
        assert_eq!(app.w.entries.len(), part * 100);
        assert_eq!(app.w.profile.query, "Buchhaltung");
        assert!(app.unsaved.is_empty());
    }
    // A final rewrite would either block the UI again or lose the run.
    let _guard = refuse(dir.path(), "entries")?;
    app.receive()?;
    assert!(app.live.is_none());
    let w = app.db.load(app.id)?;
    assert_eq!(w.entries.len(), 5_000);
    assert_eq!(w.entries[&key].notes, "Behalten");
    assert_eq!(w.entries[&key].status, "Merkliste");
    assert_eq!(w.profile.query, "Buchhaltung");
    assert_eq!(w.runs.len(), 1);
    let run = &w.runs[0];
    assert_eq!((run.keys.len(), run.fresh.len()), (5_000, 5_000));
    assert_eq!(run.ok, [source]);
    assert!(run.failed.is_empty() && run.excluded.is_empty());
    assert_eq!(run.logs.len(), 1);
    assert!(run.logs[0].contains("5000 geladen · 5000 übernommen · 0 gefiltert"));
    Ok(())
}

#[test]
fn stopping_a_partial_board_keeps_saved_entries_and_continues_other_sources() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, _) = app(dir.path())?;
    let board = Source::new("Lever", "acme");
    let other = Source::new("Demo", "");
    let saved = Job {
        source: "Lever".into(),
        id: "original".into(),
        title: "Frühere Stelle".into(),
        ..Default::default()
    };
    let key = app.w.add(saved, Some(board.clone())).unwrap();
    app.save(&key)?;
    let tx = running(&mut app, vec![board.clone(), other.clone()]);
    tx.send(batch(&board, jobs(5_000))).unwrap();
    tx.send(batch(&other, demo())).unwrap();
    tx.send(Event::Finished(false)).unwrap();
    app.receive()?;
    assert_eq!(app.w.entries.len(), 101);
    app.live.as_ref().unwrap().cancel.stop(&board);
    finish(&mut app)?;
    let w = app.db.load(app.id)?;
    assert_eq!(w.entries.len(), 104);
    assert!(w.entries[&key].missing_since.is_empty());
    let run = &w.runs[0];
    assert_eq!(run.failed, [board]);
    assert_eq!(run.ok, [other]);
    assert_eq!((run.keys.len(), run.fresh.len()), (103, 103));
    assert!(run.logs[0].contains("100 übernommen · 0 gefiltert"));
    assert!(run.logs[0].contains("abgebrochen · 4900 nicht bearbeitet"));
    assert!(!run.logs.iter().any(|s| s == "Suche abgebrochen"));
    Ok(())
}

#[test]
fn a_failed_chunk_is_retried_before_the_next_jobs_without_double_counting() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, _) = app(dir.path())?;
    let board = Source::new("Lever", "acme");
    let tx = running(&mut app, vec![board.clone()]);
    tx.send(batch(&board, jobs(215))).unwrap();
    tx.send(Event::Finished(false)).unwrap();
    app.receive()?;
    let full = refuse(dir.path(), "entries")?;
    assert!(app.receive().is_err());
    assert_eq!((app.w.entries.len(), app.unsaved.len()), (200, 100));
    assert_eq!(app.db.load(app.id)?.entries.len(), 100);
    assert!(app.receive().is_err());
    assert_eq!(app.w.entries.len(), 200);
    full.execute_batch("DROP TRIGGER full;")?;
    app.receive()?;
    assert_eq!(app.db.load(app.id)?.entries.len(), 200);
    finish(&mut app)?;
    let w = app.db.load(app.id)?;
    assert_eq!(w.entries.len(), 215);
    assert_eq!(w.runs[0].keys.len(), 215);
    assert_eq!(w.runs[0].fresh.len(), 215);
    assert_eq!(w.runs[0].ok, [board]);
    assert!(w.runs[0].logs[0].contains("215 übernommen"));
    Ok(())
}

#[test]
fn a_source_error_reports_zero_counts_and_measured_time() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, _) = app(dir.path())?;
    let board = Source::new("Lever", "acme");
    let tx = running(&mut app, vec![board.clone()]);
    tx.send(Event::Batch(
        board.clone(),
        Err(anyhow!("Verbindung unterbrochen")),
        Duration::from_millis(1400),
    ))
    .unwrap();
    tx.send(Event::Finished(false)).unwrap();
    app.receive()?;
    let w = app.db.load(app.id)?;
    assert_eq!(w.runs[0].failed, [board]);
    assert_eq!(
        w.runs[0].logs,
        [
            "Lever acme: 0 geladen · 0 übernommen · 0 gefiltert · 0 verworfen · 1,4 s · Fehler: Verbindung unterbrochen"
        ]
    );
    Ok(())
}

#[test]
fn the_limit_also_applies_across_sources_and_to_missing_items() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, _) = app(dir.path())?;
    let first = Source::new("Lever", "acme");
    let other = Source::new("Lever", "other");
    let tx = running(&mut app, vec![first.clone(), other.clone()]);
    tx.send(batch(&first, jobs(250))).unwrap();
    let mut next = jobs(70);
    for job in &mut next {
        job.id.insert_str(0, "other-");
    }
    tx.send(batch(&other, next)).unwrap();
    tx.send(Event::Finished(false)).unwrap();
    for count in [100, 200, 300, 320] {
        app.receive()?;
        assert_eq!(app.w.entries.len(), count);
    }
    assert!(app.live.is_none());
    let tx = running(&mut app, vec![first.clone()]);
    tx.send(batch(&first, vec![])).unwrap();
    tx.send(Event::Finished(false)).unwrap();
    for count in [100, 200, 250] {
        app.receive()?;
        let w = app.db.load(app.id)?;
        let gone: Vec<_> = w
            .entries
            .values()
            .filter(|e| !e.missing_since.is_empty())
            .collect();
        assert_eq!(gone.len(), count);
        assert!(gone.iter().all(|e| e.board.as_ref() == Some(&first)));
    }
    assert!(app.live.is_none());
    Ok(())
}

#[test]
fn stop_a_waiting_source_and_repeat_only_it_from_history() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = app(dir.path())?;
    ctx.style_mut(|s| s.animation_time = 0.);
    app.local_url = "http://127.0.0.1:0".into();
    let active = Source::new("SearXNG", "");
    let waiting = Source::new("Demo", "");
    let next = Source::new("Demo", "local");
    let selection = vec![active.clone(), waiting.clone(), next.clone()];
    app.w.profile.sources.clone_from(&selection);
    let tx = running(&mut app, selection.clone());
    tx.send(Event::Progress(active.label())).unwrap();
    click(&mut app, &ctx, "Quelle abbrechen");
    click(&mut app, &ctx, "Demo abbrechen");
    let stop = &app.live.as_ref().unwrap().cancel;
    assert!(stop.stopped(&waiting) && !stop.stopped(&active) && !stop.stopped(&next));
    tx.send(Event::Batch(
        active.clone(),
        Err(anyhow!("Testfehler")),
        Duration::ZERO,
    ))
    .unwrap();
    // Even if its reply was already queued, this source must stay cancelled.
    tx.send(batch(&waiting, demo())).unwrap();
    tx.send(batch(&next, vec![demo().remove(0)])).unwrap();
    tx.send(Event::Finished(false)).unwrap();
    finish(&mut app)?;
    let run = &app.w.runs[0];
    assert_eq!(run.failed, [active, waiting.clone()]);
    assert_eq!(run.ok, [next]);
    assert_eq!(run.keys.len(), 1);
    app.page = Page::History;
    click(&mut app, &ctx, "Nur Demo wiederholen");
    finish(&mut app)?;
    let w = app.db.load(app.id)?;
    assert_eq!(w.runs.len(), 2);
    assert_eq!(w.runs[0].ok, [waiting]);
    assert!(w.runs[0].failed.is_empty());
    assert_eq!(w.runs[0].keys.len(), 3);
    assert_eq!(w.profile.sources, selection);
    Ok(())
}

#[test]
fn global_stop_after_download_keeps_only_the_processed_part() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, _) = app(dir.path())?;
    let board = Source::new("Lever", "acme");
    let tx = running(&mut app, vec![board.clone()]);
    tx.send(batch(&board, jobs(500))).unwrap();
    // A worker can already be finished while the UI still has pending results.
    tx.send(Event::Finished(false)).unwrap();
    app.receive()?;
    app.live.as_ref().unwrap().cancel.stop_all();
    finish(&mut app)?;
    let w = app.db.load(app.id)?;
    assert_eq!(w.entries.len(), 100);
    assert_eq!(w.runs[0].failed, [board]);
    assert!(w.runs[0].ok.is_empty());
    assert_eq!(w.runs[0].logs.last().unwrap(), "Suche abgebrochen");
    Ok(())
}
