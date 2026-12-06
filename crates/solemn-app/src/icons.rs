//! Hand-drawn vector icon set. No font glyphs, no emoji: every mark is made
//! from lines and arcs on a 24×24 instrument grid so it stays crisp at
//! 14–20 px and can be tinted per state.

use eframe::egui::{self, Color32, Pos2, Rect, Stroke};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Brand,
    Cursor,
    Pen,
    Eraser,
    Line,
    Rect,
    Ellipse,
    Text,
    Hand,
    Panel,
    Perspective,
    Halftone,
    Burst,
    Bubble,
    Undo,
    Redo,
    New,
    Open,
    Save,
    Export,
    Grid,
    ZoomIn,
    ZoomOut,
    Fit,
    Layers,
    Spark,
    Command,
    Eye,
    EyeOff,
    Lock,
    Trash,
    Plus,
    ChevronDown,
    Close,
    Settings,
    Play,
    Wand,
    Nodes,
    Ruler,
    Mask,
    Move,
    Search,
    Terminal,
    Image,
    Palette,
    Brush,
    Target,
    Crosshair,
    FlipH,
    FlipV,
    Duplicate,
    Split,
    Merge,
    Wire,
}

/// Draw `icon` centred in `rect`, using a 24-unit design grid.
pub fn draw(painter: &egui::Painter, rect: Rect, icon: Icon, color: Color32, weight: f32) {
    let s = rect.width().min(rect.height()) / 24.0;
    let o = rect.center() - egui::vec2(12.0 * s, 12.0 * s);
    let p = |x: f32, y: f32| egui::pos2(o.x + x * s, o.y + y * s);
    let st = Stroke::new(weight.max(0.75), color);
    let thin = Stroke::new((weight * 0.72).max(0.6), color);
    let line = |a: Pos2, b: Pos2| painter.line_segment([a, b], st);
    let poly = |pts: Vec<Pos2>| painter.add(egui::Shape::line(pts, st));
    let closed = |pts: Vec<Pos2>| painter.add(egui::Shape::closed_line(pts, st));
    let dot = |c: Pos2, r: f32| painter.circle_filled(c, r * s, color);
    let circle = |c: Pos2, r: f32| painter.circle_stroke(c, r * s, st);

    match icon {
        Icon::Brand => {
            // Chamfered instrument plate with a central datum reticle.
            poly(vec![
                p(4.0, 7.0),
                p(7.0, 4.0),
                p(17.0, 4.0),
                p(20.0, 7.0),
                p(20.0, 17.0),
                p(17.0, 20.0),
                p(7.0, 20.0),
                p(4.0, 17.0),
                p(4.0, 7.0),
            ]);
            line(p(12.0, 7.0), p(12.0, 17.0));
            line(p(8.0, 12.0), p(16.0, 12.0));
            dot(p(12.0, 12.0), 1.5);
        }
        Icon::Cursor => {
            closed(vec![p(6.0, 3.0), p(6.0, 18.5), p(10.0, 14.5), p(13.0, 20.5), p(15.5, 19.0), p(12.6, 13.4), p(18.0, 13.0)]);
        }
        Icon::Pen => {
            poly(vec![p(5.0, 19.0), p(7.0, 12.0), p(16.0, 3.0), p(21.0, 8.0), p(12.0, 17.0), p(5.0, 19.0)]);
            line(p(7.0, 12.0), p(12.0, 17.0));
            line(p(16.0, 3.0), p(21.0, 8.0));
            dot(p(6.5, 17.5), 1.1);
        }
        Icon::Eraser => {
            closed(vec![p(4.0, 15.0), p(13.0, 5.0), p(20.0, 11.0), p(12.0, 19.0), p(5.0, 19.0)]);
            line(p(8.5, 9.5), p(15.5, 15.5));
            line(p(4.0, 21.0), p(21.0, 21.0));
        }
        Icon::Line => {
            line(p(5.0, 19.0), p(19.0, 5.0));
            dot(p(5.0, 19.0), 1.2);
            dot(p(19.0, 5.0), 1.2);
        }
        Icon::Rect => {
            painter.rect_stroke(Rect::from_min_max(p(4.0, 5.0), p(20.0, 19.0)), egui::Rounding::ZERO, st);
        }
        Icon::Ellipse => {
            painter.circle_stroke(p(12.0, 12.0), 7.5 * s, st);
        }
        Icon::Text => {
            line(p(5.0, 5.0), p(19.0, 5.0));
            line(p(12.0, 5.0), p(12.0, 19.5));
            line(p(8.5, 19.5), p(15.5, 19.5));
        }
        Icon::Hand => {
            // Four fingers + thumb.
            for (x, top) in [(7.0, 10.0), (10.0, 6.0), (13.0, 7.0), (16.0, 9.0)] {
                line(p(x, 20.0), p(x, top));
                circle(p(x, top), 1.1);
            }
            poly(vec![p(5.0, 20.0), p(5.0, 14.0), p(7.0, 13.0)]);
            line(p(5.0, 20.0), p(17.5, 20.0));
            line(p(17.5, 20.0), p(18.5, 15.0));
        }
        Icon::Panel => {
            painter.rect_stroke(Rect::from_min_max(p(3.0, 4.0), p(21.0, 20.0)), egui::Rounding::ZERO, st);
            line(p(12.0, 4.0), p(12.0, 20.0));
            line(p(3.0, 12.0), p(12.0, 12.0));
            line(p(12.0, 14.0), p(21.0, 14.0));
        }
        Icon::Perspective => {
            line(p(3.0, 20.0), p(21.0, 20.0));
            line(p(3.0, 20.0), p(11.0, 6.0));
            line(p(21.0, 20.0), p(13.0, 6.0));
            line(p(4.0, 14.0), p(20.0, 14.0));
            line(p(6.0, 9.0), p(18.0, 9.0));
        }
        Icon::Halftone => {
            for row in 0..3 {
                for col in 0..3 {
                    let r = 1.7 - (row as f32 + col as f32) * 0.18;
                    dot(p(7.0 + col as f32 * 5.0, 7.0 + row as f32 * 5.0), r.max(0.6));
                }
            }
        }
        Icon::Burst => {
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.0;
                line(p(12.0, 12.0), p(12.0 + a.cos() * 8.5, 12.0 + a.sin() * 8.5));
            }
            dot(p(12.0, 12.0), 2.0);
        }
        Icon::Bubble => {
            closed(vec![p(4.0, 6.0), p(17.0, 6.0), p(20.0, 9.0), p(20.0, 14.0), p(9.0, 14.0), p(6.0, 19.0), p(6.0, 14.0), p(4.0, 12.0)]);
        }
        Icon::Undo => {
            poly(vec![p(7.0, 8.0), p(3.5, 12.0), p(7.0, 16.0)]);
            poly(vec![p(3.5, 12.0), p(14.0, 12.0), p(18.0, 14.5), p(19.0, 18.0)]);
        }
        Icon::Redo => {
            poly(vec![p(17.0, 8.0), p(20.5, 12.0), p(17.0, 16.0)]);
            poly(vec![p(20.5, 12.0), p(10.0, 12.0), p(6.0, 14.5), p(5.0, 18.0)]);
        }
        Icon::New => {
            poly(vec![p(6.0, 3.5), p(14.0, 3.5), p(19.0, 8.5), p(19.0, 20.5), p(6.0, 20.5), p(6.0, 3.5)]);
            poly(vec![p(14.0, 3.5), p(14.0, 8.5), p(19.0, 8.5)]);
            line(p(12.5, 12.0), p(12.5, 17.0));
            line(p(10.0, 14.5), p(15.0, 14.5));
        }
        Icon::Open => {
            poly(vec![p(3.0, 7.0), p(10.0, 7.0), p(12.0, 9.5), p(21.0, 9.5)]);
            poly(vec![p(3.0, 7.0), p(3.0, 19.0), p(20.0, 19.0), p(21.0, 9.5)]);
        }
        Icon::Save => {
            poly(vec![p(4.0, 4.0), p(18.0, 4.0), p(20.0, 6.0), p(20.0, 20.0), p(4.0, 20.0)]);
            painter.rect_stroke(Rect::from_min_max(p(8.0, 4.0), p(16.0, 10.0)), egui::Rounding::ZERO, thin);
            painter.rect_stroke(Rect::from_min_max(p(7.0, 13.0), p(17.0, 20.0)), egui::Rounding::ZERO, thin);
        }
        Icon::Export => {
            line(p(12.0, 3.5), p(12.0, 14.5));
            poly(vec![p(8.0, 7.5), p(12.0, 3.5), p(16.0, 7.5)]);
            poly(vec![p(4.0, 13.0), p(4.0, 20.0), p(20.0, 20.0), p(20.0, 13.0)]);
        }
        Icon::Grid => {
            painter.rect_stroke(Rect::from_min_max(p(4.0, 4.0), p(20.0, 20.0)), egui::Rounding::ZERO, st);
            line(p(9.3, 4.0), p(9.3, 20.0));
            line(p(14.6, 4.0), p(14.6, 20.0));
            line(p(4.0, 9.3), p(20.0, 9.3));
            line(p(4.0, 14.6), p(20.0, 14.6));
        }
        Icon::ZoomIn => {
            circle(p(10.5, 10.5), 6.0);
            line(p(15.0, 15.0), p(20.0, 20.0));
            line(p(7.5, 10.5), p(13.5, 10.5));
            line(p(10.5, 7.5), p(10.5, 13.5));
        }
        Icon::ZoomOut => {
            circle(p(10.5, 10.5), 6.0);
            line(p(15.0, 15.0), p(20.0, 20.0));
            line(p(7.5, 10.5), p(13.5, 10.5));
        }
        Icon::Fit => {
            for (a, b, c) in [
                ((4.0, 9.0), (4.0, 4.0), (9.0, 4.0)),
                ((15.0, 4.0), (20.0, 4.0), (20.0, 9.0)),
                ((20.0, 15.0), (20.0, 20.0), (15.0, 20.0)),
                ((9.0, 20.0), (4.0, 20.0), (4.0, 15.0)),
            ] {
                line(p(a.0, a.1), p(b.0, b.1));
                line(p(b.0, b.1), p(c.0, c.1));
            }
            painter.rect_stroke(Rect::from_min_max(p(8.0, 8.0), p(16.0, 16.0)), egui::Rounding::ZERO, thin);
        }
        Icon::Layers => {
            poly(vec![p(12.0, 3.0), p(21.0, 8.0), p(12.0, 13.0), p(3.0, 8.0), p(12.0, 3.0)]);
            poly(vec![p(3.0, 12.0), p(12.0, 17.0), p(21.0, 12.0)]);
            poly(vec![p(3.0, 16.0), p(12.0, 21.0), p(21.0, 16.0)]);
        }
        Icon::Spark => {
            poly(vec![p(12.0, 2.5), p(14.0, 10.0), p(21.5, 12.0), p(14.0, 14.0), p(12.0, 21.5), p(10.0, 14.0), p(2.5, 12.0), p(10.0, 10.0), p(12.0, 2.5)]);
            dot(p(18.5, 5.5), 1.2);
        }
        Icon::Command => {
            circle(p(7.0, 7.0), 2.5);
            circle(p(17.0, 7.0), 2.5);
            circle(p(7.0, 17.0), 2.5);
            circle(p(17.0, 17.0), 2.5);
            line(p(9.5, 7.0), p(14.5, 7.0));
            line(p(9.5, 17.0), p(14.5, 17.0));
            line(p(7.0, 9.5), p(7.0, 14.5));
            line(p(17.0, 9.5), p(17.0, 14.5));
        }
        Icon::Eye => {
            poly(vec![p(2.5, 12.0), p(6.0, 8.0), p(12.0, 6.5), p(18.0, 8.0), p(21.5, 12.0), p(18.0, 16.0), p(12.0, 17.5), p(6.0, 16.0), p(2.5, 12.0)]);
            circle(p(12.0, 12.0), 3.0);
        }
        Icon::EyeOff => {
            poly(vec![p(2.5, 12.0), p(6.0, 8.0), p(12.0, 6.5), p(18.0, 8.0), p(21.5, 12.0)]);
            line(p(4.0, 20.0), p(20.0, 4.0));
        }
        Icon::Lock => {
            painter.rect_stroke(Rect::from_min_max(p(6.0, 10.0), p(18.0, 20.0)), egui::Rounding::ZERO, st);
            poly(vec![p(8.5, 10.0), p(8.5, 7.5), p(10.0, 5.5), p(12.0, 5.0), p(14.0, 5.5), p(15.5, 7.5), p(15.5, 10.0)]);
            dot(p(12.0, 15.0), 1.4);
        }
        Icon::Trash => {
            painter.rect_stroke(Rect::from_min_max(p(6.0, 7.0), p(18.0, 20.0)), egui::Rounding::ZERO, st);
            line(p(4.0, 7.0), p(20.0, 7.0));
            line(p(9.0, 7.0), p(9.0, 4.0));
            line(p(15.0, 7.0), p(15.0, 4.0));
            line(p(9.0, 4.0), p(15.0, 4.0));
            line(p(10.0, 11.0), p(10.0, 17.0));
            line(p(14.0, 11.0), p(14.0, 17.0));
        }
        Icon::Plus => {
            line(p(12.0, 5.0), p(12.0, 19.0));
            line(p(5.0, 12.0), p(19.0, 12.0));
        }
        Icon::ChevronDown => {
            poly(vec![p(7.0, 9.0), p(12.0, 15.0), p(17.0, 9.0)]);
        }
        Icon::Close => {
            line(p(6.0, 6.0), p(18.0, 18.0));
            line(p(18.0, 6.0), p(6.0, 18.0));
        }
        Icon::Settings => {
            // Slider bank reads more clearly than a tiny gear at 13 px.
            line(p(4.0, 7.0), p(20.0, 7.0));
            circle(p(9.0, 7.0), 1.7);
            line(p(4.0, 12.0), p(20.0, 12.0));
            circle(p(15.0, 12.0), 1.7);
            line(p(4.0, 17.0), p(20.0, 17.0));
            circle(p(7.0, 17.0), 1.7);
        }
        Icon::Play => {
            painter.add(egui::Shape::convex_polygon(
                vec![p(7.0, 4.0), p(20.0, 12.0), p(7.0, 20.0)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Wand => {
            line(p(4.0, 20.0), p(15.0, 9.0));
            poly(vec![p(14.0, 8.0), p(16.0, 10.0), p(18.0, 8.0), p(16.0, 6.0), p(14.0, 8.0)]);
            line(p(18.0, 3.0), p(18.0, 6.0));
            line(p(19.5, 4.5), p(16.5, 4.5));
        }
        Icon::Nodes => {
            circle(p(6.0, 6.0), 2.0);
            circle(p(18.0, 7.0), 2.0);
            circle(p(7.0, 18.0), 2.0);
            circle(p(18.0, 17.0), 2.0);
            line(p(8.0, 7.0), p(16.0, 7.0));
            line(p(6.5, 8.0), p(6.8, 16.0));
            line(p(18.0, 9.0), p(18.0, 15.0));
        }
        Icon::Ruler => {
            poly(vec![p(3.0, 16.0), p(16.0, 3.0), p(21.0, 8.0), p(8.0, 21.0)]);
            for i in 0..4 {
                let t = 2.0 + i as f32 * 2.5;
                line(p(t, 16.0 - i as f32 * 2.5), p(t + 3.0, 16.0 - i as f32 * 2.5 - 3.0));
            }
        }
        Icon::Mask => {
            poly(vec![p(3.0, 6.0), p(21.0, 6.0), p(21.0, 18.0), p(3.0, 18.0), p(3.0, 6.0)]);
            circle(p(12.0, 12.0), 4.0);
            for i in 0..3 {
                line(p(5.0, 20.0), p(9.0, 16.0 + i as f32 * 2.0));
            }
        }
        Icon::Move => {
            line(p(12.0, 3.0), p(12.0, 21.0));
            line(p(3.0, 12.0), p(21.0, 12.0));
            poly(vec![p(9.5, 5.5), p(12.0, 3.0), p(14.5, 5.5)]);
            poly(vec![p(9.5, 18.5), p(12.0, 21.0), p(14.5, 18.5)]);
            poly(vec![p(5.5, 9.5), p(3.0, 12.0), p(5.5, 14.5)]);
            poly(vec![p(18.5, 9.5), p(21.0, 12.0), p(18.5, 14.5)]);
        }
        Icon::Search => {
            circle(p(10.5, 10.5), 6.0);
            line(p(15.0, 15.0), p(20.5, 20.5));
        }
        Icon::Terminal => {
            painter.rect_stroke(Rect::from_min_max(p(3.0, 5.0), p(21.0, 19.0)), egui::Rounding::ZERO, st);
            poly(vec![p(6.5, 9.0), p(10.0, 12.0), p(6.5, 15.0)]);
            line(p(12.0, 15.0), p(17.0, 15.0));
        }
        Icon::Image => {
            painter.rect_stroke(Rect::from_min_max(p(3.0, 5.0), p(21.0, 19.0)), egui::Rounding::ZERO, st);
            circle(p(8.0, 9.0), 1.7);
            poly(vec![p(4.0, 17.0), p(9.0, 12.0), p(13.0, 16.0), p(16.0, 13.0), p(20.0, 17.0)]);
        }
        Icon::Palette => {
            poly(vec![p(12.0, 3.0), p(18.0, 5.0), p(21.0, 10.0), p(19.0, 16.0), p(13.0, 19.0), p(8.0, 18.0)]);
            circle(p(9.0, 7.5), 1.4);
            circle(p(15.0, 7.0), 1.4);
            circle(p(17.5, 12.0), 1.4);
            dot(p(12.0, 15.0), 1.4);
        }
        Icon::Brush => {
            line(p(4.0, 20.0), p(11.0, 13.0));
            poly(vec![p(10.0, 12.0), p(13.0, 9.0), p(16.0, 12.0), p(13.0, 15.0), p(10.0, 12.0)]);
            poly(vec![p(14.5, 7.5), p(17.0, 5.0), p(20.0, 8.0), p(17.5, 10.5)]);
        }
        Icon::Target => {
            circle(p(12.0, 12.0), 7.0);
            circle(p(12.0, 12.0), 3.0);
            dot(p(12.0, 12.0), 1.2);
        }
        Icon::Crosshair => {
            circle(p(12.0, 12.0), 5.0);
            line(p(12.0, 2.5), p(12.0, 7.0));
            line(p(12.0, 17.0), p(12.0, 21.5));
            line(p(2.5, 12.0), p(7.0, 12.0));
            line(p(17.0, 12.0), p(21.5, 12.0));
        }
        Icon::FlipH => {
            line(p(12.0, 3.0), p(12.0, 21.0));
            poly(vec![p(3.0, 17.0), p(9.0, 6.0), p(9.0, 17.0), p(3.0, 17.0)]);
            poly(vec![p(21.0, 17.0), p(15.0, 6.0), p(15.0, 17.0), p(21.0, 17.0)]);
        }
        Icon::FlipV => {
            line(p(3.0, 12.0), p(21.0, 12.0));
            poly(vec![p(6.0, 9.0), p(17.0, 3.0), p(17.0, 9.0), p(6.0, 9.0)]);
            poly(vec![p(6.0, 15.0), p(17.0, 21.0), p(17.0, 15.0), p(6.0, 15.0)]);
        }
        Icon::Duplicate => {
            painter.rect_stroke(Rect::from_min_max(p(3.0, 3.0), p(15.0, 15.0)), egui::Rounding::ZERO, st);
            painter.rect_stroke(Rect::from_min_max(p(9.0, 9.0), p(21.0, 21.0)), egui::Rounding::ZERO, st);
        }
        Icon::Split => {
            line(p(3.0, 12.0), p(21.0, 12.0));
            poly(vec![p(9.0, 6.0), p(3.0, 12.0), p(9.0, 18.0)]);
            poly(vec![p(15.0, 6.0), p(21.0, 12.0), p(15.0, 18.0)]);
        }
        Icon::Merge => {
            poly(vec![p(4.0, 7.0), p(9.0, 12.0), p(4.0, 17.0)]);
            line(p(9.0, 12.0), p(20.0, 12.0));
        }
        Icon::Wire => {
            circle(p(5.0, 12.0), 2.0);
            circle(p(19.0, 6.0), 2.0);
            circle(p(19.0, 18.0), 2.0);
            poly(vec![p(7.0, 12.0), p(13.0, 12.0), p(17.0, 7.0)]);
            poly(vec![p(13.0, 12.0), p(17.0, 17.0)]);
        }
    }
}
