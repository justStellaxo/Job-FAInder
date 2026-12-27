//! Exercise complete transitions, including the first list edit after an import.
use super::*;
use crate::ui::tests::finish;

fn filtered(dir: &std::path::Path) -> Result<(App, egui::Context)> {
    let (mut app, ctx) = start(dir)?;
    app.w.profile.query = "Entwicklung".into();
    app.w.profile.region = "Berlin".into();
    app.w.profile.radius = 25;
    app.w.profile.criteria.active_only = true;
    app.w.profile.result_text = "Rust".into();
    app.w.profile.result_stage = "Neu".into();
    app.persist_profile()?;
    Ok((app, ctx))
}

fn profile_filters(app: &mut App, ctx: &egui::Context, run: Option<usize>) -> Result<()> {
    assert_eq!((app.page, app.filter.run), (Page::Results, run));
    assert!(app.filter.origin.is_none() && !app.filter.fresh && !app.filter.radius_paused);
    for label in [
        "Text: Rust ×",
        "Status: Neu ×",
        "Nur aktive Stellen ×",
        "Umkreis: 25 km ×",
    ] {
        assert!(sees(app, ctx, label), "{label}");
    }
    let saved = app.db.load(app.id)?.profile;
    assert_eq!(saved.result_text, "Rust");
    assert_eq!(saved.result_stage, "Neu");
    assert_eq!(saved.region, "Berlin");
    assert_eq!(saved.radius, 25);
    assert!(saved.criteria.active_only);
    assert_eq!(app.filter.criteria, saved.criteria);
    assert!(app.error.is_empty(), "{}", app.error);
    Ok(())
}

fn sort_and_reopen(mut app: App, ctx: &egui::Context, dir: &std::path::Path) -> Result<()> {
    assert!(!sees(&mut app, ctx, "Beste Passung"));
    click(&mut app, ctx, "Weitere Filter");
    click(&mut app, ctx, "Beste Passung");
    click(&mut app, ctx, "Titel A–Z");
    assert_eq!(app.filter.criteria.alphabetical, Some(Alphabetical::Title));
    drop(app);
    let mut reopened = App::new(Store::open(dir)?, false)?;
    reopened.open_page(Page::Results);
    profile_filters(&mut reopened, ctx, None)?;
    assert_eq!(
        reopened.filter.criteria.alphabetical,
        Some(Alphabetical::Title)
    );
    Ok(())
}

#[test]
fn a_loaded_search_keeps_its_filters_in_the_direct_run_and_all_runs() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = filtered(dir.path())?;
    let saved = SavedSearch::capture(&app.w.profile);
    app.w
        .profile
        .saved_searches
        .insert("Berlin".into(), saved.clone());
    app.w.profile.result_text = "Anderer Text".into();
    app.w.profile.result_stage = "Merkliste".into();
    app.w.profile.criteria = Criteria::default();
    app.w.profile.radius = 0;
    app.persist_profile()?;
    app.open_page(Page::Applications);
    app.filter.text = "Eigene Bewerbung".into();
    frame(&mut app, &ctx, TALL, vec![]);
    app.open_page(Page::Search);
    click(&mut app, &ctx, "Gespeicherte Suchen");
    click(&mut app, &ctx, "Suche laden");
    assert_eq!(SavedSearch::capture(&app.w.profile), saved);
    click(&mut app, &ctx, "Offline-Demo starten");
    finish(&mut app)?;
    profile_filters(&mut app, &ctx, Some(0))?;
    assert!(sees(&mut app, &ctx, "Rust Developer"));
    assert_eq!(app.row_count(), 1);
    click(&mut app, &ctx, "Alle Läufe");
    profile_filters(&mut app, &ctx, None)?;
    app.open_page(Page::Applications);
    assert_eq!(app.filter.text, "Eigene Bewerbung");
    assert!(app.filter.stage.is_empty() && !app.filter.criteria.active_only);
    // History and notices still show every requested result. Changing a
    // temporary filter and leaving it must not change the stored search.
    for fresh in [false, true] {
        app.show_run(0, fresh);
        assert!(sees(&mut app, &ctx, "Data Analyst"));
        assert!(app.filter.text.is_empty() && app.filter.stage.is_empty());
        click(&mut app, &ctx, "Weitere Filter");
        click(&mut app, &ctx, "Remote oder hybrid");
        click(&mut app, &ctx, "Weitere Filter");
        click(&mut app, &ctx, "Alle Läufe");
        profile_filters(&mut app, &ctx, None)?;
        assert_eq!(SavedSearch::capture(&app.w.profile), saved);
    }
    sort_and_reopen(app, &ctx, dir.path())
}

#[test]
fn a_manual_job_opens_even_outside_the_profile_filters_and_keeps_them_on_return() -> Result<()> {
    for leave_details_first in [false, true] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = filtered(dir.path())?;
        app.search(vec![Source::new("Demo", "")])?;
        finish(&mut app)?;
        app.show_run(0, true);
        assert!(sees(&mut app, &ctx, "Data Analyst"));
        app.open_page(Page::Search);
        click(&mut app, &ctx, "Stelle erfassen");
        app.manual.title = "Assistenz".into();
        app.manual.company = "Beispiel GmbH".into();
        click(&mut app, &ctx, "Auf die Merkliste setzen");
        assert!(sees(&mut app, &ctx, "Assistenz"));
        let key = app.selected.as_ref().unwrap();
        assert_eq!(app.db.load(app.id)?.entries[key].status, "Merkliste");
        if leave_details_first {
            app.open_page(Page::Applications);
            assert!(sees(&mut app, &ctx, "Assistenz"));
            app.open_page(Page::Results);
        } else {
            click(&mut app, &ctx, "← Zur Liste");
        }
        profile_filters(&mut app, &ctx, None)?;
        assert!(sees(&mut app, &ctx, "Rust Developer"));
        assert_eq!(app.row_count(), 1);
        sort_and_reopen(app, &ctx, dir.path())?;
    }
    Ok(())
}

#[test]
fn a_mail_import_keeps_the_profile_filters_when_the_link_is_outside_them() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = filtered(dir.path())?;
    app.offer(vec![Ok(vec![lead("https://example.org/stelle")])])?;
    click(&mut app, &ctx, ALL[4]);
    click(&mut app, &ctx, "Alle auswählen");
    click(&mut app, &ctx, "1 als Suchhinweis übernehmen");
    profile_filters(&mut app, &ctx, None)?;
    assert!(sees(
        &mut app,
        &ctx,
        "Mit diesen Filtern gibt es keine Treffer."
    ));
    assert_eq!(app.row_count(), 0);
    let saved = app.db.load(app.id)?;
    assert_eq!(saved.entries.len(), 1);
    assert_eq!(
        saved.entries.values().next().unwrap().job.source,
        "Jobalarm"
    );
    sort_and_reopen(app, &ctx, dir.path())
}

#[test]
fn an_empty_manual_search_leaves_the_previous_run_and_filters_in_place() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = filtered(dir.path())?;
    app.search(vec![Source::new("Demo", "")])?;
    finish(&mut app)?;
    app.show_run(0, true);
    assert!(sees(&mut app, &ctx, "Data Analyst"));
    app.open_page(Page::Search);
    app.w.profile.query = "Stadtbibliothek".into();
    app.w.profile.require_title = true;
    click(&mut app, &ctx, "Offline-Demo starten");
    finish(&mut app)?;
    assert_eq!(app.page, Page::History);
    assert!(app.w.runs[0].keys.is_empty());
    assert_eq!(app.filter.run, Some(1));
    assert!(app.filter.origin.is_some() && app.filter.fresh);
    app.open_page(Page::Results);
    assert!(sees(&mut app, &ctx, "Data Analyst"));
    click(&mut app, &ctx, "Alle Läufe");
    profile_filters(&mut app, &ctx, None)
}

#[test]
fn the_company_exclusion_hint_explains_what_happens_to_saved_jobs() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = start(dir.path())?;
    click(&mut app, &ctx, "Suchoptionen");
    assert!(sees(
        &mut app,
        &ctx,
        "Neue Suchläufe lassen ausgeschlossene Firmen aus. Bereits gespeicherte Stellen bleiben erhalten."
    ));
    Ok(())
}
