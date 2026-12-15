//! Figure probe: neutral skeleton solved + drawn as strokes.
//! Proves the solve→draw loop works before adding pose angles.
//!
//! Usage: cargo run -p solemn-engine --example figure_probe

use image::{Rgba, RgbaImage};
use solemn_engine::construct::{
    constraint::Solver, figure::{Figure, Joint, JOINTS}, Distinction, raster, Brush, Mark, Path, V2,
};

const INK: [f32; 4] = [0.03, 0.03, 0.05, 1.0];

fn rgb(c: [f32; 4]) -> Rgba<u8> {
    Rgba([(c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8, (c[3] * 255.0) as u8])
}

fn main() {
    let w = 600u32;
    let h = 900u32;
    let height = 600.0;
    let offset = V2::new(0.0, 100.0);

    // Pose: right arm raised (thwip), left arm slightly out.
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

    // Bones as equidistant distinctions (rest lengths).
    let mut dists: Vec<Distinction> = Vec::new();
    for bone in &fig.bones {
        dists.push(Distinction::Equidistant {
            a: ids[bone.a as usize],
            b: ids[bone.b as usize],
            distance: bone.rest_len,
        });
    }

    let _ = solver.solve(&dists, 50, 1e-4);

    let mut img = RgbaImage::from_pixel(w, h, Rgba([245, 240, 234, 255]));

    // Draw bones.
    for bone in &fig.bones {
        let a = solver.point(ids[bone.a as usize]);
        let b = solver.point(ids[bone.b as usize]);
        let stroke = Path::line(a, b);
        let mark = Mark::brush(
            stroke,
            Brush::round(6.0).with_taper(0.08, 0.08),
            INK,
        );
        raster::rasterize_mark_into(&mark, &mut img);
        // Joint dots.
        for pt in [a, b] {
            let dot = Path::ellipse(pt, 9.0, 9.0);
            let mdot = Mark::fill(dot, INK);
            raster::rasterize_mark_into(&mdot, &mut img);
        }
    }

    img.save("export/figure_probe.png").unwrap();
    println!("wrote export/figure_probe.png");
}
