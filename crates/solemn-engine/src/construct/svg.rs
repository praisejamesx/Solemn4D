//! Vector backend: the same `Mark` IR that `construct::raster` paints as pixels,
//! emitted as resolution-independent SVG.
//!
//! - Fills keep their exact cubic splines.
//! - Plain strokes reuse the rasterizer's outline polygon builder.
//! - Pen gestures become variable-width ribbons built from the same pressure
//!   envelope and elliptical nib geometry as the raster stamps, without the
//!   paper grain / dry-brush noise (the vector output is the clean deposit).
//!
//! Pure and deterministic: the same marks always produce the same bytes.

use crate::construct::fieldlang::Backdrop;
use crate::construct::pen::{eval_pressure, Gesture};
use crate::construct::raster::{role_alpha, stroke_polygon};
use crate::construct::{Mark, Path, Role, Segment, V2};
use std::f32::consts::PI;
use std::fmt::Write as _;

/// Painter order used by the rasterizer: fills underneath, accents on top.
const ROLE_ORDER: [Role; 6] = [
    Role::Flat,
    Role::Construction,
    Role::Hatch,
    Role::Interior,
    Role::Contour,
    Role::Accent,
];

fn role_name(r: Role) -> &'static str {
    match r {
        Role::Flat => "Flat",
        Role::Construction => "Construction",
        Role::Hatch => "Hatch",
        Role::Interior => "Interior",
        Role::Contour => "Contour",
        Role::Accent => "Accent",
    }
}

/// Compact fixed-point number for path data; `-0` becomes `0`.
fn num(v: f32) -> String {
    if !v.is_finite() {
        return "0".to_string();
    }
    let r = (v * 100.0).round() / 100.0;
    let r = if r == 0.0 { 0.0 } else { r };
    let s = format!("{r:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn hex(rgb: [f32; 3]) -> String {
    format!(
        "#{:02x}{:02x}{:02x}",
        (rgb[0].clamp(0.0, 1.0) * 255.0).round() as u8,
        (rgb[1].clamp(0.0, 1.0) * 255.0).round() as u8,
        (rgb[2].clamp(0.0, 1.0) * 255.0).round() as u8
    )
}

/// A mark is drawable only if every coordinate it will emit is finite.
fn finite_points(points: impl Iterator<Item = V2>) -> bool {
    for p in points {
        if !p.x.is_finite() || !p.y.is_finite() {
            return false;
        }
    }
    true
}

/// SVG path data for a fill: the exact `Path` (lines + cubics), closed.
fn path_d(path: &Path) -> String {
    let mut d = String::new();
    for (i, seg) in path.segments.iter().enumerate() {
        let start = match seg {
            Segment::Line { from, .. } => *from,
            Segment::Cubic { p0, .. } => *p0,
        };
        if i == 0 {
            let _ = write!(d, "M{} {}", num(start.x), num(start.y));
        }
        match seg {
            Segment::Line { to, .. } => {
                let _ = write!(d, " L{} {}", num(to.x), num(to.y));
            }
            Segment::Cubic { p1, p2, p3, .. } => {
                let _ = write!(
                    d,
                    " C{} {} {} {} {} {}",
                    num(p1.x),
                    num(p1.y),
                    num(p2.x),
                    num(p2.y),
                    num(p3.x),
                    num(p3.y)
                );
            }
        }
    }
    d.push_str(" Z");
    d
}

/// SVG path data for a closed polygon.
fn poly_d(poly: &[V2]) -> String {
    let mut d = String::with_capacity(poly.len() * 14 + 4);
    for (i, p) in poly.iter().enumerate() {
        let _ = write!(
            d,
            "{}{} {}",
            if i == 0 { "M" } else { " L" },
            num(p.x),
            num(p.y)
        );
    }
    d.push_str(" Z");
    d
}

/// Elliptical stamp polygon (a dot gesture).
fn stamp_poly(c: V2, rx: f32, ry: f32, angle: f32) -> Vec<V2> {
    let (sa, ca) = angle.sin_cos();
    let n = 20;
    let mut out = Vec::with_capacity(n);
    for k in 0..n {
        let t = k as f32 / n as f32 * std::f32::consts::TAU;
        let (u, v) = (rx * t.cos(), ry * t.sin());
        out.push(V2::new(c.x + u * ca - v * sa, c.y + u * sa + v * ca));
    }
    out
}

/// Build a variable-width ribbon polygon for a pen gesture, using the same
/// pressure envelope and elliptical nib as the raster stamp deposition.
fn gesture_ribbon(mark: &Mark, g: &Gesture) -> Vec<V2> {
    let pen = &g.pen;
    let width_at = |q: f32| -> f32 {
        let q = q.clamp(0.0, 1.0);
        pen.width * (pen.min_ratio + (1.0 - pen.min_ratio) * q)
    };

    let len = mark.path.length();
    if !len.is_finite() || len <= 1e-3 {
        let p = mark
            .path
            .segments
            .first()
            .map(|s| s.eval(0.0))
            .unwrap_or(V2::ZERO);
        let q = eval_pressure(&g.pressure, 0.0);
        let rx = (width_at(q) * 0.5).max(0.25);
        let ry = (rx * pen.aspect.clamp(0.05, 1.0)).max(0.12);
        return stamp_poly(p, rx, ry, pen.angle);
    }

    // ~1.5 px between samples, always enough samples to resolve the taper.
    let dense_n = ((len / 1.5).ceil() as usize).clamp(16, 2400);
    let dense = mark.path.sample_uniform(dense_n);
    let n = dense.len();
    if n < 2 {
        return Vec::new();
    }

    let mut left = Vec::with_capacity(n);
    let mut right = Vec::with_capacity(n);
    let mut tangents = Vec::with_capacity(n);
    let mut normals = Vec::with_capacity(n);
    let mut halfs = Vec::with_capacity(n);

    for i in 0..n {
        let (p, t) = dense[i];
        let q = eval_pressure(&g.pressure, t);
        let w = width_at(q);
        let tangent = if i == 0 {
            dense[1].0.sub(p)
        } else if i == n - 1 {
            p.sub(dense[n - 2].0)
        } else {
            dense[i + 1].0.sub(dense[i - 1].0)
        };
        let tangent = if tangent.len() < 1e-6 {
            V2::new(1.0, 0.0)
        } else {
            tangent.norm()
        };
        let normal = tangent.perp();
        // Support function of the elliptical tip in the normal direction: the
        // half-width the stamp deposits across the path at this instant.
        let a = pen.angle + pen.drift * t;
        let (sa, ca) = a.sin_cos();
        let cn = normal.x * ca + normal.y * sa;
        let sn = -normal.x * sa + normal.y * ca;
        let rx = (w * 0.5).max(0.2);
        let ry = (rx * pen.aspect.clamp(0.05, 1.0)).max(0.1);
        let h = ((rx * cn) * (rx * cn) + (ry * sn) * (ry * sn))
            .sqrt()
            .max(0.1);
        left.push(p.add(normal.mul(h)));
        right.push(p.sub(normal.mul(h)));
        tangents.push(tangent);
        normals.push(normal);
        halfs.push(h);
    }

    const CAP_STEPS: usize = 6;
    let mut poly = Vec::with_capacity(n * 2 + 2 * (CAP_STEPS + 1));

    // Start cap: right[0] → around the back → left[0].
    let p0 = dense[0].0;
    for k in 0..=CAP_STEPS {
        let a = PI * (k as f32 / CAP_STEPS as f32);
        poly.push(
            p0.sub(normals[0].mul(halfs[0] * a.cos()))
                .sub(tangents[0].mul(halfs[0] * a.sin())),
        );
    }
    // Left side forward.
    poly.extend_from_slice(&left);
    // End cap: left[n-1] → around the front → right[n-1].
    let pn = dense[n - 1].0;
    for k in 0..=CAP_STEPS {
        let a = PI * (k as f32 / CAP_STEPS as f32);
        poly.push(
            pn.add(normals[n - 1].mul(halfs[n - 1] * a.cos()))
                .add(tangents[n - 1].mul(halfs[n - 1] * a.sin())),
        );
    }
    // Right side backward.
    for p in right.iter().rev() {
        poly.push(*p);
    }
    poly
}

/// Emit an SVG document for a mark list.
///
/// Marks are grouped by role in the same painter order as the rasterizer, and
/// keep their original order inside a layer. If `width`/`height` are not
/// finite or positive the page is skipped and a default 1000×1000 viewBox is
/// used. `backdrop` supplies the page gradient (vertical colour stops).
pub fn marks_to_svg(marks: &[Mark], backdrop: Option<&Backdrop>, width: f32, height: f32) -> String {
    marks_to_svg_ordered(marks, backdrop, width, height, &ROLE_ORDER)
}

/// Emit an SVG document with an explicit layer paint order (roles bottom to
/// top). Marks keep their original order inside a layer. Roles missing from
/// `order` are not drawn; an empty `order` falls back to the canonical
/// Flat → Construction → Hatch → Interior → Contour → Accent sequence.
pub fn marks_to_svg_ordered(
    marks: &[Mark],
    backdrop: Option<&Backdrop>,
    width: f32,
    height: f32,
    order: &[Role],
) -> String {
    let order: Vec<Role> = if order.is_empty() {
        ROLE_ORDER.to_vec()
    } else {
        order.to_vec()
    };
    let (w, h) = if width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0 {
        (width, height)
    } else {
        (1000.0, 1000.0)
    };

    let mut out = String::with_capacity(marks.len() * 180 + 512);
    let _ = writeln!(
        out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="{}" viewBox="0 0 {} {}">"#,
        num(w),
        num(h),
        num(w),
        num(h)
    );
    let _ = writeln!(
        out,
        "<!-- generated by Solemn4D :: Mark IR -> SVG (vector backend) -->"
    );

    // Background: vertical gradient from the Ink backdrop stops.
    let mut bg_painted = false;
    if let Some(bd) = backdrop {
        if !bd.vstops.is_empty() {
            let _ = writeln!(out, "<defs>");
            let _ = writeln!(
                out,
                r#"<linearGradient id="bg" x1="0" y1="0" x2="0" y2="1">"#
            );
            for &(t, c) in &bd.vstops {
                let _ = writeln!(
                    out,
                    r#"  <stop offset="{}" stop-color="{}"/>"#,
                    num(t.clamp(0.0, 1.0)),
                    hex(c)
                );
            }
            let _ = writeln!(out, "</linearGradient>");
            let _ = writeln!(out, "</defs>");
            let _ = writeln!(
                out,
                r#"<rect x="0" y="0" width="{}" height="{}" fill="url(#bg)"/>"#,
                num(w),
                num(h)
            );
            bg_painted = true;
        }
    }
    let _ = bg_painted;

    for role in order {
        let in_layer: Vec<&Mark> = marks.iter().filter(|m| m.role == role).collect();
        if in_layer.is_empty() {
            continue;
        }
        let _ = writeln!(out, r#"<g id="layer-{}">"#, role_name(role));
        let ra = role_alpha(role);
        for m in in_layer {
            let opacity = (ra * m.color[3]).clamp(0.0, 1.0);
            if opacity <= 0.0005 {
                continue;
            }
            let fill = hex([m.color[0], m.color[1], m.color[2]]);
            if let Some(g) = &m.gesture {
                let poly = gesture_ribbon(m, g);
                if poly.len() < 3 || !finite_points(poly.iter().copied()) {
                    continue;
                }
                // Gestures deposit at pen flow; low flow leaves strokes translucent.
                let op = (opacity * g.pen.flow.clamp(0.0, 1.0)).clamp(0.0, 1.0);
                let _ = writeln!(
                    out,
                    r#"  <path d="{}" fill="{}" fill-opacity="{}"/>"#,
                    poly_d(&poly),
                    fill,
                    num(op)
                );
            } else if m.fill {
                if !finite_points(m.path.segments.iter().flat_map(|s| match s {
                    Segment::Line { from, to } => vec![*from, *to],
                    Segment::Cubic { p0, p1, p2, p3 } => vec![*p0, *p1, *p2, *p3],
                })) {
                    continue;
                }
                let _ = writeln!(
                    out,
                    r#"  <path d="{}" fill="{}" fill-opacity="{}"/>"#,
                    path_d(&m.path),
                    fill,
                    num(opacity)
                );
            } else {
                let poly = stroke_polygon(m);
                if poly.len() < 3 || !finite_points(poly.iter().copied()) {
                    continue;
                }
                let _ = writeln!(
                    out,
                    r#"  <path d="{}" fill="{}" fill-opacity="{}"/>"#,
                    poly_d(&poly),
                    fill,
                    num(opacity)
                );
            }
        }
        let _ = writeln!(out, "</g>");
    }

    let _ = writeln!(out, "</svg>");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::construct::pen::Pen;

    fn ink_gesture() -> Mark {
        Mark::gesture(
            Path::cubic(
                V2::new(10.0, 10.0),
                V2::new(40.0, 0.0),
                V2::new(60.0, 40.0),
                V2::new(90.0, 30.0),
            ),
            Pen::round(6.0),
            vec![(0.0, 0.2), (0.5, 1.0), (1.0, 0.1)],
            [0.05, 0.05, 0.06, 1.0],
            Role::Interior,
            0.5,
            42,
        )
    }

    #[test]
    fn svg_is_well_formed_and_ordered() {
        let disc = Mark::fill(Path::ellipse(V2::new(100.0, 100.0), 50.0, 30.0), [0.7, 0.2, 0.2, 1.0]);
        let mut g = ink_gesture();
        g.role = Role::Accent;
        let svg = marks_to_svg(&[g, disc], None, 200.0, 200.0);
        assert!(svg.starts_with("<svg "));
        assert!(svg.trim_end().ends_with("</svg>"));
        let flat = svg.find("layer-Flat").unwrap();
        let accent = svg.find("layer-Accent").unwrap();
        assert!(flat < accent, "Flat must paint before Accent");
        assert!(
            svg.contains(r#"d="M150 100 C150 116.57 127.61 130 100 130"#),
            "disc keeps exact cubic splines"
        );
        assert_eq!(svg.matches(" C").count(), 4, "ellipse is four cubics");
    }

    #[test]
    fn svg_skips_non_finite_marks() {
        let bad = Mark::fill(
            Path::polygon(&[V2::new(f32::NAN, 0.0), V2::new(1.0, 0.0), V2::new(1.0, 1.0)]),
            [0.0, 0.0, 0.0, 1.0],
        );
        let svg = marks_to_svg(&[bad], None, 10.0, 10.0);
        assert!(!svg.contains("NaN"));
        assert!(svg.contains("</svg>"));
    }

    #[test]
    fn svg_is_deterministic() {
        let a = marks_to_svg(&[ink_gesture()], None, 200.0, 200.0);
        let b = marks_to_svg(&[ink_gesture()], None, 200.0, 200.0);
        assert_eq!(a, b);
    }
}
