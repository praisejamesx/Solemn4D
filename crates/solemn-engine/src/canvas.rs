use crate::stroke::Stroke;
use serde::{Deserialize, Serialize};

/// The drawing document. Strokes are stored in paint order (back to front).
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Canvas {
    pub strokes: Vec<Stroke>,
    #[serde(skip)]
    undo_stack: Vec<Vec<Stroke>>,
}

impl Canvas {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_stroke(&mut self, stroke: Stroke) {
        self.undo_stack.push(self.strokes.clone());
        self.strokes.push(stroke);
    }

    pub fn undo(&mut self) -> bool {
        if let Some(prev) = self.undo_stack.pop() {
            self.strokes = prev;
            true
        } else {
            false
        }
    }

    pub fn clear(&mut self) {
        if self.strokes.is_empty() {
            return;
        }
        self.undo_stack.push(self.strokes.clone());
        self.strokes.clear();
    }

    pub fn len(&self) -> usize {
        self.strokes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.strokes.is_empty()
    }

    /// Export the document to SVG. Vector-first means comics stay crisp at any size.
    pub fn to_svg(&self, width: f32, height: f32, background: &str) -> String {
        let mut svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}">"#
        );
        svg.push_str(&format!(
            r#"<rect width="100%" height="100%" fill="{background}"/>"#
        ));

        for stroke in &self.strokes {
            let points = stroke.smoothed();
            if points.len() < 2 {
                continue;
            }

            let mut path = String::new();
            for (i, p) in points.iter().enumerate() {
                if i == 0 {
                    path.push_str(&format!("M {:.2} {:.2}", p.x, p.y));
                } else {
                    path.push_str(&format!(" L {:.2} {:.2}", p.x, p.y));
                }
            }

            let [r, g, b, a] = stroke.color;
            svg.push_str(&format!(
                r#"<path d="{path}" fill="none" stroke="rgba({},{},{},{:.3})" stroke-width="{:.2}" stroke-linecap="round" stroke-linejoin="round"/>"#,
                (r.clamp(0.0, 1.0) * 255.0) as u8,
                (g.clamp(0.0, 1.0) * 255.0) as u8,
                (b.clamp(0.0, 1.0) * 255.0) as u8,
                a.clamp(0.0, 1.0),
                stroke.width
            ));
        }

        svg.push_str("</svg>");
        svg
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stroke::{BrushType, Point};

    fn stroke(color: [f32; 4]) -> Stroke {
        let mut stroke = Stroke::new(color, 2.0, BrushType::Ink);
        stroke.push(Point::new(0.0, 0.0));
        stroke.push(Point::new(10.0, 10.0));
        stroke
    }

    #[test]
    fn undo_restores_previous_stroke_state() {
        let mut canvas = Canvas::new();
        canvas.add_stroke(stroke([0.0, 1.0, 1.0, 1.0]));
        assert_eq!(canvas.len(), 1);

        canvas.add_stroke(stroke([1.0, 0.0, 1.0, 1.0]));
        assert_eq!(canvas.len(), 2);

        assert!(canvas.undo());
        assert_eq!(canvas.len(), 1);
        assert!(canvas.undo());
        assert_eq!(canvas.len(), 0);
        assert!(!canvas.undo());
    }

    #[test]
    fn svg_export_contains_stroke_path() {
        let mut canvas = Canvas::new();
        canvas.add_stroke(stroke([0.0, 1.0, 1.0, 1.0]));

        let svg = canvas.to_svg(800.0, 600.0, "#070b10");
        assert!(svg.starts_with("<svg"));
        assert!(svg.contains("<path"));
        assert!(svg.ends_with("</svg>"));
    }
}
