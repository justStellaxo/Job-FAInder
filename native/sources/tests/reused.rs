use super::*;
use crate::{
    model::{Profile, Workspace},
    store::Store,
};

const URL: &str = "https://example.org/stelle";

/// No guid, identifier or other stable key is available in these feeds.
fn body(source: &str, titles: &[&str]) -> String {
    match source {
        "Teamtailor" | "We Work Remotely" => {
            let items = titles.iter().map(|title| {
                let description = if *title == "Koch" { "Küchendienst" } else { "" };
                format!("<item><title>{title}</title><link>{URL}</link><description>{description}</description></item>")
            }).collect::<String>();
            format!("<rss><channel><title>Beispiel</title>{items}</channel></rss>")
        }
        "SearXNG" => serde_json::json!({"results": titles.iter().map(|title|
            serde_json::json!({"title":title,"url":URL})).collect::<Vec<_>>()
        }).to_string(),
        "softgarden" => serde_json::json!({"@type":"DataFeed","dataFeedElement":
            titles.iter().map(|title| serde_json::json!({"item": {
                "@type":"JobPosting","title":title,"url":URL,"hiringOrganization":{"name":"Beispiel"}
            }})).collect::<Vec<_>>()
        }).to_string(),
        _ => unreachable!(),
    }
}

fn feed(source: &str) -> Source {
    Source::new(source, if BOARDS.contains(&source) { "acme" } else { "" })
}

#[test]
fn two_vacancies_on_one_feed_page_keep_both_jobs_but_not_the_repetition() -> Result<()> {
    for name in ["Teamtailor", "We Work Remotely", "SearXNG", "softgarden"] {
        let board = feed(name);
        let mut batch = Batch::default();
        listings::read(
            name,
            &board.board,
            &body(name, &["Koch", "Gärtner", "Koch (m/w/d)"]),
            &mut batch,
        )?;
        assert_eq!((batch.jobs.len(), batch.repeated), (2, 1), "{name}");
        assert_eq!(batch.jobs[0].title, "Koch");
        assert_eq!(batch.jobs[1].title, "Gärtner");
        assert!(batch.jobs.iter().all(|job| job.url == URL));
    }
    Ok(())
}

#[test]
fn a_link_used_as_a_feed_identifier_cannot_move_a_draft_or_carry_over_text() -> Result<()> {
    for name in ["Teamtailor", "We Work Remotely", "SearXNG", "softgarden"] {
        let board = feed(name);
        let mut w = Workspace::default();
        let add = |w: &mut Workspace, job| w.add(job, Some(board.clone())).unwrap();
        let first = one(name, &body(name, &["Koch"]));
        // Feed readers use "latest" even though the saved Source has no board.
        let scope = if FEEDS.contains(&name) {
            "latest"
        } else {
            &board.board
        };
        assert_eq!(first.id, format!("{name}:{scope}:{URL}"));
        let a = add(&mut w, first);
        let saved = w.entries.get_mut(&a).unwrap();
        saved.draft = "Küchenleitung".into();
        saved.status = "In Arbeit".into();
        let b = add(&mut w, one(name, &body(name, &["Gärtner"])));
        assert_ne!(a, b, "{name}");
        assert_eq!(w.entries[&a].draft, "Küchenleitung");
        assert!(w.entries[&b].draft.is_empty());
        assert_eq!(w.entries[&b].status, "Neu");
        assert!(!w.entries[&b].job.details.retained_description);
        assert_ne!(w.entries[&b].job.description, "Küchendienst");
        assert_eq!(w.tracker(&b), b);
        assert_eq!(w.status_key(&b), b);
        let dir = tempfile::tempdir()?;
        let mut db = Store::open(dir.path())?;
        let id = db.create(&Profile {
            name: "Test".into(),
            ..Default::default()
        })?;
        db.save_entries(id, &w, w.entries.keys())?;
        drop(db);
        let mut w = Store::open(dir.path())?.load(id)?;
        for (role, key) in [
            ("Gärtner", &b),
            ("Koch (m/w/d)", &a),
            ("Gärtner", &b),
            ("Koch", &a),
        ] {
            let job = one(name, &body(name, &[role]));
            assert_eq!(add(&mut w, job), *key, "{role} in {name}");
        }
        assert_eq!(w.entries.len(), 2);
        assert!(w.changes.fresh.is_empty());
        assert_eq!(w.entries[&a].draft, "Küchenleitung");
    }
    Ok(())
}

#[test]
fn a_replacement_in_a_complete_feed_is_no_proof_the_old_job_is_still_open() -> Result<()> {
    let board = feed("Teamtailor");
    let mut w = Workspace::default();
    let job = |role| one(&board.name, &body(&board.name, &[role]));
    let old = w.add(job("Koch"), Some(board.clone())).unwrap();
    let mut batch = Batch::default();
    listings::read(
        &board.name,
        &board.board,
        &body(&board.name, &["Gärtner"]),
        &mut batch,
    )?;
    assert!(batch.complete());
    w.compare_part(&board, |id| batch.listing(&board, id), None, 100);
    assert!(!w.entries[&old].missing_since.is_empty());
    let mut batch = Batch::default();
    listings::read(
        &board.name,
        &board.board,
        &body(&board.name, &["Koch (m/w/d)"]),
        &mut batch,
    )?;
    w.compare_part(&board, |id| batch.listing(&board, id), None, 100);
    assert!(w.entries[&old].missing_since.is_empty());
    Ok(())
}
