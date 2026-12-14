//! The authoring document: a page, its asset library, and undo/redo history.
//!
//! The engine owns this so the egui shell, the MCP command layer, and future
//! headless tools all mutate the same thing through the same API.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use image::{GenericImageView, ImageReader};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::asset::{Asset, AssetLibrary};
use crate::comic::{
    Bubble, BubbleShape, ImageInstance, Layer, Page, Panel, ShapeItem, ShapeKind, SoundEffect,
    TextItem, INK, MUTED_INK, PAPER, RED,
};
use crate::stroke::{BrushType, Point, Stroke};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Document {
    pub name: String,
    pub page: Page,
    pub library: AssetLibrary,
    #[serde(default)]
    pub characters: Vec<crate::character::CharacterModel>,
    #[serde(default)]
    pub anchors: HashMap<String, [f32; 2]>,
    #[serde(default)]
    pub snapshots: HashMap<String, Value>,
    #[serde(skip)]
    undo_stack: Vec<DocumentState>,
    #[serde(skip)]
    redo_stack: Vec<DocumentState>,
    // ── live agent drawing ─────────────────────────────────────────
    #[serde(skip)]
    pub agent_session: Option<String>,
    #[serde(skip)]
    pub agent_strokes: Vec<AgentStroke>,
    #[serde(skip)]
    pub agent_phase: f32,
}

/// A stroke being drawn live by an MCP agent.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AgentStroke {
    pub points: Vec<crate::stroke::Point>,
    pub color: [f32; 4],
    pub width: f32,
    pub session: String,
    pub t: f32, // 0..1 completion along the stroke
}

#[derive(Clone, Debug)]
struct DocumentState {
    page: Page,
    characters: Vec<crate::character::CharacterModel>,
}

impl Default for Document {
    fn default() -> Self {
        Self::new("UNTITLED")
    }
}

impl Document {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            page: Page::new(1080.0, 720.0),
            library: AssetLibrary::default(),
            characters: Vec::new(),
            anchors: HashMap::new(),
            snapshots: HashMap::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            agent_session: None,
            agent_strokes: Vec::new(),
            agent_phase: 0.0,
        }
    }

    pub fn with_library(name: impl Into<String>, library: AssetLibrary) -> Self {
        let mut doc = Self::new(name);
        doc.library = library;
        doc
    }

    // ── anchors ─────────────────────────────────────────────────────

    pub fn anchor_table(&self) -> &HashMap<String, [f32; 2]> {
        &self.anchors
    }

    pub fn set_anchor(&mut self, name: &str, pos: [f32; 2]) {
        self.anchors.insert(name.to_string(), pos);
    }

    pub fn remove_anchor(&mut self, name: &str) {
        self.anchors.remove(name);
    }

    // ── history ─────────────────────────────────────────────────────

    /// Snapshot the editable document state before a logical edit. Call once per edit,
    /// not once per pointer sample.
    pub fn begin_undo(&mut self) {
        self.undo_stack.push(DocumentState {
            page: self.page.clone(),
            characters: self.characters.clone(),
        });
        if self.undo_stack.len() > 200 {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
    }

    pub fn undo(&mut self) -> bool {
        if let Some(prev) = self.undo_stack.pop() {
            self.redo_stack.push(DocumentState {
                page: self.page.clone(),
                characters: self.characters.clone(),
            });
            self.page = prev.page;
            self.characters = prev.characters;
            true
        } else {
            false
        }
    }

    pub fn redo(&mut self) -> bool {
        if let Some(next) = self.redo_stack.pop() {
            self.undo_stack.push(DocumentState {
                page: self.page.clone(),
                characters: self.characters.clone(),
            });
            self.page = next.page;
            self.characters = next.characters;
            true
        } else {
            false
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    // ── layers ──────────────────────────────────────────────────────

    pub fn add_layer(&mut self, name: Option<String>) -> String {
        self.begin_undo();
        let id = self.page.next_id("layer");
        let n = self.page.layers.len() + 1;
        let label = name.unwrap_or_else(|| format!("Layer {n}"));
        self.page.layers.push(Layer::new(&id, label));
        self.page.active_layer = Some(id.clone());
        id
    }

    pub fn delete_layer(&mut self, id: &str) -> bool {
        if self.page.layers.len() <= 1 {
            return false;
        }
        if !self.page.layers.iter().any(|l| l.id == id) {
            return false;
        }
        self.begin_undo();
        self.page.layers.retain(|l| l.id != id);
        if self.page.active_layer.as_deref() == Some(id) {
            self.page.active_layer = self.page.layers.first().map(|l| l.id.clone());
        }
        true
    }

    pub fn duplicate_layer(&mut self, id: &str) -> Option<String> {
        let source = self.page.layers.iter().find(|l| l.id == id)?.clone();
        self.begin_undo();
        let new_id = self.page.next_id("layer");
        let mut copy = source;
        copy.id = new_id.clone();
        copy.name = format!("{} copy", copy.name);
        self.page.layers.push(copy);
        self.page.active_layer = Some(new_id.clone());
        Some(new_id)
    }

    pub fn move_layer(&mut self, id: &str, delta: i32) -> bool {
        let Some(idx) = self.page.layers.iter().position(|l| l.id == id) else {
            return false;
        };
        let target = idx as i32 + delta;
        if target < 0 || target as usize >= self.page.layers.len() {
            return false;
        }
        self.begin_undo();
        let layer = self.page.layers.remove(idx);
        self.page.layers.insert(target as usize, layer);
        true
    }

    pub fn set_active_layer(&mut self, id: &str) -> bool {
        if self.page.layers.iter().any(|l| l.id == id) {
            self.page.active_layer = Some(id.to_string());
            true
        } else {
            false
        }
    }

    pub fn clear_layer(&mut self, id: &str) -> bool {
        if !self.page.layers.iter().any(|l| l.id == id) {
            return false;
        }
        self.begin_undo();
        if let Some(layer) = self.page.layers.iter_mut().find(|l| l.id == id) {
            layer.strokes.clear();
            layer.shapes.clear();
            layer.texts.clear();
            if layer.raster.is_some() {
                layer.raster = None;
                layer.raster_version = layer.raster_version.wrapping_add(1);
            }
        }
        true
    }

    // ── drawing ─────────────────────────────────────────────────────

    pub fn add_stroke(&mut self, stroke: Stroke) {
        self.begin_undo();
        self.page.push_stroke(stroke);
    }

    pub fn add_shape(&mut self, shape: ShapeItem) {
        self.begin_undo();
        self.page.push_shape(shape);
    }

    pub fn add_text(&mut self, text: TextItem) {
        self.begin_undo();
        self.page.push_text(text);
    }

    // ── raster painting ─────────────────────────────────────────────

    /// Ensure the layer has a backing bitmap sized to the page. Creates a
    /// transparent bitmap if none exists; never resizes an existing one.
    pub fn ensure_raster(&mut self, layer_id: &str) -> bool {
        let Some(layer) = self.page.layers.iter_mut().find(|l| l.id == layer_id) else {
            return false;
        };
        if layer.raster.is_some() {
            return true;
        }
        let w = self.page.width.max(1.0) as u32;
        let h = self.page.height.max(1.0) as u32;
        layer.raster = Some(crate::comic::RasterImage {
            width: w,
            height: h,
            pixels: vec![0; (w * h * 4) as usize],
        });
        true
    }

    /// Rasterize a stroke directly into a layer's backing bitmap.
    /// Creates the bitmap if missing (page-sized). Not undoable per-sample;
    /// call begin_undo once per gesture before painting.
    pub fn paint_stroke(
        &mut self,
        layer_id: &str,
        points: &[Point],
        color: [f32; 4],
        width: f32,
    ) -> bool {
        let (blend_mode, opacity) = match self.page.layers.iter().find(|l| l.id == layer_id) {
            Some(layer) => (layer.blend_mode, layer.opacity),
            None => return false,
        };
        let needs_raster = self
            .page
            .layers
            .iter()
            .any(|l| l.id == layer_id && l.raster.is_none());
        if needs_raster {
            if !self.ensure_raster(layer_id) {
                return false;
            }
        }
        let (w, h) = match self.layer_raster_size(layer_id) {
            Some(s) => s,
            None => return false,
        };
        // Get the layer mutably once: bump the raster version and take the
        // backing bitmap out so we can mutate it freely.
        let mut raster = None;
        if let Some(layer) = self.page.layers.iter_mut().find(|l| l.id == layer_id) {
            layer.raster_version = layer.raster_version.wrapping_add(1);
            raster = layer.raster.take();
        }
        let mut raster = match raster {
            Some(r) => r,
            None => return false,
        };
        let mut img = image::ImageBuffer::from_vec(w, h, std::mem::take(&mut raster.pixels))
            .expect("raster dimensions match pixel count");
        let stroke = crate::stroke::Stroke::from_points(
            points.to_vec(),
            color,
            width,
            crate::stroke::BrushType::Ink,
        );
        crate::raster::rasterize_stroke(&mut img, &stroke, blend_mode, opacity);
        raster.pixels = img.into_raw();
        if let Some(layer) = self.page.layers.iter_mut().find(|l| l.id == layer_id) {
            layer.raster = Some(raster);
        }
        true
    }

    pub fn set_layer_blend_mode(&mut self, id: &str, mode: crate::comic::BlendMode) -> bool {
        if let Some(layer) = self.page.layers.iter_mut().find(|l| l.id == id) {
            layer.blend_mode = mode;
            true
        } else {
            false
        }
    }

    pub fn layer_raster_size(&self, layer_id: &str) -> Option<(u32, u32)> {
        self.page
            .layers
            .iter()
            .find(|l| l.id == layer_id)
            .and_then(|l| l.raster.as_ref().map(|r| (r.width, r.height)))
    }

    // ── page elements ───────────────────────────────────────────────

    pub fn add_panel(&mut self, x: f32, y: f32, w: f32, h: f32) -> String {
        self.begin_undo();
        let id = self.page.next_id("panel");
        self.page.panels.push(Panel::new(&id, x, y, w, h));
        id
    }

    pub fn add_bubble(&mut self, x: f32, y: f32, w: f32, h: f32, text: &str, shape: BubbleShape) -> String {
        self.begin_undo();
        let id = self.page.next_id("bubble");
        let mut bubble = Bubble::new(&id, text);
        bubble.x = x;
        bubble.y = y;
        bubble.width = w;
        bubble.height = h;
        bubble.shape = shape;
        bubble.tail_x = x + w * 0.4;
        bubble.tail_y = y + h + 34.0;
        self.page.bubbles.push(bubble);
        id
    }

    pub fn add_sfx(&mut self, x: f32, y: f32, text: &str) -> String {
        self.begin_undo();
        let id = self.page.next_id("sfx");
        let mut sfx = SoundEffect::with_id(&id, text);
        sfx.x = x;
        sfx.y = y;
        self.page.sound_effects.push(sfx);
        id
    }

    pub fn add_image_instance(&mut self, asset_id: &str, x: f32, y: f32, width: f32, height: f32) -> String {
        self.begin_undo();
        let id = self.page.next_id("image");
        self.page.image_instances.push(ImageInstance::new(&id, asset_id, x, y, width, height));
        id
    }

    pub fn remove_image_instance(&mut self, id: &str) -> bool {
        if !self.page.image_instances.iter().any(|i| i.id == id) {
            return false;
        }
        self.begin_undo();
        self.page.image_instances.retain(|i| i.id != id);
        true
    }

    /// Import an image file into the asset library and place an instance on the page.
    pub fn import_image(&mut self, path: &str, x: f32, y: f32, width: f32, height: f32) -> Result<String> {
        let img = ImageReader::open(path)
            .with_context(|| format!("opening image {}", path))?
            .decode()
            .with_context(|| format!("decoding image {}", path))?;
        let (iw, ih) = img.dimensions();
        let aspect = iw as f32 / ih as f32;
        let (w, h) = if width > 0.0 {
            (width.max(1.0), (width.max(1.0) / aspect).max(1.0))
        } else if height > 0.0 {
            ((height.max(1.0) * aspect).max(1.0), height.max(1.0))
        } else {
            (200.0, 200.0 / aspect.max(0.01))
        };
        let asset_id = self.page.next_id("img-asset");
        self.library.images.push(Asset {
            id: asset_id.clone(),
            name: path.to_string(),
            tags: vec![],
            data: serde_json::json!({ "path": path, "w": iw, "h": ih }),
        });
        let instance_id = self.add_image_instance(&asset_id, x, y, w, h);
        Ok(instance_id)
    }

    // ── io ──────────────────────────────────────────────────────────

    pub fn save(&self, path: impl AsRef<Path>) -> Result<()> {
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("creating {}", parent.display()))?;
        }
        let text = serde_json::to_string_pretty(self)?;
        fs::write(path, text).with_context(|| format!("writing {}", path.display()))?;
        Ok(())
    }

    pub fn load(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let text =
            fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        let mut doc: Self =
            serde_json::from_str(&text).with_context(|| format!("parsing {}", path.display()))?;
        if doc.page.layers.is_empty() {
            doc.page.layers.push(Layer::new("layer-1", "Ink"));
        }
        let active_ok = doc
            .page
            .active_layer
            .as_ref()
            .map(|id| doc.page.layers.iter().any(|l| &l.id == id))
            .unwrap_or(false);
        if !active_ok {
            doc.page.active_layer = doc.page.layers.first().map(|l| l.id.clone());
        }
        Ok(doc)
    }

    pub fn export_svg(&self, path: impl AsRef<Path>) -> Result<()> {
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("creating {}", parent.display()))?;
        }
        let svg = self
            .page
            .to_svg(self.page.width, self.page.height, "#ffffff");
        fs::write(path, svg).with_context(|| format!("writing {}", path.display()))?;
        Ok(())
    }
}

/// Backwards-compatible alias. Older code referred to the document as a project.
pub type Project = Document;

// ────────────────────────────────────────────────────────────────────
// Demo content
// ────────────────────────────────────────────────────────────────────

/// A fully-composed sample page so a brand-new launch is not a blank screen.
fn demo_stroke(
    strokes: &mut Vec<Stroke>,
    points: &[(f32, f32)],
    color: [f32; 4],
    width: f32,
    brush: BrushType,
) {
    strokes.push(Stroke::from_points(
        points.iter().map(|&(x, y)| Point::new(x, y)).collect(),
        color,
        width,
        brush,
    ));
}

fn demo_rect(
    shapes: &mut Vec<ShapeItem>,
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    fill: [f32; 4],
    border: [f32; 4],
    width: f32,
) {
    let id = format!("shape-{}", shapes.len() + 1);
    let mut shape = ShapeItem::new(id, ShapeKind::Rect, x1, y1, x2, y2, border, width);
    shape.filled = true;
    shape.fill_color = fill;
    shapes.push(shape);
}

fn demo_ellipse(
    shapes: &mut Vec<ShapeItem>,
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    fill: [f32; 4],
    border: [f32; 4],
    width: f32,
) {
    let id = format!("shape-{}", shapes.len() + 1);
    let mut shape = ShapeItem::new(id, ShapeKind::Ellipse, x1, y1, x2, y2, border, width);
    shape.filled = true;
    shape.fill_color = fill;
    shapes.push(shape);
}

pub fn demo_document() -> Document {
    let mut doc = Document::new("DEMO // SECTOR 4");

    let mut page = Page::new(1080.0, 720.0);

    // Classic four-panel grid.
    page.panels.push(Panel::new("panel-1", 32.0, 32.0, 496.0, 300.0));
    page.panels.push(Panel::new("panel-2", 552.0, 32.0, 496.0, 300.0));
    page.panels.push(Panel::new("panel-3", 32.0, 356.0, 496.0, 332.0));
    page.panels.push(Panel::new("panel-4", 552.0, 356.0, 496.0, 332.0));

    page.layers = vec![Layer::new("layer-1", "INK")];
    page.active_layer = Some("layer-1".to_string());

    let mut strokes: Vec<Stroke> = Vec::new();
    let mut shapes: Vec<ShapeItem> = Vec::new();

    // ── Panel 1: establishing skyline ───────────────────────────────
    demo_ellipse(&mut shapes, 428.0, 58.0, 492.0, 122.0, RED, RED, 1.0);

    let buildings = [
        (44.0, 200.0, 120.0, 318.0),
        (124.0, 150.0, 205.0, 318.0),
        (209.0, 235.0, 275.0, 318.0),
        (279.0, 120.0, 360.0, 318.0),
        (364.0, 185.0, 440.0, 318.0),
        (444.0, 165.0, 516.0, 318.0),
    ];
    for &(x1, y1, x2, y2) in &buildings {
        demo_rect(&mut shapes, x1, y1, x2, y2, INK, INK, 1.0);
        let mut wx = x1 + 10.0;
        while wx + 8.0 < x2 - 8.0 {
            let mut wy = y1 + 14.0;
            while wy + 12.0 < y2 - 8.0 {
                let lit = ((wx as i32 + wy as i32) % 3) != 0;
                let light = if lit {
                    [1.0, 0.72, 0.30, 1.0]
                } else {
                    [0.86, 0.15, 0.15, 1.0]
                };
                demo_rect(&mut shapes, wx, wy, wx + 8.0, wy + 12.0, light, light, 0.5);
                wy += 22.0;
            }
            wx += 20.0;
        }
    }

    // Antennas and rooftop details.
    demo_stroke(&mut strokes, &[(168.0, 150.0), (168.0, 112.0)], INK, 2.0, BrushType::Ink);
    demo_stroke(&mut strokes, &[(160.0, 124.0), (176.0, 124.0)], INK, 1.5, BrushType::Ink);
    demo_stroke(&mut strokes, &[(322.0, 120.0), (322.0, 88.0)], INK, 2.0, BrushType::Ink);
    demo_stroke(&mut strokes, &[(312.0, 100.0), (332.0, 100.0)], INK, 1.5, BrushType::Ink);
    demo_stroke(&mut strokes, &[(40.0, 318.0), (520.0, 318.0)], INK, 2.5, BrushType::Ink);

    // Rain.
    for i in 0..14 {
        let x = 48.0 + i as f32 * 34.0;
        let y = 44.0 + ((i * 37) % 90) as f32;
        demo_stroke(
            &mut strokes,
            &[(x, y), (x - 10.0, y + 34.0)],
            [0.55, 0.58, 0.62, 0.55],
            1.0,
            BrushType::Pencil,
        );
    }

    // ── Panel 2: close-up ───────────────────────────────────────────
    demo_stroke(
        &mut strokes,
        &[
            (770.0, 140.0),
            (815.0, 128.0),
            (850.0, 155.0),
            (845.0, 205.0),
            (818.0, 235.0),
            (785.0, 225.0),
            (762.0, 180.0),
            (770.0, 140.0),
        ],
        INK,
        3.5,
        BrushType::Ink,
    );
    demo_stroke(&mut strokes, &[(742.0, 148.0), (882.0, 144.0)], INK, 5.0, BrushType::Ink);
    demo_stroke(
        &mut strokes,
        &[(775.0, 148.0), (780.0, 108.0), (840.0, 104.0), (850.0, 144.0)],
        INK,
        3.5,
        BrushType::Ink,
    );
    demo_stroke(&mut strokes, &[(795.0, 178.0), (812.0, 178.0)], INK, 2.5, BrushType::Ink);
    demo_stroke(&mut strokes, &[(828.0, 176.0), (845.0, 176.0)], INK, 2.5, BrushType::Ink);
    demo_stroke(
        &mut strokes,
        &[(818.0, 186.0), (812.0, 200.0), (824.0, 202.0)],
        INK,
        2.0,
        BrushType::Ink,
    );
    demo_stroke(&mut strokes, &[(805.0, 215.0), (838.0, 212.0)], INK, 2.0, BrushType::Ink);
    demo_stroke(
        &mut strokes,
        &[(690.0, 322.0), (716.0, 262.0), (762.0, 240.0)],
        INK,
        3.5,
        BrushType::Ink,
    );
    demo_stroke(
        &mut strokes,
        &[(892.0, 322.0), (866.0, 262.0), (824.0, 240.0)],
        INK,
        3.5,
        BrushType::Ink,
    );
    demo_stroke(&mut strokes, &[(780.0, 245.0), (860.0, 241.0)], RED, 6.0, BrushType::Marker);
    for i in 0..4 {
        let y = 188.0 + i as f32 * 7.0;
        demo_stroke(
            &mut strokes,
            &[(836.0, y), (848.0, y + 6.0)],
            MUTED_INK,
            1.2,
            BrushType::Pencil,
        );
    }

    // ── Panel 3: street level ───────────────────────────────────────
    demo_stroke(&mut strokes, &[(40.0, 500.0), (520.0, 500.0)], INK, 2.5, BrushType::Ink);
    demo_stroke(&mut strokes, &[(60.0, 672.0), (250.0, 500.0)], INK, 2.5, BrushType::Ink);
    demo_stroke(&mut strokes, &[(520.0, 672.0), (250.0, 500.0)], INK, 2.5, BrushType::Ink);
    demo_stroke(&mut strokes, &[(60.0, 640.0), (250.0, 500.0)], MUTED_INK, 1.5, BrushType::Pencil);
    demo_stroke(&mut strokes, &[(520.0, 640.0), (250.0, 500.0)], MUTED_INK, 1.5, BrushType::Pencil);
    for i in 0..5 {
        let y = 520.0 + i as f32 * 28.0;
        demo_stroke(&mut strokes, &[(250.0, y), (250.0, y + 12.0)], MUTED_INK, 2.0, BrushType::Pencil);
    }

    demo_rect(&mut shapes, 32.0, 420.0, 108.0, 688.0, INK, INK, 1.0);
    demo_rect(&mut shapes, 452.0, 400.0, 528.0, 688.0, INK, INK, 1.0);
    for i in 0..3 {
        let y = 440.0 + i as f32 * 34.0;
        demo_rect(&mut shapes, 48.0, y, 82.0, y + 16.0, [1.0, 0.72, 0.30, 1.0], INK, 0.5);
        demo_rect(&mut shapes, 468.0, y + 10.0, 502.0, y + 26.0, RED, INK, 0.5);
    }

    // Lamp post.
    demo_stroke(&mut strokes, &[(150.0, 430.0), (150.0, 640.0)], INK, 3.0, BrushType::Ink);
    demo_stroke(&mut strokes, &[(150.0, 430.0), (185.0, 430.0)], INK, 3.0, BrushType::Ink);
    demo_ellipse(&mut shapes, 174.0, 418.0, 190.0, 434.0, RED, INK, 1.0);

    // Figure in a coat.
    demo_stroke(
        &mut strokes,
        &[
            (332.0, 468.0),
            (344.0, 476.0),
            (344.0, 492.0),
            (332.0, 500.0),
            (320.0, 492.0),
            (320.0, 476.0),
            (332.0, 468.0),
        ],
        INK,
        2.5,
        BrushType::Ink,
    );
    demo_stroke(
        &mut strokes,
        &[
            (332.0, 500.0),
            (318.0, 560.0),
            (326.0, 590.0),
            (338.0, 590.0),
            (346.0, 560.0),
            (332.0, 500.0),
        ],
        INK,
        2.5,
        BrushType::Ink,
    );
    demo_stroke(&mut strokes, &[(326.0, 590.0), (320.0, 640.0)], INK, 2.5, BrushType::Ink);
    demo_stroke(&mut strokes, &[(338.0, 590.0), (344.0, 640.0)], INK, 2.5, BrushType::Ink);

    for i in 0..18 {
        let x = 54.0 + ((i * 53) % 450) as f32;
        let y = 380.0 + ((i * 31) % 220) as f32;
        demo_stroke(
            &mut strokes,
            &[(x, y), (x - 9.0, y + 30.0)],
            [0.55, 0.58, 0.62, 0.5],
            1.0,
            BrushType::Pencil,
        );
    }
    for i in 0..3 {
        let y = 648.0 + i as f32 * 7.0;
        demo_stroke(&mut strokes, &[(270.0, y), (370.0, y)], [0.6, 0.63, 0.67, 0.6], 1.2, BrushType::Pencil);
    }

    // ── Panel 4: impact ─────────────────────────────────────────────
    for i in 0..18 {
        let angle = i as f32 * std::f32::consts::TAU / 18.0;
        let (sin, cos) = angle.sin_cos();
        let inner = 72.0;
        let outer = 172.0 + (i % 3) as f32 * 18.0;
        let color = if i % 2 == 0 { RED } else { INK };
        let width = if i % 2 == 0 { 3.5 } else { 2.0 };
        let brush = if i % 2 == 0 { BrushType::Marker } else { BrushType::Ink };
        demo_stroke(
            &mut strokes,
            &[
                (800.0 + cos * inner, 520.0 + sin * inner),
                (800.0 + cos * outer, 520.0 + sin * outer),
            ],
            color,
            width,
            brush,
        );
    }
    demo_ellipse(&mut shapes, 772.0, 492.0, 828.0, 548.0, RED, INK, 2.0);
    demo_ellipse(&mut shapes, 786.0, 506.0, 814.0, 534.0, PAPER, RED, 1.5);

    // ── Lettering ───────────────────────────────────────────────────
    let mut narration = Bubble::new("bubble-1", "SECTOR 4. 2:14 AM.");
    narration.shape = BubbleShape::Rect;
    narration.x = 52.0;
    narration.y = 52.0;
    narration.width = 300.0;
    narration.height = 64.0;
    page.bubbles.push(narration);

    let mut shout = Bubble::new("bubble-2", "WHO'S THERE?");
    shout.shape = BubbleShape::Shout;
    shout.x = 580.0;
    shout.y = 48.0;
    shout.width = 250.0;
    shout.height = 84.0;
    shout.tail_x = 748.0;
    shout.tail_y = 235.0;
    page.bubbles.push(shout);

    let mut reply = Bubble::new("bubble-3", "JUST THE RAIN.");
    reply.x = 70.0;
    reply.y = 390.0;
    reply.width = 230.0;
    reply.height = 80.0;
    reply.tail_x = 210.0;
    reply.tail_y = 548.0;
    page.bubbles.push(reply);

    let mut caption = Bubble::new("bubble-4", "THE CITY ANSWERS.");
    caption.shape = BubbleShape::Rect;
    caption.x = 580.0;
    caption.y = 380.0;
    caption.width = 260.0;
    caption.height = 60.0;
    page.bubbles.push(caption);

    let mut boom = SoundEffect::with_id("sfx-1", "KRAKOOM");
    boom.x = 620.0;
    boom.y = 600.0;
    boom.scale = 2.4;
    boom.rotation = -8.0;
    page.sound_effects.push(boom);

    if let Some(layer) = page.layers.get_mut(0) {
        layer.strokes = strokes;
        layer.shapes = shapes;
        layer
            .texts
            .push(TextItem::new("text-1", "S4D", 1002.0, 702.0, 10.0));
    }

    page.background = PAPER;
    doc.page = page;
    doc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_restores_page() {
        let mut doc = Document::new("T");
        doc.add_panel(0.0, 0.0, 10.0, 10.0);
        assert_eq!(doc.page.panels.len(), 1);
        assert!(doc.undo());
        assert_eq!(doc.page.panels.len(), 0);
        assert!(doc.redo());
        assert_eq!(doc.page.panels.len(), 1);
    }

    #[test]
    fn demo_has_content() {
        let doc = demo_document();
        assert!(!doc.page.panels.is_empty());
        assert!(!doc.page.bubbles.is_empty());
        assert!(doc.page.total_items() > 10);
    }
}
