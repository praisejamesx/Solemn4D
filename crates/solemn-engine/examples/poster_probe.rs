//! Poster probe v2: masked hero, waist-up, behind a rooftop parapet, against
//! a moonlit skyline. The benchmark idiom — bold flats, web lattice, strong
//! silhouette — not a face portrait.
//!
//! Usage: cargo run -p solemn-engine --example poster_probe

use image::{Rgba, RgbaImage};
use solemn_engine::construct::shade::{lattice, radial_web};
use solemn_engine::construct::{raster, Brush, Color, Mark, Path, Role, V2};

const INK: Color = [0.03, 0.03, 0.05, 1.0];
const RED: Color = [0.80, 0.11, 0.13, 1.0];
const RED_SH: Color = [0.47, 0.05, 0.08, 1.0];
const BLUE: Color = [0.09, 0.14, 0.42, 1.0];
const BLUE_SH: Color = [0.05, 0.07, 0.24, 1.0];
const WEB: Color = [0.26, 0.02, 0.04, 0.95];
const WHITE: Color = [0.98, 0.97, 0.94, 1.0];
const RIM: Color = [1.0, 0.87, 0.55, 1.0];
const MOON: Color = [0.94, 0.92, 0.83, 1.0];
const MOON_SH: Color = [0.83, 0.81, 0.71, 1.0];
const STAR: Color = [0.85, 0.88, 0.96, 1.0];
const CITY: Color = [0.02, 0.03, 0.07, 1.0];
const WINDOW: Color = [0.96, 0.80, 0.35, 1.0];
const BRICK: Color = [0.20, 0.09, 0.10, 1.0];
const BRICK_HI: Color = [0.34, 0.16, 0.15, 1.0];
const MORTAR: Color = [0.08, 0.04, 0.05, 1.0];

fn rgb(c: Color) -> Rgba<u8> {
    Rgba([
        (c[0] * 255.0) as u8,
        (c[1] * 255.0) as u8,
        (c[2] * 255.0) as u8,
        (c[3] * 255.0) as u8,
    ])
}

fn lerp_c(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
        1.0,
    ]
}

fn capsule(a: V2, b: V2, ra: f32, rb: f32) -> Path {
    let d = b.sub(a);
    let len = d.len().max(1e-3);
    let dir = d.mul(1.0 / len);
    let n = dir.perp();
    let cap = 14;
    let mut pts: Vec<V2> = Vec::new();
    for k in 0..=cap {
        let ang = std::f32::consts::PI * (k as f32 / cap as f32);
        pts.push(a.add(n.mul(ra * ang.cos())).sub(dir.mul(ra * ang.sin())));
    }
    pts.push(b.sub(n.mul(rb)));
    for k in 0..=cap {
        let ang = std::f32::consts::PI * (k as f32 / cap as f32);
        pts.push(b.add(n.mul(-rb * ang.cos())).add(dir.mul(rb * ang.sin())));
    }
    Path::polygon(&pts)
}

fn rect(x0: f32, y0: f32, x1: f32, y1: f32) -> Path {
    Path::polygon(&[
        V2::new(x0, y0),
        V2::new(x1, y0),
        V2::new(x1, y1),
        V2::new(x0, y1),
    ])
}

fn main() {
    let w = 900u32;
    let h = 1400u32;

    // ── Sky + moon + stars ──────────────────────────────────────────────
    let sky_top: Color = [0.02, 0.03, 0.08, 1.0];
    let sky_bot: Color = [0.12, 0.16, 0.31, 1.0];
    let glow_c: Color = [0.40, 0.47, 0.62, 1.0];
    let moon_c = V2::new(660.0, 380.0);
    let moon_r = 168.0;

    let mut img = RgbaImage::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let t = (y as f32 / h as f32).powf(0.72);
            let mut c = lerp_c(sky_top, sky_bot, t);
            let d = V2::new(x as f32, y as f32).sub(moon_c).len();
            let glow = (1.0 - (d / (moon_r * 3.2)).min(1.0)).powf(2.4) * 0.6;
            c = lerp_c(c, glow_c, glow);
            let vx = (x as f32 / w as f32 - 0.5) * 2.0;
            let vy = (y as f32 / h as f32 - 0.5) * 2.0;
            let vig = 1.0 - 0.32 * (vx * vx + vy * vy).sqrt().min(1.0);
            c = [c[0] * vig, c[1] * vig, c[2] * vig, 1.0];
            img.put_pixel(x, y, rgb(c));
        }
    }

    let mut marks: Vec<Mark> = Vec::new();

    marks.push(Mark::fill(Path::ellipse(moon_c, moon_r, moon_r), MOON));
    for (dx, dy, r) in [
        (-54.0, -38.0, 28.0),
        (38.0, 24.0, 20.0),
        (-18.0, 66.0, 16.0),
        (66.0, -66.0, 13.0),
        (8.0, -28.0, 11.0),
    ] {
        marks.push(Mark::fill(
            Path::ellipse(V2::new(moon_c.x + dx, moon_c.y + dy), r, r),
            MOON_SH,
        ));
    }

    let stars: [(f32, f32, f32); 24] = [
        (70.0, 120.0, 2.0), (150.0, 70.0, 1.6), (250.0, 160.0, 2.2),
        (340.0, 90.0, 1.5), (430.0, 40.0, 2.0), (520.0, 120.0, 1.8),
        (120.0, 230.0, 1.4), (60.0, 330.0, 1.8), (210.0, 290.0, 1.5),
        (300.0, 210.0, 1.3), (780.0, 80.0, 1.8), (850.0, 190.0, 1.6),
        (820.0, 60.0, 2.0), (870.0, 320.0, 1.4), (110.0, 450.0, 1.6),
        (40.0, 560.0, 1.3), (260.0, 400.0, 1.4), (500.0, 250.0, 1.5),
        (610.0, 200.0, 1.3), (830.0, 440.0, 1.5), (160.0, 380.0, 1.2),
        (380.0, 300.0, 1.2), (720.0, 150.0, 1.6), (470.0, 180.0, 1.3),
    ];
    for (sx, sy, sr) in stars {
        marks.push(Mark::fill(Path::ellipse(V2::new(sx, sy), sr, sr), STAR));
    }

    // ── Skyline (behind everything below the parapet) ───────────────────
    let horizon = 1150.0;
    let buildings: [(f32, f32, f32); 16] = [
        (-30.0, 110.0, 280.0), (60.0, 80.0, 190.0), (130.0, 120.0, 360.0),
        (230.0, 90.0, 230.0), (300.0, 130.0, 420.0), (410.0, 100.0, 300.0),
        (490.0, 140.0, 450.0), (610.0, 90.0, 280.0), (690.0, 130.0, 380.0),
        (800.0, 110.0, 240.0), (890.0, 90.0, 320.0), (160.0, 60.0, 150.0),
        (360.0, 50.0, 180.0), (560.0, 55.0, 200.0), (40.0, 55.0, 130.0),
        (650.0, 40.0, 120.0),
    ];
    for (bx, bw, bh) in buildings {
        let top = horizon - bh;
        marks.push(Mark::fill(rect(bx, top, bx + bw, horizon), CITY));
        let cols = (bw / 26.0).max(1.0) as i32;
        let rows = (bh / 34.0).max(1.0) as i32;
        for r in 0..rows {
            for c in 0..cols {
                let hsh = ((r * 73 + c * 41 + (bx as i32) * 7) % 11) as f32;
                if hsh > 6.0 {
                    continue;
                }
                let wx = bx + 10.0 + c as f32 * 26.0;
                let wy = top + 16.0 + r as f32 * 34.0;
                if wx + 10.0 < bx + bw && wy + 14.0 < horizon {
                    marks.push(Mark::fill(rect(wx, wy, wx + 9.0, wy + 13.0), WINDOW));
                }
            }
        }
    }

    // ── Figure geometry ─────────────────────────────────────────────────
    let hc = V2::new(420.0, 330.0);
    let mrx = 126.0;
    let mry = 150.0;
    // Tilt the whole head toward the raised hand for a bit of life.
    let head_pivot = V2::new(420.0, 540.0);
    let tilt = -0.10f32;
    let (ts, tc) = tilt.sin_cos();
    let rot = move |p: V2| {
        let d = p.sub(head_pivot);
        V2::new(
            head_pivot.x + d.x * tc - d.y * ts,
            head_pivot.y + d.x * ts + d.y * tc,
        )
    };
    let mp = move |u: f32, v: f32| rot(V2::new(hc.x + u * mrx, hc.y + v * mry));

    let torso = Path::closed_spline(&[
        V2::new(200.0, 622.0),
        V2::new(320.0, 578.0),
        V2::new(420.0, 568.0),
        V2::new(520.0, 578.0),
        V2::new(640.0, 616.0),
        V2::new(660.0, 810.0),
        V2::new(566.0, 1000.0),
        V2::new(500.0, 1110.0),
        V2::new(340.0, 1110.0),
        V2::new(274.0, 1000.0),
        V2::new(180.0, 810.0),
    ]);

    // The left arm is tucked at the side — only the deltoid cap reads.
    let l_shoulder = capsule(V2::new(252.0, 648.0), V2::new(196.0, 792.0), 56.0, 50.0);
    let r_upper = capsule(V2::new(622.0, 612.0), V2::new(758.0, 504.0), 48.0, 40.0);
    let r_fore = capsule(V2::new(746.0, 512.0), V2::new(802.0, 320.0), 42.0, 30.0);
    let r_hand = capsule(V2::new(802.0, 320.0), V2::new(816.0, 272.0), 32.0, 26.0);
    let f1 = capsule(V2::new(816.0, 272.0), V2::new(844.0, 206.0), 11.0, 6.0);
    let f2 = capsule(V2::new(816.0, 272.0), V2::new(862.0, 238.0), 11.0, 6.0);

    // ── Left shoulder cap ──
    marks.push(Mark::fill(l_shoulder.clone(), BLUE_SH));
    marks.push(Mark::brush(l_shoulder.clone(), Brush::round(5.0).with_taper(0.08, 0.08), INK));

    // ── Right arm ──
    marks.push(Mark::fill(r_upper.clone(), BLUE));
    marks.push(Mark::brush(r_upper.clone(), Brush::round(5.0).with_taper(0.06, 0.06), INK));
    marks.push(Mark::fill(r_fore.clone(), RED));
    marks.push(Mark::brush(r_fore.clone(), Brush::round(5.0).with_taper(0.06, 0.06), INK));
    marks.push(Mark::fill(r_hand.clone(), RED));
    marks.push(Mark::brush(r_hand.clone(), Brush::round(5.0).with_taper(0.06, 0.06), INK));
    marks.push(Mark::fill(f1.clone(), RED));
    marks.push(Mark::brush(f1.clone(), Brush::round(4.0).with_taper(0.2, 0.1), INK));
    marks.push(Mark::fill(f2.clone(), RED));
    marks.push(Mark::brush(f2.clone(), Brush::round(4.0).with_taper(0.2, 0.1), INK));

    marks.extend(lattice(&r_fore, 0.55, -0.55, 20.0, 1.6, WEB, Role::Interior));

    // ── Torso ──
    marks.push(Mark::fill(torso.clone(), RED));
    // Hard shadow on the light-away (left) side, following the torso.
    let torso_shade = Path::closed_spline(&[
        V2::new(200.0, 622.0),
        V2::new(310.0, 640.0),
        V2::new(360.0, 900.0),
        V2::new(340.0, 1110.0),
        V2::new(274.0, 1000.0),
        V2::new(180.0, 810.0),
    ]);
    marks.push(Mark::fill(torso_shade, RED_SH));
    // Sternum + pec underline (thin ink).
    marks.push(Mark::brush(
        Path::open_spline(&[V2::new(420.0, 620.0), V2::new(420.0, 760.0), V2::new(420.0, 900.0)]),
        Brush::round(2.6).with_taper(0.25, 0.5),
        WEB,
    ));
    marks.push(Mark::brush(
        Path::open_spline(&[V2::new(300.0, 700.0), V2::new(360.0, 726.0), V2::new(410.0, 720.0)]),
        Brush::round(2.4).with_taper(0.2, 0.4),
        WEB,
    ));
    marks.push(Mark::brush(
        Path::open_spline(&[V2::new(540.0, 700.0), V2::new(482.0, 726.0), V2::new(430.0, 720.0)]),
        Brush::round(2.4).with_taper(0.2, 0.4),
        WEB,
    ));
    // Web lattice on the chest (blue strips drawn after cover the sides).
    marks.extend(lattice(&torso, 0.52, -0.52, 30.0, 1.9, WEB, Role::Interior));

    // Blue side strips.
    let blue_l = Path::closed_spline(&[
        V2::new(200.0, 622.0),
        V2::new(240.0, 648.0),
        V2::new(252.0, 860.0),
        V2::new(262.0, 990.0),
        V2::new(232.0, 960.0),
        V2::new(200.0, 820.0),
    ]);
    let blue_r = Path::closed_spline(&[
        V2::new(640.0, 616.0),
        V2::new(600.0, 648.0),
        V2::new(590.0, 860.0),
        V2::new(578.0, 990.0),
        V2::new(608.0, 960.0),
        V2::new(640.0, 820.0),
    ]);
    marks.push(Mark::fill(blue_l, BLUE_SH));
    marks.push(Mark::fill(blue_r, BLUE));
    marks.push(Mark::brush(torso, Brush::round(6.5).with_taper(0.04, 0.04), INK));

    // ── Neck ──
    let neck = capsule(V2::new(420.0, 452.0), V2::new(420.0, 574.0), 48.0, 64.0);
    marks.push(Mark::fill(neck.clone(), RED));
    // Jaw shadow cast onto the neck.
    marks.push(Mark::fill(
        Path::closed_spline(&[
            V2::new(372.0, 476.0),
            V2::new(420.0, 492.0),
            V2::new(468.0, 476.0),
            V2::new(464.0, 512.0),
            V2::new(420.0, 526.0),
            V2::new(376.0, 512.0),
        ]),
        RED_SH,
    ));
    marks.push(Mark::brush(neck, Brush::round(5.0).with_taper(0.1, 0.1), INK));

    // ── Head / mask ──
    let mask = Path::closed_spline(&[
        mp(0.0, -1.02),
        mp(0.42, -0.94),
        mp(0.80, -0.58),
        mp(0.94, -0.05),
        mp(0.82, 0.44),
        mp(0.50, 0.78),
        mp(0.0, 0.92),
        mp(-0.50, 0.78),
        mp(-0.82, 0.44),
        mp(-0.94, -0.05),
        mp(-0.80, -0.58),
        mp(-0.42, -0.94),
    ]);
    marks.push(Mark::fill(mask.clone(), RED));
    let mask_shade = Path::closed_spline(&[
        mp(-0.02, -1.02),
        mp(-0.92, -0.10),
        mp(-0.80, 0.44),
        mp(-0.30, 0.84),
        mp(0.0, 0.72),
        mp(-0.10, 0.10),
    ]);
    marks.push(Mark::fill(mask_shade, RED_SH));
    marks.extend(radial_web(
        &mask,
        mp(0.0, -0.60),
        16,
        5,
        mry * 1.7,
        1.8,
        WEB,
        Role::Interior,
    ));

    // Eyes: large angled teardrop lenses with thick black rims.
    for side in [-1.0f32, 1.0] {
        let ec0 = V2::new(hc.x + side * 0.37 * mrx, hc.y - 0.02 * mry);
        let lw = 0.30 * mrx;
        let lh = 0.24 * mry;
        let lens = |u: f32, v: f32| {
            rot(V2::new(ec0.x + side * u * lw, ec0.y + v * lh - u * 0.22 * lh))
        };
        let shape = |k: f32| {
            Path::closed_spline(&[
                lens(-1.05 * k, 0.06),
                lens(-0.20 * k, -0.66 * k),
                lens(0.98 * k, -0.46 * k),
                lens(0.74 * k, 0.24 * k),
                lens(-0.12 * k, 0.48 * k),
                lens(-0.80 * k, 0.34 * k),
            ])
        };
        marks.push(Mark::fill(shape(1.18), INK));
        marks.push(Mark::fill(shape(1.0), WHITE));
    }

    marks.push(Mark::brush(mask, Brush::round(6.5).with_taper(0.03, 0.03), INK));

    // ── Spider emblem ──
    let ec = V2::new(420.0, 690.0);
    marks.push(Mark::fill(Path::ellipse(V2::new(ec.x, ec.y + 24.0), 16.0, 28.0), INK));
    marks.push(Mark::fill(Path::ellipse(V2::new(ec.x, ec.y - 14.0), 13.0, 15.0), INK));
    for (sx, sy, ex, ey) in [
        (-9.0, -18.0, -42.0, -40.0),
        (-11.0, -8.0, -50.0, -12.0),
        (-11.0, 2.0, -48.0, 20.0),
        (-8.0, 10.0, -40.0, 42.0),
        (9.0, -18.0, 42.0, -40.0),
        (11.0, -8.0, 50.0, -12.0),
        (11.0, 2.0, 48.0, 20.0),
        (8.0, 10.0, 40.0, 42.0),
    ] {
        marks.push(Mark::brush(
            Path::line(V2::new(ec.x + sx, ec.y + sy), V2::new(ec.x + ex, ec.y + ey)),
            Brush::round(5.0).with_taper(0.1, 0.3),
            INK,
        ));
    }

    // ── Rim light ──
    marks.push(Mark::brush(
        Path::open_spline(&[
            mp(0.34, -0.98),
            mp(0.80, -0.58),
            mp(0.94, -0.05),
            mp(0.84, 0.42),
        ]),
        Brush::round(5.0).with_taper(0.25, 0.25),
        RIM,
    ));
    // Moon-facing rim on the head only (a torso rim read as a stray wire).

    // ── Parapet (in front, crops the waist) ─────────────────────────────
    let parapet_top = 1090.0;
    marks.push(Mark::fill(rect(0.0, parapet_top, 900.0, 1400.0), BRICK));
    // Top edge highlight.
    marks.push(Mark::fill(rect(0.0, parapet_top, 900.0, parapet_top + 12.0), BRICK_HI));
    // Brick courses.
    for row in 0..6 {
        let y = parapet_top + 18.0 + row as f32 * 52.0;
        marks.push(Mark::brush(
            Path::line(V2::new(0.0, y), V2::new(900.0, y)),
            Brush::round(3.0).with_taper(0.02, 0.02),
            MORTAR,
        ));
        let offset = if row % 2 == 0 { 0.0 } else { 44.0 };
        let mut x = offset;
        while x < 900.0 {
            marks.push(Mark::brush(
                Path::line(V2::new(x, y), V2::new(x, y + 52.0)),
                Brush::round(3.0).with_taper(0.02, 0.02),
                MORTAR,
            ));
            x += 88.0;
        }
    }

    // ── Composite ──
    for m in &marks {
        raster::rasterize_mark_into(m, &mut img);
    }

    img.save("export/poster_probe2.png").unwrap();
    println!("wrote export/poster_probe2.png ({} marks)", marks.len());
}
