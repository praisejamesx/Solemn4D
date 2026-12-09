//! Fast single-image sketch probe.
//!
//!   cargo run -p solemn-engine --example sketch_probe -- <image> [ink|edge] [out.png]
//!
//! Loads one image, runs the skeleton line-art extractor, applies the Manga Ink
//! preset, renders one PNG, and prints per-stage timings so extraction quality
//! and speed can be judged without the full 8-image stress test.

use std::time::Instant;

use solemn_engine::comic::{Layer, Page};
use solemn_engine::kernel::compile_ops;
use solemn_engine::vectorize::{
    apply_style_preset, gray_to_edge_sketch_ops, gray_to_sketch_ops, load_gray_normalized,
    StylePreset, DEFAULT_MAX_DIM,
};

fn main() {
    let path = std::env::args().nth(1).expect("usage: <image> [ink|edge] [out.png]");
    let mode = std::env::args().nth(2).unwrap_or_else(|| "ink".to_string());
    let out = std::env::args()
        .nth(3)
        .unwrap_or_else(|| "probe.png".to_string());
    let thresh: u8 = std::env::args()
        .nth(4)
        .and_then(|s| s.parse().ok())
        .unwrap_or(128);
    let wash_arg = std::env::args().nth(5).unwrap_or_default();
    let wash = wash_arg == "wash" || wash_arg == "washonly";

    let font = solemn_engine::font::FontContext::new();

    let t0 = Instant::now();
    let gray = load_gray_normalized(&path, DEFAULT_MAX_DIM).expect("load image");
    let (w, h) = gray.dimensions();
    let t1 = Instant::now();

    if mode == "skel" {
        let mut bin = vec![0u8; (w * h) as usize];
        for (i, p) in gray.pixels().enumerate() {
            if p.0[0] <= thresh {
                bin[i] = 1;
            }
        }
        let skel = solemn_engine::vectorize::thin_binary(&bin, w, h);
        let mut img = image::GrayImage::new(w, h);
        for (i, v) in skel.iter().enumerate() {
            let x = (i as u32) % w;
            let y = (i as u32) / w;
            img.put_pixel(x, y, image::Luma([if *v != 0 { 0u8 } else { 255u8 }]));
        }
        img.save(&out).expect("save skeleton");
        println!("skeleton size={w}x{h} thresh={thresh} -> {out}");
        return;
    }

    if mode == "paths" {
        let mut bin = vec![0u8; (w * h) as usize];
        for (i, p) in gray.pixels().enumerate() {
            if p.0[0] <= thresh {
                bin[i] = 1;
            }
        }
        let skel = solemn_engine::vectorize::thin_binary(&bin, w, h);
        let mut paths = solemn_engine::vectorize::skeleton_to_paths(&skel, w, h);
        let mut ends: Vec<(f32, f32)> = Vec::new();
        for p in &paths {
            if p.len() >= 2 {
                ends.push(p[0]);
                ends.push(*p.last().unwrap());
            }
        }
        let mut isolated = 0;
        for (i, e) in ends.iter().enumerate() {
            let mut near = false;
            for (j, o) in ends.iter().enumerate() {
                if i == j {
                    continue;
                }
                if (e.0 - o.0).abs() < 2.0 && (e.1 - o.1).abs() < 2.0 {
                    near = true;
                    break;
                }
            }
            if !near {
                isolated += 1;
            }
        }
        let mut total_len = 0.0_f32;
        for p in &paths {
            for i in 1..p.len() {
                total_len += ((p[i].0 - p[i - 1].0).powi(2) + (p[i].1 - p[i - 1].1).powi(2))
                    .sqrt();
            }
        }
        paths.sort_by(|a, b| a.len().cmp(&b.len()));
        println!(
            "paths={} points={} total_len={:.0} ends={} isolated={}",
            paths.len(),
            paths.iter().map(|p| p.len()).sum::<usize>(),
            total_len,
            ends.len(),
            isolated
        );
        for p in paths.iter().take(6) {
            println!("  short len_pts={}", p.len());
        }
        for p in paths.iter().rev().take(6) {
            println!("  long  len_pts={}", p.len());
        }
        return;
    }

    let ops = if mode == "edge" {
        gray_to_edge_sketch_ops(&gray, 0, 1.2)
    } else {
        gray_to_sketch_ops(&gray, thresh, 1.2)
    };
    let t2 = Instant::now();

    if mode == "gapcheck" {
        use solemn_engine::kernel::Op;
        let mut ends: Vec<[f32; 2]> = Vec::new();
        for op in &ops {
            if let Op::Polyline { points, .. } = op {
                if points.len() >= 2 {
                    ends.push(points[0]);
                    ends.push(*points.last().unwrap());
                }
            }
        }
        let mut counts = [0usize; 4];
        for (i, e) in ends.iter().enumerate() {
            let mut best = f32::INFINITY;
            for (j, o) in ends.iter().enumerate() {
                if i == j {
                    continue;
                }
                let d = ((e[0] - o[0]).powi(2) + (e[1] - o[1]).powi(2)).sqrt();
                best = best.min(d);
            }
            if best > 3.0 {
                counts[0] += 1;
            }
            if best > 6.0 {
                counts[1] += 1;
            }
            if best > 10.0 {
                counts[2] += 1;
            }
            if best > 16.0 {
                counts[3] += 1;
            }
        }
        println!(
            "gapcheck ops={} ends={} >3px={} >6px={} >10px={} >16px={}",
            ops.len(),
            ends.len(),
            counts[0],
            counts[1],
            counts[2],
            counts[3]
        );
        return;
    }

    let mut strokes = Vec::new();
    for op in &ops {
        let styled = apply_style_preset(op, StylePreset::MangaInk);
        strokes.extend(compile_ops(std::slice::from_ref(&styled)));
    }
    let t3 = Instant::now();

    let mut page = Page::new(w as f32, h as f32);
    page.layers = vec![Layer::new("l", "L")];
    page.layers[0].strokes = strokes;
    let mut img = solemn_engine::render_png::render_page(&page, &font, 1.0);

    // Optional headless color-wash composite: paint the coarse source colors on
    // paper, then multiply the ink render over it (white paper leaves the wash
    // visible; dark ink darkens it). Approximates the app's underpainting.
    if wash {
        if let Ok(rgb) =
            solemn_engine::vectorize::load_rgb_normalized(&path, DEFAULT_MAX_DIM)
        {
            if let Some(grid) =
                solemn_engine::vectorize::color_wash_grid(&rgb, 40, 0.42)
            {
                let (iw, ih) = img.dimensions();
                // Bake the grid over paper at cell resolution, then upscale with
                // a triangle filter: smooth, seam-free (matches the app mesh).
                let mut small = image::RgbaImage::from_pixel(
                    grid.cols,
                    grid.rows,
                    image::Rgba([255, 252, 246, 255]),
                );
                for gy in 0..grid.rows {
                    for gx in 0..grid.cols {
                        let c = grid.color_at(gx, gy);
                        let a = c[3];
                        let p = small.get_pixel_mut(gx, gy);
                        p.0[0] = ((p.0[0] as f32) * (1.0 - a) + c[0] * 255.0 * a) as u8;
                        p.0[1] = ((p.0[1] as f32) * (1.0 - a) + c[1] * 255.0 * a) as u8;
                        p.0[2] = ((p.0[2] as f32) * (1.0 - a) + c[2] * 255.0 * a) as u8;
                    }
                }
                let base =
                    image::imageops::resize(&small, iw, ih, image::imageops::FilterType::Triangle);
                if wash_arg == "washonly" {
                    img = base;
                } else {
                    for (x, y, p) in img.enumerate_pixels_mut() {
                        let b = base.get_pixel(x, y);
                        p.0[0] = ((p.0[0] as u16 * b.0[0] as u16) / 255) as u8;
                        p.0[1] = ((p.0[1] as u16 * b.0[1] as u16) / 255) as u8;
                        p.0[2] = ((p.0[2] as u16 * b.0[2] as u16) / 255) as u8;
                    }
                }
            }
        }
    }

    img.save(&out).expect("save png");
    let t4 = Instant::now();

    println!(
        "mode={mode} thresh={thresh} size={w}x{h} marks={} load={:?} extract={:?} compile={:?} render={:?} -> {out}",
        ops.len(),
        t1 - t0,
        t2 - t1,
        t3 - t2,
        t4 - t3
    );
}
