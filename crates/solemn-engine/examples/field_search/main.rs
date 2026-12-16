//! field_search: autonomous drawing search.
//!
//! Given a brief (target pose, mood), the engine searches parameter space
//! using D_percept as the objective. Coordinate descent: perturb each
//! parameter, keep changes that lower D_percept. Deterministic.
//!
//! No LLM, no hardcoded composition — the engine finds the drawing.

use solemn_engine::construct::fieldlang::*;
use solemn_engine::construct::line_select::*;
use solemn_engine::construct::percept::*;
use solemn_engine::construct::{Mark, Role, V2};
use image::RgbaImage;

const W: usize = 500;
const H: usize = 750;
const STEP: f32 = 2.0;

#[derive(Clone, Debug)]
pub struct SearchParams {
    pub torso_pitch: f32,
    pub ribcage_roll: f32,
    pub head_yaw: f32,
    pub light_x: f32,
    pub light_y: f32,
    pub line_weight: f32,
    pub hatch_density: f32,
    pub contour_view_min: f32,
    pub suggestive_kappa_min: f32,
    pub crease_grad_min: f32,
}

impl Default for SearchParams {
    fn default() -> Self {
        Self {
            torso_pitch: 0.0,
            ribcage_roll: 0.0,
            head_yaw: 0.0,
            light_x: -0.5,
            light_y: -0.8,
            line_weight: 1.0,
            hatch_density: 1.0,
            contour_view_min: 0.3,
            suggestive_kappa_min: 0.02,
            crease_grad_min: 0.15,
        }
    }
}

/// Build figure field from search params.
fn build_field(p: &SearchParams) -> F {
    let h = 110.0;
    let neck = V2::new(250.0, 200.0);
    let hip = V2::new(250.0, 360.0);
    let shl = V2::new(215.0, 225.0);
    let shr = V2::new(285.0, 225.0);

    // Rotate ribcage by torso_pitch around hip.
    let (s, c) = p.torso_pitch.sin_cos();
    let shl = V2::new(
        hip.x + (shl.x - hip.x) * c - (shl.y - hip.y) * s,
        hip.y + (shl.x - hip.x) * s + (shl.y - hip.y) * c,
    );
    let shr = V2::new(
        hip.x + (shr.x - hip.x) * c - (shr.y - hip.y) * s,
        hip.y + (shr.x - hip.x) * s + (shr.y - hip.y) * c,
    );

    let torso = F::smooth(
        20.0,
        vec![
            F::taper(shl, neck, h * 0.55, h * 0.50),
            F::taper(neck, hip, h * 0.60, h * 0.55),
        ],
    );
    let ribcage = F::ellipse(
        V2::new((shl.x + shr.x) / 2.0, 215.0),
        h * 0.65,
        h * 0.45,
        p.ribcage_roll,
    );
    let pelvis = F::ellipse(V2::new(hip.x, hip.y + h * 0.10), h * 0.40, h * 0.30, 0.0);
    let head = F::ellipse(V2::new(neck.x, neck.y - h * 0.55), h * 0.50, h * 0.55, p.head_yaw);
    let l_arm = F::taper(shl, V2::new(190.0, 310.0), h * 0.25, h * 0.20);
    let r_arm = F::taper(shr, V2::new(310.0, 310.0), h * 0.25, h * 0.20);
    let l_leg = F::taper(V2::new(235.0, 400.0), V2::new(225.0, 525.0), h * 0.28, h * 0.22);
    let r_leg = F::taper(V2::new(265.0, 400.0), V2::new(275.0, 525.0), h * 0.28, h * 0.22);

    F::smooth(7.0, vec![torso, ribcage, pelvis, head, l_arm, r_arm, l_leg, r_leg])
}

/// Render marks to grayscale image.
fn render(marks: &[Mark]) -> RgbaImage {
    let mut img = RgbaImage::from_pixel(W as u32, H as u32, image::Rgba([3, 6, 14, 255]));
    for m in marks {
        solemn_engine::construct::raster::rasterize_mark_into(m, &mut img);
    }
    img
}

/// Marks from field: contour + interior creases + hatch.
fn marks_from_field(f: &F, p: &SearchParams) -> Vec<Mark> {
    let bounds = (40.0, 40.0, 460.0, 560.0);
    let view_dir = V2::new(0.0, -1.0);
    let light = V2::new(p.light_x, p.light_y);

    let ls_params = LineSelectParams {
        contour_view_min: p.contour_view_min,
        suggestive_kappa_min: p.suggestive_kappa_min,
        crease_grad_min: p.crease_grad_min,
        contour_width: 2.5 * p.line_weight,
        fine_width: 1.0 * p.line_weight,
        ..Default::default()
    };

    let dists = select_lines(f, bounds, STEP, view_dir, light, &ls_params);
    let mut marks = distinctions_to_marks(&dists, &ls_params);

    // Add hatch from tone field.
    let tf = ToneField::build(f, W, H, light, 3);
    let hatch = hatch_streamlines(
        f, &tf, 8.0 * p.hatch_density, 1.2,
        [0.15, 0.20, 0.30, 1.0], 0.85, 0.15, true,
    );
    marks.extend(hatch);

    marks
}

/// Score a parameter set via D_percept.
fn score_params(p: &SearchParams) -> f32 {
    let f = build_field(p);
    let marks = marks_from_field(&f, p);
    let img = render(&marks);
    let d = score(&marks, &img, W, H);
    d.total
}
pub fn search(start: SearchParams, budget: usize) -> (SearchParams, f32) {
    let mut best = start.clone();
    let mut best_score = score_params(&best);

    let mut step_sizes = vec![
        ("torso_pitch", 0.15),
        ("ribcage_roll", 0.15),
        ("head_yaw", 0.15),
        ("light_x", 0.1),
        ("light_y", 0.1),
        ("line_weight", 0.15),
        ("hatch_density", 0.15),
        ("contour_view_min", 0.05),
        ("suggestive_kappa_min", 0.005),
        ("crease_grad_min", 0.02),
    ];

    let mut iter = 0;
    while iter < budget {
        let mut improved = false;
        for &(name, step) in &step_sizes {
            for sign in [1.0f32, -1.0] {
                let mut trial = best.clone();
                match name {
                    "torso_pitch" => trial.torso_pitch += sign * step,
                    "ribcage_roll" => trial.ribcage_roll += sign * step,
                    "head_yaw" => trial.head_yaw += sign * step,
                    "light_x" => trial.light_x = (trial.light_x + sign * step).clamp(-1.0, 1.0),
                    "light_y" => trial.light_y = (trial.light_y + sign * step).clamp(-1.0, 1.0),
                    "line_weight" => trial.line_weight = (trial.line_weight + sign * step).clamp(0.3, 2.0),
                    "hatch_density" => trial.hatch_density = (trial.hatch_density + sign * step).clamp(0.5, 2.0),
                    "contour_view_min" => trial.contour_view_min = (trial.contour_view_min + sign * step).clamp(0.0, 0.9),
                    "suggestive_kappa_min" => trial.suggestive_kappa_min = (trial.suggestive_kappa_min + sign * step).clamp(0.005, 0.1),
                    "crease_grad_min" => trial.crease_grad_min = (trial.crease_grad_min + sign * step).clamp(0.05, 0.5),
                    _ => {}
                }
                let s = score_params(&trial);
                if s < best_score {
                    best = trial;
                    best_score = s;
                    improved = true;
                }
            }
        }
        if !improved {
            // Shrink steps and continue.
            for s in &mut step_sizes {
                s.1 *= 0.5;
            }
            if step_sizes[0].1 < 1e-4 {
                break;
            }
        }
        iter += 1;
    }
    (best, best_score)
}

fn main() {
    let start = SearchParams::default();
    println!("Initial score: {:.4}", score_params(&start));

    let (best, best_score) = search(start, 40);
    println!("Best score: {:.4}", best_score);
    println!("{best:#?}");

    // Render best.
    let f = build_field(&best);
    let marks = marks_from_field(&f, &best);
    let img = render(&marks);
    img.save("export/field_search.png").ok();
    println!("marks: {} (fills {}, strokes {})",
        marks.len(),
        marks.iter().filter(|m| m.fill).count(),
        marks.iter().filter(|m| !m.fill).count());
    println!("wrote export/field_search.png");
}

use solemn_engine::construct::raster::rasterize_mark_into;
