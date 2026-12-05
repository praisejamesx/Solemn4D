//! Solemn4D frontier design system — Opera Mini gaming browser HUD style.
//! Light theme: paper-white, red #DC2626 accents, ink #111827.
//! Gaming aesthetic: sharp corners, red outlines, monospace instrumentation,
//! glowing active states, side-rail chrome.

use eframe::egui::{
    self, Color32, FontFamily, FontId, Pos2, Rounding, Stroke, TextStyle, Visuals,
};

// ── Core palette (paper-white, ink-black, red accent) ─────────────────
pub const PRIMARY_RED: Color32 = Color32::from_rgb(220, 38, 38);
pub const PRIMARY_RED_DARK: Color32 = Color32::from_rgb(185, 28, 28);
pub const PRIMARY_RED_SOFT: Color32 = Color32::from_rgb(254, 226, 226);
pub const PRIMARY_RED_GLOW_ALPHA: u8 = 40;

pub const INK: Color32 = Color32::from_rgb(17, 24, 39);
pub const INK_SOFT: Color32 = Color32::from_rgb(45, 55, 72);
pub const MUTED: Color32 = Color32::from_rgb(107, 114, 128);
pub const FAINT: Color32 = Color32::from_rgb(156, 163, 175);

pub const PANEL_BG: Color32 = Color32::from_rgb(250, 250, 250);
pub const PANEL_BG_ALT: Color32 = Color32::from_rgb(245, 246, 248);
pub const CANVAS_BG: Color32 = Color32::from_rgb(229, 231, 235);
pub const BORDER: Color32 = Color32::from_rgb(229, 231, 235);
pub const BORDER_STRONG: Color32 = Color32::from_rgb(203, 209, 217);
pub const PAPER: Color32 = Color32::WHITE;
pub const GREEN: Color32 = Color32::from_rgb(22, 163, 74);

// ── Gaming chrome colors ─────────────────────────────────────────────
pub const GAMING_BORDER: Color32 = Color32::from_rgb(220, 38, 38);
pub const GAMING_BORDER_DIM: Color32 = Color32::from_rgb(150, 30, 30);
pub fn gaming_glow(alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(220, 38, 38, alpha)
}
pub const GAMING_TEXT: Color32 = Color32::from_rgb(17, 24, 39);

// ── Apply theme ─────────────────────────────────────────────────────

pub fn apply(ctx: &egui::Context) {
    let mut visuals = Visuals::light();
    visuals.override_text_color = Some(INK);
    visuals.panel_fill = PANEL_BG;
    visuals.window_fill = PANEL_BG;
    visuals.extreme_bg_color = PANEL_BG_ALT;
    visuals.faint_bg_color = PANEL_BG_ALT;
    visuals.code_bg_color = PANEL_BG_ALT;
    visuals.selection.bg_fill = PRIMARY_RED_SOFT;
    visuals.selection.stroke = Stroke::new(1.0_f32, PRIMARY_RED);
    visuals.hyperlink_color = PRIMARY_RED;

    visuals.widgets.noninteractive.bg_fill = PANEL_BG;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.5_f32, GAMING_BORDER);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, INK);

    visuals.widgets.inactive.bg_fill = PANEL_BG_ALT;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.5_f32, BORDER_STRONG);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, INK);

    visuals.widgets.hovered.bg_fill = Color32::from_rgb(243, 244, 246);
    visuals.widgets.hovered.bg_stroke = Stroke::new(2.0_f32, PRIMARY_RED);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, PRIMARY_RED_DARK);

    visuals.widgets.active.bg_fill = PRIMARY_RED;
    visuals.widgets.active.bg_stroke = Stroke::new(2.0_f32, PRIMARY_RED_DARK);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);

    visuals.widgets.open.bg_fill = PANEL_BG_ALT;
    visuals.widgets.open.bg_stroke = Stroke::new(2.0_f32, GAMING_BORDER);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, INK);

    visuals.window_stroke = Stroke::new(1.5_f32, BORDER);
    visuals.window_rounding = Rounding::same(4.0); // Sharp gaming corners
    visuals.menu_rounding = Rounding::same(4.0);
    visuals.window_shadow = egui::epaint::Shadow {
        offset: egui::vec2(0.0, 8.0),
        blur: 20.0,
        spread: 0.0,
        color: Color32::from_rgba_unmultiplied(15, 23, 42, 35),
    };
    visuals.popup_shadow = egui::epaint::Shadow {
        offset: egui::vec2(0.0, 6.0),
        blur: 16.0,
        spread: 0.0,
        color: Color32::from_rgba_unmultiplied(15, 23, 42, 30),
    };
    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.text_styles = [
        (TextStyle::Heading, FontId::new(19.0, FontFamily::Monospace)),
        (TextStyle::Body, FontId::new(13.0, FontFamily::Monospace)),
        (TextStyle::Monospace, FontId::new(12.0, FontFamily::Monospace)),
        (TextStyle::Button, FontId::new(12.5, FontFamily::Monospace)),
        (TextStyle::Small, FontId::new(11.0, FontFamily::Monospace)),
    ]
    .into();
    style.spacing.item_spacing = egui::vec2(10.0, 8.0);
    style.spacing.button_padding = egui::vec2(16.0, 10.0);
    style.spacing.window_margin = egui::Margin::same(12.0);
    style.spacing.menu_margin = egui::Margin::same(8.0);
    style.spacing.slider_width = 160.0;
    style.spacing.icon_width = 24.0;
    ctx.set_style(style);
}

// ── Chrome widgets ──────────────────────────────────────────────────

/// Red corner brackets used to frame the page and key panels.
pub fn corner_marks(painter: &egui::Painter, rect: egui::Rect, length: f32, color: Color32) {
    let stroke = Stroke::new(2.0_f32, color);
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

/// Gaming panel header: red top accent line, monospace title, active dot.
pub fn panel_header(
    painter: &egui::Painter,
    rect: egui::Rect,
    title: &str,
    font_id: FontId,
    active: bool,
) {
    let accent = if active { PRIMARY_RED } else { INK_SOFT };

    // Panel background
    painter.rect_filled(rect, Rounding::same(4.0), PANEL_BG_ALT);

    // Top accent line (gaming chrome)
    let top_rect = egui::Rect::from_min_max(
        egui::pos2(rect.left(), rect.top()),
        egui::pos2(rect.right(), rect.top() + 3.0),
    );
    painter.rect_filled(top_rect, Rounding::ZERO, accent);

    // Title text
    let galley = painter.layout_no_wrap(title.to_owned(), font_id, INK);
    let text_pos = egui::pos2(rect.left() + 12.0, rect.center().y - galley.size().y / 2.0);
    painter.galley(text_pos, galley, INK);

    // Active indicator dot
    if active {
        painter.circle_filled(
            egui::pos2(rect.right() - 10.0, rect.center().y),
            5.0,
            PRIMARY_RED,
        );
        painter.circle_stroke(
            egui::pos2(rect.right() - 10.0, rect.center().y),
            7.0,
            Stroke::new(1.0_f32, PRIMARY_RED_DARK),
        );
    }
}

/// Gaming tool chip: sharp corners, red active state, icon + label.
pub fn tool_chip(
    ui: &mut egui::Ui,
    icon: &str,
    label: &str,
    selected: bool,
) -> egui::Response {
    let desired = egui::vec2(76.0, 72.0);
    let (rect, response) = ui.allocate_exact_size(desired, egui::Sense::click());

    let fill = if selected {
        PRIMARY_RED
    } else if response.hovered() {
        Color32::from_rgb(243, 244, 246)
    } else {
        PANEL_BG_ALT
    };
    let stroke = if selected {
        Stroke::new(2.0_f32, PRIMARY_RED_DARK)
    } else {
        Stroke::new(1.5_f32, BORDER)
    };
    ui.painter().rect_filled(rect, Rounding::same(8.0), fill);
    ui.painter().rect_stroke(rect, Rounding::same(8.0), stroke);

    // Icon
    let icon_galley = ui
        .ctx()
        .fonts(|f| f.layout_no_wrap(icon.to_owned(), FontId::new(22.0, FontFamily::Monospace), INK));
    let icon_pos = egui::pos2(
        rect.center().x - icon_galley.size().x / 2.0,
        rect.top() + 12.0,
    );
    ui.painter().galley(icon_pos, icon_galley, INK);

    // Label
    let label_galley = ui
        .ctx()
        .fonts(|f| f.layout_no_wrap(label.to_owned(), FontId::new(10.0, FontFamily::Monospace), MUTED));
    let label_pos = egui::pos2(
        rect.center().x - label_galley.size().x / 2.0,
        rect.bottom() - 18.0,
    );
    ui.painter().galley(label_pos, label_galley, if selected { PRIMARY_RED } else { MUTED });

    response
}

/// Glow pulse for "agent is drawing" indicator.
pub fn agent_glow(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    phase: f32,
    color: Color32,
) {
    let alpha = (0.4 + 0.3 * phase.sin()) as u8;
    let glow_color = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha);
    painter.circle_filled(center, radius * (1.0 + 0.15 * phase.sin()), glow_color);
    painter.circle_stroke(
        center,
        radius * (1.0 + 0.2 * phase.sin()),
        Stroke::new(2.0_f32, color),
    );
}

/// HUD status pill: rounded rect with red border, monospace text.
pub fn hud_pill(
    ui: &mut egui::Ui,
    label: &str,
    active: bool,
) -> egui::Response {
    let galley = ui
        .ctx()
        .fonts(|f| f.layout_no_wrap(label.to_owned(), FontId::new(10.0, FontFamily::Monospace), INK));
    let size = galley.size() + egui::vec2(16.0, 12.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());

    let fill = if active {
        PRIMARY_RED_SOFT
    } else {
        PANEL_BG_ALT
    };
    let stroke = if active {
        Stroke::new(1.5_f32, PRIMARY_RED)
    } else {
        Stroke::new(1.0_f32, BORDER)
    };
    ui.painter().rect_filled(rect, Rounding::same(6.0), fill);
    ui.painter().rect_stroke(rect, Rounding::same(6.0), stroke);

    let text_pos = egui::pos2(rect.left() + 8.0, rect.center().y - galley.size().y / 2.0);
    ui.painter().galley(text_pos, galley, if active { PRIMARY_RED_DARK } else { INK });

    response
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
