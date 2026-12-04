mod app;
mod theme;
mod ui;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1500.0, 940.0])
            .with_min_inner_size([1180.0, 720.0])
            .with_title("Solemn4D — Comic Studio"),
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
