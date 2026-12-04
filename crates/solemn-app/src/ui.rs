//! Reusable canvas drawing utilities.

use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2};

pub fn draw_grid(painter: &egui::Painter, rect: Rect, spacing: f32, color: Color32) {
    if spacing < 3.0 {
        return;
    }
    let stroke = Stroke::new(1.0_f32, color);

    let mut x = rect.left();
    while x <= rect.right() {
        painter.line_segment([egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())], stroke);
        x += spacing;
    }

    let mut y = rect.top();
    while y <= rect.bottom() {
        painter.line_segment([egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)], stroke);
        y += spacing;
    }
}

pub fn ellipse_points(center: Pos2, radius: Vec2, segments: usize) -> Vec<Pos2> {
    let mut points = Vec::with_capacity(segments);
    for i in 0..segments {
        let angle = i as f32 * std::f32::consts::TAU / segments as f32;
        points.push(egui::pos2(
            center.x + radius.x * angle.cos(),
            center.y + radius.y * angle.sin(),
        ));
    }
    points
}

pub fn draw_ellipse(
    painter: &egui::Painter,
    rect: Rect,
    fill: Option<Color32>,
    stroke: Stroke,
) {
    let center = rect.center();
    let radius = rect.size() * 0.5;
    let points = ellipse_points(center, radius, 64);
    if let Some(fill) = fill {
        painter.add(egui::Shape::convex_polygon(
            points.clone(),
            fill,
            Stroke::NONE,
        ));
    }
    painter.add(egui::Shape::closed_line(points, stroke));
}

pub fn draw_shout(
    painter: &egui::Painter,
    rect: Rect,
    fill: Option<Color32>,
    stroke: Stroke,
) {
    let center = rect.center();
    let radius = rect.size() * 0.5;
    let mut points = Vec::with_capacity(28);
    for i in 0..28 {
        let angle = i as f32 * std::f32::consts::TAU / 28.0;
        let scale = if i % 2 == 0 { 1.0 } else { 1.13 };
        points.push(egui::pos2(
            center.x + radius.x * scale * angle.cos(),
            center.y + radius.y * scale * angle.sin(),
        ));
    }
    if let Some(fill) = fill {
        painter.add(egui::Shape::convex_polygon(
            points.clone(),
            fill,
            Stroke::NONE,
        ));
    }
    painter.add(egui::Shape::closed_line(points, stroke));
}

/// Break text into lines that fit a character budget (monospace estimate).
pub fn wrap_text(input: &str, max_chars: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for raw in input.split('\n') {
        let mut current = String::new();
        for word in raw.split_whitespace() {
            if current.is_empty() {
                current.push_str(word);
            } else if current.chars().count() + 1 + word.chars().count() <= max_chars {
                current.push(' ');
                current.push_str(word);
            } else {
                lines.push(current);
                current = word.to_string();
            }
        }
        lines.push(current);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}
