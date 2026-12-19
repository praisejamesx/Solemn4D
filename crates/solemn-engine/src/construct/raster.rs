//! Deterministic stroke + fill rasterizer with variable width profiles.
//!
//! Strokes: sample the path, offset by half-width along the normal, build a
//! closed outline with round caps, then scanline-fill with vertical
//! supersampling and horizontal coverage accumulation. Fills: sample the
//! closed path and scanline-fill directly.
//!
//! Pure and deterministic. No randomness, no gradients, no antialiasing
//! heuristics that depend on hidden state.

use crate::construct::{Brush, Color, Mark, Path, Role, V2, WidthProfile};
use image::{Rgba, RgbaImage};
use std::f32::consts::{PI, TAU};

// ────────────────────────────────────────────────────────────────────────────
// Alpha blending
// ────────────────────────────────────────────────────────────────────────────

pub(crate) fn blend_pixel(img: &mut RgbaImage, x: u32, y: u32, color: Color, a_src: f32) {
    let existing = img.get_pixel(x, y);
    let a_dst = existing[3] as f32 / 255.0;
    let r_dst = existing[0] as f32 / 255.0;
    let g_dst = existing[1] as f32 / 255.0;
    let b_dst = existing[2] as f32 / 255.0;

    let a_src = (a_src * color[3]).clamp(0.0, 1.0);
    let a_out = a_src + a_dst * (1.0 - a_src);
    if a_out <= 1e-6 {
        return;
    }
    let r = (color[0] * a_src + r_dst * a_dst * (1.0 - a_src)) / a_out;
    let g = (color[1] * a_src + g_dst * a_dst * (1.0 - a_src)) / a_out;
    let b = (color[2] * a_src + b_dst * a_dst * (1.0 - a_src)) / a_out;
    img.put_pixel(
        x,
        y,
        Rgba([
            (r * 255.0).clamp(0.0, 255.0) as u8,
            (g * 255.0).clamp(0.0, 255.0) as u8,
            (b * 255.0).clamp(0.0, 255.0) as u8,
            (a_out * 255.0).clamp(0.0, 255.0) as u8,
        ]),
    );
}

// ────────────────────────────────────────────────────────────────────────────
// Scanline polygon fill with antialiasing
// ────────────────────────────────────────────────────────────────────────────

fn fill_polygon_aa(img: &mut RgbaImage, poly: &[V2], color: Color, alpha: f32) {
    if poly.len() < 3 {
        return;
    }
    let (w, h) = img.dimensions();
    let wf = w as f32;
    let hf = h as f32;

    let mut miny = f32::INFINITY;
    let mut maxy = f32::NEG_INFINITY;
    for p in poly {
        miny = miny.min(p.y);
        maxy = maxy.max(p.y);
    }
    if !miny.is_finite() {
        return;
    }
    let y0 = miny.floor().max(0.0).min(hf) as u32;
    let y1 = maxy.ceil().max(0.0).min(hf) as u32;
    if y1 <= y0 {
        return;
    }

    const SS_Y: u32 = 4;
    let mut cov = vec![0.0f32; w as usize];
    let n = poly.len();

    for y in y0..y1 {
        cov.iter_mut().for_each(|c| *c = 0.0);
        for sy in 0..SS_Y {
            let scan_y = y as f32 + (sy as f32 + 0.5) / SS_Y as f32;

            let mut xs: Vec<f32> = Vec::with_capacity(8);
            for i in 0..n {
                let a = poly[i];
                let b = poly[(i + 1) % n];
                if (a.y <= scan_y) != (b.y <= scan_y) {
                    let t = (scan_y - a.y) / (b.y - a.y);
                    xs.push(a.x + t * (b.x - a.x));
                }
            }
            xs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));

            let mut k = 0;
            while k + 1 < xs.len() {
                let xa = xs[k].max(0.0);
                let xb = xs[k + 1].min(wf);
                k += 2;
                if xb <= xa {
                    continue;
                }
                let pa = xa.floor().max(0.0) as usize;
                let pb = (xb.ceil().max(0.0) as usize).min(w as usize);
                for px in pa..pb {
                    let left = (px as f32).max(xa);
                    let right = ((px + 1) as f32).min(xb);
                    if right > left {
                        cov[px] += (right - left) / SS_Y as f32;
                    }
                }
            }
        }

        for x in 0..w as usize {
            let c = cov[x].min(1.0);
            if c > 0.0 {
                blend_pixel(img, x as u32, y, color, alpha * c);
            }
        }
    }
}

// ────────────────────────────────────────────────────────────────────────────
// Stroke outline construction
// ────────────────────────────────────────────────────────────────────────────

fn sample_stroke(
    path: &Path,
    width: &WidthProfile,
    brush: Option<Brush>,
    n: usize,
) -> Vec<(V2, f32)> {
    path.sample_uniform(n)
        .into_iter()
        .map(|(p, t)| {
            let w = match brush {
                Some(b) => b.eval(t),
                None => width.eval(t),
            };
            (p, w)
        })
        .collect()
}

/// Build a closed outline around a centerline with per-point widths.
/// Round caps for round brushes; flat caps for chisel nibs.
fn stroke_outline(pts: &[(V2, f32)], nib: Option<V2>) -> Vec<V2> {
    let n = pts.len();
    if n == 0 {
        return Vec::new();
    }
    if n == 1 {
        let (p, w) = pts[0];
        let r = (w * 0.5).max(0.25);
        let mut poly = Vec::with_capacity(24);
        for k in 0..24 {
            let a = k as f32 / 24.0 * TAU;
            poly.push(V2::new(p.x + r * a.cos(), p.y + r * a.sin()));
        }
        return poly;
    }

    let mut left = Vec::with_capacity(n);
    let mut right = Vec::with_capacity(n);
    let mut tangents = Vec::with_capacity(n);

    for i in 0..n {
        let (p, w) = pts[i];
        let tangent = if i == 0 {
            pts[1].0.sub(p).norm()
        } else if i == n - 1 {
            p.sub(pts[n - 2].0).norm()
        } else {
            pts[i + 1].0.sub(pts[i - 1].0).norm()
        };
        let dir = match nib {
            Some(nb) => nb.norm(),
            None => tangent.perp(),
        };
        let h = (w * 0.5).max(0.25);
        left.push(p.add(dir.mul(h)));
        right.push(p.sub(dir.mul(h)));
        tangents.push(tangent);
    }

    // Chisel nib: flat caps — the ribbon simply closes.
    if nib.is_some() {
        let mut poly = Vec::with_capacity(n * 2);
        for p in &left {
            poly.push(*p);
        }
        for p in right.iter().rev() {
            poly.push(*p);
        }
        return poly;
    }

    let mut poly = Vec::with_capacity(n * 2 + 40);
    const CAP_STEPS: usize = 8;

    // Start cap: right[0] → back tip → left[0].
    let (p0, w0) = pts[0];
    let h0 = (w0 * 0.5).max(0.25);
    let n0 = tangents[0].perp();
    for k in 0..=CAP_STEPS {
        let a = PI * (k as f32 / CAP_STEPS as f32);
        let pt = p0
            .sub(n0.mul(h0 * a.cos()))
            .sub(tangents[0].mul(h0 * a.sin()));
        poly.push(pt);
    }

    // Left side forward.
    for p in &left {
        poly.push(*p);
    }

    // End cap: left[n-1] → front tip → right[n-1].
    let (pn, wn) = pts[n - 1];
    let hn = (wn * 0.5).max(0.25);
    let nn = tangents[n - 1].perp();
    for k in 0..=CAP_STEPS {
        let a = PI * (k as f32 / CAP_STEPS as f32);
        let pt = pn
            .add(nn.mul(hn * a.cos()))
            .add(tangents[n - 1].mul(hn * a.sin()));
        poly.push(pt);
    }

    // Right side backward.
    for p in right.iter().rev() {
        poly.push(*p);
    }

    poly
}

// ────────────────────────────────────────────────────────────────────────────
// Public API
// ────────────────────────────────────────────────────────────────────────────

pub(crate) fn role_alpha(role: Role) -> f32 {
    match role {
        Role::Flat => 1.0,
        Role::Contour => 1.0,
        Role::Interior => 0.9,
        Role::Hatch => 0.7,
        Role::Accent => 1.0,
        Role::Construction => 0.85,
    }
}

/// Flatten a fill path to its exact polygon vertices (sampling cubics lightly).
fn flatten_polygon(path: &Path) -> Vec<V2> {
    let mut out = Vec::with_capacity(path.segments.len());
    for seg in &path.segments {
        match seg {
            crate::construct::Segment::Line { from, .. } => out.push(*from),
            crate::construct::Segment::Cubic { .. } => {
                let n = 10usize;
                for k in 0..n {
                    out.push(seg.eval(k as f32 / n as f32));
                }
            }
        }
    }
    out
}

/// Closed outline polygon of a non-gesture, non-fill stroke mark. Shared by the
/// rasterizer and the SVG backend so both draw the same geometry.
pub(crate) fn stroke_polygon(mark: &Mark) -> Vec<V2> {
    let n = ((mark.path.length() / 1.5).ceil() as usize).clamp(48, 1600);
    let pts = sample_stroke(&mark.path, &mark.width, mark.brush, n);
    stroke_outline(&pts, mark.brush.and_then(|b| b.nib))
}

/// Exact polygon vertices of a fill path (cubics sampled lightly).
pub(crate) fn fill_polygon(path: &Path) -> Vec<V2> {
    flatten_polygon(path)
}

/// Rasterize a single mark into an existing image.
pub fn rasterize_mark_into(mark: &Mark, img: &mut RgbaImage) {
    if let Some(g) = &mark.gesture {
        crate::construct::pen::rasterize_gesture(mark, g, img);
        return;
    }
    let alpha = role_alpha(mark.role);

    let poly = if mark.fill {
        flatten_polygon(&mark.path)
    } else {
        stroke_polygon(mark)
    };

    fill_polygon_aa(img, &poly, mark.color, alpha);
}

/// Render a Mark into a fresh transparent image.
pub fn rasterize_mark(mark: &Mark, width: u32, height: u32) -> RgbaImage {
    let mut img = RgbaImage::from_pixel(width, height, Rgba([0, 0, 0, 0]));
    rasterize_mark_into(mark, &mut img);
    img
}

/// Composite a set of marks in deterministic layer order.
pub fn composite(marks: &[Mark], width: u32, height: u32) -> RgbaImage {
    let mut img = RgbaImage::from_pixel(width, height, Rgba([0, 0, 0, 0]));

    let role_order = [
        Role::Flat,
        Role::Construction,
        Role::Hatch,
        Role::Interior,
        Role::Contour,
        Role::Accent,
    ];

    for role in role_order {
        for mark in marks.iter().filter(|m| m.role == role) {
            rasterize_mark_into(mark, &mut img);
        }
    }

    img
}
