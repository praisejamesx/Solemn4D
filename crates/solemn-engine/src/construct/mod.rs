//! Constructive drawing kernel.
//!
//! The finite means: Marks, Distinctions, Constructs, and a deterministic
//! rasterizer. Everything downstream (comic figures, anatomy, perspective,
//! BCI input) builds on this. No hidden state, no randomness, no diffusion.

use image::{Rgba, RgbaImage};
use std::f32::consts::PI;

// ────────────────────────────────────────────────────────────────────────────
// 2D vector primitives
// ────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct V2 {
    pub x: f32,
    pub y: f32,
}

impl V2 {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    pub fn add(self, o: V2) -> V2 {
        V2 { x: self.x + o.x, y: self.y + o.y }
    }
    pub fn sub(self, o: V2) -> V2 {
        V2 { x: self.x - o.x, y: self.y - o.y }
    }
    pub fn mul(self, s: f32) -> V2 {
        V2 { x: self.x * s, y: self.y * s }
    }
    pub fn div(self, s: f32) -> V2 {
        V2 { x: self.x / s, y: self.y / s }
    }
    pub fn dot(self, o: V2) -> f32 {
        self.x * o.x + self.y * o.y
    }
    pub fn cross(self, o: V2) -> f32 {
        self.x * o.y - self.y * o.x
    }
    pub fn len(self) -> f32 {
        self.dot(self).sqrt()
    }
    pub fn norm(self) -> V2 {
        let l = self.len();
        if l < 1e-6 {
            V2::ZERO
        } else {
            self.div(l)
        }
    }
    pub fn perp(self) -> V2 {
        V2 { x: -self.y, y: self.x } // 90° counter-clockwise
    }
    pub fn lerp(self, o: V2, t: f32) -> V2 {
        self.add(o.sub(self).mul(t))
    }
}

impl std::ops::Add for V2 {
    type Output = V2;
    fn add(self, o: V2) -> V2 {
        self.add(o)
    }
}
impl std::ops::Sub for V2 {
    type Output = V2;
    fn sub(self, o: V2) -> V2 {
        self.sub(o)
    }
}
impl std::ops::Mul<f32> for V2 {
    type Output = V2;
    fn mul(self, s: f32) -> V2 {
        self.mul(s)
    }
}

// ────────────────────────────────────────────────────────────────────────────
// Path representation
// ────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub enum Segment {
    /// Straight line from `from` to `to`.
    Line { from: V2, to: V2 },
    /// Cubic Bézier p0→p3 with controls p1, p2.
    Cubic { p0: V2, p1: V2, p2: V2, p3: V2 },
}

impl Segment {
    /// Evaluate point at parameter t ∈ [0,1].
    pub fn eval(&self, t: f32) -> V2 {
        match self {
            Segment::Line { from, to } => from.lerp(*to, t),
            Segment::Cubic { p0, p1, p2, p3 } => {
                let u = 1.0 - t;
                let u2 = u * u;
                let u3 = u2 * u;
                let t2 = t * t;
                let t3 = t2 * t;
                *p0 * u3 + *p1 * (3.0 * u2 * t) + *p2 * (3.0 * u * t2) + *p3 * t3
            }
        }
    }

    /// Derivative at parameter t (tangent, not normalized).
    pub fn deriv(&self, t: f32) -> V2 {
        match self {
            Segment::Line { from, to } => to.sub(*from),
            Segment::Cubic { p0, p1, p2, p3 } => {
                let u = 1.0 - t;
                let u2 = u * u;
                let t2 = t * t;
                *p1 * (3.0 * u2) + *p2 * (6.0 * u * t) + *p3 * (3.0 * t2)
                    - *p0 * (3.0 * u2)
                    - *p1 * (6.0 * u * t)
                    - *p2 * (3.0 * t2)
            }
        }
    }

    /// Approximate length via adaptive subdivision.
    pub fn length(&self) -> f32 {
        match self {
            Segment::Line { from, to } => {
                let from = *from;
                let to = *to;
                from.sub(to).len()
            }
            Segment::Cubic { p0, p1, p2, p3 } => {
                let p0 = *p0;
                let p1 = *p1;
                let p2 = *p2;
                let p3 = *p3;
                // Sample 16 segments and sum chord lengths (good enough for
                // stroke width integration at this precision).
                let mut total = 0.0;
                let mut prev = p0; // t = 0
                for i in 1..=16 {
                    let t = i as f32 / 16.0;
                    let u = 1.0 - t;
                    let u2 = u * u;
                    let u3 = u2 * u;
                    let t2 = t * t;
                    let t3 = t2 * t;
                    let cur = p0.mul(u3)
                        .add(p1.mul(3.0 * u2 * t))
                        .add(p2.mul(3.0 * u * t2))
                        .add(p3.mul(t3));
                    total += cur.sub(prev).len();
                    prev = cur;
                }
                total
            }
        }
    }

    /// Subdivide into sample points with associated width evaluations.
    pub fn sample(&self, n: usize) -> Vec<(V2, f32)> {
        let mut pts = Vec::with_capacity(n + 1);
        for i in 0..=n {
            let t = i as f32 / n as f32;
            pts.push((self.eval(t), t));
        }
        pts
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Path {
    pub segments: Vec<Segment>,
}

impl Path {
    pub fn new() -> Self {
        Self { segments: Vec::new() }
    }

    pub fn line(from: V2, to: V2) -> Self {
        Self {
            segments: vec![Segment::Line { from, to }],
        }
    }

    pub fn cubic(p0: V2, p1: V2, p2: V2, p3: V2) -> Self {
        Self {
            segments: vec![Segment::Cubic { p0, p1, p2, p3 }],
        }
    }

    /// Closed ellipse approximated by four cubic Bézier segments (kappa).
    pub fn ellipse(center: V2, rx: f32, ry: f32) -> Self {
        let k = 0.552_284_75;
        let (cx, cy) = (center.x, center.y);
        let (ox, oy) = (rx * k, ry * k);
        let mut p = Self::new();
        p.push(Segment::Cubic {
            p0: V2::new(cx + rx, cy),
            p1: V2::new(cx + rx, cy + oy),
            p2: V2::new(cx + ox, cy + ry),
            p3: V2::new(cx, cy + ry),
        });
        p.push(Segment::Cubic {
            p0: V2::new(cx, cy + ry),
            p1: V2::new(cx - ox, cy + ry),
            p2: V2::new(cx - rx, cy + oy),
            p3: V2::new(cx - rx, cy),
        });
        p.push(Segment::Cubic {
            p0: V2::new(cx - rx, cy),
            p1: V2::new(cx - rx, cy - oy),
            p2: V2::new(cx - ox, cy - ry),
            p3: V2::new(cx, cy - ry),
        });
        p.push(Segment::Cubic {
            p0: V2::new(cx, cy - ry),
            p1: V2::new(cx + ox, cy - ry),
            p2: V2::new(cx + rx, cy - oy),
            p3: V2::new(cx + rx, cy),
        });
        p
    }

    /// Open circular arc from `start` to `end` radians, approximated by cubic
    /// segments (max 90° each).
    pub fn arc(center: V2, r: f32, start: f32, end: f32) -> Self {
        use std::f32::consts::PI;
        let mut p = Self::new();
        let sweep = end - start;
        let n = ((sweep.abs() / (PI / 2.0)).ceil() as usize).max(1);
        let step = sweep / n as f32;
        let k = (4.0 / 3.0) * (step / 4.0).tan();
        let mut a0 = start;
        for _ in 0..n {
            let a1 = a0 + step;
            let p0 = V2::new(center.x + r * a0.cos(), center.y + r * a0.sin());
            let p3 = V2::new(center.x + r * a1.cos(), center.y + r * a1.sin());
            let p1 = V2::new(p0.x - k * r * a0.sin(), p0.y + k * r * a0.cos());
            let p2 = V2::new(p3.x + k * r * a1.sin(), p3.y - k * r * a1.cos());
            p.push(Segment::Cubic { p0, p1, p2, p3 });
            a0 = a1;
        }
        p
    }

    /// Closed polyline through the given points (no smoothing).
    pub fn polygon(points: &[V2]) -> Self {
        let n = points.len();
        let mut p = Self::new();
        if n < 2 {
            return p;
        }
        for i in 0..n {
            p.push(Segment::Line {
                from: points[i],
                to: points[(i + 1) % n],
            });
        }
        p
    }

    /// Closed Catmull-Rom spline through the given points.
    pub fn closed_spline(points: &[V2]) -> Self {
        let n = points.len();
        let mut p = Self::new();
        if n < 3 {
            return p;
        }
        for i in 0..n {
            let p0 = points[(i + n - 1) % n];
            let p1 = points[i];
            let p2 = points[(i + 1) % n];
            let p3 = points[(i + 2) % n];
            let b1 = p1.add(p2.sub(p0).mul(1.0 / 6.0));
            let b2 = p2.sub(p3.sub(p1).mul(1.0 / 6.0));
            p.push(Segment::Cubic { p0: p1, p1: b1, p2: b2, p3: p2 });
        }
        p
    }

    /// Open Catmull-Rom spline through the given points.
    pub fn open_spline(points: &[V2]) -> Self {
        let n = points.len();
        let mut p = Self::new();
        if n < 2 {
            return p;
        }
        if n == 2 {
            p.push(Segment::Line { from: points[0], to: points[1] });
            return p;
        }
        for i in 0..n - 1 {
            let p0 = if i == 0 { points[0] } else { points[i - 1] };
            let p1 = points[i];
            let p2 = points[i + 1];
            let p3 = if i + 2 < n { points[i + 2] } else { points[n - 1] };
            let b1 = p1.add(p2.sub(p0).mul(1.0 / 6.0));
            let b2 = p2.sub(p3.sub(p1).mul(1.0 / 6.0));
            p.push(Segment::Cubic { p0: p1, p1: b1, p2: b2, p3: p2 });
        }
        p
    }

    /// Apply an affine point transform to every control point.
    pub fn transform<F: Fn(V2) -> V2>(&self, f: F) -> Path {        let mut out = Path::new();
        for seg in &self.segments {
            match seg {
                Segment::Line { from, to } => out.push(Segment::Line { from: f(*from), to: f(*to) }),
                Segment::Cubic { p0, p1, p2, p3 } => out.push(Segment::Cubic {
                    p0: f(*p0),
                    p1: f(*p1),
                    p2: f(*p2),
                    p3: f(*p3),
                }),
            }
        }
        out
    }

    pub fn push(&mut self, seg: Segment) {
        self.segments.push(seg);
    }

    /// Total length of all segments.
    pub fn length(&self) -> f32 {
        self.segments.iter().map(|s| s.length()).sum()
    }

    /// Sample the whole path at uniform arc-length intervals (approx).
    /// Returns (point, t_global, width_param) where t_global is the
    /// normalized position along the whole path.
    pub fn sample_uniform(&self, n: usize) -> Vec<(V2, f32)> {
        let n = n.max(1);
        let total = self.length();
        if total < 1e-6 || self.segments.is_empty() {
            let p = self.segments.first().map(|s| s.eval(0.0)).unwrap_or(V2::ZERO);
            return vec![(p, 0.0)];
        }
        // Cumulative arc length at the end of each segment.
        let mut cum = Vec::with_capacity(self.segments.len());
        let mut acc = 0.0f32;
        for seg in &self.segments {
            acc += seg.length();
            cum.push(acc);
        }
        let mut out = Vec::with_capacity(n + 1);
        let mut si = 0usize;
        let mut prev = 0.0f32;
        for k in 0..=n {
            let target = total * k as f32 / n as f32;
            while si + 1 < self.segments.len() && cum[si] < target {
                prev = cum[si];
                si += 1;
            }
            let seg = &self.segments[si];
            let seg_len = (cum[si] - prev).max(1e-6);
            let local = ((target - prev) / seg_len).clamp(0.0, 1.0);
            out.push((seg.eval(local), (target / total).clamp(0.0, 1.0)));
        }
        out
    }
}

// ────────────────────────────────────────────────────────────────────────────
// Width profile
// ────────────────────────────────────────────────────────────────────────────

/// Width as a function of path parameter t ∈ [0,1].
/// Knots are (t, width) pairs, sorted by t. Linear interpolation between.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct WidthProfile {
    pub knots: Vec<(f32, f32)>,
    pub default: f32,
}

impl WidthProfile {
    pub fn constant(w: f32) -> Self {
        Self {
            knots: vec![(0.0, w), (1.0, w)],
            default: w,
        }
    }

    pub fn tapered(start: f32, mid: f32, end: f32) -> Self {
        Self {
            knots: vec![(0.0, start), (0.5, mid), (1.0, end)],
            default: mid,
        }
    }

    pub fn eval(&self, t: f32) -> f32 {
        if self.knots.is_empty() {
            return self.default;
        }
        if t <= self.knots[0].0 {
            return self.knots[0].1;
        }
        if t >= self.knots.last().unwrap().0 {
            return self.knots.last().unwrap().1;
        }
        // Find segment.
        for i in 0..(self.knots.len() - 1) {
            let (t0, w0) = self.knots[i];
            let (t1, w1) = self.knots[i + 1];
            if t >= t0 && t <= t1 {
                let local = (t - t0) / (t1 - t0).max(1e-6);
                return w0 + (w1 - w0) * local;
            }
        }
        self.default
    }
}

// ────────────────────────────────────────────────────────────────────────────
// Brush — stroke dynamics (taper, pressure, chisel nib)
// ────────────────────────────────────────────────────────────────────────────

/// A brush stroke's dynamics. Width is a function of the path parameter,
/// tapering at the ends and bulging under pressure. A fixed `nib` direction
/// turns the stroke into a calligraphic chisel: thin when travelling along the
/// nib, thick across it.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct Brush {
    pub width: f32,
    pub taper_in: f32,
    pub taper_out: f32,
    pub pressure: f32,
    pub nib: Option<V2>,
}

impl Brush {
    pub fn round(width: f32) -> Self {
        Self { width, taper_in: 0.12, taper_out: 0.18, pressure: 1.0, nib: None }
    }

    pub fn chisel(width: f32, angle: f32) -> Self {
        Self {
            width,
            taper_in: 0.12,
            taper_out: 0.18,
            pressure: 1.0,
            nib: Some(V2::new(angle.cos(), angle.sin())),
        }
    }

    pub fn with_taper(mut self, taper_in: f32, taper_out: f32) -> Self {
        self.taper_in = taper_in;
        self.taper_out = taper_out;
        self
    }

    pub fn with_pressure(mut self, pressure: f32) -> Self {
        self.pressure = pressure;
        self
    }

    /// Stroke width at parameter t ∈ [0,1].
    pub fn eval(&self, t: f32) -> f32 {
        let ti = if self.taper_in > 1e-4 {
            (t / self.taper_in).min(1.0)
        } else {
            1.0
        };
        let to = if self.taper_out > 1e-4 {
            ((1.0 - t) / self.taper_out).min(1.0)
        } else {
            1.0
        };
        let taper = ti.min(to).max(0.0);
        let bump = 1.0 + (self.pressure - 1.0) * (std::f32::consts::PI * t).sin();
        self.width * taper * bump
    }
}

// ────────────────────────────────────────────────────────────────────────────
// Color and Role
// ────────────────────────────────────────────────────────────────────────────

pub type Color = [f32; 4]; // premultiplied RGBA, 0..1

pub fn color_rgba(r: f32, g: f32, b: f32, a: f32) -> Color {
    [r, g, b, a]
}
pub fn color_ink() -> Color {
    [0.055, 0.06, 0.075, 1.0]
}
pub fn color_paper() -> Color {
    [0.975, 0.965, 0.945, 1.0]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Role {
    /// Opaque base fill (skin, hair mass, costume flats).
    Flat,
    /// Outer silhouette / defining edge (thick).
    Contour,
    /// Internal form line (thin, subordinate).
    Interior,
    /// Form-following shadow mark.
    Hatch,
    /// High-detail emphasis (eyes, emblem).
    Accent,
    /// Non-final construction guide.
    Construction,
}

// ────────────────────────────────────────────────────────────────────────────
// Mark — the atomic drawable element
// ────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Mark {
    pub path: Path,
    pub width: WidthProfile,
    pub color: Color,
    pub role: Role,
    pub tau: f32, // time/order parameter
    /// If true, fill the closed path; if false, stroke the path.
    pub fill: bool,
    /// Optional brush dynamics (overrides `width` when present).
    pub brush: Option<Brush>,
    /// Optional pen gesture (overrides both `width` and `brush` when present).
    pub gesture: Option<crate::construct::pen::Gesture>,
}

impl Mark {
    pub fn contour(path: Path, width: f32, color: Color) -> Self {
        Self {
            path,
            width: WidthProfile::constant(width),
            color,
            role: Role::Contour,
            tau: 0.0,
            fill: false,
            brush: None,
            gesture: None,
        }
    }

    pub fn interior(path: Path, width: f32, color: Color) -> Self {
        Self {
            path,
            width: WidthProfile::constant(width),
            color,
            role: Role::Interior,
            tau: 0.0,
            fill: false,
            brush: None,
            gesture: None,
        }
    }

    /// A filled region (eye socket, hair mass, costume panel).
    pub fn fill(path: Path, color: Color) -> Self {
        Self {
            path,
            width: WidthProfile::constant(0.0),
            color,
            role: Role::Flat,
            tau: 0.0,
            fill: true,
            brush: None,
            gesture: None,
        }
    }

    /// A stroked mark with brush dynamics.
    pub fn brush(path: Path, brush: Brush, color: Color) -> Self {
        Self {
            path,
            width: WidthProfile::constant(brush.width),
            color,
            role: Role::Contour,
            tau: 0.0,
            fill: false,
            brush: Some(brush),
            gesture: None,
        }
    }

    /// A performed pen gesture: trajectory + nib + pressure envelope.
    pub fn gesture(
        path: Path,
        pen: crate::construct::pen::Pen,
        pressure: Vec<(f32, f32)>,
        color: Color,
        role: Role,
        tau: f32,
        seed: u32,
    ) -> Self {
        Self {
            path,
            width: WidthProfile::constant(pen.width),
            color,
            role,
            tau,
            fill: false,
            brush: None,
            gesture: Some(crate::construct::pen::Gesture { pen, pressure, seed }),
        }
    }

    pub fn with_tau(mut self, tau: f32) -> Self {
        self.tau = tau;
        self
    }

    pub fn with_role(mut self, role: Role) -> Self {
        self.role = role;
        self
    }

    pub fn with_width(mut self, width: WidthProfile) -> Self {
        self.width = width;
        self
    }

    pub fn with_brush(mut self, brush: Brush) -> Self {
        self.brush = Some(brush);
        self
    }
}

// ────────────────────────────────────────────────────────────────────────────
// Construct — solvable cluster of marks + distinctions
// ────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub enum Distinction {
    Coincident { a: usize, b: usize, point_a: f32, point_b: f32 },
    Parallel { a: usize, b: usize },
    Perpendicular { a: usize, b: usize },
    Tangent { a: usize, b: usize },
    Equidistant { a: usize, b: usize, distance: f32 },
    Frames { inner: usize, outer: usize },
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Construct {
    pub marks: Vec<Mark>,
    pub distinctions: Vec<Distinction>,
    pub params: Vec<f32>, // free parameters exposed to LLM/BCI
}

impl Construct {
    pub fn new() -> Self {
        Self {
            marks: Vec::new(),
            distinctions: Vec::new(),
            params: Vec::new(),
        }
    }

    pub fn add_mark(&mut self, m: Mark) -> usize {
        let id = self.marks.len();
        self.marks.push(m);
        id
    }

    pub fn add_distinction(&mut self, d: Distinction) {
        self.distinctions.push(d);
    }
}

// ────────────────────────────────────────────────────────────────────────────
// Camera
// ────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Camera {
    pub eye: V3,
    pub target: V3,
    pub up: V3,
    pub focal: f32,
    pub margin: f32,
}

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct V3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl V3 {
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }
    pub fn sub(self, o: V3) -> V3 {
        V3 { x: self.x - o.x, y: self.y - o.y, z: self.z - o.z }
    }
    pub fn dot(self, o: V3) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    pub fn len(self) -> f32 {
        self.dot(self).sqrt()
    }
    pub fn norm(self) -> V3 {
        let l = self.len();
        if l < 1e-6 {
            V3::ZERO
        } else {
            V3 { x: self.x / l, y: self.y / l, z: self.z / l }
        }
    }
    pub fn cross(self, o: V3) -> V3 {
        V3 {
            x: self.y * o.z - self.z * o.y,
            y: self.z * o.x - self.x * o.z,
            z: self.x * o.y - self.y * o.x,
        }
    }
}

impl V3 {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0, z: 0.0 };
}

impl Camera {
    pub fn heroic() -> Self {
        Self {
            eye: V3::new(2.05, 2.35, -8.0),
            target: V3::new(0.0, 3.55, 0.0),
            up: V3::new(0.0, 1.0, 0.0),
            focal: 1500.0,
            margin: 0.08,
        }
    }

    /// Project 3D point to (screen_x, screen_y, depth).
    pub fn project(&self, p: V3) -> (f32, f32, f32) {
        let r = p.sub(self.eye);
        // Build camera basis.
        let bz = self.target.sub(self.eye).norm(); // forward
        let bx = self.up.cross(bz).norm(); // right
        let by = bz.cross(bx); // up (orthonormal)

        let cx = r.dot(bx);
        let cy = r.dot(by);
        let cz = r.dot(bz);
        let depth = (-cz).max(1e-3);
        (self.focal * cx / depth, -self.focal * cy / depth, depth)
    }
}

// ────────────────────────────────────────────────────────────────────────────
// Module re-exports
// ────────────────────────────────────────────────────────────────────────────

pub mod raster;
pub mod pen;
pub mod constraint;
pub mod field;
pub mod fieldlang;
pub mod inklang;
pub mod inkout;
pub mod figure;
pub mod line_select;
pub mod skeleton;
pub mod percept;
pub mod head;
pub mod shade;
pub mod relief;
pub mod derive;
pub mod svg;
pub mod plate;
pub mod lens;

pub use raster::{composite, rasterize_mark};
pub use constraint::{ResolvedMark, Solver};
