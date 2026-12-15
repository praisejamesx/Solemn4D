//! The construct language: a small, interpreted drawing language.
//!
//! Programs are S-expressions evaluated into `Mark`s. `t` is a first-class
//! variable, so animation is just re-evaluation at successive `t` — no
//! recompilation, no Rust structs per drawing. The engine (rasterizer,
//! geometry, brushes) is the machine; this is the interface.

use crate::construct::shade::{hatch, radial_web};
use crate::construct::{raster, Brush, Color, Mark, Path, Role, V2};
use image::RgbaImage;
use std::collections::HashMap;
use std::rc::Rc;

// ── AST ─────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug)]
pub enum Expr {
    Num(f32),
    Col(Color),
    Str(String),
    Sym(String),
    List(Vec<Expr>),
}

#[derive(Clone)]
pub enum Value {
    Num(f32),
    Vec(V2),
    Col(Color),
    List(Vec<Value>),
    Str(String),
    Fn(Rc<FnVal>),
    Nil,
}

#[derive(Clone)]
pub struct FnVal {
    params: Vec<String>,
    body: Expr,
    env: Env,
}

type Env = HashMap<String, Value>;

// ── Graphics state ───────────────────────────────────────────────────────────

struct Ctx {
    marks: Vec<Mark>,
    ctm: [f32; 6],
    stack: Vec<[f32; 6]>,
    t: f32,
}

fn mat_mul(m: [f32; 6], n: [f32; 6]) -> [f32; 6] {
    [
        m[0] * n[0] + m[2] * n[1],
        m[1] * n[0] + m[3] * n[1],
        m[0] * n[2] + m[2] * n[3],
        m[1] * n[2] + m[3] * n[3],
        m[0] * n[4] + m[2] * n[5] + m[4],
        m[1] * n[4] + m[3] * n[5] + m[5],
    ]
}

impl Ctx {
    fn new(t: f32) -> Self {
        Self { marks: Vec::new(), ctm: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0], stack: Vec::new(), t }
    }
    fn xf(&self, p: V2) -> V2 {
        let m = self.ctm;
        V2::new(m[0] * p.x + m[2] * p.y + m[4], m[1] * p.x + m[3] * p.y + m[5])
    }
    fn scale(&self) -> f32 {
        let sx = (self.ctm[0] * self.ctm[0] + self.ctm[1] * self.ctm[1]).sqrt();
        let sy = (self.ctm[2] * self.ctm[2] + self.ctm[3] * self.ctm[3]).sqrt();
        (sx + sy) * 0.5
    }
    fn fill(&mut self, pts: &[V2], color: Color) {
        if pts.len() < 3 {
            return;
        }
        let tp: Vec<V2> = pts.iter().map(|p| self.xf(*p)).collect();
        self.marks.push(Mark::fill(Path::polygon(&tp), color));
    }
    fn stroke(&mut self, pts: &[V2], width: f32, color: Color, brush: Option<Brush>) {
        if pts.len() < 2 {
            return;
        }
        let tp: Vec<V2> = pts.iter().map(|p| self.xf(*p)).collect();
        let path = Path::open_spline(&tp);
        let w = width * self.scale();
        let m = if let Some(b) = brush {
            Mark::brush(path, Brush::round(w).with_taper(b.taper_in, b.taper_out), color)
        } else {
            Mark::contour(path, w, color)
        };
        self.marks.push(m);
    }
}

// ── Parser ───────────────────────────────────────────────────────────────────

pub fn parse_all(src: &str) -> Result<Vec<Expr>, String> {
    // Strip line comments (naive: everything after ';').
    let cleaned: Vec<String> = src
        .lines()
        .map(|l| match l.find(';') {
            Some(i) => l[..i].to_string(),
            None => l.to_string(),
        })
        .collect();
    let cleaned = cleaned.join("\n");

    let toks = tokenize(&cleaned);
    let mut i = 0;
    let mut out = Vec::new();
    while i < toks.len() {
        out.push(parse_expr(&toks, &mut i)?);
    }
    Ok(out)
}

fn tokenize(src: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut in_str = false;
    for ch in src.chars() {
        if in_str {
            if ch == '"' {
                in_str = false;
                out.push(format!("\x01{}", cur));
                cur.clear();
            } else {
                cur.push(ch);
            }
            continue;
        }
        match ch {
            '"' => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
                in_str = true;
            }
            '(' => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
                out.push("(".into());
            }
            ')' => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
                out.push(")".into());
            }
            c if c.is_whitespace() => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            _ => cur.push(ch),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn parse_expr(toks: &[String], i: &mut usize) -> Result<Expr, String> {
    if *i >= toks.len() {
        return Err("unexpected end of input".into());
    }
    let t = toks[*i].clone();
    *i += 1;
    if t == "(" {
        let mut list = Vec::new();
        while *i < toks.len() && toks[*i] != ")" {
            list.push(parse_expr(toks, i)?);
        }
        if *i >= toks.len() {
            return Err("missing )".into());
        }
        *i += 1;
        Ok(Expr::List(list))
    } else if t == ")" {
        Err("unexpected )".into())
    } else if let Some(stripped) = t.strip_prefix('\x01') {
        Ok(Expr::Str(stripped.to_string()))
    } else if let Some(hex) = t.strip_prefix('#') {
        Ok(Expr::Col(parse_color(hex)?))
    } else if let Ok(n) = t.parse::<f32>() {
        Ok(Expr::Num(n))
    } else {
        Ok(Expr::Sym(t))
    }
}

fn parse_color(h: &str) -> Result<Color, String> {
    let byte = |i: usize| -> Result<f32, String> {
        u8::from_str_radix(&h[i..i + 2], 16)
            .map(|v| v as f32 / 255.0)
            .map_err(|_| format!("bad hex color #{}", h))
    };
    if h.len() >= 6 {
        Ok([byte(0)?, byte(2)?, byte(4)?, if h.len() >= 8 { byte(6)? } else { 1.0 }])
    } else {
        Err(format!("bad color #{}", h))
    }
}

// ── Evaluation ───────────────────────────────────────────────────────────────

pub fn run(src: &str, w: u32, h: u32, t: f32) -> Result<RgbaImage, String> {
    let forms = parse_all(src)?;
    let mut env: Env = HashMap::new();
    env.insert("t".into(), Value::Num(t));
    let mut g = Ctx::new(t);
    for f in &forms {
        eval(f, &mut env, &mut g)?;
    }
    let mut img = RgbaImage::from_pixel(w, h, image::Rgba([0, 0, 0, 0]));
    for m in &g.marks {
        raster::rasterize_mark_into(m, &mut img);
    }
    Ok(img)
}

fn eval(e: &Expr, env: &mut Env, g: &mut Ctx) -> Result<Value, String> {
    match e {
        Expr::Num(n) => Ok(Value::Num(*n)),
        Expr::Col(c) => Ok(Value::Col(*c)),
        Expr::Str(s) => Ok(Value::Str(s.clone())),
        Expr::Sym(s) => match s.as_str() {
            "t" => Ok(Value::Num(g.t)),
            "PI" => Ok(Value::Num(std::f32::consts::PI)),
            "TAU" => Ok(Value::Num(std::f32::consts::TAU)),
            _ => env.get(s).cloned().ok_or_else(|| format!("unbound: {}", s)),
        },
        Expr::List(items) => {
            if items.is_empty() {
                return Ok(Value::Nil);
            }
            if let Expr::Sym(head) = &items[0] {
                match head.as_str() {
                    "do" => {
                        let mut last = Value::Nil;
                        for x in &items[1..] {
                            last = eval(x, env, g)?;
                        }
                        return Ok(last);
                    }
                    "let" => {
                        let mut k = 1;
                        while k + 1 < items.len() {
                            let name = sym_name(&items[k])?;
                            let v = eval(&items[k + 1], env, g)?;
                            env.insert(name, v);
                            k += 2;
                        }
                        return Ok(Value::Nil);
                    }
                    "def" => {
                        let name = sym_name(&items[1])?;
                        let v = eval(&items[2], env, g)?;
                        env.insert(name, v);
                        return Ok(Value::Nil);
                    }
                    "if" => {
                        let c = truthy(&eval(&items[1], env, g)?);
                        return if c {
                            eval(&items[2], env, g)
                        } else if items.len() > 3 {
                            eval(&items[3], env, g)
                        } else {
                            Ok(Value::Nil)
                        };
                    }
                    "repeat" => {
                        let n = as_num(&eval(&items[1], env, g)?)? as i64;
                        let mut last = Value::Nil;
                        for i in 0..n {
                            env.insert("i".into(), Value::Num(i as f32));
                            last = eval(&items[2], env, g)?;
                        }
                        return Ok(last);
                    }
                    "lambda" => {
                        let params = param_list(&items[1])?;
                        let body = if items.len() > 3 {
                            let mut v = vec![Expr::Sym("do".to_string())];
                            v.extend_from_slice(&items[2..]);
                            Expr::List(v)
                        } else {
                            items[2].clone()
                        };
                        return Ok(Value::Fn(Rc::new(FnVal { params, body, env: env.clone() })));
                    }
                    _ => {}
                }
                if is_builtin(head) {
                    let mut args = Vec::new();
                    for a in &items[1..] {
                        args.push(eval(a, env, g)?);
                    }
                    return builtin(head, &args, g);
                }
            }
            let f = eval(&items[0], env, g)?;
            let mut args = Vec::new();
            for a in &items[1..] {
                args.push(eval(a, env, g)?);
            }
            apply(f, &args, g)
        }
    }
}

fn apply(f: Value, args: &[Value], g: &mut Ctx) -> Result<Value, String> {
    match f {
        Value::Fn(fv) => {
            let mut e = fv.env.clone();
            for (i, p) in fv.params.iter().enumerate() {
                e.insert(p.clone(), args.get(i).cloned().unwrap_or(Value::Nil));
            }
            eval(&fv.body, &mut e, g)
        }
        _ => Err("not a function".into()),
    }
}

fn sym_name(e: &Expr) -> Result<String, String> {
    match e {
        Expr::Sym(s) => Ok(s.clone()),
        _ => Err("expected symbol".into()),
    }
}

fn param_list(e: &Expr) -> Result<Vec<String>, String> {
    match e {
        Expr::List(items) => items.iter().map(sym_name).collect(),
        _ => Err("expected (params...)".into()),
    }
}

fn truthy(v: &Value) -> bool {
    match v {
        Value::Num(n) => *n != 0.0,
        Value::Nil => false,
        _ => true,
    }
}

fn as_num(v: &Value) -> Result<f32, String> {
    match v {
        Value::Num(n) => Ok(*n),
        _ => Err("expected number".into()),
    }
}
fn as_vec(v: &Value) -> Result<V2, String> {
    match v {
        Value::Vec(p) => Ok(*p),
        _ => Err("expected vector".into()),
    }
}
fn as_col(v: &Value) -> Result<Color, String> {
    match v {
        Value::Col(c) => Ok(*c),
        _ => Err("expected color".into()),
    }
}
fn as_pts(v: &Value) -> Result<Vec<V2>, String> {
    match v {
        Value::List(items) => items.iter().map(as_vec).collect(),
        _ => Err("expected list of vectors".into()),
    }
}

// ── Builtins ─────────────────────────────────────────────────────────────────

fn is_builtin(name: &str) -> bool {
    matches!(
        name,
        "+" | "-" | "*" | "/" | "min" | "max" | "abs" | "sin" | "cos" | "sqrt"
            | "floor" | "mod" | "pow" | "lerp" | "<" | "<=" | ">" | ">=" | "="
            | "v" | "vx" | "vy" | "vadd" | "vsub" | "vmul" | "vdiv" | "vlen"
            | "vnorm" | "vperp" | "vlerp" | "vdot" | "list" | "bg" | "rect"
            | "ellipse" | "circle" | "line" | "poly" | "strokepath" | "capsule"
            | "web" | "hatch" | "push" | "pop" | "translate" | "rotate" | "scale"
    )
}

fn builtin(name: &str, a: &[Value], g: &mut Ctx) -> Result<Value, String> {
    let n = |i: usize| as_num(&a[i]);
    let v = |i: usize| as_vec(&a[i]);
    let c = |i: usize| as_col(&a[i]);
    match name {
        "+" => {
            let mut s = 0.0;
            for x in a {
                s += as_num(x)?;
            }
            Ok(Value::Num(s))
        }
        "-" => {
            if a.len() == 1 {
                Ok(Value::Num(-n(0)?))
            } else {
                let mut s = n(0)?;
                for x in &a[1..] {
                    s -= as_num(x)?;
                }
                Ok(Value::Num(s))
            }
        }
        "*" => {
            let mut s = 1.0;
            for x in a {
                s *= as_num(x)?;
            }
            Ok(Value::Num(s))
        }
        "/" => {
            let mut s = n(0)?;
            for x in &a[1..] {
                s /= as_num(x)?;
            }
            Ok(Value::Num(s))
        }
        "min" => Ok(Value::Num(n(0)?.min(n(1)?))),
        "max" => Ok(Value::Num(n(0)?.max(n(1)?))),
        "abs" => Ok(Value::Num(n(0)?.abs())),
        "sin" => Ok(Value::Num(n(0)?.sin())),
        "cos" => Ok(Value::Num(n(0)?.cos())),
        "sqrt" => Ok(Value::Num(n(0)?.sqrt())),
        "floor" => Ok(Value::Num(n(0)?.floor())),
        "mod" => Ok(Value::Num(n(0)? % n(1)?)),
        "pow" => Ok(Value::Num(n(0)?.powf(n(1)?))),
        "lerp" => Ok(Value::Num(n(0)? + (n(1)? - n(0)?) * n(2)?)),
        "<" => Ok(Value::Num((n(0)? < n(1)?) as i32 as f32)),
        "<=" => Ok(Value::Num((n(0)? <= n(1)?) as i32 as f32)),
        ">" => Ok(Value::Num((n(0)? > n(1)?) as i32 as f32)),
        ">=" => Ok(Value::Num((n(0)? >= n(1)?) as i32 as f32)),
        "=" => Ok(Value::Num((n(0)? == n(1)?) as i32 as f32)),
        "v" => Ok(Value::Vec(V2::new(n(0)?, n(1)?))),
        "vx" => Ok(Value::Num(v(0)?.x)),
        "vy" => Ok(Value::Num(v(0)?.y)),
        "vadd" => Ok(Value::Vec(v(0)?.add(v(1)?))),
        "vsub" => Ok(Value::Vec(v(0)?.sub(v(1)?))),
        "vmul" => Ok(Value::Vec(v(0)?.mul(n(1)?))),
        "vdiv" => Ok(Value::Vec(v(0)?.div(n(1)?))),
        "vlen" => Ok(Value::Num(v(0)?.len())),
        "vnorm" => Ok(Value::Vec(v(0)?.norm())),
        "vperp" => Ok(Value::Vec(v(0)?.perp())),
        "vlerp" => Ok(Value::Vec(v(0)?.lerp(v(1)?, n(2)?))),
        "vdot" => Ok(Value::Num(v(0)?.dot(v(1)?))),
        "list" => Ok(Value::List(a.to_vec())),
        "bg" => {
            // Fill a huge rect with the color (canvas-agnostic).
            g.fill(&[V2::new(-1e4, -1e4), V2::new(1e4, -1e4), V2::new(1e4, 1e4), V2::new(-1e4, 1e4)], c(0)?);
            Ok(Value::Nil)
        }
        "rect" => {
            let (x, y, w, h) = (n(0)?, n(1)?, n(2)?, n(3)?);
            g.fill(&[V2::new(x, y), V2::new(x + w, y), V2::new(x + w, y + h), V2::new(x, y + h)], c(4)?);
            Ok(Value::Nil)
        }
        "ellipse" => {
            let path = Path::ellipse(V2::new(n(0)?, n(1)?), n(2)?, n(3)?).transform(|p| g.xf(p));
            g.marks.push(Mark::fill(path, c(4)?));
            Ok(Value::Nil)
        }
        "circle" => {
            let path = Path::ellipse(V2::new(n(0)?, n(1)?), n(2)?, n(2)?).transform(|p| g.xf(p));
            g.marks.push(Mark::fill(path, c(3)?));
            Ok(Value::Nil)
        }
        "line" => {
            g.stroke(
                &[V2::new(n(0)?, n(1)?), V2::new(n(2)?, n(3)?)],
                n(4)?,
                c(5)?,
                None,
            );
            Ok(Value::Nil)
        }
        "poly" => {
            let pts = as_pts(&a[0])?;
            g.fill(&pts, c(1)?);
            Ok(Value::Nil)
        }
        "strokepath" => {
            let pts = as_pts(&a[0])?;
            g.stroke(&pts, n(1)?, c(2)?, None);
            Ok(Value::Nil)
        }
        "capsule" => {
            let pts = capsule_pts(v(0)?, v(1)?, n(2)?, n(3)?);
            g.fill(&pts, c(4)?);
            if a.len() >= 7 {
                let tp: Vec<V2> = pts.iter().map(|p| g.xf(*p)).collect();
                let w = n(5)? * g.scale();
                let ink = c(6)?;
                g.marks.push(Mark::brush(Path::polygon(&tp), Brush::round(w), ink));
            }
            Ok(Value::Nil)
        }
        "web" => {
            let region = Path::ellipse(V2::new(n(0)?, n(1)?), n(2)?, n(3)?);
            let region_t = region.transform(|p| g.xf(p));
            let center = g.xf(V2::new(n(0)?, n(1)?));
            let marks = radial_web(&region_t, center, n(4)? as usize, n(5)? as usize, n(6)? * g.scale(), n(7)? * g.scale(), c(8)?, Role::Interior);
            g.marks.extend(marks);
            Ok(Value::Nil)
        }
        "hatch" => {
            let pts = as_pts(&a[0])?;
            let tp: Vec<V2> = pts.iter().map(|p| g.xf(*p)).collect();
            let region = Path::polygon(&tp);
            let marks = hatch(&region, n(1)?, n(2)? * g.scale(), n(3)? * g.scale(), c(4)?, Role::Hatch);
            g.marks.extend(marks);
            Ok(Value::Nil)
        }
        "push" => {
            g.stack.push(g.ctm);
            Ok(Value::Nil)
        }
        "pop" => {
            if let Some(m) = g.stack.pop() {
                g.ctm = m;
            }
            Ok(Value::Nil)
        }
        "translate" => {
            g.ctm = mat_mul(g.ctm, [1.0, 0.0, 0.0, 1.0, n(0)?, n(1)?]);
            Ok(Value::Nil)
        }
        "rotate" => {
            let ang = n(0)?;
            let (s, cc) = ang.sin_cos();
            g.ctm = mat_mul(g.ctm, [cc, s, -s, cc, 0.0, 0.0]);
            Ok(Value::Nil)
        }
        "scale" => {
            let sx = n(0)?;
            let sy = if a.len() > 1 { n(1)? } else { sx };
            g.ctm = mat_mul(g.ctm, [sx, 0.0, 0.0, sy, 0.0, 0.0]);
            Ok(Value::Nil)
        }
        _ => Err(format!("unknown builtin {}", name)),
    }
}

fn capsule_pts(a: V2, b: V2, ra: f32, rb: f32) -> Vec<V2> {
    let d = b.sub(a);
    let len = d.len().max(1e-3);
    let dir = d.mul(1.0 / len);
    let nn = dir.perp();
    let cap = 14;
    let mut pts = Vec::new();
    for k in 0..=cap {
        let ang = std::f32::consts::PI * (k as f32 / cap as f32);
        pts.push(a.add(nn.mul(ra * ang.cos())).sub(dir.mul(ra * ang.sin())));
    }
    pts.push(b.sub(nn.mul(rb)));
    for k in 0..=cap {
        let ang = std::f32::consts::PI * (k as f32 / cap as f32);
        pts.push(b.add(nn.mul(-rb * ang.cos())).add(dir.mul(rb * ang.sin())));
    }
    pts
}
