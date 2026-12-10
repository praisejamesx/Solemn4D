//! Solemn4D drawing kernel.
//!
//! This is the finite generative grammar behind the infinite comic surface.
//! Agents describe intent — a limb chain, a hatched shadow, a radial impact,
//! a composed figure — and the kernel resolves it into pressure-tapered vector
//! strokes that the live canvas and exporters render natively.
//!
//! The philosophy encoded here: a drawing is not pixels, it is a *selective
//! pressure field*. We spend geometry only where the visual cortex needs an
//! edge, a fold, a shadow terminator or a rhythm line, and omit the rest.

use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::stroke::{BrushType, Point, Stroke};

// ── Scalar geometry ─────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct V2 {
    pub x: f32,
    pub y: f32,
}

impl V2 {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
    pub fn zero() -> Self {
        Self { x: 0.0, y: 0.0 }
    }
    pub fn from(a: [f32; 2]) -> Self {
        Self { x: a[0], y: a[1] }
    }
    fn add(self, o: V2) -> V2 {
        V2::new(self.x + o.x, self.y + o.y)
    }
    fn sub(self, o: V2) -> V2 {
        V2::new(self.x - o.x, self.y - o.y)
    }
    fn mul(self, s: f32) -> V2 {
        V2::new(self.x * s, self.y * s)
    }
    fn lerp(self, o: V2, t: f32) -> V2 {
        V2::new(self.x + (o.x - self.x) * t, self.y + (o.y - self.y) * t)
    }
    fn len(self) -> f32 {
        (self.x * self.x + self.y * self.y).sqrt()
    }
    fn norm(self) -> V2 {
        let l = self.len().max(1e-5);
        V2::new(self.x / l, self.y / l)
    }
    fn perp(self) -> V2 {
        V2::new(-self.y, self.x)
    }
    fn dist(self, o: V2) -> f32 {
        self.sub(o).len()
    }
}

/// Deterministic hash → -1..1. Used for organic wobble, never for layout.
fn hash(i: usize, seed: f32) -> f32 {
    let x = (i as f32 * 12.9898 + seed * 78.233).sin() * 43758.5453;
    (x - x.floor()) * 2.0 - 1.0
}

// ── Curves ──────────────────────────────────────────────────────────────

pub fn catmull_rom(points: &[V2], samples: usize) -> Vec<V2> {
    if points.len() < 2 {
        return points.to_vec();
    }
    let samples = samples.max(2);
    let n = points.len();
    let mut out = Vec::with_capacity((n - 1) * samples + 1);
    for i in 0..n - 1 {
        let p0 = if i == 0 { points[0] } else { points[i - 1] };
        let p1 = points[i];
        let p2 = points[i + 1];
        let p3 = if i + 2 < n { points[i + 2] } else { points[i + 1] };
        for s in 0..samples {
            let t = s as f32 / samples as f32;
            let t2 = t * t;
            let t3 = t2 * t;
            let x = 0.5
                * ((2.0 * p1.x)
                    + (-p0.x + p2.x) * t
                    + (2.0 * p0.x - 5.0 * p1.x + 4.0 * p2.x - p3.x) * t2
                    + (-p0.x + 3.0 * p1.x - 3.0 * p2.x + p3.x) * t3);
            let y = 0.5
                * ((2.0 * p1.y)
                    + (-p0.y + p2.y) * t
                    + (2.0 * p0.y - 5.0 * p1.y + 4.0 * p2.y - p3.y) * t2
                    + (-p0.y + 3.0 * p1.y - 3.0 * p2.y + p3.y) * t3);
            out.push(V2::new(x, y));
        }
    }
    out.push(*points.last().unwrap());
    out
}

pub fn cubic_bezier(p0: V2, p1: V2, p2: V2, p3: V2, samples: usize) -> Vec<V2> {
    let samples = samples.max(2);
    (0..=samples)
        .map(|i| {
            let t = i as f32 / samples as f32;
            let mt = 1.0 - t;
            p0.mul(mt * mt * mt)
                .add(p1.mul(3.0 * mt * mt * t))
                .add(p2.mul(3.0 * mt * t * t))
                .add(p3.mul(t * t * t))
        })
        .collect()
}

pub fn resample(points: &[V2], step: f32) -> Vec<V2> {
    if points.len() < 2 {
        return points.to_vec();
    }
    let step = step.max(0.25);
    let mut out = vec![points[0]];
    let mut carry = 0.0_f32;
    for w in points.windows(2) {
        let (a, b) = (w[0], w[1]);
        let seg = a.dist(b);
        if seg < 1e-4 {
            continue;
        }
        let dir = b.sub(a).mul(1.0 / seg);
        let mut d = step - carry;
        while d <= seg {
            out.push(a.add(dir.mul(d)));
            d += step;
        }
        carry = (seg - (d - step)).max(0.0);
    }
    if let Some(last) = points.last() {
        if out.last().map(|p| p.dist(*last) > 0.5).unwrap_or(true) {
            out.push(*last);
        }
    }
    out
}

pub fn ellipse_points(center: V2, rx: f32, ry: f32, rotation_deg: f32, segments: usize) -> Vec<V2> {
    let rot = rotation_deg.to_radians();
    let (s, c) = rot.sin_cos();
    (0..segments.max(8))
        .map(|i| {
            let a = i as f32 * std::f32::consts::TAU / segments.max(8) as f32;
            let x = rx * a.cos();
            let y = ry * a.sin();
            V2::new(center.x + x * c - y * s, center.y + x * s + y * c)
        })
        .collect()
}

// ── Style ───────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Style {
    pub color: [f32; 4],
    pub width: f32,
    pub brush: BrushType,
    pub taper: bool,
    pub jitter: f32,
    pub fill: Option<[f32; 4]>,
    pub opacity: f32,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            color: [0.07, 0.09, 0.12, 1.0],
            width: 2.0,
            brush: BrushType::Ink,
            taper: true,
            jitter: 0.0,
            fill: None,
            opacity: 1.0,
        }
    }
}

pub fn ink() -> [f32; 4] {
    [0.07, 0.09, 0.12, 1.0]
}
pub fn red() -> [f32; 4] {
    [0.86, 0.15, 0.15, 1.0]
}
pub fn construction_blue() -> [f32; 4] {
    [0.52, 0.64, 0.86, 0.55]
}

impl Style {
    fn brush(name: &str) -> BrushType {
        match name.to_ascii_lowercase().as_str() {
            "pencil" | "graphite" => BrushType::Pencil,
            "marker" | "felt" => BrushType::Marker,
            "airbrush" | "soft" => BrushType::Airbrush,
            _ => BrushType::Ink,
        }
    }

    fn ink() -> Self {
        Self::default()
    }
    fn with_color(mut self, c: [f32; 4]) -> Self {
        self.color = c;
        self
    }
    fn with_width(mut self, w: f32) -> Self {
        self.width = w;
        self
    }
    fn with_brush(mut self, b: BrushType) -> Self {
        self.brush = b;
        self
    }
    fn with_jitter(mut self, j: f32) -> Self {
        self.jitter = j;
        self
    }
    pub fn none() -> Self {
        Self { color: [0.0, 0.0, 0.0, 0.0], width: 1.0, brush: BrushType::Ink, taper: true, jitter: 0.0, fill: None, opacity: 1.0 }
    }
}

/// Convert a geometric polyline into a pressure-tapered ink stroke.
pub fn make_stroke(points: &[V2], style: Style) -> Stroke {
    let n = points.len();
    let mut pts = Vec::with_capacity(n);
    for (i, p) in points.iter().enumerate() {
        let t = if n > 1 { i as f32 / (n - 1) as f32 } else { 0.5 };
        let edge = (t * 8.0).clamp(0.0, 1.0).min(((1.0 - t) * 8.0).clamp(0.0, 1.0));
        let taper = if style.taper {
            0.32 + 0.68 * edge.sqrt()
        } else {
            1.0
        };
        let wobble = if style.jitter > 0.0 {
            V2::new(hash(i, 1.7), hash(i, 4.3)).mul(style.jitter)
        } else {
            V2::new(0.0, 0.0)
        };
        let q = p.add(wobble);
        pts.push(Point::sample(
            q.x,
            q.y,
            (taper * (0.92 + 0.08 * hash(i, 9.1))).clamp(0.05, 1.0),
            0.0,
            0.0,
            0.0,
            0.0,
            i as f32 * 0.016,
        ));
    }
    let mut stroke = Stroke::from_points(pts, style.color, style.width.max(0.2), style.brush);
    // `from_points` defaults to a full end-taper. Respect the op instead so
    // extracted line work (taper: false) draws as continuous ink rather than
    // a run of dashes at every traced segment.
    stroke.taper = if style.taper { 1.0 } else { 0.0 };
    stroke
}

// ── Hatching / tone ─────────────────────────────────────────────────────

fn point_in_polygon(p: V2, poly: &[V2]) -> bool {
    let mut inside = false;
    let n = poly.len();
    let mut j = n - 1;
    for i in 0..n {
        let a = poly[i];
        let b = poly[j];
        if ((a.y > p.y) != (b.y > p.y))
            && (p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y + 1e-9) + a.x)
        {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Clip a line family at `angle` to a polygon, returning the visible spans.
pub fn hatch_polygon(poly: &[V2], angle_deg: f32, spacing: f32, jitter: f32) -> Vec<Vec<V2>> {
    if poly.len() < 3 {
        return Vec::new();
    }
    let spacing = spacing.max(1.5);
    let rot = -angle_deg.to_radians();
    let (s, c) = rot.sin_cos();
    let to_rot = |p: V2| V2::new(p.x * c - p.y * s, p.x * s + p.y * c);
    let from_rot = |p: V2| V2::new(p.x * c + p.y * s, -p.x * s + p.y * c);
    let rp: Vec<V2> = poly.iter().map(|p| to_rot(*p)).collect();
    let min_y = rp.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
    let max_y = rp.iter().map(|p| p.y).fold(f32::NEG_INFINITY, f32::max);
    let min_x = rp.iter().map(|p| p.x).fold(f32::INFINITY, f32::min);
    let max_x = rp.iter().map(|p| p.x).fold(f32::NEG_INFINITY, f32::max);

    let mut spans = Vec::new();
    let mut y = min_y + spacing * 0.5;
    let mut row = 0usize;
    while y < max_y {
        let mut xs = Vec::new();
        for i in 0..rp.len() {
            let a = rp[i];
            let b = rp[(i + 1) % rp.len()];
            if (a.y - y).abs() < 1e-5 {
                xs.push(a.x);
            } else if (a.y < y && b.y > y) || (a.y > y && b.y < y) {
                let t = (y - a.y) / (b.y - a.y);
                xs.push(a.x + (b.x - a.x) * t);
            }
        }
        xs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        for pair in xs.chunks(2) {
            if pair.len() == 2 && pair[1] - pair[0] > 1.5 {
                let j0 = if jitter > 0.0 { hash(row, 3.1) * jitter } else { 0.0 };
                let j1 = if jitter > 0.0 { hash(row, 6.7) * jitter } else { 0.0 };
                let a = from_rot(V2::new(pair[0] + j0, y));
                let b = from_rot(V2::new(pair[1] + j1, y));
                let mid = a.lerp(b, 0.5).add(V2::new(hash(row, 1.3), hash(row, 8.2)).mul(jitter * 0.8));
                spans.push(vec![a, mid, b]);
            }
        }
        y += spacing;
        row += 1;
        let _ = (min_x, max_x);
    }
    spans
}

pub fn stipple_polygon(poly: &[V2], spacing: f32, radius: f32, color: [f32; 4]) -> Vec<Stroke> {
    if poly.len() < 3 {
        return Vec::new();
    }
    let spacing = spacing.max(2.0);
    let min_x = poly.iter().map(|p| p.x).fold(f32::INFINITY, f32::min);
    let max_x = poly.iter().map(|p| p.x).fold(f32::NEG_INFINITY, f32::max);
    let min_y = poly.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
    let max_y = poly.iter().map(|p| p.y).fold(f32::NEG_INFINITY, f32::max);
    let mut dots = Vec::new();
    let mut row = 0;
    let mut y = min_y;
    while y < max_y {
        let mut x = min_x + if row % 2 == 0 { 0.0 } else { spacing * 0.5 };
        while x < max_x {
            let p = V2::new(x, y);
            if point_in_polygon(p, poly) {
                dots.push(Stroke::from_points(
                    vec![Point::with_pressure(p.x, p.y, 1.0)],
                    color,
                    radius.max(0.5),
                    BrushType::Ink,
                ));
            }
            x += spacing;
        }
        y += spacing;
        row += 1;
    }
    dots
}

pub fn radial_burst(center: V2, inner: f32, outer: f32, rays: usize, jitter: f32) -> Vec<Vec<V2>> {
    let rays = rays.max(3);
    (0..rays)
        .map(|i| {
            let a = i as f32 * std::f32::consts::TAU / rays as f32
                + hash(i, 2.2) * jitter * 0.12;
            let r0 = inner * (1.0 + hash(i, 5.1) * jitter * 0.25);
            let r1 = outer * (1.0 + hash(i, 7.7) * jitter);
            vec![
                V2::new(center.x + a.cos() * r0, center.y + a.sin() * r0),
                V2::new(center.x + a.cos() * r1, center.y + a.sin() * r1),
            ]
        })
        .collect()
}

// ── Figure ontology ─────────────────────────────────────────────────────

/// Named anatomical landmarks. Missing joints fall back to a proportioned
/// T-pose so an agent can specify only the points it cares about.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Joints {
    #[serde(default)]
    pub head: Option<[f32; 2]>,
    #[serde(default)]
    pub neck: Option<[f32; 2]>,
    #[serde(default)]
    pub chest: Option<[f32; 2]>,
    #[serde(default)]
    pub pelvis: Option<[f32; 2]>,
    #[serde(default)]
    pub l_shoulder: Option<[f32; 2]>,
    #[serde(default)]
    pub r_shoulder: Option<[f32; 2]>,
    #[serde(default)]
    pub l_elbow: Option<[f32; 2]>,
    #[serde(default)]
    pub r_elbow: Option<[f32; 2]>,
    #[serde(default)]
    pub l_wrist: Option<[f32; 2]>,
    #[serde(default)]
    pub r_wrist: Option<[f32; 2]>,
    #[serde(default)]
    pub l_hip: Option<[f32; 2]>,
    #[serde(default)]
    pub r_hip: Option<[f32; 2]>,
    #[serde(default)]
    pub l_knee: Option<[f32; 2]>,
    #[serde(default)]
    pub r_knee: Option<[f32; 2]>,
    #[serde(default)]
    pub l_ankle: Option<[f32; 2]>,
    #[serde(default)]
    pub r_ankle: Option<[f32; 2]>,
}

impl Joints {
    pub fn resolve(&self) -> ResolvedJoints {
        let head = self.head.map(V2::from).unwrap_or(V2::new(0.0, 0.0));
        let neck = self.neck.map(V2::from).unwrap_or(V2::new(head.x, head.y + 18.0));
        let chest = self.chest.map(V2::from).unwrap_or(V2::new(neck.x, neck.y + 34.0));
        let pelvis = self.pelvis.map(V2::from).unwrap_or(V2::new(chest.x, chest.y + 64.0));
        let sw = (pelvis.y - chest.y).max(20.0) * 0.55;
        let l_shoulder = self
            .l_shoulder
            .map(V2::from)
            .unwrap_or(V2::new(chest.x - sw, chest.y - 2.0));
        let r_shoulder = self
            .r_shoulder
            .map(V2::from)
            .unwrap_or(V2::new(chest.x + sw, chest.y - 2.0));
        let hw = (pelvis.y - chest.y).max(20.0) * 0.32;
        let l_hip = self.l_hip.map(V2::from).unwrap_or(V2::new(pelvis.x - hw, pelvis.y));
        let r_hip = self.r_hip.map(V2::from).unwrap_or(V2::new(pelvis.x + hw, pelvis.y));
        let arm = (pelvis.y - chest.y).max(30.0) * 1.05;
        let l_elbow = self
            .l_elbow
            .map(V2::from)
            .unwrap_or(V2::new(l_shoulder.x - 8.0, l_shoulder.y + arm * 0.5));
        let r_elbow = self
            .r_elbow
            .map(V2::from)
            .unwrap_or(V2::new(r_shoulder.x + 8.0, r_shoulder.y + arm * 0.5));
        let l_wrist = self
            .l_wrist
            .map(V2::from)
            .unwrap_or(V2::new(l_elbow.x, l_elbow.y + arm * 0.45));
        let r_wrist = self
            .r_wrist
            .map(V2::from)
            .unwrap_or(V2::new(r_elbow.x, r_elbow.y + arm * 0.45));
        let leg = (pelvis.y - chest.y).max(30.0) * 1.7;
        let l_knee = self
            .l_knee
            .map(V2::from)
            .unwrap_or(V2::new(l_hip.x, l_hip.y + leg * 0.48));
        let r_knee = self
            .r_knee
            .map(V2::from)
            .unwrap_or(V2::new(r_hip.x, r_hip.y + leg * 0.48));
        let l_ankle = self
            .l_ankle
            .map(V2::from)
            .unwrap_or(V2::new(l_knee.x, l_knee.y + leg * 0.5));
        let r_ankle = self
            .r_ankle
            .map(V2::from)
            .unwrap_or(V2::new(r_knee.x, r_knee.y + leg * 0.5));

        // Head radius scales with the torso so the figure stays proportioned.
        let torso = (pelvis.y - neck.y).abs().max(30.0);
        ResolvedJoints {
            head,
            neck,
            chest,
            pelvis,
            l_shoulder,
            r_shoulder,
            l_elbow,
            r_elbow,
            l_wrist,
            r_wrist,
            l_hip,
            r_hip,
            l_knee,
            r_knee,
            l_ankle,
            r_ankle,
            head_radius: (torso * 0.16).max(7.0),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ResolvedJoints {
    pub head: V2,
    pub neck: V2,
    pub chest: V2,
    pub pelvis: V2,
    pub l_shoulder: V2,
    pub r_shoulder: V2,
    pub l_elbow: V2,
    pub r_elbow: V2,
    pub l_wrist: V2,
    pub r_wrist: V2,
    pub l_hip: V2,
    pub r_hip: V2,
    pub l_knee: V2,
    pub r_knee: V2,
    pub l_ankle: V2,
    pub r_ankle: V2,
    pub head_radius: f32,
}

/// Named pose templates in normalized figure space (0..1 of height).
///
/// Anatomy is deliberately exaggerated toward comic proportions: a 7.5-head
/// figure with a shoulder span near two head-widths, a pinched waist and a
/// wide stance. Agents can still override any joint through `Skeleton`.
pub fn pose_joints(pose: &str, x: f32, y: f32, height: f32) -> (Joints, f32) {
    type T = [(f32, f32); 16];
    let (t, head_scale): (T, f32) = match pose.to_ascii_lowercase().as_str() {
        "swing" => (
            [
                (0.00, 0.105),
                (0.02, 0.185),
                (0.03, 0.285),
                (0.00, 0.545),
                (-0.090, 0.255),
                (0.125, 0.245),
                (-0.015, 0.130),
                (0.250, 0.185),
                (0.055, -0.005),
                (0.310, 0.070),
                (-0.065, 0.545),
                (0.070, 0.555),
                (-0.185, 0.700),
                (0.225, 0.635),
                (-0.300, 0.780),
                (0.300, 0.760),
            ],
            0.062,
        ),
        "landing" | "crouch" => (
            [
                (0.00, 0.155),
                (0.00, 0.240),
                (0.00, 0.330),
                (0.02, 0.560),
                (-0.135, 0.310),
                (0.135, 0.310),
                (-0.215, 0.430),
                (0.215, 0.445),
                (-0.065, 0.640),
                (0.265, 0.580),
                (-0.085, 0.560),
                (0.085, 0.560),
                (-0.185, 0.700),
                (0.190, 0.700),
                (-0.215, 0.900),
                (0.225, 0.900),
            ],
            0.072,
        ),
        "run" => (
            [
                (0.01, 0.080),
                (0.02, 0.155),
                (0.03, 0.240),
                (0.00, 0.500),
                (-0.110, 0.215),
                (0.125, 0.210),
                (-0.165, 0.350),
                (0.170, 0.330),
                (-0.205, 0.270),
                (0.230, 0.460),
                (-0.070, 0.500),
                (0.080, 0.500),
                (-0.165, 0.680),
                (0.195, 0.620),
                (-0.265, 0.820),
                (0.125, 0.930),
            ],
            0.060,
        ),
        "stance" | "hero" => (
            [
                (0.00, 0.080),
                (0.00, 0.160),
                (0.005, 0.250),
                (0.00, 0.500),
                (-0.135, 0.215),
                (0.135, 0.215),
                (-0.235, 0.345),
                (0.235, 0.340),
                (-0.095, 0.470),
                (0.095, 0.465),
                (-0.070, 0.500),
                (0.070, 0.500),
                (-0.095, 0.720),
                (0.100, 0.720),
                (-0.105, 0.950),
                (0.110, 0.950),
            ],
            0.075,
        ),
        "portrait" => (
            [
                (0.00, 0.230),
                (0.00, 0.430),
                (0.00, 0.640),
                (0.00, 1.080),
                (-0.210, 0.560),
                (0.210, 0.560),
                (-0.290, 0.800),
                (0.290, 0.800),
                (-0.240, 1.060),
                (0.240, 1.060),
                (-0.110, 1.080),
                (0.110, 1.080),
                (-0.130, 1.300),
                (0.130, 1.300),
                (-0.140, 1.500),
                (0.140, 1.500),
            ],
            0.150,
        ),
        _ => (
            [
                (0.00, 0.075),
                (0.00, 0.150),
                (0.005, 0.240),
                (0.00, 0.490),
                (-0.135, 0.205),
                (0.135, 0.205),
                (-0.185, 0.340),
                (0.205, 0.300),
                (-0.145, 0.475),
                (0.255, 0.115),
                (-0.070, 0.490),
                (0.070, 0.490),
                (-0.115, 0.710),
                (0.120, 0.730),
                (-0.155, 0.955),
                (0.155, 0.950),
            ],
            0.070,
        ),
    };

    let p = |(nx, ny): (f32, f32)| [x + nx * height, y + ny * height];
    let joints = Joints {
        head: Some(p(t[0])),
        neck: Some(p(t[1])),
        chest: Some(p(t[2])),
        pelvis: Some(p(t[3])),
        l_shoulder: Some(p(t[4])),
        r_shoulder: Some(p(t[5])),
        l_elbow: Some(p(t[6])),
        r_elbow: Some(p(t[7])),
        l_wrist: Some(p(t[8])),
        r_wrist: Some(p(t[9])),
        l_hip: Some(p(t[10])),
        r_hip: Some(p(t[11])),
        l_knee: Some(p(t[12])),
        r_knee: Some(p(t[13])),
        l_ankle: Some(p(t[14])),
        r_ankle: Some(p(t[15])),
    };
    (joints, head_scale * height)
}

pub fn skeleton_strokes(
    joints: &Joints,
    construction: bool,
    ink_pass: bool,
    upper_only: bool,
    head_only: bool,
    color: [f32; 4],
    head_radius: Option<f32>,
) -> Vec<Stroke> {
    let j = joints.resolve();
    let hr = head_radius.unwrap_or(j.head_radius);
    let mut out = Vec::new();

    if construction {
        let guide = Style::ink()
            .with_color(construction_blue())
            .with_width(1.0)
            .with_brush(BrushType::Pencil);
        let bones = bone_list(&j, upper_only, head_only);
        for (a, b) in bones {
            out.push(make_stroke(&[a, b], guide));
        }
        // Spine is a little more deliberate.
        let spine = catmull_rom(&[j.head, j.neck, j.chest, j.pelvis], 10);
        out.push(make_stroke(&spine, guide.with_width(1.2)));
        // Joint rings.
        for p in [
            j.head, j.neck, j.chest, j.pelvis, j.l_shoulder, j.r_shoulder, j.l_elbow,
            j.r_elbow, j.l_wrist, j.r_wrist, j.l_hip, j.r_hip, j.l_knee, j.r_knee, j.l_ankle,
            j.r_ankle,
        ] {
            let ring = ellipse_points(p, 4.0, 4.0, 0.0, 14);
            out.push(make_stroke(&ring, guide.with_width(0.9)));
        }
        // Head construction: oval + eye / brow / jaw lines.
        let oval = ellipse_points(j.head, hr * 0.82, hr, 0.0, 40);
        out.push(make_stroke(&oval, guide));
        out.push(make_stroke(
            &[
                V2::new(j.head.x - hr * 0.82, j.head.y),
                V2::new(j.head.x + hr * 0.82, j.head.y),
            ],
            guide,
        ));
        out.push(make_stroke(
            &[
                V2::new(j.head.x, j.head.y - hr),
                V2::new(j.head.x, j.head.y + hr),
            ],
            guide,
        ));
        out.push(make_stroke(
            &[
                V2::new(j.head.x - hr * 0.55, j.head.y + hr * 0.55),
                V2::new(j.head.x, j.head.y + hr * 1.02),
                V2::new(j.head.x + hr * 0.55, j.head.y + hr * 0.55),
            ],
            guide,
        ));
    }

    if !ink_pass {
        return out;
    }

    let line = Style::ink()
        .with_color(color)
        .with_width((hr * 0.05).clamp(1.0, 2.0))
        .with_jitter(0.25);
    let detail = line.with_width((hr * 0.04).clamp(0.8, 1.5));

    // Head: jaw wedge + brow, ear, hair mass.
    let face = catmull_rom(
        &[
            V2::new(j.head.x - hr * 0.78, j.head.y - hr * 0.15),
            V2::new(j.head.x - hr * 0.86, j.head.y + hr * 0.25),
            V2::new(j.head.x - hr * 0.52, j.head.y + hr * 0.78),
            V2::new(j.head.x, j.head.y + hr * 1.04),
            V2::new(j.head.x + hr * 0.52, j.head.y + hr * 0.78),
            V2::new(j.head.x + hr * 0.86, j.head.y + hr * 0.25),
            V2::new(j.head.x + hr * 0.78, j.head.y - hr * 0.15),
        ],
        12,
    );
    out.push(make_stroke(&face, line));
    // Skull / hair cap.
    let cap = catmull_rom(
        &[
            V2::new(j.head.x - hr * 0.78, j.head.y - hr * 0.15),
            V2::new(j.head.x - hr * 0.62, j.head.y - hr * 0.95),
            V2::new(j.head.x, j.head.y - hr * 1.18),
            V2::new(j.head.x + hr * 0.62, j.head.y - hr * 0.95),
            V2::new(j.head.x + hr * 0.78, j.head.y - hr * 0.15),
        ],
        12,
    );
    out.push(make_stroke(&cap, line));
    // Mask band + angular lenses. Even at thumbnail size the two eye slits
    // read as a masked hero, where a drawn pupil would disappear.
    out.push(make_stroke(
        &[
            V2::new(j.head.x - hr * 0.72, j.head.y - hr * 0.10),
            V2::new(j.head.x - hr * 0.30, j.head.y - hr * 0.18),
            V2::new(j.head.x, j.head.y - hr * 0.06),
            V2::new(j.head.x + hr * 0.30, j.head.y - hr * 0.18),
            V2::new(j.head.x + hr * 0.72, j.head.y - hr * 0.10),
        ],
        detail,
    ));
    for sign in [-1.0_f32, 1.0] {
        out.push(make_stroke(
            &[
                V2::new(j.head.x + sign * hr * 0.48, j.head.y - hr * 0.02),
                V2::new(j.head.x + sign * hr * 0.18, j.head.y - hr * 0.11),
            ],
            detail.with_width((hr * 0.18).max(1.4)),
        ));
    }
    // Nose / mouth.
    out.push(make_stroke(
        &[
            V2::new(j.head.x - hr * 0.10, j.head.y + hr * 0.22),
            V2::new(j.head.x + hr * 0.06, j.head.y + hr * 0.34),
        ],
        detail,
    ));
    out.push(make_stroke(
        &[
            V2::new(j.head.x - hr * 0.20, j.head.y + hr * 0.58),
            V2::new(j.head.x + hr * 0.18, j.head.y + hr * 0.56),
        ],
        detail,
    ));
    // Sparse webbing so the mask reads as fabric, not a blank egg.
    for (ex, ey) in [(-0.62, 0.10), (-0.36, -0.48), (0.0, -0.70), (0.36, -0.48), (0.62, 0.10)] {
        out.push(make_stroke(
            &[
                V2::new(j.head.x, j.head.y + hr * 0.24),
                V2::new(j.head.x + hr * ex, j.head.y + hr * ey),
            ],
            detail.with_width((hr * 0.05).max(0.7)),
        ));
    }

    // ── Hair highlight cuts ──
    // Thin ink strokes cutting through the black hair clumps create the
    // manga-style highlight effect. Drawn only on the ink pass.
    let hair_highlight = detail.with_width((hr * 0.045).max(0.8));
    // Left side clump highlights.
    for offset in [0.0, 0.18, 0.32] {
        let cx = j.head.x - hr * 0.35 + offset * hr * 0.25;
        let cy = j.head.y + hr * (0.10 - offset * 0.15);
        out.push(make_stroke(
            &[
                V2::new(cx - hr * 0.18, cy - hr * 0.05),
                V2::new(cx - hr * 0.10, cy - hr * 0.25),
            ],
            hair_highlight,
        ));
        out.push(make_stroke(
            &[
                V2::new(cx - hr * 0.22, cy - hr * 0.15),
                V2::new(cx - hr * 0.15, cy - hr * 0.35),
            ],
            hair_highlight,
        ));
    }
    // Right side clump highlights.
    for offset in [0.0, 0.18, 0.32] {
        let cx = j.head.x + hr * 0.35 - offset * hr * 0.25;
        let cy = j.head.y + hr * (0.10 - offset * 0.15);
        out.push(make_stroke(
            &[
                V2::new(cx + hr * 0.18, cy - hr * 0.05),
                V2::new(cx + hr * 0.10, cy - hr * 0.25),
            ],
            hair_highlight,
        ));
        out.push(make_stroke(
            &[
                V2::new(cx + hr * 0.22, cy - hr * 0.15),
                V2::new(cx + hr * 0.15, cy - hr * 0.35),
            ],
            hair_highlight,
        ));
    }
    // Top center clump highlights.
    for offset in [-0.22, 0.0, 0.22] {
        let cx = j.head.x + offset * hr * 0.30;
        let cy = j.head.y - hr * 0.05;
        out.push(make_stroke(
            &[
                V2::new(cx - hr * 0.08, cy - hr * 0.15),
                V2::new(cx, cy - hr * 0.32),
            ],
            hair_highlight,
        ));
    }

    // Neck.
    let neck_w = hr * 0.38;
    out.push(make_stroke(
        &[
            V2::new(j.neck.x - neck_w, j.neck.y - hr * 0.35),
            V2::new(j.l_shoulder.x * 0.55 + j.neck.x * 0.45, j.chest.y - 4.0),
        ],
        line,
    ));
    out.push(make_stroke(
        &[
            V2::new(j.neck.x + neck_w, j.neck.y - hr * 0.35),
            V2::new(j.r_shoulder.x * 0.55 + j.neck.x * 0.45, j.chest.y - 4.0),
        ],
        line,
    ));

    if !head_only {
    // Torso silhouette: shoulder → waist → hip, both sides.
    let waist_l = j.l_shoulder.lerp(j.l_hip, 0.52);
    let waist_r = j.r_shoulder.lerp(j.r_hip, 0.52);
    let waist_pinch = (j.r_shoulder.x - j.l_shoulder.x).abs() * 0.16;
    let torso_l = catmull_rom(
        &[
            j.l_shoulder,
            V2::new(waist_l.x + waist_pinch * 0.4, waist_l.y),
            V2::new(j.l_hip.x - 2.0, j.l_hip.y),
        ],
        10,
    );
    let torso_r = catmull_rom(
        &[
            j.r_shoulder,
            V2::new(waist_r.x - waist_pinch * 0.4, waist_r.y),
            V2::new(j.r_hip.x + 2.0, j.r_hip.y),
        ],
        10,
    );
    out.push(make_stroke(&torso_l, line));
    out.push(make_stroke(&torso_r, line));
    out.push(make_stroke(
        &[
            j.l_hip,
            V2::new(j.pelvis.x, j.pelvis.y + hr * 0.20),
            j.r_hip,
        ],
        line,
    ));

    // ── Internal detail: pectoral separation + abs + suit seams ──
    let shoulder_w = (j.r_shoulder.x - j.l_shoulder.x).abs();
    // Center chest line (sternum).
    out.push(make_stroke(
        &[
            j.neck.lerp(j.chest, 0.5),
            j.chest.lerp(j.pelvis, 0.30),
        ],
        detail.with_width((hr * 0.06).max(0.8)),
    ));
    // Abdominal rhythm: three separated ab blocks.
    for k in 1..4 {
        let ay = j.chest.y + (j.pelvis.y - j.chest.y) * (0.32 + k as f32 * 0.10);
        let aw = shoulder_w * (0.18 - k as f32 * 0.02);
        out.push(make_stroke(
            &[
                V2::new(j.pelvis.x - aw, ay),
                V2::new(j.pelvis.x - aw * 0.5, ay + hr * 0.04),
                V2::new(j.pelvis.x + aw * 0.5, ay + hr * 0.04),
                V2::new(j.pelvis.x + aw, ay),
            ],
            detail.with_width((hr * 0.06).max(0.8)),
        ));
    }
    // Suit seam on each upper arm (deltoid to bicep).
    for (s, e) in [
        (j.l_shoulder, j.l_elbow),
        (j.r_shoulder, j.r_elbow),
    ] {
        let d = e.sub(s).norm();
        let n = d.perp().mul(hr * 0.15);
        out.push(make_stroke(
            &[s.add(n.mul(-0.5)), e.add(n.mul(-0.5))],
            detail.with_width((hr * 0.05).max(0.7)),
        ));
    }
    // Suit seam on each thigh.
    if !upper_only {
        for (h, k) in [(j.l_hip, j.l_knee), (j.r_hip, j.r_knee)] {
            let d = k.sub(h).norm();
            let n = d.perp().mul(hr * 0.18);
            out.push(make_stroke(
                &[h.add(n.mul(-0.5)), k.add(n.mul(-0.5))],
                detail.with_width((hr * 0.05).max(0.7)),
            ));
        }
    }

    // ── Grayscale shadow flats ON the body for 3D form ──
    // These sit under the ink contours but above the base suit color,
    // giving the figure volume instead of a flat silhouette.
    let body_shadow = [
        (color[0] * 0.70).clamp(0.0, 1.0),
        (color[1] * 0.70).clamp(0.0, 1.0),
        (color[2] * 0.70).clamp(0.0, 1.0),
        color[3],
    ];
    // Torso side shadow (away from light at upper right).
    flat_stroke(
        &mut out,
        &[
            j.l_shoulder,
            V2::new(j.l_shoulder.x - hr * 0.08, j.l_shoulder.y + hr * 0.30),
            V2::new(j.l_hip.x - hr * 0.08, j.l_hip.y - hr * 0.05),
            j.l_hip,
        ],
        hr * 0.70,
        body_shadow,
    );
    flat_stroke(
        &mut out,
        &[
            j.r_shoulder,
            V2::new(j.r_shoulder.x + hr * 0.08, j.r_shoulder.y + hr * 0.30),
            V2::new(j.r_hip.x + hr * 0.08, j.r_hip.y - hr * 0.05),
            j.r_hip,
        ],
        hr * 0.70,
        body_shadow,
    );
    // Arm shadows (far side).
    for (s, e) in [
        (j.l_shoulder, j.l_elbow),
        (j.r_shoulder, j.r_elbow),
    ] {
        let d = e.sub(s).norm();
        let n = d.perp().mul(hr * 0.12);
        flat_stroke(
            &mut out,
            &[s.add(n.mul(0.5)), e.add(n.mul(0.5)), e.add(n.mul(-0.2)), s.add(n.mul(-0.2))],
            hr * 0.55,
            body_shadow,
        );
    }
    // Leg shadows.
    if !upper_only {
        for (h, k) in [(j.l_hip, j.l_knee), (j.r_hip, j.r_knee)] {
            let d = k.sub(h).norm();
            let n = d.perp().mul(hr * 0.14);
            flat_stroke(
                &mut out,
                &[h.add(n.mul(0.5)), k.add(n.mul(0.5)), k.add(n.mul(-0.2)), h.add(n.mul(-0.2))],
                hr * 0.70,
                body_shadow,
            );
        }
    }

    // ── Cross-hatch deep shadows on body shadow flats ──
    let hatch_style = detail.with_width((hr * 0.05).clamp(0.8, 1.2));
    // Torso side cross-hatch (deep shadow).
    let torso_shadow_poly = [
        j.l_shoulder,
        V2::new(j.l_shoulder.x - hr * 0.08, j.l_shoulder.y + hr * 0.30),
        V2::new(j.l_hip.x - hr * 0.08, j.l_hip.y - hr * 0.05),
        j.l_hip,
    ];
    for line in hatch_polygon(&torso_shadow_poly, 45.0, hr * 0.10, 0.5) {
        out.push(make_stroke(&line, hatch_style));
    }
    for line in hatch_polygon(&torso_shadow_poly, 135.0, hr * 0.10, 0.5) {
        out.push(make_stroke(&line, hatch_style));
    }

    // Clavicles + chest plane + abdominal rhythm.
    out.push(make_stroke(
        &[
            j.neck,
            j.l_shoulder.lerp(j.neck, 0.10),
            j.l_shoulder,
        ],
        line,
    ));
    out.push(make_stroke(
        &[
            j.neck,
            j.r_shoulder.lerp(j.neck, 0.10),
            j.r_shoulder,
        ],
        line,
    ));
    let shoulder_w = (j.r_shoulder.x - j.l_shoulder.x).abs();
    let chest_y = j.chest.y + (j.pelvis.y - j.chest.y) * 0.18;
    out.push(make_stroke(
        &[
            V2::new(j.chest.x - shoulder_w * 0.22, chest_y),
            V2::new(j.chest.x, chest_y + hr * 0.18),
            V2::new(j.chest.x + shoulder_w * 0.22, chest_y),
        ],
        detail,
    ));
    // Pectoral plates.
    for sign in [-1.0_f32, 1.0] {
        let pec = catmull_rom(
            &[
                V2::new(j.chest.x, chest_y - hr * 0.02),
                V2::new(j.chest.x + sign * shoulder_w * 0.26, chest_y + hr * 0.30),
                V2::new(j.chest.x + sign * shoulder_w * 0.48, chest_y + hr * 0.04),
            ],
            10,
        );
        out.push(make_stroke(&pec, detail));
    }
    // Waist / abdominal rhythm.
    for k in 1..3 {
        let y = j.chest.y + (j.pelvis.y - j.chest.y) * (0.42 + k as f32 * 0.14);
        let w = (j.r_hip.x - j.l_hip.x) * (0.34 - k as f32 * 0.05);
        out.push(make_stroke(
            &[
                V2::new(j.pelvis.x - w, y),
                V2::new(j.pelvis.x, y + hr * 0.05),
                V2::new(j.pelvis.x + w, y),
            ],
            detail,
        ));
    }
    // Belt line.
    let belt_y = j.pelvis.y - hr * 0.05;
    out.push(make_stroke(
        &[
            V2::new(j.l_hip.x, belt_y),
            V2::new(j.pelvis.x, belt_y + hr * 0.08),
            V2::new(j.r_hip.x, belt_y),
        ],
        line.with_width(line.width * 0.8),
    ));

    // Limbs as tapered contour pairs + suit rings.
    limb(&mut out, j.l_shoulder, j.l_elbow, j.l_wrist, hr * 0.42, hr * 0.34, &line, &detail);
    limb(&mut out, j.r_shoulder, j.r_elbow, j.r_wrist, hr * 0.42, hr * 0.34, &line, &detail);
    if !upper_only {
        limb(&mut out, j.l_hip, j.l_knee, j.l_ankle, hr * 0.62, hr * 0.48, &line, &detail);
        limb(&mut out, j.r_hip, j.r_knee, j.r_ankle, hr * 0.62, hr * 0.48, &line, &detail);
    }

    // Hands and feet.
    hand(&mut out, j.l_elbow, j.l_wrist, hr * 0.48, hr * 0.68, &line, &detail);
    hand(&mut out, j.r_elbow, j.r_wrist, hr * 0.48, hr * 0.68, &line, &detail);
    if !upper_only {
        foot(&mut out, j.l_knee, j.l_ankle, hr * 0.52, &line, &detail, false);
        foot(&mut out, j.r_knee, j.r_ankle, hr * 0.52, &line, &detail, true);
    }

    // Chest emblem: a compact spider, not a generic starburst.
    let emblem = j.chest.lerp(j.pelvis, 0.18);
    let s = hr * 0.56;
    out.push(make_stroke(
        &[
            V2::new(emblem.x, emblem.y - s * 0.42),
            V2::new(emblem.x, emblem.y + s * 0.48),
        ],
        detail.with_width((hr * 0.10).max(1.0)),
    ));
    for (dx, dy) in [
        (-0.95, -0.38),
        (-1.05, 0.12),
        (-0.82, 0.55),
        (-0.35, 0.86),
    ] {
        for sign in [-1.0_f32, 1.0] {
            out.push(make_stroke(
                &[
                    V2::new(emblem.x, emblem.y),
                    V2::new(emblem.x + sign * s * dx, emblem.y + s * dy),
                ],
                detail.with_width((hr * 0.055).max(0.7)),
            ));
        }
    }
    } // !head_only

    out
}

/// Solid suit underpainting, derived from the same joints as the ink pass.
/// These thick capsules live on a lower layer; the ink contour reads as the
/// edge of the filled shape instead of a wireframe.
pub fn figure_flats(
    x: f32,
    y: f32,
    height: f32,
    pose: &str,
    color: [f32; 4],
    legs_color: Option<[f32; 4]>,
    lens_color: Option<[f32; 4]>,
) -> Vec<Stroke> {
    let (joints, hr) = pose_joints(pose, x, y, height);
    figure_flats_from(
        &joints,
        hr,
        color,
        legs_color.unwrap_or(color),
        lens_color.unwrap_or([0.996, 0.988, 0.972, 1.0]),
        pose.eq_ignore_ascii_case("portrait"),
    )
}

/// Solid flat capsule: pressure 1.0 (full width), taper 0 (flat ends),
/// width scaled 1.6x so adjacent segments overlap into solid fill.
fn flat_stroke(out: &mut Vec<Stroke>, pts: &[V2], w: f32, c: [f32; 4]) {
    let points: Vec<Point> = pts.iter().map(|p| Point::with_pressure(p.x, p.y, 1.0)).collect();
    let mut stroke = Stroke::from_points(points, c, (w * 1.6).max(0.5), BrushType::Ink);
    stroke.taper = 0.0;
    out.push(stroke);
}

/// Shadow flat: darker color, offset to one side of a limb for volume.
fn shadow_stroke(out: &mut Vec<Stroke>, pts: &[V2], w: f32, base: [f32; 4], side: f32) {
    let shadow_color = [
        (base[0] * 0.55).clamp(0.0, 1.0),
        (base[1] * 0.55).clamp(0.0, 1.0),
        (base[2] * 0.55).clamp(0.0, 1.0),
        base[3],
    ];
    let pts: Vec<V2> = pts
        .iter()
        .map(|p| {
            if pts.len() >= 2 {
                let d = pts[1].sub(pts[0]).norm();
                let n = d.perp().mul(side * w * 0.18);
                p.add(n)
            } else {
                *p
            }
        })
        .collect();
    flat_stroke(out, &pts, w * 0.85, shadow_color);
}

fn figure_flats_from(
    joints: &Joints,
    hr: f32,
    color: [f32; 4],
    legs: [f32; 4],
    lens: [f32; 4],
    upper_only: bool,
) -> Vec<Stroke> {
    let j = joints.resolve();
    let mut out = Vec::new();
    let sw = (j.r_shoulder.x - j.l_shoulder.x).abs().max(hr * 2.0);

    // Torso: chest mass, abdomen taper, deltoids, pelvis.
    flat_stroke(
        &mut out,
        &[j.chest, j.chest.lerp(j.pelvis, 0.35)],
        sw * 0.84,
        color,
    );
    shadow_stroke(
        &mut out,
        &[j.chest, j.chest.lerp(j.pelvis, 0.35)],
        sw * 0.84,
        color,
        -1.0,
    );
    flat_stroke(
        &mut out,
        &[j.chest.lerp(j.pelvis, 0.24), j.pelvis],
        sw * 0.56,
        color,
    );
    shadow_stroke(
        &mut out,
        &[j.chest.lerp(j.pelvis, 0.24), j.pelvis],
        sw * 0.56,
        color,
        -1.0,
    );
    flat_stroke(&mut out, &[j.l_shoulder, j.r_shoulder], hr * 1.22, color);
    flat_stroke(&mut out, &[j.l_hip, j.r_hip], hr * 1.30, color);
    flat_stroke(&mut out, &[j.neck, j.chest], hr * 0.78, color);

    // ── Hair: solid black clumps on the flats layer ──
    // Manga hair reads as solid black shapes with highlight cuts.
    // Base hair mass covering the top of the head.
    flat_stroke(
        &mut out,
        &[
            V2::new(j.head.x - hr * 0.75, j.head.y + hr * 0.05),
            V2::new(j.head.x, j.head.y - hr * 0.05),
            V2::new(j.head.x + hr * 0.75, j.head.y + hr * 0.05),
        ],
        hr * 0.55,
        color,
    );
    // Hair clumps radiating from the crown — left side.
    for offset in [0.0, 0.18, 0.32] {
        let cx = j.head.x - hr * 0.35 + offset * hr * 0.25;
        let cy = j.head.y + hr * (0.10 - offset * 0.15);
        flat_stroke(
            &mut out,
            &[
                V2::new(cx - hr * 0.12, cy + hr * 0.08),
                V2::new(cx - hr * 0.35, cy - hr * 0.25),
                V2::new(cx - hr * 0.25, cy - hr * 0.45),
            ],
            hr * 0.42,
            color,
        );
    }
    // Hair clumps — right side.
    for offset in [0.0, 0.18, 0.32] {
        let cx = j.head.x + hr * 0.35 - offset * hr * 0.25;
        let cy = j.head.y + hr * (0.10 - offset * 0.15);
        flat_stroke(
            &mut out,
            &[
                V2::new(cx + hr * 0.12, cy + hr * 0.08),
                V2::new(cx + hr * 0.35, cy - hr * 0.25),
                V2::new(cx + hr * 0.25, cy - hr * 0.45),
            ],
            hr * 0.42,
            color,
        );
    }
    // Top center clump — spikes up.
    for offset in [-0.22, 0.0, 0.22] {
        let cx = j.head.x + offset * hr * 0.30;
        let cy = j.head.y - hr * 0.05;
        flat_stroke(
            &mut out,
            &[
                V2::new(cx - hr * 0.10, cy + hr * 0.10),
                V2::new(cx, cy - hr * 0.35),
                V2::new(cx + hr * 0.12, cy + hr * 0.05),
            ],
            hr * 0.48,
            color,
        );
    }
    // Back hair mass — covers the back of the head/neck.
    flat_stroke(
        &mut out,
        &[
            V2::new(j.head.x - hr * 0.70, j.head.y + hr * 0.15),
            V2::new(j.head.x - hr * 0.55, j.head.y + hr * 0.55),
            V2::new(j.head.x + hr * 0.55, j.head.y + hr * 0.55),
            V2::new(j.head.x + hr * 0.70, j.head.y + hr * 0.15),
        ],
        hr * 0.60,
        color,
    );

    // Arms, hands.
    for (s, e, w) in [
        (j.l_shoulder, j.l_elbow, j.l_wrist),
        (j.r_shoulder, j.r_elbow, j.r_wrist),
    ] {
        flat_stroke(&mut out, &[s, e], hr * 0.80, color);
        shadow_stroke(&mut out, &[s, e], hr * 0.80, color, 1.0);
        flat_stroke(&mut out, &[e, w], hr * 0.64, color);
        shadow_stroke(&mut out, &[e, w], hr * 0.64, color, 1.0);
        let hd = w.sub(e).norm();
        flat_stroke(
            &mut out,
            &[w, w.add(hd.mul(hr * 0.46))],
            hr * 0.66,
            color,
        );
        // Elbow cap.
        let n = e.sub(s).norm().perp().mul(hr * 0.18);
        flat_stroke(&mut out, &[e.sub(n), e.add(n)], hr * 0.74, color);
    }

    if !upper_only {
        for (i, (h, k, a)) in [
            (j.l_hip, j.l_knee, j.l_ankle),
            (j.r_hip, j.r_knee, j.r_ankle),
        ]
        .into_iter()
        .enumerate()
        {
            flat_stroke(&mut out, &[h, k], hr * 1.14, legs);
            shadow_stroke(&mut out, &[h, k], hr * 1.14, legs, if i == 1 { 1.0 } else { -1.0 });
            flat_stroke(&mut out, &[k, a], hr * 0.86, legs);
            shadow_stroke(&mut out, &[k, a], hr * 0.86, legs, if i == 1 { 1.0 } else { -1.0 });
            let d = a.sub(k).norm();
            let n = d.perp().mul(if i == 1 { -1.0 } else { 1.0 });
            let toe = a.add(n.mul(hr * 0.72)).add(d.mul(hr * 0.10));
            flat_stroke(&mut out, &[a, toe], hr * 0.76, color);
            // Knee cap.
            let n = k.sub(h).norm().perp().mul(hr * 0.16);
            flat_stroke(&mut out, &[k.sub(n), k.add(n)], hr * 1.02, legs);
        }
    }

    // Lenses are drawn as ellipses by the caller: a short stroke would render
    // as a rectangle, not an eye.
    let _ = lens;

    out
}

fn bone_list(j: &ResolvedJoints, upper_only: bool, head_only: bool) -> Vec<(V2, V2)> {
    if head_only {
        return vec![
            (j.head, j.neck),
            (j.neck, j.l_shoulder),
            (j.neck, j.r_shoulder),
        ];
    }
    let mut bones = vec![
        (j.head, j.neck),
        (j.neck, j.chest),
        (j.chest, j.pelvis),
        (j.l_shoulder, j.r_shoulder),
        (j.l_hip, j.r_hip),
        (j.l_shoulder, j.l_elbow),
        (j.l_elbow, j.l_wrist),
        (j.r_shoulder, j.r_elbow),
        (j.r_elbow, j.r_wrist),
        (j.neck, j.l_hip),
        (j.neck, j.r_hip),
    ];
    if !upper_only {
        bones.extend([
            (j.l_hip, j.l_knee),
            (j.l_knee, j.l_ankle),
            (j.r_hip, j.r_knee),
            (j.r_knee, j.r_ankle),
        ]);
    }
    bones
}

fn limb(
    out: &mut Vec<Stroke>,
    a: V2,
    b: V2,
    c: V2,
    r0: f32,
    r2: f32,
    line: &Style,
    detail: &Style,
) {
    let r1 = (r0 * 0.55 + r2 * 0.45) * 1.15;
    // Two-segment offset contours through the joint.
    for sign in [-1.0_f32, 1.0] {
        let d0 = b.sub(a).norm();
        let d1 = c.sub(b).norm();
        let n0 = d0.perp().mul(r0 * sign);
        let n1 = d1.perp().mul(r2 * sign);
        let p1 = b.add(d0.perp().mul(r1 * sign).lerp(d1.perp().mul(r1 * sign), 0.5));
        let curve = catmull_rom(
            &[a.add(n0), p1, c.add(n1)],
            12,
        );
        out.push(make_stroke(&curve, line.with_width(line.width * 0.82)));
    }
    // Suit rings across the limb: two per bone segment.
    let ring_style = Style {
        color: [detail.color[0], detail.color[1], detail.color[2], 0.48],
        ..*detail
    };
    for (p0, p1, r) in [(a, b, r0), (b, c, r2)] {
        let dir = p1.sub(p0).norm();
        let nrm = dir.perp().mul(r * 0.92);
        for t in [0.36_f32, 0.68] {
            let center = p0.lerp(p1, t);
            out.push(make_stroke(
                &[center.add(nrm), center.sub(nrm)],
                ring_style,
            ));
        }
    }
    // Joint crease.
    let d = c.sub(a).norm();
    let n = d.perp();
    let crease = catmull_rom(
        &[
            b.add(n.mul(-r1 * 0.75)),
            b.add(d.mul(r1 * 0.18)),
            b.add(n.mul(r1 * 0.75)),
        ],
        8,
    );
    out.push(make_stroke(&crease, detail.with_width(detail.width * 0.9)));
    // Long axis accent inside the limb.
    out.push(make_stroke(
        &[a.lerp(b, 0.18), b.lerp(c, 0.72)],
        Style {
            color: [detail.color[0], detail.color[1], detail.color[2], 0.32],
            ..*detail
        }
        .with_width(detail.width * 0.7),
    ));
}

#[allow(clippy::too_many_arguments)]
fn hand(
    out: &mut Vec<Stroke>,
    elbow: V2,
    wrist: V2,
    r0: f32,
    r1: f32,
    line: &Style,
    detail: &Style,
) {
    let d = wrist.sub(elbow).norm();
    let n = d.perp();
    let base = wrist;
    let tip = wrist.add(d.mul(r1));
    let p1 = base.add(n.mul(r0 * 0.75));
    let p2 = tip.add(n.mul(r0 * 0.35));
    let p3 = tip.add(n.mul(-r0 * 0.35));
    let p4 = base.add(n.mul(-r0 * 0.75));
    out.push(make_stroke(
        &catmull_rom(&[p1, p2, p3, p4, p1], 8),
        line.with_width(line.width * 0.8),
    ));
    for k in 0..3 {
        let t = 0.25 + k as f32 * 0.22;
        out.push(make_stroke(
            &[
                base.lerp(tip, t * 0.75).add(n.mul(r0 * 0.5)),
                base.lerp(tip, t * 0.75 + 0.18).add(n.mul(r0 * 0.12)),
            ],
            *detail,
        ));
    }
    // Thumb.
    out.push(make_stroke(
        &[
            base.add(n.mul(r0 * 0.45)),
            base.add(d.mul(r0 * 0.7)).add(n.mul(-r0 * 0.2)),
        ],
        *detail,
    ));
}

#[allow(clippy::too_many_arguments)]
fn foot(
    out: &mut Vec<Stroke>,
    knee: V2,
    ankle: V2,
    r: f32,
    line: &Style,
    detail: &Style,
    mirrored: bool,
) {
    let d = ankle.sub(knee).norm();
    let n = d.perp().mul(if mirrored { -1.0 } else { 1.0 });
    let toe = ankle.add(n.mul(r * 2.0)).add(d.mul(r * 0.2));
    let heel = ankle.sub(n.mul(r * 0.6));
    out.push(make_stroke(
        &catmull_rom(
            &[
                heel,
                ankle.add(n.mul(r * 1.15)),
                toe,
                toe.add(d.mul(r * 0.28)),
                ankle.add(n.mul(-r * 0.15)),
                heel,
            ],
            8,
        ),
        line.with_width(line.width * 0.82),
    ));
    out.push(make_stroke(
        &[heel.lerp(toe, 0.2), heel.lerp(toe, 0.85)],
        *detail,
    ));
}

// ── Composition IR ──────────────────────────────────────────────────────

fn d_ink() -> [f32; 4] {
    ink()
}
fn d_width() -> f32 {
    2.0
}
fn d_true() -> bool {
    true
}
fn d_brush() -> String {
    "ink".to_string()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Op {
    Stroke {
        points: Vec<[f32; 2]>,
        #[serde(default)]
        pressures: Option<Vec<f32>>,
        #[serde(default = "d_ink")]
        color: [f32; 4],
        #[serde(default = "d_width")]
        width: f32,
        #[serde(default = "d_brush")]
        brush: String,
        #[serde(default = "d_true")]
        taper: bool,
        #[serde(default)]
        smooth: bool,
        #[serde(default)]
        jitter: f32,
    },
    Line {
        from: [f32; 2],
        to: [f32; 2],
        #[serde(default = "d_ink")]
        color: [f32; 4],
        #[serde(default = "d_width")]
        width: f32,
        #[serde(default = "d_brush")]
        brush: String,
        #[serde(default = "d_true")]
        taper: bool,
    },
    Polyline {
        points: Vec<[f32; 2]>,
        #[serde(default)]
        closed: bool,
        #[serde(default = "d_ink")]
        color: [f32; 4],
        #[serde(default = "d_width")]
        width: f32,
        #[serde(default = "d_brush")]
        brush: String,
        #[serde(default = "d_true")]
        taper: bool,
        #[serde(default)]
        smooth: bool,
    },
    Bezier {
        p0: [f32; 2],
        p1: [f32; 2],
        p2: [f32; 2],
        p3: [f32; 2],
        #[serde(default = "d_ink")]
        color: [f32; 4],
        #[serde(default = "d_width")]
        width: f32,
        #[serde(default = "d_brush")]
        brush: String,
        #[serde(default = "d_true")]
        taper: bool,
    },
    Ellipse {
        center: [f32; 2],
        radius: [f32; 2],
        #[serde(default)]
        rotation: f32,
        #[serde(default = "d_ink")]
        color: [f32; 4],
        #[serde(default = "d_width")]
        width: f32,
        #[serde(default = "d_brush")]
        brush: String,
        #[serde(default)]
        filled: bool,
    },
    Arc {
        center: [f32; 2],
        radius: f32,
        start_deg: f32,
        end_deg: f32,
        #[serde(default = "d_ink")]
        color: [f32; 4],
        #[serde(default = "d_width")]
        width: f32,
        #[serde(default = "d_true")]
        taper: bool,
    },
    Hatch {
        polygon: Vec<[f32; 2]>,
        #[serde(default = "d_angle")]
        angle: f32,
        #[serde(default = "d_spacing")]
        spacing: f32,
        #[serde(default = "d_ink")]
        color: [f32; 4],
        #[serde(default = "d_fine")]
        width: f32,
        #[serde(default)]
        jitter: f32,
        #[serde(default)]
        cross: bool,
    },
    Stipple {
        polygon: Vec<[f32; 2]>,
        #[serde(default = "d_spacing")]
        spacing: f32,
        #[serde(default = "d_fine")]
        radius: f32,
        #[serde(default = "d_ink")]
        color: [f32; 4],
    },
    Burst {
        center: [f32; 2],
        #[serde(default = "d_inner")]
        inner: f32,
        #[serde(default = "d_outer")]
        outer: f32,
        #[serde(default = "d_rays")]
        rays: usize,
        #[serde(default = "d_fine")]
        width: f32,
        #[serde(default = "d_ink")]
        color: [f32; 4],
        #[serde(default = "d_jitter")]
        jitter: f32,
    },
    Skeleton {
        joints: Joints,
        #[serde(default = "d_true")]
        construction: bool,
        #[serde(default = "d_true")]
        ink: bool,
        #[serde(default)]
        head_only: bool,
        #[serde(default = "d_ink")]
        color: [f32; 4],
        #[serde(default)]
        head_radius: Option<f32>,
    },
    Figure {
        x: f32,
        y: f32,
        height: f32,
        #[serde(default = "d_pose")]
        pose: String,
        #[serde(default = "d_true")]
        construction: bool,
        #[serde(default = "d_true")]
        ink: bool,
        #[serde(default)]
        head_only: bool,
        #[serde(default = "d_ink")]
        color: [f32; 4],
        #[serde(default)]
        head_radius: Option<f32>,
    },
    FigureFlats {
        x: f32,
        y: f32,
        height: f32,
        #[serde(default = "d_pose")]
        pose: String,
        #[serde(default = "d_ink")]
        color: [f32; 4],
        #[serde(default)]
        legs_color: Option<[f32; 4]>,
        #[serde(default)]
        lens_color: Option<[f32; 4]>,
    },
    // ── Semantic drawing language: named anchors & constraints ──
    /// Define a named anchor at an absolute position or relative to another anchor.
    Anchor {
        name: String,
        #[serde(default)]
        at: Option<[f32; 2]>,
        #[serde(default)]
        rel: Option<AnchorRel>,
    },
    /// Constrain the relationship between two named anchors.
    /// Relations: same_x, same_y, same, distance, ratio.
    Constraint {
        name: String,
        a: String,
        b: String,
        relation: String,
        #[serde(default)]
        value: Option<f32>,
    },
    /// Draw a stroke through anchor-referenced points.
    StrokeRef {
        points: Vec<AnchorRef>,
        #[serde(default = "d_ink")]
        color: [f32; 4],
        #[serde(default = "d_width")]
        width: f32,
        #[serde(default = "d_brush")]
        brush: String,
        #[serde(default = "d_true")]
        taper: bool,
        #[serde(default)]
        smooth: bool,
    },
    /// Draw a line from one anchor to another.
    LineRef {
        from: AnchorRef,
        to: AnchorRef,
        #[serde(default = "d_ink")]
        color: [f32; 4],
        #[serde(default = "d_width")]
        width: f32,
        #[serde(default = "d_brush")]
        brush: String,
        #[serde(default = "d_true")]
        taper: bool,
    },
    /// Draw a circle/ellipse centered on an anchor.
    CircleRef {
        center: AnchorRef,
        radius: f32,
        #[serde(default = "d_ink")]
        color: [f32; 4],
        #[serde(default = "d_width")]
        width: f32,
        #[serde(default = "d_brush")]
        brush: String,
    },
}

fn d_angle() -> f32 {
    45.0
}
fn d_spacing() -> f32 {
    7.0
}
fn d_fine() -> f32 {
    1.2
}
fn d_inner() -> f32 {
    8.0
}
fn d_outer() -> f32 {
    120.0
}
fn d_rays() -> usize {
    24
}
fn d_jitter() -> f32 {
    0.35
}
fn d_pose() -> String {
    "hero".to_string()
}

// ── Semantic drawing language: named anchors, relative refs, constraints ──

/// A reference to a drawing position: either a concrete point or a named
/// anchor resolved by the pre-pass. Serde accepts either `[x, y]` or a bare
/// string name.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum AnchorRef {
    Point([f32; 2]),
    Named(String),
}

impl AnchorRef {
    pub fn point(x: f32, y: f32) -> Self {
        AnchorRef::Point([x, y])
    }
    pub fn named(name: impl Into<String>) -> Self {
        AnchorRef::Named(name.into())
    }
}

/// A relative anchor definition: position = base_anchor + (dx, dy).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AnchorRel {
    pub anchor: String,
    #[serde(default)]
    pub dx: f32,
    #[serde(default)]
    pub dy: f32,
}

/// Resolved anchor symbol table: name -> concrete position.
pub type AnchorTable = std::collections::HashMap<String, [f32; 2]>;

/// Resolve all Anchor and Constraint ops into a symbol table.
///
/// Two passes:
///   1. Collect absolute anchors and relative anchor definitions.
///   2. Resolve relative positions, then iterate constraints to a fixed point
///      (same_x, same_y, same, distance, ratio).
///
/// Returns the anchor table plus the indices of Anchor/Constraint ops that
/// should be stripped from the compile stream (they produce no strokes).
pub fn resolve_anchors(ops: &[Op]) -> (AnchorTable, Vec<usize>) {
    use std::collections::HashMap;
    let mut table: AnchorTable = HashMap::new();
    let mut strip: Vec<usize> = Vec::new();

    // Relative anchor definitions awaiting resolution.
    let mut relative: Vec<(usize, String, AnchorRel)> = Vec::new();

    // Pass 1: absolute anchors + collect relative definitions.
    for (i, op) in ops.iter().enumerate() {
        match op {
            Op::Anchor { name, at, rel } => {
                strip.push(i);
                if let Some(p) = at {
                    table.insert(name.clone(), *p);
                } else if let Some(r) = rel {
                    relative.push((i, name.clone(), r.clone()));
                }
            }
            Op::Constraint { .. } => {
                strip.push(i);
            }
            _ => {}
        }
    }

    // Resolve relative anchors (base must already be in table).
    for (_, name, rel) in &relative {
        if let Some(base) = table.get(&rel.anchor) {
            table.insert(name.clone(), [base[0] + rel.dx, base[1] + rel.dy]);
        }
    }

    // Pass 2: iterate constraints to a fixed point.
    let relations: Vec<(usize, String, String, String, Option<f32>)> = ops
        .iter()
        .enumerate()
        .filter_map(|(i, op)| {
            if let Op::Constraint { name: _, a, b, relation, value } = op {
                Some((i, a.clone(), b.clone(), relation.clone(), *value))
            } else {
                None
            }
        })
        .collect();

    let mut changed = true;
    let mut iterations = 0;
    while changed && iterations < 50 {
        changed = false;
        iterations += 1;
        for (_, a, b, relation, value) in &relations {
            let pa = table.get(a);
            let pb = table.get(b);
            match (pa, pb) {
                (Some(pa), Some(pb)) => {
                    let mut na = *pa;
                    let mut nb = *pb;
                    match relation.as_str() {
                        "same_x" => {
                            let mx = (pa[0] + pb[0]) * 0.5;
                            if (na[0] - mx).abs() > 0.5 { na[0] = mx; changed = true; }
                            if (nb[0] - mx).abs() > 0.5 { nb[0] = mx; changed = true; }
                        }
                        "same_y" => {
                            let my = (pa[1] + pb[1]) * 0.5;
                            if (na[1] - my).abs() > 0.5 { na[1] = my; changed = true; }
                            if (nb[1] - my).abs() > 0.5 { nb[1] = my; changed = true; }
                        }
                        "same" => {
                            let mx = (pa[0] + pb[0]) * 0.5;
                            let my = (pa[1] + pb[1]) * 0.5;
                            if (na[0] - mx).abs() > 0.5 { na[0] = mx; changed = true; }
                            if (na[1] - my).abs() > 0.5 { na[1] = my; changed = true; }
                            if (nb[0] - mx).abs() > 0.5 { nb[0] = mx; changed = true; }
                            if (nb[1] - my).abs() > 0.5 { nb[1] = my; changed = true; }
                        }
                        "distance" => {
                            let d = value.unwrap_or(0.0);
                            let dx = pb[0] - pa[0];
                            let dy = pb[1] - pa[1];
                            let cur = (dx * dx + dy * dy).sqrt();
                            if cur > 0.5 {
                                let scale = d / cur;
                                let mid = [(pa[0] + pb[0]) * 0.5, (pa[1] + pb[1]) * 0.5];
                                na[0] = mid[0] - dx * scale * 0.5;
                                na[1] = mid[1] - dy * scale * 0.5;
                                nb[0] = mid[0] + dx * scale * 0.5;
                                nb[1] = mid[1] + dy * scale * 0.5;
                                changed = true;
                            }
                        }
                        "ratio" => {
                            let r = value.unwrap_or(1.0);
                            let dx = pb[0] - pa[0];
                            let dy = pb[1] - pa[1];
                            let target_dx = dx * r;
                            let target_dy = dy * r;
                            if (dx - target_dx).abs() > 0.5 || (dy - target_dy).abs() > 0.5 {
                                nb[0] = pa[0] + target_dx;
                                nb[1] = pa[1] + target_dy;
                                changed = true;
                            }
                        }
                        _ => {}
                    }
                    table.insert(a.clone(), na);
                    table.insert(b.clone(), nb);
                }
                _ => {}
            }
        }
    }

    (table, strip)
}

fn style_of(color: [f32; 4], width: f32, brush: &str, taper: bool, jitter: f32) -> Style {
    Style::ink()
        .with_color(color)
        .with_width(width)
        .with_brush(Style::brush(brush))
        .with_jitter(jitter)
        .tap(taper)
}

trait Tap {
    fn tap(self, taper: bool) -> Self;
}
impl Tap for Style {
    fn tap(mut self, taper: bool) -> Self {
        self.taper = taper;
        self
    }
}

pub fn compile_ops(ops: &[Op]) -> Vec<Stroke> {
    compile_ops_with_anchors(ops).0
}

/// Like [`compile_ops`] but also returns the resolved anchor table so callers
/// can register named anchors in the document for measurement and critique.
pub fn compile_ops_with_anchors(ops: &[Op]) -> (Vec<Stroke>, AnchorTable) {
    // ── Semantic pre-pass: resolve named anchors & constraints ──
    let (anchor_table, strip_indices) = resolve_anchors(ops);
    let strip: std::collections::HashSet<usize> = strip_indices.into_iter().collect();

    /// Resolve an AnchorRef to a concrete point using the anchor table.
    fn resolve_ref(table: &AnchorTable, r: &AnchorRef) -> V2 {
        match r {
            AnchorRef::Point(p) => V2::new(p[0], p[1]),
            AnchorRef::Named(name) => table
                .get(name)
                .map(|p| V2::new(p[0], p[1]))
                .unwrap_or(V2::zero()),
        }
    }

    let mut out = Vec::new();
    for (i, op) in ops.iter().enumerate() {
        if strip.contains(&i) {
            continue;
        }
        match op {
            Op::Stroke {
                points,
                pressures,
                color,
                width,
                brush,
                taper,
                smooth,
                jitter,
            } => {
                let mut pts: Vec<V2> = points.iter().map(|p| V2::from(*p)).collect();
                if *smooth {
                    pts = catmull_rom(&pts, 8);
                }
                if let Some(press) = pressures {
                    let n = pts.len();
                    let strokes_pts: Vec<Point> = pts
                        .iter()
                        .enumerate()
                        .map(|(i, p)| {
                            let pr = press
                                .get(i)
                                .copied()
                                .or_else(|| press.last().copied())
                                .unwrap_or(1.0);
                            Point::with_pressure(p.x, p.y, pr.clamp(0.05, 1.5))
                        })
                        .collect();
                    let _ = n;
                    out.push(Stroke::from_points(
                        strokes_pts,
                        *color,
                        width.max(0.2),
                        Style::brush(brush),
                    ));
                } else {
                    out.push(make_stroke(
                        &pts,
                        style_of(*color, *width, brush, *taper, *jitter),
                    ));
                }
            }
            Op::Line {
                from,
                to,
                color,
                width,
                brush,
                taper,
            } => {
                out.push(make_stroke(
                    &[V2::from(*from), V2::from(*to)],
                    style_of(*color, *width, brush, *taper, 0.0),
                ));
            }
            Op::Polyline {
                points,
                closed,
                color,
                width,
                brush,
                taper,
                smooth,
            } => {
                let mut pts: Vec<V2> = points.iter().map(|p| V2::from(*p)).collect();
                if *smooth {
                    pts = catmull_rom(&pts, 8);
                }
                if *closed && !pts.is_empty() {
                    pts.push(pts[0]);
                }
                if pts.len() >= 2 {
                    out.push(make_stroke(
                        &pts,
                        style_of(*color, *width, brush, *taper, 0.0),
                    ));
                }
            }
            Op::Bezier {
                p0,
                p1,
                p2,
                p3,
                color,
                width,
                brush,
                taper,
            } => {
                let pts = cubic_bezier(
                    V2::from(*p0),
                    V2::from(*p1),
                    V2::from(*p2),
                    V2::from(*p3),
                    36,
                );
                out.push(make_stroke(
                    &pts,
                    style_of(*color, *width, brush, *taper, 0.0),
                ));
            }
            Op::Ellipse {
                center,
                radius,
                rotation,
                color,
                width,
                brush,
                filled,
            } => {
                let c = V2::from(*center);
                let pts = ellipse_points(c, radius[0], radius[1], *rotation, 64);
                out.push(make_stroke(
                    &pts,
                    style_of(*color, *width, brush, false, 0.0),
                ));
                if *filled {
                    // Dense chord fill, still vector strokes.
                    let mut a = -90.0_f32;
                    while a < 90.0 {
                        let ry = radius[1] * (a.to_radians().sin());
                        let rx = radius[0] * (a.to_radians().cos()).abs();
                        let _ = (ry, rx);
                        a += 4.0;
                    }
                    let spans = hatch_polygon(&pts, 30.0, (radius[1] / 8.0).max(3.0), 0.0);
                    for span in spans {
                        out.push(make_stroke(
                            &span,
                            style_of(*color, width * 0.8, brush, false, 0.0),
                        ));
                    }
                }
            }
            Op::Arc {
                center,
                radius,
                start_deg,
                end_deg,
                color,
                width,
                taper,
            } => {
                let c = V2::from(*center);
                let steps = 40;
                let pts: Vec<V2> = (0..=steps)
                    .map(|i| {
                        let t = i as f32 / steps as f32;
                        let a = (start_deg + (end_deg - start_deg) * t).to_radians();
                        V2::new(c.x + radius * a.cos(), c.y + radius * a.sin())
                    })
                    .collect();
                out.push(make_stroke(
                    &pts,
                    style_of(*color, *width, "ink", *taper, 0.0),
                ));
            }
            Op::Hatch {
                polygon,
                angle,
                spacing,
                color,
                width,
                jitter,
                cross,
            } => {
                let poly: Vec<V2> = polygon.iter().map(|p| V2::from(*p)).collect();
                for span in hatch_polygon(&poly, *angle, *spacing, *jitter) {
                    out.push(make_stroke(
                        &span,
                        style_of(*color, *width, "ink", true, 0.0),
                    ));
                }
                if *cross {
                    for span in hatch_polygon(&poly, *angle + 90.0, *spacing * 1.4, *jitter) {
                        out.push(make_stroke(
                            &span,
                            style_of(*color, *width * 0.8, "ink", true, 0.0),
                        ));
                    }
                }
            }
            Op::Stipple {
                polygon,
                spacing,
                radius,
                color,
            } => {
                let poly: Vec<V2> = polygon.iter().map(|p| V2::from(*p)).collect();
                out.extend(stipple_polygon(&poly, *spacing, *radius, *color));
            }
            Op::Burst {
                center,
                inner,
                outer,
                rays,
                width,
                color,
                jitter,
            } => {
                let c = V2::from(*center);
                for ray in radial_burst(c, *inner, *outer, *rays, *jitter) {
                    out.push(make_stroke(
                        &ray,
                        style_of(*color, *width, "ink", true, 0.0),
                    ));
                }
            }
            Op::Skeleton {
                joints,
                construction,
                ink: do_ink,
                head_only,
                color,
                head_radius,
            } => {
                out.extend(skeleton_strokes(
                    joints,
                    *construction,
                    *do_ink,
                    false,
                    *head_only,
                    *color,
                    *head_radius,
                ));
            }
            Op::Figure {
                x,
                y,
                height,
                pose,
                construction,
                ink: do_ink,
                head_only,
                color,
                head_radius,
            } => {
                let (joints, hr) = pose_joints(pose, *x, *y, *height);
                out.extend(skeleton_strokes(
                    &joints,
                    *construction,
                    *do_ink,
                    pose.eq_ignore_ascii_case("portrait"),
                    *head_only,
                    *color,
                    head_radius.or(Some(hr)),
                ));
            }
            Op::FigureFlats {
                x,
                y,
                height,
                pose,
                color,
                legs_color,
                lens_color,
            } => {
                out.extend(figure_flats(
                    *x,
                    *y,
                    *height,
                    pose,
                    *color,
                    *legs_color,
                    *lens_color,
                ));
            }
            // ── Semantic drawing language: anchor-referenced drawing ──
            Op::Anchor { .. } | Op::Constraint { .. } => {
                // Stripped by the pre-pass; should not reach here.
            }
            Op::StrokeRef {
                points,
                color,
                width,
                brush,
                taper,
                smooth,
            } => {
                let mut pts: Vec<V2> = points
                    .iter()
                    .map(|p| resolve_ref(&anchor_table, p))
                    .collect();
                if *smooth {
                    pts = catmull_rom(&pts, 8);
                }
                out.push(make_stroke(
                    &pts,
                    style_of(*color, *width, brush, *taper, 0.0),
                ));
            }
            Op::LineRef {
                from,
                to,
                color,
                width,
                brush,
                taper,
            } => {
                let p0 = resolve_ref(&anchor_table, from);
                let p1 = resolve_ref(&anchor_table, to);
                out.push(make_stroke(
                    &[p0, p1],
                    style_of(*color, *width, brush, *taper, 0.0),
                ));
            }
            Op::CircleRef {
                center,
                radius,
                color,
                width,
                brush,
            } => {
                let c = resolve_ref(&anchor_table, center);
                let r = radius.max(0.5);
                // Approximate circle with a polyline (16 segments).
                let pts: Vec<V2> = (0..16)
                    .map(|i| {
                        let a = i as f32 * std::f32::consts::TAU / 16.0;
                        V2::new(c.x + a.cos() * r, c.y + a.sin() * r)
                    })
                    .collect();
                out.push(make_stroke(
                    &pts,
                    style_of(*color, *width, brush, true, 0.0),
                ));
            }
        }
    }
    (out, anchor_table)
}

/// Compile a composition JSON object (`{ "ops": [...] }` or a bare array).
pub fn compile_value(value: &Value) -> Result<Vec<Stroke>> {
    let (strokes, _anchors) = compile_value_with_anchors(value)?;
    Ok(strokes)
}

/// Like [`compile_value`] but also returns the resolved anchor table.
pub fn compile_value_with_anchors(value: &Value) -> Result<(Vec<Stroke>, AnchorTable)> {
    let ops_value = if value.is_array() {
        value.clone()
    } else {
        value
            .get("ops")
            .cloned()
            .ok_or_else(|| anyhow!("composition needs an 'ops' array"))?
    };
    let ops: Vec<Op> = serde_json::from_value(ops_value)
        .map_err(|e| anyhow!("invalid composition op: {e}"))?;
    Ok(compile_ops_with_anchors(&ops))
}

/// Convenience for Rust callers (demo pages, tests).
pub fn compile_ops_value(ops: Value) -> Result<Vec<Stroke>> {
    let ops: Vec<Op> = serde_json::from_value(ops).map_err(|e| anyhow!("invalid ops: {e}"))?;
    Ok(compile_ops(&ops))
}


#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn figure_compiles_with_volume() {
        let v = json!({"ops": [
            {"op":"figure","x":200.0,"y":40.0,"height":380.0,"pose":"swing"},
            {"op":"figure","x":700.0,"y":30.0,"height":400.0,"pose":"portrait"},
            {"op":"hatch","polygon":[[0,0],[120,0],[120,120],[0,120]],"spacing":9.0,"cross":true},
            {"op":"burst","center":[60,60],"inner":4.0,"outer":90.0,"rays":18}
        ]});
        let strokes = compile_value(&v).unwrap();
        assert!(strokes.len() > 60, "expected a dense figure, got {}", strokes.len());
        assert!(strokes.iter().any(|s| s.points.len() > 10));
        assert!(strokes.iter().any(|s| (s.points.iter().map(|p| p.pressure).fold(0.0, f32::max)) > 0.9));
    }

    #[test]
    fn hatch_stays_inside_polygon_bounds() {
        let poly = vec![V2::new(0.0, 0.0), V2::new(100.0, 0.0), V2::new(100.0, 80.0), V2::new(0.0, 80.0)];
        let spans = hatch_polygon(&poly, 37.0, 8.0, 0.4);
        assert!(!spans.is_empty());
        for span in spans {
            for p in span {
                assert!(p.x >= -6.0 && p.x <= 106.0, "x out of bounds: {}", p.x);
                assert!(p.y >= -6.0 && p.y <= 86.0, "y out of bounds: {}", p.y);
            }
        }
    }

    #[test]
    fn skeleton_accepts_partial_joints() {
        let v = json!({"ops": [{"op":"skeleton","joints":{
            "head":[100,80],"neck":[100,110],"chest":[100,150],"pelvis":[100,250],
            "l_shoulder":[70,150],"r_shoulder":[130,150],
            "l_wrist":[40,220],"r_wrist":[170,120]
        }}]});
        let strokes = compile_value(&v).unwrap();
        assert!(strokes.len() > 20);
    }
}

// ── Document layer: marks, layers, frames, sequences ────────────────────

pub mod document;
pub use document::*;
pub mod compiler;
