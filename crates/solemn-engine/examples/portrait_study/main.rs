//! portrait_study: render `ink/portrait_study.ink` — a head drawn the way a
//! hand draws: one pen, one nib, one pressure curve per stroke.
//!
//! Every mark in the program is a `gesture`: a trajectory plus a pressure
//! envelope swept by a physical nib. No outlines are derived from fields and
//! no shapes are stacked.
//!
//!   export/portrait_study.png      final plate 1190x1400 (2x supersampled)
//!   export/portrait_study_1x.png   raw 1x render

use image::codecs::gif::{GifEncoder, Repeat};
use image::imageops::FilterType;
use image::{Delay, Frame, RgbaImage};
use solemn_engine::comic::BlendMode;
use solemn_engine::construct::fieldlang::{partial_stroke, scale_mark, Backdrop};
use solemn_engine::construct::inklang::run_ink;
use solemn_engine::construct::raster::rasterize_mark_into;
use solemn_engine::construct::{Mark, Role};
use solemn_engine::font::FontContext;
use std::fs;
use std::time::Instant;

const W: f32 = 1190.0;
const H: f32 = 1400.0;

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
            let p = ((t - m.tau) / 0.05).clamp(0.0, 1.0);
            let e = sstep(0.0, 1.0, p);
            if e <= 0.004 {
                continue;
            }
            let mut mm = m.clone();
            mm.color[3] *= e;
            rasterize_mark_into(&mm, &mut img);
        } else {
            let dur = 0.055f32;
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

/// Paper tooth + a breath of vignette so the plate reads as printed matter.
fn finish(img: &mut RgbaImage) {
    let (w, h) = img.dimensions();
    let wf = w as f32;
    let hf = h as f32;
    for y in 0..h {
        for x in 0..w {
            let nx = (x as f32 / wf - 0.5) * 2.0;
            let ny = (y as f32 / hf - 0.5) * 2.0;
            let vig = 1.0 - 0.10 * (nx * nx + ny * ny).clamp(0.0, 2.0) * 0.5;
            let n = fnv1a(&[
                (x & 0xff) as u8,
                (y & 0xff) as u8,
                ((x >> 8) & 0xff) as u8,
                ((y >> 8) & 0xff) as u8,
            ]);
            let g = ((n & 0xffff) as f32 / 65535.0 - 0.5) * 3.2;
            let p = img.get_pixel_mut(x, y);
            for k in 0..3 {
                p[k] = ((p[k] as f32 * vig + g).clamp(0.0, 255.0)) as u8;
            }
        }
    }
}

fn tracked(fonts: &FontContext, img: &mut RgbaImage, text: &str, x: f32, y: f32, px: f32, color: [f32; 4], track: f32, alpha: f32) -> f32 {
    let mut cx = x;
    for ch in text.chars() {
        let s = ch.to_string();
        fonts.draw_text(img, &s, cx, y, px, color, BlendMode::Normal, alpha);
        cx += fonts.measure_text(&s, px) + px * track;
    }
    cx
}

fn main() {
    let out = "export";
    fs::create_dir_all(out).ok();

    let src = fs::read_to_string("ink/portrait_study.ink").unwrap_or_else(|e| {
        eprintln!("cannot read ink/portrait_study.ink: {e}");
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
    let n_gesture = marks.iter().filter(|m| m.gesture.is_some()).count();
    let n_other = marks.len() - n_gesture;
    let n_fill = marks.iter().filter(|m| m.fill).count();

    let t1 = Instant::now();
    let one = render_full(marks, &prog.backdrop, 1.0);
    let t_one = t1.elapsed();
    one.save(format!("{out}/portrait_study_1x.png")).ok();

    let t2 = Instant::now();
    let big = render_full(marks, &prog.backdrop, 2.0);
    let mut plate = image::imageops::resize(&big, W as u32, H as u32, FilterType::Triangle);
    let t_ss = t2.elapsed();

    finish(&mut plate);

    let fonts = FontContext::new();
    let ink = [0.075, 0.075, 0.10, 1.0];
    let soft = [0.30, 0.29, 0.30, 1.0];
    let red = [0.62, 0.20, 0.14, 1.0];

    // caption bar, bottom
    tracked(&fonts, &mut plate, "SOLEMN 4D", 62.0, 1338.0, 13.0, ink, 0.30, 0.95);
    tracked(&fonts, &mut plate, "STUDY IN PEN  —  ONE NIB, ONE LINE AT A TIME", 62.0, 1362.0, 10.5, soft, 0.22, 0.95);
    tracked(&fonts, &mut plate, "THE SENTINEL  /  PLATE 02", 898.0, 1338.0, 13.0, ink, 0.24, 0.95);
    tracked(&fonts, &mut plate, "GESTURE  ·  PRESSURE  ·  INK", 898.0, 1362.0, 10.5, red, 0.22, 0.95);
    // a hairline rule between the caption
    for x in 62..1128u32 {
        let p = plate.get_pixel_mut(x, 1322);
        let a = 0.34 * (1.0 - ((x as f32 - 595.0) / 533.0).abs().powi(4)).max(0.0);
        let dst = p[0] as f32;
        p[0] = (dst * (1.0 - a) + 20.0 * a) as u8;
        p[1] = (p[1] as f32 * (1.0 - a) + 20.0 * a) as u8;
        p[2] = (p[2] as f32 * (1.0 - a) + 24.0 * a) as u8;
    }

    plate.save(format!("{out}/portrait_study.png")).ok();
    let hash = fnv1a(plate.as_raw());
    println!(
        "ink evaluated in {:?}: {} marks ({} gestures, {} fills, {} other)",
        t_eval, marks.len(), n_gesture, n_fill, n_other
    );
    let roles: Vec<String> = [Role::Contour, Role::Interior, Role::Hatch, Role::Accent, Role::Flat]
        .iter()
        .map(|r| format!("{:?}={}", r, marks.iter().filter(|m| m.role == *r).count()))
        .collect();
    println!("roles: {}", roles.join(" "));
    println!("1x render {:?}, 2x render+reduce {:?}", t_one, t_ss);
    println!("plate hash {hash:016x}");

    if std::env::args().any(|a| a == "--gif") {
        let anim_scale = 0.5f32;
        let scaled: Vec<Mark> = marks.iter().map(|m| scale_mark(m, anim_scale)).collect();
        let n_frames = 110usize;
        let hold = 10usize;
        let ta = Instant::now();
        let file = fs::File::create(format!("{out}/portrait_study_process.gif")).expect("create gif");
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
        println!("gif written in {:?}", ta.elapsed());
    }
}
