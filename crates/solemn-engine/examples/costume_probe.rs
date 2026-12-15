//! Costume probe: posed figure rendered as costume mass (tubular limbs + torso
//! + head) with ink contours. Proves costume-from-skeleton works before
//! composing it into the poster.
//!
//! Usage: cargo run -p solemn-engine --example costume_probe

use image::{Rgba, RgbaImage};
use solemn_engine::construct::{
    constraint::Solver, figure::{Figure, Joint, JOINTS, head_path, limb_tube, torso_path},
    Distinction, raster, Brush, Mark, Path, V2,
};

const INK: [f32; 4] = [0.03, 0.03, 0.05, 1.0];
const RED: [f32; 4] = [0.80, 0.11, 0.13, 1.0];
const RED_SH: [f32; 4] = [0.47, 0.05, 0.08, 1.0];
const BLUE: [f32; 4] = [0.09, 0.14, 0.42, 1.0];
const BLUE_SH: [f32; 4] = [0.05, 0.07, 0.24, 1.0];
const WHITE: [f32; 4] = [0.98, 0.97, 0.94, 1.0];

fn rgb(c: [f32; 4]) -> Rgba<u8> {
    Rgba([(c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8, (c[3] * 255.0) as u8])
}

fn main() {
    let w = 600u32;
    let h = 900u32;
    let height = 600.0;
    let offset = V2::new(0.0, 100.0);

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

    let mut img = RgbaImage::from_pixel(w, h, Rgba([245, 240, 234, 255]));
    let mut marks: Vec<Mark> = Vec::new();

    // Limbs: blue upper arms, red forearms/hands, blue thighs, red shins.
    // Upper arm: shoulder→elbow.
    marks.push(Mark::fill(
        limb_tube(p(Joint::LShoulder), p(Joint::LElbow), 26.0, 22.0),
        BLUE_SH,
    ));
    marks.push(Mark::brush(
        limb_tube(p(Joint::LShoulder), p(Joint::LElbow), 26.0, 22.0),
        Brush::round(4.0).with_taper(0.06, 0.06),
        INK,
    ));
    marks.push(Mark::fill(
        limb_tube(p(Joint::RShoulder), p(Joint::RElbow), 26.0, 22.0),
        BLUE,
    ));
    marks.push(Mark::brush(
        limb_tube(p(Joint::RShoulder), p(Joint::RElbow), 26.0, 22.0),
        Brush::round(4.0).with_taper(0.06, 0.06),
        INK,
    ));
    // Forearm: elbow→hand.
    marks.push(Mark::fill(
        limb_tube(p(Joint::LElbow), p(Joint::LHand), 22.0, 18.0),
        RED_SH,
    ));
    marks.push(Mark::brush(
        limb_tube(p(Joint::LElbow), p(Joint::LHand), 22.0, 18.0),
        Brush::round(4.0).with_taper(0.06, 0.06),
        INK,
    ));
    marks.push(Mark::fill(
        limb_tube(p(Joint::RElbow), p(Joint::RHand), 22.0, 18.0),
        RED,
    ));
    marks.push(Mark::brush(
        limb_tube(p(Joint::RElbow), p(Joint::RHand), 22.0, 18.0),
        Brush::round(4.0).with_taper(0.06, 0.06),
        INK,
    ));
    // Legs.
    marks.push(Mark::fill(
        limb_tube(p(Joint::LHip), p(Joint::LKnee), 24.0, 20.0),
        BLUE_SH,
    ));
    marks.push(Mark::fill(
        limb_tube(p(Joint::RHip), p(Joint::RKnee), 24.0, 20.0),
        BLUE,
    ));
    marks.push(Mark::brush(
        limb_tube(p(Joint::LHip), p(Joint::LKnee), 24.0, 20.0),
        Brush::round(4.0).with_taper(0.06, 0.06),
        INK,
    ));
    marks.push(Mark::brush(
        limb_tube(p(Joint::RHip), p(Joint::RKnee), 24.0, 20.0),
        Brush::round(4.0).with_taper(0.06, 0.06),
        INK,
    ));
    marks.push(Mark::fill(
        limb_tube(p(Joint::LKnee), p(Joint::LFoot), 20.0, 16.0),
        RED_SH,
    ));
    marks.push(Mark::fill(
        limb_tube(p(Joint::RKnee), p(Joint::RFoot), 20.0, 16.0),
        RED,
    ));

    // Torso + head.
    marks.push(Mark::fill(torso_path(&fig, 1.0), RED));
    marks.push(Mark::brush(
        torso_path(&fig, 1.0),
        Brush::round(5.0).with_taper(0.03, 0.03),
        INK,
    ));
    let head_r = height * 0.085;
    marks.push(Mark::fill(head_path(&fig, head_r), RED));
    marks.push(Mark::brush(
        head_path(&fig, head_r),
        Brush::round(5.0).with_taper(0.02, 0.02),
        INK,
    ));

    for m in &marks {
        raster::rasterize_mark_into(m, &mut img);
    }

    img.save("export/costume_probe.png").unwrap();
    println!("wrote export/costume_probe.png ({} marks)", marks.len());
}
