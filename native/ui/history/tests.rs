use super::*;
use egui::{Context, Event, RawInput, Rect, Shape, Vec2};

const SMALL: Vec2 = egui::vec2(850., 590.);
const NORMAL: Vec2 = egui::vec2(1180., 800.);
const RETRY: &str = "Fehlende Quellen mit aktuellem Profil wiederholen";

fn history(dir: &std::path::Path) -> Result<(App, Context)> {
    let mut app = App::new(Store::open(dir)?, true)?;
    app.new_name = "Beispiel".into();
    app.create()?;
    app.open_page(Page::History);
    let ctx = Context::default();
    style(&ctx);
    ctx.style_mut(|s| s.animation_time = 0.);
    Ok((app, ctx))
}

/// Count only captions drawn completely inside the viewport.
fn frame(app: &mut App, ctx: &Context, size: Vec2, events: Vec<Event>) -> Vec<(String, Rect)> {
    let out = ctx.run(
        RawInput {
            events,
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)),
            ..Default::default()
        },
        |ctx| app.render(ctx),
    );
    assert!(app.error.is_empty(), "{}", app.error);
    out.shapes
        .into_iter()
        .filter_map(|s| {
            let Shape::Text(t) = s.shape else { return None };
            let rect = t.visual_bounding_rect();
            s.clip_rect
                .contains_rect(rect)
                .then(|| (t.galley.text().to_owned(), rect))
        })
        .collect()
}

fn visible(app: &mut App, ctx: &Context, size: Vec2) -> Vec<String> {
    frame(app, ctx, size, vec![]);
    frame(app, ctx, size, vec![])
        .into_iter()
        .map(|(text, _)| text)
        .collect()
}

fn click(app: &mut App, ctx: &Context, label: &str) {
    frame(app, ctx, NORMAL, vec![]);
    let items = frame(app, ctx, NORMAL, vec![]);
    let pos = items
        .iter()
        .find(|(text, _)| text == label)
        .unwrap_or_else(|| panic!("Fehlt: {label} · {items:?}"))
        .1
        .center();
    let button = |pressed| Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    frame(
        app,
        ctx,
        NORMAL,
        vec![Event::PointerMoved(pos), button(true)],
    );
    frame(app, ctx, NORMAL, vec![button(false)]);
}

#[test]
fn empty_history_leads_back_to_search_without_starting_one() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = history(dir.path())?;
    let text = visible(&mut app, &ctx, SMALL);
    assert!(text.iter().any(|s| s == "Noch keine Suche ausgeführt."));
    click(&mut app, &ctx, "Zur Suche");
    assert_eq!(app.page, Page::Search);
    assert!(app.w.runs.is_empty() && !app.busy());
    Ok(())
}

#[test]
fn history_keeps_actions_visible_and_reports_every_source_with_failures_first() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = history(dir.path())?;
    let mut run = Run {
        time: "27.12.2026 10:00".into(),
        query: "Pflege · Bonn".into(),
        scheduled: true,
        keys: vec!["a".into()],
        fresh: vec!["a".into()],
        ..Default::default()
    };
    for n in 0..50 {
        let source = Source::new("Lever", &format!("firma-{n}"));
        let failed = n >= 45;
        let message = if failed {
            "Fehler: Zeitüberschreitung"
        } else {
            "1 geladen · 1 übernommen · 0 gefiltert · 0 verworfen · 0,1 s"
        };
        run.logs.push(format!("{}: {message}", source.label()));
        if failed {
            run.failed.push(source);
        } else {
            run.ok.push(source);
        }
    }
    run.exclude("Außerhalb der Zielregion".into(), "Beispielstelle".into());
    app.w.runs.push(run);
    for size in [NORMAL, SMALL] {
        let text = visible(&mut app, &ctx, size);
        for label in [
            "Treffer anzeigen",
            "Nur neue Treffer anzeigen",
            RETRY,
            "Einzelne Quelle wiederholen",
            "Quellenprotokoll · 50",
            "Ausgeschlossene Treffer · 1",
        ] {
            assert!(
                text.iter().any(|s| s == label),
                "{label} bei {size:?} · {text:?}"
            );
        }
        assert!(!text.iter().any(|s| s.contains("Zeitüberschreitung")));
    }
    click(&mut app, &ctx, "Einzelne Quelle wiederholen");
    let text = visible(&mut app, &ctx, SMALL);
    assert!(text.iter().any(|s| s == "Nur Lever firma-45 wiederholen"));
    click(&mut app, &ctx, "Einzelne Quelle wiederholen");
    click(&mut app, &ctx, "Ausgeschlossene Treffer · 1");
    assert!(
        visible(&mut app, &ctx, SMALL)
            .iter()
            .any(|s| s == "Beispielstelle")
    );
    click(&mut app, &ctx, "Quellenprotokoll · 50");
    let text = visible(&mut app, &ctx, egui::vec2(1180., 5000.));
    let positions: Vec<_> = app.w.runs[0]
        .logs
        .iter()
        .map(|line| {
            text.iter()
                .position(|s| s == line)
                .unwrap_or_else(|| panic!("Fehlt: {line}"))
        })
        .collect();
    assert!(positions[49] < positions[0]);
    assert!(text.iter().any(|s| s == "Beispielstelle"));
    assert_eq!(app.w.runs.len(), 1);
    assert!(!app.busy());
    Ok(())
}

#[test]
fn history_only_lists_actual_employer_boards_as_watched_companies() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = history(dir.path())?;
    app.w.profile.sources = vec![
        Source::new("Adzuna", "de"),
        Source::new("Demo", "local"),
        Source::new("Lever", ""),
    ];
    assert!(
        !visible(&mut app, &ctx, NORMAL)
            .iter()
            .any(|s| s.starts_with("Beobachtete Firmen"))
    );
    app.w.profile.sources.push(Source::new("Lever", "beispiel"));
    app.w
        .profile
        .employers
        .insert("Lever beispiel".into(), "Beispielfirma".into());
    app.w.runs.push(Run {
        ok: app.w.profile.sources.clone(),
        ..Default::default()
    });
    click(&mut app, &ctx, "Beobachtete Firmen · 1");
    let text = visible(&mut app, &ctx, NORMAL);
    assert!(text.iter().any(|s| s == "Beispielfirma · Lever beispiel"));
    assert!(text.iter().any(|s| s == "Lever beispiel abfragen"));
    assert!(
        !text
            .iter()
            .any(|s| s.contains("Adzuna") || s.contains("Demo local"))
    );
    assert!(!app.busy());
    Ok(())
}

#[test]
fn expanded_history_log_stays_with_its_run_after_a_scheduled_search() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = history(dir.path())?;
    let run = |text: &str| Run {
        scheduled: true,
        query: "Büro · ".into(),
        time: "27.12.2026 10:00".into(),
        logs: vec![text.into()],
        ..Default::default()
    };
    app.w.runs.push(run("Erste Meldung"));
    click(&mut app, &ctx, "Quellenprotokoll · 1");
    app.w.runs.insert(0, run("Zweite Meldung"));
    let text = visible(&mut app, &ctx, NORMAL);
    assert!(text.iter().any(|s| s == "Erste Meldung"));
    assert!(!text.iter().any(|s| s == "Zweite Meldung"));
    assert!(!app.busy());
    Ok(())
}

#[test]
fn empty_history_summary_distinguishes_exclusions_failures_and_cancellation() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = history(dir.path())?;
    let run = Run {
        query: "Pflege · Bonn".into(),
        ..Default::default()
    };
    let expected = |app: &mut App, label: &str| {
        let text = visible(app, &ctx, SMALL);
        assert!(text.iter().any(|s| s == label), "{label} · {text:?}");
        assert!(!text.iter().any(|s| s.contains("Beispielstelle")));
        assert!(text.iter().any(|s| s == "Suche anpassen"));
    };
    app.w.runs.push(run);
    expected(
        &mut app,
        "Keine passenden Stellen gefunden. Versuche ein anderes Stichwort.",
    );
    for (reason, hint) in [
        (
            "Arbeitsort ungeklärt: Ort nicht angegeben",
            "1 Stelle ohne eindeutigen Arbeitsort. Prüfe die Zielregion in den Suchoptionen.",
        ),
        (
            "Keine gesuchte Rolle vollständig im Titel oder Text",
            "1 Stelle ohne passende Rolle. Versuche weniger Suchwörter.",
        ),
        (
            "Suchwörter nicht vollständig im Titel",
            "1 Stelle ohne passenden Titel. Prüfe die Titelvorgabe in den Suchoptionen.",
        ),
        (
            "Reine Präsenzstelle",
            "1 Stelle nur vor Ort. Prüfe die Suchoptionen.",
        ),
        (
            "Firma ausgeschlossen: Beispiel",
            "1 Stelle wegen der Firma ausgeschlossen. Prüfe die Suchoptionen.",
        ),
    ] {
        let run = &mut app.w.runs[0];
        run.excluded.clear();
        run.exclude(reason.into(), "Beispielstelle".into());
        expected(&mut app, hint);
    }
    app.w.runs[0].failed.push(Source::new("Arbeitnow", ""));
    expected(
        &mut app,
        "Keine Quelle hat vollständig geantwortet. Wiederhole die Abfrage.",
    );
    assert!(visible(&mut app, &ctx, SMALL).iter().any(|s| s == RETRY));
    app.w.runs[0].logs.push("Suche abgebrochen".into());
    expected(
        &mut app,
        "Die Suche blieb unvollständig. Du kannst sie erneut starten.",
    );
    assert!(!app.busy());
    Ok(())
}

#[test]
fn a_retry_names_the_same_three_distinct_roles_for_both_engines() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = history(dir.path())?;
    app.w.profile.query = "Rust, rust, Python, SQL, Java".into();
    app.w.profile.region = "Bonn".into();
    app.w.profile.sources.clear();
    app.w.runs.push(Run {
        time: "27.12.2026 10:00".into(),
        failed: vec![Source::new("SearXNG", ""), Source::new("Adzuna", "de")],
        ..Default::default()
    });
    click(&mut app, &ctx, RETRY);
    let text = visible(&mut app, &ctx, NORMAL);
    for engine in ["SearXNG", "Adzuna de"] {
        assert!(
            text.iter()
                .any(|label| label.starts_with(engine)
                    && label.ends_with("Rust, Python, SQL · Bonn")),
            "{text:?}"
        );
    }
    assert!(app.history.retry.is_some());
    assert!(!app.busy());
    Ok(())
}
