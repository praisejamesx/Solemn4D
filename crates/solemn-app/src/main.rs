mod app;
#[allow(dead_code)]
mod demo;
mod icons;
mod ink_studio;
mod theme;
mod ui;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([845.0, 448.0])
            .with_position([0.0, 0.0])
            .with_min_inner_size([640.0, 400.0])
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
