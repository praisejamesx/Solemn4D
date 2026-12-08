//! Image → Vector Path conversion (Drawing-Algorithm approach).
//!
//! Takes a raster image, finds dark-pixel contours, simplifies them into
//! polylines via Ramer-Douglas-Peucker, detects primitive shapes (line,
//! ellipse, polyline), and outputs kernel `Op`s that can be applied to a
//! Document and rendered through the normal pipeline.

use image::GrayImage;
use crate::kernel::document::{Document, MarkId, StyledMark};
use crate::kernel::Op;
use crate::stroke::{BrushType, Point, Stroke};
use std::collections::HashMap;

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

/// Convert a `GrayImage` to kernel `Op`s with shape detection.
pub fn gray_image_to_ops(
    img: &GrayImage,
    threshold: u8,
    epsilon: f32,
) -> Vec<Op> {
    let contours = image_to_contours(img, threshold);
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

/// Convert an image file to kernel `Op`s with shape detection.
pub fn image_to_ops(
    path: &str,
    threshold: u8,
    epsilon: f32,
) -> anyhow::Result<Vec<Op>> {
    use image::ImageReader;
    let img = ImageReader::open(path)?
        .decode()?
        .into_luma8();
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
    use image::ImageReader;
    let img = ImageReader::open(path)?
        .decode()?
        .into_luma8();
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
