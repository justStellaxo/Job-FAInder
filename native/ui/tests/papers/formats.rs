use super::*;
use std::{fs, path::Path};

fn approved(dir: &Path) -> Result<(App, String)> {
    let (mut app, ctx) = demo_app(dir)?;
    click(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    let e = app.w.entries.get_mut(&key).unwrap();
    e.draft = "Beispiel".into();
    e.letter = "Mit freundlichen Grüßen".into();
    e.mail_draft = Some(MailDraft {
        to: "team@example.org".into(),
        subject: "Bewerbung".into(),
        body: "Guten Tag".into(),
    });
    app.save(&key)?;
    press_named(&mut app, &ctx, "Ich habe die Unterlagen");
    assert!(app.approved);
    Ok((app, key))
}

#[test]
fn mismatched_formats_leave_the_target_and_application_history_untouched() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, key) = approved(dir.path())?;
    let before = app.w.entries[&key].activity.len();
    for (export, name, suffix) in [
        (Export::Letter("PDF"), "Brief.txt", ".pdf"),
        (Export::Letter("Text"), "Brief.pdf", ".txt"),
        (Export::Draft("Word"), "Lebenslauf.md", ".docx"),
        (Export::Draft("Markdown"), "Lebenslauf.docx", ".md"),
        (Export::Bundle, "Mappe.eml", ".pdf"),
        (Export::Mail, "Entwurf.pdf", ".eml"),
    ] {
        let path = dir.path().join(name);
        fs::write(&path, "Vorher")?;
        let err = app.export_to(&key, export, path.clone()).unwrap_err();
        assert!(err.to_string().contains(suffix), "{err}");
        assert_eq!(fs::read_to_string(path)?, "Vorher");
        assert!(app.pending.is_none() && app.apply.saved_mail.is_none());
    }
    let stored = app.db.load(app.id)?;
    for e in [&app.w.entries[&key], &stored.entries[&key]] {
        assert!(e.versions.is_empty());
        assert_eq!(e.activity.len(), before);
    }
    Ok(())
}

#[test]
fn approved_format_determines_the_written_and_archived_file_and_log() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, key) = approved(dir.path())?;
    for (export, name, saved, label, prefix) in [
        (
            Export::Letter("PDF"),
            "Brief",
            "Brief.pdf",
            "Anschreiben als PDF exportiert",
            "%PDF-",
        ),
        (
            Export::Draft("Word"),
            "CV.DoCx",
            "CV.DoCx",
            "Lebenslauf als Word exportiert",
            "PK",
        ),
        (
            Export::Draft("Markdown"),
            "CV.markdown",
            "CV.markdown",
            "Lebenslauf als Markdown exportiert",
            "Beispiel",
        ),
        (
            Export::Letter("Text"),
            "Brief.TEXT",
            "Brief.TEXT",
            "Anschreiben als Text exportiert",
            "Mit freundlichen Grüßen",
        ),
        (
            Export::Bundle,
            "Mappe",
            "Mappe.pdf",
            "Bewerbungsmappe exportiert",
            "%PDF-",
        ),
        (
            Export::Mail,
            "Entwurf",
            "Entwurf.eml",
            "E-Mail-Entwurf mit Bewerbungsmappe erstellt",
            "X-Unsent: 1\r\n",
        ),
    ] {
        let selected = dir.path().join(name);
        app.export_to(&key, export, selected.clone())?;
        finish(&mut app)?;
        if name != saved {
            assert!(!selected.exists());
        }
        let bytes = fs::read(dir.path().join(saved))?;
        assert!(bytes.starts_with(prefix.as_bytes()), "{name}");
        let stored = app.db.load(app.id)?;
        let entry = &stored.entries[&key];
        let version = entry.versions.last().unwrap();
        assert_eq!(version.label, label);
        assert_eq!(entry.activity.last().unwrap().text, label);
        let file = version.file.as_ref().unwrap();
        assert_eq!(file.name, saved);
        assert_eq!(app.db.version_file(app.id, file)?, bytes);
    }
    assert_eq!(app.checked_mail_path(&key)?, dir.path().join("Entwurf.eml"));
    Ok(())
}

#[test]
fn automatic_suffix_never_overwrites_a_file_even_during_bundle_creation() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, key) = approved(dir.path())?;
    let selected = dir.path().join("Mappe");
    let target = selected.with_extension("pdf");
    fs::write(&target, "Vorher")?;
    assert!(
        app.export_to(&key, Export::Letter("PDF"), selected)
            .is_err()
    );
    assert_eq!(fs::read_to_string(&target)?, "Vorher");
    let selected = dir.path().join("Neue Mappe");
    let target = selected.with_extension("pdf");
    app.export_to(&key, Export::Bundle, selected.clone())?;
    // The worker cannot publish until the main thread receives its result.
    fs::write(&target, "Inzwischen angelegt")?;
    assert!(finish(&mut app).is_err());
    assert!(!selected.exists());
    assert_eq!(fs::read_to_string(&target)?, "Inzwischen angelegt");
    assert!(app.w.entries[&key].versions.is_empty());
    assert!(app.db.load(app.id)?.entries[&key].versions.is_empty());
    Ok(())
}

#[test]
fn reports_calendar_tables_and_backups_enforce_the_requested_format() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, _) = demo_app(dir.path())?;
    let wrong = dir.path().join("Privat.txt");
    fs::write(&wrong, "Vorher")?;
    assert!(cv::export_as(&wrong, "pdf", "Bericht").is_err());
    assert!(data::write_csv(&wrong, "Tabelle").is_err());
    assert!(App::write_calendar(&wrong, "Termin").is_err());
    assert!(app.create_backup(&wrong).is_err());
    assert_eq!(fs::read_to_string(wrong)?, "Vorher");
    let path = dir.path().join("Ausgabe");
    cv::export_as(&path, "docx", "Bericht")?;
    assert_eq!(cv::read(&path.with_extension("docx"))?, "Bericht");
    App::write_calendar(&path, "Termin")?;
    assert_eq!(fs::read_to_string(path.with_extension("ics"))?, "Termin");
    app.export_csv(&path, true)?;
    finish(&mut app)?;
    assert!(fs::read_to_string(path.with_extension("csv"))?.contains("Rust Developer"));
    app.create_backup(&path)?;
    finish(&mut app)?;
    assert!(fs::read(path.with_extension("sqlite3"))?.starts_with(b"SQLite format 3"));
    assert!(!path.exists());
    Ok(())
}

#[test]
fn newly_named_outputs_are_still_new_only_when_the_worker_finishes() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, key) = approved(dir.path())?;
    let target = dir.path().join("Bewerbung.pdf");
    app.export_to(&key, Export::Bundle, target.clone())?;
    fs::write(&target, "Anderes Programm")?;
    assert!(finish(&mut app).is_err());
    assert_eq!(fs::read_to_string(&target)?, "Anderes Programm");
    assert!(app.db.load(app.id)?.entries[&key].versions.is_empty());
    app.export_to(&key, Export::Bundle, target.clone())?;
    finish(&mut app)?;
    assert!(fs::read(&target)?.starts_with(b"%PDF-"));
    Ok(())
}

#[test]
fn naming_a_directory_never_creates_a_sibling_file() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let target = dir.path().join("Nachweis");
    fs::create_dir(&target)?;
    assert!(cv::export_as(&target, "pdf", "Text").is_err());
    assert!(!target.with_extension("pdf").exists());
    Ok(())
}
