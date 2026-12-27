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
        ui.label(design::bold(ui, "Sortierung", 16.));
        ui.radio_value(&mut c.newest, false, "Wiedervorlagen zuerst");
        ui.radio_value(&mut c.newest, true, "Neueste Bewerbung zuerst");
    } else {
        result_order(ui, c);
        ui.checkbox(&mut c.show_ignored, "Ignorierte zeigen");
    }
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
    let extra = narrow || applications;
    // Keep room for the first job on short screens, even with large text.
    let fold_score = extra && ui.ctx().screen_rect().height() < 740.;
    let mut count_area = None;
    let term = ui.horizontal_wrapped(|ui| {
        let label = ui.label(design::bold(ui, "Filtern nach", 16.)).id;
        let width = if narrow {
            (ui.available_size_before_wrap().x - 24.).max(125.)
        } else {
            (ui.max_rect().width() - if applications { 422. } else { 579. }).clamp(162., 320.)
        };
        let term = ui.add(
            egui::TextEdit::singleline(&mut f.text)
                .id_salt("filter-term")
                .margin(egui::Margin::symmetric(10, 6))
                .desired_width(width)
                .hint_text(RichText::new("Rolle, Firma oder Ort").color(design::MUTED)),
        )
        .labelled_by(label);
        if !extra {
            remote(ui, &mut f.criteria);
        }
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
        if !fold_score {
            minimum(ui, &mut f.criteria);
        }
        if !extra {
            if ui.max_rect().width() >= 745. && ui.available_size_before_wrap().x < 350. {
                ui.end_row();
            }
            order(ui, &mut f.criteria, false);
        }
        let details = "Quelle, Datum, Vertrag, Sprache, Stufe und Gehalt";
        let caption = if extra || ui.max_rect().width() < 890. {
            "Weitere Filter"
        } else {
            details
        };
        let more = ui.add(egui::Button::new(caption).selected(expanded)).on_hover_text(if extra {
            "Passung, Arbeitsmodell, Sortierung, Quelle, Datum, Vertrag, Sprache, Stufe und Gehalt"
        } else {details});
        if more.clicked() {
            expanded = !expanded;
        }
        // The count is only known after applying any edits made this frame.
        // Leave the rest of this line free, avoiding a third row when zoomed.
        if narrow && !expanded {
            let from = more.rect.right_top() + egui::vec2(ui.spacing().item_spacing.x, 0.);
            let to = egui::pos2(ui.max_rect().right(), more.rect.bottom());
            count_area = Some(egui::Rect::from_min_max(from, to));
        }
        ui.ctx()
            .accesskit_node_builder(more.id, |node| node.set_expanded(expanded));
        term
    }).inner;
    if applications && !narrow || narrow && expanded {
        ui.horizontal_wrapped(|ui| order(ui, &mut f.criteria, applications));
    }
    if extra && expanded {
        ui.horizontal_wrapped(|ui| {
            remote(ui, &mut f.criteria);
            if fold_score {
                minimum(ui, &mut f.criteria);
            }
        });
    }
    Toolbar {
        term,
        expanded,
        count_area,
    }
}
