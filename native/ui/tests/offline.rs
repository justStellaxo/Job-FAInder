//! Searches against loopback and local data, without any service credentials.

use super::*;
use std::path::Path;

const TALL: egui::Vec2 = egui::vec2(1280., 5000.);

fn local_app(dir: &Path) -> Result<(App, egui::Context)> {
    let db = Store::open(dir)?;
    db.create(&Profile {
        name: "Test".into(),
        query: "Rust".into(),
        sources: vec![Source::new("SearXNG", "")],
        ..Default::default()
    })?;
    let mut app = App::new(db, false)?;
    // No listener can be assigned TCP port zero.
    app.local_url = "http://127.0.0.1:0".into();
    let ctx = egui::Context::default();
    style(&ctx);
    Ok((app, ctx))
}

#[test]
fn empty_query_shows_a_message_without_starting_a_search() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = local_app(dir.path())?;
    app.w.profile.query = "   ".into();
    app.w.profile.region = "Berlin".into();
    shell::press_at(&mut app, &ctx, TALL, "Live suchen");
    assert_eq!(app.error, "Bitte Suchbegriff eintragen.");
    let out = shell::output(&mut app, &ctx, TALL, vec![]);
    assert!(
        out.shapes
            .iter()
            .any(|s| matches!(&s.shape, Shape::Text(t) if t.galley.text().contains(&app.error)))
    );
    assert_eq!(app.page, Page::Search);
    assert!(app.live.is_none() && app.run.is_none() && app.pending.is_none());
    assert!(app.db.load(app.id)?.runs.is_empty());
    Ok(())
}

#[test]
fn unavailable_web_search_keeps_the_feed_and_only_the_failed_source_is_retried() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = local_app(dir.path())?;
    let feeds = dir.path().join("feeds");
    // Reserve the cache writer's temporary name as a directory. Even a cache
    // miss cannot make an external request because the reservation must succeed first.
    std::fs::create_dir_all(feeds.join("arbeitnow.tmp"))?;
    let page = r#"{"data":[{"slug":"demo","title":"Rust Developer","company_name":"Beispiel GmbH","url":"https://example.invalid/demo"}]}"#;
    let cache = serde_json::json!({
        "fetched": chrono::Utc::now().timestamp(), "pages": [page], "error": null
    });
    std::fs::write(feeds.join("arbeitnow.json"), serde_json::to_vec(&cache)?)?;
    app.feeds = Some(feeds);
    let web = Source::new("SearXNG", "");
    let feed = Source::new("Arbeitnow", "");
    let selection = vec![web.clone(), feed.clone()];
    app.w.profile.sources = selection.clone();
    shell::press_at(&mut app, &ctx, TALL, "Live suchen");
    finish(&mut app)?;
    let w = app.db.load(app.id)?;
    assert_eq!(w.runs.len(), 1);
    let run = &w.runs[0];
    assert_eq!(run.failed, std::slice::from_ref(&web));
    assert_eq!(run.ok, [feed]);
    assert!(run.logs[0].contains("Keine Verbindung"), "{:?}", run.logs);
    assert!(run.logs[1].contains("Zwischenspeicher"));
    assert_eq!(run.keys.len(), 1);
    let key = &run.keys[0];
    assert_eq!(w.entries[key].job.title, "Rust Developer");

    // Restore only the local search. Repeat from history with an edited profile.
    app.local_url = crate::search::tests::fixture(200, r#"{"results":[]}"#);
    app.w.profile.query = "SQL".into();
    click(&mut app, &ctx, "Verlauf");
    shell::press_at(
        &mut app,
        &ctx,
        TALL,
        "Fehlende Quellen mit aktuellem Profil wiederholen",
    );
    finish(&mut app)?;
    assert_eq!(app.w.profile.sources, selection);
    let w = app.db.load(app.id)?;
    assert_eq!(w.profile.sources, selection);
    assert_eq!(w.runs.len(), 2);
    let retry = &w.runs[0];
    assert!(retry.query.starts_with("SQL"));
    assert_eq!(retry.ok, [web]);
    assert!(retry.failed.is_empty());
    assert_eq!(retry.logs.len(), 1);
    assert!(retry.keys.is_empty());
    assert_eq!(w.entries[key].job.title, "Rust Developer");
    Ok(())
}

#[test]
fn schedule_explains_that_the_app_and_profile_must_be_open() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = local_app(dir.path())?;
    click(&mut app, &ctx, "Einstellungen");
    let items = frame_of(TALL.y, &mut app, &ctx, vec![]);
    assert!(items.iter().any(|(s, _)| {
        s.contains("solange JobFINDER geöffnet und dieses Profil gewählt ist")
            && s.contains("höchstens eine Suche nachgeholt")
            && s.contains("nie automatisch beworben")
    }));
    Ok(())
}

#[test]
fn scheduled_search_neither_analyzes_nor_applies_even_with_one_form_reviewed() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = local_app(dir.path())?;
    app.w.profile.sources = vec![Source::new("Demo", "")];
    app.w.profile.contact = Contact {
        first: "Alex".into(),
        last: "Beispiel".into(),
        email: "alex@example.invalid".into(),
        phone: "1234567".into(),
        ..Default::default()
    };
    app.w.profile.cv = "Rust und SQL".into();
    app.w.profile.confirmed = cv::skills(&app.w.profile.cv);
    app.w.profile.cv_file = Some(app.db.add_file(
        app.id,
        "CV.pdf",
        &documents::pdf("CV", "Rust und SQL")?,
    )?);
    // Nonempty exposes the analysis controls, the space makes the key invalid
    // before any network call even if an analysis is started by mistake.
    app.token = "kein Schlüssel".into();
    let mut forms = Vec::new();
    for n in [123, 456] {
        let job = Job {
            id: format!("Greenhouse:example:{n}"),
            title: format!("Rust Labor {n}"),
            company: "Beispiel GmbH".into(),
            source: "Greenhouse".into(),
            url: format!("https://job-boards.greenhouse.io/example/jobs/{n}"),
            ..Default::default()
        };
        let key = app
            .w
            .add(job, Some(Source::new("Greenhouse", "example")))
            .unwrap();
        app.save(&key)?;
        forms.push(key);
    }
    app.page = Page::Results;
    app.select(Some(forms[0].clone()));
    app.include_cv = true;
    shell::press_at(
        &mut app,
        &ctx,
        TALL,
        "Stelle, Kontaktdaten und Datei geprüft",
    );
    let send = "Diese Bewerbung einmal absenden";
    let out = shell::output(&mut app, &ctx, TALL, vec![]);
    assert!(!shell::find(&out, send).unwrap().is_disabled());
    assert!(shell::find(&out, "Kostenpflichtige Analyse anfragen").is_some());

    app.w.profile.schedule = Schedule {
        hours: 6,
        last: 1,
        min_score: 0,
    };
    app.scheduled()?;
    assert_eq!(app.live.as_ref().unwrap().open, app.w.profile.sources);
    assert!(app.pending.is_none());
    finish(&mut app)?;
    shell::output(&mut app, &ctx, TALL, vec![]);
    // The label also survives a task that finished between two frames.
    assert!(app.pending.is_none() && app.task.label.is_empty());
    assert!(app.answer.is_empty() && app.error.is_empty());
    let w = app.db.load(app.id)?;
    assert_eq!(w.runs.len(), 1);
    assert!(w.runs[0].scheduled);
    assert_eq!(w.runs[0].ok, [Source::new("Demo", "")]);
    assert_eq!(w.runs[0].fresh.len(), 3);
    assert_eq!(w.entries.len(), 5);
    for e in w.entries.values() {
        assert_eq!(e.status, "Neu");
        assert!(e.applied_on.is_empty() && e.applied_job.is_none() && e.channel.is_empty());
        assert!(e.versions.is_empty() && e.mail_draft.is_none());
        assert!(e.analysis.is_empty() && e.interview.is_empty() && e.research.is_empty());
    }
    for key in &forms {
        assert!(!app.db.locked(&w.entries[key].job.url)?);
    }
    // A check mark for the first form must not release any other application.
    app.select(Some(forms[1].clone()));
    let out = shell::output(&mut app, &ctx, TALL, vec![]);
    assert!(shell::find(&out, send).unwrap().is_disabled());
    assert!(shell::find(&out, "Nur ausfüllen").unwrap().is_disabled());
    Ok(())
}

#[test]
fn a_disconnected_search_stops_progress_and_keeps_received_jobs() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = local_app(dir.path())?;
    let demo = Source::new("Demo", "");
    let web = Source::new("SearXNG", "");
    let tx = background::running(&mut app, vec![demo.clone(), web.clone()]);
    tx.send(Event::Batch(
        demo.clone(),
        Ok(Box::new(crate::model::demo().into())),
        Duration::ZERO,
    ))
    .unwrap();
    tx.send(Event::Progress(web.label())).unwrap();
    app.receive()?;
    assert!(app.live.is_some());
    drop(tx);
    let out = shell::output(&mut app, &ctx, TALL, vec![]);
    assert!(shell::find(&out, "Gesamte Suche abbrechen").is_none());
    assert!(app.live.is_none() && app.run.is_none());
    let saved = app.db.load(app.id)?;
    assert_eq!(saved.runs[0].keys.len(), 3);
    assert_eq!(saved.runs[0].ok, [demo]);
    assert_eq!(saved.runs[0].failed, [web]);
    assert!(
        saved.runs[0]
            .logs
            .iter()
            .any(|log| log.contains("abgebrochen"))
    );
    Ok(())
}

#[test]
fn a_history_retry_does_not_send_new_terms_to_a_removed_service_without_consent() -> Result<()> {
    for single in [true, false] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = local_app(dir.path())?;
        let web = Source::new("SearXNG", "");
        let demo = Source::new("Demo", "");
        app.w.profile.sources = vec![demo.clone()];
        app.w.profile.query = "Pflege".into();
        app.w.profile.region = "Bonn".into();
        let mut failed = vec![web.clone()];
        if single {
            failed.push(demo.clone());
        }
        app.w.runs.push(Run {
            query: "Büro · Berlin".into(),
            failed,
            ..Default::default()
        });
        app.open_page(Page::History);
        let retry = if single {
            "Nur SearXNG wiederholen"
        } else {
            "Fehlende Quellen mit aktuellem Profil wiederholen"
        };
        click(&mut app, &ctx, retry);
        assert!(app.live.is_none() && app.run.is_none() && app.db.load(app.id)?.runs.is_empty());
        let shown = frame(&mut app, &ctx, vec![]);
        for part in [
            "SearXNG",
            "Suchmaschinen",
            "Pflege",
            "Bonn",
            "nicht ausgewählt",
        ] {
            assert!(
                shown.iter().any(|(s, _)| s.contains(part)),
                "{part} · {shown:?}"
            );
        }
        click(&mut app, &ctx, "Nicht wiederholen");
        assert!(!app.busy() && app.db.load(app.id)?.runs.is_empty());
        // The confirmation belongs to just this visit to history.
        click(&mut app, &ctx, retry);
        app.open_page(Page::Settings);
        app.open_page(Page::History);
        assert!(
            !frame(&mut app, &ctx, vec![])
                .iter()
                .any(|(s, _)| s == "Einmalig wiederholen")
        );
        app.local_url = crate::search::tests::fixture(200, r#"{"results":[]}"#);
        click(&mut app, &ctx, retry);
        click(&mut app, &ctx, "Einmalig wiederholen");
        finish(&mut app)?;
        let saved = app.db.load(app.id)?;
        assert_eq!(saved.runs.len(), 1);
        assert_eq!(saved.runs[0].query, "Pflege · Bonn");
        assert_eq!(saved.runs[0].ok, [web]);
        assert_eq!(saved.profile.sources, [demo]);
    }
    Ok(())
}

#[test]
fn history_retry_shows_the_actual_recipients_and_rechecks_each_adzuna_country() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = local_app(dir.path())?;
    let web = Source::new("SearXNG", "");
    app.w.profile.sources = vec![web.clone(), Source::new("Adzuna", "de")];
    app.w.profile.region = "Wien, Bonn".into();
    app.w.runs.push(Run {
        query: "Andere Rolle · Ort".into(),
        failed: vec![web, Source::new("Adzuna", "at")],
        ..Default::default()
    });
    app.open_page(Page::History);
    let shown = frame(&mut app, &ctx, vec![]);
    for part in ["Suchmaschinen", "Zugangsdaten", "Wien", "Rust"] {
        assert!(
            shown.iter().any(|(s, _)| s.contains(part)),
            "{part} · {shown:?}"
        );
    }
    app.w.profile.region = "Halle, NRW; Bonn".into();
    let shown = frame(&mut app, &ctx, vec![]);
    let hint = shown
        .iter()
        .find(|(s, _)| s.contains("Zugangsdaten"))
        .unwrap();
    assert!(
        hint.0.contains("Halle, NRW") && !hint.0.contains("Bonn"),
        "{hint:?}"
    );
    click(&mut app, &ctx, "Nur Adzuna at wiederholen");
    let shown = frame(&mut app, &ctx, vec![]);
    assert!(
        shown
            .iter()
            .any(|(s, _)| s.contains("Adzuna at") && s.contains("nicht ausgewählt"))
    );
    assert!(!app.busy());
    app.w.profile.query = "Buchhaltung".into();
    let changed = frame(&mut app, &ctx, vec![]);
    assert!(!changed.iter().any(|(s, _)| s == "Einmalig wiederholen"));
    assert!(app.db.load(app.id)?.runs.is_empty());
    Ok(())
}

#[test]
fn live_search_requires_one_complete_role_and_the_actual_place() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = local_app(dir.path())?;
    // A profile created before this change. Check the first real live click,
    // a resumed schedule and both saved and unsaved matching jobs.
    app.w.profile.query = "Rust Developer, Datenanalyse".into();
    app.w.profile.region = "Berlin".into();
    app.w.profile.skills = "Excel".into();
    app.w.profile.sources = vec![Source::new("Arbeitnow", "")];
    let feeds = dir.path().join("feeds");
    std::fs::create_dir_all(feeds.join("arbeitnow.tmp"))?;
    let mut list = Vec::new();
    for (id, (title, city, text)) in [
        ("Rust Developer", "Berlin", "Teamarbeit"),
        ("Rust Berater", "Berlin", "Datenanalyse"),
        ("Lager", "Berlin", "Mit Excel"),
        ("Rust Developer", "Hamburg", "Remote"),
        ("Rust Developer", "", "Unbekannt"),
        ("Rust Berater", "Berlin", "Reisen"),
        ("Entwickler", "Berlin", "Wir arbeiten mit Rust"),
    ]
    .into_iter()
    .enumerate()
    {
        list.push(serde_json::json!({"slug":format!("job-{id}"),"title":title,"company_name":format!("Firma {id}"),"location":city,"description":text,"url":format!("https://example.org/job/{id}")}));
    }
    let page = serde_json::json!({"data":list}).to_string();
    let cache =
        serde_json::json!({"fetched":chrono::Utc::now().timestamp(), "pages":[page],"error":null});
    std::fs::write(feeds.join("arbeitnow.json"), serde_json::to_vec(&cache)?)?;
    app.feeds = Some(feeds);
    shell::press_at(&mut app, &ctx, TALL, "Live suchen");
    finish(&mut app)?;
    let saved = app.db.load(app.id)?;
    assert_eq!(saved.runs[0].keys.len(), 3);
    for id in [0, 1, 6] {
        assert!(
            saved.runs[0]
                .keys
                .iter()
                .any(|key| saved.entries[key].job.company == format!("Firma {id}"))
        );
    }
    assert_eq!(
        saved.runs[0]
            .excluded
            .iter()
            .map(|x| x.count)
            .sum::<usize>(),
        4
    );
    assert!(saved.profile.require_region);
    assert_eq!(saved.entries.len(), 3);
    app.start_search(saved.profile.sources.clone(), true)?;
    finish(&mut app)?;
    assert_eq!(app.w.runs[0].keys.len(), 3);
    assert!(app.w.runs[0].fresh.is_empty());
    assert_eq!(app.w.entries.len(), 3);
    Ok(())
}

#[test]
fn filler_words_cannot_trigger_a_broad_live_or_scheduled_fetch() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = local_app(dir.path())?;
    for text in ["(m/w/d)", "und, für", "; , "] {
        app.w.profile.query = text.into();
        shell::press_at(&mut app, &ctx, TALL, "Live suchen");
        assert_eq!(app.error, "Bitte Suchbegriff eintragen.");
        app.error.clear();
        app.w.profile.schedule.hours = 12;
        app.w.profile.schedule.last = 1;
        app.scheduled()?;
        assert_eq!(app.w.profile.schedule.last, 1);
        assert!(app.live.is_none() && app.run.is_none());
        app.w.profile.schedule.hours = 0;
    }
    Ok(())
}
