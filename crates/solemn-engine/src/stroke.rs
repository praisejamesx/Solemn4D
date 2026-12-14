use serde::{Deserialize, Serialize};

use crate::character::CharacterColorRole;

/// A single sampled point on a drawing stroke.
///
/// Pressure, tilt, rotation and velocity are the inputs a real brush engine
/// uses to modulate width, opacity and tip orientation. A BCI or LLM can set
/// any of these directly; a tablet provides pressure/tilt; the lazy-brush
/// smoother computes velocity from point spacing.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
    /// 0..1 pressure. 0 = no contact, 1 = full press.
    pub pressure: f32,
    /// Tilt X/Y in radians from vertical. Affects brush tip orientation and
    /// width (calligraphic response).
    pub tilt_x: f32,
    pub tilt_y: f32,
    /// Brush tip rotation in radians. Overrides tilt-derived angle when set.
    pub rotation: f32,
    /// Velocity in pixels per second. Computed by the caller (or lazy brush).
    /// Used for velocity-based width modulation (faster = thinner/thicker).
    pub velocity: f32,
    /// Timestamp in seconds since stroke start. Used to compute velocity and
    /// to order points in a live session.
    pub timestamp: f32,
}

impl Point {
    pub fn new(x: f32, y: f32) -> Self {
        Self {
            x,
            y,
            pressure: 1.0,
            tilt_x: 0.0,
            tilt_y: 0.0,
            rotation: 0.0,
            velocity: 0.0,
            timestamp: 0.0,
        }
    }

    pub fn with_pressure(x: f32, y: f32, pressure: f32) -> Self {
        Self {
            x,
            y,
            pressure,
            tilt_x: 0.0,
            tilt_y: 0.0,
            rotation: 0.0,
            velocity: 0.0,
            timestamp: 0.0,
        }
    }

    /// Convenience: build a fully specified sample.
    pub fn sample(
        x: f32,
        y: f32,
        pressure: f32,
        tilt_x: f32,
        tilt_y: f32,
        rotation: f32,
        velocity: f32,
        timestamp: f32,
    ) -> Self {
        Self {
            x,
            y,
            pressure,
            tilt_x,
            tilt_y,
            rotation,
            velocity,
            timestamp,
        }
    }

    pub fn into_xy(self) -> [f32; 2] {
        [self.x, self.y]
    }
}

/// Brush families. The renderer decides how to shape a stroke based on this
/// plus the per-point samples (pressure, tilt, rotation, velocity).
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum BrushType {
    Ink,
    Pencil,
    Marker,
    Airbrush,
    Round,
    Flat,
    Chisel,
    GPen,
    MappingPen,
    Textured,
}

impl Default for BrushType {
    fn default() -> Self {
        BrushType::Ink
    }
}

impl BrushType {
    pub const ALL: [BrushType; 10] = [
        BrushType::Ink,
        BrushType::Pencil,
        BrushType::Marker,
        BrushType::Airbrush,
        BrushType::Round,
        BrushType::Flat,
        BrushType::Chisel,
        BrushType::GPen,
        BrushType::MappingPen,
        BrushType::Textured,
    ];

    pub fn label(self) -> &'static str {
        match self {
            BrushType::Ink => "INK",
            BrushType::Pencil => "PENCIL",
            BrushType::Marker => "MARKER",
            BrushType::Airbrush => "AIRBRUSH",
            BrushType::Round => "ROUND",
            BrushType::Flat => "FLAT",
            BrushType::Chisel => "CHISEL",
            BrushType::GPen => "G-PEN",
            BrushType::MappingPen => "MAPPING",
            BrushType::Textured => "TEXTURE",
        }
    }

    /// Whether this brush responds strongly to pressure (varies width a lot).
    pub fn pressure_sensitive(self) -> bool {
        matches!(
            self,
            BrushType::Ink
                | BrushType::Pencil
                | BrushType::GPen
                | BrushType::MappingPen
                | BrushType::Round
        )
    }

    /// Whether this brush responds to tilt (calligraphic width variation).
    pub fn tilt_sensitive(self) -> bool {
        matches!(
            self,
            BrushType::Flat | BrushType::Chisel | BrushType::GPen | BrushType::Marker
        )
    }

    /// Whether this brush responds to velocity (speed modulates width).
    pub fn velocity_sensitive(self) -> bool {
        matches!(
            self,
            BrushType::Ink | BrushType::Pencil | BrushType::GPen | BrushType::MappingPen
        )
    }
}

/// The physical tip of a brush. Determines the cross-section shape extruded
/// along the stroke path.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub enum BrushTip {
    /// Circular tip: constant width in all directions.
    Round,
    /// Elliptical tip: width varies with rotation (flat brush).
    Flat { aspect: f32 }, // width / height ratio, e.g. 4.0 for a flat chisel
    /// Chisel tip: angled flat brush, rotation determines the chisel angle.
    Chisel { angle: f32 }, // radians
    /// Textured tip: noise-modulated width (pencil/crayon feel).
    Textured { grain: f32 },
}

impl Default for BrushTip {
    fn default() -> Self {
        BrushTip::Round
    }
}

/// A stroke is a polyline plus its styling metadata.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Stroke {
    pub points: Vec<Point>,
    pub color: [f32; 4],
    pub width: f32,
    pub brush: BrushType,
    pub tip: BrushTip,
    /// Eraser strokes paint with the paper colour and use a flat cap so they
    /// can be exported faithfully as vector paths.
    #[serde(default)]
    pub erase: bool,
    /// 1.0 = normal brush taper, 0.0 = flat colour fill with hard ends.
    #[serde(default = "one")]
    pub taper: f32,
    /// 0..1 opacity multiplier applied on top of color alpha.
    #[serde(default = "one")]
    pub opacity: f32,
    #[serde(default)]
    pub character_id: Option<String>,
    #[serde(default)]
    pub character_color_role: Option<CharacterColorRole>,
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
            tip: BrushTip::Round,
            erase: false,
            taper: 1.0,
            opacity: 1.0,
            character_id: None,
            character_color_role: None,
        }
    }

    pub fn eraser(width: f32) -> Self {
        Self {
            points: Vec::new(),
            color: [1.0, 1.0, 1.0, 1.0],
            width,
            brush: BrushType::Ink,
            tip: BrushTip::Round,
            erase: true,
            taper: 1.0,
            opacity: 1.0,
            character_id: None,
            character_color_role: None,
        }
    }

    pub fn from_points(points: Vec<Point>, color: [f32; 4], width: f32, brush: BrushType) -> Self {
        Self {
            points,
            color,
            width,
            brush,
            tip: BrushTip::Round,
            erase: false,
            taper: 1.0,
            opacity: 1.0,
            character_id: None,
            character_color_role: None,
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
            let dt = (b.timestamp - a.timestamp).abs().max(0.001);
            let dist = ((b.x - a.x).powi(2) + (b.y - a.y).powi(2)).sqrt();
            let velocity = dist / dt;
            let mid = Point::sample(
                (a.x + b.x) * 0.5,
                (a.y + b.y) * 0.5,
                (a.pressure + b.pressure) * 0.5,
                (a.tilt_x + b.tilt_x) * 0.5,
                (a.tilt_y + b.tilt_y) * 0.5,
                (a.rotation + b.rotation) * 0.5,
                velocity,
                (a.timestamp + b.timestamp) * 0.5,
            );
            out.push(mid);
            out.push(b);
        }
        out
    }
}
