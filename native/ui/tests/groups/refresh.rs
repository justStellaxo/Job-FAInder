//! A results page or a former job link can be used for a different vacancy.
use super::*;

const URL: &str = "https://example.org/stelle";

fn search(app: &mut App, listing: Job, board: &str) -> Result<()> {
    let source = Source::new(&listing.source, board);
    let tx = background::running(app, vec![source.clone()]);
    tx.send(Event::Batch(
        source,
        Ok(Box::new(vec![listing].into())),
        Duration::ZERO,
    ))
    .unwrap();
    tx.send(Event::Finished(false)).unwrap();
    finish(app)
}

fn applied(app: &mut App, key: &str) -> Result<()> {
    app.decide(key, "Beworben")?;
    let old = app.w.entries.get_mut(key).unwrap();
    old.notes = "Im März nachfragen".into();
    old.draft = "Meine Bewerbung als Koch".into();
    app.save(key)
}

fn alert(app: &mut App) -> Result<()> {
    let hint = crate::mail::Lead {
        title: "Koch".into(),
        url: URL.into(),
        sender: "example.org".into(),
        date: String::new(),
    }
    .job();
    let (key, entry) = details::capture::outside(
        &app.w.profile,
        |_| false,
        Entry {
            job: hint,
            status: "Neu".into(),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(key, URL);
    app.w.capture(key.clone(), entry);
    applied(app, &key)
}

fn garden(source: &str) -> Job {
    Job {
        title: "Gärtner".into(),
        url: URL.into(),
        description: "Pflege des Gartens".into(),
        ..job(source)
    }
}

fn verify(w: &Workspace, old: &str) -> String {
    let saved = &w.entries[old];
    assert_eq!(saved.job.title, "Koch");
    assert_eq!(saved.notes, "Im März nachfragen");
    assert_eq!(saved.draft, "Meine Bewerbung als Koch");
    assert_eq!(saved.status, "Beworben");
    assert_eq!(saved.applied_job.as_ref().unwrap().title, "Koch");
    assert_eq!(w.entries.len(), 2);
    let run = &w.runs[0];
    assert_eq!(run.keys.len(), 1);
    let new = &run.keys[0];
    assert_ne!(new, old);
    assert_eq!(run.fresh, run.keys);
    assert_eq!(w.tracker(new), *new);
    assert_eq!(w.status_key(new), *new);
    let job = &w.entries[new];
    assert_eq!(job.job.title, "Gärtner");
    assert_eq!(job.status, "Neu");
    assert!(job.draft.is_empty() && job.notes.is_empty() && job.applied_job.is_none());
    new.clone()
}

#[test]
fn a_new_board_listing_cannot_take_over_an_applied_alert() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, _) = app(dir.path())?;
    alert(&mut app)?;
    let listing = garden("Lever");
    search(&mut app, listing.clone(), "test")?;
    let new = verify(&app.db.load(app.id)?, URL);
    drop(app);
    let mut app = App::new(Store::open(dir.path())?, false)?;
    search(&mut app, listing, "test")?;
    assert_eq!(app.w.entries.len(), 2);
    assert_eq!(app.w.runs[0].keys, [new]);
    assert!(app.w.runs[0].fresh.is_empty());
    assert_eq!(app.w.entries[URL].job.source, "Jobalarm");
    Ok(())
}

#[test]
fn an_excluded_board_listing_cannot_change_an_applied_alert() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, _) = app(dir.path())?;
    alert(&mut app)?;
    app.w.profile.exclude = "Beispielküche".into();
    search(&mut app, garden("Lever"), "test")?;
    let w = app.db.load(app.id)?;
    assert!(w.runs[0].keys.is_empty() && w.runs[0].fresh.is_empty());
    assert_eq!(w.entries.len(), 1);
    assert_eq!(w.entries[URL].job.source, "Jobalarm");
    assert_eq!(w.entries[URL].job.title, "Koch");
    assert!(w.entries[URL].board.is_none());
    Ok(())
}

#[test]
fn a_new_web_hit_at_a_manual_link_is_a_result_of_its_own() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, _) = app(dir.path())?;
    app.capture(
        Job {
            url: URL.into(),
            ..job("Manuell")
        },
        "",
        false,
    )?;
    applied(&mut app, URL)?;
    let hit = Job {
        id: format!("SearXNG::{URL}"),
        company: "example.org".into(),
        location: String::new(),
        ..garden("SearXNG")
    };
    search(&mut app, hit, "")?;
    verify(&app.db.load(app.id)?, URL);
    Ok(())
}

#[test]
fn different_feed_listings_with_no_employer_do_not_share_notes_or_decisions() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, _) = app(dir.path())?;
    for (id, title) in [("a", "Koch"), ("b", "Gärtner")] {
        let listing = Job {
            id: format!("Nomado24:latest:{id}"),
            source: "Nomado24".into(),
            title: title.into(),
            company: "latest".into(),
            url: URL.into(),
            ..Default::default()
        };
        search(&mut app, listing, "")?;
        if id == "a" {
            applied(&mut app, URL)?;
        }
    }
    verify(&app.db.load(app.id)?, URL);
    Ok(())
}

#[test]
fn a_single_posting_check_cannot_copy_the_deadline_of_a_replacement() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, _) = app(dir.path())?;
    let mut first = job("Teamtailor");
    first.id = format!("Teamtailor:test:{URL}");
    first.url = URL.into();
    first.details.expires = "2099-03-01".into();
    let mut next = first.clone();
    next.title = "Gärtner".into();
    next.details.expires = "2099-04-15".into();
    search(&mut app, first, "test")?;
    app.select(Some(URL.into()));
    app.detail.sample_board = Some(Ok(vec![next].into()));
    app.ask_listing(URL, |_, _| {})?;
    finish(&mut app)?;
    let w = app.db.load(app.id)?;
    let old = &w.entries[URL];
    assert_eq!(old.job.details.expires, "2099-03-01");
    assert!(!old.missing_since.is_empty());
    assert!(old.checked.contains("nicht mehr in der Stellenliste"));
    Ok(())
}
