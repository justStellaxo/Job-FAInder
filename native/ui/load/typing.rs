//! Typing beside a very long CV. All persons, companies and texts are fictional.
use super::*;
use crate::ui::details::Section;
use egui::{Event as Input, Shape};

/// Stations with periods, duties, skills, limits, denials and wrapped lines.
fn long_cv(lines: usize) -> String {
    const DUTIES: &[&str] = &[
        "- Angebote erstellt und Rechnungen geprüft",
        "- Aufbau einer Plattform mit Rust und PostgreSQL für 200 Kunden",
        "- Betreuung der Kunden am Telefon und per E-Mail",
        "- Ich habe Tests mit Python automatisiert und Berichte in SQL geschrieben",
        "- Wartung der Anlagen in der Werkstatt, Einarbeitung neuer Kolleginnen und",
        "  Kollegen sowie Pflege der Dokumentation",
        "- Grundkenntnisse in Docker und Kubernetes",
        "- Schulung zu Excel besucht",
        "- Wareneingang in SAP gebucht",
    ];
    let mut out = vec!["Alex Beispiel".to_owned(), String::new()];
    for i in 0.. {
        let year = 1990 + i % 30;
        out.push(format!(
            "{year} – {} Fachkraft {i}, Beispiel {i} GmbH",
            year + 1
        ));
        out.extend((0..10).map(|n| DUTIES[(i + n) % DUTIES.len()].to_owned()));
        if i % 7 == 3 {
            out.push("Keine Erfahrung mit Kafka.".into());
        }
        out.push(String::new());
        if out.len() >= lines {
            break;
        }
    }
    out.truncate(lines);
    out.join("\n")
}

fn posting_with_cv(dir: &std::path::Path, lines: usize) -> Result<(App, egui::Context, String)> {
    let mut app = App::new(Store::open(dir)?, false)?;
    app.new_name = "Tippen".into();
    app.create()?;
    app.w.profile.cv = long_cv(lines);
    let key = app.w.add(job(2), None).unwrap();
    let e = app.w.entries.get_mut(&key).unwrap();
    e.draft.clone_from(&app.w.profile.cv);
    e.letter = "Sehr geehrte Damen und Herren,\n\nich nutze Rust und Kafka. Ich habe Angebote erstellt.\n\nViele Grüße".into();
    app.persist_profile()?;
    app.save(&key)?;
    app.open_page(Page::Results);
    app.select(Some(key.clone()));
    let ctx = egui::Context::default();
    style(&ctx);
    Ok((app, ctx, key))
}

/// Milliseconds from each typed letter to the finished picture, sorted.
fn keystrokes(app: &mut App, ctx: &egui::Context, section: Section, count: usize) -> Vec<f64> {
    let pass = |app: &mut App, events| {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, [1180., 800.].into())),
            events,
            ..Default::default()
        };
        let start = Instant::now();
        let _ = ctx.run(input, |ctx| app.render(ctx));
        assert!(app.error.is_empty(), "{}", app.error);
        start.elapsed().as_secs_f64() * 1000.
    };
    pass(app, vec![]);
    // Put the cursor into the editor as the shortcut to a section does.
    app.detail.request = Some(section);
    for _ in 0..3 {
        pass(app, vec![]);
    }
    let mut times: Vec<_> = (0..count)
        .map(|_| pass(app, vec![Input::Text("x".into())]))
        .collect();
    times.sort_by(f64::total_cmp);
    times
}

/// Each letter used to read the whole CV again several times. Compare with
/// that work on the same machine, so a slow or busy one cannot fail. Saving
/// each letter is not part of it: a Windows runner waited up to 290 ms for
/// the disk, which has nothing to do with reading the CV.
#[test]
fn typing_does_not_read_the_unchanged_cv_again() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, key) = posting_with_cv(dir.path(), 300)?;
    app.db.skip_disk_waits()?;
    for section in [Section::Draft, Section::Letter] {
        let before = app.w.entries[&key].clone();
        let times = keystrokes(&mut app, &ctx, section, 6);
        let e = &app.w.entries[&key];
        let typed = |now: &str, old: &str| now.len() - old.len();
        assert_eq!(
            typed(&e.draft, &before.draft) + typed(&e.letter, &before.letter),
            6
        );
        let p = &app.w.profile;
        let today = chrono::Local::now().date_naive();
        let complete = (0..3)
            .map(|_| {
                let start = Instant::now();
                documents::evidence(e, p, today);
                documents::questions(&e.job, &p.cv, &p.confirmed);
                start.elapsed().as_secs_f64() * 1000.
            })
            .fold(f64::MAX, f64::min);
        println!("Taste {:.1} ms, Prüfung {complete:.1} ms", times[0]);
        assert!(times[0] * 2. < complete, "{times:?} ms, {complete} ms");
    }
    Ok(())
}

/// Speed must never leave a source or a consent on the page that belongs to
/// an earlier CV or text.
#[test]
fn the_review_follows_every_change_of_the_cv_and_the_texts() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx, key) = posting_with_cv(dir.path(), 40)?;
    app.w.entries.get_mut(&key).unwrap().letter = "Ich nutze Rust.".into();
    let shown = |app: &mut App| {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, [1180., 9000.].into())),
            ..Default::default()
        };
        let out = ctx.run(input, |ctx| app.render(ctx));
        assert!(app.error.is_empty(), "{}", app.error);
        let texts = out.shapes.iter().filter_map(|s| match &s.shape {
            Shape::Text(t) => Some(t.galley.text().to_owned()),
            _ => None,
        });
        texts.collect::<Vec<_>>().join("\n")
    };
    let source = "Rust · Eigene Angabe im Lebenslauf „- Aufbau einer Plattform mit Rust";
    let with_rust = app.w.profile.cv.clone();
    let changes: [(&str, &str); 4] = [
        (
            &with_rust.replace("Rust", "Kreide"),
            "Rust · Kein Beleg gefunden",
        ),
        (&with_rust, source),
        (
            &with_rust.replace("Aufbau einer Plattform mit Rust", "Grundkenntnisse in Rust"),
            "Rust · Im Lebenslauf nur eingeschränkt angegeben",
        ),
        (&with_rust, source),
    ];
    let mut page = shown(&mut app);
    assert!(page.contains(source));
    for (cv, expected) in changes {
        // Consent is only possible without an open confirmation.
        let ready = page.contains(source);
        app.approved = ready;
        shown(&mut app);
        assert_eq!(app.approved, ready);
        app.w.profile.cv = cv.into();
        page = shown(&mut app);
        assert!(!app.approved, "consent for another CV");
        for note in [
            source,
            "Rust · Kein Beleg gefunden",
            "Rust · Im Lebenslauf nur eingeschränkt angegeben",
        ] {
            assert_eq!(page.contains(note), note == expected, "{note}\n{page}");
        }
    }
    app.approved = true;
    shown(&mut app);
    assert!(app.approved);
    app.w.entries.get_mut(&key).unwrap().letter = "Ich nutze Kafka.".into();
    page = shown(&mut app);
    assert!(!app.approved && !page.contains(source));
    assert!(page.contains("Kafka · "));
    Ok(())
}

#[cfg(not(debug_assertions))]
#[test]
#[ignore = "Referenzmessung mit --release, allein und ohne weitere Builds starten"]
fn typing_beside_a_long_cv() -> Result<()> {
    for lines in [300, 1_500] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx, _) = posting_with_cv(dir.path(), lines)?;
        for (name, section) in [
            ("Lebenslauf-Entwurf", Section::Draft),
            ("Anschreiben", Section::Letter),
        ] {
            let times = keystrokes(&mut app, &ctx, section, 15);
            let median = times[times.len() / 2];
            println!(
                "{lines} Zeilen · {name} · Median {median:.1} ms · höchstens {:.1} ms",
                times[times.len() - 1]
            );
            assert!(median < 100., "{times:?}");
        }
    }
    Ok(())
}
