//! Release-only, offline. Run this test by itself on the reference machine.
use super::*;
use chrono::{Days, Local, NaiveDate};
use egui::Shape;
use std::path::Path;

const COUNT: usize = 5_000;
const LIMIT: Duration = Duration::from_millis(100);

/// Five equal cohorts. One provides pay and contract only in the description,
/// one provides neither. Four cities, two boards and distinct job IDs.
fn posting(i: usize, today: NaiveDate) -> Job {
    let mut j = job(i);
    if i.is_multiple_of(2) {
        j.source = "Lever".into();
        j.id = format!("Lever:board{}:{i}", i % 40);
        j.url = format!("https://jobs.lever.co/board{}/{i}", i % 40);
    }
    j.work_mode = Some([Mode::Hybrid, Mode::Onsite, Mode::Remote, Mode::Onsite][i % 4]);
    let cohort = i % 5;
    let age = [31, 14, 9, 2, 1][cohort];
    let d = &mut j.details;
    let published = today - Days::new(age);
    d.published = published.to_string();
    // The saved Greenhouse postings have four-week deadlines. The oldest
    // 500 have expired. Lever postings in the latest run have no deadline.
    if j.source == "Greenhouse" {
        d.expires = (published + Days::new(28)).to_string();
    }
    d.contract = [
        "Vollzeit, unbefristet",
        "Vollzeit, befristet",
        "Teilzeit, unbefristet",
        "",
        "",
    ][cohort]
        .into();
    d.level = ["Senior", "Junior", "Leitung", "Senior", ""][cohort].into();
    d.language = ["de", "en", "en", "de", ""][cohort].into();
    d.salary = [
        "72.000 EUR pro Jahr",
        "36.000 EUR pro Jahr",
        "90.000 CHF pro Jahr",
        "",
        "",
    ][cohort]
        .into();
    if j.description.len() > 4900 {
        let end = j
            .description
            .match_indices('.')
            .map(|(i, _)| i + 1)
            .take_while(|&n| n <= 4900)
            .last()
            .unwrap();
        j.description.truncate(end);
    }
    match cohort {
        0 => j
            .description
            .push_str("\nDas Entwicklungsteam freut sich auf dich."),
        3 => j
            .description
            .push_str("\nTeilzeit, unbefristet.\nGehalt: 66.000 € pro Jahr."),
        _ => (),
    }
    assert!((3000..=5000).contains(&j.description.len()));
    j
}

fn populate(dir: &Path, today: NaiveDate) -> Result<()> {
    let mut db = Store::open(dir)?;
    let mut w = Workspace::default();
    w.profile.name = "Lasttest".into();
    w.profile.query = "Rust Developer".into();
    w.profile.region = "Berlin".into();
    w.profile.criteria.show_ignored = true;
    let mut run = Run::default();
    let mut bytes = 0;
    for i in 0..COUNT {
        let j = posting(i, today);
        bytes += j.description.len();
        let source = Source::new(&j.source, &format!("board{}", i % 40));
        let key = w.add(j, Some(source)).unwrap();
        let e = w.entries.get_mut(&key).unwrap();
        if i % 5 == 1 {
            e.status = "Merkliste".into();
        } else if i % 10 == 9 {
            e.status = "Ignoriert".into();
        }
        // Two further sets with unexpired deadlines, outside the latest run.
        if i % 10 == 1 {
            e.closed = true;
        } else if i % 20 == 7 {
            e.missing_since = (today - Days::new(1)).to_string();
        }
        if i.is_multiple_of(2) {
            run.keys.push(key.clone());
        }
        if i.is_multiple_of(10) {
            run.fresh.push(key);
        }
    }
    run.keys.sort();
    run.fresh.sort();
    // Every add used exactly this profile. As in a completed search, the saved
    // scores are current before the user reopens the results.
    w.profile.ranked = rules(&w.profile);
    let id = db.create(&w.profile)?;
    db.save_entries(id, &w, w.entries.keys())?;
    db.save_run(id, &w, &run)?;
    println!(
        "{COUNT} gespeicherte Stellen, Ø {} Byte Beschreibung",
        bytes / COUNT
    );
    Ok(())
}

struct Measurement {
    app: App,
    ctx: egui::Context,
    failures: Vec<String>,
}

impl Measurement {
    /// Time one frame, including profile writes and any ranking triggered by the
    /// filter. Read the actual displayed result count after stopping the clock.
    fn show(&mut self, label: &str, expected: usize, next: Filter) -> Result<()> {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, [1180., 800.].into())),
            ..Default::default()
        };
        let app = &mut self.app;
        let page = next.page + 1;
        let newest = next.criteria.newest;
        let alphabetical = next.criteria.alphabetical;
        let saves = app.db.workspace_revision().0;
        let start = Instant::now();
        app.apply_filter(next)?;
        let output = self.ctx.run(input, |ctx| app.render(ctx));
        let elapsed = start.elapsed();
        let saves = app.db.workspace_revision().0 - saves;
        assert!(app.error.is_empty(), "{}", app.error);
        let labels = output.shapes.iter().filter_map(|s| match &s.shape {
            Shape::Text(t) => Some(t.galley.text()),
            _ => None,
        });
        let actual = labels.clone().find_map(|s| {
            let mut words = s.split_whitespace();
            let count = words.next()?.parse::<usize>().ok()?;
            matches!(words.next()?, "Stellen" | "von").then_some(count)
        });
        let ms = elapsed.as_secs_f64() * 1000.;
        let result = format!(
            "{label} · {ms:.3} ms · {} von {expected} erwarteten Treffern",
            actual.map_or_else(|| "keine Anzeige".into(), |n| n.to_string())
        );
        println!("{result}");
        if elapsed > LIMIT || actual != Some(expected) {
            self.failures.push(result);
        }
        if saves > 1 {
            self.failures
                .push(format!("{label} · {saves}-mal gespeichert"));
        }
        if expected > 20 {
            let title = format!("Seite {page} von {}", expected.div_ceil(20));
            if !labels.clone().any(|s| s == title) {
                self.failures.push(format!("{label} · {title} fehlt"));
            }
        }
        if newest
            && !labels
                .clone()
                .any(|s| s.starts_with("Data Analyst (m/w/d)"))
        {
            self.failures
                .push(format!("{label} · neueste Anzeige fehlt"));
        }
        if let Some(order) = alphabetical {
            let (marker, first) = match order {
                Alphabetical::Title => ("(m/w/d) ", "Buchhalter (m/w/d) 1003"),
                Alphabetical::Company => (" GmbH  ·  ", "Firma 0 GmbH  ·  "),
            };
            let shown = labels.clone().find(|s| s.contains(marker));
            if shown.is_none_or(|s| !s.starts_with(first)) {
                self.failures
                    .push(format!("{label} · erwartet {first}, angezeigt {shown:?}"));
            }
        }
        Ok(())
    }

    fn filter(
        &mut self,
        label: &str,
        expected: usize,
        set: impl FnOnce(&mut Filter),
    ) -> Result<()> {
        let base = self.app.filter.clone();
        let mut next = base.clone();
        set(&mut next);
        self.show(label, expected, next)?;
        self.show(&format!("{label} zurücksetzen"), COUNT, base)
    }
}

#[test]
#[ignore = "Referenzmessung mit --release, allein und ohne weitere Builds starten"]
fn saved_results_5000() -> Result<()> {
    let today = Local::now().date_naive();
    let dir = tempfile::tempdir()?;
    populate(dir.path(), today)?;
    let mut app = App::new(Store::open(dir.path())?, false)?;
    assert_eq!(app.w.entries.len(), COUNT);
    // The limit includes the disk on the reference machine. The shared disks of
    // GitHub's runners sometimes stall for up to 400 ms, see lastpruefung.md.
    if std::env::var_os("GITHUB_ACTIONS").is_some() {
        app.db.skip_disk_waits()?;
    }
    app.open_page(Page::Results);
    let ctx = egui::Context::default();
    style(&ctx);
    let initial = Filter {
        criteria: app.w.profile.criteria.clone(),
        region: app.w.profile.region.clone(),
        ..Default::default()
    };
    let mut m = Measurement {
        app,
        ctx,
        failures: Vec::new(),
    };
    // No earlier render, duplicate grouping or warm-up pass.
    m.show("Erstes Bild", COUNT, initial)?;
    m.filter("Zweite Seite", COUNT, |f| f.page = 1)?;
    m.filter("Letzte Seite", COUNT, |f| f.page = 249)?;
    m.filter("Text am Ende der Anzeige", 1000, |f| {
        f.text = "Entwicklungsteam".into()
    })?;
    m.filter("Text und Ort mit Umlaut", 250, |f| {
        f.text = "Entwicklungsteam Koeln".into()
    })?;
    m.filter("Text ohne Treffer", 0, |f| {
        f.text = "Altersvorsorge xyz".into()
    })?;
    m.filter("Status", 1000, |f| f.stage = "Merkliste".into())?;
    m.filter("Ignorierte ausblenden", 4500, |f| {
        f.criteria.show_ignored = false
    })?;
    m.filter("Passung ab 70 %", 1000, |f| f.criteria.min_score = 70)?;
    m.filter("Remote oder hybrid", 2500, |f| f.criteria.remote = true)?;
    m.filter("Nur als remote eingestuft", 1250, |f| {
        f.criteria.remote_only = true
    })?;
    // 500 expired, 500 closed and 250 missing postings.
    m.filter("Nur aktive Stellen", 3750, |f| {
        f.criteria.active_only = true
    })?;
    m.filter("Neueste zuerst", COUNT, |f| f.criteria.newest = true)?;
    m.filter("Titel A–Z", COUNT, |f| {
        f.criteria.alphabetical = Some(Alphabetical::Title)
    })?;
    m.filter("Firma A–Z", COUNT, |f| {
        f.criteria.alphabetical = Some(Alphabetical::Company)
    })?;
    m.filter("Quelle", 2500, |f| f.criteria.source = "Lever".into())?;
    m.filter("Letzte 7 Tage", 2000, |f| f.criteria.days = 7)?;
    m.filter("Veröffentlicht seit", 3000, |f| {
        f.criteria.since = (today - Days::new(10)).format("%d.%m.%Y").to_string();
    })?;
    m.filter("Arbeitszeit", 3000, |f| {
        f.criteria.hours = "Teilzeit".into()
    })?;
    m.filter("Vertrag", 4000, |f| {
        f.criteria.contract = "Unbefristet".into()
    })?;
    m.filter("Sprache", 2000, |f| f.criteria.language = "Englisch".into())?;
    m.filter("Stufe", 3000, |f| f.criteria.level = "Senior".into())?;
    m.filter("Mit Gehaltsangabe", 4000, |f| f.criteria.with_salary = true)?;
    let base = m.app.filter.clone();
    let mut pay = base.clone();
    pay.criteria.min_salary = "60.000".into();
    m.show("Mindestgehalt EUR", 4000, pay.clone())?;
    pay.criteria.hide_missing = true;
    m.show("Fehlende Angaben ausblenden", 2000, pay.clone())?;
    pay.criteria.currency = "CHF".into();
    m.show("Mindestgehalt CHF", 1000, pay)?;
    m.show("Gehalt zurücksetzen", COUNT, base.clone())?;
    let mut run = base.clone();
    run.run = Some(0);
    m.show("Letzter Lauf", 2500, run.clone())?;
    run.fresh = true;
    m.show("Nur neu im Lauf", 500, run)?;
    m.show("Alle Läufe", COUNT, base)?;
    m.filter("Umkreis Berlin 25 km", 2500, |f| f.radius = 25)?;

    // Report every sample even if the first one was too slow.
    assert!(
        m.failures.is_empty(),
        "Über 100 ms oder falsche Trefferliste:\n{}",
        m.failures.join("\n")
    );
    Ok(())
}
