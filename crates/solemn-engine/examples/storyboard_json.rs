//! Render a storyboard from a JSON spec — the model-facing path.
//!
//! The spec file is pure data: no Rust scene code, no hand-placed art. An LLM
//! (or the MCP `compile_storyboard` tool) can author this file and the compiler
//! turns it into editable pages.
//!
//! Run with:
//!   cargo +stable-x86_64-pc-windows-gnu run -p solemn-engine --example storyboard_json
//! or:
//!   cargo +stable-x86_64-pc-windows-gnu run -p solemn-engine --example storyboard_json -- path/to/spec.json

use solemn_engine::font::FontContext;
use solemn_engine::render_png::render_page_aa;
use solemn_engine::storyboard::Storyboard;

fn main() -> anyhow::Result<()> {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "docs/storyboard-spec.json".to_string());
    let text = std::fs::read_to_string(&path)?;
    let board: Storyboard = serde_json::from_str(&text)?;

    let font = FontContext::new();
    let pages = board.compile(&font);
    std::fs::create_dir_all("export")?;

    for (i, page) in pages.iter().enumerate() {
        let out = format!("export/storyboard-json-p{}.png", i + 1);
        render_page_aa(page, &font, 1.0).save(&out)?;
        println!("wrote {out}");
    }

    println!("\n{}", board.report(&pages, &font));
    Ok(())
}
