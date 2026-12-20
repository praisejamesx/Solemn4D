//! Scalar-field algebra + distinction-to-ink operators (engine primitives).
//!
//! A form is a scalar field over the plane. Ink is never authored as drawn
//! polygons by the engine: fills are zero-level iso-contours, rim lights are
//! normal-facing contour runs, halftone is a quantized shading field, radial
//! hatch is field-clipped rays. The finite means live here; compositions live
//! in Ink source (see `construct::inklang`).

use crate::construct::{Brush, Color, Mark, Path, Role, Segment, V2, WidthProfile};
use crate::construct::field::thin;
use image::RgbaImage;
use std::collections::BTreeMap;

// ── Field algebra ───────────────────────────────────────────────────────────

#[derive(Clone)]
pub enum F {
    Circle { c: V2, r: f32 },
    Ellipse { c: V2, rx: f32, ry: f32, cos: f32, sin: f32 },
    Capsule { a: V2, b: V2, r: f32 },
    Taper { a: V2, b: V2, ra: f32, rb: f32 },
    Poly(Vec<V2>),
    Union(Vec<F>),
    Smooth(Vec<F>, f32),
    Sub(Box<F>, Box<F>),
    Inter(Box<F>, Box<F>),
    Shift(Box<F>, V2),
    Scale(Box<F>, f32),
    Map(std::sync::Arc<dyn Fn(V2) -> V2 + Send + Sync>, Box<F>),
}

impl F {
    pub fn circle(c: V2, r: f32) -> F {
        F::Circle { c, r }
    }
    pub fn ellipse(c: V2, rx: f32, ry: f32, rot_rad: f32) -> F {
        F::Ellipse { c, rx, ry, cos: rot_rad.cos(), sin: rot_rad.sin() }
    }
    pub fn capsule(a: V2, b: V2, r: f32) -> F {
        F::Capsule { a, b, r }
    }
    pub fn taper(a: V2, b: V2, ra: f32, rb: f32) -> F {
        F::Taper { a, b, ra, rb }
    }
    pub fn poly(pts: Vec<V2>) -> F {
        F::Poly(pts)
    }
    pub fn rect(x0: f32, y0: f32, x1: f32, y1: f32) -> F {
        F::Poly(vec![V2::new(x0, y0), V2::new(x1, y0), V2::new(x1, y1), V2::new(x0, y1)])
    }
    pub fn union(v: Vec<F>) -> F {
        if v.len() == 1 { v.into_iter().next().unwrap() } else { F::Union(v) }
    }
    pub fn smooth(k: f32, v: Vec<F>) -> F {
        if v.len() == 1 { v.into_iter().next().unwrap() } else { F::Smooth(v, k) }
    }
    pub fn sub(a: F, b: F) -> F {
        F::Sub(Box::new(a), Box::new(b))
    }
    pub fn inter(a: F, b: F) -> F {
        F::Inter(Box::new(a), Box::new(b))
    }
    pub fn shift(f: F, o: V2) -> F {
        F::Shift(Box::new(f), o)
    }
    pub fn scale(f: F, s: f32) -> F {
        F::Scale(Box::new(f), s)
    }
    /// Pullback by a point map: the new field evaluates the old one at g(p).
    pub fn new_map(f: F, g: impl Fn(V2) -> V2 + Send + Sync + 'static) -> F {
        F::Map(std::sync::Arc::new(g), Box::new(f))
    }

    /// Signed field: negative inside.
    pub fn eval(&self, p: V2) -> f32 {
        match self {
            F::Circle { c, r } => p.sub(*c).len() - *r,
            F::Ellipse { c, rx, ry, cos, sin } => {
                let dx = p.x - c.x;
                let dy = p.y - c.y;
                let lx = dx * cos + dy * sin;
                let ly = -dx * sin + dy * cos;
                let q = ((lx / rx).powi(2) + (ly / ry).powi(2)).sqrt();
                (q - 1.0) * rx.min(*ry)
            }
            F::Capsule { a, b, r } => {
                let ba = b.sub(*a);
                let h = (p.sub(*a).dot(ba) / ba.dot(ba).max(1e-9)).clamp(0.0, 1.0);
                p.sub(a.add(ba.mul(h))).len() - *r
            }
            F::Taper { a, b, ra, rb } => {
                let ba = b.sub(*a);
                let l2 = ba.dot(ba).max(1e-9);
                let h = (p.sub(*a).dot(ba) / l2).clamp(0.0, 1.0);
                let r = ra + (rb - ra) * h;
                p.sub(a.add(ba.mul(h))).len() - r
            }
            F::Poly(pts) => sd_poly(p, pts),
            F::Union(v) => {
                let mut d = f32::MAX;
                for f in v {
                    d = d.min(f.eval(p));
                }
                d
            }
            F::Smooth(v, k) => {
                let mut d = f32::MAX;
                for f in v {
                    d = smin(d, f.eval(p), *k);
                }
                d
            }
            F::Sub(a, b) => a.eval(p).max(-b.eval(p)),
            F::Inter(a, b) => a.eval(p).max(b.eval(p)),
            F::Shift(f, o) => f.eval(p.sub(*o)),
            F::Scale(f, s) => f.eval(p.mul(1.0 / s)) * s,
            F::Map(g, f) => f.eval(g(p)),
        }
    }

    pub fn grad(&self, p: V2) -> V2 {
        let e = 1.0f32;
        let gx = self.eval(V2::new(p.x + e, p.y)) - self.eval(V2::new(p.x - e, p.y));
        let gy = self.eval(V2::new(p.x, p.y + e)) - self.eval(V2::new(p.x, p.y - e));
        V2::new(gx, gy).mul(0.5 / e)
    }

    pub fn normal(&self, p: V2) -> V2 {
        let g = self.grad(p);
        let l = g.len();
        if l > 1e-7 { g.mul(1.0 / l) } else { V2::new(0.0, -1.0) }
    }

    pub fn inside(&self, p: V2) -> bool {
        self.eval(p) < 0.0
    }

    /// Level-set curvature: divergence of the unit normal field.
    /// Positive = convex (surface bends toward viewer), negative = concave.
    pub fn curvature(&self, p: V2) -> f32 {
        let e = 1.0f32;
        let nx_p = self.normal(V2::new(p.x + e, p.y)).x;
        let nx_m = self.normal(V2::new(p.x - e, p.y)).x;
        let ny_p = self.normal(V2::new(p.x, p.y + e)).y;
        let ny_m = self.normal(V2::new(p.x, p.y - e)).y;
        (nx_p - nx_m + ny_p - ny_m) / (2.0 * e)
    }
}

fn sd_poly(p: V2, pts: &[V2]) -> f32 {
    let n = pts.len();
    if n < 3 {
        return 1e9;
    }
    let mut d = f32::MAX;
    let mut inside = false;
    let mut j = n - 1;
    for i in 0..n {
        let a = pts[i];
        let b = pts[j];
        let e = b.sub(a);
        let w = p.sub(a);
        let t = (w.dot(e) / e.dot(e).max(1e-9)).clamp(0.0, 1.0);
        let proj = a.add(e.mul(t));
        d = d.min(p.sub(proj).len());
        if (a.y > p.y) != (b.y > p.y) {
            let x = a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x);
            if p.x < x {
                inside = !inside;
            }
        }
        j = i;
    }
    if inside { -d } else { d }
}

fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = (0.5 + 0.5 * (b - a) / k).clamp(0.0, 1.0);
    b * (1.0 - h) + a * h - k * h * (1.0 - h)
}

// ── Curves (Catmull-Rom) ────────────────────────────────────────────────────

pub fn cr_points(ctrl: &[V2], per: usize, closed: bool) -> Vec<V2> {
    let n = ctrl.len();
    let mut out = Vec::new();
    if n < 2 {
        return out;
    }
    let segs = if closed { n } else { n - 1 };
    for i in 0..segs {
        let p0 = if closed { ctrl[(i + n - 1) % n] } else { ctrl[i.saturating_sub(1)] };
        let p1 = ctrl[i % n];
        let p2 = ctrl[(i + 1) % n];
        let p3 = if closed { ctrl[(i + 2) % n] } else { ctrl[(i + 2).min(n - 1)] };
        for k in 0..per {
            let t = k as f32 / per as f32;
            let t2 = t * t;
            let t3 = t2 * t;
            let x = 0.5 * ((2.0 * p1.x) + (-p0.x + p2.x) * t
                + (2.0 * p0.x - 5.0 * p1.x + 4.0 * p2.x - p3.x) * t2
                + (-p0.x + 3.0 * p1.x - 3.0 * p2.x + p3.x) * t3);
            let y = 0.5 * ((2.0 * p1.y) + (-p0.y + p2.y) * t
                + (2.0 * p0.y - 5.0 * p1.y + 4.0 * p2.y - p3.y) * t2
                + (-p0.y + 3.0 * p1.y - 3.0 * p2.y + p3.y) * t3);
            out.push(V2::new(x, y));
        }
    }
    if !closed {
        out.push(ctrl[n - 1]);
    }
    out
}

/// Catmull-Rom through (x, y, radius) triples.
pub fn cr3(ctrl: &[(f32, f32, f32)], per: usize) -> Vec<(f32, f32, f32)> {
    let n = ctrl.len();
    let mut out = Vec::new();
    if n < 2 {
        return out;
    }
    for i in 0..n - 1 {
        let p0 = ctrl[i.saturating_sub(1)];
        let p1 = ctrl[i];
        let p2 = ctrl[i + 1];
        let p3 = ctrl[(i + 2).min(n - 1)];
        for k in 0..per {
            let t = k as f32 / per as f32;
            let t2 = t * t;
            let t3 = t2 * t;
            let cr = |a: f32, b: f32, c: f32, d: f32| {
                0.5 * ((2.0 * b) + (-a + c) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2
                    + (-a + 3.0 * b - 3.0 * c + d) * t3)
            };
            out.push((
                cr(p0.0, p1.0, p2.0, p3.0),
                cr(p0.1, p1.1, p2.1, p3.1),
                cr(p0.2, p1.2, p2.2, p3.2),
            ));
        }
    }
    out.push(ctrl[n - 1]);
    out
}

/// Variable-width ribbon field: smooth union of tapered capsules along a
/// Catmull-Rom curve through (x, y, radius) triples.
pub fn ribbon(ctrl: &[(f32, f32, f32)], per: usize, k: f32) -> F {
    let pts = cr3(ctrl, per);
    let mut caps = Vec::new();
    for w in pts.windows(2) {
        caps.push(F::taper(
            V2::new(w[0].0, w[0].1),
            V2::new(w[1].0, w[1].1),
            w[0].2,
            w[1].2,
        ));
    }
    if caps.len() == 1 {
        caps.pop().unwrap()
    } else {
        F::smooth(k, caps)
    }
}

/// Closed smooth outline from control points.
pub fn blob(ctrl: &[V2], per: usize) -> F {
    F::Poly(cr_points(ctrl, per, true))
}

// ── Marching squares: the fill operator ─────────────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct EdgeId(i32, i32, u8);

fn edge_point(id: EdgeId, vals: &[f32], gw: usize, x0: f32, y0: f32, step: f32) -> V2 {
    let (i, j, o) = (id.0 as usize, id.1 as usize, id.2);
    let (ia, ja, ib, jb) = if o == 0 { (i, j, i + 1, j) } else { (i, j, i, j + 1) };
    let va = vals[ja * gw + ia];
    let vb = vals[jb * gw + ib];
    let t = if (va - vb).abs() > 1e-9 { (va / (va - vb)).clamp(0.0, 1.0) } else { 0.5 };
    let pa = V2::new(x0 + ia as f32 * step, y0 + ja as f32 * step);
    let pb = V2::new(x0 + ib as f32 * step, y0 + jb as f32 * step);
    pa.add(pb.sub(pa).mul(t))
}

/// Extract all zero-level iso-contours of field `f` inside a bounding box.
pub fn contours(f: &F, b: (f32, f32, f32, f32), step: f32) -> Vec<Vec<V2>> {
    let (x0, y0, x1, y1) = b;
    if x1 <= x0 || y1 <= y0 || step <= 0.0 {
        return Vec::new();
    }
    let nx = ((x1 - x0) / step).ceil() as usize;
    let ny = ((y1 - y0) / step).ceil() as usize;
    if nx == 0 || ny == 0 || nx > 4000 || ny > 4000 {
        return Vec::new();
    }
    let gw = nx + 1;
    let mut vals = vec![0.0f32; (nx + 1) * (ny + 1)];
    // Sample the field on the grid. Rows are independent, so large grids are
    // split across threads; the result is bit-identical to the sequential loop.
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1).min(8);
    if threads <= 1 || (nx + 1) * (ny + 1) < 16_000 {
        for j in 0..=ny {
            let y = y0 + j as f32 * step;
            for i in 0..=nx {
                let x = x0 + i as f32 * step;
                vals[j * gw + i] = f.eval(V2::new(x, y));
            }
        }
    } else {
        let rows = ny + 1;
        let per = (rows + threads - 1) / threads;
        std::thread::scope(|scope| {
            for (ci, chunk) in vals.chunks_mut(per * gw).enumerate() {
                let j0 = ci * per;
                scope.spawn(move || {
                    for (r, row) in chunk.chunks_mut(gw).enumerate() {
                        let y = y0 + (j0 + r) as f32 * step;
                        for (i, cell) in row.iter_mut().enumerate() {
                            let x = x0 + i as f32 * step;
                            *cell = f.eval(V2::new(x, y));
                        }
                    }
                });
            }
        });
    }
    let mut adj: BTreeMap<EdgeId, Vec<EdgeId>> = BTreeMap::new();
    let mut pos: BTreeMap<EdgeId, V2> = BTreeMap::new();
    for j in 0..ny {
        for i in 0..nx {
            let a = vals[j * gw + i] < 0.0;
            let b_ = vals[j * gw + i + 1] < 0.0;
            let c = vals[(j + 1) * gw + i + 1] < 0.0;
            let d = vals[(j + 1) * gw + i] < 0.0;
            let idx = (a as u8) | ((b_ as u8) << 1) | ((c as u8) << 2) | ((d as u8) << 3);
            if idx == 0 || idx == 15 {
                continue;
            }
            let (ii, jj) = (i as i32, j as i32);
            let top = EdgeId(ii, jj, 0);
            let bottom = EdgeId(ii, jj + 1, 0);
            let left = EdgeId(ii, jj, 1);
            let right = EdgeId(ii + 1, jj, 1);
            let mut pairs: [Option<(EdgeId, EdgeId)>; 2] = [None, None];
            match idx {
                1 => pairs[0] = Some((left, top)),
                2 => pairs[0] = Some((top, right)),
                3 => pairs[0] = Some((left, right)),
                4 => pairs[0] = Some((right, bottom)),
                5 => { pairs[0] = Some((left, top)); pairs[1] = Some((right, bottom)); }
                6 => pairs[0] = Some((top, bottom)),
                7 => pairs[0] = Some((left, bottom)),
                8 => pairs[0] = Some((bottom, left)),
                9 => pairs[0] = Some((top, bottom)),
                10 => { pairs[0] = Some((top, right)); pairs[1] = Some((bottom, left)); }
                11 => pairs[0] = Some((bottom, right)),
                12 => pairs[0] = Some((right, left)),
                13 => pairs[0] = Some((top, right)),
                14 => pairs[0] = Some((top, left)),
                _ => {}
            }
            for (e1, e2) in pairs.into_iter().flatten() {
                adj.entry(e1).or_default().push(e2);
                adj.entry(e2).or_default().push(e1);
                for e in [e1, e2] {
                    pos.entry(e).or_insert_with(|| edge_point(e, &vals, gw, x0, y0, step));
                }
            }
        }
    }
    let mut loops: Vec<Vec<V2>> = Vec::new();
    let mut visited: BTreeMap<EdgeId, bool> = BTreeMap::new();
    let starts: Vec<EdgeId> = adj.keys().cloned().collect();
    for s in starts {
        if *visited.get(&s).unwrap_or(&false) {
            continue;
        }
        let mut chain: Vec<V2> = Vec::new();
        let mut prev: Option<EdgeId> = None;
        let mut cur = s;
        let mut guard = 0usize;
        loop {
            visited.insert(cur, true);
            if let Some(p) = pos.get(&cur) {
                chain.push(*p);
            }
            let nbrs = match adj.get(&cur) {
                Some(v) => v,
                None => break,
            };
            let next = nbrs
                .iter()
                .find(|&&n| Some(n) != prev && !*visited.get(&n).unwrap_or(&false))
                .or_else(|| nbrs.iter().find(|&&n| Some(n) != prev))
                .cloned();
            match next {
                Some(n) => {
                    prev = Some(cur);
                    cur = n;
                }
                None => break,
            }
            if cur == s {
                break;
            }
            guard += 1;
            if guard > 4_000_000 {
                break;
            }
        }
        if chain.len() >= 3 {
            loops.push(chain);
        }
    }
    loops
}

/// Remove near-duplicate consecutive points.
pub fn dedupe(pts: &[V2], min_dist: f32) -> Vec<V2> {
    let mut out: Vec<V2> = Vec::with_capacity(pts.len());
    for &p in pts {
        if let Some(&q) = out.last() {
            if p.sub(q).len() < min_dist {
                continue;
            }
        }
        out.push(p);
    }
    out
}

// ── Palette & deterministic hash helpers ────────────────────────────────────

pub fn alpha(c: Color, a: f32) -> Color {
    [c[0], c[1], c[2], a]
}

pub fn ihash(i: u32, salt: u32) -> f32 {
    let mut x = i
        .wrapping_mul(374_761_393)
        .wrapping_add(salt.wrapping_mul(668_265_263))
        .wrapping_add(0x9E37_79B9);
    x = (x ^ (x >> 13)).wrapping_mul(1_274_126_177);
    x ^= x >> 16;
    (x & 0x00FF_FFFF) as f32 / 16_777_216.0
}

// ── Ink operators (distinction -> Mark) ─────────────────────────────────────

/// Fill every region where the field is negative.
pub fn fill_field(
    f: &F, b: (f32, f32, f32, f32), step: f32, color: Color, role: Role, tau: f32,
) -> Vec<Mark> {
    contours(f, b, step)
        .into_iter()
        .filter(|l| l.len() >= 3)
        .map(|l| Mark::fill(Path::polygon(&l), color).with_role(role).with_tau(tau))
        .collect()
}

/// Open tapered ink stroke through points (Catmull-Rom spline for >= 3).
pub fn stroke(
    pts: &[V2], width: f32, color: Color, taper_in: f32, taper_out: f32, role: Role, tau: f32,
) -> Option<Mark> {
    let pts = dedupe(pts, 0.35);
    if pts.len() < 2 {
        return None;
    }
    let path = if pts.len() == 2 {
        let mut path = Path::new();
        path.push(Segment::Line { from: pts[0], to: pts[1] });
        path
    } else {
        Path::open_spline(&pts)
    };
    Some(
        Mark::brush(path, Brush::round(width).with_taper(taper_in, taper_out), color)
            .with_role(role)
            .with_tau(tau),
    )
}

/// Closed smooth contour stroke.
pub fn stroke_closed(pts: &[V2], width: f32, color: Color, role: Role, tau: f32) -> Option<Mark> {
    let pts = dedupe(pts, 0.5);
    if pts.len() < 3 {
        return None;
    }
    Some(
        Mark::brush(Path::closed_spline(&pts), Brush::round(width).with_taper(0.0, 0.0), color)
            .with_role(role)
            .with_tau(tau),
    )
}

/// Chaikin corner-cutting for a closed polyline (keeps smooth contour shape).
fn chaikin_closed(pts: &[V2], iters: usize) -> Vec<V2> {
    let mut cur = pts.to_vec();
    for _ in 0..iters {
        let n = cur.len();
        if n < 3 {
            break;
        }
        let mut out = Vec::with_capacity(n * 2);
        for i in 0..n {
            let a = cur[i];
            let b = cur[(i + 1) % n];
            out.push(a.lerp(b, 0.25));
            out.push(a.lerp(b, 0.75));
        }
        cur = out;
    }
    cur
}

/// Resample a closed polyline at roughly uniform arc-length spacing.
fn resample_closed(pts: &[V2], spacing: f32) -> Vec<V2> {
    let n = pts.len();
    if n < 3 {
        return pts.to_vec();
    }
    let mut cum = Vec::with_capacity(n + 1);
    cum.push(0.0f32);
    for i in 0..n {
        cum.push(cum[i] + pts[i].sub(pts[(i + 1) % n]).len());
    }
    let total = *cum.last().unwrap_or(&0.0);
    if total < spacing * 4.0 {
        return pts.to_vec();
    }
    let count = ((total / spacing).round() as usize).max(8);
    let step = total / count as f32;
    let mut out = Vec::with_capacity(count);
    let mut seg = 0usize;
    for k in 0..count {
        let target = k as f32 * step;
        while seg < n && cum[seg + 1] < target {
            seg += 1;
        }
        let a = pts[seg % n];
        let b = pts[(seg + 1) % n];
        let seg_len = (cum[seg + 1] - cum[seg]).max(1e-6);
        let t = ((target - cum[seg]) / seg_len).clamp(0.0, 1.0);
        out.push(a.lerp(b, t));
    }
    out
}

/// Ink a field's zero-contours as clean, closed, curvature-weighted brush
/// strokes. The silhouette is derived from the form, then drawn the way a
/// hand draws it: smoothed, uniformly resampled, with line weight responding
/// to how sharply the contour turns (thicker on bends, lighter on straights).
pub fn contour_ink(
    f: &F,
    b: (f32, f32, f32, f32),
    step: f32,
    color: Color,
    base_width: f32,
    role: Role,
    tau0: f32,
) -> Vec<Mark> {
    let mut out = Vec::new();
    let loops = contours(f, b, step);
    for (li, raw) in loops.into_iter().enumerate() {
        if raw.len() < 8 {
            continue;
        }
        let smooth = chaikin_closed(&raw, 3);
        let pts = resample_closed(&smooth, (step * 2.4).max(5.0));
        let n = pts.len();
        if n < 8 {
            continue;
        }
        // Turning angle per sample -> line weight.
        let mut bends = Vec::with_capacity(n);
        let mut maxb = 0.0f32;
        for i in 0..n {
            let prev = pts[(i + n - 1) % n];
            let cur = pts[i];
            let next = pts[(i + 1) % n];
            let v1 = cur.sub(prev).norm();
            let v2 = next.sub(cur).norm();
            let c = v1.dot(v2).clamp(-1.0, 1.0);
            let ang = c.acos();
            bends.push(ang);
            maxb = maxb.max(ang);
        }
        let mean = bends.iter().sum::<f32>() / n as f32;
        let mut knots = Vec::with_capacity(n + 1);
        for (i, ang) in bends.iter().enumerate() {
            let k = ((ang - mean) / maxb.max(mean + 1e-4)).clamp(-0.6, 1.0);
            let w = base_width * (1.0 + 0.42 * k).max(base_width * 0.55);
            knots.push((i as f32 / n as f32, w));
        }
        knots.push((1.0, knots[0].1));
        let path = Path::closed_spline(&pts);
        let m = Mark::contour(path, base_width, color)
            .with_width(WidthProfile { knots, default: base_width })
            .with_role(role)
            .with_tau(tau0 + li as f32 * 0.004);
        out.push(m);
    }
    out
}

/// Hand-drawn hatch: parallel strokes clipped to the inside of a field.
/// Lines get deterministic start offsets and pressure variation so the hatch
/// has a drawn rhythm instead of a machine grid.
pub fn hatch_ink(
    f: &F,
    b: (f32, f32, f32, f32),
    angle_deg: f32,
    spacing: f32,
    width: f32,
    color: Color,
    role: Role,
    tau0: f32,
) -> Vec<Mark> {
    let (x0, y0, x1, y1) = b;
    let cx = (x0 + x1) * 0.5;
    let cy = (y0 + y1) * 0.5;
    let diag = ((x1 - x0).powi(2) + (y1 - y0).powi(2)).sqrt();
    let a = angle_deg.to_radians();
    let dir = V2::new(a.cos(), a.sin());
    let nrm = dir.perp();
    let spacing = spacing.max(1.5);
    let n_lines = (diag / spacing).ceil() as i32 + 1;
    let sample_step = 3.0f32;
    let steps = (diag / 2.0 / sample_step).ceil() as i32 + 2;
    let mut out = Vec::new();
    for k in -n_lines..=n_lines {
        let base = V2::new(cx, cy).add(nrm.mul(k as f32 * spacing));
        let mut run_start: Option<f32> = None;
        let mut last_t = 0.0f32;
        let mut emit = |t0: f32, t1: f32, idx: i32, out: &mut Vec<Mark>| {
            let len = t1 - t0;
            if len < spacing * 0.9 {
                return;
            }
            let h1 = ihash(idx as u32, 0x51u32);
            let h2 = ihash(idx as u32, 0x77u32);
            // Leave breathing room at both ends and drift the start slightly.
            let pad = spacing * (0.25 + 0.55 * h1);
            let s = t0 + pad;
            let e = t1 - spacing * (0.20 + 0.55 * h2);
            if e - s < spacing * 0.5 {
                return;
            }
            let p0 = base.add(dir.mul(s));
            let p1 = base.add(dir.mul(e));
            let w = width * (0.82 + 0.32 * h1);
            if let Some(m) = stroke(&[p0, p1], w, color, 0.22, 0.34, role, tau0 + 0.0015 * idx as f32) {
                out.push(m);
            }
        };
        let mut idx = (k + n_lines) * 977;
        for j in -steps..=steps {
            let t = j as f32 * sample_step;
            let p = base.add(dir.mul(t));
            let inside = x1 > 0.0
                && y1 > 0.0
                && f.eval(p) < 0.0
                && p.x >= x0
                && p.x <= x1
                && p.y >= y0
                && p.y <= y1;
            match (run_start, inside) {
                (None, true) => run_start = Some(t),
                (Some(s), false) => {
                    emit(s, last_t, idx, &mut out);
                    idx += 1;
                    run_start = None;
                }
                _ => {}
            }
            last_t = t;
        }
        if let Some(s) = run_start {
            emit(s, last_t, idx, &mut out);
        }
    }
    out
}

/// Ben-Day halftone inside a field: a rotated (optionally staggered) dot grid
/// whose dots grow toward the interior when `fade > 0`, giving soft comic
/// shadow transitions with hard finite marks. `fade == 0` yields a uniform
/// screen.
pub fn halftone_ink(
    f: &F,
    b: (f32, f32, f32, f32),
    spacing: f32,
    angle_deg: f32,
    r_max: f32,
    fade: f32,
    color: Color,
    role: Role,
    tau0: f32,
) -> Vec<Mark> {
    let (x0, y0, x1, y1) = b;
    let spacing = spacing.max(2.0);
    let cx = (x0 + x1) * 0.5;
    let cy = (y0 + y1) * 0.5;
    let diag = ((x1 - x0).powi(2) + (y1 - y0).powi(2)).sqrt();
    let a = angle_deg.to_radians();
    let dir = V2::new(a.cos(), a.sin());
    let nrm = dir.perp();
    let n = (diag / spacing).ceil() as i32 + 1;
    let mut out = Vec::new();
    let mut idx = 0u32;
    for j in -n..=n {
        let stagger = if (j & 1) != 0 { spacing * 0.5 } else { 0.0 };
        for i in -n..=n {
            let p = V2::new(cx, cy)
                .add(dir.mul(i as f32 * spacing + stagger))
                .add(nrm.mul(j as f32 * spacing));
            if p.x < x0 || p.x > x1 || p.y < y0 || p.y > y1 {
                continue;
            }
            let d = f.eval(p);
            if d >= 0.0 {
                continue;
            }
            let mut r = r_max;
            if fade > 1e-4 {
                let t = ((-d) / fade).clamp(0.0, 1.0);
                r = r_max * (0.16 + 0.84 * t.powf(0.55));
            }
            if r < 0.4 {
                continue;
            }
            // Deterministic touch: a tiny radius wobble breaks the machine grid.
            let wob = 0.92 + 0.16 * ihash(idx, 0x2fu32);
            out.push(disc(p, r * wob, color, role, tau0 + 0.00004 * idx as f32));
            idx += 1;
        }
    }
    out
}

/// Disc (star, light, fleck).
pub fn disc(c: V2, r: f32, color: Color, role: Role, tau: f32) -> Mark {
    let n = ((r * 2.2) as usize).clamp(10, 48);
    let mut pts = Vec::with_capacity(n);
    for i in 0..n {
        let a = i as f32 / n as f32 * std::f32::consts::TAU;
        pts.push(V2::new(c.x + r * a.cos(), c.y + r * a.sin()));
    }
    Mark::fill(Path::polygon(&pts), color).with_role(role).with_tau(tau)
}

/// Four-point star glint.
pub fn glint(c: V2, r: f32, rot: f32, color: Color, tau: f32) -> Vec<Mark> {
    let mut out = Vec::new();
    for (len, ang) in [(r, rot), (r * 0.62, rot + std::f32::consts::FRAC_PI_2)] {
        let dx = len * ang.cos();
        let dy = len * ang.sin();
        let pts = [V2::new(c.x - dx, c.y - dy), V2::new(c.x, c.y), V2::new(c.x + dx, c.y + dy)];
        if let Some(m) = stroke(&pts, r * 0.16, color, 0.5, 0.5, Role::Accent, tau) {
            out.push(m);
        }
    }
    out.push(disc(c, r * 0.16, [1.0, 1.0, 1.0, 1.0], Role::Accent, tau));
    out
}

/// Rim-light extraction: follow zero-contours of `f` where the outward normal
/// faces the light direction, laying quantized highlight strokes just inside
/// the silhouette. `levels` is ordered bright -> dim: (min dot, color, width).
pub fn rim_strokes(
    f: &F,
    b: (f32, f32, f32, f32),
    step: f32,
    light: V2,
    levels: &[(f32, Color, f32)],
    inset: f32,
    tau0: f32,
    tau_span: f32,
) -> Vec<Mark> {
    if levels.is_empty() {
        return Vec::new();
    }
    let lowest = levels.last().unwrap().0;
    let l = light.len();
    let light = if l > 1e-6 { light.mul(1.0 / l) } else { V2::new(0.0, -1.0) };
    struct Run {
        pts: Vec<V2>,
        peak: f32,
        loop_i: usize,
        order: usize,
    }
    let loops = contours(f, b, step);
    let nloops = loops.len().max(1);
    let mut runs: Vec<Run> = Vec::new();
    for (li, lp) in loops.iter().enumerate() {
        let n = lp.len();
        let inten: Vec<f32> = lp.iter().map(|&p| f.normal(p).dot(light)).collect();
        let mut i = 0usize;
        let mut order = 0usize;
        while i < n {
            if inten[i] > lowest {
                let start = i;
                let mut peak = -2.0f32;
                while i < n && inten[i] > lowest {
                    peak = peak.max(inten[i]);
                    i += 1;
                }
                if i - start >= 2 {
                    let mut pts: Vec<V2> = Vec::with_capacity(i - start);
                    for k in start..i {
                        let p = lp[k];
                        let nrm = f.normal(p);
                        pts.push(p.sub(nrm.mul(inset)));
                    }
                    runs.push(Run { pts, peak, loop_i: li, order });
                    order += 1;
                }
            } else {
                i += 1;
            }
        }
    }
    let total = runs.len().max(1) as f32;
    let mut out = Vec::new();
    for (ri, run) in runs.iter().enumerate() {
        if let Some((_, color, width)) = levels.iter().find(|(th, _, _)| run.peak >= *th) {
            let pts = dedupe(&run.pts, 1.2);
            let frac = (run.loop_i as f32 + run.order as f32 * 0.05) / nloops as f32;
            let tau = tau0 + tau_span * (0.7 * (ri as f32 / total) + 0.3 * frac);
            if let Some(m) = stroke(&pts, *width, *color, 0.14, 0.22, Role::Contour, tau) {
                out.push(m);
            }
        }
    }
    out
}

/// Ben-Day halftone of a shaded sphere: 3D normal from the disc, Lambert
/// shading, quantized into dot area on a square screen.
#[allow(clippy::too_many_arguments)]
pub fn halftone_sphere(
    cx: f32, cy: f32, r: f32, lx: f32, ly: f32, lz: f32,
    bias: f32, gain: f32, spacing: f32, maxr: f32, color: Color, tau0: f32, tau_span: f32,
) -> Vec<Mark> {
    let ll = (lx * lx + ly * ly + lz * lz).sqrt().max(1e-6);
    let (lx, ly, lz) = (lx / ll, ly / ll, lz / ll);
    let mut out = Vec::new();
    let n = (2.0 * r / spacing).ceil() as i32 + 1;
    let off = (cx - r + spacing * 0.5, cy - r + spacing * 0.5);
    for row in 0..n {
        for col in 0..n {
            let px = off.0 + col as f32 * spacing;
            let py = off.1 + row as f32 * spacing;
            let dx = px - cx;
            let dy = py - cy;
            let d = (dx * dx + dy * dy).sqrt();
            if d >= r - 3.0 || d <= 1.0 {
                continue;
            }
            let nx = dx / r;
            let ny = dy / r;
            let nz = (1.0 - nx * nx - ny * ny).max(0.0).sqrt();
            let lambert = nx * lx + ny * ly + nz * lz;
            let shade = ((bias - lambert) / gain).clamp(0.0, 1.0);
            if shade > 0.035 {
                let dr = maxr * shade.sqrt();
                if dr > 0.55 {
                    let tau = tau0 + tau_span * shade + 0.02 * ihash(col as u32 * 7919 + row as u32 * 104729, 77);
                    out.push(disc(V2::new(px, py), dr, color, Role::Flat, tau));
                }
            }
        }
    }
    out
}

/// Radial hatch: `n` rays from (cx, cy) across angles [a0, a1], clipped to the
/// inside of field `f`; each ray runs from start_frac..end_frac of the exit
/// distance. A generic fan-hatch derived from the field boundary.
#[allow(clippy::too_many_arguments)]
pub fn radial_hatch(
    f: &F, cx: f32, cy: f32, a0: f32, a1: f32, n: usize,
    start_frac: f32, end_frac: f32, width: f32, color: Color,
    tin: f32, tout: f32, tau0: f32, tau1: f32, role: Role,
) -> Vec<Mark> {
    let mut out = Vec::new();
    if n == 0 {
        return out;
    }
    for k in 0..n {
        let u = if n <= 1 { 0.0 } else { k as f32 / (n - 1) as f32 };
        let ang = a0 + (a1 - a0) * u;
        let dir = V2::new(ang.cos(), ang.sin());
        let mut t = 0.0f32;
        let mut last_inside = 0.0f32;
        let mut seen_inside = false;
        while t < 4000.0 {
            let p = V2::new(cx + dir.x * t, cy + dir.y * t);
            if f.eval(p) < 0.0 {
                last_inside = t;
                seen_inside = true;
            } else if seen_inside {
                break;
            }
            t += 2.0;
        }
        if last_inside <= 1.0 {
            continue;
        }
        let t0 = last_inside * start_frac.max(0.0);
        let t1 = last_inside * end_frac.min(1.0);
        if t1 - t0 < 1.5 {
            continue;
        }
        let a = V2::new(cx + dir.x * t0, cy + dir.y * t0);
        let b = V2::new(cx + dir.x * t1, cy + dir.y * t1);
        let tau = tau0 + (tau1 - tau0) * u;
        if let Some(m) = stroke(&[a, b], width, color, tin, tout, role, tau) {
            out.push(m);
        }
    }
    out
}

// ── Backdrop (continuous sky/atmosphere field) ──────────────────────────────

/// A continuous color field behind the ink: vertical gradient stops plus
/// additive radial halos. Painted per pixel, still part of the Ink program.
#[derive(Clone, Default, Debug, serde::Serialize, serde::Deserialize)]
pub struct Backdrop {
    pub vstops: Vec<(f32, [f32; 3])>,
    pub halos: Vec<(f32, f32, f32, [f32; 3], f32)>,
}

impl Backdrop {
    pub fn rgb(&self, p: V2, w: f32, h: f32, glow: f32) -> [f32; 3] {
        let t = (p.y / h).clamp(0.0, 1.0);
        let mut c = [0.0f32; 3];
        if !self.vstops.is_empty() {
            c = self.vstops[0].1;
            if t >= self.vstops.last().unwrap().0 {
                c = self.vstops.last().unwrap().1;
            } else if t > self.vstops[0].0 {
                for s in self.vstops.windows(2) {
                    let (t0, c0) = s[0];
                    let (t1, c1) = s[1];
                    if t >= t0 && t <= t1 {
                        let u = if (t1 - t0).abs() > 1e-6 { (t - t0) / (t1 - t0) } else { 0.0 };
                        c = [
                            c0[0] + (c1[0] - c0[0]) * u,
                            c0[1] + (c1[1] - c0[1]) * u,
                            c0[2] + (c1[2] - c0[2]) * u,
                        ];
                        break;
                    }
                }
            }
        }
        for &(hx, hy, rad, col, gain) in &self.halos {
            let dx = p.x - hx;
            let dy = p.y - hy;
            let k = (-(dx * dx + dy * dy) / (rad * rad).max(1e-6)).exp() * gain * glow;
            c[0] += col[0] * k;
            c[1] += col[1] * k;
            c[2] += col[2] * k;
        }
        let _ = w;
        c
    }

    /// Paint the backdrop field into an image at `scale` pixels per design
    /// unit. `glow` fades halos, `exposure` fades the whole sky.
    pub fn paint(
        &self, img: &mut RgbaImage, scale: f32, w_design: f32, h_design: f32, glow: f32, exposure: f32,
    ) {
        let (w, h) = img.dimensions();
        let raw = img.as_mut();
        let mut i = 0usize;
        for py in 0..h {
            let dy = (py as f32 + 0.5) / scale;
            for px in 0..w {
                let dx = (px as f32 + 0.5) / scale;
                let c = self.rgb(V2::new(dx, dy), w_design, h_design, glow);
                raw[i] = (c[0] * exposure).clamp(0.0, 1.0).mul_add(255.0, 0.5) as u8;
                raw[i + 1] = (c[1] * exposure).clamp(0.0, 1.0).mul_add(255.0, 0.5) as u8;
                raw[i + 2] = (c[2] * exposure).clamp(0.0, 1.0).mul_add(255.0, 0.5) as u8;
                raw[i + 3] = 255;
                i += 4;
            }
        }
    }
}

/// Uniformly scale a mark (geometry, width, brush) for supersampled or
/// preview rendering.
pub fn scale_mark(m: &Mark, s: f32) -> Mark {
    let mut out = m.clone();
    out.path = m.path.transform(|p| p.mul(s));
    out.width = WidthProfile {
        knots: m.width.knots.iter().map(|&(t, w)| (t, w * s)).collect(),
        default: m.width.default * s,
    };
    if let Some(b) = &m.brush {
        out.brush = Some(Brush {
            width: b.width * s,
            taper_in: b.taper_in,
            taper_out: b.taper_out,
            pressure: b.pressure,
            nib: b.nib,
        });
    }
    if let Some(g) = &m.gesture {
        out.gesture = Some(crate::construct::pen::Gesture {
            pen: g.pen.scaled(s),
            pressure: g.pressure.clone(),
            seed: g.seed,
        });
    }
    out
}

/// Replayable partial stroke: truncate a stroke's path to `frac` of length.
pub fn partial_stroke(m: &Mark, frac: f32) -> Option<Mark> {
    let frac = frac.clamp(0.0, 1.0);
    if frac <= 0.0 {
        return None;
    }
    let pts = m.path.sample_uniform(72);
    if pts.len() < 2 {
        return None;
    }
    let mut total = 0.0f32;
    for w in pts.windows(2) {
        total += w[0].0.sub(w[1].0).len();
    }
    let target = total * frac;
    if target < 0.35 {
        return None;
    }
    let mut acc = 0.0f32;
    let mut poly: Vec<V2> = Vec::new();
    poly.push(pts[0].0);
    for w in pts.windows(2) {
        let d = w[0].0.sub(w[1].0).len();
        if acc + d <= target {
            poly.push(w[1].0);
            acc += d;
        } else {
            let t = ((target - acc) / d.max(1e-9)).clamp(0.0, 1.0);
            poly.push(w[0].0.add(w[1].0.sub(w[0].0).mul(t)));
            break;
        }
    }
    if poly.len() < 2 {
        return None;
    }
    let mut path = Path::new();
    for w in poly.windows(2) {
        path.push(Segment::Line { from: w[0], to: w[1] });
    }
    let mut out = m.clone();
    out.path = path;
    Some(out)
}

// ── Tone field + structure tensor (iso-tone stroke direction) ───────────────

/// A smooth form field derived from `F` by medial-axis inflation.
/// The tone is the true 3D normal of an inflated height field dotted with light;
/// the structure tensor's minor eigenvector follows iso-tone lines.
#[derive(Clone)]
pub struct ToneField {
    pub w: usize,
    pub h: usize,
    pub tone: Vec<f32>,
    pub dir: Vec<V2>,
}

fn box_blur(src: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    if r == 0 || w == 0 || h == 0 {
        return src.to_vec();
    }
    let win = (2 * r + 1) as f32;
    let mut tmp = vec![0.0f32; w * h];
    let mut out = vec![0.0f32; w * h];
    for y in 0..h {
        let row = y * w;
        let mut sum = 0.0f32;
        for x in 0..=r.min(w - 1) { sum += src[row + x]; }
        for x in 0..w {
            tmp[row + x] = sum / win;
            if x >= r { sum -= src[row + x - r]; }
            if x + r + 1 < w { sum += src[row + x + r + 1]; }
        }
    }
    for x in 0..w {
        let mut sum = 0.0f32;
        for y in 0..=r.min(h - 1) { sum += tmp[y * w + x]; }
        for y in 0..h {
            out[y * w + x] = sum / win;
            if y >= r { sum -= tmp[(y - r) * w + x]; }
            if y + r + 1 < h { sum += tmp[(y + r + 1) * w + x]; }
        }
    }
    out
}

fn skeleton_distance(skel: &[bool], w: usize, h: usize) -> Vec<f32> {
    let n = w * h;
    let mut dist = vec![f32::INFINITY; n];
    for i in 0..n { if skel[i] { dist[i] = 0.0; } }
    let big = 1.0e9f32;
    let diag = std::f32::consts::SQRT_2;
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let mut d = dist[i];
            if d == 0.0 { continue; }
            if x > 0 { d = d.min(dist[i - 1] + 1.0); }
            if y > 0 { d = d.min(dist[i - w] + 1.0); }
            if x > 0 && y > 0 { d = d.min(dist[i - w - 1] + diag); }
            if x + 1 < w && y > 0 { d = d.min(dist[i - w + 1] + diag); }
            dist[i] = d.min(big);
        }
    }
    for y in (0..h).rev() {
        for x in (0..w).rev() {
            let i = y * w + x;
            let mut d = dist[i];
            if d == 0.0 { continue; }
            if x + 1 < w { d = d.min(dist[i + 1] + 1.0); }
            if y + 1 < h { d = d.min(dist[i + w] + 1.0); }
            if x + 1 < w && y + 1 < h { d = d.min(dist[i + w + 1] + diag); }
            if x > 0 && y + 1 < h { d = d.min(dist[i + w - 1] + diag); }
            dist[i] = d.min(big);
        }
    }
    dist
}

impl ToneField {
    pub fn build(f: &F, w: usize, h: usize, light: V2, blur: usize) -> Self {
        let n = w * h;
        let mask = mask_of_f(f, w, h);
        let skel = thin(&mask, w, h);
        let dsk = skeleton_distance(&skel, w, h);

        let mut height = vec![0.0f32; n];
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                if !mask[i] { continue; }
                let p = V2::new(x as f32, y as f32);
                let depth = (-f.eval(p)).max(0.0);
                let r = (depth + dsk[i]).max(1.0);
                let z = (r - depth).clamp(0.0, r);
                height[i] = (r * r - z * z).max(0.0).sqrt();
            }
        }
        let height = box_blur(&height, w, h, 3);

        let l3 = (light.x * light.x + light.y * light.y + 0.25).sqrt();
        let lx = light.x / l3;
        let ly = light.y / l3;
        let lz = 0.5 / l3;
        let mut tone = vec![0.0f32; n];
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                if !mask[i] { continue; }
                let hx = if x > 0 && x + 1 < w { 0.5 * (height[i + 1] - height[i - 1]) } else { 0.0 };
                let hy = if y > 0 && y + 1 < h { 0.5 * (height[i + w] - height[i - w]) } else { 0.0 };
                let inv = 1.0 / (hx * hx + hy * hy + 1.0).sqrt();
                let nx = -hx * inv;
                let ny = -hy * inv;
                let nz = inv;
                tone[i] = (0.5 + 0.5 * (nx * lx + ny * ly + nz * lz)).clamp(0.0, 1.0);
            }
        }

        let mut jxx = vec![0.0f32; n];
        let mut jxy = vec![0.0f32; n];
        let mut jyy = vec![0.0f32; n];
        if w >= 3 && h >= 3 {
            for y in 1..h - 1 {
                for x in 1..w - 1 {
                    let i = y * w + x;
                    let tx = 0.5 * (tone[i + 1] - tone[i - 1]);
                    let ty = 0.5 * (tone[i + w] - tone[i - w]);
                    jxx[i] = tx * tx;
                    jxy[i] = tx * ty;
                    jyy[i] = ty * ty;
                }
            }
        }
        let jxx = box_blur(&jxx, w, h, blur);
        let jxy = box_blur(&jxy, w, h, blur);
        let jyy = box_blur(&jyy, w, h, blur);

        let mut dir = vec![V2::new(1.0, 0.0); n];
        for i in 0..n {
            let a = jxx[i]; let b = jxy[i]; let c = jyy[i];
            let disc = (((a - c) * 0.5) * ((a - c) * 0.5) + b * b).sqrt();
            let lmin = (a + c) * 0.5 - disc;
            let vx = b;
            let vy = lmin - a;
            let len = (vx * vx + vy * vy).sqrt();
            dir[i] = if len > 1e-6 {
                V2::new(vx / len, vy / len)
            } else if a <= c {
                V2::new(1.0, 0.0)
            } else {
                V2::new(0.0, 1.0)
            };
        }

        Self { w, h, tone, dir }
    }

    pub fn tone_at(&self, p: V2) -> f32 {
        let x = p.x.round() as i32; let y = p.y.round() as i32;
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 { return 1.0; }
        self.tone[y as usize * self.w + x as usize]
    }

    pub fn dir_at(&self, p: V2) -> V2 {
        let x = p.x.round() as i32; let y = p.y.round() as i32;
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 { return V2::new(1.0, 0.0); }
        self.dir[y as usize * self.w + x as usize]
    }
}

fn mask_of_f(f: &F, w: usize, h: usize) -> Vec<bool> {
    let mut mask = vec![false; w * h];
    for y in 0..h {
        for x in 0..w {
            if f.eval(V2::new(x as f32, y as f32)) < 0.0 {
                mask[y * w + x] = true;
            }
        }
    }
    mask
}

fn tone_dir_at(tf: &ToneField, p: V2, perpendicular: bool) -> V2 {
    let d = tf.dir_at(p);
    if perpendicular { d.perp() } else { d }
}

fn trace_streamline(
    f: &F,
    tf: &ToneField,
    seed: V2,
    perpendicular: bool,
    tone_min: f32,
    tone_max: f32,
    step: f32,
    max_steps: usize,
) -> Vec<V2> {
    let w = tf.w; let h = tf.h;
    let ok = |p: V2| -> bool {
        let x = p.x.round() as i32; let y = p.y.round() as i32;
        if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 { return false; }
        let t = tf.tone[y as usize * w + x as usize];
        t < tone_max && t >= tone_min && f.eval(p) < 0.0
    };
    let mut p = seed;
    let mut prev = tone_dir_at(tf, p, perpendicular);
    let mut back = Vec::new();
    for _ in 0..max_steps {
        let mut d = tone_dir_at(tf, p, perpendicular);
        if d.dot(prev) < 0.0 { d = d.mul(-1.0); }
        prev = d;
        let q = p.sub(d.mul(step));
        if !ok(q) { break; }
        p = q;
        back.push(p);
    }
    back.reverse();
    let mut pts = Vec::with_capacity(back.len() + max_steps + 1);
    pts.extend(back);
    pts.push(seed);
    p = seed;
    prev = tone_dir_at(tf, p, perpendicular);
    for _ in 0..max_steps {
        let mut d = tone_dir_at(tf, p, perpendicular);
        if d.dot(prev) < 0.0 { d = d.mul(-1.0); }
        prev = d;
        let q = p.add(d.mul(step));
        if !ok(q) { break; }
        p = q;
        pts.push(p);
    }
    pts
}

/// Curvature-aligned hatching clipped to a tone band and the interior of `f`.
/// Hatch direction follows iso-tone lines (structure tensor minor eigenvector).
pub fn hatch_streamlines(
    f: &F,
    tf: &ToneField,
    spacing: f32,
    width: f32,
    color: Color,
    tone_max: f32,
    tone_min: f32,
    perpendicular: bool,
) -> Vec<Mark> {
    let w = tf.w; let h = tf.h;
    let mut covered = vec![false; w * h];
    let mut marks = Vec::new();
    let step = 2.0f32;
    let max_steps = 70usize;
    let cover_r = (spacing * 0.42).max(1.0);
    let cover_r2 = cover_r * cover_r;
    let cr = cover_r.ceil() as i32;
    let mut gy = spacing * 0.5;
    while (gy as i32) < h as i32 {
        let mut gx = spacing * 0.5;
        while (gx as i32) < w as i32 {
            let xi = gx.round() as i32;
            let yi = gy.round() as i32;
            let xi = xi.clamp(0, w as i32 - 1);
            let yi = yi.clamp(0, h as i32 - 1);
            let idx = yi as usize * w + xi as usize;
            let t = tf.tone[idx];
            let seed = V2::new(gx, gy);
            if !covered[idx] && t < tone_max && t >= tone_min && f.eval(seed) < 0.0 {
                let pts = trace_streamline(
                    f, tf, seed, perpendicular, tone_min, tone_max, step, max_steps,
                );
                if pts.len() >= 4 {
                    marks.push(
                        Mark::brush(
                            Path::open_spline(&pts),
                            Brush::round(width).with_taper(0.08, 0.08),
                            color,
                        )
                        .with_role(Role::Hatch),
                    );
                    for p in &pts {
                        let px = p.x.round() as i32;
                        let py = p.y.round() as i32;
                        for dy in -cr..=cr {
                            let yy = py + dy;
                            if yy < 0 || yy >= h as i32 { continue; }
                            for dx in -cr..=cr {
                                if (dx * dx + dy * dy) as f32 > cover_r2 { continue; }
                                let xx = px + dx;
                                if xx < 0 || xx >= w as i32 { continue; }
                                covered[yy as usize * w + xx as usize] = true;
                            }
                        }
                    }
                }
            }
            gx += spacing;
        }
        gy += spacing;
    }
    marks
}
