//! Solemn4D — Tony Stark HUD visual language.
//! Light theme default, red primary accent, cyan tech lines, monospace.

use eframe::egui::{
    self, Color32, FontFamily, FontId, Stroke, TextStyle, Visuals,
};

// ── Brand: Red primary ──────────────────────────────────────────────
pub const PRIMARY_RED: Color32 = Color32::from_rgb(220, 38, 38);
pub const PRIMARY_RED_GLOW: Color32 = Color32::from_rgb(255, 100, 100);
pub const PRIMARY_RED_DIM: Color32 = Color32::from_rgb(160, 40, 40);

// ── Tech cyan ──
pub const CYAN: Color32 = Color32::from_rgb(0, 200, 255);
pub const CYAN_DIM: Color32 = Color32::from_rgb(0, 120, 150);

// ── Light theme: paper white (DEFAULT) ──────────────────────────────
pub const LIGHT_BG: Color32 = Color32::from_rgb(250, 251, 252);
pub const LIGHT_PANEL: Color32 = Color32::from_rgb(242, 244, 246);
pub const LIGHT_PANEL_HOVER: Color32 = Color32::from_rgb(228, 232, 238);
pub const LIGHT_PANEL_ACTIVE: Color32 = Color32::from_rgb(212, 220, 228);
pub const LIGHT_TEXT: Color32 = Color32::from_rgb(20, 30, 40);
pub const LIGHT_MUTED: Color32 = Color32::from_rgb(100, 115, 130);

// ── Dark theme: graphite ────────────────────────────────────────────
pub const DARK_BG: Color32 = Color32::from_rgb(10, 12, 16);
pub const DARK_PANEL: Color32 = Color32::from_rgb(18, 22, 28);
pub const DARK_PANEL_HOVER: Color32 = Color32::from_rgb(28, 34, 44);
pub const DARK_PANEL_ACTIVE: Color32 = Color32::from_rgb(40, 48, 60);
pub const DARK_TEXT: Color32 = Color32::from_rgb(235, 240, 245);
pub const DARK_MUTED: Color32 = Color32::from_rgb(140, 150, 165);

// ── Legacy constants ────────────────────────────────────────────────
pub const BG: Color32 = LIGHT_BG;
pub const PANEL: Color32 = LIGHT_PANEL;
pub const PANEL_LIGHT: Color32 = LIGHT_PANEL_HOVER;
pub const TEXT: Color32 = LIGHT_TEXT;
pub const MUTED: Color32 = LIGHT_MUTED;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ThemeVariant {
    #[default]
    Light,
    Dark,
}

impl ThemeVariant {
    pub fn bg(self) -> Color32 {
        match self {
            ThemeVariant::Light => LIGHT_BG,
            ThemeVariant::Dark => DARK_BG,
        }
    }
    pub fn panel(self) -> Color32 {
        match self {
            ThemeVariant::Light => LIGHT_PANEL,
            ThemeVariant::Dark => DARK_PANEL,
        }
    }
    pub fn panel_hover(self) -> Color32 {
        match self {
            ThemeVariant::Light => LIGHT_PANEL_HOVER,
            ThemeVariant::Dark => DARK_PANEL_HOVER,
        }
    }
    pub fn panel_active(self) -> Color32 {
        match self {
            ThemeVariant::Light => LIGHT_PANEL_ACTIVE,
            ThemeVariant::Dark => DARK_PANEL_ACTIVE,
        }
    }
    pub fn text(self) -> Color32 {
        match self {
            ThemeVariant::Light => LIGHT_TEXT,
            ThemeVariant::Dark => DARK_TEXT,
        }
    }
    pub fn muted(self) -> Color32 {
        match self {
            ThemeVariant::Light => LIGHT_MUTED,
            ThemeVariant::Dark => DARK_MUTED,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Theme {
    pub variant: ThemeVariant,
}

impl Theme {
    pub fn bg(self) -> Color32 { self.variant.bg() }
    pub fn panel(self) -> Color32 { self.variant.panel() }
    pub fn panel_hover(self) -> Color32 { self.variant.panel_hover() }
    pub fn panel_active(self) -> Color32 { self.variant.panel_active() }
    pub fn text(self) -> Color32 { self.variant.text() }
    pub fn muted(self) -> Color32 { self.variant.muted() }
    pub fn canvas_bg(self) -> Color32 { self.variant.bg() }
    pub fn grid(self) -> Color32 {
        match self.variant {
            ThemeVariant::Light => Color32::from_rgba_unmultiplied(0, 150, 200, 30),
            ThemeVariant::Dark => Color32::from_rgba_unmultiplied(0, 200, 255, 20),
        }
    }
    pub fn cross_color(self) -> Color32 {
        match self.variant {
            ThemeVariant::Light => Color32::from_rgba_unmultiplied(220, 38, 38, 50),
            ThemeVariant::Dark => Color32::from_rgba_unmultiplied(0, 200, 255, 40),
        }
    }
    pub fn scanline_color(self) -> Color32 {
        match self.variant {
            ThemeVariant::Light => Color32::from_rgba_unmultiplied(220, 38, 38, 6),
            ThemeVariant::Dark => Color32::from_rgba_unmultiplied(0, 200, 255, 18),
        }
    }
    pub fn scanline_spacing(self) -> f32 {
        match self.variant {
            ThemeVariant::Light => 8.0,
            ThemeVariant::Dark => 4.0,
        }
    }
}

pub fn apply(ctx: &egui::Context, theme: Theme) {
    let visuals = match theme.variant {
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
                Stroke::new(1.0_f32, Color32::from_rgb(180, 188, 198));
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
        ThemeVariant::Dark => {
            let mut v = Visuals::dark();
            v.override_text_color = Some(DARK_TEXT);
            v.panel_fill = DARK_BG;
            v.window_fill = DARK_PANEL;
            v.extreme_bg_color = Color32::from_rgb(6, 8, 12);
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

/// Draw Tony Stark HUD corner brackets.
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

/// Draw diagonal HUD scanlines.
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
pub fn hud_button(painter: &egui::Painter, rect: egui::Rect, active: bool, _color: Color32) {
    let stroke_color = if active { PRIMARY_RED } else { CYAN_DIM };
    let stroke = egui::Stroke::new(1.0_f32, stroke_color);
    hud_corner(painter, rect.shrink(2.0), 12.0, stroke_color);
    painter.rect_stroke(rect, 0.0, stroke);
}