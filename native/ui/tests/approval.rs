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
fn the_browser_accepts_original_cv_text_but_still_checks_the_form() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    show_form(&mut app, dir.path())?;
    let path = dir.path().join("Original.pdf");
    std::fs::write(&path, documents::pdf("CV", "Alex Beispiel\nRust und SQL")?)?;
    app.import_cv(&path);
    finish(&mut app)?;
    let out = output(&mut app, &ctx, TALL, vec![]);
    assert!(!find(&out, CHECK).unwrap().is_disabled());
    assert!(find(&out, "Für das Original im Browser bestätigen").is_none());
    assert!(app.w.profile.confirmed.is_empty());
    approve(&mut app, &ctx);
    app.w.profile.contact.last.push('x');
    assert!(!allowed(&mut app, &ctx));
    approve(&mut app, &ctx);
    app.import_cv(&path);
    finish(&mut app)?;
    assert!(!allowed(&mut app, &ctx));
    assert!(!app.db.locked(ADDRESS)?);
    Ok(())
}

#[test]
fn the_board_is_checked_before_any_form_reservation() -> Result<()> {
    for (response, warning, action) in [
        (
            Ok(sources::Batch::from(vec![])),
            "nicht mehr in der Stellenliste",
            SEND,
        ),
        (
            Err(anyhow!("Verbindung unterbrochen")),
            "Gültigkeit unklar",
            "Nur ausfüllen",
        ),
    ] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = demo_app(dir.path())?;
        let key = show_form(&mut app, dir.path())?;
        approve(&mut app, &ctx);
        app.detail.sample_board = Some(response);
        press_at(&mut app, &ctx, TALL, action);
        finish(&mut app)?;
        assert!(app.detail.sample_board.is_none());
        let e = &app.db.load(app.id)?.entries[&key];
        assert!(e.checked.contains(warning), "{}", e.checked);
        assert_eq!(e.missing_since.is_empty(), action != SEND);
        assert!(e.versions.is_empty() && e.applied_job.is_none());
        assert!(!app.db.locked(ADDRESS)?);
        let out = output(&mut app, &ctx, TALL, vec![]);
        assert_eq!(
            find(&out, "Jetzt einmal absenden").is_some(),
            action == SEND
        );
        assert_eq!(find(&out, "Jetzt nur ausfüllen").is_some(), action != SEND);
        assert!(
            frame_of(TALL.y, &mut app, &ctx, vec![])
                .iter()
                .any(|(label, _)| label.contains(warning))
        );
        press_at(&mut app, &ctx, TALL, "Zurück zur Prüfung");
        assert!(allowed(&mut app, &ctx));
        assert!(!app.db.locked(ADDRESS)?);
    }
    Ok(())
}

#[test]
fn a_new_or_changed_posting_cannot_reuse_the_checked_form() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    let key = show_form(&mut app, dir.path())?;
    let original = app.w.entries[&key].job.clone();
    approve(&mut app, &ctx);
    app.detail.sample_board = Some(Ok(vec![original.clone()].into()));
    press_at(&mut app, &ctx, TALL, SEND);
    finish(&mut app)?;
    let out = output(&mut app, &ctx, TALL, vec![]);
    assert!(find(&out, "Jetzt einmal absenden").is_some());
    assert!(!app.db.locked(ADDRESS)?);
    app.w.profile.contact.email = "anderer@example.org".into();
    assert!(!allowed(&mut app, &ctx));
    approve(&mut app, &ctx);
    let mut changed = original.clone();
    changed.title.push_str(" II");
    app.detail.sample_board = Some(Ok(vec![changed].into()));
    press_at(&mut app, &ctx, TALL, SEND);
    finish(&mut app)?;
    assert!(!allowed(&mut app, &ctx));
    assert!(app.status.contains("Anzeige geändert"));
    let e = &app.db.load(app.id)?.entries[&key];
    assert_eq!(e.job, original);
    assert!(e.versions.is_empty() && e.applied_job.is_none());
    assert!(!app.db.locked(ADDRESS)?);
    Ok(())
}

#[test]
fn lever_workplace_change_revokes_fill_and_send_without_reserving_the_form() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    show_form(&mut app, dir.path())?;
    let id = "33538a2f-d27d-4a96-8f05-fa4b0e4d940e";
    let address = format!("https://jobs.lever.co/example/{id}");
    let job = Job {
        id: format!("Lever:example:{id}"),
        source: "Lever".into(),
        url: address.clone(),
        title: "Rust Entwicklung in Bremen".into(),
        company: "Beispiel GmbH".into(),
        work_mode: Some(Mode::Remote),
        remote: true,
        ..Default::default()
    };
    let key = app
        .w
        .add(job.clone(), Some(Source::new("Lever", "example")))
        .unwrap();
    app.save(&key)?;
    app.select(Some(key.clone()));
    // The full search supplied a display name. The raw board repeats only its id.
    let mut raw = job;
    raw.company = "example".into();
    approve(&mut app, &ctx);
    app.detail.sample_board = Some(Ok(vec![raw.clone()].into()));
    press_at(&mut app, &ctx, TALL, SEND);
    finish(&mut app)?;
    assert!(
        find(
            &output(&mut app, &ctx, TALL, vec![]),
            "Jetzt einmal absenden"
        )
        .is_some()
    );

    raw.work_mode = Some(Mode::Onsite);
    raw.remote = false;
    // A check via the original link also has to cancel an earlier offer.
    for action in ["Anzeige noch offen?", "Nur ausfüllen", SEND] {
        app.detail.sample_board = Some(Ok(vec![raw.clone()].into()));
        press_at(&mut app, &ctx, TALL, action);
        finish(&mut app)?;
        assert!(app.status.contains("Arbeitsmodell"), "{}", app.status);
        assert!(!allowed(&mut app, &ctx));
        let out = output(&mut app, &ctx, TALL, vec![]);
        assert!(find(&out, "Jetzt einmal absenden").is_none());
        assert!(find(&out, "Jetzt nur ausfüllen").is_none());
        assert!(!app.db.locked(&format!("{address}/apply"))?);
        let e = &app.db.load(app.id)?.entries[&key];
        assert_eq!(e.job.mode(), Mode::Remote);
        assert!(e.versions.is_empty() && e.applied_job.is_none());
        if action != SEND {
            approve(&mut app, &ctx);
        }
    }
    Ok(())
}

#[test]
fn renewed_deadline_needs_a_fresh_review_but_no_extra_search() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    let key = show_form(&mut app, dir.path())?;
    let mut latest = app.w.entries[&key].job.clone();
    latest.details.expires = "2099-02-01".into();
    approve(&mut app, &ctx);
    app.detail.sample_board = Some(Ok(vec![latest.clone()].into()));
    press_at(&mut app, &ctx, TALL, SEND);
    finish(&mut app)?;
    assert!(app.status.contains("Bewerbungsfrist"));
    assert!(!app.status.contains("erneut durchsuchen"));
    assert!(!allowed(&mut app, &ctx));
    assert_eq!(
        app.db.load(app.id)?.entries[&key].job.details.expires,
        "2099-02-01"
    );
    approve(&mut app, &ctx);
    app.detail.sample_board = Some(Ok(vec![latest].into()));
    press_at(&mut app, &ctx, TALL, SEND);
    finish(&mut app)?;
    assert!(
        find(
            &output(&mut app, &ctx, TALL, vec![]),
            "Jetzt einmal absenden"
        )
        .is_some()
    );
    assert!(!app.db.locked(ADDRESS)?);
    Ok(())
}

#[test]
fn application_snapshot_names_a_deadline_change_even_when_text_is_identical() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    let key = show_form(&mut app, dir.path())?;
    let e = app.w.entries.get_mut(&key).unwrap();
    e.job.details.expires = "2099-01-01".into();
    e.applied_job = Some(e.job.clone());
    e.job.details.expires = "2099-02-01".into();
    let _ = frame_of(TALL.y, &mut app, &ctx, vec![]);
    let labels = frame_of(TALL.y, &mut app, &ctx, vec![]);
    assert!(
        labels
            .iter()
            .any(|(s, _)| s.contains("Anzeige bei der Bewerbung") && s.contains("Bewerbungsfrist"))
    );
    assert!(
        !labels
            .iter()
            .any(|(s, _)| s.contains("Anzeige bei der Bewerbung · unverändert"))
    );
    Ok(())
}

#[test]
fn the_original_link_requires_a_current_check_only_for_employer_boards() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    let key = show_form(&mut app, dir.path())?;
    let original = app.w.entries[&key].job.clone();
    let link =
        |app: &mut App| find(&output(app, &ctx, TALL, vec![]), "Originalanzeige öffnen").is_some();
    assert!(!link(&mut app));
    let entry = app.w.entries.get_mut(&key).unwrap();
    entry.closed = true;
    entry.job.details.expires = "2001-01-01".into();
    app.detail.sample_board = Some(Ok(vec![original].into()));
    press_at(&mut app, &ctx, TALL, "Originalanzeige prüfen und öffnen");
    finish(&mut app)?;
    assert!(link(&mut app));
    let e = &app.db.load(app.id)?.entries[&key];
    assert!(!e.job.details.expired() && !e.closed && e.missing_since.is_empty());
    app.w
        .entries
        .get_mut(&key)
        .unwrap()
        .job
        .url
        .push_str("?other");
    assert!(!link(&mut app));
    let e = app.w.entries.get_mut(&key).unwrap();
    e.board = None;
    e.job.source = "Manuell".into();
    e.job.url = "https://www.stepstone.de/example".into();
    assert!(link(&mut app));
    assert!(app.pending.is_none() && !app.db.locked(ADDRESS)?);
    Ok(())
}

#[test]
fn the_form_uses_the_group_decision_and_keeps_the_selected_target() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    let key = show_form(&mut app, dir.path())?;
    let mut other = app.w.entries[&key].job.clone();
    other.source = "Arbeitnow".into();
    other.id = "rust-1".into();
    other.url = "https://example.org/rust-1".into();
    let feed = app
        .w
        .add(other, Some(Source::new("Arbeitnow", "")))
        .unwrap();
    // Two separately recorded decisions before the repeated postings were linked.
    app.w.entries.get_mut(&key).unwrap().status = "Ignoriert".into();
    let e = app.w.entries.get_mut(&feed).unwrap();
    e.status = "Merkliste".into();
    e.decision_revision = 1;
    assert_eq!(app.w.status_key(&key), feed);
    approve(&mut app, &ctx);
    app.detail.sample_board = Some(Ok(vec![app.w.entries[&key].job.clone()].into()));
    press_at(&mut app, &ctx, TALL, "Nur ausfüllen");
    finish(&mut app)?;
    assert!(find(&output(&mut app, &ctx, TALL, vec![]), "Jetzt nur ausfüllen").is_some());
    app.decide(&feed, "Beworben")?;
    let out = output(&mut app, &ctx, TALL, vec![]);
    assert!(find(&out, "Jetzt nur ausfüllen").is_none());
    assert!(find(&out, SEND).is_none());
    assert!(!app.db.locked(ADDRESS)?);
    Ok(())
}

#[test]
fn releasing_a_moved_form_only_unlocks_the_original_attempt() -> Result<()> {
    for old_format in [false, true] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = demo_app(dir.path())?;
        let key = show_form(&mut app, dir.path())?;
        let moved = "https://job-boards.eu.greenhouse.io/example/jobs/123";
        let e = app.w.entries.get_mut(&key).unwrap();
        e.applied_job = Some(e.job.clone());
        app.db.reserve(app.id, &key, e, ADDRESS)?;
        if old_format {
            e.form_address.clear();
        }
        let mut other = e.clone();
        other.job.url = moved.into();
        let second = app.db.create(&Profile {
            name: "Zweites Profil".into(),
            ..Default::default()
        })?;
        app.db.reserve(second, "separate", &mut other, moved)?;
        let check = "Geprüft: Es wurde keine Bewerbung abgesendet";
        let release = "Sperre aufheben";
        press_at(&mut app, &ctx, TALL, check);
        assert!(
            !find(&output(&mut app, &ctx, TALL, vec![]), release)
                .unwrap()
                .is_disabled()
        );
        app.w.entries.get_mut(&key).unwrap().job.url = moved.into();
        app.save(&key)?;
        let tree = output(&mut app, &ctx, TALL, vec![]);
        assert!(find(&tree, release).unwrap().is_disabled());
        assert!(app.db.locked(ADDRESS)? && app.db.locked(moved)?);
        drop(app);
        let mut app = App::new(Store::open(dir.path())?, false)?;
        app.page = Page::Results;
        app.select(Some(key.clone()));
        let ctx = egui::Context::default();
        style(&ctx);
        press_at(&mut app, &ctx, TALL, check);
        press_at(&mut app, &ctx, TALL, release);
        assert!(!app.db.locked(ADDRESS)? && app.db.locked(moved)?);
        assert_eq!(app.db.load(app.id)?.entries[&key].status, "In Arbeit");
        let tree = output(&mut app, &ctx, TALL, vec![]);
        assert!(find(&tree, release).unwrap().is_disabled());
    }
    Ok(())
}

#[test]
fn repeated_omission_of_the_description_warns_without_an_endless_search_loop() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    let key = show_form(&mut app, dir.path())?;
    let mut partial = app.w.entries[&key].job.clone();
    app.w.entries.get_mut(&key).unwrap().job.description = "Rust und SQL".into();
    let board = app.w.entries[&key].board.clone();
    partial.description.clone_from(&partial.title);
    assert_eq!(app.w.add(partial.clone(), board), Some(key.clone()));
    assert!(app.w.entries[&key].job.details.retained_description);
    approve(&mut app, &ctx);
    app.detail.sample_board = Some(Ok(vec![partial.clone()].into()));
    press_at(&mut app, &ctx, TALL, SEND);
    finish(&mut app)?;
    let out = output(&mut app, &ctx, TALL, vec![]);
    assert!(find(&out, "Jetzt einmal absenden").is_some());
    assert!(app.status.contains("Anzeigentext fehlt"));
    assert!(!app.db.locked(ADDRESS)?);
    assert_eq!(
        app.db.load(app.id)?.entries[&key].job.description,
        "Rust und SQL"
    );
    press_at(&mut app, &ctx, TALL, "Zurück zur Prüfung");
    partial.location = "Anderer Ort".into();
    app.detail.sample_board = Some(Ok(vec![partial].into()));
    press_at(&mut app, &ctx, TALL, SEND);
    finish(&mut app)?;
    assert!(!allowed(&mut app, &ctx));
    assert!(app.status.contains("Anzeige geändert"));
    assert!(!app.db.locked(ADDRESS)?);
    Ok(())
}

#[test]
fn missing_browser_leaves_the_checked_form_unreserved_and_retryable() -> Result<()> {
    for (action, proceed) in [
        ("Nur ausfüllen", "Jetzt nur ausfüllen"),
        (SEND, "Jetzt einmal absenden"),
    ] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = demo_app(dir.path())?;
        let key = show_form(&mut app, dir.path())?;
        let before = app.w.entries[&key].clone();
        approve(&mut app, &ctx);
        app.assist.simulate_missing_browser = true;
        for _ in 0..2 {
            app.detail.sample_board = Some(Ok(vec![before.job.clone()].into()));
            press_at(&mut app, &ctx, TALL, action);
            finish(&mut app)?;
            assert!(app.detail.sample_board.is_none());
            press_at(&mut app, &ctx, TALL, proceed);
            assert!(
                app.error.contains("Chrome oder Chromium fehlt"),
                "{}",
                app.error
            );
            assert!(app.pending.is_none() && !app.db.locked(ADDRESS)?);
            let stored = app.db.load(app.id)?;
            for e in [&app.w.entries[&key], &stored.entries[&key]] {
                assert_eq!(e.status, before.status);
                assert!(e.applied_job.is_none() && e.applied_on.is_empty());
                assert!(e.versions.is_empty() && e.form_address.is_empty());
            }
            assert!(allowed(&mut app, &ctx));
        }
    }
    Ok(())
}

#[test]
fn jumps_to_output_and_form_are_local_and_grant_no_permissions() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    let key = show_form(&mut app, dir.path())?;
    ctx.style_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
    let size = egui::vec2(1024., 697.);
    let visible = |app: &mut App, text: &str| {
        let out = output(app, &ctx, size, vec![]);
        out.shapes.iter().any(|s|matches!(&s.shape, Shape::Text(t) if t.galley.text().contains(text) && s.clip_rect.contains_rect(t.visual_bounding_rect())))
    };
    for (link, section) in [
        ("Zur Prüfung und Ausgabe", "Prüfen und ausgeben"),
        ("Zur Formularhilfe", "Einzelbewerbung im sichtbaren Browser"),
    ] {
        app.select(Some(key.clone()));
        for _ in 0..4 {
            output(&mut app, &ctx, size, vec![]);
        }
        assert!(visible(&mut app, "Der erste Klick prüft die Stellenliste"));
        assert!(!visible(&mut app, section));
        press_at(&mut app, &ctx, size, link);
        for _ in 0..4 {
            output(&mut app, &ctx, size, vec![]);
        }
        assert!(visible(&mut app, section), "{section}");
        assert_eq!(app.w.entries[&key].status, "Neu");
        assert!(!app.approved && !app.busy() && !app.db.locked(ADDRESS)?);
        assert!(
            find(&output(&mut app, &ctx, size, vec![]), SEND)
                .unwrap()
                .is_disabled()
        );
        assert!(
            find(
                &output(&mut app, &ctx, size, vec![]),
                "Originalanzeige öffnen"
            )
            .is_none()
        );
    }
    Ok(())
}

mod owners;

#[test]
fn the_hosted_form_displays_its_actual_destination_and_keeps_the_shared_lock() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    let key = show_form(&mut app, dir.path())?;
    let url = "https://example.invalid/karriere/test?ref=extern";
    app.w.entries.get_mut(&key).unwrap().job.url = url.into();
    let _ = frame_of(TALL.y, &mut app, &ctx, vec![]);
    let form = frame_of(TALL.y, &mut app, &ctx, vec![])
        .into_iter()
        .map(|(s, _)| s)
        .collect::<Vec<_>>()
        .join("\n");
    let (_, review) = form
        .split_once("Einzelbewerbung im sichtbaren Browser")
        .unwrap();
    let (as_shown, _) = review.split_once(CHECK).expect("Freigabe");
    let destination = "https://job-boards.greenhouse.io/embed/job_app?for=example&token=123";
    assert!(as_shown.contains(destination), "{as_shown}");
    assert!(!as_shown.contains("ref=extern"));
    assert!(!review.contains(SEND));
    let out = output(&mut app, &ctx, TALL, vec![]);
    assert!(find(&out, "Nur ausfüllen").unwrap().is_disabled());
    press_at(&mut app, &ctx, TALL, CHECK);
    let out = output(&mut app, &ctx, TALL, vec![]);
    assert!(!find(&out, "Nur ausfüllen").unwrap().is_disabled());
    let e = &app.w.entries[&key];
    let actual = browser::posting_target(e.board.as_ref().unwrap(), &e.job).unwrap();
    assert_eq!(actual.address(), ADDRESS);
    assert!(!actual.submits());
    app.w.entries.get_mut(&key).unwrap().job.url = ADDRESS.into();
    assert!(!allowed(&mut app, &ctx));
    Ok(())
}

#[test]
fn an_original_pdf_approval_never_unlocks_an_excluded_word_draft_for_the_browser() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    let key = show_form(&mut app, dir.path())?;
    app.w.entries.get_mut(&key).unwrap().draft = "Alex Beispiel".into();
    press_at(&mut app, &ctx, TALL, "In der Mappe das Original-PDF");
    press_at(&mut app, &ctx, TALL, "Ich habe die Unterlagen");
    let out = output(&mut app, &ctx, TALL, vec![]);
    assert!(app.approved);
    assert!(
        find(&out, "Entwurf für diese Stelle als Word-Datei")
            .unwrap()
            .is_disabled()
    );
    assert!(!app.busy() && !app.db.locked(ADDRESS)?);
    press_at(&mut app, &ctx, TALL, "In der Mappe das Original-PDF");
    assert!(!app.approved);
    press_at(&mut app, &ctx, TALL, "Ich habe die Unterlagen");
    let out = output(&mut app, &ctx, TALL, vec![]);
    assert!(
        !find(&out, "Entwurf für diese Stelle als Word-Datei")
            .unwrap()
            .is_disabled()
    );
    assert!(!app.busy() && !app.db.locked(ADDRESS)?);
    Ok(())
}
