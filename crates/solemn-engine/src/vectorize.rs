//! Image → Vector Path conversion (Drawing-Algorithm approach).
//!
//! Takes a raster image, finds dark-pixel contours, simplifies them into
//! polylines via Ramer-Douglas-Peucker, detects primitive shapes (line,
//! ellipse, polyline), and outputs kernel `Op`s that can be applied to a
//! Document and rendered through the normal pipeline.

use image::GrayImage;
use serde::{Deserialize, Serialize};
use crate::kernel::document::{Document, MarkId, StyledMark};
use crate::kernel::Op;
use crate::stroke::{BrushType, Point, Stroke};
use std::collections::{HashMap, HashSet};

/// Largest image dimension fed into flood-fill contour tracing. Larger
/// photos are downscaled (aspect preserved) so vectorization and mark
/// rendering stay responsive on ordinary hardware.
pub const DEFAULT_MAX_DIM: u32 = 1024;

/// Connected components smaller than this many pixels are treated as noise
/// and dropped. Keeps JPEG grain from producing thousands of specks.
pub const MIN_COMPONENT_PIXELS: usize = 12;

/// Hard cap on emitted marks, largest components first, so a busy photo
/// cannot flood the canvas with tens of thousands of strokes.
pub const MAX_MARKS: usize = 2000;

/// Drawing style presets for redrawing vectorized images.
///
/// Each preset defines brush, width, taper, jitter, fill, and color so the
/// same vector geometry can be re-rendered as manga ink, pencil sketch,
/// technical blueprint, or halftone screentone.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum StylePreset {
    /// High-contrast black ink, tapered, manga/comic line art.
    MangaInk,
    /// Soft graphite pencil, variable width, light jitter.
    PencilSketch,
    /// Clean technical drawing, constant width, no taper, blue-gray.
    TechnicalBlueprint,
    /// Halftone screentone dots, light gray, for manga shading.
    Screentone,
    /// Rough marker, bold, slight jitter.
    MarkerRough,
}

/// Apply a style preset to an Op, returning a new Op with style parameters
/// set according to the preset. Geometry is preserved; only stroke style
/// changes.
pub fn apply_style_preset(op: &Op, preset: StylePreset) -> Op {
    let base_color = [0.07, 0.09, 0.12, 1.0]; // ink black
    match preset {
        StylePreset::MangaInk => match op {
            Op::Line { from, to, .. } => Op::Line {
                from: *from,
                to: *to,
                color: base_color,
                width: 2.8,
                brush: "ink".to_string(),
                taper: true,
            },
            Op::Polyline { points, closed, .. } => Op::Polyline {
                points: points.clone(),
                closed: *closed,
                color: base_color,
                width: 2.8,
                brush: "ink".to_string(),
                taper: false,
                smooth: false,
            },
            Op::Ellipse { center, radius, rotation, .. } => Op::Ellipse {
                center: *center,
                radius: *radius,
                rotation: *rotation,
                color: base_color,
                width: 2.2,
                brush: "ink".to_string(),
                filled: false,
            },
            Op::Arc { center, radius, start_deg, end_deg, .. } => Op::Arc {
                center: *center,
                radius: *radius,
                start_deg: *start_deg,
                end_deg: *end_deg,
                color: base_color,
                width: 2.2,
                taper: true,
            },
            Op::Bezier { p0, p1, p2, p3, .. } => Op::Bezier {
                p0: *p0,
                p1: *p1,
                p2: *p2,
                p3: *p3,
                color: base_color,
                width: 2.6,
                brush: "ink".to_string(),
                taper: true,
            },
            Op::Hatch { polygon, angle, spacing, .. } => Op::Hatch {
                polygon: polygon.clone(),
                angle: *angle,
                spacing: *spacing * 0.8,
                color: base_color,
                width: 1.0,
                jitter: 0.1,
                cross: false,
            },
            Op::Stipple { polygon, spacing, radius, .. } => Op::Stipple {
                polygon: polygon.clone(),
                spacing: *spacing,
                radius: *radius,
                color: base_color,
            },
            Op::Burst { center, inner, outer, rays, .. } => Op::Burst {
                center: *center,
                inner: *inner,
                outer: *outer,
                rays: *rays,
                width: 1.4,
                color: base_color,
                jitter: 0.2,
            },
            Op::Figure { x, y, height, pose, construction, ink, head_only, color, head_radius } => {
                Op::Figure {
                    x: *x, y: *y, height: *height,
                    pose: pose.clone(),
                    construction: *construction,
                    ink: *ink,
                    head_only: *head_only,
                    color: base_color,
                    head_radius: *head_radius,
                }
            }
            Op::FigureFlats { x, y, height, pose, color, legs_color, lens_color } => {
                Op::FigureFlats {
                    x: *x, y: *y, height: *height,
                    pose: pose.clone(),
                    color: base_color,
                    legs_color: legs_color.map(|c| c.clone()),
                    lens_color: lens_color.map(|c| c.clone()),
                }
            }
            Op::Skeleton { joints, construction, ink, head_only, color, head_radius } => {
                Op::Skeleton {
                    joints: joints.clone(),
                    construction: *construction,
                    ink: *ink,
                    head_only: *head_only,
                    color: base_color,
                    head_radius: *head_radius,
                }
            }
            Op::Stroke { .. } => op.clone(),
            _ => op.clone(),
        },
        StylePreset::PencilSketch => match op {
            Op::Line { from, to, .. } => Op::Line {
                from: *from,
                to: *to,
                color: [0.3, 0.3, 0.3, 0.85],
                width: 1.4,
                brush: "pencil".to_string(),
                taper: true,
            },
            Op::Polyline { points, closed, .. } => Op::Polyline {
                points: points.clone(),
                closed: *closed,
                color: [0.3, 0.3, 0.3, 0.85],
                width: 1.2,
                brush: "pencil".to_string(),
                taper: true,
                smooth: false,
            },
            Op::Ellipse { center, radius, rotation, .. } => Op::Ellipse {
                center: *center,
                radius: *radius,
                rotation: *rotation,
                color: [0.3, 0.3, 0.3, 0.85],
                width: 1.0,
                brush: "pencil".to_string(),
                filled: false,
            },
            Op::Arc { center, radius, start_deg, end_deg, .. } => Op::Arc {
                center: *center,
                radius: *radius,
                start_deg: *start_deg,
                end_deg: *end_deg,
                color: [0.3, 0.3, 0.3, 0.85],
                width: 1.0,
                taper: true,
            },
            Op::Bezier { p0, p1, p2, p3, .. } => Op::Bezier {
                p0: *p0,
                p1: *p1,
                p2: *p2,
                p3: *p3,
                color: [0.3, 0.3, 0.3, 0.85],
                width: 1.2,
                brush: "pencil".to_string(),
                taper: true,
            },
            Op::Hatch { polygon, angle, spacing, .. } => Op::Hatch {
                polygon: polygon.clone(),
                angle: *angle,
                spacing: *spacing * 1.4,
                color: [0.4, 0.4, 0.4, 0.6],
                width: 0.8,
                jitter: 0.3,
                cross: true,
            },
            Op::Stipple { polygon, spacing, radius, .. } => Op::Stipple {
                polygon: polygon.clone(),
                spacing: *spacing * 0.7,
                radius: *radius * 0.8,
                color: [0.3, 0.3, 0.3, 0.7],
            },
            Op::Burst { center, inner, outer, rays, .. } => Op::Burst {
                center: *center,
                inner: *inner,
                outer: *outer,
                rays: *rays,
                width: 1.0,
                color: [0.3, 0.3, 0.3, 0.85],
                jitter: 0.4,
            },
            Op::Figure { x, y, height, pose, construction, ink, head_only, color, head_radius } => {
                Op::Figure {
                    x: *x, y: *y, height: *height,
                    pose: pose.clone(),
                    construction: *construction,
                    ink: *ink,
                    head_only: *head_only,
                    color: [0.3, 0.3, 0.3, 0.85],
                    head_radius: *head_radius,
                }
            }
            Op::FigureFlats { x, y, height, pose, color, legs_color, lens_color } => {
                Op::FigureFlats {
                    x: *x, y: *y, height: *height,
                    pose: pose.clone(),
                    color: [0.3, 0.3, 0.3, 0.85],
                    legs_color: legs_color.map(|c| c.clone()),
                    lens_color: lens_color.map(|c| c.clone()),
                }
            }
            Op::Skeleton { joints, construction, ink, head_only, color, head_radius } => {
                Op::Skeleton {
                    joints: joints.clone(),
                    construction: *construction,
                    ink: *ink,
                    head_only: *head_only,
                    color: [0.3, 0.3, 0.3, 0.85],
                    head_radius: *head_radius,
                }
            }
            Op::Stroke { .. } => op.clone(),
            _ => op.clone(),
        },
        StylePreset::TechnicalBlueprint => match op {
            Op::Line { from, to, .. } => Op::Line {
                from: *from,
                to: *to,
                color: [0.2, 0.4, 0.6, 1.0],
                width: 1.0,
                brush: "ink".to_string(),
                taper: false,
            },
            Op::Polyline { points, closed, .. } => Op::Polyline {
                points: points.clone(),
                closed: *closed,
                color: [0.2, 0.4, 0.6, 1.0],
                width: 1.0,
                brush: "ink".to_string(),
                taper: false,
                smooth: false,
            },
            Op::Ellipse { center, radius, rotation, .. } => Op::Ellipse {
                center: *center,
                radius: *radius,
                rotation: *rotation,
                color: [0.2, 0.4, 0.6, 1.0],
                width: 1.0,
                brush: "ink".to_string(),
                filled: false,
            },
            Op::Arc { center, radius, start_deg, end_deg, .. } => Op::Arc {
                center: *center,
                radius: *radius,
                start_deg: *start_deg,
                end_deg: *end_deg,
                color: [0.2, 0.4, 0.6, 1.0],
                width: 1.0,
                taper: false,
            },
            Op::Bezier { p0, p1, p2, p3, .. } => Op::Bezier {
                p0: *p0,
                p1: *p1,
                p2: *p2,
                p3: *p3,
                color: [0.2, 0.4, 0.6, 1.0],
                width: 1.0,
                brush: "ink".to_string(),
                taper: false,
            },
            Op::Hatch { polygon, angle, spacing, .. } => Op::Hatch {
                polygon: polygon.clone(),
                angle: 45.0,
                spacing: 8.0,
                color: [0.2, 0.4, 0.6, 0.5],
                width: 0.6,
                jitter: 0.0,
                cross: true,
            },
            Op::Stipple { polygon, spacing, radius, .. } => Op::Stipple {
                polygon: polygon.clone(),
                spacing: *spacing * 1.5,
                radius: *radius * 0.6,
                color: [0.2, 0.4, 0.6, 0.5],
            },
            Op::Burst { center, inner, outer, rays, .. } => Op::Burst {
                center: *center,
                inner: *inner,
                outer: *outer,
                rays: *rays,
                width: 0.8,
                color: [0.2, 0.4, 0.6, 1.0],
                jitter: 0.0,
            },
            Op::Figure { x, y, height, pose, construction, ink, head_only, color, head_radius } => {
                Op::Figure {
                    x: *x, y: *y, height: *height,
                    pose: pose.clone(),
                    construction: *construction,
                    ink: *ink,
                    head_only: *head_only,
                    color: [0.2, 0.4, 0.6, 1.0],
                    head_radius: *head_radius,
                }
            }
            Op::FigureFlats { x, y, height, pose, color, legs_color, lens_color } => {
                Op::FigureFlats {
                    x: *x, y: *y, height: *height,
                    pose: pose.clone(),
                    color: [0.2, 0.4, 0.6, 1.0],
                    legs_color: legs_color.map(|c| c.clone()),
                    lens_color: lens_color.map(|c| c.clone()),
                }
            }
            Op::Skeleton { joints, construction, ink, head_only, color, head_radius } => {
                Op::Skeleton {
                    joints: joints.clone(),
                    construction: *construction,
                    ink: *ink,
                    head_only: *head_only,
                    color: [0.2, 0.4, 0.6, 1.0],
                    head_radius: *head_radius,
                }
            }
            Op::Stroke { .. } => op.clone(),
            _ => op.clone(),
        },
        StylePreset::Screentone => match op {
            Op::Ellipse { center, radius, .. } => Op::Ellipse {
                center: *center,
                radius: [radius[0] * 1.1, radius[1] * 1.1],
                rotation: 0.0,
                color: [0.5, 0.5, 0.5, 0.4],
                width: 0.0,
                brush: "ink".to_string(),
                filled: true,
            },
            Op::Polyline { points, closed, .. } => Op::Hatch {
                polygon: points.clone(),
                angle: 30.0,
                spacing: 6.0,
                color: [0.5, 0.5, 0.5, 0.45],
                width: 0.8,
                jitter: 0.1,
                cross: false,
            },
            _ => op.clone(),
        },
        StylePreset::MarkerRough => match op {
            Op::Line { from, to, .. } => Op::Line {
                from: *from,
                to: *to,
                color: [0.1, 0.1, 0.1, 0.9],
                width: 3.0,
                brush: "marker".to_string(),
                taper: false,
            },
            Op::Polyline { points, closed, .. } => Op::Polyline {
                points: points.clone(),
                closed: *closed,
                color: [0.1, 0.1, 0.1, 0.9],
                width: 2.8,
                brush: "marker".to_string(),
                taper: false,
                smooth: false,
            },
            Op::Ellipse { center, radius, rotation, .. } => Op::Ellipse {
                center: *center,
                radius: *radius,
                rotation: *rotation,
                color: [0.1, 0.1, 0.1, 0.9],
                width: 2.5,
                brush: "marker".to_string(),
                filled: false,
            },
            Op::Arc { center, radius, start_deg, end_deg, .. } => Op::Arc {
                center: *center,
                radius: *radius,
                start_deg: *start_deg,
                end_deg: *end_deg,
                color: [0.1, 0.1, 0.1, 0.9],
                width: 2.5,
                taper: false,
            },
            Op::Bezier { p0, p1, p2, p3, .. } => Op::Bezier {
                p0: *p0,
                p1: *p1,
                p2: *p2,
                p3: *p3,
                color: [0.1, 0.1, 0.1, 0.9],
                width: 2.8,
                brush: "marker".to_string(),
                taper: false,
            },
            Op::Hatch { polygon, angle, spacing, .. } => Op::Hatch {
                polygon: polygon.clone(),
                angle: *angle,
                spacing: *spacing * 1.2,
                color: [0.1, 0.1, 0.1, 0.7],
                width: 1.2,
                jitter: 0.25,
                cross: false,
            },
            Op::Stipple { polygon, spacing, radius, .. } => Op::Stipple {
                polygon: polygon.clone(),
                spacing: *spacing * 0.9,
                radius: *radius * 1.1,
                color: [0.1, 0.1, 0.1, 0.8],
            },
            Op::Burst { center, inner, outer, rays, .. } => Op::Burst {
                center: *center,
                inner: *inner,
                outer: *outer,
                rays: *rays,
                width: 2.2,
                color: [0.1, 0.1, 0.1, 0.9],
                jitter: 0.3,
            },
            Op::Figure { x, y, height, pose, construction, ink, head_only, color, head_radius } => {
                Op::Figure {
                    x: *x, y: *y, height: *height,
                    pose: pose.clone(),
                    construction: *construction,
                    ink: *ink,
                    head_only: *head_only,
                    color: [0.1, 0.1, 0.1, 0.9],
                    head_radius: *head_radius,
                }
            }
            Op::FigureFlats { x, y, height, pose, color, legs_color, lens_color } => {
                Op::FigureFlats {
                    x: *x, y: *y, height: *height,
                    pose: pose.clone(),
                    color: [0.1, 0.1, 0.1, 0.9],
                    legs_color: legs_color.map(|c| c.clone()),
                    lens_color: lens_color.map(|c| c.clone()),
                }
            }
            Op::Skeleton { joints, construction, ink, head_only, color, head_radius } => {
                Op::Skeleton {
                    joints: joints.clone(),
                    construction: *construction,
                    ink: *ink,
                    head_only: *head_only,
                    color: [0.1, 0.1, 0.1, 0.9],
                    head_radius: *head_radius,
                }
            }
            Op::Stroke { .. } => op.clone(),
            _ => op.clone(),
        },
    }
}

/// Convert an image to kernel `Op`s with a style preset applied.
pub fn image_to_styled_ops(
    path: &str,
    threshold: u8,
    epsilon: f32,
    preset: StylePreset,
) -> anyhow::Result<Vec<Op>> {
    let ops = image_to_ops(path, threshold, epsilon)?;
    Ok(ops.into_iter().map(|op| apply_style_preset(&op, preset)).collect())
}

/// Apply a style preset to all Ops in a Vec.
pub fn apply_style_to_ops(ops: &[Op], preset: StylePreset) -> Vec<Op> {
    ops.iter().map(|op| apply_style_preset(op, preset)).collect()
}

impl std::fmt::Display for StylePreset {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StylePreset::MangaInk => write!(f, "Manga Ink"),
            StylePreset::PencilSketch => write!(f, "Pencil Sketch"),
            StylePreset::TechnicalBlueprint => write!(f, "Technical Blueprint"),
            StylePreset::Screentone => write!(f, "Screentone"),
            StylePreset::MarkerRough => write!(f, "Marker Rough"),
        }
    }
}

/// Convert a grayscale image to a set of dark-pixel contours.
/// Returns a vector of polylines (each a Vec<(x, y)> in pixel space).
/// Uses flood-fill over connected dark pixels; suitable for line art
/// (sketches, diagrams, technical drawings).
pub fn image_to_contours(img: &GrayImage, threshold: u8) -> Vec<Vec<(f32, f32)>> {
    let (w, h) = img.dimensions();
    let mut visited = vec![false; (w * h) as usize];
    let mut contours: Vec<Vec<(f32, f32)>> = Vec::new();

    for y in 0..h {
        for x in 0..w {
            let idx = (y * w + x) as usize;
            if visited[idx] {
                continue;
            }
            let pixel = img.get_pixel(x, y);
            if pixel.0[0] > threshold {
                visited[idx] = true;
                continue;
            }
            // Dark pixel found — flood-fill to extract the connected component.
            let mut contour = Vec::new();
            let mut stack: Vec<(u32, u32)> = vec![(x, y)];
            visited[idx] = true;
            while let Some((cx, cy)) = stack.pop() {
                contour.push((cx as f32, cy as f32));
                for dy in 0..=1u32 {
                    for dx in 0..=1u32 {
                        if dx == 0 && dy == 0 {
                            continue;
                        }
                        let nx = cx.saturating_add(dx);
                        let ny = cy.saturating_add(dy);
                        if nx >= w || ny >= h {
                            continue;
                        }
                        let nidx = (ny * w + nx) as usize;
                        if visited[nidx] {
                            continue;
                        }
                        let npixel = img.get_pixel(nx, ny);
                        if npixel.0[0] <= threshold {
                            visited[nidx] = true;
                            stack.push((nx, ny));
                        }
                    }
                }
            }
            if contour.len() >= 2 {
                contours.push(contour);
            }
        }
    }
    contours
}

/// Ramer-Douglas-Peucker polyline simplification.
/// Reduces point count while preserving shape within `epsilon` tolerance.
pub fn rdp_simplify(points: &[(f32, f32)], epsilon: f32) -> Vec<(f32, f32)> {
    if points.len() < 3 {
        return points.to_vec();
    }
    let mut result = Vec::new();
    rdp_recursive(points, 0, points.len() - 1, epsilon, &mut result);
    result
}

fn rdp_recursive(
    points: &[(f32, f32)],
    start: usize,
    end: usize,
    epsilon: f32,
    out: &mut Vec<(f32, f32)>,
) {
    if end - start <= 1 {
        out.push(points[start]);
        out.push(points[end]);
        return;
    }
    let (start_p, end_p) = (points[start], points[end]);
    let mut max_dist = 0.0;
    let mut index = start;
    for i in (start + 1)..end {
        let d = point_line_distance(points[i], start_p, end_p);
        if d > max_dist {
            max_dist = d;
            index = i;
        }
    }
    if max_dist > epsilon {
        rdp_recursive(points, start, index, epsilon, out);
        rdp_recursive(points, index, end, epsilon, out);
    } else {
        out.push(start_p);
        out.push(end_p);
    }
}

/// Perpendicular distance from point p to line segment ab.
fn point_line_distance(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let abx = b.0 - a.0;
    let aby = b.1 - a.1;
    let apx = p.0 - a.0;
    let apy = p.1 - a.1;
    let ab_len_sq = abx * abx + aby * aby;
    if ab_len_sq == 0.0 {
        return ((apx * apx + apy * apy) as f64).sqrt() as f32;
    }
    let t = (apx * abx + apy * aby) / ab_len_sq;
    let t = t.clamp(0.0, 1.0);
    let closest_x = a.0 + t * abx;
    let closest_y = a.1 + t * aby;
    let dx = p.0 - closest_x;
    let dy = p.1 - closest_y;
    ((dx * dx + dy * dy) as f64).sqrt() as f32
}

/// Catmull-Rom smoothing: insert midpoints and fit a smooth curve through
/// the simplified polyline. Returns evenly-spaced points along the curve.
pub fn catmull_rom_smooth(points: &[(f32, f32)], samples_per_segment: usize) -> Vec<Point> {
    if points.is_empty() {
        return Vec::new();
    }
    if points.len() == 1 {
        return vec![Point::new(points[0].0, points[0].1)];
    }
    let mut out: Vec<Point> = Vec::new();
    let n = points.len();
    for i in 0..n.saturating_sub(1) {
        let p0 = points[i.saturating_sub(1).min(i)];
        let p1 = points[i];
        let p2 = points[i + 1];
        let p3 = points[(i + 2).min(n - 1)];
        for s in 0..=samples_per_segment {
            let t = s as f32 / samples_per_segment as f32;
            let x = catmull_rom(t, p0.0, p1.0, p2.0, p3.0);
            let y = catmull_rom(t, p0.1, p1.1, p2.1, p3.1);
            out.push(Point::new(x, y));
        }
    }
    // Ensure last point included.
    if let Some(last) = points.last() {
        out.push(Point::new(last.0, last.1));
    }
    out
}

fn catmull_rom(t: f32, p0: f32, p1: f32, p2: f32, p3: f32) -> f32 {
    let t2 = t * t;
    let t3 = t2 * t;
    0.5 * ((2.0 * p1)
        + (p2 - p0) * t
        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
        + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t3)
}

/// Detect the best-fitting primitive shape for a simplified contour.
///
/// Heuristics:
/// - If minor-axis variance is tiny relative to major-axis → `Op::Line`
/// - If points are roughly equidistant from a center → `Op::Ellipse`
/// - Otherwise → `Op::Polyline` (closed)
fn contour_to_op(contour: &[(f32, f32)]) -> Op {
    let n = contour.len();
    if n < 2 {
        return default_line([0.0, 0.0], [0.0, 0.0]);
    }

    // ── Centroid ──────────────────────────────────────────────
    let cx: f32 = contour.iter().map(|p| p.0).sum::<f32>() / n as f32;
    let cy: f32 = contour.iter().map(|p| p.1).sum::<f32>() / n as f32;

    // ── Covariance for PCA ────────────────────────────────────
    let mut cov_xx = 0.0f32;
    let mut cov_xy = 0.0f32;
    let mut cov_yy = 0.0f32;
    for &(x, y) in contour {
        let dx = x - cx;
        let dy = y - cy;
        cov_xx += dx * dx;
        cov_xy += dx * dy;
        cov_yy += dy * dy;
    }
    cov_xx /= n as f32;
    cov_xy /= n as f32;
    cov_yy /= n as f32;

    // Eigenvalues of 2x2 covariance matrix.
    let trace = cov_xx + cov_yy;
    let det = cov_xx * cov_yy - cov_xy * cov_xy;
    let disc = (trace * trace - 4.0 * det).max(0.0).sqrt();
    let lambda1 = (trace + disc) / 2.0; // major variance
    let lambda2 = (trace - disc) / 2.0; // minor variance

    let major_len = lambda1.sqrt();
    let minor_len = lambda2.sqrt();

    // ── Line test ─────────────────────────────────────────────
    if major_len > 0.0 && minor_len / major_len < 0.15 {
        // Major axis direction.
        let (dir_x, dir_y) = if cov_xy.abs() > 0.001 {
            let d = (cov_xy * cov_xy + (lambda1 - cov_xx) * (lambda1 - cov_xx)).sqrt();
            (cov_xy / d, (lambda1 - cov_xx) / d)
        } else {
            (1.0, 0.0)
        };

        let mut min_t = f32::INFINITY;
        let mut max_t = f32::NEG_INFINITY;
        let mut min_p = (0.0, 0.0);
        let mut max_p = (0.0, 0.0);
        for &(x, y) in contour {
            let t = (x - cx) * dir_x + (y - cy) * dir_y;
            if t < min_t {
                min_t = t;
                min_p = (x, y);
            }
            if t > max_t {
                max_t = t;
                max_p = (x, y);
            }
        }
        return default_line([min_p.0, min_p.1], [max_p.0, max_p.1]);
    }

    // ── Ellipse / circle test ─────────────────────────────────
    // If distances from center have low coefficient of variation,
    // the shape is roughly circular/elliptical.
    let mut dists: Vec<f32> = contour
        .iter()
        .map(|&(x, y)| ((x - cx).powi(2) + (y - cy).powi(2)).sqrt())
        .collect();
    dists.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let median_dist = dists[dists.len() / 2];

    if median_dist > 2.0 {
        let dist_cv = dists.iter().map(|d| (d - median_dist).abs()).sum::<f32>()
            / dists.len() as f32
            / median_dist;
        if dist_cv < 0.30 {
            let mut min_x = f32::INFINITY;
            let mut max_x = f32::NEG_INFINITY;
            let mut min_y = f32::INFINITY;
            let mut max_y = f32::NEG_INFINITY;
            for &(x, y) in contour {
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
            let rx = ((max_x - min_x) / 2.0).max(1.0);
            let ry = ((max_y - min_y) / 2.0).max(1.0);
            return Op::Ellipse {
                center: [cx, cy],
                radius: [rx, ry],
                rotation: 0.0,
                color: [0.07, 0.09, 0.12, 1.0],
                width: 2.0,
                brush: "ink".to_string(),
                filled: false,
            };
        }
    }

    // ── Fallback: closed polyline ─────────────────────────────
    let points: Vec<[f32; 2]> = contour.iter().map(|&(x, y)| [x, y]).collect();
    Op::Polyline {
        points,
        closed: true,
        color: [0.07, 0.09, 0.12, 1.0],
        width: 2.0,
        brush: "ink".to_string(),
        taper: true,
        smooth: false,
    }
}

fn default_line(from: [f32; 2], to: [f32; 2]) -> Op {
    Op::Line {
        from,
        to,
        color: [0.07, 0.09, 0.12, 1.0],
        width: 2.0,
        brush: "ink".to_string(),
        taper: true,
    }
}

/// Median luma of an image (sampled via a fixed stride for speed).
pub fn median_luma(img: &GrayImage) -> u8 {
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return 255;
    }
    let total = w as u64 * h as u64;
    let step = (total / 100_000).max(1);
    let mut hist = [0u64; 256];
    let mut count = 0u64;
    let mut idx = 0u64;
    for y in 0..h {
        for x in 0..w {
            idx += 1;
            if idx % step != 0 {
                continue;
            }
            let v = img.get_pixel(x, y).0[0] as usize;
            hist[v] += 1;
            count += 1;
        }
    }
    if count == 0 {
        return 255;
    }
    let half = count / 2;
    let mut acc = 0u64;
    for (v, &c) in hist.iter().enumerate() {
        acc += c;
        if acc >= half {
            return v as u8;
        }
    }
    255
}

/// Detect bright-on-dark images (median luma < 100) and return an inverted
/// copy so the foreground becomes the extracted marks. Handles fluorescence
/// microscopy, night photos, and negative scans with the same rule.
fn auto_polarity(img: &GrayImage) -> std::borrow::Cow<'_, GrayImage> {
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return std::borrow::Cow::Borrowed(img);
    }
    if median_luma(img) < 100 {
        let mut out = GrayImage::new(w, h);
        for y in 0..h {
            for x in 0..w {
                let v = img.get_pixel(x, y).0[0];
                out.put_pixel(x, y, image::Luma([255 - v]));
            }
        }
        std::borrow::Cow::Owned(out)
    } else {
        std::borrow::Cow::Borrowed(img)
    }
}

/// Convert a `GrayImage` to kernel `Op`s with shape detection.
pub fn gray_image_to_ops(
    img: &GrayImage,
    threshold: u8,
    epsilon: f32,
) -> Vec<Op> {
    // Fluorescence / night / negative-scan images are bright-on-dark. Detecting
    // the polarity and inverting keeps the foreground as the extracted marks.
    let working = auto_polarity(img);
    let mut contours = image_to_contours(&working, threshold);
    // Drop tiny specks (JPEG grain, anti-aliasing debris).
    contours.retain(|c| c.len() >= MIN_COMPONENT_PIXELS);
    // Keep the biggest components first, then cap so rendering stays sane.
    if contours.len() > MAX_MARKS {
        contours.sort_by(|a, b| b.len().cmp(&a.len()));
        contours.truncate(MAX_MARKS);
    }
    let mut ops = Vec::new();
    for contour in contours {
        if contour.len() < 2 {
            continue;
        }
        let simplified = rdp_simplify(&contour, epsilon);
        if simplified.len() < 2 {
            continue;
        }
        ops.push(contour_to_op(&simplified));
    }
    ops
}

/// Sobel edge-magnitude mask: strong-gradient pixels become black
/// (foreground), flat regions white. Feeding this to the contour tracer
/// yields line-art strokes instead of filled blobs — the difference between
/// a "posterized" look and something that reads as a drawing/sketch.
pub fn edge_mask(img: &GrayImage, edge_threshold: u8) -> GrayImage {
    let (w, h) = img.dimensions();
    let mut out = GrayImage::from_pixel(w, h, image::Luma([255u8]));
    if w < 3 || h < 3 {
        return out;
    }
    let t = edge_threshold as f32;
    let p = |xx: u32, yy: u32| img.get_pixel(xx, yy).0[0] as i32;
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let gx = -p(x - 1, y - 1) + p(x + 1, y - 1) - 2 * p(x - 1, y)
                + 2 * p(x + 1, y)
                - p(x - 1, y + 1)
                + p(x + 1, y + 1);
            let gy = -p(x - 1, y - 1) - 2 * p(x, y - 1) - p(x + 1, y - 1)
                + p(x - 1, y + 1)
                + 2 * p(x, y + 1)
                + p(x + 1, y + 1);
            let mag = ((gx * gx + gy * gy) as f32).sqrt() / 4.0;
            if mag >= t {
                out.put_pixel(x, y, image::Luma([0u8]));
            }
        }
    }
    out
}

/// Vectorize a grayscale image along its edges (line-art redraw).
pub fn gray_image_to_edge_ops(img: &GrayImage, edge_threshold: u8, epsilon: f32) -> Vec<Op> {
    let mask = edge_mask(img, edge_threshold);
    gray_image_to_ops(&mask, 128, epsilon)
}

/// Load an image file and vectorize it as edge strokes.
pub fn image_to_edge_ops(path: &str, edge_threshold: u8, epsilon: f32) -> anyhow::Result<Vec<Op>> {
    let img = load_gray_normalized(path, DEFAULT_MAX_DIM)?;
    Ok(gray_image_to_edge_ops(&img, edge_threshold, epsilon))
}

// ── Skeleton line-art tracing ────────────────────────────────────────────
//
// The flood-fill contour tracer treats a stroke as an unordered point cloud,
// which shatters thin lines and bends curves into diagonals. For line art and
// sketches the correct approach is: binarize → thin to a 1px skeleton → trace
// ordered paths → simplify. These functions do exactly that.

/// Binary mask: 1 where luma <= threshold (foreground ink).
fn binarize_dark(img: &GrayImage, threshold: u8) -> Vec<u8> {
    let (w, h) = img.dimensions();
    let mut bin = vec![0u8; (w * h) as usize];
    for (i, p) in img.pixels().enumerate() {
        if p.0[0] <= threshold {
            bin[i] = 1;
        }
    }
    bin
}

/// Otsu's method: choose the threshold that maximizes between-class variance.
/// Far more robust than a fixed 128 on arbitrary uploads (dim scans, bright
/// phone photos, coloured backgrounds that were flattened to gray).
pub fn otsu_threshold(img: &GrayImage) -> u8 {
    let mut hist = [0u64; 256];
    for p in img.pixels() {
        hist[p.0[0] as usize] += 1;
    }
    let total = hist.iter().sum::<u64>() as f64;
    if total <= 0.0 {
        return 128;
    }
    let sum_all: f64 = (0..256).map(|i| i as f64 * hist[i] as f64).sum();
    let mut sum_b = 0.0;
    let mut w_b = 0.0;
    let mut best_t = 128u8;
    let mut best_var = -1.0;
    for t in 0..256 {
        w_b += hist[t] as f64;
        if w_b <= 0.0 {
            continue;
        }
        let w_f = total - w_b;
        if w_f <= 0.0 {
            break;
        }
        sum_b += t as f64 * hist[t] as f64;
        let m_b = sum_b / w_b;
        let m_f = (sum_all - sum_b) / w_f;
        let var = w_b * w_f * (m_b - m_f) * (m_b - m_f);
        if var > best_var {
            best_var = var;
            best_t = t as u8;
        }
    }
    best_t
}

/// Cheap content classifier for the default "auto" redraw mode: white paper
/// with dark strokes reads as line art (ink); everything else goes to edges.
pub fn recommend_mode(img: &GrayImage) -> &'static str {
    let total = (img.width().max(1) * img.height().max(1)) as f32;
    let mut light = 0.0f32;
    let mut dark = 0.0f32;
    for p in img.pixels() {
        let v = p.0[0];
        if v > 200 {
            light += 1.0;
        } else if v < 80 {
            dark += 1.0;
        }
    }
    let light = light / total;
    let dark = dark / total;
    if light > 0.50 && dark < 0.22 {
        "ink"
    } else {
        "edge"
    }
}

/// Dilate a binary mask by `radius` (square kernel). Used to close small gaps
/// in Sobel edge maps before thinning.
fn dilate_binary(bin: &[u8], w: u32, h: u32, radius: i32) -> Vec<u8> {
    let mut out = vec![0u8; bin.len()];
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            if bin[(y as u32 * w + x as u32) as usize] == 0 {
                continue;
            }
            for dy in -radius..=radius {
                for dx in -radius..=radius {
                    let nx = x + dx;
                    let ny = y + dy;
                    if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                        continue;
                    }
                    out[(ny as u32 * w + nx as u32) as usize] = 1;
                }
            }
        }
    }
    out
}

/// Zhang-Suen thinning: reduce a binary mask to a 1-pixel-wide skeleton.
pub fn thin_binary(bin: &[u8], w: u32, h: u32) -> Vec<u8> {
    let mut img = bin.to_vec();
    let at = |img: &Vec<u8>, x: i32, y: i32| -> u8 {
        if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
            0
        } else {
            img[(y as u32 * w + x as u32) as usize]
        }
    };
    let mut changed = true;
    let mut iter = 0;
    while changed && iter < 64 {
        changed = false;
        for sub in 0..2u8 {
            let mut remove: Vec<usize> = Vec::new();
            for y in 0..h as i32 {
                for x in 0..w as i32 {
                    if at(&img, x, y) == 0 {
                        continue;
                    }
                    let p2 = at(&img, x, y - 1);
                    let p3 = at(&img, x + 1, y - 1);
                    let p4 = at(&img, x + 1, y);
                    let p5 = at(&img, x + 1, y + 1);
                    let p6 = at(&img, x, y + 1);
                    let p7 = at(&img, x - 1, y + 1);
                    let p8 = at(&img, x - 1, y);
                    let p9 = at(&img, x - 1, y - 1);
                    let b = p2 + p3 + p4 + p5 + p6 + p7 + p8 + p9;
                    if b < 2 || b > 6 {
                        continue;
                    }
                    let seq = [p2, p3, p4, p5, p6, p7, p8, p9, p2];
                    let mut a = 0u32;
                    for i in 0..8 {
                        if seq[i] == 0 && seq[i + 1] == 1 {
                            a += 1;
                        }
                    }
                    if a != 1 {
                        continue;
                    }
                    if sub == 0 {
                        if p2 * p4 * p6 != 0 {
                            continue;
                        }
                        if p4 * p6 * p8 != 0 {
                            continue;
                        }
                    } else {
                        if p2 * p4 * p8 != 0 {
                            continue;
                        }
                        if p2 * p6 * p8 != 0 {
                            continue;
                        }
                    }
                    remove.push((y as u32 * w + x as u32) as usize);
                }
            }
            if !remove.is_empty() {
                changed = true;
                for i in remove {
                    img[i] = 0;
                }
            }
        }
        iter += 1;
    }
    img
}

fn skel_at(skel: &[u8], w: u32, h: u32, x: i32, y: i32) -> bool {
    if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
        false
    } else {
        skel[(y as u32 * w + x as u32) as usize] != 0
    }
}

fn skel_degree(skel: &[u8], w: u32, h: u32, x: i32, y: i32) -> u32 {
    const N: [(i32, i32); 8] = [
        (-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1),
    ];
    N.iter()
        .filter(|(dx, dy)| skel_at(skel, w, h, x + dx, y + dy))
        .count() as u32
}

fn skel_walk(
    skel: &[u8],
    w: u32,
    h: u32,
    used: &mut HashSet<(usize, usize)>,
    sx: i32,
    sy: i32,
) -> Vec<(f32, f32)> {
    const N: [(i32, i32); 8] = [
        (-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1),
    ];
    let idx = |x: i32, y: i32| (y as u32 * w + x as u32) as usize;
    let key = |a: usize, b: usize| if a < b { (a, b) } else { (b, a) };
    let mut path = vec![(sx as f32, sy as f32)];
    let mut cx = sx;
    let mut cy = sy;
    let (mut px, mut py) = (sx, sy);
    loop {
        let mut chosen: Option<(i32, i32)> = None;
        for (dx, dy) in N {
            let nx = cx + dx;
            let ny = cy + dy;
            if !skel_at(skel, w, h, nx, ny) {
                continue;
            }
            if nx == px && ny == py {
                continue;
            }
            let e = key(idx(cx, cy), idx(nx, ny));
            if used.contains(&e) {
                continue;
            }
            chosen = Some((nx, ny));
            break;
        }
        let (nx, ny) = match chosen {
            Some(v) => v,
            None => break,
        };
        used.insert(key(idx(cx, cy), idx(nx, ny)));
        path.push((nx as f32, ny as f32));
        px = cx;
        py = cy;
        cx = nx;
        cy = ny;
        if skel_degree(skel, w, h, cx, cy) != 2 {
            break;
        }
    }
    path
}

/// Trace a 1px skeleton into ordered paths (polylines).
pub fn skeleton_to_paths(skel: &[u8], w: u32, h: u32) -> Vec<Vec<(f32, f32)>> {
    const N: [(i32, i32); 8] = [
        (-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1),
    ];
    let idx = |x: i32, y: i32| (y as u32 * w + x as u32) as usize;
    let key = |a: usize, b: usize| if a < b { (a, b) } else { (b, a) };
    let mut used: HashSet<(usize, usize)> = HashSet::new();
    let mut paths: Vec<Vec<(f32, f32)>> = Vec::new();

    // Start walks at endpoints and junctions.
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            if !skel_at(skel, w, h, x, y) {
                continue;
            }
            if skel_degree(skel, w, h, x, y) == 2 {
                continue;
            }
            for (dx, dy) in N {
                let nx = x + dx;
                let ny = y + dy;
                if !skel_at(skel, w, h, nx, ny) {
                    continue;
                }
                if used.contains(&key(idx(x, y), idx(nx, ny))) {
                    continue;
                }
                let p = skel_walk(skel, w, h, &mut used, x, y);
                if p.len() >= 2 {
                    paths.push(p);
                }
            }
        }
    }

    // Remaining unvisited edges form loops (no endpoints/junctions).
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            if !skel_at(skel, w, h, x, y) {
                continue;
            }
            for (dx, dy) in N {
                let nx = x + dx;
                let ny = y + dy;
                if !skel_at(skel, w, h, nx, ny) {
                    continue;
                }
                if used.contains(&key(idx(x, y), idx(nx, ny))) {
                    continue;
                }
                let p = skel_walk(skel, w, h, &mut used, x, y);
                if p.len() >= 2 {
                    paths.push(p);
                }
            }
        }
    }
    paths
}

fn path_length(path: &[(f32, f32)]) -> f32 {
    let mut len = 0.0;
    for i in 1..path.len() {
        let dx = path[i].0 - path[i - 1].0;
        let dy = path[i].1 - path[i - 1].1;
        len += (dx * dx + dy * dy).sqrt();
    }
    len
}

/// Convert traced paths to smoothed kernel polylines.
fn paths_to_ops(
    mut paths: Vec<Vec<(f32, f32)>>,
    epsilon: f32,
    min_len: f32,
    bridge_max: f32,
) -> Vec<Op> {
    // Filter first so bridging sees the segments that will actually render.
    paths.retain(|p| p.len() >= 2 && path_length(p) >= min_len);
    paths.sort_by(|a, b| b.len().cmp(&a.len()));
    if paths.len() > MAX_MARKS {
        paths.truncate(MAX_MARKS);
    }
    let bridges = if bridge_max > 0.0 {
        bridge_gaps(&paths, bridge_max)
    } else {
        Vec::new()
    };
    let color = [0.07, 0.09, 0.12, 1.0];
    let mut ops = Vec::new();
    for path in paths {
        let len = path_length(&path);
        let simple = rdp_simplify(&path, epsilon);
        if simple.len() < 2 {
            continue;
        }
        let closed = len > 10.0
            && (simple[0].0 - simple[simple.len() - 1].0).abs() < 1.5
            && (simple[0].1 - simple[simple.len() - 1].1).abs() < 1.5;
        ops.push(Op::Polyline {
            points: simple.iter().map(|&(x, y)| [x, y]).collect(),
            closed,
            color,
            width: 2.0,
            brush: "ink".to_string(),
            taper: false,
            smooth: false,
        });
    }
    // Close hairline skeleton breaks with short, flat-ended bridges. The
    // direction test keeps unrelated nearby strokes from being joined.
    for (from, to) in bridges {
        ops.push(Op::Polyline {
            points: vec![from, to],
            closed: false,
            color,
            width: 2.0,
            brush: "ink".to_string(),
            taper: false,
            smooth: false,
        });
    }
    ops
}

fn vnorm(dx: f32, dy: f32) -> [f32; 2] {
    let l = (dx * dx + dy * dy).sqrt().max(1e-6);
    [dx / l, dy / l]
}

fn vdist(a: [f32; 2], b: [f32; 2]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

fn vdot(a: [f32; 2], b: [f32; 2]) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}

struct PathEnd {
    pt: [f32; 2],
    /// Direction pointing away from the path at this endpoint.
    dir: [f32; 2],
    path: usize,
}

/// Find pairs of isolated path endpoints that face each other across a small
/// gap. These are skeleton breaks, not real drawing gaps, so we bridge them.
fn bridge_gaps(paths: &[Vec<(f32, f32)>], max_gap: f32) -> Vec<([f32; 2], [f32; 2])> {
    let mut ends: Vec<PathEnd> = Vec::new();
    for (pi, p) in paths.iter().enumerate() {
        if p.len() < 2 {
            continue;
        }
        let n = p.len();
        ends.push(PathEnd {
            pt: [p[0].0, p[0].1],
            dir: vnorm(p[0].0 - p[1].0, p[0].1 - p[1].1),
            path: pi,
        });
        ends.push(PathEnd {
            pt: [p[n - 1].0, p[n - 1].1],
            dir: vnorm(p[n - 1].0 - p[n - 2].0, p[n - 1].1 - p[n - 2].1),
            path: pi,
        });
    }

    let n = ends.len();
    // For each end, remember the nearest facing end across a real gap.
    let mut best: Vec<Option<(usize, f32)>> = vec![None; n];
    for i in 0..n {
        for j in (i + 1)..n {
            if ends[i].path == ends[j].path {
                continue;
            }
            let a = &ends[i];
            let b = &ends[j];
            let d = vdist(a.pt, b.pt);
            // <3px is a shared junction (already connected); >max is a real gap.
            if d < 3.0 || d > max_gap {
                continue;
            }
            let ab = vnorm(b.pt[0] - a.pt[0], b.pt[1] - a.pt[1]);
            let ba = [-ab[0], -ab[1]];
            // Both tangents must run roughly ALONG the bridge (either
            // direction). A perpendicular spur would otherwise be stitched
            // onto the line as a crosshair tick.
            if vdot(a.dir, ab).abs().min(vdot(b.dir, ba).abs()) < 0.3 {
                continue;
            }
            if best[i].map(|(_, bd)| d < bd).unwrap_or(true) {
                best[i] = Some((j, d));
            }
            if best[j].map(|(_, bd)| d < bd).unwrap_or(true) {
                best[j] = Some((i, d));
            }
        }
    }
    let mut pairs: Vec<(usize, usize, f32)> = Vec::new();
    for i in 0..n {
        if let Some((j, d)) = best[i] {
            pairs.push((i.min(j), i.max(j), d));
        }
    }
    pairs.sort_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal));
    pairs.dedup_by(|a, b| a.0 == b.0 && a.1 == b.1);
    let mut used = vec![false; n];
    let mut bridges = Vec::new();
    for (i, j, _) in pairs {
        if used[i] || used[j] {
            continue;
        }
        used[i] = true;
        used[j] = true;
        bridges.push((ends[i].pt, ends[j].pt));
    }
    bridges
}

/// Line-art mode: binarize ink, thin to a skeleton, trace ordered polylines.
/// Pass `threshold = 0` for an automatic Otsu threshold.
pub fn gray_to_sketch_ops(img: &GrayImage, threshold: u8, epsilon: f32) -> Vec<Op> {
    let working = auto_polarity(img);
    let (w, h) = working.dimensions();
    let t = if threshold == 0 {
        otsu_threshold(working.as_ref()).clamp(110, 195)
    } else {
        threshold
    };
    let bin = binarize_dark(working.as_ref(), t);
    let skel = thin_binary(&bin, w, h);
    // Ink: keep short connectors and close skeleton breaks across up to 22px.
    paths_to_ops(skeleton_to_paths(&skel, w, h), epsilon, 1.5, 22.0)
}

/// Edge mode: Sobel edges → dilate to close gaps → thin → trace ordered lines.
/// Pass `edge_threshold = 0` for a lower auto threshold that keeps faint photo
/// edges (a fixed 40 erased low-contrast images).
pub fn gray_to_edge_sketch_ops(img: &GrayImage, edge_threshold: u8, epsilon: f32) -> Vec<Op> {
    let t = if edge_threshold == 0 { 30 } else { edge_threshold };
    // Light blur suppresses JPEG grain / craquelure / skin texture before Sobel
    // so a photo yields readable contours instead of a field of speckle.
    let smooth = image::imageops::blur(img, 0.8);
    // Low-contrast uploads (haze, soft portraits, gradients) can fall entirely
    // below the first threshold. Retry lower rather than return a blank page.
    let mut ops = Vec::new();
    for tt in [t, (t / 2).max(14), 12] {
        let mask = edge_mask(&smooth, tt);
        let (w, h) = mask.dimensions();
        let bin = binarize_dark(&mask, 128);
        let dil = dilate_binary(&bin, w, h, 1);
        let skel = thin_binary(&dil, w, h);
        // Edges are already dense; skip fragile fragments and don't bridge.
        ops = paths_to_ops(skeleton_to_paths(&skel, w, h), epsilon, 2.5, 0.0);
        if !ops.is_empty() {
            break;
        }
    }
    ops
}

/// Load any supported image file as a normalized grayscale buffer:
/// downscale to `max_dim`, composite alpha over white (so transparent PNGs
/// don't turn their background into one giant dark blob), then convert to
/// luma. This is what lets the same pipeline accept JPEGs, PNGs, and
/// transparent clip-art without special-casing at the call site.
pub fn load_gray_normalized(path: &str, max_dim: u32) -> anyhow::Result<GrayImage> {
    use image::ImageReader;
    let mut img = ImageReader::open(path)?.decode()?;
    if img.width() > max_dim || img.height() > max_dim {
        img = img.thumbnail(max_dim, max_dim);
    }
    Ok(composite_to_gray(&img))
}

/// Composite a DynamicImage (any format) over a white background and return
/// 8-bit luma. Alpha is honored; opaque images pass through unchanged.
fn composite_to_gray(img: &image::DynamicImage) -> GrayImage {
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let mut out = GrayImage::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let p = rgba.get_pixel(x, y);
            let a = p.0[3] as f32 / 255.0;
            let l = 0.299 * p.0[0] as f32 + 0.587 * p.0[1] as f32 + 0.114 * p.0[2] as f32;
            let composited = (l * a + 255.0 * (1.0 - a)).round().clamp(0.0, 255.0);
            out.put_pixel(x, y, image::Luma([composited as u8]));
        }
    }
    out
}

/// Composite a DynamicImage over a white background and return 8-bit RGB.
/// Alpha is honored so transparent PNGs keep a clean paper background.
fn composite_to_rgb(img: &image::DynamicImage) -> image::RgbImage {
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let mut out = image::RgbImage::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let p = rgba.get_pixel(x, y);
            let a = p.0[3] as f32 / 255.0;
            let comp = |c: u8| {
                ((c as f32 * a + 255.0 * (1.0 - a)).round().clamp(0.0, 255.0)) as u8
            };
            out.put_pixel(
                x,
                y,
                image::Rgb([comp(p.0[0]), comp(p.0[1]), comp(p.0[2])]),
            );
        }
    }
    out
}

/// Load any supported image as a normalized RGB buffer with the same geometry
/// as [`load_gray_normalized`] (downscale + alpha over white).
pub fn load_rgb_normalized(path: &str, max_dim: u32) -> anyhow::Result<image::RgbImage> {
    use image::ImageReader;
    let mut img = ImageReader::open(path)?.decode()?;
    if img.width() > max_dim || img.height() > max_dim {
        img = img.thumbnail(max_dim, max_dim);
    }
    Ok(composite_to_rgb(&img))
}

/// A coarse, smooth source-colour underpainting: a dense `cols × rows` RGBA
/// grid. Dense (paper cells included at alpha 0) so the app can build a single
/// vertex-coloured mesh with *shared* vertices — no per-cell overlap, and so no
/// dark seams where translucent rectangles used to double-blend.
#[derive(Clone, Debug)]
pub struct ColorWash {
    pub cols: u32,
    pub rows: u32,
    /// Bounds in source coordinates.
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// Row-major RGBA, `cols * rows` entries.
    pub colors: Vec<[f32; 4]>,
}

impl ColorWash {
    pub fn color_at(&self, col: u32, row: u32) -> [f32; 4] {
        let i = (row.min(self.rows.saturating_sub(1)) * self.cols
            + col.min(self.cols.saturating_sub(1))) as usize;
        self.colors.get(i).copied().unwrap_or([0.0; 4])
    }
}

/// Build a coarse color underpainting from the source. Returns `None` when the
/// image is essentially monochrome (there's no point painting grey paper).
pub fn color_wash_grid(
    rgb: &image::RgbImage,
    cols: u32,
    alpha: f32,
) -> Option<ColorWash> {
    let (w, h) = rgb.dimensions();
    if w == 0 || h == 0 {
        return None;
    }
    let cols = cols.clamp(8, 96);
    let rows = ((cols as f32 * h as f32 / w as f32).round() as u32).max(1);
    let small = image::imageops::resize(rgb, cols, rows, image::imageops::FilterType::Triangle);

    // Gate on average saturation so B&W line art stays clean.
    let mut sat_sum = 0.0_f32;
    let mut sat_n = 0.0_f32;
    for p in small.pixels() {
        let r = p.0[0] as f32 / 255.0;
        let g = p.0[1] as f32 / 255.0;
        let b = p.0[2] as f32 / 255.0;
        let maxc = r.max(g).max(b);
        let minc = r.min(g).min(b);
        if maxc > 0.04 {
            sat_sum += (maxc - minc) / maxc;
            sat_n += 1.0;
        }
    }
    let sat = if sat_n > 0.0 { sat_sum / sat_n } else { 0.0 };
    if sat < 0.06 {
        return None;
    }

    let mut colors = Vec::with_capacity((cols * rows) as usize);
    let mut any = false;
    for y in 0..rows {
        for x in 0..cols {
            let p = small.get_pixel(x, y).0;
            let r = p[0] as f32 / 255.0;
            let g = p[1] as f32 / 255.0;
            let b = p[2] as f32 / 255.0;
            let luma = 0.299 * r + 0.587 * g + 0.114 * b;
            if luma > 0.965 {
                colors.push([0.0, 0.0, 0.0, 0.0]); // paper white → transparent
                continue;
            }
            any = true;
            // Slightly boost saturation so the wash reads as colour.
            let boost = 1.0 + 0.30 * sat;
            let f = |v: f32| ((v - 0.5) * boost + 0.5).clamp(0.0, 1.0);
            colors.push([f(r), f(g), f(b), alpha]);
        }
    }
    if !any {
        return None;
    }
    Some(ColorWash {
        cols,
        rows,
        x: 0.0,
        y: 0.0,
        w: w as f32,
        h: h as f32,
        colors,
    })
}

fn scale_point(p: &mut [f32; 2], sx: f32, sy: f32, tx: f32, ty: f32) {
    p[0] = p[0] * sx + tx;
    p[1] = p[1] * sy + ty;
}

/// Scale/translate the point geometry of an op in place. Only the variants the
/// image extractor emits are handled; everything else is left untouched.
fn scale_op_in_place(op: &mut Op, sx: f32, sy: f32, tx: f32, ty: f32) {
    match op {
        Op::Line { from, to, .. } => {
            scale_point(from, sx, sy, tx, ty);
            scale_point(to, sx, sy, tx, ty);
        }
        Op::Polyline { points, .. } | Op::Stroke { points, .. } => {
            for p in points {
                scale_point(p, sx, sy, tx, ty);
            }
        }
        Op::Bezier { p0, p1, p2, p3, .. } => {
            scale_point(p0, sx, sy, tx, ty);
            scale_point(p1, sx, sy, tx, ty);
            scale_point(p2, sx, sy, tx, ty);
            scale_point(p3, sx, sy, tx, ty);
        }
        Op::Ellipse { center, radius, .. } => {
            scale_point(center, sx, sy, tx, ty);
            radius[0] *= sx;
            radius[1] *= sy;
        }
        Op::Arc { center, radius, .. } => {
            scale_point(center, sx, sy, tx, ty);
            *radius *= (sx + sy) * 0.5;
        }
        Op::Hatch { polygon, .. } | Op::Stipple { polygon, .. } => {
            for p in polygon {
                scale_point(p, sx, sy, tx, ty);
            }
        }
        _ => {}
    }
}

/// Fit extracted ops from a `src_w × src_h` image into a `dst_w × dst_h` page,
/// preserving aspect ratio and centering with a small margin.
pub fn fit_ops(
    ops: &mut [Op],
    src_w: f32,
    src_h: f32,
    dst_w: f32,
    dst_h: f32,
    margin: f32,
) {
    if src_w <= 0.0 || src_h <= 0.0 || dst_w <= 0.0 || dst_h <= 0.0 {
        return;
    }
    let avail_w = dst_w * (1.0 - 2.0 * margin).max(0.1);
    let avail_h = dst_h * (1.0 - 2.0 * margin).max(0.1);
    let s = (avail_w / src_w).min(avail_h / src_h);
    let tx = (dst_w - src_w * s) * 0.5;
    let ty = (dst_h - src_h * s) * 0.5;
    for op in ops {
        scale_op_in_place(op, s, s, tx, ty);
    }
}

/// Convert an image file to kernel `Op`s with shape detection.
pub fn image_to_ops(
    path: &str,
    threshold: u8,
    epsilon: f32,
) -> anyhow::Result<Vec<Op>> {
    let img = load_gray_normalized(path, DEFAULT_MAX_DIM)?;
    Ok(gray_image_to_ops(&img, threshold, epsilon))
}

/// Apply extracted Ops to a Document, placing them on a named layer.
/// Returns a map from extracted mark index → MarkId.
pub fn ops_to_document(
    doc: &mut Document,
    ops: Vec<Op>,
    layer: Option<&str>,
) -> anyhow::Result<HashMap<String, MarkId>> {
    let mut id_map: HashMap<String, MarkId> = HashMap::new();
    for (i, op) in ops.into_iter().enumerate() {
        let hint = format!("extracted_{i}");
        let mut sm = StyledMark::new(op);
        sm.layer = layer.map(|s| s.to_string());
        let id = doc.add_mark_to(sm, layer);
        id_map.insert(hint, id);
    }
    Ok(id_map)
}

/// Full pipeline: load image → extract Ops → apply to Document.
pub fn image_to_document(
    path: &str,
    doc: &mut Document,
    threshold: u8,
    epsilon: f32,
    layer: Option<&str>,
) -> anyhow::Result<HashMap<String, MarkId>> {
    let ops = image_to_ops(path, threshold, epsilon)?;
    let id_map = ops_to_document(doc, ops, layer)?;
    Ok(id_map)
}

/// Legacy pipeline: load image → contours → simplify → smooth → Strokes.
/// Returns one Stroke per connected contour, suitable for MCP `draw_stroke`.
pub fn image_to_strokes(
    path: &str,
    threshold: u8,
    epsilon: f32,
    samples_per_segment: usize,
) -> anyhow::Result<Vec<Stroke>> {
    let img = load_gray_normalized(path, DEFAULT_MAX_DIM)?;
    let contours = image_to_contours(&img, threshold);
    let mut strokes = Vec::new();
    for contour in contours {
        if contour.len() < 2 {
            continue;
        }
        let simplified = rdp_simplify(&contour, epsilon);
        if simplified.len() < 2 {
            continue;
        }
        let smooth = catmull_rom_smooth(&simplified, samples_per_segment);
        if smooth.len() < 2 {
            continue;
        }
        let points: Vec<Point> = smooth
            .into_iter()
            .map(|p| Point::new(p.x, p.y))
            .collect();
        strokes.push(Stroke::from_points(
            points,
            [0.07, 0.09, 0.12, 1.0],
            2.0,
            BrushType::Ink,
        ));
    }
    Ok(strokes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Luma};

    /// Build a small synthetic grayscale image with a horizontal line,
    /// a circle, and a rectangle outline.
    fn test_image() -> GrayImage {
        let w = 100;
        let h = 100;
        let mut img = ImageBuffer::from_pixel(w, h, Luma([255u8]));

        // Horizontal line at y=50 from x=10 to x=90
        for x in 10..90 {
            img.put_pixel(x, 50, Luma([0u8]));
        }

        // Circle outline centered at (30, 30) radius 15
        for angle in 0..360 {
            let a = angle as f32 * std::f32::consts::TAU / 360.0;
            let x = 30.0 + 15.0 * a.cos();
            let y = 30.0 + 15.0 * a.sin();
            if x >= 0.0 && x < w as f32 && y >= 0.0 && y < h as f32 {
                img.put_pixel(x.round() as u32, y.round() as u32, Luma([0u8]));
            }
        }

        // Rectangle outline from (70,70) to (90,90)
        for x in 70..91 {
            img.put_pixel(x, 70, Luma([0u8]));
            img.put_pixel(x, 90, Luma([0u8]));
        }
        for y in 70..91 {
            img.put_pixel(70, y, Luma([0u8]));
            img.put_pixel(90, y, Luma([0u8]));
        }

        GrayImage::from_raw(w, h, img.into_raw()).unwrap()
    }

    #[test]
    fn rdp_simplifies_straight_line() {
        let pts = vec![(0.0, 0.0), (1.0, 0.0), (2.0, 0.0), (3.0, 0.0)];
        let simp = rdp_simplify(&pts, 1.0);
        assert_eq!(simp.len(), 2);
        assert_eq!(simp[0], (0.0, 0.0));
        assert_eq!(simp[1], (3.0, 0.0));
    }

    #[test]
    fn rdp_keeps_corner() {
        let pts = vec![(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (2.0, 1.0)];
        let simp = rdp_simplify(&pts, 0.1);
        assert!(simp.len() >= 3);
    }

    #[test]
    fn catmull_rom_preserves_endpoints() {
        let pts = vec![(0.0, 0.0), (10.0, 10.0)];
        let smooth = catmull_rom_smooth(&pts, 5);
        assert_eq!(smooth.first().unwrap().x, 0.0);
        assert_eq!(smooth.first().unwrap().y, 0.0);
        assert_eq!(smooth.last().unwrap().x, 10.0);
        assert_eq!(smooth.last().unwrap().y, 10.0);
    }

    #[test]
    fn image_to_ops_detects_line() {
        let img = test_image();
        let ops = gray_image_to_ops(&img, 128, 2.0);
        assert!(!ops.is_empty(), "should extract at least one op");
        // At least one op should be a Line (the horizontal stroke)
        let has_line = ops.iter().any(|op| matches!(op, Op::Line { .. }));
        assert!(has_line, "should detect a line from the horizontal stroke");
    }

    #[test]
    fn image_to_ops_detects_ellipse() {
        let img = test_image();
        let ops = gray_image_to_ops(&img, 128, 2.0);
        // At least one op should be an Ellipse (the circle)
        let has_ellipse = ops.iter().any(|op| matches!(op, Op::Ellipse { .. }));
        assert!(has_ellipse, "should detect an ellipse from the circle");
    }

    #[test]
    fn ops_to_document_applies_marks() {
        let ops = vec![
            Op::Line {
                from: [0.0, 0.0],
                to: [100.0, 0.0],
                color: [0.07, 0.09, 0.12, 1.0],
                width: 2.0,
                brush: "ink".to_string(),
                taper: true,
            },
            Op::Ellipse {
                center: [50.0, 50.0],
                radius: [25.0, 25.0],
                rotation: 0.0,
                color: [0.07, 0.09, 0.12, 1.0],
                width: 2.0,
                brush: "ink".to_string(),
                filled: false,
            },
        ];
        let mut doc = Document::new();
        let id_map = ops_to_document(&mut doc, ops, Some("extracted")).unwrap();
        assert_eq!(id_map.len(), 2);
        assert_eq!(doc.marks.len(), 2);
        // Check layer assignment
        for mark in doc.ordered_marks() {
            assert_eq!(mark.layer.as_deref(), Some("extracted"));
        }
    }

    #[test]
    fn edge_mask_marks_gradient_pixels() {
        let img = test_image();
        let mask = edge_mask(&img, 40);
        let dark = mask.pixels().filter(|p| p.0[0] < 128).count();
        let white = mask.pixels().filter(|p| p.0[0] == 255).count();
        assert!(dark > 20, "edge mask should mark gradient pixels, got {dark}");
        assert!(white > 1000, "flat regions should stay white, got {white}");
    }

    #[test]
    fn edge_ops_produce_line_like_output() {
        let img = test_image();
        let ops = gray_image_to_edge_ops(&img, 40, 2.0);
        assert!(!ops.is_empty(), "edge extraction should produce ops");
        let ellipses = ops.iter().filter(|o| matches!(o, Op::Ellipse { .. })).count();
        assert!(
            ellipses * 2 < ops.len(),
            "edge ops should mostly be lines/polylines, got {ellipses} ellipses / {} ops",
            ops.len()
        );
    }

    #[test]
    fn save_and_load_extracted_document() {
        use std::fs;
        let ops = vec![Op::Line {
            from: [10.0, 10.0],
            to: [90.0, 90.0],
            color: [0.07, 0.09, 0.12, 1.0],
            width: 2.0,
            brush: "ink".to_string(),
            taper: true,
        }];
        let mut doc = Document::new();
        ops_to_document(&mut doc, ops, Some("test")).unwrap();
        let path = "C:\\Users\\PRAISE\\AppData\\Local\\Temp\\opencode\\test_vectorize.solemn";
        doc.save(path).unwrap();
        let loaded = Document::load(path).unwrap();
        assert_eq!(loaded.marks.len(), doc.marks.len());
        let _ = fs::remove_file(path);
    }
}
