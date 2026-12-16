//! `D_percept` — computable perceptual distortion for comic art.
//!
//! Scores how pro-level a drawing reads, purely from marks and rendered pixels.
//! Lower is better. Components:
//!
//! 1. silhouette_distinctness — figure vs background separation at multiple scales
//! 2. line_weight_hierarchy — contour vs interior vs accent width variance
//! 3. value_mass_grouping — dominant value count, shadow shape coherence
//! 4. hatch_form_alignment — hatch direction vs structure tensor direction
//! 5. detail_economy — marks per area, concentration near focal points
//!
//! All pure functions of marks + rendered image. Deterministic.

use crate::construct::{Mark, Path, Role, V2, WidthProfile};
use image::{GrayImage, Luma, RgbaImage};

/// Aggregate perceptual distortion for a rendered drawing.
#[derive(Clone, Debug)]
pub struct DPercept {
    pub silhouette: f32,      // 0..1, lower = figure reads instantly
    pub line_hierarchy: f32,  // 0..1, lower = proper weight ordering
    pub value_grouping: f32,  // 0..1, lower = clean value masses
    pub hatch_alignment: f32, // 0..1, lower = hatch follows form
    pub detail_economy: f32,  // 0..1, lower = intentional mark placement
    pub total: f32,           // weighted sum
}

/// Compute all components from marks + rendered image.
pub fn score(marks: &[Mark], img: &RgbaImage, w: usize, h: usize) -> DPercept {
    let silhouette = silhouette_distinctness(marks, w, h);
    let line_hierarchy = line_weight_hierarchy(marks);
    let value_grouping = value_mass_grouping(img, w, h);
    let hatch_alignment = hatch_form_alignment(marks, img, w, h);
    let detail_economy = detail_economy(marks, w, h);

    let total = 0.30 * silhouette
        + 0.20 * line_hierarchy
        + 0.20 * value_grouping
        + 0.20 * hatch_alignment
        + 0.10 * detail_economy;

    DPercept { silhouette, line_hierarchy, value_grouping, hatch_alignment, detail_economy, total }
}

/// ── 1. Silhouette distinctness ──────────────────────────────────────────
///
/// Render figure marks (contour + flat) to a binary mask, downsample to
/// thumbnail scales, compute edge density at figure boundary vs background.
/// High figure-boundary edge density + low background noise = low score.

fn silhouette_distinctness(marks: &[Mark], w: usize, h: usize) -> f32 {
    // Binary mask of figure pixels (contour + flat fills).
    let mut mask = vec![false; w * h];
    for m in marks {
        if matches!(m.role, Role::Contour | Role::Flat) {
            let poly = path_polygon(&m.path, 64);
            rasterize_poly_mask(&poly, &mut mask, w, h);
        }
    }

    if mask.iter().all(|&x| !x) {
        return 1.0; // no figure -> worst
    }

    // Figure centroid.
    let (cx, cy) = mask_centroid(&mask, w, h);

    // Boundary pixels: figure pixels adjacent to non-figure.
    let mut boundary_count: usize = 0;
    let mut boundary_contrast_sum: f32 = 0.0;
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            if !mask[i] { continue; }
            let mut is_boundary = false;
            for (dy, dx) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let ny = y as i32 + dy;
                let nx = x as i32 + dx;
                if ny < 0 || nx < 0 || ny >= h as i32 || nx >= w as i32 {
                    is_boundary = true;
                    break;
                }
                if !mask[ny as usize * w + nx as usize] {
                    is_boundary = true;
                    break;
                }
            }
            if is_boundary {
                boundary_count += 1;
                let d = ((x as f32 - cx).powi(2) + (y as f32 - cy).powi(2)).sqrt();
                boundary_contrast_sum += 1.0 / (1.0 + d * 0.01); // closer to center = more important
            }
        }
    }

    if boundary_count == 0 {
        return 1.0;
    }

    // Edge density normalised by figure size; lower boundary noise = better.
    let figure_count = mask.iter().filter(|&&x| x).count() as f32;
    let boundary_density = boundary_count as f32 / figure_count.max(1.0);

    // Distinctness: we want a clean, continuous silhouette. Irregular boundary
    // (jagged, broken) raises score.
    let irregularity = boundary_density.clamp(0.0, 1.0);

    // Downsampled check: does the figure still read at small scale?
    let thumbnail_read = thumbnail_readability(&mask, w, h);

    (irregularity * 0.6 + thumbnail_read * 0.4).clamp(0.0, 1.0)
}

fn mask_centroid(mask: &[bool], w: usize, h: usize) -> (f32, f32) {
    let mut sx = 0.0f32;
    let mut sy = 0.0f32;
    let mut n = 0.0f32;
    for y in 0..h {
        for x in 0..w {
            if mask[y * w + x] {
                sx += x as f32;
                sy += y as f32;
                n += 1.0;
            }
        }
    }
    if n == 0.0 { (w as f32 * 0.5, h as f32 * 0.5) } else { (sx / n, sy / n) }
}

fn path_polygon(path: &Path, n: usize) -> Vec<V2> {
    path.sample_uniform(n).into_iter().map(|(p, _)| p).collect()
}

fn rasterize_poly_mask(poly: &[V2], mask: &mut [bool], w: usize, h: usize) {
    if poly.len() < 3 { return; }
    let mut miny = f32::INFINITY; let mut maxy = f32::NEG_INFINITY;
    for p in poly { miny = miny.min(p.y); maxy = maxy.max(p.y); }
    let y0 = miny.floor().max(0.0) as usize;
    let y1 = maxy.ceil().min(h as f32) as usize;
    if y1 <= y0 { return; }
    let np = poly.len();
    for y in y0..y1 {
        let scan_y = y as f32 + 0.5;
        let mut xs: Vec<f32> = Vec::new();
        for i in 0..np {
            let a = poly[i];
            let b = poly[(i + 1) % np];
            if (a.y <= scan_y) != (b.y <= scan_y) {
                let t = (scan_y - a.y) / (b.y - a.y);
                xs.push(a.x + t * (b.x - a.x));
            }
        }
        xs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let mut k = 0;
        while k + 1 < xs.len() {
            let xa = xs[k].max(0.0);
            let xb = xs[k + 1].min(w as f32);
            k += 2;
            if xb <= xa { continue; }
            let pa = xa.floor().max(0.0) as usize;
            let pb = (xb.ceil().max(0.0) as usize).min(w);
            for px in pa..pb {
                mask[y * w + px] = true;
            }
        }
    }
}

/// Downsample mask to 1/8 scale; figure should still occupy a coherent blob.
fn thumbnail_readability(mask: &[bool], w: usize, h: usize) -> f32 {
    let scale = 8;
    let tw = w / scale;
    let th = h / scale;
    if tw == 0 || th == 0 { return 1.0; }
    let mut cells = vec![0u32; tw * th];
    for y in 0..h {
        for x in 0..w {
            if mask[y * w + x] {
                cells[(y / scale) * tw + (x / scale)] += 1;
            }
        }
    }
    let total = cells.iter().sum::<u32>() as f32;
    if total == 0.0 { return 1.0; }
    // Coherence: cells with figure should cluster, not be scattered.
    let mean = total / (tw * th) as f32;
    let mut variance = 0.0f32;
    for &c in &cells {
        let d = (c as f32) - mean;
        variance += d * d;
    }
    variance /= (tw * th) as f32;
    // High variance = concentrated blob (good). Low variance = scattered noise (bad).
    let coherence = (variance / (mean.max(1.0) * mean.max(1.0) + 1.0)).clamp(0.0, 1.0);
    1.0 - coherence
}

/// ── 2. Line weight hierarchy ────────────────────────────────────────────
///
/// Contour marks should be thickest, interior thinner, accents thinnest.
/// Compute mean width per role; score deviation from expected ordering.

fn line_weight_hierarchy(marks: &[Mark]) -> f32 {
    let mut contour_w: Vec<f32> = Vec::new();
    let mut interior_w: Vec<f32> = Vec::new();
    let mut accent_w: Vec<f32> = Vec::new();
    for m in marks {
        if m.fill { continue; }
        let w = m.width.eval(0.5);
        match m.role {
            Role::Contour => contour_w.push(w),
            Role::Interior => interior_w.push(w),
            Role::Accent => accent_w.push(w),
            _ => {}
        }
    }
    let mean_c = avg(&contour_w);
    let mean_i = avg(&interior_w);
    let mean_a = avg(&accent_w);

    // Expected: contour > interior > accent. Penalty for violations.
    let mut penalty = 0.0f32;
    if mean_i > 0.0 && mean_c > 0.0 && mean_i >= mean_c * 0.8 {
        penalty += (mean_i - mean_c * 0.8).abs() / mean_c.max(0.1);
    }
    if mean_a > 0.0 && mean_i > 0.0 && mean_a >= mean_i * 0.7 {
        penalty += (mean_a - mean_i * 0.7).abs() / mean_i.max(0.1);
    }
    // Contour should exist at all.
    if contour_w.is_empty() { penalty += 1.0; }

    penalty.clamp(0.0, 1.0)
}

fn avg(v: &[f32]) -> f32 {
    if v.is_empty() { 0.0 } else { v.iter().sum::<f32>() / v.len() as f32 }
}

/// ── 3. Value mass grouping ──────────────────────────────────────────────
///
/// Rendered image should have 2-3 dominant values (paper, mid, shadow),
/// with shadow shapes coherent (not scattered noise).

fn value_mass_grouping(img: &RgbaImage, w: usize, h: usize) -> f32 {
    // Convert to luminance.
    let mut lum = vec![0u8; w * h];
    for y in 0..h {
        for x in 0..w {
            let p = img.get_pixel(x as u32, y as u32);
            lum[y * w + x] = (0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32) as u8;
        }
    }

    // Histogram 16 bins.
    let mut hist = [0u32; 16];
    for &l in &lum {
        hist[(l as usize / 16).min(15)] += 1;
    }
    let total = lum.len() as f32;

    // Dominant value count: bins with >5% of pixels.
    let dominant = hist.iter().filter(|&&c| c as f32 / total > 0.05).count() as f32;
    let dominant_penalty = (dominant - 3.0).abs().min(3.0) / 3.0; // want ~2-3

    // Shadow coherence: shadow pixels (bottom 25% luminance) should form
    // few connected regions, not scattered noise.
    let shadow_mask: Vec<bool> = lum.iter().map(|&l| l < 64).collect();
    let shadow_regions = count_regions(&shadow_mask, w, h);
    let shadow_pixel_ratio = shadow_mask.iter().filter(|&&x| x).count() as f32 / total;
    let shadow_coherence = if shadow_pixel_ratio > 0.01 {
        (shadow_regions as f32).ln() / (shadow_pixel_ratio * 100.0 + 1.0)
    } else {
        0.0
    };

    (dominant_penalty * 0.5 + shadow_coherence.clamp(0.0, 1.0) * 0.5).clamp(0.0, 1.0)
}

fn count_regions(mask: &[bool], w: usize, h: usize) -> usize {
    let mut visited = vec![false; w * h];
    let mut regions = 0;
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            if mask[i] && !visited[i] {
                regions += 1;
                flood_fill(mask, &mut visited, w, h, x, y);
            }
        }
    }
    regions
}

fn flood_fill(mask: &[bool], visited: &mut [bool], w: usize, h: usize, sx: usize, sy: usize) {
    let mut stack = vec![(sx, sy)];
    while let Some((x, y)) = stack.pop() {
        let i = y * w + x;
        if visited[i] || !mask[i] { continue; }
        visited[i] = true;
        for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
            let nx = x as i32 + dx;
            let ny = y as i32 + dy;
            if nx >= 0 && ny >= 0 && nx < w as i32 && ny < h as i32 {
                stack.push((nx as usize, ny as usize));
            }
        }
    }
}

/// ── 4. Hatch form alignment ─────────────────────────────────────────────
///
/// Hatch strokes should follow iso-tone lines (structure tensor direction).
/// We approximate by checking hatch stroke tangent vs local image gradient
/// normal: hatch should run along gradient normal (i.e. across form).

fn hatch_form_alignment(marks: &[Mark], img: &RgbaImage, w: usize, h: usize) -> f32 {
    let hatch: Vec<&Mark> = marks.iter().filter(|m| matches!(m.role, Role::Hatch)).collect();
    if hatch.is_empty() { return 0.0; } // no hatch -> neutral

    // Compute image gradient field (Sobel).
    let mut gx = vec![0f32; w * h];
    let mut gy = vec![0f32; w * h];
    for y in 1..h.saturating_sub(1) {
        for x in 1..w.saturating_sub(1) {
            let i = y * w + x;
            let l = |px: usize, py: usize| {
                let p = img.get_pixel(px as u32, py as u32);
                0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32
            };
            gx[i] = (l(x + 1, y - 1) + 2.0 * l(x + 1, y) + l(x + 1, y + 1)
                - l(x - 1, y - 1) - 2.0 * l(x - 1, y) - l(x - 1, y + 1)) / 8.0;
            gy[i] = (l(x - 1, y + 1) + 2.0 * l(x, y + 1) + l(x + 1, y + 1)
                - l(x - 1, y - 1) - 2.0 * l(x, y - 1) - l(x + 1, y - 1)) / 8.0;
        }
    }

    let mut misalignment = 0.0f32;
    let mut n = 0usize;
    for m in &hatch {
        let pts = path_polygon(&m.path, 16);
        if pts.len() < 2 { continue; }
        for i in 0..pts.len() - 1 {
            let a = pts[i];
            let b = pts[i + 1];
            let seg = V2::new(b.x - a.x, b.y - a.y);
            let seg_len = seg.len();
            if seg_len < 1.0 { continue; }
            let seg = seg.mul(1.0 / seg_len);
            let cx = ((a.x + b.x) * 0.5).round() as usize;
            let cy = ((a.y + b.y) * 0.5).round() as usize;
            if cx >= w || cy >= h { continue; }
            let g = V2::new(gx[cy * w + cx], gy[cy * w + cx]);
            let g_len = g.len();
            if g_len < 0.1 { continue; }
            let g = g.mul(1.0 / g_len);
            // Hatch should run perpendicular to gradient (along iso-tone).
            // Alignment = |dot(seg, g)| -> 0 means hatch across gradient (good).
            let cross = seg.dot(g).abs();
            misalignment += cross;
            n += 1;
        }
    }

    if n == 0 { return 0.0; }
    (misalignment / n as f32).clamp(0.0, 1.0)
}

/// ── 5. Detail economy ───────────────────────────────────────────────────
///
/// Marks per unit area should be moderate; detail should concentrate near
/// focal points (eyes, hands, face) not scattered uniformly.

fn detail_economy(marks: &[Mark], w: usize, h: usize) -> f32 {
    let area = (w * h) as f32;
    let mark_density = marks.len() as f32 / (area / 10000.0); // marks per 100x100 block
    // Ideal: roughly 5-30 marks per 100x100 block for a comic figure.
    let density_penalty = if mark_density < 2.0 {
        (2.0 - mark_density) / 2.0
    } else if mark_density > 40.0 {
        (mark_density - 40.0) / 40.0
    } else {
        0.0
    };

    // Concentration: marks should cluster near figure centroid, not uniform.
    let (cx, cy) = mark_centroid(marks);
    let mut spread = 0.0f32;
    let mut n = 0f32;
    for m in marks {
        if m.fill { continue; }
        let pts = path_polygon(&m.path, 4);
        for p in &pts {
            spread += ((p.x - cx).powi(2) + (p.y - cy).powi(2)).sqrt();
            n += 1.0;
        }
    }
    let spread = if n > 0.0 { spread / n } else { 0.0 };
    let spread_penalty = (spread / (w.max(h) as f32)).clamp(0.0, 1.0);

    (density_penalty * 0.5 + spread_penalty * 0.5).clamp(0.0, 1.0)
}

fn mark_centroid(marks: &[Mark]) -> (f32, f32) {
    let mut sx = 0.0f32; let mut sy = 0.0f32; let mut n = 0.0f32;
    for m in marks {
        if m.fill { continue; }
        let pts = path_polygon(&m.path, 4);
        for p in &pts {
            sx += p.x; sy += p.y; n += 1.0;
        }
    }
    if n == 0.0 { (0.0, 0.0) } else { (sx / n, sy / n) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::construct::{color_ink, color_paper};

    #[test]
    fn silhouette_empty_is_worst() {
        let img = RgbaImage::from_pixel(100, 100, image::Rgba([0, 0, 0, 255]));
        let d = score(&[], &img, 100, 100);
        assert_eq!(d.silhouette, 1.0);
        assert!(d.total > 0.5);
    }

    #[test]
    fn line_hierarchy_rewards_contour_thicker() {
        let ink = color_ink();
        let thick = Mark::contour(Path::line(V2::new(0.0, 0.0), V2::new(10.0, 0.0)), 3.0, ink);
        let thin = Mark::interior(Path::line(V2::new(0.0, 5.0), V2::new(10.0, 5.0)), 0.8, ink);
        let d = line_weight_hierarchy(&[thick, thin]);
        assert!(d < 0.5);
    }

    #[test]
    fn total_is_bounded() {
        let img = RgbaImage::from_pixel(50, 50, image::Rgba([0, 0, 0, 255]));
        let d = score(&[], &img, 50, 50);
        assert!(d.total >= 0.0 && d.total <= 1.0);
    }
}
