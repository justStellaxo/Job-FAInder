//! Use the actual layout and controls, without following a link in the browser.
use super::*;

fn drawn<'a>(out: &'a FullOutput, label: &str) -> &'a egui::epaint::TextShape {
    out.shapes
        .iter()
        .find_map(|s| match &s.shape {
            Shape::Text(t)
                if t.galley.text().starts_with(label)
                    && s.clip_rect.contains_rect(t.visual_bounding_rect()) =>
            {
                Some(t)
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("Nicht sichtbar: {label}"))
}

fn current(app: &App) -> String {
    app.w
        .entries
        .iter()
        .find(|(_, e)| e.job.title == "Rust Developer")
        .unwrap()
        .0
        .clone()
}

fn visible_link(out: &FullOutput, label: &str) {
    let text = drawn(out, label);
    assert_eq!(find(out, label).unwrap().role(), Role::Link);
    for section in &text.galley.job.sections {
        assert_eq!(
            text.override_text_color.unwrap_or(section.format.color),
            ACCENT,
            "{label}"
        );
        assert!(section.format.underline.width >= 1., "{label}");
    }
    assert!(
        text.galley.rows.iter().all(|r| r.rect.width() > 0.),
        "{label}"
    );
}

#[test]
fn the_deadline_is_readable_before_the_first_action_with_and_without_expiry() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    let key = current(&app);
    let today = chrono::Local::now().date_naive();
    app.select(Some(key.clone()));
    for (date, label) in [
        (
            "2099-12-01".to_string(),
            "Bewerbungsfrist 01.12.2099".to_string(),
        ),
        ("01.07.2036".into(), "Bewerbungsfrist 01.07.2036".into()),
        (
            today.to_string(),
            format!("Bewerbungsfrist heute · {}", today.format("%d.%m.%Y")),
        ),
        (
            "2020-03-04".into(),
            "Bewerbungsfrist abgelaufen · 04.03.2020".into(),
        ),
    ] {
        app.w.entries.get_mut(&key).unwrap().job.details.expires = date;
        let out = settled(&mut app, &ctx, MINIMUM);
        let deadline = drawn(&out, &label);
        assert!(drawn(&out, "Rust Developer").pos.y < deadline.pos.y);
        assert!(deadline.pos.y < drawn(&out, "Merken →").pos.y);
        if label.contains("abgelaufen") {
            assert!(find(&out, "Bewerbung vorbereiten").is_none());
            assert_eq!(
                deadline.galley.job.sections[0].format.color,
                ctx.style().visuals.warn_fg_color
            );
        } else {
            assert!(find(&out, "Bewerbung vorbereiten").is_some());
        }
    }
    app.w
        .entries
        .get_mut(&key)
        .unwrap()
        .job
        .details
        .expires
        .clear();
    let out = settled(&mut app, &ctx, MINIMUM);
    assert!(!out.shapes.iter().any(
        |s| matches!(&s.shape,Shape::Text(t) if t.galley.text().starts_with("Bewerbungsfrist"))
    ));
    Ok(())
}

#[test]
fn original_source_salary_and_proof_links_are_explicit_before_hover() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    let key = current(&app);
    let e = app.w.entries.get_mut(&key).unwrap();
    e.job.source = "Karriere.NRW".into();
    e.job.url = "https://example.org/stelle".into();
    e.board = Some(Source::new("Karriere.NRW", ""));
    e.status = "Beworben".into();
    e.channel = "Portal".into();
    e.applied_on = "2026-03-04".into();
    app.select(Some(key.clone()));
    for width in [1480., 425.] {
        let out = settled(&mut app, &ctx, egui::vec2(width, 3200.));
        for label in [
            "Stelle bei Karriere.NRW",
            "Datensatz bei Open.NRW",
            "dl-de/by-2-0",
            "Originalanzeige öffnen",
            "Zu Notizen und Terminen",
        ] {
            visible_link(&out, label);
        }
    }
    let size = egui::vec2(1050., 2600.);
    ctx.style_mut(|s| s.animation_time = 0.);
    press_at(&mut app, &ctx, size, "Gehaltsorientierung in Deutschland");
    let out = settled(&mut app, &ctx, size);
    visible_link(&out, "Gehälter im Entgeltatlas");
    visible_link(&out, "Bundesagentur für Arbeit · Entgeltstatistik");
    app.open_page(Page::Report);
    let out = settled(&mut app, &ctx, size);
    visible_link(&out, "04.03.2026 · Rust Developer");
    press_at(&mut app, &ctx, size, "04.03.2026 · Rust Developer");
    assert_eq!(app.selected.as_ref(), Some(&key));
    Ok(())
}

#[test]
fn opening_the_whole_posting_uses_a_readable_width_and_keeps_every_word() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    let key = current(&app);
    let text = format!(
        "Erste Zeile. {}Schluss der Anzeige.",
        "Das Team begleitet den Einstieg in die Arbeit. ".repeat(24)
    );
    app.w
        .entries
        .get_mut(&key)
        .unwrap()
        .job
        .description
        .clone_from(&text);
    app.select(Some(key.clone()));
    ctx.style_mut(|s| s.animation_time = 0.);
    let wide = egui::vec2(1670., 2200.);
    press_at(&mut app, &ctx, wide, "Vollständige Stellenbeschreibung");
    for size in [wide, egui::vec2(425., 3500.)] {
        let out = settled(&mut app, &ctx, size);
        let full = drawn(&out, "Erste Zeile.");
        assert_eq!(full.galley.text(), text);
        assert!(full.visual_bounding_rect().width() <= 752.);
        assert!(full.galley.rows.len() > 2);
        assert!(
            full.visual_bounding_rect().bottom()
                < drawn(&out, "Notizen und Termine")
                    .visual_bounding_rect()
                    .top()
        );
    }
    assert_eq!(app.w.entries[&key].status, "Neu");
    Ok(())
}

#[test]
fn the_date_is_shown_once_and_unparsed_deadline_text_survives() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    let key = current(&app);
    app.select(Some(key.clone()));
    let mut texts = |expires: &str| {
        let job = &mut app.w.entries.get_mut(&key).unwrap().job;
        job.details.expires = expires.into();
        job.details.contract = "Teilzeit".into();
        assert!(job.overview().contains(expires));
        let out = settled(&mut app, &ctx, egui::vec2(1440., 2500.));
        out.shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Text(t) => Some(t.galley.text()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let date = texts("2099-12-01");
    assert_eq!(date.matches("01.12.2099").count(), 1);
    assert!(!date.contains("2099-12-01"));
    assert!(date.contains("Vertrag: Teilzeit"));
    let verbal = texts("bis zur Besetzung");
    assert_eq!(verbal.matches("bis zur Besetzung").count(), 1);
    Ok(())
}

#[test]
fn results_identify_the_saved_list_and_the_actual_run_beside_the_count() -> Result<()> {
    for size in [NORMAL, MINIMUM, ZOOMED] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = demo_app(dir.path())?;
        app.w.runs[0].query = "Rust · Berlin".into();
        app.w.runs[0].scheduled = true;
        app.w.runs[0].unread = true;
        app.schedule = schedule::State::load(&app.w);
        app.w.profile.query = "Rust, Vertrieb".into();
        app.w.profile.region = "Hamburg".into();
        app.open_profile_results(Some(0));
        let out = settled(&mut app, &ctx, size);
        let same_row = |out: &FullOutput, scope: &str| {
            let count = drawn(out, "3 Stellen").visual_bounding_rect();
            let label = drawn(out, scope).visual_bounding_rect();
            assert!(
                count.y_range().intersects(label.y_range()),
                "{size:?} {count:?} {label:?}"
            );
            assert!(count.right() < label.left());
            visible_link(out, "Rust Developer");
        };
        same_row(&out, "Suchlauf · Rust · Berlin");
        press_at(&mut app, &ctx, size, "Alle Läufe");
        let out = settled(&mut app, &ctx, size);
        assert!(app.filter.run.is_none());
        same_row(&out, "Gespeicherte Stellen");
        assert!(!out.shapes.iter().any(|s| matches!(&s.shape, Shape::Text(t)
            if t.galley.text().starts_with("Suchlauf · "))));
    }
    Ok(())
}

#[test]
fn opening_a_recognisable_posting_link_by_mouse_and_keyboard_returns_to_it() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    let key = current(&app);
    let title = "Rust Developer";
    let out = settled(&mut app, &ctx, MINIMUM);
    visible_link(&out, title);
    assert_eq!(
        find(&out, title).unwrap().description(),
        Some("Stelle und Bewerbungsdetails öffnen")
    );
    press_at(&mut app, &ctx, MINIMUM, title);
    for pass in 0..2 {
        assert_eq!(app.selected.as_ref(), Some(&key));
        let out = settled(&mut app, &ctx, MINIMUM);
        assert_eq!(focused(&ctx, &out).2, "← Zur Liste");
        press(&mut app, &ctx, MINIMUM, Modifiers::NONE, Key::Enter);
        let out = settled(&mut app, &ctx, MINIMUM);
        assert!(app.selected.is_none());
        assert_eq!(focused(&ctx, &out).2, title);
        if pass == 0 {
            press(&mut app, &ctx, MINIMUM, Modifiers::NONE, Key::Enter);
        }
    }
    Ok(())
}

#[test]
fn score_explanation_wraps_and_announces_its_state_without_losing_any_reason() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    ctx.style_mut(|s| s.animation_time = 0.);
    let key = current(&app);
    app.w.profile.skills = "Rust, SQL, Linux, Git".into();
    app.update_scores()?;
    let reasons = app.w.entries[&key].reasons.clone();
    assert!(reasons.len() >= 2);
    app.select(Some(key));
    let size = egui::vec2(425., 1800.);
    let label = "Wie wird die Passung berechnet?";
    let out = settled(&mut app, &ctx, size);
    drawn(&out, label);
    assert_eq!(find(&out, label).unwrap().is_expanded(), Some(false));
    press_at(&mut app, &ctx, size, label);
    for width in [425., 1180., 700.] {
        let out = settled(&mut app, &ctx, egui::vec2(width, size.y));
        assert_eq!(find(&out, label).unwrap().is_expanded(), Some(true));
        for reason in &reasons {
            drawn(&out, reason);
        }
    }
    Ok(())
}
