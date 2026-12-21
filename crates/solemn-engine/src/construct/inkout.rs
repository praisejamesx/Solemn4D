//! Mark IR → Ink source.
//!
//! The inverse of the Ink emitters for the marks a hand (or an LLM) writes
//! back into a plate: pen gestures, fills and plain strokes. Geometry is
//! lossless for the kinds the Ink builtins produce (knot points are recovered
//! from the spline segments) and the output is deterministic — fixed number
//! formatting, no locale, no random ordering.

use crate::construct::{Color, Mark, Path, Role, Segment, V2};
use std::fmt::Write;

/// Compact, deterministic number formatting: at most 2 decimals, no `-0`,
/// non-finite values clamped to 0.
pub fn num(x: f32) -> String {
    let x = if !x.is_finite() {
        0.0
    } else if x.abs() < 0.005 {
        0.0
    } else {
        x
    };
    let s = format!("{x:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.').to_string();
    if s == "-0" {
        "0".into()
    } else {
        s
    }
}

/// Ink symbol for a mark role.
pub fn role_name(r: Role) -> &'static str {
    match r {
        Role::Flat => "flat",
        Role::Contour => "contour",
        Role::Interior => "interior",
        Role::Hatch => "hatch",
        Role::Accent => "accent",
        Role::Construction => "construction",
    }
}

/// Ink literal for a color: `#rrggbb`, or `(alpha #rrggbb a)` when translucent.
pub fn color_literal(c: Color) -> String {
    let byte = |i: usize| -> u8 { (c[i].clamp(0.0, 1.0) * 255.0).round() as u8 };
    let hex = format!("#{:02x}{:02x}{:02x}", byte(0), byte(1), byte(2));
    if (c[3] - 1.0).abs() < 0.004 {
        hex
    } else {
        format!("(alpha {hex} {})", num(c[3]))
    }
}

/// Knot points of a path: the start point plus every segment's end point.
/// A repeated closing point is dropped.
pub fn path_knots(path: &Path) -> Vec<V2> {
    let mut pts: Vec<V2> = Vec::new();
    for seg in &path.segments {
        match seg {
            Segment::Line { from, to } => {
                if pts.is_empty() {
                    pts.push(*from);
                }
                pts.push(*to);
            }
            Segment::Cubic { p0, p3, .. } => {
                if pts.is_empty() {
                    pts.push(*p0);
                }
                pts.push(*p3);
            }
        }
    }
    if pts.len() >= 3 && pts.first().unwrap().sub(*pts.last().unwrap()).len() < 0.01 {
        pts.pop();
    }
    pts
}

fn all_lines(path: &Path) -> bool {
    path.segments.iter().all(|s| matches!(s, Segment::Line { .. }))
}

/// Serialize one mark as an Ink form, or `None` if the mark cannot be
/// expressed with the current Ink emitters (e.g. an empty path).
pub fn mark_to_ink(m: &Mark) -> Option<String> {
    if let Some(g) = &m.gesture {
        let p = &g.pen;
        let pts = path_knots(&m.path);
        if pts.len() < 2 {
            return None;
        }
        let mut s = String::new();
        write!(
            s,
            "(gesture (pen {} {} {} {} {} {} {} {} {}) {} {} {} (quote (q",
            num(p.width),
            num(p.min_ratio),
            num(p.aspect),
            num(p.angle.to_degrees()),
            num(p.drift.to_degrees()),
            num(p.flow),
            num(p.soft),
            num(p.wobble),
            num(p.dry),
            role_name(m.role),
            color_literal(m.color),
            num(m.tau),
        )
        .ok()?;
        for (t, q) in &g.pressure {
            write!(s, " {} {}", num(*t), num(*q)).ok()?;
        }
        s.push_str("))");
        for pt in &pts {
            write!(s, " {} {}", num(pt.x), num(pt.y)).ok()?;
        }
        s.push(')');
        return Some(s);
    }
    let pts = path_knots(&m.path);
    if m.fill {
        if pts.len() < 3 {
            return None;
        }
        let mut s = if all_lines(&m.path) {
            format!(
                "(fill-poly-role {} {} {}",
                role_name(m.role),
                color_literal(m.color),
                num(m.tau)
            )
        } else {
            format!(
                "(patch {} {} {}",
                role_name(m.role),
                color_literal(m.color),
                num(m.tau)
            )
        };
        for pt in &pts {
            write!(s, " {} {}", num(pt.x), num(pt.y)).ok()?;
        }
        s.push(')');
        return Some(s);
    }
    if pts.len() < 2 {
        return None;
    }
    let width = m.gesture.as_ref().map(|g| g.pen.width).unwrap_or(m.width.default);
    let ti = m.width.knots.first().map(|k| k.1).unwrap_or(width);
    let to = m.width.knots.last().map(|k| k.1).unwrap_or(width);
    let mut s = format!(
        "(stroke-role {} {} {} {} {} {}",
        role_name(m.role),
        color_literal(m.color),
        num(width),
        num(ti / width.max(1e-6)),
        num(to / width.max(1e-6)),
        num(m.tau),
    );
    for pt in &pts {
        write!(s, " {} {}", num(pt.x), num(pt.y)).ok()?;
    }
    s.push(')');
    Some(s)
}

/// Serialize a whole mark list, one Ink form per line.
pub fn marks_to_ink(marks: &[Mark]) -> String {
    let mut out = String::new();
    for m in marks {
        if let Some(line) = mark_to_ink(m) {
            out.push_str(&line);
            out.push('\n');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::construct::inklang::run_ink_with;
    use crate::construct::pen::Pen;

    #[test]
    fn number_and_color_formatting_is_stable() {
        assert_eq!(num(12.0), "12");
        assert_eq!(num(-0.001), "0");
        assert_eq!(num(3.14159), "3.14");
        assert_eq!(color_literal([0.078, 0.078, 0.102, 1.0]), "#14141a");
        assert_eq!(color_literal([1.0, 0.0, 0.0, 0.5]), "(alpha #ff0000 0.5)");
    }

    #[test]
    fn gesture_roundtrips_through_ink() {
        let pen = Pen {
            width: 5.0,
            min_ratio: 0.22,
            aspect: 0.88,
            angle: 35f32.to_radians(),
            drift: 8f32.to_radians(),
            flow: 0.95,
            soft: 0.75,
            wobble: 0.1,
            dry: 0.02,
        };
        let pts = vec![V2::new(300.0, 500.0), V2::new(340.0, 540.0), V2::new(420.0, 560.0)];
        let m = Mark::gesture(
            Path::open_spline(&pts),
            pen,
            crate::construct::pen::pull(),
            [0.078, 0.078, 0.102, 1.0],
            Role::Contour,
            0.9,
            7,
        );
        let ink = mark_to_ink(&m).expect("gesture serializes");
        assert!(ink.starts_with("(gesture (pen 5 0.22 0.88 35 8 0.95 0.75 0.1 0.02) contour #14141a 0.9 "));
        let prog = run_ink_with(&ink, 1190.0, 1400.0, &[]).expect("serialized gesture evaluates");
        assert_eq!(prog.marks.len(), 1);
        let back = &prog.marks[0];
        let g = back.gesture.as_ref().expect("still a gesture");
        assert!((g.pen.width - 5.0).abs() < 1e-6);
        assert!((g.pen.angle - 35f32.to_radians()).abs() < 1e-3);
        assert_eq!(g.pressure.len(), 5);
        let knots = path_knots(&back.path);
        assert_eq!(knots.len(), pts.len());
        for (a, b) in knots.iter().zip(pts.iter()) {
            assert!(a.sub(*b).len() < 0.02, "{a:?} vs {b:?}");
        }
        assert_eq!(back.role, Role::Contour);
    }

    #[test]
    fn patch_and_polygon_roundtrip_through_ink() {
        let spline = Mark::fill(
            Path::closed_spline(&[V2::new(100.0, 100.0), V2::new(180.0, 120.0), V2::new(150.0, 200.0)]),
            [0.7, 0.23, 0.18, 1.0],
        )
        .with_role(Role::Flat)
        .with_tau(0.1);
        let poly = Mark::fill(
            Path::polygon(&[V2::new(10.0, 10.0), V2::new(40.0, 10.0), V2::new(40.0, 40.0)]),
            [0.1, 0.1, 0.1, 1.0],
        )
        .with_role(Role::Hatch)
        .with_tau(0.2);
        let ink = marks_to_ink(&[spline, poly]);
        assert!(ink.contains("(patch flat #b33b2e 0.1"));
        assert!(ink.contains("(fill-poly-role hatch #1a1a1a 0.2"));
        let prog = run_ink_with(&ink, 300.0, 300.0, &[]).expect("evaluates");
        assert_eq!(prog.marks.len(), 2);
        assert!(prog.marks[0].fill);
        assert!(prog.marks[1].fill);
        assert_eq!(prog.marks[0].role, Role::Flat);
        assert_eq!(prog.marks[1].role, Role::Hatch);
        assert_eq!(path_knots(&prog.marks[0].path).len(), 3);
        assert_eq!(path_knots(&prog.marks[1].path).len(), 3);
    }
}
