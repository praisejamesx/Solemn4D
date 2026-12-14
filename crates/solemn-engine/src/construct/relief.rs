//! Continuous-form oracle.
//!
//! A smooth signed-distance head is raymarched orthographically to a
//! depth/normal field. The field is then reduced to ink: a cel tone ladder
//! (light / mid / shadow / core) and a silhouette contour whose weight is
//! driven by the light. The 3D surface is never shown; only derived ink is.
//!
//! Why this exists: a head assembled from separate 2D shapes has no single
//! surface, so every shadow is a guess and per-shape terminators shatter.
//! One continuous SDF means one continuous terminator — coherent form.

use crate::construct::{Color, V2};
use image::{Rgba, RgbaImage};

#[derive(Clone, Copy)]
struct Ellipsoid {
    c: [f32; 3],
    r: [f32; 3],
}

fn sd_ellipsoid(p: [f32; 3], e: &Ellipsoid) -> f32 {
    let qx = (p[0] - e.c[0]) / e.r[0];
    let qy = (p[1] - e.c[1]) / e.r[1];
    let qz = (p[2] - e.c[2]) / e.r[2];
    let k0 = (qx * qx + qy * qy + qz * qz).sqrt();
    let k1 = ((qx / e.r[0]).powi(2) + (qy / e.r[1]).powi(2) + (qz / e.r[2]).powi(2)).sqrt();
    if k1 < 1e-6 {
        -1.0
    } else {
        k0 * (k0 - 1.0) / k1
    }
}

fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

fn smax(a: f32, b: f32, k: f32) -> f32 {
    -smin(-a, -b, k)
}

fn ssub(a: f32, b: f32, k: f32) -> f32 {
    smax(a, -b, k)
}

fn head_sdf(p: [f32; 3]) -> f32 {
    // Cranium.
    let mut d = sd_ellipsoid(p, &Ellipsoid { c: [0.0, -0.12, 0.0], r: [0.74, 0.86, 0.78] });
    // Jaw block.
    d = smin(d, sd_ellipsoid(p, &Ellipsoid { c: [0.0, 0.46, 0.06], r: [0.50, 0.40, 0.60] }), 0.12);
    // Jaw corners (square the jaw).
    d = smin(d, sd_ellipsoid(p, &Ellipsoid { c: [-0.42, 0.36, 0.08], r: [0.20, 0.24, 0.34] }), 0.08);
    d = smin(d, sd_ellipsoid(p, &Ellipsoid { c: [0.42, 0.36, 0.08], r: [0.20, 0.24, 0.34] }), 0.08);
    // Cheeks.
    d = smin(d, sd_ellipsoid(p, &Ellipsoid { c: [-0.44, 0.08, 0.16], r: [0.26, 0.30, 0.44] }), 0.10);
    d = smin(d, sd_ellipsoid(p, &Ellipsoid { c: [0.44, 0.08, 0.16], r: [0.26, 0.30, 0.44] }), 0.10);
    // Cheekbones.
    d = smin(d, sd_ellipsoid(p, &Ellipsoid { c: [-0.40, -0.06, 0.34], r: [0.22, 0.12, 0.26] }), 0.06);
    d = smin(d, sd_ellipsoid(p, &Ellipsoid { c: [0.40, -0.06, 0.34], r: [0.22, 0.12, 0.26] }), 0.06);
    // Brow ridge.
    d = smin(d, sd_ellipsoid(p, &Ellipsoid { c: [0.0, -0.16, 0.42], r: [0.48, 0.10, 0.24] }), 0.05);
    // Nose bridge + ball + wings (strong, protruding).
    d = smin(d, sd_ellipsoid(p, &Ellipsoid { c: [0.0, -0.02, 0.62], r: [0.085, 0.18, 0.18] }), 0.035);
    d = smin(d, sd_ellipsoid(p, &Ellipsoid { c: [0.0, 0.17, 0.74], r: [0.10, 0.085, 0.15] }), 0.025);
    d = smin(d, sd_ellipsoid(p, &Ellipsoid { c: [-0.08, 0.205, 0.63], r: [0.055, 0.055, 0.09] }), 0.025);
    d = smin(d, sd_ellipsoid(p, &Ellipsoid { c: [0.08, 0.205, 0.63], r: [0.055, 0.055, 0.09] }), 0.025);
    // Lips.
    d = smin(d, sd_ellipsoid(p, &Ellipsoid { c: [0.0, 0.38, 0.56], r: [0.16, 0.05, 0.09] }), 0.025);
    d = smin(d, sd_ellipsoid(p, &Ellipsoid { c: [0.0, 0.47, 0.57], r: [0.14, 0.06, 0.09] }), 0.025);
    // Chin.
    d = smin(d, sd_ellipsoid(p, &Ellipsoid { c: [0.0, 0.70, 0.46], r: [0.18, 0.12, 0.16] }), 0.05);
    // Neck.
    d = smin(d, sd_ellipsoid(p, &Ellipsoid { c: [0.0, 1.05, -0.08], r: [0.34, 0.42, 0.36] }), 0.08);
    // Eye sockets (subtracted).
    d = ssub(d, sd_ellipsoid(p, &Ellipsoid { c: [-0.30, -0.06, 0.60], r: [0.14, 0.10, 0.11] }), 0.03);
    d = ssub(d, sd_ellipsoid(p, &Ellipsoid { c: [0.30, -0.06, 0.60], r: [0.14, 0.10, 0.11] }), 0.03);
    d
}

fn normal(p: [f32; 3]) -> [f32; 3] {
    let e = 0.002;
    let dx = head_sdf([p[0] + e, p[1], p[2]]) - head_sdf([p[0] - e, p[1], p[2]]);
    let dy = head_sdf([p[0], p[1] + e, p[2]]) - head_sdf([p[0], p[1] - e, p[2]]);
    let dz = head_sdf([p[0], p[1], p[2] + e]) - head_sdf([p[0], p[1], p[2] - e]);
    let l = (dx * dx + dy * dy + dz * dz).sqrt().max(1e-6);
    [dx / l, dy / l, dz / l]
}

fn raymarch(x: f32, y: f32) -> Option<[f32; 3]> {
    let mut z = 1.4f32;
    for _ in 0..96 {
        let p = [x, y, z];
        let d = head_sdf(p);
        if d < 0.0025 {
            return Some(p);
        }
        z -= d.max(0.004);
        if z < -1.2 {
            return None;
        }
    }
    None
}

pub struct ReliefField {
    pub w: u32,
    pub h: u32,
    pub nx: Vec<f32>,
    pub ny: Vec<f32>,
    pub nz: Vec<f32>,
    pub depth: Vec<f32>,
    pub hit: Vec<bool>,
    pub light: Vec<f32>,
}

pub fn build_field(w: u32, h: u32, hc: V2, hr: f32, tilt: f32) -> ReliefField {
    let n = (w * h) as usize;
    let mut nx = vec![0.0f32; n];
    let mut ny = vec![0.0f32; n];
    let mut nz = vec![0.0f32; n];
    let mut depth = vec![f32::NEG_INFINITY; n];
    let mut hit = vec![false; n];
    let mut light = vec![0.0f32; n];

    // Key light: upper-left-front (y is down, so -y is up).
    let l = [-0.42f32, -0.55, 0.72];
    let ll = (l[0] * l[0] + l[1] * l[1] + l[2] * l[2]).sqrt();
    let l = [l[0] / ll, l[1] / ll, l[2] / ll];

    let (s, c) = tilt.sin_cos();

    for py in 0..h {
        for px in 0..w {
            let sx = (px as f32 - hc.x) / hr;
            let sy = (py as f32 - hc.y) / hr;
            // Inverse tilt into head-local space.
            let lx = sx * c + sy * s;
            let ly = -sx * s + sy * c;
            if let Some(p) = raymarch(lx, ly) {
                let i = (py * w + px) as usize;
                let nn = normal(p);
                hit[i] = true;
                depth[i] = p[2];
                nx[i] = nn[0];
                ny[i] = nn[1];
                nz[i] = nn[2];
                light[i] = nn[0] * l[0] + nn[1] * l[1] + nn[2] * l[2];
            }
        }
    }

    // Smooth the lighting field so the terminator reads as a clean curve
    // rather than a noisy threshold.
    let mut smoothed = light;
    for _ in 0..3 {
        let mut next = smoothed.clone();
        for py in 1..h.saturating_sub(1) {
            for px in 1..w.saturating_sub(1) {
                let i = (py * w + px) as usize;
                if !hit[i] {
                    continue;
                }
                let mut sum = 0.0f32;
                let mut cnt = 0.0f32;
                for dy in -1i32..=1 {
                    for dx in -1i32..=1 {
                        let j = (((py as i32 + dy) as u32) * w + (px as i32 + dx) as u32) as usize;
                        if hit[j] {
                            sum += smoothed[j];
                            cnt += 1.0;
                        }
                    }
                }
                next[i] = sum / cnt.max(1.0);
            }
        }
        smoothed = next;
    }

    ReliefField { w, h, nx, ny, nz, depth, hit, light: smoothed }
}

fn blend_px(img: &mut RgbaImage, x: u32, y: u32, color: Color, a: f32) {
    let p = img.get_pixel(x, y);
    let ad = p[3] as f32 / 255.0;
    let as_ = (a * color[3]).clamp(0.0, 1.0);
    let ao = as_ + ad * (1.0 - as_);
    if ao <= 1e-6 {
        return;
    }
    let r = (color[0] * as_ + (p[0] as f32 / 255.0) * ad * (1.0 - as_)) / ao;
    let g = (color[1] * as_ + (p[1] as f32 / 255.0) * ad * (1.0 - as_)) / ao;
    let b = (color[2] * as_ + (p[2] as f32 / 255.0) * ad * (1.0 - as_)) / ao;
    img.put_pixel(
        x,
        y,
        Rgba([
            (r * 255.0).clamp(0.0, 255.0) as u8,
            (g * 255.0).clamp(0.0, 255.0) as u8,
            (b * 255.0).clamp(0.0, 255.0) as u8,
            (ao * 255.0).clamp(0.0, 255.0) as u8,
        ]),
    );
}

/// Fill fully-enclosed holes in a mask (4-connected flood from the border).
fn fill_holes(mask: &mut [bool], w: u32, h: u32) {
    let solid = mask.to_vec();
    let n = mask.len();
    let mut reachable = vec![false; n];
    let mut q: std::collections::VecDeque<usize> = std::collections::VecDeque::new();

    let mut seed = |i: usize, reachable: &mut Vec<bool>, q: &mut std::collections::VecDeque<usize>| {
        if !solid[i] && !reachable[i] {
            reachable[i] = true;
            q.push_back(i);
        }
    };
    for x in 0..w {
        seed(x as usize, &mut reachable, &mut q);
        seed(((h - 1) * w + x) as usize, &mut reachable, &mut q);
    }
    for y in 0..h {
        seed((y * w) as usize, &mut reachable, &mut q);
        seed((y * w + (w - 1)) as usize, &mut reachable, &mut q);
    }
    while let Some(i) = q.pop_front() {
        let x = (i as u32 % w) as i32;
        let y = (i as u32 / w) as i32;
        for (dx, dy) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
            let nx = x + dx;
            let ny = y + dy;
            if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                continue;
            }
            let j = (ny as u32 * w + nx as u32) as usize;
            if !solid[j] && !reachable[j] {
                reachable[j] = true;
                q.push_back(j);
            }
        }
    }
    for i in 0..n {
        if !solid[i] && !reachable[i] {
            mask[i] = true;
        }
    }
}

/// Render 3 clean tones: [light, unused, shadow, core]. The shadow is a single
/// bold shape derived from the terminator, with enclosed light pockets filled
/// so no noisy islands survive. This is the comic value structure: flat light,
/// one decisive shadow, a darker core.
pub fn render_tones(field: &ReliefField, tones: [Color; 4]) -> RgbaImage {
    let n = (field.w * field.h) as usize;
    let mut shadow = vec![false; n];
    for i in 0..n {
        if field.hit[i] && field.light[i] < 0.0 {
            shadow[i] = true;
        }
    }
    fill_holes(&mut shadow, field.w, field.h);

    let mut img = RgbaImage::from_pixel(field.w, field.h, Rgba([0, 0, 0, 0]));
    for py in 0..field.h {
        for px in 0..field.w {
            let i = (py * field.w + px) as usize;
            if !field.hit[i] {
                continue;
            }
            let c = if !shadow[i] {
                tones[0]
            } else if field.light[i] < -0.35 {
                tones[3]
            } else {
                tones[2]
            };
            img.put_pixel(
                px,
                py,
                Rgba([
                    (c[0] * 255.0) as u8,
                    (c[1] * 255.0) as u8,
                    (c[2] * 255.0) as u8,
                    (c[3] * 255.0) as u8,
                ]),
            );
        }
    }
    img
}

fn disc(img: &mut RgbaImage, cx: f32, cy: f32, r: f32, color: Color) {
    let x0 = (cx - r - 1.0).floor().max(0.0) as u32;
    let x1 = (cx + r + 1.0).ceil().min(img.width() as f32) as u32;
    let y0 = (cy - r - 1.0).floor().max(0.0) as u32;
    let y1 = (cy + r + 1.0).ceil().min(img.height() as f32) as u32;
    for y in y0..y1 {
        for x in x0..x1 {
            let dx = x as f32 + 0.5 - cx;
            let dy = y as f32 + 0.5 - cy;
            let dist = (dx * dx + dy * dy).sqrt();
            let cov = (r - dist + 0.5).clamp(0.0, 1.0);
            if cov > 0.0 {
                blend_px(img, x, y, color, cov);
            }
        }
    }
}

/// Ink the silhouette. Weight is driven by the form's light: the shadow side
/// gets a heavier contour, the lit side a lighter one. This is line hierarchy
/// derived from form, not assigned by hand.
pub fn ink_silhouette(field: &ReliefField, img: &mut RgbaImage, base: f32, color: Color) {
    let w = field.w;
    let h = field.h;
    for py in 0..h {
        for px in 0..w {
            let i = (py * w + px) as usize;
            if !field.hit[i] {
                continue;
            }
            let mut boundary = false;
            for (dx, dy) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                let qx = px as i32 + dx;
                let qy = py as i32 + dy;
                if qx < 0 || qy < 0 || qx >= w as i32 || qy >= h as i32 {
                    boundary = true;
                    break;
                }
                if !field.hit[(qy as u32 * w + qx as u32) as usize] {
                    boundary = true;
                    break;
                }
            }
            if boundary {
                let l = field.light[i];
                let weight = if l < -0.1 {
                    1.75
                } else if l < 0.1 {
                    1.3
                } else {
                    0.95
                };
                disc(img, px as f32 + 0.5, py as f32 + 0.5, base * weight * 0.5, color);
            }
        }
    }
}
