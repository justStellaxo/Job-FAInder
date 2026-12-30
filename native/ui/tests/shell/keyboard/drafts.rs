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
        app.finish_typing();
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
fn resuming_long_drafts_reveals_the_caret_before_typing_and_keeps_undo() -> Result<()> {
    for (field, keyboard) in [
        ("Eigener Entwurf", false),
        ("Text des Anschreibens", false),
        ("Eigener Entwurf", true),
        ("Text des Anschreibens", true),
    ] {
        let dir = tempfile::tempdir()?;
        let (mut original, _) = demo_app(dir.path())?;
        let key = rust_job(&original);
        let text = (1..=60)
            .map(|n| format!("Zeile {n} mit Übung"))
            .collect::<Vec<_>>()
            .join("\n");
        let entry = original.w.entries.get_mut(&key).unwrap();
        if field == "Eigener Entwurf" {
            entry.draft = text.clone();
        } else {
            entry.letter = text.clone();
        }
        original.save(&key)?;
        drop(original);

        let mut app = App::new(Store::open(dir.path())?, false)?;
        let ctx = egui::Context::default();
        style(&ctx);
        app.open_page(Page::Results);
        app.filter.text = "Rust".into();
        press_at(&mut app, &ctx, MINIMUM, "Rust Developer");
        let read = |app: &App| -> Result<String> {
            let saved = app.db.load(app.id)?;
            let entry = &saved.entries[&key];
            Ok(if field == "Eigener Entwurf" {
                entry.draft.clone()
            } else {
                entry.letter.clone()
            })
        };
        let resume = |app: &mut App| {
            if keyboard {
                tab_to(app, &ctx, MINIMUM, "Entwurf weiterbearbeiten");
                press(app, &ctx, MINIMUM, Modifiers::NONE, Key::Enter);
            } else {
                press_at(app, &ctx, MINIMUM, "Entwurf weiterbearbeiten");
            }
            // Let the normal scroll animation finish without sending any key.
            for _ in 0..30 {
                output(app, &ctx, MINIMUM, vec![]);
            }
            let out = settled(app, &ctx, MINIMUM);
            assert!(focused(&ctx, &out).2.starts_with(field));
            let id = ctx.memory(|m| m.focused()).unwrap();
            let editor = ctx.read_response(id).unwrap();
            assert!(editor.rect.height() > MINIMUM.y);
            let caret = out
                .platform_output
                .ime
                .expect("Keine Schreibmarke")
                .cursor_rect;
            assert!(
                editor.interact_rect.contains_rect(caret),
                "{field}: {caret:?} außerhalb von {:?}",
                editor.interact_rect
            );
        };

        resume(&mut app);
        assert_eq!(read(&app)?, text);
        output(&mut app, &ctx, MINIMUM, vec![Input::Text("!".into())]);
        app.finish_typing();
        assert_eq!(read(&app)?, format!("{text}!"));

        // The next jump must use the saved cursor, not always the last row.
        press(&mut app, &ctx, MINIMUM, Modifiers::CTRL, Key::Home);
        for _ in 0..30 {
            output(&mut app, &ctx, MINIMUM, vec![]);
        }
        app.select(None);
        settled(&mut app, &ctx, MINIMUM);
        app.select(Some(key.clone()));
        for _ in 0..30 {
            output(&mut app, &ctx, MINIMUM, vec![]);
        }
        resume(&mut app);
        let id = ctx.memory(|m| m.focused()).unwrap();
        let state = egui::TextEdit::load_state(&ctx, id).unwrap();
        assert_eq!(state.cursor.char_range().unwrap().primary.index, 0);
        press(&mut app, &ctx, MINIMUM, Modifiers::COMMAND, Key::Z);
        app.finish_typing();
        assert_eq!(read(&app)?, text);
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

#[test]
fn mac_draft_navigation_to_start_and_end_accepts_native_and_full_size_keyboard_shortcuts()
-> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    ctx.set_os(egui::os::OperatingSystem::Mac);
    ctx.style_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
    let key = rust_job(&app);
    let text = "Erste Zeile\nMittlere Zeile\nLetzte Zeile";
    app.w.entries.get_mut(&key).unwrap().draft = text.into();
    app.save(&key)?;
    app.select(Some(key.clone()));
    settled(&mut app, &ctx, NORMAL);
    press_named(&mut app, &ctx, "Entwurf weiterbearbeiten");
    settled(&mut app, &ctx, NORMAL);
    let id = ctx.memory(|m| m.focused()).unwrap();
    let end = text.chars().count();
    let mac = Modifiers {
        mac_cmd: true,
        command: true,
        ..Default::default()
    };
    for (modifiers, key, index) in [
        (mac, Key::ArrowUp, 0),
        (mac, Key::ArrowDown, end),
        (Modifiers::CTRL, Key::Home, 0),
        (Modifiers::CTRL, Key::End, end),
    ] {
        press(&mut app, &ctx, NORMAL, modifiers, key);
        let cursor = egui::TextEdit::load_state(&ctx, id)
            .unwrap()
            .cursor
            .char_range()
            .unwrap();
        assert_eq!(cursor.primary.index, index, "{key:?}");
        assert_eq!(cursor.secondary.index, index);
    }
    assert_eq!(app.db.load(app.id)?.entries[&key].draft, text);
    Ok(())
}
