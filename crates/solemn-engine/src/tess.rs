//! Variable-width stroke tessellation.
//
//! Converts a `Stroke` (sampled points with per-point pressure) into an
//! indexed triangle mesh of solid geometry: quads per segment with
//! per-point widths, bevel joints at interior vertices, flat butt caps at
//! both ends. Replaces the constant-width ribbon renderer so inking reads
//! as pressure-tapered lines instead of uniform ropes.

use crate::stroke::{Point, Stroke};

/// A 2D vertex.
#[derive(Clone, Copy, Debug)]
pub struct Vtx {
    pub pos: [f32; 2],
}

/// An indexed triangle into `Mesh::vtx`.
#[derive(Clone, Copy, Debug)]
pub struct Tri {
    pub a: u32,
    pub b: u32,
    pub c: u32,
}

/// Solid triangle mesh produced by tessellating a stroke.
#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub vtx: Vec<Vtx>,
    pub tri: Vec<Tri>,
}

fn sub(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [a[0] - b[0], a[1] - b[1]]
}
fn add(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [a[0] + b[0], a[1] + b[1]]
}
fn mul(a: [f32; 2], s: f32) -> [f32; 2] {
    [a[0] * s, a[1] * s]
}
fn dot(a: [f32; 2], b: [f32; 2]) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}
fn len(a: [f32; 2]) -> f32 {
    dot(a, a).sqrt()
}
fn norm(a: [f32; 2]) -> [f32; 2] {
    let l = len(a);
    if l > 1e-6 {
        [a[0] / l, a[1] / l]
    } else {
        [0.0, 0.0]
    }
}
/// 90° counter-clockwise perpendicular.
fn perp(a: [f32; 2]) -> [f32; 2] {
    [-a[1], a[0]]
}

/// Width at point `i` derived from pressure plus automatic end-taper so every
/// stroke naturally thins at start and end (calligraphic ink effect).
/// `taper_amount` (0..1, from `stroke.taper`) controls how strong the end
/// taper is; 0 = uniform width, 1 = hairline at both ends.
fn stroke_width(stroke: &Stroke, i: usize, n: usize) -> f32 {
    let p = stroke.points[i].pressure.clamp(0.0, 1.0);
    let t = if n > 1 { i as f32 / (n - 1) as f32 } else { 0.5 };
    // End taper: hairline at both ends, full width in the middle.
    let end_taper = 4.0 * t * (1.0 - t);
    let taper_amount = stroke.taper.clamp(0.0, 1.0);
    // taper_amount == 0 must mean uniform FULL width, not a permanently
    // half-width rope (the old formula always applied the 0.25 floor).
    let pressure_eff = if taper_amount <= 0.0 {
        p
    } else {
        p * (0.25 + 0.75 * end_taper * taper_amount)
    };
    (stroke.width * (0.35 + 0.65 * pressure_eff)).max(0.5)
}

/// Tessellate a polyline with explicit per-point widths into solid geometry.
/// Same topology as `tessellate_stroke` but the caller supplies widths
/// directly (useful for bloom/glow passes where width is pre-computed).
pub fn tessellate_polyline(pts: &[[f32; 2]], widths: &[f32]) -> Mesh {
    let mut mesh = Mesh::default();
    let n = pts.len();
    if n < 2 || widths.len() != n {
        return mesh;
    }

    let mut dirs = Vec::with_capacity(n.saturating_sub(1));
    for i in 0..n - 1 {
        dirs.push(norm(sub(pts[i + 1], pts[i])));
    }

    let mut left = Vec::with_capacity(n);
    let mut right = Vec::with_capacity(n);
    for i in 0..n {
        let ln = if i == 0 {
            perp(dirs[0])
        } else if i == n - 1 {
            perp(dirs[n - 2])
        } else {
            norm(add(perp(dirs[i - 1]), perp(dirs[i])))
        };
        let rn = [-ln[0], -ln[1]];
        let w = widths[i].max(0.5) * 0.5;
        left.push(add(pts[i], mul(ln, w)));
        right.push(add(pts[i], mul(rn, w)));
    }

    for i in 0..n {
        mesh.vtx.push(Vtx { pos: left[i] });
        mesh.vtx.push(Vtx { pos: right[i] });
    }

    for i in 0..n - 1 {
        let v0 = (2 * i) as u32;
        let v1 = (2 * i + 1) as u32;
        let v2 = (2 * i + 2) as u32;
        let v3 = (2 * i + 3) as u32;
        mesh.tri.push(Tri { a: v0, b: v1, c: v2 });
        mesh.tri.push(Tri { a: v0, b: v2, c: v3 });
    }

    mesh
}

/// Tessellate a stroke into solid geometry.
///
/// Vertices are interleaved per point: index `2*i` is the left boundary,
/// index `2*i + 1` is the right boundary (left = 90° CCW of the local
/// segment direction). Each segment emits two triangles forming a quad;
/// interior vertices use an angle-bisector bevel join; ends are flat butt
/// caps.
pub fn tessellate_stroke(stroke: &Stroke) -> Mesh {
    let mut mesh = Mesh::default();
    let pts = &stroke.points;
    let n = pts.len();
    if n < 2 {
        return mesh;
    }

    let mut pos = Vec::with_capacity(n);
    let mut wid = Vec::with_capacity(n);
    for p in pts {
        pos.push([p.x, p.y]);
        wid.push(stroke_width(stroke, pos.len() - 1, n));
    }

    // Segment unit directions.
    let mut dirs = Vec::with_capacity(n.saturating_sub(1));
    for i in 0..n - 1 {
        dirs.push(norm(sub(pos[i + 1], pos[i])));
    }

    // Left/right boundary at each point.
    let mut left = Vec::with_capacity(n);
    let mut right = Vec::with_capacity(n);
    for i in 0..n {
        let ln = if i == 0 {
            perp(dirs[0])
        } else if i == n - 1 {
            perp(dirs[n - 2])
        } else {
            // Angle-bisector bevel: average of the two adjacent segment
            // left-normals, renormalized.
            norm(add(perp(dirs[i - 1]), perp(dirs[i])))
        };
        let rn = [-ln[0], -ln[1]];
        let w = wid[i] * 0.5;
        left.push(add(pos[i], mul(ln, w)));
        right.push(add(pos[i], mul(rn, w)));
    }

    // Interleaved vertices: 2*i = left[i], 2*i + 1 = right[i].
    for i in 0..n {
        mesh.vtx.push(Vtx { pos: left[i] });
        mesh.vtx.push(Vtx { pos: right[i] });
    }

    // Segment quads, two triangles each.
    for i in 0..n - 1 {
        let v0 = (2 * i) as u32;
        let v1 = (2 * i + 1) as u32;
        let v2 = (2 * i + 2) as u32;
        let v3 = (2 * i + 3) as u32;
        mesh.tri.push(Tri { a: v0, b: v1, c: v2 });
        mesh.tri.push(Tri { a: v0, b: v2, c: v3 });
    }

    mesh
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stroke::{BrushType, Point};

    fn stroke(width: f32, pts: &[Point]) -> Stroke {
        Stroke {
            points: pts.to_vec(),
            color: [0.0, 0.0, 0.0, 1.0],
            width,
            brush: BrushType::Ink,
            erase: false,
            taper: 1.0,
        }
    }

    #[test]
    fn two_points_make_one_quad_two_tris() {
        let s = stroke(
            4.0,
            &[Point::new(0.0, 0.0), Point::new(10.0, 0.0)],
        );
        let m = tessellate_stroke(&s);
        assert_eq!(m.vtx.len(), 4);
        assert_eq!(m.tri.len(), 2);
    }

    #[test]
    fn three_points_make_two_quads_four_tris() {
        let s = stroke(
            4.0,
            &[
                Point::new(0.0, 0.0),
                Point::new(10.0, 0.0),
                Point::new(10.0, 10.0),
            ],
        );
        let m = tessellate_stroke(&s);
        assert_eq!(m.vtx.len(), 6);
        assert_eq!(m.tri.len(), 4);
    }

    #[test]
    fn pressure_changes_width() {
        let thin = stroke(
            4.0,
            &[Point::with_pressure(0.0, 0.0, 0.0), Point::with_pressure(10.0, 0.0, 0.0)],
        );
        let thick = stroke(
            4.0,
            &[
                Point::with_pressure(0.0, 0.0, 1.0),
                Point::with_pressure(10.0, 0.0, 1.0),
            ],
        );
        let mt = tessellate_stroke(&thin);
        let mh = tessellate_stroke(&thick);
        // Vertical half-width at point 0: right.x - left.x over 2.
        let wt = (mt.vtx[1].pos[1] - mt.vtx[0].pos[1]).abs();
        let wh = (mh.vtx[1].pos[1] - mh.vtx[0].pos[1]).abs();
        assert!(wh > wt, "full pressure must be wider than zero pressure: {wh} vs {wt}");
    }

    #[test]
    fn empty_and_single_stroke_are_empty() {
        let s = stroke(4.0, &[]);
        assert!(tessellate_stroke(&s).vtx.is_empty());
        let s = stroke(4.0, &[Point::new(1.0, 2.0)]);
        assert!(tessellate_stroke(&s).vtx.is_empty());
    }
}
