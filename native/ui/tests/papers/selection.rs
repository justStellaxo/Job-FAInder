//! The approval only covers documents that were selected and reviewed.
use super::*;

const APPROVE: &str = "Ich habe die Unterlagen";
const ORIGINAL: &str = "In der Mappe das Original-PDF";
const LATER: &str = "E-Mail später prüfen";

#[test]
fn the_selected_original_leaves_the_unfinished_draft_out_of_every_output() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    click(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    let original = app
        .db
        .add_file(app.id, "Original.pdf", &pdf("CV", "Originalfassung SQL")?)?;
    app.w.profile.cv_file = Some(original);
    app.persist_profile()?;
    let e = app.w.entries.get_mut(&key).unwrap();
    e.draft = "Ungeprüft [Projekt ergänzen]".into();
    e.letter = "Mit freundlichen Grüßen".into();
    app.save(&key)?;
    assert!(find(&screen(&mut app, &ctx), APPROVE).is_none());
    press_named(&mut app, &ctx, ORIGINAL);
    let lines = shown(&mut app, &ctx).join("\n");
    let summary = lines.split_once("Prüfen und ausgeben").unwrap().1;
    assert!(summary.contains("Lebenslauf (Original-PDF) · Original.pdf"));
    assert!(!summary.contains("[Projekt ergänzen]"), "{summary}");
    app.w.entries.get_mut(&key).unwrap().letter = "Ich habe einen Master.".into();
    assert!(find(&screen(&mut app, &ctx), APPROVE).is_none());
    press_named(&mut app, &ctx, "Aussage 1 bestätigen · Master");
    press_named(&mut app, &ctx, APPROVE);
    assert!(app.approved);
    for label in [
        "Lebenslauf als Word",
        "Lebenslauf als PDF",
        "Lebenslauf als Text",
    ] {
        assert!(find(&screen(&mut app, &ctx), label).is_none(), "{label}");
    }
    let leak = dir.path().join("Entwurf.docx");
    assert!(
        app.export_to(&key, Export::Draft("Word"), leak.clone())
            .is_err()
    );
    assert!(!leak.exists() && app.w.entries[&key].versions.is_empty());
    let path = dir.path().join("Fertig.pdf");
    app.export_to(&key, Export::Bundle, path.clone())?;
    finish(&mut app)?;
    let result = text(&std::fs::read(path)?);
    assert!(
        result.contains("Originalfassung SQL")
            && result.contains("Master")
            && !result.contains("Projekt ergänzen")
    );
    assert_eq!(
        app.db.load(app.id)?.entries[&key].draft,
        "Ungeprüft [Projekt ergänzen]"
    );
    press_named(&mut app, &ctx, ORIGINAL);
    assert!(!app.approved && find(&screen(&mut app, &ctx), APPROVE).is_none());
    Ok(())
}

#[test]
fn postponing_the_mail_never_includes_it_in_the_packet_or_releases_the_eml() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    click(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    let e = app.w.entries.get_mut(&key).unwrap();
    e.letter = "Mit freundlichen Grüßen".into();
    e.mail_draft = Some(MailDraft {
        to: "test@example.invalid".into(),
        subject: "Bewerbung".into(),
        body: "Ich habe einen Master.".into(),
    });
    app.save(&key)?;
    assert!(find(&screen(&mut app, &ctx), APPROVE).is_none());
    press_named(&mut app, &ctx, LATER);
    assert!(!app.approved);
    let view = shown(&mut app, &ctx).join("\n");
    assert!(view.contains("E-Mail bleibt als Entwurf") && !view.contains("E-Mail an test@"));
    assert!(!view.contains("Aussage 1 bestätigen · Master"));
    press_named(&mut app, &ctx, APPROVE);
    open(&mut app, &ctx, "E-Mail-Entwurf");
    assert!(app.approved);
    let out = screen(&mut app, &ctx);
    assert!(find(&out, "Text der E-Mail").is_some());
    assert!(find(&out, "E-Mail-Entwurf speichern").is_none());
    let file = dir.path().join("versuch.eml");
    assert!(app.export_to(&key, Export::Mail, file.clone()).is_err());
    assert!(!file.exists() && app.checked_mail_path(&key).is_err());
    let path = dir.path().join("Bewerbung.pdf");
    app.export_to(&key, Export::Bundle, path.clone())?;
    finish(&mut app)?;
    assert!(!text(&std::fs::read(path)?).contains("Master"));
    assert_eq!(
        app.db.load(app.id)?.entries[&key]
            .mail_draft
            .as_ref()
            .unwrap()
            .body,
        "Ich habe einen Master."
    );
    press_named(&mut app, &ctx, LATER);
    assert!(!app.approved);
    assert!(find(&screen(&mut app, &ctx), APPROVE).is_none());
    press_named(&mut app, &ctx, "Aussage 1 bestätigen · Master");
    press_named(&mut app, &ctx, APPROVE);
    app.export_to(&key, Export::Mail, file.clone())?;
    finish(&mut app)?;
    assert_eq!(app.checked_mail_path(&key)?, file);
    press_named(&mut app, &ctx, LATER);
    assert!(!app.approved && app.checked_mail_path(&key).is_err());
    Ok(())
}
