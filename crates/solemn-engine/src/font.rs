//! Font loading and text rasterization for PNG export.
//! Uses `rusttype` to render TrueType glyphs to alpha masks, then blends
//! them into the page image. Falls back to placeholder squares when no
//! font file is available.

use image::{Rgba, RgbaImage};
use rusttype::{Font, Scale, point};
use crate::comic::BlendMode;

pub struct FontContext {
    font: Option<Font<'static>>,
}

impl FontContext {
    pub fn new() -> Self {
        let font = Self::load_system_font();
        Self { font }
    }

    fn load_system_font() -> Option<Font<'static>> {
        let candidates = [
            "C:/Windows/Fonts/arial.ttf",
            "C:/Windows/Fonts/ARIAL.TTF",
            "C:/Windows/Fonts/segoeui.ttf",
            "C:/Windows/Fonts/SEGOEUI.TTF",
            "C:/Windows/Fonts/cour.ttf", // Courier New (monospace)
            "C:/Windows/Fonts/COUR.TTF",
        ];
        for path in &candidates {
            if let Ok(data) = std::fs::read(path) {
                let static_data: &'static [u8] = Box::leak(data.into_boxed_slice());
                if let Some(font) = Font::try_from_bytes(static_data) {
                    return Some(font);
                }
            }
        }
        None
    }

    pub fn has_font(&self) -> bool {
        self.font.is_some()
    }

    /// Render `text` at `pos` (baseline-left) with `scale` (pixels per em)
    /// into `img`, using `color` and `mode`/`opacity`. Returns the text's
    /// pixel bounding box.
    pub fn draw_text(
        &self,
        img: &mut RgbaImage,
        text: &str,
        x: f32,
        y: f32,
        px: f32,
        color: [f32; 4],
        mode: BlendMode,
        opacity: f32,
    ) -> Option<(f32, f32, f32, f32)> {
        let font = self.font.as_ref()?;
        let scale = Scale::uniform(px.max(1.0));
        let start = point(x, y);
        let mut min_x = f32::INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_x = f32::MIN;
        let mut max_y = f32::MIN;
        let mut any = false;

        for glyph in font.layout(text, scale, start) {
            if let Some(bb) = glyph.pixel_bounding_box() {
                glyph.draw(|gx, gy, v| {
                    if v > 0.0 {
                        let px_ = bb.min.x as i32 + gx as i32;
                        let py_ = bb.min.y as i32 + gy as i32;
                        let (iw, ih) = img.dimensions();
                        if px_ < 0 || py_ < 0 || px_ >= iw as i32 || py_ >= ih as i32 {
                            return;
                        }
                        let existing = img.get_pixel(px_ as u32, py_ as u32);
                        let a = (v * color[3].clamp(0.0, 1.0) * opacity).clamp(0.0, 1.0);
                        let out = mode.blend(
                            [
                                color[0].clamp(0.0, 1.0),
                                color[1].clamp(0.0, 1.0),
                                color[2].clamp(0.0, 1.0),
                                a,
                            ],
                            [
                                existing[0] as f32 / 255.0,
                                existing[1] as f32 / 255.0,
                                existing[2] as f32 / 255.0,
                                existing[3] as f32 / 255.0,
                            ],
                            1.0,
                        );
                        img.put_pixel(
                            px_ as u32,
                            py_ as u32,
                            Rgba([
                                (out[0] * 255.0).round().clamp(0.0, 255.0) as u8,
                                (out[1] * 255.0).round().clamp(0.0, 255.0) as u8,
                                (out[2] * 255.0).round().clamp(0.0, 255.0) as u8,
                                (out[3] * 255.0).round().clamp(0.0, 255.0) as u8,
                            ]),
                        );
                    }
                });
                min_x = min_x.min(bb.min.x as f32);
                min_y = min_y.min(bb.min.y as f32);
                max_x = max_x.max(bb.max.x as f32);
                max_y = max_y.max(bb.max.y as f32);
                any = true;
            }
        }

        if any {
            Some((min_x, min_y, max_x - min_x, max_y - min_y))
        } else {
            None
        }
    }
}

impl Default for FontContext {
    fn default() -> Self {
        Self::new()
    }
}
