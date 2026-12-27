//! Put the work being considered above the fields used to track it.
use super::*;

pub(super) fn heading(ui: &mut Ui, e: &Entry) {
    let title = if !e.job.title.trim().is_empty() {
        &e.job.title
    } else if e.initiative {
        "Initiativbewerbung"
    } else {
        "Stelle ohne Titel"
    };
    design::title(ui, title);
    let place = if e.job.location.is_empty() {
        "Ort nicht angegeben"
    } else {
        &e.job.location
    };
    ui.label(design::bold(
        ui,
        format!(
            "{}  ·  {place}  ·  {}  ·  {}",
            e.employer_label(),
            e.job.mode().label(),
            e.job.source
        ),
        18.,
    ));
    if let Some(reference) = e.job.page_reference() {
        design::hint(ui, format!("Stellenkennung: {reference}"));
    }
    if e.initiative {
        ui.label("Initiativbewerbung ohne ausgeschriebene Stelle");
    }
    if !e.job.has_description() && web_url(&e.job.url).is_some() {
        ui.label("Kein Anzeigentext vorhanden. Bitte die Originalanzeige öffnen und prüfen.");
    } else if e.job.excerpt() {
        ui.label("Suchhinweis · Der Text ist nur ein Ausschnitt. Ausschreibung und Arbeitgeber direkt auf der Zielseite prüfen.");
    }
    attribution(ui, &e.job, e.board.as_ref());
}

fn preview(text: &str) -> Option<String> {
    let mut chars = text.chars();
    let first = chars.by_ref().take(240).collect::<String>();
    if chars.next().is_none() && first.lines().count() <= 3 {
        return None;
    }
    let short = first.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.len() == first.len() {
        return Some(short);
    }
    Some(format!("{}…", short.trim_end()))
}

pub(super) fn description(ui: &mut Ui, key: &str, e: &Entry, region: &mut Option<usize>) {
    if e.job.has_description() {
        ui.add_space(3.);
        if let Some(short) = preview(&e.job.description) {
            let disclosure = egui::CollapsingHeader::new(design::bold(
                ui,
                "Vollständige Stellenbeschreibung",
                18.,
            ))
            .id_salt(("description", key))
            .show(ui, |ui| ui.label(&e.job.description));
            if disclosure.body_returned.is_none() {
                ui.label(short);
            }
        } else {
            ui.label(design::bold(ui, "Stellenbeschreibung", 18.));
            ui.label(&e.job.description);
        }
    }
    if let Some(hint) = &e.original_hint {
        ui.collapsing("Ursprünglicher Suchhinweis", |ui| {
            ui.label(&hint.source);
            ui.label(hint.text());
            ui.small(hint.details.summary());
        });
    }
    let summary = e.job.overview();
    if !summary.is_empty() {
        design::hint(ui, summary);
    }
    let mut score = format!("Passung zum Profil: {} %", e.score);
    if !e.reasons.is_empty() {
        score.push_str("  ·  ");
        score.push_str(&e.reasons.join("  ·  "));
    }
    ui.label(RichText::new(score).color(ACCENT).size(16.));
    let known: Vec<_> = [
        ("Erfasst am", &e.first_seen),
        ("Zuletzt geladen", &e.last_seen),
        ("Fundort", &e.origin),
        ("Geprüft", &e.checked),
    ]
    .into_iter()
    .filter(|(_, s)| !s.is_empty())
    .map(|(k, v)| format!("{k}: {v}"))
    .collect();
    if !known.is_empty() {
        design::hint(ui, known.join("  ·  "));
    }
    pay::comparison(ui, region);
}
