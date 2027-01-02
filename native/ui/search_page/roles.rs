//! Edit one role at a time. The profile always holds the entire query, even
//! while the last term is still being typed. Saving, scheduling and retries
//! therefore never depend on focus, keyboard shortcuts or a later repaint.

use super::*;
use egui::text::{CCursor, CCursorRange};

#[derive(Default)]
pub(super) struct Editor {
    last: String,
    terms: Vec<String>,
    draft: String,
}

fn insert(terms: &mut Vec<String>, input: &str) {
    // Preserve punctuation (C, C# and C++ are different terms) and spelling.
    let mut keys: BTreeSet<_> = terms.iter().map(|s| s.to_lowercase()).collect();
    terms.extend(
        sources::terms(input)
            .filter(|s| keys.insert(s.to_lowercase()))
            .map(str::to_owned),
    );
}

/// Keep the icons inside the text margins. They are decorative and never
/// intercept clicks or alter the editor's keyboard and accessibility IDs.
fn search_input(ui: &mut Ui, edit: egui::TextEdit<'_>, place: bool) -> egui::Response {
    let tall = ui.clip_rect().height() >= 620.;
    let icon = ui.available_width() >= 274.;
    let margin = egui::Margin {
        left: if icon { 40 } else { 12 },
        ..egui::Margin::symmetric(12, if tall { 12 } else { 7 })
    };
    let v = ui.visuals_mut();
    for state in [
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
    ] {
        state.corner_radius = egui::CornerRadius::same(12);
    }
    let response = ui.add(edit.margin(margin).desired_width(f32::INFINITY));
    if icon {
        // TextEdit returns its inner text rectangle in egui 0.31.
        let c = (response.rect + margin).left_center() + egui::vec2(21., 0.);
        let ink = if response.has_focus() {
            ACCENT
        } else {
            design::MUTED
        };
        let pen = egui::Stroke::new(1.7_f32, ink);
        let painter = ui.painter();
        if place {
            let at = |x, y| c + egui::vec2(x, y);
            let curve = |side: f32| {
                egui::epaint::CubicBezierShape::from_points_stroke(
                    [
                        at(0., 9.),
                        at(4. * side, 4.),
                        at(13. * side, -8.),
                        at(0., -8.),
                    ],
                    false,
                    Color32::TRANSPARENT,
                    pen,
                )
            };
            painter.add(curve(1.));
            painter.add(curve(-1.));
            painter.circle_stroke(at(0., -2.), 2.2, pen);
        } else {
            painter.circle_stroke(c - egui::vec2(1.5, 1.5), 6.25, pen);
            painter.line_segment([c + egui::vec2(3., 3.), c + egui::vec2(8., 8.)], pen);
        }
    }
    response
}

fn location(ui: &mut Ui, region: &mut String) -> bool {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 4.;
        let label = ui
            .label(design::bold(
                ui,
                tr!("Location or region", "Ort oder Region"),
                16.,
            ))
            .id;
        let edit = egui::TextEdit::singleline(region)
            .id_salt(("field", "Ort oder Region"))
            .hint_text(
                RichText::new(tr!("City, region or postal code", "Stadt, Region oder PLZ"))
                    .color(design::MUTED),
            );
        search_input(ui, edit, true).labelled_by(label).changed()
    })
    .inner
}

fn edit(ui: &mut Ui, editor: &mut Editor, loaded: bool) -> egui::Response {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 4.;
        let label = ui
            .label(design::bold(
                ui,
                tr!("Role or keywords", "Rolle oder Stichwörter"),
                16.,
            ))
            .id;
        let id = ui.make_persistent_id("role-input");
        // TextEdit processes all events in order. Put the complete query in
        // the field before Ctrl+A so a same-frame paste or keystroke replaces
        // both the chips and any unfinished term.
        let select = !editor.terms.is_empty()
            && ui.memory(|m| m.has_focus(id))
            && pressed_once(ui.ctx(), Modifiers::COMMAND, Key::A);
        if select {
            editor.draft.clone_from(&editor.last);
            editor.terms.clear();
        }
        if loaded || select {
            egui::text_edit::TextEditState::default().store(ui.ctx(), id);
        }
        let input = egui::TextEdit::singleline(&mut editor.draft)
            .id(id)
            .hint_text(
                RichText::new(tr!(
                    "Press Enter to add a term",
                    "Begriff mit Enter hinzufügen"
                ))
                .color(design::MUTED),
            );
        let r = search_input(ui, input, false).labelled_by(label);
        ui.ctx().accesskit_node_builder(r.id, |node| {
            node.set_description(tr!(
                "Press Enter or comma to add. Press Backspace to edit the last term.",
                "Mit Enter oder Komma hinzufügen. Mit der Rücktaste den letzten Begriff bearbeiten."
            ));
        });
        r
    })
    .inner
}

fn cursor(r: &egui::Response, text: &str) {
    let end = CCursor::new(text.chars().count());
    let mut state = egui::text_edit::TextEditState::default();
    state.cursor.set_char_range(Some(CCursorRange::one(end)));
    state.store(&r.ctx, r.id);
    r.ctx.request_repaint();
}

fn chips(ui: &mut Ui, terms: &[String]) -> Option<usize> {
    if terms.is_empty() {
        return None;
    }
    let mut remove = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(7., 5.);
        ui.spacing_mut().button_padding = egui::vec2(11., 4.);
        ui.spacing_mut().interact_size.y = 28.;
        let fill = ui.visuals().faint_bg_color;
        let widgets = &mut ui.visuals_mut().widgets;
        widgets.inactive.weak_bg_fill = fill;
        widgets.inactive.bg_stroke = egui::Stroke::NONE;
        widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, ACCENT);
        for (index, word) in terms.iter().enumerate() {
            let mut chars = word.chars();
            let mut caption: String = chars.by_ref().take(38).collect();
            if chars.next().is_some() {
                caption.push('…');
            }
            let label = tr_format!("Remove {word}", "{word} entfernen");
            let r = ui.add(
                egui::Button::new(design::bold(ui, format!("{caption}  ×"), 16.).color(ACCENT))
                    .corner_radius(15.)
                    .wrap(),
            );
            ui.ctx()
                .accesskit_node_builder(r.id, |node| node.set_label(label.as_str()));
            let r = r
                .on_hover_text(&label)
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if r.clicked() || r.has_focus() && pressed_once(ui.ctx(), Modifiers::NONE, Key::Delete)
            {
                remove = Some(index);
            }
        }
    });
    remove
}

impl Editor {
    pub(super) fn fields(
        &mut self,
        ui: &mut Ui,
        query: &mut String,
        region: &mut String,
        radius: &mut u32,
    ) -> (bool, bool) {
        let loaded = self.last != *query;
        if loaded {
            self.last.clone_from(query);
            self.terms.clear();
            insert(&mut self.terms, query);
            self.draft.clear();
        }
        let empty = self.draft.is_empty();
        let columns = if ui.available_width() < 500. { 1 } else { 2 };
        let (r, place_changed) = ui.columns(columns, |cols| {
            let r = edit(&mut cols[0], self, loaded);
            (r, location(&mut cols[columns - 1], region))
        });
        let enter = r.lost_focus() && pressed_once(ui.ctx(), Modifiers::NONE, Key::Enter);
        let paste = r.changed()
            && ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Paste(_))));
        let mut edited = r.changed();
        let mut reset = false;
        if empty
            && self.draft.is_empty()
            && r.has_focus()
            && pressed_once(ui.ctx(), Modifiers::NONE, Key::Backspace)
        {
            if let Some(last) = self.terms.pop() {
                self.draft = last;
                reset = true;
            }
        } else if paste
            || enter
            || !r.has_focus() && !ui.input(|i| i.pointer.any_down() || i.pointer.any_released())
        {
            if !self.draft.is_empty() {
                insert(&mut self.terms, &self.draft.replace(['\r', '\t'], ","));
                self.draft.clear();
                edited = true;
                reset = true;
            }
        } else if edited
            // Ctrl+A puts every term back into the editor. Its old commas
            // must not move the cursor when correcting an earlier term.
            && ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Text(t) if t.contains([',', ';', '\n']))))
            && let Some(n) = self.draft.rfind([',', ';', '\n'])
            && sources::terms(&self.draft[..n]).next().is_some()
        {
            insert(&mut self.terms, &self.draft[..n]);
            self.draft = self.draft[n + 1..].trim_start().to_owned();
            reset = true;
        }
        // Handle focus loss only after the pointer is released. Adding a row
        // earlier could move "Live suchen" between mouse-down and mouse-up.
        if enter {
            r.request_focus();
        }
        // Below the two inputs, keep role tags on the left and distance
        // controls under the place. Long terms and ambiguous towns can wrap.
        // A distance change only affects the local filter, whereas changing
        // the place also changes what the scheduled sources will receive.
        let show_radius = *radius > 0 || !region.trim().is_empty();
        let (remove, radius_changed) = if !self.terms.is_empty() || show_radius {
            ui.add_space(2.);
            let columns = if ui.available_width() >= 750. && show_radius {
                2
            } else {
                1
            };
            ui.columns(columns, |cols| {
                let remove = chips(&mut cols[0], &self.terms);
                let changed = show_radius && filter::radius(&mut cols[columns - 1], region, radius);
                (remove, changed)
            })
        } else {
            (None, false)
        };
        if let Some(index) = remove {
            self.terms.remove(index);
            edited = true;
            reset = true;
            r.request_focus();
        }
        if reset {
            cursor(&r, &self.draft);
        }
        if edited {
            self.last = self.terms.join(", ");
            if !self.draft.is_empty() {
                if !self.last.is_empty() {
                    self.last.push_str(", ");
                }
                self.last.push_str(&self.draft);
            }
        }
        let changed = self.last != *query;
        if changed {
            query.clone_from(&self.last);
        }
        (changed || place_changed, radius_changed)
    }
}
