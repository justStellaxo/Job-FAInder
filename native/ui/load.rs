//! cargo test --release --locked ui::load -- --ignored --nocapture
use super::*;
use egui::{Pos2, RawInput, Rect};
use std::time::Instant;

const SENTENCES: &[&str] = &[
    "Wir suchen für unser Team in der Region Verstärkung mit Überblick und Freude an der Arbeit.",
    "Du übernimmst die Prüfung, Pflege und Weiterentwicklung unserer bestehenden Anwendungen.",
    "Erfahrung mit PostgreSQL, Docker, Linux und Python ist von Vorteil, aber keine Voraussetzung.",
    "Wir bieten 30 Tage Urlaub, eine betriebliche Altersvorsorge und regelmäßige Weiterbildungen.",
    "Zu deinen Aufgaben gehören die Abstimmung mit Fachbereichen und die Betreuung unserer Kunden.",
    "Das Unternehmen beschäftigt über 400 Menschen an mehreren Standorten in Deutschland.",
    "You will collaborate with product managers, designers and engineers across several teams.",
    "Bitte sende uns deinen Lebenslauf und nenne deinen frühestmöglichen Eintrittstermin.",
];

fn job(i: usize) -> Job {
    let role = [
        "Rust Developer",
        "Pflegefachkraft",
        "Elektriker",
        "Buchhalter",
        "Data Analyst",
    ];
    let city = ["Berlin", "Hamburg", "München", "Köln"];
    let mut description = String::new();
    for n in 0.. {
        if description.len() > 3000 + i * 37 % 2000 {
            break;
        }
        description.push_str(SENTENCES[(i + n * (1 + i % 3)) % SENTENCES.len()]);
        description.push(' ');
    }
    if i.is_multiple_of(4) {
        description.push_str("Homeoffice möglich.");
    }
    Job {
        id: format!("Greenhouse:board{}:{i}", i % 40),
        source: "Greenhouse".into(),
        title: format!("{} (m/w/d) {i}", role[i % role.len()]),
        company: format!("Firma {} GmbH", i % 40),
        location: city[i % city.len()].into(),
        url: format!("https://job-boards.greenhouse.io/board{}/jobs/{i}", i % 40),
        description,
        details: Metadata {
            published: format!("2026-{:02}-{:02}", 1 + i % 12, 1 + i % 28),
            contract: "Vollzeit".into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

fn frames(app: &mut App, ctx: &egui::Context, n: u32) -> f64 {
    let start = Instant::now();
    for _ in 0..n {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, [1180., 800.].into())),
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| app.render(ctx));
        assert!(app.error.is_empty(), "{}", app.error);
    }
    start.elapsed().as_secs_f64() * 1000. / f64::from(n)
}

#[test]
#[ignore = "Lastmessung, mit --release ausführen"]
fn large_workspace() -> Result<()> {
    for count in [1_500, 10_000] {
        let dir = tempfile::tempdir()?;
        let mut app = App::new(Store::open(dir.path())?, false)?;
        app.new_name = "Last".into();
        app.create()?;
        app.w.profile.query = "Rust Developer".into();
        app.w.profile.region = "Berlin".into();
        app.w.profile.skills = "Python, Docker, Java, Pflege, C++".into();
        let jobs: Vec<_> = (0..count).map(job).collect();
        let bytes: usize = jobs.iter().map(|j| j.description.len()).sum();
        let source = Some(Source::new("Greenhouse", "board"));
        let start = Instant::now();
        for j in jobs.iter().cloned() {
            app.w.add(j, source.clone());
        }
        let insert = start.elapsed().as_millis();
        let start = Instant::now();
        for mut j in jobs {
            // Same posting under a changed address: only the id can match.
            j.url.push_str("/neu");
            app.w.add(j, source.clone());
        }
        let update = start.elapsed().as_millis();
        assert_eq!(app.w.entries.len(), count);
        app.w.profile.skills.push_str(", SQL");
        app.w.profile.radius = 25;
        let start = Instant::now();
        app.w.rerank();
        let rerank = start.elapsed().as_millis();
        let ctx = egui::Context::default();
        style(&ctx);
        app.page = Page::Results;
        frames(&mut app, &ctx, 2);
        app.w.runs.push(Run::default());
        let changed = frames(&mut app, &ctx, 1);
        let mut best = [f64::MAX; 4];
        for _ in 0..3 {
            app.filter.text = "altersvorsorge xyz".into();
            let typed = frames(&mut app, &ctx, 1);
            let typed_idle = frames(&mut app, &ctx, 10);
            app.filter.text.clear();
            let first = frames(&mut app, &ctx, 1);
            let idle = frames(&mut app, &ctx, 10);
            for (b, v) in best.iter_mut().zip([first, idle, typed, typed_idle]) {
                *b = b.min(v);
            }
        }
        println!(
            "{count} Stellen, Ø {} Byte: neu {insert} ms, erneut {update} ms, neu bewertet {rerank} ms, nach neuem Lauf {changed:.2} ms, Liste erstes Bild {:.2} ms, Folgebild {:.2} ms, Textfilter erstes Bild {:.2} ms, Folgebild {:.2} ms",
            bytes / count,
            best[0],
            best[1],
            best[2],
            best[3]
        );
    }
    Ok(())
}

/// Exercise the real SQLite paths in a disposable directory. No feed requests.
#[test]
#[ignore = "50,000 synthetic jobs, needs about 2 GB of free storage"]
fn large_backup_roundtrip() -> Result<()> {
    use crate::store::Candidate;
    const COUNT: usize = 50_000;
    let dir = tempfile::tempdir()?;
    let data = dir.path().join("test");
    let backup = dir.path().join("copy.sqlite3");
    let mut store = Store::open(&data)?;
    let profile = Profile {
        name: "Lasttest".into(),
        query: "Rust Developer".into(),
        ..Default::default()
    };
    let id = store.create(&profile)?;
    let start = Instant::now();
    // Keep at most one batch in memory before saving it.
    for batch in 0..COUNT / 500 {
        let mut w = Workspace {
            profile: profile.clone(),
            ..Default::default()
        };
        for i in batch * 500..(batch + 1) * 500 {
            let key = w
                .add(
                    job(i),
                    Some(Source::new("Greenhouse", &format!("board{}", i % 40))),
                )
                .unwrap();
            w.entries.get_mut(&key).unwrap().notes = format!("Notiz {i} · Köln");
        }
        store.save_entries(id, &w, w.entries.keys())?;
    }
    let save = start.elapsed();
    let start = Instant::now();
    store.backup(&backup)?;
    let size = backup.metadata()?.len();
    let copy = start.elapsed();
    let start = Instant::now();
    let checked = Candidate::open(&backup)?;
    assert_eq!(checked.profiles[0].jobs, COUNT);
    let verify = start.elapsed();
    // A lock taken after the backup must protect the right job after restoring.
    let locked = job(COUNT / 2);
    let key = locked.key();
    let mut entry = Entry {
        job: locked,
        ..Default::default()
    };
    store.reserve(id, &key, &mut entry, &key)?;
    let start = Instant::now();
    let undo = store.restore(&checked)?;
    let restore = start.elapsed();
    assert!(undo.is_file());
    drop(store);
    let start = Instant::now();
    let store = Store::open(&data)?;
    let w = store.load(id)?;
    let reopen = start.elapsed();
    assert_eq!(w.entries.len(), COUNT);
    assert!(store.locked(&key)?);
    for i in 0..COUNT {
        let original = job(i);
        let e = &w.entries[&original.key()];
        assert_eq!(e.job.id, original.id);
        assert_eq!(e.job.description, original.description);
        assert_eq!(e.notes, format!("Notiz {i} · Köln"));
        assert_eq!(
            e.status,
            if i == COUNT / 2 {
                "Versand prüfen"
            } else {
                "Neu"
            }
        );
    }
    println!(
        "{COUNT} Stellen, {size} Byte: erstellen und speichern {save:.2?}, sichern {copy:.2?}, prüfen {verify:.2?}, wiederherstellen inkl. Rücksicherung {restore:.2?}, neu öffnen {reopen:.2?}"
    );
    Ok(())
}

#[cfg(not(debug_assertions))]
mod saved;
mod typing;
