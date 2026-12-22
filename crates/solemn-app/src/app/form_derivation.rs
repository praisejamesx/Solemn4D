//! Form Derivation: the live Form → Project → Select → Hand pipeline.
//!
//! Evaluates an Ink form program into editable `Mark`s, supports live
//! `@param` sliders, hot reload, and object-level editing (select, drag
//! marks/knots, erase, undo).

use eframe::egui::{Pos2, Rect, Vec2};
use image::RgbaImage;
use serde::{Deserialize, Serialize};
use solemn_engine::construct::fieldlang::Backdrop;
use solemn_engine::construct::inklang::{
    parse_params, run_ink_stream, split_top_level, InkOpts, InkParam, InkSession,
};
use solemn_engine::construct::plate::{Plate, PLATE_VERSION};
use solemn_engine::construct::raster::rasterize_mark_into;
use solemn_engine::construct::{Mark, Path, Role, Segment, V2};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const FORM_W: f32 = 1190.0;
pub const FORM_H: f32 = 1400.0;

/// How a mark's path should be rebuilt from its knots after editing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathKind {
    ClosedLine,
    OpenLine,
    ClosedSpline,
    OpenSpline,
}

/// Active pointer interaction in Form Edit mode.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum FormDrag {
    #[default]
    None,
    Pan,
    Mark { mark: usize, start: V2 },
    Knot { mark: usize, knot: usize },
    Erase,
    /// Draw a hand stroke on the plate; on release it is appended to the Ink
    /// source as an ordinary `(gesture …)` form and re-evaluated.
    Brush,
}

/// Undo/redo snapshot of the derived mark set.
#[derive(Clone, Serialize, Deserialize)]
struct FormSnapshot {
    marks: Vec<Mark>,
    sel: Option<usize>,
    vis: [bool; 6],
    op: [f32; 6],
    order: [usize; 6],
    /// Structured live document state (forms + mark→form provenance).
    src: String,
    forms: Vec<LiveForm>,
    mark_form: Vec<u64>,
    next_form_id: u64,
}

/// One top-level Ink form in the live document. The id is stable for the
/// lifetime of the session and is the target of replace/erase/undo ops.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LiveForm {
    pub id: u64,
    pub src: String,
}

/// Structured live document: ordered forms, mark provenance, and the
/// persistent evaluation session. Text is a journal/export; this state is
/// what edits and rendering operate on.
#[derive(Default)]
struct LiveState {
    forms: Vec<LiveForm>,
    /// Parallel to `FormDerivation::marks`; 0 means untracked.
    mark_form: Vec<u64>,
    next_id: u64,
    session: Option<InkSession>,
    valid: bool,
}

/// Layer index: Flat=0, Construction=1, Hatch=2, Interior=3, Contour=4, Accent=5
pub fn layer_of(r: Role) -> usize {
    match r {
        Role::Flat => 0,
        Role::Construction => 1,
        Role::Hatch => 2,
        Role::Interior => 3,
        Role::Contour => 4,
        Role::Accent => 5,
    }
}

/// Read editable knots (segment endpoints) and the path kind back out of a path.
pub fn path_info(path: &Path) -> (PathKind, Vec<V2>) {
    let all_lines = path.segments.iter().all(|s| matches!(s, Segment::Line { .. }));
    let mut pts: Vec<V2> = Vec::new();
    for s in &path.segments {
        match s {
            Segment::Line { from, to } => {
                if pts.is_empty() {
                    pts.push(*from);
                }
                pts.push(*to);
            }
            Segment::Cubic { p0, p3, .. } => {
                if pts.is_empty() {
                    pts.push(*p0);
                }
                pts.push(*p3);
            }
        }
    }
    let closed = pts.len() >= 3
        && pts.first().unwrap().sub(*pts.last().unwrap()).len() < 0.75;
    if closed {
        pts.pop();
    }
    let kind = match (all_lines, closed) {
        (true, true) => PathKind::ClosedLine,
        (true, false) => PathKind::OpenLine,
        (false, true) => PathKind::ClosedSpline,
        (false, false) => PathKind::OpenSpline,
    };
    (kind, pts)
}

/// Rebuild a mark's path from edited knots, preserving its kind.
pub fn build_path(kind: PathKind, knots: &[V2]) -> Path {
    match kind {
        PathKind::OpenLine => {
            let mut p = Path::new();
            for w in knots.windows(2) {
                p.push(Segment::Line { from: w[0], to: w[1] });
            }
            p
        }
        PathKind::ClosedLine => Path::polygon(knots),
        PathKind::OpenSpline => Path::open_spline(knots),
        PathKind::ClosedSpline => Path::closed_spline(knots),
    }
}

/// Ink colour of a hand-drawn stroke (the plate's `ink`).
const HAND_INK: [f32; 4] = [0.078, 0.078, 0.102, 1.0];

/// Pen used for strokes drawn directly on the plate in FORM mode. Every
/// parameter is serialized into the `(gesture …)` form, so the Ink file —
/// not the app — owns the look.
fn hand_pen() -> solemn_engine::construct::pen::Pen {
    solemn_engine::construct::pen::Pen {
        width: 5.0,
        min_ratio: 0.22,
        aspect: 0.88,
        angle: 35f32.to_radians(),
        drift: 8f32.to_radians(),
        flow: 0.95,
        soft: 0.75,
        wobble: 0.10,
        dry: 0.02,
    }
}

fn point_in_poly(p: V2, poly: &[V2]) -> bool {
    let n = poly.len();
    if n < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = n - 1;
    for i in 0..n {
        let a = poly[i];
        let b = poly[j];
        if ((a.y > p.y) != (b.y > p.y))
            && (p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x)
        {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn dist_seg(p: V2, a: V2, b: V2) -> f32 {
    let ab = b.sub(a);
    let denom = ab.x * ab.x + ab.y * ab.y;
    let t = if denom < 1e-9 {
        0.0
    } else {
        ((p.x - a.x) * ab.x + (p.y - a.y) * ab.y) / denom
    }
    .clamp(0.0, 1.0);
    let dx = p.x - (a.x + ab.x * t);
    let dy = p.y - (a.y + ab.y * t);
    (dx * dx + dy * dy).sqrt()
}

fn flatten_path(path: &Path) -> Vec<V2> {
    let mut out = Vec::new();
    for s in &path.segments {
        match s {
            Segment::Line { from, .. } => out.push(*from),
            Segment::Cubic { .. } => {
                for k in 0..8 {
                    out.push(s.eval(k as f32 / 8.0));
                }
            }
        }
    }
    out
}

fn hit_mark(m: &Mark, p: V2, tol: f32) -> bool {
    if m.fill {
        let poly = flatten_path(&m.path);
        return point_in_poly(p, &poly);
    }
    let w = m.gesture.as_ref().map(|g| g.pen.width).unwrap_or(m.width.default);
    let t = tol.max(w * 0.55);
    let samples = m.path.sample_uniform(64);
    samples
        .windows(2)
        .any(|w2| dist_seg(p, w2[0].0, w2[1].0) <= t)
}

fn with_op(m: &Mark, op: f32) -> Mark {
    if (op - 1.0).abs() < 1e-4 {
        return m.clone();
    }
    let mut mm = m.clone();
    for k in 0..4 {
        mm.color[k] *= op;
    }
    mm
}

/// Pixel bounds of a mark (path + brush width), clamped to the plate.
fn mark_bounds(m: &Mark) -> (u32, u32, u32, u32) {
    let mut minx = f32::INFINITY;
    let mut miny = f32::INFINITY;
    let mut maxx = f32::NEG_INFINITY;
    let mut maxy = f32::NEG_INFINITY;
    let mut add = |p: V2| {
        minx = minx.min(p.x);
        miny = miny.min(p.y);
        maxx = maxx.max(p.x);
        maxy = maxy.max(p.y);
    };
    for s in &m.path.segments {
        match s {
            Segment::Line { from, to } => {
                add(*from);
                add(*to);
            }
            Segment::Cubic { .. } => {
                for k in 0..=8 {
                    add(s.eval(k as f32 / 8.0));
                }
            }
        }
    }
    if !minx.is_finite() {
        return (0, 0, 0, 0);
    }
    let width = if let Some(g) = &m.gesture {
        g.pen.width
    } else if let Some(b) = &m.brush {
        b.width
    } else {
        m.width.knots.iter().map(|k| k.1).fold(0.0f32, f32::max)
    };
    let pad = if m.fill { 2.0 } else { width * 0.5 + 3.0 };
    let x0 = (minx - pad).floor().clamp(0.0, IW as f32) as u32;
    let y0 = (miny - pad).floor().clamp(0.0, IH as f32) as u32;
    let x1 = (maxx + pad).ceil().clamp(0.0, IW as f32) as u32;
    let y1 = (maxy + pad).ceil().clamp(0.0, IH as f32) as u32;
    (x0, y0, x1, y1)
}

fn union_bounds(a: (u32, u32, u32, u32), b: (u32, u32, u32, u32)) -> (u32, u32, u32, u32) {
    if a.2 <= a.0 || a.3 <= a.1 {
        return b;
    }
    if b.2 <= b.0 || b.3 <= b.1 {
        return a;
    }
    (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3))
}

/// Composite the cached layer buffers into the final image over `rect`.
/// Layer buffers store marks with the current layer opacity already applied;
/// compositing is straight-alpha, matching `rasterize_mark_into`.
fn compose_region(
    dst: &mut RgbaImage,
    bg: &RgbaImage,
    layers: &[RgbaImage],
    order: &[usize; 6],
    vis: &[bool; 6],
    rect: (u32, u32, u32, u32),
) {
    let (x0, y0, x1, y1) = rect;
    let w = dst.width() as usize;
    if x0 >= x1 || y0 >= y1 || w == 0 {
        return;
    }
    let stride = w * 4;
    let bg_raw = bg.as_raw();
    let layer_raw: Vec<&[u8]> = layers.iter().map(|l| l.as_raw().as_slice()).collect();
    let dst_raw = dst.as_mut();
    for y in y0..y1 {
        let row = y as usize * stride;
        for x in x0..x1 {
            let i = row + x as usize * 4;
            let mut r = bg_raw[i] as f32;
            let mut g = bg_raw[i + 1] as f32;
            let mut b = bg_raw[i + 2] as f32;
            let mut a = bg_raw[i + 3] as f32 / 255.0;
            for li in 0..6 {
                let l = order[li];
                if !vis[l] {
                    continue;
                }
                let s = layer_raw[l];
                let sa = s[i + 3] as f32 / 255.0;
                if sa <= 0.0 {
                    continue;
                }
                let inv = a * (1.0 - sa);
                let oa = sa + inv;
                if oa <= 1e-6 {
                    continue;
                }
                r = (s[i] as f32 * sa + r * inv) / oa;
                g = (s[i + 1] as f32 * sa + g * inv) / oa;
                b = (s[i + 2] as f32 * sa + b * inv) / oa;
                a = oa;
            }
            dst_raw[i] = r.clamp(0.0, 255.0) as u8;
            dst_raw[i + 1] = g.clamp(0.0, 255.0) as u8;
            dst_raw[i + 2] = b.clamp(0.0, 255.0) as u8;
            dst_raw[i + 3] = (a * 255.0).clamp(0.0, 255.0) as u8;
        }
    }
}

const IW: u32 = FORM_W as u32;
const IH: u32 = FORM_H as u32;

/// Layer state handed to the background renderer.
#[derive(Clone, Copy)]
struct LayerState {
    vis: [bool; 6],
    op: [f32; 6],
    order: [usize; 6],
}

/// Messages sent from the evaluation worker to the UI thread.
enum EvalMsg {
    /// Incremental preview while the interpreter is still running.
    Preview { gen: u64, marks: Vec<Mark>, backdrop: Backdrop, img: RgbaImage },
    /// Final, role-ordered render of the completed derivation.
    Done { gen: u64, marks: Vec<Mark>, backdrop: Backdrop, img: RgbaImage, ms: f32, draft: bool },
    Failed { gen: u64, err: String, draft: bool },
}

/// Cheap fingerprint of a mark prefix, used to notice in-place transforms
/// (the lens rewrites every mark emitted before it).
fn marks_fingerprint(ms: &[Mark]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    let mut mix = |v: u64| {
        h ^= v;
        h = h.wrapping_mul(0x100000001b3);
    };
    for m in ms {
        mix(m.tau.to_bits() as u64);
        mix(layer_of(m.role) as u64);
        mix(m.fill as u64);
        mix(m.path.segments.len() as u64);
        for c in m.color {
            mix(c.to_bits() as u64);
        }
        if let Some(s) = m.path.segments.first() {
            let p = match s {
                Segment::Line { from, .. } => *from,
                Segment::Cubic { p0, .. } => *p0,
            };
            mix(p.x.to_bits() as u64);
            mix(p.y.to_bits() as u64);
        }
    }
    h
}

fn render_layered(marks: &[Mark], backdrop: &Backdrop, ls: &LayerState) -> RgbaImage {
    let mut img = RgbaImage::new(IW, IH);
    backdrop.paint(&mut img, 1.0, FORM_W, FORM_H, 1.0, 1.0);
    for li in 0..6 {
        let l = ls.order[li];
        if !ls.vis[l] {
            continue;
        }
        let op = ls.op[l];
        for m in marks {
            if layer_of(m.role) != l {
                continue;
            }
            if (op - 1.0).abs() < 1e-4 {
                rasterize_mark_into(m, &mut img);
            } else {
                rasterize_mark_into(&with_op(m, op), &mut img);
            }
        }
    }
    img
}

/// Background derivation: evaluate Ink (streaming marks as the interpreter
/// emits them), paint a live preview incrementally, then produce the final
/// role-ordered raster. Nothing here touches the UI thread.
fn eval_worker(
    gen: u64,
    src: String,
    ov: Vec<(String, f32)>,
    draft: bool,
    ls: LayerState,
    cancel: Arc<AtomicBool>,
    tx: Sender<EvalMsg>,
) {
    let t0 = Instant::now();
    let opts = InkOpts { draft, cancel: Some(cancel.clone()) };
    let mut img = RgbaImage::new(IW, IH);
    let mut painted = 0usize;
    let mut painted_fp: u64 = 0;
    let mut bg_done = false;
    let mut last_send = Instant::now() - Duration::from_millis(500);
    let res = run_ink_stream(&src, FORM_W, FORM_H, &ov, &opts, &mut |marks, bd| {
        // Only the draft pass streams previews; the full pass just produces
        // the final image so the canvas never drops back to a partial frame.
        if !draft || cancel.load(Ordering::Relaxed) {
            return;
        }
        // In-place transforms (lens) rewrite the already-painted prefix; if it
        // changed, restart the preview image from the backdrop.
        let prefix = painted.min(marks.len());
        let fp = marks_fingerprint(&marks[..prefix]);
        if marks.len() < painted || fp != painted_fp {
            img = RgbaImage::new(IW, IH);
            bd.paint(&mut img, 1.0, FORM_W, FORM_H, 1.0, 1.0);
            bg_done = true;
            painted = 0;
        } else if !bg_done {
            bd.paint(&mut img, 1.0, FORM_W, FORM_H, 1.0, 1.0);
            bg_done = true;
        }
        for m in &marks[painted..] {
            let l = layer_of(m.role);
            if ls.vis[l] {
                rasterize_mark_into(&with_op(m, ls.op[l]), &mut img);
            }
        }
        painted = marks.len();
        painted_fp = marks_fingerprint(marks);
        if last_send.elapsed() >= Duration::from_millis(45) {
            tx.send(EvalMsg::Preview {
                gen,
                marks: marks.to_vec(),
                backdrop: bd.clone(),
                img: img.clone(),
            })
            .ok();
            last_send = Instant::now();
        }
    });
    if cancel.load(Ordering::Relaxed) {
        return;
    }
    match res {
        Ok(prog) => {
            let ms = t0.elapsed().as_secs_f32() * 1000.0;
            let final_img = render_layered(&prog.marks, &prog.backdrop, &ls);
            if cancel.load(Ordering::Relaxed) {
                return;
            }
            tx.send(EvalMsg::Done {
                gen,
                marks: prog.marks,
                backdrop: prog.backdrop,
                img: final_img,
                ms,
                draft,
            })
            .ok();
        }
        Err(e) if e == "cancelled" => {}
        Err(e) => {
            tx.send(EvalMsg::Failed { gen, err: e, draft }).ok();
        }
    }
}

/// The live Form → Project → Select → Hand derivation state.
pub struct FormDerivation {
    // Source
    pub name: String,
    pub src: String,
    pub path: Option<String>,
    // Derived output
    pub marks: Vec<Mark>,
    pub backdrop: Backdrop,
    // Form @params with live slider values
    pub params: Vec<(InkParam, f32)>,
    pub params_dirty: bool,
    // Editing state
    pub sel: Option<usize>,
    pub vis: [bool; 6],
    pub op: [f32; 6],
    pub order: [usize; 6],
    pub drag: FormDrag,
    /// Points of the hand stroke currently being drawn in FORM mode:
    /// (form-page position, stylus pressure 0..1). Becomes Ink on release.
    pub hand_stroke: Vec<(V2, f32)>,
    /// Form-view zoom (1.0 = fit), with pan in screen px relative to fit.
    pub view_zoom: f32,
    pub view_pan: Vec2,
    // Structured live document (forms, provenance, persistent Ink session)
    live: LiveState,
    // Incremental raster cache: one RGBA buffer per role layer + backdrop.
    layers: Vec<RgbaImage>,
    bg: RgbaImage,
    layers_ok: bool,
    // History
    undo: Vec<FormSnapshot>,
    redo: Vec<FormSnapshot>,
    // Raster cache + GPU texture
    base: RgbaImage,
    img: RgbaImage,
    base_ok: bool,
    img_ok: bool,
    tex: Option<egui::TextureHandle>,
    tex_ok: bool,
    // Status
    pub status: String,
    pub error: Option<String>,
    pub eval_ms: f32,
    pub live_reload: bool,
    mtime: Option<std::time::SystemTime>,
    // Async live evaluation (worker thread: streaming preview → draft → full)
    eval_gen: u64,
    eval_rx: Option<Receiver<EvalMsg>>,
    eval_cancel: Option<Arc<AtomicBool>>,
    eval_busy: bool,
    eval_pending: Option<bool>,
    eval_want_full: bool,
    eval_dirty_at: Option<Instant>,
}

impl FormDerivation {
    /// An empty derivation: no source evaluated, default layer state.
    fn blank() -> Self {
        Self {
            name: String::new(),
            src: String::new(),
            path: None,
            marks: Vec::new(),
            backdrop: Backdrop::default(),
            params: Vec::new(),
            params_dirty: false,
            sel: None,
            vis: [true; 6],
            op: [1.0; 6],
            order: [0, 1, 2, 3, 4, 5],
            drag: FormDrag::default(),
            hand_stroke: Vec::new(),
            view_zoom: 1.0,
            view_pan: Vec2::ZERO,
            live: LiveState::default(),
            layers: (0..6).map(|_| RgbaImage::new(IW, IH)).collect(),
            bg: RgbaImage::new(IW, IH),
            layers_ok: false,
            undo: Vec::new(),
            redo: Vec::new(),
            base: RgbaImage::new(IW, IH),
            img: RgbaImage::new(IW, IH),
            base_ok: false,
            img_ok: false,
            tex: None,
            tex_ok: false,
            status: String::new(),
            error: None,
            eval_ms: 0.0,
            live_reload: true,
            mtime: None,
            eval_gen: 0,
            eval_rx: None,
            eval_cancel: None,
            eval_busy: false,
            eval_pending: None,
            eval_want_full: false,
            eval_dirty_at: None,
        }
    }

    pub fn new() -> Self {
        let mut s = Self::blank();
        // Read the Ink source from disk at runtime (SOLEMN_INK overrides the
        // path). No compile-time embedding: editing ink never rebuilds the app,
        // and `maybe_hot_reload` picks up every save.
        let path = std::env::var("SOLEMN_INK").unwrap_or_else(|_| "ink/head_form.ink".to_string());
        match std::fs::read_to_string(&path) {
            Ok(src) => s.load("FORM: HEAD", &src, Some(path)),
            Err(e) => {
                s.name = "FORM: HEAD".to_string();
                s.path = Some(path.clone());
                s.status = "NO SOURCE".to_string();
                s.error = Some(format!(
                    "cannot read {path}: {e} (run from the repo root or set SOLEMN_INK)"
                ));
            }
        }
        s
    }

    /// Snapshot the whole editable plate for project persistence: source,
    /// parameter values, derived marks (with manual edits) and layer state.
    pub fn to_plate(&self) -> Plate {
        Plate {
            version: PLATE_VERSION,
            name: self.name.clone(),
            src: self.src.clone(),
            params: self
                .params
                .iter()
                .map(|(p, v)| (p.name.clone(), *v))
                .collect(),
            marks: self.marks.clone(),
            backdrop: self.backdrop.clone(),
            vis: self.vis,
            op: self.op,
            order: self.order,
        }
    }

    /// Restore a saved plate exactly. Marks are used as saved (manual edits
    /// included) and are never re-evaluated; sliders are rebuilt from the
    /// source declarations and the saved values.
    pub fn from_plate(plate: &Plate) -> Self {
        let mut s = Self::blank();
        s.name = plate.name.clone();
        s.src = plate.src.clone();
        s.marks = plate.marks.clone();
        s.backdrop = plate.backdrop.clone();
        s.params = parse_params(&plate.src)
            .into_iter()
            .map(|p| {
                let v = plate
                    .params
                    .iter()
                    .find(|(n, _)| *n == p.name)
                    .map(|(_, v)| *v)
                    .unwrap_or(p.default);
                (p, v)
            })
            .collect();
        s.vis = plate.vis;
        s.op = plate.op;
        s.order = plate.order;
        s.sel = None;
        s.drag = FormDrag::default();
        s.undo.clear();
        s.redo.clear();
        s.live = LiveState::default();
        s.layers_ok = false;
        s.error = None;
        s.status = format!("{} MARKS · RESTORED", s.marks.len());
        s.invalidate_all();
        s
    }

    /// Replace the current derivation with a saved plate.
    pub fn restore_plate(&mut self, plate: &Plate) {
        *self = Self::from_plate(plate);
    }

    pub fn load(&mut self, name: &str, src: &str, path: Option<String>) {
        self.name = name.to_string();
        self.src = src.to_string();
        self.path = path;
        self.mtime = self
            .path
            .as_ref()
            .and_then(|p| std::fs::metadata(p).ok())
            .and_then(|m| m.modified().ok());
        self.params = parse_params(src)
            .into_iter()
            .map(|p| {
                let v = p.default;
                (p, v)
            })
            .collect();
        self.sel = None;
        self.undo.clear();
        self.redo.clear();
        self.vis = [true; 6];
        self.op = [1.0; 6];
        self.order = [0, 1, 2, 3, 4, 5];
        self.drag = FormDrag::default();
        self.hand_stroke.clear();
        self.live = LiveState::default();
        self.layers_ok = false;
        self.invalidate_all();
        self.error = None;
        self.mark_dirty();
    }

    fn layer_state(&self) -> LayerState {
        LayerState { vis: self.vis, op: self.op, order: self.order }
    }

    fn cancel_eval(&mut self) {
        if let Some(c) = &self.eval_cancel {
            c.store(true, Ordering::Relaxed);
        }
        self.eval_gen = self.eval_gen.wrapping_add(1);
        self.eval_rx = None;
        self.eval_busy = false;
        self.eval_pending = None;
    }

    /// Mark the source/params as changed: stream a draft derivation right away
    /// and schedule a full-quality pass once editing settles. Never blocks.
    pub fn mark_dirty(&mut self) {
        self.eval_dirty_at = Some(Instant::now());
        self.eval_want_full = true;
        self.eval_pending = Some(true);
    }

    fn spawn_eval(&mut self, draft: bool) {
        let gen = self.eval_gen.wrapping_add(1);
        self.eval_gen = gen;
        if let Some(c) = &self.eval_cancel {
            c.store(true, Ordering::Relaxed);
        }
        let cancel = Arc::new(AtomicBool::new(false));
        self.eval_cancel = Some(cancel.clone());
        let (tx, rx) = channel();
        self.eval_rx = Some(rx);
        self.eval_busy = true;
        self.error = None;
        if draft {
            self.status = "DERIVING…".to_string();
        }
        let ov: Vec<(String, f32)> = self
            .params
            .iter()
            .map(|(p, v)| (p.name.clone(), *v))
            .collect();
        let src = self.src.clone();
        let ls = self.layer_state();
        std::thread::spawn(move || eval_worker(gen, src, ov, draft, ls, cancel, tx));
    }

    /// Pump the evaluation worker and schedule draft/full passes. Call once
    /// per frame from the app update; never blocks the UI thread.
    pub fn tick(&mut self, ctx: &egui::Context) {
        let mut disconnected = false;
        if let Some(rx) = self.eval_rx.take() {
            loop {
                match rx.try_recv() {
                    Ok(msg) => self.apply_msg(msg),
                    Err(TryRecvError::Empty) => {
                        self.eval_rx = Some(rx);
                        break;
                    }
                    Err(TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
        }
        if disconnected {
            self.eval_busy = false;
        }
        if self.eval_busy {
            if self.eval_pending.is_some() {
                // A newer change arrived while the worker is busy: cancel it
                // so the queued pass starts promptly.
                if let Some(c) = &self.eval_cancel {
                    c.store(true, Ordering::Relaxed);
                }
            }
        } else if let Some(draft) = self.eval_pending.take() {
            self.spawn_eval(draft);
        } else if self.eval_want_full
            && self
                .eval_dirty_at
                .map(|t| t.elapsed() >= Duration::from_millis(260))
                .unwrap_or(false)
        {
            self.eval_want_full = false;
            self.spawn_eval(false);
        }
        if self.eval_busy || self.eval_pending.is_some() || self.eval_want_full || self.live_reload {
            ctx.request_repaint_after(Duration::from_millis(if self.eval_busy { 16 } else { 90 }));
        }
    }

    fn apply_msg(&mut self, msg: EvalMsg) {
        match msg {
            EvalMsg::Preview { gen, marks, backdrop, img } => {
                if gen != self.eval_gen {
                    return;
                }
                self.marks = marks;
                self.backdrop = backdrop;
                self.img = img;
                self.img_ok = true;
                self.base_ok = false;
                self.tex_ok = false;
                self.layers_ok = false;
                self.live.session = None;
                self.live.valid = false;
                self.sel = None;
            }
            EvalMsg::Done { gen, marks, backdrop, img, ms, draft } => {
                if gen != self.eval_gen {
                    return;
                }
                self.marks = marks;
                self.backdrop = backdrop;
                self.img = img;
                self.img_ok = true;
                self.base_ok = false;
                self.tex_ok = false;
                self.layers_ok = false;
                self.live.session = None;
                self.live.valid = false;
                self.eval_busy = false;
                self.sel = None;
                self.error = None;
                self.eval_ms = ms;
                self.status = format!(
                    "{}{} MARKS · {:.0} MS",
                    if draft { "DRAFT · " } else { "" },
                    self.marks.len(),
                    ms
                );
            }
            EvalMsg::Failed { gen, err, draft } => {
                if gen != self.eval_gen {
                    return;
                }
                self.eval_busy = false;
                if err == "cancelled" {
                    return;
                }
                self.status = format!("{}ERROR · {err}", if draft { "DRAFT · " } else { "" });
                self.error = Some(err);
            }
        }
    }

    fn snapshot(&self) -> FormSnapshot {
        FormSnapshot {
            marks: self.marks.clone(),
            sel: self.sel,
            vis: self.vis,
            op: self.op,
            order: self.order,
            src: self.src.clone(),
            forms: self.live.forms.clone(),
            mark_form: self.live.mark_form.clone(),
            next_form_id: self.live.next_id,
        }
    }

    fn restore(&mut self, s: FormSnapshot) {
        self.marks = s.marks;
        self.sel = s.sel;
        self.vis = s.vis;
        self.op = s.op;
        self.order = s.order;
        self.src = s.src;
        self.live = LiveState {
            forms: s.forms,
            mark_form: s.mark_form,
            next_id: s.next_form_id,
            session: None,
            valid: false,
        };
        self.layers_ok = false;
        self.drag = FormDrag::default();
        self.write_src();
        self.invalidate_all();
    }

    pub fn push_undo(&mut self) {
        self.base_ok = false;
        self.img_ok = false;
        if self.undo.len() >= 80 {
            self.undo.remove(0);
        }
        self.undo.push(self.snapshot());
        self.redo.clear();
    }

    pub fn invalidate_all(&mut self) {
        self.base_ok = false;
        self.img_ok = false;
        self.layers_ok = false;
    }

    /// Persist the structured form log to the watched `.ink` journal.
    fn write_src(&mut self) {
        if let Some(path) = &self.path {
            if std::fs::write(path, &self.src).is_ok() {
                self.mtime = std::fs::metadata(path).ok().and_then(|m| m.modified().ok());
            }
        }
    }

    fn regen_src(&mut self) {
        self.src = self
            .live
            .forms
            .iter()
            .map(|f| f.src.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        if !self.src.ends_with('\n') {
            self.src.push('\n');
        }
        self.write_src();
    }

    fn param_overrides(&self) -> Vec<(String, f32)> {
        self.params
            .iter()
            .map(|(p, v)| (p.name.clone(), *v))
            .collect()
    }

    /// Rebuild the structured live document from `src` if needed. This is the
    /// only place a full program pass runs on the live path; it happens once
    /// after load/undo and then per-form ops stay incremental.
    fn ensure_live(&mut self) -> Result<(), String> {
        if self.live.valid && self.live.session.is_some() {
            return Ok(());
        }
        let chunks = split_top_level(&self.src);
        let reuse = !self.live.forms.is_empty() && {
            let mut joined = self
                .live
                .forms
                .iter()
                .map(|f| f.src.as_str())
                .collect::<Vec<_>>()
                .join("\n");
            joined.push('\n');
            joined == self.src
        };
        let forms: Vec<LiveForm> = if reuse {
            self.live.forms.clone()
        } else {
            chunks
                .into_iter()
                .enumerate()
                .map(|(i, src)| LiveForm { id: i as u64 + 1, src })
                .collect()
        };
        let mut session =
            InkSession::new(FORM_W, FORM_H, &self.src, &self.param_overrides(), false);
        let mut mark_form: Vec<u64> = Vec::with_capacity(self.marks.len());
        for f in &forms {
            let out = session.eval_form(&f.src)?;
            if out.full_rewrite {
                return Err("form rewrites earlier marks; live provenance unavailable".into());
            }
            for _ in 0..out.marks.len() {
                mark_form.push(f.id);
            }
        }
        if session.total_marks() != self.marks.len() {
            // The session is the structured truth. Adopt its marks (this also
            // resolves draft/full mismatches from the async loader).
            self.marks = session.marks().to_vec();
            self.backdrop = session.backdrop().clone();
            self.invalidate_all();
        }
        self.live.forms = forms;
        self.live.next_id = if reuse {
            self.live.next_id
        } else {
            self.live.forms.last().map(|f| f.id + 1).unwrap_or(1)
        };
        self.live.mark_form = mark_form;
        self.live.session = Some(session);
        self.live.valid = true;
        Ok(())
    }

    // ── incremental raster cache ────────────────────────────────────────────

    /// Build per-layer buffers from the current mark list. Called once after a
    /// load or a non-incremental change; subsequent live ops draw only deltas.
    fn ensure_layers(&mut self) {
        if self.layers_ok {
            return;
        }
        if self.layers.len() != 6 {
            self.layers = (0..6).map(|_| RgbaImage::new(IW, IH)).collect();
        }
        for l in self.layers.iter_mut() {
            l.fill(0);
        }
        self.bg = RgbaImage::new(IW, IH);
        self.backdrop.paint(&mut self.bg, 1.0, FORM_W, FORM_H, 1.0, 1.0);
        for li in 0..6 {
            let l = self.order[li];
            if !self.vis[l] {
                continue;
            }
            let op = self.op[l];
            for m in &self.marks {
                if layer_of(m.role) == l {
                    rasterize_mark_into(&with_op(m, op), &mut self.layers[l]);
                }
            }
        }
        self.compose((0, 0, IW, IH));
        self.layers_ok = true;
        self.img_ok = true;
        self.tex_ok = false;
    }

    fn compose(&mut self, rect: (u32, u32, u32, u32)) {
        let order = self.order;
        let vis = self.vis;
        let bg = &self.bg;
        let layers = &self.layers;
        let dst = &mut self.img;
        compose_region(dst, bg, layers, &order, &vis, rect);
        self.img_ok = true;
        self.tex_ok = false;
    }

    fn draw_incremental(&mut self, new: &[Mark]) -> (u32, u32, u32, u32) {
        self.ensure_layers();
        let mut bb = (0, 0, 0, 0);
        for m in new {
            let l = layer_of(m.role);
            if !self.vis[l] {
                continue;
            }
            rasterize_mark_into(&with_op(m, self.op[l]), &mut self.layers[l]);
            bb = union_bounds(bb, mark_bounds(m));
        }
        if bb.2 > bb.0 && bb.3 > bb.1 {
            self.compose(bb);
        }
        bb
    }

    fn rebuild_layers_for(&mut self, layers: &[usize]) {
        self.ensure_layers();
        for &l in layers {
            self.layers[l].fill(0);
            if !self.vis[l] {
                continue;
            }
            let op = self.op[l];
            for m in &self.marks {
                if layer_of(m.role) == l {
                    rasterize_mark_into(&with_op(m, op), &mut self.layers[l]);
                }
            }
        }
    }

    /// Erase a form from the structured document and redraw only its dirty
    /// region. Returns (removed marks, form id).
    fn erase_form_inner(&mut self, id: u64) -> (usize, u64, (u32, u32, u32, u32)) {
        let mut removed = 0usize;
        let mut bb = (0, 0, 0, 0);
        let mut affected = [false; 6];
        let mut i = self.marks.len();
        while i > 0 {
            i -= 1;
            if self.live.mark_form.get(i).copied() == Some(id) {
                affected[layer_of(self.marks[i].role)] = true;
                bb = union_bounds(bb, mark_bounds(&self.marks[i]));
                self.marks.remove(i);
                self.live.mark_form.remove(i);
                removed += 1;
            }
        }
        self.live.forms.retain(|f| f.id != id);
        self.sel = None;
        self.live.session = None;
        self.live.valid = false;
        let layers: Vec<usize> = (0..6).filter(|&l| affected[l]).collect();
        if !layers.is_empty() {
            self.rebuild_layers_for(&layers);
        }
        if bb.2 > bb.0 && bb.3 > bb.1 {
            self.compose(bb);
        }
        (removed, id, bb)
    }

    // ── live Ink protocol ───────────────────────────────────────────────────

    pub fn ink_append(&mut self, src: &str) -> Result<Value, String> {
        let t0 = Instant::now();
        self.ensure_live()?;
        self.ensure_layers();
        let (out, backdrop, eval_us) = {
            let session = self.live.session.as_mut().ok_or("no live session")?;
            let out = session.eval_form(src)?;
            (out, session.backdrop().clone(), t0.elapsed().as_secs_f64() * 1e6)
        };
        self.push_undo();
        let id = self.live.next_id.max(1);
        self.live.next_id = id + 1;
        self.live.forms.push(LiveForm { id, src: src.trim().to_string() });
        let added = out.marks.len();
        if out.full_rewrite {
            self.marks = self.live.session.as_ref().map(|s| s.marks().to_vec()).unwrap_or_default();
            self.backdrop = backdrop;
            self.live.mark_form = vec![id; self.marks.len()];
            self.layers_ok = false;
            self.ensure_layers();
        } else {
            let start = self.marks.len();
            self.marks.extend(out.marks.iter().cloned());
            self.live.mark_form.extend(std::iter::repeat(id).take(added));
            let _ = start;
            if out.backdrop_changed {
                self.backdrop = backdrop;
                self.layers_ok = false;
                self.ensure_layers();
            } else if added > 0 {
                self.draw_incremental(&out.marks);
            }
        }
        self.regen_src();
        self.live.valid = true;
        self.sel = None;
        let total_us = t0.elapsed().as_secs_f64() * 1e6;
        self.eval_ms = total_us as f32 / 1000.0;
        self.status = format!(
            "LIVE F{id} +{added} · {} MARKS · {:.2} MS",
            self.marks.len(),
            total_us / 1000.0
        );
        self.error = None;
        Ok(json!({
            "ok": true,
            "id": id,
            "added": added,
            "total": self.marks.len(),
            "eval_us": eval_us.round() as u64,
            "total_us": total_us.round() as u64,
            "backdrop": out.backdrop_changed,
        }))
    }

    pub fn ink_replace(&mut self, id: u64, src: &str) -> Result<Value, String> {
        let t0 = Instant::now();
        self.ensure_live()?;
        self.ensure_layers();
        let form_idx = self
            .live
            .forms
            .iter()
            .position(|f| f.id == id)
            .ok_or_else(|| format!("no form {id}"))?;
        let (out, backdrop) = {
            let session = self.live.session.as_mut().ok_or("no live session")?;
            let out = session.eval_form(src)?;
            (out, session.backdrop().clone())
        };
        if out.full_rewrite {
            return Err("replacement rewrites earlier marks; use a full load".into());
        }
        self.push_undo();
        let mut positions: Vec<usize> = self
            .live
            .mark_form
            .iter()
            .enumerate()
            .filter(|(_, f)| **f == id)
            .map(|(i, _)| i)
            .collect();
        let first = positions.first().copied().unwrap_or(self.marks.len());
        let mut bb = (0, 0, 0, 0);
        let mut affected = [false; 6];
        for &i in positions.iter().rev() {
            affected[layer_of(self.marks[i].role)] = true;
            bb = union_bounds(bb, mark_bounds(&self.marks[i]));
            self.marks.remove(i);
            self.live.mark_form.remove(i);
        }
        let added = out.marks.len();
        let mut insert_at = first.min(self.marks.len());
        for m in out.marks {
            bb = union_bounds(bb, mark_bounds(&m));
            affected[layer_of(m.role)] = true;
            self.marks.insert(insert_at, m);
            self.live.mark_form.insert(insert_at, id);
            insert_at += 1;
        }
        positions.clear();
        self.live.forms[form_idx].src = src.trim().to_string();
        if out.backdrop_changed {
            self.backdrop = backdrop;
            self.layers_ok = false;
        }
        self.live.session = None;
        self.live.valid = false;
        let layers: Vec<usize> = (0..6).filter(|&l| affected[l]).collect();
        self.rebuild_layers_for(&layers);
        if bb.2 > bb.0 && bb.3 > bb.1 {
            self.compose(bb);
        }
        self.regen_src();
        self.sel = None;
        let total_us = t0.elapsed().as_secs_f64() * 1e6;
        self.eval_ms = total_us as f32 / 1000.0;
        self.status = format!("LIVE F{id} REPLACED · {} MARKS · {:.2} MS", self.marks.len(), total_us / 1000.0);
        Ok(json!({
            "ok": true,
            "id": id,
            "added": added,
            "total": self.marks.len(),
            "total_us": total_us.round() as u64,
        }))
    }

    pub fn ink_erase(&mut self, id: Option<u64>, mark: Option<usize>) -> Result<Value, String> {
        let t0 = Instant::now();
        self.ensure_live()?;
        self.ensure_layers();
        let form_id = if let Some(id) = id {
            id
        } else if let Some(i) = mark {
            let f = self.live.mark_form.get(i).copied().unwrap_or(0);
            if f == 0 {
                return Err(format!("mark {i} has no provenance"));
            }
            f
        } else {
            return Err("erase needs id or mark".into());
        };
        if !self.live.forms.iter().any(|f| f.id == form_id) {
            return Err(format!("no form {form_id}"));
        }
        self.push_undo();
        let (removed, _, _) = self.erase_form_inner(form_id);
        self.regen_src();
        let total_us = t0.elapsed().as_secs_f64() * 1e6;
        self.status = format!("LIVE F{form_id} ERASED −{removed} · {} MARKS · {:.2} MS", self.marks.len(), total_us / 1000.0);
        Ok(json!({
            "ok": true,
            "id": form_id,
            "removed": removed,
            "total": self.marks.len(),
            "total_us": total_us.round() as u64,
        }))
    }

    pub fn ink_state(&self) -> Value {
        json!({
            "ok": true,
            "marks": self.marks.len(),
            "forms": self.live.forms.len(),
            "valid": self.live.valid,
            "next_id": self.live.next_id,
            "last_ms": self.eval_ms,
            "path": self.path,
            "src_len": self.src.len(),
            "status": self.status,
            "error": self.error,
        })
    }

    pub fn ink_forms(&self) -> Value {
        json!({
            "ok": true,
            "forms": self.live.forms.iter().map(|f| json!({"id": f.id, "src": f.src})).collect::<Vec<_>>(),
        })
    }

    /// Write the current live plate raster to a PNG (full derivation page
    /// resolution). Used by `inkctl export` and for headless checking.
    pub fn ink_export(&mut self, path: Option<&str>) -> Result<Value, String> {
        let p = path.unwrap_or("export/live_form.png").to_string();
        self.refresh();
        if let Some(parent) = std::path::Path::new(&p).parent() {
            if !parent.as_os_str().is_empty() {
                let _ = std::fs::create_dir_all(parent);
            }
        }
        self.img
            .save(&p)
            .map_err(|e| format!("save {p}: {e}"))?;
        Ok(json!({
            "ok": true,
            "path": p,
            "marks": self.marks.len(),
            "w": IW,
            "h": IH,
        }))
    }

    // ── engine raster rendering ─────────────────────────────────────────────

    fn render_except(&self, skip: Option<usize>) -> RgbaImage {
        let mut img = RgbaImage::new(IW, IH);
        self.backdrop.paint(&mut img, 1.0, FORM_W, FORM_H, 1.0, 1.0);
        for li in 0..6 {
            let l = self.order[li];
            if !self.vis[l] {
                continue;
            }
            let op = self.op[l];
            for (i, m) in self.marks.iter().enumerate() {
                if Some(i) == skip || layer_of(m.role) != l {
                    continue;
                }
                let mm = with_op(m, op);
                rasterize_mark_into(&mm, &mut img);
            }
        }
        img
    }

    fn draw_one(&mut self, i: usize) {
        let Some(m) = self.marks.get(i).cloned() else {
            return;
        };
        let l = layer_of(m.role);
        if !self.vis[l] {
            return;
        }
        let mm = with_op(&m, self.op[l]);
        rasterize_mark_into(&mm, &mut self.img);
    }

    /// Synchronous raster for manual mark edits (worker images arrive with
    /// `img_ok` already set and skip this path).
    fn refresh(&mut self) {
        if self.img_ok {
            return;
        }
        if !self.base_ok {
            self.base = self.render_except(self.sel);
            self.base_ok = true;
        }
        self.img = self.base.clone();
        if let Some(i) = self.sel {
            self.draw_one(i);
        }
        self.img_ok = true;
        self.tex_ok = false;
    }

    fn upload(&mut self, ctx: &egui::Context) {
        if self.tex_ok {
            return;
        }
        let ci = egui::ColorImage::from_rgba_unmultiplied(
            [IW as usize, IH as usize],
            self.img.as_raw(),
        );
        match &mut self.tex {
            Some(t) => t.set(ci, egui::TextureOptions::LINEAR),
            None => {
                self.tex =
                    Some(ctx.load_texture("form_derivation_doc", ci, egui::TextureOptions::LINEAR))
            }
        }
        self.tex_ok = true;
    }

    /// Ensure the raster is up to date and return its GPU texture.
    pub fn texture(&mut self, ctx: &egui::Context) -> Option<&egui::TextureHandle> {
        self.refresh();
        self.upload(ctx);
        self.tex.as_ref()
    }

    /// Append the in-progress hand stroke to the Ink source as an ordinary
    /// `(gesture …)` form under the `; @hand` section, write the source back
    /// to its file, and schedule re-evaluation. Returns the appended form.
    pub fn commit_hand_stroke(&mut self) -> Option<String> {
        let raw = std::mem::take(&mut self.hand_stroke);
        if raw.len() < 2 {
            return None;
        }
        // Keep the source compact: drop points closer than 2.5 units, and cap
        // the knot count (the spline is smooth; 96 knots already read as one
        // continuous pull).
        let mut thin: Vec<(V2, f32)> = Vec::with_capacity(raw.len());
        for (p, pr) in raw {
            if thin.last().map(|(l, _)| l.sub(p).len() >= 2.5).unwrap_or(true) {
                thin.push((p, pr));
            }
        }
        if thin.len() > 96 {
            let step = (thin.len() - 1) as f32 / 95.0;
            let last = *thin.last().unwrap();
            let mut sampled: Vec<(V2, f32)> = (0..96)
                .map(|i| thin[((i as f32 * step).round() as usize).min(thin.len() - 1)])
                .collect();
            *sampled.last_mut().unwrap() = last;
            thin = sampled;
        }
        if thin.len() < 2 {
            return None;
        }
        // Pressure envelope: arclength-normalized knots from the actual
        // stylus pressure (mouse = uniform falloff). Capped at 48 knots.
        let mut total = 0.0f32;
        for w in thin.windows(2) {
            total += w[0].0.sub(w[1].0).len();
        }
        let mut knots: Vec<(f32, f32)> = if total > 0.0 {
            let mut acc = 0.0f32;
            let mut out: Vec<(f32, f32)> = Vec::with_capacity(thin.len());
            for (i, (_, pr)) in thin.iter().enumerate() {
                if i > 0 {
                    acc += thin[i - 1].0.sub(thin[i].0).len();
                }
                out.push((acc / total, *pr));
            }
            out
        } else {
            Vec::new()
        };
        if knots.len() > 48 {
            let step = (knots.len() - 1) as f32 / 47.0;
            knots = (0..48)
                .map(|i| knots[((i as f32 * step).round() as usize).min(knots.len() - 1)])
                .collect();
        }
        if knots.first().map(|(t, _)| *t).unwrap_or(1.0) > 0.01 {
            let p = knots[0].1.min(0.6);
            knots.insert(0, (0.0, p));
        }
        if knots.last().map(|(t, _)| *t).unwrap_or(0.99) < 0.99 {
            let p = knots.last().unwrap().1;
            knots.push((1.0, p));
        }
        let pts: Vec<V2> = thin.iter().map(|(p, _)| *p).collect();
        let m = Mark::gesture(
            Path::open_spline(&pts),
            hand_pen(),
            knots,
            HAND_INK,
            Role::Contour,
            0.9,
            0,
        );
        let line = solemn_engine::construct::inkout::mark_to_ink(&m)?;
        // Live path: evaluate this one form in the persistent session, append
        // its mark(s), draw only the new geometry, and journal the source.
        if let Err(e) = self.ink_append(&line) {
            self.error = Some(e);
            return None;
        }
        self.status = "HAND → INK LIVE".to_string();
        Some(line)
    }

    pub fn undo(&mut self) {
        if let Some(s) = self.undo.pop() {
            let cur = self.snapshot();
            self.redo.push(cur);
            self.restore(s);
        }
    }

    pub fn redo(&mut self) {
        if let Some(s) = self.redo.pop() {
            let cur = self.snapshot();
            self.undo.push(cur);
            self.restore(s);
        }
    }

    pub fn erase_index(&mut self, i: usize) {
        if i >= self.marks.len() {
            return;
        }
        // Persist the erase through form provenance when possible. A form that
        // emits multiple marks is erased as a whole; live-authored forms emit
        // one mark each.
        if self.ensure_live().is_ok() {
            if let Err(e) = self.ink_erase(None, Some(i)) {
                self.error = Some(e);
            }
            return;
        }
        self.marks.remove(i);
        self.live.mark_form.remove(i);
        self.sel = match self.sel {
            Some(s) if s == i => None,
            Some(s) if s > i => Some(s - 1),
            x => x,
        };
        self.invalidate_all();
    }

    /// Clear the canvas at the source level: blank the watched Ink file,
    /// drop the derived marks, and re-derive the paper backdrop. The canvas,
    /// IR, and source stay consistent, so a hot reload cannot resurrect the
    /// old drawing.
    pub fn clear_canvas(&mut self) {
        let blank = "; canvas cleared\n(vgrad 0.00 #f8f4ec 0.55 #f4efe5 1.00 #ece5d8)\n";
        self.marks.clear();
        self.sel = None;
        self.drag = FormDrag::default();
        self.hand_stroke.clear();
        self.undo.clear();
        self.redo.clear();
        self.src = blank.to_string();
        self.params.clear();
        self.error = None;
        self.live = LiveState::default();
        self.layers_ok = false;
        self.invalidate_all();
        if let Some(path) = self.path.clone() {
            if std::fs::write(&path, blank).is_ok() {
                self.mtime = std::fs::metadata(&path).ok().and_then(|m| m.modified().ok());
            }
        }
        self.status = "CLEARED".to_string();
        self.mark_dirty();
    }

    /// Delete the selected derived mark. This is an immediate plate edit; a
    /// later source reload re-derives from Ink until mark→form provenance
    /// lands and the deletion can be written back to the source form.
    /// Mark the composite raster stale without touching the layer cache:
    /// the selected mark is drawn over the cached base, so moving it only
    /// needs a re-composite, not a rebuild.
    pub fn invalidate_img(&mut self) {
        self.img_ok = false;
    }

    /// After an in-place mark edit (drag or knot move), persist it by
    /// rewriting its owning form in the journal. Only single-mark forms are
    /// rewritten; generator forms (`map`, multi-mark passes) keep their edit
    /// in memory. Undo is not pushed here: the drag already snapshotted.
    pub fn persist_mark_edit(&mut self, i: usize) -> bool {
        if self.ensure_live().is_err() {
            return false;
        }
        let Some(&form_id) = self.live.mark_form.get(i) else {
            return false;
        };
        let count = self.live.mark_form.iter().filter(|&&f| f == form_id).count();
        if count != 1 {
            return false;
        }
        let Some(m) = self.marks.get(i) else {
            return false;
        };
        let Some(line) = solemn_engine::construct::inkout::mark_to_ink(m) else {
            return false;
        };
        let Some(f) = self.live.forms.iter_mut().find(|f| f.id == form_id) else {
            return false;
        };
        f.src = line;
        self.live.session = None;
        self.live.valid = false;
        self.regen_src();
        self.status = format!("LIVE F{form_id} REWRITTEN · EDIT PERSISTED");
        true
    }

    pub fn delete_selected(&mut self) {
        let Some(i) = self.sel else {
            return;
        };
        if self.ensure_live().is_ok() {
            if let Err(e) = self.ink_erase(None, Some(i)) {
                self.error = Some(e);
            }
            return;
        }
        self.push_undo();
        self.erase_index(i);
        self.invalidate_all();
        self.status = "MARK DELETED".to_string();
    }

    pub fn maybe_hot_reload(&mut self) {
        if !self.live_reload {
            return;
        }
        let Some(path) = self.path.clone() else {
            return;
        };
        let Ok(md) = std::fs::metadata(&path) else {
            return;
        };
        let Ok(mt) = md.modified() else {
            return;
        };
        if self.mtime.is_some() && self.mtime != Some(mt) {
            self.mtime = Some(mt);
            if let Ok(src) = std::fs::read_to_string(&path) {
                if src != self.src {
                    self.src = src;
                    let old = std::mem::take(&mut self.params);
                    let fresh = parse_params(&self.src);
                    self.params = fresh
                        .into_iter()
                        .map(|p| {
                            let prev = old
                                .iter()
                                .find(|(o, _)| o.name == p.name)
                                .map(|(_, v)| *v);
                            let v = prev.unwrap_or(p.default);
                            (p, v)
                        })
                        .collect();
                    self.error = None;
                    self.status = "RELOADED · DERIVING…".to_string();
                    self.mark_dirty();
                }
            }
        }
    }

    /// Screen-space transform of the plate inside a UI rect: (scale, origin).
    /// `view_zoom` is relative to fit-to-view; `view_pan` is in screen px.
    pub fn viewport_transform(&self, ui_rect: Rect) -> (f32, Pos2) {
        let fit = (ui_rect.width() / FORM_W).min(ui_rect.height() / FORM_H);
        let scale = fit * self.view_zoom;
        let ox = ui_rect.min.x + (ui_rect.width() - FORM_W * scale) * 0.5 + self.view_pan.x;
        let oy = ui_rect.min.y + (ui_rect.height() - FORM_H * scale) * 0.5 + self.view_pan.y;
        (scale, Pos2::new(ox, oy))
    }

    /// Zoom the form view around `cursor` without moving the form point under
    /// the cursor.
    pub fn zoom_at(&mut self, factor: f32, cursor: Pos2, ui_rect: Rect) {
        let (s0, o0) = self.viewport_transform(ui_rect);
        let fx = (cursor.x - o0.x) / s0;
        let fy = (cursor.y - o0.y) / s0;
        self.view_zoom = (self.view_zoom * factor).clamp(0.05, 20.0);
        let fit = (ui_rect.width() / FORM_W).min(ui_rect.height() / FORM_H);
        let s1 = fit * self.view_zoom;
        let ox1 = cursor.x - fx * s1;
        let oy1 = cursor.y - fy * s1;
        self.view_pan.x = ox1 - ui_rect.min.x - (ui_rect.width() - FORM_W * s1) * 0.5;
        self.view_pan.y = oy1 - ui_rect.min.y - (ui_rect.height() - FORM_H * s1) * 0.5;
    }

    /// Reset the form view to fit-to-window.
    pub fn fit_view(&mut self) {
        self.view_zoom = 1.0;
        self.view_pan = Vec2::ZERO;
    }

    /// Convert a screen position into form-page coordinates.
    pub fn screen_to_form_page(&self, ui_rect: Rect, screen: Pos2) -> V2 {
        let (scale, o) = self.viewport_transform(ui_rect);
        V2::new((screen.x - o.x) / scale, (screen.y - o.y) / scale)
    }

    /// The form page rect letterboxed inside a UI rect.
    pub fn page_rect_in_ui(&self, ui_rect: Rect) -> Rect {
        let (scale, o) = self.viewport_transform(ui_rect);
        Rect::from_min_size(
            o,
            egui::vec2(FORM_W * scale, FORM_H * scale),
        )
    }

    /// Screen-pixels-per-form-unit inside a UI rect.
    pub fn page_scale(&self, ui_rect: Rect) -> f32 {
        let (scale, _) = self.viewport_transform(ui_rect);
        scale
    }

    /// Topmost visible mark under a form-page point.
    pub fn hit(&self, p: V2, tol: f32) -> Option<usize> {
        for li in (0..6).rev() {
            let l = self.order[li];
            if !self.vis[l] {
                continue;
            }
            for i in (0..self.marks.len()).rev() {
                let m = &self.marks[i];
                if layer_of(m.role) != l {
                    continue;
                }
                if hit_mark(m, p, tol) {
                    return Some(i);
                }
            }
        }
        None
    }

    /// Nearest knot of the selected mark to a form-page point.
    pub fn knot_near(&self, p: V2, tol: f32) -> Option<(usize, usize)> {
        let mark_idx = self.sel?;
        let m = self.marks.get(mark_idx)?;
        let (_, knots) = path_info(&m.path);
        let mut best: Option<usize> = None;
        let mut bd = tol;
        for (k, kn) in knots.iter().enumerate() {
            let d = kn.sub(p).len();
            if d < bd {
                bd = d;
                best = Some(k);
            }
        }
        best.map(|k| (mark_idx, k))
    }
}

impl Default for FormDerivation {
    fn default() -> Self {
        Self::new()
    }
}
