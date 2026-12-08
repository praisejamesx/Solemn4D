//! Document layer: marks, layers, frames, sequences.

use serde::{Deserialize, Serialize};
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
}
