//! Repeated postings are one job in the list. No request goes to any provider.

use super::shell::{find, output, press_at};
use super::*;

const TALL: egui::Vec2 = egui::vec2(1180., 5000.);

fn job(source: &str) -> Job {
    Job {
        id: format!("{source}:test:10"),
        source: source.into(),
        title: if source == "Personio" {
            "Koch (m/w/d)"
        } else {
            "Koch"
        }
        .into(),
        company: "Beispielküche GmbH".into(),
        location: "Bonn".into(),
        description: "Wir suchen einen Koch".into(),
        url: format!("https://example.invalid/{source}/10"),
        ..Default::default()
    }
}

fn app(path: &std::path::Path) -> Result<(App, egui::Context)> {
    let mut app = App::new(Store::open(path)?, false)?;
    app.new_name = "Test".into();
    app.create()?;
    let ctx = egui::Context::default();
    style(&ctx);
    Ok((app, ctx))
}

fn run(app: &mut App, names: &[&str], scheduled: bool) -> Result<()> {
    let sources: Vec<_> = names
        .iter()
        .map(|name| Source::new(name, if *name == "Personio" { "test" } else { "" }))
        .collect();
    let tx = background::running(app, sources.clone());
    app.run.as_mut().unwrap().scheduled = scheduled;
    if scheduled {
        app.live.as_mut().unwrap().from = None;
    }
    for source in sources {
        let jobs = vec![job(&source.name)];
        tx.send(Event::Batch(
            source,
            Ok(Box::new(jobs.into())),
            Duration::ZERO,
        ))
        .unwrap();
    }
    tx.send(Event::Finished(false)).unwrap();
    finish(app)
}

fn shown(app: &mut App, ctx: &egui::Context) -> Vec<String> {
    frame_of(TALL.y, app, ctx, vec![]);
    frame_of(TALL.y, app, ctx, vec![])
        .into_iter()
        .map(|(s, _)| s)
        .collect()
}

#[test]
fn first_sighting_counts_a_group_once_across_sources_and_only_in_its_first_run() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = app(dir.path())?;
    run(&mut app, &["Arbeitnow", "Personio"], true)?;
    let own = job("Personio").key();
    assert_eq!(app.w.runs[0].keys.len(), 2);
    assert_eq!(app.w.runs[0].fresh, std::slice::from_ref(&own));
    assert!(app.status.contains("· 1 neu ·"));
    let items = shown(&mut app, &ctx);
    assert!(
        items
            .iter()
            .any(|s| s.starts_with("1 neue Stelle · geplante Suche")),
        "{items:?}"
    );
    press_at(&mut app, &ctx, TALL, "Neue Stellen ansehen");
    assert_eq!(app.page, Page::Results);
    assert!(app.filter.fresh);
    app.w.profile.criteria.source = "Arbeitnow".into();
    let items = shown(&mut app, &ctx);
    assert_eq!(items.iter().filter(|s| *s == "neu gefunden").count(), 1);
    app.w.profile.criteria.source.clear();
    run(&mut app, &["Personio", "Arbeitnow"], true)?;
    assert!(app.w.runs[0].fresh.is_empty() && app.status.contains("· 0 neu ·"));
    let saved = app.db.load(app.id)?;
    assert_eq!(saved.runs[1].fresh, [own]);
    assert!(saved.runs[0].fresh.is_empty());
    Ok(())
}

#[test]
fn a_new_source_never_announces_an_old_ignored_or_applied_job_as_fresh() -> Result<()> {
    for prior in ["Neu", "Ignoriert", "Beworben"] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = app(dir.path())?;
        run(&mut app, &["Arbeitnow"], false)?;
        let key = job("Arbeitnow").key();
        if prior != "Neu" {
            app.decide(&key, prior)?;
        }
        run(&mut app, &["Personio"], true)?;
        assert_eq!(app.w.runs[0].keys, [job("Personio").key()]);
        assert!(app.db.load(app.id)?.runs[0].fresh.is_empty(), "{prior}");
        assert!(app.status.contains("· 0 neu ·"));
        app.open_page(Page::History);
        app.open_page(Page::Results);
        let items = shown(&mut app, &ctx);
        assert!(
            !items
                .iter()
                .any(|s| s.starts_with("Neu seit dem letzten Lauf")
                    || s.contains("· geplante Suche")
                    || s == "neu gefunden")
        );
    }
    Ok(())
}

fn edit(app: &mut App, ctx: &egui::Context, label: &str, value: &str) {
    press_at(app, ctx, TALL, label);
    for pressed in [true, false] {
        let event = Input::Key {
            key: Key::A,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::COMMAND,
        };
        output(app, ctx, TALL, vec![event]);
    }
    output(app, ctx, TALL, vec![Input::Text(value.into())]);
}

#[test]
fn employer_link_is_first_and_every_source_can_be_opened_and_split() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = app(dir.path())?;
    let mut manual = job("Manuell");
    manual.url = "https://de.linkedin.com/jobs/view/123".into();
    let portal = manual.key();
    app.capture(manual, "Portal", false)?;
    app.select(None);
    run(
        &mut app,
        &["Arbeitnow", "Remotive", "Jobicy", "Personio", "Remote OK"],
        false,
    )?;
    let own = job("Personio").key();
    let group = app.w.group(&portal);
    assert_eq!(group.first(), Some(&own));
    assert_eq!(group.len(), 6);
    let list = shown(&mut app, &ctx);
    let links: Vec<_> = list
        .iter()
        .filter(|s| s.ends_with(" · Merkliste"))
        .collect();
    assert_eq!(links.len(), group.len(), "{list:?}");
    assert_eq!(links[0], "Personio · Merkliste");
    assert!(list.iter().any(|s| s == "Koch (m/w/d)"));
    press_at(&mut app, &ctx, TALL, "Manuell · Merkliste");
    assert_eq!(app.selected.as_ref(), Some(&portal));
    let detail = shown(&mut app, &ctx);
    assert_eq!(
        detail
            .iter()
            .filter(|s| *s == "Gehört nicht zusammen")
            .count(),
        5
    );
    for k in group.iter().filter(|k| **k != portal) {
        let label = format!(" · {} · Merkliste", app.w.entries[k].job.source);
        assert!(detail.iter().any(|s| s.ends_with(&label)), "{label}");
    }
    press_at(&mut app, &ctx, TALL, "Koch (m/w/d) · Personio · Merkliste");
    assert_eq!(app.selected, Some(own));
    Ok(())
}

#[test]
fn tracker_follows_the_group_after_a_new_board_restart_undo_and_split() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = app(dir.path())?;
    run(&mut app, &["Arbeitnow"], false)?;
    let feed = job("Arbeitnow").key();
    let own = job("Personio").key();
    app.select(Some(feed.clone()));
    edit(&mut app, &ctx, "Notizen", "Rückfrage");
    edit(&mut app, &ctx, "Nächste Aufgabe", "Anrufen");
    edit(&mut app, &ctx, "Wiedervorlage (", "2029-01-03");
    app.select(None);
    run(&mut app, &["Personio"], false)?;
    let items = shown(&mut app, &ctx);
    for label in [
        "Koch (m/w/d)",
        "Notiz: Rückfrage",
        "Nächste Aufgabe: Anrufen",
        "Wiedervorlage: 2029-01-03",
    ] {
        assert!(items.iter().any(|s| s == label), "{label} {items:?}");
    }
    press_at(&mut app, &ctx, TALL, "Koch (m/w/d)");
    assert_eq!(app.selected.as_ref(), Some(&own));
    let out = output(&mut app, &ctx, TALL, vec![]);
    assert_eq!(find(&out, "Notizen").unwrap().value(), Some("Rückfrage"));
    assert_eq!(
        find(&out, "Nächste Aufgabe").unwrap().value(),
        Some("Anrufen")
    );
    assert_eq!(
        find(&out, "Wiedervorlage (").unwrap().value(),
        Some("2029-01-03")
    );
    app.decide(&feed, "Merkliste")?;
    app.decide(&own, "Ignoriert")?;
    edit(&mut app, &ctx, "Notizen", "Vorläufig");
    assert_eq!(app.w.entries[&feed].notes, "Vorläufig");
    assert_eq!(app.w.entries[&app.w.status_key(&own)].status, "Ignoriert");
    app.undo()?;
    assert_eq!(app.selected.as_ref(), Some(&own));
    assert_eq!(app.w.entries[&feed].notes, "Rückfrage");
    assert_eq!(app.w.entries[&feed].status, "Merkliste");
    app.decide(&own, "Ignoriert")?;
    edit(&mut app, &ctx, "Nächste Aufgabe", "Mail schreiben");
    drop(app);
    let mut app = App::new(Store::open(dir.path())?, false)?;
    assert_eq!(app.w.tracker(&own), feed);
    assert_eq!(app.w.status_key(&own), feed);
    app.select(Some(own.clone()));
    let out = output(&mut app, &ctx, TALL, vec![]);
    assert_eq!(find(&out, "Status").unwrap().value(), Some("Ignoriert"));
    assert_eq!(
        find(&out, "Nächste Aufgabe").unwrap().value(),
        Some("Mail schreiben")
    );
    press_at(&mut app, &ctx, TALL, "Gehört nicht zusammen");
    let w = app.db.load(app.id)?;
    assert_eq!(w.group(&own), std::slice::from_ref(&own));
    assert_eq!(w.entries[&own].status, "Neu");
    assert!(w.entries[&own].notes.is_empty() && w.entries[&own].next_task.is_empty());
    assert_eq!(w.entries[&feed].status, "Ignoriert");
    assert_eq!(w.entries[&feed].notes, "Rückfrage");
    assert_eq!(w.entries[&feed].next_task, "Mail schreiben");
    Ok(())
}

#[test]
fn applying_through_another_source_creates_one_real_application_and_keeps_its_lock() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = app(dir.path())?;
    run(&mut app, &["Arbeitnow"], false)?;
    let feed = job("Arbeitnow").key();
    let own = job("Personio").key();
    app.select(Some(feed.clone()));
    edit(&mut app, &ctx, "Notizen", "Vor dem Versand");
    app.decide(&feed, "Merkliste")?;
    app.select(None);
    run(&mut app, &["Personio"], false)?;
    app.select(Some(own.clone()));
    app.decide(&own, "Beworben")?;
    assert!(app.undo.is_none());
    let saved = app.db.load(app.id)?;
    assert_eq!(saved.tracker(&own), feed);
    assert_eq!(saved.status_key(&feed), own);
    assert_eq!(
        saved.entries[&own].applied_job.as_ref().unwrap().url,
        job("Personio").url
    );
    assert!(saved.entries[&feed].applied_on.is_empty());
    assert!(saved.entries[&feed].applied_job.is_none());
    assert!(saved.entries[&feed].versions.is_empty());
    assert_eq!(
        saved
            .entries
            .values()
            .filter(|e| details::sent(&e.status))
            .count(),
        1
    );
    let date = saved.entries[&own].applied_on.clone();
    app.select(Some(feed.clone()));
    let detail = shown(&mut app, &ctx);
    assert!(
        detail
            .iter()
            .any(|s| s.starts_with("Bewerbung über Personio"))
    );
    assert!(
        detail
            .iter()
            .any(|s| s.contains("Für einen anderen Fundort dieser Stelle"))
    );
    app.decide(&feed, "Gespräch")?;
    assert_eq!(app.w.entries[&own].status, "Gespräch");
    app.undo()?;
    assert_eq!(app.w.entries[&own].status, "Beworben");
    assert_eq!(app.w.entries[&own].applied_on, date);
    assert_eq!(app.w.entries[&feed].notes, "Vor dem Versand");
    app.open_page(Page::Report);
    let items = shown(&mut app, &ctx);
    assert!(
        items.iter().any(|s| s.contains(&job("Personio").url)),
        "{items:?}"
    );
    assert!(!items.iter().any(|s| s.contains(&job("Arbeitnow").url)));
    // A real reservation remains only on its own source even after a manual correction.
    let entry = app.w.entries.get_mut(&own).unwrap();
    let address = entry.job.url.clone();
    app.db.reserve(app.id, &own, entry, &address)?;
    app.decide(&feed, "Beworben")?;
    app.decide(&feed, "Merkliste")?;
    assert!(app.undo.is_none());
    assert!(app.db.locked(&address)? && !app.db.locked(&job("Arbeitnow").url)?);
    let restored = app.db.load(app.id)?;
    assert!(restored.entries.values().all(|e| e.applied_on.is_empty()));
    assert_eq!(restored.entries[&feed].notes, "Vor dem Versand");
    Ok(())
}

fn follow_up_export(app: &mut App, key: &str) -> Result<String> {
    let task = &app.w.entries[&app.w.tracker(key)];
    let day = details::date(&task.follow_up).unwrap();
    Ok(app.follow_up_calendar(key, day)?.replace("\r\n ", ""))
}

fn calendar_uid(text: &str) -> &str {
    let mut ids = text.lines().filter_map(|s| s.strip_prefix("UID:"));
    let id = ids.next().unwrap();
    assert!(!id.is_empty() && ids.next().is_none());
    id
}

#[test]
fn follow_up_calendar_uses_the_shared_status_from_either_source() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = app(dir.path())?;
    let feed = job("Arbeitnow").key();
    let own = job("Personio").key();
    run(&mut app, &["Arbeitnow"], false)?;
    app.select(Some(feed.clone()));
    edit(&mut app, &ctx, "Nächste Aufgabe", "Anrufen");
    edit(&mut app, &ctx, "Wiedervorlage (", "2029-01-03");
    app.decide(&feed, "Merkliste")?;
    let before = follow_up_export(&mut app, &feed)?;
    assert!(before.contains("DESCRIPTION:Status: Merkliste\\n"));
    app.select(None);
    run(&mut app, &["Personio"], false)?;
    app.decide(&own, "Beworben")?;
    drop(app);
    let mut app = App::new(Store::open(dir.path())?, false)?;
    assert_eq!(app.w.entries[&feed].status, "Merkliste");
    assert_eq!(app.w.tracker(&own), feed);
    assert_eq!(app.w.status_key(&feed), own);
    for key in [&feed, &own] {
        let text = follow_up_export(&mut app, key)?;
        assert_eq!(calendar_uid(&text), calendar_uid(&before));
        assert!(text.contains("SUMMARY:Anrufen: "));
        assert!(text.contains("DTSTART;VALUE=DATE:20290103\r\n"));
        assert!(text.contains("DESCRIPTION:Status: Beworben\\n"));
        assert!(!text.contains("Merkliste"));
    }
    app.decide(&feed, "Gespräch")?;
    let updated = follow_up_export(&mut app, &own)?;
    assert_eq!(calendar_uid(&updated), calendar_uid(&before));
    assert!(updated.contains("DESCRIPTION:Status: Gespräch\\n"));
    Ok(())
}

#[test]
fn follow_up_uids_survive_restart_and_stay_separate_across_profiles() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, _) = app(dir.path())?;
    let key = job("Arbeitnow").key();
    let prepare = |app: &mut App, text: &str, date: &str| -> Result<()> {
        let e = app.w.entries.get_mut(&key).unwrap();
        assert_eq!(e.job.url, job("Arbeitnow").url);
        e.next_task = text.into();
        e.follow_up = date.into();
        app.save(&key)
    };
    let first = app.id;
    run(&mut app, &["Arbeitnow"], false)?;
    prepare(&mut app, "Anrufen", "2029-01-03")?;
    let north = follow_up_export(&mut app, &key)?;
    app.new_name = "Süd".into();
    app.create()?;
    let second = app.id;
    assert_ne!(first, second);
    run(&mut app, &["Arbeitnow"], false)?;
    prepare(&mut app, "Nachfragen", "2029-01-04")?;
    let south = follow_up_export(&mut app, &key)?;
    assert_ne!(calendar_uid(&north), calendar_uid(&south));
    drop(app);
    let mut app = App::new(Store::open(dir.path())?, false)?;
    assert_eq!(app.id, second);
    prepare(&mut app, "Anrufen", "2029-01-03")?;
    let updated = follow_up_export(&mut app, &key)?;
    assert!(updated.contains("DTSTART;VALUE=DATE:20290103\r\n"));
    assert!(updated.contains("SUMMARY:Anrufen: "));
    assert_eq!(calendar_uid(&updated), calendar_uid(&south));
    app.switch(first)?;
    assert_eq!(
        calendar_uid(&follow_up_export(&mut app, &key)?),
        calendar_uid(&north)
    );
    // Recreating a profile with the same name can reuse its local database ID.
    app.switch(second)?;
    app.delete_profile()?;
    finish(&mut app)?;
    app.new_name = "Süd".into();
    app.create()?;
    run(&mut app, &["Arbeitnow"], false)?;
    prepare(&mut app, "Anrufen", "2029-01-03")?;
    let replacement = follow_up_export(&mut app, &key)?;
    assert_ne!(calendar_uid(&replacement), calendar_uid(&north));
    assert_ne!(calendar_uid(&replacement), calendar_uid(&south));
    Ok(())
}

#[test]
fn follow_up_export_waits_for_a_durable_uid() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, _) = app(dir.path())?;
    run(&mut app, &["Arbeitnow"], false)?;
    let key = job("Arbeitnow").key();
    app.w.entries.get_mut(&key).unwrap().follow_up = "2029-01-03".into();
    app.save(&key)?;
    let db = rusqlite::Connection::open(dir.path().join("workspace.sqlite3"))?;
    db.execute_batch(
        "CREATE TRIGGER full BEFORE INSERT ON entries BEGIN SELECT RAISE(ABORT,'voll'); END;",
    )?;
    for _ in 0..2 {
        assert!(follow_up_export(&mut app, &key).is_err());
        assert!(app.unsaved.contains(&key));
        assert!(app.db.load(app.id)?.entries[&key].follow_up_uid.is_none());
    }
    db.execute_batch("DROP TRIGGER full;")?;
    let text = follow_up_export(&mut app, &key)?;
    assert!(!app.unsaved.contains(&key));
    let id = app.db.load(app.id)?.entries[&key].follow_up_uid.unwrap();
    assert_eq!(calendar_uid(&text), format!("{id:016x}@jobfinder"));
    Ok(())
}

#[test]
fn two_already_sent_applications_keep_their_own_records_when_split() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = app(dir.path())?;
    run(&mut app, &["Arbeitnow", "Personio"], false)?;
    let own = job("Personio").key();
    let feed = job("Arbeitnow").key();
    for (key, date) in [(&own, "2024-01-03"), (&feed, "2024-01-04")] {
        let entry = app.w.entries.get_mut(key).unwrap();
        details::set_status(entry, "Beworben");
        entry.applied_on = date.into();
        entry.notes = format!("Notiz {date}");
        details::keep_text(entry, "Lokale Fassung", date.into());
        app.save(key)?;
    }
    app.select(Some(feed.clone()));
    app.decide(&feed, "Gespräch")?;
    assert_eq!(app.w.entries[&own].status, "Beworben");
    assert_eq!(app.w.entries[&feed].status, "Gespräch");
    app.decide(&own, "Absage")?;
    assert_eq!(app.w.entries[&feed].status, "Gespräch");
    app.undo()?;
    assert_eq!(app.w.entries[&own].status, "Beworben");
    app.select(Some(feed.clone()));
    press_at(&mut app, &ctx, TALL, "Gehört nicht zusammen");
    let saved = app.db.load(app.id)?;
    assert_eq!(saved.group(&feed).len(), 1);
    for (key, date, stage) in [
        (&own, "2024-01-03", "Beworben"),
        (&feed, "2024-01-04", "Gespräch"),
    ] {
        let entry = &saved.entries[key];
        assert_eq!(entry.status, stage);
        assert_eq!(entry.applied_on, date);
        assert_eq!(entry.notes, format!("Notiz {date}"));
        assert_eq!(entry.versions.len(), 1);
        assert_eq!(entry.versions[0].text, date);
        assert_eq!(entry.applied_job.as_ref(), Some(&entry.job));
    }
    Ok(())
}

#[test]
fn the_same_vacancy_is_counted_once_in_the_summary_and_history() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = app(dir.path())?;
    run(&mut app, &["Arbeitnow", "Personio"], false)?;
    assert_eq!(
        app.w.runs[0].keys.len(),
        2,
        "Beide Quellen bleiben gespeichert"
    );
    assert!(
        app.status.starts_with("1 Treffer · 1 neu"),
        "{}",
        app.status
    );
    app.open_page(Page::History);
    assert!(
        shown(&mut app, &ctx)
            .iter()
            .any(|label| label.starts_with("1 Treffer · 1 neu"))
    );
    press_at(&mut app, &ctx, TALL, "Treffer anzeigen");
    assert!(shown(&mut app, &ctx).contains(&"1 Stelle".to_owned()));
    Ok(())
}

#[test]
fn a_new_group_can_meet_the_notice_threshold_at_a_secondary_source() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = app(dir.path())?;
    run(&mut app, &["Arbeitnow", "Personio"], true)?;
    app.w.profile.schedule.min_score = 70;
    app.update_scores()?;
    app.w.entries.get_mut(&job("Personio").key()).unwrap().score = 20;
    app.w
        .entries
        .get_mut(&job("Arbeitnow").key())
        .unwrap()
        .score = 90;
    assert_eq!(app.w.runs[0].fresh, [job("Personio").key()]);
    let mut schedule = schedule::State::default();
    assert!(schedule.finished(&app.w.runs[0], &app.w).notify);
    app.schedule = schedule;
    assert!(
        shown(&mut app, &ctx)
            .iter()
            .any(|s| s.starts_with("1 neue Stelle ab 70 %"))
    );
    press_at(&mut app, &ctx, TALL, "Neue Stellen ansehen");
    let list = shown(&mut app, &ctx);
    assert!(
        list.contains(&"1 Stelle".into()) && list.contains(&"Passung zum Profil: 90 %".into()),
        "{list:?}"
    );
    Ok(())
}

#[test]
fn notice_and_older_run_restore_the_original_results_filter_without_hiding_new_jobs() -> Result<()>
{
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = app(dir.path())?;
    app.w.profile.schedule.min_score = 0;
    run(&mut app, &["Arbeitnow"], true)?;
    run(&mut app, &["Arbeitnow"], true)?;
    assert!(!app.w.runs[1].fresh.is_empty() && app.w.runs[0].fresh.is_empty());
    let p = &mut app.w.profile;
    p.result_text = "Beratung".into();
    p.result_stage = "In Arbeit".into();
    p.region = "Berlin".into();
    p.radius = 10;
    p.criteria.source = "Personio".into();
    app.persist_profile()?;
    press_at(&mut app, &ctx, TALL, "Neue Stellen ansehen");
    let list = shown(&mut app, &ctx);
    assert!(list.contains(&"1 Stelle".into()), "{list:?}");
    assert!(list.contains(&"neu gefunden".into()));
    assert_eq!(app.filter.run, Some(1));
    press_at(&mut app, &ctx, TALL, "Weitere Filter");
    press_at(&mut app, &ctx, TALL, "Remote oder hybrid");
    let saved = app.db.load(app.id)?.profile;
    assert_eq!(saved.criteria.source, "Personio");
    assert!(!saved.criteria.remote);
    assert_eq!(saved.result_text, "Beratung");
    assert_eq!(saved.result_stage, "In Arbeit");
    assert_eq!(saved.radius, 10);
    press_at(&mut app, &ctx, TALL, "Alle Läufe");
    let list = shown(&mut app, &ctx);
    for marker in [
        "Text: Beratung ×",
        "Status: In Arbeit ×",
        "Umkreis: 10 km ×",
        "Quelle: Personio ×",
    ] {
        assert!(list.contains(&marker.to_string()), "{marker} · {list:?}");
    }
    Ok(())
}

#[test]
fn editing_one_of_two_actual_applications_never_replaces_the_other_task() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = app(dir.path())?;
    run(&mut app, &["Arbeitnow", "Personio"], false)?;
    let own = job("Personio").key();
    let feed = job("Arbeitnow").key();
    for (key, status, date, label) in [
        (&own, "Gespräch", "2020-03-04", "Termin anfragen"),
        (&feed, "Versand prüfen", "2020-03-05", "Eingang klären"),
    ] {
        let e = app.w.entries.get_mut(key).unwrap();
        details::set_status(e, status);
        e.follow_up = date.into();
        e.notes = format!("Notiz {label}");
        e.next_task = label.to_owned();
        app.save(key)?;
    }
    assert_eq!(app.w.group(&own).len(), 2);
    for (key, label) in [(&feed, "Eingang klären"), (&own, "Termin anfragen")] {
        app.select(Some(key.clone()));
        let out = output(&mut app, &ctx, TALL, vec![]);
        assert_eq!(find(&out, "Nächste Aufgabe").unwrap().value(), Some(label));
        let words = shown(&mut app, &ctx);
        assert!(words.iter().any(|s| s.contains("getrennte Bewerbungen")));
        assert!(
            !words
                .iter()
                .any(|s| s.contains("gilt die neue Wiedervorlage für alle"))
        );
    }
    app.select(Some(own.clone()));
    edit(&mut app, &ctx, "Notizen", "Neuer Kontakt");
    edit(&mut app, &ctx, "Wiedervorlage (", "2020-04-04");
    app.finish_typing();
    let stored = app.db.load(app.id)?;
    assert_eq!(stored.entries[&own].notes, "Neuer Kontakt");
    assert_eq!(stored.entries[&feed].notes, "Notiz Eingang klären");
    assert!(stored.follow_up_visible(&own));
    assert!(stored.follow_up_visible(&feed));
    let dates = stored
        .reminder_entries()
        .map(|r| r.follow_up)
        .collect::<Vec<_>>();
    assert_eq!(dates.len(), 2);
    assert!(dates.contains(&"2020-03-05") && dates.contains(&"2020-04-04"));
    Ok(())
}

#[test]
fn applications_list_keeps_each_submission_accessible_and_filters_its_own_status() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = app(dir.path())?;
    ctx.style_mut(|s| s.animation_time = 0.);
    run(&mut app, &["Arbeitnow", "Personio"], false)?;
    let own = job("Personio").key();
    let feed = job("Arbeitnow").key();
    for (key, status, date, label) in [
        (&own, "Gespräch", "2026-03-04", "Termin anfragen"),
        (&feed, "Versand prüfen", "", "Eingang klären"),
    ] {
        let e = app.w.entries.get_mut(key).unwrap();
        details::set_status(e, status);
        e.applied_on = date.into();
        e.notes = format!("Notiz {label}");
        e.next_task = label.to_owned();
        app.save(key)?;
    }
    drop(app);
    let mut app = App::new(Store::open(dir.path())?, false)?;
    assert_eq!(app.w.group(&own).len(), 2);
    app.open_page(Page::Applications);
    let rows = shown(&mut app, &ctx);
    for marker in [
        "2 Einträge für 1 Stelle",
        "Koch",
        "Koch (m/w/d)",
        "Gespräch",
        "Versand prüfen",
        "Beworben am 04.03.2026",
        "Nächste Aufgabe: Termin anfragen",
        "Nächste Aufgabe: Eingang klären",
    ] {
        assert_eq!(
            rows.iter().filter(|s| *s == marker).count(),
            1,
            "{marker}: {rows:?}"
        );
    }
    assert!(rows.iter().all(|s| !s.contains("hier einmal gezählt")));
    for (status, shown_key, title, other) in [
        ("Versand prüfen", &feed, "Koch", "Koch (m/w/d)"),
        ("Gespräch", &own, "Koch (m/w/d)", "Koch"),
    ] {
        press_at(&mut app, &ctx, TALL, "Statusfilter");
        press_at(&mut app, &ctx, TALL, status);
        let rows = shown(&mut app, &ctx);
        assert!(
            rows.iter().any(|s| s == title) && !rows.iter().any(|s| s == other),
            "{rows:?}"
        );
        press_at(&mut app, &ctx, TALL, title);
        assert_eq!(app.selected.as_ref(), Some(shown_key));
        press_at(&mut app, &ctx, TALL, "← Zur Liste");
        assert_eq!(app.filter.stage, status);
    }
    app.open_page(Page::Results);
    let rows = shown(&mut app, &ctx);
    assert_eq!(
        rows.iter()
            .filter(|s| s.contains("hier einmal gezählt"))
            .count(),
        1
    );
    Ok(())
}

#[test]
fn a_status_correction_cannot_follow_a_feed_to_a_different_application() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = app(dir.path())?;
    ctx.style_mut(|s| s.animation_time = 0.);
    run(&mut app, &["Arbeitnow", "Personio"], false)?;
    let first = job("Personio").key();
    let mut second = job("Remotive");
    second.company = "Andere Küche GmbH".into();
    let other = app.w.add(second.clone(), None).unwrap();
    app.decide(&first, "Beworben")?;
    app.decide(&other, "Beworben")?;
    let mut feed = job("Arbeitnow");
    let opened = feed.key();
    app.select(Some(opened.clone()));
    assert_eq!(app.w.status_key(&opened), first);
    press_at(&mut app, &ctx, TALL, "Status");
    press_at(&mut app, &ctx, TALL, "Merkliste");
    assert!(app.correction.is_some());

    let source = Source::new("Arbeitnow", "");
    let tx = background::running(&mut app, vec![source.clone()]);
    feed.company = second.company;
    tx.send(Event::Batch(
        source,
        Ok(Box::new(vec![feed].into())),
        Duration::ZERO,
    ))
    .unwrap();
    tx.send(Event::Finished(false)).unwrap();
    finish(&mut app)?;
    assert_eq!(app.selected.as_ref(), Some(&opened));
    assert_eq!(app.w.status_key(&opened), other);
    let out = output(&mut app, &ctx, TALL, vec![]);
    if find(&out, "Status korrigieren").is_some() {
        press_at(&mut app, &ctx, TALL, "Status korrigieren");
    }
    let saved = app.db.load(app.id)?;
    for key in [&first, &other] {
        assert_eq!(saved.entries[key].status, "Beworben");
        assert!(!saved.entries[key].applied_on.is_empty());
    }
    assert!(app.correction.is_none());
    assert!(find(&out, "Status korrigieren").is_none());
    Ok(())
}
#[test]
fn a_draft_at_a_second_source_stays_editable_without_a_second_submission() -> Result<()> {
    for stage in ["Beworben", "Versand prüfen"] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = app(dir.path())?;
        ctx.style_mut(|s| s.animation_time = 0.);
        run(&mut app, &["Arbeitnow", "Personio"], false)?;
        let own = job("Personio").key();
        let feed = job("Arbeitnow").key();
        app.select(Some(feed.clone()));
        edit(&mut app, &ctx, "Eigener Entwurf", "Meine Fassung");
        app.select(Some(own.clone()));
        app.w.entries.get_mut(&own).unwrap().letter = "Versandfassung".into();
        app.decide(&own, stage)?;
        drop(app);
        let mut app = App::new(Store::open(dir.path())?, false)?;
        app.open_page(Page::Applications);
        let rows = shown(&mut app, &ctx);
        assert!(rows.contains(&"2 Einträge für 1 Stelle".into()), "{rows:?}");
        assert!(!rows.iter().any(|s| s == "Bewerbungsdatum prüfen"));
        press_at(&mut app, &ctx, TALL, "Statusfilter");
        press_at(&mut app, &ctx, TALL, "Entwurf");
        let rows = shown(&mut app, &ctx);
        assert!(rows.contains(&"Koch".into()) && !rows.contains(&"Koch (m/w/d)".into()));
        press_at(&mut app, &ctx, TALL, "Koch");
        assert_eq!(app.selected.as_ref(), Some(&feed));
        assert_eq!(app.w.status_key(&feed), own);
        let out = output(&mut app, &ctx, TALL, vec![]);
        assert_eq!(
            find(&out, "Eigener Entwurf").unwrap().value(),
            Some("Meine Fassung")
        );
        assert!(find(&out, "Bewerbung vorbereiten").is_none());
        assert!(
            shown(&mut app, &ctx)
                .iter()
                .any(|s| s.contains("Für einen anderen Fundort"))
        );
        edit(&mut app, &ctx, "Eigener Entwurf", "Überarbeitete Fassung");
        press_at(&mut app, &ctx, TALL, "← Zur Liste");
        press_at(&mut app, &ctx, TALL, "Statusfilter");
        press_at(&mut app, &ctx, TALL, stage);
        let rows = shown(&mut app, &ctx);
        assert!(!rows.contains(&"Koch".into()) && rows.contains(&"Koch (m/w/d)".into()));
        let saved = app.db.load(app.id)?;
        assert_eq!(saved.entries[&own].status, stage);
        assert_eq!(saved.entries[&own].letter, "Versandfassung");
        assert_eq!(saved.entries[&feed].draft, "Überarbeitete Fassung");
        assert_eq!(saved.entries[&feed].status, "Neu");
        assert!(saved.entries[&feed].applied_job.is_none());
        let csv = saved.application_csv(&Default::default());
        assert_eq!(csv.lines().count(), 2);
        assert!(csv.contains(&job("Personio").url) && !csv.contains(&job("Arbeitnow").url));
        app.open_page(Page::Report);
        let report = shown(&mut app, &ctx).join(" ");
        assert_eq!(report.contains(&job("Personio").url), stage == "Beworben");
        assert!(!report.contains(&job("Arbeitnow").url));
    }
    Ok(())
}

#[test]
fn appointments_and_follow_ups_remain_accessible_before_the_reminder_window() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = app(dir.path())?;
    ctx.style_mut(|s| s.animation_time = 0.);
    run(&mut app, &["Arbeitnow", "Personio"], false)?;
    let own = job("Personio").key();
    let feed = job("Arbeitnow").key();
    let day = chrono::Local::now().date_naive() + chrono::Days::new(14);
    app.select(Some(feed.clone()));
    press_at(&mut app, &ctx, TALL, "Kontakte und Termine");
    press_at(&mut app, &ctx, TALL, "Termin hinzufügen");
    edit(&mut app, &ctx, "Termin (", &format!("{day} 10:30"));
    edit(&mut app, &ctx, "Anlass", "Rückfrage");
    let mut other = job("Jobicy");
    other.title = "Buchhaltung".into();
    let key = app.w.add(other, None).unwrap();
    app.select(Some(key.clone()));
    edit(&mut app, &ctx, "Wiedervorlage (", &day.to_string());
    drop(app);
    let mut app = App::new(Store::open(dir.path())?, false)?;
    for submitted in [false, true] {
        if submitted {
            app.decide(&own, "Beworben")?;
            app.switch(app.id)?;
        }
        app.open_page(Page::Applications);
        let rows = shown(&mut app, &ctx);
        let day = day.format("%d.%m.%Y");
        assert!(
            rows.contains(&format!("Nächster Termin: {day} 10:30 · Rückfrage")),
            "{rows:?}"
        );
        assert!(rows.contains(&format!("Wiedervorlage: {day}")));
        press_at(&mut app, &ctx, TALL, "Koch");
        assert_eq!(app.selected.as_ref(), Some(&feed));
        assert_eq!(app.w.entries[&feed].status, "Neu");
        press_at(&mut app, &ctx, TALL, "← Zur Liste");
        press_at(&mut app, &ctx, TALL, "Buchhaltung");
        assert_eq!(app.selected.as_ref(), Some(&key));
        assert_eq!(app.w.entries[&key].status, "Neu");
    }
    Ok(())
}

#[test]
fn a_third_source_keeps_its_own_task_beside_two_submissions() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = app(dir.path())?;
    run(&mut app, &["Personio", "Arbeitnow", "Jobicy"], false)?;
    let own = job("Personio").key();
    let feed = job("Arbeitnow").key();
    let third = job("Jobicy").key();
    for (key, status) in [(&own, "Gespräch"), (&feed, "Absage")] {
        let e = app.w.entries.get_mut(key).unwrap();
        details::set_status(e, status);
        e.next_task = format!("Aufgabe {status}");
        e.applied_on = "2026-03-04".into();
        app.save(key)?;
    }
    let today = chrono::Local::now().date_naive();
    let e = app.w.entries.get_mut(&third).unwrap();
    e.next_task = "Unterlagen abholen".into();
    e.follow_up = today.to_string();
    e.appointments.push(Appointment {
        title: "Rückruf".into(),
        time: format!("{today} 12:00"),
        ..Default::default()
    });
    app.save(&third)?;
    drop(app);
    let mut app = App::new(Store::open(dir.path())?, false)?;
    assert_eq!(app.w.group(&third).len(), 3);
    press_at(
        &mut app,
        &ctx,
        TALL,
        &format!("{today} · Unterlagen abholen"),
    );
    assert_eq!(app.selected.as_ref(), Some(&third));
    let out = output(&mut app, &ctx, TALL, vec![]);
    assert_eq!(
        find(&out, "Nächste Aufgabe").unwrap().value(),
        Some("Unterlagen abholen")
    );
    assert!(find(&out, "Beworben am (").is_none());
    assert!(find(&out, "Status").is_none_or(|node| node.label() != Some("Status")));
    assert!(find(&out, "Bewerbung vorbereiten").is_none());
    edit(&mut app, &ctx, "Nächste Aufgabe", "Kopie abholen");
    edit(&mut app, &ctx, "Wiedervorlage (", "2030-02-01");
    press_at(&mut app, &ctx, TALL, "← Zur Liste");
    let rows = shown(&mut app, &ctx);
    assert!(rows.contains(&"3 Einträge für 1 Stelle".into()));
    assert!(rows.contains(&"Nächste Aufgabe: Kopie abholen".into()));
    let saved = app.db.load(app.id)?;
    assert_eq!(saved.entries[&third].next_task, "Kopie abholen");
    assert_eq!(saved.entries[&third].follow_up, "2030-02-01");
    let calendar = follow_up_export(&mut app, &third)?;
    assert!(calendar.contains("DESCRIPTION:Status: Neu"));
    for key in [&own, &feed] {
        let e = &saved.entries[key];
        assert_eq!(e.next_task, format!("Aufgabe {}", e.status));
        assert!(e.follow_up.is_empty());
    }
    assert_eq!(
        saved.application_csv(&Default::default()).lines().count(),
        3
    );
    app.open_page(Page::Search);
    let rows = shown(&mut app, &ctx);
    assert!(
        rows.iter()
            .any(|s| s.starts_with(&format!("{today} 12:00 · Rückruf")))
    );
    Ok(())
}

#[test]
fn result_status_filters_open_the_matching_submission_of_a_group() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = app(dir.path())?;
    ctx.style_mut(|s| s.animation_time = 0.);
    run(&mut app, &["Arbeitnow", "Personio"], false)?;
    let own = job("Personio").key();
    let feed = job("Arbeitnow").key();
    for (key, status) in [(&own, "Gespräch"), (&feed, "Absage")] {
        let e = app.w.entries.get_mut(key).unwrap();
        details::set_status(e, status);
        app.save(key)?;
    }
    let rows = shown(&mut app, &ctx);
    assert!(rows.contains(&"Gespräch".into()) && !rows.contains(&"Absage".into()));
    for (status, title, key) in [
        ("Gespräch", "Koch (m/w/d)", &own),
        ("Absage", "Koch", &feed),
    ] {
        press_at(&mut app, &ctx, TALL, "Statusfilter");
        press_at(&mut app, &ctx, TALL, status);
        assert!(shown(&mut app, &ctx).contains(&title.to_owned()));
        press_at(&mut app, &ctx, TALL, title);
        assert_eq!(app.selected.as_ref(), Some(key));
        let out = output(&mut app, &ctx, TALL, vec![]);
        assert_eq!(find(&out, "Status").unwrap().value(), Some(status));
        press_at(&mut app, &ctx, TALL, "← Zur Liste");
    }
    Ok(())
}

#[test]
fn regrouping_an_open_posting_never_writes_undo_history_to_another_tracker() -> Result<()> {
    for label in ["Nächste Aufgabe", "Bewerbungsweg"] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = app(dir.path())?;
        run(&mut app, &["Arbeitnow", "Personio"], false)?;
        let first = job("Personio").key();
        let mut second = job("Remotive");
        second.company = "Zweiter Betrieb".into();
        let other = app.w.add(second.clone(), None).unwrap();
        for (key, note) in [(&first, "Quelle A"), (&other, "Quelle B")] {
            app.decide(key, "Beworben")?;
            let entry = app.w.entries.get_mut(key).unwrap();
            entry.next_task = note.into();
            entry.channel = note.into();
            app.save(key)?;
        }
        let mut feed = job("Arbeitnow");
        let opened = feed.key();
        app.select(Some(opened.clone()));
        assert_eq!(app.w.tracker(&opened), first);
        press_at(&mut app, &ctx, TALL, label);
        assert!(typing(&ctx));
        let source = Source::new("Arbeitnow", "");
        let tx = background::running(&mut app, vec![source.clone()]);
        feed.company = second.company;
        tx.send(Event::Batch(
            source,
            Ok(Box::new(vec![feed].into())),
            Duration::ZERO,
        ))
        .unwrap();
        tx.send(Event::Finished(false)).unwrap();
        finish(&mut app)?;
        assert_eq!(app.w.tracker(&opened), other);
        assert_eq!(app.w.status_key(&opened), other);
        press_at(&mut app, &ctx, TALL, label);
        assert!(typing(&ctx));
        output(
            &mut app,
            &ctx,
            TALL,
            vec![Input::Key {
                key: Key::Z,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::COMMAND,
            }],
        );
        let saved = app.db.load(app.id)?;
        assert_eq!(saved.entries[&other].next_task, "Quelle B");
        assert_eq!(saved.entries[&other].channel, "Quelle B");
    }
    Ok(())
}

mod other_draft;
mod refresh;
mod related;
