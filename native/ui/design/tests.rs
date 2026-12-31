//! Exercise the real widgets and the shell's final focus ring, including the
//! case where keyboard focus and the current page belong to different rows.
use super::super::{PAGES, focus_ring};
use super::*;
use egui::accesskit::{AriaCurrent, Node, Role, Toggled};
use egui::{Event, FullOutput, Shape};

fn context() -> egui::Context {
    let ctx = egui::Context::default();
    style(&ctx);
    ctx.enable_accesskit();
    ctx
}

fn frame(ctx: &egui::Context, current: Page, events: Vec<Event>) -> FullOutput {
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(210., 500.))),
        events,
        ..Default::default()
    };
    ctx.run(input, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.set_width(182.);
            let original = ui.visuals().widgets.clone();
            primary(ui, "Zur Suche");
            assert_eq!(ui.visuals().widgets, original);
            for &(page, label) in PAGES {
                page_button(ui, page, label, page == current);
            }
        });
        focus_ring(ctx);
    })
}

fn button<'a>(out: &'a FullOutput, label: &str) -> (&'a Node, Rect) {
    let tree = out.platform_output.accesskit_update.as_ref().unwrap();
    let (_, node) = tree
        .nodes
        .iter()
        .find(|(_, n)| n.label() == Some(label))
        .unwrap();
    assert_eq!(node.role(), Role::Button);
    let b = node.bounds().unwrap();
    (
        node,
        Rect::from_min_max(
            pos2(b.x0 as f32, b.y0 as f32),
            pos2(b.x1 as f32, b.y1 as f32),
        ),
    )
}

fn tab(ctx: &egui::Context, label: &str) -> FullOutput {
    let key = |pressed| Event::Key {
        key: egui::Key::Tab,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    frame(ctx, Page::Results, vec![key(true)]);
    let out = frame(ctx, Page::Results, vec![key(false)]);
    let tree = out.platform_output.accesskit_update.as_ref().unwrap();
    assert!(
        tree.nodes
            .iter()
            .any(|(id, n)| *id == tree.focus && n.label() == Some(label))
    );
    let (_, rect) = button(&out, label);
    assert!(out.shapes.iter().any(|s| matches!(&s.shape, Shape::Rect(r)
        if r.rect == rect.expand(2.) && r.stroke.color == NAVY && r.stroke.width >= 2.)));
    out
}

fn contrast(a: Color32, b: Color32) -> f32 {
    let luminance = |c: Color32| {
        let [r, g, b, _] = egui::Rgba::from(c).to_array();
        0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05
    };
    let (a, b) = (luminance(a), luminance(b));
    a.max(b) / a.min(b)
}

fn fill(out: &FullOutput, label: &str) -> Color32 {
    let (_, rect) = button(out, label);
    out.shapes
        .iter()
        .find_map(|s| match &s.shape {
            Shape::Rect(r) if r.rect == rect && r.fill.is_opaque() => Some(r.fill),
            _ => None,
        })
        .unwrap()
}

fn press(pos: Pos2) -> Event {
    Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    }
}

#[test]
fn primary_button_distinguishes_hover_press_and_keyboard_focus() {
    let ctx = context();
    let label = "Zur Suche";
    let rest = frame(&ctx, Page::Results, vec![]);
    let (_, rect) = button(&rest, label);
    assert_eq!(rect.height(), 38.);
    let pos = rect.center();
    let hover = frame(&ctx, Page::Results, vec![Event::PointerMoved(pos)]);
    let down = frame(&ctx, Page::Results, vec![press(pos)]);
    let focus = tab(&context(), label);
    assert_eq!(fill(&rest, label), ACCENT);
    assert_ne!(fill(&hover, label), ACCENT);
    assert_ne!(fill(&down, label), fill(&hover, label));
    assert_ne!(fill(&focus, label), ACCENT);
    for out in [&rest, &hover, &down, &focus] {
        assert_eq!(button(out, label).1, rect);
        assert!(out.shapes.iter().any(|s| matches!(&s.shape, Shape::Text(t)
            if t.galley.text() == label && t.galley.job.sections[0].format.color == Color32::WHITE)));
        assert!(contrast(Color32::WHITE, fill(out, label)) >= 4.5);
    }
}

#[test]
fn only_the_current_page_is_marked_even_when_tab_moves_elsewhere() {
    let ctx = context();
    tab(&ctx, "Zur Suche");
    let search = tab(&ctx, "Suche");
    let results = tab(&ctx, "Treffer");
    let next = frame(&ctx, Page::Settings, vec![]);
    for (out, current) in [
        (&search, Page::Results),
        (&results, Page::Results),
        (&next, Page::Settings),
    ] {
        for &(page, label) in PAGES {
            let (node, rect) = button(out, label);
            assert_eq!(
                node.aria_current(),
                (page == current).then_some(AriaCurrent::Page)
            );
            assert_eq!(
                node.toggled(),
                Some(if page == current {
                    Toggled::True
                } else {
                    Toggled::False
                })
            );
            assert_eq!(rect.height(), 40.);
            assert!(out.shapes.iter().any(|s| matches!(&s.shape, Shape::Text(t)
                if t.galley.text() == label && rect.contains_rect(t.visual_bounding_rect()))));
            if page == current {
                assert_eq!(fill(out, label), SELECTED);
            }
        }
    }
    assert_eq!(fill(&search, "Suche"), HOVER);
    let (_, row) = button(&results, "Treffer");
    assert!(
        results
            .shapes
            .iter()
            .any(|s| matches!(&s.shape, Shape::Rect(r)
        if r.rect == row && r.stroke.color == ACCENT && r.stroke.width >= 1.))
    );
}

#[test]
fn current_page_hover_and_press_keep_text_marker_and_outline_legible() {
    let ctx = context();
    let label = "Treffer";
    let rest = frame(&ctx, Page::Results, vec![]);
    let (_, row) = button(&rest, label);
    let pos = row.center();
    let hover = frame(&ctx, Page::Results, vec![Event::PointerMoved(pos)]);
    let down = frame(&ctx, Page::Results, vec![press(pos)]);
    assert_ne!(fill(&hover, label), fill(&down, label));
    for out in [&hover, &down] {
        let bg = fill(out, label);
        assert!(contrast(ACCENT, bg) >= 4.5);
        assert!(out.shapes.iter().any(|s| matches!(&s.shape, Shape::Rect(r)
            if r.rect == row && r.stroke.width >= 1. && contrast(r.stroke.color, bg) >= 3.)));
        assert!(out.shapes.iter().any(|s| matches!(&s.shape, Shape::Rect(r)
            if r.rect.left() == row.left() && r.rect.size() == vec2(3., 20.) && r.fill == ACCENT)));
    }
}

#[test]
fn status_labels_and_secondary_text_keep_contrast_on_both_surfaces() {
    for tone in [Tone::Neutral, Tone::Accent, Tone::Success, Tone::Warning] {
        let (paper, ink) = tone.colors();
        assert!(contrast(paper, ink) >= 4.5);
    }
    for paper in [Color32::WHITE, CANVAS] {
        for ink in [NAVY, MUTED, ACCENT, Tone::Warning.colors().1] {
            assert!(contrast(paper, ink) >= 4.5);
        }
        assert!(contrast(paper, OUTLINE) >= 3.);
    }
}

#[test]
fn checkboxes_have_flat_sides_and_disclosures_keep_their_shape_when_open() {
    let ctx = context();
    let mut icon = Rect::NOTHING;
    let mut switches = [Rect::NOTHING; 2];
    let out = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let check = ui.checkbox(&mut false, "Mehrfachauswahl");
            icon = ui.spacing().icon_rectangles(check.rect).1;
            switches[0] = toggle(ui, "Weitere Filter", &mut false).rect;
            switches[1] = toggle(ui, "Weitere Filter", &mut true).rect;
        });
    });
    let corners = |rect| {
        out.shapes
            .iter()
            .find_map(|s| match &s.shape {
                Shape::Rect(r) if r.rect == rect => Some(r.corner_radius),
                _ => None,
            })
            .expect("control was not drawn")
    };
    // At least a quarter of the edge remains straight to distinguish the
    // empty checkbox from the radio button beside it in the filters.
    assert!(f32::from(corners(icon).nw) * 2. <= icon.width() * 0.75);
    assert_eq!(corners(switches[0]), corners(switches[1]));
}
