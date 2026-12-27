use super::*;
use egui::{Pos2, RawInput, Rect, Shape};

fn frame(app: &mut App, ctx: &egui::Context, events: Vec<egui::Event>) -> Vec<(String, Pos2)> {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, [1180., 1600.].into())),
        events,
        ..Default::default()
    };
    let out = ctx.run(input, |ctx| app.render(ctx));
    assert!(app.error.is_empty(), "{}", app.error);
    out.shapes
        .into_iter()
        .filter_map(|s| match s.shape {
            Shape::Text(t) => Some((
                t.galley.text().to_string(),
                t.visual_bounding_rect().center(),
            )),
            _ => None,
        })
        .collect()
}

fn sees(app: &mut App, ctx: &egui::Context, part: &str) -> bool {
    frame(app, ctx, vec![]);
    let items = frame(app, ctx, vec![]);
    items.iter().any(|(s, _)| s.contains(part))
}

fn click(app: &mut App, ctx: &egui::Context, label: &str) {
    frame(app, ctx, vec![]);
    let items = frame(app, ctx, vec![]);
    let pos = items.iter().find(|(s, _)| s.contains(label));
    let pos = pos
        .unwrap_or_else(|| panic!("{label} missing: {items:?}"))
        .1;
    let button = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    frame(app, ctx, vec![egui::Event::PointerMoved(pos), button(true)]);
    frame(app, ctx, vec![button(false)]);
}

fn job(title: &str, url: &str) -> Job {
    Job {
        title: title.into(),
        company: "Beispiel GmbH".into(),
        description: "Arbeit im Garten.".into(),
        url: url.into(),
        ..Default::default()
    }
}

#[test]
fn both_calendar_exports_follow_the_application_until_status_correction() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = App::new(Store::open(dir.path())?, false)?;
    app.new_name = "Nord".into();
    app.create()?;
    app.capture(
        job("Planung", "https://example.invalid/alt"),
        "Portal",
        false,
    )?;
    let key = app.selected.clone().unwrap();
    let day = Local::now().date_naive();
    let e = app.w.entries.get_mut(&key).unwrap();
    e.follow_up = day.to_string();
    e.appointments.push(Appointment {
        uid: Some(19),
        title: "Vorstellung".into(),
        time: format!("{day} 12:00"),
        ..Default::default()
    });
    set_status(e, "Beworben");
    e.job = job("Leitung", "https://example.invalid/neu");
    e.job.company = "Mitte".into();

    // Click the real appointment export but intercept its result before the file dialog.
    let appointment = |app: &mut App| {
        let ctx = egui::Context::default();
        style(&ctx);
        ctx.style_mut(|s| s.animation_time = 0.);
        let mut draw = |events| {
            let mut export = None;
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, [1180., 1000.].into())),
                events,
                ..Default::default()
            };
            let out = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    if let Some(text) = app.contacts(ui, &key, Some(Section::Appointment(19))).1 {
                        export = Some(text);
                    }
                });
            });
            (out, export)
        };
        draw(vec![]);
        let pos = draw(vec![])
            .0
            .shapes
            .into_iter()
            .find_map(|s| match s.shape {
                Shape::Text(t) if t.galley.text() == "Termin als Kalenderdatei (ICS)" => {
                    Some(t.visual_bounding_rect().center())
                }
                _ => None,
            })
            .unwrap();
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        draw(vec![egui::Event::PointerMoved(pos), button(true)]);
        draw(vec![button(false)]).1.unwrap()
    };
    for (status, title, path) in [
        ("Beworben", "Planung · Beispiel GmbH", "alt"),
        ("In Arbeit", "Leitung · Mitte", "neu"),
        ("Gespräch", "Leitung · Mitte", "neu"),
    ] {
        let e = app.w.entries.get_mut(&key).unwrap();
        if status == "In Arbeit" {
            set_status(e, status);
            assert!(e.applied_job.is_some());
        } else if status == "Gespräch" {
            // Some imported applications have no snapshot.
            e.status = status.into();
            e.applied_job = None;
        }
        let follow_up = app.follow_up_calendar(&key, day)?;
        let meeting = appointment(&mut app);
        for event in [follow_up, meeting] {
            let text = event.replace("\r\n ", "");
            assert!(text.contains(&format!(": {title}\r\n")), "{text}");
            assert!(
                text.contains(&format!("https://example.invalid/{path}\r\n")),
                "{text}"
            );
        }
    }
    Ok(())
}

#[test]
fn title_only_listing_points_to_the_original_and_retains_credits() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = App::new(Store::open(dir.path())?, false)?;
    let ctx = egui::Context::default();
    style(&ctx);
    ctx.style_mut(|s| s.animation_time = 0.);
    app.new_name = "Test".into();
    app.create()?;
    let mut vacancy = job("Ausbildung in Bonn", "https://karriere.nrw/stellen/test");
    vacancy.source = "Karriere.NRW".into();
    vacancy.description = vacancy.title.clone();
    app.capture(vacancy, "", false)?;
    assert!(sees(&mut app, &ctx, "Kein Anzeigentext vorhanden"));
    assert!(sees(&mut app, &ctx, "dl-de/by-2-0"));
    assert!(!sees(&mut app, &ctx, "Stellenbeschreibung"));
    assert!(!sees(&mut app, &ctx, "nur ein Ausschnitt"));
    assert!(!app.busy());
    Ok(())
}

#[test]
fn pay_comparison_is_local_and_kept_out_of_the_job() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = App::new(Store::open(dir.path())?, false)?;
    let ctx = egui::Context::default();
    style(&ctx);
    ctx.style_mut(|s| s.animation_time = 0.);
    app.new_name = "Test".into();
    app.create()?;
    let mut vacancy = job("Koch", "");
    vacancy.location = "München".into();
    vacancy.details.salary = "3.100 EUR pro Monat".into();
    app.capture(vacancy, "", false)?;
    let key = app.selected.clone().unwrap();
    assert!(!sees(&mut app, &ctx, "4.363 €"));
    click(&mut app, &ctx, "Gehaltsorientierung in Deutschland");
    assert!(sees(&mut app, &ctx, "Bayern · Median 4.363 €"));
    assert!(sees(&mut app, &ctx, "31.12.2025"));
    assert!(sees(&mut app, &ctx, "ohne Auszubildende"));
    assert!(sees(&mut app, &ctx, "Bundesagentur für Arbeit"));
    assert!(sees(&mut app, &ctx, "3.100 EUR pro Monat"));
    assert!(!app.busy());
    let saved = app.db.load(app.id)?;
    assert_eq!(
        saved.entries[&key].job.details.salary,
        "3.100 EUR pro Monat"
    );
    assert!(!crate::store::csv(saved.entries.values()).contains("4.363"));
    Ok(())
}

#[test]
fn earlier_applications_and_lookalikes_are_shown() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = App::new(Store::open(dir.path())?, false)?;
    let ctx = egui::Context::default();
    style(&ctx);
    app.new_name = "Erstes".into();
    app.create()?;
    app.capture(job("Gärtner (m/w/d)", ""), "Aushang", false)?;
    let key = app.selected.clone().unwrap();
    app.decide(&key, "Beworben")?;
    app.new_name = "Zweites".into();
    app.create()?;
    app.capture(job("Koch", ""), "", false)?;
    assert!(!sees(&mut app, &ctx, "Bewerbung bei diesem Arbeitgeber"));
    app.capture(job("Gärtnerin", ""), "", false)?;
    let today = Local::now().date_naive();
    assert!(sees(
        &mut app,
        &ctx,
        &format!("{today} · Beworben · Gärtner (m/w/d) · Beispiel GmbH · Profil „Erstes“")
    ));
    assert!(sees(&mut app, &ctx, "Ähnliche Bewerbung bei diesem"));
    assert!(!app.detail.applied_before());

    // The same posting twice: linked until the user says otherwise.
    let first = app.selected.clone().unwrap();
    app.capture(job("Gärtnerin", ""), "", false)?;
    let second = app.selected.clone().unwrap();
    click(&mut app, &ctx, "Gehört nicht zusammen");
    assert!(!sees(&mut app, &ctx, "Mögliche Dublette"));
    let w = app.db.load(app.id)?;
    assert_eq!(w.entries[&first].separate, std::slice::from_ref(&second));
    assert_eq!(w.entries[&second].separate, std::slice::from_ref(&first));
    app.select(Some(first));
    assert!(!sees(&mut app, &ctx, "Mögliche Dublette"));

    // Applying in this profile shows up in the next job opened, without a restart.
    app.decide(&second, "Beworben")?;
    app.select(app.selected.clone());
    assert!(sees(&mut app, &ctx, "Beworben · Gärtnerin"));
    Ok(())
}

#[test]
fn separating_two_postings_rolls_back_both_on_write_failure() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = App::new(Store::open(dir.path())?, false)?;
    app.new_name = "Test".into();
    app.create()?;
    let a = "https://example.org/a";
    let b = "https://example.org/b";
    for url in [a, b] {
        app.capture(job("Koch", url), "", false)?;
    }
    assert_eq!(app.w.group(a).len(), 2);
    let db = rusqlite::Connection::open(dir.path().join("workspace.sqlite3"))?;
    db.execute_batch(
        "CREATE TRIGGER stop BEFORE INSERT ON entries WHEN NEW.key = 'https://example.org/b'
         BEGIN SELECT RAISE(ABORT, 'voll'); END;",
    )?;
    assert!(app.separate(a, b).is_err());
    assert_eq!(app.db.load(app.id)?.group(a).len(), 2);
    assert_eq!(app.unsaved.len(), 2);
    db.execute_batch("DROP TRIGGER stop")?;
    app.save_entries()?;
    let saved = app.db.load(app.id)?;
    assert_eq!(saved.entries[a].separate, [b]);
    assert_eq!(saved.entries[b].separate, [a]);
    Ok(())
}

#[test]
fn posting_is_frozen_when_the_application_is_sent() {
    let mut e = Entry {
        job: job("Gärtner", ""),
        status: "Merkliste".into(),
        ..Default::default()
    };
    set_status(&mut e, "In Arbeit");
    assert!(e.applied_job.is_none());
    set_status(&mut e, "Versand prüfen");
    e.job.description = "Arbeit  im\nGarten.".into();
    assert!(!differs(e.applied_job.as_ref().unwrap(), &e.job));
    e.job.description = "Arbeit im Büro.".into();
    set_status(&mut e, "Beworben");
    set_status(&mut e, "Absage");
    let old = e.applied_job.as_ref().unwrap();
    assert_eq!(old.description, "Arbeit im Garten.");
    assert!(differs(old, &e.job));
    // A new application after a correction is about the current posting.
    set_status(&mut e, "Merkliste");
    set_status(&mut e, "Beworben");
    assert!(!differs(e.applied_job.as_ref().unwrap(), &e.job));
}

#[test]
fn cautions_keep_a_manual_job_visible_and_its_score_unchanged() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = App::new(Store::open(dir.path())?, false)?;
    let ctx = egui::Context::default();
    style(&ctx);
    app.new_name = "Test".into();
    app.create()?;
    app.w.profile.query = "Koch".into();
    let mut posting = job("Koch", "");
    let (score, reasons) = app.w.profile.judge(&posting).unwrap();
    assert_eq!(score, 100);
    posting
        .description
        .push_str(" Für das Arbeitsmaterial treten Sie bitte in Vorkasse.");
    app.capture(posting, "Aushang", false)?;
    let key = app.selected.clone().unwrap();
    for part in [
        "Vor der Bewerbung genauer prüfen",
        "Vorkasse, Kaution oder Gebühr",
        "„Für das Arbeitsmaterial treten Sie bitte in Vorkasse.“",
        "Ein Treffer beweist nichts, und ohne Treffer ist eine Anzeige nicht geprüft.",
        "Passung zum Profil: 100 %",
    ] {
        assert!(sees(&mut app, &ctx, part), "{part}");
    }
    assert!(!sees(&mut app, &ctx, "Betrüger"));
    click(&mut app, &ctx, "← Zur Liste");
    assert!(app.selected.is_none());
    for part in [
        "1 Stelle",
        "Koch",
        "Beispiel GmbH",
        "Passung zum Profil: 100 %",
    ] {
        assert!(sees(&mut app, &ctx, part), "{part}");
    }
    let saved = app.db.load(app.id)?;
    let entry = &saved.entries[&key];
    assert_eq!(entry.score, score);
    assert_eq!(entry.reasons, reasons);
    assert_eq!(entry.status, "Merkliste");
    Ok(())
}

#[test]
fn details_name_origin_changes_and_suspicious_passages() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = App::new(Store::open(dir.path())?, false)?;
    let ctx = egui::Context::default();
    style(&ctx);
    app.new_name = "Test".into();
    app.create()?;
    let mut posting = job("Koch", "");
    posting.description = "Bitte senden Sie uns eine Ausweiskopie.".into();
    app.capture(posting, "Aushang", false)?;
    let key = app.selected.clone().unwrap();
    app.listed(&key, &Listing::Unknown, None)?;
    assert!(app.w.entries[&key].missing_since.is_empty());
    app.listed(&key, &Listing::Missing, None)?;
    let today = Local::now().date_naive();
    for part in [
        "Fundort: Aushang".to_owned(),
        format!("Geprüft: {today}: nicht mehr in der Stellenliste"),
        format!("Seit diesem Tag nicht mehr gefunden: {today}"),
        "„Bitte senden Sie uns eine Ausweiskopie.“".to_owned(),
    ] {
        assert!(sees(&mut app, &ctx, &part), "{part}");
    }
    app.listed(&key, &Listing::Open, None)?;
    assert!(app.db.load(app.id)?.entries[&key].missing_since.is_empty());

    click(&mut app, &ctx, "Kontakte und Termine · 0");
    std::thread::sleep(Duration::from_millis(150));
    click(&mut app, &ctx, "Termin hinzufügen");
    click(&mut app, &ctx, "Kontakt hinzufügen");
    assert!(sees(&mut app, &ctx, "Kontakte und Termine · 2"));
    let e = &app.db.load(app.id)?.entries[&key];
    assert_eq!((e.people.len(), e.appointments.len()), (1, 1));
    click(&mut app, &ctx, "Kontakt entfernen");
    assert!(app.db.load(app.id)?.entries[&key].people.is_empty());
    Ok(())
}

#[test]
fn tables_add_jobs_and_never_change_existing_ones() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = App::new(Store::open(dir.path())?, false)?;
    let ctx = egui::Context::default();
    style(&ctx);
    app.new_name = "Test".into();
    app.create()?;
    let url = "https://example.org/1";
    app.capture(job("Koch", url), "", false)?;
    let table = dir.path().join("Liste.csv");
    std::fs::write(
        &table,
        format!(
            "Stelle;Firma;Datum;Link\nAnders;Anders;;{url}\nMaler;Beispiel;01.12.2026;\nMaler;Beispiel;01.12.2026;\n;;x;\n"
        ),
    )?;
    for expected in [
        "1 Stelle übernommen · 3 Zeilen ausgelassen",
        "0 Stellen übernommen · 4 Zeilen ausgelassen",
    ] {
        app.read_table(&table)?;
        assert!(app.pending.is_some());
        crate::ui::tests::finish(&mut app)?;
        app.select(None);
        app.page = Page::Settings;
        assert!(sees(
            &mut app,
            &ctx,
            "Maler · Beispiel · Beworben · 2026-12-01"
        ));
        click(&mut app, &ctx, "Zeilen übernehmen");
        assert!(app.pending.is_some());
        crate::ui::tests::finish(&mut app)?;
        assert_eq!(app.status, expected);
    }
    let w = app.db.load(app.id)?;
    assert_eq!(
        (w.entries.len(), w.entries[url].job.title.as_str()),
        (2, "Koch")
    );
    let new = w.entries.values().find(|e| e.job.title == "Maler").unwrap();
    assert!(new.applied_job.is_some() && new.job.source == "Manuell");
    Ok(())
}

#[test]
fn a_new_board_id_at_a_shared_link_can_be_prepared_in_either_profile() -> Result<()> {
    for different_profile in [false, true] {
        let dir = tempfile::tempdir()?;
        let mut app = App::new(Store::open(dir.path())?, false)?;
        let ctx = egui::Context::default();
        style(&ctx);
        app.new_name = "Alt".into();
        app.create()?;
        let board = Source::new("Lever", "beispiel");
        let add = |app: &mut App, id: &str, title: &str, url: &str| {
            let item = Job {
                id: format!("Lever:beispiel:{id}"),
                source: "Lever".into(),
                ..job(title, url)
            };
            app.w.add(item, Some(board.clone())).unwrap()
        };
        let url = "https://example.org/stellen";
        let old = add(&mut app, "a", "Koch", url);
        app.decide(&old, "Beworben")?;
        if different_profile {
            app.new_name = "Neu".into();
            app.create()?;
        }
        let current = add(&mut app, "b", "Gärtner", url);
        app.open_page(Page::Results);
        app.select(Some(current.clone()));
        assert!(!sees(
            &mut app,
            &ctx,
            "Für diese Stelle gibt es schon eine Bewerbung"
        ));
        assert!(!app.detail.applied_before());
        assert!(sees(&mut app, &ctx, "Bewerbung vorbereiten"));
        assert_eq!(app.w.entries[&current].status, "Neu");
        let similar = add(&mut app, "c", "Koch", url);
        app.select(Some(similar));
        assert!(sees(&mut app, &ctx, "Ähnliche Bewerbung"));
        assert!(!app.detail.applied_before());
        if different_profile {
            let moved = add(&mut app, "a", "Küchenleitung", "https://example.org/neu");
            app.select(Some(moved));
            assert!(sees(
                &mut app,
                &ctx,
                "Für diese Stelle gibt es schon eine Bewerbung"
            ));
            assert!(app.detail.applied_before());
        } else {
            assert_eq!(app.w.entries[&old].status, "Beworben");
        }
    }
    Ok(())
}
