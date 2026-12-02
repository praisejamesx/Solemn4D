//! Reusable drawing utilities.

use eframe::egui::{self, Color32};

pub fn draw_grid(
    painter: &egui::Painter,
    rect: egui::Rect,
    spacing: f32,
    color: Color32,
) {
    let stroke = egui::Stroke::new(1.0_f32, color);

    let mut x = rect.left();
    while x <= rect.right() {
        painter.line_segment(
            [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
            stroke,
        );
        x += spacing;
    }

    let mut y = rect.top();
    while y <= rect.bottom() {
        painter.line_segment(
            [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
            stroke,
        );
        y += spacing;
    }
}