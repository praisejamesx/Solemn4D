//! Solemn4D — Elegant tech HUD visual language.
//! Dark graphite canvas, light paper mode, RED primary accent, monospace font.

use eframe::egui::{
    self, Color32, FontFamily, FontId, Stroke, TextStyle, Visuals,
};

// ── Brand: Red primary ──────────────────────────────────────────────
pub const PRIMARY_RED: Color32 = Color32::from_rgb(220, 38, 38); // elegant red
pub const PRIMARY_RED_DIM: Color32 = Color32::from_rgb(150, 25, 25);
pub const CYAN: Color32 = Color32::from_rgb(0, 200, 255); // tech accent
pub const CYAN_DIM: Color32 = Color32::from_rgb(0, 100, 130);

// ── Dark theme: graphite darkness ───────────────────────────────────
pub const DARK_BG: Color32 = Color32::from_rgb(12, 14, 18);
pub const DARK_PANEL: Color32 = Color32::from_rgb(20, 23, 30);
pub const DARK_PANEL_HOVER: Color32 = Color32::from_rgb(28, 32, 42);
pub const DARK_TEXT: Color32 = Color32::from_rgb(230, 235, 240);
pub const DARK_MUTED: Color32 = Color32::from_rgb(140, 150, 165);

// ── Light theme: paper white ────────────────────────────────────────
pub const LIGHT_BG: Color32 = Color32::from_rgb(250, 251, 252);
pub const LIGHT_PANEL: Color32 = Color32::from_rgb(235, 238, 242);
pub const LIGHT_PANEL_HOVER: Color32 = Color32::from_rgb(220, 225, 232);
pub const LIGHT_TEXT: Color32 = Color32::from_rgb(25, 30, 35);
pub const LIGHT_MUTED: Color32 = Color32::from_rgb(110, 120, 135);

// ── Legacy constants ────────────────────────────────────────────────
pub const BG: Color32 = DARK_BG;
pub const PANEL: Color32 = DARK_PANEL;
pub const PANEL_LIGHT: Color32 = DARK_PANEL_HOVER;
pub const TEXT: Color32 = DARK_TEXT;
pub const MUTED: Color32 = DARK_MUTED;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ThemeVariant {
    #[default]
    Dark,
    Light,
}

impl ThemeVariant {
    pub fn bg(self) -> Color32 {
        match self {
            ThemeVariant::Dark => DARK_BG,
            ThemeVariant::Light => LIGHT_BG,
        }
    }
    pub fn panel(self) -> Color32 {
        match self {
            ThemeVariant::Dark => DARK_PANEL,
            ThemeVariant::Light => LIGHT_PANEL,
        }
    }
    pub fn panel_hover(self) -> Color32 {
        match self {
            ThemeVariant::Dark => DARK_PANEL_HOVER,
            ThemeVariant::Light => LIGHT_PANEL_HOVER,
        }
    }
    pub fn text(self) -> Color32 {
        match self {
            ThemeVariant::Dark => DARK_TEXT,
            ThemeVariant::Light => LIGHT_TEXT,
        }
    }
    pub fn muted(self) -> Color32 {
        match self {
            ThemeVariant::Dark => DARK_MUTED,
            ThemeVariant::Light => LIGHT_MUTED,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Theme {
    pub variant: ThemeVariant,
    pub light_canvas: bool,
}

impl Theme {
    pub fn bg(self) -> Color32 { self.variant.bg() }
    pub fn panel(self) -> Color32 { self.variant.panel() }
    pub fn panel_hover(self) -> Color32 { self.variant.panel_hover() }
    pub fn text(self) -> Color32 { self.variant.text() }
    pub fn muted(self) -> Color32 { self.variant.muted() }
    pub fn canvas_bg(self) -> Color32 {
        if self.light_canvas { LIGHT_BG } else { self.variant.bg() }
    }
    pub fn grid(self) -> Color32 {
        match self.variant {
            ThemeVariant::Dark => Color32::from_rgba_unmultiplied(0, 200, 255, 15),
            ThemeVariant::Light => Color32::from_rgba_unmultiplied(0, 150, 200, 25),
        }
    }
    pub fn cross_color(self) -> Color32 {
        match self.variant {
            ThemeVariant::Dark => Color32::from_rgba_unmultiplied(0, 200, 255, 40),
            ThemeVariant::Light => Color32::from_rgba_unmultiplied(0, 150, 200, 60),
        }
    }
    pub fn scanline_color(self) -> Color32 {
        if self.light_canvas {
            Color32::from_rgba_unmultiplied(0, 0, 0, 8)
        } else {
            Color32::from_rgba_unmultiplied(0, 0, 0, 20)
        }
    }
    pub fn scanline_spacing(self) -> f32 {
        if self.light_canvas { 6.0 } else { 4.0 }
    }
}

pub fn apply(ctx: &egui::Context, theme: Theme) {
    let visuals = match theme.variant {
        ThemeVariant::Dark => {
            let mut v = Visuals::dark();
            v.override_text_color = Some(DARK_TEXT);
            v.panel_fill = DARK_BG;
            v.window_fill = DARK_PANEL;
            v.extreme_bg_color = Color32::from_rgb(8, 10, 14);
            v.faint_bg_color = DARK_PANEL;
            v.code_bg_color = Color32::from_rgb(10, 12, 16);
            v.selection.bg_fill = PRIMARY_RED_DIM;
            v.selection.stroke = Stroke::new(1.0_f32, PRIMARY_RED);

            v.widgets.noninteractive.bg_fill = DARK_PANEL;
            v.widgets.noninteractive.bg_stroke =
                Stroke::new(1.0_f32, Color32::from_rgb(35, 40, 50));
            v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, DARK_TEXT);

            v.widgets.inactive.bg_fill = DARK_PANEL;
            v.widgets.inactive.bg_stroke =
                Stroke::new(1.0_f32, Color32::from_rgb(40, 45, 58));
            v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, DARK_TEXT);

            v.widgets.hovered.bg_fill = DARK_PANEL_HOVER;
            v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, CYAN_DIM);
            v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, CYAN);

            v.widgets.active.bg_fill = PRIMARY_RED;
            v.widgets.active.bg_stroke = Stroke::new(1.5_f32, PRIMARY_RED);
            v.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);

            v.window_stroke = Stroke::new(1.0_f32, CYAN_DIM);
            v.window_rounding = egui::Rounding::same(0.0);
            v.menu_rounding = egui::Rounding::same(0.0);
            v
        }
        ThemeVariant::Light => {
            let mut v = Visuals::light();
            v.override_text_color = Some(LIGHT_TEXT);
            v.panel_fill = LIGHT_BG;
            v.window_fill = LIGHT_PANEL;
            v.extreme_bg_color = Color32::from_rgb(244, 246, 248);
            v.faint_bg_color = LIGHT_PANEL;
            v.code_bg_color = Color32::from_rgb(230, 234, 238);
            v.selection.bg_fill = PRIMARY_RED_DIM;
            v.selection.stroke = Stroke::new(1.0_f32, PRIMARY_RED);

            v.widgets.noninteractive.bg_fill = LIGHT_PANEL;
            v.widgets.noninteractive.bg_stroke =
                Stroke::new(1.0_f32, Color32::from_rgb(200, 205, 212));
            v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, LIGHT_TEXT);

            v.widgets.inactive.bg_fill = LIGHT_PANEL;
            v.widgets.inactive.bg_stroke =
                Stroke::new(1.0_f32, Color32::from_rgb(190, 196, 204));
            v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, LIGHT_TEXT);

            v.widgets.hovered.bg_fill = LIGHT_PANEL_HOVER;
            v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, CYAN_DIM);
            v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, CYAN);

            v.widgets.active.bg_fill = PRIMARY_RED;
            v.widgets.active.bg_stroke = Stroke::new(1.5_f32, PRIMARY_RED);
            v.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);

            v.window_stroke = Stroke::new(1.0_f32, CYAN_DIM);
            v.window_rounding = egui::Rounding::same(0.0);
            v.menu_rounding = egui::Rounding::same(0.0);
            v
        }
    };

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

/// Draw minimalist tech corner brackets.
pub fn hud_corner(painter: &egui::Painter, rect: egui::Rect, length: f32, color: Color32) {
    let stroke = egui::Stroke::new(1.0_f32, color);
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

/// Draw a HUD button with red/cyan tech styling.
pub fn hud_button(painter: &egui::Painter, rect: egui::Rect, active: bool, color: Color32) {
    let stroke_color = if active { PRIMARY_RED } else { CYAN_DIM };
    let stroke = egui::Stroke::new(1.0_f32, stroke_color);
    hud_corner(painter, rect.shrink(2.0), 12.0, stroke_color);
    painter.rect_stroke(rect, 0.0, stroke);
}

use eframe::egui::Ui;