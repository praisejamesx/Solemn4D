//! Variable-width stroke tessellation.
//
//! Converts a `Stroke` (sampled points with per-point pressure, tilt,
//! rotation, velocity) into an indexed triangle mesh of solid geometry:
//! quads per segment with per-point widths, bevel joints at interior
//! vertices, flat butt caps at both ends. Brush tip shape (round/flat/chisel
//! /textured) and tilt/velocity modulation give calligraphic response.

use crate::stroke::{BrushTip, Stroke};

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

/// Width at point `i` derived from pressure, tilt, velocity, and brush tip.
///
/// - Pressure scales width (harder press = wider, for sensitive brushes).
/// - Tilt skews the effective width (calligraphic: flat brushes get wider
///   when tilted, narrower when upright).
/// - Velocity modulates width (faster = thinner for ink/g-pen, thicker for
///   marker/airbrush).
/// - End taper thins both ends when `taper_amount > 0`.
fn stroke_width(stroke: &Stroke, i: usize, n: usize) -> f32 {
    let p = stroke.points[i];
    let pressure = p.pressure.clamp(0.0, 1.0);
    let t = if n > 1 { i as f32 / (n - 1) as f32 } else { 0.5 };

    // Base width from pressure, modulated by brush sensitivity.
    let pressure_response = if stroke.brush.pressure_sensitive() {
        0.3 + 0.7 * pressure
    } else {
        1.0
    };

    // Tilt response: calligraphic width variation for flat/chisel/GPen/marker.
    let tilt_mag = (p.tilt_x.powi(2) + p.tilt_y.powi(2)).sqrt();
    let tilt_response = if stroke.brush.tilt_sensitive() && tilt_mag > 0.01 {
        // More tilt = wider effective tip (calligraphic).
        1.0 + 0.8 * tilt_mag.min(1.0)
    } else {
        1.0
    };

    // Velocity response: faster strokes draw thinner (ink/g-pen) or thicker (marker).
    let vel_response = if stroke.brush.velocity_sensitive() && p.velocity > 0.0 {
        // Faster = thinner, clamped to a sane range.
        (1.0 / (1.0 + 0.3 * p.velocity / 1000.0)).clamp(0.4, 1.4)
    } else {
        1.0
    };

    // Brush tip shape modifier.
    let tip_mod = match stroke.tip {
        BrushTip::Round => 1.0,
        BrushTip::Flat { aspect } => aspect.clamp(0.2, 5.0),
        BrushTip::Chisel { .. } => 1.0, // rotation handles chisel direction
        BrushTip::Textured { grain } => 1.0 + grain * 0.3,
    };

    // End taper: hairline at both ends, full width in the middle.
    let end_taper = 4.0 * t * (1.0 - t);
    let taper_amount = stroke.taper.clamp(0.0, 1.0);
    let taper_mod = if taper_amount <= 0.0 {
        1.0 // uniform full width
    } else {
        0.25 + 0.75 * end_taper * taper_amount
    };

    let width = stroke.width
        * pressure_response
        * tilt_response
        * vel_response
        * tip_mod
        * taper_mod;

    width.max(0.5)
}

/// Orientation angle at point `i`, derived from tilt/rotation or the segment
/// tangent. Used by the renderer to rotate non-round brush tips.
pub fn stroke_angle(stroke: &Stroke, i: usize, n: usize) -> f32 {
    let p = &stroke.points[i];
    // Explicit rotation takes priority.
    if p.rotation.abs() > 0.001 {
        return p.rotation;
    }
    // Tilt-derived angle: atan2(tilt_y, tilt_x).
    if (p.tilt_x.abs() + p.tilt_y.abs()) > 0.001 {
        return p.tilt_y.atan2(p.tilt_x);
    }
    // Fall back to segment tangent.
    if n > 1 {
        if i == 0 {
            let d = sub(stroke.points[1].into_xy(), p.into_xy());
            return d[1].atan2(d[0]);
        } else if i == n - 1 {
            let d = sub(p.into_xy(), stroke.points[n - 2].into_xy());
            return d[1].atan2(d[0]);
        } else {
            let d0 = sub(p.into_xy(), stroke.points[i - 1].into_xy());
            let d1 = sub(stroke.points[i + 1].into_xy(), p.into_xy());
            let mid = [d0[0] + d1[0], d0[1] + d1[1]];
            return mid[1].atan2(mid[0]);
        }
    }
    0.0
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
///
/// Non-round brush tips are approximated by scaling the width along the
/// tip's major/minor axis according to `stroke_angle`.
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
        let mut w = wid[i] * 0.5;

        // For flat/chisel tips, scale the width perpendicular to the tip
        // angle so the stroke reads as a broad/narrow nib.
        let tip_aspect = match stroke.tip {
            BrushTip::Flat { aspect } => Some(aspect.clamp(0.2, 5.0)),
            BrushTip::Chisel { .. } => Some(4.0),
            _ => None,
        };
        if let Some(aspect) = tip_aspect {
            let angle = stroke_angle(stroke, i, n);
            // Project the segment direction onto the tip's minor axis.
            let seg = if i > 0 && i < n - 1 {
                norm(sub(pos[i + 1], pos[i - 1]))
            } else if i == 0 {
                dirs[0]
            } else {
                dirs[n - 2]
            };
            let minor = [-angle.sin(), angle.cos()]; // perpendicular to tip angle
            let alignment = dot(seg, minor).abs();
            // When drawing along the minor axis, the stroke is narrowest.
            w *= 1.0 - 0.6 * alignment * (1.0 - 1.0 / aspect);
        }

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
            tip: BrushTip::Round,
            erase: false,
            taper: 1.0,
            opacity: 1.0,
            character_id: None,
            character_color_role: None,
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

    #[test]
    fn flat_tip_changes_width_by_angle() {
        let flat = Stroke {
            points: vec![
                Point::new(0.0, 0.0),
                Point::new(10.0, 0.0),
            ],
            color: [0.0, 0.0, 0.0, 1.0],
            width: 8.0,
            brush: BrushType::Flat,
            tip: BrushTip::Flat { aspect: 4.0 },
            erase: false,
            taper: 0.0,
            opacity: 1.0,
            character_id: None,
            character_color_role: None,
        };
        let m = tessellate_stroke(&flat);
        assert_eq!(m.vtx.len(), 4);
        // Width at point 0 should be near full (drawing perpendicular to flat tip minor axis).
        let w = (m.vtx[1].pos[1] - m.vtx[0].pos[1]).abs();
        assert!(w > 3.0, "flat tip should be wide: {w}");
    }
}
