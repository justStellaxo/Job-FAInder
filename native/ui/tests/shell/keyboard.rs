//! Page changes and keyboard focus, checked against both AccessKit and the drawing.
use super::*;
use std::collections::HashSet;

fn settled(app: &mut App, ctx: &egui::Context, size: Vec2) -> FullOutput {
    output(app, ctx, size, vec![]);
    let out = output(app, ctx, size, vec![]);
    assert!(app.error.is_empty(), "{}", app.error);
    out
}

#[track_caller]
fn focused(ctx: &egui::Context, out: &FullOutput) -> (NodeId, Role, String) {
    let id = ctx.memory(|m| m.focused()).expect("Fokus verloren");
    let node_id = NodeId(id.value());
    let tree = nodes(out);
    let node = &tree[&node_id];
    let label = name(&tree, node);
    let update = out.platform_output.accesskit_update.as_ref().unwrap();
    assert_eq!(update.focus, node_id, "{label}");
    assert!(!node.is_disabled(), "{label}");
    // After Context::run egui has swapped this_pass and prev_pass. Read
    // the same completed pass whose drawing and AccessKit tree we check.
    let response = ctx.viewport(|v| *v.prev_pass.widgets.get(id).unwrap());
    let visible = response.interact_rect;
    assert!(visible.is_positive(), "{label}: {:?}", response.rect);
    let drawn = out.shapes.iter().any(|s| {
        matches!(&s.shape, Shape::Rect(r)
            if r.rect == visible.expand(2.)
                && r.stroke.color == NAVY && r.stroke.width >= 2.
                && r.stroke_kind == egui::StrokeKind::Outside
                && s.clip_rect.contains(visible.center()))
    });
    assert!(drawn, "Fokusrahmen fehlt bei {label} · {visible:?}");
    (node_id, node.role(), label)
}

fn tab_to(app: &mut App, ctx: &egui::Context, size: Vec2, wanted: &str) -> NodeId {
    for _ in 0..MAX_TABS {
        press(app, ctx, size, Modifiers::NONE, Key::Tab);
        let (id, _, label) = focused(ctx, &settled(app, ctx, size));
        if label == wanted {
            return id;
        }
    }
    panic!("{wanted} nicht erreicht");
}

#[test]
fn page_shortcuts_focus_the_content_and_tab_visits_all_enabled_controls() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    ctx.style_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
    for e in app.w.entries.values_mut() {
        e.status = "Merkliste".into();
    }
    assert!(contrast(NAVY, ctx.style().visuals.panel_fill) >= 3.);
    assert!(contrast(NAVY, Color32::WHITE) >= 3.);
    for size in [MINIMUM, ZOOMED] {
        for (&key, &(page, title)) in PAGE_KEYS.iter().zip(PAGES) {
            press(&mut app, &ctx, size, Modifiers::COMMAND, key);
            assert_eq!(app.page, page);
            let out = settled(&mut app, &ctx, size);
            let (id, _, label) = focused(&ctx, &out);
            let first = match page {
                Page::Search => "Rolle oder Stichwörter",
                Page::Results => "Neu seit dem letzten Lauf: 3",
                Page::Applications => "Filtern nach",
                Page::Report => "Monat",
                Page::Resume => "Lebenslauf ersetzen",
                Page::History => "Treffer anzeigen",
                Page::Settings => "Sicherung aller Profile erstellen",
            };
            assert_eq!(label, first, "{title} {size:?}");
            let mut seen = HashSet::from([id]);
            let mut remaining = focusable(&out);
            for _ in 0..MAX_TABS {
                remaining.retain(|(id, _)| !seen.contains(id));
                if remaining.is_empty() {
                    break;
                }
                press(&mut app, &ctx, size, Modifiers::NONE, Key::Tab);
                let out = settled(&mut app, &ctx, size);
                let (id, _, _) = focused(&ctx, &out);
                if !seen.insert(id) {
                    break;
                }
            }
            assert!(remaining.is_empty(), "{title} {size:?} · {remaining:?}");
        }
    }
    Ok(())
}

#[test]
fn keyboard_back_and_current_page_restore_the_second_result_link() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    ctx.style_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
    for e in app.w.entries.values_mut() {
        e.status = "Merkliste".into();
    }
    for (page, number) in [(Page::Results, Key::Num2), (Page::Applications, Key::Num3)] {
        press(&mut app, &ctx, MINIMUM, Modifiers::COMMAND, number);
        assert_eq!(app.page, page);
        let first = tab_to(&mut app, &ctx, MINIMUM, "Rust Developer");
        let second = tab_to(&mut app, &ctx, MINIMUM, "Data Analyst");
        assert_ne!(first, second);
        let run = app.filter.run;
        for (modifiers, key) in [(Modifiers::NONE, Key::Enter), (Modifiers::COMMAND, number)] {
            press(&mut app, &ctx, MINIMUM, Modifiers::NONE, Key::Enter);
            let selected = app.selected.as_ref().unwrap();
            assert_eq!(app.w.entries[selected].job.title, "Data Analyst");
            let out = settled(&mut app, &ctx, MINIMUM);
            assert_eq!(focused(&ctx, &out).2, "← Zur Liste");
            press(&mut app, &ctx, MINIMUM, modifiers, key);
            assert!(app.selected.is_none());
            assert_eq!((app.page, app.filter.run), (page, run));
            let out = settled(&mut app, &ctx, MINIMUM);
            assert_eq!(
                focused(&ctx, &out),
                (second, Role::Link, "Data Analyst".into())
            );
        }
        // Traversal continues from the restored link, including backwards.
        press(&mut app, &ctx, MINIMUM, Modifiers::SHIFT, Key::Tab);
        let out = settled(&mut app, &ctx, MINIMUM);
        assert_eq!(focused(&ctx, &out).0, first);
    }
    Ok(())
}

#[test]
fn current_page_button_closes_details_without_clearing_list_filters() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    app.filter.text = "Rust".into();
    click(&mut app, &ctx, "Rust Developer");
    assert!(app.selected.is_some());
    press_named(&mut app, &ctx, "Treffer");
    assert_eq!((app.page, app.selected.as_ref()), (Page::Results, None));
    assert_eq!(app.filter.text, "Rust");
    assert_eq!(app.filter.run, Some(0));
    let out = screen(&mut app, &ctx);
    assert_eq!(find(&out, "Rust Developer").unwrap().role(), Role::Link);
    assert!(find(&out, "Data Analyst").is_none());
    Ok(())
}

#[test]
fn first_result_is_visible_without_scrolling_at_both_window_sizes() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    for size in [NORMAL, MINIMUM] {
        let out = settled(&mut app, &ctx, size);
        let link = find(&out, "Rust Developer").unwrap();
        assert_eq!(link.role(), Role::Link);
        let b = link.bounds().unwrap();
        assert!(
            b.y0 >= 0. && b.y1 <= f64::from(size.y) * 0.75,
            "{size:?} {b:?}"
        );
        assert!(out.shapes.iter().any(|s| matches!(&s.shape, Shape::Text(t)
            if t.galley.text() == "Rust Developer"
                && s.clip_rect.contains_rect(t.visual_bounding_rect()))));
    }
    Ok(())
}

#[test]
fn pages_needing_a_profile_are_disabled_explained_and_skip_shortcuts() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = App::new(Store::open(dir.path())?, false)?;
    let ctx = egui::Context::default();
    style(&ctx);
    let out = screen(&mut app, &ctx);
    assert!(find(&out, "Profilname").is_some());
    for (&key, &(page, label)) in PAGE_KEYS.iter().zip(PAGES) {
        let button = find(&out, label).unwrap();
        if matches!(page, Page::Search | Page::Settings) {
            assert!(!button.is_disabled());
            continue;
        }
        assert!(button.is_disabled(), "{label}");
        assert!(
            button
                .description()
                .unwrap_or_default()
                .contains("Profil anlegen")
        );
        press(&mut app, &ctx, NORMAL, Modifiers::COMMAND, key);
        assert_eq!(app.page, Page::Search);
        press_named(&mut app, &ctx, label);
        assert_eq!(app.page, Page::Search);
    }
    press(&mut app, &ctx, NORMAL, Modifiers::COMMAND, Key::Num7);
    assert_eq!(app.page, Page::Settings);
    press(&mut app, &ctx, NORMAL, Modifiers::COMMAND, Key::Num1);
    let out = screen(&mut app, &ctx);
    assert_eq!(focused(&ctx, &out).2, "Profilname");
    Ok(())
}

#[test]
fn returning_after_a_status_change_falls_back_to_the_visible_list_controls() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    ctx.style_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
    app.filter.stage = "Neu".into();
    settled(&mut app, &ctx, MINIMUM);
    tab_to(&mut app, &ctx, MINIMUM, "Data Analyst");
    press(&mut app, &ctx, MINIMUM, Modifiers::NONE, Key::Enter);
    let key = app.selected.clone().unwrap();
    app.decide(&key, "Merkliste")?;
    let out = settled(&mut app, &ctx, MINIMUM);
    assert_eq!(focused(&ctx, &out).2, "← Zur Liste");
    press(&mut app, &ctx, MINIMUM, Modifiers::NONE, Key::Enter);
    let out = settled(&mut app, &ctx, MINIMUM);
    assert_eq!(app.filter.stage, "Neu");
    assert!(find(&out, "Data Analyst").is_none());
    assert_eq!(focused(&ctx, &out).2, "Alle Läufe");
    Ok(())
}

#[test]
fn first_steps_and_search_actions_remain_visible_with_three_notices() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let ctx = egui::Context::default();
    style(&ctx);
    let mut app = App::new(Store::open(dir.path())?, false)?;
    let visible = |out: &FullOutput, label: &str, size: Vec2| {
        let control = find(out, label).unwrap_or_else(|| panic!("Fehlt: {label}"));
        let b = control.bounds().unwrap();
        assert!(
            b.x0 >= 0.
                && b.y0 >= 0.
                && b.x1 <= f64::from(size.x)
                && b.y1 <= f64::from(size.y) - 30.,
            "{label}: {b:?} – {size:?}"
        );
        assert!(out.shapes.iter().any(|s| matches!(&s.shape, Shape::Text(t)
            if t.galley.text().starts_with(label) && s.clip_rect.contains_rect(t.visual_bounding_rect()))),"{label}");
    };
    let out = settled(&mut app, &ctx, MINIMUM);
    for label in [
        "Profil anlegen",
        "Sicherung wiederherstellen",
        "Alte Datenbank importieren",
    ] {
        visible(&out, label, MINIMUM);
    }
    press(&mut app, &ctx, MINIMUM, Modifiers::COMMAND, Key::Num1);
    output(&mut app, &ctx, MINIMUM, vec![Input::Text("Start".into())]);
    press(&mut app, &ctx, MINIMUM, Modifiers::NONE, Key::Enter);
    assert_ne!(app.id, 0);
    app.w.profile.query = "Rust".into();
    for _ in 0..3 {
        app.search(vec![Source::new("Demo", "")])?;
        finish(&mut app)?;
        let run = &mut app.w.runs[0];
        run.scheduled = true;
        run.unread = true;
        run.fresh = run.keys.clone();
    }
    app.schedule = schedule::State::load(&app.w);
    app.open_page(Page::Search);
    for size in [MINIMUM, egui::vec2(1024., 697.), NORMAL] {
        let out = settled(&mut app, &ctx, size);
        for label in ["Startquellen übernehmen", "Offline-Demo starten"] {
            visible(&out, label, size);
        }
        let tree = nodes(&out);
        assert_eq!(
            tree.values()
                .filter(|n| name(&tree, n) == "Hinweis ausblenden")
                .count(),
            3
        );
    }
    app.w.profile.sources = vec![Source::new("Arbeitnow", "")];
    let out = settled(&mut app, &ctx, MINIMUM);
    for label in ["Live suchen", "Offline-Demo starten"] {
        visible(&out, label, MINIMUM);
    }
    let out = settled(&mut app, &ctx, ZOOMED);
    visible(&out, "Menü", ZOOMED);
    Ok(())
}

#[test]
fn the_search_page_can_save_and_recall_a_query_before_opening_a_source() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    ctx.style_mut(|s| s.animation_time = 0.);
    app.open_page(Page::Search);
    app.w.profile.region = "Köln".into();
    app.persist_profile()?;
    let out = settled(&mut app, &ctx, MINIMUM);
    let summary =
        find(&out, "Gespeicherte Suchen").expect("Suchen direkt bei den Suchaktionen ablegen");
    assert!(summary.bounds().unwrap().y1 < 540.);
    let size = egui::vec2(1024., 1100.);
    press_at(&mut app, &ctx, size, "Gespeicherte Suchen");
    press_at(&mut app, &ctx, size, "Name der neuen Suche");
    output(
        &mut app,
        &ctx,
        size,
        vec![Input::Text("Entwicklung".into())],
    );
    press_at(&mut app, &ctx, size, "Als neue Suche speichern");
    assert!(app.error.is_empty(), "{}", app.error);
    app.w.profile.query = "Vertrieb".into();
    app.w.profile.region = "Berlin".into();
    app.persist_profile()?;
    press_at(&mut app, &ctx, size, "Suche laden");
    assert!(app.error.is_empty(), "{}", app.error);
    let saved = app.db.load(app.id)?;
    assert_eq!(saved.profile.query, "Rust");
    assert_eq!(saved.profile.region, "Köln");
    assert_eq!(saved.runs.len(), 1);
    assert!(app.live.is_none());
    Ok(())
}

#[test]
fn three_complete_results_fit_below_the_filters_even_with_scheduled_updates() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    let size = egui::vec2(1024., 697.);
    let run = &mut app.w.runs[0];
    run.scheduled = true;
    run.unread = true;
    app.schedule = schedule::State::load(&app.w);
    for scoped in [false, true] {
        app.filter.run = scoped.then_some(0);
        let out = settled(&mut app, &ctx, size);
        let title = find(&out, "Rust Developer").unwrap().bounds().unwrap();
        assert!(title.y0 <= 190. && title.y0 >= 0., "{title:?}");
        assert!(find(&out, "Neue Stellen ansehen").is_some());
        assert_eq!(app.w.entries.len(), 3);
        for entry in app.w.entries.values() {
            for label in [
                entry.job.title.clone(),
                format!("{}  ·  ", entry.employer_label()),
                format!("Passung zum Profil: {} %", entry.score),
            ] {
                assert!(
                    out.shapes.iter().any(|s| matches!(&s.shape, Shape::Text(t)
                    if t.galley.text().starts_with(&label)
                        && s.clip_rect.contains_rect(t.visual_bounding_rect())
                        && t.visual_bounding_rect().bottom() < size.y - 30.)),
                    "{label}"
                );
            }
        }
        assert!(!out.shapes.iter().any(|s| matches!(&s.shape, Shape::Text(t)
            if t.galley.text().starts_with("Keine Angabe: Veröffentlichungsdatum,"))));
    }
    Ok(())
}

#[test]
fn compact_menu_keeps_every_destination_in_view_at_double_size() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    ctx.style_mut(|s| s.animation_time = 0.);
    let size = ZOOMED;
    press_at(&mut app, &ctx, size, "Menü");
    let out = settled(&mut app, &ctx, size);
    for (_, title) in PAGES {
        let button = find(&out, title).unwrap_or_else(|| panic!("Fehlt: {title}"));
        let rect = button.bounds().unwrap();
        assert_eq!(button.role(), Role::Button, "{title}");
        assert!(
            rect.y0 >= 0.
                && rect.x0 >= 0.
                && rect.y1 <= f64::from(size.y)
                && rect.x1 <= f64::from(size.x),
            "{title} liegt außerhalb des sichtbaren Bereichs: {rect:?}"
        );
        assert!(
            rect.y1 - rect.y0 >= 38. && rect.x1 - rect.x0 >= 150.,
            "{title}: {rect:?}"
        );
    }
    press_at(&mut app, &ctx, size, "Einstellungen");
    assert_eq!(app.page, Page::Settings);
    let after = nodes(&settled(&mut app, &ctx, size));
    for (_, title) in PAGES {
        assert!(
            !after
                .values()
                .any(|button| button.role() == Role::Button && name(&after, button) == *title),
            "Offener Menüeintrag: {title}"
        );
    }
    Ok(())
}

#[test]
fn the_posting_comes_first_and_only_explicit_preparation_starts_work() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    ctx.style_mut(|s| {
        s.animation_time = 0.;
        s.scroll_animation = egui::style::ScrollAnimation::none();
    });
    let key = app
        .w
        .entries
        .iter()
        .find(|(_, e)| e.job.title == "Rust Developer")
        .unwrap()
        .0
        .clone();
    app.w.entries.get_mut(&key).unwrap().job.description = format!(
        "Unser Team in Berlin. {}Schluss der Anzeige.",
        "Wichtige Zusatzinformation. ".repeat(600)
    );
    app.save(&key)?;
    press_at(&mut app, &ctx, MINIMUM, "Rust Developer");
    let out = settled(&mut app, &ctx, MINIMUM);
    let at = |s: &str| {
        out.shapes
            .iter()
            .find_map(|s1| match &s1.shape {
                Shape::Text(t)
                    if t.galley.text().contains(s)
                        && s1.clip_rect.contains_rect(t.visual_bounding_rect()) =>
                {
                    Some(t.pos.y)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("{s} fehlt im ersten Bild"))
    };
    assert!(at("Rust Developer") < at("Unser Team in Berlin."));
    let action = find(&out, "Bewerbung vorbereiten").unwrap();
    assert!(action.bounds().unwrap().y1 < f64::from(MINIMUM.y - 46.));
    assert!(
        find(&out, "Notizen").unwrap().bounds().unwrap().y0
            > f64::from(at("Unser Team in Berlin."))
    );
    assert_eq!(app.db.load(app.id)?.entries[&key].status, "Neu");
    assert!(!app.approved);
    press_at(&mut app, &ctx, MINIMUM, "Bewerbung vorbereiten");
    // The following frame applies the requested scroll before settling.
    output(&mut app, &ctx, MINIMUM, vec![]);
    let out = settled(&mut app, &ctx, MINIMUM);
    let e = &app.w.entries[&key];
    assert_eq!(e.status, "In Arbeit");
    assert!(e.draft.is_empty() && e.applied_on.is_empty() && e.applied_job.is_none());
    assert_eq!(app.db.load(app.id)?.entries[&key].status, "In Arbeit");
    assert!(!app.approved && !app.busy());
    assert_eq!(
        focused(&ctx, &out).2,
        "Vollständigen CV als Entwurf übernehmen"
    );
    assert_eq!(app.selected.as_deref(), Some(key.as_str()));
    app.open_page(Page::Applications);
    assert!(find(&settled(&mut app, &ctx, MINIMUM), "Rust Developer").is_some());
    Ok(())
}

#[test]
fn exploring_sections_and_reading_the_complete_description_is_not_a_decision() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    ctx.style_mut(|s| {
        s.animation_time = 0.;
        s.scroll_animation = egui::style::ScrollAnimation::none();
    });
    click(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    let text = format!(
        "Erste Zeile.\n{}Bewerbungsschluss am Freitag.",
        "Öffnungszeiten, Aufgaben, Team und Tätigkeit. ".repeat(18)
    );
    app.w.entries.get_mut(&key).unwrap().job.description = text.clone();
    let out = settled(&mut app, &ctx, NORMAL);
    let complete = |out: &FullOutput| {
        out.shapes
            .iter()
            .any(|s| matches!(&s.shape, Shape::Text(t) if t.galley.text()==text))
    };
    assert!(!complete(&out));
    press_named(&mut app, &ctx, "Vollständige Stellenbeschreibung");
    assert!(complete(&settled(&mut app, &ctx, NORMAL)));
    press_named(&mut app, &ctx, "Zu Notizen und Terminen");
    output(&mut app, &ctx, NORMAL, vec![]);
    assert_eq!(focused(&ctx, &settled(&mut app, &ctx, NORMAL)).2, "Notizen");
    assert_eq!(app.w.entries[&key].status, "Neu");
    assert!(app.w.entries[&key].activity.is_empty());
    assert!(!app.approved && !app.busy());
    Ok(())
}

#[test]
fn the_footer_gives_a_new_search_notice_priority_over_ready() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    app.status.clear();
    app.w.runs[0].scheduled = true;
    app.w.runs[0].unread = true;
    app.schedule = schedule::State::load(&app.w);
    for size in [ZOOMED, MINIMUM] {
        let out = settled(&mut app, &ctx, size);
        assert!(find(&out, "Neue Stellen ansehen").is_some());
        assert!(
            !nodes(&out)
                .values()
                .any(|n| n.role() == Role::Label && n.value() == Some("Bereit"))
        );
    }
    app.status = "Eingaben gespeichert".into();
    let out = settled(&mut app, &ctx, MINIMUM);
    assert!(
        nodes(&out)
            .values()
            .any(|n| n.value() == Some("Eingaben gespeichert"))
    );
    assert!(find(&out, "Neue Stellen ansehen").is_some());
    Ok(())
}

#[test]
fn the_first_job_and_filter_controls_fit_at_double_size() -> Result<()> {
    for page in [Page::Results, Page::Applications] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = demo_app(dir.path())?;
        for entry in app.w.entries.values_mut() {
            entry.status = "Merkliste".into();
        }
        ctx.style_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
        app.w.runs[0].scheduled = true;
        app.w.runs[0].unread = true;
        app.schedule = schedule::State::load(&app.w);
        app.open_page(page);
        for scoped in [false, true] {
            app.filter.run = (page == Page::Results && scoped).then_some(0);
            let out = settled(&mut app, &ctx, ZOOMED);
            assert_nothing_cut(&out, "Doppelte Schriftgröße");
            for caption in [
                "Filtern nach",
                "Statusfilter",
                "Weitere Filter",
                "Rust Developer",
            ] {
                let r = find(&out, caption)
                    .unwrap_or_else(|| panic!("{caption}"))
                    .bounds()
                    .unwrap();
                assert!(r.y0 >= 40. && r.y1 <= 255., "{page:?} · {caption} · {r:?}");
            }
            assert!(out.shapes.iter().any(|s|matches!(&s.shape, Shape::Text(t)
                if t.galley.text()=="Rust Developer" && s.clip_rect.contains_rect(t.visual_bounding_rect()))));
            assert!(find(&out, "Mindestpassung").is_none());
        }
        press_at(&mut app, &ctx, ZOOMED, "Weitere Filter");
        let tall = egui::vec2(ZOOMED.x, 2600.);
        let out = settled(&mut app, &ctx, tall);
        for caption in [
            "Remote oder hybrid",
            "Mindestpassung",
            "Nur aktive Stellen",
            "Quelle",
        ] {
            assert!(find(&out, caption).is_some(), "{caption}");
        }
        assert_nothing_cut(&out, "Offene Filter");
        press_at(&mut app, &ctx, tall, "Remote oder hybrid");
        assert!(app.filter.criteria.remote);
        press_at(&mut app, &ctx, tall, "Weitere Filter");
        let compact = settled(&mut app, &ctx, ZOOMED);
        assert!(find(&compact, "Mindestpassung").is_none());
        assert!(find(&compact, "Remote oder hybrid ×").is_some());
        press_at(&mut app, &ctx, ZOOMED, "Weitere Filter");
        let out = settled(&mut app, &ctx, tall);
        assert!(find(&out, "Mindestpassung").is_some());
        assert!(find(&out, "Filter zurücksetzen").is_some());
        assert!(app.filter.criteria.remote);
        press_at(&mut app, &ctx, tall, "Filter zurücksetzen");
        assert!(!app.filter.criteria.remote);
    }
    Ok(())
}

#[test]
fn the_employer_line_opens_each_row_without_an_extra_keyboard_stop() -> Result<()> {
    for page in [Page::Results, Page::Applications] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = demo_app(dir.path())?;
        let key = app
            .w
            .entries
            .iter()
            .find(|(_, e)| e.job.title == "Rust Developer")
            .unwrap()
            .0
            .clone();
        app.decide(&key, "Merkliste")?;
        app.open_page(page);
        let out = settled(&mut app, &ctx, NORMAL);
        let targets = focusable(&out)
            .into_iter()
            .filter(|(_, name)| {
                name.starts_with("Rust Developer") || name.starts_with("Nordlicht Beispiel")
            })
            .collect::<Vec<_>>();
        assert_eq!(targets.len(), 1, "{targets:?}");
        let middle = out
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                Shape::Text(t) if t.galley.text().starts_with("Nordlicht Beispiel") => {
                    Some(t.visual_bounding_rect().center())
                }
                _ => None,
            })
            .unwrap();
        let pointer = |pressed| Input::PointerButton {
            pos: middle,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        let hover = output(&mut app, &ctx, NORMAL, vec![Input::PointerMoved(middle)]);
        assert_eq!(
            hover.platform_output.cursor_icon,
            egui::CursorIcon::PointingHand
        );
        output(&mut app, &ctx, NORMAL, vec![pointer(true)]);
        output(&mut app, &ctx, NORMAL, vec![pointer(false)]);
        assert_eq!(app.selected.as_ref(), Some(&key));
        assert_eq!(app.w.entries[&key].status, "Merkliste");
        assert!(app.view.cursor.is_some());
    }
    Ok(())
}

#[test]
fn a_long_note_stays_complete_in_details_but_not_in_the_results_preview() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    let key = app
        .w
        .entries
        .iter()
        .find(|(_, e)| e.job.title == "Rust Developer")
        .unwrap()
        .0
        .clone();
    let note = "Rückruf\nbitte vorbereiten\n".repeat(90) + "Ende.";
    app.w.entries.get_mut(&key).unwrap().notes = note.clone();
    app.save(&key)?;
    let out = settled(&mut app, &ctx, NORMAL);
    let s = out
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            Shape::Text(t) if t.galley.text().starts_with("Notiz: ") => Some(t.galley.text()),
            _ => None,
        })
        .unwrap();
    assert!(s.ends_with('…') && s.chars().count() <= 180 && !s.contains('\n'));
    let next = find(&out, "Frontend Engineer").unwrap().bounds().unwrap();
    assert!(next.y1 < f64::from(NORMAL.y));
    press_named(&mut app, &ctx, "Rust Developer");
    let out = settled(&mut app, &ctx, NORMAL);
    assert_eq!(find(&out, "Notizen").unwrap().value(), Some(note.as_str()));
    assert_eq!(app.db.load(app.id)?.entries[&key].notes, note);
    Ok(())
}

mod proof;

mod resume_navigation;

mod old_runs;

mod pasted;
mod polish;

mod reading;

mod posting;

mod drafts;

#[test]
fn retry_of_an_unselected_search_engine_focuses_cancel_at_double_size() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    ctx.style_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
    app.w.runs[0].failed = vec![Source::new("SearXNG", "")];
    app.w.profile.sources.clear();
    app.local_url = "http://127.0.0.1:0".into();
    app.w.profile.query = "Lager".into();
    app.w.profile.region = "Düsseldorf".into();
    let size = egui::vec2(425., 295.);
    press(&mut app, &ctx, size, Modifiers::COMMAND, Key::Num6);
    let retry = "Fehlende Quellen mit aktuellem Profil wiederholen";
    tab_to(&mut app, &ctx, size, retry);
    press(&mut app, &ctx, size, Modifiers::NONE, Key::Enter);
    let out = settled(&mut app, &ctx, size);
    assert_eq!(focused(&ctx, &out).2, "Nicht wiederholen");
    press(&mut app, &ctx, size, Modifiers::NONE, Key::Enter);
    let out = settled(&mut app, &ctx, size);
    assert_eq!(focused(&ctx, &out).2, retry);
    assert!(!app.busy() && app.w.runs.len() == 1);
    Ok(())
}

mod actions;
mod employer_picker;
mod paging;
mod transfers;
