//! Exercise the real controls and reopen each profile from an isolated database.
use super::shell::{find, output, press_at};
use super::*;
use chrono::{Days, Local};
use std::path::Path;

const TALL: egui::Vec2 = egui::vec2(1180., 3200.);
const DETAILS: &str = "Weitere Filter";

fn open(path: &Path) -> Result<(App, egui::Context)> {
    let mut app = App::new(Store::open(path)?, false)?;
    app.open_page(Page::Results);
    let ctx = egui::Context::default();
    style(&ctx);
    ctx.style_mut(|s| s.animation_time = 0.);
    Ok((app, ctx))
}

fn save(path: &Path, w: &Workspace) -> Result<()> {
    let mut db = Store::open(path)?;
    let id = db.create(&w.profile)?;
    db.save_entries(id, w, w.entries.keys())
}

fn shown(app: &mut App, ctx: &egui::Context) -> Vec<String> {
    frame_of(TALL.y, app, ctx, vec![]);
    frame_of(TALL.y, app, ctx, vec![])
        .into_iter()
        .map(|(text, _)| text)
        .collect()
}

// Each control rules out exactly one posting. "Empfang" matches all six.
const CASES: &[(&str, &str, &str, &str)] = &[
    (
        "Alter der Anzeige",
        "Letzte 7 Tage",
        "Archiv",
        "Letzte 7 Tage ×",
    ),
    ("Arbeitszeit", "Teilzeit", "Küche", "Teilzeit ×"),
    ("Vertrag", "Unbefristet", "Pflege", "Unbefristet ×"),
    ("Sprache", "Deutsch", "Labor", "Sprache: Deutsch ×"),
    (
        "Mindestgehalt pro Jahr",
        "50000",
        "Post",
        "Ab 50.000 EUR pro Jahr ×",
    ),
    ("Quelle", "Lever", "Verkauf", "Quelle: Lever ×"),
];

fn vacancies(path: &Path) -> Result<()> {
    let mut w = Workspace::default();
    w.profile.name = "Filtertest".into();
    let today = Local::now().date_naive();
    for title in std::iter::once("Empfang").chain(CASES.iter().map(|case| case.2)) {
        let age = if title == "Archiv" { 30 } else { 1 };
        let details = Metadata {
            published: (today - Days::new(age)).to_string(),
            contract: match title {
                "Küche" => "Vollzeit, unbefristet",
                "Pflege" => "Teilzeit, befristet",
                _ => "Teilzeit, unbefristet",
            }
            .into(),
            language: if title == "Labor" { "en" } else { "de" }.into(),
            salary: if title == "Post" {
                "49.000 EUR pro Jahr"
            } else {
                "50.000 EUR pro Jahr"
            }
            .into(),
            ..Default::default()
        };
        let source = if title == "Verkauf" {
            "Lever EU"
        } else {
            "Lever"
        };
        let job = Job {
            id: title.into(),
            title: title.into(),
            source: source.into(),
            company: "Testbetrieb".into(),
            details,
            ..Default::default()
        };
        w.add(job, Some(Source::new(source, "test"))).unwrap();
    }
    save(path, &w)
}

fn check_restart(cases: &[(&str, &str, &str, &str)]) -> Result<()> {
    let dir = tempfile::tempdir()?;
    vacancies(dir.path())?;
    let (mut app, ctx) = open(dir.path())?;
    assert!(shown(&mut app, &ctx).iter().any(|s| s == "7 Stellen"));
    click(&mut app, &ctx, DETAILS);
    for &(control, value, ..) in cases {
        press_at(&mut app, &ctx, TALL, control);
        if control == "Mindestgehalt pro Jahr" {
            output(&mut app, &ctx, TALL, vec![Input::Text(value.into())]);
        } else {
            press_at(&mut app, &ctx, TALL, value);
        }
    }
    let check = |items: &[String]| {
        let count = format!("{} von 7 Stellen", 7 - cases.len());
        assert!(items.contains(&count), "{cases:?}: {items:?}");
        assert!(items.iter().any(|s| s == "Empfang"));
        for case in CASES {
            let active = cases.contains(case);
            assert_eq!(items.iter().any(|s| s == case.2), !active, "{case:?}");
            assert_eq!(items.iter().any(|s| s == case.3), active, "{case:?}");
        }
    };
    check(&shown(&mut app, &ctx));
    let expected = app.w.profile.criteria.clone();
    drop(app);
    let (mut app, ctx) = open(dir.path())?;
    assert_eq!(app.w.profile.criteria, expected);
    check(&shown(&mut app, &ctx));
    Ok(())
}

#[test]
fn each_of_six_filters_survives_restart_and_excludes_only_its_mismatch() -> Result<()> {
    for case in CASES {
        check_restart(std::slice::from_ref(case))?;
    }
    Ok(())
}

#[test]
fn six_filters_together_keep_only_the_common_match_after_restart() -> Result<()> {
    check_restart(CASES)
}

fn ordered_titles(app: &mut App, ctx: &egui::Context) -> Vec<String> {
    let labels = shown(app, ctx);
    labels
        .into_iter()
        .filter(|s| app.w.entries.values().any(|e| e.job.title == *s))
        .collect()
}

#[test]
fn alphabetical_orders_survive_restart_and_leave_application_reminders_first() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut w = Workspace::default();
    w.profile.name = "Sortiertest".into();
    w.profile.query = "Zoll".into();
    // A profile written before alphabetical ordering was available.
    w.profile.criteria = serde_json::from_str(r#"{"newest":true}"#)?;
    for (title, company, date) in [
        ("ärztin", "Zeta", ""),
        ("Bäcker", "aa-board", "2026-03-01"),
        ("koch", "Ähre", "2026-02-01"),
        ("Zoll", "bravo", "2026-01-01"),
    ] {
        let job = Job {
            id: title.into(),
            source: if company == "aa-board" {
                "Lever"
            } else {
                "Manuell"
            }
            .into(),
            title: title.into(),
            company: company.into(),
            details: Metadata {
                published: date.into(),
                ..Default::default()
            },
            ..Default::default()
        };
        let board = (company == "aa-board").then(|| Source::new("Lever", company));
        w.add(job, board).unwrap();
    }
    save(dir.path(), &w)?;
    let (mut app, mut ctx) = open(dir.path())?;
    assert_eq!(
        ordered_titles(&mut app, &ctx),
        ["Bäcker", "koch", "Zoll", "ärztin"]
    );
    press_at(&mut app, &ctx, TALL, DETAILS);
    for (order, expected) in [
        ("Titel A–Z", ["ärztin", "Bäcker", "koch", "Zoll"]),
        ("Firma A–Z", ["koch", "Zoll", "ärztin", "Bäcker"]),
    ] {
        press_at(&mut app, &ctx, TALL, "Sortierung");
        press_at(&mut app, &ctx, TALL, order);
        assert_eq!(ordered_titles(&mut app, &ctx), expected);
        drop(app);
        (app, ctx) = open(dir.path())?;
        assert_eq!(ordered_titles(&mut app, &ctx), expected);
        assert!(shown(&mut app, &ctx).contains(&order.to_owned()));
        press_at(&mut app, &ctx, TALL, DETAILS);
        let combo = find(&output(&mut app, &ctx, TALL, vec![]), "Sortierung").unwrap();
        assert_eq!(combo.value(), Some(order));
        let next = app.next_new(&format!("Manuell:{}", expected[0])).unwrap();
        assert_eq!(app.w.entries[&next].job.title, expected[1]);
    }
    press_at(&mut app, &ctx, TALL, "Remote oder hybrid");
    press_at(&mut app, &ctx, TALL, "Filter zurücksetzen");
    assert_eq!(
        ordered_titles(&mut app, &ctx),
        ["koch", "Zoll", "ärztin", "Bäcker"]
    );
    for e in app.w.entries.values_mut() {
        e.status = "Merkliste".into();
        e.follow_up = match e.job.title.as_str() {
            "Bäcker" => "2030-01-01",
            "ärztin" => "2030-02-01",
            _ => "",
        }
        .into();
    }
    app.open_page(Page::Applications);
    assert_eq!(
        ordered_titles(&mut app, &ctx),
        ["Bäcker", "ärztin", "Zoll", "koch"]
    );
    press_at(&mut app, &ctx, TALL, DETAILS);
    let list = output(&mut app, &ctx, TALL, vec![]);
    assert!(find(&list, "Sortierung").is_none());
    assert!(find(&list, "Wiedervorlagen zuerst").is_some());
    app.open_page(Page::Results);
    press_at(&mut app, &ctx, TALL, "Sortierung");
    press_at(&mut app, &ctx, TALL, "Neueste zuerst");
    assert_eq!(
        ordered_titles(&mut app, &ctx),
        ["Bäcker", "koch", "Zoll", "ärztin"]
    );
    press_at(&mut app, &ctx, TALL, "Sortierung");
    press_at(&mut app, &ctx, TALL, "Beste Passung");
    assert_eq!(ordered_titles(&mut app, &ctx)[0], "Zoll");
    Ok(())
}

#[test]
fn result_text_and_status_survive_restart_without_filtering_applications() -> Result<()> {
    let dir = tempfile::tempdir()?;
    vacancies(dir.path())?;
    let (mut app, ctx) = open(dir.path())?;
    shown(&mut app, &ctx);
    press_at(&mut app, &ctx, TALL, "Filtern nach");
    output(&mut app, &ctx, TALL, vec![Input::Text("Empfang".into())]);
    press_at(&mut app, &ctx, TALL, "Statusfilter");
    press_at(&mut app, &ctx, TALL, "Neu");
    assert!(shown(&mut app, &ctx).contains(&"1 von 7 Stellen".to_string()));
    drop(app);
    let (mut app, ctx) = open(dir.path())?;
    let items = shown(&mut app, &ctx);
    for marker in ["1 von 7 Stellen", "Text: Empfang ×", "Status: Neu ×"] {
        assert!(items.iter().any(|v| v == marker), "{marker}: {items:?}");
    }
    app.open_page(Page::Applications);
    assert!(app.filter.text.is_empty() && app.filter.stage.is_empty());
    app.open_page(Page::Results);
    press_at(&mut app, &ctx, TALL, "Filter zurücksetzen");
    drop(app);
    let (mut app, ctx) = open(dir.path())?;
    assert!(shown(&mut app, &ctx).contains(&"7 Stellen".to_string()));
    assert!(app.filter.text.is_empty() && app.filter.stage.is_empty());
    Ok(())
}

#[test]
fn drawing_paging_and_filtering_results_issue_no_entry_reads() -> Result<()> {
    use std::sync::atomic::Ordering;
    let dir = tempfile::tempdir()?;
    let mut w = Workspace::default();
    w.profile.name = "Listenprüfung".into();
    for i in 0..76 {
        let job = Job {
            id: i.to_string(),
            title: format!("Fachkraft {i}"),
            source: "Manuell".into(),
            company: format!("Betrieb {i}"),
            ..Default::default()
        };
        w.add(job, None).unwrap();
    }
    save(dir.path(), &w)?;
    let (mut app, ctx) = open(dir.path())?;
    let reads = app.db.watch_entry_reads()?;
    let has = |app: &mut App, label: &str| shown(app, &ctx).iter().any(|s| s == label);
    assert!(has(&mut app, "Seite 1 von 4"));
    press_at(&mut app, &ctx, TALL, "Weitere");
    assert!(has(&mut app, "Seite 2 von 4"));
    press_at(&mut app, &ctx, TALL, "Filtern nach");
    output(
        &mut app,
        &ctx,
        TALL,
        vec![Input::Text("Fachkraft 7".into())],
    );
    // 7, 17, …, 67, plus 70 through 75.
    assert!(has(&mut app, "13 von 76 Stellen"));
    assert_eq!(reads.load(Ordering::Relaxed), 0);
    // Positive control: a real reload must trigger the same hook.
    assert_eq!(app.db.load(app.id)?.entries.len(), 76);
    assert!(reads.load(Ordering::Relaxed) > 0);
    Ok(())
}

#[test]
fn clearing_list_filters_leaves_the_search_radius_and_ranking_in_place() -> Result<()> {
    let dir = tempfile::tempdir()?;
    vacancies(dir.path())?;
    let (mut app, ctx) = open(dir.path())?;
    app.w.profile.radius = 25;
    app.w.profile.region = "Köln".into();
    app.w.profile.require_region = true;
    app.persist_profile()?;
    shown(&mut app, &ctx);
    let scores = |app: &App| {
        app.w
            .entries
            .iter()
            .map(|(k, e)| (k.clone(), e.score))
            .collect::<std::collections::BTreeMap<_, _>>()
    };
    let before = scores(&app);
    press_at(&mut app, &ctx, TALL, "Filter zurücksetzen");
    let labels = shown(&mut app, &ctx);
    assert!(!labels.iter().any(|s| s == "Umkreis: 25 km ×"));
    assert_eq!(app.w.profile.radius, 25);
    assert_eq!(app.db.load(app.id)?.profile.radius, 25);
    assert_eq!(scores(&app), before);
    press_at(&mut app, &ctx, TALL, "Umkreis der Suche anwenden");
    assert!(shown(&mut app, &ctx).contains(&"Umkreis: 25 km ×".to_owned()));
    press_at(&mut app, &ctx, TALL, "Umkreis: 25 km ×");
    assert!(
        !shown(&mut app, &ctx)
            .iter()
            .any(|s| s == "Umkreis: 25 km ×")
    );
    assert_eq!(app.db.load(app.id)?.profile.radius, 25);
    Ok(())
}

#[test]
fn returning_to_a_list_keeps_its_page_and_original_run_after_a_scheduled_search() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut w = Workspace::default();
    w.profile.name = "Läufe".into();
    for index in 0..45 {
        w.add(
            Job {
                id: index.to_string(),
                source: "Manuell".into(),
                title: format!("Pflege {index:02}"),
                company: format!("Betrieb {index}"),
                ..Default::default()
            },
            None,
        )
        .unwrap();
    }
    save(dir.path(), &w)?;
    let (mut app, ctx) = open(dir.path())?;
    let mut run = Run {
        keys: app.w.entries.keys().cloned().collect(),
        time: "Lauf A".into(),
        ..Default::default()
    };
    run.keys.sort();
    app.db.save_run(app.id, None, &run)?;
    app.w.runs.push(run);
    app.show_run(0, false);
    press_at(&mut app, &ctx, TALL, "Weitere");
    assert!(shown(&mut app, &ctx).contains(&"Seite 2 von 3".to_owned()));
    app.open_page(Page::Search);
    app.run = Some(Run {
        time: "Lauf B".into(),
        scheduled: true,
        ..Default::default()
    });
    app.save_run(None)?;
    app.open_page(Page::Results);
    let list = shown(&mut app, &ctx);
    assert_eq!((app.filter.run, app.filter.page), (Some(1), 1));
    assert!(
        list.contains(&"Lauf vom Lauf A".to_owned()) && list.contains(&"Seite 2 von 3".to_owned())
    );
    Ok(())
}

#[test]
fn remote_class_and_known_closures_use_independent_filters_and_return_after_restart() -> Result<()>
{
    let dir = tempfile::tempdir()?;
    let mut w = Workspace::default();
    w.profile.name = "Arbeitsweise".into();
    for (title, mode) in [
        ("Zuhause", Mode::Remote),
        ("Wechsel", Mode::Hybrid),
        ("Im Büro", Mode::Onsite),
        ("Unbekannt", Mode::Unknown),
        ("Geschlossen", Mode::Remote),
        ("Nicht gefunden", Mode::Remote),
        ("Abgelaufen", Mode::Remote),
    ] {
        let job = Job {
            id: title.into(),
            source: "Manuell".into(),
            title: title.into(),
            company: format!("Betrieb {title}"),
            work_mode: Some(mode),
            ..Default::default()
        };
        let k = w.add(job, None).unwrap();
        let e = w.entries.get_mut(&k).unwrap();
        match title {
            "Geschlossen" => e.closed = true,
            "Nicht gefunden" => e.missing_since = "2025-01-01".into(),
            "Abgelaufen" => e.job.details.expires = "2025-01-01".into(),
            _ => {}
        }
    }
    save(dir.path(), &w)?;
    let (mut app, ctx) = open(dir.path())?;
    click(&mut app, &ctx, DETAILS);
    press_at(&mut app, &ctx, TALL, "Remote oder hybrid");
    press_at(&mut app, &ctx, TALL, "Nur als remote eingestuft");
    press_at(&mut app, &ctx, TALL, "Nur aktive Stellen");
    let list = shown(&mut app, &ctx);
    assert!(!app.filter.criteria.remote);
    assert!(
        list.contains(&"1 von 7 Stellen".to_string()) && list.contains(&"Zuhause".to_string()),
        "{list:?}"
    );
    drop(app);
    let (mut app, ctx) = open(dir.path())?;
    let list = shown(&mut app, &ctx);
    for marker in [
        "Nur als remote eingestuft ×",
        "Nur aktive Stellen ×",
        "1 von 7 Stellen",
    ] {
        assert!(list.contains(&marker.to_string()), "{marker}");
    }
    press_at(&mut app, &ctx, TALL, DETAILS);
    press_at(&mut app, &ctx, TALL, "Remote oder hybrid");
    let list = shown(&mut app, &ctx);
    assert!(!list.iter().any(|s| s == "Nur als remote eingestuft ×"));
    assert!(
        list.contains(&"3 von 7 Stellen".to_owned())
            && list.contains(&"Wechsel".to_owned())
            && list.contains(&"Unbekannt".to_owned())
    );
    press_at(&mut app, &ctx, TALL, "Nur aktive Stellen ×");
    assert!(shown(&mut app, &ctx).contains(&"6 von 7 Stellen".to_string()));
    Ok(())
}

#[test]
fn applications_recover_unmarked_drafts_without_treating_them_as_submitted() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut w = Workspace::default();
    w.profile.name = "Einstieg".into();
    for title in [
        "Anschreiben",
        "Laborstelle",
        "Nachricht",
        "Gemerkter Entwurf",
        "Ignoriert",
        "Nur angesehen",
        "Schon versandt",
    ] {
        let job = Job {
            title: title.into(),
            company: format!("Firma {title}"),
            source: "Manuell".into(),
            ..Default::default()
        };
        let mut e = Entry {
            job,
            status: "Neu".into(),
            ..Default::default()
        };
        match title {
            "Anschreiben" => e.letter = "Text".into(),
            "Laborstelle" => e.draft = "CV".into(),
            "Nachricht" => {
                e.mail_draft = Some(MailDraft {
                    subject: "Bewerbung".into(),
                    ..Default::default()
                })
            }
            "Gemerkter Entwurf" => {
                e.draft = "Weitere Fassung".into();
                e.status = "Merkliste".into();
            }
            "Ignoriert" => {
                e.draft = "Alt".into();
                e.status = "Ignoriert".into();
            }
            "Nur angesehen" => e.letter = "  ".into(),
            _ => {
                e.letter = "Text".into();
                details::set_status(&mut e, "Beworben");
            }
        }
        w.entries.insert(title.into(), e);
    }
    save(dir.path(), &w)?;
    let (mut app, ctx) = open(dir.path())?;
    app.open_page(Page::Applications);
    assert_eq!(ordered_titles(&mut app, &ctx).len(), 5);
    press_at(&mut app, &ctx, TALL, "Statusfilter");
    let menu = output(&mut app, &ctx, TALL, vec![]);
    let options = menu.platform_output.accesskit_update.as_ref().unwrap();
    let option = |name: &str| {
        options
            .nodes
            .iter()
            .any(|(_, n)| n.label() == Some(name) && n.role() != accesskit::Role::Label)
    };
    assert!(!option("Neu") && !option("Ignoriert"));
    press_at(&mut app, &ctx, TALL, "Entwurf");
    let mut titles = ordered_titles(&mut app, &ctx);
    titles.sort();
    assert_eq!(
        titles,
        [
            "Anschreiben",
            "Gemerkter Entwurf",
            "Laborstelle",
            "Nachricht"
        ]
    );
    press_at(&mut app, &ctx, TALL, "Anschreiben");
    assert_eq!(app.selected.as_deref(), Some("Anschreiben"));
    let e = &app.db.load(app.id)?.entries["Anschreiben"];
    assert_eq!((&e.status[..], &e.letter[..]), ("Neu", "Text"));
    assert!(e.applied_on.is_empty() && e.applied_job.is_none());
    Ok(())
}

#[test]
fn sorting_applications_prefers_valid_reminders_or_chosen_application_dates() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut w = Workspace::default();
    w.profile.name = "Sortieren".into();
    for (role, pub_day, sent, task, score) in [
        ("Nord", "2026-10-11", "2026-10-11", "2000-02-31", 100),
        ("West", "2026-10-10", "2026-10-14", "2030-04-04", 10),
        ("Süd", "2026-10-12", "2026-10-13", "2030-04-03", 15),
        ("Ost", "2026-10-13", "", "", 20),
    ] {
        let job = Job {
            title: role.into(),
            company: "Großhandel".into(),
            source: "Manuell".into(),
            details: Metadata {
                published: pub_day.into(),
                ..Default::default()
            },
            ..Default::default()
        };
        let mut e = Entry {
            job,
            status: "Neu".into(),
            score,
            follow_up: task.into(),
            ..Default::default()
        };
        details::set_status(
            &mut e,
            if sent.is_empty() {
                "Merkliste"
            } else {
                "Beworben"
            },
        );
        e.applied_on = sent.into();
        w.entries.insert(role.into(), e);
    }
    save(dir.path(), &w)?;
    let (mut app, ctx) = open(dir.path())?;
    app.open_page(Page::Applications);
    let list = ordered_titles(&mut app, &ctx);
    assert_eq!(&list[..2], ["Süd", "West"]);
    assert!(
        shown(&mut app, &ctx)
            .iter()
            .any(|s| s == "Wiedervorlage prüfen: 2000-02-31")
    );
    press_at(&mut app, &ctx, TALL, DETAILS);
    press_at(&mut app, &ctx, TALL, "Neueste Bewerbung zuerst");
    press_at(&mut app, &ctx, TALL, DETAILS);
    assert!(shown(&mut app, &ctx).contains(&"Neueste Bewerbung zuerst".to_owned()));
    assert_eq!(
        ordered_titles(&mut app, &ctx),
        ["West", "Süd", "Nord", "Ost"]
    );
    let display = shown(&mut app, &ctx);
    assert!(display.iter().any(|s| s == "Ohne Bewerbungsdatum"));
    assert!(!display.iter().any(|s| s == "Ohne Veröffentlichungsdatum"));
    Ok(())
}

#[test]
fn application_search_uses_the_posting_as_it_was_when_sent() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut w = Workspace::default();
    w.profile.name = "Bewerbung".into();
    let mut e = Entry {
        job: Job {
            title: "Bauzeichnerin".into(),
            company: "Nord".into(),
            source: "Manuell".into(),
            location: "Essen".into(),
            ..Default::default()
        },
        status: "Neu".into(),
        ..Default::default()
    };
    details::set_status(&mut e, "Beworben");
    e.job.title = "Bauleitung".into();
    e.job.company = "Büro Mitte".into();
    e.job.location = "Koblenz".into();
    w.entries.insert("Nord".into(), e);
    save(dir.path(), &w)?;
    let (mut app, ctx) = open(dir.path())?;
    app.open_page(Page::Applications);
    press_at(&mut app, &ctx, TALL, "Filtern nach");
    output(
        &mut app,
        &ctx,
        TALL,
        vec![Input::Text("Nord Essen Bauzeichnerin".into())],
    );
    let rows = shown(&mut app, &ctx);
    assert!(rows.iter().any(|s| s == "Bauzeichnerin"), "{rows:?}");
    assert!(rows.iter().any(|s| s.starts_with("Nord  ·  Essen")));
    assert!(
        rows.iter()
            .any(|s| s.contains("seit der Bewerbung geändert"))
    );
    press_at(&mut app, &ctx, TALL, "Bauzeichnerin");
    assert_eq!(app.selected.as_deref(), Some("Nord"));
    app.open_page(Page::Results);
    assert!(shown(&mut app, &ctx).iter().any(|s| s == "Bauleitung"));
    assert_eq!(app.db.load(app.id)?.entries["Nord"].job.title, "Bauleitung");
    Ok(())
}

#[test]
fn application_rows_show_the_next_valid_appointment_of_open_applications() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut w = Workspace::default();
    w.profile.name = "Termine".into();
    let today = Local::now().date_naive();
    let tomorrow = today + Days::new(1);
    let at = |title: &str, time: String| Appointment {
        title: title.into(),
        time,
        ..Default::default()
    };
    for (title, status) in [("Offen", "Gespräch"), ("Ende", "Absage")] {
        let job = Job {
            title: title.into(),
            source: "Manuell".into(),
            ..Default::default()
        };
        let mut e = Entry {
            job,
            status: "Neu".into(),
            follow_up: tomorrow.to_string(),
            ..Default::default()
        };
        details::set_status(&mut e, status);
        e.appointments = vec![
            at("Ungültig", format!("{today} 25:00")),
            at("Vorbei", format!("{} 10:00", today - Days::new(1))),
            at("Später", format!("{tomorrow} 12:00")),
            at(title, format!("{tomorrow} 09:00")),
        ];
        w.entries.insert(title.into(), e);
    }
    save(dir.path(), &w)?;
    let (mut app, ctx) = open(dir.path())?;
    app.open_page(Page::Applications);
    let rows = shown(&mut app, &ctx);
    let dates: Vec<_> = rows
        .iter()
        .filter(|s| s.starts_with("Nächster Termin"))
        .cloned()
        .collect();
    assert_eq!(
        dates,
        [format!(
            "Nächster Termin: {} 09:00 · Offen",
            tomorrow.format("%d.%m.%Y")
        )]
    );
    assert!(rows.contains(&format!("Wiedervorlage: {}", tomorrow.format("%d.%m.%Y"))));
    Ok(())
}

#[test]
fn browsing_across_page_boundaries_returns_to_the_exact_row_without_changing_status() -> Result<()>
{
    for page in [Page::Results, Page::Applications] {
        let dir = tempfile::tempdir()?;
        let mut w = Workspace::default();
        w.profile.name = "Technik".into();
        for n in 1..=24 {
            let job = Job {
                id: format!("t{n:02}"),
                source: "Manuell".into(),
                title: if n == 22 {
                    "Ausgefiltert".into()
                } else {
                    format!("Technik {n:02}")
                },
                company: format!("Team {n:02}"),
                ..Default::default()
            };
            let key = w.add(job, None).unwrap();
            w.entries.get_mut(&key).unwrap().status = "Merkliste".into();
        }
        save(dir.path(), &w)?;
        let (mut app, ctx) = open(dir.path())?;
        ctx.style_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
        app.open_page(page);
        app.apply_filter(Filter {
            text: "Technik".into(),
            ..Default::default()
        })?;
        let titles = ordered_titles(&mut app, &ctx);
        assert_eq!(titles.len(), 20, "{titles:?}");
        assert_eq!(titles.last().unwrap(), "Technik 20");
        press_at(&mut app, &ctx, TALL, "Technik 20");
        assert!(shown(&mut app, &ctx).contains(&"20 von 23".to_owned()));
        for (next, title, n) in [
            ("Nächste Stelle", "Technik 21", 1),
            ("Nächste Stelle", "Technik 23", 1),
            ("Nächste Stelle", "Technik 24", 1),
            ("Vorherige Stelle", "Technik 23", 1),
            ("Vorherige Stelle", "Technik 21", 1),
            ("Vorherige Stelle", "Technik 20", 0),
            ("Nächste Stelle", "Technik 21", 1),
        ] {
            let (next, last) = match page {
                Page::Applications if next == "Nächste Stelle" => {
                    ("Nächster Eintrag", "Nächster Eintrag")
                }
                Page::Applications => ("Vorheriger Eintrag", "Nächster Eintrag"),
                _ => (next, "Nächste Stelle"),
            };
            press_at(&mut app, &ctx, TALL, next);
            assert_eq!(
                app.w.entries[app.selected.as_ref().unwrap()].job.title,
                title
            );
            assert_eq!(app.filter.page, n);
            if title == "Technik 24" {
                assert!(
                    find(&output(&mut app, &ctx, TALL, vec![]), last)
                        .unwrap()
                        .is_disabled()
                );
            }
        }
        press_at(&mut app, &ctx, TALL, "← Zur Liste");
        assert_eq!(app.page, page);
        assert!(app.selected.is_none());
        let _ = shown(&mut app, &ctx);
        let id = ctx
            .memory(|m| m.focused())
            .expect("Rückkehr zur ausgewählten Stelle");
        let out = output(&mut app, &ctx, TALL, vec![]);
        let focus = &out
            .platform_output
            .accesskit_update
            .as_ref()
            .unwrap()
            .nodes
            .iter()
            .find(|(i, _)| i.0 == id.value())
            .unwrap()
            .1;
        assert_eq!(focus.label(), Some("Technik 21"));
        assert_eq!(app.filter.page, 1);
        assert_eq!(app.filter.text, "Technik");
        app.open_page(Page::Settings);
        app.open_page(page);
        assert_eq!(
            ordered_titles(&mut app, &ctx),
            ["Technik 21", "Technik 23", "Technik 24"]
        );
        let saved = app.db.load(app.id)?;
        assert!(
            saved.entries.values().all(|e| e.status == "Merkliste"
                && e.applied_on.is_empty()
                && e.activity.is_empty())
        );
    }
    Ok(())
}

fn saved_job_for_review(path: &Path) -> Result<()> {
    let mut w = Workspace::default();
    w.profile.name = "Original".into();
    let e = Entry {
        job: Job {
            company: "Nord".into(),
            title: "Bauzeichnerin".into(),
            location: "Essen".into(),
            source: "Manuell".into(),
            ..Default::default()
        },
        status: "Neu".into(),
        ..Default::default()
    };
    w.entries.insert("Nord".into(), e);
    save(path, &w)
}

#[test]
fn refreshed_postings_show_the_original_application_before_the_current_heading() -> Result<()> {
    let dir = tempfile::tempdir()?;
    saved_job_for_review(dir.path())?;
    let (mut app, ctx) = open(dir.path())?;
    let entry = app.w.entries.get_mut("Nord").unwrap();
    details::set_status(entry, "Beworben");
    entry.job.company = "Büro Mitte".into();
    entry.job.title = "Bauleitung".into();
    entry.job.location = "Koblenz".into();
    app.save("Nord")?;
    app.open_page(Page::Applications);
    press_at(&mut app, &ctx, TALL, "Bauzeichnerin");
    let view = shown(&mut app, &ctx);
    let pos = |text: &str| {
        view.iter()
            .position(|s| s == text)
            .unwrap_or_else(|| panic!("Fehlt: {text}"))
    };
    let then = pos("Bei der Bewerbung");
    let now = pos("Aktuelle Anzeige");
    assert!(then < now && now < pos("Bauleitung"));
    assert!(
        view[then..now]
            .iter()
            .any(|s| s == "Bauzeichnerin · Nord · Essen")
    );
    assert!(
        view[now..]
            .iter()
            .any(|s| s.contains("Büro Mitte") && s.contains("Koblenz"))
    );
    // A correction restores the current role in both views.
    let entry = app.w.entries.get_mut("Nord").unwrap();
    details::set_status(entry, "In Arbeit");
    app.save("Nord")?;
    let corrected = shown(&mut app, &ctx);
    assert!(!corrected.iter().any(|s| s == "Bei der Bewerbung"));
    assert!(corrected.iter().any(|s| s == "Bauleitung"));
    Ok(())
}

#[test]
fn invalid_follow_up_dates_are_flagged_on_both_lists() -> Result<()> {
    let dir = tempfile::tempdir()?;
    saved_job_for_review(dir.path())?;
    let (mut app, ctx) = open(dir.path())?;
    let e = app.w.entries.get_mut("Nord").unwrap();
    e.status = "Merkliste".into();
    e.follow_up = "2000-02-31".into();
    app.save("Nord")?;
    for page in [Page::Results, Page::Applications] {
        app.open_page(page);
        let rows = shown(&mut app, &ctx);
        assert!(
            rows.iter().any(|s| s == "Wiedervorlage prüfen: 2000-02-31"),
            "{page:?}"
        );
        assert!(!rows.iter().any(|s| s == "Wiedervorlage: 2000-02-31"));
    }
    Ok(())
}

#[test]
fn a_selected_attachment_stays_visible_but_only_editable_text_counts_as_a_draft() -> Result<()> {
    let dir = tempfile::tempdir()?;
    saved_job_for_review(dir.path())?;
    let (mut app, _) = open(dir.path())?;
    let file = app.db.add_file(
        app.id,
        "Anlage.pdf",
        &documents::pdf("Zeugnis", "Beispiel")?,
    )?;
    app.w
        .entries
        .get_mut("Nord")
        .unwrap()
        .documents
        .push(file.id);
    app.w.profile.documents.push(file);
    app.save("Nord")?;
    app.save_all()?;
    drop(app);
    let (mut app, ctx) = open(dir.path())?;
    app.open_page(Page::Applications);
    let rows = shown(&mut app, &ctx);
    assert!(rows.iter().any(|s| s == "Bauzeichnerin"));
    assert!(rows.iter().any(|s| s == "Anlage ausgewählt"), "{rows:?}");
    assert!(!rows.iter().any(|s| s == "Entwurf"));
    press_at(&mut app, &ctx, TALL, "Bauzeichnerin");
    assert!(
        shown(&mut app, &ctx)
            .iter()
            .any(|s| s == "Bewerbung vorbereiten")
    );
    app.select(None);
    press_at(&mut app, &ctx, TALL, "Statusfilter");
    press_at(&mut app, &ctx, TALL, "Entwurf");
    assert!(ordered_titles(&mut app, &ctx).is_empty());
    app.select(Some("Nord".into()));
    shown(&mut app, &ctx);
    app.w.entries.get_mut("Nord").unwrap().letter = "Guten Tag".into();
    app.save("Nord")?;
    app.select(None);
    assert_eq!(ordered_titles(&mut app, &ctx), ["Bauzeichnerin"]);
    press_at(&mut app, &ctx, TALL, "Bauzeichnerin");
    assert!(
        shown(&mut app, &ctx)
            .iter()
            .any(|s| s == "Entwurf weiterbearbeiten")
    );
    assert_eq!(app.db.load(app.id)?.entries["Nord"].status, "Neu");
    Ok(())
}

#[test]
fn the_application_list_and_details_agree_on_whitespace_and_actual_posting_changes() -> Result<()> {
    let dir = tempfile::tempdir()?;
    saved_job_for_review(dir.path())?;
    let (mut app, ctx) = open(dir.path())?;
    let e = app.w.entries.get_mut("Nord").unwrap();
    e.job.description = "Im Büro arbeiten.".into();
    details::set_status(e, "Beworben");
    e.job.description = "Im  Büro\narbeiten. ".into();
    e.job.location = " Essen  ".into();
    e.job.title = "Bauzeichnerin ".into();
    app.save("Nord")?;
    app.open_page(Page::Applications);
    let changed = "Die Anzeige hat sich seit der Bewerbung geändert.";
    assert!(!shown(&mut app, &ctx).iter().any(|s| s == changed));
    press_at(&mut app, &ctx, TALL, "Bauzeichnerin");
    let details = shown(&mut app, &ctx).join("\n");
    assert!(details.contains("Anzeige bei der Bewerbung · unverändert"));
    assert!(!details.contains("Bei der Bewerbung\n") && !details.contains("Aktuelle Anzeige\n"));
    press_at(&mut app, &ctx, TALL, "← Zur Liste");
    app.w.entries.get_mut("Nord").unwrap().job.description = "Im Außendienst arbeiten.".into();
    app.save("Nord")?;
    assert!(shown(&mut app, &ctx).iter().any(|s| s == changed));
    press_at(&mut app, &ctx, TALL, "Bauzeichnerin");
    assert!(
        shown(&mut app, &ctx)
            .join("\n")
            .contains("Anzeige bei der Bewerbung · Anzeigentext geändert")
    );
    Ok(())
}

fn edit_place(app: &mut App, ctx: &egui::Context, place: &str) {
    app.open_page(Page::Search);
    press_at(app, ctx, TALL, "Ort oder Region");
    let select_all = Input::Key {
        key: Key::A,
        physical_key: None,
        modifiers: Modifiers::COMMAND,
        pressed: true,
        repeat: false,
    };
    output(app, ctx, TALL, vec![select_all, Input::Text(place.into())]);
    assert_eq!(app.w.profile.region, place);
}

#[test]
fn typing_a_place_scopes_new_and_old_hits_even_without_a_radius() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = shell::demo_app(dir.path())?;
    ctx.style_mut(|s| s.animation_time = 0.);
    let other = app
        .w
        .entries
        .iter()
        .find(|(_, e)| e.job.location == "Hamburg")
        .unwrap()
        .0
        .clone();
    app.decide(&other, "Merkliste")?;
    // Check just the place, independent of title and description.
    app.w.profile.query.clear();
    edit_place(&mut app, &ctx, "Berlin");
    press_at(&mut app, &ctx, TALL, "Offline-Demo starten");
    finish(&mut app)?;
    let saved = app.db.load(app.id)?;
    assert_eq!(saved.runs[0].keys.len(), 1);
    assert_eq!(saved.runs[1].keys.len(), 3);
    assert_eq!(saved.entries.len(), 3);
    assert!(saved.profile.require_region);
    assert_eq!(saved.profile.radius, 0);
    assert!(shown(&mut app, &ctx).contains(&"Rust Developer".into()));
    assert_eq!(app.row_count(), 1);
    press_at(&mut app, &ctx, TALL, "Alle Läufe");
    assert!(shown(&mut app, &ctx).contains(&"Ort: Berlin ×".into()));
    assert_eq!(app.row_count(), 1);
    app.open_page(Page::Applications);
    assert!(shown(&mut app, &ctx).contains(&"Data Analyst".into()));
    app.show_run(1, false);
    shown(&mut app, &ctx);
    assert_eq!(app.row_count(), 3);
    drop(app);
    let (mut app, ctx) = open(dir.path())?;
    assert!(shown(&mut app, &ctx).contains(&"Ort: Berlin ×".into()));
    assert_eq!(app.row_count(), 1);
    press_at(&mut app, &ctx, TALL, "Ort: Berlin ×");
    shown(&mut app, &ctx);
    assert_eq!(app.row_count(), 3);
    assert!(app.db.load(app.id)?.profile.require_region);
    press_at(&mut app, &ctx, TALL, "Ort der Suche anwenden");
    shown(&mut app, &ctx);
    assert_eq!(app.row_count(), 1);
    press_at(&mut app, &ctx, TALL, "Filter zurücksetzen");
    shown(&mut app, &ctx);
    assert_eq!(app.row_count(), 3);
    edit_place(&mut app, &ctx, "Hamburg");
    app.open_page(Page::Results);
    assert!(shown(&mut app, &ctx).contains(&"Data Analyst".into()));
    assert_eq!(app.row_count(), 1);
    assert_eq!(app.filter.run, None);
    Ok(())
}

#[test]
fn a_mandatory_radius_checks_remote_and_unlocated_jobs_after_a_restart() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut w = Workspace::default();
    w.profile.name = "Orte".into();
    for (i, place) in ["Leverkusen", "Berlin", "", "Köln, NRW", "Berlin oder Köln"]
        .iter()
        .enumerate()
    {
        let title = format!("Küche {i}");
        w.add(
            Job {
                id: title.clone(),
                title,
                location: (*place).into(),
                company: format!("Betrieb {i}"),
                remote: true,
                ..Default::default()
            },
            None,
        )
        .unwrap();
    }
    w.profile.require_region = true;
    w.profile.region = "Köln".into();
    w.profile.radius = 25;
    save(dir.path(), &w)?;
    let (mut app, ctx) = open(dir.path())?;
    let labels = shown(&mut app, &ctx);
    assert_eq!(app.row_count(), 3);
    for title in ["Küche 0", "Küche 3", "Küche 4"] {
        assert!(labels.contains(&title.to_owned()), "{title}");
    }
    press_at(&mut app, &ctx, TALL, "Umkreis: 25 km ×");
    shown(&mut app, &ctx);
    assert_eq!(app.row_count(), 5);
    Ok(())
}

#[test]
fn a_new_role_filters_saved_results_without_removing_applications_or_web_history() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = shell::demo_app(dir.path())?;
    let other = app
        .w
        .entries
        .iter()
        .find(|(_, e)| e.job.title == "Data Analyst")
        .unwrap()
        .0
        .clone();
    app.decide(&other, "Merkliste")?;
    let mut hit = demo()[0].clone();
    hit.title = "Rust".into();
    hit.company = "de.indeed.com".into();
    hit.url = "https://de.indeed.com/viewjob?jk=1".into();
    hit.id = hit.url.clone();
    hit.source = "SearXNG".into();
    let key = app.w.add(hit, None).unwrap();
    app.db.save_entry(app.id, &key, &app.w.entries[&key])?;
    app.w.profile.query.clear();
    app.open_page(Page::Search);
    press_at(&mut app, &ctx, TALL, "Rolle oder Stichwörter");
    output(&mut app, &ctx, TALL, vec![Input::Text("Rust".into())]);
    app.open_page(Page::Results);
    assert!(shown(&mut app, &ctx).contains(&"Rust Developer".into()));
    assert_eq!(app.row_count(), 1);
    assert_eq!(app.w.entries.len(), 4);
    drop(app);
    let (mut app, ctx) = open(dir.path())?;
    shown(&mut app, &ctx);
    assert_eq!(app.row_count(), 1);
    press_at(&mut app, &ctx, TALL, "Suche: Rust ×");
    shown(&mut app, &ctx);
    assert_eq!(app.row_count(), 4);
    assert_eq!(app.db.load(app.id)?.profile.query, "Rust");
    app.open_page(Page::Applications);
    assert!(shown(&mut app, &ctx).contains(&"Data Analyst".into()));
    app.show_run(0, false);
    shown(&mut app, &ctx);
    assert_eq!(app.row_count(), 3);
    Ok(())
}

#[test]
fn first_live_search_on_a_legacy_profile_refreshes_saved_results_even_without_hits() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut w = Workspace::default();
    let key = w
        .add(
            Job {
                title: "Koch".into(),
                company: "Küche".into(),
                location: "Berlin".into(),
                source: "Manuell".into(),
                ..Default::default()
            },
            None,
        )
        .unwrap();
    w.profile.name = "Altprofil".into();
    w.profile.query = "Rust".into();
    w.profile.region = "Berlin".into();
    // Exercise the real live button with a local source and exclude its one Rust job.
    w.profile.sources = vec![Source::new("Demo", "")];
    w.profile.exclude = "Nordlicht Beispiel GmbH".into();
    save(dir.path(), &w)?;
    let (mut app, ctx) = open(dir.path())?;
    assert!(!app.w.profile.targeted);
    assert!(shown(&mut app, &ctx).contains(&"Koch".into()));
    app.open_page(Page::Search);
    press_at(&mut app, &ctx, TALL, "Live suchen");
    finish(&mut app)?;
    assert!(app.w.runs[0].keys.is_empty());
    assert!(app.w.profile.targeted && app.w.profile.require_region);

    app.open_page(Page::Results);
    shown(&mut app, &ctx);
    assert_eq!(app.row_count(), 0);
    assert_eq!(app.filter.query, "Rust");
    assert!(app.db.load(app.id)?.entries.contains_key(&key));
    press_at(&mut app, &ctx, TALL, "Suche: Rust ×");
    assert!(shown(&mut app, &ctx).contains(&"Koch".into()));
    Ok(())
}
