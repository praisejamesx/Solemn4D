mod app;
mod theme;
mod ui;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([1024.0, 640.0])
            .with_title("Solemn4D — Sybil Comic Studio"),
        ..Default::default()
    };

    eframe::run_native(
        "Solemn4D",
        options,
        Box::new(|cc| {
            theme::apply(&cc.egui_ctx, theme::Theme::default());
            Box::new(app::SolemnApp::new(cc))
        }),
    )
}
