//! Form → Project → Select → Hand.
//!
//! A general-purpose derivation engine. It knows nothing about any subject:
//! the subject is an SDF program (authored in Ink as tagged lists and parsed
//! into `Sdf3`), the camera is a yaw/pitch orthographic view, and the output is
//! ordinary editable `Mark`s.
//!
//!   1. FORM     `Sdf3` — a signed-distance expression tree (sphere, ellipsoid,
//!               capsule, half-space; union, smooth union, subtraction,
//!               intersection, translate, rotate, mirror).
//!   2. PROJECT  sphere-trace the field through an orthographic camera into a
//!               G-buffer: depth, view-space normal, visibility.
//!   3. SELECT   differentiate the G-buffer into the curves a draughtsman keeps:
//!               silhouette / occlusion (depth and coverage jumps), crease
//!               (normal discontinuity), light terminator. Trace each into
//!               ordered polylines and simplify (RDP).
//!   4. HAND     cut each curve into hand-sized pulls with overlap, and hand
//!               each pull to the gesture pen with a pressure envelope.
//!
//! Everything is deterministic and form-relative: rotate the form, the lines
//! re-derive; change a parameter of one part, only the curves that depend on it
//! move. No coordinate in this file refers to any drawing.

use crate::construct::fieldlang::Backdrop;
use crate::construct::inklang::Value;
use crate::construct::pen::{self, Pen};
use crate::construct::{Color, Mark, Path, Role, V2};

// ────────────────────────────────────────────────────────────────────────────
// 3-vector helpers
// ────────────────────────────────────────────────────────────────────────────

pub type V3 = [f32; 3];

#[inline]
fn v3(x: f32, y: f32, z: f32) -> V3 {
    [x, y, z]
}
#[inline]
fn add3(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
#[inline]
fn sub3(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
#[inline]
fn mul3(a: V3, s: f32) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
#[inline]
fn dot3(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
#[inline]
fn len3(a: V3) -> f32 {
    dot3(a, a).sqrt()
}
#[inline]
fn norm3(a: V3) -> V3 {
    let l = len3(a);
    if l < 1e-9 {
        v3(0.0, 0.0, 0.0)
    } else {
        mul3(a, 1.0 / l)
    }
}

// ────────────────────────────────────────────────────────────────────────────
// Form: signed-distance expression tree
// ────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug)]
pub enum Sdf3 {
    Sphere { c: V3, r: f32 },
    Ellipsoid { c: V3, r: V3 },
    Capsule { a: V3, b: V3, r: f32 },
    /// Axis-aligned box with centre `c` and half-extents `h`.
    Box { c: V3, h: V3 },
    /// Inside where dot(n, p) < d.
    Half { n: V3, d: f32 },
    Union(Vec<Sdf3>),
    Smooth(Vec<Sdf3>, f32),
    Sub(Box<Sdf3>, Box<Sdf3>),
    SmoothSub(Box<Sdf3>, Box<Sdf3>, f32),
    Inter(Box<Sdf3>, Box<Sdf3>),
    Translate(Box<Sdf3>, V3),
    /// Euler rotation (radians, applied X then Y then Z to the sample point).
    Rotate(Box<Sdf3>, V3),
    /// Union with the x-mirrored copy of the form.
    MirrorX(Box<Sdf3>),
}

#[inline]
fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

#[inline]
fn smax(a: f32, b: f32, k: f32) -> f32 {
    -smin(-a, -b, k)
}

fn rot_xyz(p: V3, e: V3) -> V3 {
    let (sx, cx) = e[0].sin_cos();
    let (sy, cy) = e[1].sin_cos();
    let (sz, cz) = e[2].sin_cos();
    // Rz * Ry * Rx applied to p
    let x1 = p[0];
    let y1 = p[1] * cx - p[2] * sx;
    let z1 = p[1] * sx + p[2] * cx;
    let x2 = x1 * cy + z1 * sy;
    let z2 = -x1 * sy + z1 * cy;
    let x3 = x2 * cz - y1 * sz;
    let y3 = x2 * sz + y1 * cz;
    v3(x3, y3, z2)
}

impl Sdf3 {
    pub fn eval(&self, p: V3) -> f32 {
        match self {
            Sdf3::Sphere { c, r } => len3(sub3(p, *c)) - r,
            Sdf3::Ellipsoid { c, r } => {
                let q = sub3(p, *c);
                let qx = q[0] / r[0];
                let qy = q[1] / r[1];
                let qz = q[2] / r[2];
                let k0 = (qx * qx + qy * qy + qz * qz).sqrt();
                let k1 =
                    (qx * qx / r[0] + qy * qy / r[1] + qz * qz / r[2]).sqrt().max(1e-6);
                k0 * (k0 - 1.0) / k1
            }
            Sdf3::Capsule { a, b, r } => {
                let pa = sub3(p, *a);
                let ba = sub3(*b, *a);
                let h = (dot3(pa, ba) / dot3(ba, ba).max(1e-9)).clamp(0.0, 1.0);
                len3(sub3(pa, mul3(ba, h))) - r
            }
            Sdf3::Box { c, h } => {
                let q = v3(
                    (p[0] - c[0]).abs() - h[0],
                    (p[1] - c[1]).abs() - h[1],
                    (p[2] - c[2]).abs() - h[2],
                );
                let outside = v3(q[0].max(0.0), q[1].max(0.0), q[2].max(0.0));
                len3(outside) + q[0].max(q[1]).max(q[2]).min(0.0)
            }
            Sdf3::Half { n, d } => dot3(*n, p) - d,
            Sdf3::Union(v) => v.iter().map(|f| f.eval(p)).fold(f32::MAX, f32::min),
            Sdf3::Smooth(v, k) => v
                .iter()
                .map(|f| f.eval(p))
                .fold(f32::MAX, |a, b| smin(a, b, *k)),
            Sdf3::Sub(a, b) => smax(a.eval(p), -b.eval(p), 0.02),
            Sdf3::SmoothSub(a, b, k) => smax(a.eval(p), -b.eval(p), *k),
            Sdf3::Inter(a, b) => a.eval(p).max(b.eval(p)),
            Sdf3::Translate(f, d) => f.eval(sub3(p, *d)),
            Sdf3::Rotate(f, e) => f.eval(rot_xyz(p, mul3(*e, -1.0))),
            Sdf3::MirrorX(f) => f.eval(p).min(f.eval(v3(-p[0], p[1], p[2]))),
        }
    }

    pub fn grad(&self, p: V3) -> V3 {
        const H: f32 = 0.0012;
        let dx = self.eval(add3(p, v3(H, 0.0, 0.0))) - self.eval(sub3(p, v3(H, 0.0, 0.0)));
        let dy = self.eval(add3(p, v3(0.0, H, 0.0))) - self.eval(sub3(p, v3(0.0, H, 0.0)));
        let dz = self.eval(add3(p, v3(0.0, 0.0, H))) - self.eval(sub3(p, v3(0.0, 0.0, H)));
        norm3(v3(dx, dy, dz))
    }

    /// Conservative model-space axis-aligned bounds.
    pub fn bounds(&self) -> (V3, V3) {
        match self {
            Sdf3::Sphere { c, r } => (sub3(*c, v3(*r, *r, *r)), add3(*c, v3(*r, *r, *r))),
            Sdf3::Ellipsoid { c, r } => (sub3(*c, *r), add3(*c, *r)),
            Sdf3::Box { c, h } => (sub3(*c, *h), add3(*c, *h)),
            Sdf3::Capsule { a, b, r } => {
                let lo = v3(a[0].min(b[0]) - r, a[1].min(b[1]) - r, a[2].min(b[2]) - r);
                let hi = v3(a[0].max(b[0]) + r, a[1].max(b[1]) + r, a[2].max(b[2]) + r);
                (lo, hi)
            }
            Sdf3::Half { .. } => (v3(-1e3, -1e3, -1e3), v3(1e3, 1e3, 1e3)),
            Sdf3::Union(v) | Sdf3::Smooth(v, _) => {
                let mut lo = v3(f32::MAX, f32::MAX, f32::MAX);
                let mut hi = v3(f32::MIN, f32::MIN, f32::MIN);
                for f in v {
                    let (a, b) = f.bounds();
                    for i in 0..3 {
                        lo[i] = lo[i].min(a[i]);
                        hi[i] = hi[i].max(b[i]);
                    }
                }
                (lo, hi)
            }
            Sdf3::Sub(a, _) | Sdf3::SmoothSub(a, _, _) | Sdf3::Translate(a, _) => {
                let (mut lo, mut hi) = a.bounds();
                if let Sdf3::Translate(_, d) = self {
                    for i in 0..3 {
                        lo[i] += d[i];
                        hi[i] += d[i];
                    }
                }
                (lo, hi)
            }
            Sdf3::Inter(a, b) => {
                let (al, ah) = a.bounds();
                let (bl, bh) = b.bounds();
                (
                    v3(al[0].max(bl[0]), al[1].max(bl[1]), al[2].max(bl[2])),
                    v3(ah[0].min(bh[0]), ah[1].min(bh[1]), ah[2].min(bh[2])),
                )
            }
            Sdf3::Rotate(a, _) => {
                let (lo, hi) = a.bounds();
                let mut r = 0.0f32;
                for i in 0..3 {
                    r = r.max(lo[i].abs()).max(hi[i].abs());
                }
                (v3(-r, -r, -r), v3(r, r, r))
            }
            Sdf3::MirrorX(a) => {
                let (lo, hi) = a.bounds();
                let m = lo[0].abs().max(hi[0].abs());
                (v3(-m, lo[1], lo[2]), v3(m, hi[1], hi[2]))
            }
        }
    }
}

// ────────────────────────────────────────────────────────────────────────────
// Ink → Sdf3
// ────────────────────────────────────────────────────────────────────────────

fn num(v: &Value, what: &str) -> Result<f32, String> {
    match v {
        Value::Num(n) => Ok(*n),
        other => Err(format!("form: expected number for {what}, got {}", other.kind())),
    }
}

fn sym(v: &Value) -> Result<&str, String> {
    match v {
        Value::Sym(s) => Ok(s.as_str()),
        other => Err(format!("form: expected tag symbol, got {}", other.kind())),
    }
}

/// Parse a tagged list such as `(list 'sphere 0 0 0 0.1)` or
/// `(smooth 0.05 f1 f2)` into an `Sdf3`.
pub fn parse_sdf(v: &Value) -> Result<Sdf3, String> {
    let items = match v {
        Value::List(l) if !l.is_empty() => l,
        other => return Err(format!("form: expected sdf list, got {}", other.kind())),
    };
    let tag = sym(&items[0])?;
    let a = &items[1..];
    let need = |n: usize| -> Result<(), String> {
        if a.len() < n {
            Err(format!("form `{tag}` needs {n} args, got {}", a.len()))
        } else {
            Ok(())
        }
    };
    match tag {
        "sphere" => {
            need(4)?;
            Ok(Sdf3::Sphere {
                c: v3(num(&a[0], "x")?, num(&a[1], "y")?, num(&a[2], "z")?),
                r: num(&a[3], "r")?,
            })
        }
        "ellipsoid" => {
            need(6)?;
            Ok(Sdf3::Ellipsoid {
                c: v3(num(&a[0], "x")?, num(&a[1], "y")?, num(&a[2], "z")?),
                r: v3(num(&a[3], "rx")?, num(&a[4], "ry")?, num(&a[5], "rz")?),
            })
        }
        "capsule" => {
            need(7)?;
            Ok(Sdf3::Capsule {
                a: v3(num(&a[0], "ax")?, num(&a[1], "ay")?, num(&a[2], "az")?),
                b: v3(num(&a[3], "bx")?, num(&a[4], "by")?, num(&a[5], "bz")?),
                r: num(&a[6], "r")?,
            })
        }
        "box" => {
            need(6)?;
            Ok(Sdf3::Box {
                c: v3(num(&a[0], "x")?, num(&a[1], "y")?, num(&a[2], "z")?),
                h: v3(num(&a[3], "hx")?, num(&a[4], "hy")?, num(&a[5], "hz")?),
            })
        }
        "half" => {
            need(4)?;
            Ok(Sdf3::Half {
                n: norm3(v3(num(&a[0], "nx")?, num(&a[1], "ny")?, num(&a[2], "nz")?)),
                d: num(&a[3], "d")?,
            })
        }
        "union" => {
            let mut out = Vec::new();
            for x in a {
                out.push(parse_sdf(x)?);
            }
            Ok(Sdf3::Union(out))
        }
        "smooth" => {
            need(2)?;
            let k = num(&a[0], "k")?;
            let mut out = Vec::new();
            for x in &a[1..] {
                out.push(parse_sdf(x)?);
            }
            Ok(Sdf3::Smooth(out, k))
        }
        "sub" => {
            need(2)?;
            Ok(Sdf3::Sub(Box::new(parse_sdf(&a[0])?), Box::new(parse_sdf(&a[1])?)))
        }
        "smooth-sub" => {
            need(3)?;
            Ok(Sdf3::SmoothSub(
                Box::new(parse_sdf(&a[0])?),
                Box::new(parse_sdf(&a[1])?),
                num(&a[2], "k")?,
            ))
        }
        "inter" => {
            need(2)?;
            Ok(Sdf3::Inter(Box::new(parse_sdf(&a[0])?), Box::new(parse_sdf(&a[1])?)))
        }
        "at" => {
            need(4)?;
            Ok(Sdf3::Translate(
                Box::new(parse_sdf(&a[3])?),
                v3(num(&a[0], "x")?, num(&a[1], "y")?, num(&a[2], "z")?),
            ))
        }
        "rot" => {
            need(4)?;
            Ok(Sdf3::Rotate(
                Box::new(parse_sdf(&a[3])?),
                v3(num(&a[0], "rx")?, num(&a[1], "ry")?, num(&a[2], "rz")?),
            ))
        }
        "mirror-x" => {
            need(1)?;
            Ok(Sdf3::MirrorX(Box::new(parse_sdf(&a[0])?)))
        }
        other => Err(format!("form: unknown sdf op `{other}`")),
    }
}

// ────────────────────────────────────────────────────────────────────────────
// Camera
// ────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub yaw: f32,
    pub pitch: f32,
    /// Pixels per model unit.
    pub scale: f32,
    /// Page position of the projected bounds centre.
    pub cx: f32,
    pub cy: f32,
    /// Light direction azimuth (radians), elevation fixed.
    pub light: f32,
    /// G-buffer resolution along the longer side.
    pub res: usize,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            yaw: 0.30,
            pitch: -0.04,
            scale: 460.0,
            cx: 595.0,
            cy: 640.0,
            light: -0.75,
            res: 280,
        }
    }
}

struct View {
    /// View-space bounds of the projected form (x0, y0, x1, y1).
    vx0: f32,
    vy0: f32,
    vx1: f32,
    vy1: f32,
    /// Page position of the view-space origin.
    ox: f32,
    oy: f32,
    scale: f32,
    c: Camera,
}

impl View {
    fn new(form: &Sdf3, c: Camera) -> Self {
        let (lo, hi) = form.bounds();
        // Cap absurd half-space bounds with a box.
        let lo = [lo[0].max(-1e3), lo[1].max(-1e3), lo[2].max(-1e3)];
        let hi = [hi[0].min(1e3), hi[1].min(1e3), hi[2].min(1e3)];
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for &x in &[lo[0], hi[0]] {
            for &y in &[lo[1], hi[1]] {
                for &z in &[lo[2], hi[2]] {
                    let p = head_to_view([x, y, z], c.yaw, c.pitch);
                    x0 = x0.min(p[0]);
                    y0 = y0.min(p[1]);
                    x1 = x1.max(p[0]);
                    y1 = y1.max(p[1]);
                }
            }
        }
        if x1 - x0 < 1e-4 {
            x1 = x0 + 1.0;
        }
        if y1 - y0 < 1e-4 {
            y1 = y0 + 1.0;
        }
        // Pad by 4% so strokes never sit on the G-buffer border.
        let padx = (x1 - x0) * 0.04;
        let pady = (y1 - y0) * 0.04;
        let (x0, x1, y0, y1) = (x0 - padx, x1 + padx, y0 - pady, y1 + pady);
        let vcx = (x0 + x1) * 0.5;
        let vcy = (y0 + y1) * 0.5;
        let ox = c.cx - vcx * c.scale;
        let oy = c.cy + vcy * c.scale;
        View { vx0: x0, vy0: y0, vx1: x1, vy1: y1, ox, oy, scale: c.scale, c }
    }

    fn page(&self, vx: f32, vy: f32) -> V2 {
        V2::new(self.ox + vx * self.scale, self.oy - vy * self.scale)
    }
}

fn view_to_head(v: V3, yaw: f32, pitch: f32) -> V3 {
    let (sy, cy) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    let x1 = v[0] * cy + v[2] * sy;
    let z1 = -v[0] * sy + v[2] * cy;
    let y2 = v[1] * cp - z1 * sp;
    let z2 = v[1] * sp + z1 * cp;
    v3(x1, y2, z2)
}

fn head_to_view(v: V3, yaw: f32, pitch: f32) -> V3 {
    let (sy, cy) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    let y1 = v[1] * cp + v[2] * sp;
    let z1 = -v[1] * sp + v[2] * cp;
    let x0 = v[0] * cy - z1 * sy;
    let z0 = v[0] * sy + z1 * cy;
    v3(x0, y1, z0)
}

// ────────────────────────────────────────────────────────────────────────────
// G-buffer: sphere-trace the field along the orthographic view axis
// ────────────────────────────────────────────────────────────────────────────

struct GBuffer {
    w: usize,
    h: usize,
    depth: Vec<f32>,
    nrm: Vec<V3>,
    hit: Vec<bool>,
    view: View,
    light: V3,
}

fn build_gbuffer(form: &Sdf3, cam: Camera) -> GBuffer {
    let view = View::new(form, cam);
    let vw = view.vx1 - view.vx0;
    let vh = view.vy1 - view.vy0;
    let res = cam.res.max(48);
    let (gw, gh) = if vw >= vh {
        (res, ((res as f32 * vh / vw).round() as usize).max(8))
    } else {
        (((res as f32 * vw / vh).round() as usize).max(8), res)
    };
    let n = gw * gh;
    let mut depth = vec![f32::MIN; n];
    let mut nrm = vec![v3(0.0, 0.0, 0.0); n];
    let mut hit = vec![false; n];
    let light = norm3(v3(cam.light.sin(), 0.52, 0.72));
    // March from far toward the camera: view z from +z_far down.
    let z_far = 4.0f32;

    // Each row of the G-buffer is independent: march rows in parallel and
    // write straight into disjoint row slices (deterministic, no merge step).
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1).min(8);
    let row = |j: usize, drow: &mut [f32], nrow: &mut [V3], hrow: &mut [bool]| {
        let vy = view.vy1 - (j as f32 + 0.5) / gh as f32 * vh;
        for i in 0..gw {
            let vx = view.vx0 + (i as f32 + 0.5) / gw as f32 * vw;
            let mut t = 0.0f32;
            let mut found = false;
            while t < 8.0 {
                let vz = z_far - t;
                let ph = view_to_head(v3(vx, vy, vz), cam.yaw, cam.pitch);
                let d = form.eval(ph);
                if d < 0.0009 {
                    found = true;
                    break;
                }
                t += d.max(0.0025);
            }
            if !found {
                continue;
            }
            let vz = z_far - t;
            let ph = view_to_head(v3(vx, vy, vz), cam.yaw, cam.pitch);
            let g = head_to_view(form.grad(ph), cam.yaw, cam.pitch);
            hrow[i] = true;
            drow[i] = vz;
            nrow[i] = g;
        }
    };
    if threads <= 1 || gh < 8 {
        for j in 0..gh {
            let k = j * gw;
            row(j, &mut depth[k..k + gw], &mut nrm[k..k + gw], &mut hit[k..k + gw]);
        }
    } else {
        let per = (gh + threads - 1) / threads;
        std::thread::scope(|scope| {
            for (ci, ((dchunk, nchunk), hchunk)) in depth
                .chunks_mut(per * gw)
                .zip(nrm.chunks_mut(per * gw))
                .zip(hit.chunks_mut(per * gw))
                .enumerate()
            {
                let j0 = ci * per;
                let rows = dchunk.len() / gw;
                scope.spawn(move || {
                    for r in 0..rows {
                        let k = r * gw;
                        row(j0 + r, &mut dchunk[k..k + gw], &mut nchunk[k..k + gw], &mut hchunk[k..k + gw]);
                    }
                });
            }
        });
    }

    GBuffer { w: gw, h: gh, depth, nrm, hit, view, light }
}

// ────────────────────────────────────────────────────────────────────────────
// Selection
// ────────────────────────────────────────────────────────────────────────────

fn neighbours(i: usize, j: usize, w: usize, h: usize) -> Vec<usize> {
    let mut out = Vec::with_capacity(8);
    for dj in -1i32..=1 {
        for di in -1i32..=1 {
            if di == 0 && dj == 0 {
                continue;
            }
            let x = i as i32 + di;
            let y = j as i32 + dj;
            if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
                continue;
            }
            out.push(y as usize * w + x as usize);
        }
    }
    out
}

struct Masks {
    /// True outer silhouette: hit pixels touching the background.
    sil: Vec<bool>,
    /// Interior occlusion edges: depth jumps inside the figure.
    occ: Vec<bool>,
    cre: Vec<bool>,
    term: Vec<bool>,
}

fn edge_masks(gb: &GBuffer) -> Masks {
    let n = gb.w * gb.h;
    let mut sil = vec![false; n];
    let mut occ = vec![false; n];
    let mut cre = vec![false; n];
    let mut term = vec![false; n];
    for j in 0..gb.h {
        for i in 0..gb.w {
            let k = j * gb.w + i;
            if !gb.hit[k] {
                continue;
            }
            let lit_a = dot3(gb.nrm[k], gb.light) > 0.0;
            for nb in neighbours(i, j, gb.w, gb.h) {
                if !gb.hit[nb] {
                    sil[k] = true;
                    continue;
                }
                if (gb.depth[k] - gb.depth[nb]).abs() > 0.06 {
                    occ[k] = true;
                    continue;
                }
                if dot3(gb.nrm[k], gb.nrm[nb]) < 0.90 {
                    cre[k] = true;
                }
                if lit_a != (dot3(gb.nrm[nb], gb.light) > 0.0) {
                    term[k] = true;
                }
            }
        }
    }
    Masks { sil, occ, cre, term }
}

/// Zhang–Suen thinning: reduce a binary mask to a 1-pixel skeleton.
fn thin(mask: &mut [bool], w: usize, h: usize) {
    if w < 3 || h < 3 {
        return;
    }
    let at = |m: &[bool], x: i32, y: i32| -> bool {
        x >= 0 && y >= 0 && x < w as i32 && y < h as i32 && m[y as usize * w + x as usize]
    };
    loop {
        let mut changed = false;
        for step in 0..2 {
            let mut del = Vec::new();
            for y in 1..h as i32 - 1 {
                for x in 1..w as i32 - 1 {
                    if !at(mask, x, y) {
                        continue;
                    }
                    let p2 = at(mask, x, y - 1);
                    let p3 = at(mask, x + 1, y - 1);
                    let p4 = at(mask, x + 1, y);
                    let p5 = at(mask, x + 1, y + 1);
                    let p6 = at(mask, x, y + 1);
                    let p7 = at(mask, x - 1, y + 1);
                    let p8 = at(mask, x - 1, y);
                    let p9 = at(mask, x - 1, y - 1);
                    let ring = [p2, p3, p4, p5, p6, p7, p8, p9, p2];
                    let b = ring[..8].iter().filter(|&&v| v).count();
                    if !(2..=6).contains(&b) {
                        continue;
                    }
                    let a = ring.windows(2).filter(|t| !t[0] && t[1]).count();
                    if a != 1 {
                        continue;
                    }
                    let cond = if step == 0 {
                        !(p2 && p4 && p6) && !(p4 && p6 && p8)
                    } else {
                        !(p2 && p4 && p8) && !(p2 && p6 && p8)
                    };
                    if cond {
                        del.push(y as usize * w + x as usize);
                    }
                }
            }
            if !del.is_empty() {
                changed = true;
                for k in del {
                    mask[k] = false;
                }
            }
        }
        if !changed {
            break;
        }
    }
}

/// True if the mask contains a filled 2×2 block, i.e. it has thickness that a
/// skeletonisation pass should reduce. A pure 1-pixel curve (a silhouette ring,
/// a crease band) has no such block and is already its own skeleton.
fn has_thick_block(mask: &[bool], w: usize, h: usize) -> bool {
    if w < 2 || h < 2 {
        return false;
    }
    for y in 0..h - 1 {
        for x in 0..w - 1 {
            let k = y * w + x;
            if mask[k] && mask[k + 1] && mask[k + w] && mask[k + w + 1] {
                return true;
            }
        }
    }
    false
}

/// Trace a binary edge mask into ordered 1-px polylines: thin thick bands to a
/// skeleton (leaving already-thin rings untouched so silhouettes are not
/// eroded), split into components, walk each component respecting pixel
/// adjacency (diagonals only when no orthogonal bridge exists) and close loops.
fn trace(mask: &[bool], w: usize, h: usize, min_points: usize) -> Vec<Vec<(f32, f32)>> {
    let mut m = mask.to_vec();
    if has_thick_block(&m, w, h) {
        thin(&mut m, w, h);
    }
    let mut seen = vec![false; m.len()];
    let mut out = Vec::new();
    let mut inb = |x: i32, y: i32| -> bool {
        x >= 0 && y >= 0 && x < w as i32 && y < h as i32
    };
    for start in 0..m.len() {
        if !m[start] || seen[start] {
            continue;
        }
        // Component.
        let mut comp = Vec::new();
        let mut stack = vec![start];
        seen[start] = true;
        while let Some(k) = stack.pop() {
            comp.push(k);
            for nb in neighbours(k % w, k / w, w, h) {
                if m[nb] && !seen[nb] {
                    seen[nb] = true;
                    stack.push(nb);
                }
            }
        }
        if comp.len() < min_points {
            continue;
        }
        let set: std::collections::HashSet<usize> = comp.iter().copied().collect();
        let adj = |k: usize| -> Vec<usize> {
            let (x, y) = ((k % w) as i32, (k / w) as i32);
            let mut r = Vec::new();
            for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                let (nx, ny) = (x + dx, y + dy);
                if inb(nx, ny) && set.contains(&(ny as usize * w + nx as usize)) {
                    r.push(ny as usize * w + nx as usize);
                }
            }
            for (dx, dy) in [(1i32, 1i32), (1, -1), (-1, 1), (-1, -1)] {
                let (nx, ny) = (x + dx, y + dy);
                if !inb(nx, ny) {
                    continue;
                }
                let n = ny as usize * w + nx as usize;
                if !set.contains(&n) {
                    continue;
                }
                // A diagonal is redundant if an orthogonal bridge exists.
                if set.contains(&(y as usize * w + nx as usize))
                    || set.contains(&(ny as usize * w + x as usize))
                {
                    continue;
                }
                r.push(n);
            }
            r
        };

        let mut vis = std::collections::HashSet::new();
        let mut starts: Vec<usize> = comp
            .iter()
            .copied()
            .filter(|&k| adj(k).len() == 1)
            .collect();
        starts.sort_by_key(|&k| -((k % w) as i32 + (k / w) as i32));
        let mut order: Vec<usize> = starts;
        order.extend(comp.iter().copied());

        for s in order {
            if vis.contains(&s) {
                continue;
            }
            let mut path = vec![s];
            vis.insert(s);
            let mut cur = s;
            loop {
                let cands: Vec<usize> = adj(cur)
                    .into_iter()
                    .filter(|n| !vis.contains(n))
                    .collect();
                let next = if cands.len() == 1 {
                    Some(cands[0])
                } else if cands.is_empty() {
                    None
                } else {
                    // Crossing: continue in the current direction.
                    let prev = path.len().checked_sub(2).map(|i| path[i]);
                    match prev {
                        Some(p) => {
                            let dir = (
                                (cur % w) as i32 - (p % w) as i32,
                                (cur / w) as i32 - (p / w) as i32,
                            );
                            cands
                                .iter()
                                .copied()
                                .max_by_key(|&n| {
                                    let d = (
                                        (n % w) as i32 - (cur % w) as i32,
                                        (n / w) as i32 - (cur / w) as i32,
                                    );
                                    dir.0 * d.0 + dir.1 * d.1
                                })
                        }
                        None => Some(cands[0]),
                    }
                };
                match next {
                    Some(nb) => {
                        vis.insert(nb);
                        path.push(nb);
                        cur = nb;
                    }
                    None => break,
                }
            }
            // Close loops.
            if path.len() >= 3 && adj(*path.last().unwrap()).contains(&s) {
                path.push(s);
            }
            if path.len() < min_points {
                continue;
            }
            let raw: Vec<(f32, f32)> = path
                .iter()
                .map(|&k| ((k % w) as f32 + 0.5, (k / w) as f32 + 0.5))
                .collect();
            // Simplify, then relax the pixel lattice into a flowing line so the
            // traced contour reads as one confident pull rather than stairs.
            let mut s = rdp(&raw, 1.05);
            let n = s.len();
            let closed = n > 3
                && (s[0].0 - s[n - 1].0).abs() < 1.01
                && (s[0].1 - s[n - 1].1).abs() < 1.01;
            smooth_curve(&mut s, closed, 4);
            out.push(s);
        }
    }
    out
}

/// Outer boundary of the visible region (hit mask) as a closed loop on the
/// pixel-corner lattice, y down. Walks the crack between hit and miss pixels
/// with the region on the right, starting from the top edge of the topmost
/// hit pixel, and turns right / left / straight on the local 2-pixel lookahead.
fn trace_outline(mask: &[bool], w: usize, h: usize) -> Vec<(f32, f32)> {
    let at = |x: i32, y: i32| -> bool {
        x >= 0 && y >= 0 && x < w as i32 && y < h as i32 && mask[y as usize * w + x as usize]
    };
    let mut start = None;
    'find: for y in 0..h as i32 {
        for x in 0..w as i32 {
            if at(x, y) {
                start = Some((x, y));
                break 'find;
            }
        }
    }
    let (sx, sy) = match start {
        Some(s) => s,
        None => return Vec::new(),
    };
    // Headings: E, S, W, N (clockwise on screen, y down).
    let dirs = [(1i32, 0i32), (0, 1), (-1, 0), (0, -1)];
    let (mut x, mut y, mut d) = (sx, sy, 0usize);
    let mut pts = vec![(sx as f32, sy as f32)];
    let mut guard = 0usize;
    loop {
        guard += 1;
        if guard > (w + h) * 8 + 64 {
            break;
        }
        x += dirs[d].0;
        y += dirs[d].1;
        // Pixels just ahead of this vertex: right (region side) and left.
        let (ar, al) = match d {
            0 => ((x, y), (x, y - 1)),
            1 => ((x - 1, y), (x, y)),
            2 => ((x - 1, y - 1), (x - 1, y)),
            _ => ((x, y - 1), (x - 1, y - 1)),
        };
        let nd = if !at(ar.0, ar.1) {
            (d + 1) % 4
        } else if at(al.0, al.1) {
            (d + 3) % 4
        } else {
            d
        };
        if x == sx && y == sy && nd == 0 {
            break;
        }
        pts.push((x as f32, y as f32));
        d = nd;
    }
    pts.push((sx as f32, sy as f32));
    pts
}

/// Relax a polyline without shrinking it: alternating Taubin passes (a
/// positive binomial step, then a negative one that cancels the shrinkage of
/// the first). Plain Laplacian smoothing pulls a closed loop inward, which
/// would leave the silhouette contour sitting inside its own fill boundary.
/// Endpoints of open curves stay pinned; closed loops wrap and stay closed.
fn smooth_curve(pts: &mut [(f32, f32)], closed: bool, iters: usize) {
    let n = pts.len();
    if n < 3 {
        return;
    }
    if closed && n - 1 < 3 {
        return;
    }
    let mut tmp = pts.to_vec();
    let pass = |src: &[(f32, f32)], dst: &mut [(f32, f32)], lambda: f32| {
        if closed {
            let m = n - 1;
            for i in 0..m {
                let a = src[(i + m - 1) % m];
                let b = src[i];
                let c = src[(i + 1) % m];
                dst[i] = (
                    b.0 + lambda * (0.5 * (a.0 + c.0) - b.0),
                    b.1 + lambda * (0.5 * (a.1 + c.1) - b.1),
                );
            }
            dst[n - 1] = dst[0];
        } else {
            dst[0] = src[0];
            dst[n - 1] = src[n - 1];
            for i in 1..n - 1 {
                let a = src[i - 1];
                let b = src[i];
                let c = src[i + 1];
                dst[i] = (
                    b.0 + lambda * (0.5 * (a.0 + c.0) - b.0),
                    b.1 + lambda * (0.5 * (a.1 + c.1) - b.1),
                );
            }
        }
    };
    // Taubin: lambda in (0, 1), mu = -lambda / (1 - k_pb * lambda) with the
    // pass-band k_pb ~ 0.1; the pair removes high-frequency stair steps while
    // leaving the curve's extent intact.
    for _ in 0..iters {
        tmp.copy_from_slice(pts);
        pass(&tmp, pts, 0.50);
        tmp.copy_from_slice(pts);
        pass(&tmp, pts, -0.53);
    }
}

fn rdp(pts: &[(f32, f32)], eps: f32) -> Vec<(f32, f32)> {
    if pts.len() < 3 {
        return pts.to_vec();
    }
    let a = pts[0];
    let b = pts[pts.len() - 1];
    let mut max_d = 0.0f32;
    let mut idx = 0usize;
    let abx = b.0 - a.0;
    let aby = b.1 - a.1;
    let abl = (abx * abx + aby * aby).sqrt();
    for (k, p) in pts.iter().enumerate().take(pts.len() - 1).skip(1) {
        let d = if abl < 1e-3 {
            ((p.0 - a.0).powi(2) + (p.1 - a.1).powi(2)).sqrt()
        } else {
            ((p.0 - a.0) * aby - (p.1 - a.1) * abx).abs() / abl
        };
        if d > max_d {
            max_d = d;
            idx = k;
        }
    }
    if max_d <= eps {
        return vec![a, b];
    }
    let mut left = rdp(&pts[..=idx], eps);
    let mut right = rdp(&pts[idx..], eps);
    left.pop();
    left.append(&mut right);
    left
}

fn polyline_len(pts: &[V2]) -> f32 {
    pts.windows(2).map(|w| w[0].sub(w[1]).len()).sum()
}

/// Split a polyline into overlapping hand-sized pulls by arc length. Each pull
/// keeps its global arc range so the pressure envelope of the whole curve is
/// preserved across pulls and the line reads as one continuous mark.
fn arc_chunks(pts: &[V2], max_len: f32, overlap: f32) -> Vec<(Vec<V2>, f32, f32)> {
    let mut cum = vec![0.0f32];
    for w in pts.windows(2) {
        cum.push(*cum.last().unwrap() + w[0].sub(w[1]).len());
    }
    let total = *cum.last().unwrap();
    if total < 1e-3 || pts.len() < 2 {
        return Vec::new();
    }
    if total <= max_len * 1.12 {
        return vec![(pts.to_vec(), 0.0, 1.0)];
    }
    let at = |s: f32| -> V2 {
        let mut i = 1usize;
        while i < cum.len() - 1 && cum[i] < s {
            i += 1;
        }
        let a = cum[i - 1];
        let b = cum[i];
        let u = if b - a > 1e-6 { ((s - a) / (b - a)).clamp(0.0, 1.0) } else { 0.0 };
        let (p, q) = (pts[i - 1], pts[i]);
        V2::new(p.x + (q.x - p.x) * u, p.y + (q.y - p.y) * u)
    };
    let mut out = Vec::new();
    let mut s0 = 0.0f32;
    loop {
        let s1 = (s0 + max_len).min(total);
        let mut chunk = vec![at(s0)];
        for i in 0..pts.len() {
            if cum[i] > s0 + 1e-4 && cum[i] < s1 - 1e-4 {
                chunk.push(pts[i]);
            }
        }
        chunk.push(at(s1));
        if chunk.len() >= 2 {
            out.push((chunk, s0 / total, s1 / total));
        }
        if s1 >= total - 1e-4 {
            break;
        }
        s0 = (s1 - overlap).max(s0 + max_len * 0.25);
    }
    out
}

/// Restrict a pressure envelope to a sub-range [t0, t1] and renormalise it.
fn slice_pressure(knots: &[(f32, f32)], t0: f32, t1: f32) -> Vec<(f32, f32)> {
    let span = (t1 - t0).max(1e-6);
    let mut out = vec![(0.0, pen::eval_pressure(knots, t0))];
    for &(kt, kq) in knots {
        if kt > t0 + 1e-4 && kt < t1 - 1e-4 {
            out.push(((kt - t0) / span, kq));
        }
    }
    out.push((1.0, pen::eval_pressure(knots, t1)));
    out
}

// ────────────────────────────────────────────────────────────────────────────
// Hand: styling and mark emission
// ────────────────────────────────────────────────────────────────────────────

/// How the hand draws what was selected. All widths are fractions of the
/// camera scale unless noted.
#[derive(Clone, Debug)]
pub struct Hand {
    pub ink: Color,
    pub ink_soft: Color,
    pub mount: Pen,
    pub form: Pen,
    pub fine: Pen,
    pub pull_len: f32,
    pub crease_len: f32,
    pub term_len: f32,
    pub do_silhouette: bool,
    pub do_crease: bool,
    pub do_terminator: bool,
}

impl Default for Hand {
    fn default() -> Self {
        Self {
            ink: [0.078, 0.078, 0.098, 1.0],
            ink_soft: [0.078, 0.078, 0.098, 0.66],
            mount: Pen {
                width: 1.0,
                min_ratio: 0.05,
                aspect: 0.58,
                angle: 38f32.to_radians(),
                drift: 12f32.to_radians(),
                flow: 0.97,
                soft: 0.9,
                wobble: 0.10,
                dry: 0.03,
            },
            form: Pen {
                width: 1.0,
                min_ratio: 0.04,
                aspect: 0.46,
                angle: 38f32.to_radians(),
                drift: 10f32.to_radians(),
                flow: 0.95,
                soft: 0.78,
                wobble: 0.08,
                dry: 0.02,
            },
            fine: Pen {
                width: 1.0,
                min_ratio: 0.04,
                aspect: 0.44,
                angle: 34f32.to_radians(),
                drift: 9f32.to_radians(),
                flow: 0.94,
                soft: 0.7,
                wobble: 0.07,
                dry: 0.02,
            },
            pull_len: 0.30,
            crease_len: 0.17,
            term_len: 0.11,
            do_silhouette: true,
            do_crease: true,
            do_terminator: true,
        }
    }
}

fn scaled(p: &Pen, w: f32) -> Pen {
    let mut p = p.clone();
    p.width = w;
    p
}

struct Emit<'a> {
    marks: Vec<Mark>,
    tau: f32,
    seed: u32,
    hand: &'a Hand,
}

impl<'a> Emit<'a> {
    fn curves(
        &mut self,
        curves: &[Vec<(f32, f32)>],
        gb: &GBuffer,
        pen: Pen,
        color: Color,
        role: Role,
        pressure: &[(f32, f32)],
        max_len: f32,
        min_len: f32,
    ) {
        let (gw, gh) = (gb.w as f32, gb.h as f32);
        let (vw, vh) = (gb.view.vx1 - gb.view.vx0, gb.view.vy1 - gb.view.vy0);
        for curve in curves {
            let pts: Vec<V2> = curve
                .iter()
                .map(|&(i, j)| {
                    let vx = gb.view.vx0 + i / gw * vw;
                    let vy = gb.view.vy1 - j / gh * vh;
                    gb.view.page(vx, vy)
                })
                .collect();
            if polyline_len(&pts) < min_len {
                continue;
            }
            for (part, t0, t1) in arc_chunks(&pts, max_len, max_len * 0.22) {
                if part.len() < 2 {
                    continue;
                }
                self.seed = self.seed.wrapping_mul(0x9e37_79b9).wrapping_add(1);
                self.tau += 0.0016;
                self.marks.push(Mark::gesture(
                    Path::open_spline(&part),
                    pen.clone(),
                    slice_pressure(pressure, t0, t1),
                    color,
                    role,
                    self.tau,
                    self.seed,
                ));
            }
        }
    }
}

// ────────────────────────────────────────────────────────────────────────────
// Light-driven selection: contour weighting + hatch shading
// ────────────────────────────────────────────────────────────────────────────

/// Signed lighting (N·L) per G-buffer pixel; -2 marks a miss.
fn lit_field(gb: &GBuffer) -> Vec<f32> {
    let n = gb.w * gb.h;
    let mut lit = vec![-2.0f32; n];
    for k in 0..n {
        if gb.hit[k] {
            lit[k] = dot3(gb.nrm[k], gb.light);
        }
    }
    lit
}

fn hash01(mut x: u32) -> f32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    (x & 0x00ff_ffff) as f32 / 16_777_215.0
}

/// Low-pass the lighting signal so hatch direction follows form, not pixel noise.
fn smooth_lit(lit: &[f32], w: usize, h: usize) -> Vec<f32> {
    let mut out = lit.to_vec();
    for j in 0..h {
        for i in 0..w {
            let k = j * w + i;
            if lit[k] <= -1.5 {
                continue;
            }
            let mut sum = 0.0f32;
            let mut n = 0.0f32;
            for dj in -2i32..=2 {
                for di in -2i32..=2 {
                    let x = i as i32 + di;
                    let y = j as i32 + dj;
                    if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
                        continue;
                    }
                    let v = lit[y as usize * w + x as usize];
                    if v > -1.5 {
                        sum += v;
                        n += 1.0;
                    }
                }
            }
            if n > 0.0 {
                out[k] = sum / n;
            }
        }
    }
    out
}

fn curve_lit(lit: &[f32], w: usize, h: usize, x: f32, y: f32) -> f32 {
    let ix = (x.floor() as i32).clamp(0, w as i32 - 1) as usize;
    let iy = (y.floor() as i32).clamp(0, h as i32 - 1) as usize;
    lit[iy * w + ix]
}

/// Split traced curves into shadow-side runs (heavier contour) and lit-side runs.
fn split_by_light(
    curves: &[Vec<(f32, f32)>],
    lit: &[f32],
    gb: &GBuffer,
    min_px: f32,
) -> (Vec<Vec<(f32, f32)>>, Vec<Vec<(f32, f32)>>) {
    let mut heavy = Vec::new();
    let mut light = Vec::new();
    for c in curves {
        let mut runs: Vec<(bool, Vec<(f32, f32)>)> = Vec::new();
        for &(x, y) in c {
            let h = curve_lit(lit, gb.w, gb.h, x, y) < 0.18;
            let same = runs.last().map(|(f, _)| *f == h).unwrap_or(false);
            if same {
                runs.last_mut().unwrap().1.push((x, y));
            } else {
                if let Some((_, pts)) = runs.last_mut() {
                    pts.push((x, y));
                }
                runs.push((h, vec![(x, y)]));
            }
        }
        // Merge short runs into their predecessor: a contour that crosses the
        // terminator several times should still read as a few long pulls, not
        // a string of tiny tapered ticks.
        let mut merged: Vec<(bool, Vec<(f32, f32)>)> = Vec::new();
        for (flag, pts) in runs {
            if pts.len() < 2 {
                continue;
            }
            let len: f32 = pts
                .windows(2)
                .map(|s| ((s[1].0 - s[0].0).powi(2) + (s[1].1 - s[0].1).powi(2)).sqrt())
                .sum();
            if len < min_px * 3.0 {
                if let Some((_, last)) = merged.last_mut() {
                    let dup = last
                        .last()
                        .map(|a| (a.0 - pts[0].0).abs() < 1e-3 && (a.1 - pts[0].1).abs() < 1e-3)
                        .unwrap_or(false);
                    last.extend(pts.into_iter().skip(if dup { 1 } else { 0 }));
                    continue;
                }
            }
            merged.push((flag, pts));
        }
        for (flag, pts) in merged {
            let len: f32 = pts
                .windows(2)
                .map(|s| ((s[1].0 - s[0].0).powi(2) + (s[1].1 - s[0].1).powi(2)).sqrt())
                .sum();
            if len < min_px {
                if !flag {
                    light.push(pts);
                }
                continue;
            }
            if flag {
                heavy.push(pts);
            } else {
                light.push(pts);
            }
        }
    }
    (heavy, light)
}

/// Direction field tangent to iso-shade lines (form-following hatch).
fn hatch_dir(lit: &[f32], w: usize, h: usize, i: usize, j: usize, rot: f32) -> (f32, f32) {
    let at = |x: i32, y: i32| -> Option<f32> {
        if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
            return None;
        }
        let v = lit[y as usize * w + x as usize];
        if v > -1.5 {
            Some(v)
        } else {
            None
        }
    };
    let (ii, jj) = (i as i32, j as i32);
    let gx = match (at(ii + 1, jj), at(ii - 1, jj)) {
        (Some(a), Some(b)) => a - b,
        _ => 0.0,
    };
    let gy = match (at(ii, jj + 1), at(ii, jj - 1)) {
        (Some(a), Some(b)) => a - b,
        _ => 0.0,
    };
    let mut dx = -gy;
    let mut dy = gx;
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1e-4 {
        dx = 0.86;
        dy = 0.51;
    } else {
        dx /= len;
        dy /= len;
    }
    if rot != 0.0 {
        let (s, c) = rot.sin_cos();
        (dx * c - dy * s, dx * s + dy * c)
    } else {
        (dx, dy)
    }
}

fn walk_arm(
    gb: &GBuffer,
    lit: &[f32],
    cx: f32,
    cy: f32,
    sgn: f32,
    cut: f32,
    rot: f32,
    max_px: f32,
    step: f32,
) -> Vec<(f32, f32)> {
    let (w, h) = (gb.w, gb.h);
    let mut out = Vec::new();
    let (mut px, mut py) = (cx, cy);
    let mut travelled = 0.0f32;
    let mut prev: Option<(f32, f32)> = None;
    while travelled < max_px * 0.5 {
        let ix = px.floor() as i32;
        let iy = py.floor() as i32;
        if ix < 1 || iy < 1 || ix >= w as i32 - 1 || iy >= h as i32 - 1 {
            break;
        }
        let k = iy as usize * w + ix as usize;
        if !gb.hit[k] || lit[k] >= cut + 0.06 {
            break;
        }
        let (ux, uy) = hatch_dir(lit, w, h, ix as usize, iy as usize, rot);
        let raw = (ux * sgn, uy * sgn);
        let (dx, dy) = match prev {
            Some((pdx, pdy)) => {
                let mx = pdx * 0.6 + raw.0 * 0.4;
                let my = pdy * 0.6 + raw.1 * 0.4;
                let l = (mx * mx + my * my).sqrt().max(1e-4);
                (mx / l, my / l)
            }
            None => raw,
        };
        prev = Some((dx, dy));
        px += dx * step;
        py += dy * step;
        travelled += step;
        out.push((px + 0.5, py + 0.5));
    }
    out
}

/// Generate form-following hatch strokes over the shadow side.
#[allow(clippy::too_many_arguments)]
fn hatch_layer(
    gb: &GBuffer,
    lit: &[f32],
    cut: f32,
    spacing: f32,
    min_px: f32,
    max_px: f32,
    rot: f32,
    seed: u32,
) -> Vec<Vec<(f32, f32)>> {
    let (w, h) = (gb.w, gb.h);
    let mut out = Vec::new();
    let step = 1.6f32;
    let nx = (w as f32 / spacing).ceil() as i32;
    let ny = (h as f32 / spacing).ceil() as i32;
    for gy in 0..ny {
        for gx in 0..nx {
            let hsh = seed
                .wrapping_mul(0x9e37_79b9)
                ^ (gx as u32).wrapping_mul(0x85eb_ca6b)
                ^ (gy as u32).wrapping_mul(0xc2b2_ae35);
            let jx = (hash01(hsh) - 0.5) * spacing * 0.9;
            let jy = (hash01(hsh.rotate_left(13)) - 0.5) * spacing * 0.9;
            let cx = gx as f32 * spacing + spacing * 0.5 + jx;
            let cy = gy as f32 * spacing + spacing * 0.5 + jy;
            let ix = cx.floor() as i32;
            let iy = cy.floor() as i32;
            if ix < 0 || iy < 0 || ix >= w as i32 || iy >= h as i32 {
                continue;
            }
            let k0 = iy as usize * w + ix as usize;
            if !gb.hit[k0] {
                continue;
            }
            let v = lit[k0];
            if v >= cut {
                continue;
            }
            // Denser where the form turns away from the light.
            let depth = ((cut - v) / (cut + 1.0)).clamp(0.0, 1.0);
            if hash01(hsh.rotate_left(7)) > 0.32 + 0.68 * depth {
                continue;
            }
            let mut stroke = walk_arm(gb, lit, cx, cy, -1.0, cut, rot, max_px, step);
            stroke.reverse();
            stroke.push((cx + 0.5, cy + 0.5));
            stroke.extend(walk_arm(gb, lit, cx, cy, 1.0, cut, rot, max_px, step));
            if stroke.len() < 4 {
                continue;
            }
            let len: f32 = stroke
                .windows(2)
                .map(|s| ((s[1].0 - s[0].0).powi(2) + (s[1].1 - s[0].1).powi(2)).sqrt())
                .sum();
            if len >= min_px {
                out.push(stroke);
            }
        }
    }
    out
}

/// Derive marks from a form through a camera, drawn by a hand.
pub fn derive(form: &Sdf3, cam: Camera, hand: &Hand) -> Vec<Mark> {
    derive_with_fill(form, cam, hand, None)
}

/// Derive marks, optionally laying a solid fill under the drawing that exactly
/// follows the visible silhouette (paper behind the head, colour behind a
/// figure, shadow shapes for graphics). The fill traces the outer boundary of
/// the hit mask itself, so it runs to the outer edge of the contour stroke and
/// the stroke hides the fill edge.
pub fn derive_with_fill(
    form: &Sdf3,
    cam: Camera,
    hand: &Hand,
    fill: Option<Color>,
) -> Vec<Mark> {
    let gb = build_gbuffer(form, cam);
    let m = edge_masks(&gb);
    let lit = lit_field(&gb);
    let s = cam.scale;
    let mut e = Emit { marks: Vec::new(), tau: 0.02, seed: 0x5eed_1234, hand };
    if let Some(color) = fill {
        let raw = trace_outline(&gb.hit, gb.w, gb.h);
        if raw.len() >= 8 {
            // Simplify on the G-buffer lattice, then map to the page.
            let simp = rdp(&raw, 0.75);
            let (gw, gh) = (gb.w as f32, gb.h as f32);
            let (vw, vh) = (gb.view.vx1 - gb.view.vx0, gb.view.vy1 - gb.view.vy0);
            let mut pts: Vec<V2> = simp
                .iter()
                .map(|&(i, j)| {
                    let vx = gb.view.vx0 + i / gw * vw;
                    let vy = gb.view.vy1 - j / gh * vh;
                    gb.view.page(vx, vy)
                })
                .collect();
            if pts.len() > 2 && pts[0].sub(*pts.last().unwrap()).len() < 0.5 {
                pts.pop();
            }
            // Keep the spline calm: at most ~80 knots around the silhouette.
            let step = (pts.len() / 80).max(1);
            let knots: Vec<V2> = pts.iter().step_by(step).copied().collect();
            if knots.len() >= 3 {
                let mut mark = Mark::fill(Path::closed_spline(&knots), color);
                mark.tau = 0.012;
                e.marks.push(mark);
            }
        }
    }
    if hand.do_silhouette {
        let curves = trace(&m.sil, gb.w, gb.h, 10);
        let (heavy, light) = split_by_light(&curves, &lit, &gb, 8.0);
        // Shadow-side contour: a touch heavier, bolder ink.
        e.curves(
            &heavy,
            &gb,
            scaled(&hand.mount, s * 0.0168),
            hand.ink,
            Role::Contour,
            &pen::pull(),
            s * hand.pull_len,
            s * 0.04,
        );
        // Lit-side contour: lighter, thinner line.
        e.curves(
            &light,
            &gb,
            scaled(&hand.mount, s * 0.0138),
            hand.ink,
            Role::Contour,
            &pen::pull(),
            s * hand.pull_len,
            s * 0.05,
        );
        // Interior occlusion edges (one surface passing in front of another) are
        // only traced when the caller asks for form creases; otherwise the
        // silhouette stays clean and interior structure is authored explicitly.
        if hand.do_crease {
            let occ = trace(&m.occ, gb.w, gb.h, 10);
            let (oh, ol) = split_by_light(&occ, &lit, &gb, 8.0);
            e.curves(
                &oh,
                &gb,
                scaled(&hand.mount, s * 0.0168),
                hand.ink,
                Role::Contour,
                &pen::pull(),
                s * hand.pull_len,
                s * 0.04,
            );
            e.curves(
                &ol,
                &gb,
                scaled(&hand.mount, s * 0.0138),
                hand.ink,
                Role::Contour,
                &pen::pull(),
                s * hand.pull_len,
                s * 0.05,
            );
        }
    }
    if hand.do_crease {
        let curves = trace(&m.cre, gb.w, gb.h, 14);
        e.curves(
            &curves,
            &gb,
            scaled(&hand.form, s * 0.0072),
            [hand.ink_soft[0], hand.ink_soft[1], hand.ink_soft[2], 0.60],
            Role::Interior,
            &pen::whisper(),
            s * hand.crease_len,
            s * 0.02,
        );
    }
    if hand.do_terminator {
        // Hatch shading: long form-following strokes in the shadow, cross-hatch
        // only in the core. Fewer, calmer strokes read as drawing, not noise.
        let lit_s = smooth_lit(&lit, gb.w, gb.h);
        let sp1 = (gb.w as f32 / 30.0).clamp(5.0, 9.0);
        let tier1 = hatch_layer(
            &gb,
            &lit_s,
            0.02,
            sp1,
            8.0,
            (gb.w as f32 * 0.20).clamp(30.0, 70.0),
            0.0,
            0x1234_5678,
        );
        e.curves(
            &tier1,
            &gb,
            scaled(&hand.fine, s * 0.0036),
            [hand.ink_soft[0], hand.ink_soft[1], hand.ink_soft[2], 0.42],
            Role::Hatch,
            &pen::whisper(),
            s * 0.24,
            0.0,
        );
        let sp2 = (gb.w as f32 / 22.0).clamp(6.5, 11.0);
        let tier2 = hatch_layer(
            &gb,
            &lit_s,
            -0.40,
            sp2,
            6.0,
            (gb.w as f32 * 0.14).clamp(22.0, 48.0),
            std::f32::consts::FRAC_PI_2,
            0x9abc_def0,
        );
        e.curves(
            &tier2,
            &gb,
            scaled(&hand.fine, s * 0.0032),
            [hand.ink_soft[0], hand.ink_soft[1], hand.ink_soft[2], 0.38],
            Role::Hatch,
            &pen::whisper(),
            s * 0.30,
            0.0,
        );
    }
    e.marks
}

/// Where a model-space point lands on the page for a given form + camera.
/// Ink uses this to anchor surface features (a scar, an eye, a panel seam) to
/// the form rather than to the screen.
pub fn project_point(form: &Sdf3, cam: Camera, p: V3) -> V2 {
    let v = View::new(form, cam);
    let q = head_to_view(p, cam.yaw, cam.pitch);
    v.page(q[0], q[1])
}

/// Default warm paper.
pub fn paper() -> Backdrop {
    Backdrop {
        vstops: vec![
            (0.0, [0.973, 0.957, 0.925]),
            (0.55, [0.957, 0.937, 0.898]),
            (1.0, [0.933, 0.910, 0.863]),
        ],
        halos: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::construct::Segment;

    fn sphere() -> Sdf3 {
        Sdf3::Sphere { c: [0.0, 0.0, 0.0], r: 0.5 }
    }

    fn cam() -> Camera {
        Camera {
            yaw: 0.30,
            pitch: -0.10,
            scale: 300.0,
            cx: 400.0,
            cy: 500.0,
            light: -0.75,
            res: 160,
        }
    }

    fn points(path: &Path) -> Vec<V2> {
        let mut out = Vec::new();
        for s in &path.segments {
            match s {
                Segment::Line { from, to } => out.extend_from_slice(&[*from, *to]),
                Segment::Cubic { p0, p1, p2, p3 } => out.extend_from_slice(&[*p0, *p1, *p2, *p3]),
            }
        }
        out
    }

    fn bounds(path: &Path) -> (f32, f32, f32, f32) {
        let mut b = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for p in points(path) {
            b.0 = b.0.min(p.x);
            b.1 = b.1.min(p.y);
            b.2 = b.2.max(p.x);
            b.3 = b.3.max(p.y);
        }
        b
    }

    fn all_finite(marks: &[Mark]) -> bool {
        marks.iter().all(|m| {
            m.color.iter().all(|c| c.is_finite())
                && m.path.segments.iter().all(|s| match s {
                    Segment::Line { from, to } => {
                        from.x.is_finite() && from.y.is_finite() && to.x.is_finite() && to.y.is_finite()
                    }
                    Segment::Cubic { p0, p1, p2, p3 } => [p0, p1, p2, p3]
                        .iter()
                        .all(|p| p.x.is_finite() && p.y.is_finite()),
                })
        })
    }

    #[test]
    fn derive_is_deterministic() {
        let a = derive(&sphere(), cam(), &Hand::default());
        let b = derive(&sphere(), cam(), &Hand::default());
        assert!(!a.is_empty());
        assert_eq!(a.len(), b.len());
        for (x, y) in a.iter().zip(b.iter()) {
            assert_eq!(x.role, y.role);
            assert_eq!(
                serde_json::to_string(x).unwrap(),
                serde_json::to_string(y).unwrap(),
                "marks must be byte-identical across runs"
            );
        }
    }

    #[test]
    fn derive_marks_are_finite_and_near_the_page() {
        let marks = derive(&sphere(), cam(), &Hand::default());
        assert!(all_finite(&marks));
        assert!(
            marks.iter().any(|m| m.role == Role::Contour),
            "a sphere has a silhouette contour"
        );
        for m in &marks {
            for p in points(&m.path) {
                assert!(
                    p.x > -200.0 && p.x < 1000.0 && p.y > -200.0 && p.y < 1200.0,
                    "mark escaped the page: {p:?} (role {:?})",
                    m.role
                );
            }
        }
    }

    #[test]
    fn derive_with_fill_lays_one_silhouette_fill_under_the_contour() {
        let plain = derive(&sphere(), cam(), &Hand::default());
        let filled = derive_with_fill(
            &sphere(),
            cam(),
            &Hand::default(),
            Some([0.97, 0.95, 0.92, 1.0]),
        );
        assert_eq!(filled.len(), plain.len() + 1);
        let fill = &filled[0];
        assert!(fill.fill);
        assert_eq!(fill.role, Role::Flat);
        assert!(fill.path.segments.len() >= 8, "fill keeps a smooth closed spline");

        // The fill boundary tracks the silhouette contour within a few pixels,
        // so the contour stroke hides the fill edge.
        let fb = bounds(&fill.path);
        let mut cb = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for m in filled.iter().filter(|m| m.role == Role::Contour) {
            let b = bounds(&m.path);
            cb.0 = cb.0.min(b.0);
            cb.1 = cb.1.min(b.1);
            cb.2 = cb.2.max(b.2);
            cb.3 = cb.3.max(b.3);
        }
        for (f, c, what) in [
            (fb.0, cb.0, "left"),
            (fb.1, cb.1, "top"),
            (fb.2, cb.2, "right"),
            (fb.3, cb.3, "bottom"),
        ] {
            assert!(
                (f - c).abs() < 12.0,
                "fill {what} edge ({f:.1}) should track the silhouette ({c:.1})"
            );
        }
    }

    #[test]
    fn crease_flag_gates_interior_contours() {
        // Two overlapping spheres: the front one occludes the back one, so the
        // G-buffer has interior depth jumps. The outer silhouette must not
        // change with the flag; only the interior structure appears.
        let form = Sdf3::Union(vec![
            Sdf3::Sphere { c: [-0.12, 0.0, 0.0], r: 0.42 },
            Sdf3::Sphere { c: [0.26, 0.0, -0.10], r: 0.36 },
        ]);
        let mut hand = Hand::default();
        hand.do_terminator = false;
        hand.do_crease = true;
        let with_crease = derive(&form, cam(), &hand);
        hand.do_crease = false;
        let without = derive(&form, cam(), &hand);
        assert!(
            with_crease.len() > without.len(),
            "interior occlusion / crease contours are gated by do_crease"
        );
        // The silhouette is emitted first and is byte-identical either way;
        // turning creases off only removes the interior structure after it.
        for (a, b) in with_crease.iter().zip(without.iter()) {
            assert_eq!(
                serde_json::to_string(a).unwrap(),
                serde_json::to_string(b).unwrap(),
                "outer silhouette pulls are unchanged by do_crease"
            );
        }
    }

    #[test]
    fn projecting_the_form_centre_is_stable() {
        let form = sphere();
        let c = cam();
        let p = project_point(&form, c, [0.0, 0.0, 0.0]);
        assert!(p.x.is_finite() && p.y.is_finite());
        // A yaw rotation moves the projected centre, a scale change does not
        // move it sideways much (orthographic around the view centre).
        let q = project_point(&form, Camera { yaw: 0.0, ..c }, [0.0, 0.0, 0.0]);
        assert!((p.x - q.x).abs() < 60.0);
    }
}
