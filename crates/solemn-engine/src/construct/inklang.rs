//! Ink — the surface term language of the finite-means drawing engine.
//!
//! Programs are S-expressions. Atoms are numbers, colors, and field carriers;
//! operators compose fields (`union`, `smooth`, `sub`, ...), extract
//! distinctions (`fill`, `rim`, `radial-hatch`, `halftone-sphere`) and quantize
//! them into Marks with a draw-on time `tau`. Evaluation yields an ordered
//! mark program plus an optional continuous `Backdrop` field.
//!
//! Nothing in this module knows about any particular picture.

use crate::construct::fieldlang::*;
use crate::construct::skeleton::skeleton_from_field;
use crate::construct::{Color, Mark, Path, Role, Segment, V2};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

// ── AST ─────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug)]
pub enum Expr {
    Num(f32),
    Col(Color),
    Sym(String),
    List(Vec<Expr>),
}

// ── Values ──────────────────────────────────────────────────────────────────

#[derive(Clone)]
pub enum Value {
    Num(f32),
    Vec(V2),
    Col(Color),
    Sym(String),
    List(Vec<Value>),
    Field(Rc<F>),
    Fn(Rc<Lambda>),
    Nil,
}

impl Value {
    pub fn kind(&self) -> &'static str {
        match self {
            Value::Num(_) => "number",
            Value::Vec(_) => "vector",
            Value::Col(_) => "color",
            Value::Sym(_) => "symbol",
            Value::List(_) => "list",
            Value::Field(_) => "field",
            Value::Fn(_) => "function",
            Value::Nil => "nil",
        }
    }
}

#[derive(Clone)]
pub struct Lambda {
    params: Vec<String>,
    body: Vec<Expr>,
    env: Rc<RefCell<Env>>,
}

pub struct Env {
    vars: HashMap<String, Value>,
    parent: Option<Rc<RefCell<Env>>>,
}

impl Env {
    fn new(parent: Option<Rc<RefCell<Env>>>) -> Rc<RefCell<Env>> {
        Rc::new(RefCell::new(Env { vars: HashMap::new(), parent }))
    }
    fn get(env: &Rc<RefCell<Env>>, name: &str) -> Option<Value> {
        let (found, parent) = {
            let e = env.borrow();
            (e.vars.get(name).cloned(), e.parent.clone())
        };
        if found.is_some() {
            found
        } else {
            parent.and_then(|p| Env::get(&p, name))
        }
    }
    fn set(env: &Rc<RefCell<Env>>, name: &str, v: Value) {
        env.borrow_mut().vars.insert(name.to_string(), v);
    }
}

// ── Parser ──────────────────────────────────────────────────────────────────

pub fn parse_all(src: &str) -> Result<Vec<Expr>, String> {
    let cleaned: Vec<String> = src
        .lines()
        .map(|l| match l.find(';') {
            Some(i) => l[..i].to_string(),
            None => l.to_string(),
        })
        .collect();
    let cleaned = cleaned.join("\n");
    let toks = tokenize(&cleaned);
    let mut i = 0usize;
    let mut out = Vec::new();
    while i < toks.len() {
        out.push(parse_expr(&toks, &mut i)?);
    }
    Ok(out)
}

fn tokenize(src: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    for ch in src.chars() {
        match ch {
            '(' | ')' => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
                out.push(ch.to_string());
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

fn parse_color(h: &str) -> Result<Color, String> {
    let byte = |i: usize| -> Result<f32, String> {
        if i + 2 > h.len() {
            return Err(format!("bad hex color #{h}"));
        }
        u8::from_str_radix(&h[i..i + 2], 16)
            .map(|v| v as f32 / 255.0)
            .map_err(|_| format!("bad hex color #{h}"))
    };
    if h.len() >= 6 {
        let a = if h.len() >= 8 { byte(6)? } else { 1.0 };
        Ok([byte(0)?, byte(2)?, byte(4)?, a])
    } else {
        Err(format!("bad color #{h}"))
    }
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
            return Err("missing `)`".into());
        }
        *i += 1;
        Ok(Expr::List(list))
    } else if t == ")" {
        Err("unexpected `)`".into())
    } else if let Some(hex) = t.strip_prefix('#') {
        Ok(Expr::Col(parse_color(hex)?))
    } else if let Ok(n) = t.parse::<f32>() {
        Ok(Expr::Num(n))
    } else {
        Ok(Expr::Sym(t))
    }
}

// ── Evaluation context / result ─────────────────────────────────────────────

pub struct InkCtx {
    pub marks: Vec<Mark>,
    pub backdrop: Backdrop,
    pub w: f32,
    pub h: f32,
    /// Draft quality: coarser fill steps and lower derive resolution.
    pub draft: bool,
    /// Bumped whenever existing marks are transformed in place (lens).
    pub lens_epoch: u32,
}

/// Evaluation options for live editing: draft quality, cancellation and
/// incremental mark streaming.
#[derive(Clone, Default)]
pub struct InkOpts {
    pub draft: bool,
    pub cancel: Option<Arc<AtomicBool>>,
}

pub struct InkProgram {
    pub marks: Vec<Mark>,
    pub backdrop: Backdrop,
    pub w: f32,
    pub h: f32,
}

/// A slider declared in an Ink program header:
/// `; @param name default min max`
#[derive(Clone, Debug)]
pub struct InkParam {
    pub name: String,
    pub default: f32,
    pub min: f32,
    pub max: f32,
}

/// Read `@param` declarations from comment lines.
pub fn parse_params(src: &str) -> Vec<InkParam> {
    let mut out = Vec::new();
    for line in src.lines() {
        let l = line.trim_start();
        let Some(rest) = l.strip_prefix(';') else { continue };
        let rest = rest.trim_start();
        let Some(rest) = rest.strip_prefix("@param") else { continue };
        let toks: Vec<&str> = rest.split_whitespace().collect();
        if toks.len() < 4 {
            continue;
        }
        let (Ok(default), Ok(min), Ok(max)) =
            (toks[1].parse::<f32>(), toks[2].parse::<f32>(), toks[3].parse::<f32>())
        else {
            continue;
        };
        out.push(InkParam { name: toks[0].to_string(), default, min, max });
    }
    out
}

/// Evaluate an Ink program at design size (w, h), with `@param` defaults bound.
pub fn run_ink(src: &str, w: f32, h: f32) -> Result<InkProgram, String> {
    run_ink_with(src, w, h, &[])
}

/// Evaluate an Ink program, overriding named `@param` values (the studio's
/// live sliders are exactly this).
pub fn run_ink_with(
    src: &str,
    w: f32,
    h: f32,
    overrides: &[(String, f32)],
) -> Result<InkProgram, String> {
    run_ink_stream(src, w, h, overrides, &InkOpts::default(), &mut |_, _| {})
}

/// Evaluate an Ink program and stream the marks after every top-level form
/// that produced or changed marks. `on_marks` always receives the complete
/// mark list so far, so a live viewer can simply replace its preview.
pub fn run_ink_stream(
    src: &str,
    w: f32,
    h: f32,
    overrides: &[(String, f32)],
    opts: &InkOpts,
    on_marks: &mut dyn FnMut(&[Mark], &Backdrop),
) -> Result<InkProgram, String> {
    let forms = parse_all(src)?;
    let root = Env::new(None);
    Env::set(&root, "W", Value::Num(w));
    Env::set(&root, "H", Value::Num(h));
    Env::set(&root, "nil", Value::Nil);
    for role in ["flat", "contour", "interior", "hatch", "accent", "construction"] {
        Env::set(&root, role, Value::Sym(role.to_string()));
    }
    for p in parse_params(src) {
        let v = overrides
            .iter()
            .rev()
            .find(|(k, _)| *k == p.name)
            .map(|(_, v)| *v)
            .unwrap_or(p.default);
        Env::set(&root, &p.name, Value::Num(v));
    }
    let mut ctx = InkCtx {
        marks: Vec::new(),
        backdrop: Backdrop::default(),
        w,
        h,
        draft: opts.draft,
        lens_epoch: 0,
    };
    let mut last_len = 0usize;
    let mut last_epoch = 0u32;
    for form in &forms {
        if let Some(c) = &opts.cancel {
            if c.load(Ordering::Relaxed) {
                return Err("cancelled".into());
            }
        }
        eval(form, &root, &mut ctx)?;
        if ctx.marks.len() != last_len || ctx.lens_epoch != last_epoch {
            last_len = ctx.marks.len();
            last_epoch = ctx.lens_epoch;
            on_marks(&ctx.marks, &ctx.backdrop);
        }
    }
    Ok(InkProgram { marks: ctx.marks, backdrop: ctx.backdrop, w, h })
}

/// Result of evaluating one Ink form (or a small group of forms) inside a
/// persistent [`InkSession`].
pub struct FormEval {
    /// Marks appended by this form. If `full_rewrite` is true this is the
    /// complete mark list after the rewrite (`lens` and friends).
    pub marks: Vec<Mark>,
    /// The form rewrote or removed marks that already existed.
    pub full_rewrite: bool,
    /// The form changed the backdrop (`vgrad`, `halo`).
    pub backdrop_changed: bool,
    /// Total number of marks held by the session after evaluation.
    pub total: usize,
}

/// A persistent Ink evaluation session: root environment, params, backdrop
/// and marks survive across forms, so a live editor can evaluate one form at
/// a time in O(form) instead of re-parsing the whole program.
pub struct InkSession {
    root: Rc<RefCell<Env>>,
    ctx: InkCtx,
}

impl InkSession {
    pub fn new(
        w: f32,
        h: f32,
        params_src: &str,
        overrides: &[(String, f32)],
        draft: bool,
    ) -> Self {
        let root = Env::new(None);
        Env::set(&root, "W", Value::Num(w));
        Env::set(&root, "H", Value::Num(h));
        Env::set(&root, "nil", Value::Nil);
        for role in ["flat", "contour", "interior", "hatch", "accent", "construction"] {
            Env::set(&root, role, Value::Sym(role.to_string()));
        }
        for p in parse_params(params_src) {
            let v = overrides
                .iter()
                .rev()
                .find(|(k, _)| *k == p.name)
                .map(|(_, v)| *v)
                .unwrap_or(p.default);
            Env::set(&root, &p.name, Value::Num(v));
        }
        let ctx = InkCtx {
            marks: Vec::new(),
            backdrop: Backdrop::default(),
            w,
            h,
            draft,
            lens_epoch: 0,
        };
        Self { root, ctx }
    }

    /// Evaluate new top-level form(s) in the live environment. On error the
    /// session rolls back marks appended by the failing form, the backdrop,
    /// and the lens epoch. Environment bindings already defined by earlier
    /// forms stay live (definitions are transactional per form).
    pub fn eval_form(&mut self, src: &str) -> Result<FormEval, String> {
        let forms = parse_all(src)?;
        if forms.is_empty() {
            if src.trim().is_empty() {
                return Ok(FormEval {
                    marks: Vec::new(),
                    full_rewrite: false,
                    backdrop_changed: false,
                    total: self.ctx.marks.len(),
                });
            }
            // Non-empty text that parses to zero forms is almost always a
            // comment-gluing bug; fail loudly instead of silently no-opping.
            return Err("no forms parsed (all comments or stray text)".into());
        }
        let before_len = self.ctx.marks.len();
        let before_epoch = self.ctx.lens_epoch;
        let before_bd = self.ctx.backdrop.clone();
        let mut rewrote_prefix = false;
        for form in &forms {
            if let Err(e) = eval(form, &self.root, &mut self.ctx) {
                if self.ctx.marks.len() > before_len {
                    self.ctx.marks.truncate(before_len);
                }
                self.ctx.backdrop = before_bd;
                self.ctx.lens_epoch = before_epoch;
                return Err(e);
            }
            if self.ctx.marks.len() < before_len || self.ctx.lens_epoch != before_epoch {
                rewrote_prefix = true;
            }
        }
        let marks = if rewrote_prefix {
            self.ctx.marks.clone()
        } else {
            self.ctx.marks[before_len..].to_vec()
        };
        let backdrop_changed = self.ctx.backdrop.vstops != before_bd.vstops
            || self.ctx.backdrop.halos != before_bd.halos;
        Ok(FormEval {
            marks,
            full_rewrite: rewrote_prefix,
            backdrop_changed,
            total: self.ctx.marks.len(),
        })
    }

    pub fn marks(&self) -> &[Mark] {
        &self.ctx.marks
    }

    pub fn backdrop(&self) -> &Backdrop {
        &self.ctx.backdrop
    }

    pub fn total_marks(&self) -> usize {
        self.ctx.marks.len()
    }
}

/// Split a program into top-level parenthesised forms, keeping leading
/// comments attached to the form that follows them. Comments inside a form
/// are preserved. This is the unit of the live form log.
pub fn split_top_level(src: &str) -> Vec<String> {
    let mut forms = Vec::new();
    let mut cur = String::new();
    let mut pending = String::new();
    let mut depth = 0i32;
    for line in src.lines() {
        let mut in_comment = false;
        for ch in line.chars() {
            if in_comment {
                if depth > 0 {
                    cur.push(ch);
                } else {
                    pending.push(ch);
                }
                continue;
            }
            match ch {
                ';' => {
                    in_comment = true;
                    if depth > 0 {
                        cur.push(ch);
                    } else {
                        pending.push(ch);
                    }
                }
                '(' => {
                    if depth == 0 && !pending.is_empty() {
                        cur.push_str(&pending);
                        pending.clear();
                    }
                    depth += 1;
                    cur.push(ch);
                }
                ')' => {
                    if depth > 0 {
                        depth -= 1;
                        cur.push(ch);
                        if depth == 0 {
                            forms.push(cur.trim().to_string());
                            cur.clear();
                        }
                    }
                }
                _ => {
                    if depth > 0 {
                        cur.push(ch);
                    } else if pending.is_empty() && !cur.is_empty() {
                        // Top-level atom outside parentheses (rare): keep it
                        // only when it is not comment whitespace.
                        if !ch.is_whitespace() {
                            cur.push(ch);
                        }
                    }
                }
            }
        }
        if depth > 0 {
            cur.push('\n');
        } else if !pending.is_empty() {
            // Leading comments keep their line structure: glued comments
            // would comment out the form they precede once re-joined.
            pending.push('\n');
        }
    }
    if !cur.trim().is_empty() {
        forms.push(cur.trim().to_string());
    }
    forms
}

fn truthy(v: &Value) -> bool {
    match v {
        Value::Num(n) => *n != 0.0,
        Value::Nil => false,
        Value::List(l) => !l.is_empty(),
        _ => true,
    }
}

fn quote_value(e: &Expr) -> Value {
    match e {
        Expr::Num(n) => Value::Num(*n),
        Expr::Col(c) => Value::Col(*c),
        Expr::Sym(s) => Value::Sym(s.clone()),
        Expr::List(l) => Value::List(l.iter().map(quote_value).collect()),
    }
}

fn eval(e: &Expr, env: &Rc<RefCell<Env>>, ctx: &mut InkCtx) -> Result<Value, String> {
    match e {
        Expr::Num(n) => Ok(Value::Num(*n)),
        Expr::Col(c) => Ok(Value::Col(*c)),
        Expr::Sym(s) => Env::get(env, s).ok_or_else(|| format!("unbound symbol `{s}`")),
        Expr::List(list) => {
            if list.is_empty() {
                return Ok(Value::List(Vec::new()));
            }
            if let Expr::Sym(op) = &list[0] {
                match op.as_str() {
                    "quote" => {
                        let arg = list.get(1).ok_or("`quote` needs an argument")?;
                        return Ok(quote_value(arg));
                    }
                    "def" => {
                        let name = match list.get(1) {
                            Some(Expr::Sym(s)) => s.clone(),
                            _ => return Err("`def` expects a symbol name".into()),
                        };
                        let v = eval(list.get(2).ok_or("`def` needs a value")?, env, ctx)?;
                        Env::set(env, &name, v);
                        return Ok(Value::Nil);
                    }
                    "defn" => {
                        let name = match list.get(1) {
                            Some(Expr::Sym(s)) => s.clone(),
                            _ => return Err("`defn` expects a symbol name".into()),
                        };
                        let params = param_list(list.get(2).ok_or("`defn` needs a parameter list")?)?;
                        let lam = Lambda { params, body: list[3..].to_vec(), env: env.clone() };
                        Env::set(env, &name, Value::Fn(Rc::new(lam)));
                        return Ok(Value::Nil);
                    }
                    "fn" => {
                        let params = param_list(list.get(1).ok_or("`fn` needs a parameter list")?)?;
                        let lam = Lambda { params, body: list[2..].to_vec(), env: env.clone() };
                        return Ok(Value::Fn(Rc::new(lam)));
                    }
                    "let" => {
                        let child = Env::new(Some(env.clone()));
                        let binds = match list.get(1) {
                            Some(Expr::List(b)) => b,
                            _ => return Err("`let` expects a binding list".into()),
                        };
                        for b in binds {
                            let pair = match b {
                                Expr::List(p) if p.len() == 2 => p,
                                _ => return Err("`let` binding must be (name value)".into()),
                            };
                            let name = match &pair[0] {
                                Expr::Sym(s) => s.clone(),
                                _ => return Err("`let` binding name must be a symbol".into()),
                            };
                            let v = eval(&pair[1], &child, ctx)?;
                            Env::set(&child, &name, v);
                        }
                        let mut last = Value::Nil;
                        for body in list.iter().skip(2) {
                            last = eval(body, &child, ctx)?;
                        }
                        return Ok(last);
                    }
                    "if" => {
                        let cond = eval(list.get(1).ok_or("`if` needs a condition")?, env, ctx)?;
                        if truthy(&cond) {
                            if let Some(then_e) = list.get(2) {
                                return eval(then_e, env, ctx);
                            }
                            return Ok(Value::Nil);
                        } else if let Some(else_e) = list.get(3) {
                            return eval(else_e, env, ctx);
                        }
                        return Ok(Value::Nil);
                    }
                    "do" => {
                        let mut last = Value::Nil;
                        for body in list.iter().skip(1) {
                            last = eval(body, env, ctx)?;
                        }
                        return Ok(last);
                    }
                    _ => {}
                }
            }
            let head = match &list[0] {
                Expr::Sym(s) => match Env::get(env, s) {
                    Some(v) => v,
                    None => Value::Sym(s.clone()),
                },
                other => eval(other, env, ctx)?,
            };
            let mut args = Vec::with_capacity(list.len() - 1);
            for a in &list[1..] {
                args.push(eval(a, env, ctx)?);
            }
            match head {
                Value::Fn(lam) => call_lambda(&lam, &args, ctx),
                Value::Sym(name) => builtin(&name, &args, ctx),
                other => Err(format!("cannot call a {}", other.kind())),
            }
        }
    }
}

fn param_list(e: &Expr) -> Result<Vec<String>, String> {
    match e {
        Expr::List(items) => {
            let mut out = Vec::new();
            for it in items {
                match it {
                    Expr::Sym(s) => out.push(s.clone()),
                    _ => return Err("parameter must be a symbol".into()),
                }
            }
            Ok(out)
        }
        _ => Err("expected a parameter list".into()),
    }
}

fn call_lambda(lam: &Lambda, args: &[Value], ctx: &mut InkCtx) -> Result<Value, String> {
    if args.len() != lam.params.len() {
        return Err(format!("function expects {} args, got {}", lam.params.len(), args.len()));
    }
    let child = Env::new(Some(lam.env.clone()));
    for (p, a) in lam.params.iter().zip(args) {
        Env::set(&child, p, a.clone());
    }
    let mut last = Value::Nil;
    for b in &lam.body {
        last = eval(b, &child, ctx)?;
    }
    Ok(last)
}

// ── Argument helpers ────────────────────────────────────────────────────────

fn need(args: &[Value], n: usize, name: &str) -> Result<(), String> {
    if args.len() < n {
        Err(format!("`{name}` needs at least {n} args, got {}", args.len()))
    } else {
        Ok(())
    }
}

fn as_num(v: &Value) -> Result<f32, String> {
    match v {
        Value::Num(n) => Ok(*n),
        _ => Err(format!("expected number, got {}", v.kind())),
    }
}

fn as_col(v: &Value) -> Result<Color, String> {
    match v {
        Value::Col(c) => Ok(*c),
        _ => Err(format!("expected color, got {}", v.kind())),
    }
}

fn as_field(v: &Value) -> Result<F, String> {
    match v {
        Value::Field(f) => Ok((**f).clone()),
        _ => Err(format!("expected field, got {}", v.kind())),
    }
}

fn as_vec(v: &Value) -> Result<V2, String> {
    match v {
        Value::Vec(p) => Ok(*p),
        _ => Err(format!("expected vector, got {}", v.kind())),
    }
}

fn as_role(v: &Value) -> Result<Role, String> {
    let s = match v {
        Value::Sym(s) => s.clone(),
        _ => return Err(format!("expected role symbol, got {}", v.kind())),
    };
    match s.as_str() {
        "flat" => Ok(Role::Flat),
        "contour" => Ok(Role::Contour),
        "interior" => Ok(Role::Interior),
        "hatch" => Ok(Role::Hatch),
        "accent" => Ok(Role::Accent),
        "construction" => Ok(Role::Construction),
        _ => Err(format!("unknown role `{s}`")),
    }
}

fn nums_from(args: &[Value]) -> Result<Vec<f32>, String> {
    let mut out = Vec::with_capacity(args.len());
    for a in args {
        out.push(as_num(a)?);
    }
    Ok(out)
}

fn collect_fields(args: &[Value]) -> Result<Vec<F>, String> {
    let mut out = Vec::new();
    for a in args {
        match a {
            Value::Field(f) => out.push((**f).clone()),
            Value::List(items) => {
                for it in items {
                    out.push(as_field(it)?);
                }
            }
            _ => return Err(format!("expected field or list of fields, got {}", a.kind())),
        }
    }
    Ok(out)
}

fn points_from(args: &[Value]) -> Result<Vec<V2>, String> {
    if args.is_empty() {
        return Ok(Vec::new());
    }
    if args.len() == 1 {
        if let Value::List(items) = &args[0] {
            if !items.is_empty() && items.iter().all(|v| matches!(v, Value::Num(_))) {
                let nums = nums_from(items)?;
                if nums.len() % 2 != 0 {
                    return Err("point list needs an even number of coordinates".into());
                }
                return Ok(nums.chunks(2).map(|c| V2::new(c[0], c[1])).collect());
            }
            let mut out = Vec::with_capacity(items.len());
            for it in items {
                out.push(as_vec(it)?);
            }
            return Ok(out);
        }
    }
    if args.iter().all(|a| matches!(a, Value::Vec(_))) {
        let mut out = Vec::with_capacity(args.len());
        for a in args {
            out.push(as_vec(a)?);
        }
        return Ok(out);
    }
    let nums = nums_from(args)?;
    if nums.len() % 2 != 0 {
        return Err("point list needs an even number of coordinates".into());
    }
    Ok(nums.chunks(2).map(|c| V2::new(c[0], c[1])).collect())
}

fn as_pen(v: &Value) -> Result<crate::construct::pen::Pen, String> {
    match v {
        Value::Num(w) => Ok(crate::construct::pen::Pen::round(*w)),
        Value::List(items) if matches!(items.first(), Some(Value::Sym(s)) if s == "pen") => {
            let n: Vec<f32> = items[1..]
                .iter()
                .map(as_num)
                .collect::<Result<Vec<f32>, String>>()?;
            if n.len() < 9 {
                return Err("`pen` is missing parameters".into());
            }
            Ok(crate::construct::pen::Pen {
                width: n[0],
                min_ratio: n[1],
                aspect: n[2],
                angle: n[3],
                drift: n[4],
                flow: n[5],
                soft: n[6],
                wobble: n[7],
                dry: n[8],
            })
        }
        _ => Err("expected a pen: (pen width min-ratio aspect angle drift flow soft wobble dry)".into()),
    }
}

fn ctl3_from(nums: &[f32]) -> Result<Vec<(f32, f32, f32)>, String> {
    if nums.len() % 3 != 0 {
        return Err("ribbon controls need (x y r) triples".into());
    }
    Ok(nums.chunks(3).map(|c| (c[0], c[1], c[2])).collect())
}

// ── Pure heavy-builtin memo cache ───────────────────────────────────────────
//
// `derive`, `fill`, `fill-role`, `contour-ink`, `halftone-ink`, `hatch-ink`,
// `skeleton-ink` and `rim` are pure functions of their evaluated arguments and
// the draft flag, and take almost all of the evaluation time. A structural
// hash of the arguments keys a process-wide cache of the marks they emitted,
// so an append-only edit (a hand stroke, an LLM patch at the end of a file)
// only pays for the new forms. A miss recomputes exactly what a hit returns;
// fields built from `map`/`rotate`/`mirror-x` are not hashable and skip the
// cache.

fn hash_bytes(h: &mut u64, b: &[u8]) {
    for &x in b {
        *h ^= x as u64;
        *h = h.wrapping_mul(0x100000001b3);
    }
}
fn hash_u64(h: &mut u64, n: u64) {
    hash_bytes(h, &n.to_le_bytes());
}
fn hash_f32(h: &mut u64, x: f32) {
    // Equal numbers must hash equally: fold -0.0 into 0.0, normalise NaN.
    let x = if x == 0.0 { 0.0 } else if x.is_nan() { f32::NAN } else { x };
    hash_u64(h, x.to_bits() as u64);
}
fn hash_v2(h: &mut u64, p: V2) {
    hash_f32(h, p.x);
    hash_f32(h, p.y);
}
fn hash_field(h: &mut u64, f: &F) -> bool {
    match f {
        F::Circle { c, r } => {
            hash_bytes(h, b"ci");
            hash_v2(h, *c);
            hash_f32(h, *r);
        }
        F::Ellipse { c, rx, ry, cos, sin } => {
            hash_bytes(h, b"el");
            hash_v2(h, *c);
            hash_f32(h, *rx);
            hash_f32(h, *ry);
            hash_f32(h, *cos);
            hash_f32(h, *sin);
        }
        F::Capsule { a, b, r } => {
            hash_bytes(h, b"ca");
            hash_v2(h, *a);
            hash_v2(h, *b);
            hash_f32(h, *r);
        }
        F::Taper { a, b, ra, rb } => {
            hash_bytes(h, b"ta");
            hash_v2(h, *a);
            hash_v2(h, *b);
            hash_f32(h, *ra);
            hash_f32(h, *rb);
        }
        F::Poly(pts) => {
            hash_bytes(h, b"po");
            hash_u64(h, pts.len() as u64);
            for p in pts {
                hash_v2(h, *p);
            }
        }
        F::Union(fs) => {
            hash_bytes(h, b"un");
            hash_u64(h, fs.len() as u64);
            for x in fs {
                if !hash_field(h, x) {
                    return false;
                }
            }
        }
        F::Smooth(fs, k) => {
            hash_bytes(h, b"sm");
            hash_f32(h, *k);
            hash_u64(h, fs.len() as u64);
            for x in fs {
                if !hash_field(h, x) {
                    return false;
                }
            }
        }
        F::Sub(a, b) => {
            hash_bytes(h, b"su");
            if !hash_field(h, a) || !hash_field(h, b) {
                return false;
            }
        }
        F::Inter(a, b) => {
            hash_bytes(h, b"in");
            if !hash_field(h, a) || !hash_field(h, b) {
                return false;
            }
        }
        F::Shift(a, o) => {
            hash_bytes(h, b"sh");
            hash_v2(h, *o);
            if !hash_field(h, a) {
                return false;
            }
        }
        F::Scale(a, s) => {
            hash_bytes(h, b"sc");
            hash_f32(h, *s);
            if !hash_field(h, a) {
                return false;
            }
        }
        F::Map(_, _) => return false,
    }
    true
}
fn hash_value(h: &mut u64, v: &Value) -> bool {
    match v {
        Value::Num(n) => {
            hash_bytes(h, b"n");
            hash_f32(h, *n);
        }
        Value::Vec(p) => {
            hash_bytes(h, b"v");
            hash_v2(h, *p);
        }
        Value::Col(c) => {
            hash_bytes(h, b"c");
            for x in c {
                hash_f32(h, *x);
            }
        }
        Value::Sym(s) => {
            hash_bytes(h, b"s");
            hash_u64(h, s.len() as u64);
            hash_bytes(h, s.as_bytes());
        }
        Value::List(items) => {
            hash_bytes(h, b"l");
            hash_u64(h, items.len() as u64);
            for it in items {
                if !hash_value(h, it) {
                    return false;
                }
            }
        }
        Value::Field(f) => {
            hash_bytes(h, b"f");
            if !hash_field(h, f) {
                return false;
            }
        }
        Value::Fn(_) => return false,
        Value::Nil => hash_bytes(h, b"0"),
    }
    true
}
fn heavy_key(name: &str, args: &[Value], draft: bool) -> Option<u64> {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    hash_bytes(&mut h, name.as_bytes());
    hash_bytes(&mut h, &[draft as u8]);
    hash_u64(&mut h, args.len() as u64);
    for a in args {
        if !hash_value(&mut h, a) {
            return None;
        }
    }
    Some(h)
}

type HeavyCache = std::sync::Mutex<HashMap<u64, Arc<Vec<Mark>>>>;
fn heavy_cache() -> &'static HeavyCache {
    static CACHE: std::sync::OnceLock<HeavyCache> = std::sync::OnceLock::new();
    CACHE.get_or_init(|| std::sync::Mutex::new(HashMap::new()))
}

/// Run `compute` unless an identical call (same builtin, same evaluated
/// arguments, same draft flag) is already cached; store and return its marks.
fn cached_marks(
    name: &str,
    args: &[Value],
    draft: bool,
    compute: impl FnOnce() -> Vec<Mark>,
) -> Vec<Mark> {
    let Some(key) = heavy_key(name, args, draft) else {
        return compute();
    };
    if let Ok(c) = heavy_cache().lock() {
        if let Some(hit) = c.get(&key) {
            return (**hit).clone();
        }
    }
    let ms = compute();
    if let Ok(mut c) = heavy_cache().lock() {
        if c.len() >= 2048 {
            c.clear();
        }
        c.insert(key, Arc::new(ms.clone()));
    }
    ms
}

// ── Builtins ────────────────────────────────────────────────────────────────

fn builtin(name: &str, a: &[Value], ctx: &mut InkCtx) -> Result<Value, String> {
    let fnum = |i: usize| -> Result<f32, String> {
        a.get(i).ok_or_else(|| format!("`{name}` missing arg {i}")).and_then(as_num)
    };
    let fcol = |i: usize| -> Result<Color, String> {
        a.get(i).ok_or_else(|| format!("`{name}` missing arg {i}")).and_then(as_col)
    };
    let ffield = |i: usize| -> Result<F, String> {
        a.get(i).ok_or_else(|| format!("`{name}` missing arg {i}")).and_then(as_field)
    };

    match name {
        // ---- arithmetic & logic -------------------------------------------
        "+" => {
            let mut s = 0.0f32;
            for v in a {
                s += as_num(v)?;
            }
            Ok(Value::Num(s))
        }
        "-" => {
            need(a, 1, name)?;
            if a.len() == 1 {
                Ok(Value::Num(-as_num(&a[0])?))
            } else {
                let mut s = as_num(&a[0])?;
                for v in &a[1..] {
                    s -= as_num(v)?;
                }
                Ok(Value::Num(s))
            }
        }
        "*" => {
            let mut s = 1.0f32;
            for v in a {
                s *= as_num(v)?;
            }
            Ok(Value::Num(s))
        }
        "/" => {
            need(a, 1, name)?;
            let mut s = as_num(&a[0])?;
            for v in &a[1..] {
                s /= as_num(v)?;
            }
            Ok(Value::Num(s))
        }
        "min" => {
            need(a, 2, name)?;
            let mut s = as_num(&a[0])?;
            for v in &a[1..] {
                s = s.min(as_num(v)?);
            }
            Ok(Value::Num(s))
        }
        "max" => {
            need(a, 2, name)?;
            let mut s = as_num(&a[0])?;
            for v in &a[1..] {
                s = s.max(as_num(v)?);
            }
            Ok(Value::Num(s))
        }
        "abs" => Ok(Value::Num(fnum(0)?.abs())),
        "floor" => Ok(Value::Num(fnum(0)?.floor())),
        "ceil" => Ok(Value::Num(fnum(0)?.ceil())),
        "sqrt" => Ok(Value::Num(fnum(0)?.max(0.0).sqrt())),
        "sin" => Ok(Value::Num(fnum(0)?.sin())),
        "cos" => Ok(Value::Num(fnum(0)?.cos())),
        "atan2" => {
            need(a, 2, name)?;
            Ok(Value::Num(fnum(0)?.atan2(fnum(1)?)))
        }
        "pow" => {
            need(a, 2, name)?;
            Ok(Value::Num(fnum(0)?.powf(fnum(1)?)))
        }
        "lerp" => {
            need(a, 3, name)?;
            let (x, y, t) = (fnum(0)?, fnum(1)?, fnum(2)?);
            Ok(Value::Num(x + (y - x) * t))
        }
        "clamp" => {
            need(a, 3, name)?;
            Ok(Value::Num(fnum(0)?.clamp(fnum(1)?, fnum(2)?)))
        }
        "frac" => {
            let x = fnum(0)?;
            Ok(Value::Num(x - x.floor()))
        }
        "hash" => {
            need(a, 2, name)?;
            Ok(Value::Num(ihash(fnum(0)? as u32, fnum(1)? as u32)))
        }
        "<" => { need(a, 2, name)?; Ok(Value::Num(if fnum(0)? < fnum(1)? { 1.0 } else { 0.0 })) }
        ">" => { need(a, 2, name)?; Ok(Value::Num(if fnum(0)? > fnum(1)? { 1.0 } else { 0.0 })) }
        "<=" => { need(a, 2, name)?; Ok(Value::Num(if fnum(0)? <= fnum(1)? { 1.0 } else { 0.0 })) }
        ">=" => { need(a, 2, name)?; Ok(Value::Num(if fnum(0)? >= fnum(1)? { 1.0 } else { 0.0 })) }
        "=" => { need(a, 2, name)?; Ok(Value::Num(if (fnum(0)? - fnum(1)?).abs() < 1e-6 { 1.0 } else { 0.0 })) }
        "not" => Ok(Value::Num(if truthy(a.get(0).unwrap_or(&Value::Nil)) { 0.0 } else { 1.0 })),

        // ---- colors ---------------------------------------------------------
        "rgb" => {
            need(a, 3, name)?;
            Ok(Value::Col([fnum(0)?, fnum(1)?, fnum(2)?, 1.0]))
        }
        "rgba" => {
            need(a, 4, name)?;
            Ok(Value::Col([fnum(0)?, fnum(1)?, fnum(2)?, fnum(3)?]))
        }
        "alpha" => {
            need(a, 2, name)?;
            let c = fcol(0)?;
            Ok(Value::Col([c[0], c[1], c[2], fnum(1)?]))
        }

        // ---- vectors & lists -------------------------------------------------
        "vec" | "pt" => {
            need(a, 2, name)?;
            Ok(Value::Vec(V2::new(fnum(0)?, fnum(1)?)))
        }
        "vx" => Ok(Value::Num(as_vec(a.get(0).ok_or("`vx` missing arg")?)?.x)),
        "vy" => Ok(Value::Num(as_vec(a.get(0).ok_or("`vy` missing arg")?)?.y)),
        "list" => Ok(Value::List(a.to_vec())),
        "vadd" => {
            need(a, 2, name)?;
            Ok(Value::Vec(as_vec(&a[0])?.add(as_vec(&a[1])?)))
        }
        "vsub" => {
            need(a, 2, name)?;
            Ok(Value::Vec(as_vec(&a[0])?.sub(as_vec(&a[1])?)))
        }
        "vmul" => {
            need(a, 2, name)?;
            Ok(Value::Vec(as_vec(&a[0])?.mul(fnum(1)?)))
        }
        "vdiv" => {
            need(a, 2, name)?;
            Ok(Value::Vec(as_vec(&a[0])?.div(fnum(1)?)))
        }
        "vlerp" => {
            need(a, 3, name)?;
            Ok(Value::Vec(as_vec(&a[0])?.lerp(as_vec(&a[1])?, fnum(2)?)))
        }
        "vlen" => {
            need(a, 1, name)?;
            Ok(Value::Num(as_vec(&a[0])?.len()))
        }
        "vdist" => {
            need(a, 2, name)?;
            Ok(Value::Num(as_vec(&a[0])?.sub(as_vec(&a[1])?).len()))
        }
        "vnorm" => {
            need(a, 1, name)?;
            Ok(Value::Vec(as_vec(&a[0])?.norm()))
        }
        "vperp" => {
            need(a, 1, name)?;
            Ok(Value::Vec(as_vec(&a[0])?.perp()))
        }
        "vrot" => {
            need(a, 2, name)?;
            let p = as_vec(&a[0])?;
            let r = fnum(1)?.to_radians();
            let (s, c) = r.sin_cos();
            Ok(Value::Vec(V2::new(p.x * c - p.y * s, p.x * s + p.y * c)))
        }
        "vpolar" => {
            need(a, 2, name)?;
            let r = fnum(0)?.to_radians();
            let l = fnum(1)?;
            Ok(Value::Vec(V2::new(r.cos() * l, r.sin() * l)))
        }
        "vmid" => {
            need(a, 2, name)?;
            Ok(Value::Vec(as_vec(&a[0])?.lerp(as_vec(&a[1])?, 0.5)))
        }
        "ring" => {
            need(a, 5, name)?;
            let (cx, cy, rx, ry, rot) = (fnum(0)?, fnum(1)?, fnum(2)?, fnum(3)?, fnum(4)?.to_radians());
            let n = if a.len() >= 6 { fnum(5)?.max(3.0) as usize } else { 28 };
            let (s, c) = rot.sin_cos();
            let mut out = Vec::with_capacity(n);
            for i in 0..n {
                let t = i as f32 / n as f32 * std::f32::consts::TAU;
                let (lx, ly) = (rx * t.cos(), ry * t.sin());
                out.push(Value::Vec(V2::new(cx + lx * c - ly * s, cy + lx * s + ly * c)));
            }
            Ok(Value::List(out))
        }
        "len" => match a.get(0) {
            Some(Value::List(l)) => Ok(Value::Num(l.len() as f32)),
            _ => Err("`len` expects a list".into()),
        },
        "nth" => {
            need(a, 2, name)?;
            let i = fnum(0)? as usize;
            match a.get(1) {
                Some(Value::List(l)) => l.get(i).cloned().ok_or_else(|| format!("`nth` index {i} out of range")),
                _ => Err("`nth` expects a list".into()),
            }
        }
        "concat" => {
            let mut out = Vec::new();
            for v in a {
                match v {
                    Value::List(l) => out.extend(l.iter().cloned()),
                    other => out.push(other.clone()),
                }
            }
            Ok(Value::List(out))
        }
        "range" => {
            need(a, 2, name)?;
            let start = fnum(0)?;
            let end = fnum(1)?;
            let step = if a.len() >= 3 { fnum(2)? } else { 1.0 };
            if step == 0.0 {
                return Err("`range` step cannot be 0".into());
            }
            let mut out = Vec::new();
            let mut x = start;
            let mut guard = 0;
            while (step > 0.0 && x < end - 1e-6) || (step < 0.0 && x > end + 1e-6) {
                out.push(Value::Num(x));
                x += step;
                guard += 1;
                if guard > 200_000 {
                    break;
                }
            }
            Ok(Value::List(out))
        }
        "map" => {
            need(a, 2, name)?;
            let lam = match &a[0] {
                Value::Fn(l) => l.clone(),
                _ => return Err("`map` expects a function as first argument".into()),
            };
            let items = match &a[1] {
                Value::List(l) => l.clone(),
                _ => return Err("`map` expects a list as second argument".into()),
            };
            let mut out = Vec::with_capacity(items.len());
            for it in items {
                out.push(call_lambda(&lam, &[it], ctx)?);
            }
            Ok(Value::List(out))
        }

        // ---- field carriers & operators --------------------------------------
        "circle" => {
            need(a, 3, name)?;
            Ok(Value::Field(Rc::new(F::circle(V2::new(fnum(0)?, fnum(1)?), fnum(2)?))))
        }
        "ellipse" => {
            need(a, 5, name)?;
            Ok(Value::Field(Rc::new(F::ellipse(
                V2::new(fnum(0)?, fnum(1)?), fnum(2)?, fnum(3)?, fnum(4)?.to_radians(),
            ))))
        }
        "capsule" => {
            need(a, 5, name)?;
            Ok(Value::Field(Rc::new(F::capsule(
                V2::new(fnum(0)?, fnum(1)?), V2::new(fnum(2)?, fnum(3)?), fnum(4)?,
            ))))
        }
        "taper" => {
            need(a, 6, name)?;
            Ok(Value::Field(Rc::new(F::taper(
                V2::new(fnum(0)?, fnum(1)?), V2::new(fnum(2)?, fnum(3)?), fnum(4)?, fnum(5)?,
            ))))
        }
        "rect" => {
            need(a, 4, name)?;
            Ok(Value::Field(Rc::new(F::rect(fnum(0)?, fnum(1)?, fnum(2)?, fnum(3)?))))
        }
        "poly" => {
            let nums = nums_from(a)?;
            if nums.len() % 2 != 0 {
                return Err("`poly` needs an even number of coordinates".into());
            }
            let pts: Vec<V2> = nums.chunks(2).map(|c| V2::new(c[0], c[1])).collect();
            Ok(Value::Field(Rc::new(F::poly(pts))))
        }
        "blob" => {
            need(a, 1, name)?;
            let per = fnum(0)?.max(1.0) as usize;
            let nums = nums_from(&a[1..])?;
            if nums.len() % 2 != 0 {
                return Err("`blob` needs an even number of coordinates".into());
            }
            let ctrl: Vec<V2> = nums.chunks(2).map(|c| V2::new(c[0], c[1])).collect();
            Ok(Value::Field(Rc::new(F::poly(cr_points(&ctrl, per, true)))))
        }
        "ribbon" => {
            need(a, 2, name)?;
            let per = fnum(0)?.max(1.0) as usize;
            let k = fnum(1)?;
            let nums = nums_from(&a[2..])?;
            let ctrl = ctl3_from(&nums)?;
            Ok(Value::Field(Rc::new(ribbon(&ctrl, per, k))))
        }
        "curve-closed" => {
            need(a, 2, name)?;
            let per = fnum(0)?.max(1.0) as usize;
            let nums = nums_from(&a[1..])?;
            if nums.len() % 2 != 0 {
                return Err("`curve-closed` needs an even number of coordinates".into());
            }
            let ctrl: Vec<V2> = nums.chunks(2).map(|c| V2::new(c[0], c[1])).collect();
            Ok(Value::List(cr_points(&ctrl, per, true).into_iter().map(Value::Vec).collect()))
        }
        "curve" => {
            need(a, 1, name)?;
            let per = fnum(0)?.max(1.0) as usize;
            let nums = nums_from(&a[1..])?;
            if nums.len() % 2 != 0 {
                return Err("`curve` needs an even number of coordinates".into());
            }
            let ctrl: Vec<V2> = nums.chunks(2).map(|c| V2::new(c[0], c[1])).collect();
            Ok(Value::List(cr_points(&ctrl, per, false).into_iter().map(Value::Vec).collect()))
        }
        "union" => {
            let fs = collect_fields(a)?;
            if fs.is_empty() {
                return Err("`union` needs at least one field".into());
            }
            Ok(Value::Field(Rc::new(F::union(fs))))
        }
        "smooth" => {
            need(a, 2, name)?;
            let k = fnum(0)?;
            let fs = collect_fields(&a[1..])?;
            Ok(Value::Field(Rc::new(F::smooth(k, fs))))
        }
        "sub" => {
            need(a, 2, name)?;
            Ok(Value::Field(Rc::new(F::sub(ffield(0)?, ffield(1)?))))
        }
        "inter" => {
            need(a, 2, name)?;
            Ok(Value::Field(Rc::new(F::inter(ffield(0)?, ffield(1)?))))
        }
        "shift" => {
            need(a, 3, name)?;
            Ok(Value::Field(Rc::new(F::shift(ffield(0)?, V2::new(fnum(1)?, fnum(2)?)))))
        }
        "scale" => {
            need(a, 2, name)?;
            Ok(Value::Field(Rc::new(F::scale(ffield(0)?, fnum(1)?))))
        }
        "rotate" => {
            need(a, 4, name)?;
            let f = ffield(0)?;
            let ang = fnum(1)?.to_radians();
            let c = V2::new(fnum(2)?, fnum(3)?);
            let (s, co) = ang.sin_cos();
            // Rotate the field by -ang around c: f(c + R(-ang)(p - c)).
            let rot = F::new_map(f, move |p: V2| {
                let dx = p.x - c.x;
                let dy = p.y - c.y;
                let rx = dx * co + dy * s;
                let ry = -dx * s + dy * co;
                V2::new(c.x + rx, c.y + ry)
            });
            Ok(Value::Field(Rc::new(rot)))
        }
        "mirror-x" => {
            need(a, 2, name)?;
            let f = ffield(0)?;
            let cx = fnum(1)?;
            Ok(Value::Field(Rc::new(F::new_map(f, move |p: V2| V2::new(2.0 * cx - p.x, p.y)))))
        }

        // ---- ink: fills from zero contours ------------------------------------
        "fill" => {
            need(a, 8, name)?;
            let f = ffield(0)?;
            let color = fcol(1)?;
            let step = fnum(2)?;
            let step = if ctx.draft { (step * 2.6).max(2.4) } else { step };
            let tau = fnum(3)?;
            let b = (fnum(4)?, fnum(5)?, fnum(6)?, fnum(7)?);
            let ms = cached_marks(name, a, ctx.draft, || {
                fill_field(&f, b, step, color, Role::Flat, tau)
            });
            ctx.marks.extend(ms);
            Ok(Value::Nil)
        }
        "fill-role" => {
            need(a, 9, name)?;
            let role = as_role(a.get(0).ok_or("`fill-role` missing role")?)?;
            let f = ffield(1)?;
            let color = fcol(2)?;
            let step = fnum(3)?;
            let step = if ctx.draft { (step * 2.6).max(2.4) } else { step };
            let tau = fnum(4)?;
            let b = (fnum(5)?, fnum(6)?, fnum(7)?, fnum(8)?);
            let ms = cached_marks(name, a, ctx.draft, || {
                fill_field(&f, b, step, color, role, tau)
            });
            ctx.marks.extend(ms);
            Ok(Value::Nil)
        }

        // ---- pen: performed gestures ------------------------------------------
        // (pen width [min-ratio aspect angle drift flow soft wobble dry])
        // Returns an opaque nib value consumed by `gesture`.
        "pen" => {
            need(a, 1, name)?;
            let w = fnum(0)?.max(0.1);
            let min_ratio = if a.len() > 1 { fnum(1)? } else { 0.08 };
            let aspect = if a.len() > 2 { fnum(2)? } else { 0.9 };
            let angle = if a.len() > 3 { fnum(3)?.to_radians() } else { 0.0 };
            let drift = if a.len() > 4 { fnum(4)?.to_radians() } else { 0.0 };
            let flow = if a.len() > 5 { fnum(5)? } else { 0.95 };
            let soft = if a.len() > 6 { fnum(6)? } else { 0.75 };
            let wobble = if a.len() > 7 { fnum(7)? } else { 0.08 };
            let dry = if a.len() > 8 { fnum(8)? } else { 0.0 };
            Ok(Value::List(vec![
                Value::Sym("pen".into()),
                Value::Num(w),
                Value::Num(min_ratio),
                Value::Num(aspect),
                Value::Num(angle),
                Value::Num(drift),
                Value::Num(flow),
                Value::Num(soft),
                Value::Num(wobble),
                Value::Num(dry),
            ]))
        }
        // (gesture pen role color tau [(q t0 q0 t1 q1 ...)] pts...)
        // One performed stroke: nib + pressure envelope + trajectory.
        "gesture" => {
            need(a, 4, name)?;
            let pen = as_pen(&a[0])?;
            let role = as_role(a.get(1).ok_or("`gesture` missing role")?)?;
            let color = fcol(2)?;
            let tau = fnum(3)?;
            let (pressure, rest) = match a.get(4) {
                Some(Value::List(items))
                    if matches!(items.first(), Some(Value::Sym(s)) if s == "q") =>
                {
                    let nums = nums_from(&items[1..])?;
                    if nums.len() < 2 || nums.len() % 2 != 0 {
                        return Err("`gesture` pressure list needs (q t0 q0 t1 q1 ...)".into());
                    }
                    let knots: Vec<(f32, f32)> =
                        nums.chunks(2).map(|c| (c[0], c[1])).collect();
                    (knots, &a[5..])
                }
                _ => (crate::construct::pen::pull(), &a[4..]),
            };
            let pts = points_from(rest)?;
            if pts.len() < 2 {
                return Ok(Value::Nil);
            }
            let seed = (ctx.marks.len() as u32).wrapping_mul(2_654_435_761).wrapping_add(0x9e37);
            let path = Path::open_spline(&pts);
            ctx.marks
                .push(Mark::gesture(path, pen, pressure, color, role, tau, seed));
            Ok(Value::Nil)
        }
        // A solid filled shape (hair mass, jacket, shadow shape, colour disc).
        // `(patch role color tau pts...)` — points in page space (numbers, a
        // flat list, or a list of projected vectors).
        "patch" => {
            need(a, 4, name)?;
            let role = as_role(a.get(0).ok_or("`patch` missing role")?)?;
            let color = fcol(1)?;
            let tau = fnum(2)?;
            let pts = points_from(&a[3..])?;
            if pts.len() < 3 {
                return Ok(Value::Nil);
            }
            let mut m = Mark::fill(Path::closed_spline(&pts), color);
            m.role = role;
            m.tau = tau;
            ctx.marks.push(m);
            Ok(Value::Nil)
        }
        // `(loop cx cy rx ry)` — page points around an ellipse (last == first),
        // ready to feed to `patch` or `gesture`.
        "loop" => {
            need(a, 4, name)?;
            let (cx, cy, r) = (fnum(0)?, fnum(1)?, fnum(2)?);
            let n = (fnum(3)? as usize).clamp(3, 512);
            let mut out = Vec::with_capacity(n + 1);
            for k in 0..=n {
                let t = k as f32 / n as f32 * std::f32::consts::TAU;
                out.push(Value::Vec(V2::new(cx + r * t.cos(), cy + r * t.sin())));
            }
            Ok(Value::List(out))
        }

        // ---- ink: strokes -----------------------------------------------------
        "stroke" => {
            need(a, 6, name)?;
            let color = fcol(0)?;
            let width = fnum(1)?;
            let ti = fnum(2)?;
            let to = fnum(3)?;
            let tau = fnum(4)?;
            let pts = points_from(&a[5..])?;
            if let Some(m) = stroke(&pts, width, color, ti, to, Role::Contour, tau) {
                ctx.marks.push(m);
            }
            Ok(Value::Nil)
        }
        "stroke-role" => {
            need(a, 7, name)?;
            let role = as_role(a.get(0).ok_or("`stroke-role` missing role")?)?;
            let color = fcol(1)?;
            let width = fnum(2)?;
            let ti = fnum(3)?;
            let to = fnum(4)?;
            let tau = fnum(5)?;
            let pts = points_from(&a[6..])?;
            if let Some(m) = stroke(&pts, width, color, ti, to, role, tau) {
                ctx.marks.push(m);
            }
            Ok(Value::Nil)
        }
        "stroke-closed" => {
            need(a, 3, name)?;
            let color = fcol(0)?;
            let width = fnum(1)?;
            let tau = fnum(2)?;
            let pts = points_from(&a[3..])?;
            if let Some(m) = stroke_closed(&pts, width, color, Role::Contour, tau) {
                ctx.marks.push(m);
            }
            Ok(Value::Nil)
        }
        "stroke-closed-role" => {
            need(a, 4, name)?;
            let role = as_role(a.get(0).ok_or("`stroke-closed-role` missing role")?)?;
            let color = fcol(1)?;
            let width = fnum(2)?;
            let tau = fnum(3)?;
            let pts = points_from(&a[4..])?;
            if let Some(m) = stroke_closed(&pts, width, color, role, tau) {
                ctx.marks.push(m);
            }
            Ok(Value::Nil)
        }
        "fill-shape" => {
            need(a, 2, name)?;
            let color = fcol(0)?;
            let tau = fnum(1)?;
            let pts = points_from(&a[2..])?;
            if pts.len() >= 3 {
                ctx.marks.push(
                    Mark::fill(Path::closed_spline(&pts), color).with_role(Role::Flat).with_tau(tau),
                );
            }
            Ok(Value::Nil)
        }
        "fill-poly" => {
            need(a, 2, name)?;
            let color = fcol(0)?;
            let tau = fnum(1)?;
            let pts = points_from(&a[2..])?;
            if pts.len() >= 3 {
                ctx.marks.push(
                    Mark::fill(Path::polygon(&pts), color).with_role(Role::Flat).with_tau(tau),
                );
            }
            Ok(Value::Nil)
        }
        "fill-poly-role" => {
            need(a, 3, name)?;
            let role = as_role(a.get(0).ok_or("`fill-poly-role` missing role")?)?;
            let color = fcol(1)?;
            let tau = fnum(2)?;
            let pts = points_from(&a[3..])?;
            if pts.len() >= 3 {
                ctx.marks.push(
                    Mark::fill(Path::polygon(&pts), color).with_role(role).with_tau(tau),
                );
            }
            Ok(Value::Nil)
        }
        "polyline-role" => {
            need(a, 4, name)?;
            let role = as_role(a.get(0).ok_or("`polyline-role` missing role")?)?;
            let color = fcol(1)?;
            let width = fnum(2)?;
            let tau = fnum(3)?;
            let pts = points_from(&a[4..])?;
            if pts.len() >= 2 {
                let mut path = Path::new();
                for w in pts.windows(2) {
                    path.push(Segment::Line { from: w[0], to: w[1] });
                }
                ctx.marks.push(
                    Mark::contour(path, width, color).with_role(role).with_tau(tau),
                );
            }
            Ok(Value::Nil)
        }
        "fill-shape-role" => {
            need(a, 3, name)?;
            let role = as_role(a.get(0).ok_or("`fill-shape-role` missing role")?)?;
            let color = fcol(1)?;
            let tau = fnum(2)?;
            let pts = points_from(&a[3..])?;
            if pts.len() >= 3 {
                ctx.marks.push(
                    Mark::fill(Path::closed_spline(&pts), color).with_role(role).with_tau(tau),
                );
            }
            Ok(Value::Nil)
        }

        // ---- ink: field-derived line work -----------------------------------
        "contour-ink" => {
            need(a, 10, name)?;
            let f = ffield(0)?;
            let b = (fnum(1)?, fnum(2)?, fnum(3)?, fnum(4)?);
            let step = fnum(5)?;
            let color = fcol(6)?;
            let width = fnum(7)?;
            let role = as_role(a.get(8).ok_or("`contour-ink` missing role")?)?;
            let tau = fnum(9)?;
            let ms = cached_marks(name, a, ctx.draft, || {
                contour_ink(&f, b, step, color, width, role, tau)
            });
            ctx.marks.extend(ms);
            Ok(Value::Nil)
        }
        "halftone-ink" => {
            need(a, 12, name)?;
            let f = ffield(0)?;
            let b = (fnum(1)?, fnum(2)?, fnum(3)?, fnum(4)?);
            let spacing = fnum(5)?;
            let angle = fnum(6)?;
            let r_max = fnum(7)?;
            let fade = fnum(8)?;
            let color = fcol(9)?;
            let role = as_role(a.get(10).ok_or("`halftone-ink` missing role")?)?;
            let tau = fnum(11)?;
            let ms = cached_marks(name, a, ctx.draft, || {
                halftone_ink(&f, b, spacing, angle, r_max, fade, color, role, tau)
            });
            ctx.marks.extend(ms);
            Ok(Value::Nil)
        }
        "hatch-ink" => {
            need(a, 11, name)?;
            let f = ffield(0)?;
            let b = (fnum(1)?, fnum(2)?, fnum(3)?, fnum(4)?);
            let angle = fnum(5)?;
            let spacing = fnum(6)?;
            let width = fnum(7)?;
            let color = fcol(8)?;
            let role = as_role(a.get(9).ok_or("`hatch-ink` missing role")?)?;
            let tau = fnum(10)?;
            let ms = cached_marks(name, a, ctx.draft, || {
                hatch_ink(&f, b, angle, spacing, width, color, role, tau)
            });
            ctx.marks.extend(ms);
            Ok(Value::Nil)
        }
        "skeleton-ink" => {
            need(a, 10, name)?;
            let f = ffield(0)?;
            let b = (fnum(1)?, fnum(2)?, fnum(3)?, fnum(4)?);
            let step = fnum(5)?;
            let color = fcol(6)?;
            let width = fnum(7)?;
            let role = as_role(a.get(8).ok_or("`skeleton-ink` missing role")?)?;
            let tau = fnum(9)?;
            let ms = cached_marks(name, a, ctx.draft, || {
                let sk = skeleton_from_field(&f, b, step);
                let mut out = Vec::new();
                for bone in &sk.bones {
                    if let Some(m) = stroke(bone, width, color, 0.18, 0.22, role, tau) {
                        out.push(m);
                    }
                }
                for (i, j) in sk.joints.iter().enumerate() {
                    out.push(disc(*j, width * 1.15, color, role, tau + 0.0015 * i as f32));
                }
                for (i, e) in sk.endpoints.iter().enumerate() {
                    out.push(disc(*e, width * 0.85, color, role, tau + 0.0015 * (i + 8) as f32));
                }
                out
            });
            ctx.marks.extend(ms);
            Ok(Value::Nil)
        }

        // ---- ink: dots, glints --------------------------------------------------
        "dot" => {
            need(a, 5, name)?;
            let c = V2::new(fnum(0)?, fnum(1)?);
            let m = disc(c, fnum(2)?, fcol(3)?, Role::Accent, fnum(4)?);
            ctx.marks.push(m);
            Ok(Value::Nil)
        }
        "glint" => {
            need(a, 6, name)?;
            let c = V2::new(fnum(0)?, fnum(1)?);
            let ms = glint(c, fnum(2)?, fnum(3)?, fcol(4)?, fnum(5)?);
            ctx.marks.extend(ms);
            Ok(Value::Nil)
        }

        // ---- ink: rim-light extraction -------------------------------------------
        "rim" => {
            need(a, 11, name)?;
            let f = ffield(0)?;
            let light = V2::new(fnum(1)?, fnum(2)?);
            let inset = fnum(3)?;
            let tau0 = fnum(4)?;
            let tauspan = fnum(5)?;
            let step = fnum(6)?;
            let b = (fnum(7)?, fnum(8)?, fnum(9)?, fnum(10)?);
            let rest = &a[11..];
            if rest.len() % 3 != 0 || rest.is_empty() {
                return Err("`rim` levels must be (min color width) triples".into());
            }
            let mut levels: Vec<(f32, Color, f32)> = Vec::new();
            for c in rest.chunks(3) {
                levels.push((as_num(&c[0])?, as_col(&c[1])?, as_num(&c[2])?));
            }
            let ms = cached_marks(name, a, ctx.draft, || {
                rim_strokes(&f, b, step, light, &levels, inset, tau0, tauspan)
            });
            ctx.marks.extend(ms);
            Ok(Value::Nil)
        }

        // ---- ink: quantizers -------------------------------------------------------
        "halftone-sphere" => {
            need(a, 13, name)?;
            let ms = halftone_sphere(
                fnum(0)?, fnum(1)?, fnum(2)?, fnum(3)?, fnum(4)?, fnum(5)?,
                fnum(6)?, fnum(7)?, fnum(8)?, fnum(9)?, fcol(10)?, fnum(11)?, fnum(12)?,
            );
            ctx.marks.extend(ms);
            Ok(Value::Nil)
        }
        "radial-hatch" => {
            need(a, 15, name)?;
            let f = ffield(0)?;
            let role = as_role(a.get(14).ok_or("`radial-hatch` missing role")?)?;
            let ms = radial_hatch(
                &f, fnum(1)?, fnum(2)?, fnum(3)?, fnum(4)?, fnum(5)?.max(0.0) as usize,
                fnum(6)?, fnum(7)?, fnum(8)?, fcol(9)?, fnum(10)?, fnum(11)?,
                fnum(12)?, fnum(13)?, role,
            );
            ctx.marks.extend(ms);
            Ok(Value::Nil)
        }

        // ---- backdrop field ----------------------------------------------------------
        "vgrad" => {
            if a.len() % 2 != 0 || a.is_empty() {
                return Err("`vgrad` needs (y color) pairs".into());
            }
            // The backdrop is a single authored gradient: a later `vgrad`
            // REPLACES the stop list. (Halos still accumulate — they're
            // independent glow layers.)
            ctx.backdrop.vstops.clear();
            for c in a.chunks(2) {
                let y = as_num(&c[0])?;
                let col = as_col(&c[1])?;
                ctx.backdrop.vstops.push((y, [col[0], col[1], col[2]]));
            }
            Ok(Value::Nil)
        }
        "halo" => {
            need(a, 5, name)?;
            let col = fcol(3)?;
            ctx.backdrop.halos.push((fnum(0)?, fnum(1)?, fnum(2)?, [col[0], col[1], col[2]], fnum(4)?));
            Ok(Value::Nil)
        }

        // ---- lens: smooth deformation with Jacobian over the marks so far ----
        // (lens cx cy rx ry sx sy [reach]) — inside the ellipse (cx cy rx ry)
        // the page is scaled by (1+sx, 1+sy) about the centre; the effect
        // eases to identity in a smoothstep ring out to `reach` × radius.
        // Applied to every mark emitted before it, so derived silhouettes,
        // fills and authored line-art stay registered and line weight follows
        // sqrt(|det J|). A zero scale is a no-op (marks stay byte-identical).
        "lens" => {
            need(a, 6, name)?;
            let reach = match a.get(6) {
                Some(v) => as_num(v)?,
                None => 1.6,
            };
            let lens = crate::construct::lens::Lens::new(
                crate::construct::V2::new(fnum(0)?, fnum(1)?),
                fnum(2)?,
                fnum(3)?,
                fnum(4)?,
                fnum(5)?,
                reach,
            );
            lens.apply_all(&mut ctx.marks);
    ctx.lens_epoch = ctx.lens_epoch.wrapping_add(1);
            Ok(Value::Nil)
        }

        // ---- form: SDF program → camera → selected curves → gestures ---------
        // (derive form yaw pitch light scale cx cy [res])
        "derive" => {
            need(a, 7, name)?;
            let form = crate::construct::derive::parse_sdf(&a[0])?;
            let cam = crate::construct::derive::Camera {
                yaw: fnum(1)?,
                pitch: fnum(2)?,
                light: fnum(3)?,
                scale: fnum(4)?,
                cx: fnum(5)?,
                cy: fnum(6)?,
                res: match a.get(7) {
                    Some(v) => {
                        let r = as_num(v)?.round().max(48.0);
                        if ctx.draft {
                            (r * 0.55).round().max(96.0) as usize
                        } else {
                            r as usize
                        }
                    }
                    None => 280,
                },
            };
            let mut hand = crate::construct::derive::Hand::default();
            if let Some(v) = a.get(8) {
                hand.do_crease = as_num(v)? > 0.5;
            }
            if let Some(v) = a.get(9) {
                hand.do_terminator = as_num(v)? > 0.5;
            }
            let fill = match a.get(10) {
                Some(Value::Col(c)) => Some(*c),
                _ => None,
            };
            let marks = cached_marks(name, a, ctx.draft, || {
                crate::construct::derive::derive_with_fill(&form, cam, &hand, fill)
            });
            ctx.marks.extend(marks);
            Ok(Value::Nil)
        }
        // (project form x y z yaw pitch scale cx cy) → page point on the form
        "project" => {
            need(a, 9, name)?;
            let form = crate::construct::derive::parse_sdf(&a[0])?;
            let cam = crate::construct::derive::Camera {
                yaw: fnum(4)?,
                pitch: fnum(5)?,
                light: 0.0,
                scale: fnum(6)?,
                cx: fnum(7)?,
                cy: fnum(8)?,
                res: 64,
            };
            let p = [fnum(1)?, fnum(2)?, fnum(3)?];
            Ok(Value::Vec(crate::construct::derive::project_point(&form, cam, p)))
        }
        // Surface-sampled projection: march along model-space -z from the front
        // at (x, y) until the form is hit, then project that point. Authored
        // line-art uses this so lids, lips and brows hug the actual relief.
        "on" => {
            need(a, 8, name)?;
            let form = crate::construct::derive::parse_sdf(&a[0])?;
            let (x, y) = (fnum(1)?, fnum(2)?);
            let cam = crate::construct::derive::Camera {
                yaw: fnum(3)?,
                pitch: fnum(4)?,
                light: 0.0,
                scale: fnum(5)?,
                cx: fnum(6)?,
                cy: fnum(7)?,
                res: 64,
            };
            let mut z = 0.9f32;
            let mut z_prev = z;
            let mut z_hit = 0.0f32;
            let mut got = false;
            while z > -1.2 {
                let d = form.eval([x, y, z]);
                if d < 0.0012 {
                    let mut hi = z_prev;
                    let mut lo = z;
                    for _ in 0..14 {
                        let mid = 0.5 * (lo + hi);
                        if form.eval([x, y, mid]) < 0.0 {
                            lo = mid;
                        } else {
                            hi = mid;
                        }
                    }
                    z_hit = 0.5 * (lo + hi);
                    got = true;
                    break;
                }
                z_prev = z;
                z -= d.max(0.004);
            }
            let zf = if got { z_hit } else { 0.0 };
            Ok(Value::Vec(crate::construct::derive::project_point(
                &form,
                cam,
                [x, y, zf],
            )))
        }

        _ => Err(format!("unknown operator `{name}`")),
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    const SRC: &str = r#"
; @param r 30 10 50
(vgrad 0.0 #ffffff 1.0 #000000)
(def pen1 (pen 5 0.2 0.7 10 2 0.95 0.6 0.03 0.01))
(patch flat #c8402f 0.1 (loop 100 100 r r))
(gesture pen1 contour #101014 0.2 (quote (q 0 0.2  0.5 1.0  1.0 0.1)) 40 40 120 80 160 60)
"#;

    #[test]
    fn ink_eval_is_deterministic() {
        let a = run_ink_with(SRC, 200.0, 200.0, &[]).expect("evaluates");
        let b = run_ink_with(SRC, 200.0, 200.0, &[]).expect("evaluates");
        assert_eq!(a.marks.len(), 2);
        assert_eq!(a.backdrop.vstops.len(), 2);
        for (x, y) in a.marks.iter().zip(b.marks.iter()) {
            assert_eq!(
                serde_json::to_string(x).unwrap(),
                serde_json::to_string(y).unwrap(),
                "Ink evaluation is deterministic"
            );
        }
    }

    #[test]
    fn ink_param_override_changes_geometry() {
        let base = run_ink_with(SRC, 200.0, 200.0, &[]).expect("evaluates");
        let over = run_ink_with(SRC, 200.0, 200.0, &[("r".to_string(), 45.0)])
            .expect("evaluates");
        assert_ne!(
            serde_json::to_string(&base.marks).unwrap(),
            serde_json::to_string(&over.marks).unwrap(),
            "a declared parameter changes the derived geometry"
        );
        // Last override wins (the app sends exactly one value per param).
        let twice = run_ink_with(
            SRC,
            200.0,
            200.0,
            &[("r".to_string(), 12.0), ("r".to_string(), 45.0)],
        )
        .expect("evaluates");
        assert_eq!(
            serde_json::to_string(&over.marks).unwrap(),
            serde_json::to_string(&twice.marks).unwrap()
        );
    }

    #[test]
    fn ink_errors_are_returned_not_panicked() {
        assert!(run_ink_with("(gesture nope 1 2)", 10.0, 10.0, &[]).is_err());
        assert!(run_ink_with("(def x (", 10.0, 10.0, &[]).is_err());
        assert!(run_ink_with("(patch flat #000000 0.1 (loop 0 0 1 1))", 10.0, 10.0, &[]).is_ok());
    }

    #[test]
    fn ink_clamps_offscreen_but_keeps_finite_geometry() {
        // Nothing in the language should produce NaN/Inf coordinates.
        let prog = run_ink_with(
            "(patch flat #000000 0.1 (loop 0 0 1 1))\n(gesture (pen 2 0.2 0.7 0 0 1 0.5 0 0) accent #000000 0.1 (quote (q 0 1 1 1)) -50 -50 250 250)",
            100.0,
            100.0,
            &[],
        )
        .expect("evaluates");
        for m in &prog.marks {
            for s in &m.path.segments {
                let pts = match s {
                    crate::construct::Segment::Line { from, to } => vec![*from, *to],
                    crate::construct::Segment::Cubic { p0, p1, p2, p3 } => vec![*p0, *p1, *p2, *p3],
                };
                for p in pts {
                    assert!(p.x.is_finite() && p.y.is_finite());
                }
            }
        }
    }

    #[test]
    fn ink_lens_builtin_scales_marks_about_its_centre() {
        let src = "; @param k 0.0 -0.2 0.2\n(patch flat #c8402f 0.1 (loop 100 100 30 30))\n(lens 100 100 60 60 k 0.0 1.6)\n";
        let base = run_ink_with(src, 200.0, 200.0, &[]).expect("evaluates");
        assert_eq!(base.marks.len(), 1);
        // k = 0 is a no-op: byte-identical to the same program without the lens.
        let plain = run_ink_with(
            "(patch flat #c8402f 0.1 (loop 100 100 30 30))",
            200.0,
            200.0,
            &[],
        )
        .expect("evaluates");
        assert_eq!(
            serde_json::to_string(&base.marks).unwrap(),
            serde_json::to_string(&plain.marks).unwrap()
        );
        // Slider k = 0.2 widens the patch 20 % about the lens centre.
        let wide =
            run_ink_with(src, 200.0, 200.0, &[("k".to_string(), 0.2)]).expect("evaluates");
        let max_x = |ms: &[crate::construct::Mark]| -> f32 {
            ms.iter()
                .flat_map(|m| m.path.segments.iter())
                .map(|s| match s {
                    crate::construct::Segment::Line { from, to } => from.x.max(to.x),
                    crate::construct::Segment::Cubic { p0, p1, p2, p3 } => {
                        p0.x.max(p1.x).max(p2.x).max(p3.x)
                    }
                })
                .fold(f32::MIN, f32::max)
        };
        let b = max_x(&base.marks) - 100.0;
        let w = max_x(&wide.marks) - 100.0;
        assert!(b > 29.0, "the patch reaches past the loop radius: {b}");
        assert!(
            (w / b - 1.2).abs() < 0.01,
            "lens k=0.2 should widen the patch by 20 %, got {} %",
            (w / b - 1.0) * 100.0
        );
        // Missing / malformed arguments are ordinary Ink errors.
        assert!(run_ink_with("(lens 100 100 60)", 200.0, 200.0, &[]).is_err());
        assert!(run_ink_with("(lens 1 2 3 4 5 6)", 200.0, 200.0, &[]).is_ok());
    }

    #[test]
    fn heavy_builtins_are_memoized_without_changing_output() {
        let src = r#"
(vgrad 0.0 #ffffff 1.0 #000000)
(fill (circle 100 100 40) #b23a2e 6.0 0.1 0 0 200 200)
(derive (list (quote sphere) 0 0 0 0.5) 0.3 0.1 0.5 1.0 100 100 140 0 0)
"#;
        let full1 = run_ink_with(src, 200.0, 200.0, &[]).expect("evaluates");
        assert!(full1.marks.len() > 2, "fill + derive emit marks");
        let full2 = run_ink_with(src, 200.0, 200.0, &[]).expect("evaluates (cached)");
        assert_eq!(
            serde_json::to_string(&full1.marks).unwrap(),
            serde_json::to_string(&full2.marks).unwrap(),
            "a cache hit returns exactly what a miss computes"
        );
        // Draft is part of the cache key: it must never reuse full-resolution marks.
        let draft = run_ink_stream(
            src,
            200.0,
            200.0,
            &[],
            &InkOpts { draft: true, cancel: None },
            &mut |_, _| {},
        )
        .expect("draft evaluates");
        assert_ne!(
            serde_json::to_string(&full1.marks).unwrap(),
            serde_json::to_string(&draft.marks).unwrap()
        );
        // Fields with closures (rotate / mirror-x) are unhashable: no cache, still correct.
        let rot = "(fill (rotate (circle 100 100 30) 20 100 100) #b23a2e 6.0 0.1 0 0 200 200)\n(fill (mirror-x (circle 40 100 20) 100) #14141a 6.0 0.2 0 0 200 200)";
        let a = run_ink_with(rot, 200.0, 200.0, &[]).expect("evaluates");
        let b = run_ink_with(rot, 200.0, 200.0, &[]).expect("evaluates");
        assert!(!a.marks.is_empty());
        assert_eq!(
            serde_json::to_string(&a.marks).unwrap(),
            serde_json::to_string(&b.marks).unwrap()
        );
    }
}

#[cfg(test)]
mod live_session_tests {
    use super::*;

    #[test]
    fn session_evaluates_one_form_at_a_time_with_env() {
        let mut s = InkSession::new(400.0, 400.0, "", &[], false);
        // Definitions persist across forms and emit no marks.
        let d = s.eval_form("(def r 20)").unwrap();
        assert_eq!(d.marks.len(), 0);
        assert_eq!(d.total, 0);
        let f = s.eval_form("(stroke-role contour #2b1710 6 0.1 0.1 0.1 (vec 10 10) (vec (+ 10 r) 100))").unwrap();
        assert_eq!(f.marks.len(), 1);
        assert_eq!(f.total, 1);
        let f2 = s.eval_form("(patch interior #c4803f 0.5 (ring 200 200 r r 0 24))").unwrap();
        assert_eq!(f2.marks.len(), 1);
        assert_eq!(f2.total, 2);
        // A failing form leaves the session intact.
        let before = s.total_marks();
        assert!(s.eval_form("(stroke-role contour #2b1710 6 0.1 0.1 0.1 (vec 1 2) (vec)").is_err());
        assert_eq!(s.total_marks(), before);
        let f3 = s.eval_form("(vgrad 0.0 #000000 1.0 #ffffff)").unwrap();
        assert!(f3.backdrop_changed);
        assert_eq!(f3.marks.len(), 0);
    }

    #[test]
    fn split_top_level_keeps_comments_and_nesting() {
        let src = "; header\n(vgrad 0.0 #000000 1.0 #ffffff)\n; guide\n(stroke-role\n  contour #2b1710 4 0.1 0.1 0.1 (vec 1 2) (vec 3 4))\n(patch flat #ff0000 0.2 (ring 5 5 3 3 0 8))(mark)\n";
        let ch = split_top_level(src);
        assert_eq!(ch.len(), 4);
        assert!(ch[0].contains("; header") && ch[0].contains("(vgrad"));
        assert!(ch[1].contains("; guide") && ch[1].contains("(stroke-role"));
        assert!(ch[2].starts_with("(patch"));
        assert_eq!(ch[3], "(mark)");
        // Round-trip: re-splitting a journal built from these chunks must be
        // stable, and leading comments must never swallow the form they
        // precede (the form must still parse).
        let rt = format!("{}\n", ch.join("\n"));
        let rt_forms = split_top_level(&rt);
        assert_eq!(rt_forms.len(), ch.len());
        assert_eq!(parse_all(&rt_forms[0]).unwrap().len(), 1);
    }
}
