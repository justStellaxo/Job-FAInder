//! Two profiles can refer to the identical form. Never launch a browser.
use super::*;

const CONFIRM: &str = "Ich habe die Bewerbung abgesendet";
const CLEAR: &str = "Sperre aufheben";
const CHECK_NONE: &str = "Geprüft: Es wurde keine Bewerbung abgesendet";
const OPEN_OWNER: &str = "Ursprüngliche Bewerbung öffnen";
const ALL: &str = "Sperre für alle Profile aufheben";

fn reserve(app: &mut App, key: &str) -> Result<()> {
    let entry = app.w.entries.get_mut(key).unwrap();
    entry.applied_job = Some(entry.job.clone());
    app.db.reserve(app.id, key, entry, ADDRESS)
}

fn assert_protected(app: &mut App, ctx: &egui::Context) {
    let out = output(app, ctx, TALL, vec![]);
    assert!(find(&out, CONFIRM).is_none());
    assert!(find(&out, CHECK_NONE).is_none());
    assert!(find(&out, CLEAR).is_none_or(|n| n.is_disabled()));
    assert!(find(&out, ALL).is_none());
    assert!(app.error.is_empty(), "{}", app.error);
}

#[test]
fn only_the_reserving_profile_can_record_or_release_the_same_form() -> Result<()> {
    for legacy in [false, true] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = demo_app(dir.path())?;
        let key = show_form(&mut app, dir.path())?;
        let first = app.id;
        reserve(&mut app, &key)?;
        if legacy {
            app.w.entries.get_mut(&key).unwrap().form_address.clear();
            app.save(&key)?;
        }
        app.new_name = "Zweites".into();
        app.create()?;
        let second = app.id;
        assert_eq!(show_form(&mut app, dir.path())?, key);
        drop(app);
        let mut app = App::new(Store::open(dir.path())?, false)?;
        assert_eq!(app.id, second);
        app.open_page(Page::Results);
        app.select(Some(key.clone()));
        assert_protected(&mut app, &ctx);
        press_at(&mut app, &ctx, TALL, OPEN_OWNER);
        assert_eq!((app.id, app.selected.as_ref()), (first, Some(&key)));
        assert_eq!(app.w.entries[&key].status, "Versand prüfen");
        press_at(&mut app, &ctx, TALL, CONFIRM);
        assert_eq!(app.db.load(first)?.entries[&key].status, "Beworben");
        assert!(app.db.locked(ADDRESS)?);
        assert_eq!(app.db.load(second)?.entries[&key].status, "Neu");
        app.switch(second)?;
        app.open_page(Page::Results);
        app.select(Some(key.clone()));
        assert_protected(&mut app, &ctx);
    }
    Ok(())
}

#[test]
fn correcting_status_and_removing_the_archive_cannot_transfer_a_lock() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    let key = show_form(&mut app, dir.path())?;
    let first = app.id;
    let e = app.w.entries.get_mut(&key).unwrap();
    e.applied_job = Some(e.job.clone());
    details::keep_text(e, "Für Browserassistenz bereitgestellt", "Test".into());
    app.db
        .reserve_form(first, &key, e, ADDRESS, Some(("Test.pdf", b"Test")))?;
    app.decide(&key, "In Arbeit")?;
    app.db.clear_cv(
        first,
        &mut app.w,
        Erase {
            versions: true,
            documents: false,
        },
    )?;
    app.w.entries.get_mut(&key).unwrap().job.url =
        "https://job-boards.eu.greenhouse.io/example/jobs/123".into();
    app.save(&key)?;
    app.new_name = "Zweites".into();
    app.create()?;
    let second = app.id;
    assert_eq!(show_form(&mut app, dir.path())?, key);
    assert_protected(&mut app, &ctx);
    press_at(&mut app, &ctx, TALL, OPEN_OWNER);
    assert_eq!(app.id, first);
    press_at(&mut app, &ctx, TALL, CHECK_NONE);
    press_at(&mut app, &ctx, TALL, CLEAR);
    assert!(!app.db.locked(ADDRESS)?);
    let entry = &app.db.load(first)?.entries[&key];
    assert!(entry.form_address.is_empty() && entry.versions.is_empty());
    assert_eq!(entry.status, "In Arbeit");
    assert_eq!(app.db.load(second)?.entries[&key].status, "Neu");
    Ok(())
}

#[test]
fn multiple_claims_keep_the_lock_and_disarm_a_previous_release() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    let key = show_form(&mut app, dir.path())?;
    reserve(&mut app, &key)?;
    press_at(&mut app, &ctx, TALL, CHECK_NONE);
    assert!(
        !find(&output(&mut app, &ctx, TALL, vec![]), CLEAR)
            .unwrap()
            .is_disabled()
    );
    let other = app.db.create(&Profile {
        name: "Zweites".into(),
        ..Default::default()
    })?;
    app.db.save_entry(other, &key, &app.w.entries[&key])?;
    assert_protected(&mut app, &ctx);
    assert!(app.db.locked(ADDRESS)?);
    assert_eq!(app.db.load(app.id)?.entries[&key].status, "Versand prüfen");
    assert_eq!(app.db.load(other)?.entries[&key].status, "Versand prüfen");
    Ok(())
}

#[test]
fn ownerless_locks_require_a_separate_check_after_deletion_or_restore() -> Result<()> {
    for restore in [true, false] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = demo_app(dir.path())?;
        let key = show_form(&mut app, dir.path())?;
        let survivor = app.id;
        let backup = dir.path().join("frueher.sqlite3");
        app.db.backup(&backup)?;
        app.new_name = "Zweites".into();
        app.create()?;
        assert_eq!(show_form(&mut app, dir.path())?, key);
        reserve(&mut app, &key)?;
        if restore {
            app.db.restore(&crate::store::Candidate::open(&backup)?)?;
        } else {
            app.db.delete(app.id)?;
        }
        app.switch(survivor)?;
        let before = app.w.entries[&key].status.clone();
        app.open_page(Page::Results);
        app.select(Some(key.clone()));
        let out = output(&mut app, &ctx, TALL, vec![]);
        assert!(find(&out, CONFIRM).is_none());
        assert!(find(&out, CHECK_NONE).is_none());
        assert!(find(&out, ALL).unwrap().is_disabled());
        press_at(&mut app, &ctx, TALL, "Alle Profile geprüft.");
        press_at(&mut app, &ctx, TALL, ALL);
        assert!(!app.db.locked(ADDRESS)?);
        let after = &app.db.load(survivor)?.entries[&key];
        assert_eq!(after.status, before);
        assert!(after.applied_on.is_empty());
    }
    Ok(())
}
