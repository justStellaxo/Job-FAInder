use super::*;

fn rust_job(app: &App) -> String {
    app.w
        .entries
        .iter()
        .find(|(_, e)| e.job.title == "Rust Developer")
        .unwrap()
        .0
        .clone()
}

fn visible(out: &FullOutput, text: &str) -> bool {
    out.shapes.iter().any(|s| {
        matches!(&s.shape, Shape::Text(t)
        if t.galley.text() == text && s.clip_rect.contains_rect(t.visual_bounding_rect()))
    })
}

#[test]
fn results_distinguish_editable_drafts_from_empty_fields_and_sent_documents() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    let key = rust_job(&app);
    app.filter.text = "Rust".into();
    app.w.profile.cv_file = Some(Attachment {
        id: 21,
        name: "Profil.pdf".into(),
        bytes: 42,
    });
    let e = app.w.entries.get_mut(&key).unwrap();
    e.draft = "  ".into();
    e.letter = "\n".into();
    e.mail_draft = Some(MailDraft {
        body: " ".into(),
        ..Default::default()
    });
    assert!(!visible(&settled(&mut app, &ctx, MINIMUM), "Entwurf"));
    for stage in [
        "Neu",
        "Merkliste",
        "In Arbeit",
        "Versand prüfen",
        "Beworben",
    ] {
        let e = app.w.entries.get_mut(&key).unwrap();
        e.letter = "Mein Anschreiben".into();
        e.status = stage.into();
        let out = settled(&mut app, &ctx, MINIMUM);
        assert_eq!(visible(&out, "Entwurf"), !details::sent(stage), "{stage}");
        if stage != "Neu" {
            assert!(visible(&out, stage), "{stage}");
        }
        assert!(visible(&out, "neu gefunden"));
    }
    Ok(())
}

#[test]
fn continuing_a_draft_focuses_its_editor_and_returns_to_the_same_filtered_row() -> Result<()> {
    for (page, number, field) in [
        (Page::Results, Key::Num2, "Eigener Entwurf"),
        (Page::Applications, Key::Num3, "Text des Anschreibens"),
        (Page::Results, Key::Num2, "Empfänger"),
        (Page::Applications, Key::Num3, "Empfänger"),
    ] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = demo_app(dir.path())?;
        ctx.style_mut(|s| {
            s.animation_time = 0.;
            s.scroll_animation = egui::style::ScrollAnimation::none();
        });
        let key = rust_job(&app);
        let e = app.w.entries.get_mut(&key).unwrap();
        let action = match field {
            "Eigener Entwurf" => {
                e.draft = "Rust und SQL".into();
                "Entwurf weiterbearbeiten"
            }
            "Text des Anschreibens" => {
                e.letter = "Guten Tag".into();
                "Entwurf weiterbearbeiten"
            }
            _ => {
                if page == Page::Applications {
                    app.w.profile.cv_file = Some(Attachment {
                        id: 21,
                        name: "Profil.pdf".into(),
                        bytes: 42,
                    });
                }
                e.mail_draft = Some(MailDraft {
                    subject: "Bewerbung".into(),
                    ..Default::default()
                });
                "Zum E-Mail-Entwurf"
            }
        };
        app.save(&key)?;
        app.open_page(page);
        app.filter.text = "Rust".into();
        press_at(&mut app, &ctx, MINIMUM, "Rust Developer");
        let out = settled(&mut app, &ctx, MINIMUM);
        assert!(find(&out, "Bewerbung vorbereiten").is_none());
        assert!(visible(&out, action));
        press_at(&mut app, &ctx, MINIMUM, action);
        output(&mut app, &ctx, MINIMUM, vec![]);
        let out = settled(&mut app, &ctx, MINIMUM);
        assert!(focused(&ctx, &out).2.starts_with(field), "{field}");
        assert_eq!(app.selected.as_ref(), Some(&key));
        let stored = app.db.load(app.id)?;
        let saved = &stored.entries[&key];
        assert_eq!(saved.status, "Neu");
        assert!(
            saved.activity.is_empty() && saved.applied_on.is_empty() && saved.applied_job.is_none()
        );
        assert!(!app.approved && !app.busy());
        output(&mut app, &ctx, MINIMUM, vec![Input::Text("Zusatz".into())]);
        let edited = &app.db.load(app.id)?.entries[&key];
        let value = match field {
            "Eigener Entwurf" => &edited.draft,
            "Text des Anschreibens" => &edited.letter,
            _ => &edited.mail_draft.as_ref().unwrap().to,
        };
        assert!(value.contains("Zusatz"), "{field}");
        press(&mut app, &ctx, MINIMUM, Modifiers::COMMAND, number);
        let out = settled(&mut app, &ctx, MINIMUM);
        assert_eq!((app.page, app.selected.as_ref()), (page, None));
        assert_eq!(app.filter.text, "Rust");
        assert_eq!(focused(&ctx, &out).2, "Rust Developer");
    }
    Ok(())
}

#[test]
fn empty_or_unavailable_postings_never_offer_to_continue_a_draft() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    let key = rust_job(&app);
    let e = app.w.entries.get_mut(&key).unwrap();
    e.draft = "  ".into();
    e.letter = " ".into();
    e.mail_draft = Some(MailDraft::default());
    app.select(Some(key.clone()));
    let out = settled(&mut app, &ctx, MINIMUM);
    assert!(find(&out, "Bewerbung vorbereiten").is_some());
    assert!(find(&out, "Entwurf weiterbearbeiten").is_none());
    assert!(find(&out, "Zum E-Mail-Entwurf").is_none());
    let e = app.w.entries.get_mut(&key).unwrap();
    e.draft = "Entwicklung".into();
    e.job.details.expires = "2001-01-02".into();
    let out = settled(&mut app, &ctx, MINIMUM);
    assert!(visible(&out, "Bewerbungsfrist abgelaufen · 02.01.2001"));
    assert!(find(&out, "Entwurf weiterbearbeiten").is_none());
    assert!(find(&out, "Zu den Unterlagen").is_some());
    Ok(())
}
