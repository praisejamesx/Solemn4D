//! Headless image → vector demo.
//!
//! Generates a synthetic technical drawing (bridge truss + circle + rectangle),
//! saves it as PNG, then vectorizes it back into kernel Ops and reports the
//! senses feedback. This proves the image → vector → editable document pipeline.
//!
//!   cargo run -p solemn-engine --example image_vectorize -- out.png

use image::{ImageBuffer, Luma};
use solemn_engine::kernel::Document;
use solemn_engine::vectorize::{image_to_document, image_to_ops};

fn main() {
    let out_png = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "image_vectorize_test.png".to_string());

    // ── Step 1: Generate a synthetic technical drawing ─────────────────
    // Bridge truss: two vertical towers, horizontal deck, diagonal bracing
    let w = 200;
    let h = 150;
    let mut img = ImageBuffer::from_pixel(w, h, Luma([255u8]));

    fn draw_line(img: &mut ImageBuffer<Luma<u8>, Vec<u8>>, w: u32, h: u32, x0: i32, y0: i32, x1: i32, y1: i32) {
    let dx = (x1 - x0).abs();
    let dy = (y1 - y0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx as i32 - dy as i32;
    let mut x = x0;
    let mut y = y0;
    loop {
        if x >= 0 && x < w as i32 && y >= 0 && y < h as i32 {
            img.put_pixel(x as u32, y as u32, Luma([0u8]));
        }
        if x == x1 && y == y1 { break; }
        let e2 = 2 * err;
        if e2 > -dy { err -= dy; x += sx; }
        if e2 < dx { err += dx; y += sy; }
    }
}

    // Towers
    draw_line(&mut img, w, h, 40, 30, 40, 120);   // left tower
    draw_line(&mut img, w, h, 160, 30, 160, 120); // right tower
    // Deck
    draw_line(&mut img, w, h, 40, 120, 160, 120);
    // Diagonal bracing
    draw_line(&mut img, w, h, 40, 120, 100, 30);
    draw_line(&mut img, w, h, 100, 30, 160, 120);
    draw_line(&mut img, w, h, 40, 75, 100, 30);
    draw_line(&mut img, w, h, 100, 30, 160, 75);
    // Circle (load test weight)
    for angle in 0..360 {
        let a = angle as f32 * std::f32::consts::TAU / 360.0;
        let x = 100.0 + 12.0 * a.cos();
        let y = 120.0 + 12.0 * a.sin();
        if x >= 0.0 && x < w as f32 && y >= 0.0 && y < h as f32 {
            img.put_pixel(x.round() as u32, y.round() as u32, Luma([0u8]));
        }
    }
    // Rectangle (support base)
    for x in 35..45 {
        img.put_pixel(x, 120, Luma([0u8]));
        img.put_pixel(x, 130, Luma([0u8]));
    }
    for y in 120..131 {
        img.put_pixel(35, y, Luma([0u8]));
        img.put_pixel(44, y, Luma([0u8]));
    }
    for x in 155..165 {
        img.put_pixel(x, 120, Luma([0u8]));
        img.put_pixel(x, 130, Luma([0u8]));
    }
    for y in 120..131 {
        img.put_pixel(155, y, Luma([0u8]));
        img.put_pixel(164, y, Luma([0u8]));
    }

    img.save(&out_png).expect("save test png");
    println!("Generated test image: {out_png} ({w}x{h})");

    // ── Step 2: Vectorize the image → kernel Ops ──────────────────────
    let mut doc = Document::new();
    let id_map = image_to_document(&out_png, &mut doc, 128, 2.0, Some("bridge")).expect("vectorize");

    // ── Step 3: Report senses feedback ────────────────────────────────
    let report = doc.senses_report();
    println!("\n=== IMAGE → VECTOR RESULTS ===");
    println!("Image path : {out_png}");
    println!("Marks      : {}", report.total_marks);
    println!("Strokes≈   : {}", report.total_strokes_estimate);
    println!("Layers     : {}", report.layers.len());
    for lr in &report.layers {
        let bbox = lr.bbox.map_or("[none]".to_string(), |b| format!("[{:.0},{:.0},{:.0},{:.0}]", b[0][0], b[0][1], b[1][0], b[1][1]));
        println!("  layer '{}': {} marks, bbox {}, ink≈{:.0}px", lr.name, lr.mark_count, bbox, lr.ink_coverage_estimate);
    }
    if !report.overlaps.is_empty() {
        println!("Overlaps   : {} mark pairs intersect", report.overlaps.len());
    }
    if !report.constraint_violations.is_empty() {
        for v in &report.constraint_violations {
            println!("Violation  : {v}");
        }
    }

    // ── Step 4: Save as .solemn ───────────────────────────────────────
    let solemn_path = "C:\\Users\\PRAISE\\AppData\\Local\\Temp\\opencode\\image_vectorize.solemn";
    doc.save(solemn_path).expect("save .solemn");
    println!("\nSaved .solemn: {solemn_path}");

    // ── Step 5: Reload and verify roundtrip ───────────────────────────
    let loaded = Document::load(solemn_path).expect("load .solemn");
    assert_eq!(loaded.marks.len(), doc.marks.len());
    println!("Roundtrip  : loaded document has {} marks (matches)", loaded.marks.len());

    println!("\nPipeline verified: image → vector Ops → Document → .solemn → reload");
}
