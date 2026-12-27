//! Shared typography, controls and navigation for the desktop application.

use super::{ACCENT, NAVY, Page};
use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Pos2, Rect, Response, RichText, Stroke,
    TextStyle, Ui, pos2, vec2,
};

pub(super) const RAIL: Color32 = Color32::from_rgb(246, 248, 249);
pub(super) const LINE: Color32 = Color32::from_rgb(222, 228, 231);
pub(super) const MUTED: Color32 = Color32::from_rgb(78, 96, 109);
const OUTLINE: Color32 = Color32::from_rgb(116, 132, 143);
const SELECTED: Color32 = Color32::from_rgb(223, 240, 235);
const HOVER: Color32 = Color32::from_rgb(234, 239, 241);
const PRIMARY_HOVER: Color32 = Color32::from_rgb(13, 88, 76);
const PRIMARY_ACTIVE: Color32 = Color32::from_rgb(10, 71, 61);
const BOLD: &str = "Carlito Bold";

pub fn style(ctx: &egui::Context) {
    // Use the same licensed faces as the application documents. Retain the
    // platform-independent fallback chain, including the arrows in review.
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "Carlito".into(),
        egui::FontData::from_static(include_bytes!("../documents/pdf/Carlito-Regular.ttf")).into(),
    );
    fonts.font_data.insert(
        BOLD.into(),
        egui::FontData::from_static(include_bytes!("../documents/pdf/Carlito-Bold.ttf")).into(),
    );
    let regular = fonts.families.entry(FontFamily::Proportional).or_default();
    regular.insert(0, "Carlito".into());
    regular.push("Hack".into());
    let mut bold = regular.clone();
    bold.insert(0, BOLD.into());
    let weight = FontFamily::Name(BOLD.into());
    fonts.families.insert(weight.clone(), bold);
    ctx.set_fonts(fonts);
    ctx.set_theme(egui::Theme::Light);
    let mut v = egui::Visuals::light();
    v.panel_fill = Color32::WHITE;
    v.window_fill = Color32::WHITE;
    v.extreme_bg_color = Color32::WHITE;
    v.faint_bg_color = RAIL;
    v.override_text_color = Some(NAVY);
    v.selection.bg_fill = Color32::from_rgb(191, 226, 218);
    v.selection.stroke = Stroke::new(1.5_f32, ACCENT);
    v.hyperlink_color = ACCENT;
    v.window_stroke = Stroke::new(1.0_f32, LINE);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, LINE);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, MUTED);
    v.widgets.noninteractive.corner_radius = CornerRadius::same(6);
    v.warn_fg_color = Color32::from_rgb(132, 80, 10);
    v.error_fg_color = Color32::from_rgb(167, 35, 37);
    for (state, fill, border) in [
        (&mut v.widgets.inactive, Color32::WHITE, OUTLINE),
        (&mut v.widgets.hovered, RAIL, MUTED),
        (&mut v.widgets.active, SELECTED, ACCENT),
        (&mut v.widgets.open, HOVER, ACCENT),
    ] {
        state.corner_radius = CornerRadius::same(5);
        state.expansion = 0.;
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.bg_stroke = Stroke::new(1.0_f32, border);
        state.fg_stroke = Stroke::new(1.6_f32, NAVY);
    }
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = vec2(12., 9.);
        s.spacing.button_padding = vec2(12., 6.);
        s.spacing.interact_size.y = 34.;
        s.spacing.icon_width = 16.;
        s.spacing.icon_spacing = 6.;
        s.spacing.window_margin = egui::Margin::same(14);
        s.spacing.menu_margin = egui::Margin::same(7);
        s.text_styles
            .insert(TextStyle::Heading, FontId::new(22., weight));
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(17.));
        s.text_styles
            .insert(TextStyle::Small, FontId::proportional(15.));
        s.text_styles
            .insert(TextStyle::Button, FontId::proportional(17.));
        s.text_styles
            .insert(TextStyle::Monospace, FontId::monospace(14.));
    });
}

pub(super) fn weight(ui: &Ui, size: f32) -> FontId {
    let mut font = TextStyle::Heading.resolve(ui.style());
    font.size = size;
    font
}

pub(super) fn bold(ui: &Ui, text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).font(weight(ui, size))
}

pub(super) fn title(ui: &mut Ui, text: &str) {
    ui.heading(bold(ui, text, 30.));
}

pub(super) fn hint(ui: &mut Ui, text: impl Into<String>) {
    ui.label(RichText::new(text).small().color(MUTED));
}

/// Keep long paragraphs readable without narrowing the form or its controls.
pub(super) fn paragraph(ui: &mut Ui, text: impl Into<RichText>) {
    let text: RichText = text.into();
    ui.scope(|ui| {
        ui.set_max_width(ui.available_width().min(750.));
        ui.add(egui::Label::new(text).wrap());
    });
}

pub(super) fn explanation(ui: &mut Ui, text: impl Into<String>) {
    paragraph(ui, RichText::new(text).small().color(MUTED));
}

/// Keep short links together in wrapped rows. A leading empty row would
/// otherwise give keyboard and screen-reader users a zero-width target.
fn link_caption(ui: &mut Ui, title: &str) -> RichText {
    if ui.layout().is_horizontal() && ui.layout().main_wrap() {
        let room = ui.available_size_before_wrap().x;
        if room < ui.max_rect().width() {
            let font = TextStyle::Button.resolve(ui.style());
            let text = ui.painter().layout_no_wrap(title.into(), font, ACCENT);
            if room < text.size().x.ceil() {
                ui.end_row();
            }
        }
    }
    RichText::new(title).color(ACCENT).underline()
}

pub(super) fn link(ui: &mut Ui, title: &str) -> Response {
    let caption = link_caption(ui, title);
    super::as_link(ui.link(caption))
}

pub(super) fn external(ui: &mut Ui, title: &str, url: impl ToString) -> Response {
    let caption = link_caption(ui, title);
    super::as_link(ui.hyperlink_to(caption, url))
}

pub(super) fn fields(ui: &mut Ui, a: (&str, &mut String), b: (&str, &mut String)) -> bool {
    // Keep the column scope at both widths. Editor IDs inherit it along with
    // the profile and posting, so a resize preserves focus and text undo.
    let columns = if ui.available_width() < 500. { 1 } else { 2 };
    ui.columns(columns, |cols| {
        let first = super::field(&mut cols[0], a.0, a.1);
        let second = super::field(&mut cols[columns - 1], b.0, b.1);
        first || second
    })
}

/// An action that reveals additional controls without navigating or fetching.
pub(super) fn toggle(ui: &mut Ui, label: &str, open: &mut bool) -> Response {
    let r = ui.add(egui::Button::new(label).selected(*open));
    if r.clicked() {
        *open = !*open;
    }
    r.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, ui.is_enabled(), *open, label)
    });
    ui.ctx()
        .accesskit_node_builder(r.id, |node| node.set_expanded(*open));
    r
}

pub(super) fn primary(ui: &mut Ui, label: &str) -> bool {
    primary_response(ui, label).clicked()
}

pub(super) fn primary_response(ui: &mut Ui, label: &str) -> Response {
    let caption = bold(ui, label, 17.).color(Color32::WHITE);
    // A fixed Button::fill would suppress egui's hover, press and focus states.
    // Keep the native button's layout in wrapped rows and restore its neighbours.
    let widgets = &mut ui.visuals_mut().widgets;
    let original = widgets.clone();
    widgets.inactive.weak_bg_fill = ACCENT;
    widgets.hovered.weak_bg_fill = PRIMARY_HOVER;
    widgets.active.weak_bg_fill = PRIMARY_ACTIVE;
    let button = ui.add(
        egui::Button::new(caption)
            .stroke(Stroke::NONE)
            .min_size(vec2(0., 38.)),
    );
    ui.visuals_mut().widgets = original;
    button.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub(super) fn brand(ui: &mut Ui) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.;
        let (r, _) = ui.allocate_exact_size(vec2(30., 30.), egui::Sense::hover());
        let p = ui.painter();
        let c = r.center() - vec2(1.5, 1.5);
        let pen = Stroke::new(2.4_f32, Color32::WHITE);
        p.rect_filled(r, 7., ACCENT);
        p.circle_stroke(c, 6.7, pen);
        p.line_segment([c + vec2(5., 5.), c + vec2(10., 10.)], pen);
        ui.label(bold(ui, "JobFINDER", 24.));
    });
}

/// Keep the icon out of the accessible name. Each row is a single button.
pub(super) fn page_button(ui: &mut Ui, page: Page, label: &str, active: bool) -> Response {
    let (r, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), 40.), egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, ui.is_enabled(), active, label)
    });
    if active {
        ui.ctx().accesskit_node_builder(response.id, |node| {
            node.set_aria_current(egui::accesskit::AriaCurrent::Page);
        });
    }
    let p = ui.painter();
    let pressed = response.is_pointer_button_down_on() || response.clicked();
    let highlight = response.hovered() || response.has_focus() || pressed;
    if active || highlight {
        let fill = if pressed {
            ui.visuals().selection.bg_fill
        } else if active {
            SELECTED
        } else {
            HOVER
        };
        p.rect_filled(r, 6., fill);
    }
    // Preserve the current-page marker even when another row has keyboard focus.
    // The shell paints the outer focus ring last, after any focus transfers.
    if highlight {
        let border = if response.has_focus() || pressed {
            ACCENT
        } else {
            MUTED
        };
        p.rect_stroke(
            r,
            6.,
            Stroke::new(1.0_f32, border),
            egui::StrokeKind::Inside,
        );
    }
    let ink = if active { ACCENT } else { NAVY };
    if active {
        let marker = Rect::from_min_size(r.left_center() + vec2(0., -10.), vec2(3., 20.));
        p.rect_filled(marker, 2., ACCENT);
    }
    icon(
        p,
        r.left_center() + vec2(22., 0.),
        page,
        if active { ink } else { MUTED },
    );
    let font = if active {
        weight(ui, 18.)
    } else {
        FontId::proportional(18.)
    };
    p.text(
        r.left_center() + vec2(43., -0.5),
        egui::Align2::LEFT_CENTER,
        label,
        font,
        ink,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn icon(p: &egui::Painter, c: Pos2, page: Page, color: Color32) {
    let pen = Stroke::new(1.6_f32, color);
    let line = |a, b| {
        p.line_segment([c + a, c + b], pen);
    };
    let frame = |x, y, w, h| {
        let r = Rect::from_min_size(pos2(c.x + x, c.y + y), vec2(w, h));
        p.rect_stroke(r, 2., pen, egui::StrokeKind::Middle);
    };
    match page {
        Page::Search => {
            p.circle_stroke(c - vec2(1.5, 1.5), 6.25, pen);
            line(vec2(3., 3.), vec2(8., 8.));
        }
        Page::Results => {
            for y in [-5.5, 0., 5.5] {
                p.circle_filled(c + vec2(-7., y), 1.2, color);
                line(vec2(-2.5, y), vec2(7.5, y));
            }
        }
        Page::Applications => {
            frame(-3., -7.5, 6., 3.);
            frame(-8., -4.5, 16., 11.5);
            line(vec2(-7., 0.5), vec2(7., 0.5));
            line(vec2(0., 0.5), vec2(0., 2.5));
        }
        Page::Report => {
            frame(-7., -7., 14., 14.);
            line(vec2(-3.5, 0.), vec2(-1., 2.5));
            line(vec2(-1., 2.5), vec2(4., -3.));
        }
        Page::Resume => {
            frame(-6.5, -8., 13., 16.);
            for (y, right) in [(-3.5, 0.), (0., 3.), (3.5, 3.)] {
                line(vec2(-3., y), vec2(right, y));
            }
        }
        Page::History => {
            p.circle_stroke(c, 7.5, pen);
            line(vec2(0., -4.), vec2(0., 0.));
            line(vec2(0., 0.), vec2(3.5, 2.));
        }
        Page::Settings => {
            for (x, y) in [(-3., -5.), (3., 0.), (-1., 5.)] {
                line(vec2(-8., y), vec2(x - 2., y));
                line(vec2(x + 2., y), vec2(8., y));
                p.circle_stroke(c + vec2(x, y), 1.8, Stroke::new(1.3_f32, color));
            }
        }
    }
}

#[cfg(test)]
mod tests;
