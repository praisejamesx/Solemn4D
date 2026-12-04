//! Solemn4D — Light theme default. Paper white, black text, red primary. No cyan, no dark.

use eframe::egui::{
    self, Color32, FontFamily, FontId, Stroke, TextStyle, Visuals,
};

// ── Brand: Red primary ──────────────────────────────────────────────
pub const PRIMARY_RED: Color32 = Color32::from_rgb(220, 38, 38);
pub const PRIMARY_RED_DIM: Color32 = Color32::from_rgb(160, 40, 40);

// ── Light theme: paper white (DEFAULT ONLY) ─────────────────────────
pub const LIGHT_BG: Color32 = Color32::from_rgb(255, 255, 255);
pub const LIGHT_PANEL: Color32 = Color32::from_rgb(242, 244, 246);
pub const LIGHT_PANEL_HOVER: Color32 = Color32::from_rgb(228, 232, 238);
pub const LIGHT_TEXT: Color32 = Color32::from_rgb(20, 30, 40);
pub const LIGHT_MUTED: Color32 = Color32::from_rgb(100, 115, 130);

// ── Legacy constants ────────────────────────────────────────────────
pub const BG: Color32 = LIGHT_BG;
pub const PANEL: Color32 = LIGHT_PANEL;
pub const TEXT: Color32 = LIGHT_TEXT;
pub const MUTED: Color32 = LIGHT_MUTED;

pub struct Theme;

impl Theme {
    pub fn bg() -> Color32 { LIGHT_BG }
    pub fn panel() -> Color32 { LIGHT_PANEL }
    pub fn panel_hover() -> Color32 { LIGHT_PANEL_HOVER }
    pub fn text() -> Color32 { LIGHT_TEXT }
    pub fn muted() -> Color32 { LIGHT_MUTED }
}

pub fn canvas_bg() -> Color32 { LIGHT_BG }
pub fn grid() -> Color32 { Color32::from_rgba_unmultiplied(0, 150, 200, 25) }
pub fn cross_color() -> Color32 { Color32::from_rgba_unmultiplied(220, 38, 38, 50) }
pub fn scanline_color() -> Color32 { Color32::from_rgba_unmultiplied(220, 38, 38, 4) }
pub fn scanline_spacing() -> f32 { 8.0 }

pub fn apply(ctx: &egui::Context) {
    let mut visuals = Visuals::light();
    visuals.override_text_color = Some(LIGHT_TEXT);
    visuals.panel_fill = LIGHT_BG;
    visuals.window_fill = LIGHT_PANEL;
    visuals.extreme_bg_color = Color32::from_rgb(244, 246, 248);
    visuals.faint_bg_color = LIGHT_PANEL;
    visuals.code_bg_color = Color32::from_rgb(230, 234, 238);
    visuals.selection.bg_fill = PRIMARY_RED_DIM;
    visuals.selection.stroke = Stroke::new(1.0_f32, PRIMARY_RED);

    visuals.widgets.noninteractive.bg_fill = LIGHT_PANEL;
    visuals.widgets.noninteractive.bg_stroke =
        Stroke::new(1.0_f32, Color32::from_rgb(200, 205, 212));
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, LIGHT_TEXT);

    visuals.widgets.inactive.bg_fill = LIGHT_PANEL;
    visuals.widgets.inactive.bg_stroke =
        Stroke::new(1.0_f32, Color32::from_rgb(180, 188, 198));
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, LIGHT_TEXT);

    visuals.widgets.hovered.bg_fill = LIGHT_PANEL_HOVER;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, PRIMARY_RED_DIM);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, PRIMARY_RED);

    visuals.widgets.active.bg_fill = PRIMARY_RED;
    visuals.widgets.active.bg_stroke = Stroke::new(1.5_f32, PRIMARY_RED);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);

    visuals.window_stroke = Stroke::new(1.0_f32, PRIMARY_RED_DIM);
    visuals.window_rounding = egui::Rounding::same(0.0);
    visuals.menu_rounding = egui::Rounding::same(0.0);
    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.text_styles = [
        (TextStyle::Heading, FontId::new(20.0, FontFamily::Monospace)),
        (TextStyle::Body, FontId::new(13.0, FontFamily::Monospace)),
        (TextStyle::Monospace, FontId::new(12.0, FontFamily::Monospace)),
        (TextStyle::Button, FontId::new(12.0, FontFamily::Monospace)),
        (TextStyle::Small, FontId::new(11.0, FontFamily::Monospace)),
    ]
    .into();
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(10.0, 6.0);
    style.spacing.window_margin = egui::Margin::same(4.0);
    ctx.set_style(style);
}

/// Draw HUD corner brackets.
pub fn hud_corner(painter: &egui::Painter, rect: egui::Rect, length: f32, color: Color32) {
    let stroke = egui::Stroke::new(1.5_f32, color);
    let l = rect.left();
    let r = rect.right();
    let t = rect.top();
    let b = rect.bottom();

    painter.line_segment([egui::pos2(l, t), egui::pos2(l + length, t)], stroke);
    painter.line_segment([egui::pos2(l, t), egui::pos2(l, t + length)], stroke);
    painter.line_segment([egui::pos2(r - length, t), egui::pos2(r, t)], stroke);
    painter.line_segment([egui::pos2(r, t), egui::pos2(r, t + length)], stroke);
    painter.line_segment([egui::pos2(l, b - length), egui::pos2(l, b)], stroke);
    painter.line_segment([egui::pos2(l, b), egui::pos2(l + length, b)], stroke);
    painter.line_segment([egui::pos2(r - length, b), egui::pos2(r, b)], stroke);
    painter.line_segment([egui::pos2(r, b - length), egui::pos2(r, b)], stroke);
}

/// Draw HUD button.
pub fn hud_button(painter: &egui::Painter, rect: egui::Rect, active: bool) {
    let stroke_color = if active { PRIMARY_RED } else { Color32::from_rgb(180, 188, 198) };
    let stroke = egui::Stroke::new(1.0_f32, stroke_color);
    hud_corner(painter, rect.shrink(2.0), 12.0, stroke_color);
    painter.rect_stroke(rect, 0.0, stroke);
}

/// Draw diagonal tech scanlines.
pub fn draw_tech_lines(painter: &egui::Painter, rect: egui::Rect, color: Color32, spacing: f32) {
    let stroke = egui::Stroke::new(1.0_f32, color);
    let diag_len = (rect.width() + rect.height()) * 1.5;
    let start_x = rect.left() - diag_len;
    let end_x = rect.right() + diag_len;
    let mut offset = 0.0;
    while offset < rect.height() + diag_len {
        let y1 = rect.top() + offset;
        let y2 = rect.top() + offset - rect.height();
        painter.line_segment(
            [egui::pos2(start_x, y1), egui::pos2(end_x, y2)],
            stroke,
        );
        offset += spacing;
    }
}