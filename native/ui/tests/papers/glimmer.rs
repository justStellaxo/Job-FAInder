//! Exercise the real controls and worker with fictional inputs on loopback.
use super::*;
use crate::ai::glimmer::tests::fixture;
use serde_json::{Value, json};

const LOCAL: &str = "Glimmer auf diesem Rechner";
const ANALYSE: &str = "Stelle lokal analysieren";
const INTERVIEW: &str = "Gespräch lokal vorbereiten";
const INCLUDE: &str = "Vollständigen Lebenslauf mit Kontaktdaten lokal einbeziehen";
const JOB: &str = "Sie zählen Pakete.";
const CV: &str = "MARKER-ZEDER\nIch zähle Pakete.";

fn posting(dir: &std::path::Path) -> Result<(App, egui::Context, String)> {
    let (mut app, ctx) = demo_app(dir)?;
    click(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    app.w.profile.cv = CV.into();
    app.persist_profile()?;
    let item = app.w.entries.get_mut(&key).unwrap();
    item.job.description = JOB.into();
    item.analysis = "Bisherige Analyse".into();
    item.notes = "Vertrauliche Notiz".into();
    app.save(&key)?;
    Ok((app, ctx, key))
}

fn answer() -> Value {
    json!({"hints":[{"category":"task","job_quote":"Pakete","cv_quote":null,"statement":"Sie können alles."}]})
}

#[test]
fn old_profile_or_removed_posting_never_exposes_an_answer_in_another_view() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, _, key) = posting(dir.path())?;
    for (id, key) in [(app.id + 1, key.as_str()), (app.id, "deleted")] {
        let _ = app.keep_answer(id, key, false, false, "Privattext".into());
        assert!(app.answer.is_empty());
        assert!(!app.status.contains("Privattext"));
    }
    assert_eq!(
        app.db.load(app.id)?.entries[&key].analysis,
        "Bisherige Analyse"
    );
    Ok(())
}

#[test]
fn local_settings_probe_is_deliberate_and_consent_and_credentials_do_not_cross_providers()
-> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    app.open_page(Page::Settings);
    app.token = "sk-extern".into();
    app.include_cv = true;
    press_named(&mut app, &ctx, LOCAL);
    assert!(app.glimmer.is_some() && !app.include_cv && app.pending.is_none());
    assert!(find(&screen(&mut app, &ctx), "API-Schlüssel").is_none());
    assert!(find(&screen(&mut app, &ctx), "Lokaler Zugang").is_some());
    let (mut local, server) = fixture(200, json!({"ok":true}));
    local.session = None;
    app.glimmer = Some(local);
    assert!(!app.ai_ready());
    press_named(&mut app, &ctx, "Glimmer testen");
    finish(&mut app)?;
    let sent = server.join().unwrap();
    assert!(app.probe_result.contains("Glimmer") && app.ai_ready() && app.glimmer_probe);
    assert!(app.probe_result.contains("32.768"));
    for hidden in ["sk-extern", "Rust Developer", CV] {
        assert!(!sent.head.contains(hidden) && !sent.body.to_string().contains(hidden));
    }
    app.include_cv = true;
    press_named(&mut app, &ctx, "OpenAI");
    assert!(app.glimmer.is_none() && !app.include_cv && app.probe_result.is_empty());
    press_named(&mut app, &ctx, LOCAL);
    assert!(!app.ai_ready());
    assert!(app.glimmer.as_ref().unwrap().token.is_empty());
    drop(app);
    let restored = App::new(Store::open(dir.path())?, false)?;
    assert!(restored.glimmer.is_none() && restored.token.is_empty());
    Ok(())
}

#[test]
fn local_error_without_cv_permission_discloses_no_profile_or_cloud_key_and_keeps_saved_work()
-> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, key) = posting(dir.path())?;
    let (local, server) = fixture(503, json!({"error":{"message":CV}}));
    app.glimmer = Some(local);
    app.token = "sk-extern".into();
    let ui = shown(&mut app, &ctx).join(" ");
    assert!(ui.contains("Glimmer") && !ui.contains("api.openai.com"));
    assert!(find(&screen(&mut app, &ctx), "Kostenpflichtige Analyse").is_none());
    press_named(&mut app, &ctx, ANALYSE);
    let error = finish(&mut app).unwrap_err().to_string();
    let sent = server.join().unwrap();
    let input: Value = serde_json::from_str(sent.body["messages"][1]["content"].as_str().unwrap())?;
    assert_eq!(
        input,
        json!({"job":app.w.entries[&key].job.text(),"cv":null})
    );
    for hidden in ["MARKER-ZEDER", "sk-extern", "Vertrauliche Notiz"] {
        assert!(
            !error.contains(hidden)
                && !sent.body.to_string().contains(hidden)
                && !sent.head.contains(hidden)
        );
    }
    assert_eq!(app.w.entries[&key].analysis, "Bisherige Analyse");
    assert_eq!(
        app.db.load(app.id)?.entries[&key].analysis,
        "Bisherige Analyse"
    );
    assert!(app.glimmer.is_some() && app.pending.is_none());
    Ok(())
}

#[test]
fn local_interview_uses_one_cv_permission_and_stores_only_the_checked_result() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, key) = posting(dir.path())?;
    let (local, server) = fixture(200, answer());
    app.glimmer = Some(local);
    press_named(&mut app, &ctx, INCLUDE);
    assert!(app.include_cv && app.pending.is_none());
    press_named(&mut app, &ctx, INTERVIEW);
    assert!(!app.include_cv);
    finish(&mut app)?;
    let sent = server.join().unwrap();
    let input: Value = serde_json::from_str(sent.body["messages"][1]["content"].as_str().unwrap())?;
    assert_eq!(input, json!({"job":app.w.entries[&key].job.text(),"cv":CV}));
    let saved = &app.db.load(app.id)?.entries[&key];
    assert!(saved.interview.contains(JOB) && saved.interview.contains('?'));
    assert!(!saved.interview.contains("Sie können alles") && !saved.interview.contains("MARKER"));
    assert_eq!(saved.analysis, "Bisherige Analyse");
    assert!(!app.approved);
    Ok(())
}

#[test]
fn late_local_results_are_discarded_after_cancel_or_changes_to_profile_text_or_destination()
-> Result<()> {
    for case in 0..6 {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx, key) = posting(dir.path())?;
        let id = app.id;
        let (local, server) = fixture(200, answer());
        app.glimmer = Some(local);
        press_named(&mut app, &ctx, INCLUDE);
        press_named(&mut app, &ctx, ANALYSE);
        assert!(app.pending.is_some() && !app.include_cv);
        // Delivery has started, but the foreground has not applied the reply.
        server.join().unwrap();
        match case {
            0 => app.cancel_task(),
            1 => app.id += 1,
            2 => app.w.profile.cv.push_str(" Aktualisierung"),
            3 => app
                .w
                .entries
                .get_mut(&key)
                .unwrap()
                .job
                .description
                .push_str(" Änderung"),
            4 => app.glimmer = None,
            _ => app.w.entries.get_mut(&key).unwrap().analysis.clear(),
        }
        finish(&mut app)?;
        assert!(
            app.answer.is_empty() && app.late.is_none() && !app.include_cv,
            "{case}"
        );
        assert_eq!(
            app.w.entries[&key].analysis,
            if case == 5 { "" } else { "Bisherige Analyse" },
            "{case}"
        );
        assert_eq!(app.db.load(id)?.entries[&key].analysis, "Bisherige Analyse");
    }
    Ok(())
}

#[test]
fn local_cv_proposal_needs_explicit_selection_and_never_uses_cloud_controls() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, key) = posting(dir.path())?;
    let original = "• Ich habe mit Rust Tests automatisiert.\n";
    app.w.profile.cv = original.into();
    app.persist_profile()?;
    app.w.entries.get_mut(&key).unwrap().job.description =
        "Sie automatisieren Tests mit Rust.".into();
    app.save(&key)?;
    let (local, server) = fixture(
        200,
        json!({"edits":[{"cv_quote":"Ich habe mit Rust Tests automatisiert.","job_quote":"Sie automatisieren Tests mit Rust.","rewrite":"Tests mit Rust automatisiert."}]}),
    );
    app.glimmer = Some(local);
    press_named(&mut app, &ctx, "Lebenslauf mit KI anpassen");
    let ui = shown(&mut app, &ctx).join(" ");
    assert!(ui.contains("Glimmer") && !ui.contains("api.openai.com"));
    assert!(
        find(&screen(&mut app, &ctx), "Lokal anpassen")
            .unwrap()
            .is_disabled()
    );
    assert!(find(&screen(&mut app, &ctx), "API-Schlüssel").is_none());
    press_named(&mut app, &ctx, "Für diese Anfrage beide Texte lokal");
    press_named(&mut app, &ctx, "Lokal anpassen");
    finish(&mut app)?;
    let sent = server.join().unwrap();
    assert_eq!(
        sent.body["response_format"]["json_schema"]["name"],
        "tailored_cv"
    );
    assert!(app.w.entries[&key].draft.is_empty() && !app.approved);
    assert!(
        find(&screen(&mut app, &ctx), "Vorschau bearbeiten")
            .unwrap()
            .is_disabled()
    );
    press_named(&mut app, &ctx, "Änderung 1 auswählen");
    press_named(&mut app, &ctx, "Vorschau bearbeiten");
    press_named(&mut app, &ctx, "Als Stellenentwurf übernehmen");
    let saved = app.db.load(app.id)?;
    assert_eq!(
        saved.entries[&key].draft,
        "• Tests mit Rust automatisiert.\n"
    );
    assert_eq!(saved.profile.cv, original);
    assert!(!app.approved);
    Ok(())
}

#[test]
fn failed_ai_report_save_retains_the_original_in_memory_and_on_disk() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, _, key) = posting(dir.path())?;
    let db = rusqlite::Connection::open(dir.path().join("workspace.sqlite3"))?;
    db.execute_batch("CREATE TRIGGER blocked BEFORE INSERT ON entries BEGIN SELECT RAISE(ABORT,'MARKER-ZEDER'); END;")?;
    let error = app
        .keep_answer(app.id, &key, false, false, "Neue Analyse".into())
        .unwrap_err()
        .to_string();
    assert!(!error.contains("MARKER-ZEDER") && error.contains("bisherige"));
    assert_eq!(app.w.entries[&key].analysis, "Bisherige Analyse");
    assert_eq!(
        app.db.load(app.id)?.entries[&key].analysis,
        "Bisherige Analyse"
    );
    assert!(!app.unsaved.contains(&key));
    Ok(())
}

#[test]
fn unverified_local_service_does_not_offer_a_cloud_fallback_or_accept_cv_consent() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, _) = posting(dir.path())?;
    app.glimmer = Some(ai::Glimmer::default());
    app.token = "sk-extern".into();
    let ui = shown(&mut app, &ctx).join(" ");
    assert!(ui.contains("Glimmer") && ui.contains("Einstellungen"));
    let out = screen(&mut app, &ctx);
    for button in [INCLUDE, ANALYSE, INTERVIEW, "Kostenpflichtig"] {
        assert!(find(&out, button).is_none());
    }
    press_named(&mut app, &ctx, "Lebenslauf mit KI anpassen");
    let out = screen(&mut app, &ctx);
    assert!(find(&out, "Lokal anpassen").unwrap().is_disabled());
    assert!(find(&out, "Für diese Anfrage").unwrap().is_disabled());
    assert!(find(&out, "API-Schlüssel").is_none());
    assert!(app.pending.is_none() && !app.include_cv);
    Ok(())
}

#[test]
fn rejected_local_credentials_need_a_fresh_probe_but_busy_does_not() -> Result<()> {
    for code in [401, 403, 409, 429] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx, key) = posting(dir.path())?;
        let (local, server) = fixture(code, json!({"error":{"message":"MARKER-ZEDER"}}));
        app.glimmer = Some(local);
        app.probe_result = "Glimmer ist auf diesem Rechner erreichbar.".into();
        app.glimmer_probe = true;
        press_named(&mut app, &ctx, INCLUDE);
        press_named(&mut app, &ctx, ANALYSE);
        let error = finish(&mut app).unwrap_err().to_string();
        server.join().unwrap();
        assert!(!error.contains("MARKER-ZEDER"));
        assert!(!app.include_cv && app.glimmer.is_some());
        assert_eq!(app.w.entries[&key].analysis, "Bisherige Analyse");
        assert_eq!(app.ai_ready(), code == 429);
        if code != 429 {
            assert!(!app.probe_result.contains("erreichbar") && !app.glimmer_probe);
            assert!(error.contains("Einstellungen"));
            assert!(find(&screen(&mut app, &ctx), ANALYSE).is_none());
        }
    }
    Ok(())
}

#[test]
fn rejected_local_tailoring_resets_access_and_keeps_a_separate_web_probe() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, key) = posting(dir.path())?;
    let (local, server) = fixture(403, json!({"error":{"message":"MARKER-ZEDER"}}));
    app.glimmer = Some(local);
    app.probe_result = "Websuche bereit".into();
    press_named(&mut app, &ctx, "Lebenslauf mit KI anpassen");
    press_named(&mut app, &ctx, "Für diese Anfrage beide Texte lokal");
    press_named(&mut app, &ctx, "Lokal anpassen");
    let error = finish(&mut app).unwrap_err().to_string();
    server.join().unwrap();
    assert!(!error.contains("MARKER-ZEDER") && error.contains("Einstellungen"));
    assert!(!app.ai_ready() && !app.include_cv);
    assert_eq!(app.probe_result, "Websuche bereit");
    assert_eq!(app.db.load(app.id)?.profile.cv, CV);
    assert!(app.w.entries[&key].draft.is_empty());
    Ok(())
}

#[test]
fn ending_local_session_revokes_the_probe_and_preserves_the_saved_analysis() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, key) = posting(dir.path())?;
    let (local, server) = fixture(
        429,
        json!({"error":{"code":"session_ending","message":"MARKER-ZEDER"}}),
    );
    app.glimmer = Some(local);
    app.glimmer_probe = true;
    app.probe_result = "Glimmer erreichbar.".into();
    press_named(&mut app, &ctx, INCLUDE);
    press_named(&mut app, &ctx, ANALYSE);
    let error = finish(&mut app).unwrap_err().to_string();
    server.join().unwrap();
    assert!(error.contains("endet bald") && !error.contains("MARKER-ZEDER"));
    assert!(!app.include_cv && !app.glimmer_probe && !app.ai_ready());
    assert_eq!(app.w.entries[&key].analysis, "Bisherige Analyse");
    assert!(find(&screen(&mut app, &ctx), ANALYSE).is_none());
    Ok(())
}

#[test]
fn rejected_local_analysis_revokes_only_its_own_session_even_after_the_posting_changes()
-> Result<()> {
    for changed_provider in [false, true] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx, key) = posting(dir.path())?;
        let (local, server) = fixture(409, json!({"error":{"code":"session_changed"}}));
        app.glimmer = Some(local);
        app.glimmer_probe = true;
        app.probe_result = "Glimmer erreichbar.".into();
        press_named(&mut app, &ctx, ANALYSE);
        server.join().unwrap();
        app.w
            .entries
            .get_mut(&key)
            .unwrap()
            .job
            .description
            .push_str(" Neue Fassung");
        if changed_provider {
            app.glimmer.as_mut().unwrap().token.push('b');
        }
        app.include_cv = true;
        finish(&mut app)?;
        assert_eq!(app.ai_ready(), changed_provider);
        assert_eq!(app.glimmer_probe, changed_provider);
        assert_eq!(app.include_cv, changed_provider);
        assert_eq!(app.w.entries[&key].analysis, "Bisherige Analyse");
    }
    Ok(())
}

#[test]
fn closed_preview_does_not_hide_an_expired_local_session() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, key) = posting(dir.path())?;
    let (local, server) = fixture(429, json!({"error":{"code":"session_ending"}}));
    app.glimmer = Some(local);
    app.glimmer_probe = true;
    app.probe_result = "Glimmer erreichbar.".into();
    press_named(&mut app, &ctx, "Lebenslauf mit KI anpassen");
    press_named(&mut app, &ctx, "Für diese Anfrage beide Texte lokal");
    press_named(&mut app, &ctx, "Lokal anpassen");
    server.join().unwrap();
    app.select(None);
    finish(&mut app)?;
    assert!(!app.ai_ready() && !app.glimmer_probe && app.probe_result.is_empty());
    assert_eq!(app.db.load(app.id)?.profile.cv, CV);
    assert!(app.w.entries[&key].draft.is_empty());
    Ok(())
}

fn mail_hint() -> Job {
    crate::mail::Lead {
        title: "Lagerhilfe".into(),
        url: "https://firma.example.invalid/stelle/12".into(),
        sender: "versand.example.invalid".into(),
        date: "2025-02-13".into(),
    }
    .job()
}

#[test]
fn an_alert_with_only_mail_metadata_cannot_be_submitted_to_either_provider() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, key) = posting(dir.path())?;
    let entry = app.w.entries.get_mut(&key).unwrap();
    entry.job = mail_hint();
    entry.board = None;
    app.save(&key)?;
    app.token = "Erfundener Sitzungsschlüssel".into();
    let (local, server) = fixture(200, answer());
    for provider in [None, Some(local)] {
        app.glimmer = provider;
        assert!(app.ai_ready());
        let shown = shown(&mut app, &ctx).join(" ");
        for forbidden in [
            ANALYSE,
            INTERVIEW,
            INCLUDE,
            "Kostenpflichtige Analyse",
            "Kostenpflichtige Gesprächsvorbereitung",
            "Lebenslauf mit KI anpassen",
            "an OpenAI senden",
        ] {
            assert!(!shown.contains(forbidden), "{forbidden}");
        }
        assert!(shown.contains("Stelle erfassen") && shown.contains("demselben Link"));
        assert!(shown.contains("Bisherige Analyse"));
        assert!(app.pending.is_none());
    }
    let hint = &app.w.entries[&key].job;
    assert!(!hint.has_description());
    assert!(!hint.text().contains("versand.example.invalid"));
    assert!(!hint.text().contains("2025-02-13"));
    assert!(hint.description.contains("2025-02-13"));
    let job = Job {
        title: mail_hint().title,
        company: "Paketwerk".into(),
        description: JOB.into(),
        url: mail_hint().url,
        ..Default::default()
    };
    let _ = app.capture(job, "", false)?;
    let saved = &app.db.load(app.id)?.entries[&key];
    assert_eq!(saved.original_hint.as_deref(), Some(&mail_hint()));
    assert_eq!(saved.job.description, JOB);
    let shown = shown(&mut app, &ctx).join(" ");
    for label in [ANALYSE, INTERVIEW, INCLUDE, "Lebenslauf mit KI anpassen"] {
        assert!(shown.contains(label), "{label}");
    }
    press_named(&mut app, &ctx, ANALYSE);
    finish(&mut app)?;
    let sent = server.join().unwrap();
    let input: Value = serde_json::from_str(sent.body["messages"][1]["content"].as_str().unwrap())?;
    assert_eq!(input, json!({"job": saved.job.text(), "cv":null}));
    for hidden in ["versand.example.invalid", "2025-02-13", "Jobalarm"] {
        assert!(!sent.body.to_string().contains(hidden));
    }
    Ok(())
}

#[test]
fn a_late_report_notification_keeps_a_legacy_mail_sender_private() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, _, key) = posting(dir.path())?;
    let entry = app.w.entries.get_mut(&key).unwrap();
    entry.job = mail_hint();
    entry.job.description = JOB.into();
    entry.job.company = "Siehe Anzeige (Mail von versand.example.invalid)".into();
    entry.board = None;
    app.select(None);
    for interview in [false, true] {
        app.keep_answer(app.id, &key, interview, false, "Auswertung".into())?;
        assert!(app.status.contains("Lagerhilfe"));
        assert!(
            !app.status.contains("versand.example.invalid"),
            "{}",
            app.status
        );
    }
    Ok(())
}

#[test]
fn saved_and_copied_reports_exclude_spelled_out_contact_addresses() -> Result<()> {
    for (action, copy, interview) in [
        (ANALYSE, "Stellenanalyse kopieren", false),
        (INTERVIEW, "Gesprächsvorbereitung kopieren", true),
    ] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx, key) = posting(dir.path())?;
        app.w.profile.cv = "Ich nutze Rust, E-Mail alex [at] beispiel [punkt] invalid.".into();
        app.persist_profile()?;
        let job = &mut app.w.entries.get_mut(&key).unwrap().job;
        job.title = "Entwicklung".into();
        job.description = format!("{JOB} Erfahrung mit Rust ist erforderlich.");
        app.save(&key)?;
        let mut reply = answer();
        reply["hints"].as_array_mut().unwrap().push(json!({
            "category":"match","job_quote":"Rust","cv_quote":"Rust","statement":"Kenntnis"
        }));
        let (local, server) = fixture(200, reply);
        app.glimmer = Some(local);
        press_named(&mut app, &ctx, INCLUDE);
        press_named(&mut app, &ctx, action);
        finish(&mut app)?;
        server.join().unwrap();
        let entry = &app.db.load(app.id)?.entries[&key];
        let saved = if interview {
            &entry.interview
        } else {
            &entry.analysis
        };
        let copied = copy_report(&mut app, &ctx, copy);
        assert!(saved.contains(JOB) && copied.contains(saved));
        assert!(!copied.contains("alex"), "{copied}");
    }
    Ok(())
}

#[test]
fn local_analysis_never_sends_the_mail_sender_as_the_employer() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, key) = posting(dir.path())?;
    let entry = app.w.entries.get_mut(&key).unwrap();
    entry.job.company = "Siehe Anzeige (Mail von mail.example.invalid)".into();
    entry.job.source = "Jobalarm".into();
    entry.board = None;
    let expected = entry.job.with_employer(None).text();
    let (local, server) = fixture(200, answer());
    app.glimmer = Some(local);
    press_named(&mut app, &ctx, ANALYSE);
    finish(&mut app)?;
    let sent = server.join().unwrap();
    let input: Value = serde_json::from_str(sent.body["messages"][1]["content"].as_str().unwrap())?;
    assert_eq!(input, json!({"job":expected, "cv":null}));
    assert!(!sent.body.to_string().contains("mail.example.invalid"));
    assert!(app.w.entries[&key].analysis.contains(JOB));
    assert!(
        app.w.entries[&key]
            .job
            .company
            .contains("mail.example.invalid")
    );
    Ok(())
}

#[test]
fn a_stopped_model_removes_only_the_related_probe_and_consent() -> Result<()> {
    for changed in [false, true] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx, key) = posting(dir.path())?;
        let (local, server) = fixture(
            503,
            json!({"error":{"code":"model_unavailable","message":CV}}),
        );
        app.glimmer = Some(local);
        app.glimmer_probe = true;
        app.probe_result = "Glimmer erreichbar.".into();
        press_named(&mut app, &ctx, ANALYSE);
        server.join().unwrap();
        if changed {
            app.glimmer.as_mut().unwrap().token.push('b');
        }
        app.include_cv = true;
        let result = finish(&mut app);
        if changed {
            result?;
        } else {
            let error = result.unwrap_err().to_string();
            assert!(error.contains("verfügbar") && !error.contains("MARKER"));
        }
        assert_eq!(app.ai_ready(), changed);
        assert_eq!(app.glimmer_probe, changed);
        assert_eq!(app.include_cv, changed);
        assert_eq!(
            app.db.load(app.id)?.entries[&key].analysis,
            "Bisherige Analyse"
        );
    }
    Ok(())
}

#[test]
fn expired_local_probe_clears_consent_before_the_next_ui_action() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, key) = posting(dir.path())?;
    let (mut local, probe) = fixture(200, json!({"ok":true}));
    local.session = None;
    app.glimmer = Some(local);
    app.open_page(Page::Settings);
    press_named(&mut app, &ctx, "Glimmer testen");
    finish(&mut app)?;
    probe.join().unwrap();
    assert!(app.ai_ready() && app.glimmer_probe);
    app.open_page(Page::Results);
    app.select(Some(key.clone()));
    press_named(&mut app, &ctx, INCLUDE);
    assert!(app.include_cv);
    crate::ai::glimmer::tests::expire(app.glimmer.as_mut().unwrap());
    assert!(!app.ai_ready());
    let out = screen(&mut app, &ctx);
    assert!(find(&out, ANALYSE).is_none());
    assert!(find(&out, INCLUDE).is_none());
    assert!(!app.include_cv && !app.glimmer_probe);
    assert!(app.probe_result.contains("endet bald"));
    assert_eq!(
        app.db.load(app.id)?.entries[&key].analysis,
        "Bisherige Analyse"
    );
    Ok(())
}

#[test]
fn reconnecting_from_a_posting_preserves_the_place_and_never_sends_the_posting() -> Result<()> {
    for tailoring in [false, true] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx, key) = posting(dir.path())?;
        let (mut local, server) = fixture(200, json!({"ok":true}));
        app.glimmer = Some(local.clone());
        app.token = "sk-extern".into();
        if tailoring {
            press_named(&mut app, &ctx, "Lebenslauf mit KI anpassen");
            press_named(&mut app, &ctx, "Für diese Anfrage beide Texte lokal");
        } else {
            press_named(&mut app, &ctx, INCLUDE);
        }
        crate::ai::glimmer::tests::expire(&mut local);
        app.glimmer = Some(local);
        let text = shown(&mut app, &ctx);
        assert!(app.pending.is_none() && !app.include_cv);
        assert_eq!(text.iter().filter(|s| *s == "Glimmer testen").count(), 1);
        assert!(text.join(" ").contains("ohne Bewerbungsdaten"));
        press_named(&mut app, &ctx, "Glimmer testen");
        finish(&mut app)?;
        let sent = server.join().unwrap();
        assert_eq!(sent.body["response_format"]["json_schema"]["name"], "probe");
        assert!(!sent.head.to_lowercase().contains("x-glimmer-session"));
        for hidden in [
            "sk-extern",
            JOB,
            "MARKER-ZEDER",
            "Vertrauliche Notiz",
            "Rust Developer",
        ] {
            assert!(!sent.head.contains(hidden) && !sent.body.to_string().contains(hidden));
        }
        assert!(app.ai_ready() && app.glimmer_probe && app.probe_result.contains("32.768"));
        assert!(app.answer.is_empty() && app.late.is_none());
        assert_eq!(app.selected.as_ref(), Some(&key));
        let out = screen(&mut app, &ctx);
        assert!(find(&out, "Glimmer testen").is_none());
        assert!(find(&out, ANALYSE).is_some());
        assert!(!app.include_cv);
        if tailoring {
            assert!(find(&out, "Lokal anpassen").unwrap().is_disabled());
            press_named(&mut app, &ctx, "Für diese Anfrage beide Texte lokal");
            assert!(
                !find(&screen(&mut app, &ctx), "Lokal anpassen")
                    .unwrap()
                    .is_disabled()
            );
        }
        assert!(app.pending.is_none());
        let saved = app.db.load(app.id)?;
        assert_eq!(saved.profile.cv, CV);
        assert_eq!(saved.entries[&key].analysis, "Bisherige Analyse");
        assert!(saved.entries[&key].draft.is_empty());
    }
    Ok(())
}

#[test]
fn a_failed_inline_probe_never_replaces_a_saved_answer_or_activates_a_paid_action() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, key) = posting(dir.path())?;
    let (mut local, server) = fixture(401, json!({"error":{"message":CV}}));
    local.session = None;
    app.glimmer = Some(local);
    app.token = "sk-extern".into();
    press_named(&mut app, &ctx, "Glimmer testen");
    let error = finish(&mut app).unwrap_err().to_string();
    let sent = server.join().unwrap();
    assert_eq!(sent.body["max_tokens"], 64);
    assert!(error.contains("Verbindungstest") && !error.contains("MARKER"));
    assert_eq!(app.probe_result, error);
    assert!(app.answer.is_empty() && app.late.is_none() && !app.ai_ready());
    let out = screen(&mut app, &ctx);
    assert!(find(&out, ANALYSE).is_none());
    assert!(find(&out, "Kostenpflichtig").is_none());
    assert!(find(&out, "Glimmer testen").is_some());
    assert_eq!(app.selected.as_ref(), Some(&key));
    assert_eq!(
        app.db.load(app.id)?.entries[&key].analysis,
        "Bisherige Analyse"
    );
    Ok(())
}

#[test]
fn rechecking_glimmer_does_not_rebind_a_changed_posting_or_preview() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, key) = posting(dir.path())?;
    let (mut local, server) = fixture(200, json!({"ok":true}));
    local.session = None;
    app.glimmer = Some(local);
    press_named(&mut app, &ctx, "Lebenslauf mit KI anpassen");
    press_named(&mut app, &ctx, "Glimmer testen");
    app.w.entries.get_mut(&key).unwrap().job.description = "Neue Stellenbeschreibung.".into();
    finish(&mut app)?;
    server.join().unwrap();
    let out = screen(&mut app, &ctx);
    assert!(find(&out, "Lokal anpassen").is_none());
    assert!(!app.include_cv && app.pending.is_none());
    assert!(app.ai_ready() && app.answer.is_empty());
    assert!(app.w.entries[&key].draft.is_empty());
    Ok(())
}

#[test]
fn leaving_or_stopping_an_inline_probe_never_creates_a_late_job_answer() -> Result<()> {
    for cancel in [true, false] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx, key) = posting(dir.path())?;
        let (mut local, server) = fixture(200, json!({"ok":true}));
        local.session = None;
        app.glimmer = Some(local);
        press_named(&mut app, &ctx, "Glimmer testen");
        let sent = server.join().unwrap();
        assert_eq!(sent.body["max_tokens"], 64);
        if cancel {
            app.cancel_task();
        }
        app.select(None);
        finish(&mut app)?;
        assert_eq!(app.ai_ready(), !cancel);
        assert!(app.selected.is_none() && app.late.is_none() && app.answer.is_empty());
        assert!(!app.include_cv);
        assert_eq!(
            app.db.load(app.id)?.entries[&key].analysis,
            "Bisherige Analyse"
        );
    }
    Ok(())
}

#[test]
fn correcting_local_access_inside_the_consent_view_does_not_close_or_authorize_it() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, key) = posting(dir.path())?;
    let (mut local, server) = fixture(200, json!({"ok":true}));
    local.session = None;
    let token = std::mem::take(&mut local.token);
    app.glimmer = Some(local);
    press_named(&mut app, &ctx, "Lebenslauf mit KI anpassen");
    let field = find(&screen(&mut app, &ctx), "Lokaler Zugang").unwrap();
    assert_eq!(field.role(), accesskit::Role::PasswordInput);
    press_named(&mut app, &ctx, "Lokaler Zugang");
    output(&mut app, &ctx, TALL, vec![Input::Text(token.clone())]);
    assert!(app.pending.is_none());
    assert_eq!(app.glimmer.as_ref().unwrap().token, token);
    let text = shown(&mut app, &ctx).join(" ");
    assert!(!text.contains(&token));
    assert!(text.contains("Für diese Anfrage beide Texte lokal verarbeiten"));
    press_named(&mut app, &ctx, "Glimmer testen");
    finish(&mut app)?;
    let sent = server.join().unwrap();
    assert!(!sent.body.to_string().contains(&token));
    assert!(app.ai_ready() && !app.include_cv);
    assert!(
        find(&screen(&mut app, &ctx), "Lokal anpassen")
            .unwrap()
            .is_disabled()
    );
    assert_eq!(app.selected.as_ref(), Some(&key));
    crate::ai::glimmer::tests::expire(app.glimmer.as_mut().unwrap());
    screen(&mut app, &ctx);
    assert!(!app.status.contains("Glimmer") && !app.glimmer_probe);
    assert!(!app.include_cv && app.pending.is_none());
    Ok(())
}

#[test]
fn reconnect_can_replace_an_expired_access_before_the_first_probe() -> Result<()> {
    for tailoring in [true, false] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx, key) = posting(dir.path())?;
        let (mut local, server) = fixture(200, json!({"ok":true}));
        let old = "abgelaufener-testzugang-00001";
        let new = std::mem::replace(&mut local.token, old.into());
        crate::ai::glimmer::tests::expire(&mut local);
        app.glimmer = Some(local);
        if tailoring {
            press_named(&mut app, &ctx, "Lebenslauf mit KI anpassen");
        }
        let out = screen(&mut app, &ctx);
        assert_eq!(
            find(&out, "Lokaler Zugang").unwrap().role(),
            accesskit::Role::PasswordInput
        );
        press_named(&mut app, &ctx, "Lokaler Zugang");
        let select = Input::Key {
            key: Key::A,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::COMMAND,
        };
        output(
            &mut app,
            &ctx,
            TALL,
            vec![select, Input::Paste(new.clone())],
        );
        assert_eq!(app.glimmer.as_ref().unwrap().token, new);
        assert!(!app.ai_ready() && !app.include_cv && app.pending.is_none());
        press_named(&mut app, &ctx, "Glimmer testen");
        finish(&mut app)?;
        let sent = server.join().unwrap();
        assert!(sent.head.contains(&format!("Bearer {new}")) && !sent.head.contains(old));
        for secret in [old, new.as_str(), "MARKER-ZEDER"] {
            assert!(!sent.body.to_string().contains(secret));
        }
        assert!(app.ai_ready() && !app.include_cv && app.pending.is_none());
        assert_eq!(app.selected, Some(key));
        if tailoring {
            assert!(
                find(&screen(&mut app, &ctx), "Lokal anpassen")
                    .unwrap()
                    .is_disabled()
            );
        }
    }
    Ok(())
}

#[test]
fn reconnect_showing_an_error_offers_the_direct_probe_without_requiring_navigation() -> Result<()> {
    for code in [401, 403, 409, 503] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx, _) = posting(dir.path())?;
        let (mut local, server) = fixture(code, json!({"error":{"code":"model_unavailable"}}));
        local.session = None;
        app.glimmer = Some(local);
        press_named(&mut app, &ctx, "Glimmer testen");
        let error = finish(&mut app).unwrap_err().to_string();
        server.join().unwrap();
        assert!(
            error.contains("bei der Stelle") && error.contains("Glimmer testen"),
            "{error}"
        );
        assert!(!error.contains("Bitte die Einstellungen prüfen und den Test wiederholen"));
        assert!(!app.ai_ready() && !app.include_cv && app.answer.is_empty());
    }
    Ok(())
}

#[test]
fn reconnect_distinguishes_closing_an_adjustment_from_stopping_the_probe() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, _) = posting(dir.path())?;
    let (mut local, server) = fixture(200, json!({"ok":true}));
    local.session = None;
    app.glimmer = Some(local);
    press_named(&mut app, &ctx, "Lebenslauf mit KI anpassen");
    press_named(&mut app, &ctx, "Glimmer testen");
    let (_tx, rx) = std::sync::mpsc::channel();
    let pending = app.pending.replace(rx).unwrap();
    let out = screen(&mut app, &ctx);
    assert!(find(&out, "Aufgabe abbrechen").is_some());
    assert!(find(&out, "Anpassung schließen").is_some());
    press_named(&mut app, &ctx, "Anpassung schließen");
    assert!(find(&screen(&mut app, &ctx), "Lokal anpassen").is_none());
    assert!(app.pending.is_some() && !app.include_cv);
    app.pending = Some(pending);
    finish(&mut app)?;
    let sent = server.join().unwrap();
    assert_eq!(sent.body["max_tokens"], 64);
    assert!(!sent.body.to_string().contains("MARKER-ZEDER"));
    assert!(app.ai_ready() && !app.include_cv && app.answer.is_empty());
    Ok(())
}

#[test]
fn a_pending_cv_request_never_preselects_the_next_analysis_after_discard() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, key) = posting(dir.path())?;
    app.w.profile.cv = "Ich habe mit Rust Tests automatisiert.".into();
    app.w.entries.get_mut(&key).unwrap().job.description =
        "Sie automatisieren Tests mit Rust.".into();
    let (local, server) = fixture(
        200,
        json!({"edits":[{"cv_quote":"Ich habe mit Rust Tests automatisiert.","job_quote":"Sie automatisieren Tests mit Rust.","rewrite":"Tests mit Rust automatisiert."}]}),
    );
    app.glimmer = Some(local);
    press_named(&mut app, &ctx, "Lebenslauf mit KI anpassen");
    press_named(&mut app, &ctx, "Für diese Anfrage beide Texte lokal");
    press_named(&mut app, &ctx, "Lokal anpassen");
    let (_tx, rx) = std::sync::mpsc::channel();
    let pending = app.pending.replace(rx).unwrap();
    let out = screen(&mut app, &ctx);
    for control in [INCLUDE, ANALYSE, INTERVIEW] {
        assert!(find(&out, control).unwrap().is_disabled(), "{control}");
    }
    press_named(&mut app, &ctx, INCLUDE);
    app.pending = Some(pending);
    finish(&mut app)?;
    server.join().unwrap();
    press_named(&mut app, &ctx, "Vorschau verwerfen");
    assert!(!app.include_cv && app.pending.is_none() && app.w.entries[&key].draft.is_empty());
    assert!(
        !find(&screen(&mut app, &ctx), INCLUDE)
            .unwrap()
            .is_disabled()
    );
    Ok(())
}

fn copy_answer(app: &mut App, ctx: &egui::Context) -> String {
    copy_report(app, ctx, "Stellenanalyse kopieren")
}

fn copy_report(app: &mut App, ctx: &egui::Context, button: &str) -> String {
    let output = shell::press_output(app, ctx, TALL, button);
    let mut copies =
        output
            .platform_output
            .commands
            .into_iter()
            .filter_map(|command| match command {
                egui::OutputCommand::CopyText(text) => Some(text),
                _ => None,
            });
    let text = copies.next().unwrap();
    assert!(copies.next().is_none());
    text
}

#[test]
fn stored_local_answer_tracks_only_the_inputs_actually_used_after_reopening() -> Result<()> {
    for with_cv in [false, true] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx, key) = posting(dir.path())?;
        let (local, server) = fixture(200, answer());
        app.glimmer = Some(local);
        if with_cv {
            press_named(&mut app, &ctx, INCLUDE);
        }
        press_named(&mut app, &ctx, ANALYSE);
        finish(&mut app)?;
        server.join().unwrap();
        let original = app.db.load(app.id)?.entries[&key].analysis.clone();
        assert!(original.contains(JOB));
        drop(app);
        let mut app = App::new(Store::open(dir.path())?, false)?;
        app.select(Some(key.clone()));
        assert!(app.glimmer.is_none());
        let source = if with_cv {
            "Glimmer · Mit Lebenslauf"
        } else {
            "Glimmer · Ohne Lebenslauf"
        };
        let report = shown(&mut app, &ctx).join("\n");
        assert!(report.contains(source));
        assert!(!report.contains("seitdem geändert"));
        app.w.profile.cv = "Ich nutze SQL. NEUE-FASSUNG".into();
        app.persist_profile()?;
        let report = shown(&mut app, &ctx).join("\n");
        assert_eq!(report.contains("seitdem geändert"), with_cv);
        app.w.entries.get_mut(&key).unwrap().job.description = "Neue Aufgabe.".into();
        app.save(&key)?;
        let changed = if with_cv {
            "Stellenanzeige und Lebenslauf haben sich seitdem geändert."
        } else {
            "Die Stellenanzeige hat sich seitdem geändert."
        };
        assert!(shown(&mut app, &ctx).join("\n").contains(changed));
        let copy = copy_answer(&mut app, &ctx);
        for expected in [
            source,
            changed,
            "Stellenanalyse",
            "Rust Developer",
            &original,
        ] {
            assert!(copy.contains(expected), "{expected}");
        }
        for hidden in [
            "OpenAI",
            "MARKER-ZEDER",
            "NEUE-FASSUNG",
            "Neue Aufgabe.",
            "Vertrauliche Notiz",
        ] {
            assert!(!copy.contains(hidden));
        }
        assert_eq!(app.db.load(app.id)?.entries[&key].analysis, original);
    }
    Ok(())
}

#[test]
fn past_interview_carries_the_cv_change_notice_even_on_the_clipboard() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, key) = posting(dir.path())?;
    app.w.entries.get_mut(&key).unwrap().analysis.clear();
    let (local, server) = fixture(200, answer());
    app.glimmer = Some(local);
    press_named(&mut app, &ctx, INCLUDE);
    press_named(&mut app, &ctx, INTERVIEW);
    finish(&mut app)?;
    server.join().unwrap();
    app.w.profile.cv = "Neue Erfahrung.".into();
    app.persist_profile()?;
    let copy = copy_report(&mut app, &ctx, "Gesprächsvorbereitung kopieren");
    assert!(copy.contains("Gesprächsvorbereitung"));
    assert!(copy.contains("Glimmer · Mit Lebenslauf"));
    assert!(copy.contains("Der Lebenslauf hat sich seitdem geändert."));
    assert!(!copy.contains("Neue Erfahrung.") && !copy.contains("MARKER-ZEDER"));
    app.w.profile.cv = CV.into();
    assert!(
        !copy_report(&mut app, &ctx, "Gesprächsvorbereitung kopieren").contains("seitdem geändert")
    );
    Ok(())
}

#[test]
fn old_answers_without_source_information_are_identified_per_posting() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, _) = posting(dir.path())?;
    app.token = "Nicht für die Zwischenablage".into();
    let keys = app.w.entries.keys().take(2).cloned().collect::<Vec<_>>();
    assert_eq!(keys.len(), 2);
    let mut copies = Vec::new();
    for (i, key) in keys.into_iter().enumerate() {
        let e = app.w.entries.get_mut(&key).unwrap();
        let title = format!("Werkstatt {i}");
        e.job.title.clone_from(&title);
        e.analysis = "Stand 08.12.2026 10:45\nÄltere Antwort".into();
        app.select(Some(key));
        let copy = copy_answer(&mut app, &ctx);
        assert!(copy.contains(&title));
        assert!(copy.contains("Anbieter und Textstand unbekannt"));
        assert!(!copy.contains("OpenAI") && !copy.contains("Glimmer"));
        assert!(!copy.contains(&app.token));
        copies.push(copy);
    }
    assert_ne!(copies[0], copies[1]);
    Ok(())
}

#[test]
fn a_saved_cloud_answer_does_not_inherit_the_next_provider_or_access_data() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, key) = posting(dir.path())?;
    app.token = "Erfundener Sitzungsschlüssel".into();
    app.keep_answer(app.id, &key, false, false, "Hinweis für den Test.".into())?;
    app.glimmer = Some(ai::Glimmer::default());
    let copy = copy_answer(&mut app, &ctx);
    assert!(copy.contains("OpenAI · Ohne Lebenslauf"));
    assert!(!copy.contains("Glimmer") && !copy.contains(&app.token));
    let stored = serde_json::to_string(&app.db.load(app.id)?.entries[&key])?;
    assert!(!stored.contains("MARKER-ZEDER") && !stored.contains(&app.token));
    Ok(())
}

#[test]
fn deleting_an_answer_or_erasing_the_cv_forgets_the_corresponding_source() -> Result<()> {
    for erase_cv in [false, true] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx, key) = posting(dir.path())?;
        let (local, server) = fixture(200, answer());
        app.glimmer = Some(local);
        press_named(&mut app, &ctx, INCLUDE);
        press_named(&mut app, &ctx, ANALYSE);
        finish(&mut app)?;
        server.join().unwrap();
        let entry = |app: &App| -> Result<Value> {
            Ok(serde_json::to_value(&app.db.load(app.id)?.entries[&key])?)
        };
        let row = entry(&app)?;
        assert!(row["analysis_source"].is_object());
        assert!(!row.to_string().contains("MARKER-ZEDER"));
        assert!(
            !row.to_string()
                .contains(&app.glimmer.as_ref().unwrap().token)
        );
        if erase_cv {
            app.db.clear_cv(app.id, &mut app.w, Erase::default())?;
        } else {
            press_named(&mut app, &ctx, "Stellenanalyse löschen");
        }
        let row = entry(&app)?;
        assert!(row.get("analysis_source").is_none());
        assert_eq!(row["analysis"], "");
        assert_eq!(app.db.load(app.id)?.profile.cv.is_empty(), erase_cv);
    }
    Ok(())
}

#[test]
fn copying_an_answer_cannot_add_contact_details_from_an_imported_heading() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, key) = posting(dir.path())?;
    let entry = app.w.entries.get_mut(&key).unwrap();
    entry.job.company = "Siehe Anzeige (Mail von mail.example.invalid)".into();
    entry.job.source = "Jobalarm".into();
    entry.board = None;
    entry.job.title = "Rust Developer · Kontakt demo@example.invalid".into();
    entry.job.location = "Musterstraße 71".into();
    let copy = copy_answer(&mut app, &ctx);
    assert!(copy.contains("Stellenanalyse") && copy.contains("Bisherige Analyse"));
    assert!(!copy.contains("example.invalid") && !copy.contains("Musterstraße"));
    Ok(())
}

#[test]
fn the_proposal_counts_omitted_edits_without_displaying_rejected_text() -> Result<()> {
    for invalid in [0, 1, 2] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx, key) = posting(dir.path())?;
        let original = "• Ich habe mit Rust Tests automatisiert.\n• Ich habe in der Ausbildung Jugendliche begleitet.\n";
        app.w.profile.cv = original.into();
        app.persist_profile()?;
        app.w.entries.get_mut(&key).unwrap().job.description =
            "Sie automatisieren Tests mit Rust. Sie begleiten Jugendliche in der Ausbildung."
                .into();
        app.save(&key)?;
        let mut edits = vec![json!({
            "cv_quote":"Ich habe mit Rust Tests automatisiert.",
            "job_quote":"Sie automatisieren Tests mit Rust.",
            "rewrite":"Tests mit Rust automatisiert."
        })];
        if invalid > 0 {
            edits.push(json!({
                "cv_quote":"Ich habe in der Ausbildung Jugendliche begleitet.",
                "job_quote":"Sie begleiten Jugendliche in der Ausbildung.",
                "rewrite":"Jugendliche in der Ausbildung begleitet."
            }));
        }
        if invalid == 2 {
            edits.push(json!({
                "cv_quote":"Unbelegte Erfahrung mit Python.",
                "job_quote":"Python ist nicht erforderlich.",
                "rewrite":"Unbelegte Erfahrung mit Python ergänzt."
            }));
        }
        let (local, server) = fixture(200, json!({"edits": edits}));
        app.glimmer = Some(local);
        press_named(&mut app, &ctx, "Lebenslauf mit KI anpassen");
        press_named(&mut app, &ctx, "Für diese Anfrage beide Texte lokal");
        press_named(&mut app, &ctx, "Lokal anpassen");
        finish(&mut app)?;
        server.join().unwrap();
        let visible = shown(&mut app, &ctx).join(" ");
        match invalid {
            0 => assert!(!visible.contains("ausgelassen")),
            1 => assert!(visible.contains("Ein Vorschlag wurde ausgelassen.")),
            _ => assert!(visible.contains("2 Vorschläge wurden ausgelassen.")),
        }
        assert!(!visible.contains("Jugendliche in der Ausbildung begleitet."));
        assert!(!visible.contains("Unbelegte Erfahrung mit Python"));
        assert!(visible.contains("Tests mit Rust automatisiert."));
        assert!(find(&screen(&mut app, &ctx), "Änderung 2 auswählen").is_none());
        assert!(
            find(&screen(&mut app, &ctx), "Vorschau bearbeiten")
                .unwrap()
                .is_disabled()
        );
        assert_eq!(app.db.load(app.id)?.profile.cv, original);
        assert!(app.w.entries[&key].draft.is_empty() && !app.approved);
    }
    Ok(())
}

#[test]
fn local_disconnect_requires_another_probe_and_leaves_the_previous_report_intact() -> Result<()> {
    for partial_body in [false, true] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx, key) = posting(dir.path())?;
        let (local, server) = crate::ai::glimmer::tests::interrupted_fixture(partial_body);
        app.glimmer = Some(local);
        app.glimmer_probe = true;
        press_named(&mut app, &ctx, INCLUDE);
        press_named(&mut app, &ctx, ANALYSE);
        let message = finish(&mut app).unwrap_err().to_string();
        server.join().unwrap();
        assert!(!app.ai_ready() && !app.include_cv && !app.glimmer_probe);
        assert!(message.contains("Glimmer testen") && !message.contains("Geheim"));
        let out = screen(&mut app, &ctx);
        assert!(find(&out, ANALYSE).is_none());
        assert!(find(&out, "Glimmer testen").is_some());
        assert_eq!(
            app.db.load(app.id)?.entries[&key].analysis,
            "Bisherige Analyse"
        );
    }
    Ok(())
}

#[test]
fn a_controlled_early_stop_keeps_the_final_report_and_requires_a_new_probe() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, key) = posting(dir.path())?;
    let (local, server) = crate::ai::glimmer::tests::closing_fixture(answer());
    app.glimmer = Some(local);
    app.glimmer_probe = true;
    press_named(&mut app, &ctx, INCLUDE);
    press_named(&mut app, &ctx, ANALYSE);
    finish(&mut app)?;
    server.join().unwrap();
    let out = screen(&mut app, &ctx);
    assert!(!app.ai_ready() && !app.include_cv && !app.glimmer_probe);
    assert!(find(&out, ANALYSE).is_none());
    assert!(find(&out, "Glimmer testen").is_some());
    let saved = app.db.load(app.id)?;
    assert!(saved.entries[&key].analysis.contains(JOB));
    assert!(!saved.entries[&key].analysis.contains("Sie können alles."));
    Ok(())
}

#[test]
fn a_final_cv_suggestion_can_still_be_selected_after_the_service_stops() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, key) = posting(dir.path())?;
    let original = "• Ich habe mit Rust Tests automatisiert.\n";
    app.w.profile.cv = original.into();
    app.persist_profile()?;
    app.w.entries.get_mut(&key).unwrap().job.description =
        "Sie automatisieren Tests mit Rust.".into();
    app.save(&key)?;
    let (local, server) = crate::ai::glimmer::tests::closing_fixture(
        json!({"edits":[{"cv_quote":"Ich habe mit Rust Tests automatisiert.","job_quote":"Sie automatisieren Tests mit Rust.","rewrite":"Tests mit Rust automatisiert."}]}),
    );
    app.glimmer = Some(local);
    press_named(&mut app, &ctx, "Lebenslauf mit KI anpassen");
    press_named(&mut app, &ctx, "Für diese Anfrage beide Texte lokal");
    press_named(&mut app, &ctx, "Lokal anpassen");
    finish(&mut app)?;
    server.join().unwrap();
    assert!(!app.ai_ready());
    press_named(&mut app, &ctx, "Änderung 1 auswählen");
    press_named(&mut app, &ctx, "Vorschau bearbeiten");
    press_named(&mut app, &ctx, "Als Stellenentwurf übernehmen");
    let saved = app.db.load(app.id)?;
    assert_eq!(
        saved.entries[&key].draft,
        "• Tests mit Rust automatisiert.\n"
    );
    assert_eq!(saved.profile.cv, original);
    assert!(find(&screen(&mut app, &ctx), "Glimmer testen").is_some());
    Ok(())
}

#[test]
fn each_edit_checkbox_describes_its_own_evidence_and_local_shortening() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, key) = posting(dir.path())?;
    let original = "• Ich habe mit Rust Tests automatisiert.\n• Ich habe die Ausleihe betreut.\n";
    app.w.profile.cv = original.into();
    app.persist_profile()?;
    let job_a = "Sie automatisieren Tests mit Rust.";
    let job_b = "Sie betreuen die Ausleihe.";
    app.w.entries.get_mut(&key).unwrap().job.description = format!("{job_a} {job_b}");
    app.save(&key)?;
    let (local, server) = fixture(
        200,
        json!({"edits":[
            {"cv_quote":"Ich habe mit Rust Tests automatisiert.","job_quote":job_a,"rewrite":"Automatisierte Tests mit Rust."},
            {"cv_quote":"Ich habe die Ausleihe betreut.","job_quote":job_b,"rewrite":"Betreute die Ausleihe."},
            {"cv_quote":"MARKER-FREMD","job_quote":job_a,"rewrite":"MARKER-UNBELEGT"}
        ]}),
    );
    app.glimmer = Some(local);
    press_named(&mut app, &ctx, "Lebenslauf mit KI anpassen");
    press_named(&mut app, &ctx, "Für diese Anfrage beide Texte lokal");
    press_named(&mut app, &ctx, "Lokal anpassen");
    finish(&mut app)?;
    server.join().unwrap();
    let out = screen(&mut app, &ctx);
    for (number, job, before, after, other, shortened) in [
        (
            1,
            job_a,
            "Ich habe mit Rust Tests automatisiert.",
            "Mit Rust Tests automatisiert.",
            "Ausleihe",
            true,
        ),
        (
            2,
            job_b,
            "Ich habe die Ausleihe betreut.",
            "Betreute die Ausleihe.",
            "Rust",
            false,
        ),
    ] {
        let control = find(&out, &format!("Änderung {number} auswählen")).unwrap();
        assert_eq!(control.toggled(), Some(accesskit::Toggled::False));
        let description = control.description().unwrap_or_default();
        assert!(
            description.contains(job)
                && description.contains(before)
                && description.contains(after),
            "{description}"
        );
        assert_eq!(description.contains("Aus dem Original gekürzt"), shortened);
        assert!(!description.contains(other) && !description.contains("MARKER-"));
    }
    let visible = shown(&mut app, &ctx).join(" ");
    assert_eq!(visible.matches("Aus dem Original gekürzt").count(), 1);
    assert!(!visible.contains("Automatisierte Tests mit Rust.") && !visible.contains("MARKER-"));
    assert!(visible.contains("Ein Vorschlag wurde ausgelassen."));
    assert!(find(&out, "Vorschau bearbeiten").unwrap().is_disabled());
    press_named(&mut app, &ctx, "Änderung 1 auswählen");
    press_named(&mut app, &ctx, "Vorschau bearbeiten");
    press_named(&mut app, &ctx, "Als Stellenentwurf übernehmen");
    let saved = app.db.load(app.id)?;
    assert_eq!(saved.profile.cv, original);
    assert_eq!(
        saved.entries[&key].draft,
        "• Mit Rust Tests automatisiert.\n• Ich habe die Ausleihe betreut.\n"
    );
    assert!(!app.approved);
    Ok(())
}

#[test]
fn copying_and_deleting_the_interview_leaves_the_saved_analysis_intact() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, key) = posting(dir.path())?;
    app.keep_answer(app.id, &key, false, true, "Nur-Analyse".into())?;
    app.keep_answer(app.id, &key, true, false, "Nur-Gespräch".into())?;
    let first = app.db.load(app.id)?.entries[&key].clone();
    let out = screen(&mut app, &ctx);
    for label in [
        "Stellenanalyse kopieren",
        "Stellenanalyse löschen",
        "Gesprächsvorbereitung kopieren",
        "Gesprächsvorbereitung löschen",
    ] {
        assert!(find(&out, label).is_some(), "{label}");
    }
    let copy = copy_report(&mut app, &ctx, "Gesprächsvorbereitung kopieren");
    assert!(copy.contains("Nur-Gespräch") && !copy.contains("Nur-Analyse"));
    assert!(copy.contains("Ohne Lebenslauf") && !copy.contains("Mit Lebenslauf"));
    press_named(&mut app, &ctx, "Gesprächsvorbereitung löschen");
    assert_eq!(app.status, "Gesprächsvorbereitung gelöscht.");
    app.select(None);
    app.select(Some(key.clone()));
    let current = app.db.load(app.id)?.entries[&key].clone();
    assert_eq!(first.analysis, current.analysis);
    assert_eq!(
        serde_json::to_value(first.analysis_source)?,
        serde_json::to_value(current.analysis_source)?
    );
    assert!(current.interview.is_empty() && current.interview_source.is_none());
    let copy = copy_report(&mut app, &ctx, "Stellenanalyse kopieren");
    assert!(copy.contains("Nur-Analyse") && !copy.contains("Nur-Gespräch"));
    assert!(find(&screen(&mut app, &ctx), "Gesprächsvorbereitung löschen").is_none());
    Ok(())
}

#[test]
fn a_new_report_reopens_only_its_own_section_once_and_announces_success() -> Result<()> {
    for interview in [false, true] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx, key) = posting(dir.path())?;
        let (local, server) = fixture(200, answer());
        app.glimmer = Some(local);
        app.w.entries.get_mut(&key).unwrap().interview = "Bisheriges Gespräch".into();
        app.save(&key)?;
        let analysis = "Gespeicherte KI-Einschätzung";
        let preparation = "Gespeicherte KI-Gesprächsvorbereitung";
        for title in [analysis, preparation] {
            open(&mut app, &ctx, title);
        }
        let visible = shown(&mut app, &ctx).join(" ");
        assert!(
            !visible.contains("Bisherige Analyse") && !visible.contains("Bisheriges Gespräch"),
            "reports should start collapsed"
        );
        let (button, title, name, other) = if interview {
            (
                INTERVIEW,
                preparation,
                "Gesprächsvorbereitung",
                "Bisherige Analyse",
            )
        } else {
            (ANALYSE, analysis, "Stellenanalyse", "Bisheriges Gespräch")
        };
        press_named(&mut app, &ctx, button);
        finish(&mut app)?;
        server.join().unwrap();
        assert_eq!(app.status, format!("{name} gespeichert."));
        let out = output(&mut app, &ctx, TALL, vec![]);
        let tree = out.platform_output.accesskit_update.as_ref().unwrap();
        assert!(tree.nodes.iter().any(|(_, node)| {
            node.value() == Some(app.status.as_str())
                && node.live() == Some(accesskit::Live::Polite)
        }));
        let visible = shown(&mut app, &ctx).join(" ");
        assert!(
            visible.contains("Lokale Auswertung") && !visible.contains(other),
            "{name}"
        );
        open(&mut app, &ctx, title);
        let visible = shown(&mut app, &ctx).join(" ");
        assert!(!visible.contains("Lokale Auswertung") && !visible.contains(other));
    }
    Ok(())
}

#[test]
fn failing_to_delete_a_report_keeps_its_text_and_origin_in_memory_and_on_disk() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, key) = posting(dir.path())?;
    app.keep_answer(app.id, &key, false, true, "Einzelbeleg".into())?;
    let db = rusqlite::Connection::open(dir.path().join("workspace.sqlite3"))?;
    db.execute_batch("CREATE TRIGGER blocked BEFORE INSERT ON entries BEGIN SELECT RAISE(ABORT,'MARKER-FEHLER'); END;")?;
    press_named(&mut app, &ctx, "Stellenanalyse löschen");
    let stored = app.db.load(app.id)?;
    for item in [&app.w.entries[&key], &stored.entries[&key]] {
        assert!(item.analysis.contains("Einzelbeleg"));
        assert!(item.analysis_source.is_some());
    }
    assert!(app.error.contains("löschen") || app.error.contains("gelöscht"));
    assert!(!app.error.contains("MARKER-FEHLER") && !app.status.contains("gelöscht"));
    Ok(())
}

#[test]
fn a_new_answer_arriving_between_press_and_release_cannot_be_deleted_by_the_old_click() -> Result<()>
{
    for replace in [false, true] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx, key) = posting(dir.path())?;
        app.keep_answer(app.id, &key, false, false, "Erster Bericht".into())?;
        output(&mut app, &ctx, TALL, vec![]);
        let out = output(&mut app, &ctx, TALL, vec![]);
        let b = find(&out, "Stellenanalyse löschen")
            .unwrap()
            .bounds()
            .unwrap();
        let pos = egui::pos2(((b.x0 + b.x1) * 0.5) as f32, ((b.y0 + b.y1) * 0.5) as f32);
        let button = |pressed| Input::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        output(
            &mut app,
            &ctx,
            TALL,
            vec![Input::PointerMoved(pos), button(true)],
        );
        if replace {
            app.keep_answer(app.id, &key, false, true, "Neuer Bericht".into())?;
        }
        output(&mut app, &ctx, TALL, vec![button(false)]);
        let saved = app.db.load(app.id)?;
        for e in [&app.w.entries[&key], &saved.entries[&key]] {
            if replace {
                assert!(e.analysis.contains("Neuer Bericht"));
            } else {
                assert!(e.analysis.is_empty());
            }
            assert_eq!(e.analysis_source.is_some(), replace);
        }
    }
    Ok(())
}

#[test]
fn a_saved_report_for_a_different_job_has_a_private_status_and_no_effect_on_the_open_report()
-> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, key) = posting(dir.path())?;
    let second = app
        .w
        .entries
        .keys()
        .find(|other| **other != key)
        .unwrap()
        .clone();
    app.w.entries.get_mut(&second).unwrap().job.title = "Firma demo@example.invalid".into();
    open(&mut app, &ctx, "Gespeicherte KI-Einschätzung");
    app.keep_answer(app.id, &second, false, false, "Privater Testtext".into())?;
    assert!(app.status.contains("Stellenanalyse"));
    assert!(
        !app.status.contains("demo@example.invalid") && !app.status.contains("Privater Testtext")
    );
    let visible = shown(&mut app, &ctx).join(" ");
    assert!(!visible.contains("Bisherige Analyse") && !visible.contains("Privater Testtext"));
    assert!(
        app.db.load(app.id)?.entries[&second]
            .analysis
            .contains("Privater Testtext")
    );
    Ok(())
}
