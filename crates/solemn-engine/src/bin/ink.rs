//! `ink` — run a construct-language program and write a PNG.
//!
//!   ink <program.ink> <out.png> [t] [w] [h] [--sheet N]
//!
//! The engine is compiled once; after that, editing a `.ink` program and
//! re-running is instant (no Rust compile). `t` is passed into the program as a
//! variable, so animation is just re-evaluation at successive `t`.
//! `--sheet N` tiles N frames (t = 0..1) into one contact sheet.

use image::{Rgba, RgbaImage};
use solemn_engine::lang;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 2 {
        eprintln!("usage: ink <program.ink> <out.png> [t] [w] [h] [--sheet N]");
        std::process::exit(1);
    }

    let program = &args[0];
    let out = &args[1];

    let mut t = 0.0f32;
    let mut w = 900u32;
    let mut h = 1400u32;
    let mut sheet: Option<usize> = None;

    let mut i = 2;
    let mut pos = 0;
    while i < args.len() {
        if args[i] == "--sheet" {
            if i + 1 < args.len() {
                sheet = args[i + 1].parse().ok();
                i += 2;
            } else {
                i += 1;
            }
        } else {
            match pos {
                0 => t = args[i].parse().unwrap_or(0.0),
                1 => w = args[i].parse().unwrap_or(w),
                2 => h = args[i].parse().unwrap_or(h),
                _ => {}
            }
            pos += 1;
            i += 1;
        }
    }

    let src = std::fs::read_to_string(program).unwrap_or_else(|e| {
        eprintln!("cannot read {}: {}", program, e);
        std::process::exit(1);
    });

    if let Some(n) = sheet {
        let n = n.max(1);
        let mut canvas = RgbaImage::from_pixel(w * n as u32, h, Rgba([0, 0, 0, 0]));
        for k in 0..n {
            let tt = if n == 1 {
                0.0
            } else {
                k as f32 / (n - 1) as f32
            };
            match lang::run(&src, w, h, tt) {
                Ok(img) => image::imageops::overlay(&mut canvas, &img, (k as i64) * w as i64, 0),
                Err(e) => {
                    eprintln!("frame {} error: {}", k, e);
                    std::process::exit(1);
                }
            }
        }
        canvas.save(out).unwrap_or_else(|e| {
            eprintln!("cannot save {}: {}", out, e);
            std::process::exit(1);
        });
        println!("wrote {} ({} frames, {}x{})", out, n, w * n as u32, h);
    } else {
        match lang::run(&src, w, h, t) {
            Ok(img) => {
                img.save(out).unwrap_or_else(|e| {
                    eprintln!("cannot save {}: {}", out, e);
                    std::process::exit(1);
                });
                println!("wrote {} at t={} ({}x{})", out, t, w, h);
            }
            Err(e) => {
                eprintln!("error: {}", e);
                std::process::exit(1);
            }
        }
    }
}
