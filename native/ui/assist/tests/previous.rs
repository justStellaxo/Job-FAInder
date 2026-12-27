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
