//! Skills outside the automatic list and attachments of the current profile.

use super::shell::{find, output, press_at};
use super::*;

const TALL: egui::Vec2 = egui::vec2(1180., 3000.);
const CONFIRM: &str = "Diese Kenntnis bestätigen";

fn enter_skill(app: &mut App, ctx: &egui::Context, term: &str) {
    press_at(app, ctx, TALL, "Kenntnis ergänzen");
    for pressed in [true, false] {
        let event = Input::Key {
            key: Key::A,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::COMMAND,
        };
        output(app, ctx, TALL, vec![event]);
    }
    output(app, ctx, TALL, vec![Input::Text(term.into())]);
}

#[test]
fn own_skill_requires_a_positive_whole_mention() {
    for cv in [
        "Korbfeinmechanik, Korbflechtkurse",
        "Zierkorbflechten",
        "Keine Erfahrung mit Korbflechten",
        "Keine Kenntnisse in\nKorbflechten",
        "Weder Töpfern noch Korbflechten",
        "Korbflechten beherrsche ich nicht",
        "Korbflechten: keine Erfahrung",
        "Ohne Erfahrung mit Töpfern, Korbflechten und Weben",
        "https://example.invalid/Korbflechten",
        "korbflechten@example.invalid",
    ] {
        assert_eq!(cv::skill_source(cv, "Korbflechten"), None, "{cv}");
    }
    let cv = "Kein Korbflechten. Seit 2020 Korbflechten in der Werkstatt";
    assert_eq!(
        cv::skill_source(cv, "korbflechten").as_deref(),
        Some("Seit 2020 Korbflechten in der Werkstatt")
    );
    assert_eq!(cv::skill_source(cv, "Kein Korbflechten"), None);
    assert_eq!(cv::skill_source(cv, "Korb.*"), None);
    assert_eq!(cv::skill_source("C++", "C"), None);
    let line = format!("{} Überbetriebliche Ausbildung", "ä".repeat(150));
    let quote = cv::skill_source(&line, "überbetriebliche Ausbildung").unwrap();
    assert!(quote.ends_with("Überbetriebliche Ausbildung") && line.contains(&quote));
}

#[test]
fn manual_skill_is_confirmed_individually_reranked_and_sourced_after_restart() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = App::new(Store::open(dir.path())?, false)?;
    app.new_name = "Handwerk".into();
    app.create()?;
    let path = dir.path().join("Lebenslauf.md");
    let passage = "Seit 2020 Korbflechten in der Werkstatt";
    std::fs::write(
        &path,
        format!("Rust\nKeine Kenntnisse in Töpferei\n{passage}"),
    )?;
    app.import_cv(&path);
    finish(&mut app)?;
    assert!(!cv::skills(&app.w.profile.cv).contains(&"Korbflechten".to_owned()));
    app.w.profile.skills = "Weben".into();
    let job = Job {
        title: "Werkstatt".into(),
        description: "Erfahrung im Korbflechten gesucht".into(),
        source: "Manuell".into(),
        id: "handwerk".into(),
        ..Default::default()
    };
    let key = app.w.add(job, None).unwrap();
    app.save(&key)?;
    assert_eq!(app.w.entries[&key].score, 0);
    app.page = Page::Resume;
    let ctx = egui::Context::default();
    style(&ctx);
    for term in ["Töpferei", "Korb", "Weben", "rust"] {
        enter_skill(&mut app, &ctx, term);
        assert!(find(&output(&mut app, &ctx, TALL, vec![]), CONFIRM).is_none());
    }
    enter_skill(&mut app, &ctx, "Korbflechten");
    let shown = frame_of(TALL.y, &mut app, &ctx, vec![]);
    assert!(shown.iter().any(|(s, _)| {
        s.starts_with("Gewünschte Kenntnisse aus der Suche und bestätigte Kenntnisse")
    }));
    let preview = format!("Fundstelle im Lebenslauf: {passage}");
    assert!(shown.iter().any(|(s, _)| s == &preview));
    assert!(app.w.profile.confirmed.is_empty());
    assert_eq!(app.w.entries[&key].score, 0);
    press_at(&mut app, &ctx, TALL, CONFIRM);
    assert_eq!(app.w.profile.confirmed, ["Korbflechten"]);
    assert_eq!(app.w.entries[&key].score, 50);
    let mut e = app.w.entries[&key].clone();
    e.letter = "Ich kenne Korbflechten.".into();
    let review = documents::evidence(&e, &app.w.profile, chrono::Local::now().date_naive());
    assert!(review.statements[0].confirmations.is_empty());
    assert!(review.statements[0].notes[0].contains(passage));
    let questions = documents::questions(&e.job, &app.w.profile.cv, &app.w.profile.confirmed);
    assert!(questions.iter().any(|q| q.contains(passage)));
    drop(app);
    let mut app = App::new(Store::open(dir.path())?, false)?;
    app.page = Page::Resume;
    assert_eq!(app.w.profile.confirmed, ["Korbflechten"]);
    assert_eq!(app.w.entries[&key].score, 50);
    press_at(&mut app, &ctx, TALL, "Kenntnisse prüfen");
    let shown = frame_of(TALL.y, &mut app, &ctx, vec![]);
    assert!(shown.iter().any(|(s, _)| s == passage));
    assert!(!shown.iter().any(|(s, _)| s.contains("nicht gefunden")));
    enter_skill(&mut app, &ctx, "KORBFLECHTEN");
    assert!(find(&output(&mut app, &ctx, TALL, vec![]), CONFIRM).is_none());
    std::fs::write(&path, "Keine Erfahrung mit Korbflechten")?;
    app.import_cv(&path);
    finish(&mut app)?;
    let shown = frame_of(TALL.y, &mut app, &ctx, vec![]);
    assert!(
        shown
            .iter()
            .any(|(s, _)| s == "im aktuellen Lebenslauf nicht gefunden")
    );
    assert!(!shown.iter().any(|(s, _)| s.contains(passage)));
    press_at(&mut app, &ctx, TALL, "Korbflechten");
    assert!(app.db.load(app.id)?.profile.confirmed.is_empty());
    assert_eq!(app.db.load(app.id)?.entries[&key].score, 0);
    Ok(())
}

#[test]
fn bulk_confirmation_skips_goals_third_parties_and_conflicts_but_keeps_real_examples() -> Result<()>
{
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = shell::demo_app(dir.path())?;
    app.w.profile.cv = concat!(
        "Ich möchte Rust lernen.\n",
        "Leistungen des externen Dienstleisters:\n• Python\n• Docker\n\n",
        "Keine Erfahrung mit\n• K8s\n\n",
        "Ich nutze Kubernetes täglich.\n",
        "Ich arbeite mit Python und SQL."
    )
    .into();
    app.w.profile.confirmed.clear();
    app.cv_skills = None;
    app.open_page(Page::Resume);
    press_at(&mut app, &ctx, TALL, "Kenntnisse prüfen");
    let out = output(&mut app, &ctx, TALL, vec![]);
    let python = find(&out, "Python").unwrap();
    assert_eq!(python.role(), accesskit::Role::CheckBox);
    assert_eq!(
        python.description(),
        Some("Ich arbeite mit Python und SQL.")
    );
    for other in ["Rust", "Kubernetes", "Docker"] {
        assert!(
            find(&out, other).is_none_or(|n| n.role() != accesskit::Role::CheckBox),
            "{other}"
        );
    }
    press_at(
        &mut app,
        &ctx,
        TALL,
        "Alle erkannten Kenntnisse bestätigen (2 offen)",
    );
    assert_eq!(app.db.load(app.id)?.profile.confirmed, ["Python", "SQL"]);
    for other in ["Rust", "Kubernetes", "K8s", "Docker"] {
        enter_skill(&mut app, &ctx, other);
        assert!(
            find(&output(&mut app, &ctx, TALL, vec![]), CONFIRM).is_none(),
            "{other}"
        );
    }
    assert_eq!(app.w.profile.confirmed, ["Python", "SQL"]);
    Ok(())
}

#[test]
fn a_new_personal_passage_is_used_for_custom_profile_skills() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = shell::demo_app(dir.path())?;
    app.w.profile.cv = concat!(
        "Lernziele\n• Korbflechten\n• Drechseln\n\n",
        "Ich arbeite mit Korbflechten in der Werkstatt.\n",
        "Aufgaben meiner Kollegen:\n• Wachsmodellbau\n\n",
        "Keine Erfahrung mit Webrahmen.\nIch bediene Webrahmen."
    )
    .into();
    app.w.profile.confirmed.clear();
    app.cv_skills = None;
    app.open_page(Page::Resume);
    press_at(&mut app, &ctx, TALL, "Kenntnisse prüfen");
    for term in ["Drechseln", "Wachsmodellbau", "Webrahmen"] {
        enter_skill(&mut app, &ctx, term);
        assert!(
            find(&output(&mut app, &ctx, TALL, vec![]), CONFIRM).is_none(),
            "{term}"
        );
    }
    enter_skill(&mut app, &ctx, "Korbflechten");
    let shown = frame_of(TALL.y, &mut app, &ctx, vec![]);
    assert!(shown.iter().any(|(s, _)| {
        s.starts_with("Fundstelle im Lebenslauf: Ich arbeite mit Korbflechten in der Werkstatt")
    }));
    press_at(&mut app, &ctx, TALL, CONFIRM);
    assert_eq!(app.db.load(app.id)?.profile.confirmed, ["Korbflechten"]);
    let out = output(&mut app, &ctx, TALL, vec![]);
    assert!(
        find(&out, "Korbflechten")
            .unwrap()
            .description()
            .unwrap()
            .contains("Werkstatt")
    );
    Ok(())
}

#[test]
fn an_old_confirmation_stays_removable_when_the_new_cv_only_mentions_a_goal() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = shell::demo_app(dir.path())?;
    app.w.profile.cv = "Ich möchte Rust lernen.".into();
    app.w.profile.confirmed = vec!["Rust".into()];
    app.w.profile.skills = "Rust".into();
    app.cv_skills = None;
    app.open_page(Page::Resume);
    press_at(&mut app, &ctx, TALL, "Kenntnisse prüfen");
    let out = output(&mut app, &ctx, TALL, vec![]);
    let rust = find(&out, "Rust").unwrap();
    assert_eq!(rust.role(), accesskit::Role::CheckBox);
    assert_eq!(rust.toggled(), Some(accesskit::Toggled::True));
    assert!(
        rust.description()
            .unwrap()
            .contains("nicht als eigene Kenntnis belegt")
    );
    press_at(&mut app, &ctx, TALL, "Rust");
    let p = app.db.load(app.id)?.profile;
    assert!(p.confirmed.is_empty());
    assert_eq!(p.skills, "Rust");
    let out = output(&mut app, &ctx, TALL, vec![]);
    assert!(find(&out, "Alle erkannten Kenntnisse bestätigen (1 offen)").is_none());
    Ok(())
}

#[test]
fn attachments_deduplicate_by_content_in_one_dialog_and_after_restart() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = App::new(Store::open(dir.path())?, false)?;
    app.new_name = "Profil A".into();
    app.create()?;
    let id = app.id;
    let original = dir.path().join("Zeugnis.pdf");
    let copy = dir.path().join("Kopie.pdf");
    let mut a = documents::pdf("Zeugnis", "Kurs A")?;
    let mut b = documents::pdf("Zeugnis", "Kurs B")?;
    // Even the same filename and length do not establish that the content matches.
    let len = a.len().max(b.len());
    a.resize(len, b'\n');
    b.resize(len, b'\n');
    assert_ne!(a, b);
    std::fs::write(&original, &a)?;
    std::fs::copy(&original, &copy)?;
    app.add_documents(vec![original.clone(), original.clone(), copy.clone()]);
    finish(&mut app)?;
    assert_eq!(app.w.profile.documents.len(), 1);
    let first = app.w.profile.documents[0].clone();
    assert_eq!(first.name, "Zeugnis.pdf");
    assert_eq!(app.db.file(first.id)?, a);
    assert!(app.status.contains("Bereits vorhanden") && app.status.contains("Kopie.pdf"));
    drop(app);
    let mut app = App::new(Store::open(dir.path())?, false)?;
    std::fs::write(&original, &b)?;
    app.add_documents(vec![copy.clone(), original]);
    finish(&mut app)?;
    let saved = app.db.load(id)?.profile.documents;
    assert_eq!(saved.len(), 2);
    assert_eq!(saved[0], first);
    assert_eq!(saved[1].name, first.name);
    assert_eq!(app.db.file(saved[1].id)?, b);
    assert!(app.status.contains("Kopie.pdf"));
    // An identical attachment in another profile stays independent.
    app.new_name = "Profil B".into();
    app.create()?;
    app.add_documents(vec![copy]);
    finish(&mut app)?;
    assert_eq!(app.w.profile.documents.len(), 1);
    assert_ne!(app.w.profile.documents[0].id, first.id);
    assert_eq!(app.db.file(app.w.profile.documents[0].id)?, a);
    let db = rusqlite::Connection::open_with_flags(
        dir.path().join("workspace.sqlite3"),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )?;
    let rows: i64 = db.query_row("SELECT count(*) FROM files", [], |row| row.get(0))?;
    assert_eq!(rows, 3);
    Ok(())
}

#[test]
fn a_long_cv_passage_can_be_deselected_without_adopting_an_ai_claim() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = shell::demo_app(dir.path())?;
    let cv = format!(
        "Rust {}\nSQL",
        "im Team mit verschiedenen Aufgaben ".repeat(24)
    );
    app.w.profile.cv = cv.clone();
    app.w.profile.confirmed = vec!["Rust".into(), "SQL".into()];
    app.cv_skills = None;
    let key = app.w.entries.keys().next().unwrap().clone();
    app.keep_answer(app.id, &key, false, false, "Die KI vermutet Cobol.".into())?;
    app.open_page(Page::Resume);
    press_at(&mut app, &ctx, TALL, "Kenntnisse prüfen");
    let out = output(&mut app, &ctx, TALL, vec![]);
    let skill = find(&out, "Rust").unwrap();
    assert_eq!(skill.role(), accesskit::Role::CheckBox);
    assert_eq!(skill.toggled(), Some(accesskit::Toggled::True));
    press_at(&mut app, &ctx, TALL, "Rust");
    let out = output(&mut app, &ctx, TALL, vec![]);
    assert_eq!(
        find(&out, "Rust").unwrap().toggled(),
        Some(accesskit::Toggled::False)
    );
    assert!(find(&out, "Cobol").is_none());
    let saved = app.db.load(app.id)?;
    assert_eq!(saved.profile.cv, cv);
    assert_eq!(saved.profile.confirmed, ["SQL"]);
    assert!(saved.entries[&key].analysis.contains("Cobol"));
    Ok(())
}
