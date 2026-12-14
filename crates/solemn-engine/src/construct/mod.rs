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

#[derive(Clone, Copy, Debug, PartialEq)]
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

#[derive(Clone, Debug)]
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

#[derive(Clone, Debug)]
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
        let total = self.length();
        if total < 1e-6 {
            return vec![(V2::ZERO, 0.0)];
        }
        let mut out = Vec::with_capacity(n + 1);
        let mut remaining = n;
        let mut acc_len = 0.0;

        for seg in &self.segments {
            let seg_len = seg.length();
            let seg_n = if seg_len < 1e-6 {
                0
            } else {
                ((seg_len / total) * n as f32).round() as usize
            };
            if seg_n == 0 {
                continue;
            }
            let seg_samples = seg.sample(seg_n);
            let seg_len_seg = seg.length();
            for (pt, t_seg) in seg_samples {
                let t_global = (acc_len + t_seg * seg_len_seg) / total;
                out.push((pt, t_global));
            }
            acc_len += seg_len_seg;
            remaining = remaining.saturating_sub(seg_n);
        }

        // Ensure endpoints present.
        if let Some(first_seg) = self.segments.first() {
            let start = first_seg.eval(0.0);
            out.insert(0, (start, 0.0));
        }
        if let Some(last_seg) = self.segments.last() {
            let end = last_seg.eval(1.0);
            out.push((end, 1.0));
        }

        out
    }
}

// ────────────────────────────────────────────────────────────────────────────
// Width profile
// ────────────────────────────────────────────────────────────────────────────

/// Width as a function of path parameter t ∈ [0,1].
/// Knots are (t, width) pairs, sorted by t. Linear interpolation between.
#[derive(Clone, Debug)]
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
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

#[derive(Clone, Debug)]
pub struct Mark {
    pub path: Path,
    pub width: WidthProfile,
    pub color: Color,
    pub role: Role,
    pub tau: f32, // time/order parameter
}

impl Mark {
    pub fn contour(path: Path, width: f32, color: Color) -> Self {
        Self {
            path,
            width: WidthProfile::constant(width),
            color,
            role: Role::Contour,
            tau: 0.0,
        }
    }

    pub fn interior(path: Path, width: f32, color: Color) -> Self {
        Self {
            path,
            width: WidthProfile::constant(width),
            color,
            role: Role::Interior,
            tau: 0.0,
        }
    }

    pub fn with_tau(mut self, tau: f32) -> Self {
        self.tau = tau;
        self
    }
}

// ────────────────────────────────────────────────────────────────────────────
// Construct — solvable cluster of marks + distinctions
// ────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug)]
pub enum Distinction {
    Coincident { a: usize, b: usize, point_a: f32, point_b: f32 },
    Parallel { a: usize, b: usize },
    Perpendicular { a: usize, b: usize },
    Tangent { a: usize, b: usize },
    Equidistant { a: usize, b: usize, distance: f32 },
    Frames { inner: usize, outer: usize },
}

#[derive(Clone, Debug)]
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

#[derive(Clone, Debug)]
pub struct Camera {
    pub eye: V3,
    pub target: V3,
    pub up: V3,
    pub focal: f32,
    pub margin: f32,
}

#[derive(Clone, Copy, Debug)]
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
pub mod constraint;

pub use raster::{composite, rasterize_mark};
pub use constraint::{ResolvedMark, Solver};
