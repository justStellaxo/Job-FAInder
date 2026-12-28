//! Put the work being considered above the fields used to track it.
use super::*;

pub(super) fn heading(ui: &mut Ui, e: &Entry, original: &Job, board: Option<&Source>) {
    // The title clicked in Applications can differ from today's listing,
    // including when the original application belongs to a related source.
    let original_employer = original.employer_name(board);
    if changed_text(&original.title, &e.job.title)
        || changed_text(
            original_employer.unwrap_or_default(),
            e.employer().unwrap_or_default(),
        )
        || changed_text(&original.location, &e.job.location)
    {
        let role = if original.title.trim().is_empty() {
            "Stelle ohne Titel"
        } else {
            original.title.as_str()
        };
        let employer = original_employer.unwrap_or("Arbeitgeber nicht angegeben");
        let place = if original.location.trim().is_empty() {
            "Ort nicht angegeben"
        } else {
            original.location.as_str()
        };
        design::hint(ui, "Bei der Bewerbung");
        ui.label(design::bold(
            ui,
            format!("{role} · {employer} · {place}"),
            20.,
        ));
        ui.add_space(5.);
        design::hint(ui, "Aktuelle Anzeige");
    }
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
    if let Some(day) = parse_date(&e.job.details.expires) {
        let today = Local::now().date_naive();
        let date = day.format("%d.%m.%Y");
        let text = if day < today {
            format!("Bewerbungsfrist abgelaufen · {date}")
        } else if e.closed || !e.missing_since.is_empty() {
            format!("Ursprüngliche Bewerbungsfrist {date}")
        } else if day == today {
            format!("Bewerbungsfrist heute · {date}")
        } else {
            format!("Bewerbungsfrist {date}")
        };
        let color = if day <= today {
            ui.visuals().warn_fg_color
        } else {
            NAVY
        };
        ui.label(design::bold(ui, text, 16.).color(color));
    }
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
    if e.job.mail_notice() {
        ui.small(&e.job.description);
    } else if e.job.has_description() {
        ui.add_space(3.);
        if let Some(short) = preview(&e.job.description) {
            let disclosure = egui::CollapsingHeader::new(design::bold(
                ui,
                "Vollständige Stellenbeschreibung",
                18.,
            ))
            .id_salt(("description", key))
            .show(ui, |ui| design::paragraph(ui, &e.job.description));
            if disclosure.body_returned.is_none() {
                design::paragraph(ui, short);
            }
        } else {
            ui.label(design::bold(ui, "Stellenbeschreibung", 18.));
            design::paragraph(ui, &e.job.description);
        }
    }
    if let Some(hint) = &e.original_hint {
        ui.collapsing("Ursprünglicher Suchhinweis", |ui| {
            ui.label(&hint.source);
            design::paragraph(ui, hint.text());
            if hint.mail_notice() {
                ui.small(&hint.description);
            }
            design::explanation(ui, hint.details.summary());
        });
    }
    let summary = e.job.below_heading(&e.read_facts());
    if !summary.is_empty() {
        design::explanation(ui, summary);
    }
    let mut score = format!("Passung zum Profil: {} %", e.score);
    if !e.reasons.is_empty() {
        score.push_str("  ·  ");
        score.push_str(&e.reasons.join("  ·  "));
    }
    design::paragraph(ui, RichText::new(score).color(ACCENT).size(16.));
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
        design::explanation(ui, known.join("  ·  "));
    }
    pay::comparison(ui, region);
}
