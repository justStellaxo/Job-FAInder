use super::*;

/// Check the painted text, including vertical clipping by either fixed bar.
fn painted<'a>(out: &'a FullOutput, prefix: &str) -> &'a egui::epaint::TextShape {
    out.shapes
        .iter()
        .find_map(|s| match &s.shape {
            Shape::Text(t)
                if t.galley.text().starts_with(prefix)
                    && s.clip_rect.contains_rect(t.visual_bounding_rect()) =>
            {
                Some(t)
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("Nicht vollständig sichtbar: {prefix}"))
}

#[test]
fn welcome_explains_the_copy_before_choosing_an_old_database() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = App::new(Store::open(dir.path())?, false)?;
    let ctx = egui::Context::default();
    style(&ctx);
    let out = settled(&mut app, &ctx, MINIMUM);
    let button = painted(&out, "Alte Datenbank importieren");
    let hint = painted(
        &out,
        "Beende die alte Version und wähle eine Kopie ihrer Datenbank.",
    );
    assert!(button.visual_bounding_rect().bottom() < hint.visual_bounding_rect().top());
    Ok(())
}

#[test]
fn zoomed_settings_show_the_scope_and_warning_with_the_focused_backup_button() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    ctx.style_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
    app.status.clear();
    press(&mut app, &ctx, ZOOMED, Modifiers::COMMAND, Key::Num7);
    let out = settled(&mut app, &ctx, ZOOMED);
    assert_nothing_cut(&out, "Einstellungen");
    let button = "Sicherung aller Profile erstellen";
    assert_eq!(focused(&ctx, &out).2, button);
    let mut y = 0.;
    for label in [
        "Einstellungen",
        "JobFINDER sichert alle Profile",
        "Die Datei ist unverschlüsselt",
        "Erst nach Prüfung und Bestätigung",
        button,
    ] {
        let rect = painted(&out, label).visual_bounding_rect();
        assert!(rect.top() >= y, "{label}: {rect:?}");
        y = rect.bottom();
    }
    Ok(())
}

#[test]
fn fresh_results_emphasise_unclear_sending_like_the_application_list() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    let entry = app
        .w
        .entries
        .values_mut()
        .find(|e| e.job.title == "Rust Developer")
        .unwrap();
    entry.status = "Versand prüfen".into();
    let results = settled(&mut app, &ctx, MINIMUM);
    let warning = &painted(&results, "Versand prüfen").galley.job.sections[0].format;
    let fresh = &painted(&results, "neu gefunden").galley.job.sections[0].format;
    assert_eq!(warning.color, ctx.style().visuals.warn_fg_color);
    assert_eq!(fresh.color, design::MUTED);
    assert!(warning.font_id.size > fresh.font_id.size);
    app.open_page(Page::Applications);
    let applications = settled(&mut app, &ctx, MINIMUM);
    let reference = &painted(&applications, "Versand prüfen").galley.job.sections[0].format;
    assert_eq!(warning.font_id, reference.font_id);
    assert_eq!(warning.color, reference.color);
    Ok(())
}

#[test]
fn notice_actions_stay_together_and_zoomed_dismissal_preserves_the_page() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    let keys = app.w.runs[0].keys.clone();
    app.run = Some(Run {
        time: "27.12.2026 10:00".into(),
        scheduled: true,
        fresh: keys.clone(),
        keys,
        ..Default::default()
    });
    app.save_run(None)?;
    app.status.clear();
    let dismiss = "Hinweis ausblenden";
    for (page, size) in [(Page::Search, MINIMUM), (Page::History, ZOOMED)] {
        app.open_page(page);
        let out = settled(&mut app, &ctx, size);
        let open = painted(&out, "Neue Stellen ansehen");
        let hide = painted(&out, dismiss);
        assert_eq!(open.pos.y, hide.pos.y);
        if size == ZOOMED {
            assert_eq!(open.galley.text(), "Neue Stellen ansehen (3)");
            let action = find(&out, "Neue Stellen ansehen").unwrap();
            assert_eq!(action.live(), Some(accesskit::Live::Polite));
            assert!(action.description().unwrap().contains("27.12.2026 10:00"));
        }
    }
    press_at(&mut app, &ctx, ZOOMED, dismiss);
    assert!(find(&settled(&mut app, &ctx, ZOOMED), dismiss).is_none());
    assert_eq!(app.page, Page::History);
    assert!(!app.db.load(app.id)?.runs[0].unread);
    Ok(())
}

// A change of width can wrap the footer and change the viewport again
// during layout. Check both the final drawing and the previous pass used
// for keyboard hit testing once both scroll adjustments have settled.
fn reflow(app: &mut App, ctx: &egui::Context, size: Vec2) -> FullOutput {
    settled(app, ctx, size);
    let out = settled(app, ctx, size);
    let id = ctx
        .memory(|m| m.focused())
        .expect("Fokus nach Größenwechsel");
    let control = ctx.read_response(id).unwrap();
    assert!(
        control.interact_rect.contains_rect(control.rect),
        "{control:?}"
    );
    out
}

#[test]
fn zoom_reveals_the_tab_target_without_undoing_manual_scrolling() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    ctx.style_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
    press(&mut app, &ctx, MINIMUM, Modifiers::COMMAND, Key::Num1);
    let label = "Gespeicherte Suchen";
    let target = tab_to(&mut app, &ctx, MINIMUM, label);

    // Keep focus on the same button while the page reflows under it.
    let out = reflow(&mut app, &ctx, ZOOMED);
    assert_eq!(focused(&ctx, &out).0, target);
    painted(&out, label);

    // Page Up deliberately moves away from the focused button.
    press(&mut app, &ctx, ZOOMED, Modifiers::NONE, Key::PageUp);
    settled(&mut app, &ctx, ZOOMED);
    let id = ctx.memory(|m| m.focused()).unwrap();
    assert_eq!(NodeId(id.value()), target);
    assert!(!ctx.read_response(id).unwrap().interact_rect.is_positive());
    Ok(())
}

#[test]
fn search_fields_keep_focus_and_local_undo_across_column_changes() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    ctx.style_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
    let key = app.w.runs[0].keys[0].clone();
    app.decide(&key, "Merkliste")?;
    press(&mut app, &ctx, MINIMUM, Modifiers::COMMAND, Key::Num1);
    for label in ["Rolle oder Stichwörter", "Ort oder Region"] {
        let read = |app: &App| {
            if label == "Ort oder Region" {
                app.w.profile.region.clone()
            } else {
                app.w.profile.query.clone()
            }
        };
        let (id, _, name) = focused(&ctx, &settled(&mut app, &ctx, MINIMUM));
        assert_eq!(name, label);
        let before = read(&app);
        output(&mut app, &ctx, MINIMUM, vec![Input::Text("X".into())]);
        let edited = read(&app);
        assert_ne!(edited, before);

        let out = reflow(&mut app, &ctx, ZOOMED);
        assert_eq!(focused(&ctx, &out).0, id);
        press(&mut app, &ctx, ZOOMED, Modifiers::COMMAND, Key::Z);
        assert_eq!(read(&app), before);
        assert_eq!(app.w.entries[&key].status, "Merkliste");

        let out = reflow(&mut app, &ctx, MINIMUM);
        assert_eq!(focused(&ctx, &out).0, id);
        press(&mut app, &ctx, MINIMUM, Modifiers::COMMAND, Key::Y);
        assert_eq!(read(&app), edited);
        press(&mut app, &ctx, MINIMUM, Modifiers::NONE, Key::Tab);
    }
    Ok(())
}

#[test]
fn roles_are_removable_chips_with_enter_paste_and_keyboard_focus() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    ctx.style_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
    press(&mut app, &ctx, NORMAL, Modifiers::COMMAND, Key::Num1);
    let role = "Rolle oder Stichwörter";
    let out = settled(&mut app, &ctx, NORMAL);
    assert_eq!(focused(&ctx, &out).2, role);
    let chip = find(&out, "Rust entfernen").expect("bestehende Rolle als Schaltfläche");
    assert_eq!(chip.role(), Role::Button);
    painted(&out, "Rust  ×");
    output(
        &mut app,
        &ctx,
        NORMAL,
        vec![Input::Text("Data Analyst".into())],
    );
    press(&mut app, &ctx, NORMAL, Modifiers::NONE, Key::Enter);
    let out = settled(&mut app, &ctx, NORMAL);
    assert_eq!(focused(&ctx, &out).2, role);
    assert!(find(&out, "Data Analyst entfernen").is_some());
    output(
        &mut app,
        &ctx,
        NORMAL,
        vec![Input::Paste("C++; C#\r\nRust, rust, Pflege".into())],
    );
    let out = settled(&mut app, &ctx, NORMAL);
    assert_eq!(
        app.db.load(app.id)?.profile.query,
        "Rust, Data Analyst, C++, C#, Pflege"
    );
    for term in ["C++", "C#", "Pflege"] {
        assert!(find(&out, &format!("{term} entfernen")).is_some());
    }
    press_at(&mut app, &ctx, NORMAL, "C++ entfernen");
    assert_eq!(app.w.profile.query, "Rust, Data Analyst, C#, Pflege");
    tab_to(&mut app, &ctx, NORMAL, "Data Analyst entfernen");
    press(&mut app, &ctx, NORMAL, Modifiers::NONE, Key::Enter);
    let out = settled(&mut app, &ctx, NORMAL);
    assert_eq!(focused(&ctx, &out).2, role);
    assert_eq!(app.w.profile.query, "Rust, C#, Pflege");
    assert!(find(&out, "Data Analyst entfernen").is_none());
    assert_eq!(app.w.runs.len(), 1);
    assert!(!app.busy());
    press(&mut app, &ctx, NORMAL, Modifiers::NONE, Key::Backspace);
    output(
        &mut app,
        &ctx,
        NORMAL,
        vec![Input::Text("fachkraft,".into())],
    );
    let out = settled(&mut app, &ctx, NORMAL);
    assert!(find(&out, "Pflegefachkraft entfernen").is_some());
    assert_eq!(app.w.profile.query, "Rust, C#, Pflegefachkraft");
    drop(app);
    let mut app = App::new(Store::open(dir.path())?, false)?;
    app.open_page(Page::Search);
    let out = settled(&mut app, &ctx, ZOOMED);
    assert_nothing_cut(&out, "Suchbegriffe");
    for word in ["Rust", "C#", "Pflegefachkraft"] {
        assert!(find(&out, &format!("{word} entfernen")).is_some());
    }
    Ok(())
}

#[test]
fn a_pending_role_is_included_on_the_first_click_and_never_moves_the_button() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    app.w.profile.query.clear();
    press(&mut app, &ctx, NORMAL, Modifiers::COMMAND, Key::Num1);
    output(
        &mut app,
        &ctx,
        NORMAL,
        vec![Input::Text("Data Analyst".into())],
    );
    press_at(&mut app, &ctx, NORMAL, "Offline-Demo starten");
    finish(&mut app)?;
    let saved = app.db.load(app.id)?;
    assert_eq!(saved.runs.len(), 2);
    assert_eq!(saved.runs[0].keys.len(), 1);
    assert_eq!(
        saved.entries[&saved.runs[0].keys[0]].job.title,
        "Data Analyst"
    );
    app.open_page(Page::Search);
    let out = settled(&mut app, &ctx, NORMAL);
    assert!(find(&out, "Data Analyst entfernen").is_some());
    Ok(())
}

#[test]
fn correcting_the_start_of_a_selected_list_keeps_the_caret_in_the_edited_role() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    app.w.profile.query = "Rust, Java".into();
    press(&mut app, &ctx, NORMAL, Modifiers::COMMAND, Key::Num1);
    settled(&mut app, &ctx, NORMAL);
    press(&mut app, &ctx, NORMAL, Modifiers::COMMAND, Key::A);
    press(&mut app, &ctx, NORMAL, Modifiers::NONE, Key::Home);
    for text in ["S", "e", "nior "] {
        output(&mut app, &ctx, NORMAL, vec![Input::Text(text.into())]);
    }
    app.finish_typing();
    assert_eq!(app.db.load(app.id)?.profile.query, "Senior Rust, Java");
    press(&mut app, &ctx, NORMAL, Modifiers::NONE, Key::Enter);
    let out = settled(&mut app, &ctx, NORMAL);
    assert!(find(&out, "Senior Rust entfernen").is_some());
    assert!(find(&out, "Java entfernen").is_some());
    Ok(())
}

#[test]
fn replacing_all_roles_or_switching_profiles_never_leaves_old_chips() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    let id = app.id;
    app.w.profile.query = "Rust, C++".into();
    press(&mut app, &ctx, NORMAL, Modifiers::COMMAND, Key::Num1);
    settled(&mut app, &ctx, NORMAL);
    press(&mut app, &ctx, NORMAL, Modifiers::COMMAND, Key::A);
    output(
        &mut app,
        &ctx,
        NORMAL,
        vec![Input::Paste("Koch, Küchenhilfe".into())],
    );
    assert_eq!(app.db.load(app.id)?.profile.query, "Koch, Küchenhilfe");
    let other = app.db.create(&Profile {
        name: "Andere Suche".into(),
        query: "Entwicklung".into(),
        ..Default::default()
    })?;
    for (profile, present, absent) in [(other, "Entwicklung", "Koch"), (id, "Koch", "Entwicklung")]
    {
        app.switch(profile)?;
        app.open_page(Page::Search);
        let out = settled(&mut app, &ctx, NORMAL);
        assert!(find(&out, &format!("{present} entfernen")).is_some());
        assert!(find(&out, &format!("{absent} entfernen")).is_none());
        assert!(find(&out, "Rust entfernen").is_none());
    }
    Ok(())
}

#[test]
fn the_search_starts_with_exactly_two_inputs_and_discloses_the_rest_locally() -> Result<()> {
    for size in [NORMAL, MINIMUM, ZOOMED] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = demo_app(dir.path())?;
        ctx.style_mut(|s| {
            s.animation_time = 0.;
            s.scroll_animation = egui::style::ScrollAnimation::none()
        });
        app.w.profile.region = "Berlin".into();
        app.w.profile.require_region = true;
        app.w.profile.targeted = true;
        app.w.profile.sources = vec![Source::new("SearXNG", ""), Source::new("Lever", "firma")];
        app.navigate(Page::Search, true);
        let out = settled(&mut app, &ctx, size);
        let tree = nodes(&out);
        let inputs = tree
            .values()
            .filter(|n| n.role() == Role::TextInput)
            .map(|n| name(&tree, n))
            .collect::<BTreeSet<_>>();
        assert_eq!(
            inputs,
            BTreeSet::from(["Ort oder Region".into(), "Rolle oder Stichwörter".into()])
        );
        assert_eq!(
            tree.values().filter(|n| n.role() == Role::CheckBox).count(),
            0
        );
        let button = find(&out, "Suchoptionen").unwrap();
        assert_eq!(button.is_expanded(), Some(false));
        assert_eq!(button.toggled(), Some(accesskit::Toggled::False));
        tab_to(&mut app, &ctx, size, "Suchoptionen");
        press(&mut app, &ctx, size, Modifiers::NONE, Key::Enter);
        let out = settled(&mut app, &ctx, size);
        assert!(find(&out, "Suchoptionen").unwrap().is_expanded().unwrap());
        for label in [
            "Alle Suchwörter im Titel",
            "Zielregion erforderlich",
            "Reine Präsenzstellen ausblenden",
            "Gewünschte Kenntnisse",
            "Firmen ausschließen",
        ] {
            assert!(find(&out, label).is_some(), "{label}");
        }
        let region = find(&out, "Zielregion erforderlich").unwrap();
        assert_eq!(region.toggled(), Some(accesskit::Toggled::True));
        assert!(!app.busy() && app.w.runs.len() == 1);
        assert_nothing_cut(&out, "Suchoptionen");
    }
    Ok(())
}

#[test]
fn result_and_application_filters_start_compact_and_keep_their_own_selection() -> Result<()> {
    for size in [NORMAL, MINIMUM, ZOOMED] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = demo_app(dir.path())?;
        ctx.style_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
        for entry in app.w.entries.values_mut() {
            entry.status = "Merkliste".into();
        }
        let tall = egui::vec2(size.x, 2800.);
        app.open_page(Page::Search);
        app.filter = Filter::default();
        app.view.reset_results();
        for page in [Page::Results, Page::Applications] {
            app.navigate(page, true);
            let out = settled(&mut app, &ctx, size);
            let tree = nodes(&out);
            let edits = tree
                .values()
                .filter(|n| {
                    matches!(
                        n.role(),
                        Role::TextInput | Role::ComboBox | Role::CheckBox | Role::RadioButton
                    )
                })
                .map(|n| name(&tree, n))
                // The profile selector in the sidebar is shared by all pages.
                .filter(|name| name != "Suchprofil")
                .collect::<BTreeSet<_>>();
            assert_eq!(
                edits,
                BTreeSet::from(["Filtern nach".into(), "Statusfilter".into()]),
                "{page:?}"
            );
            let toggle = find(&out, "Weitere Filter").unwrap();
            assert_eq!(toggle.is_expanded(), Some(false));
            assert_eq!(toggle.toggled(), Some(accesskit::Toggled::False));
            assert!(!app.filter.criteria.remote);
            tab_to(&mut app, &ctx, size, "Weitere Filter");
            press(&mut app, &ctx, size, Modifiers::NONE, Key::Enter);
            let expanded = settled(&mut app, &ctx, tall);
            assert_eq!(
                find(&expanded, "Weitere Filter").unwrap().toggled(),
                Some(accesskit::Toggled::True)
            );
            for label in [
                "Mindestpassung",
                "Remote oder hybrid",
                "Quelle",
                "Mindestgehalt pro Jahr",
            ] {
                assert!(find(&expanded, label).is_some(), "{page:?} {label}");
            }
            press_at(&mut app, &ctx, tall, "Remote oder hybrid");
            press_at(&mut app, &ctx, tall, "Weitere Filter");
            let out = settled(&mut app, &ctx, tall);
            assert!(find(&out, "Mindestpassung").is_none());
            assert!(find(&out, "Remote oder hybrid ×").is_some());
            assert!(app.filter.criteria.remote);
            press_at(&mut app, &ctx, tall, "Remote oder hybrid ×");
            assert!(!app.filter.criteria.remote);
        }
    }
    Ok(())
}

#[test]
fn select_all_replaces_roles_and_the_unfinished_term_even_in_one_frame() -> Result<()> {
    for partial in [false, true] {
        for paste in [false, true] {
            let dir = tempfile::tempdir()?;
            let (mut app, ctx) = demo_app(dir.path())?;
            app.w.profile.query = "Rust, Java".into();
            press(&mut app, &ctx, NORMAL, Modifiers::COMMAND, Key::Num1);
            let out = settled(&mut app, &ctx, NORMAL);
            assert!(find(&out, "Rust entfernen").is_some());
            assert!(find(&out, "Java entfernen").is_some());
            if partial {
                output(&mut app, &ctx, NORMAL, vec![Input::Text("Pfleg".into())]);
                assert_eq!(app.w.profile.query, "Rust, Java, Pfleg");
            }
            let select = |pressed| Input::Key {
                key: Key::A,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Modifiers::COMMAND,
            };
            let (insert, expected) = if paste {
                (
                    Input::Paste("Koch, Küchenhilfe".into()),
                    "Koch, Küchenhilfe",
                )
            } else {
                (Input::Text("Koch".into()), "Koch")
            };
            output(
                &mut app,
                &ctx,
                NORMAL,
                vec![select(true), select(false), insert],
            );
            app.finish_typing();
            assert_eq!(
                app.db.load(app.id)?.profile.query,
                expected,
                "partial={partial}, paste={paste}"
            );
            if !paste {
                output(&mut app, &ctx, NORMAL, vec![Input::Text("hilfe".into())]);
                assert_eq!(app.w.profile.query, "Kochhilfe");
                press(&mut app, &ctx, NORMAL, Modifiers::NONE, Key::Enter);
            }
            let out = settled(&mut app, &ctx, NORMAL);
            assert_eq!(focused(&ctx, &out).2, "Rolle oder Stichwörter");
            assert!(find(&out, "Rust entfernen").is_none());
            assert!(find(&out, "Java entfernen").is_none());
            assert!(
                find(
                    &out,
                    if paste {
                        "Küchenhilfe entfernen"
                    } else {
                        "Kochhilfe entfernen"
                    }
                )
                .is_some()
            );
        }
    }
    Ok(())
}

#[test]
fn live_source_focus_follows_the_feed_through_a_resize() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    ctx.style_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
    app.open_page(Page::Search);
    let wide = egui::vec2(1180., 1250.);
    press_at(&mut app, &ctx, wide, "Live-Quellen wählen");
    let feed = "Euro Remote Talent";
    let target = tab_to(&mut app, &ctx, wide, feed);
    for width in [850., 425., 1180., 850.] {
        let size = egui::vec2(width, wide.y);
        let (id, _, name) = focused(&ctx, &settled(&mut app, &ctx, size));
        assert_eq!(name, feed, "width {width}");
        assert_eq!(id, target);
    }
    press(
        &mut app,
        &ctx,
        egui::vec2(850., wide.y),
        Modifiers::NONE,
        Key::Space,
    );
    let saved = app.db.load(app.id)?;
    assert!(saved.profile.sources.contains(&Source::new(feed, "")));
    assert!(!saved.profile.sources.contains(&Source::new("Nomado24", "")));
    assert!(app.live.is_none());
    Ok(())
}

#[test]
fn short_hints_move_to_a_fresh_line_together_in_a_narrow_window() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    let narrow = egui::vec2(ZOOMED.x, 1000.);
    app.open_page(Page::Search);
    app.w.profile.region = "Hamburg".into();
    app.w.profile.radius = 25;
    let search = settled(&mut app, &ctx, narrow);
    let credit = painted(&search, "Ortsdaten: GeoNames");
    assert_eq!(credit.galley.rows.len(), 1);
    app.open_page(Page::Applications);
    app.reminders.agenda = true;
    let agenda = settled(&mut app, &ctx, narrow);
    let profile = painted(&agenda, "Profil „");
    assert_eq!(profile.galley.rows.len(), 1);
    assert!(
        profile.pos.y
            > painted(&agenda, "Aufgaben und Termine")
                .visual_bounding_rect()
                .bottom()
    );
    Ok(())
}

#[test]
fn results_keep_the_selected_distance_visible_without_the_editor() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    app.w.profile.region = "Hamburg".into();
    app.w.profile.radius = 25;
    app.open_page(Page::Results);
    let has_radius = |out: &FullOutput| {
        let tree = nodes(out);
        tree.values()
            .any(|node| node.role() == Role::ComboBox && name(&tree, node) == "Umkreis")
    };
    let initial = settled(&mut app, &ctx, NORMAL);
    assert!(!has_radius(&initial));
    assert!(find(&initial, "Umkreis: 25 km ×").is_some());
    press_at(&mut app, &ctx, NORMAL, "Weitere Filter");
    assert!(has_radius(&settled(&mut app, &ctx, NORMAL)));
    press_at(&mut app, &ctx, NORMAL, "Weitere Filter");
    press_at(&mut app, &ctx, NORMAL, "Umkreis: 25 km ×");
    assert_eq!(app.filter.radius, 0);
    assert_eq!(app.w.profile.radius, 25);
    Ok(())
}
