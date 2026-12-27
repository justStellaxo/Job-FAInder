use super::*;

#[test]
fn a_reused_form_link_allows_preparation_but_cannot_release_another_send() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = App::new(Store::open(dir.path())?, false)?;
    app.new_name = "Alt".into();
    app.create()?;
    let address = "https://job-boards.greenhouse.io/example/jobs/123";
    let old = crate::mail::Lead {
        title: "Koch".into(),
        url: format!("{address}?utm_source=test"),
        date: String::new(),
        sender: "example.org".into(),
    }
    .job();
    let key = app.w.add(old, None).unwrap();
    app.decide(&key, "Beworben")?;
    app.new_name = "Neu".into();
    app.create()?;
    let mut e = entry("Greenhouse", "Greenhouse:example:123", address);
    e.job.source = "Greenhouse".into();
    e.job.title = "Gärtner".into();
    app.w.entries.insert(address.into(), e);
    app.select(Some(address.into()));
    let ctx = egui::Context::default();
    style(&ctx);
    let _ = ctx.run(Default::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| app.details(ui, address).unwrap());
    });
    assert!(!app.detail.applied_before());
    app.w.profile.contact = Contact {
        first: "Alex".into(),
        last: "Beispiel".into(),
        email: "alex@example.invalid".into(),
        ..Default::default()
    };
    app.approved = true;
    let (screen, _) = form_view(&mut app, address);
    assert!(screen.contains("Für diesen Formularlink"));
    assert!(screen.contains("Nur ausfüllen"));
    assert!(!screen.contains("Diese Bewerbung einmal absenden"));
    app.assist.checked = true;
    let target = target(&app.w.entries[address]).unwrap();
    let result = app.start(address, target, true, true);
    assert!(result.unwrap_err().to_string().contains("erneut prüfen"));
    assert!(app.pending.is_none() && !app.db.locked(address)?);
    Ok(())
}

#[test]
fn an_unreadable_prior_profile_never_permits_send_and_reopening_retries_the_check() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = App::new(Store::open(dir.path())?, false)?;
    app.new_name = "Alt".into();
    app.create()?;
    let other = app.id;
    app.new_name = "Neu".into();
    app.create()?;
    let key = "https://job-boards.greenhouse.io/example/jobs/123";
    let mut e = entry("Greenhouse", "Greenhouse:example:123", key);
    e.job.source = "Greenhouse".into();
    e.job.title = "Fachkraft".into();
    app.w.entries.insert(key.into(), e);
    app.w.profile.contact = Contact {
        first: "Alex".into(),
        last: "Beispiel".into(),
        email: "alex@example.invalid".into(),
        ..Default::default()
    };
    let db = rusqlite::Connection::open(dir.path().join("workspace.sqlite3"))?;
    db.execute("INSERT INTO entries VALUES(?,'alt','{')", [other])?;
    let open = |app: &mut App| {
        app.select(Some(key.into()));
        let ctx = egui::Context::default();
        style(&ctx);
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| app.details(ui, key).unwrap());
        });
        app.approved = true;
        form_view(app, key).0
    };
    let screen = open(&mut app);
    assert!(
        app.error
            .contains("Bewerbungen anderer Profile nicht lesbar")
    );
    assert!(!screen.contains("Diese Bewerbung einmal absenden"));
    assert!(screen.contains("Frühere Bewerbungen konnten nicht geprüft werden"));
    app.assist.checked = true;
    let result = app.start(key, target(&app.w.entries[key]).unwrap(), true, true);
    assert!(result.unwrap_err().to_string().contains("erneut prüfen"));
    assert!(app.pending.is_none() && !app.db.locked(key)?);
    db.execute("DELETE FROM entries WHERE profile=? AND key='alt'", [other])?;
    app.error.clear();
    assert!(open(&mut app).contains("Diese Bewerbung einmal absenden"));
    assert!(app.error.is_empty());
    Ok(())
}
