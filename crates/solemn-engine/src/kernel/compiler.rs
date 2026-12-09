// ── Compiler: the Solemn4D drawing language → kernel Ops ───────────────
//
// The language is line-based and constructive. Every line either *creates a
// mark* (a named `Op`) or *organizes* the document (layer/frame/sequence).
// Geometry is expressed in page coordinates (A4-ish logical units, origin
// top-left). Style keys are order-independent and optional.
//
//   circle  head    at 100,100  radius 50
//   ellipse eye     at 90,100   radius 18,8   rotation -8
//   line    brow    from 70,80  to 120,74
//   polyline jaw    through 60,100 90,130 140,120  closed
//   bezier  smile   from 80,130 via 95,150 120,150 to 140,128
//   arc     iris    at 90,100 radius 8 from 200 to 340
//   hatch   shadow  over 0,0 60,0 60,80 0,80  angle 45 spacing 5
//   stipple tone    over 0,0 60,0 60,80 0,80  spacing 6 radius 1.2
//   burst   pop     at 200,120 inner 8 outer 60 rays 22
//   figure  hero    at 300,420 height 220 pose hero flats
//
// Style keys accepted almost everywhere:
//   stroke <color>   width <n>   brush ink|pencil|marker   taper <bool>
//   jitter <n>       fill <color>
//
// Colors: ink, red, blue, construction, paper, white, or #rrggbb.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::kernel::document::{Layer, StyledMark};
use crate::kernel::{MarkId, Op, Style, Transform};
use super::Constraint;

/// A reusable word definition: `name(p1, p2, ...) { body lines }`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WordDef {
    pub params: Vec<String>,
    pub body: Vec<String>,
}

/// A compiled command ready to apply to a Document.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Command {
    DefineWord {
        name: String,
        params: Vec<String>,
        body: Vec<String>,
    },
    CreateMark {
        id_hint: Option<String>,
        op: Op,
        style: Style,
        layer: Option<String>,
        frame: Option<String>,
    },
    CreateLayer {
        name: String,
        z_index: f32,
    },
    CreateFrame {
        id: String,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
    },
    CreateGroup {
        id: String,
        mark_refs: Vec<String>,
        transform: Option<Transform>,
    },
    CreateSequence {
        id: String,
        frame_refs: Vec<String>,
    },
    AddToLayer {
        layer: String,
        mark_ref: String,
    },
    SetConstraint {
        constraint: Constraint,
    },
}

/// Compilation result.
#[derive(Debug, Clone, Default)]
pub struct CompileResult {
    pub commands: Vec<Command>,
    pub words: HashMap<String, WordDef>,
    pub mark_ids: HashMap<String, MarkId>,
}

impl CompileResult {
    pub fn mark_count(&self) -> usize {
        self.commands
            .iter()
            .filter(|c| matches!(c, Command::CreateMark { .. }))
            .count()
    }
    pub fn word_count(&self) -> usize {
        self.words.len()
    }
}

/// Parse a block of the drawing language into commands.
///
/// Two passes: first collect `define word(...) { ... }` blocks (which may
/// span multiple lines), then expand any line whose first token matches a
/// defined word by substituting its parameters positionally into the body.
pub fn compile(text: &str, _doc: &crate::kernel::Document) -> Result<CompileResult, String> {
    let lines: Vec<String> = text
        .lines()
        .map(|l| strip_comment(l).trim().to_string())
        .filter(|l| !l.is_empty())
        .collect();

    // Pass 1: collect word definitions (may span multiple lines).
    let mut words: HashMap<String, WordDef> = HashMap::new();
    let mut body_lines: Vec<String> = Vec::new();
    let mut in_def: Option<(String, Vec<String>, Vec<String>)> = None; // name, params, body

    for line in &lines {
        if in_def.is_some() {
            if line == "}" {
                let (name, params, body) = in_def.take().unwrap();
                if words.contains_key(&name) {
                    return Err(format!("redefinition of word `{name}`"));
                }
                words.insert(name, WordDef { params, body });
            } else {
                if let Some((_, _, ref mut body)) = in_def {
                    body.push(line.trim_end_matches(';').trim().to_string());
                }
            }
            continue;
        }
        if let Some((name, params)) = parse_define_start(line) {
            in_def = Some((name, params, Vec::new()));
            continue;
        }
        body_lines.push(line.clone());
    }
    if in_def.is_some() {
        return Err("unterminated `define` block: missing `}`".to_string());
    }

    // Pass 2: expand word invocations and parse everything else.
    let mut result = CompileResult {
        words,
        ..Default::default()
    };
    for (lineno, line) in body_lines.iter().enumerate() {
        let expanded_lines = try_expand_word(line, &result.words, 0)?;
        for expanded in expanded_lines {
            let cmd = parse_line(&expanded)
                .map_err(|e| format!("line {}: {}", lineno + 1, e))?;
            if let Command::CreateMark { id_hint, style, .. } = &cmd {
                if let Some(h) = id_hint {
                    // id_hint is a convenience name; marks are keyed by auto-incremented
                    // MarkId, so duplicate hints just overwrite the map entry.
                    result.mark_ids.insert(h.clone(), MarkId(0));
                }
                let _ = style;
            }
            result.commands.push(cmd);
        }
    }
    Ok(result)
}

/// Parse `define name(param1, param2, ...) {` — returns name and params.
/// Does not consume the body; the caller collects lines until `}`.
fn parse_define_start(line: &str) -> Option<(String, Vec<String>)> {
    let trimmed = line.trim();
    if !trimmed.starts_with("define ") {
        return None;
    }
    let rest = &trimmed[7..]; // "name(params) {"
    let (name, rest) = rest.split_once('(')?;
    let (params_str, _) = rest.split_once(')')?;
    let params: Vec<String> = params_str
        .trim()
        .split(',')
        .map(|p| p.trim().to_string())
        .filter(|p| !p.is_empty())
        .collect();
    Some((name.to_string(), params))
}

/// Apply compiled commands to a document.
pub fn apply(
    doc: &mut crate::kernel::Document,
    result: &CompileResult,
) -> Result<HashMap<String, MarkId>, String> {
    let mut id_map: HashMap<String, MarkId> = HashMap::new();
    for cmd in &result.commands {
        match cmd {
            Command::CreateMark {
                id_hint,
                op,
                style,
                layer,
                ..
            } => {
                let mut sm = StyledMark::new(op.clone());
                sm.style = *style;
                sm.layer = layer.clone();
                let id = doc.add_mark_to(sm, layer.as_deref());
                if let Some(hint) = id_hint {
                    id_map.insert(hint.clone(), id);
                }
            }
            Command::CreateLayer { name, z_index } => {
                let mut layer = Layer::new(name.clone());
                layer.z_index = *z_index;
                doc.add_layer(layer);
            }
            Command::CreateFrame { id, x, y, w, h } => {
                doc.add_frame(crate::kernel::document::Frame::new(id.clone(), *x, *y, *w, *h));
            }
            Command::CreateSequence { id, frame_refs: _ } => {
                doc.add_sequence(crate::kernel::document::Sequence::new(id.clone()));
            }
            Command::AddToLayer { .. } => {}
            Command::CreateGroup { .. } => {}
            Command::DefineWord { .. } => {} // expanded at compile time, no-op here
            Command::SetConstraint { constraint } => {
                doc.add_constraint(constraint.clone());
            }
        }
    }
    Ok(id_map)
}

// ── Parsing ────────────────────────────────────────────────────────────

fn strip_comment(line: &str) -> &str {
    match line.find('#') {
        Some(i) => &line[..i],
        None => line,
    }
}

struct Reader<'a> {
    toks: Vec<&'a str>,
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(line: &'a str) -> Self {
        Self {
            toks: line.split_whitespace().collect(),
            pos: 0,
        }
    }
    fn peek(&self) -> Option<&'a str> {
        self.toks.get(self.pos).copied()
    }
    fn next(&mut self) -> Option<&'a str> {
        let t = self.toks.get(self.pos).copied();
        if t.is_some() {
            self.pos += 1;
        }
        t
    }
    fn eat(&mut self, word: &str) -> bool {
        if self.peek().map(|t| t.eq_ignore_ascii_case(word)) == Some(true) {
            self.pos += 1;
            true
        } else {
            false
        }
    }
    fn require(&mut self, what: &str) -> Result<&'a str, String> {
        self.next().ok_or_else(|| format!("expected {what}"))
    }
}

fn parse_line(line: &str) -> Result<Command, String> {
    let mut r = Reader::new(line);
    let keyword = r.require("a command keyword")?.to_ascii_lowercase();

    // Document commands first (they take a name).
    match keyword.as_str() {
        "layer" => {
            let name = r.require("layer name")?.to_string();
            let mut z = 0.0;
            while let Some(key) = r.next() {
                match key.to_ascii_lowercase().as_str() {
                    "z" | "z_index" => z = parse_f32(r.require("z value")?)?,
                    other => return Err(format!("unknown layer key `{other}`")),
                }
            }
            return Ok(Command::CreateLayer { name, z_index: z });
        }
        "frame" | "panel" => {
            let id = r.require("frame name")?.to_string();
            let x = parse_coord_key(&mut r, "at")?;
            let (w, h) = parse_size_key(&mut r, "size")?;
            return Ok(Command::CreateFrame { id, x: x[0], y: x[1], w, h });
        }
        _ => {}
    }

    // Marks: <shape> <name> <keys...>
    let shape = keyword.as_str();
    let name = r
        .next()
        .ok_or_else(|| format!("`{shape}` needs a mark name"))?
        .to_string();

    let mut style = Style::default();
    style.opacity = 1.0;
    let mut layer: Option<String> = None;
    let mut op: Option<Op> = None;

    // Shape-specific parsing.
    match shape {
        "circle" | "ellipse" => {
            let mut center = [0.0f32, 0.0];
            let mut radius = [10.0f32, 10.0];
            let mut rotation = 0.0f32;
            while let Some(key) = r.next() {
                match key.to_ascii_lowercase().as_str() {
                    "at" => center = parse_point(r.require("x,y")?)?,
                    "radius" | "r" => {
                        let tok = r.require("radius")?;
                        if let Some((a, b)) = parse_pair(tok) {
                            radius = [a, b];
                        } else {
                            let v = parse_f32(tok)?;
                            radius = [v, v];
                        }
                    }
                    "rotation" | "rotate" => rotation = parse_f32(r.require("degrees")?)?,
                    "layer" => layer = Some(r.require("layer name")?.to_string()),
                    _ => parse_style_key(&mut r, key, &mut style)?,
                }
            }
            op = Some(Op::Ellipse {
                center,
                radius,
                rotation,
                color: style.color,
                width: style.width,
                brush: brush_name(style.brush),
                filled: style.fill.is_some(),
            });
        }
        "line" => {
            let mut from = [0.0f32, 0.0];
            let mut to = [0.0f32, 0.0];
            while let Some(key) = r.next() {
                match key.to_ascii_lowercase().as_str() {
                    "from" => from = parse_point(r.require("x,y")?)?,
                    "to" => to = parse_point(r.require("x,y")?)?,
                    "layer" => layer = Some(r.require("layer name")?.to_string()),
                    _ => parse_style_key(&mut r, key, &mut style)?,
                }
            }
            op = Some(Op::Line {
                from,
                to,
                color: style.color,
                width: style.width,
                brush: brush_name(style.brush),
                taper: style.taper,
            });
        }
        "polyline" | "polygon" => {
            let mut points: Vec<[f32; 2]> = Vec::new();
            let mut closed = shape == "polygon";
            while let Some(key) = r.next() {
                match key.to_ascii_lowercase().as_str() {
                    "through" | "over" | "points" => {
                        while let Some(tok) = r.peek() {
                            match parse_point(tok) {
                                Ok(p) => {
                                    points.push(p);
                                    r.next();
                                }
                                Err(_) => break,
                            }
                        }
                    }
                    "closed" => closed = true,
                    "open" => closed = false,
                    "layer" => layer = Some(r.require("layer name")?.to_string()),
                    _ => parse_style_key(&mut r, key, &mut style)?,
                }
            }
            op = Some(Op::Polyline {
                points,
                closed,
                color: style.color,
                width: style.width,
                brush: brush_name(style.brush),
                taper: style.taper,
                smooth: false,
            });
        }
        "bezier" | "curve" => {
            let mut p0 = [0.0f32, 0.0];
            let mut p1 = [0.0f32, 0.0];
            let mut p2 = [0.0f32, 0.0];
            let mut p3 = [0.0f32, 0.0];
            while let Some(key) = r.next() {
                match key.to_ascii_lowercase().as_str() {
                    "from" => p0 = parse_point(r.require("x,y")?)?,
                    "via" | "control" => {
                        p1 = parse_point(r.require("x1,y1")?)?;
                        p2 = parse_point(r.require("x2,y2")?)?;
                    }
                    "to" => p3 = parse_point(r.require("x,y")?)?,
                    "layer" => layer = Some(r.require("layer name")?.to_string()),
                    _ => parse_style_key(&mut r, key, &mut style)?,
                }
            }
            op = Some(Op::Bezier {
                p0,
                p1,
                p2,
                p3,
                color: style.color,
                width: style.width,
                brush: brush_name(style.brush),
                taper: style.taper,
            });
        }
        "arc" => {
            let mut center = [0.0f32, 0.0];
            let mut radius = 10.0f32;
            let mut start = 0.0f32;
            let mut end = 180.0f32;
            while let Some(key) = r.next() {
                match key.to_ascii_lowercase().as_str() {
                    "at" => center = parse_point(r.require("x,y")?)?,
                    "radius" | "r" => radius = parse_f32(r.require("radius")?)?,
                    "from" => start = parse_f32(r.require("start degrees")?)?,
                    "to" => end = parse_f32(r.require("end degrees")?)?,
                    "layer" => layer = Some(r.require("layer name")?.to_string()),
                    _ => parse_style_key(&mut r, key, &mut style)?,
                }
            }
            op = Some(Op::Arc {
                center,
                radius,
                start_deg: start,
                end_deg: end,
                color: style.color,
                width: style.width,
                taper: style.taper,
            });
        }
        "hatch" => {
            let mut polygon: Vec<[f32; 2]> = Vec::new();
            let mut angle = 45.0f32;
            let mut spacing = 6.0f32;
            let mut cross = false;
            while let Some(key) = r.next() {
                match key.to_ascii_lowercase().as_str() {
                    "over" | "through" | "points" => {
                        while let Some(tok) = r.peek() {
                            match parse_point(tok) {
                                Ok(p) => {
                                    polygon.push(p);
                                    r.next();
                                }
                                Err(_) => break,
                            }
                        }
                    }
                    "angle" => angle = parse_f32(r.require("degrees")?)?,
                    "spacing" => spacing = parse_f32(r.require("spacing")?)?,
                    "cross" => cross = true,
                    "layer" => layer = Some(r.require("layer name")?.to_string()),
                    _ => parse_style_key(&mut r, key, &mut style)?,
                }
            }
            op = Some(Op::Hatch {
                polygon,
                angle,
                spacing,
                color: style.color,
                width: style.width,
                jitter: style.jitter,
                cross,
            });
        }
        "stipple" | "dots" => {
            let mut polygon: Vec<[f32; 2]> = Vec::new();
            let mut spacing = 6.0f32;
            let mut dot = 1.2f32;
            while let Some(key) = r.next() {
                match key.to_ascii_lowercase().as_str() {
                    "over" | "through" | "points" => {
                        while let Some(tok) = r.peek() {
                            match parse_point(tok) {
                                Ok(p) => {
                                    polygon.push(p);
                                    r.next();
                                }
                                Err(_) => break,
                            }
                        }
                    }
                    "spacing" => spacing = parse_f32(r.require("spacing")?)?,
                    "radius" | "dot" => dot = parse_f32(r.require("dot radius")?)?,
                    "layer" => layer = Some(r.require("layer name")?.to_string()),
                    _ => parse_style_key(&mut r, key, &mut style)?,
                }
            }
            op = Some(Op::Stipple {
                polygon,
                spacing,
                radius: dot,
                color: style.color,
            });
        }
        "burst" | "impact" => {
            let mut center = [0.0f32, 0.0];
            let mut inner = 8.0f32;
            let mut outer = 60.0f32;
            let mut rays = 22usize;
            let mut jitter = 0.35f32;
            while let Some(key) = r.next() {
                match key.to_ascii_lowercase().as_str() {
                    "at" => center = parse_point(r.require("x,y")?)?,
                    "inner" => inner = parse_f32(r.require("inner")?)?,
                    "outer" => outer = parse_f32(r.require("outer")?)?,
                    "rays" => rays = parse_f32(r.require("rays")?)? as usize,
                    "jitter" => jitter = parse_f32(r.require("jitter")?)?,
                    "layer" => layer = Some(r.require("layer name")?.to_string()),
                    _ => parse_style_key(&mut r, key, &mut style)?,
                }
            }
            op = Some(Op::Burst {
                center,
                inner,
                outer,
                rays,
                width: style.width,
                color: style.color,
                jitter,
            });
        }
        "figure" | "body" => {
            let mut x = 0.0f32;
            let mut y = 0.0f32;
            let mut height = 180.0f32;
            let mut pose = "hero".to_string();
            let mut head_only = false;
            let mut flats = false;
            let mut construction = true;
            let mut ink = true;
            while let Some(key) = r.next() {
                match key.to_ascii_lowercase().as_str() {
                    "at" => {
                        let p = parse_point(r.require("x,y")?)?;
                        x = p[0];
                        y = p[1];
                    }
                    "height" | "h" => height = parse_f32(r.require("height")?)?,
                    "pose" => pose = r.require("pose")?.to_string(),
                    "head" | "head_only" => head_only = true,
                    "flats" => flats = true,
                    "construction" => construction = true,
                    "no_construction" => construction = false,
                    "noink" | "no_ink" => ink = false,
                    "layer" => layer = Some(r.require("layer name")?.to_string()),
                    _ => parse_style_key(&mut r, key, &mut style)?,
                }
            }
            if flats {
                op = Some(Op::FigureFlats {
                    x,
                    y,
                    height,
                    pose,
                    color: style.color,
                    legs_color: None,
                    lens_color: None,
                });
            } else {
                op = Some(Op::Figure {
                    x,
                    y,
                    height,
                    pose,
                    construction,
                    ink,
                    head_only,
                    color: style.color,
                    head_radius: None,
                });
            }
        }
        other => return Err(format!("unknown shape `{other}`")),
    }

    let op = op.ok_or_else(|| format!("`{shape}` did not produce a mark"))?;
    Ok(Command::CreateMark {
        id_hint: Some(name),
        op,
        style,
        layer,
        frame: None,
    })
}

fn parse_style_key(r: &mut Reader, key: &str, style: &mut Style) -> Result<(), String> {
    match key.to_ascii_lowercase().as_str() {
        "stroke" | "color" | "ink" => {
            let tok = r.require("color")?;
            style.color = parse_color(tok)?;
        }
        "fill" => {
            // `fill` alone means "fill with stroke color"; `fill red` sets color.
            match r.peek() {
                Some(tok) if !is_key(tok) => {
                    let tok = r.next().unwrap();
                    style.fill = Some(parse_color(tok)?);
                }
                _ => {
                    style.fill = Some(style.color);
                }
            }
        }
        "width" | "w" => style.width = parse_f32(r.require("width")?)?,
        "brush" => style.brush = parse_brush(r.require("brush name")?)?,
        "taper" => style.taper = parse_bool(r.require("true/false")?)?,
        "jitter" => style.jitter = parse_f32(r.require("jitter")?)?,
        "opacity" => style.opacity = parse_f32(r.require("opacity")?)?,
        other => return Err(format!("unknown key `{other}`")),
    }
    Ok(())
}

fn is_key(tok: &str) -> bool {
    matches!(
        tok.to_ascii_lowercase().as_str(),
        "stroke"
            | "color"
            | "ink"
            | "fill"
            | "width"
            | "w"
            | "brush"
            | "taper"
            | "jitter"
            | "opacity"
            | "layer"
            | "at"
            | "from"
            | "to"
            | "via"
            | "control"
            | "radius"
            | "r"
            | "rotation"
            | "rotate"
            | "angle"
            | "spacing"
            | "cross"
            | "closed"
            | "open"
            | "through"
            | "over"
            | "points"
            | "inner"
            | "outer"
            | "rays"
            | "pose"
            | "height"
            | "h"
            | "head"
            | "flats"
            | "construction"
            | "no_construction"
            | "noink"
            | "no_ink"
            | "dot"
    )
}

fn parse_coord_key(r: &mut Reader, key: &str) -> Result<[f32; 2], String> {
    if !r.eat(key) {
        return Err(format!("expected `{key} x,y`"));
    }
    parse_point(r.require("x,y")?)
}

fn parse_size_key(r: &mut Reader, key: &str) -> Result<(f32, f32), String> {
    if !r.eat(key) {
        return Err(format!("expected `{key} w,h`"));
    }
    let tok = r.require("w,h")?;
    parse_pair(tok).ok_or_else(|| format!("expected size as `w,h`, got `{tok}`"))
}

fn parse_pair(tok: &str) -> Option<(f32, f32)> {
    let (a, b) = tok.split_once(',')?;
    Some((a.parse().ok()?, b.parse().ok()?))
}

fn parse_point(tok: &str) -> Result<[f32; 2], String> {
    let (a, b) = tok
        .split_once(',')
        .ok_or_else(|| format!("expected point `x,y`, got `{tok}`"))?;
    let x = a
        .parse()
        .map_err(|_| format!("bad x in point `{tok}`"))?;
    let y = b
        .parse()
        .map_err(|_| format!("bad y in point `{tok}`"))?;
    Ok([x, y])
}

fn parse_f32(tok: &str) -> Result<f32, String> {
    tok.parse()
        .map_err(|_| format!("expected a number, got `{tok}`"))
}

fn parse_bool(tok: &str) -> Result<bool, String> {
    match tok.to_ascii_lowercase().as_str() {
        "true" | "yes" | "on" | "1" => Ok(true),
        "false" | "no" | "off" | "0" => Ok(false),
        other => Err(format!("expected true/false, got `{other}`")),
    }
}

fn parse_brush(tok: &str) -> Result<crate::stroke::BrushType, String> {
    use crate::stroke::BrushType;
    match tok.to_ascii_lowercase().as_str() {
        "ink" | "pen" => Ok(BrushType::Ink),
        "pencil" | "graphite" => Ok(BrushType::Pencil),
        "marker" | "felt" => Ok(BrushType::Marker),
        "airbrush" | "soft" => Ok(BrushType::Airbrush),
        "round" => Ok(BrushType::Round),
        "flat" => Ok(BrushType::Flat),
        "chisel" => Ok(BrushType::Chisel),
        "gpen" | "g-pen" => Ok(BrushType::GPen),
        "mapping" | "mapping-pen" => Ok(BrushType::MappingPen),
        "textured" => Ok(BrushType::Textured),
        other => Err(format!("unknown brush `{other}`")),
    }
}

fn brush_name(b: crate::stroke::BrushType) -> String {
    use crate::stroke::BrushType;
    match b {
        BrushType::Ink => "ink",
        BrushType::Pencil => "pencil",
        BrushType::Marker => "marker",
        BrushType::Airbrush => "airbrush",
        BrushType::Round => "round",
        BrushType::Flat => "flat",
        BrushType::Chisel => "chisel",
        BrushType::GPen => "gpen",
        BrushType::MappingPen => "mapping",
        BrushType::Textured => "textured",
    }
    .to_string()
}

/// Parse a color: named swatch or `#rrggbb`.
pub fn parse_color(tok: &str) -> Result<[f32; 4], String> {
    let t = tok.trim();
    if let Some(hex) = t.strip_prefix('#') {
        if hex.len() == 6 {
            let r = u8::from_str_radix(&hex[0..2], 16).map_err(|_| "bad hex")?;
            let g = u8::from_str_radix(&hex[2..4], 16).map_err(|_| "bad hex")?;
            let b = u8::from_str_radix(&hex[4..6], 16).map_err(|_| "bad hex")?;
            return Ok([r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0]);
        }
    }
    Ok(match t.to_ascii_lowercase().as_str() {
        "ink" | "black" => [0.07, 0.09, 0.12, 1.0],
        "red" => [0.86, 0.15, 0.15, 1.0],
        "blue" => [0.22, 0.45, 0.85, 1.0],
        "construction" | "guide" => [0.52, 0.64, 0.86, 0.55],
        "paper" | "cream" => [0.984, 0.98, 0.965, 1.0],
        "white" => [1.0, 1.0, 1.0, 1.0],
        "grey" | "gray" => [0.5, 0.5, 0.5, 1.0],
        other => return Err(format!("unknown color `{other}`")),
    })
}

/// A composed opening study for the drawing language: construction guides,
/// ink passes, tone hatching and an impact effect. It deliberately exercises
/// the whole pipeline so the canvas shows real kernel geometry on launch.
pub const DEMO_SCRIPT: &str = r#"# Solemn4D — constructive diagram study (thin-lens explainer)
# Demonstrates `define word` as an extensible ontology: the same primitive
# set draws comics, diagrams, and explainers.
layer guides z 0
layer ink z 10
layer tone z 5

# ── reusable ontology ──────────────────────────────────────────────
define lens(cx, cy, r) {
    ellipse rim at cx,cy radius r,r stroke ink width 2.2 layer ink;
    ellipse inner at cx,cy radius 65,65 stroke blue width 1.2 layer ink;
}

# ── optical axis ───────────────────────────────────────────────────
line axis from 100,360 to 900,360 stroke ink width 1.4 layer ink

# ── object (arrow on left) ─────────────────────────────────────────
line shaft_l from 200,300 to 200,420 stroke ink width 1.8 layer ink
line head1a from 200,420 to 194,416 stroke ink width 1.8 layer ink
line head1b from 200,420 to 194,424 stroke ink width 1.8 layer ink

# ── lens at center (via `define word`) ─────────────────────────────
lens 500 360 90

# ── focal points ───────────────────────────────────────────────────
line focal1a from 340,352 to 340,368 stroke ink width 1.6 layer ink
line focal1b from 336,360 to 344,360 stroke ink width 1.6 layer ink
line focal2a from 660,352 to 660,368 stroke ink width 1.6 layer ink
line focal2b from 656,360 to 664,360 stroke ink width 1.6 layer ink

# ── rays through lens ──────────────────────────────────────────────
line ray1 from 200,420 to 500,360 stroke ink width 1.0 layer ink
line ray2 from 500,360 to 800,300 stroke ink width 1.0 layer ink

# ── image (arrow on right, inverted) ───────────────────────────────
line shaft_r from 800,300 to 800,420 stroke ink width 1.8 layer ink
line head2a from 800,420 to 794,416 stroke ink width 1.8 layer ink
line head2b from 800,420 to 794,424 stroke ink width 1.8 layer ink

# ── tone hatching behind lens ──────────────────────────────────────
hatch shadow over 420,300 580,300 580,420 420,420 stroke ink width 0.9 angle 45 spacing 6 layer tone
"#;

// ── Word expansion ───────────────────────────────────────────────────

/// Try to expand `line` if its first token matches a defined word.
/// Returns zero or more expanded lines (a word invocation can expand to
/// multiple body lines). `depth` guards against infinite recursion.
fn try_expand_word(
    line: &str,
    words: &HashMap<String, WordDef>,
    depth: usize,
) -> Result<Vec<String>, String> {
    if depth > 10 {
        return Err("word expansion recursion too deep".to_string());
    }
    let first_tok = line.split_whitespace().next().unwrap_or("");
    let def = match words.get(first_tok) {
        Some(d) => d,
        None => return Ok(vec![line.to_string()]),
    };

    // Remaining tokens are positional arguments.
    let args: Vec<&str> = line.split_whitespace().skip(1).collect();
    if args.len() != def.params.len() {
        return Err(format!(
            "word `{first_tok}` expects {} args, got {}",
            def.params.len(),
            args.len()
        ));
    }

    let mut subs: HashMap<&str, &str> = HashMap::new();
    for (p, a) in def.params.iter().zip(args.iter()) {
        subs.insert(p.as_str(), *a);
    }

    let mut expanded_lines = Vec::new();
    for body_line in &def.body {
        let subbed = substitute_params(body_line, &subs);
        // Recurse in case the body itself invokes another word.
        expanded_lines.extend(try_expand_word(&subbed, words, depth + 1)?);
    }
    Ok(expanded_lines)
}

/// Replace whole-word occurrences of each param name with its value.
fn substitute_params(line: &str, subs: &HashMap<&str, &str>) -> String {
    // Sort by length descending so longer names match first (avoid `r` eating `red`).
    let mut pairs: Vec<(&str, &str)> = subs.iter().map(|(k, v)| (*k, *v)).collect();
    pairs.sort_by(|a, b| b.0.len().cmp(&a.0.len()));

    let mut out = line.to_string();
    for (name, val) in &pairs {
        // Word-boundary aware replacement: replace `name` only when not
        // adjacent to alphanumeric or underscore.
        out = replace_word(&out, name, val);
    }
    out
}

fn replace_word(s: &str, target: &str, replacement: &str) -> String {
    let mut result = String::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        if s[i..].starts_with(target) {
            let before = i > 0 && is_word_char(s.as_bytes()[i - 1]);
            let after = i + target.len() < s.len() && is_word_char(s.as_bytes()[i + target.len()]);
            if !before && !after {
                result.push_str(replacement);
                i += target.len();
                continue;
            }
        }
        result.push(s.as_bytes()[i] as char);
        i += 1;
    }
    result
}

fn is_word_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kernel::Document;
    use crate::kernel::document::ComponentType;

    #[test]
    fn parses_a_scene() {
        let script = r#"
            circle head at 100,100 radius 40
            line brow from 70,80 to 130,76 stroke red width 2
            hatch shadow over 0,0 60,0 60,60 0,60 angle 45 spacing 5
            figure hero at 300,420 height 200 pose hero flats
        "#;
        let doc = crate::kernel::Document::new();
        let out = compile(script, &doc).unwrap();
        assert_eq!(out.mark_count(), 4);
    }

    #[test]
    fn demo_script_compiles() {
        let doc = crate::kernel::Document::new();
        let out = compile(DEMO_SCRIPT, &doc).expect("demo script must compile");
        assert!(out.mark_count() >= 15, "demo should be a full study");
    }

    #[test]
    fn senses_report_works() {
        let mut doc = Document::new();
        let script = r#"
            circle head at 100,100 radius 40
            line brow from 70,80 to 130,76 stroke red width 2
            ellipse body at 100,150 radius 30,50 stroke ink width 2
        "#;
        let out = compile(script, &doc).unwrap();
        apply(&mut doc, &out).unwrap();
        let report = doc.senses_report();
        assert_eq!(report.total_marks, 3);
        assert!(report.total_strokes_estimate > 0);
        assert!(report.page_bbox.is_some());
        assert_eq!(report.layers.len(), 1);
        assert_eq!(report.layers[0].name, "default");
        assert_eq!(report.layers[0].mark_count, 3);
    }

    #[test]
    fn save_and_load_roundtrip() {
        use std::fs;
        let mut doc = Document::new();
        let script = r#"
            ellipse sun at 200,200 radius 50 stroke red width 3
        "#;
        let out = compile(script, &doc).unwrap();
        apply(&mut doc, &out).unwrap();
        let path = "C:\\Users\\PRAISE\\AppData\\Local\\Temp\\opencode\\test_senses.solemn";
        doc.save(path).unwrap();
        let loaded = Document::load(path).unwrap();
        assert_eq!(loaded.marks.len(), doc.marks.len());
        let _ = fs::remove_file(path);
    }

    #[test]
    fn rejects_unknown_shape() {
        let doc = crate::kernel::Document::new();
        assert!(compile("banana x at 0,0", &doc).is_err());
    }

    #[test]
    fn defines_and_expands_word() {
        let script = r#"
            define eye(cx, cy, r) {
                ellipse iris at cx,cy radius r,r stroke ink width 2;
                ellipse pupil at cx,cy radius r,r stroke ink width 1.5;
            }
            eye 100 100 20
            eye 300 100 25
        "#;
        let doc = crate::kernel::Document::new();
        let out = compile(script, &doc).unwrap();
        assert_eq!(out.word_count(), 1);
        // 2 invocations × 2 marks each = 4 marks
        assert_eq!(out.mark_count(), 4);
    }

    #[test]
    fn rejects_undefined_word() {
        let doc = crate::kernel::Document::new();
        assert!(compile("nonexistent 100 100 20", &doc).is_err());
    }

    #[test]
    fn rejects_wrong_arg_count() {
        let script = r#"
            define eye(cx, cy, r) {
                ellipse iris at cx,cy radius r,r stroke ink width 2;
            }
            eye 100 100
        "#;
        let doc = crate::kernel::Document::new();
        assert!(compile(script, &doc).is_err());
    }

    #[test]
    fn word_in_body_invokes_another_word() {
        let script = r#"
            define dot(cx, cy, r) {
                ellipse mark at cx,cy radius r,r stroke ink width 1;
            }
            define pair(a_x, a_y, b_x, b_y) {
                dot a_x a_y 5;
                dot b_x b_y 5;
            }
            pair 100 100 200 200
        "#;
        let doc = crate::kernel::Document::new();
        let out = compile(script, &doc).unwrap();
        assert_eq!(out.word_count(), 2);
        // pair → 2 dot calls → 1 ellipse mark each = 2 marks
        assert_eq!(out.mark_count(), 2);
    }

    #[test]
    fn component_create_and_manage() {
        let mut doc = Document::new();
        doc.add_component("c1".to_string(), "head".to_string(), ComponentType::Head);
        doc.add_component("c2".to_string(), "body".to_string(), ComponentType::Body);

        assert_eq!(doc.components.len(), 2);
        assert!(doc.get_component("c1").is_some());
        assert!(doc.get_component_by_name("body").is_some());
        assert!(doc.get_component("nonexistent").is_none());
    }

    #[test]
    fn component_add_and_remove_mark() {
        let mut doc = Document::new();
        let script = r#"
            circle head at 100,100 radius 40
            ellipse body at 100,150 radius 30,50
        "#;
        let out = compile(script, &doc).unwrap();
        apply(&mut doc, &out).unwrap();

        let mark_ids: Vec<MarkId> = doc.marks.keys().copied().collect();
        assert_eq!(mark_ids.len(), 2);

        doc.add_component("c1".to_string(), "head".to_string(), ComponentType::Head);
        doc.add_mark_to_component("c1", mark_ids[0]);

        let comp = doc.get_component("c1").unwrap();
        assert_eq!(comp.mark_ids.len(), 1);
        assert_eq!(comp.mark_ids[0], mark_ids[0]);

        doc.remove_mark_from_component("c1", mark_ids[0]);
        let comp = doc.get_component("c1").unwrap();
        assert_eq!(comp.mark_ids.len(), 0);
    }

    #[test]
    fn component_scale_and_translate() {
        let mut doc = Document::new();
        let script = r#"
            ellipse head at 100,100 radius 40,40 stroke ink width 2
        "#;
        let out = compile(script, &doc).unwrap();
        apply(&mut doc, &out).unwrap();

        let mark_ids: Vec<MarkId> = doc.marks.keys().copied().collect();
        doc.add_component("c1".to_string(), "head".to_string(), ComponentType::Head);
        doc.add_mark_to_component("c1", mark_ids[0]);

        // Scale by 2x
        doc.scale_component("c1", 2.0);
        let comp = doc.get_component("c1").unwrap();
        assert_eq!(comp.scale, [2.0, 2.0]);

        // Translate by (10, 20)
        doc.translate_component("c1", 10.0, 20.0);
        let comp = doc.get_component("c1").unwrap();
        assert_eq!(comp.translate, [10.0, 20.0]);
    }

    #[test]
    fn component_group_by_proximity() {
        let mut doc = Document::new();
        // Two clusters of marks far apart
        let script = r#"
            ellipse a1 at 10,10 radius 5,5
            ellipse a2 at 15,10 radius 5,5
            ellipse b1 at 100,100 radius 5,5
            ellipse b2 at 105,100 radius 5,5
        "#;
        let out = compile(script, &doc).unwrap();
        apply(&mut doc, &out).unwrap();

        let count = doc.group_by_proximity(20.0, "cluster");
        assert_eq!(count, 2); // Two clusters: {a1,a2} and {b1,b2}
        assert_eq!(doc.components.len(), 2);

        // Verify each component has 2 marks
        for comp in &doc.components {
            assert_eq!(comp.mark_ids.len(), 2);
        }
    }

    #[test]
    fn component_group_by_containment() {
        let mut doc = Document::new();
        // Large ellipse with a small ellipse inside it
        let script = r#"
            ellipse outer at 100,100 radius 50,50
            ellipse inner at 100,100 radius 10,10
        "#;
        let out = compile(script, &doc).unwrap();
        apply(&mut doc, &out).unwrap();

        let count = doc.group_by_containment("group");
        assert_eq!(count, 1); // One component containing both
        let comp = doc.get_component("group_comp_0").unwrap();
        assert_eq!(comp.mark_ids.len(), 2);
    }

    #[test]
    fn component_save_load_roundtrip() {
        use std::fs;
        let mut doc = Document::new();
        doc.add_component("c1".to_string(), "head".to_string(), ComponentType::Head);
        doc.get_component_mut("c1").unwrap().mark_ids.push(MarkId(1));
        doc.get_component_mut("c1").unwrap().scale = [2.0, 2.0];

        let path = "C:\\Users\\PRAISE\\AppData\\Local\\Temp\\opencode\\test_component.solemn";
        doc.save(path).unwrap();
        let loaded = Document::load(path).unwrap();
        assert_eq!(loaded.components.len(), 1);
        assert_eq!(loaded.components[0].name, "head");
        assert_eq!(loaded.components[0].r#type, ComponentType::Head);
        assert_eq!(loaded.components[0].scale, [2.0, 2.0]);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn component_summary_works() {
        let mut doc = Document::new();
        doc.add_component("c1".to_string(), "head".to_string(), ComponentType::Head);
        doc.add_component("c2".to_string(), "body".to_string(), ComponentType::Body);

        let summary = doc.component_summary();
        assert_eq!(summary.len(), 2);
        assert_eq!(summary[0].0, "head");
        assert_eq!(summary[0].1, ComponentType::Head);
    }
}
