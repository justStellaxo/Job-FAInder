//! The shared decision belongs to the job. The editable text belongs to one source.
use super::*;

#[test]
fn the_source_link_finds_a_draft_from_both_the_list_and_the_employer_posting() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = app(dir.path())?;
    run(&mut app, &["Arbeitnow", "Personio"], false)?;
    let own = job("Personio").key();
    let ad = job("Arbeitnow").key();
    press_at(&mut app, &ctx, TALL, "Arbeitnow · Neu");
    edit(&mut app, &ctx, "Eigener Entwurf", "Meine Fassung");
    press_at(&mut app, &ctx, TALL, "← Zur Liste");
    let rows = shown(&mut app, &ctx);
    assert!(
        rows.contains(&"Arbeitnow · Neu · Entwurf".into()),
        "{rows:?}"
    );
    assert!(rows.contains(&"Personio · Neu".into()));
    assert!(!rows.iter().any(|text| text == "Entwurf"));

    app.w.profile.cv_file = Some(Attachment {
        id: 21,
        name: "Profil.pdf".into(),
        bytes: 42,
    });
    app.decide(&own, "Merkliste")?;
    let marked = "Arbeitnow · Merkliste · Entwurf";
    press_at(&mut app, &ctx, TALL, marked);
    assert_eq!(app.selected.as_ref(), Some(&ad));
    press_at(&mut app, &ctx, TALL, "← Zur Liste");
    press_at(&mut app, &ctx, TALL, "Koch (m/w/d)");
    assert_eq!(app.selected.as_ref(), Some(&own));
    let out = output(&mut app, &ctx, TALL, vec![]);
    assert!(find(&out, "Entwurf weiterbearbeiten").is_none());
    assert!(
        find(&out, "Eigener Entwurf")
            .unwrap()
            .value()
            .unwrap_or_default()
            .is_empty()
    );
    press_at(&mut app, &ctx, TALL, "Ich habe die Unterlagen");
    assert!(app.approved);
    press_at(&mut app, &ctx, TALL, &format!("Koch · {marked}"));
    assert_eq!(app.selected.as_ref(), Some(&ad));
    assert!(!app.approved);
    let out = output(&mut app, &ctx, TALL, vec![]);
    assert!(find(&out, "Entwurf weiterbearbeiten").is_some());
    assert_eq!(
        find(&out, "Eigener Entwurf").unwrap().value(),
        Some("Meine Fassung")
    );
    press_at(&mut app, &ctx, TALL, "Zur Ausgangsstelle");
    assert_eq!(app.selected.as_ref(), Some(&own));
    let saved = app.db.load(app.id)?;
    assert_eq!(saved.task_status(&ad), "Merkliste");
    assert_eq!(saved.entries[&ad].draft, "Meine Fassung");
    assert!(saved.entries[&own].draft.is_empty());
    Ok(())
}

#[test]
fn a_shared_submission_is_distinct_from_the_draft_at_a_different_source() -> Result<()> {
    for stage in ["Beworben", "Versand prüfen"] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = app(dir.path())?;
        run(&mut app, &["Arbeitnow", "Personio", "Jobicy"], false)?;
        let own = job("Personio").key();
        let ad = job("Arbeitnow").key();
        let empty = job("Jobicy").key();
        app.w.entries.get_mut(&own).unwrap().letter = "Versandfassung".into();
        app.w.entries.get_mut(&ad).unwrap().letter = "Zweite Fassung".into();
        app.w.entries.get_mut(&empty).unwrap().draft = " \n ".into();
        app.save(&ad)?;
        app.save(&empty)?;
        app.decide(&own, stage)?;
        let rows = shown(&mut app, &ctx);
        let marked = format!("Arbeitnow · Entwurf · „{stage}“ am anderen Fundort");
        let drafts: Vec<_> = rows.iter().filter(|s| s.contains("Entwurf")).collect();
        assert_eq!(drafts, [&marked], "{rows:?}");
        assert!(rows.contains(&format!("Personio · {stage}")));
        press_at(&mut app, &ctx, TALL, "Koch (m/w/d)");
        press_at(&mut app, &ctx, TALL, &format!("Koch · {marked}"));
        assert_eq!(app.selected.as_ref(), Some(&ad));
        let out = output(&mut app, &ctx, TALL, vec![]);
        assert!(find(&out, "Bewerbung vorbereiten").is_none());
        assert!(find(&out, "Entwurf weiterbearbeiten").is_none());
        assert_eq!(
            find(&out, "Text des Anschreibens").unwrap().value(),
            Some("Zweite Fassung")
        );
        assert!(!app.approved);
        let saved = app.db.load(app.id)?;
        assert_eq!(saved.entries[&own].status, stage);
        assert_eq!(saved.entries[&own].letter, "Versandfassung");
        assert_eq!(saved.entries[&ad].status, "Neu");
        assert!(saved.entries[&ad].applied_job.is_none());
    }
    Ok(())
}
