//! field_cover: the finite-means engine executing an Ink program.
//!
//! All composition lives in `ink/cover.ink` (fields -> distinction operators
//! -> quantized marks). This driver only evaluates Ink and renders frames.
//!
//! Outputs (run from the `solemn4d` directory):
//!   export/cover_final.png    final cover, 2x supersampled then reduced
//!   export/cover_process.gif  process animation replayed from mark.tau
//!   export/cover_stages.png   key stages contact sheet
//!   export/cover_marks.txt    timings + finite mark grammar of this drawing

use image::codecs::gif::{GifEncoder, Repeat};
use image::imageops::FilterType;
use image::{Delay, Frame, Rgba, RgbaImage};
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::time::Instant;
use solemn_engine::comic::BlendMode;
use solemn_engine::construct::fieldlang::{partial_stroke, scale_mark, Backdrop};
use solemn_engine::construct::inklang::run_ink;
use solemn_engine::construct::raster::rasterize_mark_into;
use solemn_engine::construct::{Mark, Path, Role, V2};
use solemn_engine::font::FontContext;

const DESIGN_W: f32 = 1000.0;
const DESIGN_H: f32 = 1500.0;

fn sstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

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

/// Replay pre-scaled marks as a process-animation frame at timeline `t`.
fn render_frame(scaled: &[Mark], backdrop: &Backdrop, scale: f32, t: f32) -> RgbaImage {
    let w = (DESIGN_W * scale).round() as u32;
    let h = (DESIGN_H * scale).round() as u32;
    let mut img = RgbaImage::new(w, h);
    let glow = sstep(0.012, 0.10, t);
    let exposure = sstep(0.0, 0.055, t);
    backdrop.paint(&mut img, scale, DESIGN_W, DESIGN_H, glow, exposure);
    for m in scaled {
        if t <= m.tau {
            continue;
        }
        if m.fill {
            let dur = 0.045f32;
            let p = ((t - m.tau) / dur).clamp(0.0, 1.0);
            let e = sstep(0.0, 1.0, p);
            if e <= 0.004 {
                continue;
            }
            let mut mm = m.clone();
            mm.color[3] *= e;
            rasterize_mark_into(&mm, &mut img);
        } else {
            let dur = 0.075f32;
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

fn main() {
    let out = "export";
    fs::create_dir_all(out).ok();

    // ---- evaluate the Ink program ------------------------------------------
    let src_path = "ink/cover.ink";
    let src = fs::read_to_string(src_path).unwrap_or_else(|e| {
        eprintln!("cannot read {src_path}: {e}");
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

    // ---- final: 2x supersample then reduce ---------------------------------
    let t1 = Instant::now();
    let big = render_full(marks, &prog.backdrop, 2.0);
    let t_big = t1.elapsed();
    let t2 = Instant::now();
    let reduced = image::imageops::resize(&big, 1000, 1500, FilterType::Triangle);
    let t_reduce = t2.elapsed();

    let t3 = Instant::now();
    let one = render_full(marks, &prog.backdrop, 1.0);
    let t_one = t3.elapsed();
    one.save(format!("{out}/cover_1x.png")).ok();

    // ---- masthead typography ------------------------------------------------
    let fonts = FontContext::new();
    let mut fin = reduced.clone();
    let cream = [0.955, 0.910, 0.790, 1.0];
    fonts.draw_display_text(&mut fin, "SOLEMN 4D", 44.0, 84.0, 44.0, cream, BlendMode::Normal, 0.97);
    fonts.draw_text(&mut fin, "NO. 01  \u{00B7}  THE SENTINEL", 47.0, 114.0, 15.0, [0.700, 0.770, 0.900, 1.0], BlendMode::Normal, 0.92);
    let rule = Mark::fill(
        Path::polygon(&[
            V2::new(47.0, 126.0), V2::new(283.0, 126.0), V2::new(283.0, 127.6), V2::new(47.0, 127.6),
        ]),
        [0.955, 0.910, 0.790, 0.80],
    )
    .with_role(Role::Flat);
    rasterize_mark_into(&rule, &mut fin);
    fin.save(format!("{out}/cover_final.png")).ok();

    let hash_final = fnv1a(fin.as_raw());
    let hash_1x = fnv1a(one.as_raw());

    // ---- process animation ---------------------------------------------------
    let anim_scale = 0.5f32;
    let scaled: Vec<Mark> = marks.iter().map(|m| scale_mark(m, anim_scale)).collect();
    let n_frames = 84usize;
    let hold = 8usize;
    let ta = Instant::now();
    {
        let file = fs::File::create(format!("{out}/cover_process.gif")).expect("create gif");
        let mut enc = GifEncoder::new_with_speed(std::io::BufWriter::new(file), 14);
        let _ = enc.set_repeat(Repeat::Infinite);
        for i in 0..n_frames {
            let t = (i as f32 / (n_frames - hold - 1) as f32).min(1.0);
            let frame = render_frame(&scaled, &prog.backdrop, anim_scale, t);
            let _ = enc.encode_frame(Frame::from_parts(frame, 0, 0, Delay::from_numer_denom_ms(80, 1)));
        }
    }
    let t_anim = ta.elapsed();

    // ---- contact sheet of stages ---------------------------------------------
    let stages = [0.06f32, 0.14, 0.24, 0.34, 0.46, 0.60, 0.78, 1.0];
    let cell_w = 420u32;
    let cell_h = 630u32;
    let mut sheet = RgbaImage::from_pixel(cell_w * 4, cell_h * 2, Rgba([8, 10, 16, 255]));
    for (k, &st) in stages.iter().enumerate() {
        let fr = render_frame(&scaled, &prog.backdrop, anim_scale, st);
        let small = image::imageops::resize(&fr, cell_w, cell_h, FilterType::Triangle);
        let ox = (k as u32 % 4) * cell_w;
        let oy = (k as u32 / 4) * cell_h;
        image::imageops::replace(&mut sheet, &small, ox as i64, oy as i64);
    }
    sheet.save(format!("{out}/cover_stages.png")).ok();

    // ---- report ---------------------------------------------------------------
    let mut by_role: BTreeMap<String, usize> = BTreeMap::new();
    let mut fills = 0usize;
    let mut strokes = 0usize;
    for m in marks {
        *by_role.entry(format!("{:?}", m.role)).or_insert(0) += 1;
        if m.fill { fills += 1; } else { strokes += 1; }
    }
    let mut rep = fs::File::create(format!("{out}/cover_marks.txt")).expect("report");
    let lines = vec![
        format!("ink source: {src_path} ({} forms parsed from {} bytes)", src.matches('(').count(), src.len()),
        format!("marks: {}  (fills {}, strokes {})", marks.len(), fills, strokes),
        format!("roles: {by_role:?}"),
        format!("ink eval (fields -> distinctions -> marks): {:?}", t_eval),
        format!("raster 2000x3000 (2x SSAA): {:?}", t_big),
        format!("reduce to 1000x1500: {:?}", t_reduce),
        format!("raster 1000x1500 (1x): {:?}", t_one),
        format!("animation {} frames @ 500x750: {:?}", n_frames, t_anim),
        format!("fnv1a big: {:016x}", fnv1a(big.as_raw())),
        format!("fnv1a final: {:016x}", hash_final),
        format!("fnv1a 1x: {:016x}", hash_1x),
    ];
    for l in &lines {
        writeln!(rep, "{l}").ok();
        println!("{l}");
    }
}
