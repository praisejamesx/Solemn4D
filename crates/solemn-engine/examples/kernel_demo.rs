//! Headless check for the drawing language.
//!
//! Compiles `DEMO_SCRIPT`, flattens every mark through the kernel compiler,
//! rasterizes an A4-ish page, writes a PNG and prints objective geometry +
//! coverage stats. This is the "senses" feedback we can run without a GUI.
//!
//!   cargo run -p solemn-engine --example kernel_demo -- out.png

use solemn_engine::comic::{Layer, Page};
use solemn_engine::kernel::compiler::{apply, compile, DEMO_SCRIPT};
use solemn_engine::kernel::{compile_ops, Document};

fn main() {
    let out = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "kernel_demo.png".to_string());

    let mut doc = Document::new();
    let result = compile(DEMO_SCRIPT, &doc).expect("demo compiles");
    apply(&mut doc, &result).expect("demo applies");

    let marks = doc.ordered_marks();
    let mut strokes = Vec::new();
    for m in &marks {
        strokes.extend(compile_ops(std::slice::from_ref(&m.op)));
    }

    // Bounding box of every tessellated vertex, in page units.
    let mut min = [f32::INFINITY; 2];
    let mut max = [f32::NEG_INFINITY; 2];
    let mut verts = 0usize;
    for s in &strokes {
        for p in &s.points {
            min[0] = min[0].min(p.x);
            min[1] = min[1].min(p.y);
            max[0] = max[0].max(p.x);
            max[1] = max[1].max(p.y);
            verts += 1;
        }
    }

    let mut page = Page::new(1080.0, 720.0);
    page.layers = vec![Layer::new("kernel", "Kernel")];
    page.layers[0].strokes = strokes;

    let font = solemn_engine::font::FontContext::new();
    let img = solemn_engine::render_png::render_page(&page, &font, 1.0);
    img.save(&out).expect("write png");

    // Coverage: count pixels that differ from the paper background.
    let (w, h) = img.dimensions();
    let bg = img.get_pixel(0, 0);
    let mut ink = 0u64;
    let mut bbox = [w, h, 0u32, 0u32];
    for y in 0..h {
        for x in 0..w {
            let p = img.get_pixel(x, y);
            let d = (p[0] as i32 - bg[0] as i32).abs()
                + (p[1] as i32 - bg[1] as i32).abs()
                + (p[2] as i32 - bg[2] as i32).abs();
            if d > 24 {
                ink += 1;
                bbox[0] = bbox[0].min(x);
                bbox[1] = bbox[1].min(y);
                bbox[2] = bbox[2].max(x);
                bbox[3] = bbox[3].max(y);
            }
        }
    }

    let total = (w * h) as f64;
    println!("marks      : {}", marks.len());
    println!("strokes    : {}", page.layers[0].strokes.len());
    println!("vertices   : {verts}");
    println!(
        "geom bbox  : [{:.1},{:.1}] .. [{:.1},{:.1}]",
        min[0], min[1], max[0], max[1]
    );
    println!(
        "ink bbox   : [{},{}] .. [{},{}]",
        bbox[0], bbox[1], bbox[2], bbox[3]
    );
    println!(
        "ink coverage: {} px / {:.1}% of page",
        ink,
        ink as f64 / total * 100.0
    );
    println!("png        : {out}");
}
