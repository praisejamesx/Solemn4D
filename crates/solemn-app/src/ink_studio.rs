//! INK STUDIO — the Solemn4D editing mode.
//!
//! The studio evaluates an Ink program (the engine's live vector language) to
//! editable `Mark`s, rasterizes them at page resolution and lets you edit the
//! marks themselves:
//!
//!   * select a mark, drag its spline knots, drag the whole mark
//!   * edit the nib (width, min-ratio, aspect, angle, drift, flow, soft,
//!     wobble, dry) and the pressure envelope curve
//!   * role layers: visibility, opacity, draw order
//!   * eraser, delete, undo / redo
//!   * auto sliders for every `; @param` an Ink program declares (the form
//!     head re-derives live when yaw / pitch / jaw change)
//!   * live reload: edit the `.ink` file on disk and the plate re-renders
//!   * export a 2x plate PNG
//!
//! Nothing here is specific to any picture; it is the surface for the Ink
//! language.

use eframe::egui::{self, Color32, FontFamily, FontId, PointerButton, Pos2, Rect, Rounding, Sense, Stroke, Vec2};
use image::RgbaImage;
use std::time::SystemTime;
use std::fs;

use serde::{Serialize, Deserialize};

use solemn_engine::construct::fieldlang::{scale_mark, Backdrop};
use solemn_engine::construct::inklang::{parse_params, run_ink_with, InkParam};
use solemn_engine::construct::raster::rasterize_mark_into;
use solemn_engine::construct::{Mark, Path, Role, Segment, V2};

// ── page ─────────────────────────────────────────────────────────────────────
const W: f32 = 1190.0;
const H: f32 = 1400.0;
const IW: u32 = 1190;
const IH: u32 = 1400;

// ── palette: clean white, ink, one red ───────────────────────────────────────
const WHITE: Color32 = Color32::from_rgb(253, 253, 254);
const STAGE: Color32 = Color32::from_rgb(233, 231, 226);
const STAGE_DOT: Color32 = Color32::from_rgb(214, 211, 205);
const INK: Color32 = Color32::from_rgb(18, 18, 24);
const MUTED: Color32 = Color32::from_rgb(118, 118, 128);
const FAINT: Color32 = Color32::from_rgb(168, 168, 176);
const HAIR: Color32 = Color32::from_rgb(228, 228, 232);
const RED: Color32 = Color32::from_rgb(224, 36, 36);
const RED_DARK: Color32 = Color32::from_rgb(150, 20, 24);
const RED_SOFT: Color32 = Color32::from_rgb(255, 240, 239);

const LAYER_NAMES: [&str; 6] = ["FLAT", "CONSTRUCT", "HATCH", "INTERIOR", "CONTOUR", "ACCENT"];
const LAYER_DOTS: [Color32; 6] = [
    Color32::from_rgb(120, 120, 128),
    Color32::from_rgb(150, 170, 200),
    Color32::from_rgb(170, 160, 140),
    Color32::from_rgb(70, 80, 100),
    Color32::from_rgb(18, 18, 24),
    Color32::from_rgb(224, 36, 36),
];

const EMBED_PORTRAIT: (&str, &str, &str) = (
    "PORTRAIT STUDY",
    include_str!("../../../ink/portrait_study.ink"),
    "ink/portrait_study.ink",
);
const EMBED_HEAD: (&str, &str, &str) = (
    "FORM: HEAD",
    include_str!("../../../ink/head_form.ink"),
    "ink/head_form.ink",
);

#[derive(Clone, Copy, PartialEq, Eq)]
enum StudioTool {
    Select,
    Erase,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum PathKind {
    OpenLine,
    ClosedLine,
    OpenSpline,
    ClosedSpline,
}

#[derive(Clone)]
struct Snap {
    marks: Vec<Mark>,
    sel: Option<usize>,
    vis: [bool; 6],
    op: [f32; 6],
    order: [usize; 6],
}

#[derive(Clone)]
enum Drag {
    None,
    Pan,
    Mark {
        mark: usize,
        start: V2,
        knots: Vec<V2>,
        kind: PathKind,
    },
    Knot {
        mark: usize,
        idx: usize,
    },
    Erase,
}

pub struct InkStudio {
    name: String,
    path: Option<String>,
    src: String,
    marks: Vec<Mark>,
    backdrop: Backdrop,
    params: Vec<(InkParam, f32)>,
    sel: Option<usize>,
    vis: [bool; 6],
    op: [f32; 6],
    order: [usize; 6],
    tool: StudioTool,
    undo: Vec<Snap>,
    redo: Vec<Snap>,
    base: RgbaImage,
    img: RgbaImage,
    base_ok: bool,
    img_ok: bool,
    tex: Option<egui::TextureHandle>,
    tex_ok: bool,
    zoom: f32,
    pan: Vec2,
    fit_pending: bool,
    auto_fit: bool,
    last_canvas: Vec2,
    drag: Drag,
    curve_drag: Option<usize>,
    status: String,
    error: Option<String>,
    eval_ms: f32,
    live_reload: bool,
    mtime: Option<SystemTime>,
    frame: u64,
    open_path: String,
}

/// Serializable document format for Ink Studio.
#[derive(Serialize, Deserialize)]
struct StudioDoc {
    name: String,
    marks: Vec<Mark>,
    backdrop: Backdrop,
    sel: Option<usize>,
    vis: [bool; 6],
    op: [f32; 6],
    order: [usize; 6],
    zoom: f32,
    pan: [f32; 2],
}

fn layer_of(r: Role) -> usize {
    match r {
        Role::Flat => 0,
        Role::Construction => 1,
        Role::Hatch => 2,
        Role::Interior => 3,
        Role::Contour => 4,
        Role::Accent => 5,
    }
}

fn role_from_layer(l: usize) -> Role {
    match l {
        0 => Role::Flat,
        1 => Role::Construction,
        2 => Role::Hatch,
        3 => Role::Interior,
        4 => Role::Contour,
        _ => Role::Accent,
    }
}

/// Extract editable control knots from any mark path and classify how the path
/// should be rebuilt when a knot moves.
fn path_info(path: &Path) -> (PathKind, Vec<V2>) {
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
    let closed = pts.len() >= 3 && pts.first().unwrap().sub(*pts.last().unwrap()).len() < 0.75;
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

fn build_path(kind: PathKind, knots: &[V2]) -> Path {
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

fn flatten(m: &Mark) -> Vec<V2> {
    let mut out = Vec::new();
    for s in &m.path.segments {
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

fn point_in_poly(p: V2, poly: &[V2]) -> bool {
    let mut inside = false;
    let n = poly.len();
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
        (((p.x - a.x) * ab.x + (p.y - a.y) * ab.y) / denom).clamp(0.0, 1.0)
    };
    let dx = p.x - (a.x + ab.x * t);
    let dy = p.y - (a.y + ab.y * t);
    (dx * dx + dy * dy).sqrt()
}

/// Does mark `m` lie under page point `p`? Filled areas hit by containment,
/// strokes by distance to the traced trajectory (page-unit tolerance).
fn hit_mark(m: &Mark, p: V2, tol: f32) -> bool {
    if m.fill {
        let poly = flatten(m);
        if poly.len() < 3 {
            return false;
        }
        return point_in_poly(p, &poly);
    }
    let w = m.gesture.as_ref().map(|g| g.pen.width).unwrap_or(7.0);
    let t = tol.max(w * 0.55);
    let samples = m.path.sample_uniform(96);
    samples.windows(2).any(|w2| dist_seg(p, w2[0].0, w2[1].0) <= t)
}

/// Topmost mark under a page point, honoring layer order and visibility.
fn pick_mark(marks: &[Mark], vis: &[bool; 6], order: &[usize; 6], p: V2, tol: f32) -> Option<usize> {
    for li in (0..6).rev() {
        let l = order[li];
        if !vis[l] {
            continue;
        }
        for i in (0..marks.len()).rev() {
            let m = &marks[i];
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

fn with_op(m: &Mark, op: f32) -> Mark {
    let mut mm = m.clone();
    for k in 0..4 {
        mm.color[k] *= op;
    }
    mm
}

// ── HUD primitives ───────────────────────────────────────────────────────────

/// Chamfered plate: two opposite corners cut, tech-instrument style.
fn chamfer_pts(rect: Rect, cut: f32, flip: bool) -> Vec<Pos2> {
    let (l, t, r, b) = (rect.left(), rect.top(), rect.right(), rect.bottom());
    let c = cut.min(rect.width() * 0.45).min(rect.height() * 0.45);
    if flip {
        vec![
            egui::pos2(l, t),
            egui::pos2(r - c, t),
            egui::pos2(r, t + c),
            egui::pos2(r, b),
            egui::pos2(l + c, b),
            egui::pos2(l, b - c),
        ]
    } else {
        vec![
            egui::pos2(l + c, t),
            egui::pos2(r, t),
            egui::pos2(r, b - c),
            egui::pos2(r - c, b),
            egui::pos2(l, b),
            egui::pos2(l, t + c),
        ]
    }
}

fn plate(p: &egui::Painter, rect: Rect, fill: Color32, edge: Color32, cut: f32, flip: bool) {
    p.add(egui::Shape::convex_polygon(
        chamfer_pts(rect, cut, flip),
        fill,
        Stroke::NONE,
    ));
    let mut pts = chamfer_pts(rect, cut, flip);
    pts.push(pts[0]);
    p.add(egui::Shape::line(pts, Stroke::new(1.0, edge)));
}

/// Letter-spaced micro label, drawn glyph by glyph like the printed plates.
fn tracked(p: &egui::Painter, pos: Pos2, text: &str, size: f32, color: Color32, track: f32) -> f32 {
    let font = FontId::new(size, FontFamily::Monospace);
    let mut x = pos.x;
    let gap = size * track;
    for ch in text.chars() {
        let s = ch.to_string();
        let w = p.layout_no_wrap(s, font.clone(), color).size().x;
        p.text(egui::pos2(x, pos.y), egui::Align2::LEFT_CENTER, ch.to_string(), font.clone(), color);
        x += w + gap;
    }
    x - gap - pos.x
}

fn tracked_w(p: &egui::Painter, text: &str, size: f32, track: f32) -> f32 {
    let font = FontId::new(size, FontFamily::Monospace);
    let mut w = 0.0;
    for ch in text.chars() {
        w += p.layout_no_wrap(ch.to_string(), font.clone(), WHITE).size().x + size * track;
    }
    (w - size * track).max(0.0)
}

fn brackets(p: &egui::Painter, rect: Rect, len: f32, color: Color32) {
    let s = Stroke::new(1.5, color);
    let (l, t, r, b) = (rect.left(), rect.top(), rect.right(), rect.bottom());
    for (c, dx, dy) in [(egui::pos2(l, t), 1.0, 1.0), (egui::pos2(r, t), -1.0, 1.0), (egui::pos2(l, b), 1.0, -1.0), (egui::pos2(r, b), -1.0, -1.0)] {
        p.line_segment([c, egui::pos2(c.x + dx * len, c.y)], s);
        p.line_segment([c, egui::pos2(c.x, c.y + dy * len)], s);
    }
}

fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

fn section(ui: &mut egui::Ui, title: &str) {
    ui.add_space(10.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 20.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(Rect::from_min_size(rect.min, egui::vec2(5.0, 20.0)), Rounding::ZERO, RED);
    let w = tracked(p, egui::pos2(rect.left() + 13.0, rect.center().y), title, 10.0, INK, 0.18);
    let x0 = rect.left() + 13.0 + w + 10.0;
    if x0 < rect.right() - 4.0 {
        p.line_segment([egui::pos2(x0, rect.center().y), egui::pos2(rect.right(), rect.center().y)], Stroke::new(1.0, HAIR));
        p.circle_filled(egui::pos2(rect.right(), rect.center().y), 2.0, RED);
    }
    ui.add_space(2.0);
}

fn body_label(ui: &mut egui::Ui, text: &str, color: Color32) {
    ui.label(egui::RichText::new(text).size(9.0).font(mono(9.0)).color(color));
}

fn hint(ui: &mut egui::Ui, text: &str) {
    ui.add_space(2.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 15.0), Sense::hover());
    tracked(ui.painter(), egui::pos2(rect.left(), rect.center().y), text, 8.5, MUTED, 0.08);
}

fn studio_button(ui: &mut egui::Ui, label: &str, danger: bool) -> egui::Response {
    let w = tracked_w(ui.painter(), label, 9.0, 0.14) + 26.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w.max(54.0), 26.0), Sense::click());
    let hot = resp.hovered();
    let (fill, edge, txt) = if danger {
        if hot {
            (RED_DARK, RED_DARK, Color32::WHITE)
        } else {
            (RED, RED, Color32::WHITE)
        }
    } else if hot {
        (RED_SOFT, RED, RED_DARK)
    } else {
        (WHITE, Color32::from_rgb(204, 204, 210), INK)
    };
    plate(ui.painter(), rect, fill, edge, 7.0, false);
    let tw = tracked_w(ui.painter(), label, 9.0, 0.14);
    tracked(ui.painter(), egui::pos2(rect.center().x - tw * 0.5, rect.center().y), label, 9.0, txt, 0.14);
    if hot {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    }
}

fn style_controls(ui: &mut egui::Ui, slider_w: f32) {
    let v = ui.visuals_mut();
    v.override_text_color = Some(INK);
    v.selection.bg_fill = RED;
    v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
    v.extreme_bg_color = Color32::from_rgb(238, 237, 234);
    v.widgets.inactive.bg_fill = WHITE;
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, INK);
    v.widgets.hovered.bg_fill = RED_SOFT;
    v.widgets.hovered.fg_stroke = Stroke::new(1.5, RED);
    v.widgets.active.bg_fill = RED_SOFT;
    v.widgets.active.fg_stroke = Stroke::new(1.5, RED_DARK);
    v.widgets.open.bg_fill = WHITE;
    ui.spacing_mut().item_spacing = egui::vec2(6.0, 5.0);
    ui.spacing_mut().slider_width = slider_w;
    ui.spacing_mut().interact_size.y = 18.0;
    ui.spacing_mut().button_padding = egui::vec2(4.0, 2.0);
}

// ── studio ───────────────────────────────────────────────────────────────────

impl InkStudio {
    pub fn new() -> Self {
        let mut s = Self {
            name: String::new(),
            path: None,
            src: String::new(),
            marks: Vec::new(),
            backdrop: Backdrop::default(),
            params: Vec::new(),
            sel: None,
            vis: [true; 6],
            op: [1.0; 6],
            order: [0, 1, 2, 3, 4, 5],
            tool: StudioTool::Select,
            undo: Vec::new(),
            redo: Vec::new(),
            base: RgbaImage::new(IW, IH),
            img: RgbaImage::new(IW, IH),
            base_ok: false,
            img_ok: false,
            tex: None,
            tex_ok: false,
            zoom: 0.4,
            pan: Vec2::ZERO,
            fit_pending: true,
            auto_fit: true,
            last_canvas: Vec2::ZERO,
            drag: Drag::None,
            curve_drag: None,
            status: String::new(),
            error: None,
            eval_ms: 0.0,
            live_reload: true,
            mtime: None,
            frame: 0,
            open_path: String::new(),
        };
        s.load(EMBED_PORTRAIT.0, EMBED_PORTRAIT.1, Some(EMBED_PORTRAIT.2.to_string()));
        s
    }

    fn load(&mut self, name: &str, src: &str, path: Option<String>) {
        self.name = name.to_string();
        self.src = src.to_string();
        self.path = path;
        self.mtime = self.path.as_ref().and_then(|p| std::fs::metadata(p).ok()).and_then(|m| m.modified().ok());
        self.params = parse_params(src).into_iter().map(|p| { let v = p.default; (p, v) }).collect();
        self.sel = None;
        self.undo.clear();
        self.redo.clear();
        self.vis = [true; 6];
        self.op = [1.0; 6];
        self.order = [0, 1, 2, 3, 4, 5];
        self.drag = Drag::None;
        self.fit_pending = true;
        self.auto_fit = true;
        self.eval();
    }

    fn eval(&mut self) {
        let ov: Vec<(String, f32)> = self.params.iter().map(|(p, v)| (p.name.clone(), *v)).collect();
        let t = std::time::Instant::now();
        match run_ink_with(&self.src, W, H, &ov) {
            Ok(prog) => {
                self.marks = prog.marks;
                self.backdrop = prog.backdrop;
                self.sel = None;
                self.error = None;
                self.base_ok = false;
                self.img_ok = false;
                self.eval_ms = t.elapsed().as_secs_f32() * 1000.0;
                self.status = format!("{} MARKS · {:.0} MS", self.marks.len(), self.eval_ms);
            }
            Err(e) => {
                self.status = format!("ERROR · {e}");
                self.error = Some(e);
            }
        }
    }

    fn load_path(&mut self, path: &str) {
        let p = path.trim();
        if p.is_empty() {
            return;
        }
        match std::fs::read_to_string(p) {
            Ok(src) => {
                let stem = std::path::Path::new(p)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("INK")
                    .to_uppercase()
                    .replace('_', " ");
                self.load(&stem, &src, Some(p.to_string()));
            }
            Err(e) => {
                self.error = Some(format!("cannot read {p}: {e}"));
                self.status = format!("LOAD FAILED · {p}");
            }
        }
    }

    fn maybe_hot_reload(&mut self) {
        if !self.live_reload {
            return;
        }
        let Some(path) = self.path.clone() else { return };
        let Ok(md) = std::fs::metadata(&path) else { return };
        let Ok(mt) = md.modified() else { return };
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
                            let prev = old.iter().find(|(o, _)| o.name == p.name).map(|(_, v)| *v);
                            let v = prev.unwrap_or(p.default);
                            (p, v)
                        })
                        .collect();
                    self.eval();
                    if let Some(err) = &self.error {
                        let e = err.clone();
                        self.status = format!("RELOAD ERROR · {e}");
                    } else {
                        self.status = format!("RELOADED · {}", self.status);
                    }
                }
            }
        }
    }

    // ── image pipeline ───────────────────────────────────────────────────────

    fn render_except(&self, skip: Option<usize>) -> RgbaImage {
        let mut img = RgbaImage::new(IW, IH);
        self.backdrop.paint(&mut img, 1.0, W, H, 1.0, 1.0);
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
        let Some(m) = self.marks.get(i) else { return };
        let l = layer_of(m.role);
        if !self.vis[l] {
            return;
        }
        let mm = with_op(m, self.op[l]);
        rasterize_mark_into(&mm, &mut self.img);
    }

    fn refresh(&mut self) {
        if !self.base_ok {
            self.base = self.render_except(self.sel);
            self.base_ok = true;
            self.img_ok = false;
        }
        if !self.img_ok {
            self.img = self.base.clone();
            if let Some(i) = self.sel {
                self.draw_one(i);
            }
            self.img_ok = true;
            self.tex_ok = false;
        }
    }

    fn upload(&mut self, ctx: &egui::Context) {
        if self.tex_ok {
            return;
        }
        let ci = egui::ColorImage::from_rgba_unmultiplied([IW as usize, IH as usize], self.img.as_raw());
        match &mut self.tex {
            Some(t) => t.set(ci, egui::TextureOptions::LINEAR),
            None => self.tex = Some(ctx.load_texture("ink_studio_doc", ci, egui::TextureOptions::LINEAR)),
        }
        self.tex_ok = true;
    }

    fn invalidate_all(&mut self) {
        self.base_ok = false;
        self.img_ok = false;
    }

    // ── history ──────────────────────────────────────────────────────────────

    fn snap(&self) -> Snap {
        Snap { marks: self.marks.clone(), sel: self.sel, vis: self.vis, op: self.op, order: self.order }
    }

    fn push_undo(&mut self) {
        if self.undo.len() >= 80 {
            self.undo.remove(0);
        }
        let s = self.snap();
        self.undo.push(s);
        self.redo.clear();
    }

    fn restore(&mut self, s: Snap) {
        self.marks = s.marks;
        self.sel = s.sel;
        self.vis = s.vis;
        self.op = s.op;
        self.order = s.order;
        self.drag = Drag::None;
        self.invalidate_all();
    }

    fn undo(&mut self) {
        if let Some(s) = self.undo.pop() {
            let cur = self.snap();
            self.redo.push(cur);
            self.restore(s);
        }
    }

    fn redo(&mut self) {
        if let Some(s) = self.redo.pop() {
            let cur = self.snap();
            self.undo.push(cur);
            self.restore(s);
        }
    }

    fn set_sel(&mut self, s: Option<usize>) {
        if self.sel != s {
            self.sel = s;
            self.invalidate_all();
        }
    }

    /// Remove mark `i` (with history already pushed by the caller).
    fn erase_index(&mut self, i: usize) {
        if i >= self.marks.len() {
            return;
        }
        self.marks.remove(i);
        self.sel = match self.sel {
            Some(s) if s == i => None,
            Some(s) if s > i => Some(s - 1),
            x => x,
        };
        self.invalidate_all();
    }

    // ── picking ──────────────────────────────────────────────────────────────

    fn hit(&self, p: V2, tol: f32) -> Option<usize> {
        pick_mark(&self.marks, &self.vis, &self.order, p, tol)
    }

    // ── view mapping ─────────────────────────────────────────────────────────

    fn page_to_screen(&self, rect: Rect, p: V2) -> Pos2 {
        rect.center() + self.pan + egui::vec2((p.x - W * 0.5) * self.zoom, (p.y - H * 0.5) * self.zoom)
    }

    fn screen_to_page(&self, rect: Rect, s: Pos2) -> V2 {
        let d = s - rect.center() - self.pan;
        V2::new(W * 0.5 + d.x / self.zoom, H * 0.5 + d.y / self.zoom)
    }

    fn knot_near(&self, rect: Rect, i: usize, pointer: Pos2) -> Option<usize> {
        let m = self.marks.get(i)?;
        let (_, knots) = path_info(&m.path);
        let mut best = None;
        let mut bd = 10.0f32;
        for (k, kn) in knots.iter().enumerate() {
            let d = self.page_to_screen(rect, *kn).distance(pointer);
            if d < bd {
                bd = d;
                best = Some(k);
            }
        }
        best
    }

    // ── frame ────────────────────────────────────────────────────────────────

    pub fn ui(&mut self, ctx: &egui::Context) -> bool {
        self.frame = self.frame.wrapping_add(1);
        if self.frame % 24 == 0 {
            self.maybe_hot_reload();
        }

        // Composite + upload first so the frame paints the freshest pixels.
        self.refresh();
        self.upload(ctx);

        // Keyboard.
        let typing = ctx.wants_keyboard_input();
        let (undo_k, redo_k, del_k, esc_k, tool_v, tool_e, fit_k) = ctx.input(|i| {
            let cmd = i.modifiers.command;
            (
                !typing && cmd && !i.modifiers.shift && i.key_pressed(egui::Key::Z),
                !typing && ((cmd && i.modifiers.shift && i.key_pressed(egui::Key::Z)) || (cmd && i.key_pressed(egui::Key::Y))),
                !typing && (i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace)),
                !typing && i.key_pressed(egui::Key::Escape),
                !typing && i.key_pressed(egui::Key::V),
                !typing && i.key_pressed(egui::Key::E),
                !typing && i.key_pressed(egui::Key::F),
            )
        });
        let mut exit = false;
        if undo_k {
            self.undo();
        }
        if redo_k {
            self.redo();
        }
        if tool_v {
            self.tool = StudioTool::Select;
        }
        if tool_e {
            self.tool = StudioTool::Erase;
        }
        if fit_k {
            self.fit_pending = true;
            self.auto_fit = true;
        }
        if del_k {
            if let Some(i) = self.sel {
                self.push_undo();
                self.erase_index(i);
            }
        }
        if esc_k {
            if self.drag_is_none() && self.sel.is_some() {
                self.set_sel(None);
            } else if self.drag_is_none() && self.curve_drag.is_none() {
                exit = true;
            }
        }

        let top = egui::TopBottomPanel::top("ink_top")
            .exact_height(46.0)
            .frame(egui::Frame::none().fill(WHITE))
            .show(ctx, |ui| self.top_ui(ui));
        if top.inner {
            exit = true;
        }

        let side_resp = egui::SidePanel::right("ink_side")
            .exact_width(312.0)
            .frame(egui::Frame::none().fill(WHITE))
            .show(ctx, |ui| self.side_ui(ui));

        let _ = egui::SidePanel::left("ink_rail")
            .exact_width(60.0)
            .frame(egui::Frame::none().fill(WHITE))
            .show(ctx, |ui| self.rail_ui(ui));

        let _ = egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(STAGE))
            .show(ctx, |ui| self.canvas_ui(ui));

        let _ = side_resp;

        if !self.img_ok || !self.drag_is_none() || self.fit_pending || self.curve_drag.is_some() {
            ctx.request_repaint();
        }
        exit
    }

    fn drag_is_none(&self) -> bool {
        matches!(self.drag, Drag::None)
    }

    // ── top strip ────────────────────────────────────────────────────────────

    fn top_ui(&mut self, ui: &mut egui::Ui) -> bool {
        let rect = ui.available_rect_before_wrap();
        let p = ui.painter().clone();
        p.rect_filled(rect, Rounding::ZERO, WHITE);
        p.line_segment([egui::pos2(rect.left(), rect.bottom() - 0.5), egui::pos2(rect.right(), rect.bottom() - 0.5)], Stroke::new(1.0, HAIR));

        // Brand block: red chamfered slab.
        let brand = Rect::from_min_size(rect.min, egui::vec2(112.0, rect.height() - 1.0));
        plate(&p, brand, RED, RED, 12.0, false);
        tracked(&p, egui::pos2(brand.left() + 14.0, brand.center().y - 7.0), "SOLEMN 4D", 12.0, Color32::WHITE, 0.16);
        tracked(&p, egui::pos2(brand.left() + 14.0, brand.center().y + 8.0), "INK STUDIO  /", 8.0, Color32::from_rgb(255, 208, 206), 0.26);

        // Document identity.
        let doc_x = brand.right() + 18.0;
        tracked(&p, egui::pos2(doc_x, rect.center().y - 6.0), &self.name, 11.0, INK, 0.20);
        tracked(&p, egui::pos2(doc_x, rect.center().y + 8.0), "LIVE VECTOR PLATE  //  INK → MARKS → HAND", 8.0, MUTED, 0.18);

        // Middle status cluster.
        let st_x = doc_x + 330.0;
        if st_x < rect.right() - 420.0 {
            let ok = self.error.is_none();
            p.circle_filled(egui::pos2(st_x, rect.center().y), 3.5, if ok { RED } else { Color32::from_rgb(200, 120, 0) });
            tracked(&p, egui::pos2(st_x + 11.0, rect.center().y - 6.0), &self.status, 9.0, INK, 0.12);
            let n_sel = self.sel.map(|i| format!("SEL #{:03} · {} MARKS · UNDO {}", i, self.marks.len(), self.undo.len())).unwrap_or_else(|| format!("NO SELECTION · {} MARKS · UNDO {}", self.marks.len(), self.undo.len()));
            tracked(&p, egui::pos2(st_x + 11.0, rect.center().y + 7.0), &n_sel, 8.0, MUTED, 0.12);
        }

        // Right: live reload LED, zoom readout, exit plate.
        let exit_rect = Rect::from_min_size(egui::pos2(rect.right() - 118.0, rect.top() + 9.0), egui::vec2(104.0, 28.0));
        let exit_resp = ui.interact(exit_rect, ui.id().with("ink_exit"), Sense::click());
        let hot = exit_resp.hovered();
        plate(&p, exit_rect, if hot { RED_DARK } else { RED }, if hot { RED_DARK } else { RED }, 8.0, true);
        let ew = tracked_w(&p, "EXIT STUDIO", 9.0, 0.16);
        tracked(&p, egui::pos2(exit_rect.center().x - ew * 0.5, exit_rect.center().y), "EXIT STUDIO", 9.0, Color32::WHITE, 0.16);

        let zoom_txt = format!("{:.0}%", self.zoom * 100.0);
        tracked(&p, egui::pos2(exit_rect.left() - 70.0, rect.center().y), &zoom_txt, 10.0, INK, 0.14);
        tracked(&p, egui::pos2(exit_rect.left() - 118.0, rect.center().y), "ZOOM", 8.0, MUTED, 0.20);

        // Hot reload pulse.
        let lx = exit_rect.left() - 236.0;
        if lx > rect.left() + 360.0 {
            let pulse = if self.live_reload { 0.55 + 0.45 * ((self.frame as f32) * 0.08).sin() } else { 0.0 };
            p.circle_filled(egui::pos2(lx, rect.center().y), 3.0, if self.live_reload { Color32::from_rgba_unmultiplied(224, 36, 36, (120.0 + 135.0 * pulse) as u8) } else { FAINT });
            tracked(&p, egui::pos2(lx + 10.0, rect.center().y), if self.live_reload { "RELOAD ON" } else { "RELOAD OFF" }, 8.5, if self.live_reload { RED_DARK } else { MUTED }, 0.16);
        }

        exit_resp.clicked()
    }

    // ── left rail ────────────────────────────────────────────────────────────

    fn rail_ui(&mut self, ui: &mut egui::Ui) {
        let rect = ui.available_rect_before_wrap();
        let p = ui.painter().clone();
        p.rect_filled(rect, Rounding::ZERO, WHITE);
        p.line_segment([egui::pos2(rect.right() - 0.5, rect.top()), egui::pos2(rect.right() - 0.5, rect.bottom())], Stroke::new(1.0, HAIR));
        p.rect_filled(Rect::from_min_size(egui::pos2(rect.right() - 3.0, rect.top() + 14.0), egui::vec2(3.0, 46.0)), Rounding::ZERO, RED);

        let tiles = [("SELECT  [V]", 0u8), ("ERASE  [E]", 1), ("FIT  [F]", 2)];
        let mut y = rect.top() + 22.0;
        for (label, idx) in tiles {
            let t = Rect::from_center_size(egui::pos2(rect.center().x - 2.0, y + 21.0), egui::vec2(40.0, 42.0));
            let resp = ui.interact(t, ui.id().with(("rail", idx)), Sense::click());
            let (active, hovered) = match idx {
                0 => (self.tool == StudioTool::Select, resp.hovered()),
                1 => (self.tool == StudioTool::Erase, resp.hovered()),
                _ => (false, resp.hovered()),
            };
            let (fill, edge, ink) = if active {
                (RED, RED, Color32::WHITE)
            } else if hovered {
                (RED_SOFT, RED, RED_DARK)
            } else {
                (WHITE, Color32::from_rgb(206, 206, 212), INK)
            };
            plate(&p, t, fill, edge, 10.0, idx % 2 == 0);
            match idx {
                0 => {
                    // classic pointer arrow
                    let x = |u: f32| t.left() + t.width() * u;
                    let yv = |v: f32| t.top() + t.height() * v;
                    let pts = vec![
                        egui::pos2(x(0.32), yv(0.20)),
                        egui::pos2(x(0.32), yv(0.80)),
                        egui::pos2(x(0.46), yv(0.66)),
                        egui::pos2(x(0.56), yv(0.88)),
                        egui::pos2(x(0.66), yv(0.83)),
                        egui::pos2(x(0.56), yv(0.62)),
                        egui::pos2(x(0.74), yv(0.62)),
                    ];
                    p.add(egui::Shape::convex_polygon(pts, ink, Stroke::NONE));
                }
                1 => {
                    let x = |u: f32| t.left() + t.width() * u;
                    let yv = |v: f32| t.top() + t.height() * v;
                    let er = vec![
                        egui::pos2(x(0.20), yv(0.68)),
                        egui::pos2(x(0.48), yv(0.28)),
                        egui::pos2(x(0.80), yv(0.42)),
                        egui::pos2(x(0.52), yv(0.82)),
                    ];
                    let mut o = er.clone();
                    o.push(er[0]);
                    p.add(egui::Shape::line(o, Stroke::new(1.6, ink)));
                    p.line_segment([egui::pos2(x(0.34), yv(0.48)), egui::pos2(x(0.66), yv(0.62))], Stroke::new(1.4, ink));
                    p.line_segment([egui::pos2(x(0.30), yv(0.86)), egui::pos2(x(0.70), yv(0.86))], Stroke::new(1.4, ink));
                }
                _ => {
                    brackets(&p, t.shrink(11.0), 6.0, ink);
                    p.circle_filled(t.center(), 1.8, ink);
                }
            }
            if let Some(s) = match idx {
                0 => Some("Select / drag marks and knots   V"),
                1 => Some("Eraser — click or sweep over marks   E"),
                _ => Some("Fit page to stage   F"),
            } {
                if resp.on_hover_text(egui::RichText::new(s).size(9.0).font(mono(9.0))).clicked() {
                    match idx {
                        0 => self.tool = StudioTool::Select,
                        1 => self.tool = StudioTool::Erase,
                        _ => {
                            self.fit_pending = true;
                            self.auto_fit = true;
                        }
                    }
                }
            }
            y += 54.0;
        }

        // Foot mark.
        tracked(&p, egui::pos2(rect.center().x - 2.0, rect.bottom() - 24.0), "4D", 9.0, FAINT, 0.30);
    }

    // ── canvas ───────────────────────────────────────────────────────────────

    fn canvas_ui(&mut self, ui: &mut egui::Ui) {
        let avail = ui.available_size();
        let (resp, painter) = ui.allocate_painter(avail, Sense::click_and_drag());
        let rect = resp.rect;
        if rect.width() < 80.0 || rect.height() < 80.0 {
            return;
        }
        if self.fit_pending {
            self.zoom = ((rect.width() - 64.0) / W).min((rect.height() - 114.0) / H).clamp(0.05, 4.0);
            self.pan = egui::vec2(0.0, 24.0);
            self.fit_pending = false;
        }
        if self.last_canvas != rect.size() {
            self.last_canvas = rect.size();
            if self.auto_fit {
                self.fit_pending = true;
            }
        }

        // Stage wall: flat warm grey with a dot lattice.
        painter.rect_filled(rect, Rounding::ZERO, STAGE);
        let step = 26.0f32;
        let mut gy = rect.top() + 13.0;
        while gy < rect.bottom() {
            let mut gx = rect.left() + 13.0;
            while gx < rect.right() {
                painter.circle_filled(egui::pos2(gx, gy), 0.8, STAGE_DOT);
                gx += step;
            }
            gy += step;
        }

        // Wheel zoom about the pointer.
        if resp.hovered() {
            let sd = ui.input(|i| i.smooth_scroll_delta.y);
            if sd.abs() > 0.05 {
                let pos = ui.input(|i| i.pointer.hover_pos()).unwrap_or(rect.center());
                let before = self.screen_to_page(rect, pos);
                let f = (sd * 0.0016).exp();
                self.zoom = (self.zoom * f).clamp(0.06, 8.0);
                let after = self.page_to_screen(rect, before);
                self.pan += pos - after;
                self.auto_fit = false;
            }
        }

        let tl = self.page_to_screen(rect, V2::new(0.0, 0.0));
        let br = self.page_to_screen(rect, V2::new(W, H));
        let prect = Rect::from_min_max(tl, br);

        // Layered soft shadow + page.
        for (k, a) in [(1.0f32, 8u8), (1.5, 10), (2.2, 12)] {
            let sh = prect.expand(k * 1.5).translate(egui::vec2(0.0, k * 2.2));
            painter.rect_filled(sh, Rounding::ZERO, Color32::from_rgba_unmultiplied(40, 34, 28, a));
        }
        if let Some(tex) = &self.tex {
            painter.image(
                tex.id(),
                prect,
                Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        } else {
            painter.rect_filled(prect, Rounding::ZERO, Color32::WHITE);
        }
        painter.add(egui::Shape::line(
            {
                let mut v = vec![prect.left_top(), prect.right_top(), prect.right_bottom(), prect.left_bottom(), prect.left_top()];
                v
            },
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(20, 18, 16, 60)),
        ));
        brackets(&painter, prect.expand(9.0), 20.0, RED);

        // Datum cross at page centre + edge centre ticks (registration).
        let pc = self.page_to_screen(rect, V2::new(W * 0.5, H * 0.5));
        if prect.contains(pc) {
            let s = 7.0;
            painter.line_segment([egui::pos2(pc.x - s, pc.y), egui::pos2(pc.x + s, pc.y)], Stroke::new(1.0, Color32::from_rgba_unmultiplied(224, 36, 36, 110)));
            painter.line_segment([egui::pos2(pc.x, pc.y - s), egui::pos2(pc.x, pc.y + s)], Stroke::new(1.0, Color32::from_rgba_unmultiplied(224, 36, 36, 110)));
        }

        // Pointer in page coordinates.
        let pointer = ui.input(|i| i.pointer.hover_pos()).or_else(|| ui.input(|i| i.pointer.interact_pos()));
        let interact_screen = resp.interact_pointer_pos();
        let ppage = interact_screen.map(|s| self.screen_to_page(rect, s));
        let hover_page = pointer.filter(|p| rect.contains(*p)).map(|s| self.screen_to_page(rect, s));
        let tol = (8.0 / self.zoom).max(2.0);
        let primary = ui.input(|i| i.pointer.primary_down());

        // ── interactions ─────────────────────────────────────────────────────
        if resp.drag_started() && primary {
            if let (Some(sp), Some(pp)) = (interact_screen, ppage) {
                match self.tool {
                    StudioTool::Erase => {
                        self.push_undo();
                        self.drag = Drag::Erase;
                        self.curve_drag = None;
                        if let Some(i) = self.hit(pp, tol) {
                            self.erase_index(i);
                        }
                    }
                    StudioTool::Select => {
                        let on_knot = self.sel.and_then(|i| self.knot_near(rect, i, sp));
                        if let (Some(i), Some(k)) = (self.sel, on_knot) {
                            self.push_undo();
                            let _ = pp;
                            self.drag = Drag::Knot { mark: i, idx: k };
                        } else if let Some(j) = self.hit(pp, tol) {
                            if self.sel != Some(j) {
                                self.set_sel(Some(j));
                            }
                            let (kind, knots) = path_info(&self.marks[j].path);
                            self.push_undo();
                            self.drag = Drag::Mark { mark: j, start: pp, knots, kind };
                        } else {
                            if self.sel.is_some() {
                                self.set_sel(None);
                            }
                            self.drag = Drag::Pan;
                        }
                    }
                }
            }
        }

        let delta_screen = ui.input(|i| i.pointer.delta());
        if resp.dragged_by(PointerButton::Primary) {
            let drag = std::mem::replace(&mut self.drag, Drag::None);
            self.drag = match drag {
                Drag::Pan => {
                    self.pan += delta_screen;
                    self.auto_fit = false;
                    Drag::Pan
                }
                Drag::Erase => {
                    if let Some(pp) = hover_page.or(ppage) {
                        for _ in 0..6 {
                            match self.hit(pp, tol) {
                                Some(i) => self.erase_index(i),
                                None => break,
                            }
                        }
                    }
                    Drag::Erase
                }
                Drag::Mark { mark, start, knots, kind } => {
                    if let Some(pp) = ppage {
                        let d = pp.sub(start);
                        let moved: Vec<V2> = knots.iter().map(|k| V2::new(k.x + d.x, k.y + d.y)).collect();
                        if let Some(m) = self.marks.get_mut(mark) {
                            m.path = build_path(kind, &moved);
                        }
                        self.img_ok = false;
                    }
                    Drag::Mark { mark, start, knots, kind }
                }
                Drag::Knot { mark, idx } => {
                    if let Some(pp) = ppage {
                        if let Some(m) = self.marks.get_mut(mark) {
                            let (kind, mut knots) = path_info(&m.path);
                            if idx < knots.len() {
                                knots[idx] = pp;
                                m.path = build_path(kind, &knots);
                            }
                        }
                        self.img_ok = false;
                    }
                    Drag::Knot { mark, idx }
                }
                Drag::None => Drag::None,
            };
        } else if resp.dragged_by(PointerButton::Middle) {
            self.drag = Drag::Pan;
            self.pan += delta_screen;
            self.auto_fit = false;
        }

        if resp.drag_stopped() {
            if matches!(self.drag, Drag::Erase) {
                self.invalidate_all();
            }
            self.drag = Drag::None;
        }

        if resp.clicked() {
            if let Some(pp) = ppage {
                match self.tool {
                    StudioTool::Erase => {
                        if let Some(i) = self.hit(pp, tol) {
                            self.push_undo();
                            self.erase_index(i);
                        }
                    }
                    StudioTool::Select => {
                        let hit = self.hit(pp, tol);
                        self.set_sel(hit);
                    }
                }
            }
        }

        // ── overlays: selection, knots, cursor ───────────────────────────────
        let hover_knot = match (self.sel, pointer, self.tool) {
            (Some(i), Some(p), StudioTool::Select) if rect.contains(p) && self.drag_is_none() => self.knot_near(rect, i, p),
            _ => None,
        };

        if let Some(i) = self.sel {
            if let Some(m) = self.marks.get(i) {
                // Selection outline (thin red ghost of the real spline).
                let pts: Vec<Pos2> = m.path.sample_uniform(96).iter().map(|(q, _)| self.page_to_screen(rect, *q)).collect();
                if pts.len() >= 2 {
                    painter.add(egui::Shape::line(pts, Stroke::new(1.0, Color32::from_rgba_unmultiplied(224, 36, 36, 90))));
                }
                let (_, knots) = path_info(&m.path);
                for (k, kn) in knots.iter().enumerate() {
                    let sp = self.page_to_screen(rect, *kn);
                    let hot = hover_knot == Some(k);
                    let r = if hot { 6.0 } else { 4.5 };
                    let dia = vec![
                        egui::pos2(sp.x, sp.y - r),
                        egui::pos2(sp.x + r, sp.y),
                        egui::pos2(sp.x, sp.y + r),
                        egui::pos2(sp.x - r, sp.y),
                    ];
                    painter.add(egui::Shape::convex_polygon(
                        dia,
                        if hot { RED } else { Color32::WHITE },
                        Stroke::new(1.4, RED),
                    ));
                }
                // Index tag near the first knot.
                if let Some(first) = knots.first() {
                    let sp = self.page_to_screen(rect, *first);
                    let tag = Rect::from_min_size(egui::pos2(sp.x + 9.0, sp.y - 22.0), egui::vec2(58.0, 16.0));
                    if prect.contains(tag.center()) {
                        plate(&painter, tag, INK, INK, 4.0, false);
                        tracked(&painter, egui::pos2(tag.left() + 6.0, tag.center().y), &format!("OBJ {:03}", i), 8.0, Color32::WHITE, 0.12);
                    }
                }
            }
        }

        // Tool cursor cue.
        match self.tool {
            StudioTool::Erase => {
                if let Some(p) = pointer.filter(|p| rect.contains(*p)) {
                    painter.circle_stroke(p, 9.0, Stroke::new(1.4, RED));
                    painter.circle_filled(p, 1.8, RED);
                }
            }
            StudioTool::Select => {
                if let Some(p) = pointer.filter(|p| rect.contains(*p)) {
                    if hover_knot.is_none() && self.drag_is_none() {
                        painter.line_segment([egui::pos2(p.x - 5.0, p.y), egui::pos2(p.x + 5.0, p.y)], Stroke::new(1.0, Color32::from_rgba_unmultiplied(18, 18, 24, 120)));
                        painter.line_segment([egui::pos2(p.x, p.y - 5.0), egui::pos2(p.x, p.y + 5.0)], Stroke::new(1.0, Color32::from_rgba_unmultiplied(18, 18, 24, 120)));
                    }
                }
            }
        }

        // Stage HUD corners.
        let hud = Rect::from_min_size(rect.min + egui::vec2(18.0, 14.0), egui::vec2(255.0, 32.0));
        tracked(&painter, egui::pos2(hud.left(), hud.top() + 4.0), "STAGE  //  INK STUDIO", 9.0, MUTED, 0.22);
        let sub = if let Some(i) = self.sel {
            let m = &self.marks[i];
            let kind = if m.fill { "FILL" } else if m.gesture.is_some() { "GESTURE" } else if m.brush.is_some() { "BRUSH" } else { "STROKE" };
            format!("OBJ {:03} · {} · {} · {:.2} KB", i, kind, LAYER_NAMES[layer_of(m.role)], (std::mem::size_of::<Mark>() as f32) / 1024.0)
        } else if self.tool == StudioTool::Erase {
            "ERASER · CLICK OR SWEEP A MARK".to_string()
        } else {
            "CLICK A MARK TO SELECT · DRAG KNOTS TO BEND · DRAG MARK TO MOVE".to_string()
        };
        tracked(&painter, egui::pos2(hud.left(), hud.top() + 19.0), &sub, 8.0, INK, 0.12);

        // Bottom hint strip.
        tracked(&painter, egui::pos2(rect.left() + 18.0, rect.bottom() - 16.0), "DRAG KNOT = BEND   ·   DRAG MARK = MOVE   ·   WHEEL = ZOOM   ·   DEL = REMOVE   ·   CTRL+Z UNDO   ·   ESC DESELECT / BACK", 7.5, MUTED, 0.12);

        let cur = if self.tool == StudioTool::Erase {
            egui::CursorIcon::Crosshair
        } else if !self.drag_is_none() && !matches!(self.drag, Drag::Pan) {
            egui::CursorIcon::Grabbing
        } else if hover_knot.is_some() {
            egui::CursorIcon::PointingHand
        } else {
            egui::CursorIcon::Crosshair
        };
        resp.on_hover_cursor(cur);
    }

    // ── inspector ────────────────────────────────────────────────────────────

    fn side_ui(&mut self, ui: &mut egui::Ui) {
        let rect = ui.available_rect_before_wrap();
        let p = ui.painter().clone();
        p.rect_filled(rect, Rounding::ZERO, WHITE);
        p.line_segment([egui::pos2(rect.left() + 0.5, rect.top()), egui::pos2(rect.left() + 0.5, rect.bottom())], Stroke::new(1.0, HAIR));
        // Tick ruler along the spine.
        let mut ty = rect.top() + 10.0;
        let mut k = 0;
        while ty < rect.bottom() - 6.0 {
            let long = k % 4 == 0;
            p.line_segment(
                [egui::pos2(rect.left() + 1.0, ty), egui::pos2(rect.left() + if long { 8.0 } else { 4.5 }, ty)],
                Stroke::new(1.0, if long { RED } else { HAIR }),
            );
            ty += 10.0;
            k += 1;
        }

        ui.set_clip_rect(rect);
        style_controls(ui, 118.0);
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
            .show(ui, |ui| {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.add_space(14.0);
                    ui.vertical(|ui| {
                        ui.set_width(280.0);
                        self.inspector(ui);
                        ui.add_space(18.0);
                    });
                });
            });
    }

    fn inspector(&mut self, ui: &mut egui::Ui) {
        // ── OBJECT ───────────────────────────────────────────────────────────
        section(ui, "OBJECT");
        match self.sel {
            None => {
                hint(ui, "NO OBJECT SELECTED");
                hint(ui, "CLICK A MARK ON THE PLATE");
            }
            Some(i) => {
                let (kind, role, closed, knots, nseg) = {
                    let m = &self.marks[i];
                    let kind = if m.fill { "FILL" } else if m.gesture.is_some() { "GESTURE" } else if m.brush.is_some() { "BRUSH" } else { "STROKE" };
                    let (_, k) = path_info(&m.path);
                    (kind, m.role, matches!(path_info(&m.path).0, PathKind::ClosedLine | PathKind::ClosedSpline), k.len(), m.path.segments.len())
                };
                let _ = closed;
                hint(ui, &format!("OBJ {i:03}  //  {kind}  //  {nseg} SEG  //  {knots} KNOTS"));
                let _ = role;
                let mut action = 0u8;
                ui.horizontal(|ui| {
                    if studio_button(ui, "DELETE", true).clicked() {
                        action = 1;
                    }
                    if studio_button(ui, "DESELECT", false).clicked() {
                        action = 2;
                    }
                    if studio_button(ui, "FRONT", false).on_hover_text("Send to the top of its layer").clicked() {
                        action = 3;
                    }
                });
                if action == 1 {
                    self.push_undo();
                    self.erase_index(i);
                    return;
                }
                if action == 2 {
                    self.set_sel(None);
                    return;
                }
                if action == 3 {
                    self.push_undo();
                    let m = self.marks.remove(i);
                    self.marks.push(m);
                    self.sel = Some(self.marks.len() - 1);
                    self.invalidate_all();
                    return;
                }

                // τ — draw-on time.
                egui::Grid::new("obj_grid").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                    body_label(ui, "TAU", MUTED);
                    let mut tau = self.marks[i].tau;
                    let r = ui.add(egui::Slider::new(&mut tau, 0.0..=3.0).fixed_decimals(3));
                    if r.changed() {
                        self.push_undo();
                        self.marks[i].tau = tau;
                    }
                    ui.end_row();
                });

                // Role / layer reassignment as layer chips.
                hint(ui, "ROLE → LAYER");
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
                    let cur = layer_of(self.marks[i].role);
                    for l in 0..6 {
                        let active = l == cur;
                        let w = tracked_w(ui.painter(), LAYER_NAMES[l], 8.0, 0.10) + 16.0;
                        let (r, resp) = ui.allocate_exact_size(egui::vec2(w, 20.0), Sense::click());
                        let hot = resp.hovered();
                        let (fill, edge, txt) = if active {
                            (RED, RED, WHITE)
                        } else if hot {
                            (RED_SOFT, RED, RED_DARK)
                        } else {
                            (WHITE, Color32::from_rgb(214, 214, 220), INK)
                        };
                        plate(ui.painter(), r, fill, edge, 5.0, l % 2 == 0);
                        tracked(ui.painter(), egui::pos2(r.left() + 8.0, r.center().y), LAYER_NAMES[l], 8.0, txt, 0.10);
                        if resp.clicked() && !active {
                            self.push_undo();
                            self.marks[i].role = role_from_layer(l);
                            self.invalidate_all();
                        }
                    }
                });
            }
        }

        // ── NIB + PRESSURE ───────────────────────────────────────────────────
        if let Some(i) = self.sel {
            if self.marks.get(i).map(|m| m.gesture.is_some()).unwrap_or(false) {
                section(ui, "NIB  //  PEN");
                let mut pen = self.marks[i].gesture.as_ref().unwrap().pen.clone();
                let mut changed = false;
                let mut undo_now = false;
                let mut angle_deg = pen.angle.to_degrees();
                let mut drift_deg = pen.drift.to_degrees();
                egui::Grid::new("nib_grid").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                    pen_row(ui, "WIDTH", &mut pen.width, 0.4..=42.0, 1, &mut changed, &mut undo_now);
                    pen_row(ui, "MIN RATIO", &mut pen.min_ratio, 0.0..=0.6, 2, &mut changed, &mut undo_now);
                    pen_row(ui, "ASPECT", &mut pen.aspect, 0.1..=1.0, 2, &mut changed, &mut undo_now);
                    pen_row(ui, "ANGLE", &mut angle_deg, 0.0..=180.0, 0, &mut changed, &mut undo_now);
                    pen_row(ui, "DRIFT", &mut drift_deg, -60.0..=60.0, 0, &mut changed, &mut undo_now);
                    pen_row(ui, "FLOW", &mut pen.flow, 0.05..=1.0, 2, &mut changed, &mut undo_now);
                    pen_row(ui, "SOFT", &mut pen.soft, 0.4..=1.0, 2, &mut changed, &mut undo_now);
                    pen_row(ui, "WOBBLE", &mut pen.wobble, 0.0..=0.6, 2, &mut changed, &mut undo_now);
                    pen_row(ui, "DRY", &mut pen.dry, 0.0..=0.9, 2, &mut changed, &mut undo_now);
                });
                if changed {
                    pen.angle = angle_deg.to_radians();
                    pen.drift = drift_deg.to_radians();
                    if undo_now {
                        self.push_undo();
                    }
                    if let Some(g) = self.marks[i].gesture.as_mut() {
                        g.pen = pen;
                    }
                    self.img_ok = false;
                }

                ui.add_space(4.0);
                self.pressure_ui(ui, i);
            }
        }

        // ── LAYERS ───────────────────────────────────────────────────────────
        section(ui, "LAYERS");
        let mut order = self.order;
        let mut vis = self.vis;
        let mut op = self.op;
        let mut layer_changed = false;
        for row in 0..6 {
            let pos = 5 - row;
            let l = order[pos];
            let count = self.marks.iter().filter(|m| layer_of(m.role) == l).count();
            let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 28.0), Sense::hover());
            let active = self.sel.map(|i| layer_of(self.marks[i].role) == l).unwrap_or(false);
            // Slab background.
            plate(
                ui.painter(),
                r,
                if active { RED_SOFT } else { WHITE },
                if active { Color32::from_rgb(240, 196, 194) } else { HAIR },
                6.0,
                false,
            );
            // Eye toggle.
            let eye = Rect::from_min_size(r.min + egui::vec2(6.0, 6.0), egui::vec2(18.0, 16.0));
            let eye_resp = ui.interact(eye, ui.id().with(("lvis", l)), Sense::click());
            let c = egui::pos2(eye.center().x, eye.center().y);
            if vis[l] {
                ui.painter().circle_filled(c, 4.0, LAYER_DOTS[l]);
                ui.painter().circle_filled(c, 1.6, WHITE);
            } else {
                ui.painter().circle_stroke(c, 4.0, Stroke::new(1.0, FAINT));
                ui.painter().line_segment([egui::pos2(c.x - 5.0, c.y + 5.0), egui::pos2(c.x + 5.0, c.y - 5.0)], Stroke::new(1.0, RED));
            }
            if eye_resp.on_hover_text("Toggle layer visibility").clicked() {
                vis[l] = !vis[l];
                layer_changed = true;
            }
            // Name + count.
            tracked(ui.painter(), egui::pos2(r.left() + 28.0, r.center().y), LAYER_NAMES[l], 8.5, if vis[l] { INK } else { FAINT }, 0.10);
            let cnt = format!("{count:02}");
            tracked(ui.painter(), egui::pos2(r.left() + 88.0, r.center().y), &cnt, 8.0, MUTED, 0.06);
            // Opacity slider, inline.
            let srect = Rect::from_min_max(
                egui::pos2(r.left() + 110.0, r.top() + 5.0),
                egui::pos2(r.right() - 42.0, r.bottom() - 5.0),
            );
            let sresp = ui.put(srect, egui::Slider::new(&mut op[l], 0.0..=1.0).show_value(false));
            if sresp.changed() {
                layer_changed = true;
            }
            let _ = sresp.on_hover_text(format!("{} opacity  {:.2}   (0 hides the layer)", LAYER_NAMES[l], op[l]));
            // Move up/down chevrons.
            let up = Rect::from_min_size(egui::pos2(r.right() - 40.0, r.top() + 6.0), egui::vec2(16.0, 16.0));
            let dn = Rect::from_min_size(egui::pos2(r.right() - 20.0, r.top() + 6.0), egui::vec2(16.0, 16.0));
            let up_resp = ui.interact(up, ui.id().with(("lup", l)), Sense::click());
            let dn_resp = ui.interact(dn, ui.id().with(("ldn", l)), Sense::click());
            let carets = |p: &egui::Painter, rc: Rect, up_dir: bool, col: Color32| {
                let cx = rc.center().x;
                let cy = rc.center().y;
                let pts = if up_dir {
                    vec![egui::pos2(cx, cy - 3.5), egui::pos2(cx + 4.0, cy + 2.5), egui::pos2(cx - 4.0, cy + 2.5)]
                } else {
                    vec![egui::pos2(cx, cy + 3.5), egui::pos2(cx + 4.0, cy - 2.5), egui::pos2(cx - 4.0, cy - 2.5)]
                };
                p.add(egui::Shape::convex_polygon(pts, col, Stroke::NONE));
            };
            carets(ui.painter(), up, true, if up_resp.hovered() { RED } else if pos < 5 { INK } else { FAINT });
            carets(ui.painter(), dn, false, if dn_resp.hovered() { RED } else if pos > 0 { INK } else { FAINT });
            if up_resp.clicked() && pos < 5 {
                order.swap(pos, pos + 1);
                layer_changed = true;
            }
            if dn_resp.clicked() && pos > 0 {
                order.swap(pos, pos - 1);
                layer_changed = true;
            }
        }
        if layer_changed {
            self.push_undo();
            self.order = order;
            self.vis = vis;
            self.op = op;
            self.invalidate_all();
        }

        // ── FORM PARAMETERS ──────────────────────────────────────────────────
        if !self.params.is_empty() {
            section(ui, "FORM  //  @PARAM");
            hint(ui, "LIVE ANATOMY — RE-DERIVES ON RELEASE");
            let mut eval_now = false;
            for (prm, v) in self.params.iter_mut() {
                ui.horizontal(|ui| {
                    tracked(ui.painter(), egui::pos2(ui.cursor().left(), ui.cursor().top() + 9.0), &prm.name.to_uppercase(), 8.5, MUTED, 0.10);
                    ui.add_space(62.0);
                    let r = ui.add(egui::Slider::new(v, prm.min..=prm.max).fixed_decimals(2));
                    if r.changed() && (!r.dragged() || r.drag_stopped()) {
                        eval_now = true;
                    }
                });
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if studio_button(ui, "DERIVE MARKS", true).clicked() {
                    eval_now = true;
                }
                if studio_button(ui, "RESET", false).clicked() {
                    for (prm, v) in self.params.iter_mut() {
                        *v = prm.default;
                    }
                    eval_now = true;
                }
            });
            if eval_now {
                self.eval();
            }
        }

        // ── SOURCE ───────────────────────────────────────────────────────────
        section(ui, "SOURCE  //  INK");
        ui.horizontal(|ui| {
            if studio_button(ui, "PORTRAIT STUDY", false).clicked() {
                self.load(EMBED_PORTRAIT.0, EMBED_PORTRAIT.1, Some(EMBED_PORTRAIT.2.to_string()));
            }
            if studio_button(ui, "FORM: HEAD", false).clicked() {
                self.load(EMBED_HEAD.0, EMBED_HEAD.1, Some(EMBED_HEAD.2.to_string()));
            }
        });
        ui.add_space(2.0);
        let mut load_clicked = false;
        let mut save_json = false;
        let mut load_json = false;
        let mut exp_clicked = false;
        ui.horizontal(|ui| {
            if studio_button(ui, "LOAD .INK", false).clicked() {
                load_clicked = true;
            }
            if studio_button(ui, "SAVE JSON", false).clicked() {
                save_json = true;
            }
            if studio_button(ui, "LOAD JSON", false).clicked() {
                load_json = true;
            }
            if studio_button(ui, "EXPORT PNG 2X", true).clicked() {
                exp_clicked = true;
            }
        });
        ui.add(egui::TextEdit::singleline(&mut self.open_path).desired_width(236.0).font(mono(9.5)).hint_text("ink/my_drawing.ink"));
        if load_clicked {
            let p = self.open_path.clone();
            self.load_path(&p);
        }
        if save_json {
            let p = self.open_path.clone();
            if p.ends_with(".json") {
                self.save_json(&p);
            } else {
                self.save_json(&format!("{}.json", p.trim_end_matches(".ink")));
            }
        }
        if load_json {
            let p = self.open_path.clone();
            self.load_json(&p);
        }
        if exp_clicked {
            self.export_png();
        }
        ui.add_space(2.0);
        let mut live = self.live_reload;
        if ui.checkbox(&mut live, egui::RichText::new("LIVE RELOAD FROM DISK").size(9.0).font(mono(9.0)).color(MUTED)).changed() {
            self.live_reload = live;
            if live {
                // Treat current disk state as baseline.
                self.mtime = self.path.as_ref().and_then(|p| std::fs::metadata(p).ok()).and_then(|m| m.modified().ok());
            }
        }
        if let Some(err) = &self.error {
            ui.add_space(2.0);
            let e = err.clone();
            ui.label(egui::RichText::new(e).size(9.0).font(mono(9.0)).color(RED_DARK));
        }
        if let Some(pth) = &self.path {
            let s = pth.clone();
            hint(ui, &s.to_uppercase());
        }
    }

    /// Pressure envelope editor: drag knots on the pressure curve.
    fn pressure_ui(&mut self, ui: &mut egui::Ui, i: usize) {
        hint(ui, "PRESSURE ENVELOPE  //  DRAG KNOTS");
        let Some(mut knots) = self.marks.get(i).and_then(|m| m.gesture.as_ref()).map(|g| g.pressure.clone()) else {
            return;
        };
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 84.0), Sense::click_and_drag());
        let p = ui.painter().clone();
        p.rect_filled(rect, Rounding::ZERO, Color32::from_rgb(248, 247, 244));
        p.rect_stroke(rect, Rounding::ZERO, Stroke::new(1.0, HAIR));
        let plot = rect.shrink2(egui::vec2(8.0, 9.0));
        for k in 1..4 {
            let y = plot.top() + plot.height() * k as f32 / 4.0;
            p.line_segment([egui::pos2(plot.left(), y), egui::pos2(plot.right(), y)], Stroke::new(1.0, Color32::from_rgb(232, 230, 226)));
        }
        let to_plot = |t: f32, q: f32| -> Pos2 {
            egui::pos2(plot.left() + t.clamp(0.0, 1.0) * plot.width(), plot.bottom() - q.clamp(0.0, 1.0) * plot.height())
        };

        if resp.drag_started() {
            self.curve_drag = None;
            if let Some(pos) = resp.interact_pointer_pos() {
                let mut best = None;
                let mut bd = 14.0f32;
                for (k, &(t, q)) in knots.iter().enumerate() {
                    let d = to_plot(t, q).distance(pos);
                    if d < bd {
                        bd = d;
                        best = Some(k);
                    }
                }
                if best.is_some() {
                    self.curve_drag = best;
                    self.push_undo();
                }
            }
        }
        if resp.dragged() {
            if let (Some(k), Some(pos)) = (self.curve_drag, resp.interact_pointer_pos()) {
                if k < knots.len() {
                    let t_raw = ((pos.x - plot.left()) / plot.width()).clamp(0.0, 1.0);
                    let q = ((plot.bottom() - pos.y) / plot.height()).clamp(0.01, 1.0);
                    let lo = if k > 0 { knots[k - 1].0 + 0.015 } else { 0.0 };
                    let hi = if k + 1 < knots.len() { knots[k + 1].0 - 0.015 } else { 1.0 };
                    knots[k] = (t_raw.clamp(lo, hi.max(lo)), q);
                    if let Some(g) = self.marks.get_mut(i).and_then(|m| m.gesture.as_mut()) {
                        g.pressure = knots.clone();
                    }
                    self.img_ok = false;
                }
            }
        }
        if resp.drag_stopped() {
            self.curve_drag = None;
        }

        // Curve.
        let mut pts = Vec::new();
        let n = 56;
        for k in 0..=n {
            let t = k as f32 / n as f32;
            pts.push(to_plot(t, pressure_at(&knots, t)));
        }
        let mut fill_pts = vec![egui::pos2(plot.left(), plot.bottom())];
        fill_pts.extend(pts.iter().copied());
        fill_pts.push(egui::pos2(plot.right(), plot.bottom()));
        p.add(egui::Shape::convex_polygon(fill_pts, Color32::from_rgba_unmultiplied(224, 36, 36, 16), Stroke::NONE));
        p.add(egui::Shape::line(pts, Stroke::new(1.6, RED)));

        for (k, &(t, q)) in knots.iter().enumerate() {
            let c = to_plot(t, q);
            let hot = self.curve_drag == Some(k);
            let r = if hot { 4.5 } else { 3.5 };
            p.circle_filled(c, r, if hot { RED } else { WHITE });
            p.circle_stroke(c, r, Stroke::new(1.4, RED));
        }
    }

    /// Save the current plate as a JSON document (marks, layers, view, backdrop).
    fn save_json(&mut self, path: &str) {
        let doc = StudioDoc {
            name: self.name.clone(),
            marks: self.marks.clone(),
            backdrop: self.backdrop.clone(),
            sel: self.sel,
            vis: self.vis,
            op: self.op,
            order: self.order,
            zoom: self.zoom,
            pan: [self.pan.x, self.pan.y],
        };
        match serde_json::to_string_pretty(&doc) {
            Ok(json) => {
                let dir = std::path::Path::new(path).parent().unwrap_or(std::path::Path::new("."));
                let _ = fs::create_dir_all(dir);
                match fs::write(path, json) {
                    Ok(_) => {
                        self.status = format!("SAVED · {path}");
                        self.error = None;
                    }
                    Err(e) => {
                        self.status = format!("SAVE FAILED · {e}");
                        self.error = Some(format!("save: {e}"));
                    }
                }
            }
            Err(e) => {
                self.status = format!("SERIALIZE FAILED · {e}");
                self.error = Some(format!("serialize: {e}"));
            }
        }
    }

    /// Load a plate from a JSON document.
    fn load_json(&mut self, path: &str) {
        match fs::read_to_string(path) {
            Ok(json) => {
                match serde_json::from_str::<StudioDoc>(&json) {
                    Ok(doc) => {
                        self.name = doc.name;
                        self.marks = doc.marks;
                        self.backdrop = doc.backdrop;
                        self.sel = doc.sel;
                        self.vis = doc.vis;
                        self.op = doc.op;
                        self.order = doc.order;
                        self.zoom = doc.zoom;
                        self.pan = Vec2::new(doc.pan[0], doc.pan[1]);
                        self.path = Some(path.to_string());
                        self.mtime = fs::metadata(path).ok().and_then(|m| m.modified().ok());
                        self.undo.clear();
                        self.redo.clear();
                        self.base_ok = false;
                        self.img_ok = false;
                        self.tex_ok = false;
                        self.status = format!("LOADED · {} MARKS", self.marks.len());
                        self.error = None;
                    }
                    Err(e) => {
                        self.status = format!("DESERIALIZE FAILED · {e}");
                        self.error = Some(format!("deserialize: {e}"));
                    }
                }
            }
            Err(e) => {
                self.status = format!("READ FAILED · {e}");
                self.error = Some(format!("read: {e}"));
            }
        }
    }

    fn export_png(&mut self) {
        let scale = 2.0f32;
        let mut img = RgbaImage::new((W * scale) as u32, (H * scale) as u32);
        self.backdrop.paint(&mut img, scale, W, H, 1.0, 1.0);
        for li in 0..6 {
            let l = self.order[li];
            if !self.vis[l] {
                continue;
            }
            let op = self.op[l];
            for m in &self.marks {
                if layer_of(m.role) != l {
                    continue;
                }
                let mm = scale_mark(&with_op(m, op), scale);
                rasterize_mark_into(&mm, &mut img);
            }
        }
        let dir = std::path::Path::new("export");
        let _ = std::fs::create_dir_all(dir);
        let path = "export/ink_studio.png";
        match img.save(path) {
            Ok(_) => {
                self.status = format!("EXPORTED · {path}");
                self.error = None;
            }
            Err(e) => {
                self.status = format!("EXPORT FAILED · {e}");
                self.error = Some(format!("export: {e}"));
            }
        }
    }
}

fn pressure_at(knots: &[(f32, f32)], t: f32) -> f32 {
    if knots.is_empty() {
        return 1.0;
    }
    if t <= knots[0].0 {
        return knots[0].1;
    }
    for w in knots.windows(2) {
        let (t0, q0) = w[0];
        let (t1, q1) = w[1];
        if t >= t0 && t <= t1 {
            let u = if (t1 - t0).abs() > 1e-6 { (t - t0) / (t1 - t0) } else { 0.0 };
            return q0 + (q1 - q0) * u;
        }
    }
    knots.last().unwrap().1
}

#[allow(clippy::too_many_arguments)]
fn pen_row(
    ui: &mut egui::Ui,
    name: &str,
    v: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    decimals: usize,
    changed: &mut bool,
    undo_now: &mut bool,
) {
    body_label(ui, name, MUTED);
    let r = ui.add(egui::Slider::new(v, range).fixed_decimals(decimals));
    if r.changed() {
        *changed = true;
        if r.drag_started() || !r.dragged() {
            *undo_now = true;
        }
    }
    ui.end_row();
}

#[cfg(test)]
mod tests {
    use super::*;
    use solemn_engine::construct::pen::Pen;

    fn ink_color() -> [f32; 4] {
        [0.1, 0.1, 0.12, 1.0]
    }

    fn gesture_mark(pts: &[V2], role: Role, closed: bool) -> Mark {
        let path = if closed { Path::polygon(pts) } else { Path::open_spline(pts) };
        Mark::gesture(path, Pen::round(9.0), vec![(0.0, 1.0), (1.0, 1.0)], ink_color(), role, 0.0, 0)
    }

    fn bare_studio(marks: Vec<Mark>) -> InkStudio {
        InkStudio {
            name: "TEST".into(),
            path: None,
            src: String::new(),
            marks,
            backdrop: Backdrop::default(),
            params: Vec::new(),
            sel: None,
            vis: [true; 6],
            op: [1.0; 6],
            order: [0, 1, 2, 3, 4, 5],
            tool: StudioTool::Select,
            undo: Vec::new(),
            redo: Vec::new(),
            base: RgbaImage::new(1, 1),
            img: RgbaImage::new(1, 1),
            base_ok: true,
            img_ok: true,
            tex: None,
            tex_ok: true,
            zoom: 0.4,
            pan: Vec2::ZERO,
            fit_pending: false,
            auto_fit: false,
            last_canvas: Vec2::ZERO,
            drag: Drag::None,
            curve_drag: None,
            status: String::new(),
            error: None,
            eval_ms: 0.0,
            live_reload: false,
            mtime: None,
            frame: 0,
            open_path: String::new(),
        }
    }

    #[test]
    fn knot_list_roundtrips_for_every_path_kind() {
        let sq = [V2::new(0.0, 0.0), V2::new(100.0, 0.0), V2::new(100.0, 100.0), V2::new(0.0, 100.0)];
        for kind in [PathKind::ClosedLine, PathKind::ClosedSpline] {
            let p = build_path(kind, &sq);
            let (k2, knots) = path_info(&p);
            assert_eq!(k2, kind, "kind {kind:?}");
            assert_eq!(knots.len(), 4, "knot count {kind:?}");
            for (a, b) in knots.iter().zip(sq.iter()) {
                assert!(a.sub(*b).len() < 1e-3, "{kind:?}: {a:?} vs {b:?}");
            }
            // Rebuild from the extracted knots reproduces the same geometry.
            let p2 = build_path(k2, &knots);
            assert_eq!(p2.segments.len(), p.segments.len());
        }
        let open = [V2::new(0.0, 0.0), V2::new(50.0, 40.0), V2::new(120.0, 10.0)];
        for kind in [PathKind::OpenLine, PathKind::OpenSpline] {
            let p = build_path(kind, &open);
            let (k2, knots) = path_info(&p);
            assert_eq!(k2, kind);
            assert_eq!(knots.len(), 3);
        }
        // A cubic open spline endpoint is the last knot and is not "closed".
        let mark = gesture_mark(&open, Role::Contour, false);
        let (k, knots) = path_info(&mark.path);
        assert_eq!(k, PathKind::OpenSpline);
        assert_eq!(knots, open.to_vec());
        assert!(matches!(mark.path.segments[0], Segment::Cubic { .. }));
    }

    #[test]
    fn moving_one_knot_only_bends_the_local_curve() {
        let knots: Vec<V2> = (0..7).map(|i| V2::new(i as f32 * 50.0, 0.0)).collect();
        let orig = build_path(PathKind::OpenSpline, &knots).sample_uniform(70);
        let last = *knots.last().unwrap();
        let mut bent = knots.clone();
        bent[1] = V2::new(50.0, 45.0);
        let after = build_path(PathKind::OpenSpline, &bent).sample_uniform(70);
        assert_eq!(orig.len(), 71);
        // Endpoints stay anchored when an interior knot moves.
        assert!(after[0].0.sub(knots[0]).len() < 1e-4, "start knot fixed");
        assert!(after[70].0.sub(last).len() < 1e-4, "end knot fixed");
        let disp = |i: usize| after[i].0.sub(orig[i].0).len();
        // Motion is concentrated near the dragged knot (t = 1/6, sample ~12);
        // the far part of the spline stays on its original straight path
        // (arc-length resampling may slide points along it, but never bends it).
        let near_move = (5..=20).map(disp).fold(0.0f32, f32::max);
        let far_lateral = (44..=70).map(|i| after[i].0.y.abs()).fold(0.0f32, f32::max);
        assert!(near_move > 5.0, "dragged region bends ({near_move})");
        assert!(far_lateral < 1e-3, "far region keeps its shape ({far_lateral})");
    }

    #[test]
    fn picking_respects_layer_order_visibility_and_fills() {
        let line = [V2::new(100.0, 100.0), V2::new(300.0, 100.0)];
        let top_contour = gesture_mark(&line, Role::Contour, false);
        let beneath_accent = gesture_mark(&line, Role::Accent, false);
        let fill = Mark::fill(
            {
                let mut p = Path::new();
                p.push(Segment::Line { from: V2::new(500.0, 100.0), to: V2::new(600.0, 100.0) });
                p.push(Segment::Line { from: V2::new(600.0, 100.0), to: V2::new(600.0, 200.0) });
                p.push(Segment::Line { from: V2::new(600.0, 200.0), to: V2::new(500.0, 200.0) });
                p.push(Segment::Line { from: V2::new(500.0, 200.0), to: V2::new(500.0, 100.0) });
                p
            },
            ink_color(),
        );
        let marks = vec![top_contour, beneath_accent, fill];
        let vis = [true; 6];
        let order = [0, 1, 2, 3, 4, 5];
        // Default order: Contour (4) sits above Accent (5)? No: Accent is the top layer.
        let hit = pick_mark(&marks, &vis, &order, V2::new(250.0, 101.0), 4.0);
        assert_eq!(hit, Some(1), "accent layer is above contour by default");
        // Hide the accent layer -> contour underneath is picked.
        let mut vis2 = vis;
        vis2[layer_of(Role::Accent)] = false;
        assert_eq!(pick_mark(&marks, &vis2, &order, V2::new(250.0, 101.0), 4.0), Some(0));
        // Move accent below contour in the order -> contour wins even when visible.
        let order2 = [5, 0, 1, 2, 3, 4];
        assert_eq!(pick_mark(&marks, &vis, &order2, V2::new(250.0, 101.0), 4.0), Some(0));
        // Fill containment picks the panel mark; outside any mark returns None.
        assert_eq!(pick_mark(&marks, &vis, &order, V2::new(550.0, 150.0), 4.0), Some(2));
        assert_eq!(pick_mark(&marks, &vis, &order, V2::new(50.0, 50.0), 4.0), None);
        // Tolerance widens the stroke target.
        assert_eq!(pick_mark(&marks, &vis, &order, V2::new(250.0, 125.0), 4.0), None);
        assert_eq!(pick_mark(&marks, &vis, &order, V2::new(250.0, 125.0), 30.0), Some(1));
    }

    #[test]
    fn undo_redo_restore_marks_selection_layers_and_order() {
        let a = gesture_mark(&[V2::new(0.0, 0.0), V2::new(10.0, 0.0), V2::new(20.0, 0.0)], Role::Contour, false);
        let b = gesture_mark(&[V2::new(0.0, 30.0), V2::new(10.0, 30.0), V2::new(20.0, 30.0)], Role::Interior, false);
        let c = gesture_mark(&[V2::new(0.0, 60.0), V2::new(10.0, 60.0), V2::new(20.0, 60.0)], Role::Accent, false);
        let mut s = bare_studio(vec![a, b, c]);
        s.set_sel(Some(2));
        // Erase mark 2 (with undo snapshot first, like the canvas does).
        s.push_undo();
        s.erase_index(2);
        assert_eq!(s.marks.len(), 2);
        assert_eq!(s.sel, None);
        // Layer visibility + opacity + order edits are also undoable.
        s.push_undo();
        s.vis[layer_of(Role::Interior)] = false;
        s.op[layer_of(Role::Interior)] = 0.25;
        s.order.swap(0, 4);
        // Each push after the first captures the current state, undo restores backwards.
        s.undo();
        assert_eq!(s.marks.len(), 2);
        assert!(s.vis[layer_of(Role::Interior)]);
        assert_eq!(s.op[layer_of(Role::Interior)], 1.0);
        assert_eq!(s.order, [0, 1, 2, 3, 4, 5]);
        s.undo();
        assert_eq!(s.marks.len(), 3, "erased mark is back");
        assert_eq!(s.sel, Some(2), "selection restored");
        // Redo replays the erase, second redo replays the layer changes.
        s.redo();
        assert_eq!(s.marks.len(), 2);
        s.redo();
        assert!(!s.vis[layer_of(Role::Interior)]);
        assert_eq!(s.op[layer_of(Role::Interior)], 0.25);
        // A fresh edit after undo clears the redo stack.
        s.push_undo();
        s.erase_index(0);
        assert_eq!(s.marks.len(), 1);
        assert!(s.redo.is_empty());
        s.redo();
        assert_eq!(s.marks.len(), 1, "redo history was cleared by the new edit");
        s.undo();
        assert_eq!(s.marks.len(), 2, "undo reverts to the pre-erase snapshot");
    }
}
