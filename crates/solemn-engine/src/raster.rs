//! Shared rasterization routines used by both the document (live painting)
//! and render_png (PNG export). Keeps the two paths identical.
//!
//! Variable-width stroke pipeline:
//!   Stroke → tessellate_stroke() (tess.rs) → indexed triangle mesh
//!   → rasterize_mesh() (this file) → anti-aliased filled triangles.
//! Polygon fill (even-odd scanline) for solid shapes is also here.

use image::{ImageBuffer, Rgba, RgbaImage};
use crate::comic::BlendMode;
use crate::tess::{Mesh, Tri, Vtx};

pub fn set_px(img: &mut RgbaImage, x: i32, y: i32, c: Rgba<u8>) {
    let (iw, ih) = img.dimensions();
    if x < 0 || y < 0 || x >= iw as i32 || y >= ih as i32 {
        return;
    }
    img.put_pixel(x as u32, y as u32, c);
}

pub fn draw_line_px(
    img: &mut RgbaImage,
    mut x0: i32,
    mut y0: i32,
    x1: i32,
    y1: i32,
    w: i32,
    c: Rgba<u8>,
    mode: BlendMode,
    opacity: f32,
) {
    let dx = (x1 - x0).abs();
    let dy = (y1 - y0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx - dy;
    loop {
        for dy2 in -w..=w {
            for dx2 in -w..=w {
                let x = x0 + dx2;
                let y = y0 + dy2;
                let (iw, ih) = img.dimensions();
                if x < 0 || y < 0 || x >= iw as i32 || y >= ih as i32 {
                    continue;
                }
                let existing = img.get_pixel(x as u32, y as u32);
                // Blend existing over the new stroke color (dst=existing, src=c)
                let out = mode.blend(
                    [
                        c[0] as f32 / 255.0,
                        c[1] as f32 / 255.0,
                        c[2] as f32 / 255.0,
                        c[3] as f32 / 255.0,
                    ],
                    [
                        existing[0] as f32 / 255.0,
                        existing[1] as f32 / 255.0,
                        existing[2] as f32 / 255.0,
                        existing[3] as f32 / 255.0,
                    ],
                    opacity,
                );
                img.put_pixel(
                    x as u32,
                    y as u32,
                    Rgba([
                        (out[0] * 255.0).round().clamp(0.0, 255.0) as u8,
                        (out[1] * 255.0).round().clamp(0.0, 255.0) as u8,
                        (out[2] * 255.0).round().clamp(0.0, 255.0) as u8,
                        (out[3] * 255.0).round().clamp(0.0, 255.0) as u8,
                    ]),
                );
            }
        }
        if x0 == x1 && y0 == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 > -dy {
            err -= dy;
            x0 += sx;
        }
        if e2 < dx {
            err += dx;
            y0 += sy;
        }
    }
}

pub fn rasterize_stroke(
    img: &mut RgbaImage,
    stroke: &crate::stroke::Stroke,
    mode: BlendMode,
    opacity: f32,
) {
    let mesh = crate::tess::tessellate_stroke(stroke);
    if mesh.vtx.is_empty() {
        return;
    }
    let c = Rgba([
        (stroke.color[0].clamp(0.0, 1.0) * 255.0) as u8,
        (stroke.color[1].clamp(0.0, 1.0) * 255.0) as u8,
        (stroke.color[2].clamp(0.0, 1.0) * 255.0) as u8,
        (stroke.color[3].clamp(0.0, 1.0) * 255.0) as u8,
    ]);
    rasterize_mesh(img, &mesh, c, mode, opacity);
}

pub fn new_blank_raster(width: u32, height: u32) -> RgbaImage {
    ImageBuffer::from_pixel(width, height, Rgba([0, 0, 0, 0]))
}

// ────────────────────────────────────────────────────────────────────
// Triangle rasterizer — anti-aliased edge-function fill.
//
// Each triangle is rasterized by testing pixel centers against the three
// edge functions. Fully-inside pixels get full coverage; pixels in the
// one-pixel edge fringe get analytical coverage via a 3×3 subsample.
// This gives clean variable-width strokes with smooth joins and caps.
// ────────────────────────────────────────────────────────────────────

fn edge_fn(a: [f32; 2], b: [f32; 2], p: [f32; 2]) -> f32 {
    (p[0] - a[0]) * (b[1] - a[1]) - (p[1] - a[1]) * (b[0] - a[0])
}

/// Coverage for a point near a triangle edge: subsample a 3×3 grid around
/// the pixel center and return the fraction of subsamples inside the
/// triangle (same-sign edge functions on all three edges).
fn tri_coverage(v: [[f32; 2]; 3], px: f32, py: f32) -> f32 {
    let mut inside = 0u32;
    const S: i32 = 3;
    for sy in 0..S {
        for sx in 0..S {
            let fx = px + (sx as f32 - 1.0) / 3.0;
            let fy = py + (sy as f32 - 1.0) / 3.0;
            let p = [fx, fy];
            let e0 = edge_fn(v[0], v[1], p);
            let e1 = edge_fn(v[1], v[2], p);
            let e2 = edge_fn(v[2], v[0], p);
            let in_tri = (e0 >= 0.0 && e1 >= 0.0 && e2 >= 0.0)
                || (e0 <= 0.0 && e1 <= 0.0 && e2 <= 0.0);
            if in_tri { inside += 1; }
        }
    }
    inside as f32 / (S * S) as f32
}

/// Fill one triangle into `img` with solid `color`, applying `mode` and
/// `opacity`. Anti-aliased edges via edge-function + subsample coverage.
fn rasterize_triangle(
    img: &mut RgbaImage,
    v: [[f32; 2]; 3],
    color: Rgba<u8>,
    mode: BlendMode,
    opacity: f32,
) {
    let (iw, ih) = img.dimensions();
    let min_x = v[0][0].min(v[1][0]).min(v[2][0]).floor() as i32;
    let max_x = v[0][0].max(v[1][0]).max(v[2][0]).ceil() as i32;
    let min_y = v[0][1].min(v[1][1]).min(v[2][1]).floor() as i32;
    let max_y = v[0][1].max(v[1][1]).max(v[2][1]).ceil() as i32;

    let min_x = min_x.max(0);
    let max_x = max_x.min(iw as i32 - 1);
    let min_y = min_y.max(0);
    let max_y = max_y.min(ih as i32 - 1);
    if min_x > max_x || min_y > max_y {
        return;
    }

    let src = [
        color[0] as f32 / 255.0,
        color[1] as f32 / 255.0,
        color[2] as f32 / 255.0,
        color[3] as f32 / 255.0,
    ];
    let a = opacity.clamp(0.0, 1.0);

    for y in min_y..=max_y {
        let py = y as f32 + 0.5;
        for x in min_x..=max_x {
            let px = x as f32 + 0.5;
            let p = [px, py];

            let e0 = edge_fn(v[0], v[1], p);
            let e1 = edge_fn(v[1], v[2], p);
            let e2 = edge_fn(v[2], v[0], p);

            let coverage = if (e0 >= 0.0 && e1 >= 0.0 && e2 >= 0.0)
                || (e0 <= 0.0 && e1 <= 0.0 && e2 <= 0.0)
            {
                // Fully inside — but still need to check if we're in the
                // fringe for AA. Use subsample only when near any edge.
                if e0.abs() < 1.0 || e1.abs() < 1.0 || e2.abs() < 1.0 {
                    tri_coverage(v, px, py)
                } else {
                    1.0
                }
            } else if e0 < -1.0 || e1 < -1.0 || e2 < -1.0 {
                0.0
            } else {
                tri_coverage(v, px, py)
            };

            if coverage <= 0.0 {
                continue;
            }

            let existing = img.get_pixel(x as u32, y as u32);
            let dst = [
                existing[0] as f32 / 255.0,
                existing[1] as f32 / 255.0,
                existing[2] as f32 / 255.0,
                existing[3] as f32 / 255.0,
            ];
            let blended = mode.blend(src, dst, a * coverage);
            let out = Rgba([
                (blended[0] * 255.0).round().clamp(0.0, 255.0) as u8,
                (blended[1] * 255.0).round().clamp(0.0, 255.0) as u8,
                (blended[2] * 255.0).round().clamp(0.0, 255.0) as u8,
                (blended[3] * 255.0).round().clamp(0.0, 255.0) as u8,
            ]);
            img.put_pixel(x as u32, y as u32, out);
        }
    }
}

/// Rasterize an entire indexed triangle mesh as solid filled geometry.
pub fn rasterize_mesh(
    img: &mut RgbaImage,
    mesh: &Mesh,
    color: Rgba<u8>,
    mode: BlendMode,
    opacity: f32,
) {
    for tri in &mesh.tri {
        let v0 = mesh.vtx[tri.a as usize].pos;
        let v1 = mesh.vtx[tri.b as usize].pos;
        let v2 = mesh.vtx[tri.c as usize].pos;
        rasterize_triangle(img, [v0, v1, v2], color, mode, opacity);
    }
}

// ────────────────────────────────────────────────────────────────────
// Polygon fill — even-odd scanline for solid shapes (fills, screentone
// masks, figure flats). Vertices in page units; `scale` maps to pixels.
// ────────────────────────────────────────────────────────────────────

/// Scan-convert a polygon (even-odd fill) into `img`. `verts` are in page
/// space; `origin`/`zoom` map page → screen pixels (egui convention).
pub fn rasterize_polygon(
    img: &mut RgbaImage,
    verts: &[[f32; 2]],
    origin_x: f32,
    origin_y: f32,
    zoom: f32,
    color: Rgba<u8>,
    mode: BlendMode,
    opacity: f32,
) {
    if verts.len() < 3 {
        return;
    }
    let (iw, ih) = img.dimensions();

    // Convert to screen pixels.
    let pts: Vec<[f32; 2]> = verts
        .iter()
        .map(|v| [(v[0] + origin_x) * zoom, (v[1] + origin_y) * zoom])
        .collect();

    let min_y = pts.iter().map(|p| p[1]).fold(f32::INFINITY, f32::min).floor() as i32;
    let max_y = pts.iter().map(|p| p[1]).fold(f32::INFINITY, f32::max).ceil() as i32;
    let min_y = min_y.max(0);
    let max_y = max_y.min(ih as i32 - 1);
    if min_y > max_y {
        return;
    }

    let src = [
        color[0] as f32 / 255.0,
        color[1] as f32 / 255.0,
        color[2] as f32 / 255.0,
        color[3] as f32 / 255.0,
    ];
    let a = opacity.clamp(0.0, 1.0);

    for y in min_y..=max_y {
        let py = y as f32 + 0.5;
        let mut xs: Vec<f32> = Vec::new();
        let n = pts.len();
        for i in 0..n {
            let a_p = pts[i];
            let b_p = pts[(i + 1) % n];
            let (y0, y1) = if a_p[1] <= b_p[1] { (a_p, b_p) } else { (b_p, a_p) };
            if py > y0[1] && py <= y1[1] {
                let t = (py - y0[1]) / (y1[1] - y0[1]).max(1e-6);
                xs.push(y0[0] + t * (y1[0] - y0[0]));
            }
        }
        xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        for pair in xs.windows(2).step_by(2) {
            let x0 = pair[0].ceil() as i32;
            let x1 = pair[1].floor() as i32;
            if x0 > x1 {
                continue;
            }
            let x0 = x0.max(0);
            let x1 = x1.min(iw as i32 - 1);
            for x in x0..=x1 {
                let existing = img.get_pixel(x as u32, y as u32);
                let dst = [
                    existing[0] as f32 / 255.0,
                    existing[1] as f32 / 255.0,
                    existing[2] as f32 / 255.0,
                    existing[3] as f32 / 255.0,
                ];
                let blended = mode.blend(src, dst, a);
                img.put_pixel(
                    x as u32,
                    y as u32,
                    Rgba([
                        (blended[0] * 255.0).round().clamp(0.0, 255.0) as u8,
                        (blended[1] * 255.0).round().clamp(0.0, 255.0) as u8,
                        (blended[2] * 255.0).round().clamp(0.0, 255.0) as u8,
                        (blended[3] * 255.0).round().clamp(0.0, 255.0) as u8,
                    ]),
                );
            }
        }
    }
}

