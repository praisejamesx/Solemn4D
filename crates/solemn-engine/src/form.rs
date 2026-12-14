//! The drawing compiler — parametric figure generator (M0).
//!
//! FINITE MEANS → INFINITE OUTPUT. This module does not draw one figure; it
//! defines a small, composable grammar that draws any figure, pose, camera,
//! light and style from parameters:
//!
//!   Proportions  — a proportion canon (head units, ratios) → any body build
//!   PoseTargets  — hand/foot targets in world space → any pose (solved by IK)
//!   CameraRig    — eye/target/focal → any shot size/angle
//!   LightRig     — key direction → any lighting
//!   Style        — value ladder + weight/colour rules → any art style
//!   CharacterDna — proportions + palette → a specific named character
//!
//! The single drawing from the previous pass is now just `FigureSpec::hero()`,
//! one preset. An LLM never places joints: it emits a `FigureSpec` (or a
//! composition of them) and the generators resolve form → light → line.
//!
//! Rendering: 3D volumes projected through a real camera, shaded as 3-value
//! notan by clipping each form against the terminator, inked with a weight
//! hierarchy, painted back-to-front. Supersampled 2x for clean AA.

use image::{imageops::FilterType, Rgba, RgbaImage};

use crate::comic::BlendMode;
use crate::raster::{rasterize_mesh, rasterize_polygon};
use crate::tess::tessellate_polyline;

type P2 = [f32; 2];

// ── Vector maths ─────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug)]
pub struct V3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}
impl V3 {
    pub fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }
    fn add(self, o: V3) -> V3 {
        V3::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }
    fn sub(self, o: V3) -> V3 {
        V3::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }
    fn mul(self, s: f32) -> V3 {
        V3::new(self.x * s, self.y * s, self.z * s)
    }
    fn dot(self, o: V3) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    fn cross(self, o: V3) -> V3 {
        V3::new(
            self.y * o.z - self.z * o.y,
            self.z * o.x - self.x * o.z,
            self.x * o.y - self.y * o.x,
        )
    }
    fn len(self) -> f32 {
        self.dot(self).sqrt()
    }
    fn norm(self) -> V3 {
        let l = self.len().max(1e-6);
        self.mul(1.0 / l)
    }
    fn lerp(self, o: V3, t: f32) -> V3 {
        self.add(o.sub(self).mul(t))
    }
}

fn p2sub(a: P2, b: P2) -> P2 {
    [a[0] - b[0], a[1] - b[1]]
}
fn p2add(a: P2, b: P2) -> P2 {
    [a[0] + b[0], a[1] + b[1]]
}
fn p2mul(a: P2, s: f32) -> P2 {
    [a[0] * s, a[1] * s]
}
fn p2len(a: P2) -> f32 {
    (a[0] * a[0] + a[1] * a[1]).sqrt()
}
fn p2norm(a: P2) -> P2 {
    let l = p2len(a).max(1e-6);
    [a[0] / l, a[1] / l]
}
fn p2perp(a: P2) -> P2 {
    [-a[1], a[0]]
}
fn p2lerp(a: P2, b: P2, t: f32) -> P2 {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

// ── Camera ───────────────────────────────────────────────────────────────

#[derive(Clone)]
pub struct CameraRig {
    pub eye: V3,
    pub target: V3,
    pub up: V3,
    pub focal: f32,
    /// Canvas margin as a fraction of the smaller dimension (framing).
    pub margin: f32,
}

struct Camera {
    eye: V3,
    bx: V3,
    by: V3,
    bz: V3,
    focal: f32,
}
impl Camera {
    fn from_rig(r: &CameraRig) -> Self {
        let bz = r.eye.sub(r.target).norm();
        let bx = r.up.cross(bz).norm();
        let by = bz.cross(bx).norm();
        Self { eye: r.eye, bx, by, bz, focal: r.focal }
    }
    fn project(&self, p: V3) -> (f32, f32, f32) {
        let r = p.sub(self.eye);
        let cx = r.dot(self.bx);
        let cy = r.dot(self.by);
        let cz = r.dot(self.bz);
        let depth = (-cz).max(1e-3);
        (self.focal * cx / depth, -self.focal * cy / depth, depth)
    }
}

struct Fit {
    scale: f32,
    ox: f32,
    oy: f32,
}
impl Fit {
    fn fit(points: &[(f32, f32)], w: f32, h: f32, margin: f32) -> Fit {
        let mut minx = f32::INFINITY;
        let mut miny = f32::INFINITY;
        let mut maxx = f32::NEG_INFINITY;
        let mut maxy = f32::NEG_INFINITY;
        for (x, y) in points {
            minx = minx.min(*x);
            miny = miny.min(*y);
            maxx = maxx.max(*x);
            maxy = maxy.max(*y);
        }
        if !minx.is_finite() {
            return Fit { scale: 1.0, ox: w * 0.5, oy: h * 0.5 };
        }
        let bw = (maxx - minx).max(1.0);
        let bh = (maxy - miny).max(1.0);
        let s = ((w - 2.0 * margin) / bw).min((h - 2.0 * margin) / bh);
        let cx = (minx + maxx) * 0.5;
        let cy = (miny + maxy) * 0.5;
        Fit { scale: s, ox: w * 0.5 - cx * s, oy: h * 0.5 - cy * s }
    }
    fn apply(&self, p: (f32, f32)) -> P2 {
        [p.0 * self.scale + self.ox, p.1 * self.scale + self.oy]
    }
}

// ── Specs (the generative parameters) ────────────────────────────────────

/// A proportion canon. Everything about body build is derived from this.
#[derive(Clone, Copy)]
pub struct Proportions {
    pub height: f32,
    /// Figure height measured in head-lengths (7.5 realistic, 8 heroic, 6 manga).
    pub head_units: f32,
    pub shoulder_x: f32,
    pub hip_x: f32,
}
impl Proportions {
    pub fn heroic() -> Self {
        Self { height: 7.6, head_units: 7.0, shoulder_x: 0.0, hip_x: 0.0 }
    }
    fn head_d(self) -> f32 {
        self.height / self.head_units
    }
    fn head_r(self) -> f32 {
        self.head_d() * 0.5
    }
    fn y(self, frac: f32) -> f32 {
        self.height * frac
    }
    fn shoulder_half(self) -> f32 {
        if self.shoulder_x > 0.0 { self.shoulder_x } else { 1.08 * self.head_d() }
    }
    fn hip_half(self) -> f32 {
        if self.hip_x > 0.0 { self.hip_x } else { 0.60 * self.head_d() }
    }
}

/// Hand/foot targets in world space. This — not joint angles — is what an
/// agent specifies. IK solves the chains.
#[derive(Clone)]
pub struct PoseTargets {
    pub pelvis: V3,
    /// Sagittal rotation of the torso around the pelvis, in radians.
    pub torso_pitch: f32,
    pub hand_r: V3,
    pub hand_l: V3,
    pub foot_r: V3,
    pub foot_l: V3,
    pub spine_lean: V3,
    pub pole_arm_r: V3,
    pub pole_arm_l: V3,
    pub pole_leg: V3,
    pub head_shift: V3,
}
impl PoseTargets {
    /// A grounded power stance, right fist raised, left arm hanging.
    pub fn hero() -> Self {
        Self {
            pelvis: V3::new(0.0, 3.57, 0.08),
            torso_pitch: 0.0,
            hand_r: V3::new(1.58, 7.12, -0.26),
            hand_l: V3::new(-1.20, 3.55, 0.12),
            foot_r: V3::new(0.95, 0.35, -0.85),
            foot_l: V3::new(-0.82, 0.35, 0.92),
            spine_lean: V3::new(0.0, 0.10, -0.04),
            pole_arm_r: V3::new(0.7, -0.2, 0.5),
            pole_arm_l: V3::new(-0.7, -0.2, 0.5),
            pole_leg: V3::new(0.0, 0.0, -1.0),
            head_shift: V3::new(0.0, 0.0, 0.0),
        }
    }
}

/// Key light + value ladder. `dir` points toward the light in screen space.
#[derive(Clone, Copy)]
pub struct LightRig {
    pub dir: P2,
    pub shadow_frac: f32,
    pub core_frac: f32,
}
impl LightRig {
    pub fn key_upper_left() -> Self {
        Self { dir: [-0.55, -0.83], shadow_frac: 0.46, core_frac: 0.18 }
    }
}

/// A material shade: base (lit), mid (form shadow), core (deep shadow).
#[derive(Clone, Copy)]
pub struct Shade {
    pub base: [f32; 3],
    pub mid: [f32; 3],
    pub core: [f32; 3],
    pub outline: f32,
}

/// Style = the value ladder, colour rules and weight language.
#[derive(Clone)]
pub struct Style {
    pub ink: [f32; 3],
    pub paper: [f32; 3],
    pub suit: Shade,
    pub skin: Shade,
    pub hair: Shade,
    pub accent: Shade,
    /// Global multiplier on outline weight.
    pub weight: f32,
}
impl Style {
    pub fn manga_seinen() -> Self {
        Self {
            ink: [0.055, 0.060, 0.075],
            paper: [0.975, 0.965, 0.945],
            suit: Shade {
                base: [0.36, 0.37, 0.41],
                mid: [0.13, 0.14, 0.18],
                core: [0.035, 0.035, 0.05],
                outline: 1.0,
            },
            skin: Shade {
                base: [0.975, 0.965, 0.945],
                mid: [0.68, 0.64, 0.62],
                core: [0.44, 0.40, 0.40],
                outline: 0.9,
            },
            hair: Shade {
                base: [0.07, 0.075, 0.095],
                mid: [0.02, 0.02, 0.03],
                core: [0.01, 0.01, 0.02],
                outline: 1.0,
            },
            accent: Shade {
                base: [0.80, 0.14, 0.14],
                mid: [0.50, 0.07, 0.07],
                core: [0.28, 0.03, 0.03],
                outline: 0.8,
            },
            weight: 1.0,
        }
    }
    fn shade(&self, m: Mat) -> Shade {
        match m {
            Mat::Suit => self.suit,
            Mat::Skin => self.skin,
            Mat::Hair => self.hair,
            Mat::Accent => self.accent,
        }
    }
}

/// A specific character = proportions + palette identity.
#[derive(Clone)]
pub struct CharacterDna {
    pub proportions: Proportions,
    /// Hair length multiplier (0.5 short, 1.4 long).
    pub hair_len: f32,
}

/// The full input to the generator for one figure instance.
#[derive(Clone)]
pub struct FigureSpec {
    pub dna: CharacterDna,
    pub pose: PoseTargets,
    pub camera: CameraRig,
    pub light: LightRig,
    pub style: Style,
}
impl FigureSpec {
    pub fn hero() -> Self {
        Self {
            dna: CharacterDna { proportions: Proportions::heroic(), hair_len: 1.0 },
            pose: PoseTargets::hero(),
            camera: CameraRig {
                // Slightly low, three-quarter angle → heroic.
                eye: V3::new(2.05, 2.35, -8.0),
                target: V3::new(0.0, 3.55, 0.0),
                up: V3::new(0.0, 1.0, 0.0),
                focal: 1500.0,
                margin: 0.06,
            },
            light: LightRig::key_upper_left(),
            style: Style::manga_seinen(),
        }
    }
}

// ── Two-bone IK ──────────────────────────────────────────────────────────

/// Solve a 2-bone chain from `root` toward `target` with a pole hint. Returns
/// (middle joint, end position clamped into reach).
fn ik2(root: V3, target: V3, l1: f32, l2: f32, pole: V3) -> (V3, V3) {
    let mut d = target.sub(root).len().max(1e-4);
    let maxd = (l1 + l2) * 0.999;
    let mind = (l1 - l2).abs() * 1.001 + 1e-3;
    d = d.clamp(mind, maxd);
    let u = target.sub(root).norm();
    let end = root.add(u.mul(d));
    let a = (l1 * l1 - l2 * l2 + d * d) / (2.0 * d);
    let h = (l1 * l1 - a * a).max(0.0).sqrt();
    let mut p = pole.sub(u.mul(pole.dot(u)));
    if p.len() < 1e-4 {
        p = u.cross(V3::new(0.0, 0.0, 1.0));
    }
    p = p.norm();
    (root.add(u.mul(a)).add(p.mul(h)), end)
}

/// Resolved skeleton (world joint positions).
pub struct Pose {
    pelvis: V3,
    chest: V3,
    neck: V3,
    head: V3,
    sh_r: V3,
    sh_l: V3,
    hip_r: V3,
    hip_l: V3,
    elbow_r: V3,
    wrist_r: V3,
    hand_r: V3,
    elbow_l: V3,
    wrist_l: V3,
    hand_l: V3,
    knee_r: V3,
    ankle_r: V3,
    toe_r: V3,
    knee_l: V3,
    ankle_l: V3,
    toe_l: V3,
}
impl Pose {
    fn solve(p: &Proportions, t: &PoseTargets) -> Pose {
        let d = p.head_d();
        let pelvis = t.pelvis;
        // Rotate the torso's canonical landmarks around the pelvis, then apply
        // the independent translation used for reaching/leaning poses.
        let chest = torso_point(p, t, 0.0, 0.66, 0.0);
        let neck = torso_point(p, t, 0.0, 0.80, 0.0);
        let head = torso_point(p, t, 0.0, 0.90, 0.0)
            .add(V3::new(t.head_shift.x, t.head_shift.y, t.head_shift.z));
        let sh_r = torso_point(p, t, p.shoulder_half(), 0.77, 0.02);
        let sh_l = torso_point(p, t, -p.shoulder_half(), 0.77, 0.02);
        let hip_r = torso_point(p, t, p.hip_half(), 0.455, 0.0);
        let hip_l = torso_point(p, t, -p.hip_half(), 0.455, 0.0);

        let upper = 1.45 * d;
        let fore = 1.35 * d;
        let thigh = 1.85 * d;
        let shin = 1.75 * d;
        let (elbow_r, wrist_r) = ik2(sh_r, t.hand_r, upper, fore, t.pole_arm_r);
        let (elbow_l, wrist_l) = ik2(sh_l, t.hand_l, upper, fore, t.pole_arm_l);
        // The fist sits at the end of the forearm, overlapping the wrist so the
        // limb and hand read as one continuous form (no floating ball).
        let hand_r = wrist_r.add(wrist_r.sub(elbow_r).norm().mul(0.16 * d));
        let hand_l = wrist_l.add(wrist_l.sub(elbow_l).norm().mul(0.16 * d));

        let (knee_r, ankle_r) = ik2(hip_r, t.foot_r, thigh, shin, t.pole_leg);
        let (knee_l, ankle_l) = ik2(hip_l, t.foot_l, thigh, shin, t.pole_leg);
        let foot = 0.86 * d;
        let toe_r = ankle_r.add(V3::new(0.0, -0.012 * p.height, -foot));
        let toe_l = ankle_l.add(V3::new(0.0, -0.012 * p.height, -foot));

        Pose {
            pelvis, chest, neck, head,
            sh_r, sh_l, hip_r, hip_l,
            elbow_r, wrist_r, hand_r, elbow_l, wrist_l, hand_l,
            knee_r, ankle_r, toe_r, knee_l, ankle_l, toe_l,
        }
    }
}

fn torso_point(p: &Proportions, t: &PoseTargets, x: f32, height_fraction: f32, z: f32) -> V3 {
    let local_y = p.y(height_fraction) - p.y(0.455);
    let (sin_pitch, cos_pitch) = t.torso_pitch.sin_cos();
    V3::new(
        t.pelvis.x + t.spine_lean.x + x * cos_pitch + local_y * sin_pitch,
        t.pelvis.y + t.spine_lean.y - x * sin_pitch + local_y * cos_pitch,
        t.pelvis.z + t.spine_lean.z + z,
    )
}

// ── Materials ────────────────────────────────────────────────────────────

const PAPER: [f32; 3] = [0.975, 0.965, 0.945];

fn rgba3(c: [f32; 3]) -> Rgba<u8> {
    Rgba([
        (c[0].clamp(0.0, 1.0) * 255.0) as u8,
        (c[1].clamp(0.0, 1.0) * 255.0) as u8,
        (c[2].clamp(0.0, 1.0) * 255.0) as u8,
        255,
    ])
}

#[derive(Clone, Copy)]
enum Mat {
    Suit,
    Skin,
    Hair,
    Accent,
}

// ── Drawing primitives (pixel space) ─────────────────────────────────────

fn fill(img: &mut RgbaImage, poly: &[P2], col: [f32; 3], opacity: f32) {
    if poly.len() < 3 {
        return;
    }
    let a = opacity.clamp(0.0, 1.0);
    let mut c = rgba3(col);
    c.0[3] = (a * 255.0) as u8;
    rasterize_polygon(img, poly, 0.0, 0.0, 1.0, c, BlendMode::Normal, a);
}

fn stroke_vw(img: &mut RgbaImage, pts: &[P2], widths: &[f32], col: [f32; 3]) {
    if pts.len() < 2 || pts.len() != widths.len() {
        return;
    }
    let mesh = tessellate_polyline(pts, widths);
    if mesh.vtx.is_empty() {
        return;
    }
    rasterize_mesh(img, &mesh, rgba3(col), BlendMode::Normal, 1.0);
}

fn stroke_uniform(img: &mut RgbaImage, pts: &[P2], w: f32, col: [f32; 3]) {
    let widths = vec![w.max(0.5); pts.len()];
    stroke_vw(img, pts, &widths, col);
}

fn stroke_closed(img: &mut RgbaImage, poly: &[P2], w: f32, col: [f32; 3]) {
    if poly.len() < 3 {
        return;
    }
    let mut pts = poly.to_vec();
    pts.push(poly[0]);
    stroke_uniform(img, &pts, w, col);
}

/// Fill a polygon with hatched lines clipped to its boundary.
/// `spacing` controls line density (smaller = darker).
/// `angle` is in radians. `count` repeats the pass with rotated angle for cross-hatch.
/// `w_min`/`w_max` control line width taper (wider at segment centers).
fn hatch_polygon(img: &mut RgbaImage, poly: &[P2], angle: f32, spacing: f32, w_min: f32, w_max: f32, col: [f32; 3], count: usize) {
    if poly.len() < 3 || spacing <= 0.5 {
        return;
    }
    let passes = count.max(1).min(4);
    for pass in 0..passes {
        let angle = angle + (pass as f32) * std::f32::consts::PI / passes as f32;
        let (s, c) = angle.sin_cos();
        let rot = |p: P2| -> P2 { [p[0] * c + p[1] * s, -p[0] * s + p[1] * c] };
        let inv = |p: P2| -> P2 { [p[0] * c - p[1] * s, p[0] * s + p[1] * c] };
        let rp: Vec<P2> = poly.iter().map(|p| rot(*p)).collect();
        let mut miny = f32::INFINITY;
        let mut maxy = f32::NEG_INFINITY;
        for p in &rp {
            miny = miny.min(p[1]);
            maxy = maxy.max(p[1]);
        }
        let mut y = miny + spacing * 0.5;
        let mut xs: Vec<f32> = Vec::with_capacity(16);
        while y < maxy {
            xs.clear();
            for i in 0..rp.len() {
                let a = rp[i];
                let b = rp[(i + 1) % rp.len()];
                if (a[1] <= y) != (b[1] <= y) {
                    let t = (y - a[1]) / (b[1] - a[1]);
                    xs.push(a[0] + (b[0] - a[0]) * t);
                }
            }
            xs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            let mut k = 0;
            while k + 1 < xs.len() {
                if xs[k + 1] - xs[k] > 0.6 {
                    let mid = (xs[k] + xs[k + 1]) * 0.5;
                    let t = ((xs[k + 1] - xs[k]) * 0.5).min(1.0);
                    let w = w_min + (w_max - w_min) * (1.0 - (2.0 * t - 1.0).abs());
                    let p0 = inv([xs[k], y]);
                    let p1 = inv([xs[k + 1], y]);
                    stroke_uniform(img, &[p0, p1], w, col);
                }
                k += 2;
            }
            y += spacing;
        }
    }
}

/// Fill a polygon with cross-hatch lines (two perpendicular pass sets).
fn hatch_cross_polygon(img: &mut RgbaImage, poly: &[P2], angle: f32, spacing: f32, w_min: f32, w_max: f32, col: [f32; 3]) {
    hatch_polygon(img, poly, angle, spacing, w_min, w_max, col, 2);
}

/// Fill a polygon with triple cross-hatch (three pass sets at 60° apart).
fn hatch_triple_polygon(img: &mut RgbaImage, poly: &[P2], angle: f32, spacing: f32, w_min: f32, w_max: f32, col: [f32; 3]) {
    hatch_polygon(img, poly, angle, spacing, w_min, w_max, col, 3);
}

// ── Geometry helpers ─────────────────────────────────────────────────────

fn closed_spline(points: &[P2], seg: usize) -> Vec<P2> {
    let n = points.len();
    if n < 3 {
        return points.to_vec();
    }
    let mut out = Vec::with_capacity(n * seg);
    for i in 0..n {
        let p0 = points[(i + n - 1) % n];
        let p1 = points[i];
        let p2 = points[(i + 1) % n];
        let p3 = points[(i + 2) % n];
        for s in 0..seg {
            let t = s as f32 / seg as f32;
            let t2 = t * t;
            let t3 = t2 * t;
            let x = 0.5
                * ((2.0 * p1[0])
                    + (-p0[0] + p2[0]) * t
                    + (2.0 * p0[0] - 5.0 * p1[0] + 4.0 * p2[0] - p3[0]) * t2
                    + (-p0[0] + 3.0 * p1[0] - 3.0 * p2[0] + p3[0]) * t3);
            let y = 0.5
                * ((2.0 * p1[1])
                    + (-p0[1] + p2[1]) * t
                    + (2.0 * p0[1] - 5.0 * p1[1] + 4.0 * p2[1] - p3[1]) * t2
                    + (-p0[1] + 3.0 * p1[1] - 3.0 * p2[1] + p3[1]) * t3);
            out.push([x, y]);
        }
    }
    out
}

fn tube_polygon(center: &[P2], radii: &[f32]) -> Vec<P2> {
    let n = center.len();
    if n < 2 {
        return Vec::new();
    }
    let mut left = Vec::with_capacity(n);
    let mut right = Vec::with_capacity(n);
    for i in 0..n {
        let d = if i == 0 {
            p2norm(p2sub(center[1], center[0]))
        } else if i == n - 1 {
            p2norm(p2sub(center[n - 1], center[n - 2]))
        } else {
            let a = p2norm(p2sub(center[i], center[i - 1]));
            let b = p2norm(p2sub(center[i + 1], center[i]));
            p2norm(p2add(a, b))
        };
        let nrm = p2perp(d);
        left.push(p2add(center[i], p2mul(nrm, radii[i])));
        right.push(p2sub(center[i], p2mul(nrm, radii[i])));
    }
    let mut poly = Vec::with_capacity(n * 2 + 16);
    poly.extend_from_slice(&left);
    let de = p2norm(p2sub(center[n - 1], center[n - 2]));
    append_cap(&mut poly, center[n - 1], radii[n - 1], de, p2perp(de), false);
    for p in right.iter().rev() {
        poly.push(*p);
    }
    let ds = p2norm(p2sub(center[0], center[1]));
    append_cap(&mut poly, center[0], radii[0], ds, p2perp(ds), true);
    poly
}

fn append_cap(poly: &mut Vec<P2>, c: P2, r: f32, dir: P2, side: P2, reverse: bool) {
    let steps = 8;
    for k in 0..=steps {
        let t = k as f32 / steps as f32;
        let phi = std::f32::consts::PI * if reverse { 1.0 - t } else { t };
        let s = phi.sin();
        let co = phi.cos();
        poly.push(p2add(c, p2add(p2mul(dir, r * s), p2mul(side, r * co))));
    }
}

fn clip_halfplane(poly: &[P2], n: P2, c: f32) -> Vec<P2> {
    let len = poly.len();
    if len < 3 {
        return Vec::new();
    }
    let mut out = Vec::new();
    for i in 0..len {
        let p = poly[i];
        let q = poly[(i + 1) % len];
        let dp = p[0] * n[0] + p[1] * n[1] - c;
        let dq = q[0] * n[0] + q[1] * n[1] - c;
        if dp <= 0.0 {
            out.push(p);
        }
        if (dp <= 0.0) != (dq <= 0.0) {
            // Denominator has the sign of the crossing edge; guard its
            // magnitude only, never flip its sign (a sign flip here used to
            // extrapolate points millions of pixels away → giant wedges).
            let denom = dp - dq;
            if denom.abs() > 1e-9 {
                out.push(p2lerp(p, q, dp / denom));
            }
        }
    }
    out
}

fn form_shadow(poly: &[P2], light: P2, shadow_frac: f32) -> Vec<P2> {
    let mut lo = f32::INFINITY;
    let mut hi = f32::NEG_INFINITY;
    for p in poly {
        let d = p[0] * light[0] + p[1] * light[1];
        lo = lo.min(d);
        hi = hi.max(d);
    }
    let c = lo + shadow_frac * (hi - lo);
    clip_halfplane(poly, light, c)
}

/// Cylindrical form shadow: the terminator runs *along* the limb axis, so the
/// shadow falls on the side facing away from the light rather than slicing the
/// limb across. This is what makes a tube read as a round volume.
fn shadow_along(poly: &[P2], axis: P2, light: P2, frac: f32) -> Vec<P2> {
    let mut perp = p2perp(p2norm(axis));
    if perp[0] * light[0] + perp[1] * light[1] > 0.0 {
        perp = [-perp[0], -perp[1]];
    }
    let mut lo = f32::INFINITY;
    let mut hi = f32::NEG_INFINITY;
    for p in poly {
        let d = p[0] * perp[0] + p[1] * perp[1];
        lo = lo.min(d);
        hi = hi.max(d);
    }
    let span = (hi - lo).max(1e-3);
    let c = hi - frac * span;
    // Keep p·perp >= c (the shadow side): clip with the negated normal.
    clip_halfplane(poly, [-perp[0], -perp[1]], -c)
}

fn ellipse_poly(c: P2, rx: f32, ry: f32, rot: f32, n: usize) -> Vec<P2> {
    let mut v = Vec::with_capacity(n);
    let (s, co) = rot.sin_cos();
    for i in 0..n {
        let a = i as f32 / n as f32 * std::f32::consts::TAU;
        let x = rx * a.cos();
        let y = ry * a.sin();
        v.push([c[0] + x * co - y * s, c[1] + x * s + y * co]);
    }
    v
}

fn sample_catmull_v3(ctrl: &[V3], per_seg: usize) -> Vec<V3> {
    if ctrl.len() < 2 {
        return ctrl.to_vec();
    }
    let n = ctrl.len();
    let mut ext = Vec::with_capacity(n + 2);
    ext.push(ctrl[0]);
    ext.extend_from_slice(ctrl);
    ext.push(ctrl[n - 1]);
    let mut out = Vec::new();
    for i in 1..ext.len() - 2 {
        let p0 = ext[i - 1];
        let p1 = ext[i];
        let p2 = ext[i + 1];
        let p3 = ext[i + 2];
        for s in 0..per_seg {
            let t = s as f32 / per_seg as f32;
            let t2 = t * t;
            let t3 = t2 * t;
            let c = |a: f32, b: f32, cc: f32, d: f32| {
                0.5 * ((2.0 * b) + (-a + cc) * t + (2.0 * a - 5.0 * b + 4.0 * cc - d) * t2
                    + (-a + 3.0 * b - 3.0 * cc + d) * t3)
            };
            out.push(V3::new(
                c(p0.x, p1.x, p2.x, p3.x),
                c(p0.y, p1.y, p2.y, p3.y),
                c(p0.z, p1.z, p2.z, p3.z),
            ));
        }
    }
    out.push(ctrl[n - 1]);
    out
}

fn profile_eval(profile: &[(f32, f32)], t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    for w in profile.windows(2) {
        let (t0, r0) = w[0];
        let (t1, r1) = w[1];
        if t <= t1 {
            let f = ((t - t0) / (t1 - t0).max(1e-6)).clamp(0.0, 1.0);
            return r0 + (r1 - r0) * f;
        }
    }
    profile.last().map(|p| p.1).unwrap_or(0.1)
}

/// Build a limb: smooth 3D centerline + projected radii. `profile` radii are
/// in head-diameter units so the limb scales with the body canon.
fn build_limb(
    cam: &Camera,
    fit: &Fit,
    ctrl: &[V3],
    profile: &[(f32, f32)],
    head_d: f32,
    per_seg: usize,
) -> (Vec<P2>, Vec<f32>) {
    let samples = sample_catmull_v3(ctrl, per_seg);
    let n = samples.len();
    let mut centers = Vec::with_capacity(n);
    let mut radii = Vec::with_capacity(n);
    for (i, p) in samples.iter().enumerate() {
        let t = if n > 1 { i as f32 / (n - 1) as f32 } else { 0.5 };
        let (sx, sy, d) = cam.project(*p);
        centers.push(fit.apply((sx, sy)));
        radii.push(profile_eval(profile, t) * head_d * cam.focal / d * fit.scale);
    }
    (centers, radii)
}

/// Bottom edge of a tube limb (the sole of a boot), offset to the down side so
/// a foot reads as flat on the ground rather than a pointed toe.
fn sole_line(centers: &[P2], radii: &[f32]) -> Vec<P2> {
    let mut out = Vec::with_capacity(centers.len());
    for i in 0..centers.len() {
        let d = if i + 1 < centers.len() {
            p2sub(centers[i + 1], centers[i])
        } else {
            p2sub(centers[i], centers[i - 1])
        };
        let mut n = p2perp(p2norm(d));
        if n[1] < 0.0 {
            n = [-n[0], -n[1]];
        }
        out.push(p2add(centers[i], p2mul(n, radii[i] * 0.82)));
    }
    out
}

fn head_polygon(c: P2, r: f32, tilt: f32) -> Vec<P2> {
    let steps = 56;
    let (s, co) = tilt.sin_cos();
    let mut v = Vec::with_capacity(steps);
    for i in 0..steps {
        let th = i as f32 / steps as f32 * std::f32::consts::TAU;
        let (sa, ca) = th.sin_cos();
        let mut rx = r;
        let mut ry = r;
        // Narrow the lower half into a jaw/chin rather than a perfect circle.
        if sa > 0.0 {
            let k = sa;
            rx = r * (1.0 - 0.26 * k * k);
            ry = r * (1.0 + 0.06 * k);
        }
        let x = ca * rx;
        let y = sa * ry;
        v.push([c[0] + x * co - y * s, c[1] + x * s + y * co]);
    }
    v
}

// ── Post-draw detail ─────────────────────────────────────────────────────

enum Post {
    Fill(Vec<P2>, [f32; 3], f32),
    Stroke(Vec<P2>, f32, [f32; 3]),
}

struct Part {
    poly: Vec<P2>,
    mat: Mat,
    depth: f32,
    outline: f32,
    core: bool,
    /// Cylindrical parts shade along their screen axis (terminator runs with
    /// the form); rounded parts use a light-facing terminator (`None`).
    axis: Option<P2>,
    post: Vec<Post>,
}

// ── Public entry points ──────────────────────────────────────────────────

pub fn render_m0(w: u32, h: u32) -> RgbaImage {
    const SS: u32 = 2;
    let big = render_figure_impl(&FigureSpec::hero(), w * SS, h * SS, false);
    image::imageops::resize(&big, w, h, FilterType::Triangle)
}

pub fn render_m0_debug(w: u32, h: u32) -> RgbaImage {
    const SS: u32 = 2;
    let big = render_figure_impl(&FigureSpec::hero(), w * SS, h * SS, true);
    image::imageops::resize(&big, w, h, FilterType::Triangle)
}

/// Render any figure spec. This is the generative entry point.
pub fn render_figure(spec: &FigureSpec, w: u32, h: u32) -> RgbaImage {
    const SS: u32 = 2;
    let big = render_figure_impl(spec, w * SS, h * SS, false);
    image::imageops::resize(&big, w, h, FilterType::Triangle)
}

// ── The renderer ─────────────────────────────────────────────────────────

fn render_figure_impl(spec: &FigureSpec, w: u32, h: u32, debug: bool) -> RgbaImage {
    let wf = w as f32;
    let hf = h as f32;
    let mut img = RgbaImage::from_pixel(w, h, rgba3(spec.style.paper));

    let prop = spec.dna.proportions;
    let head_d = prop.head_d();
    let pose = Pose::solve(&prop, &spec.pose);
    let cam = Camera::from_rig(&spec.camera);
    let light = p2norm(spec.light.dir);
    let style = &spec.style;

    let joints = [
        pose.pelvis, pose.chest, pose.neck, pose.head,
        pose.sh_r, pose.sh_l, pose.hip_r, pose.hip_l,
        pose.elbow_r, pose.wrist_r, pose.hand_r,
        pose.elbow_l, pose.wrist_l, pose.hand_l,
        pose.knee_r, pose.ankle_r, pose.toe_r,
        pose.knee_l, pose.ankle_l, pose.toe_l,
    ];
    let proj: Vec<(f32, f32, f32)> = joints.iter().map(|j| cam.project(*j)).collect();
    let mut raw: Vec<(f32, f32)> = proj.iter().map(|p| (p.0, p.1)).collect();
    // Include hair top so framing doesn't clip the crown.
    let (hx, hy, _hd) = cam.project(pose.head);
    raw.push((hx, hy - prop.head_r() * cam.focal / proj[3].2));
    let fit = Fit::fit(&raw, wf, hf, hf * spec.camera.margin);

    let scale_of = |depth: f32| cam.focal / depth * fit.scale;
    let pj = |p: V3| {
        let (sx, sy, d) = cam.project(p);
        (fit.apply((sx, sy)), d)
    };

    // Background: a red sun-disc halo, a sparse sunburst, and a ground plane.
    // Quiet paper with one strong accent so the dark figure owns the panel.
    if !debug {
        let ink_soft = [0.55, 0.54, 0.52];
        let ink = [0.055, 0.06, 0.075];
        let (hcx, hcy) = (proj[3].0, proj[3].1);
        let dc = fit.apply((hcx, hcy));
        let dr = hf * 0.32;

        // Disc: a darker rim + bright core.
        fill(
            &mut img,
            &ellipse_poly([dc[0], dc[1] + dr * 0.05], dr * 1.02, dr * 1.02, 0.0, 72),
            [0.60, 0.07, 0.07],
            1.0,
        );
        fill(
            &mut img,
            &ellipse_poly([dc[0], dc[1] + dr * 0.05], dr * 0.955, dr * 0.955, 0.0, 72),
            [0.80, 0.14, 0.14],
            1.0,
        );
        stroke_closed(
            &mut img,
            &ellipse_poly([dc[0], dc[1] + dr * 0.05], dr * 1.05, dr * 1.05, 0.0, 80),
            2.4,
            ink,
        );
        // Sparse radial sunburst beyond the disc.
        for k in 0..64 {
            if k % 3 == 0 {
                continue;
            }
            let a = k as f32 / 64.0 * std::f32::consts::TAU;
            let r0 = dr * 1.10;
            let r1 = hf * 1.20;
            let p0 = [dc[0] + r0 * a.cos(), dc[1] + dr * 0.05 + r0 * a.sin()];
            let p1 = [dc[0] + r1 * a.cos(), dc[1] + dr * 0.05 + r1 * a.sin()];
            stroke_uniform(&mut img, &[p0, p1], 1.3, ink_soft);
        }
        // Ground plane and horizon line.
        let gy = pj(V3::new(0.0, 0.16, 0.0)).0[1];
        let band = vec![[0.0, gy], [wf, gy], [wf, hf], [0.0, hf]];
        fill(&mut img, &band, [0.80, 0.79, 0.76], 1.0);
        stroke_uniform(&mut img, &[[0.0, gy], [wf, gy]], 2.0, [0.34, 0.33, 0.33]);
        // Soft ambient drop shadow under the figure.
        let (pc, _) = pj(pose.pelvis);
        let gs = ellipse_poly([pc[0], gy + hf * 0.010], wf * 0.24, hf * 0.038, 0.0, 48);
        fill(&mut img, &gs, [0.48, 0.46, 0.45], 0.28);
        // Crisp contact shadow under each planted foot.
        for toe in [pose.toe_r, pose.toe_l] {
            let (tp, td) = pj(toe);
            let rx = scale_of(td) * 0.72 * head_d;
            let ry = rx * 0.26;
            let sh = ellipse_poly([tp[0], tp[1] + ry * 0.7], rx, ry, 0.0, 36);
            fill(&mut img, &sh, [0.30, 0.29, 0.30], 0.20);
        }
    }

    let mut parts: Vec<Part> = Vec::new();

    // Torso silhouette from the canon (hourglass): widths are head-d multiples.
    let hd = head_d;
    let torso_world = [
        torso_point(&prop, &spec.pose, 0.21 * hd, 0.815, -0.02),
        torso_point(&prop, &spec.pose, 0.64 * hd, 0.800, 0.0),
        torso_point(&prop, &spec.pose, 1.13 * hd, 0.772, 0.02),
        torso_point(&prop, &spec.pose, 0.95 * hd, 0.685, 0.0),
        torso_point(&prop, &spec.pose, 0.80 * hd, 0.620, 0.03),
        torso_point(&prop, &spec.pose, 0.60 * hd, 0.550, 0.05),
        torso_point(&prop, &spec.pose, 0.68 * hd, 0.500, 0.07),
        torso_point(&prop, &spec.pose, 0.80 * hd, 0.468, 0.08),
        torso_point(&prop, &spec.pose, 0.42 * hd, 0.446, 0.10),
        torso_point(&prop, &spec.pose, 0.0, 0.432, 0.12),
        torso_point(&prop, &spec.pose, -0.42 * hd, 0.446, 0.10),
        torso_point(&prop, &spec.pose, -0.80 * hd, 0.468, 0.08),
        torso_point(&prop, &spec.pose, -0.68 * hd, 0.500, 0.07),
        torso_point(&prop, &spec.pose, -0.60 * hd, 0.550, 0.05),
        torso_point(&prop, &spec.pose, -0.80 * hd, 0.620, 0.03),
        torso_point(&prop, &spec.pose, -0.95 * hd, 0.685, 0.0),
        torso_point(&prop, &spec.pose, -1.13 * hd, 0.772, 0.02),
        torso_point(&prop, &spec.pose, -0.64 * hd, 0.800, 0.0),
        torso_point(&prop, &spec.pose, -0.21 * hd, 0.815, -0.02),
    ];
    let torso2: Vec<P2> = torso_world.iter().map(|p| pj(*p).0).collect();
    let torso_poly = closed_spline(&torso2, 7);
    let torso_depth = (proj[1].2 + proj[0].2) * 0.5;
    let mut torso_post = Vec::new();
    let chest_depth = proj[1].2;
    let px = |d: f32| scale_of(chest_depth) * d; // world→screen scale at chest
    // Belt: a solid band with a red buckle.
    let belt = vec![
        pj(torso_point(&prop, &spec.pose, 0.62 * hd, 0.548, 0.06)).0,
        pj(torso_point(&prop, &spec.pose, -0.62 * hd, 0.548, 0.06)).0,
        pj(torso_point(&prop, &spec.pose, -0.68 * hd, 0.498, 0.08)).0,
        pj(torso_point(&prop, &spec.pose, 0.68 * hd, 0.498, 0.08)).0,
    ];
    torso_post.push(Post::Fill(belt, [0.08, 0.08, 0.10], 1.0));
    let bc = pj(torso_point(&prop, &spec.pose, 0.0, 0.523, 0.02)).0;
    let bs = px(0.075 * hd);
    torso_post.push(Post::Fill(
        vec![
            [bc[0] - bs, bc[1] - bs * 0.8],
            [bc[0] + bs, bc[1] - bs * 0.8],
            [bc[0] + bs, bc[1] + bs * 0.8],
            [bc[0] - bs, bc[1] + bs * 0.8],
        ],
        [0.80, 0.14, 0.14],
        1.0,
    ));
    // Collar band at the neck base.
    let collar = vec![
        pj(torso_point(&prop, &spec.pose, 0.30 * hd, 0.807, 0.02)).0,
        pj(torso_point(&prop, &spec.pose, -0.30 * hd, 0.807, 0.02)).0,
        pj(torso_point(&prop, &spec.pose, -0.35 * hd, 0.772, 0.04)).0,
        pj(torso_point(&prop, &spec.pose, 0.35 * hd, 0.772, 0.04)).0,
    ];
    torso_post.push(Post::Fill(collar, [0.20, 0.21, 0.25], 1.0));
    // Chest emblem: a red diamond.
    let ec = pj(torso_point(&prop, &spec.pose, 0.0, 0.716, -0.05)).0;
    let es = px(0.085 * hd);
    torso_post.push(Post::Fill(
        vec![
            [ec[0], ec[1] - es * 1.3],
            [ec[0] + es, ec[1]],
            [ec[0], ec[1] + es * 1.3],
            [ec[0] - es, ec[1]],
        ],
        [0.80, 0.14, 0.14],
        1.0,
    ));
    // Shoulder seams.
    let sl = pj(torso_point(&prop, &spec.pose, -0.92 * hd, 0.762, 0.0)).0;
    let sr = pj(torso_point(&prop, &spec.pose, 0.92 * hd, 0.762, 0.0)).0;
    torso_post.push(Post::Stroke(vec![sl, sr], 0.6, style.ink));
    parts.push(Part {
        poly: torso_poly,
        mat: Mat::Suit,
        depth: torso_depth,
        outline: 1.9,
        core: true,
        axis: Some([0.0, 1.0]),
        post: torso_post,
    });

    // Neck: spans from the shoulder line up under the jaw so the head is
    // seated on the body, never floating.
    let neck_pts = [
        pj(torso_point(&prop, &spec.pose, 0.0, 0.770, 0.0)).0,
        pj(torso_point(&prop, &spec.pose, 0.0, 0.862, 0.0)).0,
    ];
    let nr = 0.155 * hd * scale_of(proj[2].2);
    let neck_poly = tube_polygon(&neck_pts, &[nr, nr * 1.1]);
    parts.push(Part {
        poly: neck_poly,
        mat: Mat::Skin,
        // Force the neck behind the head so it cannot paint over the jaw.
        depth: proj[3].2 + 0.10,
        outline: 1.4,
        core: false,
        axis: Some([0.0, 1.0]),
        post: vec![],
    });

    // Head.
    let (hc, hdepth) = pj(pose.head);
    let hr = scale_of(hdepth) * prop.head_r();
    let head_poly = head_polygon(hc, hr, -0.10);
    let face_post = build_face(hc, hr, -0.10);
    parts.push(Part {
        poly: head_poly,
        mat: Mat::Skin,
        depth: hdepth,
        outline: 1.6,
        core: true,
        axis: None,
        post: face_post,
    });

    // Hair (screen-space mass, swept clumps, side locks).
    let hair_polys = build_hair(hc, hr, spec.dna.hair_len);
    for (i, hp) in hair_polys.into_iter().enumerate() {
        parts.push(Part {
            poly: hp,
            mat: Mat::Hair,
            depth: hdepth - 0.03 - i as f32 * 0.001,
            outline: 1.0,
            core: false,
            axis: None,
            post: Vec::new(),
        });
    }
    if !debug {
        // Hair shine: a paper-white cut band across the crown.
        let mut band = Vec::new();
        let steps = 9;
        let a0 = 205.0f32.to_radians();
        let a1 = 255.0f32.to_radians();
        for i in 0..=steps {
            let a = a0 + (a1 - a0) * (i as f32 / steps as f32);
            band.push([hc[0] + hr * 0.94 * a.cos(), hc[1] + hr * 0.94 * a.sin()]);
        }
        for i in (0..=steps).rev() {
            let a = a0 + (a1 - a0) * (i as f32 / steps as f32);
            band.push([hc[0] + hr * 0.80 * a.cos(), hc[1] + hr * 0.80 * a.sin()]);
        }
        parts.push(Part {
            poly: band,
            mat: Mat::Skin,
            depth: hdepth - 0.06,
            outline: 0.0,
            core: false,
            axis: None,
            post: vec![],
        });
    }

    // ── Limbs ──
    let arm_profile = [
        (0.0, 0.22),
        (0.14, 0.235),
        (0.30, 0.205),
        (0.44, 0.165),
        (0.52, 0.145),
        (0.66, 0.180),
        (0.86, 0.125),
        (1.0, 0.115),
    ];
    let leg_profile = [
        (0.0, 0.36),
        (0.14, 0.345),
        (0.40, 0.27),
        (0.52, 0.20),
        (0.66, 0.255),
        (0.86, 0.145),
        (1.0, 0.115),
    ];

    // Right arm.
    let (ar_c, ar_r) = build_limb(&cam, &fit, &[pose.sh_r, pose.elbow_r, pose.wrist_r], &arm_profile, head_d, 10);
    let ar_axis = p2norm(p2sub(*ar_c.last().unwrap(), ar_c[0]));
    let ar_depth = (proj[4].2 + proj[8].2 + proj[9].2) / 3.0;
    parts.push(Part { poly: tube_polygon(&ar_c, &ar_r), mat: Mat::Suit, depth: ar_depth, outline: 1.8, core: true, axis: Some(ar_axis), post: vec![] });
    // Right fist.
    let (hand_r_c, hand_r_d) = pj(pose.hand_r);
    let hrr = scale_of(hand_r_d) * 0.20 * hd;
    let wr = pj(pose.wrist_r).0;
    let fa = p2norm(p2sub(hand_r_c, wr));
    let mut fist_r_post = Vec::new();
    {
        let perp = p2perp(fa);
        for k in 0..3 {
            let off = (k as f32 - 1.0) * hrr * 0.42;
            let c = p2add(hand_r_c, p2mul(fa, off));
            fist_r_post.push(Post::Stroke(
                vec![p2sub(c, p2mul(perp, hrr * 0.48)), p2add(c, p2mul(perp, hrr * 0.48))],
                (hrr * 0.10).max(1.0),
                style.ink,
            ));
        }
    }
    parts.push(Part {
        poly: ellipse_poly(hand_r_c, hrr * 1.02, hrr * 0.92, fa[1].atan2(fa[0]), 20),
        mat: Mat::Skin,
        depth: hand_r_d - 0.03,
        outline: 1.4,
        core: true,
        axis: None,
        post: fist_r_post,
    });

    // Left arm.
    let (al_c, al_r) = build_limb(&cam, &fit, &[pose.sh_l, pose.elbow_l, pose.wrist_l], &arm_profile, head_d, 10);
    let al_axis = p2norm(p2sub(*al_c.last().unwrap(), al_c[0]));
    let al_depth = (proj[5].2 + proj[11].2 + proj[12].2) / 3.0;
    parts.push(Part { poly: tube_polygon(&al_c, &al_r), mat: Mat::Suit, depth: al_depth, outline: 1.8, core: true, axis: Some(al_axis), post: vec![] });
    let (hand_l_c, hand_l_d) = pj(pose.hand_l);
    let hlr = scale_of(hand_l_d) * 0.19 * hd;
    let wl = pj(pose.wrist_l).0;
    let la = p2norm(p2sub(hand_l_c, wl));
    let mut fist_l_post = Vec::new();
    {
        let perp = p2perp(la);
        for k in 0..3 {
            let off = (k as f32 - 1.0) * hlr * 0.42;
            let c = p2add(hand_l_c, p2mul(la, off));
            fist_l_post.push(Post::Stroke(
                vec![p2sub(c, p2mul(perp, hlr * 0.44)), p2add(c, p2mul(perp, hlr * 0.44))],
                (hlr * 0.10).max(1.0),
                style.ink,
            ));
        }
    }
    parts.push(Part {
        poly: ellipse_poly(hand_l_c, hlr * 1.0, hlr * 1.15, la[1].atan2(la[0]), 20),
        mat: Mat::Skin,
        depth: hand_l_d - 0.02,
        outline: 1.4,
        core: true,
        axis: None,
        post: fist_l_post,
    });

    // Right leg + boot.
    let (lr_c, lr_r) = build_limb(&cam, &fit, &[pose.hip_r, pose.knee_r, pose.ankle_r], &leg_profile, head_d, 12);
    let lr_axis = p2norm(p2sub(*lr_c.last().unwrap(), lr_c[0]));
    let lr_depth = (proj[6].2 + proj[14].2 + proj[15].2) / 3.0;
    parts.push(Part { poly: tube_polygon(&lr_c, &lr_r), mat: Mat::Suit, depth: lr_depth, outline: 2.0, core: true, axis: Some(lr_axis), post: vec![] });
    let (br_c, br_r2) = build_limb(&cam, &fit, &[pose.ankle_r, pose.toe_r], &[(0.0, 0.20), (0.5, 0.23), (1.0, 0.17)], head_d, 8);
    let br_axis = p2norm(p2sub(*br_c.last().unwrap(), br_c[0]));
    let br_sole = sole_line(&br_c, &br_r2);
    let br_sole_w = (br_r2[br_r2.len() / 2] * 0.30).max(1.5);
    parts.push(Part { poly: tube_polygon(&br_c, &br_r2), mat: Mat::Suit, depth: proj[15].2 - 0.05, outline: 1.8, core: true, axis: Some(br_axis), post: vec![Post::Stroke(br_sole, br_sole_w, style.ink)] });

    // Left leg + boot.
    let (ll_c, ll_r) = build_limb(&cam, &fit, &[pose.hip_l, pose.knee_l, pose.ankle_l], &leg_profile, head_d, 12);
    let ll_axis = p2norm(p2sub(*ll_c.last().unwrap(), ll_c[0]));
    let ll_depth = (proj[7].2 + proj[17].2 + proj[18].2) / 3.0;
    parts.push(Part { poly: tube_polygon(&ll_c, &ll_r), mat: Mat::Suit, depth: ll_depth, outline: 2.0, core: true, axis: Some(ll_axis), post: vec![] });
    let (bl_c, bl_r2) = build_limb(&cam, &fit, &[pose.ankle_l, pose.toe_l], &[(0.0, 0.20), (0.5, 0.23), (1.0, 0.17)], head_d, 8);
    let bl_axis = p2norm(p2sub(*bl_c.last().unwrap(), bl_c[0]));
    let bl_sole = sole_line(&bl_c, &bl_r2);
    let bl_sole_w = (bl_r2[bl_r2.len() / 2] * 0.30).max(1.5);
    parts.push(Part { poly: tube_polygon(&bl_c, &bl_r2), mat: Mat::Suit, depth: proj[18].2 - 0.05, outline: 1.8, core: true, axis: Some(bl_axis), post: vec![Post::Stroke(bl_sole, bl_sole_w, style.ink)] });

    // ── Paint back-to-front ──
    parts.sort_by(|a, b| b.depth.partial_cmp(&a.depth).unwrap_or(std::cmp::Ordering::Equal));

    for part in &parts {
        let sh = style.shade(part.mat);
        fill(&mut img, &part.poly, sh.base, 1.0);
        if !debug {
            let mid = match part.axis {
                Some(ax) => shadow_along(&part.poly, ax, light, spec.light.shadow_frac),
                None => form_shadow(&part.poly, light, spec.light.shadow_frac),
            };
            // Suit reads as ink hatching (hand-drawn); skin stays smooth.
            if matches!(part.mat, Mat::Suit) {
                hatch_polygon(&mut img, &mid, -0.72, 8.5, 1.0, 2.0, sh.mid, 2);
            } else {
                fill(&mut img, &mid, sh.mid, 1.0);
            }
            if part.core {
                let core = match part.axis {
                    Some(ax) => shadow_along(&part.poly, ax, light, spec.light.core_frac),
                    None => form_shadow(&part.poly, light, spec.light.core_frac),
                };
                fill(&mut img, &core, sh.core, 1.0);
            }
            for post in &part.post {
                match post {
                    Post::Fill(p, c, o) => fill(&mut img, p, *c, *o),
                    Post::Stroke(p, w, c) => stroke_uniform(&mut img, p, *w, *c),
                }
            }
        }
        // Outline weight hierarchy: contours heavy, interior forms light.
        // `outline == 0.0` marks a painting-only part (e.g. hair shine).
        if part.outline > 0.0 {
            let ow = if debug {
                4.0
            } else {
                (part.outline * 1.5 * 2.0 * style.weight).max(1.5)
            };
            stroke_closed(&mut img, &part.poly, ow, style.ink);
        }
    }

    // Panel frame: thin inner border with red HUD corner brackets.
    if !debug {
        let m = 22.0;
        let red = [0.80, 0.14, 0.14];
        stroke_closed(
            &mut img,
            &[[m, m], [wf - m, m], [wf - m, hf - m], [m, hf - m]],
            2.0,
            style.ink,
        );
        let bl = 46.0;
        let th = 3.5;
        let corners = [
            (m, m, 1.0f32, 1.0f32),
            (wf - m, m, -1.0, 1.0),
            (m, hf - m, 1.0, -1.0),
            (wf - m, hf - m, -1.0, -1.0),
        ];
        for (cx, cy, sx, sy) in corners {
            stroke_uniform(
                &mut img,
                &[[cx + sx * bl, cy], [cx, cy], [cx, cy + sy * bl]],
                th,
                red,
            );
        }
    }

    img
}

// ── Face ─────────────────────────────────────────────────────────────────

/// Face features laid out in screen space relative to the head centre, then
/// rotated to match the head tilt. Real anatomical structure: eye sockets with
/// iris depth, brow ridge shadow, nose bridge + wings, upper + lower lip.
fn build_face(hc: P2, hr: f32, tilt: f32) -> Vec<Post> {
    let mut out = Vec::new();
    let ink = [0.055, 0.06, 0.075];
    let (s, co) = tilt.sin_cos();
    let xf = |x: f32, y: f32| -> P2 {
        let px = x * hr;
        let py = y * hr;
        [hc[0] + px * co - py * s, hc[1] + px * s + py * co]
    };

    let eye_y = 0.04;
    let eye_dx = 0.32;
    let eye_w = hr * 0.30;
    let eye_h = hr * 0.18;

    for side in [-1.0f32, 1.0] {
        let ex = side * eye_dx;
        let ec = xf(ex, eye_y);
        let ew = hr * 0.30;
        let eh = hr * 0.18;

        // ── Eye socket: deep shadow under brow ridge ──
        let socket_pts = vec![
            xf(ex - side * ew * 0.85, eye_y - eh * 0.30),
            xf(ex - side * ew * 0.95, eye_y - eh * 0.05),
            xf(ex - side * ew * 0.90, eye_y + eh * 0.40),
            xf(ex + side * ew * 0.90, eye_y + eh * 0.40),
            xf(ex + side * ew * 0.95, eye_y - 0.05),
            xf(ex + side * ew * 0.85, eye_y - 0.30),
        ];
        out.push(Post::Fill(socket_pts.clone(), [0.15, 0.16, 0.20], 1.0));
        out.push(Post::Stroke(socket_pts.clone(), (hr * 0.040).max(0.8), ink));

        // ── Eyelids: upper thick, lower thin ──
        let upper = vec![
            xf(ex - side * ew * 0.92, eye_y - eh * 0.15),
            xf(ex - side * ew * 0.20, eye_y - eh * 0.55),
            xf(ex, eye_y - eh * 0.62),
            xf(ex + side * ew * 0.20, eye_y - eh * 0.55),
            xf(ex + side * ew * 0.92, eye_y - 0.15),
        ];
        out.push(Post::Stroke(upper, (hr * 0.080).max(1.3), ink));
        let lower = vec![
            xf(ex - side * ew * 0.88, eye_y + eh * 0.20),
            xf(ex - side * ew * 0.20, eye_y + eh * 0.30),
            xf(ex, eye_y + eh * 0.32),
            xf(ex + side * ew * 0.20, eye_y + eh * 0.30),
            xf(ex + side * ew * 0.88, eye_y + eh * 0.20),
        ];
        out.push(Post::Stroke(lower, (hr * 0.035).max(0.8), ink));

        // ── Iris & pupil ──
        let iris_r = eh * 0.55;
        let pupil_r = eh * 0.28;
        out.push(Post::Fill(
            ellipse_poly(ec, iris_r, iris_r, 0.0, 24),
            [0.12, 0.12, 0.15],
            1.0,
        ));
        out.push(Post::Fill(
            ellipse_poly(ec, pupil_r, pupil_r, 0.0, 16),
            [0.03, 0.03, 0.04],
            1.0,
        ));
        // Highlight: specular dot top-left of iris.
        let hp = [ec[0] - hr * 0.08, ec[1] - hr * 0.12];
        out.push(Post::Fill(
            ellipse_poly(hp, iris_r * 0.30, iris_r * 0.30, 0.0, 8),
            [0.95, 0.96, 0.98],
            1.0,
        ));
    }

    // ── Brow ridge: thick curved bone above eyes ──
    for side in [-1.0f32, 1.0] {
        let ex = side * eye_dx;
        let ec = xf(ex, eye_y);
        let ew = hr * 0.30;
        out.push(Post::Stroke(
            vec![
                xf(ex - side * ew * 0.90, eye_y - 0.10),
                xf(ex - side * ew * 0.10, eye_y - 0.22),
                xf(ex + side * ew * 0.10, eye_y - 0.24),
                xf(ex + side * ew * 0.90, eye_y - 0.10),
            ],
            (hr * 0.10).max(1.4),
            ink,
        ));
    }

    // ── Nose: bridge from brow to tip, flared wings ──
    let nose_top = xf(0.0, 0.06);
    let nose_tip = xf(0.0, 0.32);
    let nose_w = hr * 0.22;
    out.push(Post::Stroke(
        vec![xf(0.0, 0.08), xf(0.0, 0.26)],
        (hr * 0.050).max(1.0),
        ink,
    ));
    // Nostril wings flanking the nose bottom.
    out.push(Post::Stroke(
        vec![xf(-0.030, 0.28), xf(0.0, 0.30), xf(0.030, 0.28)],
        (hr * 0.035).max(1.0),
        ink,
    ));
    // Nostril shadows.
    out.push(Post::Fill(
        ellipse_poly(xf(-0.015, 0.27), hr * 0.07, hr * 0.12, -15.0f32.to_radians(), 10),
        [0.10, 0.11, 0.13],
        1.0,
    ));
    out.push(Post::Fill(
        ellipse_poly(xf(0.015, 0.27), hr * 0.07, hr * 0.12, -15.0f32.to_radians(), 10),
        [0.10, 0.11, 0.13],
        1.0,
    ));

    // ── Mouth: upper + lower lip as separate volumes ──
    let mw = hr * 0.30;
    let mouth_y = 0.44;
    let my = mouth_y;
    out.push(Post::Stroke(
        vec![
            xf(-mw / 2.0, my),
            xf(-mw / 3.0, my + hr * 0.03),
            xf(0.0, my + hr * 0.05),
            xf(mw / 3.0, my + hr * 0.03),
            xf(mw / 2.0, my),
        ],
        (hr * 0.040).max(1.0),
        ink,
    ));
    out.push(Post::Stroke(
        vec![
            xf(-mw / 2.0, my),
            xf(-mw / 3.0, my - hr * 0.02),
            xf(0.0, my - hr * 0.03),
            xf(mw / 3.0, my - hr * 0.02),
            xf(mw / 2.0, my),
        ],
        (hr * 0.030).max(0.8),
        ink,
    ));
    out
}

fn eye_posts(e: P2, ew: f32, eh: f32, sign: f32) -> Vec<Post> {
    let mut out = Vec::new();
    let inner = [e[0] - sign * ew * 0.9, e[1] + eh * 0.10];
    let outer = [e[0] + sign * ew * 1.0, e[1] - eh * 0.15];
    let topm = [e[0] + sign * ew * 0.05, e[1] - eh * 1.15];
    let botm = [e[0] + sign * ew * 0.05, e[1] + eh * 0.85];
    let mut sclera = vec![inner];
    sclera.extend(catmull3(inner, topm, outer, 8));
    sclera.extend(catmull3(outer, botm, inner, 8));
    out.push(Post::Fill(sclera.clone(), PAPER, 1.0));
    let ic = [e[0] + sign * ew * 0.02, e[1] - eh * 0.02];
    out.push(Post::Fill(ellipse_poly(ic, eh * 0.92, eh * 0.92, 0.0, 20), [0.20, 0.16, 0.15], 1.0));
    out.push(Post::Fill(ellipse_poly(ic, eh * 0.46, eh * 0.46, 0.0, 16), [0.055, 0.06, 0.075], 1.0));
    out.push(Post::Fill(
        ellipse_poly([ic[0] - eh * 0.30, ic[1] - eh * 0.30], eh * 0.22, eh * 0.22, 0.0, 12),
        [1.0, 1.0, 1.0],
        1.0,
    ));
    let mut upper = vec![inner];
    upper.extend(catmull3(inner, topm, outer, 10));
    out.push(Post::Stroke(upper, (eh * 0.55).max(1.4), [0.055, 0.06, 0.075]));
    let mut lower = vec![outer];
    lower.extend(catmull3(outer, botm, inner, 10));
    out.push(Post::Stroke(lower, (eh * 0.14).max(0.8), [0.055, 0.06, 0.075]));
    out
}

fn catmull3(a: P2, b: P2, c: P2, n: usize) -> Vec<P2> {
    let mut out = Vec::with_capacity(n);
    for i in 1..n {
        let t = i as f32 / n as f32;
        let mt = 1.0 - t;
        out.push([
            mt * mt * a[0] + 2.0 * mt * t * b[0] + t * t * c[0],
            mt * mt * a[1] + 2.0 * mt * t * b[1] + t * t * c[1],
        ]);
    }
    out
}

// ── Hair (screen-space clumps) ───────────────────────────────────────────

fn clump(base: P2, tip: P2, width: f32) -> Vec<P2> {
    let d = p2norm(p2sub(tip, base));
    let p = p2perp(d);
    vec![
        p2sub(base, p2mul(p, width * 0.5)),
        tip,
        p2add(base, p2mul(p, width * 0.5)),
    ]
}

fn build_hair(hc: P2, hr: f32, hair_len: f32) -> Vec<Vec<P2>> {
    let r = hr;
    let (cx, cy) = (hc[0], hc[1]);
    let mut out = Vec::new();

    // Main mass: crown and temples with a jagged hairline across the brow.
    // Runs clockwise from the left temple, over the crown, down to the right
    // temple, then back along the hairline.
    out.push(vec![
        [cx - 0.98 * r, cy + 0.10 * r],
        [cx - 1.06 * r, cy - 0.34 * r],
        [cx - 0.80 * r, cy - 0.82 * r],
        [cx - 0.30 * r, cy - 1.10 * r],
        [cx + 0.22 * r, cy - 1.14 * r],
        [cx + 0.72 * r, cy - 0.92 * r],
        [cx + 1.04 * r, cy - 0.42 * r],
        [cx + 0.99 * r, cy + 0.12 * r],
        [cx + 0.66 * r, cy - 0.20 * r],
        [cx + 0.42 * r, cy - 0.38 * r],
        [cx + 0.14 * r, cy - 0.26 * r],
        [cx - 0.12 * r, cy - 0.40 * r],
        [cx - 0.42 * r, cy - 0.24 * r],
        [cx - 0.70 * r, cy - 0.38 * r],
    ]);

    // Swept clumps: wide at the base, tapering, biased to one side.
    let clumps = [
        ([cx - 0.72 * r, cy - 0.70 * r], [cx - 0.98 * r, cy - 1.28 * r], 0.42),
        ([cx - 0.40 * r, cy - 0.98 * r], [cx - 0.28 * r, cy - 1.60 * r], 0.48),
        ([cx + 0.02 * r, cy - 1.08 * r], [cx + 0.34 * r, cy - 1.66 * r], 0.50),
        ([cx + 0.44 * r, cy - 0.96 * r], [cx + 0.92 * r, cy - 1.30 * r], 0.46),
        ([cx + 0.80 * r, cy - 0.66 * r], [cx + 1.28 * r, cy - 0.86 * r], 0.40),
    ];
    for (b, t, w) in clumps {
        let tip = [cx + (t[0] - cx) * hair_len, cy + (t[1] - cy) * hair_len];
        out.push(clump(b, tip, hr * w));
    }

    // Side locks framing the face.
    out.push(vec![
        [cx - 0.96 * r, cy - 0.02 * r],
        [cx - 0.74 * r, cy - 0.14 * r],
        [cx - 0.82 * r, cy + 0.58 * r],
    ]);
    out.push(vec![
        [cx + 0.74 * r, cy - 0.14 * r],
        [cx + 0.96 * r, cy - 0.02 * r],
        [cx + 0.84 * r, cy + 0.60 * r],
    ]);
    out
}

// ── Senses ───────────────────────────────────────────────────────────────

pub fn senses_report(img: &RgbaImage) -> String {
    let (w, h) = img.dimensions();
    let (mut paper, mut mid, mut dark) = (0u64, 0u64, 0u64);
    let (mut sum, mut n) = (0f64, 0u64);
    let mut grid = [[0u32; 6]; 4];
    for y in 0..h {
        for x in 0..w {
            let p = img.get_pixel(x, y).0;
            let l = (0.2126 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.0722 * p[2] as f32) / 255.0;
            sum += l as f64;
            n += 1;
            if l > 0.85 {
                paper += 1;
            } else if l > 0.30 {
                mid += 1;
            } else {
                dark += 1;
            }
            let gx = (x as u64 * 6 / w as u64).min(5) as usize;
            let gy = (y as u64 * 4 / h as u64).min(3) as usize;
            if l < 0.30 {
                grid[gy][gx] += 1;
            }
        }
    }
    let tot = n.max(1) as f64;
    let mut s = String::new();
    s.push_str("=== SENSES REPORT ===\n");
    s.push_str(&format!(
        "value_hist {{ paper {:.2}, mid {:.2}, ink {:.2} }}  mean_luma {:.2}\n",
        paper as f64 / tot,
        mid as f64 / tot,
        dark as f64 / tot,
        sum / tot
    ));
    let cw = (w as u64 / 6).max(1);
    let ch = (h as u64 / 4).max(1);
    s.push_str("ink_density grid (top→bottom, L→R, % per cell):\n");
    for row in &grid {
        s.push_str("  ");
        for c in row {
            let pct = *c as f64 / (cw * ch) as f64 * 100.0;
            s.push_str(&format!("{:5.1} ", pct));
        }
        s.push('\n');
    }
    s
}

#[cfg(test)]
mod pose_tests {
    use super::*;

    #[test]
    fn torso_pitch_rotates_upper_body_around_fixed_pelvis() {
        let proportions = Proportions::heroic();
        let upright_targets = PoseTargets::hero();
        let upright = Pose::solve(&proportions, &upright_targets);

        let mut pitched_targets = upright_targets;
        pitched_targets.torso_pitch = 35.0_f32.to_radians();
        let pitched = Pose::solve(&proportions, &pitched_targets);

        assert_eq!(pitched.pelvis.x, upright.pelvis.x);
        assert_eq!(pitched.pelvis.y, upright.pelvis.y);
        assert!((pitched.chest.x - upright.chest.x).abs() > 0.1);
        assert!((pitched.chest.y - upright.chest.y).abs() > 0.1);
        assert!((pitched.head.x - upright.head.x).abs() > 0.1);
    }

    #[test]
    fn torso_pitch_changes_rendered_figure_pixels() {
        let upright = FigureSpec::hero();
        let mut pitched = upright.clone();
        pitched.pose.torso_pitch = 28.0_f32.to_radians();

        let upright_image = render_figure(&upright, 360, 480);
        let pitched_image = render_figure(&pitched, 360, 480);
        assert_ne!(upright_image.as_raw(), pitched_image.as_raw());
    }
}
