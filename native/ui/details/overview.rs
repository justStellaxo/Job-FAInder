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
        design::section(ui, format!("{role} · {employer} · {place}"));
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
    ui.horizontal_wrapped(|ui| {
        ui.label(design::bold(
            ui,
            format!("{}  ·  {place}", e.employer_label()),
            18.,
        ));
        design::hint(ui, format!("{}  ·  {}", e.job.mode().label(), e.job.source));
    });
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
        let tone = if day <= today {
            design::Tone::Warning
        } else {
            design::Tone::Neutral
        };
        design::badge(ui, text, tone);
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
            design::section(ui, "Stellenbeschreibung");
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
    ui.horizontal_wrapped(|ui| {
        design::badge(
            ui,
            format!("Passung zum Profil: {} %", e.score),
            design::Tone::Accent,
        );
        if !e.reasons.is_empty() {
            let title = "Wie wird die Passung berechnet?";
            // A collapsing header takes its full width even in a wrapping
            // layout. Move it below the score when space is tight.
            let size = ui
                .painter()
                .layout_no_wrap(
                    title.into(),
                    egui::TextStyle::Button.resolve(ui.style()),
                    NAVY,
                )
                .size();
            if ui.available_size_before_wrap().x
                < size.x.ceil() + ui.spacing().indent + ui.spacing().button_padding.x
            {
                ui.end_row();
            }
            let explanation = egui::CollapsingHeader::new(title)
                .id_salt(("score", key))
                .show(ui, |ui| {
                    for reason in &e.reasons {
                        design::paragraph(ui, reason);
                    }
                });
            ui.ctx()
                .accesskit_node_builder(explanation.header_response.id, |node| {
                    node.set_expanded(explanation.body_returned.is_some());
                });
        }
    });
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
