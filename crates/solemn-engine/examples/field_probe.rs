//! First field → distinction → ink probe.
//!
//! The figure is a scalar field (SDF). The silhouette, skeleton, and tone are
//! derived from it. The ink is the quantized result. Nothing is declared as a
//! joint or a stroke.

use image::{Rgba, RgbaImage};
use solemn_engine::construct::field::{
    figure, hatch_clipped, mask_of, simplify, thin, tone, trace_boundary,
};
use solemn_engine::construct::{raster, Brush, Mark, Path, V2};

fn main() {
    let w = 700u32;
    let h = 1000u32;
    let paper = Rgba([242, 238, 228, 255]);
    let costume = Rgba([176, 30, 40, 255]);
    let ink = [0.045, 0.05, 0.065, 1.0];
    let light = V2::new(-0.55, -0.8);

    for (name, t) in [("0", 0.0f32), ("1", 0.5f32)] {
        let sdf = figure(t);
        let mask = mask_of(&sdf, w as usize, h as usize);
        let contour = simplify(&trace_boundary(&mask, w as usize, h as usize), 4.0);
        println!("t={} mask pixels, contour points={}", t, contour.len());

        // Flat region fill (a distinction), then derived contour + tone hatch.
        let mut img = RgbaImage::from_pixel(w, h, paper);
        for y in 0..h as usize {
            for x in 0..w as usize {
                if mask[y * w as usize + x] {
                    img.put_pixel(x as u32, y as u32, costume);
                }
            }
        }

        let mut marks: Vec<Mark> = Vec::new();
        if contour.len() >= 3 {
            let poly = Path::polygon(&contour);
            marks.push(Mark::brush(poly, Brush::round(4.0).with_taper(0.0, 0.0), ink));
        }

        let bounds = (V2::ZERO, V2::new(w as f32, h as f32));
        // single hatch in mid-shadow
        marks.extend(hatch_clipped(
            &sdf, light, -0.70, 6.5, 1.5, ink, 0.55, 0.32, bounds,
        ));
        // cross-hatch in shadow
        marks.extend(hatch_clipped(
            &sdf, light, 0.60, 6.5, 1.5, ink, 0.32, 0.14, bounds,
        ));
        // dense cross-hatch reads as spot black in the core shadow
        marks.extend(hatch_clipped(
            &sdf, light, 1.20, 3.5, 1.7, ink, 0.14, 0.0, bounds,
        ));

        for m in &marks {
            raster::rasterize_mark_into(m, &mut img);
        }
        let out = format!("export/field_art_{}.png", name);
        img.save(&out).unwrap();
        println!("wrote {} ({} marks)", out, marks.len());
    }

    // Derived skeleton panel: the medial axis of the same field.
    let sdf = figure(0.0);
    let mask = mask_of(&sdf, w as usize, h as usize);
    let skel = thin(&mask, w as usize, h as usize);
    let mut img = RgbaImage::from_pixel(w, h, paper);
    for y in 0..h as usize {
        for x in 0..w as usize {
            if skel[y * w as usize + x] {
                img.put_pixel(x as u32, y as u32, Rgba([24, 92, 160, 255]));
            }
        }
    }
    img.save("export/field_skeleton.png").unwrap();
    println!("wrote export/field_skeleton.png");
}
