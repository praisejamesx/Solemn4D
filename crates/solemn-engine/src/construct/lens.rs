//! Lens: a smooth deformation map over the page applied to the `Mark` IR,
//! together with its Jacobian.
//!
//! A lens scales a region of the page anisotropically about a centre and eases
//! back to the identity in a surrounding ring. Inside the ellipse
//! `(center, radius)` the page is scaled by `(1 + sx, 1 + sy)`; between the
//! ellipse and `reach × radius` a C1 smoothstep window blends the scaling to
//! zero, and beyond `reach` nothing moves. Because the map is applied to the
//! marks themselves (derived silhouettes, fills and authored line-art alike),
//! every layer stays registered and stays ordinary editable geometry. Stroke
//! widths are multiplied by the local `sqrt(|det J|)` so line weight stays
//! coherent where the page stretches or compresses.

use crate::construct::{Mark, Path, Segment, V2};
use serde::{Deserialize, Serialize};

/// Anisotropic smooth scaling lens. Identity when `scale` is zero.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Lens {
    /// Page-space centre of the lens.
    pub center: V2,
    /// Inner ellipse semi-axes where the scaling is at full strength.
    pub radius: V2,
    /// Fractional extra scale inside the inner ellipse: `sx = 0.1` widens by
    /// 10 %, `sy = -0.08` shortens by 8 %.
    pub scale: V2,
    /// Outer radius as a multiple of `radius` where the effect has faded to
    /// zero. Values below `1.01` are clamped so the map stays C1.
    pub reach: f32,
}

impl Lens {
    pub fn new(center: V2, rx: f32, ry: f32, sx: f32, sy: f32, reach: f32) -> Self {
        Self {
            center,
            radius: V2::new(rx.abs().max(1.0), ry.abs().max(1.0)),
            scale: V2::new(sx, sy),
            reach: reach.clamp(1.01, 8.0),
        }
    }

    /// True if the map is the identity everywhere (nothing to do).
    pub fn is_identity(&self) -> bool {
        !self.scale.x.is_finite()
            || !self.scale.y.is_finite()
            || (self.scale.x.abs() + self.scale.y.abs()) < 1e-7
    }

    /// Blend weight in `[0, 1]`: 1 inside the ellipse, easing with a C1
    /// smoothstep to 0 at `reach × radius`.
    pub fn window(&self, p: V2) -> f32 {
        let ux = (p.x - self.center.x) / self.radius.x;
        let uy = (p.y - self.center.y) / self.radius.y;
        let rho = (ux * ux + uy * uy).sqrt();
        if rho <= 1.0 {
            1.0
        } else if rho >= self.reach {
            0.0
        } else {
            let t = ((rho - 1.0) / (self.reach - 1.0)).clamp(0.0, 1.0);
            1.0 - t * t * (3.0 - 2.0 * t)
        }
    }

    /// The deformation map: scale about the centre, weighted by the window.
    pub fn warp(&self, p: V2) -> V2 {
        if self.is_identity() {
            return p;
        }
        let g = self.window(p);
        if g <= 0.0 {
            return p;
        }
        V2::new(
            p.x + self.scale.x * (p.x - self.center.x) * g,
            p.y + self.scale.y * (p.y - self.center.y) * g,
        )
    }

    /// Jacobian of [`Lens::warp`] at `p`, as `[[dx/dx, dx/dy], [dy/dx, dy/dy]]`
    /// (central differences; the map is C1 so this is accurate to ~1e-4).
    pub fn jacobian(&self, p: V2) -> [[f32; 2]; 2] {
        let e = 0.25_f32;
        let px1 = self.warp(V2::new(p.x + e, p.y));
        let px0 = self.warp(V2::new(p.x - e, p.y));
        let py1 = self.warp(V2::new(p.x, p.y + e));
        let py0 = self.warp(V2::new(p.x, p.y - e));
        let inv = 0.5 / e;
        [
            [(px1.x - px0.x) * inv, (py1.x - py0.x) * inv],
            [(px1.y - px0.y) * inv, (py1.y - py0.y) * inv],
        ]
    }

    /// Local area factor `sqrt(|det J|)`: how much stroke width and fill
    /// structure should grow at `p`.
    pub fn area_scale(&self, p: V2) -> f32 {
        let j = self.jacobian(p);
        let det = j[0][0] * j[1][1] - j[0][1] * j[1][0];
        det.abs().sqrt().clamp(0.25, 4.0)
    }

    fn warp_path(&self, path: &Path) -> Path {
        let mut segments = Vec::with_capacity(path.segments.len());
        for s in &path.segments {
            match s {
                Segment::Line { from, to } => segments.push(Segment::Line {
                    from: self.warp(*from),
                    to: self.warp(*to),
                }),
                Segment::Cubic { p0, p1, p2, p3 } => {
                    // The map is smooth but not affine, so split long cubics
                    // first: warping the control points of short pieces keeps
                    // the curve on the warped path.
                    let mut subs = Vec::new();
                    subdivide_cubic(*p0, *p1, *p2, *p3, 3, &mut subs);
                    for [a, b, c, d] in subs {
                        segments.push(Segment::Cubic {
                            p0: self.warp(a),
                            p1: self.warp(b),
                            p2: self.warp(c),
                            p3: self.warp(d),
                        });
                    }
                }
            }
        }
        Path { segments }
    }

    /// Warp one mark: geometry through the map, widths (width profile, brush
    /// and pen) through the mean Jacobian area factor along the curve.
    pub fn apply(&self, mark: &Mark) -> Mark {
        if self.is_identity() || mark.path.segments.is_empty() {
            return mark.clone();
        }
        let k = self.mark_width_scale(&mark.path);
        let mut out = mark.clone();
        out.path = self.warp_path(&mark.path);
        out.width.default *= k;
        for (_, w) in &mut out.width.knots {
            *w *= k;
        }
        if let Some(b) = &mut out.brush {
            b.width *= k;
        }
        if let Some(g) = &mut out.gesture {
            g.pen.width *= k;
        }
        out
    }

    /// Mean width factor along an unwarped path.
    pub fn mark_width_scale(&self, path: &Path) -> f32 {
        let samples = path.sample_uniform(8);
        let n = samples.len().max(1) as f32;
        let mean = samples.iter().map(|(p, _)| self.area_scale(*p)).sum::<f32>() / n;
        mean.clamp(0.5, 1.8)
    }

    /// Warp every mark in place.
    pub fn apply_all(&self, marks: &mut [Mark]) {
        if self.is_identity() {
            return;
        }
        for m in marks.iter_mut() {
            *m = self.apply(m);
        }
    }
}

/// Split a cubic at its midpoint until its control polygon is small enough
/// (or `depth` runs out). Leaves the geometry unchanged — only re-parameterises.
fn subdivide_cubic(
    p0: V2,
    p1: V2,
    p2: V2,
    p3: V2,
    depth: u32,
    out: &mut Vec<[V2; 4]>,
) {
    let span = (p0.x.max(p1.x).max(p2.x).max(p3.x) - p0.x.min(p1.x).min(p2.x).min(p3.x))
        .max(p0.y.max(p1.y).max(p2.y).max(p3.y) - p0.y.min(p1.y).min(p2.y).min(p3.y));
    if depth == 0 || span <= 36.0 {
        out.push([p0, p1, p2, p3]);
        return;
    }
    let mid = |a: V2, b: V2| V2::new(0.5 * (a.x + b.x), 0.5 * (a.y + b.y));
    let p01 = mid(p0, p1);
    let p12 = mid(p1, p2);
    let p23 = mid(p2, p3);
    let p012 = mid(p01, p12);
    let p123 = mid(p12, p23);
    let p0123 = mid(p012, p123);
    subdivide_cubic(p0, p01, p012, p0123, depth - 1, out);
    subdivide_cubic(p0123, p123, p23, p3, depth - 1, out);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::construct::pen::Pen;
    use crate::construct::Role;

    fn lens(sx: f32, sy: f32) -> Lens {
        Lens::new(V2::new(100.0, 100.0), 60.0, 40.0, sx, sy, 1.6)
    }

    fn disc_mark() -> Mark {
        let mut m = Mark::fill(Path::ellipse(V2::new(100.0, 100.0), 30.0, 30.0), [1.0, 0.0, 0.0, 1.0]);
        m.role = Role::Flat;
        m
    }

    fn ink_gesture() -> Mark {
        let pen = Pen::round(6.0);
        let path = Path::open_spline(&[V2::new(90.0, 100.0), V2::new(110.0, 100.0)]);
        Mark::gesture(path, pen, vec![], [0.1, 0.1, 0.1, 1.0], Role::Contour, 0.1, 7)
    }

    fn finite(m: &Mark) -> bool {
        m.path.segments.iter().all(|s| match s {
            Segment::Line { from, to } => {
                from.x.is_finite() && from.y.is_finite() && to.x.is_finite() && to.y.is_finite()
            }
            Segment::Cubic { p0, p1, p2, p3 } => [p0, p1, p2, p3]
                .iter()
                .all(|p| p.x.is_finite() && p.y.is_finite()),
        })
    }

    #[test]
    fn identity_lens_leaves_marks_byte_identical() {
        let m = ink_gesture();
        for l in [
            lens(0.0, 0.0),
            Lens::new(V2::new(100.0, 100.0), 60.0, 40.0, f32::NAN, 0.0, 1.6),
        ] {
            assert!(l.is_identity());
            assert_eq!(
                serde_json::to_string(&l.apply(&m)).unwrap(),
                serde_json::to_string(&m).unwrap()
            );
        }
    }

    #[test]
    fn map_scales_inside_and_is_identity_outside() {
        let l = lens(0.12, -0.05);
        // Inside the inner ellipse: pure anisotropic scaling about the centre.
        let p = l.warp(V2::new(120.0, 110.0));
        assert!((p.x - (100.0 + 20.0 * 1.12)).abs() < 1e-3);
        assert!((p.y - (100.0 + 10.0 * 0.95)).abs() < 1e-3);
        // Centre is fixed.
        let c = l.warp(V2::new(100.0, 100.0));
        assert_eq!((c.x, c.y), (100.0, 100.0));
        // Far field is untouched, including the outer ring boundary.
        let far = V2::new(100.0 + 60.0 * 1.6 + 0.5, 100.0);
        assert_eq!(l.warp(far), far);
        // The window is continuous across the ellipse and the outer reach.
        assert!((l.window(V2::new(160.0, 100.0)) - 1.0).abs() < 1e-6);
        assert!(l.window(V2::new(100.0 + 60.0 * 1.3, 100.0)) < 1.0);
        assert_eq!(l.window(V2::new(100.0 + 60.0 * 1.6 + 1.0, 100.0)), 0.0);
    }

    #[test]
    fn jacobian_matches_finite_differences_and_area_scale() {
        let l = lens(0.15, 0.10);
        // At the centre the Jacobian is exactly diag(1+sx, 1+sy).
        let j = l.jacobian(V2::new(100.0, 100.0));
        assert!((j[0][0] - 1.15).abs() < 1e-3);
        assert!((j[1][1] - 1.10).abs() < 1e-3);
        assert!(j[0][1].abs() < 1e-3 && j[1][0].abs() < 1e-3);
        assert!((l.area_scale(V2::new(100.0, 100.0)) - (1.15f32 * 1.10).sqrt()).abs() < 1e-3);
        // In the transition ring the map is not conformal: J is not diagonal.
        let ring = V2::new(100.0 + 60.0 * 1.25, 100.0 + 10.0);
        let j = l.jacobian(ring);
        assert!(j[0][1].abs() + j[1][0].abs() > 1e-4, "ring Jacobian has shear");
        // Far outside: identity Jacobian.
        let j = l.jacobian(V2::new(100.0 + 60.0 * 1.7, 100.0));
        assert!((j[0][0] - 1.0).abs() < 1e-5 && (j[1][1] - 1.0).abs() < 1e-5);
    }

    #[test]
    fn applying_lens_warps_geometry_and_scales_width_by_jacobian() {
        let l = lens(0.12, 0.0);
        let fill = disc_mark();
        let warped = l.apply(&fill);
        assert!(warped.fill && warped.role == Role::Flat);
        assert!(finite(&warped));
        // The disc lies fully inside the inner ellipse (r=30 < 60), so it
        // scales uniformly by 1.12 in x and 1.0 in y.
        let mut minx = f32::MAX;
        let mut maxx = f32::MIN;
        let mut maxy = f32::MIN;
        for s in &warped.path.segments {
            if let Segment::Cubic { p0, p1, p2, p3 } = s {
                for p in [p0, p1, p2, p3] {
                    minx = minx.min(p.x);
                    maxx = maxx.max(p.x);
                    maxy = maxy.max(p.y);
                }
            }
        }
        // x extent grew by the lens scale: the fill's cubic control points
        // reach x = 100 ± 30, so the right edge sits at 100 + 30·1.12.
        let expect_x = 100.0 + 30.0 * 1.12;
        assert!(
            (maxx - expect_x).abs() < 0.05,
            "x extent grew by the lens scale: {maxx} vs {expect_x}"
        );
        assert!((minx - (200.0 - expect_x)).abs() < 0.05);
        assert!((maxy - 130.0).abs() < 0.05, "y extent unchanged for sy=0");
        // The fill has no stroke width; the gesture's pen width follows sqrt(det J).
        let g = ink_gesture();
        let g2 = l.apply(&g);
        assert!(finite(&g2));
        let expect = g.gesture.as_ref().unwrap().pen.width * (1.12f32).sqrt();
        let got = g2.gesture.as_ref().unwrap().pen.width;
        assert!((got - expect).abs() < 0.05, "pen width {got} should follow sqrt(det J) ~ {expect}");
        assert!((g2.path.length() - g.path.length() * 1.12).abs() < 0.15);
        // Deterministic.
        assert_eq!(
            serde_json::to_string(&l.apply(&g)).unwrap(),
            serde_json::to_string(&g2).unwrap()
        );
    }

    #[test]
    fn apply_all_warps_derived_and_authored_marks_together() {
        let mut marks = vec![disc_mark(), ink_gesture()];
        let before: Vec<String> = marks.iter().map(|m| serde_json::to_string(m).unwrap()).collect();
        lens(0.08, 0.04).apply_all(&mut marks);
        for (m, b) in marks.iter().zip(before.iter()) {
            assert!(finite(m));
            assert_ne!(&serde_json::to_string(m).unwrap(), b, "every mark is in the same map");
        }
        // A zero lens is a no-op for the whole list.
        let mut again = marks.clone();
        let snap: Vec<String> = again.iter().map(|m| serde_json::to_string(m).unwrap()).collect();
        lens(0.0, 0.0).apply_all(&mut again);
        let after: Vec<String> = again.iter().map(|m| serde_json::to_string(m).unwrap()).collect();
        assert_eq!(snap, after);
    }

    #[test]
    fn lens_roundtrips_through_json() {
        let l = lens(0.1, -0.04);
        let text = serde_json::to_string(&l).unwrap();
        let back: Lens = serde_json::from_str(&text).unwrap();
        assert_eq!(l, back);
    }
}
