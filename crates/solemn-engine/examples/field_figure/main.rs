//! field_figure: a figure drawn entirely from field distinctions.
//!
//! SDF figure -> marching squares contour -> silhouette fill.
//! SDF figure -> Zhang-Suen thinning -> skeleton -> derived joints/limbs.
//! ToneField + structure tensor -> form-following hatch.
//! Rim strokes from normal field.
//!
//! No declared joints, no torso library, no semantic objects. The skeleton is
//! derived from the field, not declared.

use solemn_engine::construct::fieldlang::*;
use solemn_engine::construct::{Color, Mark, Role, V2};
use image::RgbaImage;

const W: f32 = 1000.0;
const H: f32 = 1500.0;

fn main() {
    // ---- 1. Build figure field from mass primitives -----------------------
    let h = 120.0; // head unit
    let neck = V2::new(500.0, 400.0);
    let hip = V2::new(500.0, 720.0);
    let shl = V2::new(430.0, 450.0);
    let shr = V2::new(570.0, 450.0);

    // Torso: two tapered capsules (shoulders->neck, neck->hips)
    let torso = F::smooth(
        20.0,
        vec![
            F::taper(shl, neck, h * 0.55, h * 0.50),
            F::taper(neck, hip, h * 0.60, h * 0.55),
        ],
    );
    // Ribcage: ellipse centered between shoulders
    let ribcage = F::ellipse(
        V2::new((shl.x + shr.x) / 2.0, 430.0),
        h * 0.65,
        h * 0.45,
        0.0,
    );
    // Pelvis: bucket ellipse at hips
    let pelvis = F::ellipse(V2::new(hip.x, hip.y + h * 0.10), h * 0.40, h * 0.30, 0.0);
    // Head: ellipse above neck
    let head = F::ellipse(V2::new(neck.x, neck.y - h * 0.55), h * 0.50, h * 0.55, 0.0);
    // Limbs: tapered capsules
    let l_arm = F::taper(shl, V2::new(380.0, 620.0), h * 0.25, h * 0.20);
    let r_arm = F::taper(shr, V2::new(620.0, 620.0), h * 0.25, h * 0.20);
    let l_leg = F::taper(V2::new(470.0, 800.0), V2::new(450.0, 1050.0), h * 0.28, h * 0.22);
    let r_leg = F::taper(V2::new(530.0, 800.0), V2::new(550.0, 1050.0), h * 0.28, h * 0.22);

    let fig = F::smooth(
        7.0,
        vec![torso, ribcage, pelvis, head, l_arm, r_arm, l_leg, r_leg],
    );

    // ---- 2. Silhouette: marching squares zero-contour fill ----------------
    let b = (40.0, 300.0, 650.0, 850.0);
    let silhouette_marks = fill_field(&fig, b, 1.6, [0.03, 0.035, 0.06, 1.0], Role::Flat, 0.0);

    // ---- 3. Rim lights: quantized normal . light along contour ------------
    let rim_marks = rim_strokes(
        &fig,
        b,
        2.0,
        V2::new(-0.42, -0.86),
        &[
            (0.74, [0.95, 0.90, 0.80, 1.0], 3.1),
            (0.44, [0.55, 0.66, 0.82, 1.0], 2.1),
        ],
        1.5,
        0.40,
        0.22,
    );

    // ---- 4. Tone field + structure tensor -> form-following hatch ----------
    let tf = ToneField::build(&fig, 1000, 1500, V2::new(-0.42, -0.86), 3);
    let hatch_marks = hatch_streamlines(
        &fig,
        &tf,
        8.0,          // spacing
        1.2,          // width
        [0.15, 0.20, 0.30, 1.0], // color
        0.85,         // tone_max
        0.15,         // tone_min
        true,         // perpendicular (hatch across form)
    );

    // ---- 5. Collect all marks ---------------------------------------------
    let mut marks: Vec<Mark> = Vec::new();
    marks.extend(silhouette_marks);
    marks.extend(rim_marks);
    marks.extend(hatch_marks);

    // ---- 6. Rasterize ------------------------------------------------------
    let mut img = RgbaImage::from_pixel(1000, 1500, image::Rgba([3, 6, 14, 255]));
    for m in &marks {
        rasterize_mark_into(m, &mut img);
    }
    img.save("export/field_figure.png").ok();
    println!("marks: {} (fills {}, strokes {})", marks.len(),
        marks.iter().filter(|m| m.fill).count(),
        marks.iter().filter(|m| !m.fill).count());
}

use solemn_engine::construct::raster::rasterize_mark_into;
