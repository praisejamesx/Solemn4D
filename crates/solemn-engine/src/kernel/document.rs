//! Document layer: marks, layers, frames, sequences.

use serde::{Deserialize, Serialize};
use serde_json;
use std::collections::HashMap;

use crate::kernel::{Op, Style, V2};

/// A unique identifier for a mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MarkId(pub u64);

impl MarkId {
    pub fn next(&self) -> Self {
        Self(self.0 + 1)
    }
}

/// RGBA color, 0..1.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }
    pub fn black() -> Self {
        Self { r: 0.0, g: 0.0, b: 0.0, a: 1.0 }
    }
    pub fn white() -> Self {
        Self { r: 1.0, g: 1.0, b: 1.0, a: 1.0 }
    }
    pub fn ink() -> Self {
        Self { r: 0.067, g: 0.094, b: 0.153, a: 1.0 }
    }
}

/// A 2D point used in marks.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    pub fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

/// A styled mark: an Op plus styling and placement.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StyledMark {
    pub id: MarkId,
    pub op: Op,
    pub style: Style,
    pub transform: Option<Transform>,
    pub layer: Option<String>,
    pub frame: Option<String>,
}

impl StyledMark {
    pub fn new(op: Op) -> Self {
        Self {
            id: MarkId(0),
            op,
            style: Style::none(),
            transform: None,
            layer: None,
            frame: None,
        }
    }
}

/// A 2D affine transform (translate, rotate, scale).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Transform {
    pub translate: V2,
    pub rotate: f32,
    pub scale: V2,
}

impl Transform {
    pub fn identity() -> Self {
        Self {
            translate: V2::zero(),
            rotate: 0.0,
            scale: V2 { x: 1.0, y: 1.0 },
        }
    }
}

/// A layer: a named z-ordered collection of marks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Layer {
    pub name: String,
    pub marks: Vec<MarkId>,
    pub z_index: f32,
    pub visible: bool,
    pub opacity: f32,
}

impl Layer {
    pub fn new(name: String) -> Self {
        Self {
            name,
            marks: Vec::new(),
            z_index: 0.0,
            visible: true,
            opacity: 1.0,
        }
    }
}

/// A frame: an attention window with bounds and content.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Frame {
    pub id: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub content: Vec<MarkId>,
}

impl Frame {
    pub fn new(id: String, x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { id, x, y, w, h, content: Vec::new() }
    }
}

/// A sequence: an ordered list of frames (for pages, animations).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sequence {
    pub id: String,
    pub frames: Vec<String>,
    pub fps: Option<f32>,
}

impl Sequence {
    pub fn new(id: String) -> Self {
        Self { id, frames: Vec::new(), fps: None }
    }
}

/// A geometric constraint between marks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Constraint {
    AlignX { mark_a: MarkId, mark_b: MarkId },
    AlignY { mark_a: MarkId, mark_b: MarkId },
    Tangent { mark_a: MarkId, mark_b: MarkId },
    Concentric { mark_a: MarkId, mark_b: MarkId },
    FixedDistance { mark_a: MarkId, mark_b: MarkId, distance: f32 },
}

/// The drawing document.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Document {
    pub layers: Vec<Layer>,
    pub frames: Vec<Frame>,
    pub sequences: Vec<Sequence>,
    pub marks: HashMap<MarkId, StyledMark>,
    pub next_id: MarkId,
    pub constraints: Vec<Constraint>,
    pub bg_color: Color,
}

impl Document {
    pub fn new() -> Self {
        Self {
            layers: vec![Layer::new("default".into())],
            frames: Vec::new(),
            sequences: Vec::new(),
            marks: HashMap::new(),
            next_id: MarkId(1),
            constraints: Vec::new(),
            bg_color: Color::new(1.0, 0.99, 0.965, 1.0),
        }
    }

    pub fn next_mark_id(&mut self) -> MarkId {
        let id = self.next_id;
        self.next_id = id.next();
        id
    }

    pub fn add_mark(&mut self, mut mark: StyledMark) -> MarkId {
        let id = self.next_mark_id();
        mark.id = id;
        self.marks.insert(id, mark.clone());
        if let Some(layer) = self.layers.iter_mut().find(|l| l.name == "default") {
            layer.marks.push(id);
        }
        id
    }

    /// Add a mark to a named layer, creating the layer on demand. Marks with
    /// no layer fall back to `default`.
    pub fn add_mark_to(&mut self, mut mark: StyledMark, layer: Option<&str>) -> MarkId {
        let id = self.next_mark_id();
        mark.id = id;
        mark.layer = layer.map(|s| s.to_string());
        self.marks.insert(id, mark);
        let target = layer.unwrap_or("default");
        if !self.layers.iter().any(|l| l.name == target) {
            self.layers.push(Layer::new(target.to_string()));
        }
        if let Some(l) = self.layers.iter_mut().find(|l| l.name == target) {
            l.marks.push(id);
        }
        id
    }

    pub fn add_layer(&mut self, layer: Layer) {
        self.layers.push(layer);
    }

    pub fn add_frame(&mut self, frame: Frame) {
        self.frames.push(frame);
    }

    pub fn add_sequence(&mut self, seq: Sequence) {
        self.sequences.push(seq);
    }

    pub fn add_constraint(&mut self, c: Constraint) {
        self.constraints.push(c);
    }

    pub fn ordered_marks(&self) -> Vec<&StyledMark> {
        let mut layers: Vec<&Layer> = self.layers.iter().collect();
        layers.sort_by(|a, b| a.z_index.partial_cmp(&b.z_index).unwrap());
        let mut result = Vec::new();
        for layer in layers {
            if !layer.visible {
                continue;
            }
            for id in &layer.marks {
                if let Some(m) = self.marks.get(id) {
                    result.push(m);
                }
            }
        }
        result
    }

    /// Computable feedback report — eyes for the LLM without pixels.
    /// Returns per-layer geometry, ink estimates, overlaps, and constraint violations.
    pub fn senses_report(&self) -> SensesReport {
        let mut layers_report = Vec::new();
        let mut total_marks = 0usize;
        let mut total_strokes = 0usize;
        let mut page_min = [f32::INFINITY, f32::INFINITY];
        let mut page_max = [f32::NEG_INFINITY, f32::NEG_INFINITY];
        let mut has_geom = false;

        // Sort layers by z-index for consistent reporting.
        let mut sorted_layers: Vec<&Layer> = self.layers.iter().collect();
        sorted_layers.sort_by(|a, b| a.z_index.partial_cmp(&b.z_index).unwrap());

        for layer in &sorted_layers {
            let mut layer_min = [f32::INFINITY, f32::INFINITY];
            let mut layer_max = [f32::NEG_INFINITY, f32::NEG_INFINITY];
            let mut layer_has_geom = false;
            let mut layer_ink = 0.0;
            let mut mark_count = 0usize;

            for id in &layer.marks {
                if let Some(mark) = self.marks.get(id) {
                    mark_count += 1;
                    total_marks += 1;
                    total_strokes += op_stroke_estimate(&mark.op);

                    if let Some([min, max]) = op_bbox(&mark.op) {
                        layer_has_geom = true;
                        has_geom = true;
                        layer_min[0] = layer_min[0].min(min[0]);
                        layer_min[1] = layer_min[1].min(min[1]);
                        layer_max[0] = layer_max[0].max(max[0]);
                        layer_max[1] = layer_max[1].max(max[1]);

                        page_min[0] = page_min[0].min(min[0]);
                        page_min[1] = page_min[1].min(min[1]);
                        page_max[0] = page_max[0].max(max[0]);
                        page_max[1] = page_max[1].max(max[1]);

                        // Crude ink estimate: stroke width * diagonal length of bbox.
                        let w = (max[0] - min[0]).max(1.0);
                        let h = (max[1] - min[1]).max(1.0);
                        let diag = (w * w + h * h).sqrt();
                        layer_ink += mark.style.width * diag * mark.style.opacity;
                    }
                }
            }

            layers_report.push(LayerReport {
                name: layer.name.clone(),
                mark_count,
                bbox: if layer_has_geom {
                    Some([layer_min, layer_max])
                } else {
                    None
                },
                ink_coverage_estimate: layer_ink,
                visible: layer.visible,
                z_index: layer.z_index,
            });
        }

        // Simple overlap detection: bbox intersection between marks on the same layer.
        let mut overlaps = Vec::new();
        for layer in &self.layers {
            let ids: Vec<MarkId> = layer.marks.clone();
            for i in 0..ids.len() {
                for j in (i + 1)..ids.len() {
                    let a = self.marks.get(&ids[i]);
                    let b = self.marks.get(&ids[j]);
                    if let (Some(ma), Some(mb)) = (a, b) {
                        if let (Some([amin, amax]), Some([bmin, bmax])) =
                            (op_bbox(&ma.op), op_bbox(&mb.op))
                        {
                            let ix_min = amin[0].max(bmin[0]);
                            let iy_min = amin[1].max(bmin[1]);
                            let ix_max = amax[0].min(bmax[0]);
                            let iy_max = amax[1].min(bmax[1]);
                            if ix_min < ix_max && iy_min < iy_max {
                                let area = (ix_max - ix_min) * (iy_max - iy_min);
                                overlaps.push(Overlap {
                                    mark_a: ma.id,
                                    mark_b: mb.id,
                                    overlap_area_estimate: area,
                                });
                            }
                        }
                    }
                }
            }
        }

        // Constraint violations: check FixedDistance roughly.
        let mut violations = Vec::new();
        for c in &self.constraints {
            if let Constraint::FixedDistance { mark_a, mark_b, distance } = c {
                let ma = self.marks.get(mark_a);
                let mb = self.marks.get(mark_b);
                if let (Some(a), Some(b)) = (ma, mb) {
                    if let (Some([amin, amax]), Some([bmin, bmax])) =
                        (op_bbox(&a.op), op_bbox(&b.op))
                    {
                        let ac = [(amin[0] + amax[0]) / 2.0, (amin[1] + amax[1]) / 2.0];
                        let bc = [(bmin[0] + bmax[0]) / 2.0, (bmin[1] + bmax[1]) / 2.0];
                        let d = ((ac[0] - bc[0]).powi(2) + (ac[1] - bc[1]).powi(2)).sqrt();
                        if (d - distance).abs() > distance * 0.1 {
                            violations.push(format!(
                                "FixedDistance between {:?} and {:?}: expected {}, got {:.1}",
                                mark_a.0, mark_b.0, distance, d
                            ));
                        }
                    }
                }
            }
        }

        SensesReport {
            total_marks,
            total_strokes_estimate: total_strokes,
            layers: layers_report,
            overlaps,
            constraint_violations: violations,
            page_bbox: if has_geom {
                Some([page_min, page_max])
            } else {
                None
            },
        }
    }

    /// Save document to a `.solemn` JSON file.
    pub fn save(&self, path: &str) -> Result<(), Box<dyn std::error::Error>> {
        let json = serde_json::to_string_pretty(self)?;
        std::fs::write(path, json)?;
        Ok(())
    }

    /// Load document from a `.solemn` JSON file.
    pub fn load(path: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let json = std::fs::read_to_string(path)?;
        Ok(serde_json::from_str(&json)?)
    }
}

/// Bounding box estimate for an Op, in page coordinates.
fn op_bbox(op: &Op) -> Option<[[f32; 2]; 2]> {
    match op {
        Op::Line { from, to, .. } => Some([*from, *to]),
        Op::Ellipse { center, radius, .. } => {
            let c = center;
            let r = radius;
            Some([[c[0] - r[0], c[1] - r[1]], [c[0] + r[0], c[1] + r[1]]])
        }
        Op::Polyline { points, .. } => {
            if points.is_empty() {
                return None;
            }
            let mut min = [f32::INFINITY, f32::INFINITY];
            let mut max = [f32::NEG_INFINITY, f32::NEG_INFINITY];
            for p in points {
                min[0] = min[0].min(p[0]);
                min[1] = min[1].min(p[1]);
                max[0] = max[0].max(p[0]);
                max[1] = max[1].max(p[1]);
            }
            Some([min, max])
        }
        Op::Bezier { p0, p1, p2, p3, .. } => {
            let mut min = [f32::INFINITY, f32::INFINITY];
            let mut max = [f32::NEG_INFINITY, f32::NEG_INFINITY];
            for p in [p0, p1, p2, p3] {
                min[0] = min[0].min(p[0]);
                min[1] = min[1].min(p[1]);
                max[0] = max[0].max(p[0]);
                max[1] = max[1].max(p[1]);
            }
            Some([min, max])
        }
        Op::Arc { center, radius, .. } => {
            let c = center;
            let r = radius;
            Some([[c[0] - r, c[1] - r], [c[0] + r, c[1] + r]])
        }
        Op::Stroke { points, .. } => {
            if points.is_empty() {
                return None;
            }
            let mut min = [f32::INFINITY, f32::INFINITY];
            let mut max = [f32::NEG_INFINITY, f32::NEG_INFINITY];
            for p in points {
                min[0] = min[0].min(p[0]);
                min[1] = min[1].min(p[1]);
                max[0] = max[0].max(p[0]);
                max[1] = max[1].max(p[1]);
            }
            Some([min, max])
        }
        Op::Figure { x, y, height, .. } => Some([[*x, *y], [*x + height * 0.6, *y + height]]),
        Op::FigureFlats { x, y, height, .. } => {
            Some([[*x, *y], [*x + height * 0.6, *y + height]])
        }
        Op::Hatch { polygon, .. } => {
            if polygon.is_empty() {
                return None;
            }
            let mut min = [f32::INFINITY, f32::INFINITY];
            let mut max = [f32::NEG_INFINITY, f32::NEG_INFINITY];
            for p in polygon {
                min[0] = min[0].min(p[0]);
                min[1] = min[1].min(p[1]);
                max[0] = max[0].max(p[0]);
                max[1] = max[1].max(p[1]);
            }
            Some([min, max])
        }
        Op::Stipple { polygon, .. } => {
            if polygon.is_empty() {
                return None;
            }
            let mut min = [f32::INFINITY, f32::INFINITY];
            let mut max = [f32::NEG_INFINITY, f32::NEG_INFINITY];
            for p in polygon {
                min[0] = min[0].min(p[0]);
                min[1] = min[1].min(p[1]);
                max[0] = max[0].max(p[0]);
                max[1] = max[1].max(p[1]);
            }
            Some([min, max])
        }
        Op::Burst { center, outer, .. } => {
            let c = center;
            Some([[c[0] - outer, c[1] - outer], [c[0] + outer, c[1] + outer]])
        }
        Op::Skeleton { .. } => None,
    }
}

/// Estimated stroke count for an Op (without running full compile_ops).
fn op_stroke_estimate(op: &Op) -> usize {
    match op {
        Op::Figure { .. } | Op::FigureFlats { .. } => 15,
        Op::Hatch { .. } => 8,
        Op::Burst { .. } => 12,
        Op::Skeleton { .. } => 20,
        _ => 1,
    }
}

/// Computable feedback report for LLMs and artists.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SensesReport {
    pub total_marks: usize,
    pub total_strokes_estimate: usize,
    pub layers: Vec<LayerReport>,
    pub overlaps: Vec<Overlap>,
    pub constraint_violations: Vec<String>,
    pub page_bbox: Option<[[f32; 2]; 2]>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayerReport {
    pub name: String,
    pub mark_count: usize,
    pub bbox: Option<[[f32; 2]; 2]>,
    pub ink_coverage_estimate: f32,
    pub visible: bool,
    pub z_index: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Overlap {
    pub mark_a: MarkId,
    pub mark_b: MarkId,
    pub overlap_area_estimate: f32,
}
