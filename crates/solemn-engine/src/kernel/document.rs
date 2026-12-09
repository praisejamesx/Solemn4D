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
    pub components: Vec<Component>,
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
            components: Vec::new(),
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

    // ── Component management ──────────────────────────────────────────

    /// Create a new named component with a semantic type.
    pub fn add_component(&mut self, id: String, name: String, r#type: ComponentType) {
        self.components.push(Component::new(id.clone(), name, r#type));
    }

    /// Find a component by its id string.
    pub fn get_component(&self, id: &str) -> Option<&Component> {
        self.components.iter().find(|c| c.id == id)
    }

    /// Find a component by its name string.
    pub fn get_component_by_name(&self, name: &str) -> Option<&Component> {
        self.components.iter().find(|c| c.name == name)
    }

    /// Get a mutable reference to a component by id.
    pub fn get_component_mut(&mut self, id: &str) -> Option<&mut Component> {
        self.components.iter_mut().find(|c| c.id == id)
    }

    /// Add an existing mark to a component.
    pub fn add_mark_to_component(&mut self, component_id: &str, mark_id: MarkId) {
        if let Some(comp) = self.components.iter_mut().find(|c| c.id == component_id) {
            if !comp.mark_ids.contains(&mark_id) {
                comp.mark_ids.push(mark_id);
            }
        }
    }

    /// Remove a mark from a component.
    pub fn remove_mark_from_component(&mut self, component_id: &str, mark_id: MarkId) {
        if let Some(comp) = self.components.iter_mut().find(|c| c.id == component_id) {
            comp.mark_ids.retain(|id| *id != mark_id);
        }
    }

    /// Scale all marks in a component around its center by factor `s`.
    /// This is how "make the tail longer" or "make the nucleus larger" works.
    pub fn scale_component(&mut self, component_id: &str, s: f32) {
        let center = match self.get_component(component_id).and_then(|c| c.center(self)) {
            Some(c) => c,
            None => return,
        };
        let comp = match self.components.iter_mut().find(|c| c.id == component_id) {
            Some(c) => c,
            None => return,
        };
        comp.scale[0] *= s;
        comp.scale[1] *= s;

        // Apply scale to all member marks by transforming their Op coordinates.
        for mark_id in &comp.mark_ids {
            if let Some(mark) = self.marks.get_mut(mark_id) {
                mark.op = scale_op(&mark.op, center, s);
            }
        }
    }

    /// Translate all marks in a component by delta (dx, dy).
    pub fn translate_component(&mut self, component_id: &str, dx: f32, dy: f32) {
        let comp = match self.components.iter_mut().find(|c| c.id == component_id) {
            Some(c) => c,
            None => return,
        };
        comp.translate[0] += dx;
        comp.translate[1] += dy;

        for mark_id in &comp.mark_ids {
            if let Some(mark) = self.marks.get_mut(mark_id) {
                mark.op = translate_op(&mark.op, dx, dy);
            }
        }
    }

    /// Group marks into components by proximity: marks whose bboxes are within
    /// `threshold` distance of each other are merged into one component.
    /// Returns the number of components created.
    pub fn group_by_proximity(&mut self, threshold: f32, prefix: &str) -> usize {
        let mark_ids: Vec<MarkId> = self.marks.keys().copied().collect();
        let mut visited: HashMap<MarkId, bool> = HashMap::new();
        for id in &mark_ids {
            visited.insert(*id, false);
        }

        let mut comp_count = 0;
        for id in &mark_ids {
            if *visited.get(id).unwrap_or(&false) {
                continue;
            }
            // BFS: find all marks connected by proximity.
            let mut stack = vec![*id];
            visited.insert(*id, true);
            let mut group: Vec<MarkId> = Vec::new();
            while let Some(cur) = stack.pop() {
                group.push(cur);
                let cur_bbox = self
                    .marks
                    .get(&cur)
                    .and_then(|m| op_bbox(&m.op));
                for other in &mark_ids {
                    if *visited.get(other).unwrap_or(&false) {
                        continue;
                    }
                    let other_bbox = self
                        .marks
                        .get(other)
                        .and_then(|m| op_bbox(&m.op));
                    if let (Some([cmin, cmax]), Some([omin, omax])) = (cur_bbox, other_bbox) {
                        let dx = (cmin[0] - omax[0]).max(omin[0] - cmax[0]).max(0.0);
                        let dy = (cmin[1] - omax[1]).max(omin[1] - cmax[1]).max(0.0);
                        let dist = (dx * dx + dy * dy).sqrt();
                        if dist <= threshold {
                            visited.insert(*other, true);
                            stack.push(*other);
                        }
                    }
                }
            }

            if !group.is_empty() {
                let comp_id = format!("{}_comp_{}", prefix, comp_count);
                let comp_name = format!("{} Component {}", prefix, comp_count + 1);
                self.add_component(comp_id.clone(), comp_name, ComponentType::Generic);
                for mid in group {
                    self.add_mark_to_component(&comp_id, mid);
                }
                comp_count += 1;
            }
        }
        comp_count
    }

    /// Group marks by containment: smaller marks whose bbox is inside a larger
    /// mark's bbox are assigned to the same component as the larger mark.
    pub fn group_by_containment(&mut self, prefix: &str) -> usize {
        let marks: Vec<(MarkId, Option<[[f32; 2]; 2]>)> = self
            .marks
            .iter()
            .map(|(id, m)| (*id, op_bbox(&m.op)))
            .collect();

        // Sort by bbox area descending (largest first).
        let mut sorted: Vec<(MarkId, Option<[[f32; 2]; 2]>)> = marks;
        sorted.sort_by(|a, b| {
            let area_a = a.1.map(|[min, max]| (max[0] - min[0]) * (max[1] - min[1])).unwrap_or(0.0);
            let area_b = b.1.map(|[min, max]| (max[0] - min[0]) * (max[1] - min[1])).unwrap_or(0.0);
            area_b.partial_cmp(&area_a).unwrap_or(std::cmp::Ordering::Equal)
        });

        let mut comp_count = 0;
        let mut assigned: HashMap<MarkId, bool> = HashMap::new();

        for (outer_id, outer_bbox) in &sorted {
            if *assigned.get(outer_id).unwrap_or(&false) {
                continue;
            }
            let comp_id = format!("{}_comp_{}", prefix, comp_count);
            let comp_name = format!("{} Component {}", prefix, comp_count + 1);
            self.add_component(comp_id.clone(), comp_name, ComponentType::Generic);
            self.add_mark_to_component(&comp_id, *outer_id);
            assigned.insert(*outer_id, true);

            // Assign contained marks to this component.
            if let Some([omin, omax]) = outer_bbox {
                for (inner_id, inner_bbox) in &sorted {
                    if *assigned.get(inner_id).unwrap_or(&false) {
                        continue;
                    }
                    if inner_id == outer_id {
                        continue;
                    }
                    if let Some([imin, imax]) = inner_bbox {
                        if imin[0] >= omin[0]
                            && imax[0] <= omax[0]
                            && imin[1] >= omin[1]
                            && imax[1] <= omax[1]
                        {
                            self.add_mark_to_component(&comp_id, *inner_id);
                            assigned.insert(*inner_id, true);
                        }
                    }
                }
            }
            comp_count += 1;
        }
        comp_count
    }

    /// List all component names and their mark counts for the UI log.
    pub fn component_summary(&self) -> Vec<(String, ComponentType, usize, Option<[[f32; 2]; 2]>)> {
        let mut out = Vec::new();
        for comp in &self.components {
            let bbox = comp.bbox(self);
            out.push((
                comp.name.clone(),
                comp.r#type.clone(),
                comp.mark_ids.len(),
                bbox,
            ));
        }
        out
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
        _ => None,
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

/// Scale an Op's coordinates around center (cx, cy) by factor s.
fn scale_op(op: &Op, center: [f32; 2], s: f32) -> Op {
    let cx = center[0];
    let cy = center[1];
    match op {
        Op::Line { from, to, color, width, brush, taper } => Op::Line {
            from: scale_point(*from, cx, cy, s),
            to: scale_point(*to, cx, cy, s),
            color: *color,
            width: *width * s,
            brush: brush.clone(),
            taper: *taper,
        },
        Op::Polyline { points, closed, color, width, brush, taper, smooth } => Op::Polyline {
            points: points.iter().map(|p| scale_point(*p, cx, cy, s)).collect(),
            closed: *closed,
            color: *color,
            width: *width * s,
            brush: brush.clone(),
            taper: *taper,
            smooth: *smooth,
        },
        Op::Ellipse { center: c, radius: r, rotation, color, width, brush, filled } => {
            Op::Ellipse {
                center: scale_point(*c, cx, cy, s),
                radius: [r[0] * s, r[1] * s],
                rotation: *rotation,
                color: *color,
                width: *width * s,
                brush: brush.clone(),
                filled: *filled,
            }
        }
        Op::Arc { center, radius, start_deg, end_deg, color, width, taper } => Op::Arc {
            center: scale_point(*center, cx, cy, s),
            radius: *radius * s,
            start_deg: *start_deg,
            end_deg: *end_deg,
            color: *color,
            width: *width * s,
            taper: *taper,
        },
        Op::Bezier { p0, p1, p2, p3, color, width, brush, taper } => Op::Bezier {
            p0: scale_point(*p0, cx, cy, s),
            p1: scale_point(*p1, cx, cy, s),
            p2: scale_point(*p2, cx, cy, s),
            p3: scale_point(*p3, cx, cy, s),
            color: *color,
            width: *width * s,
            brush: brush.clone(),
            taper: *taper,
        },
        Op::Hatch { polygon, angle, spacing, color, width, jitter, cross } => Op::Hatch {
            polygon: polygon.iter().map(|p| scale_point(*p, cx, cy, s)).collect(),
            angle: *angle,
            spacing: *spacing * s,
            color: *color,
            width: *width * s,
            jitter: *jitter,
            cross: *cross,
        },
        Op::Stipple { polygon, spacing, radius, color } => Op::Stipple {
            polygon: polygon.iter().map(|p| scale_point(*p, cx, cy, s)).collect(),
            spacing: *spacing * s,
            radius: *radius * s,
            color: *color,
        },
        Op::Burst { center, inner, outer, rays, width, color, jitter } => Op::Burst {
            center: scale_point(*center, cx, cy, s),
            inner: *inner * s,
            outer: *outer * s,
            rays: *rays,
            width: *width * s,
            color: *color,
            jitter: *jitter,
        },
        Op::Figure { x, y, height, pose, construction, ink, head_only, color, head_radius } => {
            Op::Figure {
                x: cx + (x - cx) * s,
                y: cy + (y - cy) * s,
                height: *height * s,
                pose: pose.clone(),
                construction: *construction,
                ink: *ink,
                head_only: *head_only,
                color: *color,
                head_radius: head_radius.map(|r| r * s),
            }
        }
        Op::FigureFlats { x, y, height, pose, color, legs_color, lens_color } => {
            Op::FigureFlats {
                x: cx + (x - cx) * s,
                y: cy + (y - cy) * s,
                height: *height * s,
                pose: pose.clone(),
                color: *color,
                legs_color: legs_color.map(|c| c.clone()),
                lens_color: lens_color.map(|c| c.clone()),
            }
        }
        Op::Skeleton { joints, construction, ink, head_only, color, head_radius } => {
            Op::Skeleton {
                joints: joints.clone(),
                construction: *construction,
                ink: *ink,
                head_only: *head_only,
                color: *color,
                head_radius: head_radius.map(|r| r * s),
            }
        }
        Op::Stroke { .. } => op.clone(),
        _ => op.clone(),
    }
}

/// Translate an Op's coordinates by (dx, dy).
fn translate_op(op: &Op, dx: f32, dy: f32) -> Op {
    match op {
        Op::Line { from, to, color, width, brush, taper } => Op::Line {
            from: [from[0] + dx, from[1] + dy],
            to: [to[0] + dx, to[1] + dy],
            color: *color,
            width: *width,
            brush: brush.clone(),
            taper: *taper,
        },
        Op::Polyline { points, closed, color, width, brush, taper, smooth } => Op::Polyline {
            points: points.iter().map(|p| [p[0] + dx, p[1] + dy]).collect(),
            closed: *closed,
            color: *color,
            width: *width,
            brush: brush.clone(),
            taper: *taper,
            smooth: *smooth,
        },
        Op::Ellipse { center: c, radius: r, rotation, color, width, brush, filled } => {
            Op::Ellipse {
                center: [c[0] + dx, c[1] + dy],
                radius: *r,
                rotation: *rotation,
                color: *color,
                width: *width,
                brush: brush.clone(),
                filled: *filled,
            }
        }
        Op::Arc { center, radius, start_deg, end_deg, color, width, taper } => Op::Arc {
            center: [center[0] + dx, center[1] + dy],
            radius: *radius,
            start_deg: *start_deg,
            end_deg: *end_deg,
            color: *color,
            width: *width,
            taper: *taper,
        },
        Op::Bezier { p0, p1, p2, p3, color, width, brush, taper } => Op::Bezier {
            p0: [p0[0] + dx, p0[1] + dy],
            p1: [p1[0] + dx, p1[1] + dy],
            p2: [p2[0] + dx, p2[1] + dy],
            p3: [p3[0] + dx, p3[1] + dy],
            color: *color,
            width: *width,
            brush: brush.clone(),
            taper: *taper,
        },
        Op::Hatch { polygon, angle, spacing, color, width, jitter, cross } => Op::Hatch {
            polygon: polygon.iter().map(|p| [p[0] + dx, p[1] + dy]).collect(),
            angle: *angle,
            spacing: *spacing,
            color: *color,
            width: *width,
            jitter: *jitter,
            cross: *cross,
        },
        Op::Stipple { polygon, spacing, radius, color } => Op::Stipple {
            polygon: polygon.iter().map(|p| [p[0] + dx, p[1] + dy]).collect(),
            spacing: *spacing,
            radius: *radius,
            color: *color,
        },
        Op::Burst { center, inner, outer, rays, width, color, jitter } => Op::Burst {
            center: [center[0] + dx, center[1] + dy],
            inner: *inner,
            outer: *outer,
            rays: *rays,
            width: *width,
            color: *color,
            jitter: *jitter,
        },
        Op::Figure { x, y, height, pose, construction, ink, head_only, color, head_radius } => {
            Op::Figure {
                x: x + dx,
                y: y + dy,
                height: *height,
                pose: pose.clone(),
                construction: *construction,
                ink: *ink,
                head_only: *head_only,
                color: *color,
                head_radius: *head_radius,
            }
        }
        Op::FigureFlats { x, y, height, pose, color, legs_color, lens_color } => {
            Op::FigureFlats {
                x: x + dx,
                y: y + dy,
                height: *height,
                pose: pose.clone(),
                color: *color,
                legs_color: legs_color.map(|c| c.clone()),
                lens_color: lens_color.map(|c| c.clone()),
            }
        }
        Op::Skeleton { joints, construction, ink, head_only, color, head_radius } => {
            Op::Skeleton {
                joints: joints.clone(),
                construction: *construction,
                ink: *ink,
                head_only: *head_only,
                color: *color,
                head_radius: *head_radius,
            }
        }
        Op::Stroke { .. } => op.clone(),
        _ => op.clone(),
    }
}

/// Scale a single [x, y] point around center (cx, cy) by factor s.
fn scale_point(p: [f32; 2], cx: f32, cy: f32, s: f32) -> [f32; 2] {
    [cx + (p[0] - cx) * s, cy + (p[1] - cy) * s]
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

/// Semantic type of a component — what part of a drawing this represents.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ComponentType {
    Head,
    Body,
    Tail,
    Limb,
    Eye,
    Nucleus,
    Membrane,
    Generic,
    Other(String),
}

/// A named, addressable group of marks with a shared transform.
/// Components are the semantic layer: an LLM or artist can say
/// "make the tail longer" and the kernel scales just the tail component's
/// marks, leaving the rest of the drawing untouched.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Component {
    pub id: String,
    pub name: String,
    pub r#type: ComponentType,
    pub mark_ids: Vec<MarkId>,
    pub translate: [f32; 2],
    pub rotate: f32,
    pub scale: [f32; 2],
    pub visible: bool,
}

impl Component {
    pub fn new(id: String, name: String, r#type: ComponentType) -> Self {
        Self {
            id,
            name,
            r#type,
            mark_ids: Vec::new(),
            translate: [0.0, 0.0],
            rotate: 0.0,
            scale: [1.0, 1.0],
            visible: true,
        }
    }

    /// Bounding box of all marks in this component, in page coordinates.
    pub fn bbox(&self, doc: &Document) -> Option<[[f32; 2]; 2]> {
        let mut min = [f32::INFINITY, f32::INFINITY];
        let mut max = [f32::NEG_INFINITY, f32::NEG_INFINITY];
        let mut has_geom = false;
        for id in &self.mark_ids {
            if let Some(mark) = doc.marks.get(id) {
                if let Some([amin, amax]) = op_bbox(&mark.op) {
                    has_geom = true;
                    min[0] = min[0].min(amin[0]);
                    min[1] = min[1].min(amin[1]);
                    max[0] = max[0].max(amax[0]);
                    max[1] = max[1].max(amax[1]);
                }
            }
        }
        if has_geom {
            Some([min, max])
        } else {
            None
        }
    }

    /// Center point of this component's bounding box.
    pub fn center(&self, doc: &Document) -> Option<[f32; 2]> {
        self.bbox(doc).map(|[min, max]| {
            [(min[0] + max[0]) / 2.0, (min[1] + max[1]) / 2.0]
        })
    }
}

// Add component fields to Document.
// We edit the struct definition via insertion below.
