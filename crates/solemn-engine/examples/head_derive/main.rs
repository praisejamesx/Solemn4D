//! head_derive: render `ink/head_form.ink` — an Ink-authored SDF form through
//! Form → Project → Select → Hand. Any form can be passed; nothing about the
//! head lives in Rust.
//!
//!   cargo run --release -p solemn-engine --example head_derive
//!   ... --example head_derive -- --yaw 0.6 --out export/head_form_yaw.png
//!   ... --example head_derive -- --pitch -0.2 --jaw 0.82 --out export/head_jaw.png
//!
//! Outputs `export/head_form.png` (2x supersampled plate), `export/head_form_raw.png`
//! (1x render), `export/head_form.svg` (vector backend) and
//! `export/head_form.plate.json` (re-openable plate: source + params + marks),
//! and verifies that the saved plate re-renders bit-identically.

use image::imageops::FilterType;
use image::RgbaImage;
use solemn_engine::construct::derive::{Camera, Hand, Sdf3};
use solemn_engine::construct::fieldlang::{scale_mark, Backdrop};
use solemn_engine::construct::inklang::{parse_params, run_ink_with};
use solemn_engine::construct::raster::rasterize_mark_into;
use solemn_engine::construct::{Mark, Role};
use std::time::Instant;

const W: f32 = 1190.0;
const H: f32 = 1400.0;

/// Same layer order the app's Form panel uses: fills underneath, accents on top.
fn layer_of(r: Role) -> usize {
    match r {
        Role::Flat => 0,
        Role::Construction => 1,
        Role::Hatch => 2,
        Role::Interior => 3,
        Role::Contour => 4,
        Role::Accent => 5,
    }
}

fn render(marks: &[Mark], backdrop: &Backdrop, scale: f32) -> RgbaImage {
    let w = (W * scale).round() as u32;
    let h = (H * scale).round() as u32;
    let mut img = RgbaImage::new(w, h);
    backdrop.paint(&mut img, scale, W, H, 1.0, 1.0);
    let scaled = (scale - 1.0).abs() > 1e-6;
    let mut order: Vec<usize> = (0..marks.len()).collect();
    order.sort_by_key(|&i| layer_of(marks[i].role));
    for i in order {
        let m = &marks[i];
        if scaled {
            rasterize_mark_into(&scale_mark(m, scale), &mut img);
        } else {
            rasterize_mark_into(m, &mut img);
        }
    }
    img
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut overrides: Vec<(String, f32)> = Vec::new();
    let mut out = "export/head_form.png".to_string();
    let mut src_path = "ink/head_form.ink".to_string();
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--out" if i + 1 < args.len() => {
                out = args[i + 1].clone();
                i += 2;
            }
            "--ink" if i + 1 < args.len() => {
                src_path = args[i + 1].clone();
                i += 2;
            }
            flag if flag.starts_with("--") => {
                match args.get(i + 1) {
                    Some(v) => {
                        if let Ok(n) = v.parse::<f32>() {
                            overrides.push((flag[2..].to_string(), n));
                            i += 2;
                        } else {
                            // bare boolean flag: --no-crease etc. handled below
                            overrides.push((flag[2..].to_string(), 1.0));
                            i += 1;
                        }
                    }
                    None => {
                        overrides.push((flag[2..].to_string(), 1.0));
                        i += 1;
                    }
                }
            }
            _ => i += 1,
        }
    }

    let src = std::fs::read_to_string(&src_path).unwrap_or_else(|e| {
        eprintln!("cannot read {src_path}: {e}");
        std::process::exit(1);
    });
    let params = parse_params(&src);

    let t0 = Instant::now();
    let prog = match run_ink_with(&src, W, H, &overrides) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("ink error: {e}");
            std::process::exit(1);
        }
    };
    let t_eval = t0.elapsed();
    let n_gest = prog.marks.iter().filter(|m| m.gesture.is_some()).count();

    if std::env::var("DERIVE_DEBUG").is_ok() {
        for m in &prog.marks {
            let mut minx = f32::MAX;
            let mut miny = f32::MAX;
            let mut maxx = f32::MIN;
            let mut maxy = f32::MIN;
            for s in &m.path.segments {
                let (a, b) = match s {
                    solemn_engine::construct::Segment::Line { from, to } => (*from, *to),
                    solemn_engine::construct::Segment::Cubic { p0, p3, .. } => (*p0, *p3),
                };
                for p in [a, b] {
                    minx = minx.min(p.x);
                    miny = miny.min(p.y);
                    maxx = maxx.max(p.x);
                    maxy = maxy.max(p.y);
                }
            }
            if minx < -40.0 || miny < -40.0 || maxx > W + 40.0 || maxy > H + 40.0 || minx.is_nan() || miny.is_nan() {
                println!(
                    "OUT role={:?} tau={:.3} segs={} bounds=({:.1},{:.1})-({:.1},{:.1})",
                    m.role, m.tau, m.path.segments.len(), minx, miny, maxx, maxy
                );
                for s in &m.path.segments {
                    println!("  {s:?}");
                }
            }
        }
    }

    let t1 = Instant::now();
    let raw = render(&prog.marks, &prog.backdrop, 1.0);
    let t_1x = t1.elapsed();
    let raw_path = out.replace(".png", "_raw.png");
    raw.save(&raw_path).ok();

    let t2 = Instant::now();
    let big = render(&prog.marks, &prog.backdrop, 2.0);
    let mut plate = image::imageops::resize(&big, W as u32, H as u32, FilterType::Triangle);
    let t_2x = t2.elapsed();
    // paper tooth
    finish(&mut plate);
    plate.save(&out).ok();

    // Vector backend: the same Mark IR as an SVG file next to the raster.
    let svg = solemn_engine::construct::svg::marks_to_svg(&prog.marks, Some(&prog.backdrop), W, H);
    let svg_path = out.replace(".png", ".svg");
    std::fs::write(&svg_path, svg.clone()).ok();

    // Persistence self-check on the real plate: save the plate (source +
    // params + Mark IR + layer state), load it back, and confirm the raster
    // and SVG are bit-identical to the live derivation.
    let plate = solemn_engine::construct::plate::Plate {
        version: solemn_engine::construct::plate::PLATE_VERSION,
        name: "FORM: HEAD".to_string(),
        src: src.clone(),
        params: overrides.clone(),
        marks: prog.marks.clone(),
        backdrop: prog.backdrop.clone(),
        vis: [true; 6],
        op: [1.0; 6],
        order: [0, 1, 2, 3, 4, 5],
    };
    let plate_path = out.replace(".png", ".plate.json");
    let roundtrip = (|| -> Result<(bool, bool), String> {
        let json = plate.to_json().map_err(|e| e.to_string())?;
        let back = solemn_engine::construct::plate::Plate::from_json(&json)?;
        std::fs::write(&plate_path, back.to_json_pretty().map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        let again = render(&back.visible_marks(), &back.backdrop, 1.0);
        let raster_ok = again.as_raw() == raw.as_raw();
        let svg_ok = back.to_svg(W, H) == svg;
        Ok((raster_ok, svg_ok))
    })();

    println!(
        "{}: {} marks ({} gestures) eval {:?} | 1x {:?} | 2x {:?}",
        src_path,
        prog.marks.len(),
        n_gest,
        t_eval,
        t_1x,
        t_2x
    );
    for r in ["Contour", "Interior", "Hatch", "Accent"] {
        let c = prog
            .marks
            .iter()
            .filter(|m| format!("{:?}", m.role) == r)
            .count();
        print!("{r}={c} ");
    }
    println!();
    println!("params: {}", params.iter().map(|p| p.name.clone()).collect::<Vec<_>>().join(", "));
    match roundtrip {
        Ok((raster_ok, svg_ok)) => println!(
            "plate roundtrip: raster {} · svg {} · {plate_path}",
            if raster_ok { "IDENTICAL" } else { "DIFFERS" },
            if svg_ok { "IDENTICAL" } else { "DIFFERS" }
        ),
        Err(e) => println!("plate roundtrip FAILED: {e}"),
    }
    println!("saved {out}, {raw_path} and {svg_path}");

    // Silence unused warnings if derive types are not referenced in a build.
    let _ = std::any::type_name::<(Sdf3, Camera, Hand)>();
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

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
