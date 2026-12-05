//! Shared rasterization routines used by both the document (live painting)
//! and render_png (PNG export). Keeps the two paths identical.

use image::{ImageBuffer, Rgba, RgbaImage};
use crate::comic::BlendMode;

pub fn set_px(img: &mut RgbaImage, x: i32, y: i32, c: Rgba<u8>) {
    let (iw, ih) = img.dimensions();
    if x < 0 || y < 0 || x >= iw as i32 || y >= ih as i32 {
        return;
    }
    img.put_pixel(x as u32, y as u32, c);
}

pub fn draw_line_px(
    img: &mut RgbaImage,
    mut x0: i32,
    mut y0: i32,
    x1: i32,
    y1: i32,
    w: i32,
    c: Rgba<u8>,
    mode: BlendMode,
    opacity: f32,
) {
    let dx = (x1 - x0).abs();
    let dy = (y1 - y0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx - dy;
    loop {
        for dy2 in -w..=w {
            for dx2 in -w..=w {
                let x = x0 + dx2;
                let y = y0 + dy2;
                let (iw, ih) = img.dimensions();
                if x < 0 || y < 0 || x >= iw as i32 || y >= ih as i32 {
                    continue;
                }
                let existing = img.get_pixel(x as u32, y as u32);
                // Blend existing over the new stroke color (dst=existing, src=c)
                let out = mode.blend(
                    [
                        c[0] as f32 / 255.0,
                        c[1] as f32 / 255.0,
                        c[2] as f32 / 255.0,
                        c[3] as f32 / 255.0,
                    ],
                    [
                        existing[0] as f32 / 255.0,
                        existing[1] as f32 / 255.0,
                        existing[2] as f32 / 255.0,
                        existing[3] as f32 / 255.0,
                    ],
                    opacity,
                );
                img.put_pixel(
                    x as u32,
                    y as u32,
                    Rgba([
                        (out[0] * 255.0).round().clamp(0.0, 255.0) as u8,
                        (out[1] * 255.0).round().clamp(0.0, 255.0) as u8,
                        (out[2] * 255.0).round().clamp(0.0, 255.0) as u8,
                        (out[3] * 255.0).round().clamp(0.0, 255.0) as u8,
                    ]),
                );
            }
        }
        if x0 == x1 && y0 == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 > -dy {
            err -= dy;
            x0 += sx;
        }
        if e2 < dx {
            err += dx;
            y0 += sy;
        }
    }
}

pub fn rasterize_stroke(
    img: &mut RgbaImage,
    stroke: &crate::stroke::Stroke,
    mode: BlendMode,
    opacity: f32,
) {
    let points = stroke.smoothed();
    if points.len() < 2 {
        return;
    }
    let c = Rgba([
        (stroke.color[0].clamp(0.0, 1.0) * 255.0) as u8,
        (stroke.color[1].clamp(0.0, 1.0) * 255.0) as u8,
        (stroke.color[2].clamp(0.0, 1.0) * 255.0) as u8,
        (stroke.color[3].clamp(0.0, 1.0) * 255.0) as u8,
    ]);
    let w = (stroke.width).round() as i32 / 2;
    for pair in points.windows(2) {
        draw_line_px(
            img,
            pair[0].x.round() as i32,
            pair[0].y.round() as i32,
            pair[1].x.round() as i32,
            pair[1].y.round() as i32,
            w.max(1),
            c,
            mode,
            opacity,
        );
    }
}

pub fn new_blank_raster(width: u32, height: u32) -> RgbaImage {
    ImageBuffer::from_pixel(width, height, Rgba([0, 0, 0, 0]))
}
