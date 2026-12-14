//! Rasterize a page to an in-memory RGBA image for PNG export.
//! Software rasterizer (no GPU dependency) so PNG export works headlessly.
//!
//! Render order: background -> panels -> layer content (raster bitmap first,
//! then vector strokes/shapes/text) -> bubbles -> SFX. Each layer's raster
//! bitmap is composited with the layer's blend mode and opacity.

use image::{ImageBuffer, Rgba, RgbaImage};
use crate::comic::{BlendMode, BubbleShape, Page, ShapeKind};
use crate::font::FontContext;
use crate::raster::{rasterize_mesh, rasterize_polygon};
use crate::stroke::Stroke;
use crate::tess;

pub fn render_page(page: &Page, font: &FontContext, scale: f32) -> RgbaImage {
    let w = (page.width * scale) as u32;
    let h = (page.height * scale) as u32;
    let mut img = ImageBuffer::from_pixel(w, h, rgba(page.background));

    // panels first (backgrounds)
    for panel in &page.panels {
        if !panel.visible { continue; }
        draw_rect(&mut img, page, panel.x, panel.y, panel.width, panel.height, scale,
            panel.fill_color, panel.border_color, panel.border, BlendMode::Normal, 1.0);
    }

    // layer content: raster bitmap then vector strokes/shapes/text
    for layer in &page.layers {
        if !layer.visible { continue; }
        // Composite the layer's backing bitmap (raster painting) first.
        if let Some(raster) = &layer.raster {
            composite_raster(&mut img, page, raster, layer.blend_mode, layer.opacity, scale);
        }
        let opacity = layer.opacity.clamp(0.0, 1.0);
        let alpha = (opacity * 255.0) as u8;
        for stroke in &layer.strokes {
            draw_stroke_into(&mut img, page, stroke, scale, alpha, layer.blend_mode);
        }
        for shape in &layer.shapes {
            if !shape.visible { continue; }
            let a = ((shape.color[3] * layer.opacity) * 255.0) as u8;
            let alpha = (a as f32 / 255.0).clamp(0.0, 1.0);
            let fill = if shape.filled { shape.fill_color } else { [0.0; 4] };
            match shape.kind {
                ShapeKind::Rect => draw_rect(&mut img, page, shape.x1, shape.y1,
                    (shape.x2 - shape.x1).abs(), (shape.y2 - shape.y1).abs(), scale,
                    fill, shape.color, shape.width, layer.blend_mode, alpha),
                ShapeKind::Ellipse => draw_ellipse(&mut img, page, shape.x1, shape.y1,
                    (shape.x2 - shape.x1).abs(), (shape.y2 - shape.y1).abs(), scale,
                    fill, shape.color, shape.width, layer.blend_mode, alpha),
                ShapeKind::Line => draw_line(&mut img, page, shape.x1, shape.y1, shape.x2, shape.y2,
                    scale, shape.color, shape.width, a, layer.blend_mode),
                ShapeKind::Polygon => {
                    if shape.vertices.len() >= 3 {
                        let color = Rgba([
                            (shape.fill_color[0].clamp(0.0,1.0)*255.0) as u8,
                            (shape.fill_color[1].clamp(0.0,1.0)*255.0) as u8,
                            (shape.fill_color[2].clamp(0.0,1.0)*255.0) as u8,
                            (shape.fill_color[3].clamp(0.0,1.0)*255.0) as u8,
                        ]);
                        rasterize_polygon(
                            &mut img, &shape.vertices,
                            0.0, 0.0, scale,
                            color, layer.blend_mode, alpha,
                        );
                    }
                }
                ShapeKind::Bezier => {
                    let n_samples = 32;
                    let mut prev: Option<[f32; 2]> = None;
                    for i in 0..=n_samples {
                        let t = i as f32 / n_samples as f32;
                        let u = 1.0 - t;
                        let u2 = u * u;
                        let u3 = u2 * u;
                        let t2 = t * t;
                        let t3 = t2 * t;
                        let px = u3 * shape.x1 + 3.0 * u2 * t * shape.bezier_p1[0] + 3.0 * u * t2 * shape.bezier_p2[0] + t3 * shape.x2;
                        let py = u3 * shape.y1 + 3.0 * u2 * t * shape.bezier_p1[1] + 3.0 * u * t2 * shape.bezier_p2[1] + t3 * shape.y2;
                        let p = [px, py];
                        if let Some(pa) = prev {
                            draw_line(&mut img, page, pa[0], pa[1], p[0], p[1],
                                scale, shape.color, shape.width, a, layer.blend_mode);
                        }
                        prev = Some(p);
                    }
                }
            }
        }
        for text in &layer.texts {
            if !text.visible { continue; }
            let size = (text.size * scale).max(2.0);
            if let Some((_tx, _ty, _tw, _th)) = font.draw_text(
                &mut img,
                &text.text,
                text.x * scale,
                text.y * scale,
                size,
                text.color,
                layer.blend_mode,
                opacity,
            ) {
                // drawn
            } else {
                // No font available: fallback placeholder square.
                draw_rect(&mut img, page, text.x, text.y - size * 0.8, size, size, scale,
                    text.color, text.color, 0.0, BlendMode::Normal, 1.0);
            }
        }
    }

    // bubbles & lettering
    for bubble in &page.bubbles {
        if !bubble.visible { continue; }
        draw_bubble(&mut img, page, bubble, font, scale);
    }

    // screentones (halftone patterns)
    for tone in &page.screentones {
        if !tone.visible { continue; }
        draw_screentone(&mut img, page, tone, scale);
    }

    // sound effects (display lettering)
    for sfx in &page.sound_effects {
        if !sfx.visible { continue; }
        draw_sfx(&mut img, page, sfx, font, scale);
    }

    img
}

fn draw_bubble(
    img: &mut RgbaImage,
    page: &Page,
    bubble: &crate::comic::Bubble,
    font: &FontContext,
    scale: f32,
) {
    let border = if bubble.shape == BubbleShape::Shout { 2.6 } else { 2.0 };
    // Tail first, so the body hides its base and it reads as attached.
    if bubble.shape != BubbleShape::Rect {
        let bx = bubble.x + bubble.width * 0.5;
        let by = bubble.y + bubble.height * 0.5;
        let dx = bubble.tail_x - bx;
        let dy = bubble.tail_y - by;
        let len = (dx * dx + dy * dy).sqrt().max(1.0);
        let ux = dx / len;
        let uy = dy / len;
        // Point on the ellipse edge in the tail direction.
        let rx = bubble.width * 0.5;
        let ry = bubble.height * 0.5;
        let t = 1.0 / ((ux / rx).powi(2) + (uy / ry).powi(2)).sqrt();
        let ex = bx + ux * t;
        let ey = by + uy * t;
        let spread = (bubble.width.min(bubble.height) * 0.30).max(7.0);
        let px = -uy * spread;
        let py = ux * spread;
        let tri = vec![
            [ex + px, ey + py],
            [bubble.tail_x, bubble.tail_y],
            [ex - px, ey - py],
        ];
        let fill = Rgba([
            (bubble.fill_color[0].clamp(0.0, 1.0) * 255.0) as u8,
            (bubble.fill_color[1].clamp(0.0, 1.0) * 255.0) as u8,
            (bubble.fill_color[2].clamp(0.0, 1.0) * 255.0) as u8,
            (bubble.fill_color[3].clamp(0.0, 1.0) * 255.0) as u8,
        ]);
        rasterize_polygon(img, &tri, 0.0, 0.0, scale, fill, BlendMode::Normal, 1.0);
        draw_line(
            img, page, tri[0][0], tri[0][1], tri[1][0], tri[1][1], scale,
            bubble.border_color, border, 255, BlendMode::Normal,
        );
        draw_line(
            img, page, tri[1][0], tri[1][1], tri[2][0], tri[2][1], scale,
            bubble.border_color, border, 255, BlendMode::Normal,
        );
    }

    match bubble.shape {
        BubbleShape::Rect => {
            draw_rect(img, page, bubble.x, bubble.y, bubble.width, bubble.height, scale,
                bubble.fill_color, bubble.border_color, 1.5, BlendMode::Normal, 1.0);
        }
        BubbleShape::Shout => {
            let cx = bubble.x + bubble.width * 0.5;
            let cy = bubble.y + bubble.height * 0.5;
            let rx = bubble.width * 0.5;
            let ry = bubble.height * 0.5;
            let n = 20usize;
            let mut pts = Vec::with_capacity(n);
            for i in 0..n {
                let a = i as f32 / n as f32 * std::f32::consts::TAU;
                let outer = if i % 2 == 0 { 1.04 } else { 0.80 };
                let j = 0.03 * (i as f32 * 1.7).sin();
                let r = outer + j;
                pts.push([cx + a.cos() * rx * r, cy + a.sin() * ry * r]);
            }
            let fill = Rgba([
                (bubble.fill_color[0].clamp(0.0, 1.0) * 255.0) as u8,
                (bubble.fill_color[1].clamp(0.0, 1.0) * 255.0) as u8,
                (bubble.fill_color[2].clamp(0.0, 1.0) * 255.0) as u8,
                (bubble.fill_color[3].clamp(0.0, 1.0) * 255.0) as u8,
            ]);
            rasterize_polygon(img, &pts, 0.0, 0.0, scale, fill, BlendMode::Normal, 1.0);
            for i in 0..n {
                let a = pts[i];
                let b = pts[(i + 1) % n];
                draw_line(img, page, a[0], a[1], b[0], b[1], scale,
                    bubble.border_color, 2.4, 255, BlendMode::Normal);
            }
        }
        _ => {
            draw_ellipse(img, page, bubble.x, bubble.y, bubble.width, bubble.height, scale,
                bubble.fill_color, bubble.border_color, border, BlendMode::Normal, 1.0);
        }
    }

    // Lettering.
    if bubble.text.trim().is_empty() {
        return;
    }
    let pad = (bubble.text_size * 0.60).max(4.0);
    let px = bubble.text_size.max(6.0) * scale;
    let cx = (bubble.x + bubble.width * 0.5) * scale;
    let top = bubble.y * scale + pad * scale;
    let max_w = (bubble.width - pad * 2.0) * scale;
    if bubble.shape == BubbleShape::Rect {
        font.draw_wrapped_left(
            img, &bubble.text, (bubble.x + pad) * scale, top, px, max_w,
            bubble.text_color, BlendMode::Normal, 1.0,
        );
    } else {
        font.draw_wrapped_centered(
            img, &bubble.text, cx, top, px, max_w,
            bubble.text_color, BlendMode::Normal, 1.0,
        );
    }
}

fn draw_sfx(
    img: &mut RgbaImage,
    page: &Page,
    sfx: &crate::comic::SoundEffect,
    font: &FontContext,
    scale: f32,
) {
    let px = (26.0 * sfx.scale * scale).max(10.0);
    let w = font.measure_display(&sfx.text, px);
    let cx = sfx.x * scale;
    let cy = sfx.y * scale;
    let left = cx - w * 0.5;
    let baseline = cy + px * 0.35;
    // Ink outline for punch, then the fill colour on top.
    let o = (px * 0.055).max(1.0);
    let ink = [0.055, 0.06, 0.075, 1.0];
    for (dx, dy) in [
        (-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0),
        (-0.7, -0.7), (0.7, -0.7), (-0.7, 0.7), (0.7, 0.7),
    ] {
        font.draw_display_text(
            img, &sfx.text, left + dx * o, baseline + dy * o, px, ink,
            BlendMode::Normal, 1.0,
        );
    }
    font.draw_display_text(
        img, &sfx.text, left, baseline, px, sfx.color, BlendMode::Normal, 1.0,
    );
}

/// Render at `scale` with 2x supersampling, then downsample for clean
/// anti-aliased edges on raster shapes and lettering.
pub fn render_page_aa(page: &Page, font: &FontContext, scale: f32) -> RgbaImage {
    let ss = (scale * 2.0).max(1.0);
    let big = render_page(page, font, ss);
    let w = (page.width * scale).round().max(1.0) as u32;
    let h = (page.height * scale).round().max(1.0) as u32;
    image::imageops::resize(&big, w, h, image::imageops::FilterType::Triangle)
}


/// Render a halftone screentone pattern over a rectangular area.
/// Uses rotated dot grid: dots at angle, size varies with density.
fn draw_screentone(img: &mut RgbaImage, page: &Page, tone: &crate::comic::Screentone, scale: f32) {
    let (ox, oy) = px(page, tone.x, tone.y, scale);
    let w_px = (tone.width * scale).round() as i32;
    let h_px = (tone.height * scale).round() as i32;
    let (iw, ih) = img.dimensions();
    let ox = ox as i32;
    let oy = oy as i32;
    if ox < 0 || oy < 0 || ox >= iw as i32 || oy >= ih as i32 {
        return;
    }

    let angle_rad = tone.angle.to_radians();
    let cos_a = angle_rad.cos();
    let sin_a = angle_rad.sin();

    // Dot spacing in pixels based on lines per inch.
    // Assume 96 DPI screen: lpi dots per inch -> 96/lpi dots per pixel -> spacing in pixels.
    let spacing_px = 96.0 / tone.lines_per_inch.max(1.0);
    let max_dot = spacing_px * 0.9;

    let color = tone.color;

    for dy in 0..h_px {
        let yy = oy as i32 + dy;
        if yy < 0 || yy >= ih as i32 { continue; }
        for dx in 0..w_px {
            let xx = ox as i32 + dx;
            if xx < 0 || xx >= iw as i32 { continue; }

            // Relative position in screentone space.
            let rel_x = dx as f32;
            let rel_y = dy as f32;

            // Rotate coordinates by angle.
            let rx = rel_x * cos_a - rel_y * sin_a;
            let ry = rel_x * sin_a + rel_y * cos_a;

            // Grid position.
            let gx = rx / spacing_px;
            let gy = ry / spacing_px;

            // Distance to nearest grid center.
            let cx = gx.round();
            let cy = gy.round();
            let dx_grid = (gx - cx).abs();
            let dy_grid = (gy - cy).abs();
            let dist = (dx_grid * dx_grid + dy_grid * dy_grid).sqrt() * spacing_px;

            // Dot radius based on density.
            let dot_radius = max_dot * tone.density;

            if dist <= dot_radius {
                let existing = img.get_pixel(xx as u32, yy as u32);
                let out = BlendMode::Normal.blend(
                    [color[0], color[1], color[2], color[3]],
                    [existing[0] as f32 / 255.0, existing[1] as f32 / 255.0, existing[2] as f32 / 255.0, existing[3] as f32 / 255.0],
                    1.0,
                );
                img.put_pixel(xx as u32, yy as u32, Rgba([
                    (out[0] * 255.0).round().clamp(0.0, 255.0) as u8,
                    (out[1] * 255.0).round().clamp(0.0, 255.0) as u8,
                    (out[2] * 255.0).round().clamp(0.0, 255.0) as u8,
                    (out[3] * 255.0).round().clamp(0.0, 255.0) as u8,
                ]));
            }
        }
    }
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

/// Composite a layer's backing bitmap onto the output image using the layer's
/// blend mode and opacity. The raster is stored at page resolution; scale maps
/// page units to output pixels.
fn composite_raster(
    out: &mut RgbaImage,
    _page: &Page,
    raster: &crate::comic::RasterImage,
    mode: BlendMode,
    opacity: f32,
    _scale: f32,
) {
    let ow = out.width() as i32;
    let oh = out.height() as i32;
    let rw = raster.width as i32;
    let rh = raster.height as i32;
    // Map raster (page) pixels to output pixels by scale.
    let sx = ow as f32 / rw.max(1) as f32;
    let sy = oh as f32 / rh.max(1) as f32;
    for ry in 0..rh {
        for rx in 0..rw {
            let i = ((ry * rw + rx) * 4) as usize;
            if i + 3 >= raster.pixels.len() { continue; }
            let src = Rgba([
                raster.pixels[i],
                raster.pixels[i + 1],
                raster.pixels[i + 2],
                raster.pixels[i + 3],
            ]);
            if src[3] == 0 { continue; }
            let ox = (rx as f32 * sx).round() as i32;
            let oy = (ry as f32 * sy).round() as i32;
            let existing = out.get_pixel(ox as u32, oy as u32);
            let out_c = mode.blend(
                [src[0] as f32/255.0, src[1] as f32/255.0, src[2] as f32/255.0, src[3] as f32/255.0],
                [existing[0] as f32/255.0, existing[1] as f32/255.0, existing[2] as f32/255.0, existing[3] as f32/255.0],
                opacity,
            );
            out.put_pixel(ox as u32, oy as u32, Rgba([
                (out_c[0] * 255.0).round().clamp(0.0, 255.0) as u8,
                (out_c[1] * 255.0).round().clamp(0.0, 255.0) as u8,
                (out_c[2] * 255.0).round().clamp(0.0, 255.0) as u8,
                (out_c[3] * 255.0).round().clamp(0.0, 255.0) as u8,
            ]));
        }
    }
}

fn set_px_local(img: &mut RgbaImage, x: i32, y: i32, c: Rgba<u8>) {
    let (iw, ih) = img.dimensions();
    if x < 0 || y < 0 || x >= iw as i32 || y >= ih as i32 { return; }
    img.put_pixel(x as u32, y as u32, c);
}

fn draw_rect(img: &mut RgbaImage, page: &Page, x: f32, y: f32, w: f32, h: f32, scale: f32,
             fill: [f32; 4], stroke: [f32; 4], border: f32, mode: BlendMode, opacity: f32) {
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
            let existing = img.get_pixel(xx as u32, yy as u32);
            let out_c = mode.blend(
                [fc[0] as f32/255.0, fc[1] as f32/255.0, fc[2] as f32/255.0, fc[3] as f32/255.0],
                [existing[0] as f32/255.0, existing[1] as f32/255.0, existing[2] as f32/255.0, existing[3] as f32/255.0],
                opacity,
            );
            img.put_pixel(xx as u32, yy as u32, Rgba([
                (out_c[0]*255.0).round().clamp(0.0,255.0) as u8,
                (out_c[1]*255.0).round().clamp(0.0,255.0) as u8,
                (out_c[2]*255.0).round().clamp(0.0,255.0) as u8,
                (out_c[3]*255.0).round().clamp(0.0,255.0) as u8,
            ]));
        }
    }
    if b > 0 {
        for dy in 0..h_px {
            let yy = oy as i32 + dy;
            if yy < 0 || yy >= ih as i32 { continue; }
            for dx in 0..b {
                set_px_local(img, ox as i32 + dx, yy, sc);
                set_px_local(img, ox as i32 + w_px - 1 - dx, yy, sc);
            }
        }
        for dx in 0..w_px {
            let xx = ox as i32 + dx;
            if xx < 0 || xx >= iw as i32 { continue; }
            for dy in 0..b {
                set_px_local(img, xx, oy as i32 + dy, sc);
                set_px_local(img, xx, oy as i32 + h_px - 1 - dy, sc);
            }
        }
    }
}

fn draw_line(img: &mut RgbaImage, page: &Page, x1: f32, y1: f32, x2: f32, y2: f32, scale: f32,
             color: [f32; 4], width: f32, alpha: u8, mode: BlendMode) {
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
                let x = x0 as i32 + dx2;
                let y = y0 as i32 + dy2;
                let (iw, ih) = img.dimensions();
                if x < 0 || y < 0 || x >= iw as i32 || y >= ih as i32 { continue; }
                let existing = img.get_pixel(x as u32, y as u32);
                let out_c = mode.blend(
                    [c[0] as f32/255.0, c[1] as f32/255.0, c[2] as f32/255.0, c[3] as f32/255.0],
                    [existing[0] as f32/255.0, existing[1] as f32/255.0, existing[2] as f32/255.0, existing[3] as f32/255.0],
                    1.0,
                );
                img.put_pixel(x as u32, y as u32, Rgba([
                    (out_c[0]*255.0).round().clamp(0.0,255.0) as u8,
                    (out_c[1]*255.0).round().clamp(0.0,255.0) as u8,
                    (out_c[2]*255.0).round().clamp(0.0,255.0) as u8,
                    (out_c[3]*255.0).round().clamp(0.0,255.0) as u8,
                ]));
            }
        }
        if x0 == x1p && y0 == y1p { break; }
        let e2 = 2 * err;
        if e2 > -dy { err -= dy; x0 = (x0 as i32 + sx) as u32; }
        if e2 < dx { err += dx; y0 = (y0 as i32 + sy) as u32; }
    }
}

fn draw_ellipse(img: &mut RgbaImage, _page: &Page, x: f32, y: f32, w: f32, h: f32, scale: f32,
                fill: [f32; 4], stroke: [f32; 4], border: f32, mode: BlendMode, opacity: f32) {
    let cx = (x + w * 0.5) * scale;
    let cy = (y + h * 0.5) * scale;
    let rx = (w * 0.5 * scale).max(1.0);
    let ry = (h * 0.5 * scale).max(1.0);
    let fc = rgba(fill);
    let sc = rgba(stroke);
    let b = (border * scale).round() as i32;
    let rx_i = rx as i32; let ry_i = ry as i32;
    let cx_i = cx as i32; let cy_i = cy as i32;
    let rxf = rx_i as f64;
    let ryf = ry_i as f64;
    let rr = rxf * rxf * ryf * ryf;
    for dy in -ry_i..=ry_i {
        for dx in -rx_i..=rx_i {
            let dxf = dx as f64;
            let dyf = dy as f64;
            let dd = dxf * dxf * ryf * ryf + dyf * dyf * rxf * rxf;
            let on_edge = b > 0 && dd > rr && dd <= (rr + (rx_i.max(ry_i) as f64) * 2.0);
            if dd <= rr || on_edge {
                let xx = cx_i + dx; let yy = cy_i + dy;
                let (iw, ih) = img.dimensions();
                if xx < 0 || yy < 0 || xx >= iw as i32 || yy >= ih as i32 { continue; }
                let existing = img.get_pixel(xx as u32, yy as u32);
                let use_fill = dd <= rr;
                let col = if use_fill { fc } else { sc };
                let op = if use_fill { opacity } else { 1.0 };
                let out_c = mode.blend(
                    [col[0] as f32/255.0, col[1] as f32/255.0, col[2] as f32/255.0, col[3] as f32/255.0],
                    [existing[0] as f32/255.0, existing[1] as f32/255.0, existing[2] as f32/255.0, existing[3] as f32/255.0],
                    op,
                );
                img.put_pixel(xx as u32, yy as u32, Rgba([
                    (out_c[0]*255.0).round().clamp(0.0,255.0) as u8,
                    (out_c[1]*255.0).round().clamp(0.0,255.0) as u8,
                    (out_c[2]*255.0).round().clamp(0.0,255.0) as u8,
                    (out_c[3]*255.0).round().clamp(0.0,255.0) as u8,
                ]));
            }
        }
    }
}

fn draw_stroke_into(img: &mut RgbaImage, page: &Page, stroke: &Stroke, scale: f32, alpha: u8, mode: BlendMode) {
    let mesh = crate::tess::tessellate_stroke(stroke);
    if mesh.vtx.is_empty() { return; }
    let c = Rgba([(stroke.color[0].clamp(0.0,1.0)*255.0) as u8,
                  (stroke.color[1].clamp(0.0,1.0)*255.0) as u8,
                  (stroke.color[2].clamp(0.0,1.0)*255.0) as u8, alpha]);
    // Scale the tessellated mesh from page units to output pixels.
    let mut scaled = mesh.clone();
    for v in &mut scaled.vtx {
        v.pos[0] *= scale;
        v.pos[1] *= scale;
    }
    rasterize_mesh(img, &scaled, c, mode, alpha as f32 / 255.0);
}

fn draw_line_vector(img: &mut RgbaImage, mut x0: i32, mut y0: i32, x1: i32, y1: i32, w: i32, c: Rgba<u8>, mode: BlendMode) {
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
                if x < 0 || y < 0 || x >= iw as i32 || y >= ih as i32 { continue; }
                let existing = img.get_pixel(x as u32, y as u32);
                let out_c = mode.blend(
                    [c[0] as f32/255.0, c[1] as f32/255.0, c[2] as f32/255.0, c[3] as f32/255.0],
                    [existing[0] as f32/255.0, existing[1] as f32/255.0, existing[2] as f32/255.0, existing[3] as f32/255.0],
                    1.0,
                );
                img.put_pixel(x as u32, y as u32, Rgba([
                    (out_c[0]*255.0).round().clamp(0.0,255.0) as u8,
                    (out_c[1]*255.0).round().clamp(0.0,255.0) as u8,
                    (out_c[2]*255.0).round().clamp(0.0,255.0) as u8,
                    (out_c[3]*255.0).round().clamp(0.0,255.0) as u8,
                ]));
            }
        }
        if x0 == x1 && y0 == y1 { break; }
        let e2 = 2 * err;
        if e2 > -dy { err -= dy; x0 += sx; }
        if e2 < dx { err += dx; y0 += sy; }
    }
}

impl Page {
    /// Export the page to a PNG file at `scale` pixels-per-page-unit.
    pub fn export_png(&self, path: &str, scale: f32) -> anyhow::Result<()> {
        let font = crate::font::FontContext::new();
        let img = render_page(self, &font, scale);
        img.save(path).map_err(|e| anyhow::anyhow!("png save {path}: {e}"))
    }

    /// Export an anti-aliased PNG (2x supersampled then downscaled).
    pub fn export_png_aa(&self, path: &str, scale: f32) -> anyhow::Result<()> {
        let font = crate::font::FontContext::new();
        let img = render_page_aa(self, &font, scale);
        img.save(path).map_err(|e| anyhow::anyhow!("png save {path}: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::comic::{Page, ShapeItem, ShapeKind};

    #[test]
    fn unfilled_rectangles_and_ellipses_preserve_the_page_background() {
        let mut page = Page::new(32.0, 32.0);
        page.background = [0.02, 0.04, 0.08, 1.0];

        let mut rect = ShapeItem::new(
            "rect",
            ShapeKind::Rect,
            3.0,
            3.0,
            14.0,
            14.0,
            [1.0, 0.0, 0.0, 1.0],
            1.0,
        );
        rect.fill_color = [1.0, 1.0, 1.0, 1.0];
        page.layers[0].shapes.push(rect);

        let mut ellipse = ShapeItem::new(
            "ellipse",
            ShapeKind::Ellipse,
            18.0,
            18.0,
            29.0,
            29.0,
            [0.0, 1.0, 0.0, 1.0],
            1.0,
        );
        ellipse.fill_color = [1.0, 1.0, 1.0, 1.0];
        page.layers[0].shapes.push(ellipse);

        let image = render_page(&page, &FontContext::new(), 1.0);
        let background = rgba(page.background);
        assert_eq!(*image.get_pixel(8, 8), background);
        assert_eq!(*image.get_pixel(23, 23), background);
    }
}
