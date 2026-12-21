//! head_derive: render `ink/head_form.ink` — an Ink-authored SDF form through
//! Form → Project → Select → Hand. Any form can be passed; nothing about the
//! head lives in Rust.
//!
//!   head_derive --out export/v2.png                  full plate (2x supersampled)
//!   head_derive --draft --out export/v2_draft.png   1x fast preview (coarse fills/derive)
//!   head_derive --draft --watch --out export/live.png   re-render whenever the ink changes
//!   head_derive --check --out export/v2.png          also verify the plate round-trip
//!   head_derive --yaw 0.6 --out export/head_yaw.png  override any @param
//!
//! Full mode writes `<out>` (2x supersampled + paper tooth), `<out>_raw.png`
//! (1x render) and `<out>.svg` (vector backend). `--check` additionally writes
//! `<out>.plate.json` and confirms the saved plate re-renders bit-identically.

use image::imageops::FilterType;
use image::RgbaImage;
use solemn_engine::construct::derive::{Camera, Hand, Sdf3};
use solemn_engine::construct::fieldlang::{scale_mark, Backdrop};
use solemn_engine::construct::inklang::{parse_params, run_ink_stream, InkOpts};
use solemn_engine::construct::raster::rasterize_mark_into;
use solemn_engine::construct::{Mark, Role};
use std::time::{Duration, Instant};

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
    let prof = std::env::var("RENDER_DEBUG").is_ok();
    let mut times: Vec<(u128, usize)> = Vec::new();
    for i in order {
        let m = &marks[i];
        let t = Instant::now();
        if scaled {
            rasterize_mark_into(&scale_mark(m, scale), &mut img);
        } else {
            rasterize_mark_into(m, &mut img);
        }
        if prof {
            times.push((t.elapsed().as_micros(), i));
        }
    }
    if prof {
        times.sort_by(|a, b| b.0.cmp(&a.0));
        let total: u128 = times.iter().map(|x| x.0).sum();
        println!("render {:.1}x: {} marks total {:.0} ms", scale, marks.len(), total as f32 / 1000.0);
        for &(us, i) in times.iter().take(14) {
            let m = &marks[i];
            let mut bb = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
            for s in &m.path.segments {
                let (a, b) = match s {
                    solemn_engine::construct::Segment::Line { from, to } => (*from, *to),
                    solemn_engine::construct::Segment::Cubic { p0, p3, .. } => (*p0, *p3),
                };
                for p in [a, b] {
                    bb.0 = bb.0.min(p.x);
                    bb.1 = bb.1.min(p.y);
                    bb.2 = bb.2.max(p.x);
                    bb.3 = bb.3.max(p.y);
                }
            }
            println!(
                "  {:6.1} ms  mark {:4} role={:?} fill={} gesture={} segs={} w={:.1} bbox=({:.0},{:.0})-({:.0},{:.0})",
                us as f32 / 1000.0, i, m.role, m.fill, m.gesture.is_some(), m.path.segments.len(), m.width.default,
                bb.0, bb.1, bb.2, bb.3
            );
        }
    }
    img
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut overrides: Vec<(String, f32)> = Vec::new();
    let mut out = "export/head_form.png".to_string();
    let mut src_path = "ink/head_form.ink".to_string();
    let mut draft = false;
    let mut watch = false;
    let mut check = false;
    let mut bench_append = false;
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
            "--draft" => {
                draft = true;
                i += 1;
            }
            "--watch" => {
                watch = true;
                i += 1;
            }
            "--check" => {
                check = true;
                i += 1;
            }
            "--bench-append" => {
                bench_append = true;
                i += 1;
            }
            flag if flag.starts_with("--") => {
                match args.get(i + 1) {
                    Some(v) => {
                        if let Ok(n) = v.parse::<f32>() {
                            overrides.push((flag[2..].to_string(), n));
                            i += 2;
                        } else {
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

    let mut last_mtime: Option<std::time::SystemTime> = None;
    let mut first = true;
    loop {
        let mtime = std::fs::metadata(&src_path).ok().and_then(|m| m.modified().ok());
        if watch && !first && mtime.is_some() && mtime == last_mtime {
            std::thread::sleep(Duration::from_millis(60));
            continue;
        }
        if watch && !first && mtime.is_none() {
            std::thread::sleep(Duration::from_millis(120));
            continue;
        }
        first = false;
        last_mtime = mtime;
        let ok = render_once(&src_path, &out, &overrides, draft, check, bench_append);
        if !watch {
            if !ok {
                std::process::exit(1);
            }
            break;
        }
        println!("watching {src_path} …");
    }
}

fn render_once(
    src_path: &str,
    out: &str,
    overrides: &[(String, f32)],
    draft: bool,
    check: bool,
    bench_append: bool,
) -> bool {
    let t_all = Instant::now();
    let src = match std::fs::read_to_string(src_path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("cannot read {src_path}: {e}");
            return false;
        }
    };
    let params = parse_params(&src);

    let t0 = Instant::now();
    let opts = InkOpts { draft, cancel: None };
    let prog = match run_ink_stream(&src, W, H, overrides, &opts, &mut |_, _| {}) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("ink error: {e}");
            return false;
        }
    };
    let t_eval = t0.elapsed();
    let n_gest = prog.marks.iter().filter(|m| m.gesture.is_some()).count();

    // `--bench-append`: simulate the Hand → Ink path. Serialize a fresh hand
    // gesture, append it to the source, and re-evaluate in this process (the
    // heavy-builtin cache is warm, exactly like the app's next edit).
    if bench_append && !draft {
        use solemn_engine::construct::inkout::mark_to_ink;
        use solemn_engine::construct::pen::{pull, Pen};
        use solemn_engine::construct::{Path, V2};
        let pts: Vec<V2> = (0..=24)
            .map(|k| {
                let t = k as f32 / 24.0;
                V2::new(
                    220.0 + t * 320.0,
                    820.0 - (t * std::f32::consts::PI).sin() * 120.0,
                )
            })
            .collect();
        let pen = Pen {
            width: 5.0,
            min_ratio: 0.22,
            aspect: 0.88,
            angle: 35f32.to_radians(),
            drift: 8f32.to_radians(),
            flow: 0.95,
            soft: 0.75,
            wobble: 0.10,
            dry: 0.02,
        };
        let g = Mark::gesture(
            Path::open_spline(&pts),
            pen,
            pull(),
            [0.078, 0.078, 0.102, 1.0],
            Role::Contour,
            0.9,
            0,
        );
        let line = mark_to_ink(&g).expect("hand gesture serializes to Ink");
        let mut src2 = src.clone();
        if !src2.ends_with('\n') {
            src2.push('\n');
        }
        src2.push_str("\n; @hand - drawn on the canvas in FORM mode; each line is ordinary Ink\n");
        src2.push_str(&line);
        src2.push('\n');
        let t = Instant::now();
        match run_ink_stream(&src2, W, H, overrides, &opts, &mut |_, _| {}) {
            Ok(p2) => {
                let warm = t.elapsed();
                // The appended stroke must be the only change: identical prefix.
                let prefix_same = serde_json::to_string(&prog.marks).ok()
                    == p2.marks.get(..prog.marks.len())
                        .and_then(|m| serde_json::to_string(m).ok());
                println!(
                    "bench append: warm eval {:?} | marks {} -> {} (+{}) | prefix identical: {} | ink line {} chars",
                    warm,
                    prog.marks.len(),
                    p2.marks.len(),
                    p2.marks.len() as i64 - prog.marks.len() as i64,
                    prefix_same,
                    line.len()
                );
            }
            Err(e) => println!("bench append FAILED: {e}"),
        }
        // Same edit with a cold cache key (draft quality) for comparison.
        let t = Instant::now();
        let dopts = InkOpts { draft: true, cancel: None };
        match run_ink_stream(&src2, W, H, overrides, &dopts, &mut |_, _| {}) {
            Ok(p3) => println!(
                "bench append: draft (cold key) eval {:?} | marks {}",
                t.elapsed(),
                p3.marks.len()
            ),
            Err(e) => println!("bench append draft FAILED: {e}"),
        }
    }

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
                    m.role,
                    m.tau,
                    m.path.segments.len(),
                    minx,
                    miny,
                    maxx,
                    maxy
                );
            }
            if let Some(g) = &m.gesture {
                println!("  gesture pen.width={:.2} pressure knots={}", g.pen.width, g.pressure.len());
            }
        }
    }

    if draft {
        // Preview quality: half-resolution raster (4x fewer pixels), no paper
        // tooth, no SVG/plate work. Full quality is a separate `--out` run.
        let t1 = Instant::now();
        let raw = render(&prog.marks, &prog.backdrop, 0.5);
        let t_1x = t1.elapsed();
        raw.save(out).ok();
        println!(
            "{}: {} marks | draft eval {:?} | preview {:?} | wall {:?} -> {out}",
            src_path,
            prog.marks.len(),
            t_eval,
            t_1x,
            t_all.elapsed()
        );
        return true;
    }

    let raw_path = out.replace(".png", "_raw.png");
    let t1 = Instant::now();
    let raw = render(&prog.marks, &prog.backdrop, 1.0);
    let t_1x = t1.elapsed();
    raw.save(&raw_path).ok();

    let t2 = Instant::now();
    let big = render(&prog.marks, &prog.backdrop, 2.0);
    let mut plate = image::imageops::resize(&big, W as u32, H as u32, FilterType::Triangle);
    let t_2x = t2.elapsed();
    // paper tooth
    finish(&mut plate);
    plate.save(out).ok();

    // Vector backend: the same Mark IR as an SVG file next to the raster.
    let svg = solemn_engine::construct::svg::marks_to_svg(&prog.marks, Some(&prog.backdrop), W, H);
    let svg_path = out.replace(".png", ".svg");
    std::fs::write(&svg_path, svg.clone()).ok();

    // Persistence self-check on the real plate (opt-in with --check): save the
    // plate, load it back, and confirm the raster and SVG are bit-identical.
    let plate_path = out.replace(".png", ".plate.json");
    let roundtrip = if check {
        let plate = solemn_engine::construct::plate::Plate {
            version: solemn_engine::construct::plate::PLATE_VERSION,
            name: "FORM: HEAD".to_string(),
            src: src.clone(),
            params: overrides.to_vec(),
            marks: prog.marks.clone(),
            backdrop: prog.backdrop.clone(),
            vis: [true; 6],
            op: [1.0; 6],
            order: [0, 1, 2, 3, 4, 5],
        };
        Some((|| -> Result<(bool, bool), String> {
            let json = plate.to_json().map_err(|e| e.to_string())?;
            let back = solemn_engine::construct::plate::Plate::from_json(&json)?;
            std::fs::write(&plate_path, back.to_json_pretty().map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
            let again = render(&back.visible_marks(), &back.backdrop, 1.0);
            let raster_ok = again.as_raw() == raw.as_raw();
            let svg_ok = back.to_svg(W, H) == svg;
            Ok((raster_ok, svg_ok))
        })())
    } else {
        None
    };

    println!(
        "{}: {} marks ({} gestures) eval {:?} | 1x {:?} | 2x {:?} | wall {:?}",
        src_path,
        prog.marks.len(),
        n_gest,
        t_eval,
        t_1x,
        t_2x,
        t_all.elapsed()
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
    if let Some(rt) = roundtrip {
        match rt {
            Ok((raster_ok, svg_ok)) => println!(
                "plate roundtrip: raster {} · svg {} · {plate_path}",
                if raster_ok { "IDENTICAL" } else { "DIFFERS" },
                if svg_ok { "IDENTICAL" } else { "DIFFERS" }
            ),
            Err(e) => println!("plate roundtrip FAILED: {e}"),
        }
    }
    println!("saved {out}, {raw_path} and {svg_path}");

    // Silence unused warnings if derive types are not referenced in a build.
    let _ = std::any::type_name::<(Sdf3, Camera, Hand)>();
    true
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
