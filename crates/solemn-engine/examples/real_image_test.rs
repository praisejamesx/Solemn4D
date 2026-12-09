//! Headless real-image stress test.
//!
//! Runs every image in a folder through the *real* Solemn4D pipeline:
//!   load → normalize (downscale + alpha composite) → binarize → contour →
//!   RDP simplify → shape-detect → Document → component grouping →
//!   senses report → each style preset → rasterized comparison PNG.
//!
//! This proves the pipeline responds to arbitrary input rather than a
//! hardcoded demo. It prints objective numbers (mark counts, bounding boxes,
//! ink coverage) and writes one rendered PNG per style so results can be
//! visually compared against the source.
//!
//!   cargo run -p solemn-engine --example real_image_test -- <folder> [out_dir]
//!
//! Defaults: folder = C:\Users\PRAISE\Downloads\Solemn4D_demo
//!           out    = <folder>\redraw_out

use std::path::{Path, PathBuf};

use solemn_engine::comic::{Layer, Page};
use solemn_engine::kernel::{compile_ops, Document};
use solemn_engine::vectorize::{
    apply_style_preset, gray_image_to_ops, gray_to_edge_sketch_ops, gray_to_sketch_ops,
    load_gray_normalized, median_luma, ops_to_document, StylePreset, DEFAULT_MAX_DIM,
};

fn main() {
    let folder = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "C:\\Users\\PRAISE\\Downloads\\Solemn4D_demo".to_string());
    let out_dir = std::env::args()
        .nth(2)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(&folder).join("redraw_out"));

    std::fs::create_dir_all(&out_dir).expect("create out dir");

    let font = solemn_engine::font::FontContext::new();

    let mut entries: Vec<PathBuf> = std::fs::read_dir(&folder)
        .unwrap_or_else(|e| panic!("cannot read folder {folder}: {e}"))
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            matches!(
                p.extension().and_then(|s| s.to_str()).map(|s| s.to_ascii_lowercase()),
                Some(ref e) if e == "png" || e == "jpg" || e == "jpeg" || e == "webp" || e == "bmp" || e == "gif"
            )
        })
        .collect();
    entries.sort();
    if entries.is_empty() {
        eprintln!("No images found in {folder}");
        return;
    }

    println!("=== SOLEMN4D REAL-IMAGE PIPELINE TEST ===");
    println!("input folder : {folder}");
    println!("output dir   : {}", out_dir.display());
    println!("images       : {}", entries.len());
    println!("max dim      : {DEFAULT_MAX_DIM}px\n");

    // Threshold sweep proves the output tracks the input, not a fixed result.
    let thresholds = [100u8, 128, 160, 200];

    for path in &entries {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        println!("──────────────────────────────────────────────────────────");
        println!("IMAGE: {name}");

        let gray = match load_gray_normalized(path.to_str().unwrap(), DEFAULT_MAX_DIM) {
            Ok(g) => g,
            Err(e) => {
                println!("  SKIP: {e}");
                continue;
            }
        };
        let (w, h) = gray.dimensions();
        let med = median_luma(&gray);
        let polarity = if med < 100 {
            format!(" | median {med} → auto-inverted (bright-on-dark)")
        } else {
            format!(" | median {med}")
        };
        println!("  normalized  : {w}x{h} (alpha composited over white{polarity})");

        // Sensitivity sweep.
        print!("  threshold → marks :");
        for t in thresholds {
            let ops = gray_image_to_ops(&gray, t, 2.0);
            print!("  {t}:{}", ops.len());
        }
        println!();

        // Primary extraction.
        let threshold = 128u8;
        let epsilon = 2.0f32;
        let ops = gray_image_to_ops(&gray, threshold, epsilon);
        let mut doc = Document::new();
        let id_map = ops_to_document(&mut doc, ops.clone(), Some("extracted"))
            .expect("apply extracted ops");
        let comp_count = doc.group_by_proximity(25.0, "extracted");

        let report = doc.senses_report();
        println!(
            "  marks       : {} (threshold {threshold}) | ~strokes {}",
            report.total_marks, report.total_strokes_estimate
        );
        println!("  components  : {comp_count}");
        for lr in &report.layers {
            let bbox = lr.bbox.map_or("[none]".to_string(), |b| {
                format!(
                    "[{:.0},{:.0}]..[{:.0},{:.0}]",
                    b[0][0], b[0][1], b[1][0], b[1][1]
                )
            });
            println!(
                "  layer '{}': {} marks, bbox {}, ink≈{:.0}",
                lr.name, lr.mark_count, bbox, lr.ink_coverage_estimate
            );
        }

        // Render every style preset from the same geometry.
        let presets = [
            ("manga_ink", StylePreset::MangaInk),
            ("pencil_sketch", StylePreset::PencilSketch),
            ("technical_blueprint", StylePreset::TechnicalBlueprint),
            ("screentone", StylePreset::Screentone),
            ("marker_rough", StylePreset::MarkerRough),
        ];
        let stem = Path::new(&name)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("image");
        for (label, preset) in presets {
            let mut strokes = Vec::new();
            for op in &ops {
                let styled = apply_style_preset(op, preset);
                strokes.extend(compile_ops(std::slice::from_ref(&styled)));
            }
            let stroke_count = strokes.len();
            let mut page = Page::new(w as f32, h as f32);
            page.layers = vec![Layer::new("styled", "Styled")];
            page.layers[0].strokes = strokes;
            let img = solemn_engine::render_png::render_page(&page, &font, 1.0);
            let out_file = out_dir.join(format!("{stem}__{label}.png"));
            img.save(&out_file).expect("write render png");
            println!("  redraw {label:<20} → {stroke_count} strokes → {}", out_file.file_name().unwrap().to_string_lossy());
        }

        // ── Skeleton line-art tracing (ordered centerlines) ─────────────
        let sketch_modes = [
            ("ink", gray_to_sketch_ops(&gray, 128, 1.2)),
            ("edges", gray_to_edge_sketch_ops(&gray, 40, 1.2)),
        ];
        for (mode_label, sops) in &sketch_modes {
            println!("  sketch {mode_label:<6}: {} marks", sops.len());
            for (style_label, preset) in [
                ("manga_ink", StylePreset::MangaInk),
                ("pencil_sketch", StylePreset::PencilSketch),
            ] {
                let mut strokes = Vec::new();
                for op in sops {
                    let styled = apply_style_preset(op, preset);
                    strokes.extend(compile_ops(std::slice::from_ref(&styled)));
                }
                let stroke_count = strokes.len();
                let mut page = Page::new(w as f32, h as f32);
                page.layers = vec![Layer::new("styled", "Styled")];
                page.layers[0].strokes = strokes;
                let img = solemn_engine::render_png::render_page(&page, &font, 1.0);
                let out_file = out_dir.join(format!(
                    "{stem}__sketch_{mode_label}_{style_label}.png"
                ));
                img.save(&out_file).expect("write sketch render png");
                println!(
                    "  redraw sketch_{mode_label}_{style_label:<14} → {stroke_count} strokes"
                );
            }
        }

        // Save + reload roundtrip.
        let solemn = out_dir.join(format!("{stem}.solemn"));
        doc.save(solemn.to_str().unwrap()).expect("save solemn");
        let loaded = Document::load(solemn.to_str().unwrap()).expect("load solemn");
        assert_eq!(loaded.marks.len(), doc.marks.len(), "roundtrip mark count");
        println!(
            "  .solemn     : {} marks → {} marks on reload (match) | map={}",
            doc.marks.len(),
            loaded.marks.len(),
            id_map.len()
        );
    }

    println!("\n──────────────────────────────────────────────────────────");
    println!("DONE. Open {} to compare source vs. redraws.", out_dir.display());
}
