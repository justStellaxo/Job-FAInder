//! Keep the search and status within reach, including at double text size.
use super::*;

fn remote(ui: &mut Ui, c: &mut Criteria) {
    if ui.checkbox(&mut c.remote, "Remote oder hybrid")
        .on_hover_text("Unbekannte Angaben bleiben sichtbar, bis du sie unter den weiteren Filtern ausblendest.")
        .changed() && c.remote {
        c.remote_only = false;
    }
}

fn minimum(ui: &mut Ui, c: &mut Criteria) {
    let label = SCORES
        .iter()
        .find(|(score, _)| *score == c.min_score)
        .map_or("Eigene Mindestpassung", |(_, label)| label);
    let combo = row_combo(ui, "min_score", label).show_ui(ui, |ui| {
        for &(score, label) in SCORES {
            ui.selectable_value(&mut c.min_score, score, label);
        }
        reveal_focus(ui);
    });
    describe_combo(&combo.response, "Mindestpassung", label);
}

fn order(ui: &mut Ui, c: &mut Criteria, applications: bool) {
    if applications {
        ui.label(RichText::new("Sortierung").small().color(design::MUTED));
        ui.radio_value(&mut c.newest, false, "Wiedervorlagen zuerst");
        ui.radio_value(&mut c.newest, true, "Neueste Bewerbung zuerst");
    } else {
        result_order(ui, c);
        ui.checkbox(&mut c.show_ignored, "Ignorierte zeigen");
    }
}

/// Primary view and work-mode controls inside the disclosed filter panel.
pub(super) fn options(ui: &mut Ui, c: &mut Criteria, applications: bool) {
    ui.horizontal_wrapped(|ui| {
        order(ui, c, applications);
        minimum(ui, c);
    });
    ui.horizontal_wrapped(|ui| {
        remote(ui, c);
        if ui
            .checkbox(&mut c.remote_only, "Nur als remote eingestuft")
            .changed()
            && c.remote_only
        {
            c.remote = false;
        }
        ui.checkbox(&mut c.active_only, "Nur aktive Stellen");
    });
    design::explanation(
        ui,
        "„Remote möglich“ kann einzelne Präsenztage einschließen. „Aktiv“ blendet abgelaufene, geschlossene und nicht mehr gefundene Stellen aus. Der Filter startet keinen neuen Abruf.",
    );
}

pub(super) struct Toolbar {
    pub term: egui::Response,
    pub expanded: bool,
    pub count_area: Option<egui::Rect>,
}

pub(super) fn filters(
    ui: &mut Ui,
    f: &mut Filter,
    applications: bool,
    narrow: bool,
    mut expanded: bool,
) -> Toolbar {
    let mut count_area = None;
    let term = ui
        .horizontal_wrapped(|ui| {
            if narrow {
                ui.spacing_mut().item_spacing.x = 7.;
            }
            let label = ui
                .label(RichText::new("Filtern nach").small().color(design::MUTED))
                .id;
            let width = if narrow {
                // The status fits beside the term at 200 %. The second row
                // then has space for both the number of jobs and their origin.
                (ui.max_rect().width() - 252.).max(120.)
            } else {
                // Reserve room for the label, status, disclosure and right-aligned count.
                (ui.max_rect().width() - 416.).clamp(160., 340.)
            };
            let term = ui
                .add(
                    egui::TextEdit::singleline(&mut f.text)
                        .id_salt("filter-term")
                        .margin(egui::Margin::symmetric(10, 6))
                        .desired_width(width)
                        .hint_text(RichText::new("Rolle, Firma, Ort").color(design::MUTED)),
                )
                .labelled_by(label);
            choice(
                ui,
                "Statusfilter",
                "Alle Status",
                &mut f.stage,
                applications
                    .then_some(applications::DRAFT)
                    .into_iter()
                    .chain(
                        STAGES
                            .iter()
                            .copied()
                            .filter(|name| !applications || !matches!(*name, "Neu" | "Ignoriert")),
                    ),
            );
            let more = design::toggle(ui, "Weitere Filter", &mut expanded).on_hover_text(
                "Passung, Arbeitsmodell, Sortierung, Quelle, Datum, Vertrag, Sprache, Stufe und Gehalt",
            );
            // The count is only known after applying any edits made this frame.
            // Leave the rest of this line free so short counts align with the toolbar.
            if !expanded {
                let from = more.rect.right_top() + egui::vec2(ui.spacing().item_spacing.x, 0.);
                let to = egui::pos2(ui.max_rect().right(), more.rect.bottom());
                if to.x > from.x {
                    count_area = Some(egui::Rect::from_min_max(from, to));
                }
            }
            term
        })
        .inner;
    if !expanded {
        let c = &f.criteria;
        let mut active = Vec::new();
        if applications && c.newest {
            active.push("Neueste Bewerbung zuerst");
        } else if !applications && (c.newest || c.alphabetical.is_some()) {
            active.push(order_label((c.newest, c.alphabetical)));
        }
        if !applications && c.show_ignored && f.origin.is_none() {
            active.push("Mit ignorierten Stellen");
        }
        if !active.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.;
                for (index, item) in active.iter().enumerate() {
                    if index > 0 {
                        design::hint(ui, "·");
                    }
                    design::hint(ui, *item);
                }
            });
        }
    }
    Toolbar {
        term,
        expanded,
        count_area,
    }
}
