//! Pasted profiles are private, editable previews until an explicit acceptance.
use super::*;

#[test]
fn the_first_profile_accepts_a_whole_pasted_page_after_an_editable_preview() -> Result<()> {
    for size in [NORMAL, ZOOMED] {
        let dir = tempfile::tempdir()?;
        let mut app = App::new(Store::open(dir.path())?, false)?;
        let ctx = egui::Context::default();
        style(&ctx);
        ctx.style_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
        settled(&mut app, &ctx, size);
        tab_to(&mut app, &ctx, size, "Profil einfügen");
        press(&mut app, &ctx, size, Modifiers::NONE, Key::Enter);
        let out = settled(&mut app, &ctx, size);
        assert_eq!(focused(&ctx, &out).2, "Profiltext");
        let page = "LinkedIn\nZur Suche\nAda Beispiel\nSoftwareentwicklerin bei Testfirma\nKöln, Deutschland · Kontaktinfo\nada@example.invalid\nBerufserfahrung\nTestfirma\n• Programmierung in Rust\nWeitere Profile für dich\nHerbert Muster\nKenntnisse\nDocker";
        output(&mut app, &ctx, size, vec![Input::Paste(page.into())]);
        let out = settled(&mut app, &ctx, size);
        assert_eq!(app.id, 0);
        assert!(app.db.profiles()?.is_empty());
        assert_eq!(focused(&ctx, &out).2, "Lebenslauftext prüfen");
        assert_nothing_cut(&out, "Profilvorschau");
        press(&mut app, &ctx, size, Modifiers::COMMAND, Key::End);
        output(&mut app, &ctx, size, vec![Input::Text(" und SQL".into())]);
        let tall = egui::vec2(size.x, 2800.);
        for label in [
            "Kontakt ergänzen",
            "Suchrolle übernehmen",
            "Suchort übernehmen",
        ] {
            let out = settled(&mut app, &ctx, tall);
            assert_eq!(
                find(&out, label).unwrap().toggled(),
                Some(accesskit::Toggled::False)
            );
            press_at(&mut app, &ctx, tall, label);
        }
        assert!(app.db.profiles()?.is_empty());
        press_at(&mut app, &ctx, tall, "Profil mit Lebenslauf anlegen");
        assert!(app.error.is_empty(), "{}", app.error);
        assert_ne!(app.id, 0);
        assert!(!app.unfinished_input());
        let profile = app.db.load(app.id)?.profile;
        assert_eq!(profile.name, "Ada Beispiel");
        assert_eq!(profile.contact.first, "Ada");
        assert_eq!(profile.contact.last, "Beispiel");
        assert_eq!(profile.contact.email, "ada@example.invalid");
        assert_eq!(profile.query, "Softwareentwicklerin");
        assert_eq!(profile.region, "Köln");
        assert!(profile.targeted && profile.require_region);
        assert!(
            profile.cv.contains("• Programmierung in Rust und SQL"),
            "{}",
            profile.cv
        );
        assert!(profile.cv.contains("## Berufserfahrung"));
        assert!(
            !profile.cv.contains("Herbert")
                && !profile.cv.contains("Docker")
                && !profile.cv.contains("Zur Suche")
        );
        assert!(profile.confirmed.is_empty() && profile.cv_file.is_none());
        assert!(profile.sources.is_empty() && !app.busy() && app.w.runs.is_empty());
    }
    Ok(())
}

const TALL: Vec2 = egui::vec2(1024., 2140.);
const XING: &str = "XING\nAda Beispiel\nEntwicklerin bei Testfirma\nKöln, Deutschland\nada@example.invalid\nIch biete\nRust\nIch suche: Docker\nWerdegang\nTestfirma";
const GREENHOUSE: &str = "MyGreenhouse\nFirst name\tAda\tLast name\tBeispiel\nEmail\tada@example.invalid\nJob title\tSoftware Engineer\nLocation\tWien\nExperience\nSchreiben von Berichten mit SQL";

fn paste(app: &mut App, ctx: &egui::Context, text: &str) -> FullOutput {
    app.open_page(Page::Resume);
    press_at(app, ctx, TALL, "Profil einfügen");
    let out = settled(app, ctx, TALL);
    assert_eq!(focused(ctx, &out).2, "Profiltext");
    output(app, ctx, TALL, vec![Input::Paste(text.into())]);
    settled(app, ctx, TALL)
}

#[test]
fn replacing_a_file_from_xing_is_atomic_and_never_approves_a_draft() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    let file = documents::pdf("CV", "Alex Beispiel\nSQL")?;
    app.db.replace_cv(
        app.id,
        &mut app.w,
        "Alter Lebenslauf".into(),
        Some(("Bisher.pdf".into(), file.clone())),
    )?;
    let old = app.w.profile.cv_file.as_ref().unwrap().id;
    app.w.profile.contact.email = "bisher@example.invalid".into();
    app.w.profile.region = "Hamburg".into();
    app.w.profile.confirmed = vec!["SQL".into()];
    app.db
        .add_document(app.id, &mut app.w.profile, "Anlage.pdf", &file)?;
    let document = app.w.profile.documents[0].id;
    let key = app.w.entries.keys().next().unwrap().clone();
    let e = app.w.entries.get_mut(&key).unwrap();
    e.draft = "Mein laufender Entwurf".into();
    e.letter = "Mein Anschreiben".into();
    app.save(&key)?;
    app.persist_profile()?;
    app.open_page(Page::Resume);
    app.approved = true;
    app.include_cv = true;
    let out = paste(&mut app, &ctx, XING);
    assert!(
        find(&out, "Suchrolle übernehmen").is_none() && find(&out, "Suchort übernehmen").is_none()
    );
    assert!(app.unfinished_input());
    assert_eq!(app.db.load(app.id)?.profile.cv, "Alter Lebenslauf");
    press_at(&mut app, &ctx, TALL, "Kontakt ergänzen");
    let db = rusqlite::Connection::open(dir.path().join("workspace.sqlite3"))?;
    db.execute_batch("CREATE TRIGGER blocked BEFORE DELETE ON files BEGIN SELECT RAISE(ABORT,'PRIVATE_TEST'); END;")?;
    let save = "Lebenslauf durch Text ersetzen";
    press_at(&mut app, &ctx, TALL, save);
    let output = settled(&mut app, &ctx, TALL);
    assert!(app.unfinished_input());
    assert!(find(&output, "Lebenslauftext prüfen").is_some());
    assert!(nodes(&output).values().any(|n| {
        n.value()
            .is_some_and(|s| s.contains("Schreibrechte") && !s.contains("PRIVATE_TEST"))
    }));
    for before in [&app.w.profile, &app.db.load(app.id)?.profile] {
        assert!(before.contact.first.is_empty());
        assert_eq!(before.cv, "Alter Lebenslauf");
        assert_eq!(before.cv_file.as_ref().unwrap().id, old);
    }
    assert_eq!(app.db.file(old)?, file);
    db.execute_batch("DROP TRIGGER blocked;")?;
    press_at(&mut app, &ctx, TALL, save);
    assert!(!app.unfinished_input() && !app.approved && !app.include_cv);
    let saved = app.db.load(app.id)?;
    assert_eq!(saved.profile.contact.email, "bisher@example.invalid");
    assert_eq!(saved.profile.contact.first, "Ada");
    assert_eq!(saved.profile.contact.last, "Beispiel");
    assert_eq!(saved.profile.query, "Rust");
    assert_eq!(saved.profile.region, "Hamburg");
    assert_eq!(saved.profile.confirmed, ["SQL"]);
    assert_eq!(saved.entries[&key].draft, "Mein laufender Entwurf");
    assert_eq!(saved.entries[&key].letter, "Mein Anschreiben");
    assert_eq!(cv::skills(&saved.profile.cv), ["Rust"]);
    assert!(saved.profile.cv_file.is_none() && app.db.file(old).is_err());
    assert_eq!(app.db.file(document)?, file);
    Ok(())
}

#[test]
fn greenhouse_preview_stays_in_its_profile_and_never_changes_a_scheduled_search() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    let first = app.id;
    let second = app.db.create(&Profile {
        name: "Andere Person".into(),
        ..Default::default()
    })?;
    app.w.profile.query.clear();
    app.w.profile.schedule.hours = 12;
    app.w.profile.schedule.last = chrono::Utc::now().timestamp();
    app.persist_profile()?;
    let previous = app.w.profile.cv.clone();
    let out = paste(&mut app, &ctx, GREENHOUSE);
    assert_eq!(focused(&ctx, &out).2, "Lebenslauftext prüfen");
    assert!(
        find(&out, "Suchrolle übernehmen").is_none() && find(&out, "Suchort übernehmen").is_none()
    );
    app.switch(second)?;
    assert!(!app.current_input() && app.unfinished_input());
    let out = paste(&mut app, &ctx, "");
    assert!(find(&out, "Lebenslauftext prüfen").is_none());
    press(&mut app, &ctx, TALL, Modifiers::COMMAND, Key::Z);
    assert!(!app.current_input());
    press_at(&mut app, &ctx, TALL, "Abbrechen");
    app.switch(first)?;
    app.open_page(Page::Resume);
    let out = settled(&mut app, &ctx, TALL);
    assert!(find(&out, "Lebenslauftext prüfen").is_some());
    assert_eq!(app.db.load(first)?.profile.cv, previous);
    press_at(&mut app, &ctx, TALL, "Lebenslauf durch Text ersetzen");
    let saved = app.db.load(first)?;
    assert!(saved.profile.cv.contains("Berichten mit SQL"));
    assert_eq!(saved.profile.contact, Contact::default());
    assert!(saved.profile.query.is_empty() && saved.profile.region.is_empty());
    assert_eq!(saved.profile.schedule.hours, 12);
    assert!(app.db.load(second)?.profile.cv.is_empty());
    assert!(!app.unfinished_input());
    Ok(())
}

#[test]
fn a_link_an_invalid_edit_and_a_discarded_preview_never_replace_the_cv() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    app.persist_profile()?;
    let previous = app.w.profile.cv.clone();
    let out = paste(&mut app, &ctx, "https://www.linkedin.com/in/example/");
    assert!(find(&out, "Lebenslauftext prüfen").is_none());
    assert!(
        nodes(&out)
            .values()
            .any(|n| n.value().is_some_and(|s| s.contains("Ein Link allein")))
    );
    press(&mut app, &ctx, TALL, Modifiers::COMMAND, Key::A);
    output(&mut app, &ctx, TALL, vec![Input::Paste(XING.into())]);
    let out = settled(&mut app, &ctx, TALL);
    assert_eq!(focused(&ctx, &out).2, "Lebenslauftext prüfen");
    press(&mut app, &ctx, TALL, Modifiers::COMMAND, Key::A);
    output(
        &mut app,
        &ctx,
        TALL,
        vec![Input::Paste("Erfahrung\nPasswort: Geheimer_Test".into())],
    );
    press_at(&mut app, &ctx, TALL, "Lebenslauf durch Text ersetzen");
    assert!(app.unfinished_input() && app.w.profile.cv == previous);
    press_at(&mut app, &ctx, TALL, "Eingabe bearbeiten");
    let out = settled(&mut app, &ctx, TALL);
    assert!(find(&out, "Profiltext").is_some());
    press_at(&mut app, &ctx, TALL, "Vorschau");
    press_at(&mut app, &ctx, TALL, "Verwerfen");
    assert!(app.profile_text.is_none() && !app.unfinished_input());
    let out = paste(&mut app, &ctx, "");
    press(&mut app, &ctx, TALL, Modifiers::COMMAND, Key::Z);
    assert!(!app.current_input());
    assert!(find(&out, "Lebenslauftext prüfen").is_none());
    assert_eq!(app.db.load(app.id)?.profile.cv, previous);
    assert!(app.db.load(app.id)?.profile.contact.first.is_empty());
    Ok(())
}

#[test]
fn corrections_replace_proposed_fields_and_require_a_new_choice() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    app.w.profile.query.clear();
    app.persist_profile()?;
    paste(&mut app, &ctx, GREENHOUSE);
    for label in [
        "Kontakt ergänzen",
        "Suchrolle übernehmen",
        "Suchort übernehmen",
    ] {
        press_at(&mut app, &ctx, TALL, label);
    }
    press_at(&mut app, &ctx, TALL, "Lebenslauftext prüfen");
    press(&mut app, &ctx, TALL, Modifiers::COMMAND, Key::A);
    let revised = "First name: Ada\nLast name: Beispiel\nEmail: neu.ada@example.invalid\nJob title: Senior Software Engineer\nLocation: Wien, USA\n## Experience\nBerichte mit SQL";
    output(&mut app, &ctx, TALL, vec![Input::Paste(revised.into())]);
    let out = settled(&mut app, &ctx, TALL);
    let new_email = find(&out, "Kontakt ergänzen").unwrap();
    assert_eq!(new_email.toggled(), Some(accesskit::Toggled::False));
    assert!(
        new_email
            .label()
            .unwrap()
            .contains("neu.ada@example.invalid")
    );
    assert_eq!(
        find(&out, "Suchrolle übernehmen · Senior Software Engineer")
            .unwrap()
            .toggled(),
        Some(accesskit::Toggled::False)
    );
    assert!(find(&out, "Suchort übernehmen").is_none());
    press_at(&mut app, &ctx, TALL, "Eingabe bearbeiten");
    press_at(&mut app, &ctx, TALL, "Vorschau");
    press_at(&mut app, &ctx, TALL, "Kontakt ergänzen");
    press_at(&mut app, &ctx, TALL, "Lebenslauf durch Text ersetzen");
    let stored = app.db.load(app.id)?.profile;
    assert_eq!(stored.cv, revised);
    assert_eq!(stored.contact.email, "neu.ada@example.invalid");
    assert!(stored.query.is_empty() && stored.region.is_empty());
    Ok(())
}

#[test]
fn changing_a_valid_preview_to_a_link_or_empty_form_cannot_remove_the_original() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    let file = documents::pdf("CV", "Ada Beispiel\nRust")?;
    app.db.replace_cv(
        app.id,
        &mut app.w,
        "Alter Lebenslauf".into(),
        Some(("Bisher.pdf".into(), file.clone())),
    )?;
    let old = app.w.profile.cv_file.as_ref().unwrap().id;
    for text in [
        "https://www.linkedin.com/in/example/",
        "MyGreenhouse\nResume\nUpload resume",
        "   ",
    ] {
        paste(&mut app, &ctx, XING);
        press(&mut app, &ctx, TALL, Modifiers::COMMAND, Key::A);
        output(&mut app, &ctx, TALL, vec![Input::Paste(text.into())]);
        press_at(&mut app, &ctx, TALL, "Lebenslauf durch Text ersetzen");
        assert!(app.unfinished_input());
        assert_eq!(app.db.load(app.id)?.profile.cv, "Alter Lebenslauf");
        assert_eq!(app.db.file(old)?, file);
        press_at(&mut app, &ctx, TALL, "Verwerfen");
    }
    Ok(())
}

#[test]
fn a_first_profile_preview_is_not_discarded_by_settings() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = App::new(Store::open(dir.path())?, false)?;
    let ctx = egui::Context::default();
    style(&ctx);
    press_at(&mut app, &ctx, TALL, "Profil einfügen");
    settled(&mut app, &ctx, TALL);
    output(&mut app, &ctx, TALL, vec![Input::Paste(XING.into())]);
    app.open_page(Page::Settings);
    let out = settled(&mut app, &ctx, TALL);
    assert!(find(&out, "Profil anlegen").is_none_or(|b| b.is_disabled()));
    press_at(&mut app, &ctx, TALL, "Zurück zum eingefügten Profil");
    let out = settled(&mut app, &ctx, TALL);
    assert!(find(&out, "Lebenslauftext prüfen").is_some());
    assert!(app.db.profiles()?.is_empty());
    press_at(&mut app, &ctx, TALL, "Verwerfen");
    app.open_page(Page::Settings);
    let out = settled(&mut app, &ctx, TALL);
    assert!(!find(&out, "Profil anlegen").unwrap().is_disabled());
    Ok(())
}
