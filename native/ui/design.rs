//! Shared typography, controls and navigation for the desktop application.

use super::{ACCENT, NAVY, Page};
use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Pos2, Rect, Response, RichText, Stroke,
    TextStyle, Ui, pos2, vec2,
};

pub(super) const CANVAS: Color32 = Color32::WHITE;
pub(super) const RAIL: Color32 = Color32::from_rgb(248, 248, 250);
pub(super) const LINE: Color32 = Color32::from_rgb(229, 229, 234);
pub(super) const MUTED: Color32 = Color32::from_rgb(99, 99, 108);
const OUTLINE: Color32 = Color32::from_rgb(139, 140, 148);
const SELECTED: Color32 = Color32::from_rgb(229, 241, 255);
const HOVER: Color32 = Color32::from_rgb(238, 239, 242);
const PRIMARY_HOVER: Color32 = Color32::from_rgb(0, 83, 171);
const PRIMARY_ACTIVE: Color32 = Color32::from_rgb(0, 65, 138);
// egui uses the same corner radius for buttons and 16-point checkboxes.
// Leave a straight edge on checkboxes so they differ from radio buttons.
const CONTROL_RADIUS: CornerRadius = CornerRadius::same(6);
const BOLD: &str = "Carlito Bold";

#[derive(Clone, Copy)]
pub(super) enum Tone {
    Neutral,
    Accent,
    Success,
    Warning,
}

impl Tone {
    /// Background and ink travel together so a status stays legible on
    /// either the page or a white surface. Always include a text label.
    pub(super) fn colors(self) -> (Color32, Color32) {
        match self {
            Self::Neutral => (HOVER, MUTED),
            Self::Accent => (SELECTED, ACCENT),
            Self::Success => (
                Color32::from_rgb(221, 246, 237),
                Color32::from_rgb(12, 104, 79),
            ),
            Self::Warning => (
                Color32::from_rgb(255, 241, 211),
                Color32::from_rgb(135, 73, 5),
            ),
        }
    }
}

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
    v.panel_fill = CANVAS;
    v.window_fill = Color32::WHITE;
    v.extreme_bg_color = Color32::WHITE;
    v.faint_bg_color = RAIL;
    v.override_text_color = Some(NAVY);
    v.selection.bg_fill = Color32::from_rgb(210, 231, 254);
    v.selection.stroke = Stroke::new(1.5_f32, ACCENT);
    v.hyperlink_color = ACCENT;
    v.window_stroke = Stroke::new(1.0_f32, LINE);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, LINE);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, MUTED);
    v.widgets.noninteractive.corner_radius = CornerRadius::same(10);
    v.window_corner_radius = CornerRadius::same(16);
    v.menu_corner_radius = CornerRadius::same(9);
    v.warn_fg_color = Tone::Warning.colors().1;
    v.error_fg_color = Color32::from_rgb(171, 45, 59);
    for (state, fill, border) in [
        (&mut v.widgets.inactive, Color32::WHITE, OUTLINE),
        (&mut v.widgets.hovered, HOVER, ACCENT),
        (&mut v.widgets.active, SELECTED, ACCENT),
        (&mut v.widgets.open, HOVER, ACCENT),
    ] {
        state.corner_radius = CONTROL_RADIUS;
        state.expansion = 0.;
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.bg_stroke = Stroke::new(1.0_f32, border);
        state.fg_stroke = Stroke::new(1.6_f32, NAVY);
    }
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = vec2(12., 8.);
        s.spacing.button_padding = vec2(12., 6.);
        s.spacing.interact_size.y = 34.;
        s.spacing.icon_width = 16.;
        s.spacing.icon_spacing = 6.;
        s.spacing.window_margin = egui::Margin::same(14);
        s.spacing.menu_margin = egui::Margin::same(8);
        s.text_styles
            .insert(TextStyle::Heading, FontId::new(21., weight));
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
    let large = ui.max_rect().width() >= 700. && ui.clip_rect().height() >= 680.;
    ui.heading(bold(ui, text, if large { 38. } else { 30. }));
}

pub(super) fn section(ui: &mut Ui, text: impl Into<String>) {
    ui.heading(bold(ui, text, 20.));
}

/// One full-width group per task. Keep the same UI scope and editor IDs
/// when the window is resized or zoomed.
pub(super) fn surface<T>(ui: &mut Ui, contents: impl FnOnce(&mut Ui) -> T) -> T {
    let roomy = ui.available_width() >= 680. && ui.clip_rect().height() >= 620.;
    // Let adjacent sections share one white page. Preserve horizontal space
    // for the content, especially when zoomed or in a pair of columns.
    egui::Frame::NONE
        .inner_margin(egui::Margin::symmetric(0, if roomy { 16 } else { 9 }))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            contents(ui)
        })
        .inner
}

/// Keep the entire label together in a wrapping toolbar. A real label
/// preserves the status in the accessibility tree.
pub(super) fn badge(ui: &mut Ui, text: impl Into<String>, tone: Tone) -> Response {
    let text = text.into();
    let (fill, ink) = tone.colors();
    let font = weight(
        ui,
        if matches!(tone, Tone::Warning) {
            17.
        } else {
            15.
        },
    );
    if ui.layout().is_horizontal() && ui.layout().main_wrap() {
        let room = ui.available_size_before_wrap().x;
        if room < ui.max_rect().width()
            && room
                < ui.painter()
                    .layout_no_wrap(text.clone(), font.clone(), ink)
                    .size()
                    .x
                    .ceil()
                    + 16.
        {
            ui.end_row();
        }
    }
    egui::Frame::NONE
        .fill(fill)
        .corner_radius(12)
        .inner_margin(egui::Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.add(egui::Label::new(RichText::new(text).font(font).color(ink)).wrap())
        })
        .inner
}

pub(super) fn hint(ui: &mut Ui, text: impl Into<String>) {
    ui.label(RichText::new(text).small().color(MUTED));
}

/// Keep a short caption beside its heading or move the entire caption down.
pub(super) fn inline_hint(ui: &mut Ui, text: impl Into<String>) {
    let caption = RichText::new(text).small().color(MUTED);
    row_item(ui, caption.into(), |ui, text| ui.label(text));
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

/// Start a fresh row if needed. A label that wraps inside a horizontal
/// layout gets a separate hit target per line in egui. Keep multiline
/// links in a vertical layout so each has just one named tab stop.
fn row_item(
    ui: &mut Ui,
    caption: egui::WidgetText,
    render: impl FnOnce(&mut Ui, egui::WidgetText) -> Response,
) -> Response {
    if ui.layout().is_horizontal() && ui.layout().main_wrap() {
        let room = ui.available_size_before_wrap().x;
        let size = caption.clone().into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            TextStyle::Body,
        );
        let width = size.size().x.ceil();
        if room < ui.max_rect().width() && room < width {
            ui.end_row();
        }
        if width > ui.max_rect().width() || size.rows.len() > 1 {
            return ui.vertical(|ui| render(ui, caption)).inner;
        }
    }
    render(ui, caption)
}

pub(super) fn rich_link(
    ui: &mut Ui,
    label: impl Into<egui::WidgetText>,
    enabled: bool,
) -> Response {
    super::as_link(row_item(ui, label.into(), |ui, text| {
        ui.add_enabled(enabled, egui::Link::new(text))
    }))
}

pub(super) fn link(ui: &mut Ui, title: &str) -> Response {
    rich_link(ui, RichText::new(title).color(ACCENT).underline(), true)
}

pub(super) fn external(ui: &mut Ui, title: &str, url: impl ToString) -> Response {
    let caption = RichText::new(title).color(ACCENT).underline();
    super::as_link(row_item(ui, caption.into(), |ui, text| {
        ui.hyperlink_to(text, url)
    }))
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

/// Keep configuration fields out of the default tab order. An import can
/// return here even when it was started outside Settings.
pub(super) fn disclosure<T>(
    ui: &mut Ui,
    label: &str,
    reveal: bool,
    body: impl FnOnce(&mut Ui) -> T,
) -> Option<T> {
    let section = egui::CollapsingHeader::new(bold(ui, label, 18.))
        .open(reveal.then_some(true))
        .show(ui, body);
    ui.ctx()
        .accesskit_node_builder(section.header_response.id, |node| {
            node.set_expanded(section.body_returned.is_some());
        });
    section.body_returned
}

/// Selected buttons otherwise revert to square corners in egui.
pub(super) fn panel_button(ui: &mut Ui, label: &str, active: bool) -> Response {
    let saved = ui.visuals().widgets.clone();
    quiet_actions(ui);
    let response = ui.add(egui::Button::new(label).selected(active).corner_radius(10));
    ui.visuals_mut().widgets = saved;
    response
}

/// An action that reveals additional controls without navigating or fetching.
pub(super) fn toggle(ui: &mut Ui, label: &str, open: &mut bool) -> Response {
    let r = panel_button(ui, label, *open);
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
    let padding = ui.spacing().button_padding;
    ui.spacing_mut().button_padding.x = 18.;
    let button = ui.add(
        egui::Button::new(caption)
            .corner_radius(19.)
            .stroke(Stroke::NONE)
            .min_size(vec2(0., 38.)),
    );
    ui.spacing_mut().button_padding = padding;
    ui.visuals_mut().widgets = original;
    button.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub(super) fn brand(ui: &mut Ui) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.;
        let (r, _) = ui.allocate_exact_size(vec2(34., 34.), egui::Sense::hover());
        let p = ui.painter();
        let c = r.center() - vec2(2., 2.);
        let pen = Stroke::new(2.6_f32, Color32::WHITE);
        p.rect_filled(r, 10., ACCENT);
        p.circle_stroke(c, 8.3, pen);
        p.line_segment([c + vec2(6., 6.), c + vec2(11., 11.)], pen);
        check(p, c, 4., Color32::from_rgb(151, 252, 219));
        ui.label(bold(ui, "JobFINDER", 22.));
    });
}

fn check(p: &egui::Painter, c: Pos2, size: f32, ink: Color32) {
    p.add(egui::Shape::line(
        vec![
            c - vec2(size, 0.),
            c + vec2(-0.25, 0.7) * size,
            c + vec2(1., -0.75) * size,
        ],
        Stroke::new(size * 0.47, ink),
    ));
}

/// A pair of pages and a magnifier echo the app icon. Keep the artwork
/// decorative so keyboard navigation starts directly in the profile field.
pub(super) fn welcome_header(ui: &mut Ui) {
    ui.vertical_centered(|ui| {
        let tall = ui.clip_rect().height() >= 660.;
        if tall {
            let (r, _) = ui.allocate_exact_size(vec2(96., 88.), egui::Sense::hover());
            let p = ui.painter();
            let c = r.center();
            let page = Rect::from_center_size(c - vec2(8., 1.), vec2(52., 65.));
            p.rect_filled(page.translate(vec2(10., -7.)), 10., SELECTED);
            p.rect(
                page,
                10.,
                Color32::WHITE,
                Stroke::new(2.0_f32, ACCENT),
                egui::StrokeKind::Inside,
            );
            for (y, w) in [(-17., 16.), (-6., 31.), (3., 19.), (12., 13.)] {
                let line = Rect::from_min_size(page.center() + vec2(-15., y), vec2(w, 3.));
                p.rect_filled(
                    line,
                    2.,
                    if y < -10. {
                        ACCENT
                    } else {
                        Color32::from_rgb(170, 205, 244)
                    },
                );
            }
            let lens = c + vec2(15., 12.);
            p.line_segment([lens, lens + vec2(23., 23.)], Stroke::new(6.0_f32, ACCENT));
            p.circle(lens, 18., ACCENT, Stroke::new(3.0_f32, Color32::WHITE));
            check(p, lens, 7., Color32::WHITE);
            ui.add_space(8.);
        }
        ui.heading(bold(
            ui,
            tr!("Your first search profile", "Dein erstes Suchprofil"),
            if tall { 40. } else { 30. },
        ));
        ui.label(
            RichText::new(tr!(
                "Jobs, applications and documents stay on this computer.",
                "Stellen, Bewerbungen und Unterlagen bleiben auf diesem Rechner."
            ))
            .color(MUTED),
        );
    });
}

/// De-emphasise secondary actions without changing button roles, hit areas
/// or focus handling. Apply only to groups of buttons, never to text inputs.
pub(super) fn quiet_actions(ui: &mut Ui) {
    let v = ui.visuals_mut();
    v.widgets.inactive.weak_bg_fill = Color32::from_rgb(243, 244, 246);
    v.widgets.inactive.bg_stroke = Stroke::NONE;
    for state in [
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
    ] {
        state.corner_radius = CornerRadius::same(10);
    }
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
        p.rect_filled(r, 9., fill);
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
            9.,
            Stroke::new(1.0_f32, border),
            egui::StrokeKind::Inside,
        );
    }
    let ink = if active {
        ACCENT
    } else {
        Color32::from_rgb(58, 58, 62)
    };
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
        weight(ui, 17.)
    } else {
        FontId::proportional(17.)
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
