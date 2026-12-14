//! Shading primitives: clipped hatching, cross-hatching, and polygon queries.
//!
//! These are the ink-shading vocabulary of comics. Instead of gradients or
//! translucent blobs, value is built from discrete line systems clipped to a
//! region, plus solid "spot black" shapes. Deterministic and resolution-free.

use crate::construct::{Color, Mark, Path, Role, V2};

/// Sample a path into a polygon (closed loop).
pub fn path_polygon(path: &Path, n: usize) -> Vec<V2> {
    path.sample_uniform(n).into_iter().map(|(p, _)| p).collect()
}

/// Even-odd point-in-polygon test.
pub fn point_in_polygon(p: V2, poly: &[V2]) -> bool {
    let n = poly.len();
    if n < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = n - 1;
    for i in 0..n {
        let pi = poly[i];
        let pj = poly[j];
        if (pi.y > p.y) != (pj.y > p.y) {
            let x = (pj.x - pi.x) * (p.y - pi.y) / (pj.y - pi.y) + pi.x;
            if p.x < x {
                inside = !inside;
            }
        }
        j = i;
    }
    inside
}

fn rotate(p: V2, s: f32, c: f32) -> V2 {
    V2::new(p.x * c - p.y * s, p.x * s + p.y * c)
}

/// Clip a polygon to the half-plane `n · p <= c` (Sutherland–Hodgman).
pub fn clip_halfplane(poly: &[V2], n: V2, c: f32) -> Vec<V2> {
    let len = poly.len();
    let mut out = Vec::with_capacity(len + 2);
    if len == 0 {
        return out;
    }
    for i in 0..len {
        let a = poly[i];
        let b = poly[(i + 1) % len];
        let da = n.dot(a) - c;
        let db = n.dot(b) - c;
        let a_in = da <= 0.0;
        let b_in = db <= 0.0;
        if a_in {
            out.push(a);
        }
        if a_in != b_in {
            let t = da / (da - db);
            out.push(a.add(b.sub(a).mul(t)));
        }
    }
    out
}

/// Shadow region of a form polygon lit from `light` (a direction pointing
/// toward the light). For a sphere with the light in the image plane the
/// terminator projects to a line through the centre perpendicular to the
/// light, so the shadow is exactly the half-plane `(p - centre) · light <= 0`.
pub fn form_shadow(poly: &[V2], center: V2, light: V2) -> Vec<V2> {
    clip_halfplane(poly, light, light.dot(center))
}

/// Parallel hatching lines clipped to `region`, drawn at `angle` radians.
/// Returns one `Mark` per contiguous run inside the region.
pub fn hatch(
    region: &Path,
    angle: f32,
    spacing: f32,
    width: f32,
    color: Color,
    role: Role,
) -> Vec<Mark> {
    let poly = path_polygon(region, 128);
    if poly.len() < 3 || spacing <= 0.5 {
        return Vec::new();
    }

    // Rotate into a frame where hatch lines are horizontal.
    let (s, c) = (-angle).sin_cos();
    let rpoly: Vec<V2> = poly.iter().map(|p| rotate(*p, s, c)).collect();

    let mut minx = f32::INFINITY;
    let mut maxx = f32::NEG_INFINITY;
    let mut miny = f32::INFINITY;
    let mut maxy = f32::NEG_INFINITY;
    for p in &rpoly {
        minx = minx.min(p.x);
        maxx = maxx.max(p.x);
        miny = miny.min(p.y);
        maxy = maxy.max(p.y);
    }
    let _ = (minx, maxx);

    let (us, uc) = angle.sin_cos();
    let mut marks = Vec::new();
    let n = rpoly.len();
    let mut y = miny + spacing * 0.5;
    while y < maxy {
        let mut xs: Vec<f32> = Vec::with_capacity(8);
        for i in 0..n {
            let a = rpoly[i];
            let b = rpoly[(i + 1) % n];
            if (a.y <= y) != (b.y <= y) {
                let t = (y - a.y) / (b.y - a.y);
                xs.push(a.x + t * (b.x - a.x));
            }
        }
        xs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));

        let mut k = 0;
        while k + 1 < xs.len() {
            let xa = xs[k];
            let xb = xs[k + 1];
            k += 2;
            if xb - xa > 1.0 {
                let pa = rotate(V2::new(xa, y), us, uc);
                let pb = rotate(V2::new(xb, y), us, uc);
                marks.push(Mark::interior(Path::line(pa, pb), width, color).with_role(role));
            }
        }
        y += spacing;
    }
    marks
}

/// Cross-hatching: two line systems, second at `angle + π/2`.
pub fn cross_hatch(
    region: &Path,
    angle: f32,
    spacing: f32,
    width: f32,
    color: Color,
    role: Role,
) -> Vec<Mark> {
    let mut m = hatch(region, angle, spacing, width, color, role);
    m.extend(hatch(
        region,
        angle + std::f32::consts::FRAC_PI_2,
        spacing * 1.15,
        width * 0.85,
        color,
        role,
    ));
    m
}

/// A diagonal lattice (two non-perpendicular line families) clipped to a
/// region — the base pattern for costume webbing.
pub fn lattice(
    region: &Path,
    angle_a: f32,
    angle_b: f32,
    spacing: f32,
    width: f32,
    color: Color,
    role: Role,
) -> Vec<Mark> {
    let mut m = hatch(region, angle_a, spacing, width, color, role);
    m.extend(hatch(region, angle_b, spacing, width, color, role));
    m
}

/// Radial web: rays from a centre plus concentric rings, clipped to a region.
/// This is the mask webbing — rays fanning from the crown and knit together by
/// rings, exactly the Spider-mask construction.
pub fn radial_web(
    region: &Path,
    center: V2,
    rays: usize,
    rings: usize,
    max_r: f32,
    width: f32,
    color: Color,
    role: Role,
) -> Vec<Mark> {
    let poly = path_polygon(region, 160);
    let mut marks = Vec::new();
    let tau = std::f32::consts::TAU;

    for k in 0..rays {
        let a = k as f32 / rays as f32 * tau;
        let dir = V2::new(a.cos(), a.sin());
        let mut last = 0.0f32;
        let mut r = 4.0f32;
        while r < max_r {
            if point_in_polygon(center.add(dir.mul(r)), &poly) {
                last = r;
            }
            r += 2.0;
        }
        if last > 8.0 {
            marks.push(
                Mark::interior(
                    Path::line(center.add(dir.mul(4.0)), center.add(dir.mul(last))),
                    width,
                    color,
                )
                .with_role(role),
            );
        }
    }

    for k in 1..=rings {
        let r = max_r * k as f32 / (rings as f32 + 1.0);
        let steps = 72;
        for s in 0..steps {
            let a0 = s as f32 / steps as f32 * tau;
            let a1 = (s + 1) as f32 / steps as f32 * tau;
            let p0 = center.add(V2::new(a0.cos(), a0.sin()).mul(r));
            let p1 = center.add(V2::new(a1.cos(), a1.sin()).mul(r));
            if point_in_polygon(p0.add(p1).mul(0.5), &poly) {
                marks.push(Mark::interior(Path::line(p0, p1), width, color).with_role(role));
            }
        }
    }
    marks
}
