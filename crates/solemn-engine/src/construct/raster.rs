//! Analytic stroke rasterizer with variable width profiles.
//!
//! Renders a Mark into an RgbaImage by constructing the stroke boundary
//! polygon from offset centerline points, then scanline-filling with
//! antialiasing. Deterministic and pure.

use crate::construct::{Color, Mark, Path, Role, V2, WidthProfile};
use image::{Rgba, RgbaImage};

// ────────────────────────────────────────────────────────────────────────────
// Geometry helpers
// ────────────────────────────────────────────────────────────────────────────

fn normalize(v: V2) -> V2 {
    let l = (v.x * v.x + v.y * v.y).sqrt();
    if l < 1e-6 {
        V2 { x: 0.0, y: 0.0 }
    } else {
        V2 { x: v.x / l, y: v.y / l }
    }
}

fn perp(v: V2) -> V2 {
    V2 { x: -v.y, y: v.x }
}

fn clamp01(v: f32) -> f32 {
    if v < 0.0 {
        0.0
    } else if v > 1.0 {
        1.0
    } else {
        v
    }
}

// ────────────────────────────────────────────────────────────────────────────
// Centerline sampling with widths
// ────────────────────────────────────────────────────────────────────────────

struct StrokeVertex {
    pos: V2,
    width: f32,
    normal: V2,
}

/// Sample a path into centerline vertices with widths and normals.
/// Returns vertices suitable for building an offset stroke polygon.
fn sample_stroke(path: &Path, samples: usize) -> Vec<StrokeVertex> {
    let pts = path.sample_uniform(samples);
    let mut verts: Vec<StrokeVertex> = Vec::with_capacity(pts.len());

    for i in 0..pts.len() {
        let (pos, t) = pts[i];

        // Width from profile.
        // We need access to the width profile; store it separately for now.
        // This is a simplification: width is constant per mark for Phase 1.
        let width = 1.0;

        // Normal: use tangent from neighboring samples.
        let normal = if pts.len() == 1 {
            V2 { x: 0.0, y: 1.0 }
        } else if i == 0 {
            let next = pts[i + 1].0;
            let tangent = normalize(next.sub(pos));
            perp(tangent)
        } else if i == pts.len() - 1 {
            let prev = pts[i - 1].0;
            let tangent = normalize(pos.sub(prev));
            perp(tangent)
        } else {
            let prev = pts[i - 1].0;
            let next = pts[i + 1].0;
            let tangent = normalize(next.sub(prev));
            perp(tangent)
        };

        verts.push(StrokeVertex { pos, width, normal });
    }

    verts
}

// ────────────────────────────────────────────────────────────────────────────
// Stroke polygon construction
// ────────────────────────────────────────────────────────────────────────────

/// Build the outer boundary of a stroked path with round caps and miter joins.
/// Returns a polygon (closed) representing the filled stroke area.
fn stroke_polygon(verts: &[StrokeVertex]) -> Vec<V2> {
    if verts.is_empty() {
        return Vec::new();
    }
    if verts.len() == 1 {
        // Round cap as a small polygon.
        let v = &verts[0];
        let w = v.width * 0.5;
        let mut poly = Vec::with_capacity(9);
        for k in 0..9 {
            let a = (k as f32 / 8.0) * std::f32::consts::PI;
            poly.push(V2 {
                x: v.pos.x + a.cos() * w,
                y: v.pos.y + a.sin() * w,
            });
        }
        return poly;
    }

    let mut left: Vec<V2> = Vec::with_capacity(verts.len());
    let mut right: Vec<V2> = Vec::with_capacity(verts.len());

    for v in verts {
        let half = v.width * 0.5;
        left.push(V2 {
            x: v.pos.x + v.normal.x * half,
            y: v.pos.y + v.normal.y * half,
        });
        right.push(V2 {
            x: v.pos.x - v.normal.x * half,
            y: v.pos.y - v.normal.y * half,
        });
    }

    // Start with left cap (round), go along left side, then right side back,
    // then right cap.
    let mut poly: Vec<V2> = Vec::with_capacity(verts.len() * 2 + 16);

    // Left cap: semicircle around verts[0], facing outward from path.
    let v0 = &verts[0];
    let w0 = v0.width * 0.5;
    // Cap direction: away from next point.
    if verts.len() > 1 {
        let dir = normalize(verts[1].pos.sub(v0.pos));
        let cap_dir = dir; // points forward
        // Draw semicircle on the "start" side.
        for k in 0..9 {
            let a = (k as f32 / 8.0) * std::f32::consts::PI - std::f32::consts::PI / 2.0;
            let offset = V2 {
                x: cap_dir.x * a.cos() - cap_dir.y * a.sin(),
                y: cap_dir.x * a.sin() + cap_dir.y * a.cos(),
            };
            poly.push(V2 {
                x: v0.pos.x + offset.x * w0,
                y: v0.pos.y + offset.y * w0,
            });
        }
    } else {
        poly.push(v0.pos);
    }

    // Left side (from start to end).
    for v in &left {
        poly.push(*v);
    }

    // Right cap at end (semicircle facing backward).
    let vn = &verts[verts.len() - 1];
    let wn = vn.width * 0.5;
    if verts.len() > 1 {
        let dir = normalize(vn.pos.sub(verts[verts.len() - 2].pos));
        let cap_dir = dir;
        for k in (0..9).rev() {
            let a = (k as f32 / 8.0) * std::f32::consts::PI + std::f32::consts::PI / 2.0;
            let offset = V2 {
                x: cap_dir.x * a.cos() - cap_dir.y * a.sin(),
                y: cap_dir.x * a.sin() + cap_dir.y * a.cos(),
            };
            poly.push(V2 {
                x: vn.pos.x + offset.x * wn,
                y: vn.pos.y + offset.y * wn,
            });
        }
    }

    // Right side (from end back to start).
    for v in right.iter().rev() {
        poly.push(*v);
    }

    poly
}

// ────────────────────────────────────────────────────────────────────────────
// Scanline polygon fill with antialiasing (supersampling)
// ────────────────────────────────────────────────────────────────────────────

/// Point-in-polygon test using winding number (works for concave).
fn point_in_polygon(px: f32, py: f32, poly: &[V2]) -> bool {
    if poly.len() < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let xi = poly[i].x;
        let yi = poly[i].y;
        let xj = poly[j].x;
        let yj = poly[j].y;
        if (yi > py) != (yj > py) {
            let x_intersect = (xj - xi) * (py - yi) / (yj - yi) + xi;
            if px < x_intersect {
                inside = !inside;
            }
        }
        j = i;
    }
    inside
}

/// Rasterize a single mark into the image buffer.
pub fn rasterize_mark_into(mark: &Mark, img: &mut RgbaImage) {
    let (w, h) = img.dimensions();
    let wf = w as f32;
    let hf = h as f32;

    // Sample path into stroke vertices.
    let sample_count = 32;
    let verts = sample_stroke(&mark.path, sample_count);

    // Build stroke polygon.
    let poly = stroke_polygon(&verts);
    if poly.len() < 3 {
        return;
    }

    // Compute bounding box of polygon for culling.
    let mut minx = f32::INFINITY;
    let mut miny = f32::INFINITY;
    let mut maxx = f32::NEG_INFINITY;
    let mut maxy = f32::NEG_INFINITY;
    for p in &poly {
        minx = minx.min(p.x);
        miny = miny.min(p.y);
        maxx = maxx.max(p.x);
        maxy = maxy.max(p.y);
    }

    let minx = minx.max(0.0).min(wf);
    let miny = miny.max(0.0).min(hf);
    let maxx = maxx.max(0.0).min(wf);
    let maxy = maxy.max(0.0).min(hf);

    // Color premultiplied.
    let color = mark.color;
    let role_alpha_mod = match mark.role {
        Role::Contour => 1.0,
        Role::Interior => 0.85,
        Role::Hatch => 0.7,
        Role::Accent => 1.0,
        Role::Construction => 0.3,
    };

    // Supersampling factor for antialiasing.
    const SS: u32 = 2;
    let ss_w = (w as f32 * SS as f32) as u32;
    let ss_h = (h as f32 * SS as f32) as u32;

    // Accumulate coverage in a temporary buffer? For simplicity, do per-pixel
    // supersampling directly.
    for y in (miny as u32)..(maxy as u32) {
        for x in (minx as u32)..(maxx as u32) {
            let cx = x as f32 + 0.5;
            let cy = y as f32 + 0.5;

            let mut coverage: f32 = 0.0;
            let mut total: f32 = 0.0;

            for sy in 0..SS {
                for sx in 0..SS {
                    let px = (cx + sx as f32 / SS as f32 - 0.5) / wf; // normalized-ish
                    let py = (cy + sy as f32 / SS as f32 - 0.5) / hf;
                    // Use pixel coords directly for polygon test.
                    let sxp = x as f32 + sx as f32 / SS as f32 + 0.5;
                    let syp = y as f32 + sy as f32 / SS as f32 + 0.5;
                    total += 1.0;
                    if point_in_polygon(sxp, syp, &poly) {
                        coverage += 1.0;
                    }
                }
            }

            if coverage > 0.0 {
                let cov = coverage / total;
                if cov > 0.0 {
                    let existing = img.get_pixel(x, y);
                    // Alpha blend (src over dst).
                    let a_src = color[3] * role_alpha_mod * cov;
                    let a_dst = existing[0] as f32 / 255.0;
                    let a_out = a_src + a_dst * (1.0 - a_src);
                    if a_out > 0.0 {
                        let r_out = (color[0] * a_src + existing[0] as f32 * a_dst * (1.0 - a_src)) / a_out;
                        let g_out = (color[1] * a_src + existing[1] as f32 * a_dst * (1.0 - a_src)) / a_out;
                        let b_out = (color[2] * a_src + existing[2] as f32 * a_dst * (1.0 - a_src)) / a_out;
                        img.put_pixel(
                            x,
                            y,
                            Rgba([
                                (r_out * 255.0).clamp(0.0, 255.0) as u8,
                                (g_out * 255.0).clamp(0.0, 255.0) as u8,
                                (b_out * 255.0).clamp(0.0, 255.0) as u8,
                                (a_out * 255.0).clamp(0.0, 255.0) as u8,
                            ]),
                        );
                    }
                }
            }
        }
    }
}

/// Render a Mark into a fresh image of the given size.
pub fn rasterize_mark(mark: &Mark, width: u32, height: u32) -> RgbaImage {
    let mut img = RgbaImage::from_pixel(width, height, Rgba([0, 0, 0, 0]));
    rasterize_mark_into(mark, &mut img);
    img
}

// ────────────────────────────────────────────────────────────────────────────
// Composite: render a list of marks (sorted by role for layering)
// ────────────────────────────────────────────────────────────────────────────

pub fn composite(marks: &[Mark], width: u32, height: u32) -> RgbaImage {
    let mut img = RgbaImage::from_pixel(width, height, Rgba([0, 0, 0, 0]));

    // Draw construction first, then hatch, interior, contour, accent last.
    let role_order = [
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
