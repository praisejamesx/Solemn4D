//! The pen: a physical nib plus the performance that drives it.
//!
//! A gesture is not a shape. It is three things at once:
//!
//!   1. a trajectory — where the hand travelled (a spline),
//!   2. a pressure envelope — how hard it pressed, over arc length,
//!   3. a nib — the physical tool (width, ellipse, angle, ink flow).
//!
//! The rasterizer walks the trajectory and deposits ink stamp by stamp with
//! an elliptical tip. Two consequences matter:
//!
//!   * overlapping deposits accumulate, so thin fast passages stay lighter
//!     than slow heavy ones, and crossings of light lines go darker — the
//!     texture of ink rather than the flatness of a filled outline;
//!   * the edge is feathered by a fraction of a pixel measured from the true
//!     ellipse distance field, so a stroke is smooth at any scale.
//!
//! Everything is deterministic: the "hand" noise is a hash of the stroke seed,
//! never a random number generator.

use crate::construct::raster::blend_pixel;
use crate::construct::{Color, Mark, V2};
use image::RgbaImage;
use std::f32::consts::TAU;

// ────────────────────────────────────────────────────────────────────────────
// Deterministic noise
// ────────────────────────────────────────────────────────────────────────────

#[inline]
fn hash_u32(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    x
}

#[inline]
fn hash01(x: u32) -> f32 {
    (hash_u32(x) >> 8) as f32 / 16_777_215.0
}

/// Smooth 1-D noise in [-1, 1] built from three hashed sine octaves.
fn hand_noise(t: f32, seed: u32) -> f32 {
    let mut s = 0.0;
    let mut amp = 1.0;
    let mut total = 0.0;
    for k in 0..3u32 {
        let f = 1.35 + k as f32 * 2.7;
        let ph = hash01(seed ^ (0x9e37_79b9u32.wrapping_mul(k + 1))) * TAU;
        s += (t * f * TAU + ph).sin() * amp;
        total += amp;
        amp *= 0.55;
    }
    s / total
}

/// Bilinear value noise in [0, 1] over a coarse lattice (dry-brush breakup).
fn value_noise2(x: f32, y: f32, seed: u32) -> f32 {
    let xi = x.floor();
    let yi = y.floor();
    let fx = x - xi;
    let fy = y - yi;
    let sx = fx * fx * (3.0 - 2.0 * fx);
    let sy = fy * fy * (3.0 - 2.0 * fy);
    let ix = xi as i32 as u32;
    let iy = yi as i32 as u32;
    let h = |a: u32, b: u32| {
        hash01(seed ^ hash_u32(a.wrapping_mul(0x27d4_eb2d) ^ b.wrapping_mul(0x1656_67b1)))
    };
    let a = h(ix, iy);
    let b = h(ix.wrapping_add(1), iy);
    let c = h(ix, iy.wrapping_add(1));
    let d = h(ix.wrapping_add(1), iy.wrapping_add(1));
    let ab = a + (b - a) * sx;
    let cd = c + (d - c) * sx;
    ab + (cd - ab) * sy
}

// ────────────────────────────────────────────────────────────────────────────
// Pen
// ────────────────────────────────────────────────────────────────────────────

/// A physical nib. `width` is the widest the tip can deposit; the actual width
/// at any instant is `width * (min_ratio + (1 - min_ratio) * pressure)`.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct Pen {
    /// Full width of the tip at full pressure, in canvas units.
    pub width: f32,
    /// Width at zero pressure as a fraction of `width` (0 = a needle point).
    pub min_ratio: f32,
    /// Minor/major axis of the elliptical tip. 1.0 is round; 0.3 is a nib.
    pub aspect: f32,
    /// Major-axis direction in radians. Travelling along it is thin.
    pub angle: f32,
    /// How far the nib rotates over the stroke, in radians.
    pub drift: f32,
    /// Ink density 0..1. Below 1 the stroke is translucent and crossings build.
    pub flow: f32,
    /// Edge feather in canvas units (0.5..1.0 reads as pen on paper).
    pub soft: f32,
    /// Lateral hand wobble as a fraction of the deposited width.
    pub wobble: f32,
    /// Dry-brush breakup 0..1, strongest where pressure is lowest.
    pub dry: f32,
}

impl Pen {
    /// A round drawing pen: even, forgiving, good for detail.
    pub fn round(width: f32) -> Self {
        Self {
            width,
            min_ratio: 0.10,
            aspect: 0.92,
            angle: 0.0,
            drift: 0.0,
            flow: 0.96,
            soft: 0.75,
            wobble: 0.10,
            dry: 0.0,
        }
    }

    /// A nib held at an angle: thin when travelling along `angle`, broad across.
    pub fn nib(width: f32, angle_deg: f32) -> Self {
        Self {
            width,
            min_ratio: 0.06,
            aspect: 0.30,
            angle: angle_deg.to_radians(),
            drift: 0.0,
            flow: 0.95,
            soft: 0.7,
            wobble: 0.08,
            dry: 0.05,
        }
    }

    /// A loaded brush: heavy belly, visible taper, slightly dry tail.
    pub fn brush(width: f32) -> Self {
        Self {
            width,
            min_ratio: 0.02,
            aspect: 0.72,
            angle: 0.0,
            drift: 0.0,
            flow: 0.92,
            soft: 0.9,
            wobble: 0.16,
            dry: 0.18,
        }
    }

    pub fn scaled(mut self, s: f32) -> Self {
        self.width *= s;
        self
    }

    #[inline]
    fn width_at(&self, q: f32) -> f32 {
        let q = q.clamp(0.0, 1.0);
        self.width * (self.min_ratio + (1.0 - self.min_ratio) * q)
    }
}

// ────────────────────────────────────────────────────────────────────────────
// Gesture
// ────────────────────────────────────────────────────────────────────────────

/// A performed stroke: nib + pressure envelope + a deterministic seed for the
/// hand's imperfections.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Gesture {
    pub pen: Pen,
    /// (t, pressure) knots over the arc parameter t ∈ [0,1]. Linear between.
    pub pressure: Vec<(f32, f32)>,
    pub seed: u32,
}

/// The pressure curve of a confident pull: quick bite, long belly, flicked exit.
pub fn pull() -> Vec<(f32, f32)> {
    vec![(0.0, 0.18), (0.14, 0.86), (0.42, 1.0), (0.78, 0.82), (1.0, 0.06)]
}

/// A fast flick: no bite, all exit.
pub fn flick() -> Vec<(f32, f32)> {
    vec![(0.0, 0.55), (0.28, 1.0), (1.0, 0.04)]
}

/// A slow, even, deliberate line.
pub fn even() -> Vec<(f32, f32)> {
    vec![(0.0, 0.55), (0.12, 0.92), (0.88, 0.92), (1.0, 0.5)]
}

/// A light detail line that fades out at both ends (lost and found).
pub fn whisper() -> Vec<(f32, f32)> {
    vec![(0.0, 0.02), (0.22, 0.62), (0.72, 0.52), (1.0, 0.02)]
}

/// Evaluate a pressure envelope at t with linear interpolation between knots.
pub fn eval_pressure(knots: &[(f32, f32)], t: f32) -> f32 {
    if knots.is_empty() {
        return 1.0;
    }
    if t <= knots[0].0 {
        return knots[0].1;
    }
    let last = knots[knots.len() - 1];
    if t >= last.0 {
        return last.1;
    }
    for i in 0..knots.len() - 1 {
        let (t0, q0) = knots[i];
        let (t1, q1) = knots[i + 1];
        if t >= t0 && t <= t1 {
            let u = (t - t0) / (t1 - t0).max(1e-6);
            // smoothstep: hands do not change force linearly
            let u = u * u * (3.0 - 2.0 * u);
            return q0 + (q1 - q0) * u;
        }
    }
    last.1
}

// ────────────────────────────────────────────────────────────────────────────
// Deposition
// ────────────────────────────────────────────────────────────────────────────

/// Stamp one elliptical deposit of ink.
#[allow(clippy::too_many_arguments)]
fn stamp(
    img: &mut RgbaImage,
    p: V2,
    tangent: V2,
    w: f32,
    q: f32,
    color: Color,
    pen: &Pen,
    t: f32,
    seed: u32,
) {
    if w < 0.12 {
        return;
    }
    let rx = (w * 0.5).max(0.12);
    let ry = (rx * pen.aspect.clamp(0.05, 1.0)).max(0.12);

    // The hand is not a plotter: the nib drifts and the trajectory wanders.
    let ang = pen.angle + pen.drift * t + 0.05 * hand_noise(t * 0.7, seed ^ 0x51ed);
    let (sa, ca) = ang.sin_cos();

    let wander = pen.wobble * w * hand_noise(t, seed);
    let c = p.add(tangent.perp().mul(wander));

    let (iw, ih) = img.dimensions();
    let reach = rx.max(ry) + pen.soft + 1.0;
    let x0 = ((c.x - reach).floor().max(0.0)) as u32;
    let y0 = ((c.y - reach).floor().max(0.0)) as u32;
    let x1 = ((c.x + reach).ceil().max(0.0) as u32).min(iw);
    let y1 = ((c.y + reach).ceil().max(0.0) as u32).min(ih);
    if x1 <= x0 || y1 <= y0 {
        return;
    }

    // Fast, light passages deposit less ink; slow, heavy ones deposit more.
    let base_alpha = pen.flow * (0.42 + 0.58 * q);
    let soft = pen.soft.max(0.45);
    let dry = pen.dry * (1.0 - q).powi(2);

    let irx2 = 1.0 / (rx * rx);
    let iry2 = 1.0 / (ry * ry);

    for py in y0..y1 {
        let fy = py as f32 + 0.5;
        let dy = fy - c.y;
        for px in x0..x1 {
            let fx = px as f32 + 0.5;
            let dx = fx - c.x;
            let u = dx * ca + dy * sa;
            let v = -dx * sa + dy * ca;
            let g2 = u * u * irx2 + v * v * iry2;
            if g2 > 2.25 {
                continue;
            }
            let g = g2.sqrt();
            // Distance to the ellipse boundary, in pixels, to first order.
            let gu = u * irx2;
            let gv = v * iry2;
            let grad = ((gu * gu + gv * gv).sqrt() / g.max(1e-6)).max(1e-5);
            let d = (g - 1.0) / grad;
            let mut cov = (0.5 - d / soft).clamp(0.0, 1.0);
            if cov <= 0.0 {
                continue;
            }
            if dry > 0.001 {
                let n = value_noise2(fx / 2.2, fy / 2.2, seed ^ 0x2f9a);
                let keep = ((n - dry) / (1.0 - dry).max(1e-3)).clamp(0.0, 1.0);
                cov *= keep;
                if cov <= 0.0 {
                    continue;
                }
            }
            blend_pixel(img, px, py, color, base_alpha * cov);
        }
    }
}

/// Rasterize a gesture into an existing image.
pub fn rasterize_gesture(mark: &Mark, g: &Gesture, img: &mut RgbaImage) {
    let len = mark.path.length();
    if !len.is_finite() || len <= 1e-3 {
        // Degenerate path: a single dot is still a mark.
        stamp(
            img,
            mark.path.segments.first().map(|s| s.eval(0.0)).unwrap_or(V2::ZERO),
            V2::new(1.0, 0.0),
            g.pen.width_at(eval_pressure(&g.pressure, 0.0)),
            eval_pressure(&g.pressure, 0.0),
            mark.color,
            &g.pen,
            0.0,
            g.seed,
        );
        return;
    }

    // A dense arc-length polyline: ~1px between vertices, capped for sanity.
    let dense_n = (len.ceil() as usize).clamp(8, 6000);
    let dense = mark.path.sample_uniform(dense_n);
    if dense.is_empty() {
        return;
    }

    let mut last = dense[0].0;
    let n = dense.len();
    for i in 0..n {
        let (p, t) = dense[i];
        let q = eval_pressure(&g.pressure, t);
        let w = g.pen.width_at(q);

        // Emit when we have travelled far enough that stamps still fuse.
        let step = (0.20 * w).max(0.38);
        if i != 0 && i != n - 1 && p.sub(last).len() < step {
            continue;
        }

        let tangent = if i == 0 {
            dense[1].0.sub(p)
        } else if i == n - 1 {
            p.sub(dense[n - 2].0)
        } else {
            dense[i + 1].0.sub(dense[i - 1].0)
        };
        let tangent = tangent.norm();
        let tangent = if tangent.len() < 0.5 { V2::new(1.0, 0.0) } else { tangent };

        stamp(img, p, tangent, w, q, mark.color, &g.pen, t, g.seed);
        last = p;
    }
}
