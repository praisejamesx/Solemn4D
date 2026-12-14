//! Headless constructor probe: render a constructed comic head to PNG.
//!
//! Usage: cargo run -p solemn-engine --example construct_probe -- out.png

use image::{Rgba, RgbaImage};
use solemn_engine::construct::{composite, head::build_bust, V2};

fn paper_blend(layer: &RgbaImage, paper: [u8; 3]) -> RgbaImage {
    let (w, h) = layer.dimensions();
    let mut out = RgbaImage::from_pixel(w, h, Rgba([paper[0], paper[1], paper[2], 255]));
    for y in 0..h {
        for x in 0..w {
            let src = layer.get_pixel(x, y);
            let a = src[3] as f32 / 255.0;
            if a <= 0.0 {
                continue;
            }
            let r = src[0] as f32 * a + paper[0] as f32 * (1.0 - a);
            let g = src[1] as f32 * a + paper[1] as f32 * (1.0 - a);
            let b = src[2] as f32 * a + paper[2] as f32 * (1.0 - a);
            out.put_pixel(x, y, Rgba([r as u8, g as u8, b as u8, 255]));
        }
    }
    out
}

fn main() {
    let out = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "export/head_probe.png".to_string());

    let w = 900u32;
    let h = 1200u32;
    let hc = V2::new(w as f32 * 0.5, h as f32 * 0.38);
    let hr = 330.0;

    let marks = build_bust(hc, hr, -0.05);
    let layer = composite(&marks, w, h);
    let img = paper_blend(&layer, [250, 248, 242]);

    if let Some(parent) = std::path::Path::new(&out).parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).ok();
        }
    }
    img.save(&out).unwrap();
    println!("wrote {out} ({} marks)", marks.len());
}
