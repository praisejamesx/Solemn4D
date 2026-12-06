//! Offline M0 render: one manga figure from form + light + weighted ink.
//! Run: `cargo run -p solemn-engine --example m0`
//! Writes export/m0.png and prints a "senses" report.

use solemn_engine::form::{render_m0, render_m0_debug, senses_report};

fn main() {
    let (w, h) = (760u32, 1000u32);
    let img = render_m0(w, h);
    std::fs::create_dir_all("export").ok();
    img.save("export/m0.png").expect("save png");
    let dbg = render_m0_debug(w, h);
    dbg.save("export/m0_debug.png").expect("save debug png");
    println!("wrote export/m0.png + export/m0_debug.png ({}x{})", w, h);
    println!("{}", senses_report(&img));
}
