use super::*;

const URL: &str = "https://example.org/stelle";
const SAVE: &str = "Auf die Merkliste setzen";
const TAKE: &str = "Diese Stelle auf die Merkliste setzen";
const SAME: &str = "Dieselbe Stelle ergänzen";
const OTHER: &str = "Als weitere Stelle speichern";
const CANCEL: &str = "Zurück zur Eingabe";
const CHECK: &str = "Gleicher Link, andere Angaben";

fn hint(app: &mut App, stage: &str) -> Result<String> {
    let mut job = preview_job("Service", URL);
    job.id = "Karriere.NRW:latest:8".into();
    job.source = "Karriere.NRW".into();
    job.location = "Bonn".into();
    job.description = "Kurzer Hinweis".into();
    job.details.salary = "58000 EUR".into();
    let key = app
        .w
        .add(job, Some(Source::new("Karriere.NRW", "")))
        .unwrap();
    if stage != "Neu" {
        app.decide(&key, stage)?;
        let e = app.w.entries.get_mut(&key).unwrap();
        e.draft = "Alte Fassung".into();
        e.notes = "Im März nachfragen".into();
    }
    app.save(&key)?;
    Ok(key)
}

fn full() -> Job {
    let mut job = preview_job("Service (m/w/d)", &format!("{URL}?utm_source=test"));
    job.company = "Beispiel".into();
    job.location = "Bonn".into();
    job.description = "Sie arbeiten bei uns in der Kundenbetreuung.".into();
    job
}

#[test]
fn old_drafts_stay_with_the_original_posting_when_a_link_is_reused() -> Result<()> {
    for changed in ["Stelle", "Firma", "Ort"] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = start(dir.path())?;
        let key = hint(&mut app, "In Arbeit")?;
        let mut job = full();
        match changed {
            "Stelle" => job.title = "Koch".into(),
            "Firma" => job.company = "Klinik".into(),
            _ => job.location = "Berlin".into(),
        }
        app.manual = job.clone();
        app.finder.origin = "Hinweis".into();
        click(&mut app, &ctx, ALL[3]);
        click(&mut app, &ctx, SAVE);
        assert!(app.w.entries[&key].job.excerpt());
        assert_eq!(app.db.load(app.id)?.entries[&key].job.title, "Service");
        assert_eq!(app.manual, job);
        assert!(sees(&mut app, &ctx, CHECK));
        assert!(sees(&mut app, &ctx, "In Arbeit"));
        assert!(sees(&mut app, &ctx, "Beispiel GmbH"));
        click(&mut app, &ctx, OTHER);
        let added = app.selected.clone().unwrap();
        assert_ne!(added, key);
        let id = app.id;
        drop(app);
        let w = Store::open(dir.path())?.load(id)?;
        assert_eq!(w.entries.len(), 2);
        let before = &w.entries[&key];
        assert_eq!(before.status, "In Arbeit");
        assert!(before.job.excerpt());
        assert_eq!(before.draft, "Alte Fassung");
        assert_eq!(before.notes, "Im März nachfragen");
        let new = &w.entries[&added];
        assert!(new.draft.is_empty() && new.notes.is_empty());
        assert!(new.job.details.salary.is_empty());
        assert_eq!(new.job.url, job.url);
        assert_eq!(new.job.company, job.company);
        assert_eq!(new.job.title, job.title);
        assert_eq!(new.job.location, job.location);
        assert_eq!(new.job.source, "Manuell");
        assert_eq!(new.status, "Merkliste");
        assert_eq!(new.origin, "Hinweis");
        assert!(new.job.page_item() && new.job.page_reference().is_none());
        assert_eq!(w.group(&added).len(), 1);
    }
    Ok(())
}

#[test]
fn only_the_reviewed_preview_can_complete_a_different_hint_after_consent() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = start(dir.path())?;
    let key = hint(&mut app, "Beworben")?;
    let mut job = full();
    job.title = "Kundenservice".into();
    job.source = "Manuell".into();
    app.manual.url = job.url.clone();
    app.show_postings(Ok(vec![job.clone()]))?;
    click(&mut app, &ctx, ALL[3]);
    click(&mut app, &ctx, TAKE);
    assert_eq!(app.finder.found, [job]);
    assert!(sees(&mut app, &ctx, CHECK));
    click(&mut app, &ctx, CANCEL);
    assert!(!sees(&mut app, &ctx, SAME));
    assert_eq!(app.finder.found.len(), 1);
    click(&mut app, &ctx, TAKE);
    app.finder.found[0].title = "Servicemitarbeiter".into();
    assert!(!sees(&mut app, &ctx, SAME));
    click(&mut app, &ctx, TAKE);
    assert!(sees(&mut app, &ctx, SAME));
    app.w.entries.get_mut(&key).unwrap().job.company = "Neuer Name".into();
    assert!(!sees(&mut app, &ctx, SAME));
    click(&mut app, &ctx, TAKE);
    assert!(sees(&mut app, &ctx, CHECK));
    click(&mut app, &ctx, SAME);
    assert!(app.finder.found.is_empty());
    assert_eq!(app.selected.as_ref(), Some(&key));
    let w = app.db.load(app.id)?;
    assert_eq!(w.entries.len(), 1);
    let e = &w.entries[&key];
    assert_eq!(e.status, "Beworben");
    assert_eq!(e.job.title, "Servicemitarbeiter");
    assert_eq!(e.draft, "Alte Fassung");
    assert_eq!(e.applied_job.as_ref().unwrap().title, "Service");
    assert_eq!(e.original_hint.as_ref().unwrap().company, "Neuer Name");
    assert!(e.activity.iter().any(|a| a.text.contains("bestätigt")));
    Ok(())
}

#[test]
fn completing_new_hints_marks_them_for_the_watch_list_and_respects_existing_decisions() -> Result<()>
{
    for stage in ["Neu", "In Arbeit", "Ignoriert", "Beworben"] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = start(dir.path())?;
        let key = hint(&mut app, stage)?;
        app.manual = full();
        click(&mut app, &ctx, ALL[3]);
        click(&mut app, &ctx, SAVE);
        assert_eq!(app.selected.as_ref(), Some(&key));
        let w = app.db.load(app.id)?;
        let e = &w.entries[&key];
        assert!(!e.job.excerpt());
        assert_eq!(e.status, if stage == "Neu" { "Merkliste" } else { stage });
        if stage == "Neu" {
            assert!(e.activity.iter().any(|a| a.text == "Neu → Merkliste"));
            app.open_page(Page::Applications);
            assert!(sees(&mut app, &ctx, "Service (m/w/d)"));
        }
    }
    Ok(())
}

#[test]
fn a_link_comparison_expires_on_edits_navigation_and_profile_changes() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = start(dir.path())?;
    let first = app.id;
    let key = hint(&mut app, "In Arbeit")?;
    app.manual = full();
    app.manual.title = "Teamleitung".into();
    click(&mut app, &ctx, ALL[3]);
    click(&mut app, &ctx, SAVE);
    assert!(sees(&mut app, &ctx, SAME));
    app.manual.description.push_str(" Ab sofort.");
    assert!(!sees(&mut app, &ctx, SAME));
    click(&mut app, &ctx, SAVE);
    assert!(sees(&mut app, &ctx, SAME));
    app.open_page(Page::Results);
    app.open_page(Page::Search);
    assert!(!sees(&mut app, &ctx, SAME));
    click(&mut app, &ctx, SAVE);
    assert!(sees(&mut app, &ctx, SAME));
    app.new_name = "Zweites".into();
    app.create()?;
    app.switch(first)?;
    app.open_page(Page::Search);
    assert!(!sees(&mut app, &ctx, CHECK));
    assert_eq!(app.manual.title, "Teamleitung");
    assert!(app.db.load(first)?.entries[&key].job.excerpt());
    Ok(())
}

#[test]
fn the_next_board_run_respects_two_separate_jobs_at_an_alert_link() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = start(dir.path())?;
    app.finder.leads.push((true, lead(URL)));
    app.take_leads()?;
    app.decide(URL, "Beworben")?;
    app.open_page(Page::Search);
    app.manual = full();
    click(&mut app, &ctx, ALL[3]);
    click(&mut app, &ctx, SAVE);
    click(&mut app, &ctx, OTHER);
    let separate = app.selected.clone().unwrap();
    let mut w = app.db.load(app.id)?;
    let listing = Job {
        id: "Lever:test:1".into(),
        source: "Lever".into(),
        ..full()
    };
    let board = w.add(listing, Some(Source::new("Lever", "test"))).unwrap();
    assert_ne!(board, URL);
    assert_eq!(w.entries[URL].job.source, "Jobalarm");
    assert_eq!(w.entries[URL].job.title, "Koch (m/w/d)");
    assert_eq!(w.group(URL), [URL]);
    assert_eq!(w.entries[&separate].status, "Merkliste");
    assert_eq!(w.entries[URL].status, "Beworben");
    assert_ne!(w.status_key(&board), URL);
    Ok(())
}

#[test]
fn a_confirmed_place_survives_the_original_hint_but_not_a_real_location_change() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = start(dir.path())?;
    let key = hint(&mut app, "In Arbeit")?;
    let original = app.w.entries[&key].job.clone();
    let board = app.w.entries[&key].board.clone();
    app.manual = full();
    app.manual.title = "Kundenservice".into();
    app.manual.location = "Berlin".into();
    click(&mut app, &ctx, ALL[3]);
    click(&mut app, &ctx, SAVE);
    click(&mut app, &ctx, SAME);
    let id = app.id;
    drop(app);
    for (incoming, expected) in [
        ("Bonn", "Berlin"),
        ("53111 Bonn", "Berlin"),
        ("", "Berlin"),
        ("Hamburg", "Hamburg"),
        ("Bonn", "Bonn"),
    ] {
        let db = Store::open(dir.path())?;
        let mut w = db.load(id)?;
        let mut next = original.clone();
        next.location = incoming.into();
        next.details.expires = "2099-06-30".into();
        assert_eq!(w.add(next, board.clone()).as_ref(), Some(&key));
        let e = &w.entries[&key];
        assert_eq!(e.job.location, expected, "source: {incoming}");
        assert_eq!(e.job.title, "Kundenservice");
        assert_eq!(e.job.details.expires, "2099-06-30");
        assert_eq!(e.original_hint.as_deref(), Some(&original));
        assert_eq!(e.draft, "Alte Fassung");
        assert_eq!(e.status, "In Arbeit");
        assert_eq!(w.entries.len(), 1);
        assert!(w.changes.fresh.is_empty());
        db.save_entry(id, &key, e)?;
    }
    Ok(())
}

#[test]
fn an_explicitly_corrected_web_hit_recognises_its_old_headline_only() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = start(dir.path())?;
    let mut web = Job {
        source: "SearXNG".into(),
        id: format!("SearXNG::{URL}"),
        title: "Berater".into(),
        company: "example.org".into(),
        url: URL.into(),
        ..Default::default()
    };
    let board = Some(Source::new("SearXNG", ""));
    let key = app.w.add(web.clone(), board.clone()).unwrap();
    app.save(&key)?;
    app.manual = full();
    click(&mut app, &ctx, ALL[3]);
    click(&mut app, &ctx, SAVE);
    click(&mut app, &ctx, SAME);
    let mut w = app.db.load(app.id)?;
    web.description = "Ein neuer kurzer Auszug".into();
    assert_eq!(w.add(web.clone(), board.clone()).as_ref(), Some(&key));
    assert!(w.changes.fresh.is_empty());
    assert_eq!(w.entries[&key].job.title, "Service (m/w/d)");
    assert_eq!(w.entries[&key].job.source, "Manuell");
    web.title = "Verkäufer".into();
    let next = w.add(web, board).unwrap();
    assert_ne!(next, key);
    assert_eq!(w.entries[&next].status, "Neu");
    assert_eq!(w.group(&next), [next]);
    Ok(())
}

const SHARED: &str = "Mehrere Stellen mit demselben Link";

#[test]
fn completing_the_unique_web_hint_at_a_reused_link_needs_consent() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = start(dir.path())?;
    app.capture(preview_job("Koch", URL), "Aushang", false)?;
    app.decide(URL, "Beworben")?;
    app.w.entries.get_mut(URL).unwrap().notes = "Küche".into();
    app.save(URL)?;
    let web = Job {
        id: format!("SearXNG::{URL}"),
        source: "SearXNG".into(),
        title: "Service".into(),
        company: "example.org".into(),
        url: URL.into(),
        ..Default::default()
    };
    let key = app.w.add(web, Some(Source::new("SearXNG", ""))).unwrap();
    assert_ne!(key, URL);
    let web = app.w.entries[&key].job.clone();
    app.decide(&key, "In Arbeit")?;
    app.w.entries.get_mut(&key).unwrap().draft = "Serviceentwurf".into();
    app.save(&key)?;
    app.open_page(Page::Search);
    app.manual = full();
    click(&mut app, &ctx, ALL[3]);
    click(&mut app, &ctx, SAVE);
    assert!(sees(&mut app, &ctx, SHARED));
    assert!(!sees(&mut app, &ctx, CHECK));
    assert!(sees(&mut app, &ctx, "In Arbeit"));
    click(&mut app, &ctx, CANCEL);
    assert_eq!(app.manual, full());
    assert_eq!(app.db.load(app.id)?.entries[&key].job, web);
    click(&mut app, &ctx, SAVE);
    click(&mut app, &ctx, SAME);
    assert_eq!(app.selected.as_ref(), Some(&key));
    let id = app.id;
    drop(app);
    let mut w = Store::open(dir.path())?.load(id)?;
    assert_eq!(w.entries.len(), 2);
    assert_eq!(
        w.add(web.clone(), Some(Source::new("SearXNG", "")))
            .as_ref(),
        Some(&key)
    );
    assert!(w.changes.fresh.is_empty());
    assert_eq!(w.entries.len(), 2);
    assert_eq!(w.entries[URL].status, "Beworben");
    assert_eq!(w.entries[URL].notes, "Küche");
    assert_eq!(w.entries[URL].applied_job.as_ref().unwrap().title, "Koch");
    let saved = &w.entries[&key];
    assert_eq!(saved.original_hint.as_deref(), Some(&web));
    assert_eq!(saved.job.description, full().description);
    assert_eq!(saved.status, "In Arbeit");
    assert_eq!(saved.draft, "Serviceentwurf");
    assert!(saved.notes.is_empty());
    assert_eq!(w.group(&key), std::slice::from_ref(&key));
    Ok(())
}

#[test]
fn a_shared_link_preview_expires_when_another_hint_starts_matching() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = start(dir.path())?;
    let key = hint(&mut app, "In Arbeit")?;
    let mut second = app.w.entries[&key].job.clone();
    second.id = "Karriere.NRW:latest:9".into();
    second.location = "Berlin".into();
    let source = app.w.entries[&key].board.clone();
    let other = app.w.add(second.clone(), source.clone()).unwrap();
    assert_ne!(key, other);
    app.save(&other)?;
    let mut preview = full();
    preview.source = "Manuell".into();
    app.show_postings(Ok(vec![preview.clone()]))?;
    click(&mut app, &ctx, ALL[3]);
    click(&mut app, &ctx, TAKE);
    assert!(sees(&mut app, &ctx, SHARED));
    assert!(sees(&mut app, &ctx, SAME));
    // A background refresh of an existing entry can create ambiguity
    // without changing the number of saved jobs or the selected hint.
    second.location = "Bonn".into();
    assert_eq!(app.w.add(second, source).as_ref(), Some(&other));
    app.save(&other)?;
    assert!(!sees(&mut app, &ctx, SAME));
    click(&mut app, &ctx, TAKE);
    assert!(app.error.contains("mehrere"));
    assert_eq!(app.finder.found, [preview]);
    let w = app.db.load(app.id)?;
    assert_eq!(w.entries.len(), 2);
    assert!(w.entries.values().all(|e| e.job.excerpt()));
    assert_eq!(w.entries[&key].draft, "Alte Fassung");
    Ok(())
}

#[test]
fn another_matching_full_posting_also_makes_a_shared_link_ambiguous() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, _) = start(dir.path())?;
    let key = hint(&mut app, "In Arbeit")?;
    let board = Job {
        source: "Lever".into(),
        id: "Lever:test:1".into(),
        ..full()
    };
    let other = app
        .w
        .add(board, Some(Source::new("Lever", "test")))
        .unwrap();
    assert_ne!(key, other);
    let error = app.capture(full(), "", false).unwrap_err();
    assert!(error.to_string().contains("mehrere"));
    assert!(app.w.entries[&key].job.excerpt());
    Ok(())
}

#[test]
fn one_hint_becoming_ambiguous_also_expires_an_existing_comparison() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = start(dir.path())?;
    let key = hint(&mut app, "In Arbeit")?;
    app.manual = full();
    app.manual.title = "Gärtner".into();
    click(&mut app, &ctx, ALL[3]);
    click(&mut app, &ctx, SAVE);
    assert!(sees(&mut app, &ctx, SAME));
    let competing = Job {
        source: "Lever".into(),
        id: "Lever:test:1".into(),
        ..app.manual.clone()
    };
    let other = app
        .w
        .add(competing, Some(Source::new("Lever", "test")))
        .unwrap();
    assert_ne!(other, key);
    app.save(&other)?;
    assert!(!sees(&mut app, &ctx, SAME));
    assert_eq!(app.manual.title, "Gärtner");
    assert_eq!(app.w.entries[&key].draft, "Alte Fassung");
    assert_eq!(app.db.load(app.id)?.entries[&key].job.title, "Service");
    Ok(())
}
