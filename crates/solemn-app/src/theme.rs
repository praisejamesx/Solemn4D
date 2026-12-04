//! Solemn4D design system — paper-white, ink-black, red accent. No dark mode.

use eframe::egui::{
    self, Color32, FontFamily, FontId, Rounding, Stroke, TextStyle, Visuals,
};

// ── Core palette ────────────────────────────────────────────────────
pub const PRIMARY_RED: Color32 = Color32::from_rgb(220, 38, 38);
pub const PRIMARY_RED_DARK: Color32 = Color32::from_rgb(185, 28, 28);
pub const PRIMARY_RED_SOFT: Color32 = Color32::from_rgb(254, 226, 226);

pub const INK: Color32 = Color32::from_rgb(17, 24, 39);
pub const MUTED: Color32 = Color32::from_rgb(107, 114, 128);
pub const FAINT: Color32 = Color32::from_rgb(156, 163, 175);

pub const PANEL_BG: Color32 = Color32::WHITE;
pub const CANVAS_BG: Color32 = Color32::from_rgb(229, 231, 235);
pub const BORDER: Color32 = Color32::from_rgb(229, 231, 235);
pub const BORDER_STRONG: Color32 = Color32::from_rgb(203, 209, 217);
pub const PAPER: Color32 = Color32::WHITE;
pub const GREEN: Color32 = Color32::from_rgb(22, 163, 74);

pub fn apply(ctx: &egui::Context) {
    let mut visuals = Visuals::light();
    visuals.override_text_color = Some(INK);
    visuals.panel_fill = PANEL_BG;
    visuals.window_fill = PANEL_BG;
    visuals.extreme_bg_color = Color32::from_rgb(249, 250, 251);
    visuals.faint_bg_color = Color32::from_rgb(249, 250, 251);
    visuals.code_bg_color = Color32::from_rgb(243, 244, 246);
    visuals.selection.bg_fill = PRIMARY_RED_SOFT;
    visuals.selection.stroke = Stroke::new(1.0_f32, PRIMARY_RED);
    visuals.hyperlink_color = PRIMARY_RED;

    visuals.widgets.noninteractive.bg_fill = PANEL_BG;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, INK);

    visuals.widgets.inactive.bg_fill = Color32::from_rgb(249, 250, 251);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_STRONG);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, INK);

    visuals.widgets.hovered.bg_fill = Color32::from_rgb(243, 244, 246);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, PRIMARY_RED);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, PRIMARY_RED_DARK);

    visuals.widgets.active.bg_fill = PRIMARY_RED;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, PRIMARY_RED_DARK);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);

    visuals.widgets.open.bg_fill = Color32::from_rgb(249, 250, 251);
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, BORDER_STRONG);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, INK);

    visuals.window_stroke = Stroke::new(1.0_f32, BORDER);
    visuals.window_rounding = Rounding::same(6.0);
    visuals.menu_rounding = Rounding::same(6.0);
    visuals.window_shadow = egui::epaint::Shadow {
        offset: egui::vec2(0.0, 6.0),
        blur: 16.0,
        spread: 0.0,
        color: Color32::from_rgba_unmultiplied(15, 23, 42, 28),
    };
    visuals.popup_shadow = egui::epaint::Shadow {
        offset: egui::vec2(0.0, 4.0),
        blur: 12.0,
        spread: 0.0,
        color: Color32::from_rgba_unmultiplied(15, 23, 42, 24),
    };
    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.text_styles = [
        (TextStyle::Heading, FontId::new(17.0, FontFamily::Monospace)),
        (TextStyle::Body, FontId::new(12.5, FontFamily::Monospace)),
        (TextStyle::Monospace, FontId::new(12.0, FontFamily::Monospace)),
        (TextStyle::Button, FontId::new(12.0, FontFamily::Monospace)),
        (TextStyle::Small, FontId::new(10.5, FontFamily::Monospace)),
    ]
    .into();
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(10.0, 5.0);
    style.spacing.window_margin = egui::Margin::same(8.0);
    style.spacing.menu_margin = egui::Margin::same(6.0);
    ctx.set_style(style);
}

/// Red corner brackets used to frame the page and key panels.
pub fn corner_marks(painter: &egui::Painter, rect: egui::Rect, length: f32, color: Color32) {
    let stroke = Stroke::new(1.5_f32, color);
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

pub fn red_alpha(alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(PRIMARY_RED.r(), PRIMARY_RED.g(), PRIMARY_RED.b(), alpha)
}

pub fn ink_alpha(alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(17, 24, 39, alpha)
}

pub fn grid() -> Color32 {
    Color32::from_rgba_unmultiplied(17, 24, 39, 16)
}
