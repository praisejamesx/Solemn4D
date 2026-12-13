//! Comic-domain primitives: pages, panels, bubbles, sound effects, layers,
//! vector shapes, text, gradients and transforms.
//!
//! Everything here is plain serializable data so the same model can be rendered
//! by the egui shell, exported to SVG, or driven over MCP by an AI agent.

use serde::{Deserialize, Serialize};

use crate::stroke::Stroke;

// ────────────────────────────────────────────────────────────────────
// Theme defaults (light paper, dark ink, red accent)
// ────────────────────────────────────────────────────────────────────

pub const INK: [f32; 4] = [0.07, 0.09, 0.12, 1.0];
pub const PAPER: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
pub const RED: [f32; 4] = [0.86, 0.15, 0.15, 1.0];
pub const MUTED_INK: [f32; 4] = [0.35, 0.39, 0.45, 1.0];

// ────────────────────────────────────────────────────────────────────
// Transform
// ────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Transform {
    pub x: f32,
    pub y: f32,
    pub scale_x: f32,
    pub scale_y: f32,
    pub rotation: f32, // degrees
}

impl Transform {
    pub fn new(x: f32, y: f32) -> Self {
        Self {
            x,
            y,
            scale_x: 1.0,
            scale_y: 1.0,
            rotation: 0.0,
        }
    }

    pub fn with_scale(mut self, scale: f32) -> Self {
        self.scale_x = scale;
        self.scale_y = scale;
        self
    }
}

impl Default for Transform {
    fn default() -> Self {
        Self::new(0.0, 0.0)
    }
}

// ────────────────────────────────────────────────────────────────────
// Gradient
// ────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Gradient {
    None,
    Linear {
        angle: f32, // degrees
        stops: Vec<GradientStop>,
    },
    Radial {
        center_x: f32,
        center_y: f32,
        radius: f32,
        stops: Vec<GradientStop>,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GradientStop {
    pub offset: f32, // 0.0 .. 1.0
    pub color: [f32; 4],
}

impl Default for Gradient {
    fn default() -> Self {
        Gradient::None
    }
}

// ────────────────────────────────────────────────────────────────────
// Vector shapes (line, rectangle, ellipse)
// ────────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShapeKind {
    Line,
    Rect,
    Ellipse,
    Polygon,
    Bezier,
}

impl ShapeKind {
    pub fn label(self) -> &'static str {
        match self {
            ShapeKind::Line => "LINE",
            ShapeKind::Rect => "RECT",
            ShapeKind::Ellipse => "ELLIPSE",
            ShapeKind::Polygon => "POLYGON",
            ShapeKind::Bezier => "BEZIER",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ShapeItem {
    pub id: String,
    pub kind: ShapeKind,
    pub x1: f32,
    pub y1: f32,
    pub x2: f32,
    pub y2: f32,
    pub color: [f32; 4],
    pub width: f32,
    pub filled: bool,
    pub fill_color: [f32; 4],
    pub visible: bool,
    pub locked: bool,
    /// Polygon vertices in page units (used when kind == Polygon).
    #[serde(default)]
    pub vertices: Vec<[f32; 2]>,
    /// Bezier control points p1 and p2 (used when kind == Bezier).
    #[serde(default)]
    pub bezier_p1: [f32; 2],
    #[serde(default)]
    pub bezier_p2: [f32; 2],
}

impl ShapeItem {
    pub fn new(
        id: impl Into<String>,
        kind: ShapeKind,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        color: [f32; 4],
        width: f32,
    ) -> Self {
        Self {
            id: id.into(),
            kind,
            x1,
            y1,
            x2,
            y2,
            color,
            width,
            filled: false,
            fill_color: [1.0, 1.0, 1.0, 1.0],
            visible: true,
            locked: false,
            vertices: Vec::new(),
            bezier_p1: [0.0, 0.0],
            bezier_p2: [0.0, 0.0],
        }
    }

    pub fn bounds(&self) -> (f32, f32, f32, f32) {
        let x = self.x1.min(self.x2);
        let y = self.y1.min(self.y2);
        let w = (self.x2 - self.x1).abs();
        let h = (self.y2 - self.y1).abs();
        (x, y, w.max(1.0), h.max(1.0))
    }
}

// ────────────────────────────────────────────────────────────────────
// Free-standing text
// ────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TextItem {
    pub id: String,
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub size: f32,
    pub color: [f32; 4],
    pub rotation: f32,
    pub visible: bool,
    pub locked: bool,
}

impl TextItem {
    pub fn new(id: impl Into<String>, text: impl Into<String>, x: f32, y: f32, size: f32) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            x,
            y,
            size,
            color: INK,
            rotation: 0.0,
            visible: true,
            locked: false,
        }
    }
}

// ────────────────────────────────────────────────────────────────────
// Panel
// ────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Panel {
    pub id: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub border: f32,
    pub border_color: [f32; 4],
    pub fill_color: [f32; 4],
    pub gradient: Gradient,
    pub transform: Transform,
    pub visible: bool,
    pub locked: bool,
}

impl Panel {
    pub fn new(id: impl Into<String>, x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            id: id.into(),
            x,
            y,
            width,
            height,
            border: 2.0,
            border_color: INK,
            fill_color: PAPER,
            gradient: Gradient::None,
            transform: Transform::new(0.0, 0.0),
            visible: true,
            locked: false,
        }
    }

    pub fn rect(&self) -> (f32, f32, f32, f32) {
        (self.x, self.y, self.width.max(1.0), self.height.max(1.0))
    }
}

// ────────────────────────────────────────────────────────────────────
// Bubble
// ────────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum BubbleShape {
    Round,
    Shout,
    Whisper,
    Thought,
    Rect,
}

impl Default for BubbleShape {
    fn default() -> Self {
        BubbleShape::Round
    }
}

impl BubbleShape {
    pub fn label(self) -> &'static str {
        match self {
            BubbleShape::Round => "ROUND",
            BubbleShape::Shout => "SHOUT",
            BubbleShape::Whisper => "WHISPER",
            BubbleShape::Thought => "THOUGHT",
            BubbleShape::Rect => "CAPTION",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Bubble {
    pub id: String,
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub shape: BubbleShape,
    pub tail_x: f32,
    pub tail_y: f32,
    pub border_color: [f32; 4],
    pub fill_color: [f32; 4],
    pub text_color: [f32; 4],
    /// Lettering size in page units.
    #[serde(default = "default_bubble_text")]
    pub text_size: f32,
    pub gradient: Gradient,
    pub transform: Transform,
    pub visible: bool,
    pub locked: bool,
}

impl Bubble {
    pub fn new(id: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            x: 40.0,
            y: 40.0,
            width: 220.0,
            height: 96.0,
            shape: BubbleShape::Round,
            tail_x: 64.0,
            tail_y: 150.0,
            border_color: INK,
            fill_color: PAPER,
            text_color: INK,
            text_size: default_bubble_text(),
            gradient: Gradient::None,
            transform: Transform::new(0.0, 0.0),
            visible: true,
            locked: false,
        }
    }

    pub fn rect(&self) -> (f32, f32, f32, f32) {
        (self.x, self.y, self.width.max(1.0), self.height.max(1.0))
    }
}

fn default_bubble_text() -> f32 {
    24.0
}

// ────────────────────────────────────────────────────────────────────
// SoundEffect
// ────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SoundEffect {
    #[serde(default)]
    pub id: String,
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub scale: f32,
    pub rotation: f32,
    pub style: String,
    pub color: [f32; 4],
    pub visible: bool,
    pub locked: bool,
}

impl SoundEffect {
    pub fn new(text: impl Into<String>) -> Self {
        let text = text.into();
        let id = format!("sfx-{}", slug(&text));
        Self {
            id,
            text,
            x: 80.0,
            y: 120.0,
            scale: 2.0,
            rotation: -8.0,
            style: "spiky".to_string(),
            color: RED,
            visible: true,
            locked: false,
        }
    }

    pub fn with_id(id: impl Into<String>, text: impl Into<String>) -> Self {
        let mut sfx = Self::new(text);
        sfx.id = id.into();
        sfx
    }
}

fn slug(input: &str) -> String {
    let mut out = String::new();
    for ch in input.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').to_string()
}

// ────────────────────────────────────────────────────────────────────
// Perspective rulers (1/2/3-point) for brush snapping
// ────────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PerspectiveKind {
    OnePoint,
    TwoPoint,
    ThreePoint,
}

impl Default for PerspectiveKind {
    fn default() -> Self {
        PerspectiveKind::TwoPoint
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PerspectiveRuler {
    pub id: String,
    pub kind: PerspectiveKind,
    pub vanishing_points: Vec<(f32, f32)>,
    pub horizon_y: f32,
    pub color: [f32; 4],
    pub visible: bool,
    pub locked: bool,
}

impl PerspectiveRuler {
    pub fn new(id: impl Into<String>, kind: PerspectiveKind, points: Vec<(f32, f32)>, horizon_y: f32) -> Self {
        Self {
            id: id.into(),
            kind,
            vanishing_points: points,
            horizon_y,
            color: [0.86, 0.15, 0.15, 0.5],
            visible: true,
            locked: false,
        }
    }
}

// ────────────────────────────────────────────────────────────────────
// Screentone / halftone pattern
// ────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Screentone {
    pub id: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub lines_per_inch: f32,
    pub density: f32, // 0..1
    pub angle: f32,   // degrees
    pub color: [f32; 4],
    pub visible: bool,
    pub locked: bool,
}

impl Screentone {
    pub fn new(id: impl Into<String>, x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            id: id.into(),
            x,
            y,
            width: width.max(1.0),
            height: height.max(1.0),
            lines_per_inch: 60.0,
            density: 0.5,
            angle: 45.0,
            color: [0.07, 0.09, 0.12, 1.0],
            visible: true,
            locked: false,
        }
    }
}

// ────────────────────────────────────────────────────────────────────
// Manga effect lines (speed lines, impact lines)
// ────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EffectLines {
    pub id: String,
    pub cx: f32,
    pub cy: f32,
    pub radius: f32,
    pub count: usize,
    pub width: f32,
    pub color: [f32; 4],
    pub visible: bool,
    pub locked: bool,
}

impl EffectLines {
    pub fn new(id: impl Into<String>, cx: f32, cy: f32, radius: f32, count: usize) -> Self {
        Self {
            id: id.into(),
            cx,
            cy,
            radius: radius.max(10.0),
            count: count.max(1),
            width: 2.0,
            color: [0.86, 0.15, 0.15, 1.0],
            visible: true,
            locked: false,
        }
    }
}


#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BlendMode {
    Normal,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    ColorDodge,
    ColorBurn,
}

impl Default for BlendMode {
    fn default() -> Self {
        BlendMode::Normal
    }
}

impl BlendMode {
    pub fn label(self) -> &'static str {
        match self {
            BlendMode::Normal => "NORMAL",
            BlendMode::Multiply => "MULTIPLY",
            BlendMode::Screen => "SCREEN",
            BlendMode::Overlay => "OVERLAY",
            BlendMode::Darken => "DARKEN",
            BlendMode::Lighten => "LIGHTEN",
            BlendMode::ColorDodge => "COLOR_DODGE",
            BlendMode::ColorBurn => "COLOR_BURN",
        }
    }

    /// Composite `src` over `dst` with this blend mode, then apply `opacity` (0..1).
    pub fn blend(self, src: [f32; 4], dst: [f32; 4], opacity: f32) -> [f32; 4] {
        let o = opacity.clamp(0.0, 1.0);
        let blended = match self {
            BlendMode::Normal => src,
            BlendMode::Multiply => [
                src[0] * dst[0],
                src[1] * dst[1],
                src[2] * dst[2],
                src[3],
            ],
            BlendMode::Screen => [
                1.0 - (1.0 - src[0]) * (1.0 - dst[0]),
                1.0 - (1.0 - src[1]) * (1.0 - dst[1]),
                1.0 - (1.0 - src[2]) * (1.0 - dst[2]),
                src[3],
            ],
            BlendMode::Overlay => {
                let f = |s: f32, d: f32| {
                    if d < 0.5 {
                        2.0 * s * d
                    } else {
                        1.0 - 2.0 * (1.0 - s) * (1.0 - d)
                    }
                };
                [f(src[0], dst[0]), f(src[1], dst[1]), f(src[2], dst[2]), src[3]]
            }
            BlendMode::Darken => [
                src[0].min(dst[0]),
                src[1].min(dst[1]),
                src[2].min(dst[2]),
                src[3],
            ],
            BlendMode::Lighten => [
                src[0].max(dst[0]),
                src[1].max(dst[1]),
                src[2].max(dst[2]),
                src[3],
            ],
            BlendMode::ColorDodge => {
                let f = |s: f32, d: f32| {
                    if d >= 1.0 {
                        1.0
                    } else {
                        (s / (1.0 - d)).min(1.0).max(0.0)
                    }
                };
                [f(src[0], dst[0]), f(src[1], dst[1]), f(src[2], dst[2]), src[3]]
            }
            BlendMode::ColorBurn => {
                let f = |s: f32, d: f32| {
                    if d <= 0.0 {
                        0.0
                    } else {
                        (1.0 - ((1.0 - s) / d)).max(0.0).min(1.0)
                    }
                };
                [f(src[0], dst[0]), f(src[1], dst[1]), f(src[2], dst[2]), src[3]]
            }
        };
        // Porter-Duff src-over with opacity on the blended result
        let sa = blended[3] * o;
        let da = dst[3] * (1.0 - sa);
        let out_a = sa + da;
        if out_a <= 0.0 {
            return [0.0, 0.0, 0.0, 0.0];
        }
        [
            (blended[0] * sa + dst[0] * da) / out_a,
            (blended[1] * sa + dst[1] * da) / out_a,
            (blended[2] * sa + dst[2] * da) / out_a,
            out_a,
        ]
    }
}

// ────────────────────────────────────────────────────────────────────
// Layer
// ────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Layer {
    pub id: String,
    pub name: String,
    pub visible: bool,
    pub locked: bool,
    pub opacity: f32,
    pub blend_mode: BlendMode,
    #[serde(default)]
    pub strokes: Vec<Stroke>,
    #[serde(default)]
    pub shapes: Vec<ShapeItem>,
    #[serde(default)]
    pub texts: Vec<TextItem>,
    /// Optional backing bitmap for raster painting. Stored as RGBA8 bytes.
    #[serde(default)]
    pub raster: Option<RasterImage>,
    /// Incremented whenever the raster mutates, so the UI can re-upload the
    /// texture only when it actually changed.
    #[serde(default)]
    pub raster_version: u64,
    /// Optional reference image path for underlay/tracing layers.
    #[serde(default)]
    pub reference_path: Option<std::path::PathBuf>,
    /// Opacity multiplier applied when rendering the reference image.
    #[serde(default)]
    pub reference_opacity: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RasterImage {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl Layer {
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            visible: true,
            locked: false,
            opacity: 1.0,
            blend_mode: BlendMode::Normal,
            strokes: Vec::new(),
            shapes: Vec::new(),
            texts: Vec::new(),
            raster: None,
            raster_version: 0,
            reference_path: None,
            reference_opacity: 1.0,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.strokes.is_empty()
            && self.shapes.is_empty()
            && self.texts.is_empty()
            && self.raster.is_none()
    }

    pub fn item_count(&self) -> usize {
        self.strokes.len() + self.shapes.len() + self.texts.len()
    }
}

impl Default for Layer {
    fn default() -> Self {
        Self::new("layer-1", "Ink")
    }
}

// ────────────────────────────────────────────────────────────────────
// Page
// ────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Page {
    pub width: f32,
    pub height: f32,
    pub panels: Vec<Panel>,
    pub bubbles: Vec<Bubble>,
    pub sound_effects: Vec<SoundEffect>,
    pub layers: Vec<Layer>,
    pub active_layer: Option<String>,
    #[serde(default)]
    pub background: [f32; 4],
    #[serde(default)]
    pub image_instances: Vec<ImageInstance>,
    #[serde(default)]
    pub perspective_rulers: Vec<PerspectiveRuler>,
    #[serde(default)]
    pub screentones: Vec<Screentone>,
    #[serde(default)]
    pub effect_lines: Vec<EffectLines>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ImageInstance {
    pub id: String,
    pub asset_id: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub transform: Transform,
    pub visible: bool,
    pub locked: bool,
}

impl ImageInstance {
    pub fn new(id: impl Into<String>, asset_id: impl Into<String>, x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            id: id.into(),
            asset_id: asset_id.into(),
            x,
            y,
            width: width.max(1.0),
            height: height.max(1.0),
            transform: Transform::new(0.0, 0.0),
            visible: true,
            locked: false,
        }
    }

    pub fn rect(&self) -> (f32, f32, f32, f32) {
        (self.x, self.y, self.width.max(1.0), self.height.max(1.0))
    }
}

impl Default for Page {
    fn default() -> Self {
        Self::new(1080.0, 720.0)
    }
}

impl Page {
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            width,
            height,
            panels: Vec::new(),
            bubbles: Vec::new(),
            sound_effects: Vec::new(),
            layers: vec![Layer::new("layer-1", "Ink")],
            active_layer: Some("layer-1".to_string()),
            background: PAPER,
            image_instances: Vec::new(),
            perspective_rulers: Vec::new(),
            screentones: Vec::new(),
            effect_lines: Vec::new(),
        }
    }

    // ── lookups ──────────────────────────────────────────────────────

    pub fn find_panel_mut(&mut self, id: &str) -> Option<&mut Panel> {
        self.panels.iter_mut().find(|p| p.id == id)
    }

    pub fn find_bubble_mut(&mut self, id: &str) -> Option<&mut Bubble> {
        self.bubbles.iter_mut().find(|b| b.id == id)
    }

    pub fn find_sfx_mut(&mut self, id: &str) -> Option<&mut SoundEffect> {
        self.sound_effects.iter_mut().find(|s| s.id == id)
    }

    pub fn find_panel(&self, id: &str) -> Option<&Panel> {
        self.panels.iter().find(|p| p.id == id)
    }

    pub fn find_bubble(&self, id: &str) -> Option<&Bubble> {
        self.bubbles.iter().find(|b| b.id == id)
    }

    pub fn find_sfx(&self, id: &str) -> Option<&SoundEffect> {
        self.sound_effects.iter().find(|s| s.id == id)
    }

    pub fn find_image_instance_mut(&mut self, id: &str) -> Option<&mut ImageInstance> {
        self.image_instances.iter_mut().find(|i| i.id == id)
    }

    pub fn find_image_instance(&self, id: &str) -> Option<&ImageInstance> {
        self.image_instances.iter().find(|i| i.id == id)
    }

    pub fn find_perspective_ruler_mut(&mut self, id: &str) -> Option<&mut PerspectiveRuler> {
        self.perspective_rulers.iter_mut().find(|r| r.id == id)
    }

    pub fn find_screentone_mut(&mut self, id: &str) -> Option<&mut Screentone> {
        self.screentones.iter_mut().find(|s| s.id == id)
    }

    pub fn find_effect_lines_mut(&mut self, id: &str) -> Option<&mut EffectLines> {
        self.effect_lines.iter_mut().find(|e| e.id == id)
    }

    // ── active layer ────────────────────────────────────────────────

    pub fn active_layer_index(&self) -> usize {
        self.active_layer
            .as_ref()
            .and_then(|id| self.layers.iter().position(|l| &l.id == id))
            .unwrap_or(0)
    }

    pub fn active_layer_mut(&mut self) -> Option<&mut Layer> {
        let idx = self.active_layer_index();
        self.layers.get_mut(idx)
    }

    pub fn active_layer(&self) -> Option<&Layer> {
        self.layers.get(self.active_layer_index())
    }

    pub fn layout_panels(&mut self, rows: usize, cols: usize, margin: f32, gutter: f32) {
        self.panels.clear();
        let page_w = self.width.max(1.0);
        let page_h = self.height.max(1.0);
        let cell_w = ((page_w - margin * 2.0 - gutter * (cols as f32 - 1.0)) / cols as f32).max(20.0);
        let cell_h = ((page_h - margin * 2.0 - gutter * (rows as f32 - 1.0)) / rows as f32).max(20.0);
        let mut n = 0;
        for row in 0..rows {
            for col in 0..cols {
                n += 1;
                let x = margin + col as f32 * (cell_w + gutter);
                let y = margin + row as f32 * (cell_h + gutter);
                self.panels.push(Panel::new(format!("panel-{n}"), x, y, cell_w, cell_h));
            }
        }
    }

    pub fn push_stroke(&mut self, stroke: Stroke) {
        let idx = self.active_layer_index();
        if let Some(layer) = self.layers.get_mut(idx) {
            layer.strokes.push(stroke);
        }
    }

    pub fn push_shape(&mut self, shape: ShapeItem) {
        let idx = self.active_layer_index();
        if let Some(layer) = self.layers.get_mut(idx) {
            layer.shapes.push(shape);
        }
    }

    pub fn push_text(&mut self, text: TextItem) {
        let idx = self.active_layer_index();
        if let Some(layer) = self.layers.get_mut(idx) {
            layer.texts.push(text);
        }
    }

    pub fn next_id(&self, prefix: &str) -> String {
        let mut n = 1;
        loop {
            let candidate = format!("{prefix}-{n}");
            let taken = self.panels.iter().any(|p| p.id == candidate)
                || self.bubbles.iter().any(|b| b.id == candidate)
                || self.sound_effects.iter().any(|s| s.id == candidate)
                || self.layers.iter().any(|l| l.id == candidate)
                || self.layers.iter().any(|l| {
                    l.shapes.iter().any(|s| s.id == candidate)
                        || l.texts.iter().any(|t| t.id == candidate)
                });
            if !taken {
                return candidate;
            }
            n += 1;
        }
    }

    pub fn total_items(&self) -> usize {
        self.layers.iter().map(|l| l.item_count()).sum::<usize>()
            + self.panels.len()
            + self.bubbles.len()
            + self.sound_effects.len()
            + self.image_instances.len()
            + self.perspective_rulers.len()
            + self.screentones.len()
            + self.effect_lines.len()
    }

    // ── SVG export ──────────────────────────────────────────────────

    /// Render the full page to SVG. Layer content is emitted once per layer,
    /// while panels / bubbles / lettering are page-level and emitted once.
    pub fn to_svg(&self, width: f32, height: f32, background: &str) -> String {
        let mut svg = String::new();
        svg.push_str(&format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\">",
            w = width,
            h = height,
        ));
        svg.push_str(&format!(
            "<rect width=\"100%\" height=\"100%\" fill=\"{bg}\"/>",
            bg = background,
        ));

        // ── Drawn layer content ──
        svg.push_str("<g id=\"layers\">");
        for layer in &self.layers {
            if !layer.visible {
                continue;
            }
            svg.push_str(&format!(
                "<g id=\"{}\" opacity=\"{:.2}\">",
                escape_xml(&layer.id),
                layer.opacity.clamp(0.0, 1.0)
            ));

            for stroke in &layer.strokes {
                let points = stroke.smoothed();
                if points.len() < 2 {
                    continue;
                }
                let mut path = String::new();
                for (i, p) in points.iter().enumerate() {
                    if i == 0 {
                        path.push_str(&format!("M {:.2} {:.2}", p.x, p.y));
                    } else {
                        path.push_str(&format!(" L {:.2} {:.2}", p.x, p.y));
                    }
                }
                let color = rgba_css(stroke.color);
                let cap = if stroke.erase { "butt" } else { "round" };
                svg.push_str(&format!(
                    "<path d=\"{path}\" fill=\"none\" stroke=\"{color}\" stroke-width=\"{:.2}\" stroke-linecap=\"{cap}\" stroke-linejoin=\"round\"/>",
                    stroke.width.max(0.25),
                ));
            }

            for shape in &layer.shapes {
                if !shape.visible {
                    continue;
                }
                let (x, y, w, h) = shape.bounds();
                let stroke = rgba_css(shape.color);
                let fill = if shape.filled {
                    rgba_css(shape.fill_color)
                } else {
                    "none".to_string()
                };
                match shape.kind {
                    ShapeKind::Line => {
                        svg.push_str(&format!(
                            "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"{stroke}\" stroke-width=\"{:.2}\" stroke-linecap=\"round\"/>",
                            shape.x1, shape.y1, shape.x2, shape.y2, shape.width.max(0.25),
                        ));
                    }
                    ShapeKind::Rect => {
                        svg.push_str(&format!(
                            "<rect x=\"{x:.2}\" y=\"{y:.2}\" width=\"{w:.2}\" height=\"{h:.2}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"{:.2}\"/>",
                            shape.width.max(0.25),
                        ));
                    }
                    ShapeKind::Ellipse => {
                        svg.push_str(&format!(
                            "<ellipse cx=\"{cx:.2}\" cy=\"{cy:.2}\" rx=\"{rx:.2}\" ry=\"{ry:.2}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"{sw:.2}\"/>",
                            cx = x + w * 0.5,
                            cy = y + h * 0.5,
                            rx = w * 0.5,
                            ry = h * 0.5,
                            sw = shape.width.max(0.25),
                        ));
                    }
                    ShapeKind::Polygon => {
                        if shape.vertices.len() >= 2 {
                            let points: String = shape.vertices.iter()
                                .map(|v| format!("{:.2},{:.2}", v[0], v[1]))
                                .collect::<Vec<_>>()
                                .join(" ");
                            svg.push_str(&format!(
                                "<polygon points=\"{points}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"{:.2}\"/>",
                                shape.width.max(0.25),
                            ));
                        }
                    }
                    ShapeKind::Bezier => {
                        // Sample cubic Bezier at 32 points and render as polyline for SVG.
                        let n_samples = 32;
                        let mut pts: Vec<String> = Vec::new();
                        for i in 0..=n_samples {
                            let t = i as f32 / n_samples as f32;
                            let u = 1.0 - t;
                            let u2 = u * u;
                            let u3 = u2 * u;
                            let t2 = t * t;
                            let t3 = t2 * t;
                            let px = u3 * shape.x1 + 3.0 * u2 * t * shape.bezier_p1[0] + 3.0 * u * t2 * shape.bezier_p2[0] + t3 * shape.x2;
                            let py = u3 * shape.y1 + 3.0 * u2 * t * shape.bezier_p1[1] + 3.0 * u * t2 * shape.bezier_p2[1] + t3 * shape.y2;
                            pts.push(format!("{:.2},{:.2}", px, py));
                        }
                        svg.push_str(&format!(
                            "<polyline points=\"{points}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"{sw:.2}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>",
                            points = pts.join(" "),
                            sw = shape.width.max(0.25),
                        ));
                    }
                }
            }

            for text in &layer.texts {
                if !text.visible {
                    continue;
                }
                svg.push_str(&format!(
                    "<text x=\"{x:.2}\" y=\"{y:.2}\" fill=\"{fill}\" font-family=\"monospace\" font-size=\"{size:.1}\" font-weight=\"bold\" transform=\"rotate({r:.1} {x:.2} {y:.2})\">{body}</text>",
                    x = text.x,
                    y = text.y,
                    fill = rgba_css(text.color),
                    size = text.size.max(1.0),
                    r = text.rotation,
                    body = escape_xml(&text.text),
                ));
            }

            svg.push_str("</g>");
        }
        svg.push_str("</g>");

        // ── Panels ──
        svg.push_str("<g id=\"panels\">");
        for panel in &self.panels {
            if !panel.visible {
                continue;
            }
            let (x, y, w, h) = panel.rect();
            let cx = x + w * 0.5;
            let cy = y + h * 0.5;
            svg.push_str(&format!(
                "<rect x=\"{x:.2}\" y=\"{y:.2}\" width=\"{w:.2}\" height=\"{h:.2}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"{b:.2}\" transform=\"rotate({r:.1} {cx:.2} {cy:.2})\"/>",
                fill = rgba_css(panel.fill_color),
                stroke = rgba_css(panel.border_color),
                b = panel.border.max(0.0),
                r = panel.transform.rotation,
            ));
        }
        svg.push_str("</g>");

        // ── Bubbles & lettering ──
        svg.push_str("<g id=\"lettering\">");
        for bubble in &self.bubbles {
            if !bubble.visible {
                continue;
            }
            let rx = bubble.width * 0.5;
            let ry = bubble.height * 0.5;
            let cx = bubble.x + rx;
            let cy = bubble.y + ry;
            let fill = rgba_css(bubble.fill_color);
            let stroke = rgba_css(bubble.border_color);
            let text_fill = rgba_css(bubble.text_color);

            match bubble.shape {
                BubbleShape::Shout => {
                    let mut points = Vec::with_capacity(24);
                    for i in 0..24 {
                        let angle = i as f32 * std::f32::consts::TAU / 24.0;
                        let radius = if i % 2 == 0 { 1.0 } else { 1.14 };
                        points.push(format!(
                            "{:.2},{:.2}",
                            cx + rx * radius * angle.cos(),
                            cy + ry * radius * angle.sin()
                        ));
                    }
                    svg.push_str(&format!(
                        "<polygon points=\"{points}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"2.5\"/>",
                        points = points.join(" "),
                    ));
                }
                BubbleShape::Whisper => {
                    svg.push_str(&format!(
                        "<ellipse cx=\"{cx:.2}\" cy=\"{cy:.2}\" rx=\"{rx:.2}\" ry=\"{ry:.2}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"1.25\" stroke-dasharray=\"6 4\"/>",
                    ));
                }
                BubbleShape::Thought => {
                    svg.push_str(&format!(
                        "<ellipse cx=\"{cx:.2}\" cy=\"{cy:.2}\" rx=\"{rx:.2}\" ry=\"{ry:.2}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"1.5\"/>",
                    ));
                    for i in 0..3 {
                        let t = i as f32;
                        svg.push_str(&format!(
                            "<circle cx=\"{x:.2}\" cy=\"{y:.2}\" r=\"{r:.2}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"1.2\"/>",
                            x = bubble.x + rx * 0.35 + t * 14.0,
                            y = bubble.y + bubble.height + 8.0 + t * 10.0,
                            r = 6.0 - t * 1.2,
                        ));
                    }
                }
                BubbleShape::Rect => {
                    svg.push_str(&format!(
                        "<rect x=\"{x:.2}\" y=\"{y:.2}\" width=\"{w:.2}\" height=\"{h:.2}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"1.5\"/>",
                        x = bubble.x,
                        y = bubble.y,
                        w = bubble.width,
                        h = bubble.height,
                    ));
                }
                BubbleShape::Round => {
                    svg.push_str(&format!(
                        "<ellipse cx=\"{cx:.2}\" cy=\"{cy:.2}\" rx=\"{rx:.2}\" ry=\"{ry:.2}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"2\"/>",
                    ));
                }
            }

            if !matches!(bubble.shape, BubbleShape::Thought | BubbleShape::Rect) {
                svg.push_str(&format!(
                    "<line x1=\"{x1:.2}\" y1=\"{y1:.2}\" x2=\"{x2:.2}\" y2=\"{y2:.2}\" stroke=\"{stroke}\" stroke-width=\"2\" stroke-linecap=\"round\"/>",
                    x1 = cx,
                    y1 = cy + ry,
                    x2 = bubble.tail_x,
                    y2 = bubble.tail_y,
                ));
            }

            let chars = ((bubble.width / 9.5).max(8.0)) as usize;
            let lines = wrap_text(&bubble.text, chars);
            let line_height = 18.0;
            let start_y = cy - (lines.len().saturating_sub(1) as f32 * line_height) * 0.5;
            for (i, line) in lines.iter().enumerate() {
                svg.push_str(&format!(
                    "<text x=\"{cx:.2}\" y=\"{y:.2}\" fill=\"{text_fill}\" font-family=\"monospace\" font-size=\"14\" text-anchor=\"middle\">{line}</text>",
                    y = start_y + i as f32 * line_height + 5.0,
                    line = escape_xml(line),
                ));
            }
        }

        // ── Sound effects ──
        for sfx in &self.sound_effects {
            if !sfx.visible {
                continue;
            }
            let size = 28.0 * sfx.scale.max(0.25);
            svg.push_str(&format!(
                "<text x=\"{x:.2}\" y=\"{y:.2}\" fill=\"{fill}\" font-family=\"monospace\" font-size=\"{size:.1}\" font-weight=\"bold\" transform=\"rotate({r:.1} {x:.2} {y:.2})\" paint-order=\"stroke\" stroke=\"#ffffff\" stroke-width=\"3\">{body}</text>",
                x = sfx.x,
                y = sfx.y,
                fill = rgba_css(sfx.color),
                size = size,
                r = sfx.rotation,
                body = escape_xml(&sfx.text),
            ));
        }
        svg.push_str("</g>");

        // Panels are backgrounds, so move them ahead of the artwork for export.
        // The lettering group must stay on top.
        if let (Some(layers_at), Some(panels_at), Some(lettering_at)) = (
            svg.find("<g id=\"layers\">"),
            svg.find("<g id=\"panels\">"),
            svg.find("<g id=\"lettering\">"),
        ) {
            if layers_at < panels_at && panels_at < lettering_at {
                let end = svg.rfind("</svg>").unwrap_or(svg.len());
                return format!(
                    "{}{}{}{}</svg>",
                    &svg[..layers_at],
                    &svg[panels_at..lettering_at],
                    &svg[layers_at..panels_at],
                    &svg[lettering_at..end],
                );
            }
        }

        svg.push_str("</svg>");
        svg
    }
}

// ────────────────────────────────────────────────────────────────────
// Helpers
// ────────────────────────────────────────────────────────────────────

pub fn rgba_css(color: [f32; 4]) -> String {
    let r = (color[0].clamp(0.0, 1.0) * 255.0) as u8;
    let g = (color[1].clamp(0.0, 1.0) * 255.0) as u8;
    let b = (color[2].clamp(0.0, 1.0) * 255.0) as u8;
    let a = color[3].clamp(0.0, 1.0);
    format!("rgba({r},{g},{b},{a:.3})")
}

fn escape_xml(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn wrap_text(input: &str, max_chars: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for raw in input.split('\n') {
        let mut current = String::new();
        for word in raw.split_whitespace() {
            if current.is_empty() {
                current.push_str(word);
            } else if current.len() + 1 + word.len() <= max_chars {
                current.push(' ');
                current.push_str(word);
            } else {
                lines.push(current);
                current = word.to_string();
            }
        }
        lines.push(current);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_svg_contains_panels_and_bubbles() {
        let mut page = Page::new(1080.0, 720.0);
        page.panels
            .push(Panel::new("panel-1", 24.0, 24.0, 500.0, 320.0));

        let mut bubble = Bubble::new("bubble-1", "HELLO, SYBIL");
        bubble.text = "HELLO, SYBIL".to_string();
        page.bubbles.push(bubble);
        page.sound_effects.push(SoundEffect::new("BANG"));

        let svg = page.to_svg(1080.0, 720.0, "#ffffff");

        assert!(svg.starts_with("<svg"));
        assert!(svg.contains("<rect"));
        assert!(svg.contains("<ellipse"));
        assert!(svg.contains("HELLO, SYBIL"));
        assert!(svg.contains("BANG"));
        assert!(svg.ends_with("</svg>"));
    }

    #[test]
    fn layer_content_is_exported_once() {
        let mut page = Page::new(100.0, 100.0);
        page.push_stroke(crate::stroke::Stroke::new([0.0, 0.0, 0.0, 1.0], 2.0, crate::stroke::BrushType::Ink));
        let svg = page.to_svg(100.0, 100.0, "#ffffff");
        assert_eq!(svg.matches("id=\"layers\"").count(), 1);
    }
}

