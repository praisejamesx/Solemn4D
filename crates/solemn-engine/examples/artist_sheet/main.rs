//! artist_sheet: render `ink/figure.ink` as a construction / model sheet.
//!
//! The drawing lives in Ink. This driver only evaluates it, rasterizes the
//! marks (supersampled), adds the sheet typography, and writes the exports:
//!   export/figure_1x.png       raw art at design resolution
//!   export/figure_sheet.png    finished sheet at 1400x1900
//!   export/figure_process.gif  mark-by-mark process replay (tau ordered)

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

const DESIGN_W: f32 = 1400.0;
const DESIGN_H: f32 = 1900.0;

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn render_full(marks: &[Mark], backdrop: &Backdrop, scale: f32) -> RgbaImage {
    let w = (DESIGN_W * scale).round() as u32;
    let h = (DESIGN_H * scale).round() as u32;
    let mut img = RgbaImage::new(w, h);
    backdrop.paint(&mut img, scale, DESIGN_W, DESIGN_H, 1.0, 1.0);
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
    let w = (DESIGN_W * scale).round() as u32;
    let h = (DESIGN_H * scale).round() as u32;
    let mut img = RgbaImage::new(w, h);
    backdrop.paint(&mut img, scale, DESIGN_W, DESIGN_H, 1.0, 1.0);
    for m in scaled {
        if t <= m.tau {
            continue;
        }
        if m.fill {
            let dur = 0.035f32;
            let p = ((t - m.tau) / dur).clamp(0.0, 1.0);
            let e = sstep(0.0, 1.0, p);
            if e <= 0.004 {
                continue;
            }
            let mut mm = m.clone();
            mm.color[3] *= e;
            rasterize_mark_into(&mm, &mut img);
        } else {
            let dur = 0.06f32;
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

fn label(fonts: &FontContext, img: &mut RgbaImage, text: &str, x: f32, y: f32, px: f32, color: [f32; 4], alpha: f32) {
    fonts.draw_text(img, text, x, y, px, color, BlendMode::Normal, alpha);
}

fn small_caps(fonts: &FontContext, img: &mut RgbaImage, text: &str, x: f32, y: f32, px: f32, color: [f32; 4]) {
    // Letter-spaced caps for sheet annotations.
    let mut cx = x;
    let track = px * 0.14;
    for ch in text.chars() {
        let s = ch.to_string();
        fonts.draw_text(img, &s, cx, y, px, color, BlendMode::Normal, 0.92);
        let w = fonts.measure_text(&s, px);
        cx += w + track;
    }
}

fn main() {
    let out = "export";
    fs::create_dir_all(out).ok();

    let src = fs::read_to_string("ink/figure.ink").unwrap_or_else(|e| {
        eprintln!("cannot read ink/figure.ink: {e}");
        std::process::exit(1);
    });

    let t0 = Instant::now();
    let prog = match run_ink(&src, DESIGN_W, DESIGN_H) {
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

    // Raw 1x art (no typography).
    let t1 = Instant::now();
    let one = render_full(marks, &prog.backdrop, 1.0);
    let t_one = t1.elapsed();
    one.save(format!("{out}/figure_1x.png")).ok();

    // Supersampled final.
    let t2 = Instant::now();
    let ss = 2.0f32;
    let big = render_full(marks, &prog.backdrop, ss);
    let mut sheet = image::imageops::resize(&big, DESIGN_W as u32, DESIGN_H as u32, FilterType::Triangle);
    let t_ss = t2.elapsed();

    // ---- sheet typography ---------------------------------------------------
    let fonts = FontContext::new();
    let ink = [0.105, 0.105, 0.118, 1.0];
    let muted = [0.36, 0.35, 0.33, 1.0];
    let accent = [0.70, 0.23, 0.165, 1.0];
    let rule = [0.105, 0.105, 0.118, 0.85];

    fonts.draw_display_text(&mut sheet, "SOLEMN 4D", 76.0, 108.0, 38.0, ink, BlendMode::Normal, 0.96);
    small_caps(&fonts, &mut sheet, "THE SENTINEL", 79.0, 140.0, 14.5, accent);
    small_caps(&fonts, &mut sheet, "RIG & CONSTRUCTION STUDY", 268.0, 140.0, 14.5, muted);
    small_caps(&fonts, &mut sheet, "SHEET 01 / FRONT", 1170.0, 140.0, 14.5, muted);
    // hairline rule under the header
    let mut y = 158;
    while y < 161 {
        for x in 78..1324 {
            sheet.put_pixel(x, y, Rgba([27, 27, 31, 70]));
        }
        y += 1;
    }

    // Ruler numerals for the head-unit scale (ticks are drawn in Ink).
    for k in 0..=8 {
        let yy = 250.0 + k as f32 * 150.0 + 4.0;
        label(&fonts, &mut sheet, &format!("{k}"), 92.0, yy, 14.0, muted, 0.8);
    }
    small_caps(&fonts, &mut sheet, "HEADS", 88.0, 1578.0, 12.0, muted);

    // Panel captions.
    small_caps(&fonts, &mut sheet, "01  /  FULL FIGURE — CONTRAPPOSTO", 300.0, 1692.0, 14.0, ink);
    label(&fonts, &mut sheet, "gesture, construction masses, derived contour and interior landmarks from one rig", 300.0, 1718.0, 15.0, muted, 0.92);
    small_caps(&fonts, &mut sheet, "HEAD STUDIES — FRONT / THREE-QUARTER / PROFILE", 760.0, 770.0, 13.0, ink);
    small_caps(&fonts, &mut sheet, "COMPONENT: SCAR — SAME DEFINITION, THREE HEADS", 760.0, 794.0, 11.5, accent);
    small_caps(&fonts, &mut sheet, "MASS FIELD  →  MEDIAL SKELETON", 760.0, 1120.0, 12.5, ink);
    small_caps(&fonts, &mut sheet, "HAND / OPEN", 1080.0, 1120.0, 12.5, ink);
    small_caps(&fonts, &mut sheet, "FOOT / PROFILE", 1215.0, 1120.0, 12.5, ink);
    small_caps(&fonts, &mut sheet, "PASSES", 760.0, 1570.0, 12.0, muted);
    label(&fonts, &mut sheet, "01 gesture  ·  02 masses  ·  03 field contour  ·  04 interior  ·  05 accent", 760.0, 1596.0, 14.0, muted, 0.92);

    // footer rule
    for x in 76..1324 {
        sheet.put_pixel(x, 1762, Rgba([27, 27, 31, 55]));
    }
    small_caps(&fonts, &mut sheet, "SOLEMN4D — CONSTRUCTIVE DRAWING ENGINE", 78.0, 1792.0, 11.5, muted);
    small_caps(&fonts, &mut sheet, "FIELDS → DISTINCTIONS → MARK → INK", 1000.0, 1792.0, 11.5, muted);

    sheet.save(format!("{out}/figure_sheet.png")).ok();
    let hash = fnv1a(sheet.as_raw());

    println!("ink evaluated in {:?}: {} marks ({} contour, {} interior, {} construction, {} fills)", t_eval, marks.len(), n_contour, n_interior, n_guide, n_fill);
    println!("1x render {:?}, 2x render+reduce {:?}", t_one, t_ss);
    println!("sheet hash {hash:016x}");

    // ---- process animation (optional: pass --gif) -----------------------------
    if std::env::args().any(|a| a == "--gif") {
        let anim_scale = 0.5f32;
        let scaled: Vec<Mark> = marks.iter().map(|m| scale_mark(m, anim_scale)).collect();
        let n_frames = 90usize;
        let hold = 10usize;
        let ta = Instant::now();
        let file = fs::File::create(format!("{out}/figure_process.gif")).expect("create gif");
        let mut enc = GifEncoder::new_with_speed(std::io::BufWriter::new(file), 12);
        let _ = enc.set_repeat(Repeat::Infinite);
        for i in 0..n_frames + hold {
            let t = if i < n_frames {
                (i as f32 / (n_frames - 1) as f32).powf(0.92)
            } else {
                1.05
            };
            let fr = render_frame(&scaled, &prog.backdrop, anim_scale, t);
            let frame = Frame::from_parts(fr, 0, 0, Delay::from_numer_denom_ms(50, 1));
            let _ = enc.encode_frame(frame);
        }
        drop(enc);
        let _ = std::io::stdout().flush();
        println!("gif written in {:?}", ta.elapsed());
    }
}
