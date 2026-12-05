use serde::{Deserialize, Serialize};

/// A single sampled point on a drawing stroke.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
    pub pressure: f32,
}

impl Point {
    pub fn new(x: f32, y: f32) -> Self {
        Self {
            x,
            y,
            pressure: 1.0,
        }
    }

    pub fn with_pressure(x: f32, y: f32, pressure: f32) -> Self {
        Self { x, y, pressure }
    }
}

/// Brush families. The renderer decides how to shape a stroke based on this.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum BrushType {
    Ink,
    Pencil,
    Marker,
    Airbrush,
}

impl Default for BrushType {
    fn default() -> Self {
        BrushType::Ink
    }
}

impl BrushType {
    pub const ALL: [BrushType; 4] = [
        BrushType::Ink,
        BrushType::Pencil,
        BrushType::Marker,
        BrushType::Airbrush,
    ];

    pub fn label(self) -> &'static str {
        match self {
            BrushType::Ink => "INK",
            BrushType::Pencil => "PENCIL",
            BrushType::Marker => "MARKER",
            BrushType::Airbrush => "AIRBRUSH",
        }
    }
}

/// A stroke is a polyline plus its styling metadata.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Stroke {
    pub points: Vec<Point>,
    pub color: [f32; 4],
    pub width: f32,
    pub brush: BrushType,
    /// Eraser strokes paint with the paper colour and use a flat cap so they
    /// can be exported faithfully as vector paths.
    #[serde(default)]
    pub erase: bool,
    /// 1.0 = normal brush taper, 0.0 = flat colour fill with hard ends.
    #[serde(default = "one")]
    pub taper: f32,
}

fn one() -> f32 {
    1.0
}

impl Stroke {
    pub fn new(color: [f32; 4], width: f32, brush: BrushType) -> Self {
        Self {
            points: Vec::new(),
            color,
            width,
            brush,
            erase: false,
            taper: 1.0,
        }
    }

    pub fn eraser(width: f32) -> Self {
        Self {
            points: Vec::new(),
            color: [1.0, 1.0, 1.0, 1.0],
            width,
            brush: BrushType::Ink,
            erase: true,
            taper: 1.0,
        }
    }

    pub fn from_points(points: Vec<Point>, color: [f32; 4], width: f32, brush: BrushType) -> Self {
        Self {
            points,
            color,
            width,
            brush,
            erase: false,
            taper: 1.0,
        }
    }

    pub fn bounds(&self) -> Option<(f32, f32, f32, f32)> {
        let first = self.points.first()?;
        let mut min_x = first.x;
        let mut min_y = first.y;
        let mut max_x = first.x;
        let mut max_y = first.y;
        for p in &self.points {
            min_x = min_x.min(p.x);
            min_y = min_y.min(p.y);
            max_x = max_x.max(p.x);
            max_y = max_y.max(p.y);
        }
        Some((min_x, min_y, max_x - min_x, max_y - min_y))
    }

    pub fn push(&mut self, point: Point) {
        self.points.push(point);
    }

    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    /// Smooth the stroke by inserting midpoints (cheap Catmull-Rom-ish pass).
    pub fn smoothed(&self) -> Vec<Point> {
        if self.points.len() < 3 {
            return self.points.clone();
        }
        let mut out = Vec::with_capacity(self.points.len() * 2);
        out.push(self.points[0]);
        for window in self.points.windows(2) {
            let a = window[0];
            let b = window[1];
            let mid = Point::with_pressure(
                (a.x + b.x) * 0.5,
                (a.y + b.y) * 0.5,
                (a.pressure + b.pressure) * 0.5,
            );
            out.push(mid);
            out.push(b);
        }
        out
    }
}
