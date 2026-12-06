//! Validate the storyboard compiler: a two-page action beat from a purely
//! semantic spec, rendered through the editable `Page` model.
//!
//! Run with:
//!   cargo +stable-x86_64-pc-windows-gnu run -p solemn-engine --example storyboard

use solemn_engine::font::FontContext;
use solemn_engine::render_png::render_page_aa;
use solemn_engine::storyboard::demo;

fn main() -> anyhow::Result<()> {
    std::fs::create_dir_all("export")?;

    let board = demo();
    let font = FontContext::new();
    let pages = board.compile(&font);

    for (i, page) in pages.iter().enumerate() {
        let img = render_page_aa(page, &font, 1.0);
        let path = format!("export/storyboard-p{}.png", i + 1);
        img.save(&path)?;

        let mut paper = 0u64;
        let mut mid = 0u64;
        let mut ink = 0u64;
        for p in img.pixels() {
            let l = (0.2126 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.0722 * p[2] as f32) / 255.0;
            if l < 0.28 {
                ink += 1;
            } else if l < 0.72 {
                mid += 1;
            } else {
                paper += 1;
            }
        }
        let n = (img.width() * img.height()) as f64;
        println!(
            "wrote {path}  {}x{}\n  value_hist  paper {:.2}  mid {:.2}  ink {:.2}",
            img.width(),
            img.height(),
            paper as f64 / n,
            mid as f64 / n,
            ink as f64 / n
        );
    }

    println!("\n{}", board.report(&pages, &font));
    Ok(())
}
