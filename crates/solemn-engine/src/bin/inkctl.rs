//! inkctl — command-line client for Solemn4D's live Ink session.
//!
//! Talks to the running app over the existing HTTP server (default port
//! 7331, override with SOLEMN_PORT) and issues synchronous `ink_*` ops.
//!
//!   inkctl ping
//!   inkctl state
//!   inkctl forms
//!   inkctl append "<form>"            (or `-` to read one form from stdin)
//!   inkctl replace <id> "<form>"      (or `-`)
//!   inkctl erase <form-id>
//!   inkctl erase --mark <index>
//!   inkctl undo | redo | clear
//!   inkctl stream <file.ink> [--from N] [--to N] [--delay MS] [--quiet]
//!   inkctl raw <tool> <json-args>

use solemn_engine::construct::fieldlang::Backdrop;
use solemn_engine::construct::inklang::{run_ink_stream, split_top_level, InkOpts};
use solemn_engine::construct::raster::rasterize_mark_into;
use solemn_engine::construct::Role;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

/// Headless render of the live dialect (construct::inklang): the fast
/// validation loop for authored art, no app required.
fn render_cmd(args: &[String]) -> Result<serde_json::Value, String> {
    let (Some(file), Some(out)) = (args.get(1), args.get(2)) else {
        return Err("render needs <in.ink> <out.png> [w] [h] [param=value ...]".into());
    };
    let src = std::fs::read_to_string(file).map_err(|e| format!("read {file}: {e}"))?;
    let w: f32 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(1190.0);
    let h: f32 = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(1400.0);
    let mut overrides: Vec<(String, f32)> = Vec::new();
    for a in args.iter().skip(5) {
        if let Some((k, v)) = a.split_once('=') {
            if let Ok(v) = v.parse::<f32>() {
                overrides.push((k.to_string(), v));
            }
        }
    }
    let t0 = Instant::now();
    let prog = run_ink_stream(
        &src,
        w,
        h,
        &overrides,
        &InkOpts { draft: false, cancel: None },
        &mut |_, _| {},
    )
    .map_err(|e| format!("eval: {e}"))?;
    let eval_ms = t0.elapsed().as_secs_f64() * 1e3;
    let mut img = image::RgbaImage::new(w as u32, h as u32);
    let bd: Backdrop = prog.backdrop;
    bd.paint(&mut img, 1.0, w, h, 1.0, 1.0);
    fn role_idx(r: &Role) -> usize {
        match r {
            Role::Flat => 0,
            Role::Construction => 1,
            Role::Hatch => 2,
            Role::Interior => 3,
            Role::Contour => 4,
            Role::Accent => 5,
        }
    }
    let mut drawn = 0usize;
    for l in 0..6 {
        for m in prog.marks.iter().filter(|m| role_idx(&m.role) == l) {
            rasterize_mark_into(m, &mut img);
            drawn += 1;
        }
    }
    img.save(out).map_err(|e| format!("save {out}: {e}"))?;
    Ok(serde_json::json!({
        "ok": true,
        "marks": prog.marks.len(),
        "drawn": drawn,
        "eval_ms": (eval_ms * 100.0).round() / 100.0,
        "out": out,
        "w": w,
        "h": h,
        "overrides": overrides.iter().map(|(k, v)| (k.clone(), *v)).collect::<std::collections::BTreeMap<_, _>>(),
    }))
}

fn port() -> u16 {
    std::env::var("SOLEMN_PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(7331)
}

fn post(tool: &str, args: serde_json::Value) -> Result<serde_json::Value, String> {
    let body = serde_json::to_string(&serde_json::json!({"tool": tool, "params": args}))
        .map_err(|e| e.to_string())?;
    let host = format!("127.0.0.1:{}", port());
    let mut stream = TcpStream::connect(&host).map_err(|e| format!("connect {host}: {e}"))?;
    stream
        .set_read_timeout(Some(Duration::from_secs(30)))
        .ok();
    let req = format!(
        "POST /command HTTP/1.1\r\nHost: {host}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    );
    stream
        .write_all(req.as_bytes())
        .map_err(|e| format!("write: {e}"))?;
    let mut resp = Vec::new();
    stream
        .read_to_end(&mut resp)
        .map_err(|e| format!("read: {e}"))?;
    let text = String::from_utf8_lossy(&resp);
    let (_, payload) = text
        .split_once("\r\n\r\n")
        .ok_or_else(|| "malformed HTTP response".to_string())?;
    serde_json::from_str(payload.trim()).map_err(|e| format!("bad json: {e}: {payload}"))
}

fn read_arg(s: &str) -> Result<String, String> {
    if s == "-" {
        let mut buf = String::new();
        std::io::stdin()
            .read_to_string(&mut buf)
            .map_err(|e| e.to_string())?;
        Ok(buf.trim().to_string())
    } else {
        Ok(s.to_string())
    }
}

fn print_result(v: &serde_json::Value, quiet: bool) {
    let ok = v.get("ok").and_then(|x| x.as_bool()).unwrap_or(false);
    if quiet && ok {
        if let (Some(id), Some(added), Some(total), Some(us)) = (
            v.get("id").and_then(|x| x.as_u64()),
            v.get("added").and_then(|x| x.as_u64()),
            v.get("total").and_then(|x| x.as_u64()),
            v.get("total_us").and_then(|x| x.as_u64()),
        ) {
            println!("F{id} +{added} total={total} {:.2}ms", us as f64 / 1000.0);
            return;
        }
    }
    println!(
        "{}",
        serde_json::to_string_pretty(v).unwrap_or_else(|_| v.to_string())
    );
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("usage: inkctl <ping|state|forms|append|replace|erase|undo|redo|clear|stream|raw> ...");
        std::process::exit(2);
    }
    let cmd = args[0].as_str();
    let outcome: Result<serde_json::Value, String> = match cmd {
        "ping" => post("ink_ping", serde_json::json!({})),
        "state" => post("ink_state", serde_json::json!({})),
        "forms" => post("ink_forms", serde_json::json!({})),
        "append" => match args.get(1) {
            Some(src) => read_arg(src).and_then(|form| post("ink_append", serde_json::json!({"form": form}))),
            None => Err("append needs a form".into()),
        },
        "replace" => match (args.get(1), args.get(2)) {
            (Some(id), Some(src)) => id
                .parse::<u64>()
                .map_err(|_| "replace needs numeric id".to_string())
                .and_then(|id| {
                    read_arg(src).and_then(|form| {
                        post("ink_replace", serde_json::json!({"id": id, "form": form}))
                    })
                }),
            _ => Err("replace needs <id> <form>".into()),
        },
        "erase" => {
            if args.get(1).map(|s| s.as_str()) == Some("--mark") {
                match args.get(2).and_then(|s| s.parse::<u64>().ok()) {
                    Some(i) => post("ink_erase", serde_json::json!({"mark": i})),
                    None => Err("erase --mark needs an index".into()),
                }
            } else {
                match args.get(1).and_then(|s| s.parse::<u64>().ok()) {
                    Some(id) => post("ink_erase", serde_json::json!({"id": id})),
                    None => Err("erase needs a form id or --mark <index>".into()),
                }
            }
        }
        "undo" => post("ink_undo", serde_json::json!({})),
        "redo" => post("ink_redo", serde_json::json!({})),
        "clear" => post("ink_clear", serde_json::json!({})),
        "export" => {
            let path = args.get(1).map(|s| s.as_str());
            post("ink_export", serde_json::json!({"path": path}))
        }
        "raw" => match args.get(1) {
            Some(tool) => {
                let a: serde_json::Value = args
                    .get(2)
                    .and_then(|s| serde_json::from_str(s).ok())
                    .unwrap_or_else(|| serde_json::json!({}));
                post(tool, a)
            }
            None => Err("raw needs a tool name".into()),
        },
        // Headless render of the live dialect (construct::inklang).
        //   inkctl render <in.ink> <out.png> [w] [h] [param=value ...]
        "render" => render_cmd(&args),
        "stream" => {
            let Some(path) = args.get(1) else {
                eprintln!("stream needs a file");
                std::process::exit(2);
            };
            let text = match std::fs::read_to_string(path) {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("read {path}: {e}");
                    std::process::exit(1);
                }
            };
            let forms = split_top_level(&text);
            let mut from = 0usize;
            let mut to = usize::MAX;
            let mut delay = 0u64;
            let mut quiet = false;
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "--from" if i + 1 < args.len() => {
                        from = args[i + 1].parse().unwrap_or(0);
                        i += 1;
                    }
                    "--to" if i + 1 < args.len() => {
                        to = args[i + 1].parse().unwrap_or(usize::MAX);
                        i += 1;
                    }
                    "--delay" if i + 1 < args.len() => {
                        delay = args[i + 1].parse().unwrap_or(0);
                        i += 1;
                    }
                    "--quiet" => quiet = true,
                    _ => {}
                }
                i += 1;
            }
            let start = Instant::now();
            let mut sent = 0usize;
            let mut marks = 0u64;
            let mut op_ms = 0.0f64;
            let mut max_op_ms = 0.0f64;
            let mut fail = false;
            for (n, form) in forms.iter().enumerate() {
                if n < from || n >= to {
                    continue;
                }
                let t0 = Instant::now();
                match post("ink_append", serde_json::json!({"form": form})) {
                    Ok(v) if v.get("ok").and_then(|x| x.as_bool()) == Some(true) => {
                        sent += 1;
                        let added = v.get("added").and_then(|x| x.as_u64()).unwrap_or(0);
                        let id = v.get("id").and_then(|x| x.as_u64()).unwrap_or(0);
                        let total = v.get("total").and_then(|x| x.as_u64()).unwrap_or(0);
                        let op_us = v.get("total_us").and_then(|x| x.as_u64()).unwrap_or(0) as f64 / 1000.0;
                        marks += added;
                        op_ms += op_us;
                        if op_us > max_op_ms {
                            max_op_ms = op_us;
                        }
                        let wall = t0.elapsed().as_secs_f64() * 1000.0;
                        println!(
                            "#{:<4} F{:<4} +{:<3} total={:<4} op={:>6.2}ms wall={:>5.1}ms{}",
                            n,
                            id,
                            added,
                            total,
                            op_us,
                            wall,
                            if quiet { "" } else { "" }
                        );
                    }
                    Ok(v) => {
                        eprintln!("#{n} FAILED: {v}");
                        fail = true;
                        break;
                    }
                    Err(e) => {
                        eprintln!("#{n} ERROR: {e}");
                        fail = true;
                        break;
                    }
                }
                if delay > 0 {
                    std::thread::sleep(Duration::from_millis(delay));
                }
            }
            let wall = start.elapsed().as_secs_f64();
            println!(
                "stream done: {sent} forms, {marks} marks in {:.2}s wall; op avg {:.2}ms max {:.2}ms",
                wall,
                if sent > 0 { op_ms / sent as f64 } else { 0.0 },
                max_op_ms
            );
            if fail {
                std::process::exit(1);
            }
            std::process::exit(0);
        }
        other => Err(format!("unknown command {other}")),
    };
    match outcome {
        Ok(v) => {
            let ok = v.get("ok").and_then(|x| x.as_bool()).unwrap_or(false);
            print_result(&v, cmd == "append");
            if !ok {
                std::process::exit(1);
            }
        }
        Err(e) => {
            eprintln!("inkctl: {e}");
            std::process::exit(1);
        }
    }
}
