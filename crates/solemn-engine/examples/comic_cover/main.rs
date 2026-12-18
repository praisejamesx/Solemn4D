//! comic_cover: render `ink/sentinel_cover.ink` as a finished comic cover.
//!
//! Art (sky, sun, skyline, rain, hero, sword, scarf, halftone) is one Ink
//! program. This driver evaluates it, rasterizes at 2x and back down, applies
//! print finishing (grain + vignette), and sets comic trade dress typography.
//!
//!   export/sentinel_cover.png       final cover 1200x1800
//!   export/sentinel_cover_1x.png    raw art without typography
//!   export/sentinel_cover_process.gif  (pass --gif)

use image::codecs::gif::{GifEncoder, Repeat};
use image::imageops::FilterType;
use image::{Delay, Frame, Rgba, RgbaImage};
use std::fs;
use std::io::Write;
use std::time::Instant;
use solemn_engine::comic::BlendMode;
use solemn_engine::construct::fieldlang::{partial_stroke, scale_mark, Backdrop};
use solemn_engine::construct::inklang::run_ink;
use solemn_engine::construct::raster::rasterize_mark_into;
use solemn_engine::construct::{Mark, Role};
use solemn_engine::font::FontContext;

const W: f32 = 1200.0;
const H: f32 = 1800.0;

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn render_full(marks: &[Mark], backdrop: &Backdrop, scale: f32) -> RgbaImage {
    let w = (W * scale).round() as u32;
    let h = (H * scale).round() as u32;
    let mut img = RgbaImage::new(w, h);
    backdrop.paint(&mut img, scale, W, H, 1.0, 1.0);
    let scaled = (scale - 1.0).abs() > 1e-6;
    for m in marks {
        if scaled {
            rasterize_mark_into(&scale_mark(m, scale), &mut img);
        } else {
            rasterize_mark_into(m, &mut img);
        }
    }
    img
}

fn sstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn render_frame(scaled: &[Mark], backdrop: &Backdrop, scale: f32, t: f32) -> RgbaImage {
    let w = (W * scale).round() as u32;
    let h = (H * scale).round() as u32;
    let mut img = RgbaImage::new(w, h);
    backdrop.paint(&mut img, scale, W, H, 1.0, 1.0);
    for m in scaled {
        if t <= m.tau {
            continue;
        }
        if m.fill {
            let dur = 0.04f32;
            let p = ((t - m.tau) / dur).clamp(0.0, 1.0);
            let e = sstep(0.0, 1.0, p);
            if e <= 0.004 {
                continue;
            }
            let mut mm = m.clone();
            mm.color[3] *= e;
            rasterize_mark_into(&mm, &mut img);
        } else {
            let dur = 0.07f32;
            let p = ((t - m.tau) / dur).clamp(0.0, 1.0);
            if p <= 0.0 {
                continue;
            }
            if p >= 1.0 {
                rasterize_mark_into(m, &mut img);
            } else if let Some(mm) = partial_stroke(m, p) {
                rasterize_mark_into(&mm, &mut img);
            }
        }
    }
    img
}

fn rect(img: &mut RgbaImage, x0: f32, y0: f32, x1: f32, y1: f32, c: [u8; 4]) {
    let (w, h) = img.dimensions();
    let xa = x0.max(0.0) as u32;
    let ya = y0.max(0.0) as u32;
    let xb = (x1.ceil() as u32).min(w);
    let yb = (y1.ceil() as u32).min(h);
    for y in ya..yb {
        for x in xa..xb {
            let p = img.get_pixel_mut(x, y);
            *p = Rgba(c);
        }
    }
}

fn rect_line(img: &mut RgbaImage, x0: f32, y0: f32, x1: f32, y1: f32, w: f32, c: [u8; 4]) {
    rect(img, x0, y0, x1, y0 + w, c);
    rect(img, x0, y1 - w, x1, y1, c);
    rect(img, x0, y0, x0 + w, y1, c);
    rect(img, x1 - w, y0, x1, y1, c);
}

/// Letter-spaced caps; returns the end x.
fn tracked(fonts: &FontContext, img: &mut RgbaImage, text: &str, x: f32, y: f32, px: f32, color: [f32; 4], track: f32, alpha: f32) -> f32 {
    let mut cx = x;
    for ch in text.chars() {
        let s = ch.to_string();
        fonts.draw_text(img, &s, cx, y, px, color, BlendMode::Normal, alpha);
        cx += fonts.measure_text(&s, px) + px * track;
    }
    cx
}

fn tracked_width(fonts: &FontContext, text: &str, px: f32, track: f32) -> f32 {
    let mut w = 0.0;
    for ch in text.chars() {
        w += fonts.measure_text(&ch.to_string(), px) + px * track;
    }
    w
}

fn vignette_and_grain(img: &mut RgbaImage) {
    let (w, h) = img.dimensions();
    let wf = w as f32;
    let hf = h as f32;
    for y in 0..h {
        for x in 0..w {
            let nx = (x as f32 / wf - 0.5) * 2.0;
            let ny = (y as f32 / hf - 0.5) * 2.0;
            let r2 = (nx * nx + ny * ny) * 0.5;
            let vig = 1.0 - 0.22 * r2.clamp(0.0, 1.6);
            // fine deterministic print grain
            let n = fnv1a(&[(x & 0xff) as u8, (y & 0xff) as u8, ((x >> 8) & 0xff) as u8, ((y >> 8) & 0xff) as u8]);
            let g = ((n & 0xffff) as f32 / 65535.0 - 0.5) * 7.0;
            let p = img.get_pixel_mut(x, y);
            for k in 0..3 {
                p[k] = ((p[k] as f32 * vig + g).clamp(0.0, 255.0)) as u8;
            }
        }
    }
}

fn main() {
    let out = "export";
    fs::create_dir_all(out).ok();

    let src = fs::read_to_string("ink/sentinel_cover.ink").unwrap_or_else(|e| {
        eprintln!("cannot read ink/sentinel_cover.ink: {e}");
        std::process::exit(1);
    });
    let t0 = Instant::now();
    let prog = match run_ink(&src, W, H) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("ink error: {e}");
            std::process::exit(1);
        }
    };
    let t_eval = t0.elapsed();
    let marks = &prog.marks;
    let n_contour = marks.iter().filter(|m| m.role == Role::Contour).count();
    let n_interior = marks.iter().filter(|m| m.role == Role::Interior).count();
    let n_guide = marks.iter().filter(|m| m.role == Role::Construction).count();
    let n_fill = marks.iter().filter(|m| m.fill).count();

    let t1 = Instant::now();
    let one = render_full(marks, &prog.backdrop, 1.0);
    let t_one = t1.elapsed();
    one.save(format!("{out}/sentinel_cover_1x.png")).ok();

    let t2 = Instant::now();
    let big = render_full(marks, &prog.backdrop, 2.0);
    let mut cover = image::imageops::resize(&big, W as u32, H as u32, FilterType::Triangle);
    let t_ss = t2.elapsed();

    vignette_and_grain(&mut cover);

    // ---- comic trade dress --------------------------------------------------
    let fonts = FontContext::new();
    let ink = [0.045, 0.05, 0.07, 1.0];
    let cream = [0.955, 0.925, 0.855, 1.0];
    let cream_dim = [0.80, 0.78, 0.72, 1.0];
    let red = [0.86, 0.23, 0.17, 1.0];
    let red_deep = [0.55, 0.11, 0.10, 1.0];
    let dark = [0.028, 0.034, 0.055, 1.0];

    // publisher box (top-left)
    rect(&mut cover, 48.0, 36.0, 232.0, 92.0, [10, 12, 20, 255]);
    rect_line(&mut cover, 48.0, 36.0, 232.0, 92.0, 2.0, [235, 224, 202, 255]);
    fonts.draw_display_text(&mut cover, "SOLEMN4D", 59.0, 70.0, 25.0, cream, BlendMode::Normal, 1.0);
    tracked(&fonts, &mut cover, "COMICS  ·  ENGINE", 60.0, 85.0, 8.5, cream_dim, 0.16, 0.9);

    // issue / price box (top-right)
    tracked(&fonts, &mut cover, "ISSUE", 1062.0, 54.0, 12.0, cream_dim, 0.2, 0.95);
    fonts.draw_display_text(&mut cover, "01", 1074.0, 108.0, 62.0, red, BlendMode::Normal, 1.0);
    fonts.draw_display_text(&mut cover, "01", 1070.0, 104.0, 62.0, cream, BlendMode::Normal, 1.0);
    tracked(&fonts, &mut cover, "$4.99  ·  ONE-SHOT", 1008.0, 126.0, 11.0, cream, 0.14, 1.0);
    rect(&mut cover, 1008.0, 134.0, 1132.0, 136.0, [216, 58, 42, 220]);

    // masthead: THE SENTINEL — heavy display with red + ink extrusion
    let title = "THE SENTINEL";
    let base_px = 150.0f32;
    let mw = fonts.measure_display(title, base_px);
    let px = (base_px * 1040.0 / mw.max(1.0)).min(172.0);
    let tw = fonts.measure_display(title, px);
    let tx = (W - tw) * 0.5;
    let ty = 224.0;
    // hard shadow + extrusion
    for k in (1..=6).rev() {
        let o = k as f32;
        fonts.draw_display_text(&mut cover, title, tx + o * 1.4, ty + o * 1.7, px, [0.02, 0.025, 0.04, 1.0], BlendMode::Normal, 0.9);
    }
    fonts.draw_display_text(&mut cover, title, tx + 7.0, ty + 8.0, px, red_deep, BlendMode::Normal, 1.0);
    fonts.draw_display_text(&mut cover, title, tx + 4.0, ty + 4.5, px, red, BlendMode::Normal, 1.0);
    fonts.draw_display_text(&mut cover, title, tx, ty, px, cream, BlendMode::Normal, 1.0);

    // tagline bar
    let tag = "NO GODS. NO MASTERS. ONLY THE BLADE.";
    let tpx = 15.0f32;
    let twd = tracked_width(&fonts, tag, tpx, 0.24);
    let tx0 = (W - twd) * 0.5;
    let bar_y = 244.0;
    rect(&mut cover, tx0 - 26.0, bar_y + 5.0, tx0 + twd + 20.0, bar_y + 7.0, [216, 58, 42, 230]);
    tracked(&fonts, &mut cover, tag, tx0, bar_y, tpx, cream, 0.24, 0.96);

    // barcode box (bottom right, above credits)
    let bx = 1016.0;
    let by = 1588.0;
    rect(&mut cover, bx, by, bx + 136.0, by + 104.0, [242, 238, 228, 245]);
    rect_line(&mut cover, bx, by, bx + 136.0, by + 104.0, 1.5, [20, 20, 24, 255]);
    let mut cx = bx + 12.0;
    let mut bi = 0u32;
    while cx < bx + 124.0 {
        let wbar = if bi % 3 == 0 { 3.0 } else if bi % 3 == 1 { 2.0 } else { 1.2 };
        rect(&mut cover, cx, by + 10.0, cx + wbar, by + 78.0, [14, 14, 18, 255]);
        cx += wbar + if bi % 2 == 0 { 2.6 } else { 1.6 };
        bi += 1;
    }
    tracked(&fonts, &mut cover, "0 45000 00001 1", bx + 14.0, by + 96.0, 10.0, [0.1, 0.1, 0.12, 1.0], 0.12, 1.0);

    // credits bar
    rect(&mut cover, 0.0, 1716.0, W, H, [4, 6, 11, 255]);
    rect(&mut cover, 0.0, 1716.0, W, 1719.0, [216, 58, 42, 255]);
    tracked(&fonts, &mut cover, "STORY & ART — SOLEMN4D CONSTRUCTIVE ENGINE", 52.0, 1754.0, 13.0, cream, 0.16, 0.96);
    tracked(&fonts, &mut cover, "FIELDS  ·  DISTINCTIONS  ·  MARKS  ·  INK", 52.0, 1780.0, 10.5, cream_dim, 0.16, 0.85);
    tracked(&fonts, &mut cover, "THE SENTINEL  #01", 880.0, 1754.0, 13.0, cream, 0.16, 0.96);
    tracked(&fonts, &mut cover, "FOUNDING EDITION  ·  2026", 880.0, 1780.0, 10.5, cream_dim, 0.16, 0.85);

    cover.save(format!("{out}/sentinel_cover.png")).ok();
    let hash = fnv1a(cover.as_raw());
    println!(
        "ink evaluated in {:?}: {} marks ({} contour, {} interior, {} construction, {} fills)",
        t_eval, marks.len(), n_contour, n_interior, n_guide, n_fill
    );
    println!("1x render {:?}, 2x render+reduce {:?}", t_one, t_ss);
    println!("cover hash {hash:016x}");

    if std::env::args().any(|a| a == "--gif") {
        let anim_scale = 0.5f32;
        let scaled: Vec<Mark> = marks.iter().map(|m| scale_mark(m, anim_scale)).collect();
        let n_frames = 96usize;
        let hold = 10usize;
        let ta = Instant::now();
        let file = fs::File::create(format!("{out}/sentinel_cover_process.gif")).expect("create gif");
        let mut enc = GifEncoder::new_with_speed(std::io::BufWriter::new(file), 10);
        let _ = enc.set_repeat(Repeat::Infinite);
        for i in 0..n_frames + hold {
            let t = if i < n_frames {
                (i as f32 / (n_frames - 1) as f32).powf(0.95)
            } else {
                1.05
            };
            let fr = render_frame(&scaled, &prog.backdrop, anim_scale, t);
            let _ = enc.encode_frame(Frame::from_parts(fr, 0, 0, Delay::from_numer_denom_ms(55, 1)));
        }
        drop(enc);
        let _ = std::io::stdout().flush();
        println!("gif written in {:?}", ta.elapsed());
    }
}
