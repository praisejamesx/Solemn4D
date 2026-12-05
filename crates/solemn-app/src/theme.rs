//! Solemn4D design system — precision HUD / FUI chrome.
//!
//! Paper-light surfaces, ink typography, one signal colour (red #DC2626),
//! hairline structure, chamfered plates, bracket ticks and micro-instrument
//! type. Nothing here is rounded or "app-like": every edge is either a true
//! hairline or a deliberate chamfer.

use std::sync::atomic::{AtomicBool, Ordering};

use eframe::egui::{
    self, Color32, FontFamily, FontId, Pos2, Rect, Rounding, Stroke, TextStyle, Vec2, Visuals,
};

// ── Signal + material palette ───────────────────────────────────────────
pub const PRIMARY_RED: Color32 = Color32::from_rgb(220, 38, 38);
pub const PRIMARY_RED_DARK: Color32 = Color32::from_rgb(153, 27, 27);
pub const PRIMARY_RED_SOFT: Color32 = Color32::from_rgb(254, 242, 242);
pub const PRIMARY_RED_GLOW_ALPHA: u8 = 30;

pub const INK: Color32 = Color32::from_rgb(17, 24, 39);
pub const INK_SOFT: Color32 = Color32::from_rgb(55, 65, 81);
pub const MUTED: Color32 = Color32::from_rgb(107, 114, 128);
pub const FAINT: Color32 = Color32::from_rgb(156, 163, 175);

pub const PAPER: Color32 = Color32::WHITE;
pub const PANEL_BG: Color32 = Color32::from_rgb(247, 248, 250);
pub const SURFACE: Color32 = Color32::from_rgb(251, 251, 252);
pub const SURFACE_RAISED: Color32 = Color32::WHITE;
pub const SURFACE_SUNK: Color32 = Color32::from_rgb(239, 241, 244);
pub const CANVAS_BG: Color32 = Color32::from_rgb(224, 227, 232);
pub const BORDER: Color32 = Color32::from_rgb(222, 226, 232);
pub const BORDER_STRONG: Color32 = Color32::from_rgb(196, 203, 212);
pub const HAIR: Color32 = Color32::from_rgb(232, 235, 240);
pub const GREEN: Color32 = Color32::from_rgb(5, 150, 105);
pub const AMBER: Color32 = Color32::from_rgb(217, 119, 6);

pub const GAMING_BORDER: Color32 = PRIMARY_RED;
pub const GAMING_BORDER_DIM: Color32 = Color32::from_rgb(170, 40, 40);

pub fn PANEL_BG_ALT() -> Color32 {
    SURFACE_RAISED
}
pub fn PANEL_GLASS() -> Color32 {
    Color32::from_rgba_unmultiplied(255, 255, 255, 214)
}
pub fn GAMING_GLOW() -> Color32 {
    Color32::from_rgba_unmultiplied(220, 38, 38, 24)
}

// ── Typography ──────────────────────────────────────────────────────────
pub fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

pub fn micro() -> FontId {
    mono(9.0)
}

pub fn label_font() -> FontId {
    mono(10.0)
}

static HAS_DISPLAY_FONT: AtomicBool = AtomicBool::new(false);
static HAS_LETTER_FONT: AtomicBool = AtomicBool::new(false);

/// Heavy display face for covers, titles and SFX. Falls back to the UI mono
/// face when no Windows display font is available.
pub fn display_font(size: f32) -> FontId {
    if HAS_DISPLAY_FONT.load(Ordering::Relaxed) {
        FontId::new(size, FontFamily::Name("display".into()))
    } else {
        mono(size)
    }
}

/// Hand-lettered face for balloons and captions.
pub fn letter_font(size: f32) -> FontId {
    if HAS_LETTER_FONT.load(Ordering::Relaxed) {
        FontId::new(size, FontFamily::Name("letter".into()))
    } else {
        mono(size)
    }
}

fn install_font(
    fonts: &mut egui::FontDefinitions,
    family: &str,
    candidates: &[&str],
) -> bool {
    for path in candidates {
        if let Ok(data) = std::fs::read(path) {
            fonts
                .font_data
                .insert(family.to_owned(), egui::FontData::from_owned(data));
            let mut list = vec![family.to_owned()];
            if let Some(base) = fonts.families.get(&FontFamily::Proportional) {
                list.extend(base.iter().cloned());
            }
            fonts
                .families
                .insert(FontFamily::Name(family.into()), list);
            return true;
        }
    }
    false
}

// ── Theme application ───────────────────────────────────────────────────
pub fn apply(ctx: &egui::Context) {
    let mut visuals = Visuals::light();
    visuals.override_text_color = Some(INK);
    visuals.panel_fill = PANEL_BG;
    visuals.window_fill = PANEL_BG;
    visuals.extreme_bg_color = SURFACE_SUNK;
    visuals.faint_bg_color = SURFACE;
    visuals.code_bg_color = SURFACE_SUNK;
    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(220, 38, 38, 26);
    visuals.selection.stroke = Stroke::new(1.0_f32, PRIMARY_RED);
    visuals.hyperlink_color = PRIMARY_RED;
    visuals.window_stroke = Stroke::new(1.0_f32, BORDER_STRONG);
    visuals.window_rounding = Rounding::ZERO;
    visuals.menu_rounding = Rounding::ZERO;
    visuals.window_shadow = egui::epaint::Shadow {
        offset: egui::vec2(0.0, 10.0),
        blur: 24.0,
        spread: 0.0,
        color: Color32::from_rgba_unmultiplied(15, 23, 42, 28),
    };
    visuals.popup_shadow = egui::epaint::Shadow {
        offset: egui::vec2(0.0, 4.0),
        blur: 12.0,
        spread: 0.0,
        color: Color32::from_rgba_unmultiplied(15, 23, 42, 22),
    };

    // Widgets: flat, hairline, no rounded corners anywhere.
    let w = &mut visuals.widgets;
    w.noninteractive.bg_fill = SURFACE;
    w.noninteractive.bg_stroke = Stroke::new(1.0_f32, HAIR);
    w.noninteractive.fg_stroke = Stroke::new(1.0_f32, INK);
    w.inactive.bg_fill = SURFACE_RAISED;
    w.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    w.inactive.fg_stroke = Stroke::new(1.0_f32, INK_SOFT);
    w.hovered.bg_fill = PRIMARY_RED_SOFT;
    w.hovered.bg_stroke = Stroke::new(1.0_f32, PRIMARY_RED);
    w.hovered.fg_stroke = Stroke::new(1.0_f32, PRIMARY_RED_DARK);
    w.active.bg_fill = PRIMARY_RED;
    w.active.bg_stroke = Stroke::new(1.0_f32, PRIMARY_RED_DARK);
    w.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    w.open.bg_fill = SURFACE_RAISED;
    w.open.bg_stroke = Stroke::new(1.0_f32, PRIMARY_RED);
    w.open.fg_stroke = Stroke::new(1.0_f32, INK);
    for s in [
        &mut w.noninteractive,
        &mut w.inactive,
        &mut w.hovered,
        &mut w.active,
        &mut w.open,
    ] {
        s.rounding = Rounding::ZERO;
        s.expansion = 0.0;
    }
    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.text_styles = [
        (TextStyle::Heading, mono(13.0)),
        (TextStyle::Body, mono(11.0)),
        (TextStyle::Monospace, mono(10.0)),
        (TextStyle::Button, mono(10.0)),
        (TextStyle::Small, mono(9.0)),
    ]
    .into();
    style.spacing.item_spacing = egui::vec2(6.0, 5.0);
    style.spacing.button_padding = egui::vec2(8.0, 4.0);
    style.spacing.window_margin = egui::Margin::same(6.0);
    style.spacing.menu_margin = egui::Margin::same(4.0);
    style.spacing.slider_width = 112.0;
    style.spacing.icon_width = 14.0;
    style.spacing.icon_width_inner = 9.0;
    style.spacing.interact_size = egui::vec2(24.0, 22.0);
    style.visuals.menu_rounding = Rounding::ZERO;
    ctx.set_style(style);

    // Comic faces: a heavy display cut for titles/SFX and a hand-lettered cut
    // for balloons. The UI itself stays on the mono instrumentation face.
    let mut fonts = egui::FontDefinitions::default();
    let display = install_font(
        &mut fonts,
        "display",
        &[
            "C:/Windows/Fonts/impact.ttf",
            "C:/Windows/Fonts/arialbd.ttf",
            "C:/Windows/Fonts/bahnschrift.ttf",
        ],
    );
    let letter = install_font(
        &mut fonts,
        "letter",
        &[
            "C:/Windows/Fonts/segoepr.ttf",
            "C:/Windows/Fonts/comic.ttf",
            "C:/Windows/Fonts/comicbd.ttf",
        ],
    );
    HAS_DISPLAY_FONT.store(display, Ordering::Relaxed);
    HAS_LETTER_FONT.store(letter, Ordering::Relaxed);
    if display || letter {
        ctx.set_fonts(fonts);
    }
}

// ── Geometry helpers ────────────────────────────────────────────────────

/// Polygon for a rectangle with two chamfered corners. `cut` is the size of
/// the 45° slice. `flip` chamfers the opposite diagonal pair.
pub fn chamfer_points(rect: Rect, cut: f32, flip: bool) -> Vec<Pos2> {
    let c = cut.max(0.0).min(rect.width().min(rect.height()) * 0.45);
    let (l, r, t, b) = (rect.left(), rect.right(), rect.top(), rect.bottom());
    if flip {
        vec![
            egui::pos2(l + c, t),
            egui::pos2(r, t),
            egui::pos2(r, b - c),
            egui::pos2(r - c, b),
            egui::pos2(l, b),
            egui::pos2(l, t + c),
        ]
    } else {
        vec![
            egui::pos2(l, t + c),
            egui::pos2(l + c, t),
            egui::pos2(r - c, t),
            egui::pos2(r, t + c),
            egui::pos2(r, b),
            egui::pos2(l, b),
        ]
    }
}

pub fn chamfer_fill(painter: &egui::Painter, rect: Rect, cut: f32, flip: bool, fill: Color32) {
    painter.add(egui::Shape::convex_polygon(
        chamfer_points(rect, cut, flip),
        fill,
        Stroke::NONE,
    ));
}

pub fn chamfer_stroke(painter: &egui::Painter, rect: Rect, cut: f32, flip: bool, stroke: Stroke) {
    painter.add(egui::Shape::closed_line(
        chamfer_points(rect, cut, flip),
        stroke,
    ));
}

/// Draw red corner brackets at each corner of a rect (HUD framing).
pub fn corner_marks(painter: &egui::Painter, rect: Rect, length: f32, color: Color32) {
    bracket(painter, rect, length, color, 1.0);
}

pub fn bracket(
    painter: &egui::Painter,
    rect: Rect,
    length: f32,
    color: Color32,
    width: f32,
) {
    let stroke = Stroke::new(width, color);
    let (l, r, t, b) = (rect.left(), rect.right(), rect.top(), rect.bottom());
    let l = length.min(rect.width() * 0.4);
    painter.line_segment([egui::pos2(l, t), egui::pos2(l + length, t)], stroke);
    painter.line_segment([egui::pos2(l, t), egui::pos2(l, t + length)], stroke);
    painter.line_segment([egui::pos2(r - length, t), egui::pos2(r, t)], stroke);
    painter.line_segment([egui::pos2(r, t), egui::pos2(r, t + length)], stroke);
    painter.line_segment([egui::pos2(l, b - length), egui::pos2(l, b)], stroke);
    painter.line_segment([egui::pos2(l, b), egui::pos2(l + length, b)], stroke);
    painter.line_segment([egui::pos2(r - length, b), egui::pos2(r, b)], stroke);
    painter.line_segment([egui::pos2(r, b - length), egui::pos2(r, b)], stroke);
}

/// Hairline rectangle, no fill, sharp corners.
pub fn wireframe_panel(painter: &egui::Painter, rect: Rect, color: Color32) {
    painter.rect_stroke(rect, Rounding::ZERO, Stroke::new(1.0_f32, color));
}

/// Instrument plate: hairline border, subtle top highlight, tick notches.
pub fn plate(painter: &egui::Painter, rect: Rect, fill: Color32, stroke: Color32) {
    painter.rect_filled(rect, Rounding::ZERO, fill);
    painter.rect_stroke(rect, Rounding::ZERO, Stroke::new(1.0_f32, stroke));
    // Top-left tick cluster reads as machined metal.
    let t = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(17, 24, 39, 26));
    for i in 0..4 {
        let x = rect.left() + 6.0 + i as f32 * 4.0;
        painter.line_segment([egui::pos2(x, rect.top()), egui::pos2(x, rect.top() + 3.0)], t);
    }
}

/// Glass panel: translucent fill, hairline edge, corner brackets.
pub fn glass_panel(painter: &egui::Painter, rect: Rect, active: bool) {
    let edge = if active { PRIMARY_RED } else { BORDER_STRONG };
    painter.rect_filled(rect, Rounding::ZERO, PANEL_GLASS());
    painter.rect_stroke(rect, Rounding::ZERO, Stroke::new(1.0_f32, edge));
    corner_marks(painter, rect, 10.0, edge);
}

/// Panel header bar: micro-caps title, hairline underline, index ticks.
pub fn panel_header(
    painter: &egui::Painter,
    rect: Rect,
    title: &str,
    font_id: FontId,
    active: bool,
) {
    let accent = if active { PRIMARY_RED } else { INK_SOFT };
    painter.rect_filled(rect, Rounding::ZERO, SURFACE);
    let line = Rect::from_min_size(
        egui::pos2(rect.left(), rect.bottom() - 1.0),
        egui::vec2(rect.width(), 1.0),
    );
    painter.rect_filled(line, Rounding::ZERO, if active { PRIMARY_RED } else { HAIR });

    let galley = painter.layout_no_wrap(title.to_owned(), font_id, accent);
    painter.galley(
        egui::pos2(rect.left() + 8.0, rect.center().y - galley.size().y * 0.5),
        galley,
        accent,
    );

    // Right-hand instrument ticks.
    let mut x = rect.right() - 8.0;
    for _ in 0..3 {
        painter.line_segment(
            [egui::pos2(x, rect.center().y - 3.0), egui::pos2(x, rect.center().y + 3.0)],
            Stroke::new(1.0_f32, if active { PRIMARY_RED } else { FAINT }),
        );
        x -= 4.0;
    }
}

/// Tick-mark ruler along a horizontal line.
pub fn tick_ruler(painter: &egui::Painter, x_start: f32, x_end: f32, y: f32, color: Color32) {
    let stroke = Stroke::new(1.0_f32, color);
    let mut x = x_start;
    while x <= x_end {
        let i = x as i32;
        if i % 50 == 0 {
            painter.line_segment([egui::pos2(x, y - 7.0), egui::pos2(x, y)], stroke);
        } else if i % 10 == 0 {
            painter.line_segment(
                [egui::pos2(x, y - 3.0), egui::pos2(x, y)],
                Stroke::new(1.0_f32, color.gamma_multiply(0.7)),
            );
        }
        x += 5.0;
    }
}

/// Faint grid overlay.
pub fn grid_overlay(painter: &egui::Painter, rect: Rect, step: f32, color: Color32) {
    if step < 3.0 {
        return;
    }
    let stroke = Stroke::new(1.0_f32, color);
    let mut x = rect.left() - rect.left() % step;
    while x <= rect.right() {
        painter.line_segment([egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())], stroke);
        x += step;
    }
    let mut y = rect.top() - rect.top() % step;
    while y <= rect.bottom() {
        painter.line_segment([egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)], stroke);
        y += step;
    }
}

/// Legacy tool chip (kept for compatibility). Prefer `icons` + `icon_button`.
pub fn tool_chip(ui: &mut egui::Ui, icon: &str, label: &str, selected: bool) -> egui::Response {
    let desired = egui::vec2(72.0, 58.0);
    let (rect, response) = ui.allocate_exact_size(desired, egui::Sense::click());
    let fill = if selected {
        PRIMARY_RED
    } else if response.hovered() {
        PRIMARY_RED_SOFT
    } else {
        SURFACE_RAISED
    };
    let edge = if selected {
        PRIMARY_RED_DARK
    } else if response.hovered() {
        PRIMARY_RED
    } else {
        BORDER
    };
    ui.painter().rect_filled(rect, Rounding::ZERO, fill);
    ui.painter().rect_stroke(rect, Rounding::ZERO, Stroke::new(1.0_f32, edge));
    if selected {
        corner_marks(ui.painter(), rect, 6.0, PRIMARY_RED_DARK);
    }
    let icon_galley = ui
        .ctx()
        .fonts(|f| f.layout_no_wrap(icon.to_owned(), mono(18.0), if selected { Color32::WHITE } else { INK }));
    ui.painter().galley(
        egui::pos2(
            rect.center().x - icon_galley.size().x * 0.5,
            rect.top() + 9.0,
        ),
        icon_galley,
        if selected { Color32::WHITE } else { INK },
    );
    let label_galley = ui.ctx().fonts(|f| {
        f.layout_no_wrap(label.to_owned(), mono(8.5), if selected { Color32::WHITE } else { MUTED })
    });
    ui.painter().galley(
        egui::pos2(
            rect.center().x - label_galley.size().x * 0.5,
            rect.bottom() - 15.0,
        ),
        label_galley,
        if selected { Color32::WHITE } else { MUTED },
    );
    response
}

/// Compact HUD pill: hairline border, micro caps, optional signal dot.
pub fn hud_pill(ui: &mut egui::Ui, label: &str, active: bool) -> egui::Response {
    let galley = ui
        .ctx()
        .fonts(|f| f.layout_no_wrap(label.to_owned(), micro(), INK));
    let size = galley.size() + egui::vec2(12.0, 8.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    let (fill, edge, text) = if active {
        (PRIMARY_RED_SOFT, PRIMARY_RED, PRIMARY_RED_DARK)
    } else {
        (SURFACE_RAISED, BORDER, MUTED)
    };
    ui.painter().rect_filled(rect, Rounding::ZERO, fill);
    ui.painter().rect_stroke(rect, Rounding::ZERO, Stroke::new(1.0_f32, edge));
    ui.painter().galley(
        egui::pos2(rect.left() + 6.0, rect.center().y - galley.size().y * 0.5),
        galley,
        text,
    );
    response
}

/// Agent activity pulse.
pub fn agent_glow(painter: &egui::Painter, center: Pos2, radius: f32, phase: f32, color: Color32) {
    let alpha = (40.0 + 40.0 * phase.sin()).max(0.0) as u8;
    let glow = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha);
    painter.circle_filled(center, radius * (1.0 + 0.15 * phase.sin()), glow);
    painter.circle_stroke(
        center,
        radius * (1.0 + 0.2 * phase.sin()),
        Stroke::new(1.0_f32, color),
    );
}

/// Small status LED with halo.
pub fn led(painter: &egui::Painter, center: Pos2, on: bool, color: Color32) {
    if on {
        painter.circle_filled(center, 5.0, Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 36));
        painter.circle_filled(center, 2.2, color);
    } else {
        painter.circle_stroke(center, 2.2, Stroke::new(1.0_f32, FAINT));
    }
}

pub fn red_alpha(alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(PRIMARY_RED.r(), PRIMARY_RED.g(), PRIMARY_RED.b(), alpha)
}

pub fn ink_alpha(alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(17, 24, 39, alpha)
}

pub fn grid() -> Color32 {
    Color32::from_rgba_unmultiplied(17, 24, 39, 14)
}

/// Subtle diagonal hatch used on header strips and empty states.
pub fn hatch(painter: &egui::Painter, rect: Rect, step: f32, color: Color32) {
    if step < 2.0 {
        return;
    }
    let stroke = Stroke::new(1.0_f32, color);
    let mut x = rect.left() - rect.height();
    while x < rect.right() {
        let a = egui::pos2(x, rect.bottom());
        let b = egui::pos2(x + rect.height(), rect.top());
        // Clip by intersecting with the rect via a simple painter clip.
        let clipped = painter.with_clip_rect(rect);
        clipped.line_segment([a, b], stroke);
        x += step;
    }
}

/// One-pixel rules and separators.
pub fn hline(painter: &egui::Painter, rect: Rect, y: f32, color: Color32) {
    painter.line_segment(
        [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
        Stroke::new(1.0_f32, color),
    );
}

pub fn vline(painter: &egui::Painter, x: f32, y0: f32, y1: f32, color: Color32) {
    painter.line_segment(
        [egui::pos2(x, y0), egui::pos2(x, y1)],
        Stroke::new(1.0_f32, color),
    );
}

pub const PANEL_GAP: f32 = 4.0;
pub const RAIL_WIDTH: f32 = 52.0;
pub const INSPECTOR_WIDTH: f32 = 296.0;
pub const TOP_HEIGHT: f32 = 40.0;
pub const STATUS_HEIGHT: f32 = 22.0;

pub fn vec2(x: f32, y: f32) -> Vec2 {
    egui::vec2(x, y)
}
