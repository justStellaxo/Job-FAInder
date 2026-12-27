use super::*;

fn hit(title: &str) -> Job {
    let url = "https://example.org/stelle";
    Job {
        source: "SearXNG".into(),
        id: format!("SearXNG::{url}"),
        url: url.into(),
        title: title.into(),
        company: "example.org".into(),
        description: "Suchauszug".into(),
        ..Default::default()
    }
}

fn add(w: &mut Workspace, job: Job) -> String {
    w.add(job, Some(Source::new("SearXNG", ""))).unwrap()
}

#[test]
fn an_intermediate_page_heading_does_not_transfer_an_application_on_url_reuse() -> anyhow::Result<()>
{
    for restart in [true, false] {
        let mut w = Workspace::default();
        let original = add(&mut w, hit("Koch"));
        let saved = w.entries.get_mut(&original).unwrap();
        saved.status = "Beworben".into();
        saved.notes = "Im März nachfragen".into();
        saved.draft = "Küche".into();
        saved.applied_job = Some(saved.job.clone());
        assert_eq!(add(&mut w, hit("Stellenangebote")), original);
        assert_eq!(w.entries[&original].job.title, "Koch");
        if restart {
            w = reopen(&w)?;
        }
        let second = add(&mut w, hit("Gärtner"));
        assert_ne!(original, second);
        assert_eq!(w.status_key(&second), second);
        assert_eq!(w.tracker(&second), second);
        assert!(w.entries[&second].draft.is_empty());
        assert_eq!(w.entries[&original].notes, "Im März nachfragen");
        assert_eq!(add(&mut w, hit("Koch")), original);
        assert_eq!(add(&mut w, hit("Gärtner")), second);
        assert_eq!(w.entries.len(), 2);
    }
    Ok(())
}

#[test]
fn a_sparse_search_hit_cannot_erase_the_evidence_of_a_different_city_or_employer() {
    for (field, old, new) in [("Ort", "Bonn", "Berlin"), ("Firma", "Süd", "Nord")] {
        let role = |value: &str| {
            let mut j = hit("Koch");
            if field == "Ort" {
                j.location = value.into();
            } else {
                j.company = value.into();
            }
            j
        };
        let mut w = Workspace::default();
        let first = add(&mut w, role(old));
        w.entries.get_mut(&first).unwrap().notes = "Gespräch".into();
        assert_eq!(add(&mut w, hit("Koch")), first);
        let second = add(&mut w, role(new));
        assert_ne!(first, second, "{field}");
        assert_eq!(w.tracker(&second), second);
        assert_eq!(w.entries[&first].notes, "Gespräch");
    }
}

#[test]
fn an_applied_generic_hint_does_not_claim_a_later_specific_job() {
    let mut w = Workspace::default();
    let generic = add(&mut w, hit("Stellenangebote"));
    w.entries.get_mut(&generic).unwrap().status = "Beworben".into();
    let specific = add(&mut w, hit("Verkauf"));
    assert_ne!(generic, specific);
    assert_eq!(w.status_key(&specific), specific);
    assert_eq!(w.entries[&specific].status, "Neu");
}

#[test]
fn a_manually_completed_secondary_web_hit_is_found_again_after_reopening() -> anyhow::Result<()> {
    let mut w = Workspace::default();
    let mut manual = hit("Koch");
    manual.source = "Manuell".into();
    manual.id = manual.key();
    let key = w.add(manual, None).unwrap();
    let hint = hit("Gärtner");
    let other = add(&mut w, hint.clone());
    assert_ne!(key, other);
    let mut completed = w.entries[&other].clone();
    completed.original_hint = Some(Box::new(hint.clone()));
    completed.job.id = completed.job.key();
    completed.job.source = "Manuell".into();
    completed.job.company = "Betrieb".into();
    completed.job.description = "Ganzer Text".into();
    completed.board = None;
    completed.status = "Merkliste".into();
    w.capture(other.clone(), completed);
    for restart in [false, true] {
        if restart {
            w = reopen(&w)?;
        }
        assert_eq!(add(&mut w, hint.clone()), other);
        assert_eq!(w.entries.len(), 2);
        assert_eq!(w.entries[&other].job.description, "Ganzer Text");
        assert_eq!(w.entries[&key].job.title, "Koch");
    }
    Ok(())
}
