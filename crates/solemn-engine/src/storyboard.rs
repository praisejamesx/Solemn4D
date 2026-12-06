//! Storyboard compiler — the breadth layer.
//!
//! A `Storyboard` is a *semantic* description of comic pages: panel flow,
//! framing, actor poses, backgrounds, balloons and SFX. The compiler turns it
//! into the engine's editable `Page` model, so the same scene can be rendered
//! by the cheap silhouette pass today and by a higher-fidelity renderer later
//! without changing the spec.
//!
//! Nothing here depends on hand-placed art: the intent → layout → figures →
//! lettering pipeline is fully generative. This is the validation slice for
//! "a novel becomes a coherent comic", not a one-off drawing.

use serde::{Deserialize, Serialize};

use crate::comic::{
    Bubble, BubbleShape, Layer, Page, Panel, ShapeItem, ShapeKind, SoundEffect, TextItem,
};
use crate::font::FontContext;
use crate::kernel::{hatch_polygon, pose_joints, ResolvedJoints, V2};
use crate::stroke::{BrushType, Point, Stroke};

// ── Theme ────────────────────────────────────────────────────────────────

pub const INK: [f32; 4] = [0.055, 0.06, 0.075, 1.0];
pub const PAPER: [f32; 4] = [1.0, 0.99, 0.965, 1.0];
pub const RED: [f32; 4] = [0.80, 0.14, 0.14, 1.0];
pub const RED_DEEP: [f32; 4] = [0.57, 0.055, 0.06, 1.0];
pub const SOFT: [f32; 4] = [0.56, 0.55, 0.52, 1.0];
pub const GREY: [f32; 4] = [0.22, 0.23, 0.27, 1.0];

// ── Geometry ─────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn inset(&self, d: f32) -> Rect {
        Rect::new(self.x + d, self.y + d, (self.w - 2.0 * d).max(1.0), (self.h - 2.0 * d).max(1.0))
    }
    pub fn center(&self) -> [f32; 2] {
        [self.x + self.w * 0.5, self.y + self.h * 0.5]
    }
    pub fn pt(&self, rx: f32, ry: f32) -> [f32; 2] {
        [self.x + rx * self.w, self.y + ry * self.h]
    }
}

fn lerp2(a: [f32; 2], b: [f32; 2], t: f32) -> [f32; 2] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

fn dist2(a: [f32; 2], b: [f32; 2]) -> f32 {
    ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt()
}

fn norm2(a: [f32; 2]) -> [f32; 2] {
    let l = dist2([0.0, 0.0], a).max(1e-5);
    [a[0] / l, a[1] / l]
}

fn circle_poly(c: [f32; 2], r: f32, n: usize) -> Vec<[f32; 2]> {
    (0..n)
        .map(|i| {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            [c[0] + a.cos() * r, c[1] + a.sin() * r]
        })
        .collect()
}

fn ellipse_poly(c: [f32; 2], rx: f32, ry: f32, n: usize) -> Vec<[f32; 2]> {
    (0..n)
        .map(|i| {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            [c[0] + a.cos() * rx, c[1] + a.sin() * ry]
        })
        .collect()
}

fn clip_half(poly: &[[f32; 2]], axis: usize, val: f32, greater: bool) -> Vec<[f32; 2]> {
    let inside = |p: &[f32; 2]| {
        if greater {
            p[axis] >= val
        } else {
            p[axis] <= val
        }
    };
    let mut out = Vec::with_capacity(poly.len() + 2);
    let n = poly.len();
    if n == 0 {
        return out;
    }
    for i in 0..n {
        let a = poly[i];
        let b = poly[(i + 1) % n];
        let ia = inside(&a);
        let ib = inside(&b);
        if ia {
            out.push(a);
        }
        if ia != ib {
            let d = b[axis] - a[axis];
            if d.abs() > 1e-9 {
                let t = (val - a[axis]) / d;
                out.push(lerp2(a, b, t));
            }
        }
    }
    out
}

fn clip_poly_rect(poly: &[[f32; 2]], r: Rect) -> Vec<[f32; 2]> {
    let mut p = poly.to_vec();
    p = clip_half(&p, 0, r.x, true);
    p = clip_half(&p, 0, r.right(), false);
    p = clip_half(&p, 1, r.y, true);
    p = clip_half(&p, 1, r.bottom(), false);
    p
}

fn clip_seg_rect(a: [f32; 2], b: [f32; 2], r: Rect) -> Option<([f32; 2], [f32; 2])> {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let mut t0 = 0.0f32;
    let mut t1 = 1.0f32;
    for (p, q) in [
        (-dx, a[0] - r.x),
        (dx, r.right() - a[0]),
        (-dy, a[1] - r.y),
        (dy, r.bottom() - a[1]),
    ] {
        if p.abs() < 1e-9 {
            if q < 0.0 {
                return None;
            }
        } else {
            let t = q / p;
            if p < 0.0 {
                if t > t1 {
                    return None;
                }
                if t > t0 {
                    t0 = t;
                }
            } else {
                if t < t0 {
                    return None;
                }
                if t < t1 {
                    t1 = t;
                }
            }
        }
    }
    Some((
        [a[0] + t0 * dx, a[1] + t0 * dy],
        [a[0] + t1 * dx, a[1] + t1 * dy],
    ))
}

fn hash01(i: u32) -> f32 {
    let mut x = i.wrapping_mul(2654435761).wrapping_add(0x9E3779B9);
    x ^= x >> 13;
    x = x.wrapping_mul(2246822519);
    x ^= x >> 16;
    (x & 0xffff) as f32 / 65535.0
}

// ── Spec: page / panels / layout ─────────────────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Storyboard {
    pub width: f32,
    pub height: f32,
    pub margin: f32,
    pub gutter: f32,
    pub header_h: f32,
    /// Dialogue lettering size in page units.
    pub bubble_size: f32,
    /// Caption lettering size in page units.
    pub caption_size: f32,
    pub pages: Vec<PageSpec>,
}

impl Default for Storyboard {
    fn default() -> Self {
        Self {
            width: 1080.0,
            height: 1560.0,
            margin: 34.0,
            gutter: 20.0,
            header_h: 52.0,
            bubble_size: 26.0,
            caption_size: 18.0,
            pages: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct PageSpec {
    pub title: String,
    pub page_no: u32,
    pub layout: Layout,
    pub panels: Vec<PanelSpec>,
}

impl Default for PageSpec {
    fn default() -> Self {
        Self {
            title: String::new(),
            page_no: 1,
            layout: Layout::default(),
            panels: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Layout {
    /// Each row has a height weight and column width weights.
    Rows(Vec<RowSpec>),
    /// Absolute panel rectangles in page units.
    Custom(Vec<Rect>),
}

impl Default for Layout {
    fn default() -> Self {
        Self::Rows(Vec::new())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct RowSpec {
    pub weight: f32,
    pub cols: Vec<f32>,
}

impl Default for RowSpec {
    fn default() -> Self {
        Self {
            weight: 1.0,
            cols: vec![1.0],
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct PanelSpec {
    pub bg: Bg,
    pub actors: Vec<Actor>,
    pub bubbles: Vec<BubbleSpec>,
    pub sfx: Vec<SfxSpec>,
    pub border: f32,
}

impl Default for PanelSpec {
    fn default() -> Self {
        Self {
            bg: Bg::paper(),
            actors: Vec::new(),
            bubbles: Vec::new(),
            sfx: Vec::new(),
            border: 4.0,
        }
    }
}


// ── Spec: background ─────────────────────────────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Bg {
    pub paper: [f32; 4],
    pub sun: Option<Sun>,
    pub horizon: Option<Horizon>,
    pub city: Option<City>,
    pub speed: Option<Speed>,
    pub grid: Option<Grid>,
    pub rain: Option<[f32; 4]>,
    pub ground_hatch: bool,
}


#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Sun {
    /// Centre in panel-relative coordinates (0..1).
    pub cx: f32,
    pub cy: f32,
    /// Radius as a fraction of panel width.
    pub r: f32,
    pub rim: [f32; 4],
    pub core: [f32; 4],
    pub hatch: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Horizon {
    /// Horizon line as a fraction of panel height.
    pub y: f32,
    pub ground: [f32; 4],
    pub line: [f32; 4],
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct City {
    pub color: [f32; 4],
    pub window: [f32; 4],
    pub count: u32,
    pub min_h: f32,
    pub max_h: f32,
    pub windows: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Speed {
    /// Origin in panel-relative coordinates.
    pub cx: f32,
    pub cy: f32,
    /// Inner radius as a fraction of the panel's small side.
    pub inner: f32,
    pub count: u32,
    pub color: [f32; 4],
    pub width: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Grid {
    /// Spacing as a fraction of panel width.
    pub spacing: f32,
    pub color: [f32; 4],
    pub width: f32,
}

impl Bg {
    pub fn paper() -> Self {
        Self {
            paper: PAPER,
            sun: None,
            horizon: None,
            city: None,
            speed: None,
            grid: None,
            rain: None,
            ground_hatch: false,
        }
    }
}

impl Default for Bg {
    fn default() -> Self {
        Self::paper()
    }
}

// ── Spec: actors ─────────────────────────────────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Actor {
    /// Named pose from the pose library: `stand`, `run`, `swing`, `landing`.
    pub pose: String,
    pub look: Look,
    /// Full figure: (centre x, ground y). Bust: head centre.
    /// Both in panel-relative coordinates (0..1).
    pub anchor: [f32; 2],
    /// Full figure: height as a fraction of panel height.
    /// Bust: head diameter as a fraction of panel height.
    pub height: f32,
    pub flip: bool,
    /// Draw a head-and-shoulders close-up instead of a full figure.
    pub bust: bool,
}

impl Default for Actor {
    fn default() -> Self {
        Self {
            pose: "stand".to_string(),
            look: Look::hero(),
            anchor: [0.5, 0.95],
            height: 0.7,
            flip: false,
            bust: false,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub body: [f32; 4],
    pub accent: [f32; 4],
    pub eye: [f32; 4],
    pub coat: Coat,
    pub hair: Hair,
    pub visor: bool,
    pub scarf: bool,
    pub rim: bool,
    pub shadow: bool,
    /// Limb thickness as a fraction of figure height.
    pub limb_scale: f32,
}

impl Default for Look {
    fn default() -> Self {
        Self::hero()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Coat {
    #[default]
    None,
    Jacket,
    Long,
    Cape,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Hair {
    #[default]
    None,
    Spiky,
    Long,
}

impl Look {
    pub fn hero() -> Self {
        Self {
            body: INK,
            accent: RED,
            eye: PAPER,
            coat: Coat::Long,
            hair: Hair::Spiky,
            visor: true,
            scarf: true,
            rim: true,
            shadow: true,
            limb_scale: 0.048,
        }
    }

    pub fn rival() -> Self {
        Self {
            body: [0.10, 0.11, 0.14, 1.0],
            accent: RED_DEEP,
            eye: RED,
            coat: Coat::Cape,
            hair: Hair::Long,
            visor: false,
            scarf: false,
            rim: true,
            shadow: true,
            limb_scale: 0.042,
        }
    }
}

// ── Spec: lettering ──────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BubbleKind {
    #[default]
    Round,
    Shout,
    Thought,
    Caption,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct BubbleSpec {
    pub kind: BubbleKind,
    pub text: String,
    /// Bubble centre (or caption top-left) in panel-relative coordinates.
    pub anchor: [f32; 2],
    /// Max width as a fraction of panel width. 0 = auto.
    pub width: f32,
    /// Tail target in panel-relative coordinates. None for captions.
    pub tail: Option<[f32; 2]>,
}

impl Default for BubbleSpec {
    fn default() -> Self {
        Self {
            kind: BubbleKind::Round,
            text: String::new(),
            anchor: [0.5, 0.5],
            width: 0.0,
            tail: None,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct SfxSpec {
    pub text: String,
    /// Centre in panel-relative coordinates.
    pub anchor: [f32; 2],
    /// Letter height in page units.
    pub size: f32,
    pub color: [f32; 4],
}

impl Default for SfxSpec {
    fn default() -> Self {
        Self {
            text: String::new(),
            anchor: [0.5, 0.5],
            size: 120.0,
            color: RED,
        }
    }
}

// ── Page builder ─────────────────────────────────────────────────────────

struct Builder {
    page: Page,
    l_bg: usize,
    l_bg_ink: usize,
    l_shadow: usize,
    l_sil: usize,
    l_ink: usize,
    l_detail: usize,
    l_head: usize,
    id: u64,
}

impl Builder {
    fn new(w: f32, h: f32) -> Self {
        let mut page = Page::new(w, h);
        page.layers.clear();
        let names = [
            ("bg", "BACKGROUND"),
            ("bg-ink", "BG INK"),
            ("shadow", "SHADOW"),
            ("sil", "SILHOUETTE"),
            ("ink", "INK"),
            ("detail", "DETAIL"),
            ("head", "HEADER"),
        ];
        for (id, name) in names {
            page.layers.push(Layer::new(id, name));
        }
        page.active_layer = Some("ink".to_string());
        Self {
            page,
            l_bg: 0,
            l_bg_ink: 1,
            l_shadow: 2,
            l_sil: 3,
            l_ink: 4,
            l_detail: 5,
            l_head: 6,
            id: 1,
        }
    }

    fn next_id(&mut self) -> String {
        self.id += 1;
        format!("s{}", self.id)
    }

    fn poly(&mut self, layer: usize, verts: &[[f32; 2]], color: [f32; 4]) {
        if verts.len() < 3 {
            return;
        }
        let id = self.next_id();
        let mut s = ShapeItem::new(id, ShapeKind::Polygon, 0.0, 0.0, 0.0, 0.0, color, 0.0);
        s.fill_color = color;
        s.filled = true;
        s.vertices = verts.to_vec();
        self.page.layers[layer].shapes.push(s);
    }

    fn ellipse(&mut self, layer: usize, c: [f32; 2], rx: f32, ry: f32, color: [f32; 4]) {
        let id = self.next_id();
        let mut s = ShapeItem::new(
            id,
            ShapeKind::Ellipse,
            c[0] - rx,
            c[1] - ry,
            c[0] + rx,
            c[1] + ry,
            [color[0], color[1], color[2], 1.0],
            0.0,
        );
        s.fill_color = color;
        s.filled = true;
        self.page.layers[layer].shapes.push(s);
    }

    fn rect_shape(&mut self, layer: usize, r: Rect, color: [f32; 4]) {
        let verts = [
            [r.x, r.y],
            [r.right(), r.y],
            [r.right(), r.bottom()],
            [r.x, r.bottom()],
        ];
        self.poly(layer, &verts, color);
    }

    fn stroke(&mut self, layer: usize, pts: &[[f32; 2]], width: f32, color: [f32; 4], taper: f32) {
        if pts.len() < 2 {
            return;
        }
        let points: Vec<Point> = pts
            .iter()
            .map(|p| Point::with_pressure(p[0], p[1], 1.0))
            .collect();
        let mut st = Stroke::from_points(points, color, width.max(0.4), BrushType::Ink);
        st.taper = taper.clamp(0.0, 1.0);
        self.page.layers[layer].strokes.push(st);
    }

    fn line(&mut self, layer: usize, a: [f32; 2], b: [f32; 2], width: f32, color: [f32; 4]) {
        self.stroke(layer, &[a, b], width, color, 0.0);
    }

    fn text(&mut self, layer: usize, text: &str, x: f32, y: f32, size: f32, color: [f32; 4]) {
        let mut t = TextItem::new(self.next_id(), text, x, y, size);
        t.color = color;
        self.page.layers[layer].texts.push(t);
    }
}

// ── Layout ───────────────────────────────────────────────────────────────

fn layout_rects(layout: &Layout, content: Rect, gutter: f32) -> Vec<Rect> {
    match layout {
        Layout::Custom(v) => v.clone(),
        Layout::Rows(rows) => {
            let mut out = Vec::new();
            let total: f32 = rows.iter().map(|r| r.weight.max(0.001)).sum();
            let avail_h = content.h - gutter * (rows.len().saturating_sub(1)) as f32;
            let mut y = content.y;
            for row in rows {
                let rh = avail_h * row.weight.max(0.001) / total;
                let total_c: f32 = row.cols.iter().map(|c| c.max(0.001)).sum();
                let avail_w = content.w - gutter * (row.cols.len().saturating_sub(1)) as f32;
                let mut x = content.x;
                for cw in &row.cols {
                    let w = avail_w * cw.max(0.001) / total_c;
                    out.push(Rect::new(x, y, w, rh));
                    x += w + gutter;
                }
                y += rh + gutter;
            }
            out
        }
    }
}

// ── Background drawing ───────────────────────────────────────────────────

fn v2s(v: &V2) -> [f32; 2] {
    [v.x, v.y]
}

fn to_v2(poly: &[[f32; 2]]) -> Vec<V2> {
    poly.iter().map(|p| V2::new(p[0], p[1])).collect()
}

impl Builder {
    fn draw_bg(&mut self, rect: Rect, bg: &Bg) {
        // Sun / halo behind everything.
        if let Some(sun) = &bg.sun {
            let c = [rect.x + sun.cx * rect.w, rect.y + sun.cy * rect.h];
            let r = sun.r * rect.w;
            let rim = clip_poly_rect(&circle_poly(c, r, 72), rect);
            self.poly(self.l_bg, &rim, sun.rim);
            let core = clip_poly_rect(&circle_poly([c[0], c[1] + r * 0.02], r * 0.93, 72), rect);
            self.poly(self.l_bg, &core, sun.core);
            if sun.hatch && core.len() >= 3 {
                let dark = [
                    (sun.rim[0] * 0.75).clamp(0.0, 1.0),
                    (sun.rim[1] * 0.75).clamp(0.0, 1.0),
                    (sun.rim[2] * 0.75).clamp(0.0, 1.0),
                    sun.rim[3],
                ];
                let spans = hatch_polygon(&to_v2(&core), 38.0, (r * 0.075).max(5.0), 0.0);
                for span in spans {
                    let pts: Vec<[f32; 2]> = span.iter().map(v2s).collect();
                    self.stroke(self.l_bg_ink, &pts, (r * 0.006).max(1.0), dark, 0.0);
                }
            }
        }

        // Ground plane.
        let horizon_y = match &bg.horizon {
            Some(h) => rect.y + h.y * rect.h,
            None => rect.bottom(),
        };
        if let Some(h) = &bg.horizon {
            let ground = vec![
                [rect.x, horizon_y],
                [rect.right(), horizon_y],
                [rect.right(), rect.bottom()],
                [rect.x, rect.bottom()],
            ];
            let g = clip_poly_rect(&ground, rect);
            self.poly(self.l_bg, &g, h.ground);
        }

        // Skyline.
        if let Some(city) = &bg.city {
            self.draw_city(rect, horizon_y, city);
        }

        // Horizon line.
        if let Some(h) = &bg.horizon {
            self.rect_shape(
                self.l_bg,
                Rect::new(rect.x, horizon_y - 1.2, rect.w, 2.4),
                h.line,
            );
        }

        // Speed lines on top of the sky.
        if let Some(s) = &bg.speed {
            self.draw_speed(rect, s);
        }

        // Editorial grid.
        if let Some(g) = &bg.grid {
            let step = (rect.w * g.spacing).max(8.0);
            let mut x = rect.x + step;
            while x < rect.right() - 1.0 {
                self.line(self.l_bg_ink, [x, rect.y], [x, rect.bottom()], g.width, g.color);
                x += step;
            }
            let mut y = rect.y + step;
            while y < rect.bottom() - 1.0 {
                self.line(self.l_bg_ink, [rect.x, y], [rect.right(), y], g.width, g.color);
                y += step;
            }
        }

        // Rain hatch.
        if let Some(rain) = &bg.rain {
            let quad = [
                [rect.x, rect.y],
                [rect.right(), rect.y],
                [rect.right(), rect.bottom()],
                [rect.x, rect.bottom()],
            ];
            let spans = hatch_polygon(&to_v2(&quad), 78.0, (rect.w * 0.048).max(10.0), 0.30);
            for span in spans {
                let pts: Vec<[f32; 2]> = span.iter().map(v2s).collect();
                self.stroke(self.l_bg_ink, &pts, 1.1, *rain, 0.0);
            }
        }

        // Ground hatching.
        if bg.ground_hatch {
            let gy = horizon_y.max(rect.y);
            let ground = vec![
                [rect.x, gy],
                [rect.right(), gy],
                [rect.right(), rect.bottom()],
                [rect.x, rect.bottom()],
            ];
            let spans = hatch_polygon(&to_v2(&ground), 42.0, (rect.w * 0.020).max(8.0), 0.0);
            for span in spans {
                let pts: Vec<[f32; 2]> = span.iter().map(v2s).collect();
                self.stroke(self.l_bg_ink, &pts, 1.5, SOFT, 0.0);
            }
        }
    }

    fn draw_city(&mut self, rect: Rect, horizon_y: f32, city: &City) {
        let n = city.count.max(1);
        let slot = rect.w / n as f32;
        for i in 0..n {
            let bw = slot * (0.58 + 0.34 * hash01(i * 13 + 1));
            let bx = rect.x + i as f32 * slot + (slot - bw) * 0.5;
            let hh = rect.h * (city.min_h + (city.max_h - city.min_h) * hash01(i * 7 + 3));
            let top = (horizon_y - hh).max(rect.y + 2.0);
            let b = vec![
                [bx, horizon_y],
                [bx, top],
                [bx + bw, top],
                [bx + bw, horizon_y],
            ];
            let b = clip_poly_rect(&b, rect);
            self.poly(self.l_bg, &b, city.color);
            // A handful of lit windows.
            for w in 0..city.windows {
                let f = hash01(i * 31 + w * 5 + 7);
                let g = hash01(i * 17 + w * 11 + 2);
                let wx = bx + bw * (0.18 + 0.66 * f);
                let wy = top + (horizon_y - top) * (0.12 + 0.72 * g);
                let ww = bw * 0.07;
                let wh = rect.h * 0.012;
                if wy + wh < horizon_y {
                    self.rect_shape(self.l_bg, Rect::new(wx, wy, ww, wh), city.window);
                }
            }
        }
    }

    fn draw_speed(&mut self, rect: Rect, s: &Speed) {
        let c = [rect.x + s.cx * rect.w, rect.y + s.cy * rect.h];
        let inner = s.inner * rect.w.min(rect.h);
        let far = rect.w.max(rect.h) * 1.7;
        for i in 0..s.count {
            let a = i as f32 / s.count as f32 * std::f32::consts::TAU + 0.17;
            let r0 = inner * (0.8 + 0.5 * hash01(i * 3 + 1));
            let p0 = [c[0] + a.cos() * r0, c[1] + a.sin() * r0];
            let p1 = [c[0] + a.cos() * far, c[1] + a.sin() * far];
            if let Some((q0, q1)) = clip_seg_rect(p0, p1, rect) {
                self.line(self.l_bg_ink, q0, q1, s.width, s.color);
            }
        }
    }
}

// ── Figures ──────────────────────────────────────────────────────────────

#[derive(Clone, Copy)]
struct Pose2 {
    head: [f32; 2],
    neck: [f32; 2],
    chest: [f32; 2],
    pelvis: [f32; 2],
    ls: [f32; 2],
    rs: [f32; 2],
    le: [f32; 2],
    re: [f32; 2],
    lw: [f32; 2],
    rw: [f32; 2],
    lh: [f32; 2],
    rh: [f32; 2],
    lk: [f32; 2],
    rk: [f32; 2],
    la: [f32; 2],
    ra: [f32; 2],
    hr: f32,
}

impl Pose2 {
    fn from(r: &ResolvedJoints, hr: f32) -> Self {
        let p = |v: V2| [v.x, v.y];
        Self {
            head: p(r.head),
            neck: p(r.neck),
            chest: p(r.chest),
            pelvis: p(r.pelvis),
            ls: p(r.l_shoulder),
            rs: p(r.r_shoulder),
            le: p(r.l_elbow),
            re: p(r.r_elbow),
            lw: p(r.l_wrist),
            rw: p(r.r_wrist),
            lh: p(r.l_hip),
            rh: p(r.r_hip),
            lk: p(r.l_knee),
            rk: p(r.r_knee),
            la: p(r.l_ankle),
            ra: p(r.r_ankle),
            hr,
        }
    }

    fn all(&self) -> [[f32; 2]; 16] {
        [
            self.head, self.neck, self.chest, self.pelvis, self.ls, self.rs, self.le, self.re,
            self.lw, self.rw, self.lh, self.rh, self.lk, self.rk, self.la, self.ra,
        ]
    }

    fn bbox(&self) -> (f32, f32, f32, f32) {
        let mut minx = f32::INFINITY;
        let mut miny = f32::INFINITY;
        let mut maxx = f32::NEG_INFINITY;
        let mut maxy = f32::NEG_INFINITY;
        for p in self.all() {
            minx = minx.min(p[0]);
            miny = miny.min(p[1]);
            maxx = maxx.max(p[0]);
            maxy = maxy.max(p[1]);
        }
        minx = minx.min(self.head[0] - self.hr);
        maxx = maxx.max(self.head[0] + self.hr);
        miny = miny.min(self.head[1] - self.hr * 1.35);
        maxy = maxy.max(self.head[1] + self.hr);
        (minx, miny, maxx, maxy)
    }

    fn scale(&mut self, s: f32) {
        for p in self.all_mut() {
            p[0] *= s;
            p[1] *= s;
        }
        self.hr *= s;
    }

    fn translate(&mut self, dx: f32, dy: f32) {
        for p in self.all_mut() {
            p[0] += dx;
            p[1] += dy;
        }
    }

    fn mirror(&mut self, cx: f32) {
        for p in self.all_mut() {
            p[0] = 2.0 * cx - p[0];
        }
    }

    fn all_mut(&mut self) -> [&mut [f32; 2]; 16] {
        [
            &mut self.head,
            &mut self.neck,
            &mut self.chest,
            &mut self.pelvis,
            &mut self.ls,
            &mut self.rs,
            &mut self.le,
            &mut self.re,
            &mut self.lw,
            &mut self.rw,
            &mut self.lh,
            &mut self.rh,
            &mut self.lk,
            &mut self.rk,
            &mut self.la,
            &mut self.ra,
        ]
    }
}

impl Builder {
    fn limb(&mut self, pts: &[[f32; 2]], w: f32, color: [f32; 4]) {
        self.stroke(self.l_sil, pts, w, color, 0.0);
        for p in pts {
            self.ellipse(self.l_sil, *p, w * 0.5, w * 0.5, color);
        }
    }

    fn spiky_hair_at(&mut self, head: [f32; 2], hr: f32, color: [f32; 4]) {
        let n = 13;
        let a0 = 198.0f32.to_radians();
        let a1 = 342.0f32.to_radians();
        let mut pts = Vec::with_capacity(n + 6);
        for i in 0..=n {
            let a = a0 + (a1 - a0) * i as f32 / n as f32;
            let rad = hr * (1.05 + if i % 2 == 0 { 0.26 } else { 0.02 });
            pts.push([head[0] + a.cos() * rad * 0.96, head[1] + a.sin() * rad * 1.08]);
        }
        pts.push([head[0] + hr * 0.98, head[1] - hr * 0.10]);
        pts.push([head[0] + hr * 0.38, head[1] - hr * 0.02]);
        pts.push([head[0] - hr * 0.20, head[1] - hr * 0.10]);
        pts.push([head[0] - hr * 0.98, head[1] - hr * 0.16]);
        self.poly(self.l_sil, &pts, color);
    }

    fn long_hair_at(&mut self, head: [f32; 2], hr: f32, color: [f32; 4]) {
        let l = vec![
            [head[0] - hr * 0.72, head[1] - hr * 0.30],
            [head[0] - hr * 1.12, head[1] + hr * 1.55],
            [head[0] - hr * 0.55, head[1] + hr * 1.85],
            [head[0] - hr * 0.50, head[1] + hr * 0.20],
        ];
        self.poly(self.l_sil, &l, color);
        let r = vec![
            [head[0] + hr * 0.72, head[1] - hr * 0.30],
            [head[0] + hr * 1.12, head[1] + hr * 1.45],
            [head[0] + hr * 0.55, head[1] + hr * 1.75],
            [head[0] + hr * 0.50, head[1] + hr * 0.20],
        ];
        self.poly(self.l_sil, &r, color);
    }

    fn details_at(&mut self, head: [f32; 2], neck: [f32; 2], hr: f32, t: f32, look: &Look) {
        // Rim light on the upper-left skull.
        if look.rim {
            let mut arc = Vec::new();
            for i in 0..=16 {
                let ang = (198.0 + 126.0 * i as f32 / 16.0).to_radians();
                arc.push([
                    head[0] + hr * 1.02 * ang.cos(),
                    head[1] + hr * 1.04 * ang.sin(),
                ]);
            }
            self.stroke(self.l_detail, &arc, (hr * 0.055).max(1.2), PAPER, 0.25);
        }

        // Eyes / visor.
        if look.visor {
            let vc = [head[0], head[1] - hr * 0.04];
            let vw = hr * 1.02;
            let vh = hr * 0.19;
            let visor = vec![
                [vc[0] - vw, vc[1] + hr * 0.10],
                [vc[0] + vw, vc[1] - hr * 0.06],
                [vc[0] + vw, vc[1] - hr * 0.06 + vh],
                [vc[0] - vw, vc[1] + hr * 0.10 + vh],
            ];
            self.poly(self.l_detail, &visor, look.accent);
            let slit = vec![
                [vc[0] - vw * 0.82, vc[1] + hr * 0.13],
                [vc[0] + vw * 0.76, vc[1] - hr * 0.01],
                [vc[0] + vw * 0.76, vc[1] + hr * 0.045],
                [vc[0] - vw * 0.82, vc[1] + hr * 0.185],
            ];
            self.poly(self.l_detail, &slit, look.eye);
        } else {
            for sgn in [-1.0f32, 1.0] {
                let ex = head[0] + sgn * hr * 0.42;
                let ey = head[1] - hr * 0.06;
                let eye = vec![
                    [ex - sgn * hr * 0.20, ey - hr * 0.03],
                    [ex + sgn * hr * 0.20, ey - hr * 0.10],
                    [ex + sgn * hr * 0.16, ey + hr * 0.06],
                    [ex - sgn * hr * 0.16, ey + hr * 0.05],
                ];
                self.poly(self.l_detail, &eye, look.eye);
            }
        }

        // Hair highlight cuts.
        if look.hair != Hair::None {
            for k in 0..3 {
                let off = (k as f32 - 1.0) * hr * 0.35;
                let a0 = [head[0] + off - hr * 0.10, head[1] - hr * 0.95];
                let a1 = [head[0] + off + hr * 0.05, head[1] - hr * 0.55];
                self.stroke(self.l_detail, &[a0, a1], (hr * 0.045).max(1.0), look.eye, 0.3);
            }
        }

        // Scarf around the neck with a trailing end.
        if look.scarf {
            let nw = hr * 0.44;
            let scarf = vec![
                [neck[0] - nw, neck[1] + hr * 0.04],
                [neck[0] + nw, neck[1] - hr * 0.03],
                [neck[0] + nw + t * 0.14, neck[1] + t * 0.11],
                [neck[0] - nw + t * 0.12, neck[1] + t * 0.13],
            ];
            self.poly(self.l_detail, &scarf, look.accent);
        }
    }

    fn draw_actor_legacy(&mut self, rect: Rect, a: &Actor) {
        if a.bust {
            self.draw_bust(rect, a);
            return;
        }
        let (joints, hr_local) = pose_joints(&a.pose, 0.0, 0.0, 1000.0);
        let rj = joints.resolve();
        let mut p = Pose2::from(&rj, hr_local);
        let (_, miny, _, maxy) = p.bbox();
        let target = (a.height * rect.h).max(10.0);
        let s = target / (maxy - miny).max(1.0);
        p.scale(s);
        let (bminx, _, bmaxx, bmaxy) = p.bbox();
        let cx = rect.x + a.anchor[0] * rect.w;
        let ground = rect.y + a.anchor[1] * rect.h;
        p.translate(cx - (bminx + bmaxx) * 0.5, ground - bmaxy);
        if a.flip {
            p.mirror(cx);
        }

        let t = target;
        let body = a.look.body;
        let lw = (t * a.look.limb_scale).clamp(2.0, 80.0);
        let hr = p.hr;
        let dir = if a.flip { -1.0 } else { 1.0 };

        if a.look.shadow {
            self.ellipse(
                self.l_shadow,
                [cx, ground + t * 0.012],
                t * 0.20,
                t * 0.032,
                [0.02, 0.02, 0.03, 0.18],
            );
        }

        // Coat behind the body.
        match a.look.coat {
            Coat::None => {}
            _ => self.draw_coat(&p, a, t, body),
        }

        // Legs and feet.
        self.limb(&[p.lh, p.lk, p.la], lw * 0.98, body);
        self.limb(&[p.rh, p.rk, p.ra], lw * 0.98, body);
        for ankle in [p.la, p.ra] {
            let toe = [ankle[0] + dir * t * 0.075, ankle[1] + t * 0.008];
            let heel = [ankle[0] - dir * t * 0.018, ankle[1] + t * 0.012];
            self.poly(self.l_sil, &[ankle, toe, heel], body);
        }

        // Arms and hands.
        self.limb(&[p.ls, p.le, p.lw], lw * 0.86, body);
        self.limb(&[p.rs, p.re, p.rw], lw * 0.86, body);
        self.ellipse(self.l_sil, p.lw, lw * 0.80, lw * 0.80, body);
        self.ellipse(self.l_sil, p.rw, lw * 0.80, lw * 0.80, body);

        // Torso.
        let sw = dist2(p.ls, p.rs);
        let inward = sw * 0.10;
        let wl = lerp2(p.ls, p.lh, 0.58);
        let wr = lerp2(p.rs, p.rh, 0.58);
        let torso = vec![
            p.ls,
            p.rs,
            [wr[0] - inward, wr[1]],
            p.rh,
            p.lh,
            [wl[0] + inward, wl[1]],
        ];
        self.poly(self.l_sil, &torso, body);

        // Neck and head.
        self.stroke(
            self.l_sil,
            &[p.neck, [p.head[0], p.head[1] + hr * 0.2]],
            lw * 0.95,
            body,
            0.0,
        );
        self.ellipse(self.l_sil, p.head, hr * 0.92, hr * 1.0, body);

        match a.look.hair {
            Hair::None => {}
            Hair::Spiky => self.spiky_hair_at(p.head, hr, body),
            Hair::Long => {
                self.spiky_hair_at(p.head, hr, body);
                self.long_hair_at(p.head, hr, body);
            }
        }

        self.details_at(p.head, p.neck, hr, t, &a.look);
    }

    fn draw_coat(&mut self, p: &Pose2, a: &Actor, t: f32, body: [f32; 4]) {
        let hr = p.hr;
        let wind = if a.flip { -1.0 } else { 1.0 } * t * 0.06;
        let (hem, flare) = match a.look.coat {
            Coat::Long => (p.la[1].max(p.ra[1]) + t * 0.10, t * 0.10),
            Coat::Cape => (p.la[1].max(p.ra[1]) + t * 0.15, t * 0.17),
            Coat::Jacket => (p.pelvis[1] + t * 0.16, t * 0.05),
            Coat::None => return,
        };
        let coat = vec![
            [p.ls[0] - hr * 0.30, p.ls[1] + hr * 0.15],
            [p.rs[0] + hr * 0.30, p.rs[1] + hr * 0.15],
            [p.rh[0] + flare + wind, hem],
            [p.lh[0] - flare * 0.5 + wind * 1.3, hem + t * 0.02],
            [p.lh[0] - flare * 0.2, p.pelvis[1] + t * 0.10],
            [p.ls[0] - flare * 0.3, p.pelvis[1] + t * 0.10],
        ];
        self.poly(self.l_sil, &coat, body);
    }

    fn draw_bust(&mut self, rect: Rect, a: &Actor) {
        let cx = rect.x + a.anchor[0] * rect.w;
        let cy = rect.y + a.anchor[1] * rect.h;
        let hr = (rect.h * a.height * 0.5).max(10.0);
        let body = a.look.body;
        let bottom = rect.bottom() - 1.0;

        // Shoulders / chest filling the lower frame.
        let neck_y = cy + hr * 0.90;
        let torso = vec![
            [cx - hr * 0.40, neck_y],
            [cx + hr * 0.40, neck_y],
            [cx + hr * 2.35, bottom],
            [cx - hr * 2.35, bottom],
        ];
        self.poly(self.l_sil, &torso, body);
        // Neck.
        self.rect_shape(
            self.l_sil,
            Rect::new(cx - hr * 0.34, cy + hr * 0.55, hr * 0.68, hr * 0.55),
            body,
        );

        if a.look.shadow {
            self.ellipse(
                self.l_shadow,
                [cx, bottom + hr * 0.10],
                hr * 1.5,
                hr * 0.25,
                [0.02, 0.02, 0.03, 0.14],
            );
        }

        // Head.
        self.ellipse(self.l_sil, [cx, cy], hr * 0.92, hr * 1.02, body);
        match a.look.hair {
            Hair::None => {}
            Hair::Spiky => self.spiky_hair_at([cx, cy], hr, body),
            Hair::Long => {
                self.spiky_hair_at([cx, cy], hr, body);
                self.long_hair_at([cx, cy], hr, body);
            }
        }

        // Collar band across the shoulders.
        let coll = vec![
            [cx - hr * 0.95, neck_y - hr * 0.05],
            [cx + hr * 0.95, neck_y - hr * 0.05],
            [cx + hr * 1.15, neck_y + hr * 0.35],
            [cx - hr * 1.15, neck_y + hr * 0.35],
        ];
        self.poly(self.l_detail, &coll, if a.look.scarf { a.look.accent } else { a.look.body });

        self.details_at([cx, cy], [cx, cy + hr * 0.85], hr, hr * 2.4, &a.look);
    }
}

// ── Figures v2: readable ink silhouettes ─────────────────────────────────

impl Builder {
    /// A tapered segment with round joint caps. Widths are half-widths.
    fn taper_seg(&mut self, a: [f32; 2], b: [f32; 2], wa: f32, wb: f32, color: [f32; 4]) {
        let d = norm2([b[0] - a[0], b[1] - a[1]]);
        let n = [-d[1], d[0]];
        let poly = [
            [a[0] + n[0] * wa, a[1] + n[1] * wa],
            [b[0] + n[0] * wb, b[1] + n[1] * wb],
            [b[0] - n[0] * wb, b[1] - n[1] * wb],
            [a[0] - n[0] * wa, a[1] - n[1] * wa],
        ];
        self.poly(self.l_sil, &poly, color);
        self.ellipse(self.l_sil, a, wa, wa, color);
        self.ellipse(self.l_sil, b, wb, wb, color);
    }

    fn taper_chain(&mut self, pts: &[[f32; 2]], ws: &[f32], color: [f32; 4]) {
        if pts.len() < 2 || ws.is_empty() {
            return;
        }
        for i in 0..pts.len() - 1 {
            let wa = ws.get(i).copied().unwrap_or(ws[0]);
            let wb = ws.get(i + 1).copied().unwrap_or(ws[ws.len() - 1]);
            self.taper_seg(pts[i], pts[i + 1], wa, wb, color);
        }
    }

    /// A head with a jaw and a chin, not a plain circle.
    fn head_shape(&mut self, c: [f32; 2], hr: f32, color: [f32; 4]) {
        let pts = [
            [c[0] - hr * 0.92, c[1] - hr * 0.05],
            [c[0] - hr * 0.78, c[1] - hr * 0.72],
            [c[0] - hr * 0.38, c[1] - hr * 1.02],
            [c[0] + hr * 0.38, c[1] - hr * 1.02],
            [c[0] + hr * 0.78, c[1] - hr * 0.72],
            [c[0] + hr * 0.92, c[1] - hr * 0.05],
            [c[0] + hr * 0.72, c[1] + hr * 0.55],
            [c[0] + hr * 0.32, c[1] + hr * 0.92],
            [c[0], c[1] + hr * 1.04],
            [c[0] - hr * 0.32, c[1] + hr * 0.92],
            [c[0] - hr * 0.72, c[1] + hr * 0.55],
        ];
        self.poly(self.l_sil, &pts, color);
    }

    /// A short spiked hair cap with a fringe, not a crown.
    fn spiky_cap(&mut self, c: [f32; 2], hr: f32, color: [f32; 4]) {
        let n = 7;
        let a0 = 196.0f32.to_radians();
        let a1 = 344.0f32.to_radians();
        let mut pts = Vec::with_capacity(n + 7);
        for i in 0..=n {
            let a = a0 + (a1 - a0) * i as f32 / n as f32;
            let spike = if i % 2 == 0 { 1.0 } else { 0.55 };
            let rad = hr * (1.01 + 0.17 * spike);
            pts.push([c[0] + a.cos() * rad, c[1] + a.sin() * rad]);
        }
        pts.push([c[0] + hr * 0.96, c[1] - hr * 0.10]);
        pts.push([c[0] + hr * 0.45, c[1] - hr * 0.02]);
        pts.push([c[0] + hr * 0.10, c[1] - hr * 0.20]);
        pts.push([c[0] - hr * 0.35, c[1] - hr * 0.02]);
        pts.push([c[0] - hr * 0.96, c[1] - hr * 0.12]);
        self.poly(self.l_sil, &pts, color);
    }

    fn hair_back(&mut self, c: [f32; 2], hr: f32, style: Hair, color: [f32; 4]) {
        if style != Hair::Long {
            return;
        }
        let back = [
            [c[0] - hr * 1.12, c[1] - hr * 0.20],
            [c[0] - hr * 1.18, c[1] + hr * 0.55],
            [c[0] - hr * 0.85, c[1] + hr * 1.35],
            [c[0] - hr * 0.25, c[1] + hr * 1.52],
            [c[0] + hr * 0.25, c[1] + hr * 1.52],
            [c[0] + hr * 0.85, c[1] + hr * 1.35],
            [c[0] + hr * 1.18, c[1] + hr * 0.55],
            [c[0] + hr * 1.12, c[1] - hr * 0.20],
            [c[0] + hr * 0.60, c[1] - hr * 0.85],
            [c[0] - hr * 0.60, c[1] - hr * 0.85],
        ];
        self.poly(self.l_sil, &back, color);
    }

    fn hair_cap(&mut self, c: [f32; 2], hr: f32, style: Hair, color: [f32; 4]) {
        if style != Hair::None {
            self.spiky_cap(c, hr, color);
        }
    }

    fn face_detail(&mut self, head: [f32; 2], hr: f32, look: &Look) {
        if look.visor {
            let vc = [head[0], head[1] - hr * 0.06];
            let vw = hr * 0.84;
            let vh = hr * 0.14;
            let visor = [
                [vc[0] - vw, vc[1] + hr * 0.05],
                [vc[0] + vw, vc[1] - hr * 0.04],
                [vc[0] + vw, vc[1] - hr * 0.04 + vh],
                [vc[0] - vw, vc[1] + hr * 0.05 + vh],
            ];
            self.poly(self.l_detail, &visor, look.accent);
            let glint = [
                [vc[0] + vw * 0.26, vc[1] + hr * 0.015],
                [vc[0] + vw * 0.66, vc[1] - hr * 0.022],
                [vc[0] + vw * 0.66, vc[1] + hr * 0.018],
                [vc[0] + vw * 0.26, vc[1] + hr * 0.055],
            ];
            self.poly(self.l_detail, &glint, look.eye);
        } else {
            for sgn in [-1.0f32, 1.0] {
                let ex = head[0] + sgn * hr * 0.40;
                let ey = head[1] - hr * 0.05;
                let eye = [
                    [ex - sgn * hr * 0.18, ey - hr * 0.02],
                    [ex + sgn * hr * 0.20, ey - hr * 0.10],
                    [ex + sgn * hr * 0.15, ey + hr * 0.04],
                    [ex - sgn * hr * 0.14, ey + hr * 0.05],
                ];
                self.poly(self.l_detail, &eye, look.eye);
            }
            // Mouth line.
            self.stroke(
                self.l_detail,
                &[
                    [head[0] - hr * 0.16, head[1] + hr * 0.54],
                    [head[0] + hr * 0.16, head[1] + hr * 0.50],
                ],
                (hr * 0.035).max(0.8),
                [look.accent[0], look.accent[1], look.accent[2], 0.8],
                0.2,
            );
        }

        // A single glint on the eye (the visor has its own reflection).
        if look.rim && !look.visor {
            let gx = head[0] + hr * 0.50;
            let gy = head[1] - hr * 0.10;
            self.ellipse(self.l_detail, [gx, gy], hr * 0.035, hr * 0.035, PAPER);
        }
    }

    fn scarf_at(&mut self, neck: [f32; 2], hr: f32, accent: [f32; 4], clip: Rect) {
        let band = [
            [neck[0] - hr * 0.46, neck[1] - hr * 0.02],
            [neck[0] + hr * 0.46, neck[1] - hr * 0.06],
            [neck[0] + hr * 0.40, neck[1] + hr * 0.13],
            [neck[0] - hr * 0.40, neck[1] + hr * 0.17],
        ];
        let tail_r = [
            [neck[0] + hr * 0.05, neck[1] + hr * 0.10],
            [neck[0] + hr * 1.05, neck[1] + hr * 1.02],
            [neck[0] + hr * 0.90, neck[1] + hr * 1.20],
            [neck[0] - hr * 0.10, neck[1] + hr * 0.38],
        ];
        let tail_l = [
            [neck[0] - hr * 0.10, neck[1] + hr * 0.10],
            [neck[0] - hr * 0.62, neck[1] + hr * 0.72],
            [neck[0] - hr * 0.48, neck[1] + hr * 0.88],
            [neck[0] - hr * 0.22, neck[1] + hr * 0.32],
        ];
        for pts in [band, tail_r, tail_l] {
            let c = clip_poly_rect(&pts, clip);
            self.poly(self.l_detail, &c, accent);
        }
    }

    fn head_rim(&mut self, c: [f32; 2], hr: f32) {
        let jaw = [
            [c[0] - hr * 0.91, c[1] - hr * 0.12],
            [c[0] - hr * 0.86, c[1] + hr * 0.30],
            [c[0] - hr * 0.70, c[1] + hr * 0.62],
            [c[0] - hr * 0.30, c[1] + hr * 0.94],
            [c[0] + hr * 0.02, c[1] + hr * 1.04],
        ];
        self.stroke(
            self.l_detail,
            &jaw,
            (hr * 0.030).max(1.2),
            [0.90, 0.88, 0.84, 0.9],
            0.15,
        );
    }

    /// A short collar + one hanging end for busts. The full scarf tails read as
    /// a bow tie at close-up scale, so close-ups get their own tailoring.
    fn collar_at(&mut self, c: [f32; 2], hr: f32, accent: [f32; 4]) {
        let band = [
            [c[0] - hr * 0.48, c[1] - hr * 0.03],
            [c[0] + hr * 0.48, c[1] - hr * 0.06],
            [c[0] + hr * 0.42, c[1] + hr * 0.09],
            [c[0] - hr * 0.42, c[1] + hr * 0.07],
        ];
        let tail = [
            [c[0] + hr * 0.22, c[1] + hr * 0.05],
            [c[0] + hr * 0.42, c[1] + hr * 0.46],
            [c[0] + hr * 0.24, c[1] + hr * 0.42],
            [c[0] + hr * 0.08, c[1] + hr * 0.08],
        ];
        self.poly(self.l_detail, &band, accent);
        self.poly(self.l_detail, &tail, accent);
    }

    fn coat_shape(&mut self, p: &Pose2, a: &Actor, t: f32, body: [f32; 4], ground: f32) {
        let cx = (p.ls[0] + p.rs[0]) * 0.5;
        let sh_half = dist2(p.ls, p.rs) * 0.5;
        let waist_y = p.chest[1] + (p.pelvis[1] - p.chest[1]) * 0.45;
        let waist_half = sh_half * 0.60;
        let hip_half = sh_half * 0.66;
        let flare = sh_half * 0.45;
        match a.look.coat {
            Coat::None => {}
            Coat::Cape => {
                let hem = (p.lk[1] + t * 0.12).min(ground - 0.5);
                let hem_half = sh_half * 1.95;
                let top_y = p.ls[1] - t * 0.01;
                let cape = [
                    [cx - sh_half * 1.10, top_y],
                    [cx + sh_half * 1.10, p.rs[1] - t * 0.01],
                    [cx + hem_half, hem],
                    [cx + hem_half * 0.35, hem - t * 0.05],
                    [cx - hem_half * 0.35, hem],
                    [cx - hem_half, hem - t * 0.03],
                ];
                self.poly(self.l_sil, &cape, a.look.accent);
            }
            Coat::Long => {
                let hem = (p.la[1].max(p.ra[1]) - t * 0.03).min(ground - t * 0.05);
                let coat = [
                    [cx - waist_half, waist_y],
                    [cx + waist_half, waist_y],
                    [cx + hip_half + flare, hem],
                    [cx - hip_half - flare * 0.6, hem],
                ];
                self.poly(self.l_sil, &coat, body);
                let by = waist_y + t * 0.05;
                let bh = (t * 0.014).max(1.5);
                let belt = [
                    [cx - waist_half * 0.94, by - bh * 0.5],
                    [cx + waist_half * 0.94, by - bh * 0.5 - t * 0.004],
                    [cx + waist_half * 0.94, by + bh * 0.5 - t * 0.004],
                    [cx - waist_half * 0.94, by + bh * 0.5],
                ];
                self.poly(self.l_detail, &belt, a.look.accent);
            }
            Coat::Jacket => {
                let hem2 = (p.pelvis[1] + t * 0.16)
                    .min(p.la[1].max(p.ra[1]) - t * 0.03);
                let coat = [
                    [cx - waist_half, waist_y],
                    [cx + waist_half, waist_y],
                    [cx + hip_half * 1.12, hem2],
                    [cx - hip_half * 1.12, hem2],
                ];
                self.poly(self.l_sil, &coat, body);
            }
        }
    }

    fn draw_actor(&mut self, rect: Rect, a: &Actor) {
        if a.bust {
            self.draw_bust_v2(rect, a);
            return;
        }
        let (joints, hr_local) = pose_joints(&a.pose, 0.0, 0.0, 1000.0);
        let rj = joints.resolve();
        let mut p = Pose2::from(&rj, hr_local);
        let (_, miny, _, maxy) = p.bbox();
        let target = (a.height * rect.h).max(10.0);
        let s = target / (maxy - miny).max(1.0);
        p.scale(s);
        let (bminx, _, bmaxx, bmaxy) = p.bbox();
        let cx = rect.x + a.anchor[0] * rect.w;
        let ground = rect.y + a.anchor[1] * rect.h;
        p.translate(cx - (bminx + bmaxx) * 0.5, ground - bmaxy);
        if a.flip {
            p.mirror(cx);
        }

        let t = target;
        let body = a.look.body;
        let lw = (t * a.look.limb_scale).clamp(2.0, 80.0);
        let hr = p.hr * 1.06;
        let dir = if a.flip { -1.0 } else { 1.0 };

        if a.look.shadow {
            let shadow = clip_poly_rect(
                &ellipse_poly([cx, ground + t * 0.010], t * 0.19, t * 0.030, 48),
                rect,
            );
            self.poly(self.l_shadow, &shadow, [0.02, 0.02, 0.03, 0.18]);
        }

        self.coat_shape(&p, a, t, body, ground);

        // Legs: thigh → knee → ankle.
        let thigh = lw * 1.18;
        let knee = lw * 0.86;
        let ankle = lw * 0.52;
        self.taper_chain(&[p.lh, p.lk, p.la], &[thigh, knee, ankle], body);
        self.taper_chain(&[p.rh, p.rk, p.ra], &[thigh, knee, ankle], body);
        for ank in [p.la, p.ra] {
            let boot = [
                [ank[0] - dir * t * 0.012, ank[1] - t * 0.030],
                [ank[0] + dir * t * 0.080, ank[1] - t * 0.006],
                [ank[0] + dir * t * 0.082, ank[1] + t * 0.020],
                [ank[0] - dir * t * 0.026, ank[1] + t * 0.022],
            ];
            self.poly(self.l_sil, &boot, body);
        }

        // Torso: shoulders → waist → hips.
        let sh_half = dist2(p.ls, p.rs) * 0.5;
        let waist_y = p.chest[1] + (p.pelvis[1] - p.chest[1]) * 0.55;
        let waist_half = sh_half * 0.52;
        let hip_half = sh_half * 0.62;
        let (lsh, rsh) = if p.ls[0] <= p.rs[0] {
            (p.ls, p.rs)
        } else {
            (p.rs, p.ls)
        };
        let torso = [
            lsh,
            rsh,
            [p.pelvis[0] + waist_half, waist_y],
            [p.pelvis[0] + hip_half, p.pelvis[1]],
            [p.pelvis[0] - hip_half, p.pelvis[1]],
            [p.pelvis[0] - waist_half, waist_y],
        ];
        self.poly(self.l_sil, &torso, body);

        // Arms: shoulder → elbow → wrist.
        let upper = lw * 0.92;
        let elbow = lw * 0.74;
        let wrist = lw * 0.50;
        self.taper_chain(&[p.ls, p.le, p.lw], &[upper, elbow, wrist], body);
        self.taper_chain(&[p.rs, p.re, p.rw], &[upper, elbow, wrist], body);
        self.ellipse(self.l_sil, p.lw, lw * 0.68, lw * 0.68, body);
        self.ellipse(self.l_sil, p.rw, lw * 0.68, lw * 0.68, body);

        // Neck.
        self.taper_seg(
            [p.neck[0], p.neck[1] - t * 0.01],
            [p.head[0], p.head[1] + hr * 0.55],
            lw * 0.75,
            lw * 0.62,
            body,
        );

        // Head, hair, face.
        self.hair_back(p.head, hr, a.look.hair, body);
        self.head_shape(p.head, hr, body);
        self.hair_cap(p.head, hr, a.look.hair, body);
        self.face_detail(p.head, hr, &a.look);
        if a.look.scarf {
            self.scarf_at(p.neck, hr, a.look.accent, rect);
        }
        if a.look.rim {
            self.head_rim(p.head, hr);
        }
    }

    fn draw_bust_v2(&mut self, rect: Rect, a: &Actor) {
        let cx = rect.x + a.anchor[0] * rect.w;
        let cy = rect.y + a.anchor[1] * rect.h;
        let hr = (rect.h * a.height * 0.5).max(10.0);
        let body = a.look.body;
        let bottom = rect.bottom() - 1.0;
        let sh_y = cy + hr * 1.25;
        let max_half = (rect.w * 0.5 - 3.0)
            .min(cx - rect.x - 3.0)
            .min(rect.right() - cx - 3.0)
            .max(hr * 0.8);
        let half = (hr * 2.30).min(max_half);

        let torso = [
            [cx - hr * 0.38, sh_y],
            [cx + hr * 0.38, sh_y],
            [cx + half * 0.60, sh_y + hr * 0.30],
            [cx + half, bottom],
            [cx - half, bottom],
            [cx - half * 0.60, sh_y + hr * 0.30],
        ];
        self.poly(self.l_sil, &torso, body);
        self.rect_shape(
            self.l_sil,
            Rect::new(cx - hr * 0.33, cy + hr * 0.75, hr * 0.66, hr * 0.62),
            body,
        );

        if a.look.scarf {
            self.collar_at([cx, cy + hr * 1.12], hr, a.look.accent);
        }

        self.hair_back([cx, cy], hr, a.look.hair, body);
        self.head_shape([cx, cy], hr * 1.04, body);
        self.hair_cap([cx, cy], hr, a.look.hair, body);
        self.face_detail([cx, cy], hr, &a.look);
        if a.look.rim {
            self.head_rim([cx, cy], hr);
        }
    }
}

// ── Compiler ─────────────────────────────────────────────────────────────

impl Storyboard {
    pub fn content_rect(&self) -> Rect {
        Rect::new(
            self.margin,
            self.margin + self.header_h,
            self.width - 2.0 * self.margin,
            self.height - 2.0 * self.margin - self.header_h,
        )
    }

    pub fn compile(&self, font: &FontContext) -> Vec<Page> {
        self.pages.iter().map(|p| self.compile_page(p, font)).collect()
    }

    fn compile_page(&self, pg: &PageSpec, font: &FontContext) -> Page {
        let mut b = Builder::new(self.width, self.height);
        b.page.background = PAPER;

        // Header strip.
        let header_base = self.margin + self.header_h * 0.56;
        b.rect_shape(
            b.l_head,
            Rect::new(self.margin, self.margin + self.header_h * 0.28, 11.0, 11.0),
            RED,
        );
        b.text(
            b.l_head,
            &pg.title.to_uppercase(),
            self.margin + 20.0,
            header_base,
            (self.header_h * 0.34).max(12.0),
            INK,
        );
        let label = format!("PAGE {:02}", pg.page_no);
        let tw = font.measure_text(&label, (self.header_h * 0.28).max(10.0));
        b.text(
            b.l_head,
            &label,
            self.width - self.margin - tw,
            header_base,
            (self.header_h * 0.28).max(10.0),
            SOFT,
        );
        b.line(
            b.l_head,
            [self.margin, self.margin + self.header_h - 6.0],
            [self.width - self.margin, self.margin + self.header_h - 6.0],
            1.2,
            [0.45, 0.44, 0.42, 1.0],
        );

        let content = self.content_rect();
        let rects = layout_rects(&pg.layout, content, self.gutter);

        // Panels first (background fills).
        for (i, spec) in pg.panels.iter().enumerate() {
            let rect = match rects.get(i) {
                Some(r) => *r,
                None => continue,
            };
            let mut panel = Panel::new(format!("p{}", i + 1), rect.x, rect.y, rect.w, rect.h);
            panel.fill_color = spec.bg.paper;
            panel.border = 0.0;
            b.page.panels.push(panel);

            b.draw_bg(rect, &spec.bg);
            for actor in &spec.actors {
                b.draw_actor(rect, actor);
            }
        }

        // Lettering and SFX.
        for (i, spec) in pg.panels.iter().enumerate() {
            let rect = match rects.get(i) {
                Some(r) => *r,
                None => continue,
            };
            for (j, bs) in spec.bubbles.iter().enumerate() {
                let id = format!("b{}-{}", pg.page_no, i * 8 + j);
                b.page.bubbles.push(self.compile_bubble(rect, bs, &id, font));
            }
            for (j, sx) in spec.sfx.iter().enumerate() {
                let id = format!("x{}-{}", pg.page_no, i * 8 + j);
                let mut sfx = SoundEffect::with_id(id, sx.text.clone());
                sfx.x = rect.x + sx.anchor[0] * rect.w;
                sfx.y = rect.y + sx.anchor[1] * rect.h;
                sfx.scale = (sx.size / 26.0).max(0.4);
                sfx.color = sx.color;
                sfx.style = "impact".to_string();
                b.page.sound_effects.push(sfx);
            }
        }

        // Crisp panel borders on top of the art.
        for (i, spec) in pg.panels.iter().enumerate() {
            let rect = match rects.get(i) {
                Some(r) => *r,
                None => continue,
            };
            let w = spec.border.max(0.0);
            if w > 0.0 {
                let pts = [
                    [rect.x, rect.y],
                    [rect.right(), rect.y],
                    [rect.right(), rect.bottom()],
                    [rect.x, rect.bottom()],
                    [rect.x, rect.y],
                ];
                b.stroke(b.l_head, &pts, w, INK, 0.0);
            }
        }

        b.page
    }

    fn compile_bubble(
        &self,
        rect: Rect,
        spec: &BubbleSpec,
        id: &str,
        font: &FontContext,
    ) -> Bubble {
        let caption = spec.kind == BubbleKind::Caption;
        let size = if caption {
            self.caption_size
        } else {
            self.bubble_size
        };
        let pad = size * 0.60;
        let max_w = if spec.width > 0.0 {
            spec.width * rect.w
        } else {
            rect.w * 0.46
        };
        let inner_w = (max_w - 2.0 * pad).max(size * 2.0);
        let lines = font.wrap_text(&spec.text, size, inner_w);
        let text_w = lines
            .iter()
            .map(|l| font.measure_text(l, size))
            .fold(0.0, f32::max);
        let w = (text_w + 2.0 * pad).clamp(size * 3.0, max_w);
        let h = lines.len() as f32 * FontContext::line_height(size) + 2.0 * pad;

        let (x, y) = if caption {
            (
                rect.x + spec.anchor[0] * rect.w,
                rect.y + spec.anchor[1] * rect.h,
            )
        } else {
            let cx = rect.x + spec.anchor[0] * rect.w;
            let cy = rect.y + spec.anchor[1] * rect.h;
            (
                (cx - w * 0.5).clamp(rect.x + 6.0, rect.right() - w - 6.0),
                (cy - h * 0.5).clamp(rect.y + 6.0, rect.bottom() - h - 6.0),
            )
        };

        let mut bubble = Bubble::new(id, spec.text.clone());
        bubble.x = x;
        bubble.y = y;
        bubble.width = w;
        bubble.height = h;
        bubble.text_size = size;
        bubble.shape = match spec.kind {
            BubbleKind::Round => BubbleShape::Round,
            BubbleKind::Shout => BubbleShape::Shout,
            BubbleKind::Thought => BubbleShape::Thought,
            BubbleKind::Caption => BubbleShape::Rect,
        };
        if let Some(t) = spec.tail {
            let tx = rect.x + t[0] * rect.w;
            let ty = rect.y + t[1] * rect.h;
            // Keep the tail short and attached: aim it at the speaker, but
            // never let a distant speaker turn it into a long spike.
            let bx = x + w * 0.5;
            let by = y + h * 0.5;
            let dx = tx - bx;
            let dy = ty - by;
            let len = (dx * dx + dy * dy).sqrt().max(1.0);
            let ux = dx / len;
            let uy = dy / len;
            let rx = (w * 0.5).max(1.0);
            let ry = (h * 0.5).max(1.0);
            let edge = 1.0 / ((ux / rx).powi(2) + (uy / ry).powi(2)).sqrt();
            let tail_len = (len - edge).clamp(h * 0.55, h * 1.05);
            bubble.tail_x = bx + ux * (edge + tail_len);
            bubble.tail_y = by + uy * (edge + tail_len);
        } else {
            bubble.tail_x = x + w * 0.5;
            bubble.tail_y = y + h;
        }
        bubble
    }
}

// ── Spec helpers ─────────────────────────────────────────────────────────

impl BubbleSpec {
    pub fn caption(text: &str, anchor: [f32; 2], width: f32) -> Self {
        Self {
            kind: BubbleKind::Caption,
            text: text.to_string(),
            anchor,
            width,
            tail: None,
        }
    }
    pub fn say(text: &str, anchor: [f32; 2], width: f32, tail: [f32; 2]) -> Self {
        Self {
            kind: BubbleKind::Round,
            text: text.to_string(),
            anchor,
            width,
            tail: Some(tail),
        }
    }
    pub fn shout(text: &str, anchor: [f32; 2], width: f32, tail: [f32; 2]) -> Self {
        Self {
            kind: BubbleKind::Shout,
            text: text.to_string(),
            anchor,
            width,
            tail: Some(tail),
        }
    }
    pub fn thought(text: &str, anchor: [f32; 2], width: f32, tail: [f32; 2]) -> Self {
        Self {
            kind: BubbleKind::Thought,
            text: text.to_string(),
            anchor,
            width,
            tail: Some(tail),
        }
    }
}

impl SfxSpec {
    pub fn new(text: &str, anchor: [f32; 2], size: f32, color: [f32; 4]) -> Self {
        Self {
            text: text.to_string(),
            anchor,
            size,
            color,
        }
    }
}

impl Actor {
    pub fn figure(pose: &str, look: Look, anchor: [f32; 2], height: f32, flip: bool) -> Self {
        Self {
            pose: pose.to_string(),
            look,
            anchor,
            height,
            flip,
            bust: false,
        }
    }
    pub fn bust(look: Look, anchor: [f32; 2], height: f32) -> Self {
        Self {
            pose: "stand".to_string(),
            look,
            anchor,
            height,
            flip: false,
            bust: true,
        }
    }
}

// ── Senses / consistency report ──────────────────────────────────────────

fn trunc(s: &str, n: usize) -> String {
    let mut out: String = s.chars().take(n).collect();
    if s.chars().count() > n {
        out.push('…');
    }
    out
}

impl Storyboard {
    /// A compact, machine-readable-ish critique of the compiled pages:
    /// panel order, lettering fit, containment and balloon collisions.
    pub fn report(&self, pages: &[Page], font: &FontContext) -> String {
        let mut out = String::new();
        let content = self.content_rect();
        let mut total_panels = 0usize;
        let mut overflow = 0usize;
        let mut outside = 0usize;
        let mut overlaps = 0usize;
        let mut bubbles = 0usize;
        let mut sfx = 0usize;

        out.push_str("SOLEMN4D // STORYBOARD SENSES\n");
        out.push_str(&format!(
            "page {:.0}x{:.0}  margin {:.0}  gutter {:.0}  header {:.0}  pages {}\n",
            self.width, self.height, self.margin, self.gutter, self.header_h, self.pages.len()
        ));

        for (pi, pg) in self.pages.iter().enumerate() {
            let rects = layout_rects(&pg.layout, content, self.gutter);
            let page = match pages.get(pi) {
                Some(p) => p,
                None => continue,
            };
            out.push_str(&format!(
                "\nPAGE {:02}  \"{}\"  panels {}  bubbles {}  sfx {}\n",
                pg.page_no,
                pg.title,
                page.panels.len(),
                page.bubbles.len(),
                page.sound_effects.len()
            ));
            for (i, (spec, r)) in pg.panels.iter().zip(rects.iter()).enumerate() {
                out.push_str(&format!(
                    "  P{:02}  x{:>4.0} y{:>4.0}  {:>4.0}x{:<4.0}  actors {}  bubbles {}  sfx {}\n",
                    i + 1,
                    r.x,
                    r.y,
                    r.w,
                    r.h,
                    spec.actors.len(),
                    spec.bubbles.len(),
                    spec.sfx.len()
                ));
            }

            let pad_for = |b: &Bubble| (b.text_size * 0.60).max(4.0);
            for b in &page.bubbles {
                bubbles += 1;
                let pad = pad_for(b);
                let inner = (b.width - 2.0 * pad).max(8.0);
                let lines = font.wrap_text(&b.text, b.text_size, inner);
                let needed =
                    lines.len() as f32 * FontContext::line_height(b.text_size) + 2.0 * pad;
                if needed > b.height + 1.0 {
                    overflow += 1;
                    out.push_str(&format!(
                        "  ! TEXT_OVERFLOW  \"{}\"  need {:.0}  have {:.0}\n",
                        trunc(&b.text, 26),
                        needed,
                        b.height
                    ));
                }
                let inside = rects.iter().any(|r| {
                    b.x >= r.x - 1.0
                        && b.y >= r.y - 1.0
                        && b.x + b.width <= r.right() + 1.0
                        && b.y + b.height <= r.bottom() + 1.0
                });
                if !inside {
                    outside += 1;
                    out.push_str(&format!(
                        "  ! BALLOON_OUTSIDE_PANEL  \"{}\"\n",
                        trunc(&b.text, 26)
                    ));
                }
            }
            for i in 0..page.bubbles.len() {
                for j in (i + 1)..page.bubbles.len() {
                    let a = &page.bubbles[i];
                    let b = &page.bubbles[j];
                    let ix = (a.x + a.width).min(b.x + b.width) - a.x.max(b.x);
                    let iy = (a.y + a.height).min(b.y + b.height) - a.y.max(b.y);
                    if ix > 2.0 && iy > 2.0 {
                        overlaps += 1;
                        out.push_str(&format!(
                            "  ! BALLOON_OVERLAP  \"{}\" / \"{}\"\n",
                            trunc(&a.text, 16),
                            trunc(&b.text, 16)
                        ));
                    }
                }
            }
            sfx += page.sound_effects.len();
            total_panels += page.panels.len();
        }

        let pass = overflow + outside + overlaps == 0;
        out.push_str(&format!(
            "\nCHECKS  panels {}  bubbles {}  sfx {}  overflow {}  outside {}  overlaps {}  =>  {}\n",
            total_panels,
            bubbles,
            sfx,
            overflow,
            outside,
            overlaps,
            if pass { "PASS" } else { "REVIEW" }
        ));
        out
    }
}

// ── Demo storyboard ──────────────────────────────────────────────────────

/// A two-page action beat used to validate the whole pipeline:
/// establishing shot → close-ups → action, with consistent characters,
/// backgrounds, balloons, captions and SFX.
pub fn demo() -> Storyboard {
    let city = [0.085, 0.095, 0.125, 1.0];
    let city_far = [0.07, 0.08, 0.10, 1.0];
    let lit = [1.0, 0.93, 0.72, 1.0];
    let ground = [0.12, 0.13, 0.17, 1.0];
    let rain = [0.40, 0.43, 0.50, 0.42];
    let speed = [0.30, 0.30, 0.34, 0.62];
    let grid = [0.45, 0.44, 0.42, 0.30];
    let hero_action = Look {
        coat: Coat::Jacket,
        ..Look::hero()
    };

    let page1 = PageSpec {
        title: "THE SIGNAL".to_string(),
        page_no: 1,
        layout: Layout::Rows(vec![
            RowSpec {
                weight: 0.44,
                cols: vec![1.0],
            },
            RowSpec {
                weight: 0.28,
                cols: vec![1.0, 1.0],
            },
            RowSpec {
                weight: 0.28,
                cols: vec![1.0],
            },
        ]),
        panels: vec![
            // 1 — establishing: the rooftop, the city, the red sun.
            PanelSpec {
                bg: Bg {
                    sun: Some(Sun {
                        cx: 0.62,
                        cy: 0.42,
                        r: 0.34,
                        rim: RED,
                        core: RED_DEEP,
                        hatch: false,
                    }),
                    horizon: Some(Horizon {
                        y: 0.78,
                        ground,
                        line: INK,
                    }),
                    city: Some(City {
                        color: city,
                        window: lit,
                        count: 12,
                        min_h: 0.10,
                        max_h: 0.36,
                        windows: 2,
                    }),
                    ground_hatch: true,
                    ..Bg::paper()
                },
                actors: vec![Actor::figure("stance", Look::hero(), [0.32, 0.95], 0.70, false)],
                bubbles: vec![BubbleSpec::caption("SECTOR 7 // 02:13", [0.035, 0.045], 0.46)],
                sfx: vec![],
                border: 4.0,
            },
            // 2 — close-up: the hero, half in shadow.
            PanelSpec {
                bg: Bg {
                    sun: Some(Sun {
                        cx: 0.50,
                        cy: 0.46,
                        r: 0.56,
                        rim: RED,
                        core: RED_DEEP,
                        hatch: false,
                    }),
                    grid: Some(Grid {
                        spacing: 0.20,
                        color: grid,
                        width: 1.5,
                    }),
                    ..Bg::paper()
                },
                actors: vec![Actor::bust(Look::hero(), [0.50, 0.40], 0.56)],
                bubbles: vec![BubbleSpec::say(
                    "It's quiet.",
                    [0.26, 0.17],
                    0.52,
                    [0.38, 0.30],
                )],
                sfx: vec![],
                border: 4.0,
            },
            // 3 — reverse: the rival answers out of the rain.
            PanelSpec {
                bg: Bg {
                    horizon: Some(Horizon {
                        y: 0.80,
                        ground,
                        line: INK,
                    }),
                    city: Some(City {
                        color: city_far,
                        window: [0.95, 0.85, 0.60, 1.0],
                        count: 8,
                        min_h: 0.10,
                        max_h: 0.38,
                        windows: 2,
                    }),
                    rain: Some(rain),
                    ..Bg::paper()
                },
                actors: vec![Actor::figure("stance", Look::rival(), [0.56, 0.95], 0.84, true)],
                bubbles: vec![BubbleSpec::say(
                    "Too quiet.",
                    [0.78, 0.10],
                    0.42,
                    [0.68, 0.18],
                )],
                sfx: vec![],
                border: 4.0,
            },
            // 4 — action: the leap.
            PanelSpec {
                bg: Bg {
                    sun: Some(Sun {
                        cx: 0.62,
                        cy: 0.55,
                        r: 0.38,
                        rim: RED,
                        core: RED,
                        hatch: false,
                    }),
                    speed: Some(Speed {
                        cx: 0.55,
                        cy: 0.50,
                        inner: 0.10,
                        count: 72,
                        color: speed,
                        width: 2.4,
                    }),
                    ..Bg::paper()
                },
                actors: vec![Actor::figure("run", hero_action.clone(), [0.60, 0.96], 0.92, false)],
                bubbles: vec![BubbleSpec::shout("MOVE!", [0.30, 0.20], 0.34, [0.48, 0.22])],
                sfx: vec![SfxSpec::new("KRAK", [0.80, 0.30], 120.0, PAPER)],
                border: 4.0,
            },
        ],
    };

    let page2 = PageSpec {
        title: "THE SIGNAL".to_string(),
        page_no: 2,
        layout: Layout::Rows(vec![
            RowSpec {
                weight: 0.38,
                cols: vec![1.0],
            },
            RowSpec {
                weight: 0.34,
                cols: vec![1.0, 1.0],
            },
            RowSpec {
                weight: 0.28,
                cols: vec![1.0],
            },
        ]),
        panels: vec![
            // 1 — hero close-up, the signal arrives.
            PanelSpec {
                bg: Bg {
                    sun: Some(Sun {
                        cx: 0.50,
                        cy: 0.45,
                        r: 0.42,
                        rim: RED,
                        core: RED_DEEP,
                        hatch: false,
                    }),
                    speed: Some(Speed {
                        cx: 0.50,
                        cy: 0.45,
                        inner: 0.24,
                        count: 56,
                        color: speed,
                        width: 2.0,
                    }),
                    ..Bg::paper()
                },
                actors: vec![Actor::bust(Look::hero(), [0.50, 0.42], 0.58)],
                bubbles: vec![
                    BubbleSpec::caption("THE ROOFTOP // 02:14", [0.03, 0.05], 0.50),
                    BubbleSpec::say("They're here.", [0.78, 0.18], 0.38, [0.70, 0.28]),
                ],
                sfx: vec![],
                border: 4.0,
            },
            // 2 — the rival in the rain.
            PanelSpec {
                bg: Bg {
                    horizon: Some(Horizon {
                        y: 0.72,
                        ground,
                        line: INK,
                    }),
                    city: Some(City {
                        color: city,
                        window: [0.95, 0.85, 0.60, 1.0],
                        count: 9,
                        min_h: 0.08,
                        max_h: 0.34,
                        windows: 2,
                    }),
                    rain: Some(rain),
                    ..Bg::paper()
                },
                actors: vec![Actor::figure("stand", Look::rival(), [0.52, 0.95], 0.88, true)],
                bubbles: vec![BubbleSpec::say("Run.", [0.24, 0.14], 0.34, [0.34, 0.26])],
                sfx: vec![],
                border: 4.0,
            },
            // 3 — the hero breaks.
            PanelSpec {
                bg: Bg {
                    horizon: Some(Horizon {
                        y: 0.84,
                        ground,
                        line: INK,
                    }),
                    speed: Some(Speed {
                        cx: 0.30,
                        cy: 0.50,
                        inner: 0.16,
                        count: 60,
                        color: speed,
                        width: 2.2,
                    }),
                    ground_hatch: true,
                    ..Bg::paper()
                },
                actors: vec![Actor::figure("run", hero_action.clone(), [0.62, 0.96], 0.90, false)],
                bubbles: vec![BubbleSpec::say("Not yet.", [0.24, 0.18], 0.38, [0.38, 0.28])],
                sfx: vec![],
                border: 4.0,
            },
            // 4 — quiet close: the signal is gone.
            PanelSpec {
                bg: Bg {
                    sun: Some(Sun {
                        cx: 0.78,
                        cy: 0.58,
                        r: 0.18,
                        rim: RED,
                        core: RED_DEEP,
                        hatch: false,
                    }),
                    horizon: Some(Horizon {
                        y: 0.82,
                        ground,
                        line: INK,
                    }),
                    city: Some(City {
                        color: city_far,
                        window: lit,
                        count: 10,
                        min_h: 0.05,
                        max_h: 0.22,
                        windows: 1,
                    }),
                    ground_hatch: true,
                    ..Bg::paper()
                },
                actors: vec![Actor::figure("stance", Look::hero(), [0.28, 0.95], 0.62, false)],
                bubbles: vec![BubbleSpec::caption(
                    "02:15 // THE SIGNAL IS GONE.",
                    [0.035, 0.06],
                    0.52,
                )],
                sfx: vec![],
                border: 4.0,
            },
        ],
    };

    Storyboard {
        width: 1080.0,
        height: 1560.0,
        margin: 34.0,
        gutter: 20.0,
        header_h: 52.0,
        bubble_size: 26.0,
        caption_size: 18.0,
        pages: vec![page1, page2],
    }
}

