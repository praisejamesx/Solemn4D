//! Kernel-driven demo page.
//!
//! Everything here goes through the public command layer or the document API,
//! exactly as an external agent would drive it. The page is a six-panel
//! "night shift" sequence: city, masked close-up, full figure, impact, swing
//! and rooftop title. Construction layers are left visible so the generative
//! skeleton underneath the ink can be inspected.

use serde_json::{json, Value};
use solemn_engine::command;
use solemn_engine::document::Document;

const INK: [f32; 4] = [0.067, 0.086, 0.118, 1.0];
const RED: [f32; 4] = [0.847, 0.141, 0.141, 1.0];
const PAPER: [f32; 4] = [0.996, 0.988, 0.972, 1.0];
const DUSK: [f32; 4] = [0.106, 0.129, 0.176, 1.0];
const DUSK_2: [f32; 4] = [0.153, 0.180, 0.235, 1.0];
const WINDOW: [f32; 4] = [0.980, 0.760, 0.330, 1.0];
const RIM: [f32; 4] = [0.910, 0.290, 0.220, 1.0];
const BLUE: [f32; 4] = [0.105, 0.165, 0.345, 1.0];
const GREY: [f32; 4] = [0.360, 0.390, 0.430, 1.0];

fn push(doc: &mut Document, ok: &mut usize, name: &str, args: Value) {
    if let Err(err) = command::apply(doc, name, &args) {
        eprintln!("demo command {name} failed: {err}");
    } else {
        *ok += 1;
    }
}

fn comp(doc: &mut Document, ok: &mut usize, layer: &str, ops: Vec<Value>) {
    push(
        doc,
        ok,
        "draw_composition",
        json!({ "layer": layer, "ops": ops }),
    );
}

fn line(from: [f32; 2], to: [f32; 2], color: [f32; 4], width: f32) -> Value {
    json!({"op":"line","from":from,"to":to,"color":color,"width":width})
}

fn bezier(p0: [f32; 2], p1: [f32; 2], p2: [f32; 2], p3: [f32; 2], color: [f32; 4], width: f32) -> Value {
    json!({"op":"bezier","p0":p0,"p1":p1,"p2":p2,"p3":p3,"color":color,"width":width})
}

fn poly(points: Vec<[f32; 2]>, closed: bool, color: [f32; 4], width: f32) -> Value {
    json!({"op":"polyline","points":points,"closed":closed,"color":color,"width":width,"smooth":true})
}

fn hatch(polygon: Vec<[f32; 2]>, angle: f32, spacing: f32, color: [f32; 4], width: f32, cross: bool) -> Value {
    json!({"op":"hatch","polygon":polygon,"angle":angle,"spacing":spacing,"color":color,"width":width,"jitter":0.5,"cross":cross})
}

fn burst(center: [f32; 2], inner: f32, outer: f32, rays: usize, color: [f32; 4], width: f32) -> Value {
    json!({"op":"burst","center":center,"inner":inner,"outer":outer,"rays":rays,"color":color,"width":width,"jitter":0.55})
}

fn figure(x: f32, y: f32, height: f32, pose: &str, construction: bool, ink: bool, color: [f32; 4]) -> Value {
    json!({"op":"figure","x":x,"y":y,"height":height,"pose":pose,"construction":construction,"ink":ink,"color":color})
}

fn flats_figure(
    x: f32,
    y: f32,
    height: f32,
    pose: &str,
    color: [f32; 4],
    legs: [f32; 4],
    lens: [f32; 4],
) -> Value {
    json!({"op":"figure_flats","x":x,"y":y,"height":height,"pose":pose,
           "color":color,"legs_color":legs,"lens_color":lens})
}

fn rect(doc: &mut Document, ok: &mut usize, layer: &str, x: f32, y: f32, w: f32, h: f32, fill: [f32; 4], stroke: f32) {
    push(
        doc,
        ok,
        "draw_rect",
        json!({"x":x,"y":y,"w":w,"h":h,"filled":true,"fill":fill,"color":INK,"width":stroke,"layer":layer}),
    );
}

fn disc(doc: &mut Document, ok: &mut usize, layer: &str, x: f32, y: f32, w: f32, h: f32, fill: [f32; 4]) {
    push(
        doc,
        ok,
        "draw_ellipse",
        json!({"x":x,"y":y,"w":w,"h":h,"filled":true,"fill":fill,"color":INK,"width":0.0,"layer":layer}),
    );
}

/// Build the showcase page. Returns the number of successful commands.
pub fn build_agent_demo(doc: &mut Document) -> usize {
    let mut ok = 0usize;

    doc.name = "NIGHT SHIFT // S4D".to_string();
    doc.page.width = 1080.0;
    doc.page.height = 720.0;
    doc.page.background = PAPER;
    doc.page.panels.clear();
    doc.page.bubbles.clear();
    doc.page.sound_effects.clear();
    doc.page.layers.clear();
    doc.page.active_layer = None;

    let flats = doc.add_layer(Some("FLATS".to_string()));
    let suit = doc.add_layer(Some("SUIT".to_string()));
    let tone = doc.add_layer(Some("TONE".to_string()));
    let ink = doc.add_layer(Some("INK".to_string()));
    let guide = doc.add_layer(Some("CONSTRUCTION".to_string()));
    if let Some(layer) = doc.page.layers.iter_mut().find(|l| l.id == guide) {
        layer.opacity = 0.28;
        layer.visible = false;
    }
    doc.page.active_layer = Some(ink.clone());

    // ── Six-panel cinematic grid ─────────────────────────────────────
    for (x, y, w, h) in [
        (24.0, 24.0, 620.0, 210.0),
        (654.0, 24.0, 402.0, 210.0),
        (24.0, 244.0, 300.0, 452.0),
        (334.0, 244.0, 320.0, 200.0),
        (334.0, 454.0, 320.0, 242.0),
        (664.0, 244.0, 392.0, 452.0),
    ] {
        push(
            doc,
            &mut ok,
            "add_panel",
            json!({"x":x,"y":y,"w":w,"h":h,"border":3.0,"fill":PAPER}),
        );
    }

    // ── Panel 1: establishing skyline + swing silhouette ────────────
    disc(doc, &mut ok, &flats, 540.0, 42.0, 92.0, 92.0, RED);

    let buildings = [
        (36.0, 148.0, 112.0, 226.0),
        (104.0, 112.0, 184.0, 226.0),
        (176.0, 166.0, 246.0, 226.0),
        (238.0, 92.0, 326.0, 226.0),
        (318.0, 132.0, 398.0, 226.0),
        (390.0, 74.0, 478.0, 226.0),
        (470.0, 120.0, 548.0, 226.0),
        (540.0, 156.0, 632.0, 226.0),
    ];
    for (bx, by, b2, b3) in buildings {
        rect(doc, &mut ok, &flats, bx, by, b2 - bx, b3 - by, DUSK, 0.0);
        // rim light along the lit edge
        comp(
            doc,
            &mut ok,
            &tone,
            vec![line([b2 - 2.0, by + 6.0], [b2 - 2.0, b3 - 2.0], RIM, 1.4)],
        );
    }
    // Windows and antennae, generated as one batched composition.
    let mut city: Vec<Value> = Vec::new();
    for (bi, (bx, by, b2, _)) in buildings.iter().enumerate() {
        let mut wy = by + 16.0;
        let mut row = 0;
        while wy < 214.0 {
            let mut wx = bx + 10.0;
            while wx < b2 - 10.0 {
                if (row * 3 + bi) % 4 != 0 {
                    city.push(line([wx, wy], [wx + 7.0, wy], WINDOW, 2.0));
                }
                wx += 15.0;
            }
            wy += 16.0;
            row += 1;
        }
    }
    city.push(line([280.0, 92.0], [280.0, 62.0], INK, 2.0));
    city.push(line([270.0, 72.0], [291.0, 72.0], INK, 1.4));
    city.push(line([432.0, 74.0], [432.0, 44.0], INK, 2.0));
    city.push(line([422.0, 54.0], [443.0, 54.0], INK, 1.4));
    comp(doc, &mut ok, &ink, city);

    // The swing figure and its web line.
    disc(doc, &mut ok, &flats, 237.4, 34.8, 25.2, 25.2, INK);
    comp(doc, &mut ok, &ink, vec![flats_figure(250.0, 28.0, 185.0, "swing", INK, INK, INK)]);
    comp(doc, &mut ok, &ink, vec![
        bezier([630.0, 26.0], [520.0, 34.0], [390.0, 48.0], [306.0, 41.0], INK, 1.8),
        figure(250.0, 28.0, 185.0, "swing", false, true, INK),
    ]);
    comp(doc, &mut ok, &guide, vec![figure(250.0, 28.0, 185.0, "swing", true, false, INK)]);
    push(doc, &mut ok, "add_screentone", json!({"x":220.0,"y":135.0,"w":60.0,"h":65.0,"lines_per_inch":65.0,"density":0.4,"angle":45.0,"color":INK}));
    comp(doc, &mut ok, &tone, vec![
        hatch(vec![[24.0, 196.0], [210.0, 196.0], [186.0, 230.0], [24.0, 230.0]], -32.0, 6.0, GREY, 0.9, false),
        hatch(vec![[500.0, 180.0], [640.0, 172.0], [640.0, 230.0], [470.0, 230.0]], -18.0, 7.0, GREY, 0.8, false),
    ]);
    push(doc, &mut ok, "add_bubble", json!({
        "x":38.0,"y":36.0,"w":196.0,"h":30.0,"text":"SECTOR 4 // 03:12 AM","shape":"caption"
    }));

    // ── Panel 2: masked extreme close-up ────────────────────────────
    rect(doc, &mut ok, &flats, 657.0, 27.0, 396.0, 204.0, [0.055, 0.065, 0.085, 1.0], 0.0);
    disc(doc, &mut ok, &flats, 700.0, 54.0, 180.0, 180.0, RED);
    // White lenses.
    disc(doc, &mut ok, &flats, 718.0, 122.0, 52.0, 32.0, PAPER);
    disc(doc, &mut ok, &flats, 792.0, 118.0, 52.0, 32.0, PAPER);
    let mut face: Vec<Value> = vec![
        json!({"op":"skeleton","head_only":true,"construction":false,"ink":true,
            "joints":{"head":[790.0,148.0],"neck":[790.0,228.0],"chest":[790.0,228.0],"l_shoulder":[700.0,228.0],"r_shoulder":[880.0,228.0]},
            "head_radius":82.0}),
        json!({"op":"ellipse","center":[744.0,138.0],"radius":[26.0,16.0],"color":INK,"width":3.2}),
        json!({"op":"ellipse","center":[818.0,134.0],"radius":[26.0,16.0],"color":INK,"width":3.2}),
    ];
    // Mask webbing: radials from the bridge of the nose, kept off the lenses.
    for (i, ang) in [150.0f32, 170.0, 190.0, 210.0, 330.0, 350.0, 10.0, 30.0].iter().enumerate() {
        let a = ang.to_radians();
        let ex = 790.0 + 78.0 * a.cos();
        let ey = 148.0 + 78.0 * a.sin();
        if i % 2 == 0 {
            face.push(line([790.0, 182.0], [ex, ey], INK, 1.6));
        } else {
            face.push(line([790.0, 182.0], [ex, ey], INK, 1.1));
        }
    }
    face.push(line([726.0, 182.0], [716.0, 196.0], INK, 1.8));
    face.push(line([854.0, 178.0], [866.0, 194.0], INK, 1.8));
    comp(doc, &mut ok, &ink, face);
    comp(doc, &mut ok, &guide, vec![json!({"op":"skeleton","head_only":true,"construction":true,"ink":false,
        "joints":{"head":[790.0,148.0],"neck":[790.0,228.0],"chest":[790.0,228.0],"l_shoulder":[700.0,228.0],"r_shoulder":[880.0,228.0]},"head_radius":82.0})]);
    comp(doc, &mut ok, &tone, vec![
        hatch(vec![[658.0,28.0],[718.0,28.0],[718.0,230.0],[658.0,230.0]], 70.0, 5.0, RIM, 1.0, false),
        hatch(vec![[978.0,28.0],[1052.0,28.0],[1052.0,230.0],[955.0,230.0]], -64.0, 6.0, RED, 1.0, false),
    ]);
    push(doc, &mut ok, "add_sfx", json!({"x":900.0,"y":176.0,"text":"THWIP","scale":1.45,"rotation":-9.0,"color":PAPER}));
    push(doc, &mut ok, "add_text", json!({"x":930.0,"y":58.0,"text":"FOCUS.","size":12.0,"color":RIM}));

    // ── Panel 3: full-figure hero on a rooftop ───────────────────────
    disc(doc, &mut ok, &flats, 54.0, 310.0, 240.0, 240.0, DUSK);
    comp(doc, &mut ok, &tone, vec![
        hatch(vec![[27.0,470.0],[150.0,470.0],[150.0,693.0],[27.0,693.0]], 62.0, 6.0, GREY, 0.8, false),
        hatch(vec![[300.0,540.0],[321.0,540.0],[321.0,693.0],[300.0,693.0]], 74.0, 5.0, GREY, 0.8, false),
    ]);
    disc(doc, &mut ok, &suit, 144.7, 267.8, 58.6, 58.6, RED);
    disc(doc, &mut ok, &suit, 160.2, 292.8, 11.4, 5.4, PAPER);
    disc(doc, &mut ok, &suit, 176.5, 292.8, 11.4, 5.4, PAPER);
    comp(doc, &mut ok, &suit, vec![flats_figure(174.0, 268.0, 388.0, "hero", RED, BLUE, PAPER)]);
    comp(doc, &mut ok, &ink, vec![
        figure(174.0, 268.0, 388.0, "hero", false, true, INK),
    ]);
    comp(doc, &mut ok, &guide, vec![
        figure(174.0, 268.0, 388.0, "hero", true, false, INK),
    ]);
    // Screentone shadows under the figure for volume (light from upper right).
    push(doc, &mut ok, "add_screentone", json!({"x":115.0,"y":315.0,"w":55.0,"h":130.0,"lines_per_inch":65.0,"density":0.55,"angle":45.0,"color":INK}));
    push(doc, &mut ok, "add_screentone", json!({"x":205.0,"y":315.0,"w":55.0,"h":130.0,"lines_per_inch":65.0,"density":0.55,"angle":45.0,"color":INK}));
    push(doc, &mut ok, "add_screentone", json!({"x":145.0,"y":375.0,"w":95.0,"h":55.0,"lines_per_inch":65.0,"density":0.4,"angle":45.0,"color":INK}));
    // Rooftop lip.
    rect(doc, &mut ok, &flats, 27.0, 654.0, 294.0, 39.0, INK, 0.0);
    comp(doc, &mut ok, &tone, vec![hatch(vec![[27.0,654.0],[321.0,654.0],[321.0,693.0],[27.0,693.0]], -22.0, 5.0, [0.30,0.32,0.36,1.0], 1.2, false)]);
    push(doc, &mut ok, "add_text", json!({"x":40.0,"y":280.0,"text":"01","size":18.0,"color":RIM}));

    // ── Panel 4: impact burst ────────────────────────────────────────
    disc(doc, &mut ok, &flats, 426.0, 274.0, 136.0, 136.0, RED);
    let mut impact = vec![burst([494.0, 342.0], 26.0, 92.0, 40, INK, 2.4)];
    let mut circle: Vec<[f32; 2]> = Vec::new();
    for i in 0..24 {
        let a = i as f32 * std::f32::consts::TAU / 24.0;
        circle.push([494.0 + 60.0 * a.cos(), 342.0 + 60.0 * a.sin()]);
    }
    impact.push(json!({"op":"stipple","polygon":circle,"spacing":7.5,"radius":1.5,"color":INK}));
    comp(doc, &mut ok, &ink, impact);
    comp(doc, &mut ok, &tone, vec![
        hatch(vec![[337.0,386.0],[414.0,441.0],[337.0,441.0]], 44.0, 5.5, GREY, 0.9, false),
        hatch(vec![[594.0,247.0],[651.0,247.0],[651.0,318.0],[570.0,300.0]], -28.0, 6.0, GREY, 0.8, false),
    ]);
    push(doc, &mut ok, "add_sfx", json!({"x":360.0,"y":314.0,"text":"KRAK","scale":2.35,"rotation":-7.0,"color":INK}));

    // ── Panel 5: swing across the gap ────────────────────────────────
    comp(doc, &mut ok, &tone, vec![
        hatch(vec![[334.0,604.0],[620.0,590.0],[651.0,693.0],[334.0,693.0]], -14.0, 7.0, GREY, 0.9, false),
    ]);
    let mut speed: Vec<Value> = Vec::new();
    for i in 0..11 {
        let y = 470.0 + i as f32 * 15.0;
        speed.push(line([338.0, y], [382.0 + (i % 3) as f32 * 9.0, y + 2.0], GREY, 1.1));
    }
    speed.push(bezier([654.0, 456.0], [590.0, 462.0], [540.0, 470.0], [494.0, 478.0], INK, 1.8));
    speed.push(figure(430.0, 462.0, 210.0, "swing", false, true, INK));
    disc(doc, &mut ok, &suit, 415.9, 470.0, 28.1, 28.1, RED);
    disc(doc, &mut ok, &suit, 423.4, 482.0, 5.5, 2.6, PAPER);
    disc(doc, &mut ok, &suit, 431.2, 482.0, 5.5, 2.6, PAPER);
    comp(doc, &mut ok, &suit, vec![flats_figure(430.0, 462.0, 210.0, "swing", RED, BLUE, PAPER)]);
    comp(doc, &mut ok, &ink, speed);
    comp(doc, &mut ok, &guide, vec![figure(430.0, 462.0, 210.0, "swing", true, false, INK)]);
    push(doc, &mut ok, "add_screentone", json!({"x":398.0,"y":525.0,"w":65.0,"h":60.0,"lines_per_inch":65.0,"density":0.4,"angle":45.0,"color":INK}));
    push(doc, &mut ok, "add_sfx", json!({"x":470.0,"y":642.0,"text":"WHOOOM","scale":1.25,"rotation":-6.0,"color":RIM}));

    // ── Panel 6: rooftop title ──────────────────────────────────────
    disc(doc, &mut ok, &flats, 852.0, 300.0, 204.0, 196.0, RED);
    let city2 = [
        (667.0, 560.0, 760.0, 693.0),
        (748.0, 600.0, 830.0, 693.0),
        (818.0, 540.0, 918.0, 693.0),
        (906.0, 588.0, 988.0, 693.0),
        (976.0, 548.0, 1053.0, 693.0),
    ];
    for (bx, by, b2, b3) in city2 {
        rect(doc, &mut ok, &flats, bx, by, b2 - bx, b3 - by, DUSK, 0.0);
    }
    comp(doc, &mut ok, &tone, vec![
        hatch(vec![[667.0,560.0],[1053.0,540.0],[1053.0,693.0],[667.0,693.0]], -20.0, 7.0, GREY, 0.9, false),
        hatch(vec![[667.0,247.0],[730.0,247.0],[700.0,380.0],[667.0,360.0]], 58.0, 6.0, GREY, 0.8, false),
    ]);
    disc(doc, &mut ok, &suit, 753.5, 299.8, 52.9, 52.9, RED);
    disc(doc, &mut ok, &suit, 767.5, 322.3, 10.3, 4.9, PAPER);
    disc(doc, &mut ok, &suit, 782.2, 322.3, 10.3, 4.9, PAPER);
    comp(doc, &mut ok, &suit, vec![flats_figure(780.0, 300.0, 350.0, "hero", RED, BLUE, PAPER)]);
    comp(doc, &mut ok, &ink, vec![
        figure(780.0, 300.0, 350.0, "hero", false, true, INK),
    ]);
    comp(doc, &mut ok, &guide, vec![figure(780.0, 300.0, 350.0, "hero", true, false, INK)]);
    // Screentone shadows under the figure for volume (light from upper right).
    push(doc, &mut ok, "add_screentone", json!({"x":735.0,"y":335.0,"w":55.0,"h":100.0,"lines_per_inch":65.0,"density":0.55,"angle":45.0,"color":INK}));
    push(doc, &mut ok, "add_screentone", json!({"x":815.0,"y":335.0,"w":55.0,"h":100.0,"lines_per_inch":65.0,"density":0.55,"angle":45.0,"color":INK}));
    push(doc, &mut ok, "add_screentone", json!({"x":755.0,"y":395.0,"w":80.0,"h":50.0,"lines_per_inch":65.0,"density":0.4,"angle":45.0,"color":INK}));
    // Rooftop platform under the figure.
    rect(doc, &mut ok, &flats, 667.0, 650.0, 386.0, 20.0, INK, 0.0);
    push(doc, &mut ok, "add_text", json!({"x":678.0,"y":280.0,"text":"THE CITY NEVER SLEEPS.","size":12.0,"color":INK}));
    push(doc, &mut ok, "add_sfx", json!({"x":900.0,"y":330.0,"text":"NIGHT","scale":1.6,"rotation":0.0,"color":INK}));
    push(doc, &mut ok, "add_sfx", json!({"x":925.0,"y":382.0,"text":"SHIFT","scale":1.6,"rotation":0.0,"color":INK}));
    comp(doc, &mut ok, &ink, vec![line([900.0, 394.0], [1042.0, 394.0], RED, 3.0)]);
    push(doc, &mut ok, "add_text", json!({"x":986.0,"y":670.0,"text":"S4D","size":20.0,"color":RED}));

    // One faint full-page registration grid, as a HUD nod.
    let mut reg: Vec<Value> = Vec::new();
    for x in (60..1080).step_by(120) {
        reg.push(line([x as f32, 24.0], [x as f32, 696.0], [0.75, 0.78, 0.82, 0.35], 0.6));
    }
    for y in (60..720).step_by(120) {
        reg.push(line([24.0, y as f32], [1056.0, y as f32], [0.75, 0.78, 0.82, 0.35], 0.6));
    }
    comp(doc, &mut ok, &guide, reg);

    doc.page.active_layer = Some(ink);
    ok
}
