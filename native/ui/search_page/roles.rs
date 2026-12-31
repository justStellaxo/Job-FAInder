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

fn edit(ui: &mut Ui, editor: &mut Editor, loaded: bool) -> egui::Response {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 4.;
        let label = ui.label(design::bold(ui, "Rolle oder Stichwörter", 16.)).id;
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
        let r = ui.add(
            egui::TextEdit::singleline(&mut editor.draft)
                .id(id)
                .hint_text(RichText::new("Begriff mit Enter hinzufügen").color(design::MUTED))
                .margin(egui::Margin::symmetric(10, 7))
                .desired_width(f32::INFINITY),
        ).labelled_by(label);
        ui.ctx().accesskit_node_builder(r.id, |node| {
            node.set_description("Mit Enter oder Komma hinzufügen. Mit der Rücktaste den letzten Begriff bearbeiten.");
        });
        r
    }).inner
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
        widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, design::LINE);
        widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, ACCENT);
        for (index, word) in terms.iter().enumerate() {
            let mut chars = word.chars();
            let mut caption: String = chars.by_ref().take(38).collect();
            if chars.next().is_some() {
                caption.push('…');
            }
            let label = format!("{word} entfernen");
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
            (r, field(&mut cols[columns - 1], "Ort oder Region", region))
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
        let columns = if ui.available_width() >= 750. && show_radius {
            2
        } else {
            1
        };
        let (remove, radius_changed) = ui.columns(columns, |cols| {
            let remove = chips(&mut cols[0], &self.terms);
            let changed = show_radius && filter::radius(&mut cols[columns - 1], region, radius);
            (remove, changed)
        });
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
