//! Field primitives and distinction extraction.
//!
//! The primitive is a scalar field (a signed distance function), not an object.
//! The silhouette, the skeleton (medial axis), and the tone are *derived* from
//! the field by operators. Nothing here declares a joint, a bone, or a stroke.
//!
//! This is the first implementation of the finite-means layer described in
//! `docs/FINITE_MEANS.md`: field → distinction → ink.

use crate::construct::{Color, Mark, Path, Role, V2};

// ────────────────────────────────────────────────────────────────────────────
// Field: signed distance expression
// ────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug)]
pub enum Sdf {
    Circle { c: V2, r: f32 },
    Capsule { a: V2, b: V2, r: f32 },
    Union(Vec<Sdf>),
    SmoothUnion(Vec<Sdf>, f32),
    Subtract(Box<Sdf>, Box<Sdf>),
}

impl Sdf {
    pub fn eval(&self, p: V2) -> f32 {
        match self {
            Sdf::Circle { c, r } => p.sub(*c).len() - *r,
            Sdf::Capsule { a, b, r } => {
                let pa = p.sub(*a);
                let ba = b.sub(*a);
                let denom = ba.dot(ba).max(1e-6);
                let h = (pa.dot(ba) / denom).clamp(0.0, 1.0);
                pa.sub(ba.mul(h)).len() - *r
            }
            Sdf::Union(items) => {
                let mut d = f32::INFINITY;
                for s in items {
                    d = d.min(s.eval(p));
                }
                d
            }
            Sdf::SmoothUnion(items, k) => {
                let mut d = items[0].eval(p);
                for s in &items[1..] {
                    let b = s.eval(p);
                    let h = (0.5 + 0.5 * (b - d) / *k).clamp(0.0, 1.0);
                    d = b * (1.0 - h) + d * h - *k * h * (1.0 - h);
                }
                d
            }
            Sdf::Subtract(a, b) => a.eval(p).max(-b.eval(p)),
        }
    }

    /// Central-difference gradient of the field. A wider step smooths the
    /// seams where distance primitives join, so the derived normal field is
    /// continuous enough to hatch against.
    pub fn grad(&self, p: V2) -> V2 {
        let e = 9.0f32;
        let dx = self.eval(V2::new(p.x + e, p.y)) - self.eval(V2::new(p.x - e, p.y));
        let dy = self.eval(V2::new(p.x, p.y + e)) - self.eval(V2::new(p.x, p.y - e));
        V2::new(dx / (2.0 * e), dy / (2.0 * e))
    }

    /// Unit outward normal of the field.
    pub fn normal(&self, p: V2) -> V2 {
        self.grad(p).norm()
    }
}

/// A figure expressed as a *field*, not as a skeleton. The limbs are distance
/// primitives; their union is the form. Any skeleton is derived downstream.
pub fn figure(t: f32) -> Sdf {
    let tau = std::f32::consts::TAU;
    let sway = 18.0 * (t * tau).sin();
    let bob = 6.0 * (t * tau).cos();

    let neck = V2::new(350.0, 330.0);
    let hip = V2::new(350.0, 780.0 + bob);
    let shl = V2::new(250.0, 380.0);
    let shr = V2::new(450.0, 380.0);
    let elbow_l = V2::new(205.0 + sway, 565.0);
    let wrist_l = V2::new(195.0, 725.0 + bob);
    let elbow_r = V2::new(515.0 - sway, 545.0);
    let wrist_r = V2::new(560.0, 385.0);
    let head = V2::new(350.0, 225.0);

    Sdf::SmoothUnion(
        vec![
            Sdf::Circle { c: head, r: 78.0 },
            Sdf::Capsule { a: neck, b: hip, r: 64.0 },
            Sdf::Capsule { a: shl, b: elbow_l, r: 34.0 },
            Sdf::Capsule { a: elbow_l, b: wrist_l, r: 26.0 },
            Sdf::Capsule { a: shr, b: elbow_r, r: 34.0 },
            Sdf::Capsule { a: elbow_r, b: wrist_r, r: 26.0 },
        ],
        22.0,
    )
}

// ────────────────────────────────────────────────────────────────────────────
// Distinction extraction
// ────────────────────────────────────────────────────────────────────────────

/// Sample the field into a binary mask at pixel resolution.
pub fn mask_of(sdf: &Sdf, w: usize, h: usize) -> Vec<bool> {
    let mut mask = vec![false; w * h];
    for y in 0..h {
        for x in 0..w {
            if sdf.eval(V2::new(x as f32, y as f32)) < 0.0 {
                mask[y * w + x] = true;
            }
        }
    }
    mask
}

/// Moore-neighbour boundary tracing of a binary mask. Returns the outer
/// silhouette polygon (pixel centres).
pub fn trace_boundary(mask: &[bool], w: usize, h: usize) -> Vec<V2> {
    let mut start: Option<(usize, usize)> = None;
    'outer: for y in 0..h {
        for x in 0..w {
            if mask[y * w + x] {
                start = Some((x, y));
                break 'outer;
            }
        }
    }
    let (sx, sy) = match start {
        Some(s) => s,
        None => return Vec::new(),
    };

    let dirs: [(i32, i32); 8] = [
        (1, 0),
        (1, 1),
        (0, 1),
        (-1, 1),
        (-1, 0),
        (-1, -1),
        (0, -1),
        (1, -1),
    ];

    let mut contour = Vec::new();
    let mut cur = (sx as i32, sy as i32);
    let start_pt = cur;
    let mut b: i32 = 4; // backtrack points west
    let mut first = true;

    loop {
        contour.push(V2::new(cur.0 as f32 + 0.5, cur.1 as f32 + 0.5));
        let mut moved = false;
        for k in 1..=8 {
            let idx = ((b + k).rem_euclid(8)) as usize;
            let nx = cur.0 + dirs[idx].0;
            let ny = cur.1 + dirs[idx].1;
            if nx >= 0 && ny >= 0 && (nx as usize) < w && (ny as usize) < h {
                if mask[ny as usize * w + nx as usize] {
                    b = ((idx as i32 + 4) % 8) as i32;
                    cur = (nx, ny);
                    moved = true;
                    break;
                }
            }
        }
        if !moved {
            break;
        }
        if cur == start_pt && !first {
            break;
        }
        first = false;
        if contour.len() > w * h {
            break;
        }
    }

    contour
}

/// Drop points closer than `min_dist` to the previous kept point.
pub fn simplify(pts: &[V2], min_dist: f32) -> Vec<V2> {
    if pts.len() < 3 {
        return pts.to_vec();
    }
    let mut out = vec![pts[0]];
    let mut last = pts[0];
    for p in &pts[1..] {
        if p.sub(last).len() >= min_dist {
            out.push(*p);
            last = *p;
        }
    }
    out
}

/// Zhang–Suen thinning. The skeleton is the derived medial axis of the mask.
pub fn thin(mask: &[bool], w: usize, h: usize) -> Vec<bool> {
    let mut m = mask.to_vec();
    if w < 3 || h < 3 {
        return m;
    }
    loop {
        let mut changed = false;
        for step in 0..2 {
            let mut del = Vec::new();
            for y in 1..h - 1 {
                for x in 1..w - 1 {
                    if !m[y * w + x] {
                        continue;
                    }
                    let p2 = m[(y - 1) * w + x];
                    let p3 = m[(y - 1) * w + x + 1];
                    let p4 = m[y * w + x + 1];
                    let p5 = m[(y + 1) * w + x + 1];
                    let p6 = m[(y + 1) * w + x];
                    let p7 = m[(y + 1) * w + x - 1];
                    let p8 = m[y * w + x - 1];
                    let p9 = m[(y - 1) * w + x - 1];

                    let seq = [p2, p3, p4, p5, p6, p7, p8, p9, p2];
                    let mut a = 0;
                    for i in 0..8 {
                        if !seq[i] && seq[i + 1] {
                            a += 1;
                        }
                    }
                    let b = [p2, p3, p4, p5, p6, p7, p8, p9]
                        .iter()
                        .filter(|&&v| v)
                        .count();
                    let c1 = if step == 0 {
                        !(p2 && p4 && p6) && !(p4 && p6 && p8)
                    } else {
                        !(p2 && p4 && p8) && !(p2 && p6 && p8)
                    };
                    if (2..=6).contains(&b) && a == 1 && c1 {
                        del.push(y * w + x);
                    }
                }
            }
            if !del.is_empty() {
                changed = true;
            }
            for i in del {
                m[i] = false;
            }
        }
        if !changed {
            break;
        }
    }
    m
}

/// First-order tone: the field normal dotted with the light direction.
pub fn tone(sdf: &Sdf, p: V2, light: V2) -> f32 {
    let n = sdf.normal(p);
    let l = light.norm();
    (0.5 + 0.5 * n.dot(l)).clamp(0.0, 1.0)
}

/// Hatch lines at `angle`, clipped to the interior of the field *and* to a tone
/// band. This is the quantizer: continuous tone becomes a finite hatch state.
pub fn hatch_clipped(
    sdf: &Sdf,
    light: V2,
    angle: f32,
    spacing: f32,
    width: f32,
    color: Color,
    tone_max: f32,
    tone_min: f32,
    bounds: (V2, V2),
) -> Vec<Mark> {
    let (min, max) = bounds;
    let center = min.add(max).mul(0.5);
    let diag = max.sub(min).len();
    let dir = V2::new(angle.cos(), angle.sin());
    let nrm = dir.perp();

    let mut marks = Vec::new();
    let n_lines = (diag / spacing) as i32 + 1;
    let steps = (diag * 0.5) as i32 + 1;

    for k in -n_lines..=n_lines {
        let base = center.add(nrm.mul(k as f32 * spacing));
        let mut run_start: Option<V2> = None;
        let mut prev = V2::ZERO;
        for j in -steps..=steps {
            let p = base.add(dir.mul(j as f32));
            let inside = sdf.eval(p) < 0.0;
            let keep = inside && {
                let t = tone(sdf, p, light);
                t < tone_max && t > tone_min
            };
            if keep {
                if run_start.is_none() {
                    run_start = Some(p);
                }
                prev = p;
            } else if let Some(a) = run_start.take() {
                if a.sub(prev).len() > 5.0 {
                    marks.push(
                        Mark::interior(Path::line(a, prev), width, color).with_role(Role::Hatch),
                    );
                }
            }
        }
        if let Some(a) = run_start.take() {
            if a.sub(prev).len() > 5.0 {
                marks.push(Mark::interior(Path::line(a, prev), width, color).with_role(Role::Hatch));
            }
        }
    }

    marks
}
