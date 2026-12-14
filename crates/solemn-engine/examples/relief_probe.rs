//! Continuous-form probe v2: SDF head → cel ink, plus brush-drawn features,
//! hair, ears, costume.
//!
//! Usage: cargo run --release -p solemn-engine --example relief_probe

use image::{Rgba, RgbaImage};
use solemn_engine::construct::{raster, relief, Brush, Color, Mark, Path, Role, V2};

fn main() {
    let w = 900u32;
    let h = 1200u32;
    let hc = V2::new(w as f32 * 0.5, h as f32 * 0.40);
    let hr = 340.0;
    let tilt = -0.05;

    let field = relief::build_field(w, h, hc, hr, tilt);

    let skin: Color = [0.96, 0.90, 0.83, 1.0];
    let mid: Color = [0.87, 0.75, 0.70, 1.0];
    let shadow: Color = [0.63, 0.47, 0.48, 1.0];
    let core: Color = [0.40, 0.29, 0.32, 1.0];
    let ink: Color = [0.05, 0.05, 0.07, 1.0];

    let layer = relief::render_tones(&field, [skin, mid, shadow, core]);

    // local (head units) → screen
    let xf = |p: V2| -> V2 {
        let (s, c) = tilt.sin_cos();
        let x = p.x * hr;
        let y = p.y * hr;
        V2::new(hc.x + x * c - y * s, hc.y + x * s + y * c)
    };
    let tx = |path: Path| path.transform(xf);

    // Paper base + composite the tone layer.
    let paper = [250u8, 248u8, 242u8];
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

    // Form-weighted silhouette ink.
    relief::ink_silhouette(&field, &mut out, 5.0, ink);

    let mut marks: Vec<Mark> = Vec::new();

    let costume: Color = [0.08, 0.09, 0.14, 1.0];
    let costume_hl: Color = [0.18, 0.22, 0.32, 1.0];
    let eye_white: Color = [0.98, 0.97, 0.95, 1.0];
    let iris: Color = [0.20, 0.30, 0.42, 1.0];
    let pupil: Color = [0.02, 0.02, 0.03, 1.0];
    let hair: Color = [0.05, 0.05, 0.07, 1.0];
    let hair_hl: Color = [0.26, 0.29, 0.38, 1.0];

    // ── Costume / shoulders ─────────────────────────────────────────────
    let shoulders = Path::closed_spline(&[
        V2::new(hc.x - 2.0 * hr, h as f32 + 80.0),
        V2::new(hc.x - 1.55 * hr, hc.y + 1.42 * hr),
        V2::new(hc.x - 0.60 * hr, hc.y + 1.10 * hr),
        V2::new(hc.x, hc.y + 1.16 * hr),
        V2::new(hc.x + 0.60 * hr, hc.y + 1.10 * hr),
        V2::new(hc.x + 1.55 * hr, hc.y + 1.42 * hr),
        V2::new(hc.x + 2.0 * hr, h as f32 + 80.0),
    ]);
    marks.push(Mark::fill(shoulders.clone(), costume));
    marks.push(Mark::brush(shoulders, Brush::chisel(hr * 0.05, -0.5), ink));

    let collar = Path::open_spline(&[
        V2::new(hc.x - 0.52 * hr, hc.y + 1.06 * hr),
        V2::new(hc.x - 0.24 * hr, hc.y + 1.15 * hr),
        V2::new(hc.x, hc.y + 1.17 * hr),
        V2::new(hc.x + 0.24 * hr, hc.y + 1.15 * hr),
        V2::new(hc.x + 0.52 * hr, hc.y + 1.06 * hr),
    ]);
    marks.push(Mark::brush(collar, Brush::round(hr * 0.022), costume_hl));

    // ── Ears ────────────────────────────────────────────────────────────
    for side in [-1.0f32, 1.0] {
        let ec = V2::new(side * 0.72, 0.04);
        marks.push(Mark::fill(tx(Path::ellipse(ec, 0.075, 0.16)), skin));
        marks.push(Mark::brush(
            tx(Path::arc(ec, 0.075, -1.5, 1.5)),
            Brush::chisel(hr * 0.026, 0.3),
            ink,
        ));
        marks.push(Mark::brush(
            tx(Path::arc(ec, 0.036, -1.2, 1.2)),
            Brush::round(hr * 0.014),
            ink,
        ));
    }

    // ── Eyes ────────────────────────────────────────────────────────────
    for side in [-1.0f32, 1.0] {
        let ex = side * 0.30;
        let ey = -0.06;
        let u = |uu: f32, vv: f32| V2::new(ex + (-side) * uu, ey + vv);

        let white = Path::closed_spline(&[
            u(-0.12, -0.004),
            u(-0.055, -0.055),
            u(0.035, -0.060),
            u(0.10, -0.014),
            u(0.12, 0.010),
            u(0.045, 0.046),
            u(-0.045, 0.041),
            u(-0.10, 0.014),
        ]);
        marks.push(Mark::fill(tx(white), eye_white).with_role(Role::Accent));

        let ic = V2::new(ex + (-side) * 0.004, ey + 0.010);
        marks.push(Mark::fill(tx(Path::ellipse(ic, 0.055, 0.059)), iris).with_role(Role::Accent));
        marks.push(Mark::fill(tx(Path::ellipse(ic, 0.025, 0.028)), pupil).with_role(Role::Accent));
        marks.push(
            Mark::fill(
                tx(Path::ellipse(V2::new(ic.x - 0.018, ic.y - 0.023), 0.011, 0.011)),
                eye_white,
            )
            .with_role(Role::Accent),
        );

        let upper = Path::open_spline(&[
            u(-0.13, -0.004),
            u(-0.055, -0.064),
            u(0.035, -0.069),
            u(0.10, -0.018),
            u(0.13, 0.008),
        ]);
        marks.push(
            Mark::brush(
                tx(upper),
                Brush::chisel(hr * 0.028, 0.15).with_taper(0.2, 0.2),
                ink,
            )
            .with_role(Role::Accent),
        );

        let lower = Path::open_spline(&[
            u(-0.10, 0.016),
            u(-0.035, 0.047),
            u(0.035, 0.049),
            u(0.11, 0.016),
        ]);
        marks.push(Mark::brush(tx(lower), Brush::round(hr * 0.013), ink).with_role(Role::Accent));

        let lift = if side < 0.0 { 0.010 } else { 0.0 };
        let brow = Path::open_spline(&[
            V2::new(ex - 0.19, ey - 0.145 + lift),
            V2::new(ex - 0.06, ey - 0.125 + lift),
            V2::new(ex + 0.07, ey - 0.100 + lift),
            V2::new(ex + 0.19, ey - 0.078 + lift),
        ]);
        marks.push(Mark::brush(
            tx(brow),
            Brush::chisel(hr * 0.042, -0.28).with_taper(0.18, 0.32).with_pressure(1.15),
            ink,
        ));
    }

    // ── Lips ────────────────────────────────────────────────────────────
    let lip_upper = Path::open_spline(&[
        V2::new(-0.15, 0.43),
        V2::new(-0.065, 0.405),
        V2::new(0.0, 0.415),
        V2::new(0.065, 0.405),
        V2::new(0.15, 0.43),
    ]);
    marks.push(Mark::brush(tx(lip_upper), Brush::round(hr * 0.014), ink));
    let mouth = Path::open_spline(&[
        V2::new(-0.14, 0.445),
        V2::new(0.0, 0.455),
        V2::new(0.14, 0.440),
    ]);
    marks.push(Mark::brush(
        tx(mouth),
        Brush::chisel(hr * 0.016, 0.05).with_taper(0.2, 0.12),
        ink,
    ));
    let lip_lower = Path::open_spline(&[
        V2::new(-0.12, 0.465),
        V2::new(0.0, 0.490),
        V2::new(0.12, 0.465),
    ]);
    marks.push(Mark::brush(tx(lip_lower), Brush::round(hr * 0.011), ink));

    // ── Hair ────────────────────────────────────────────────────────────
    let hair_path = tx(Path::closed_spline(&[
        V2::new(-0.82, -0.28),
        V2::new(-0.86, -0.64),
        V2::new(-0.66, -0.96),
        V2::new(-0.34, -1.10),
        V2::new(0.0, -1.15),
        V2::new(0.34, -1.10),
        V2::new(0.66, -0.96),
        V2::new(0.86, -0.64),
        V2::new(0.82, -0.28),
        V2::new(0.55, -0.36),
        V2::new(0.27, -0.30),
        V2::new(0.0, -0.40),
        V2::new(-0.27, -0.30),
        V2::new(-0.55, -0.36),
    ]));
    marks.push(Mark::fill(hair_path.clone(), hair));
    marks.push(Mark::brush(
        hair_path,
        Brush::chisel(hr * 0.030, -0.7).with_taper(0.05, 0.1),
        ink,
    ));

    let spikes: [(f32, f32, f32, f32, f32); 5] = [
        (-0.58, -0.92, -0.78, -1.28, 0.09),
        (-0.28, -1.04, -0.36, -1.42, 0.10),
        (0.02, -1.10, 0.14, -1.48, 0.11),
        (0.32, -1.04, 0.50, -1.40, 0.10),
        (0.60, -0.90, 0.82, -1.18, 0.09),
    ];
    for (bx, by, tipx, tipy, hw) in spikes {
        let sp = tx(Path::closed_spline(&[
            V2::new(bx - hw, by),
            V2::new(tipx, tipy),
            V2::new(bx + hw, by),
        ]));
        marks.push(Mark::fill(sp.clone(), hair));
        marks.push(Mark::brush(sp, Brush::chisel(hr * 0.022, -0.7), ink));
    }

    let hl_shapes: [(f32, f32, f32, f32, f32); 3] = [
        (-0.40, -0.82, 0.15, 0.030, -0.5),
        (-0.02, -0.98, 0.18, 0.030, -0.15),
        (0.34, -0.84, 0.14, 0.028, 0.4),
    ];
    for (cx, cy, rx_, ry_, ang) in hl_shapes {
        let mut p = Path::ellipse(V2::new(cx, cy), rx_, ry_);
        let (s, c) = ang.sin_cos();
        p = p.transform(|q| V2::new(q.x * c - q.y * s, q.x * s + q.y * c));
        marks.push(Mark::fill(tx(p), hair_hl));
    }

    for m in &marks {
        raster::rasterize_mark_into(m, &mut out);
    }

    out.save("export/relief_probe2.png").unwrap();
    println!("wrote export/relief_probe2.png");
}
