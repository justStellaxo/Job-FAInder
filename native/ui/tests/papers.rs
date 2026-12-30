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
    press_named(&mut app, &ctx, "Anlagen (2)");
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
    app.w.entries.get_mut(&key).unwrap().draft =
        "Alex Müller\n\nRust\n\nWeitere praktische Erfahrung".into();
    let shown = shown(&mut app, &ctx);
    let has = |part: &str| shown.iter().any(|s| s.contains(part));
    assert!(has("bitte prüfen: 17 · Phantasia"), "{shown:?}");
    assert!(has("Platzhalter: [Warum diese Stelle"));
    assert!(has("die der Lebenslauf nicht nennt: Kafka"));

    // Finish the letter before approving any of its claims.
    assert!(find(&screen(&mut app, &ctx), "Ich habe die Unterlagen").is_none());
    let letter = &mut app.w.entries.get_mut(&key).unwrap().letter;
    for open in documents::placeholders(letter) {
        *letter = letter.replace(&open, "");
    }
    for i in 1..=5 {
        press_named(&mut app, &ctx, &format!("Aussage {i} bestätigen"));
    }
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
    press_named(&mut app, &ctx, "Ich habe die Unterlagen");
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
    app.w
        .entries
        .get_mut(&key)
        .unwrap()
        .mail_draft
        .as_mut()
        .unwrap()
        .to = "a@example.org, b@example.org".into();
    assert!(app.export_to(&key, Export::Mail, path.clone()).is_err());
    app.w
        .entries
        .get_mut(&key)
        .unwrap()
        .mail_draft
        .as_mut()
        .unwrap()
        .to = "jobs@example.org".into();
    app.export_to(&key, Export::Mail, path.clone())?;
    finish(&mut app)?;
    let mail = std::fs::read_to_string(&path)?;
    assert!(mail.starts_with("X-Unsent: 1\r\nTo: jobs@example.org\r\n"));
    assert!(mail.contains("filename=\"Bewerbung_Mueller_Nordlicht-Beispiel-GmbH.pdf\""));
    assert_eq!(app.apply.saved_mail.as_ref(), Some(&path));
    let saved = app.db.load(app.id)?;
    let v = saved.entries[&key].versions.last().unwrap();
    assert_eq!(
        app.db.version_file(app.id, v.file.as_ref().unwrap())?,
        mail.as_bytes()
    );

    // Everything is open now: names for screen readers, nothing cut at the smallest size.
    app.apply.saved_mail = Some(path);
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
    press_named(&mut app, &ctx, "Aussage 1 bestätigen");
    press_named(&mut app, &ctx, "Ich habe die Unterlagen");
    for (format, file) in [("PDF", "a.pdf"), ("Word", "a.docx"), ("Text", "a.txt")] {
        let path = dir.path().join(file);
        app.export_to(&key, Export::Draft(format), path.clone())?;
        assert!(cv::read(&path)?.contains("Müller"));
        app.w.entries.get_mut(&key).unwrap().letter = "Brief **Köln**".into();
        if format == "PDF" {
            press_named(&mut app, &ctx, "Aussage 1 bestätigen");
            press_named(&mut app, &ctx, "Aussage 2 bestätigen");
            press_named(&mut app, &ctx, "Ich habe die Unterlagen");
        }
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
    press_named(&mut app, &ctx, "Gesprächsvorbereitung löschen");
    assert!(app.db.load(app.id)?.entries[&key].interview.is_empty());
    Ok(())
}

#[test]
fn only_personal_claims_outside_the_cv_need_separate_checks() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    click(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    let e = app.w.entries.get_mut(&key).unwrap();
    e.job.description = "Master und 5 Jahre Erfahrung mit Rust gesucht.".into();
    e.letter = "Den Master und die 5 Jahre erfülle ich. Ich nutze Rust. Ich kenne Kafka.".into();
    let texts = shown(&mut app, &ctx);
    let has = |needle: &str| texts.iter().any(|s| s.contains(needle));
    assert!(
        has("Nur in der Anzeige, bei dir nicht belegt: 5 · Master"),
        "{texts:?}"
    );
    assert!(has(
        "5 · Nur in der Anzeige „Master und 5 Jahre Erfahrung mit Rust gesucht.“"
    ));
    assert!(has("Rust · Eigene Angabe im Lebenslauf „Rust und SQL“"));
    assert!(has("Aussage 3 bestätigen · Kafka"));
    assert!(!has("bestätigen · Rust"));
    let path = dir.path().join("Brief.docx");
    for i in 1..=3 {
        assert!(find(&screen(&mut app, &ctx), "Ich habe die Unterlagen").is_none());
        assert!(
            app.export_to(&key, Export::Letter("Word"), path.clone())
                .is_err()
        );
        assert!(!path.exists());
        press_named(&mut app, &ctx, &format!("Aussage {i} bestätigen"));
    }
    press_named(&mut app, &ctx, "Ich habe die Unterlagen");
    assert!(app.approved);
    app.w.profile.confirmed.push("Rust".into());
    let texts = shown(&mut app, &ctx);
    assert!(!app.approved);
    assert!(
        texts
            .iter()
            .any(|s| s.contains("Rust · Im Profil bestätigt · Lebenslauf „Rust und SQL“"))
    );
    assert!(
        !texts
            .iter()
            .any(|s| s.contains("Rust · Eigene Angabe im Lebenslauf"))
    );
    Ok(())
}

#[test]
fn a_rephrased_disputed_claim_blocks_export_until_reviewed_separately() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    app.w.profile.cv = "Keine Erfahrung mit Rust.\nIch arbeite mit Rust.".into();
    app.w.profile.confirmed = vec!["Rust".into()];
    click(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    app.w.entries.get_mut(&key).unwrap().letter = "Ich nutze Rust.".into();
    let path = dir.path().join("Brief.docx");
    let texts = shown(&mut app, &ctx);
    assert!(texts.iter().any(|s| {
        s.contains("Bestätige die Aussage nur, wenn sie aktuell stimmt. Sonst ändere den Text.")
    }));
    assert!(
        texts
            .iter()
            .any(|s| s.contains("Aussage 1 bestätigen · Rust"))
    );
    assert!(find(&screen(&mut app, &ctx), "Ich habe die Unterlagen").is_none());
    assert!(
        app.export_to(&key, Export::Letter("Word"), path.clone())
            .is_err()
    );
    assert!(!path.exists());
    press_named(&mut app, &ctx, "Aussage 1 bestätigen · Rust");
    press_named(&mut app, &ctx, "Ich habe die Unterlagen");
    assert!(app.approved);
    app.export_to(&key, Export::Letter("Word"), path.clone())?;
    finish(&mut app)?;
    assert!(path.exists());
    app.w.profile.cv.push_str("\nWeitere Angaben.");
    let texts = shown(&mut app, &ctx);
    assert!(!app.approved);
    assert!(
        texts
            .iter()
            .any(|s| s.contains("Aussage 1 bestätigen · Rust"))
    );
    assert!(find(&screen(&mut app, &ctx), "Ich habe die Unterlagen").is_none());
    Ok(())
}

#[test]
fn new_figure_and_degree_are_blocked_even_if_the_general_box_was_checked() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    click(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    app.w.entries.get_mut(&key).unwrap().draft = "Master mit 45 Projekten".into();
    let texts = shown(&mut app, &ctx);
    assert!(
        texts
            .iter()
            .any(|s| s.contains("bitte prüfen: 45 · Master"))
    );
    for i in 1..=2 {
        app.approved = true;
        let path = dir.path().join("cv.docx");
        assert!(
            app.export_to(&key, Export::Draft("Word"), path.clone())
                .is_err()
        );
        assert!(!path.exists());
        press_named(&mut app, &ctx, &format!("Aussage {i} bestätigen"));
    }
    assert!(find(&screen(&mut app, &ctx), "Ich habe die Unterlagen").is_some());
    Ok(())
}

#[test]
fn the_manual_comparison_distinguishes_goals_from_personal_skills_and_keeps_the_original()
-> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    app.w.profile.cv = "Ich möchte Rust lernen.".into();
    app.w.profile.confirmed = vec!["Rust".into()];
    click(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    let texts = shown(&mut app, &ctx);
    assert!(
        texts
            .iter()
            .any(|s| s.contains("Erwähnt, aber nicht als eigene Kenntnis belegt"))
    );
    assert!(!texts.iter().any(|s| s.contains("Belegte Passagen")));
    assert!(
        !texts
            .iter()
            .any(|s| s.contains("Eigene Angaben im Lebenslauf"))
    );
    press_named(&mut app, &ctx, "Vollständigen CV als Entwurf übernehmen");
    assert_eq!(app.db.load(app.id)?.entries[&key].draft, app.w.profile.cv);
    assert!(find(&screen(&mut app, &ctx), "Aussage 1 bestätigen").is_none());
    assert_eq!(app.w.profile.confirmed, ["Rust"]);
    Ok(())
}

#[test]
fn a_personal_source_can_be_selected_without_copying_someone_elses_skills() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    app.w.profile.cv =
        "Aufgaben meiner Kollegen:\n• Programme in Rust\n\nIch nutze Rust für Berichte.".into();
    click(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    let texts = shown(&mut app, &ctx);
    assert!(
        texts
            .iter()
            .any(|s| s.contains("Eigene Angaben im Lebenslauf"))
    );
    open(&mut app, &ctx, "Belegte Passagen");
    let texts = shown(&mut app, &ctx);
    assert!(!texts.iter().any(|s| s.contains("Programme in Rust")));
    press_named(&mut app, &ctx, "Passage übernehmen");
    assert_eq!(
        app.db.load(app.id)?.entries[&key].draft,
        "Ich nutze Rust für Berichte."
    );
    Ok(())
}

#[test]
fn cv_passages_and_whole_copies_require_only_the_general_document_review() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    app.w.profile.confirmed.push("Rust".into());
    click(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    open(&mut app, &ctx, "Belegte Passagen");
    press_named(&mut app, &ctx, "Passage übernehmen");
    let e = &app.db.load(app.id)?.entries[&key];
    assert!(e.draft.contains("Rust und SQL"));
    assert!(find(&screen(&mut app, &ctx), "Aussage 1 bestätigen").is_none());
    app.w.entries.get_mut(&key).unwrap().draft.clear();
    press_named(&mut app, &ctx, "Vollständigen CV als Entwurf übernehmen");
    app.w.entries.get_mut(&key).unwrap().letter = "Rust und SQL".into();
    assert!(
        shown(&mut app, &ctx)
            .iter()
            .any(|s| s.contains("Wörtlich aus dem Lebenslauf „Rust und SQL“"))
    );
    let out = screen(&mut app, &ctx);
    assert!(find(&out, "Aussage 1 bestätigen").is_none());
    assert!(find(&out, "Ich habe die Unterlagen").is_some());
    assert!(find(&out, "Lebenslauf als Word").is_none());
    press_named(&mut app, &ctx, "Ich habe die Unterlagen");
    let path = dir.path().join("Original.docx");
    app.export_to(&key, Export::Draft("Word"), path.clone())?;
    assert_eq!(cv::read(&path)?, app.w.profile.cv);
    assert_eq!(app.w.profile.confirmed, ["Rust"]);
    // The ranking choice is not proof after that passage is removed from the CV.
    app.w.profile.cv = "Beispiel\nSQL".into();
    let out = screen(&mut app, &ctx);
    assert!(!app.approved);
    assert!(find(&out, "Aussage 1 bestätigen · Rust").is_some());
    assert!(find(&out, "Ich habe die Unterlagen").is_none());
    assert!(find(&out, "Lebenslauf als Word").is_none());
    Ok(())
}

#[test]
fn review_previews_the_actual_pdf_order_and_names_before_approval() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    click(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    app.w.profile.contact.last = "Muster".into();
    let original = app
        .db
        .add_file(app.id, "Mein CV.pdf", &pdf("CV", "Eigene Fassung")?)?;
    app.w.profile.cv_file = Some(original);
    let mut ids = Vec::new();
    for name in ["Kurs", "Zwischenzeugnis", "Diplom"] {
        let file = app
            .db
            .add_file(app.id, &format!("{name}.pdf"), &pdf(name, name)?)?;
        ids.push(file.id);
        app.w.profile.documents.push(file);
    }
    app.persist_profile()?;
    let e = app.w.entries.get_mut(&key).unwrap();
    e.job.details.email = "jobs@example.invalid".into();
    e.job.description = "Bitte die Zeugnisse beilegen.".into();
    e.letter = "Mit freundlichen Grüßen".into();
    e.ready.push("Zeugnisse".into());
    e.documents = vec![ids[2], ids[0]];
    let text = shown(&mut app, &ctx).join("\n");
    let parts = text.split_once("Prüfen und ausgeben").unwrap().1;
    let before = parts.split_once("Ich habe die Unterlagen").unwrap().0;
    for value in [
        "Rust Developer",
        "Nordlicht Beispiel GmbH",
        "Bewerbung_Muster_Nordlicht-Beispiel-GmbH.pdf",
        "E-Mail an jobs@example.invalid",
        "1. Anschreiben",
        "2. Lebenslauf (Original-PDF) · Mein CV.pdf",
        "3. Kurs.pdf",
        "4. Diplom.pdf",
    ] {
        assert!(before.contains(value), "{value} fehlt in {before}");
    }
    assert!(!before.contains("Zwischenzeugnis.pdf"));
    assert!(!app.approved && app.w.entries[&key].mail_draft.is_none());
    let e = app.w.entries.get_mut(&key).unwrap();
    e.draft = app.w.profile.cv.clone();
    let text = shown(&mut app, &ctx).join("\n");
    assert!(text.contains("2. Lebenslauf (Entwurf)"));
    press_named(&mut app, &ctx, "Ich habe die Unterlagen");
    press_named(&mut app, &ctx, "In der Mappe das Original-PDF");
    assert!(!app.approved);
    assert!(
        shown(&mut app, &ctx)
            .join("\n")
            .contains("2. Lebenslauf (Original-PDF) · Mein CV.pdf")
    );
    Ok(())
}

#[test]
fn docx_and_checklist_marks_do_not_silently_become_pdf_attachments() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    click(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    app.w.profile.cv_file = Some(Attachment {
        id: 21,
        name: "Profil.DOCX".into(),
        bytes: 42,
    });
    let e = app.w.entries.get_mut(&key).unwrap();
    e.job.description = "Bitte Zeugnisse und Anschreiben beifügen.".into();
    e.job.details.email.clear();
    e.letter = "Mit freundlichen Grüßen".into();
    e.ready.push("Zeugnisse".into());
    let text = shown(&mut app, &ctx).join("\n");
    for part in [
        "1. Anschreiben",
        "Profil.DOCX",
        "Lebenslauf fehlt",
        "Keine Anlagen ausgewählt",
        "Keine E-Mail-Adresse",
    ] {
        assert!(text.contains(part), "{part} fehlt in {text}");
    }
    assert!(!text.contains("2. Lebenslauf"));
    assert!(app.w.entries[&key].documents.is_empty());
    assert!(app.w.entries[&key].mail_draft.is_none());
    open(&mut app, &ctx, "E-Mail vorbereiten");
    assert!(
        app.w.entries[&key]
            .mail_draft
            .as_ref()
            .unwrap()
            .to
            .is_empty()
    );
    let out = output(&mut app, &ctx, TALL, vec![]);
    assert!(find(&out, "Text der E-Mail").is_some());
    for action in [
        "E-Mail-Entwurf speichern",
        "Bewerbungsmappe als eine PDF",
        "Anschreiben als Word",
    ] {
        assert!(find(&out, action).is_none());
    }
    assert!(!app.approved && app.pending.is_none());
    assert!(app.w.entries[&key].versions.is_empty());
    Ok(())
}

#[test]
fn one_shared_quote_keeps_individual_checks_for_each_claim() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    click(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    let e = app.w.entries.get_mut(&key).unwrap();
    e.job.description = "Master und 5 Jahre Erfahrung gesucht.".into();
    e.letter = "Den Master und die 5 Jahre erfülle ich. Ich habe einen Master.".into();
    let texts = shown(&mut app, &ctx).join("\n");
    assert_eq!(
        texts
            .matches("Nur in der Anzeige „Master und 5 Jahre Erfahrung gesucht.“")
            .count(),
        2,
        "{texts}"
    );
    for (n, term) in [(1, "5"), (2, "Master"), (3, "Master")] {
        assert!(find(&screen(&mut app, &ctx), "Ich habe die Unterlagen").is_none());
        press_named(&mut app, &ctx, &format!("Aussage {n} bestätigen · {term}"));
    }
    assert!(find(&screen(&mut app, &ctx), "Ich habe die Unterlagen").is_some());
    Ok(())
}

#[test]
fn exports_require_finished_documents_and_explicit_approval() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    click(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    let e = app.w.entries.get_mut(&key).unwrap();
    e.letter = "[Warum diese Stelle?]".into();
    e.draft = "Beispiel".into();
    let buttons = [
        "Anschreiben als Word",
        "Lebenslauf als PDF",
        "Bewerbungsmappe als eine PDF",
        "E-Mail-Entwurf",
    ];
    let check = |app: &mut App, visible| {
        let out = output(app, &ctx, TALL, vec![]);
        for button in buttons {
            assert_eq!(find(&out, button).is_some(), visible, "{button}");
        }
    };
    app.approved = true;
    check(&mut app, false);
    assert!(find(&screen(&mut app, &ctx), "Ich habe die Unterlagen").is_none());
    app.w.entries.get_mut(&key).unwrap().letter = "Mit freundlichen Grüßen".into();
    check(&mut app, false);
    press_named(&mut app, &ctx, "Ich habe die Unterlagen");
    check(&mut app, true);
    app.w
        .entries
        .get_mut(&key)
        .unwrap()
        .draft
        .push_str("\n[noch offen]");
    check(&mut app, false);
    assert!(!app.approved);
    Ok(())
}

#[test]
fn the_original_bundle_accepts_cv_text_and_rechecks_after_replacement() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    let path = dir.path().join("CV.pdf");
    std::fs::write(&path, pdf("CV", "Alex Muster\nRust und SQL")?)?;
    app.import_cv(&path);
    finish(&mut app)?;
    click(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    let out = screen(&mut app, &ctx);
    assert!(find(&out, "Im Original für diese Bewerbung bestätigen").is_none());
    assert!(find(&out, "Ich habe die Unterlagen").is_some());
    assert!(!app.approved);
    press_named(&mut app, &ctx, "Ich habe die Unterlagen");
    assert!(app.approved);
    let bundle = dir.path().join("Mappe.pdf");
    app.export_to(&key, Export::Bundle, bundle.clone())?;
    finish(&mut app)?;
    assert!(text(&std::fs::read(bundle)?).contains("Rust und SQL"));
    app.import_cv(&path);
    finish(&mut app)?;
    let out = screen(&mut app, &ctx);
    assert!(!app.approved);
    assert!(find(&out, "Ich habe die Unterlagen").is_some());
    assert!(find(&out, "Bewerbungsmappe als eine PDF").is_none());
    Ok(())
}

#[test]
fn ai_consent_is_optional_and_interview_uses_live_local_sources() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    app.token = "offline".into();
    click(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    let e = app.w.entries.get_mut(&key).unwrap();
    e.job.description = "Rust und Kafka".into();
    e.research = vec![
        Reference {
            title: "Firmenbericht".into(),
            url: "https://example.org/bericht".into(),
            snippet: "Ein neues Team entsteht.".into(),
        },
        Reference {
            title: "Unsichere Quelle".into(),
            url: "file:///test".into(),
            snippet: String::new(),
        },
    ];
    let texts = shown(&mut app, &ctx).join("\n");
    assert!(texts.contains("Sendet die Stellenanzeige an api.openai.com"));
    assert!(texts.contains("Bestätigungen und Firmenrecherche bleiben lokal"));
    assert!(!app.include_cv);
    press_named(
        &mut app,
        &ctx,
        "Auch den vollständigen CV-Text einschließlich Kontaktdaten",
    );
    assert!(app.include_cv);
    press_named(
        &mut app,
        &ctx,
        "Auch den vollständigen CV-Text einschließlich Kontaktdaten",
    );
    assert!(!app.include_cv);
    open(&mut app, &ctx, "Gespräch vorbereiten");
    let texts = shown(&mut app, &ctx).join("\n");
    assert!(texts.contains("Rust · Eigene Angabe im Lebenslauf"));
    assert!(texts.contains("Kafka steht in der Anzeige. Eigene Erfahrung ist nicht belegt"));
    assert!(texts.contains("Ein neues Team entsteht."));
    assert!(find(&screen(&mut app, &ctx), "Firmenbericht").is_some());
    assert!(!texts.contains("Unsichere Quelle"));
    assert!(app.pending.is_none());
    open(&mut app, &ctx, "Gespräch vorbereiten");
    app.keep_answer(app.id, &key, true, false, "Offline-Frage".into())?;
    app.w.profile.confirmed.push("Rust".into());
    let e = app.w.entries.get_mut(&key).unwrap();
    e.research[0].title = "Neuer Bericht".into();
    e.research[0].snippet = "Neu geprüft".into();
    let texts = shown(&mut app, &ctx).join("\n");
    assert!(texts.contains("Offline-Frage"));
    assert!(texts.contains("Aktueller Abgleich vor Ort"));
    assert!(texts.contains("Rust · Im Profil bestätigt"));
    assert!(texts.contains("Neu geprüft") && !texts.contains("Ein neues Team entsteht."));
    assert!(find(&screen(&mut app, &ctx), "Neuer Bericht").is_some());
    assert!(
        !app.db.load(app.id)?.entries[&key]
            .interview
            .contains("Rust")
    );
    assert!(app.pending.is_none());
    Ok(())
}

#[test]
fn ai_assessment_and_rule_based_score_remain_separate() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    click(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    let e = &app.w.entries[&key];
    let (score, reasons) = (e.score, e.reasons.clone());
    app.keep_answer(
        app.id,
        &key,
        false,
        false,
        "Abweichende Einschätzung der Testantwort".into(),
    )?;
    let texts = shown(&mut app, &ctx);
    let assessment = texts
        .iter()
        .find(|s| s.contains("Abweichende Einschätzung"))
        .unwrap();
    let rating = texts
        .iter()
        .find(|s| s.starts_with("Passung zum Profil:"))
        .unwrap();
    assert!(rating.starts_with(&format!("Passung zum Profil: {score} %")));
    assert!(!rating.contains("Testantwort") && !assessment.contains("Passung zum Profil"));
    assert!(texts.iter().any(|s| s.contains("Ungeprüfte KI-Antwort")));
    assert!(find(&screen(&mut app, &ctx), "Gespeicherte KI-Einschätzung").is_some());
    let e = &app.db.load(app.id)?.entries[&key];
    assert_eq!((e.score, &e.reasons), (score, &reasons));
    Ok(())
}

#[test]
fn mail_subject_and_text_require_their_own_evidence_after_approval() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    click(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    let e = app.w.entries.get_mut(&key).unwrap();
    e.letter = "Mit freundlichen Grüßen".into();
    e.job.details.email = "jobs@example.org".into();
    e.job.description = "Erforderlich sind Master und 45 Jahre Berufserfahrung.".into();
    press_named(&mut app, &ctx, "Ich habe die Unterlagen");
    open(&mut app, &ctx, "E-Mail-Entwurf");
    assert!(app.approved);
    let path = dir.path().join("Entwurf.eml");
    let mail = app
        .w
        .entries
        .get_mut(&key)
        .unwrap()
        .mail_draft
        .as_mut()
        .unwrap();
    mail.body
        .push_str("\nIch habe einen Master und 45 Jahre Berufserfahrung.");
    assert!(app.export_to(&key, Export::Mail, path.clone()).is_err());
    assert!(!app.approved && !path.exists() && app.pending.is_none());
    let texts = shown(&mut app, &ctx).join("\n");
    assert!(texts.contains("E-Mail-Text") && texts.contains("Nur in der Anzeige"));
    let out = output(&mut app, &ctx, TALL, vec![]);
    assert!(find(&out, "Text der E-Mail").is_some());
    assert!(find(&out, "E-Mail-Entwurf speichern").is_none());
    for (i, label) in ["45", "Master", "Jahre Berufserfahrung"].iter().enumerate() {
        let i = i + 1;
        assert!(texts.contains(&format!("Aussage {i} bestätigen · {label}")));
        assert!(find(&screen(&mut app, &ctx), "Ich habe die Unterlagen").is_none());
        app.approved = true;
        assert!(app.export_to(&key, Export::Mail, path.clone()).is_err());
        assert!(!path.exists());
        press_named(&mut app, &ctx, &format!("Aussage {i} bestätigen"));
    }
    let after = shown(&mut app, &ctx);
    assert!(
        find(&screen(&mut app, &ctx), "Ich habe die Unterlagen").is_some(),
        "{after:?}"
    );
    press_named(&mut app, &ctx, "Ich habe die Unterlagen");
    let mail = app
        .w
        .entries
        .get_mut(&key)
        .unwrap()
        .mail_draft
        .as_mut()
        .unwrap();
    mail.body = app.w.profile.cv.clone();
    mail.subject = "Mein Bachelorabschluss".into();
    assert!(app.export_to(&key, Export::Mail, path.clone()).is_err());
    let texts = shown(&mut app, &ctx).join("\n");
    assert!(texts.contains("E-Mail-Betreff"));
    assert!(texts.contains("Aussage 1 bestätigen · Bachelorabschluss"));
    assert!(!texts.contains("Aussage 2 bestätigen"));
    assert!(texts.contains("Wörtlich aus dem Lebenslauf"));
    press_named(&mut app, &ctx, "Aussage 1 bestätigen");
    press_named(&mut app, &ctx, "Ich habe die Unterlagen");
    app.export_to(&key, Export::Mail, path.clone())?;
    finish(&mut app)?;
    assert!(std::fs::read_to_string(path)?.starts_with("X-Unsent: 1"));
    assert_eq!(app.w.entries[&key].versions.len(), 1);
    Ok(())
}

#[test]
fn mail_edits_stay_with_their_job_across_restart_and_cv_erasure() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    click(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    let id = app.id;
    let other = app.w.entries.keys().find(|k| **k != key).unwrap().clone();
    app.w.entries.get_mut(&key).unwrap().letter = "Mit freundlichen Grüßen".into();
    press_named(&mut app, &ctx, "Ich habe die Unterlagen");
    open(&mut app, &ctx, "E-Mail-Entwurf");
    for (field, text) in [
        ("Empfänger", "jobs@example.org"),
        ("Betreff", "Kennwort Winter"),
        ("Text der E-Mail", "Vielen Dank für das Gespräch."),
    ] {
        press_named(&mut app, &ctx, field);
        output(&mut app, &ctx, TALL, vec![Input::Text(text.into())]);
    }
    app.finish_typing();
    let draft = app.db.load(id)?.entries[&key].mail_draft.clone().unwrap();
    assert!(draft.to.contains("jobs@example.org"));
    assert!(draft.subject.contains("Kennwort Winter"));
    assert!(draft.body.contains("Vielen Dank für das Gespräch."));
    app.apply.saved_mail = Some(dir.path().join("nur-lokal.eml"));
    app.select(Some(other.clone()));
    let _ = screen(&mut app, &ctx);
    assert!(app.w.entries[&other].mail_draft.is_none());
    assert!(app.apply.saved_mail.is_none());
    app.select(Some(key.clone()));
    // Both the custom subject and the additional text are still there. Review
    // them individually, even when re-opening an existing draft.
    let statements = shown(&mut app, &ctx)
        .into_iter()
        .filter(|s| s.starts_with("Aussage ") && s.contains("bestätigen"))
        .count();
    assert!(statements >= 2);
    assert!(find(&screen(&mut app, &ctx), "Ich habe die Unterlagen").is_none());
    for i in 1..=statements {
        press_named(&mut app, &ctx, &format!("Aussage {i} bestätigen"));
    }
    press_named(&mut app, &ctx, "Ich habe die Unterlagen");
    assert_eq!(app.w.entries[&key].mail_draft.as_ref(), Some(&draft));
    drop(app);
    let mut app = App::new(Store::open(dir.path())?, false)?;
    app.switch(id)?;
    assert_eq!(app.w.entries[&key].mail_draft.as_ref(), Some(&draft));
    assert!(app.w.entries[&other].mail_draft.is_none());
    assert!(app.apply.saved_mail.is_none());
    app.db.clear_cv(id, &mut app.w, Erase::default())?;
    assert!(app.w.entries[&key].mail_draft.is_none());
    assert!(app.db.load(id)?.entries[&key].mail_draft.is_none());
    Ok(())
}

#[test]
fn bundle_survives_replacement_deletion_and_restore_byte_for_byte() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    let [cv, proof, output] =
        ["Original.pdf", "Bescheinigung.pdf", "Ganze Mappe.pdf"].map(|n| dir.path().join(n));
    std::fs::write(&cv, pdf("Original", "Alex Beispiel\nErste Fassung")?)?;
    std::fs::write(&proof, pdf("Anlage", "Prüfung bestanden")?)?;
    app.import_cv(&cv);
    finish(&mut app)?;
    let old = app.w.profile.cv_file.as_ref().unwrap().id;
    app.add_documents(vec![proof]);
    finish(&mut app)?;
    let certificate = app.w.profile.documents[0].id;
    click(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    app.w
        .entries
        .get_mut(&key)
        .unwrap()
        .documents
        .push(certificate);
    press_named(&mut app, &ctx, "Ich habe die Unterlagen");
    app.export_to(&key, Export::Bundle, output.clone())?;
    finish(&mut app)?;
    let bytes = std::fs::read(&output)?;
    for line in ["Erste Fassung", "Prüfung bestanden"] {
        assert!(text(&bytes).contains(line));
    }
    let id = app.id;
    let version = &app.db.load(id)?.entries[&key].versions[0];
    let file = version.file.clone().unwrap();
    assert_ne!(file.id, old);
    assert_ne!(file.id, certificate);
    open(&mut app, &ctx, "Exportierte und übergebene Fassungen");
    open(&mut app, &ctx, &version.time);
    assert!(
        shown(&mut app, &ctx)
            .iter()
            .any(|s| s.contains("Fassung speichern unter · Ganze Mappe.pdf"))
    );
    app.select(None);
    app.page = Page::Resume;
    std::fs::write(&cv, pdf("Original", "Alex Beispiel\nZweite Fassung")?)?;
    app.import_cv(&cv);
    finish(&mut app)?;
    press_named(&mut app, &ctx, "Anlagen (1)");
    press_named(&mut app, &ctx, "Löschen: Bescheinigung.pdf");
    press_named(&mut app, &ctx, "Endgültig löschen: Bescheinigung.pdf");
    assert!(app.db.file(old).is_err() && app.db.file(certificate).is_err());
    std::fs::write(&output, b"manuell ersetzt")?;
    drop(app);
    let db = Store::open(dir.path())?;
    let saved = db.load(id)?;
    let retained = saved.entries[&key].versions[0].file.as_ref().unwrap();
    assert_eq!(db.version_file(id, retained)?, bytes);
    let backup = dir.path().join("Kopie.sqlite3");
    db.backup(&backup)?;
    let other = tempfile::tempdir()?;
    let mut fresh = Store::open(other.path())?;
    fresh.restore(&crate::store::Candidate::open(&backup)?)?;
    let mut w = fresh.load(id)?;
    assert_eq!(
        fresh.version_file(id, w.entries[&key].versions[0].file.as_ref().unwrap())?,
        bytes
    );
    fresh.clear_cv(
        id,
        &mut w,
        Erase {
            versions: true,
            ..Default::default()
        },
    )?;
    assert!(fresh.file(file.id).is_err());
    assert!(fresh.load(id)?.entries[&key].versions.is_empty());
    Ok(())
}

#[test]
fn cancelling_a_bundle_or_mail_leaves_existing_files_and_history_untouched() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    click(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    let job = app.w.entries.get_mut(&key).unwrap();
    job.letter = "Mit freundlichen Grüßen".into();
    job.mail_draft = Some(MailDraft {
        to: "team@example.org".into(),
        subject: "Bewerbung".into(),
        body: "Guten Tag".into(),
    });
    press_named(&mut app, &ctx, "Ich habe die Unterlagen");
    for (export, filename) in [(Export::Mail, "Mail.eml"), (Export::Bundle, "Mappe.pdf")] {
        let path = dir.path().join(filename);
        std::fs::write(&path, "vorher")?;
        app.export_to(&key, export, path.clone())?;
        let rx = app.pending.take().unwrap();
        drop(rx.recv_timeout(Duration::from_secs(10))?);
        assert_eq!(std::fs::read_to_string(path)?, "vorher");
        assert!(app.db.load(app.id)?.entries[&key].versions.is_empty());
        assert!(app.apply.saved_mail.is_none());
    }
    Ok(())
}

#[test]
fn a_completed_mail_export_never_opens_for_another_job() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    click(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    let other = app.w.entries.keys().find(|k| **k != key).unwrap().clone();
    for entry in app.w.entries.values_mut() {
        entry.letter = "Mit freundlichen Grüßen".into();
        entry.mail_draft = Some(MailDraft {
            to: "team@example.org".into(),
            subject: "Bewerbung".into(),
            body: "Guten Tag".into(),
        });
    }
    press_named(&mut app, &ctx, "Ich habe die Unterlagen");
    let path = dir.path().join("Mail.eml");
    app.export_to(&key, Export::Mail, path.clone())?;
    let rx = app.pending.take().unwrap();
    app.select(Some(other.clone()));
    press_named(&mut app, &ctx, "Ich habe die Unterlagen");
    open(&mut app, &ctx, "E-Mail-Entwurf");
    app.pending = Some(rx);
    finish(&mut app)?;
    assert!(path.exists());
    assert!(app.apply.saved_mail.is_none());
    assert!(app.w.entries[&other].versions.is_empty());
    assert_eq!(app.db.load(app.id)?.entries[&key].versions.len(), 1);
    Ok(())
}

#[test]
fn cv_deletion_waits_for_a_search_still_using_its_skills() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    app.page = Page::Resume;
    app.confirm_delete = true;
    let tx = super::background::running(&mut app, vec![Source::new("Demo", "")]);
    let out = screen(&mut app, &ctx);
    assert!(find(&out, "Endgültig löschen").unwrap().is_disabled());
    press_named(&mut app, &ctx, "Endgültig löschen");
    assert!(!app.w.profile.cv.is_empty());
    drop(tx);
    finish(&mut app)?;
    app.page = Page::Resume;
    assert!(
        !find(&screen(&mut app, &ctx), "Endgültig löschen")
            .unwrap()
            .is_disabled()
    );
    Ok(())
}

#[test]
fn mail_reopening_requires_the_reviewed_data_and_exact_archived_file() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    click(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    let e = app.w.entries.get_mut(&key).unwrap();
    e.letter = "Mit freundlichen Grüßen".into();
    let draft = MailDraft {
        to: "team@example.invalid".into(),
        subject: "Bewerbung".into(),
        body: "Guten Tag".into(),
    };
    e.mail_draft = Some(draft.clone());
    press_named(&mut app, &ctx, "Ich habe die Unterlagen");
    let path = dir.path().join("Entwurf.eml");
    app.export_to(&key, Export::Mail, path.clone())?;
    finish(&mut app)?;
    assert_eq!(app.checked_mail_path(&key)?, path);
    app.approved = false;
    assert!(app.checked_mail_path(&key).is_err());
    app.approved = true;
    let original_url = app.w.entries[&key].job.url.clone();
    app.w.entries.get_mut(&key).unwrap().job.url = "https://example.invalid/andere-stelle".into();
    assert!(app.checked_mail_path(&key).is_err());
    app.w.entries.get_mut(&key).unwrap().job.url = original_url;
    for changed in [
        MailDraft {
            to: "other@example.invalid".into(),
            ..draft.clone()
        },
        MailDraft {
            subject: "Anderer Betreff".into(),
            ..draft.clone()
        },
        MailDraft {
            body: "Neuer Satz.".into(),
            ..draft.clone()
        },
    ] {
        app.w.entries.get_mut(&key).unwrap().mail_draft = Some(changed);
        assert!(app.checked_mail_path(&key).is_err());
    }
    app.w.entries.get_mut(&key).unwrap().mail_draft = Some(draft);
    let archived = app.w.entries.get_mut(&key).unwrap().versions.pop().unwrap();
    assert!(app.checked_mail_path(&key).is_err());
    app.w
        .entries
        .get_mut(&key)
        .unwrap()
        .versions
        .push(archived.clone());
    let mut altered = std::fs::read(&path)?;
    altered[0] = b'Z';
    std::fs::write(&path, &altered)?;
    assert!(app.checked_mail_path(&key).is_err());
    let file = archived.file.unwrap();
    let bytes = app.db.version_file(app.id, &file)?;
    assert_ne!(bytes, altered);
    std::fs::write(&path, bytes)?;
    assert_eq!(app.checked_mail_path(&key)?, path);
    app.db.delete_file(app.id, file.id)?;
    assert!(app.checked_mail_path(&key).is_err());
    Ok(())
}

#[test]
fn changing_the_recipient_never_silently_rewrites_the_greeting() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    click(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    let e = app.w.entries.get_mut(&key).unwrap();
    e.letter = "Mit freundlichen Grüßen".into();
    e.job.details.email = "b@example.invalid".into();
    for name in ["a", "b"] {
        e.people.push(Person {
            name: format!("Kim {name}"),
            email: format!("{name}@example.invalid"),
            ..Default::default()
        });
    }
    press_named(&mut app, &ctx, "Ich habe die Unterlagen");
    open(&mut app, &ctx, "E-Mail-Entwurf");
    let m = app
        .w
        .entries
        .get_mut(&key)
        .unwrap()
        .mail_draft
        .as_mut()
        .unwrap();
    assert_eq!(m.to, "b@example.invalid");
    assert!(m.body.starts_with("Guten Tag Kim b,"));
    let before = m.body.clone();
    m.to = "a@example.invalid".into();
    let path = dir.path().join("Mail.eml");
    assert!(app.export_to(&key, Export::Mail, path.clone()).is_err());
    let texts = shown(&mut app, &ctx).join("\n");
    assert!(texts.contains("Anrede"), "{texts}");
    assert_eq!(
        app.w.entries[&key].mail_draft.as_ref().unwrap().body,
        before
    );
    assert!(!path.exists() && app.pending.is_none());
    Ok(())
}

#[test]
fn a_mail_export_only_reopens_for_the_same_approved_documents_in_the_same_order() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    click(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    let mut ids = Vec::new();
    for name in ["Zeugnis", "Zertifikat"] {
        let file = app
            .db
            .add_file(app.id, &format!("{name}.pdf"), &pdf(name, name)?)?;
        ids.push(file.id);
        app.w.profile.documents.push(file);
    }
    app.persist_profile()?;
    let e = app.w.entries.get_mut(&key).unwrap();
    e.letter = "Mit freundlichen Grüßen".into();
    e.documents.clone_from(&ids);
    e.mail_draft = Some(MailDraft {
        to: "team@example.invalid".into(),
        subject: "Bewerbung".into(),
        body: "Guten Tag".into(),
    });
    press_named(&mut app, &ctx, "Ich habe die Unterlagen");
    for i in 0..4 {
        let path = dir.path().join(format!("Version-{i}.eml"));
        app.export_to(&key, Export::Mail, path.clone())?;
        // Simulate a change and renewed consent before the queued reply arrives.
        match i {
            0 => app.w.profile.documents.swap(0, 1),
            1 => {
                app.w.entries.get_mut(&key).unwrap().documents.pop();
            }
            2 => {
                app.w.profile.documents.remove(1);
            }
            _ => {}
        }
        app.approved = true;
        finish(&mut app)?;
        assert!(path.exists());
        assert_eq!(app.db.load(app.id)?.entries[&key].versions.len(), i + 1);
        assert_eq!(app.apply.saved_mail, (i == 3).then_some(path));
    }
    app.select(None);
    assert!(app.apply.saved_mail.is_none());
    Ok(())
}

#[test]
fn a_denied_degree_cannot_be_approved_by_confirming_only_a_number() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    click(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    app.w.profile.cv = "Kein Master.".into();
    app.w.entries.get_mut(&key).unwrap().letter = "Kein Master.".into();
    let text = shown(&mut app, &ctx).join(" ");
    assert!(text.contains("Wörtlich aus dem Lebenslauf „Kein Master.“"));
    assert!(!text.contains("Aussage 1 bestätigen") && !text.contains("bitte prüfen: Master"));
    press_named(&mut app, &ctx, "Ich habe die Unterlagen");
    assert!(app.approved);
    for denied in [
        "Kein Master.",
        "Master nicht abgeschlossen.",
        "Master abgebrochen.",
    ] {
        app.w.profile.cv = denied.into();
        app.w.entries.get_mut(&key).unwrap().letter =
            "Ich habe einen Master und 45 Projekte abgeschlossen.".into();
        let text = shown(&mut app, &ctx).join(" ");
        assert!(
            !app.approved && text.contains("Aussage 2 bestätigen · Master"),
            "{denied}"
        );
        press_named(&mut app, &ctx, "Aussage 1 bestätigen · 45");
        assert!(find(&screen(&mut app, &ctx), "Ich habe die Unterlagen").is_none());
        let path = dir.path().join("Brief.docx");
        assert!(
            app.export_to(&key, Export::Letter("Word"), path.clone())
                .is_err()
        );
        assert!(!path.exists());
        press_named(&mut app, &ctx, "Aussage 2 bestätigen · Master");
        assert!(find(&screen(&mut app, &ctx), "Ich habe die Unterlagen").is_some());
    }
    Ok(())
}

#[test]
fn confirming_a_degree_does_not_confirm_years_instead_of_projects() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    click(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    app.w.profile.cv = "5 Projekte abgeschlossen.".into();
    app.w.entries.get_mut(&key).unwrap().letter =
        "Ich habe 5 Jahre gearbeitet und einen Master.".into();
    let text = shown(&mut app, &ctx).join(" ");
    assert!(text.contains("5 · Fundstelle im Lebenslauf „5 Projekte abgeschlossen.“"));
    press_named(&mut app, &ctx, "Aussage 1 bestätigen · Master");
    assert!(find(&screen(&mut app, &ctx), "Ich habe die Unterlagen").is_none());
    let path = dir.path().join("Brief.docx");
    app.approved = true;
    assert!(
        app.export_to(&key, Export::Letter("Word"), path.clone())
            .is_err()
    );
    assert!(!path.exists());
    press_named(
        &mut app,
        &ctx,
        "Aussage 2 bestätigen · „5“ in diesem Zusammenhang",
    );
    press_named(&mut app, &ctx, "Ich habe die Unterlagen");
    app.export_to(&key, Export::Letter("Word"), path.clone())?;
    assert_eq!(cv::read(&path)?, app.w.entries[&key].letter);

    // A literal CV sentence alongside a new claim needs only that claim checked.
    app.w.entries.get_mut(&key).unwrap().letter =
        "5 Projekte abgeschlossen. Ich habe einen Master.".into();
    let text = shown(&mut app, &ctx).join(" ");
    assert!(
        !app.approved && text.contains("Wörtlich aus dem Lebenslauf „5 Projekte abgeschlossen.“")
    );
    assert!(!text.contains("Aussage 2 bestätigen"));
    press_named(&mut app, &ctx, "Aussage 1 bestätigen · Master");
    assert!(find(&screen(&mut app, &ctx), "Ich habe die Unterlagen").is_some());
    Ok(())
}

#[test]
fn literal_cv_and_title_brackets_allow_review_but_never_replace_consent() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    click(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    let e = app.w.entries.get_mut(&key).unwrap();
    e.job.title = "Koch [m/w/d]".into();
    app.w.profile.cv = "Englisch [C1]\nFranzösisch [B2]".into();
    e.draft = app.w.profile.cv.clone();
    e.letter = format!(
        "**{}**\nEnglisch [C1]\nMit freundlichen Grüßen",
        documents::subject(e)
    );
    let out = screen(&mut app, &ctx);
    assert!(find(&out, "Aussage 1 bestätigen").is_none());
    assert!(find(&out, "Ich habe die Unterlagen").is_some());
    let path = dir.path().join("Brief.docx");
    assert!(
        app.export_to(&key, Export::Letter("Word"), path.clone())
            .is_err()
    );
    assert!(!path.exists());
    press_named(&mut app, &ctx, "Ich habe die Unterlagen");
    app.export_to(&key, Export::Letter("Word"), path.clone())?;
    let read = cv::read(&path)?;
    assert!(read.contains("Koch [m/w/d]") && read.contains("Englisch [C1]"));
    let cv_path = dir.path().join("Lebenslauf.docx");
    app.export_to(&key, Export::Draft("Word"), cv_path.clone())?;
    assert_eq!(cv::read(&cv_path)?, app.w.profile.cv);
    // New prompts in an otherwise unchanged line still block the export.
    app.w
        .entries
        .get_mut(&key)
        .unwrap()
        .draft
        .push_str(" [bitte prüfen]");
    let text = shown(&mut app, &ctx).join(" ");
    assert!(text.contains("Noch offene Platzhalter: [bitte prüfen]"));
    assert!(!app.approved);
    let e = app.w.entries.get_mut(&key).unwrap();
    e.draft = app.w.profile.cv.clone();
    e.letter = documents::letter(&app.w.profile.contact, e, chrono::Local::now().date_naive());
    let text = shown(&mut app, &ctx).join(" ");
    assert!(text.contains("Noch offene Platzhalter: [Warum diese Stelle"));
    assert!(find(&screen(&mut app, &ctx), "Ich habe die Unterlagen").is_none());
    Ok(())
}

#[test]
fn revisiting_results_never_creates_work_or_moves_another_jobs_suggestion() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    let count = app.w.runs.len();
    let mut originals = Vec::new();
    for title in ["Rust Developer", "Data Analyst"] {
        click(&mut app, &ctx, title);
        let key = app.selected.clone().unwrap();
        app.keep_answer(
            app.id,
            &key,
            false,
            false,
            format!("Testantwort für {title}"),
        )?;
        originals.push((app.w.entries[&key].analysis.clone(), key, title));
        press_named(&mut app, &ctx, "← Zur Liste");
    }
    for (_, key, title) in originals.iter().rev().chain(&originals) {
        click(&mut app, &ctx, title);
        assert_eq!(app.selected.as_ref(), Some(key));
        let text = shown(&mut app, &ctx).join(" ");
        assert!(text.contains(&format!("Testantwort für {title}")));
        assert_eq!(text.matches("Testantwort für").count(), 1);
        assert!(app.live.is_none() && app.pending.is_none());
        assert_eq!(app.w.runs.len(), count);
        press_named(&mut app, &ctx, "← Zur Liste");
    }
    let saved = app.db.load(app.id)?;
    assert_eq!(saved.runs.len(), count);
    for (original, key, title) in originals {
        assert!(original.ends_with(&format!("Testantwort für {title}")));
        assert_eq!(saved.entries[&key].analysis, original);
        assert!(saved.entries[&key].draft.is_empty());
    }
    Ok(())
}

#[test]
fn mail_attachment_uses_only_a_resolved_employer() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    click(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    app.w.profile.contact.last = "Muster".into();
    for (board, expected) in [
        ("id-only", "Bewerbung_Muster.pdf"),
        ("netlight", "Bewerbung_Muster_Netlight.pdf"),
    ] {
        let e = app.w.entries.get_mut(&key).unwrap();
        e.board = Some(Source::new("Lever", board));
        e.job.source = "Lever".into();
        e.job.company = board.into();
        e.letter = "Mit freundlichen Grüßen".into();
        e.mail_draft = Some(MailDraft {
            to: "team@example.org".into(),
            subject: documents::subject(e),
            body: documents::mail_text(&app.w.profile.contact, e),
        });
        press_named(&mut app, &ctx, "Ich habe die Unterlagen");
        let path = dir.path().join("Entwurf.eml");
        app.export_to(&key, Export::Mail, path.clone())?;
        finish(&mut app)?;
        let mail = std::fs::read_to_string(path)?;
        assert!(mail.contains(&format!("filename=\"{expected}\"")));
        assert_eq!(app.w.entries[&key].job.company, board);
    }
    Ok(())
}

#[test]
fn interview_preparation_uses_only_a_resolved_employer() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    click(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    open(&mut app, &ctx, "Gespräch vorbereiten");
    for (board, question) in [
        ("id-only", "Warum dieses Unternehmen?"),
        ("netlight", "Warum Netlight?"),
    ] {
        let e = app.w.entries.get_mut(&key).unwrap();
        e.board = Some(Source::new("Lever", board));
        e.job.source = "Lever".into();
        e.job.company = board.into();
        let questions = shown(&mut app, &ctx).join("\n");
        assert!(questions.contains(question), "{questions}");
        assert!(!questions.contains(&format!("Warum {board}?")));
    }
    Ok(())
}

#[test]
fn replacing_a_recipient_without_saved_contacts_revokes_mail_approval() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    click(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    let e = app.w.entries.get_mut(&key).unwrap();
    assert!(e.people.is_empty());
    e.letter = "Mit freundlichen Grüßen".into();
    e.mail_draft = Some(MailDraft {
        to: "team@example.invalid".into(),
        subject: "Bewerbung".into(),
        body: "Guten Tag".into(),
    });
    press_named(&mut app, &ctx, "Ich habe die Unterlagen");
    assert!(app.approved);
    app.w
        .entries
        .get_mut(&key)
        .unwrap()
        .mail_draft
        .as_mut()
        .unwrap()
        .to = "other@example.invalid".into();
    let path = dir.path().join("Entwurf.eml");
    assert!(app.export_to(&key, Export::Mail, path.clone()).is_err());
    assert!(!app.approved && !path.exists() && app.pending.is_none());
    Ok(())
}

#[test]
fn importing_a_missing_cv_can_return_to_the_same_posting_and_source_list() -> Result<()> {
    for page in [Page::Results, Page::Applications] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = demo_app(dir.path())?;
        ctx.style_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
        let key = app
            .w
            .entries
            .iter()
            .find(|(_, e)| e.job.title == "Rust Developer")
            .unwrap()
            .0
            .clone();
        app.w.profile.cv.clear();
        app.persist_profile()?;
        app.decide(&key, "Merkliste")?;
        app.open_page(page);
        app.filter.text = "Rust".into();
        press_named(&mut app, &ctx, "Rust Developer");
        let run = app.filter.run;
        assert_eq!(app.selected.as_deref(), Some(key.as_str()));
        press_named(&mut app, &ctx, "Lebenslauf importieren");
        assert_eq!(app.page, Page::Resume);
        assert!(app.selected.is_none());
        let back = "← Zurück zu Rust Developer";
        assert!(find(&screen(&mut app, &ctx), back).is_some());
        // Reading a file does not decide on the job or automatically copy a draft.
        let path = dir.path().join("Lebenslauf.txt");
        std::fs::write(
            &path,
            "Alex Beispiel\nRust und SQL\nEntwicklung von Anwendungen",
        )?;
        app.import_cv(&path);
        finish(&mut app)?;
        assert!(app.w.profile.cv.contains("Rust und SQL"));
        press_named(&mut app, &ctx, back);
        assert_eq!(app.page, page);
        assert_eq!(app.selected.as_deref(), Some(key.as_str()));
        let _ = screen(&mut app, &ctx);
        let details = screen(&mut app, &ctx);
        assert!(find(&details, "Vollständigen CV als Entwurf übernehmen").is_some());
        assert!(!app.approved);
        let e = &app.w.entries[&key];
        assert_eq!(e.status, "Merkliste");
        assert!(e.draft.is_empty() && e.applied_on.is_empty());
        press_named(&mut app, &ctx, "← Zur Liste");
        assert_eq!(app.page, page);
        assert_eq!(app.filter.run, run);
        assert_eq!(app.filter.text, "Rust");
    }
    Ok(())
}

#[test]
fn resume_return_is_available_without_import_but_never_in_another_profile() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    let id = app.id;
    app.w.profile.cv.clear();
    app.persist_profile()?;
    let back = "← Zurück zu Rust Developer";
    press_named(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    press_named(&mut app, &ctx, "Lebenslauf importieren");
    press_named(&mut app, &ctx, back);
    assert_eq!(app.selected.as_ref(), Some(&key));
    assert_eq!(app.w.entries[&key].status, "Neu");
    assert!(app.w.profile.cv.is_empty());
    press_named(&mut app, &ctx, "Lebenslauf importieren");
    assert!(find(&screen(&mut app, &ctx), back).is_some());
    app.new_name = "Zweites Profil".into();
    app.create()?;
    app.open_page(Page::Resume);
    assert!(find(&screen(&mut app, &ctx), back).is_none());
    app.switch(id)?;
    app.open_page(Page::Resume);
    assert!(find(&screen(&mut app, &ctx), back).is_none());
    assert!(app.selected.is_none());
    Ok(())
}

#[test]
fn a_person_can_write_and_resume_an_unverified_draft_without_a_cv_file() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    app.w.profile.cv.clear();
    app.persist_profile()?;
    press_named(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    let draft = "Ich habe fünf Jahre Erfahrung mit Rust.";
    press_named(&mut app, &ctx, "Eigener Entwurf");
    output(&mut app, &ctx, TALL, vec![Input::Text(draft.into())]);
    app.finish_typing();
    assert_eq!(app.db.load(app.id)?.entries[&key].draft, draft);
    assert!(!app.approved && !app.busy());
    assert!(find(&screen(&mut app, &ctx), "Ich habe die Unterlagen").is_none());
    drop(app);
    let mut app = App::new(Store::open(dir.path())?, false)?;
    app.open_page(Page::Applications);
    press_named(&mut app, &ctx, "Rust Developer");
    let out = screen(&mut app, &ctx);
    assert_eq!(find(&out, "Eigener Entwurf").unwrap().value(), Some(draft));
    assert!(find(&out, "Ich habe die Unterlagen").is_none());
    assert!(app.w.profile.cv.is_empty() && app.w.entries[&key].applied_on.is_empty());
    Ok(())
}

#[test]
fn drafts_can_be_erased_without_first_importing_a_resume() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    app.w.profile.cv.clear();
    app.persist_profile()?;
    let k = app.w.entries.keys().next().unwrap().clone();
    let e = app.w.entries.get_mut(&k).unwrap();
    e.draft = "Vorlauf".into();
    e.letter = "Anschreiben".into();
    e.notes = "Termin".into();
    e.analysis = "Rückmeldung".into();
    e.mail_draft = Some(MailDraft {
        body: "Nachricht".into(),
        ..Default::default()
    });
    app.save(&k)?;
    app.open_page(Page::Resume);
    let remove = "Bestätigungen, alle Entwürfe und Anschreiben entfernen";
    press_named(&mut app, &ctx, remove);
    assert!(!app.db.load(app.id)?.entries[&k].draft.is_empty());
    assert!(!app.erase.versions && !app.erase.documents);
    press_named(&mut app, &ctx, "Endgültig löschen");
    let stored = app.db.load(app.id)?;
    let saved = &stored.entries[&k];
    assert!(saved.draft.is_empty() && saved.letter.is_empty() && saved.analysis.is_empty());
    assert!(saved.mail_draft.is_none());
    assert_eq!(saved.notes, "Termin");
    assert!(find(&screen(&mut app, &ctx), remove).is_none());
    Ok(())
}

#[test]
fn mail_without_documents_can_be_resumed_and_discarded_after_restart() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    press_named(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    press_named(&mut app, &ctx, "Vollständigen CV als Entwurf übernehmen");
    press_named(&mut app, &ctx, "Ich habe die Unterlagen");
    open(&mut app, &ctx, "E-Mail-Entwurf");
    let path = dir.path().join("Entwurf.eml");
    app.export_to(&key, Export::Mail, path.clone())?;
    finish(&mut app)?;
    let bytes = std::fs::read(&path)?;
    let original = app.w.entries[&key].mail_draft.clone().unwrap();
    let version = app.w.entries[&key].versions[0].clone();
    assert_eq!(app.checked_mail_path(&key)?, path);
    press_named(&mut app, &ctx, "Eigener Entwurf");
    for pressed in [true, false] {
        let select = Input::Key {
            key: Key::A,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::COMMAND,
        };
        output(&mut app, &ctx, TALL, vec![select]);
    }
    output(&mut app, &ctx, TALL, vec![Input::Cut]);
    assert!(app.db.load(app.id)?.entries[&key].draft.is_empty());
    assert!(!app.approved && app.checked_mail_path(&key).is_err());
    drop(app);

    let mut app = App::new(Store::open(dir.path())?, false)?;
    let ctx = egui::Context::default();
    style(&ctx);
    press_named(&mut app, &ctx, "Bewerbungen");
    press_named(&mut app, &ctx, "Rust Developer");
    assert_eq!(app.selected.as_ref(), Some(&key));
    let out = output(&mut app, &ctx, TALL, vec![]);
    assert_eq!(
        find(&out, "Betreff").unwrap().value(),
        Some(original.subject.as_str())
    );
    assert_eq!(
        find(&out, "Text der E-Mail").unwrap().value(),
        Some(original.body.as_str())
    );
    press_named(&mut app, &ctx, "Zum E-Mail-Entwurf");
    let text = shown(&mut app, &ctx).join("\n");
    assert!(
        text.contains("fehlt die PDF-Mappe") && text.contains("Lebenslauf oder ein Anschreiben")
    );
    for field in ["Empfänger", "Betreff", "Text der E-Mail"] {
        press_named(&mut app, &ctx, field);
        output(&mut app, &ctx, TALL, vec![Input::Text("Zusatz".into())]);
    }
    app.finish_typing();
    let edited = app.db.load(app.id)?.entries[&key]
        .mail_draft
        .clone()
        .unwrap();
    assert!(
        [&edited.to, &edited.subject, &edited.body]
            .iter()
            .all(|s| s.contains("Zusatz"))
    );
    let out = output(&mut app, &ctx, TALL, vec![]);
    for action in [
        "Zur Prüfung und Ausgabe",
        "Ich habe die Unterlagen",
        "Bewerbungsmappe als eine PDF",
        "E-Mail-Entwurf speichern",
        "Gespeicherten Entwurf im Mailprogramm öffnen",
    ] {
        assert!(find(&out, action).is_none(), "{action}");
    }
    assert!(!app.approved && !app.busy());
    press_named(&mut app, &ctx, "E-Mail-Entwurf verwerfen");
    press_named(&mut app, &ctx, "Entwurf behalten");
    assert_eq!(
        app.db.load(app.id)?.entries[&key].mail_draft.as_ref(),
        Some(&edited)
    );
    press_named(&mut app, &ctx, "E-Mail-Entwurf verwerfen");
    press_named(&mut app, &ctx, "Endgültig verwerfen");
    let e = &app.db.load(app.id)?.entries[&key];
    assert!(e.mail_draft.is_none() && e.applied_on.is_empty());
    assert_eq!(e.status, "Neu");
    assert_eq!(e.versions.len(), 1);
    assert_eq!(e.versions[0].text, version.text);
    assert_eq!(e.versions[0].file, version.file);
    assert_eq!(
        app.db
            .version_file(app.id, version.file.as_ref().unwrap())?,
        bytes
    );
    assert_eq!(std::fs::read(&path)?, bytes);
    press_named(&mut app, &ctx, "← Zur Liste");
    assert!(find(&screen(&mut app, &ctx), "Rust Developer").is_none());
    Ok(())
}

#[test]
fn discarding_the_generated_mail_revokes_approval_and_never_recreates_it_on_redraw() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    press_named(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    press_named(&mut app, &ctx, "Vollständigen CV als Entwurf übernehmen");
    press_named(&mut app, &ctx, "Ich habe die Unterlagen");
    open(&mut app, &ctx, "E-Mail-Entwurf");
    assert!(app.approved && app.w.entries[&key].mail_draft.is_some());
    press_named(&mut app, &ctx, "E-Mail-Entwurf verwerfen");
    press_named(&mut app, &ctx, "Endgültig verwerfen");
    let out = screen(&mut app, &ctx);
    assert!(find(&out, "E-Mail vorbereiten").is_some());
    assert!(find(&out, "Text der E-Mail").is_none());
    assert!(!app.approved && app.apply.saved_mail.is_none());
    let saved = app.db.load(app.id)?;
    assert_eq!(saved.entries[&key].draft, app.w.profile.cv);
    assert!(saved.entries.values().all(|e| e.mail_draft.is_none()));
    assert!(
        app.export_to(&key, Export::Bundle, dir.path().join("Mappe.pdf"))
            .is_err()
    );
    press_named(&mut app, &ctx, "E-Mail vorbereiten");
    assert!(find(&screen(&mut app, &ctx), "Text der E-Mail").is_some());
    assert_eq!(
        app.db
            .load(app.id)?
            .entries
            .values()
            .filter(|e| e.mail_draft.is_some())
            .count(),
        1
    );
    Ok(())
}

#[test]
fn an_enclosure_alone_never_allows_export_of_a_mail_or_packet() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    let file = app
        .db
        .add_file(app.id, "Anlage.pdf", &pdf("Kurs", "Beispiel")?)?;
    app.w.profile.documents.push(file);
    press_named(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    open(&mut app, &ctx, "Verlangte Unterlagen und Anlagen");
    press_named(&mut app, &ctx, "Anlage.pdf");
    press_named(&mut app, &ctx, "Vollständigen CV als Entwurf übernehmen");
    open(&mut app, &ctx, "E-Mail vorbereiten");
    app.w.entries.get_mut(&key).unwrap().draft.clear();
    let out = screen(&mut app, &ctx);
    assert!(find(&out, "Ich habe die Unterlagen").is_none());
    let entry = &app.w.entries[&key];
    assert_eq!(entry.documents, [app.w.profile.documents[0].id]);
    assert!(entry.draft.is_empty() && entry.letter.is_empty());
    assert!(app.w.profile.cv_file.is_none());
    for (export, name) in [(Export::Mail, "Brief.eml"), (Export::Bundle, "Mappe.pdf")] {
        // Even a stale approval cannot bypass the check at the export boundary.
        app.approved = true;
        let path = dir.path().join(name);
        assert!(app.export_to(&key, export, path.clone()).is_err());
        assert!(!path.exists() && app.pending.is_none());
    }
    Ok(())
}

#[test]
fn closing_the_view_cancels_confirmation_to_discard_mail() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    ctx.style_mut(|s| s.animation_time = 0.);
    press_named(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    press_named(&mut app, &ctx, "Vollständigen CV als Entwurf übernehmen");
    press_named(&mut app, &ctx, "E-Mail vorbereiten");
    press_named(&mut app, &ctx, "E-Mail-Entwurf verwerfen");
    assert!(find(&screen(&mut app, &ctx), "Endgültig verwerfen").is_some());
    press_named(&mut app, &ctx, "← Zur Liste");
    press_named(&mut app, &ctx, "Rust Developer");
    assert!(find(&screen(&mut app, &ctx), "Endgültig verwerfen").is_none());
    assert!(app.db.load(app.id)?.entries[&key].mail_draft.is_some());
    Ok(())
}

#[test]
fn discarding_mail_clears_the_undo_buffer_of_the_next_message() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    ctx.style_mut(|s| s.animation_time = 0.);
    press_named(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    press_named(&mut app, &ctx, "Vollständigen CV als Entwurf übernehmen");
    let original = documents::subject(&app.w.entries[&key]);
    app.w.entries.get_mut(&key).unwrap().mail_draft = Some(MailDraft {
        subject: "Verworfener Betreff".into(),
        ..Default::default()
    });
    app.save(&key)?;
    press_named(&mut app, &ctx, "E-Mail-Entwurf");
    press_named(&mut app, &ctx, "Betreff");
    assert!(typing(&ctx));
    press_named(&mut app, &ctx, "E-Mail-Entwurf verwerfen");
    press_named(&mut app, &ctx, "Endgültig verwerfen");
    press_named(&mut app, &ctx, "E-Mail vorbereiten");
    press_named(&mut app, &ctx, "Betreff");
    assert!(typing(&ctx));
    output(
        &mut app,
        &ctx,
        TALL,
        vec![Input::Key {
            key: Key::Z,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::COMMAND,
            physical_key: None,
        }],
    );
    assert_eq!(
        app.db.load(app.id)?.entries[&key]
            .mail_draft
            .as_ref()
            .unwrap()
            .subject,
        original
    );
    Ok(())
}

#[test]
fn indirect_navigation_cancels_destructive_controls_in_the_resume() -> Result<()> {
    for from_notice in [true, false] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = demo_app(dir.path())?;
        let key = app.w.entries.keys().next().unwrap().clone();
        app.decide(&key, "Merkliste")?;
        app.w.runs[0].scheduled = true;
        app.w.runs[0].unread = true;
        app.schedule = schedule::State::load(&app.w);
        app.db
            .add_document(app.id, &mut app.w.profile, "Anlage.pdf", b"A")?;
        app.open_page(Page::Resume);
        press_named(&mut app, &ctx, "Anlagen (1)");
        press_named(&mut app, &ctx, "Löschen: Anlage.pdf");
        assert!(find(&screen(&mut app, &ctx), "Endgültig löschen: Anlage.pdf").is_some());
        if from_notice {
            press_named(&mut app, &ctx, "Neue Stellen ansehen");
        } else {
            app.undo()?;
        }
        assert_eq!(app.page, Page::Results);
        app.open_page(Page::Resume);
        press_named(&mut app, &ctx, "Anlagen (1)");
        assert!(find(&screen(&mut app, &ctx), "Endgültig löschen: Anlage.pdf").is_none());
        assert!(find(&screen(&mut app, &ctx), "Löschen: Anlage.pdf").is_some());
        assert_eq!(app.db.load(app.id)?.profile.documents.len(), 1);
    }
    Ok(())
}

#[test]
fn opening_a_notice_disarms_the_previous_backup_replacement() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    app.w.runs[0].scheduled = true;
    app.w.runs[0].unread = true;
    app.schedule = schedule::State::load(&app.w);
    let path = dir.path().join("Sicherung.sqlite3");
    app.db.backup(&path)?;
    app.open_page(Page::Settings);
    app.check_backup(&path)?;
    finish(&mut app)?;
    press_named(
        &mut app,
        &ctx,
        "Aktuelle Daten durch diese Sicherung ersetzen",
    );
    assert!(
        !find(&screen(&mut app, &ctx), "Jetzt wiederherstellen")
            .unwrap()
            .is_disabled()
    );
    press_named(&mut app, &ctx, "Neue Stellen ansehen");
    assert_eq!(app.page, Page::Results);
    assert!(!app.data.confirmed);
    app.open_page(Page::Settings);
    assert!(
        find(&screen(&mut app, &ctx), "Jetzt wiederherstellen")
            .unwrap()
            .is_disabled()
    );
    assert!(!app.db.backups().exists());
    Ok(())
}

mod formats;
mod recovery;
mod selection;

mod glimmer;
mod tailoring;
