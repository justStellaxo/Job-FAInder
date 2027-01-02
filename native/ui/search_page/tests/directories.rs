use super::*;

#[test]
fn portal_filter_combines_group_and_name_before_listing_links() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = start(dir.path())?;
    click(&mut app, &ctx, ALL[2]);
    for (query, expected) in [
        ("oesterreich  stepstone", "StepStone AT"),
        ("AERZTE fachportale", "Ärztestellen *"),
        ("fuer bundesagentur", "Bundesagentur für Arbeit"),
        ("republik boerse", "Jobbörse Republik Österreich *"),
    ] {
        app.finder.portal_filter = query.into();
        let items = frame(&mut app, &ctx, TALL, vec![]);
        let pos = |text| {
            items
                .iter()
                .position(|(s, ..)| s == text)
                .unwrap_or_else(|| panic!("{query} · {text}"))
        };
        assert!(pos("1 von 116 Portalen") < pos(expected));
        assert!(!items.iter().any(|(s, ..)| s == "StepStone"));
    }
    app.finder.portal_filter = "keinegruppe".into();
    assert!(sees(&mut app, &ctx, "0 von 116 Portalen"));
    assert!(sees(&mut app, &ctx, "Kein Portal gefunden"));
    click(&mut app, &ctx, "Portalfilter zurücksetzen");
    assert!(sees(&mut app, &ctx, "116 von 116 Portalen"));
    assert!(sees(&mut app, &ctx, "Österreich · 24"));
    assert!(!app.busy() && app.w.profile.sources.is_empty());
    Ok(())
}

#[test]
fn individual_portal_links_announce_which_terms_the_browser_receives() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = start(dir.path())?;
    app.w.profile.query = "Pflege".into();
    app.w.profile.region = "Köln".into();
    app.w.profile.sources = vec![Source::new("Jobicy", "")];
    click(&mut app, &ctx, "Portale im Browser (116)");
    assert!(sees(&mut app, &ctx, "Titel für Portale · Pflege"));
    assert!(sees(&mut app, &ctx, "Ort für Portale · Köln"));
    assert!(sees(&mut app, &ctx, "Live suchen  ·  1 Quelle"));
    ctx.enable_accesskit();
    let links = |app: &mut App| {
        let out = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, TALL)),
                ..Default::default()
            },
            |ctx| app.render(ctx),
        );
        assert!(
            !out.platform_output
                .commands
                .iter()
                .any(|cmd| matches!(cmd, egui::OutputCommand::OpenUrl(_)))
        );
        out.platform_output
            .accesskit_update
            .unwrap()
            .nodes
            .into_iter()
            .filter(|(_, n)| n.role() == accesskit::Role::Link)
            .filter_map(|(_, n)| Some((n.label()?.to_owned(), n.description()?.to_owned())))
            .collect::<std::collections::BTreeMap<_, _>>()
    };
    let both = links(&mut app);
    assert!(both["StepStone"].contains("Titel „Pflege“ und Ort „Köln“"));
    assert!(both["Randstad"].contains("nur mit Titel „Pflege“"));
    assert!(both["hokify"].contains("ohne Suchbegriffe"));
    app.w.profile.query.clear();
    let city = links(&mut app);
    assert!(city["StepStone"].contains("ohne Suchbegriffe"));
    assert!(city["LinkedIn"].contains("nur mit Ort „Köln“"));
    app.w.profile.region = "Remote".into();
    let remote = links(&mut app);
    assert!(remote["LinkedIn"].contains("nur mit Ort „Remote“"));
    assert!(remote["jobs.ch"].contains("ohne Suchbegriffe"));
    assert!(!app.busy());
    Ok(())
}

#[test]
fn employer_directory_can_reset_an_empty_selection_and_shows_the_total() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = compact_search(dir.path())?;
    app.finder.employer_filter = "unbekanntes unternehmen".into();
    click(&mut app, &ctx, "Arbeitgeber wählen");
    assert!(sees(&mut app, &ctx, "0 von 88 Arbeitgebern · 0 angezeigt"));
    click(&mut app, &ctx, "Auswahl zurücksetzen");
    assert!(sees(&mut app, &ctx, "88 von 88 Arbeitgebern"));
    app.finder.employer_filter = "oebb bahn".into();
    assert!(sees(&mut app, &ctx, "1 von 88 Arbeitgebern · 1 angezeigt"));
    assert!(!app.busy() && app.w.profile.sources.is_empty());
    Ok(())
}

#[test]
fn filtering_active_boards_keeps_hidden_sources_when_removing_a_match() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = start(dir.path())?;
    let mut sources = starters().collect::<Vec<_>>();
    sources.extend((1..=8).map(|id| Source::new("Lever", &format!("firma-{id}"))));
    app.w.profile.sources = sources.clone();
    app.w
        .profile
        .employers
        .insert("Lever firma-3".into(), "Büro Mitte".into());
    app.finder.board_filter = "buero lever".into();
    click(&mut app, &ctx, "Aktive Firmenquellen");
    assert!(sees(&mut app, &ctx, "1 von 8 Firmenquellen angezeigt"));
    assert!(sees(&mut app, &ctx, "Lever firma-3 · noch kein"));
    assert!(!sees(&mut app, &ctx, "Lever firma-1 · noch kein"));
    assert_eq!(app.w.profile.sources, sources);
    click(&mut app, &ctx, "Entfernen");
    sources.retain(|source| source.board != "firma-3");
    assert_eq!(app.db.load(app.id)?.profile.sources, sources);
    assert!(sees(&mut app, &ctx, "0 von 7 Firmenquellen angezeigt"));
    click(&mut app, &ctx, "Firmenfilter zurücksetzen");
    assert!(sees(&mut app, &ctx, "Lever firma-1 · noch kein"));
    assert!(!app.busy());
    Ok(())
}

#[test]
fn live_source_rules_do_not_require_tabbing_through_browser_rules() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = start(dir.path())?;
    app.w.profile.sources = vec![Source::new("SearXNG", "")];
    assert!(sees(&mut app, &ctx, "bis zu drei Titel und alle Orte"));
    click(&mut app, &ctx, "Regeln und Obergrenzen der Quellen");
    assert!(!sees(&mut app, &ctx, "StepStone"));
    click(&mut app, &ctx, "Auch Regeln für Browser-Portale anzeigen");
    assert!(sees(&mut app, &ctx, "StepStone"));
    assert_eq!(app.w.profile.sources, [Source::new("SearXNG", "")]);
    assert!(!app.busy());
    Ok(())
}

#[test]
fn portal_to_manual_capture_explains_required_fields_on_a_narrow_screen() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = start(dir.path())?;
    click(&mut app, &ctx, ALL[2]);
    click(&mut app, &ctx, "Gefundene Stelle von Hand erfassen");
    assert!(sees(
        &mut app,
        &ctx,
        "Stellentitel und Arbeitgeber erforderlich"
    ));
    assert!(sees(&mut app, &ctx, "ohne die Seite abzurufen"));
    click(
        &mut app,
        &ctx,
        "Initiativbewerbung ohne ausgeschriebene Stelle",
    );
    assert!(sees(&mut app, &ctx, "Nur der Arbeitgeber ist erforderlich"));
    let size = egui::vec2(425., 9000.);
    frame(&mut app, &ctx, size, vec![]);
    let items = frame(&mut app, &ctx, size, vec![]);
    let bounds = |label| items.iter().find(|(text, ..)| text == label).unwrap().1;
    assert!(bounds("Stellentitel").bottom() < bounds("Arbeitgeber").top());
    app.manual.company = "Beispiel GmbH".into();
    click(&mut app, &ctx, "Auf die Merkliste setzen");
    assert_eq!(
        app.w.entries.values().next().unwrap().job.title,
        "Initiativbewerbung"
    );
    assert!(!app.busy());
    Ok(())
}

#[test]
fn portal_shortcut_moves_keyboard_focus_to_the_directory_and_then_its_filter() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = start(dir.path())?;
    ctx.enable_accesskit();
    ctx.style_mut(|style| style.scroll_animation = egui::style::ScrollAnimation::none());
    let size = egui::vec2(425., 295.);
    app.open_page(Page::Search);
    frame(&mut app, &ctx, size, vec![]);
    let press = |app: &mut App, key| {
        for pressed in [true, false] {
            frame(
                app,
                &ctx,
                size,
                vec![egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                }],
            );
        }
        let out = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                ..Default::default()
            },
            |ctx| app.render(ctx),
        );
        let tree = out.platform_output.accesskit_update.unwrap();
        tree.nodes
            .into_iter()
            .find(|(id, _)| *id == tree.focus)
            .unwrap()
            .1
    };
    let mut demo = false;
    let mut reached = false;
    for _ in 0..40 {
        let focused = press(&mut app, Key::Tab);
        match focused.label().or_else(|| focused.value()) {
            Some("Offline-Demo starten") => demo = true,
            Some("Portale im Browser (116)") => {
                reached = true;
                break;
            }
            _ => {}
        }
    }
    assert!(demo && reached);
    let header = press(&mut app, Key::Enter);
    assert_eq!(header.label(), Some(ALL[2]));
    assert_eq!(header.is_expanded(), Some(true));
    assert_eq!(press(&mut app, Key::Tab).role(), accesskit::Role::TextInput);
    frame(
        &mut app,
        &ctx,
        size,
        vec![egui::Event::Text("oesterreich".into())],
    );
    assert_eq!(app.finder.portal_filter, "oesterreich");
    assert!(!app.busy() && app.w.profile.sources.is_empty());
    Ok(())
}

#[test]
fn the_search_does_not_promise_the_wrong_result_order() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = start(dir.path())?;
    app.w.profile.criteria.newest = true;
    app.filter.criteria.newest = true;
    assert!(!sees(&mut app, &ctx, "Die beste Passung steht zuerst"));
    assert!(sees(
        &mut app,
        &ctx,
        "Mehrere Rollen oder Orte mit Kommas trennen"
    ));
    assert!(app.filter.criteria.newest && app.w.profile.criteria.newest);
    Ok(())
}

#[test]
fn shortcuts_and_browser_links_are_recognisable_before_hovering() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = start(dir.path())?;
    click(&mut app, &ctx, ALL[2]);
    for size in [TALL, egui::vec2(425., 24000.)] {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            ..Default::default()
        };
        let _ = ctx.run(input.clone(), |ctx| app.render(ctx));
        let out = ctx.run(input, |ctx| app.render(ctx));
        for label in [
            "Live-Quellen wählen",
            "Arbeitgeber wählen",
            "Portale im Browser (116)",
            "Stelle erfassen",
            "StepStone",
            "Gefundene Stelle von Hand erfassen",
        ] {
            let text = out
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    Shape::Text(t) if t.galley.text() == label => Some(t),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("{label} fehlt"));
            for section in &text.galley.job.sections {
                assert_eq!(
                    text.override_text_color.unwrap_or(section.format.color),
                    ACCENT,
                    "{label}"
                );
                assert!(section.format.underline.width >= 1., "{label}");
            }
            assert!(
                text.galley.rows.iter().all(|row| row.rect.width() > 0.),
                "{label}"
            );
        }
    }
    Ok(())
}

#[test]
fn web_queries_and_local_lists_remain_distinct_when_the_window_narrows() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = start(dir.path())?;
    click(&mut app, &ctx, "Live-Quellen wählen");
    for width in [1400., 425.] {
        let size = egui::vec2(width, 3000.);
        frame(&mut app, &ctx, size, vec![]);
        let items = frame(&mut app, &ctx, size, vec![]);
        let bounds = |name: &str| {
            let (_, rect, clip) = items.iter().find(|(s, ..)| s == name).unwrap();
            assert!(clip.contains_rect(*rect), "{name} · {rect:?} · {clip:?}");
            *rect
        };
        let web = bounds("SearXNG");
        let first = bounds(sources::FEEDS[0]);
        let second = bounds(sources::FEEDS[1]);
        assert!(web.bottom() < first.top());
        if width > 1000. {
            assert!(first.right() < second.left());
        } else {
            assert!(first.bottom() < second.top());
        }
    }
    assert!(app.w.profile.sources.is_empty() && !app.busy());
    Ok(())
}

#[test]
fn clearing_the_portal_filter_keeps_the_editor_ready_for_typing() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = start(dir.path())?;
    app.finder.portal_filter = "Wien".into();
    click(&mut app, &ctx, ALL[2]);
    click(&mut app, &ctx, "Portalfilter zurücksetzen");
    frame(&mut app, &ctx, TALL, vec![]);
    frame(
        &mut app,
        &ctx,
        TALL,
        vec![egui::Event::Text("Pflege".into())],
    );
    assert_eq!(app.finder.portal_filter, "Pflege");
    assert!(app.w.profile.query.is_empty() && !app.busy());
    Ok(())
}

#[test]
fn filled_search_hides_empty_hint_and_keeps_secondary_sections_disclosed_on_demand() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = compact_search(dir.path())?;
    ctx.enable_accesskit();
    assert!(sees(
        &mut app,
        &ctx,
        "Mehrere Rollen oder Orte mit Kommas trennen"
    ));
    app.w.profile.query = "Pflege".into();
    app.w.profile.sources = vec![Source::new("Arbeitnow", "")];
    assert!(!sees(
        &mut app,
        &ctx,
        "Mehrere Rollen oder Orte mit Kommas trennen"
    ));
    assert!(sees(&mut app, &ctx, "Live suchen  ·  1 Quelle"));
    assert!(sees(&mut app, &ctx, "Offline-Demo starten"));
    assert!(sees(&mut app, &ctx, "Suchoptionen"));
    let states = |app: &mut App| {
        let out = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, TALL)),
                ..Default::default()
            },
            |ctx| app.render(ctx),
        );
        out.platform_output
            .accesskit_update
            .unwrap()
            .nodes
            .into_iter()
            .filter_map(|(_, n)| Some((n.label()?.to_owned(), n.is_expanded())))
            .collect::<std::collections::BTreeMap<_, _>>()
    };
    let initial = states(&mut app);
    assert_eq!(initial["Quellen und Importe"], Some(false));
    assert!(!initial.contains_key("Arbeitgeber hinzufügen"));
    assert!(!initial.contains_key("Jobalarm-Mails einlesen (.eml)"));
    click(&mut app, &ctx, "Quellen und Importe");
    let closed = states(&mut app);
    assert_eq!(closed["Quellen und Importe"], Some(true));
    for label in [
        "Arbeitgeber hinzufügen",
        "Adzuna mit eigenem Schlüssel durchsuchen",
        "Regeln und Obergrenzen der Quellen",
        "Weitere Portale im Browser öffnen",
        "Eigene Stelle erfassen: per Link oder von Hand",
        "Jobalarm-Mails einlesen (.eml)",
    ] {
        assert_eq!(closed.get(label).copied().flatten(), Some(false), "{label}");
    }
    click(&mut app, &ctx, "Regeln und Obergrenzen der Quellen");
    let opened = states(&mut app);
    assert_eq!(
        opened
            .get("Regeln und Obergrenzen der Quellen")
            .copied()
            .flatten(),
        Some(true)
    );
    assert!(!app.busy());
    Ok(())
}
