mod app;
#[allow(dead_code)]
mod demo;
mod icons;
mod theme;
mod ui;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1240.0, 635.0])
            .with_min_inner_size([900.0, 500.0])
            .with_maximized(true)
            .with_title("Solemn4D"),
        ..Default::default()
    };

    eframe::run_native(
        "Solemn4D",
        options,
        Box::new(|cc| {
            theme::apply(&cc.egui_ctx);
            Box::new(app::SolemnApp::new(cc))
        }),
    )
}
