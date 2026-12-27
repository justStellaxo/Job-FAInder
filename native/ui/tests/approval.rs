//! Exercise the review controls without ever opening the browser.

use super::shell::{demo_app, find, output, press_at};
use super::*;

const TALL: egui::Vec2 = egui::vec2(1280., 5000.);
const CHECK: &str = "Stelle, Kontaktdaten und Datei geprüft";
const SEND: &str = "Diese Bewerbung einmal absenden";
const ADDRESS: &str = "https://job-boards.greenhouse.io/example/jobs/123";

fn show_form(app: &mut App, dir: &std::path::Path) -> Result<String> {
    let path = dir.join("Original.pdf");
    std::fs::write(&path, documents::pdf("CV", "Alex Beispiel")?)?;
    app.import_cv(&path);
    finish(app)?;
    let c = &mut app.w.profile.contact;
    c.first = "Alex".into();
    c.last = "Beispiel".into();
    c.email = "alex@example.org".into();
    c.phone = "1234567".into();
    let key = app
        .w
        .add(
            Job {
                id: "Greenhouse:example:123".into(),
                title: "Rust Labor".into(),
                company: "Arbeitgeber GmbH".into(),
                source: "Greenhouse".into(),
                url: ADDRESS.into(),
                ..Default::default()
            },
            Some(Source::new("Greenhouse", "example")),
        )
        .unwrap();
    app.save(&key)?;
    app.page = Page::Results;
    app.select(Some(key.clone()));
    Ok(key)
}

fn allowed(app: &mut App, ctx: &egui::Context) -> bool {
    let out = output(app, ctx, TALL, vec![]);
    let send = find(&out, SEND).expect("Versandknopf");
    let fill = find(&out, "Nur ausfüllen").unwrap();
    assert_eq!(send.is_disabled(), fill.is_disabled());
    !send.is_disabled()
}

fn approve(app: &mut App, ctx: &egui::Context) {
    assert!(!allowed(app, ctx));
    press_at(app, ctx, TALL, CHECK);
    assert!(allowed(app, ctx));
}

#[test]
fn one_form_shows_the_target_file_and_contact_before_consent() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    show_form(&mut app, dir.path())?;
    let _ = frame_of(TALL.y, &mut app, &ctx, vec![]);
    let text = frame_of(TALL.y, &mut app, &ctx, vec![])
        .into_iter()
        .map(|(s, _)| s)
        .collect::<Vec<_>>()
        .join("\n");
    let form = text
        .split_once("Einzelbewerbung im sichtbaren Browser")
        .expect("Formular")
        .1;
    for value in [
        "Rust Labor",
        "Arbeitgeber GmbH",
        ADDRESS,
        "Original.pdf",
        "Alex",
        "Beispiel",
        "alex@example.org",
        "1234567",
        CHECK,
    ] {
        assert!(form.contains(value), "{value} fehlt in {form}");
    }
    assert!(!allowed(&mut app, &ctx));
    Ok(())
}

#[test]
fn consent_expires_after_contact_cv_posting_and_profile_changes() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    let key = show_form(&mut app, dir.path())?;
    approve(&mut app, &ctx);
    app.w.profile.contact.email = "neue@example.org".into();
    approve(&mut app, &ctx);
    // Even replacing a document by a file with the same name must invalidate consent.
    let path = dir.path().join("Original.pdf");
    std::fs::write(
        &path,
        documents::pdf("CV", "Alex Beispiel\nGeänderte Fassung")?,
    )?;
    app.import_cv(&path);
    finish(&mut app)?;
    approve(&mut app, &ctx);
    app.w
        .entries
        .get_mut(&key)
        .unwrap()
        .job
        .title
        .push_str(" II");
    approve(&mut app, &ctx);
    app.w.entries.get_mut(&key).unwrap().job.description = "Neue Aufgaben".into();
    approve(&mut app, &ctx);
    app.w
        .entries
        .get_mut(&key)
        .unwrap()
        .job
        .company
        .push_str(" Neu");
    approve(&mut app, &ctx);
    app.w.entries.get_mut(&key).unwrap().job.url = format!("{ADDRESS}?ref=neu");
    approve(&mut app, &ctx);
    app.new_name = "Zweites".into();
    app.create()?;
    assert_eq!(show_form(&mut app, dir.path())?, key);
    assert!(!allowed(&mut app, &ctx));
    assert!(!app.db.locked(ADDRESS)?);
    Ok(())
}

#[test]
fn the_browser_requires_each_unconfirmed_skill_in_the_original() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    show_form(&mut app, dir.path())?;
    let path = dir.path().join("Original.pdf");
    std::fs::write(&path, documents::pdf("CV", "Alex Beispiel\nRust und SQL")?)?;
    app.import_cv(&path);
    finish(&mut app)?;
    let blocked = |app: &mut App| {
        find(&output(app, &ctx, TALL, vec![]), CHECK)
            .unwrap()
            .is_disabled()
    };
    assert!(blocked(&mut app));
    press_at(
        &mut app,
        &ctx,
        TALL,
        "Für das Original im Browser bestätigen · Rust",
    );
    assert!(blocked(&mut app));
    press_at(
        &mut app,
        &ctx,
        TALL,
        "Für das Original im Browser bestätigen · SQL",
    );
    assert!(!blocked(&mut app));
    approve(&mut app, &ctx);
    app.w.profile.contact.last.push('x');
    assert!(blocked(&mut app));
    assert!(!allowed(&mut app, &ctx));
    Ok(())
}
