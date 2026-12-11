//! Headless command-script renderer - the fast art iteration loop.
//!
//! This runs the *exact same* command layer the live MCP server uses, but
//! without linking egui/eframe. Change a JSON script, re-run, look at the PNG.
//! Build once, then re-renders are sub-second; no GUI binary is linked.
//!
//! Script format:
//! ```json
//! {
//!   "page": { "width": 1080, "height": 720 },
//!   "commands": [
//!     { "tool": "add_layer", "params": { "name": "INK" } },
//!     { "tool": "draw_composition", "params": { "layer": "INK", "ops": [ ... ] } },
//!     { "tool": "fill_polygon", "params": { "layer": "FLATS", "points": [ ... ], "fill": [ ... ] } }
//!   ]
//! }
//! ```
//! Layers may be referenced by id *or* display name; both are resolved by the
//! command layer.
//!
//! Usage:
//!   cargo run -p solemn-engine --example draw_probe -- script.json out.png [scale]

use anyhow::Result;
use serde_json::Value;
use solemn_engine::command;
use solemn_engine::document::Document;

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let script_path = args
        .next()
        .unwrap_or_else(|| "scripts/probe.json".to_string());
    let out = args.next().unwrap_or_else(|| "probe.png".to_string());
    let scale: f32 = args.next().and_then(|s| s.parse().ok()).unwrap_or(1.5);

    let text = std::fs::read_to_string(&script_path)?;
    let script: Value = serde_json::from_str(&text)?;

    let mut doc = Document::new("PROBE");
    if let Some(page) = script.get("page") {
        if let Some(w) = page.get("width").and_then(Value::as_f64) {
            doc.page.width = w as f32;
        }
        if let Some(h) = page.get("height").and_then(Value::as_f64) {
            doc.page.height = h as f32;
        }
        if let Some(bg) = page.get("background").and_then(Value::as_array) {
            let c: Vec<f32> = bg.iter().filter_map(Value::as_f64).map(|v| v as f32).collect();
            if c.len() >= 4 {
                doc.page.background = [c[0], c[1], c[2], c[3]];
            }
        }
    }

    let commands = script
        .get("commands")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    let mut ok = 0usize;
    for (i, c) in commands.iter().enumerate() {
        let tool = c.get("tool").and_then(Value::as_str).unwrap_or("");
        let params = c.get("params").cloned().unwrap_or(Value::Null);
        match command::apply(&mut doc, tool, &params) {
            Ok(result) => {
                ok += 1;
                if tool.starts_with("critique")
                    || tool.starts_with("measure")
                    || tool.starts_with("check")
                {
                    println!("[{i}] {tool} => {result}");
                }
            }
            Err(e) => eprintln!("[{i}] {tool} failed: {e}"),
        }
    }

    if let Some(parent) = std::path::Path::new(&out).parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    doc.page.export_png(&out, scale)?;
    println!(
        "draw_probe: {}/{} commands ok, {} layers, wrote {out} @ {scale}x",
        ok,
        commands.len(),
        doc.page.layers.len()
    );
    Ok(())
}
