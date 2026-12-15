//! Poster probe v2: masked hero, waist-up, behind a rooftop parapet, against
//! a moonlit skyline. The benchmark idiom — bold flats, web lattice, strong
//! silhouette — not a face portrait.
//!
//! Usage: cargo run -p solemn-engine --example poster_probe

use image::{Rgba, RgbaImage};
use solemn_engine::construct::shade::{lattice, radial_web};
use solemn_engine::construct::{
    constraint::Solver, figure::{Figure, Joint, JOINTS, head_path, limb_tube, torso_path},
    raster, Brush, Color, Distinction, Mark, Path, Role, V2,
};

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

    // ── Figure via solved skeleton ──
    let height = 900.0;
    let offset = V2::new(0.0, 240.0);
    // Pose: right arm raised thwip, left arm slightly out.
    let mut pose = [0.0f32; JOINTS];
    pose[Joint::RShoulder as usize] = -0.85;
    pose[Joint::RElbow as usize] = 0.55;
    pose[Joint::LShoulder as usize] = 0.15;
    let fig = Figure::with_pose(height, &pose);

    let mut solver = Solver::new();
    let mut ids = [0usize; JOINTS];
    for j in 0..JOINTS {
        let p = fig.joints[j].add(offset);
        ids[j] = solver.add_point_var(p.x, p.y);
    }
    let mut dists: Vec<Distinction> = Vec::new();
    for bone in &fig.bones {
        dists.push(Distinction::Equidistant {
            a: ids[bone.a as usize],
            b: ids[bone.b as usize],
            distance: bone.rest_len,
        });
    }
    let _ = solver.solve(&dists, 50, 1e-4);
    let p = |j: Joint| solver.point(ids[j as usize]);

    // Limbs: blue upper arms, red forearms/hands.
    marks.push(Mark::fill(
        limb_tube(p(Joint::LShoulder), p(Joint::LElbow), 45.0, 36.0),
        BLUE_SH,
    ));
    marks.push(Mark::brush(
        limb_tube(p(Joint::LShoulder), p(Joint::LElbow), 45.0, 36.0),
        Brush::round(6.5).with_taper(0.06, 0.06),
        INK,
    ));
    marks.push(Mark::fill(
        limb_tube(p(Joint::RShoulder), p(Joint::RElbow), 45.0, 36.0),
        BLUE,
    ));
    marks.push(Mark::brush(
        limb_tube(p(Joint::RShoulder), p(Joint::RElbow), 45.0, 36.0),
        Brush::round(6.5).with_taper(0.06, 0.06),
        INK,
    ));
    marks.push(Mark::fill(
        limb_tube(p(Joint::LElbow), p(Joint::LHand), 36.0, 30.0),
        RED_SH,
    ));
    marks.push(Mark::brush(
        limb_tube(p(Joint::LElbow), p(Joint::LHand), 36.0, 30.0),
        Brush::round(6.5).with_taper(0.06, 0.06),
        INK,
    ));
    marks.push(Mark::fill(
        limb_tube(p(Joint::RElbow), p(Joint::RHand), 36.0, 30.0),
        RED,
    ));
    marks.push(Mark::brush(
        limb_tube(p(Joint::RElbow), p(Joint::RHand), 36.0, 30.0),
        Brush::round(6.5).with_taper(0.06, 0.06),
        INK,
    ));
    // Fingers (thwip).
    let f1 = capsule(p(Joint::RHand), p(Joint::RHand).add(V2::new(54.0, -93.0)), 16.0, 9.0);
    let f2 = capsule(p(Joint::RHand), p(Joint::RHand).add(V2::new(84.0, -45.0)), 16.0, 9.0);
    marks.push(Mark::fill(f1.clone(), RED));
    marks.push(Mark::brush(f1.clone(), Brush::round(5.5).with_taper(0.2, 0.1), INK));
    marks.push(Mark::fill(f2.clone(), RED));
    marks.push(Mark::brush(f2.clone(), Brush::round(5.5).with_taper(0.2, 0.1), INK));

    marks.extend(lattice(
        &limb_tube(p(Joint::LElbow), p(Joint::LHand), 36.0, 30.0),
        0.55, -0.55, 30.0, 2.4, WEB, Role::Interior,
    ));
    marks.extend(lattice(
        &limb_tube(p(Joint::RElbow), p(Joint::RHand), 36.0, 30.0),
        0.55, -0.55, 30.0, 2.4, WEB, Role::Interior,
    ));

    // ── Torso ──
    marks.push(Mark::fill(torso_path(&fig, 1.0), RED));
    let torso_shade = Path::closed_spline(&[
        p(Joint::LShoulder).add(V2::new(15.0, 21.0)),
        p(Joint::LShoulder).add(V2::new(72.0, 45.0)),
        p(Joint::LShoulder).add(V2::new(105.0, 300.0)),
        p(Joint::LShoulder).add(V2::new(90.0, 420.0)),
        p(Joint::LShoulder).add(V2::new(36.0, 420.0)),
        p(Joint::LShoulder).add(V2::new(-45.0, 240.0)),
        p(Joint::LShoulder).add(V2::new(-90.0, 90.0)),
    ]);
    marks.push(Mark::fill(torso_shade, RED_SH));
    // Sternum + pec underline.
    let sternum = Path::open_spline(&[
        p(Joint::Neck).add(V2::new(0.0, 12.0)),
        p(Joint::Neck).add(V2::new(0.0, 225.0)),
        p(Joint::Neck).add(V2::new(0.0, 405.0)),
    ]);
    marks.push(Mark::brush(
        sternum,
        Brush::round(2.6).with_taper(0.25, 0.5),
        WEB,
    ));
    // Web lattice on the chest.
    marks.extend(lattice(&torso_path(&fig, 1.0), 0.52, -0.52, 30.0, 1.9, WEB, Role::Interior));

    // Blue side strips (follow torso sides).
    let ls = p(Joint::LShoulder);
    let rs = p(Joint::RShoulder);
    let lh = p(Joint::LHip);
    let rh = p(Joint::RHip);
    let side_w = ls.sub(rs).len() * 0.12;
    let blue_l = Path::closed_spline(&[
        ls.sub(V2::new(side_w, 0.0)),
        ls.add(V2::new(side_w * 0.6, 21.0)),
        lh.sub(V2::new(side_w * 0.9, 30.0)),
        lh.add(V2::new(side_w * 0.3, -30.0)),
    ]);
    let blue_r = Path::closed_spline(&[
        rs.add(V2::new(side_w, 0.0)),
        rs.sub(V2::new(side_w * 0.6, 21.0)),
        rh.add(V2::new(side_w * 0.9, 30.0)),
        rh.sub(V2::new(side_w * 0.3, -30.0)),
    ]);
    marks.push(Mark::fill(blue_l, BLUE_SH));
    marks.push(Mark::fill(blue_r, BLUE));
    marks.push(Mark::brush(
        torso_path(&fig, 1.0),
        Brush::round(6.5).with_taper(0.03, 0.03),
        INK,
    ));

    // ── Neck ──
    let neck = capsule(p(Joint::Neck), p(Joint::Neck).add(V2::new(0.0, 120.0)), 72.0, 96.0);
    marks.push(Mark::fill(neck.clone(), RED));
    marks.push(Mark::fill(
        Path::closed_spline(&[
            p(Joint::Neck).add(V2::new(-63.0, 12.0)),
            p(Joint::Neck).add(V2::new(0.0, 36.0)),
            p(Joint::Neck).add(V2::new(63.0, 12.0)),
            p(Joint::Neck).add(V2::new(57.0, 60.0)),
            p(Joint::Neck).add(V2::new(0.0, 78.0)),
            p(Joint::Neck).add(V2::new(-57.0, 60.0)),
        ]),
        RED_SH,
    ));
    marks.push(Mark::brush(neck, Brush::round(7.0).with_taper(0.1, 0.1), INK));

    // ── Head / mask ──
    let head_r = height * 0.085;
    let hj = p(Joint::Head);
    let mask = Path::closed_spline(&[
        V2::new(hj.x + 0.0, hj.y - head_r * 1.02),
        V2::new(hj.x + head_r * 0.42, hj.y - head_r * 0.94),
        V2::new(hj.x + head_r * 0.80, hj.y - head_r * 0.58),
        V2::new(hj.x + head_r * 0.94, hj.y - head_r * 0.05),
        V2::new(hj.x + head_r * 0.82, hj.y + head_r * 0.44),
        V2::new(hj.x + head_r * 0.50, hj.y + head_r * 0.78),
        V2::new(hj.x + 0.0, hj.y + head_r * 0.92),
        V2::new(hj.x - head_r * 0.50, hj.y + head_r * 0.78),
        V2::new(hj.x - head_r * 0.82, hj.y + head_r * 0.44),
        V2::new(hj.x - head_r * 0.94, hj.y - head_r * 0.05),
        V2::new(hj.x - head_r * 0.80, hj.y - head_r * 0.58),
        V2::new(hj.x - head_r * 0.42, hj.y - head_r * 0.94),
    ]);
    marks.push(Mark::fill(mask.clone(), RED));
    let mask_shade = Path::closed_spline(&[
        V2::new(hj.x - head_r * 0.02, hj.y - head_r * 1.02),
        V2::new(hj.x - head_r * 0.92, hj.y - head_r * 0.10),
        V2::new(hj.x - head_r * 0.80, hj.y + head_r * 0.44),
        V2::new(hj.x - head_r * 0.30, hj.y + head_r * 0.84),
        V2::new(hj.x + 0.0, hj.y + head_r * 0.72),
        V2::new(hj.x - head_r * 0.10, hj.y + head_r * 0.10),
    ]);
    marks.push(Mark::fill(mask_shade, RED_SH));
    marks.extend(radial_web(
        &mask,
        V2::new(hj.x, hj.y - head_r * 0.60),
        16,
        5,
        head_r * 1.7,
        1.8,
        WEB,
        Role::Interior,
    ));

    // Eyes: large angled teardrop lenses with thick black rims.
    for side in [-1.0f32, 1.0] {
        let ec = V2::new(hj.x + side * 0.37 * head_r, hj.y - 0.02 * head_r);
        let lw = 0.30 * head_r;
        let lh = 0.24 * head_r;
        let lens = |u: f32, v: f32| {
            V2::new(ec.x + side * u * lw, ec.y + v * lh - u * 0.22 * lh)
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

    // ── Spider emblem (centered on chest) ──
    let ls = p(Joint::LShoulder);
    let rs = p(Joint::RShoulder);
    let ec = ls.add(rs).mul(0.5).add(V2::new(0.0, 240.0));
    marks.push(Mark::fill(Path::ellipse(V2::new(ec.x, ec.y + 36.0), 24.0, 42.0), INK));
    marks.push(Mark::fill(Path::ellipse(V2::new(ec.x, ec.y - 21.0), 20.0, 22.0), INK));
    for (sx, sy, ex, ey) in [
        (-14.0, -27.0, -63.0, -60.0),
        (-17.0, -12.0, -75.0, -18.0),
        (-17.0, 3.0, -72.0, 30.0),
        (-12.0, 15.0, -60.0, 63.0),
        (14.0, -27.0, 63.0, -60.0),
        (17.0, -12.0, 75.0, -18.0),
        (17.0, 3.0, 72.0, 30.0),
        (12.0, 15.0, 60.0, 63.0),
    ] {
        marks.push(Mark::brush(
            Path::line(V2::new(ec.x + sx, ec.y + sy), V2::new(ec.x + ex, ec.y + ey)),
            Brush::round(7.0).with_taper(0.1, 0.3),
            INK,
        ));
    }

    // ── Rim light (moon-facing right edge of head) ──
    marks.push(Mark::brush(
        Path::open_spline(&[
            V2::new(hj.x + head_r * 0.34, hj.y - head_r * 0.98),
            V2::new(hj.x + head_r * 0.80, hj.y - head_r * 0.58),
            V2::new(hj.x + head_r * 0.94, hj.y - head_r * 0.05),
            V2::new(hj.x + head_r * 0.84, hj.y + head_r * 0.42),
        ]),
        Brush::round(5.0).with_taper(0.25, 0.25),
        RIM,
    ));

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
