//! Rasterize a page to an in-memory RGBA image for PNG export.
//! Software rasterizer (no GPU dependency) so PNG export works headlessly.

use image::{ImageBuffer, Rgba, RgbaImage};
use crate::comic::{BubbleShape, Page, ShapeKind};
use crate::stroke::Stroke;

pub fn render_page(page: &Page, scale: f32) -> RgbaImage {
    let w = (page.width * scale) as u32;
    let h = (page.height * scale) as u32;
    let mut img = ImageBuffer::from_pixel(w, h, rgba(page.background));

    // panels first (backgrounds)
    for panel in &page.panels {
        if !panel.visible { continue; }
        draw_rect(&mut img, page, panel.x, panel.y, panel.width, panel.height, scale,
            panel.fill_color, panel.border_color, panel.border);
    }

    // layer content
    for layer in &page.layers {
        if !layer.visible { continue; }
        let alpha = (layer.opacity.clamp(0.0, 1.0) * 255.0) as u8;
        for stroke in &layer.strokes {
            draw_stroke(&mut img, page, stroke, scale, alpha);
        }
        for shape in &layer.shapes {
            if !shape.visible { continue; }
            let a = ((shape.color[3] * layer.opacity) * 255.0) as u8;
            match shape.kind {
                ShapeKind::Rect => draw_rect(&mut img, page, shape.x1, shape.y1,
                    (shape.x2 - shape.x1).abs(), (shape.y2 - shape.y1).abs(), scale,
                    shape.fill_color, shape.color, shape.width),
                ShapeKind::Ellipse => draw_ellipse(&mut img, page, shape.x1, shape.y1,
                    (shape.x2 - shape.x1).abs(), (shape.y2 - shape.y1).abs(), scale,
                    shape.fill_color, shape.color, shape.width),
                ShapeKind::Line => draw_line(&mut img, page, shape.x1, shape.y1, shape.x2, shape.y2,
                    scale, shape.color, shape.width, a),
            }
        }
        for text in &layer.texts {
            if !text.visible { continue; }
            let size = (text.size * scale).max(2.0);
            draw_rect(&mut img, page, text.x, text.y - size * 0.8, size, size, scale,
                text.color, text.color, 0.0);
        }
    }

    // bubbles & lettering
    for bubble in &page.bubbles {
        if !bubble.visible { continue; }
        match bubble.shape {
            BubbleShape::Rect => {
                draw_rect(&mut img, page, bubble.x, bubble.y, bubble.width, bubble.height, scale,
                    bubble.fill_color, bubble.border_color, 1.5);
            }
            _ => {
                draw_ellipse(&mut img, page, bubble.x, bubble.y, bubble.width, bubble.height, scale,
                    bubble.fill_color, bubble.border_color, 1.5);
            }
        }
    }

    // sound effects (colored box placeholder)
    for sfx in &page.sound_effects {
        if !sfx.visible { continue; }
        let size = (28.0 * sfx.scale * scale).max(8.0);
        draw_rect(&mut img, page, sfx.x, sfx.y - size * 0.5, size, size, scale,
            sfx.color, sfx.color, 0.0);
    }

    img
}

fn rgba(c: [f32; 4]) -> Rgba<u8> {
    Rgba([
        (c[0].clamp(0.0, 1.0) * 255.0) as u8,
        (c[1].clamp(0.0, 1.0) * 255.0) as u8,
        (c[2].clamp(0.0, 1.0) * 255.0) as u8,
        (c[3].clamp(0.0, 1.0) * 255.0) as u8,
    ])
}

fn px(_page: &Page, x: f32, y: f32, scale: f32) -> (u32, u32) {
    ((x * scale).round() as u32, (y * scale).round() as u32)
}

fn set_px(img: &mut RgbaImage, x: i32, y: i32, c: Rgba<u8>) {
    let (iw, ih) = img.dimensions();
    if x < 0 || y < 0 || x >= iw as i32 || y >= ih as i32 { return; }
    img.put_pixel(x as u32, y as u32, c);
}

fn draw_rect(img: &mut RgbaImage, page: &Page, x: f32, y: f32, w: f32, h: f32, scale: f32,
             fill: [f32; 4], stroke: [f32; 4], border: f32) {
    let (ox, oy) = px(page, x, y, scale);
    let w_px = (w * scale).round() as i32;
    let h_px = (h * scale).round() as i32;
    let (iw, ih) = img.dimensions();
    let fc = rgba(fill);
    let sc = rgba(stroke);
    let b = (border * scale).round() as i32;
    for dy in 0..h_px {
        let yy = oy as i32 + dy;
        if yy < 0 || yy >= ih as i32 { continue; }
        for dx in 0..w_px {
            let xx = ox as i32 + dx;
            if xx < 0 || xx >= iw as i32 { continue; }
            img.put_pixel(xx as u32, yy as u32, fc);
        }
    }
    if b > 0 {
        for dy in 0..h_px {
            let yy = oy as i32 + dy;
            if yy < 0 || yy >= ih as i32 { continue; }
            for dx in 0..b {
                set_px(img, ox as i32 + dx, yy, sc);
                set_px(img, ox as i32 + w_px - 1 - dx, yy, sc);
            }
        }
        for dx in 0..w_px {
            let xx = ox as i32 + dx;
            if xx < 0 || xx >= iw as i32 { continue; }
            for dy in 0..b {
                set_px(img, xx, oy as i32 + dy, sc);
                set_px(img, xx, oy as i32 + h_px - 1 - dy, sc);
            }
        }
    }
}

fn draw_line(img: &mut RgbaImage, page: &Page, x1: f32, y1: f32, x2: f32, y2: f32, scale: f32,
             color: [f32; 4], width: f32, alpha: u8) {
    let c = Rgba([(color[0].clamp(0.0,1.0)*255.0) as u8, (color[1].clamp(0.0,1.0)*255.0) as u8,
                  (color[2].clamp(0.0,1.0)*255.0) as u8, alpha]);
    let (mut x0, mut y0) = px(page, x1, y1, scale);
    let (x1p, y1p) = px(page, x2, y2, scale);
    let dx = (x1p as i32 - x0 as i32).abs();
    let dy = (y1p as i32 - y0 as i32).abs();
    let sx = if x0 < x1p { 1 } else { -1 };
    let sy = if y0 < y1p { 1 } else { -1 };
    let mut err = dx as i32 - dy as i32;
    let w = (width * scale).round() as i32 / 2;
    loop {
        for dy2 in -w..=w {
            for dx2 in -w..=w {
                set_px(img, x0 as i32 + dx2, y0 as i32 + dy2, c);
            }
        }
        if x0 == x1p && y0 == y1p { break; }
        let e2 = 2 * err;
        if e2 > -dy { err -= dy; x0 = (x0 as i32 + sx) as u32; }
        if e2 < dx { err += dx; y0 = (y0 as i32 + sy) as u32; }
    }
}

fn draw_ellipse(img: &mut RgbaImage, _page: &Page, x: f32, y: f32, w: f32, h: f32, scale: f32,
                fill: [f32; 4], stroke: [f32; 4], border: f32) {
    let cx = (x + w * 0.5) * scale;
    let cy = (y + h * 0.5) * scale;
    let rx = (w * 0.5 * scale).max(1.0);
    let ry = (h * 0.5 * scale).max(1.0);
    let fc = rgba(fill);
    let sc = rgba(stroke);
    let b = (border * scale).round() as i32;
    let rx_i = rx as i32; let ry_i = ry as i32;
    let cx_i = cx as i32; let cy_i = cy as i32;
    for dy in -ry_i..=ry_i {
        for dx in -rx_i..=rx_i {
            let dd = (dx * dx * ry_i * ry_i + dy * dy * rx_i * rx_i) as f64;
            let rr = (rx_i * rx_i * ry_i * ry_i) as f64;
            let on_edge = b > 0 && dd > rr && dd <= (rr + (rx_i.max(ry_i) as f64) * 2.0);
            if dd <= rr || on_edge {
                let xx = cx_i + dx; let yy = cy_i + dy;
                set_px(img, xx, yy, if dd <= rr { fc } else { sc });
            }
        }
    }
}

fn draw_stroke(img: &mut RgbaImage, page: &Page, stroke: &Stroke, scale: f32, alpha: u8) {
    let points = stroke.smoothed();
    if points.len() < 2 { return; }
    let c = Rgba([(stroke.color[0].clamp(0.0,1.0)*255.0) as u8,
                  (stroke.color[1].clamp(0.0,1.0)*255.0) as u8,
                  (stroke.color[2].clamp(0.0,1.0)*255.0) as u8, alpha]);
    let w = (stroke.width * scale).round() as i32 / 2;
    for pair in points.windows(2) {
        let (x0, y0) = px(page, pair[0].x, pair[0].y, scale);
        let (x1, y1) = px(page, pair[1].x, pair[1].y, scale);
        draw_line_px(img, x0 as i32, y0 as i32, x1 as i32, y1 as i32, w, c);
    }
}

fn draw_line_px(img: &mut RgbaImage, mut x0: i32, mut y0: i32, x1: i32, y1: i32, w: i32, c: Rgba<u8>) {
    let dx = (x1 - x0).abs();
    let dy = (y1 - y0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx - dy;
    loop {
        for dy2 in -w..=w {
            for dx2 in -w..=w {
                set_px(img, x0 + dx2, y0 + dy2, c);
            }
        }
        if x0 == x1 && y0 == y1 { break; }
        let e2 = 2 * err;
        if e2 > -dy { err -= dy; x0 += sx; }
        if e2 < dx { err += dx; y0 += sy; }
    }
}
