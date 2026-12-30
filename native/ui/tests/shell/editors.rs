//! Use a single live egui session, just as a person switching profiles would.
use super::*;

const TALL: Vec2 = egui::vec2(1180., 5000.);

fn type_in(app: &mut App, ctx: &egui::Context, field: &str, chars: &str) {
    press_at(app, ctx, TALL, field);
    assert!(typing(ctx), "{field} needs focus");
    for c in chars.chars() {
        output(app, ctx, TALL, vec![Input::Text(c.to_string())]);
    }
}

fn undo_in(app: &mut App, ctx: &egui::Context, field: &str) {
    press_at(app, ctx, TALL, field);
    assert!(typing(ctx), "{field} needs focus");
    press(app, ctx, TALL, Modifiers::COMMAND, Key::Z);
}

#[test]
fn the_next_letter_still_goes_into_the_draft_after_the_copy_button_disappears() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    press_at(&mut app, &ctx, TALL, "Rust Developer");
    let key = app.selected.clone().unwrap();
    type_in(&mut app, &ctx, "Eigener Entwurf", "Berlin");
    app.finish_typing();
    assert_eq!(app.db.load(app.id)?.entries[&key].draft, "Berlin");
    assert!(!app.approved);
    Ok(())
}

#[test]
fn the_cover_letter_keeps_focus_when_the_intro_disappears() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    ctx.style_mut(|s| s.animation_time = 0.);
    press_at(&mut app, &ctx, TALL, "Rust Developer");
    let key = app.selected.clone().unwrap();
    press_at(&mut app, &ctx, TALL, "Anschreiben");
    type_in(&mut app, &ctx, "Text des Anschreibens", "Guten Tag");
    app.finish_typing();
    assert_eq!(app.db.load(app.id)?.entries[&key].letter, "Guten Tag");
    assert!(!app.approved);
    Ok(())
}

#[test]
fn undo_cannot_move_a_first_name_between_profiles() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = App::new(Store::open(dir.path())?, false)?;
    let ctx = egui::Context::default();
    style(&ctx);
    app.new_name = "Nord".into();
    app.create()?;
    let first = app.id;
    app.w.profile.contact.first = "Anna".into();
    app.persist_profile()?;
    app.open_page(Page::Resume);
    press_at(&mut app, &ctx, TALL, "Zum Kontakt");
    press_at(&mut app, &ctx, TALL, "Vorname");
    assert!(typing(&ctx));
    app.new_name = "Süd".into();
    app.create()?;
    app.open_page(Page::Resume);
    press_at(&mut app, &ctx, TALL, "Zum Kontakt");
    undo_in(&mut app, &ctx, "Vorname");
    assert_eq!(app.db.load(first)?.profile.contact.first, "Anna");
    assert!(app.w.profile.contact.first.is_empty());
    assert!(app.db.load(app.id)?.profile.contact.first.is_empty());
    Ok(())
}

#[test]
fn undo_does_not_transfer_content_between_two_openings() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    app.w.profile.cv.clear();
    app.persist_profile()?;
    let mut keys = app
        .w
        .entries
        .keys()
        .take(2)
        .cloned()
        .collect::<Vec<_>>()
        .into_iter();
    let a = keys.next().unwrap();
    let b = keys.next().unwrap();
    app.w.entries.get_mut(&a).unwrap().draft = "Unterlagen für A".into();
    app.save(&a)?;
    app.select(Some(a.clone()));
    press_at(&mut app, &ctx, TALL, "Eigener Entwurf");
    assert!(typing(&ctx));
    app.select(Some(b.clone()));
    undo_in(&mut app, &ctx, "Eigener Entwurf");
    let after = app.db.load(app.id)?;
    assert_eq!(after.entries[&a].draft, "Unterlagen für A");
    assert!(after.entries[&b].draft.is_empty());
    Ok(())
}

#[test]
fn removing_a_session_key_cannot_be_undone_from_the_empty_input() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    app.token = "Test ohne Zugang".into();
    app.open_page(Page::Settings);
    press_at(&mut app, &ctx, TALL, "API-Schlüssel");
    assert!(typing(&ctx));
    press_at(&mut app, &ctx, TALL, "Schlüssel entfernen");
    assert!(app.token.is_empty());
    undo_in(&mut app, &ctx, "API-Schlüssel");
    assert!(app.token.is_empty());
    assert!(!app.busy());
    Ok(())
}

#[test]
fn undo_cannot_restore_an_erased_application_draft_in_the_same_profile() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    app.w.profile.cv.clear();
    app.persist_profile()?;
    let k = app.w.entries.keys().next().unwrap().clone();
    app.w.entries.get_mut(&k).unwrap().draft = "Frühere Angaben".into();
    app.save(&k)?;
    app.select(Some(k.clone()));
    press_at(&mut app, &ctx, TALL, "Eigener Entwurf");
    assert!(typing(&ctx));
    app.open_page(Page::Resume);
    press_at(
        &mut app,
        &ctx,
        TALL,
        "Bestätigungen, alle Entwürfe und Anschreiben entfernen",
    );
    press_at(&mut app, &ctx, TALL, "Endgültig löschen");
    assert!(app.db.load(app.id)?.entries[&k].draft.is_empty());
    app.open_page(Page::Results);
    app.select(Some(k.clone()));
    undo_in(&mut app, &ctx, "Eigener Entwurf");
    assert!(app.db.load(app.id)?.entries[&k].draft.is_empty());
    Ok(())
}

#[test]
fn replacing_a_profile_with_the_same_number_clears_input_history() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    let backup = dir.path().join("Vorname.sqlite3");
    let id = app.id;
    app.db.backup(&backup)?;
    app.w.profile.contact.first = "Anna".into();
    app.persist_profile()?;
    app.open_page(Page::Resume);
    press_at(&mut app, &ctx, TALL, "Zum Kontakt");
    press_at(&mut app, &ctx, TALL, "Vorname");
    assert!(typing(&ctx));
    app.open_page(Page::Settings);
    app.check_backup(&backup)?;
    finish(&mut app)?;
    press_at(
        &mut app,
        &ctx,
        TALL,
        "Aktuelle Daten durch diese Sicherung ersetzen",
    );
    press_at(&mut app, &ctx, TALL, "Jetzt wiederherstellen");
    finish(&mut app)?;
    assert_eq!(id, app.id);
    assert!(app.w.profile.contact.first.is_empty());
    app.open_page(Page::Resume);
    press_at(&mut app, &ctx, TALL, "Zum Kontakt");
    undo_in(&mut app, &ctx, "Vorname");
    assert!(app.db.load(app.id)?.profile.contact.first.is_empty());
    Ok(())
}

#[test]
fn document_names_do_not_jump_when_the_list_is_reordered() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    app.db
        .add_document(app.id, &mut app.w.profile, "Eins.pdf", b"A")?;
    app.db
        .add_document(app.id, &mut app.w.profile, "Zwei.pdf", b"B")?;
    app.open_page(Page::Resume);
    press_at(&mut app, &ctx, TALL, "Anlagen (2)");
    press_at(&mut app, &ctx, TALL, "Anlage 1");
    assert!(typing(&ctx));
    press_at(&mut app, &ctx, TALL, "Nach unten: Eins.pdf");
    assert_eq!(app.w.profile.documents[0].name, "Zwei.pdf");
    undo_in(&mut app, &ctx, "Anlage 1");
    let stored = app.db.load(app.id)?;
    assert_eq!(stored.profile.documents[0].name, "Zwei.pdf");
    assert_eq!(stored.profile.documents[1].name, "Eins.pdf");
    Ok(())
}

#[test]
fn removing_a_contact_cannot_reinsert_the_name_on_the_next_contact() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    ctx.style_mut(|s| s.animation_time = 0.);
    let k = app.w.entries.keys().next().unwrap().clone();
    app.w.entries.get_mut(&k).unwrap().people.push(Person {
        name: "Vorher".into(),
        ..Default::default()
    });
    app.save(&k)?;
    app.select(Some(k.clone()));
    press_at(&mut app, &ctx, TALL, "Kontakte und Termine");
    press_at(&mut app, &ctx, TALL, "Name");
    assert!(typing(&ctx));
    press_at(&mut app, &ctx, TALL, "Kontakt entfernen");
    press_at(&mut app, &ctx, TALL, "Kontakt hinzufügen");
    undo_in(&mut app, &ctx, "Name");
    let stored = app.db.load(app.id)?;
    assert_eq!(stored.entries[&k].people.len(), 1);
    assert!(stored.entries[&k].people[0].name.is_empty());
    Ok(())
}

#[test]
fn undo_in_the_current_editor_remains_available_and_local() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    app.open_page(Page::Resume);
    press_at(&mut app, &ctx, TALL, "Zum Kontakt");
    type_in(&mut app, &ctx, "Vorname", "Alex");
    assert_eq!(app.w.profile.contact.first, "Alex");
    press(&mut app, &ctx, TALL, Modifiers::COMMAND, Key::Z);
    app.finish_typing();
    assert!(app.db.load(app.id)?.profile.contact.first.is_empty());
    press(&mut app, &ctx, TALL, Modifiers::COMMAND, Key::Y);
    app.finish_typing();
    assert_eq!(app.db.load(app.id)?.profile.contact.first, "Alex");
    Ok(())
}

#[test]
fn cancelling_the_optional_ai_panel_keeps_the_draft_undo_history() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    press_at(&mut app, &ctx, TALL, "Rust Developer");
    let key = app.selected.clone().unwrap();
    type_in(&mut app, &ctx, "Eigener Entwurf", "Berlin");
    press_at(&mut app, &ctx, TALL, "Lebenslauf mit KI anpassen");
    press_at(&mut app, &ctx, TALL, "Abbrechen");
    assert_eq!(app.db.load(app.id)?.entries[&key].draft, "Berlin");
    undo_in(&mut app, &ctx, "Eigener Entwurf");
    app.finish_typing();
    assert_ne!(app.db.load(app.id)?.entries[&key].draft, "Berlin");
    Ok(())
}
