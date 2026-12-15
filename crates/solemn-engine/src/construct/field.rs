//! Field primitives and distinction extraction.
//!
//! The primitive is a scalar field (a signed distance function), not an object.
//! The silhouette, the skeleton (medial axis), and the tone are *derived* from
//! the field by operators. Nothing here declares a joint, a bone, or a stroke.
//!
//! This is the first implementation of the finite-means layer described in
//! `docs/FINITE_MEANS.md`: field → distinction → ink.

use crate::construct::{Brush, Color, Mark, Path, Role, V2};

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

// ────────────────────────────────────────────────────────────────────────────
// Smooth form field: averaged normal + structure tensor
// ────────────────────────────────────────────────────────────────────────────

pub fn box_blur(src: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    if r == 0 || w == 0 || h == 0 {
        return src.to_vec();
    }
    let win = (2 * r + 1) as f32;
    let mut tmp = vec![0.0f32; w * h];
    let mut out = vec![0.0f32; w * h];

    for y in 0..h {
        let row = y * w;
        let mut sum = 0.0f32;
        for x in 0..=r.min(w - 1) {
            sum += src[row + x];
        }
        for x in 0..w {
            tmp[row + x] = sum / win;
            if x >= r {
                sum -= src[row + x - r];
            }
            if x + r + 1 < w {
                sum += src[row + x + r + 1];
            }
        }
    }
    for x in 0..w {
        let mut sum = 0.0f32;
        for y in 0..=r.min(h - 1) {
            sum += tmp[y * w + x];
        }
        for y in 0..h {
            out[y * w + x] = sum / win;
            if y >= r {
                sum -= tmp[(y - r) * w + x];
            }
            if y + r + 1 < h {
                sum += tmp[(y + r + 1) * w + x];
            }
        }
    }
    out
}

/// A smooth form field derived from the SDF by medial-axis inflation. The 2D
/// SDF gradient is not a surface normal: it flips across the medial axis, so
/// using it directly gives step-valued tone and fan artifacts. Instead we
/// inflate the silhouette: the local radius is depth + distance to the medial
/// axis, the height across the form is the circular arc
/// `h = sqrt(r^2 - (r - d)^2)`, and the tone is the true 3D normal of that
/// height field dotted with the light. The structure tensor of the tone then
/// gives iso-tone stroke directions that follow the form.
pub struct ToneField {
    pub w: usize,
    pub h: usize,
    pub tone: Vec<f32>,
    pub dir: Vec<V2>,
}

fn skeleton_distance(skel: &[bool], w: usize, h: usize) -> Vec<f32> {
    let n = w * h;
    let mut dist = vec![f32::INFINITY; n];
    for i in 0..n {
        if skel[i] {
            dist[i] = 0.0;
        }
    }
    let big = 1.0e9f32;
    let diag = std::f32::consts::SQRT_2;
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let mut d = dist[i];
            if d == 0.0 {
                continue;
            }
            if x > 0 {
                d = d.min(dist[i - 1] + 1.0);
            }
            if y > 0 {
                d = d.min(dist[i - w] + 1.0);
            }
            if x > 0 && y > 0 {
                d = d.min(dist[i - w - 1] + diag);
            }
            if x + 1 < w && y > 0 {
                d = d.min(dist[i - w + 1] + diag);
            }
            dist[i] = d.min(big);
        }
    }
    for y in (0..h).rev() {
        for x in (0..w).rev() {
            let i = y * w + x;
            let mut d = dist[i];
            if d == 0.0 {
                continue;
            }
            if x + 1 < w {
                d = d.min(dist[i + 1] + 1.0);
            }
            if y + 1 < h {
                d = d.min(dist[i + w] + 1.0);
            }
            if x + 1 < w && y + 1 < h {
                d = d.min(dist[i + w + 1] + diag);
            }
            if x > 0 && y + 1 < h {
                d = d.min(dist[i + w - 1] + diag);
            }
            dist[i] = d.min(big);
        }
    }
    dist
}

impl ToneField {
    pub fn build(sdf: &Sdf, w: usize, h: usize, light: V2, blur: usize) -> Self {
        let n = w * h;
        let mask = mask_of(sdf, w, h);
        let skel = thin(&mask, w, h);
        let dsk = skeleton_distance(&skel, w, h);

        // Inflate: local radius from depth + distance to the medial axis.
        let mut height = vec![0.0f32; n];
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                if !mask[i] {
                    continue;
                }
                let p = V2::new(x as f32, y as f32);
                let depth = (-sdf.eval(p)).max(0.0);
                let r = (depth + dsk[i]).max(1.0);
                let z = (r - depth).clamp(0.0, r);
                height[i] = (r * r - z * z).max(0.0).sqrt();
            }
        }
        let height = box_blur(&height, w, h, 3);

        // True 3D normal of the height field, 3D light.
        let l3 = (light.x * light.x + light.y * light.y + 0.25).sqrt();
        let lx = light.x / l3;
        let ly = light.y / l3;
        let lz = 0.5 / l3;
        let mut tone = vec![0.0f32; n];
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                if !mask[i] {
                    continue;
                }
                let hx = if x > 0 && x + 1 < w {
                    0.5 * (height[i + 1] - height[i - 1])
                } else {
                    0.0
                };
                let hy = if y > 0 && y + 1 < h {
                    0.5 * (height[i + w] - height[i - w])
                } else {
                    0.0
                };
                let inv = 1.0 / (hx * hx + hy * hy + 1.0).sqrt();
                let nx = -hx * inv;
                let ny = -hy * inv;
                let nz = inv;
                tone[i] = (0.5 + 0.5 * (nx * lx + ny * ly + nz * lz)).clamp(0.0, 1.0);
            }
        }

        // Structure tensor of the tone field: J = grad(t)^T grad(t), smoothed.
        // Its minor eigenvector follows the iso-tone lines (along the form),
        // which is the curvature-aligned stroke direction.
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
            let a = jxx[i];
            let b = jxy[i];
            let c = jyy[i];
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
        let x = p.x.round() as i32;
        let y = p.y.round() as i32;
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 {
            return 1.0;
        }
        self.tone[y as usize * self.w + x as usize]
    }

    pub fn dir_at(&self, p: V2) -> V2 {
        let x = p.x.round() as i32;
        let y = p.y.round() as i32;
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 {
            return V2::new(1.0, 0.0);
        }
        self.dir[y as usize * self.w + x as usize]
    }
}

fn tone_dir_at(tf: &ToneField, p: V2, perpendicular: bool) -> V2 {
    let d = tf.dir_at(p);
    if perpendicular {
        d.perp()
    } else {
        d
    }
}

fn trace_streamline(
    sdf: &Sdf,
    tf: &ToneField,
    seed: V2,
    perpendicular: bool,
    tone_min: f32,
    tone_max: f32,
    step: f32,
    max_steps: usize,
) -> Vec<V2> {
    let w = tf.w;
    let h = tf.h;
    let ok = |p: V2| -> bool {
        let x = p.x.round() as i32;
        let y = p.y.round() as i32;
        if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
            return false;
        }
        let t = tf.tone[y as usize * w + x as usize];
        t < tone_max && t >= tone_min && sdf.eval(p) < 0.0
    };

    let mut p = seed;
    let mut prev = tone_dir_at(tf, p, perpendicular);
    let mut back = Vec::new();
    for _ in 0..max_steps {
        let mut d = tone_dir_at(tf, p, perpendicular);
        if d.dot(prev) < 0.0 {
            d = d.mul(-1.0);
        }
        prev = d;
        let q = p.sub(d.mul(step));
        if !ok(q) {
            break;
        }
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
        if d.dot(prev) < 0.0 {
            d = d.mul(-1.0);
        }
        prev = d;
        let q = p.add(d.mul(step));
        if !ok(q) {
            break;
        }
        p = q;
        pts.push(p);
    }
    pts
}

/// Curvature-aligned hatching: seed on a regular lattice, trace streamlines of
/// the structure-tensor direction field (or its perpendicular, for a cross
/// pass) clipped to a tone band and to the interior of the field, and mark
/// coverage so adjacent strokes stay spaced apart. Continuous tone becomes a
/// finite hatch state whose strokes follow the form itself.
pub fn hatch_streamlines(
    sdf: &Sdf,
    tf: &ToneField,
    spacing: f32,
    width: f32,
    color: Color,
    tone_max: f32,
    tone_min: f32,
    perpendicular: bool,
) -> Vec<Mark> {
    let w = tf.w;
    let h = tf.h;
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
            let idx = yi as usize * w + xi as usize;
            let t = tf.tone[idx];
            let seed = V2::new(gx, gy);
            if !covered[idx] && t < tone_max && t >= tone_min && sdf.eval(seed) < 0.0 {
                let pts = trace_streamline(
                    sdf,
                    tf,
                    seed,
                    perpendicular,
                    tone_min,
                    tone_max,
                    step,
                    max_steps,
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
                            if yy < 0 || yy >= h as i32 {
                                continue;
                            }
                            for dx in -cr..=cr {
                                if (dx * dx + dy * dy) as f32 > cover_r2 {
                                    continue;
                                }
                                let xx = px + dx;
                                if xx < 0 || xx >= w as i32 {
                                    continue;
                                }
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
