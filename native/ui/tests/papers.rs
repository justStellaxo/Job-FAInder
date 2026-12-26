//! From the stored CV file to the combined PDF and the unsent e-mail.

use super::shell::{ZOOMED, assert_nothing_cut, demo_app, find, output, press_at, screen, unnamed};
use super::*;
use crate::{documents::pdf, ui::apply::Export};

fn text(bytes: &[u8]) -> String {
    pdf_extract::extract_text_from_mem(bytes).unwrap()
}

/// Everything is on the screen without scrolling.
const TALL: egui::Vec2 = egui::vec2(1180., 4000.);

fn press_named(app: &mut App, ctx: &egui::Context, text: &str) {
    press_at(app, ctx, TALL, text);
}

/// Opens a section, its content is only drawn afterwards.
fn open(app: &mut App, ctx: &egui::Context, title: &str) {
    press_named(app, ctx, title);
    std::thread::sleep(Duration::from_millis(150));
    screen(app, ctx);
}

fn shown(app: &mut App, ctx: &egui::Context) -> Vec<String> {
    output(app, ctx, TALL, vec![]);
    let texts = output(app, ctx, TALL, vec![]).shapes.into_iter();
    texts
        .filter_map(|s| match s.shape {
            Shape::Text(t) => Some(t.galley.text().to_owned()),
            _ => None,
        })
        .collect()
}

#[test]
fn replacing_the_cv_keeps_everything_else() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    let file = dir.path().join("CV.pdf");
    let first = pdf("CV", "Alex Muster\n\nRust und SQL")?;
    std::fs::write(&file, &first)?;
    app.page = Page::Resume;
    app.import_cv(&file);
    finish(&mut app)?;
    let original = app.w.profile.cv_file.clone().unwrap();
    assert_eq!(
        (original.name.as_str(), app.db.file(original.id)?),
        ("CV.pdf", first)
    );

    // All at once, with the passage, and the known jobs are ranked again.
    app.w.profile.query = "Entwickler".into();
    let key = app
        .w
        .entries
        .iter()
        .find(|(_, e)| e.job.title == "Rust Developer")
        .unwrap()
        .0
        .clone();
    let before = app.w.entries[&key].reasons.clone();
    press_named(
        &mut app,
        &ctx,
        "Alle erkannten Kenntnisse bestätigen (2 offen)",
    );
    assert_eq!(app.w.profile.confirmed, ["Rust", "SQL"]);
    assert_ne!(app.w.entries[&key].reasons, before);
    assert_eq!(
        app.db.load(app.id)?.entries[&key].reasons,
        app.w.entries[&key].reasons
    );
    assert!(find(&screen(&mut app, &ctx), "Alle erkannten").is_none());

    let e = app.w.entries.get_mut(&key).unwrap();
    (e.draft, e.letter) = ("Entwurf".into(), "Brief".into());
    app.save(&key)?;
    press_named(&mut app, &ctx, "Lebenslauf ersetzen");
    assert!(find(&screen(&mut app, &ctx), "Neue Datei wählen").is_some());
    let second = dir.path().join("neu.md");
    std::fs::write(&second, "Alex Muster\nRust")?;
    app.import_cv(&second);
    finish(&mut app)?;
    let w = app.db.load(app.id)?;
    assert_eq!(w.profile.cv, "Alex Muster\nRust");
    assert_eq!(w.profile.confirmed, ["Rust", "SQL"]);
    assert_eq!(
        (
            w.entries[&key].draft.as_str(),
            w.entries[&key].letter.as_str()
        ),
        ("Entwurf", "Brief")
    );
    // The old file no longer belongs to the text.
    assert!(w.profile.cv_file.is_none() && app.db.file(original.id).is_err());
    // A confirmation without a source stays visible and can be taken back.
    press_named(&mut app, &ctx, "SQL");
    assert_eq!(app.w.profile.confirmed, ["Rust"]);

    // A file that cannot be read changes nothing.
    std::fs::write(&file, "%PDF-1.4 kaputt")?;
    app.import_cv(&file);
    assert!(finish(&mut app).is_err());
    assert_eq!(app.w.profile.cv, "Alex Muster\nRust");
    Ok(())
}

#[test]
fn deleting_the_cv_deletes_its_file() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    let file = dir.path().join("CV.pdf");
    std::fs::write(&file, pdf("CV", "Rust")?)?;
    app.import_cv(&file);
    finish(&mut app)?;
    let id = app.w.profile.cv_file.clone().unwrap().id;
    app.page = Page::Resume;
    press_named(&mut app, &ctx, "Lebenslauf, Bestätigungen");
    assert!(
        shown(&mut app, &ctx)
            .iter()
            .any(|s| s.contains("Sicherungen enthalten den Lebenslauf weiter"))
    );
    press_named(&mut app, &ctx, "Endgültig löschen");
    assert!(app.db.file(id).is_err());
    let p = app.db.load(app.id)?.profile;
    assert!(p.cv.is_empty() && p.cv_file.is_none());
    Ok(())
}

#[test]
fn letter_bundle_and_mail_draft() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    let c = &mut app.w.profile.contact;
    (c.first, c.last, c.city) = ("Alex".into(), "Müller".into(), "50667 Köln".into());
    let scan = dir.path().join("Zeugnis.pdf");
    std::fs::write(&scan, pdf("Zeugnis", "Zeugnis A")?)?;
    let other = dir.path().join("Kurs.pdf");
    std::fs::write(&other, pdf("Kurs", "Kurs B")?)?;
    let photo = dir.path().join("Foto.jpg");
    std::fs::write(&photo, b"\xff\xd8")?;
    app.add_documents(vec![scan, photo, other]);
    let error = finish(&mut app).unwrap_err().to_string();
    assert!(error.contains("Foto.jpg"), "{error}");
    assert_eq!(app.db.load(app.id)?.profile.documents.len(), 2);

    // The order of the profile is the order in the file.
    app.page = Page::Resume;
    press_named(&mut app, &ctx, "Nach oben: Kurs.pdf");
    let names = |app: &App| -> Vec<String> {
        app.w
            .profile
            .documents
            .iter()
            .map(|d| d.name.clone())
            .collect()
    };
    assert_eq!(names(&app), ["Kurs.pdf", "Zeugnis.pdf"]);

    app.page = Page::Results;
    click(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    app.w.entries.get_mut(&key).unwrap().job.description =
        "Rust und SQL. Bitte mit Zeugnissen und Gehaltsvorstellung.".into();
    open(&mut app, &ctx, "Anschreiben");
    press_named(&mut app, &ctx, "Gerüst für das Anschreiben anlegen");
    let letter = app.db.load(app.id)?.entries[&key].letter.clone();
    assert!(letter.contains("Köln, ") && letter.contains("**Bewerbung als Rust Developer**"));
    app.w.entries.get_mut(&key).unwrap().letter =
        format!("{letter}\n\nIch habe 17 Jahre bei Phantasia gearbeitet und kenne Kafka.");
    app.w.entries.get_mut(&key).unwrap().draft = "Alex Müller\n\nRust".into();
    let shown = shown(&mut app, &ctx);
    let has = |part: &str| shown.iter().any(|s| s.contains(part));
    assert!(has("bitte prüfen: 17 · Phantasia"), "{shown:?}");
    assert!(has("Platzhalter: [Warum diese Stelle"));
    assert!(has("die der Lebenslauf nicht nennt: Kafka"));

    let title = "Verlangte Unterlagen und Anlagen · 0 von 2 vorhanden";
    open(&mut app, &ctx, title);
    app.approved = true;
    press_named(&mut app, &ctx, "Zeugnisse");
    assert!(app.approved);
    press_named(&mut app, &ctx, "Zeugnis.pdf");
    press_named(&mut app, &ctx, "Kurs.pdf");
    assert!(!app.approved);
    let e = &app.db.load(app.id)?.entries[&key];
    assert_eq!(
        (e.ready.as_slice(), e.documents.len()),
        (&["Zeugnisse".to_owned()][..], 2)
    );

    let path = dir.path().join("Mappe.pdf");
    app.export_to(&key, Export::Bundle, path.clone())?;
    finish(&mut app)?;
    let all = text(&std::fs::read(&path)?);
    let at = |part: &str| {
        all.find(part)
            .unwrap_or_else(|| panic!("{part} fehlt in {all}"))
    };
    // Letter, CV, then the certificates in the order of the profile.
    let order = ["Damen und Herren", "Rust\n", "Kurs B", "Zeugnis A"].map(at);
    assert!(order.is_sorted(), "{order:?} {all}");
    assert!(app.status.contains("Seiten 4"), "{}", app.status);
    let e = &app.db.load(app.id)?.entries[&key];
    let version = e.versions.last().unwrap();
    assert!(version.text.contains("Phantasia") && version.text.contains("Kurs.pdf, Zeugnis.pdf"));

    app.approved = true;
    open(&mut app, &ctx, "E-Mail-Entwurf");
    let path = dir.path().join("Entwurf.eml");
    app.apply.mail.as_mut().unwrap().to = "a@example.org, b@example.org".into();
    assert!(app.export_to(&key, Export::Mail, path.clone()).is_err());
    app.apply.mail.as_mut().unwrap().to = "jobs@example.org".into();
    app.export_to(&key, Export::Mail, path.clone())?;
    finish(&mut app)?;
    let mail = std::fs::read_to_string(&path)?;
    assert!(mail.starts_with("X-Unsent: 1\r\nTo: jobs@example.org\r\n"));
    assert!(mail.contains("filename=\"Bewerbung_Mueller_Nordlicht-Beispiel-GmbH.pdf\""));
    assert_eq!(app.apply.mail.as_ref().unwrap().saved.as_ref(), Some(&path));

    // Everything is open now: names for screen readers, nothing cut at the smallest size.
    app.apply.mail.as_mut().unwrap().saved = Some(path);
    assert_eq!(unnamed(&screen(&mut app, &ctx)), vec![]);
    for page in [None, Some(Page::Resume)] {
        if let Some(page) = page {
            app.select(None);
            app.page = page;
        }
        output(&mut app, &ctx, ZOOMED, vec![]);
        let out = output(&mut app, &ctx, ZOOMED, vec![]);
        assert_nothing_cut(&out, &format!("{page:?}"));
    }
    Ok(())
}

#[test]
fn answers_and_exports_stay_with_their_job() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    click(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    app.w.entries.get_mut(&key).unwrap().draft = "Müller **Rust**".into();
    for (format, file) in [("PDF", "a.pdf"), ("Word", "a.docx"), ("Text", "a.txt")] {
        let path = dir.path().join(file);
        app.export_to(&key, Export::Draft(format), path.clone())?;
        assert!(cv::read(&path)?.contains("Müller"));
        app.w.entries.get_mut(&key).unwrap().letter = "Brief **Köln**".into();
        app.export_to(&key, Export::Letter(format), path.clone())?;
        assert_eq!(cv::read(&path)?, "Brief Köln");
    }
    app.w.entries.get_mut(&key).unwrap().draft = "Später geändert".into();
    let e = &app.w.entries[&key];
    assert_eq!(
        (e.versions.len(), e.versions[0].text.as_str()),
        (6, "Müller **Rust**")
    );

    let e = app.w.entries.get_mut(&key).unwrap();
    e.interview = "Stand heute\nFrage".into();
    app.select(None);
    click(&mut app, &ctx, "Rust Developer");
    assert!(
        find(
            &screen(&mut app, &ctx),
            "Gespeicherte KI-Gesprächsvorbereitung"
        )
        .is_some()
    );
    press_named(&mut app, &ctx, "Antwort löschen");
    assert!(app.db.load(app.id)?.entries[&key].interview.is_empty());
    Ok(())
}
