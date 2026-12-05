//! Image → Vector Path conversion (Drawing-Algorithm approach).
//!
//! Takes a raster image, finds dark pixel contours, simplifies them into
//! polylines via Ramer-Douglas-Peucker, smooths with Catmull-Rom, and
//! outputs replayable stroke points that an agent or the canvas can draw.

use image::GrayImage;
use crate::stroke::{BrushType, Point, Stroke};

/// Convert a grayscale image to a set of dark-pixel contours.
/// Returns a vector of polylines (each a Vec<(x, y)> in pixel space).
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
            // Dark pixel found — flood-fill to extract the connected contour.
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

/// Full pipeline: load image → contours → simplify → smooth → strokes.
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
        // Close the contour if start and end are close.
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
        strokes.push(Stroke::from_points(points, [0.07, 0.09, 0.12, 1.0], 2.0, BrushType::Ink));
    }
    Ok(strokes)
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
