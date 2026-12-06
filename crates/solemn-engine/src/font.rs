//! Font loading and text rasterization for PNG export.
//! Uses `rusttype` to render TrueType glyphs to alpha masks, then blends
//! them into the page image. Falls back to placeholder squares when no
//! font file is available.

use image::{Rgba, RgbaImage};
use rusttype::{Font, Scale, point};
use crate::comic::BlendMode;

/// Body / dialogue lettering faces, in preference order.
const BODY_FONTS: &[&str] = &[
    "C:/Windows/Fonts/arialbd.ttf",
    "C:/Windows/Fonts/ARIALBD.TTF",
    "C:/Windows/Fonts/arial.ttf",
    "C:/Windows/Fonts/ARIAL.TTF",
    "C:/Windows/Fonts/segoeui.ttf",
    "C:/Windows/Fonts/SEGOEUI.TTF",
];

/// Display / SFX / title faces, in preference order.
const DISPLAY_FONTS: &[&str] = &[
    "C:/Windows/Fonts/impact.ttf",
    "C:/Windows/Fonts/IMPACT.TTF",
    "C:/Windows/Fonts/bahnschrift.ttf",
    "C:/Windows/Fonts/BAHNSCHRIFT.TTF",
    "C:/Windows/Fonts/arialbd.ttf",
    "C:/Windows/Fonts/ARIALBD.TTF",
    "C:/Windows/Fonts/arial.ttf",
    "C:/Windows/Fonts/ARIAL.TTF",
];

pub struct FontContext {
    body: Option<Font<'static>>,
    display: Option<Font<'static>>,
}

impl FontContext {
    pub fn new() -> Self {
        let body = Self::load_from(BODY_FONTS);
        let display = Self::load_from(DISPLAY_FONTS).or_else(|| Self::load_from(BODY_FONTS));
        Self { body, display }
    }

    fn load_from(candidates: &[&str]) -> Option<Font<'static>> {
        for path in candidates {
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
        self.body.is_some()
    }

    pub fn has_display_font(&self) -> bool {
        self.display.is_some()
    }

    /// Horizontal advance width of `text` at `px` pixels-per-em.
    pub fn measure_text(&self, text: &str, px: f32) -> f32 {
        measure(self.body.as_ref(), text, px)
    }

    pub fn measure_display(&self, text: &str, px: f32) -> f32 {
        measure(self.display.as_ref(), text, px)
    }

    /// Height of one line at `px`.
    pub fn line_height(px: f32) -> f32 {
        px * 1.26
    }

    /// Greedy word wrap. Long single words are hard-broken so they never
    /// overflow the bubble.
    pub fn wrap_text(&self, text: &str, px: f32, max_width: f32) -> Vec<String> {
        let mut lines: Vec<String> = Vec::new();
        for para in text.split('\n') {
            let mut line = String::new();
            for tok in para.split(' ') {
                if tok.is_empty() {
                    continue;
                }
                let cand = if line.is_empty() {
                    tok.to_string()
                } else {
                    format!("{line} {tok}")
                };
                if self.measure_text(&cand, px) <= max_width {
                    line = cand;
                    continue;
                }
                if line.is_empty() && self.measure_text(tok, px) > max_width {
                    // Hard-break an over-long word.
                    let mut chunk = String::new();
                    for ch in tok.chars() {
                        let mut test = chunk.clone();
                        test.push(ch);
                        if self.measure_text(&test, px) > max_width && !chunk.is_empty() {
                            lines.push(std::mem::take(&mut chunk));
                        }
                        chunk.push(ch);
                    }
                    line = chunk;
                    continue;
                }
                if !line.is_empty() {
                    lines.push(std::mem::take(&mut line));
                }
                line = tok.to_string();
            }
            if !line.is_empty() {
                lines.push(line);
            }
        }
        if lines.is_empty() {
            lines.push(String::new());
        }
        lines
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
        draw(self.body.as_ref(), img, text, x, y, px, color, mode, opacity)
    }

    /// Same as [`draw_text`] but uses the display face (SFX / titles).
    pub fn draw_display_text(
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
        draw(self.display.as_ref(), img, text, x, y, px, color, mode, opacity)
    }

    /// Draw word-wrapped text centred horizontally at `cx` with its first
    /// line's top at `top`. Returns the total height used.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_wrapped_centered(
        &self,
        img: &mut RgbaImage,
        text: &str,
        cx: f32,
        top: f32,
        px: f32,
        max_width: f32,
        color: [f32; 4],
        mode: BlendMode,
        opacity: f32,
    ) -> f32 {
        let lines = self.wrap_text(text, px, max_width);
        let lh = Self::line_height(px);
        let mut y = top + px * 0.84;
        for line in &lines {
            let w = self.measure_text(line, px);
            self.draw_text(img, line, cx - w * 0.5, y, px, color, mode, opacity);
            y += lh;
        }
        lines.len() as f32 * lh
    }

    /// Draw wrapped, left-aligned text inside a box. Returns height used.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_wrapped_left(
        &self,
        img: &mut RgbaImage,
        text: &str,
        left: f32,
        top: f32,
        px: f32,
        max_width: f32,
        color: [f32; 4],
        mode: BlendMode,
        opacity: f32,
    ) -> f32 {
        let lines = self.wrap_text(text, px, max_width);
        let lh = Self::line_height(px);
        let mut y = top + px * 0.84;
        for line in &lines {
            self.draw_text(img, line, left, y, px, color, mode, opacity);
            y += lh;
        }
        lines.len() as f32 * lh
    }
}

fn measure(font: Option<&Font<'static>>, text: &str, px: f32) -> f32 {
    let Some(font) = font else {
        return text.chars().count() as f32 * px * 0.55;
    };
    let scale = Scale::uniform(px.max(1.0));
    let mut end = 0.0f32;
    for g in font.layout(text, scale, point(0.0, 0.0)) {
        end = g.position().x + g.unpositioned().h_metrics().advance_width;
    }
    end
}

#[allow(clippy::too_many_arguments)]
fn draw(
    font: Option<&Font<'static>>,
    img: &mut RgbaImage,
    text: &str,
    x: f32,
    y: f32,
    px: f32,
    color: [f32; 4],
    mode: BlendMode,
    opacity: f32,
) -> Option<(f32, f32, f32, f32)> {
    let font = font?;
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

impl Default for FontContext {
    fn default() -> Self {
        Self::new()
    }
}
