//! Fixed chrome: top bar, tool rail, inspector, status bar, file dialog.
//! Styled as a futuristic sci-fi HUD: sharp corners, thin wireframe borders,
//! corner brackets, grid overlays, monospace instrumentation type,
//! light paper-white / red accent palette.

use super::*;
use crate::theme;

/// Top bar: title, file actions, MCP status, agent indicator.
pub fn top_bar(app: &mut SolemnApp, ctx: &egui::Context) {
    egui::TopBottomPanel::top("top_bar")
        .exact_height(48.0)
        .frame(
            egui::Frame::none()
                .fill(theme::PANEL_BG)
                .inner_margin(egui::Margin::symmetric(16.0, 0.0))
                .stroke(egui::Stroke::new(1.0_f32, theme::BORDER)),
        )
        .show(ctx, |ui| {
            let rect = ui.available_rect_before_wrap();
            theme::wireframe_panel(ui.painter(), rect, theme::BORDER_STRONG);
            theme::corner_marks(ui.painter(), rect, 14.0, theme::PRIMARY_RED);

            ui.horizontal(|ui| {
                ui.add_space(4.0);

                let logo_rect = egui::Rect::from_min_size(
                    egui::pos2(ui.cursor().left(), ui.cursor().top()),
                    egui::vec2(28.0, 28.0),
                );
                theme::wireframe_panel(ui.painter(), logo_rect, theme::PRIMARY_RED);
                theme::corner_marks(ui.painter(), logo_rect, 6.0, theme::PRIMARY_RED);
                ui.painter().text(
                    logo_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "S4D",
                    egui::FontId::new(10.0, egui::FontFamily::Monospace),
                    theme::PRIMARY_RED,
                );
                ui.add_space(10.0);

                ui.vertical(|ui| {
                    ui.add_space(2.0);
                    ui.label(
                        egui::RichText::new("SOLEMN4D")
                            .strong()
                            .size(14.0)
                            .color(theme::INK)
                            .font(egui::FontId::new(10.0, egui::FontFamily::Monospace)),
                    );
                    ui.label(
                        egui::RichText::new("COMIC STUDIO")
                            .size(9.0)
                            .color(theme::MUTED)
                            .font(egui::FontId::new(10.0, egui::FontFamily::Monospace)),
                    );
                });
                ui.add_space(16.0);

                theme::tick_ruler(ui.painter(), 0.0, ui.available_width(), 24.0, theme::BORDER_STRONG);
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(4.0);

                if ui.button("NEW").clicked() {
                    app.new_doc();
                }
                if ui.button("OPEN").clicked() {
                    app.open_project();
                }
                if ui.button("SAVE").clicked() {
                    app.save_project();
                }
                if ui.button("EXPORT SVG").clicked() {
                    app.export_svg();
                }
                if ui.button("EXPORT PNG").clicked() {
                    app.export_png("export/solemn4d.png", 2.0);
                }
                ui.add_space(16.0);
                ui.separator();
                ui.add_space(4.0);

                ui.add_enabled(app.doc.can_undo(), egui::Button::new("UNDO")).clicked();
                if ui.add_enabled(app.doc.can_undo(), egui::Button::new("UNDO")).clicked() {
                    app.undo();
                }
                if ui.add_enabled(app.doc.can_redo(), egui::Button::new("REDO")).clicked() {
                    app.redo();
                }
                ui.add_space(16.0);
                ui.separator();
                ui.add_space(4.0);

                if ui.button("DEMO").clicked() {
                    app.load_demo();
                }
                if ui.button("AGENT DEMO").clicked() {
                    app.run_agent_demo();
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("FILE").clicked() {
                        app.show_file = true;
                    }
                    let running = app.server.is_some();
                    ui.label(
                        egui::RichText::new(if running { "MCP ONLINE" } else { "MCP OFF" })
                            .size(10.0)
                            .color(if running { theme::GREEN } else { theme::FAINT })
                            .font(egui::FontId::new(10.0, egui::FontFamily::Monospace)),
                    );
                    ui.label(
                        egui::RichText::new(if running { "●" } else { "○" })
                            .size(12.0)
                            .color(if running { theme::GREEN } else { theme::FAINT }),
                    );

                    if let Some(session) = &app.doc.agent_session {
                        let live = app.doc.agent_strokes.len();
                        ui.add_space(12.0);
                        ui.label(
                            egui::RichText::new(format!("AGENT: {session} ({live} live)"))
                                .size(10.0)
                                .color(theme::PRIMARY_RED)
                                .font(egui::FontId::new(10.0, egui::FontFamily::Monospace)),
                        );
                        ui.label(
                            egui::RichText::new("●")
                                .size(12.0)
                                .color(theme::PRIMARY_RED),
                        );
                    }
                });
            });
        });
}

/// Bottom status bar.
pub fn bottom_bar(app: &mut SolemnApp, ctx: &egui::Context) {
    egui::TopBottomPanel::bottom("status_bar")
        .exact_height(32.0)
        .frame(
            egui::Frame::none()
                .fill(theme::PANEL_BG)
                .inner_margin(egui::Margin::symmetric(16.0, 4.0))
                .stroke(egui::Stroke::new(1.0_f32, theme::BORDER)),
        )
        .show(ctx, |ui| {
            let rect = ui.available_rect_before_wrap();
            theme::wireframe_panel(ui.painter(), rect, theme::BORDER_STRONG);
            theme::corner_marks(ui.painter(), rect, 8.0, theme::PRIMARY_RED);

            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(&app.status)
                        .size(10.0)
                        .color(theme::MUTED)
                        .font(egui::FontId::new(10.0, egui::FontFamily::Monospace)),
                );
                ui.add_space(16.0);
                ui.separator();
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new(format!("ZOOM: {:.0}%", app.zoom * 100.0))
                        .size(10.0)
                        .color(theme::MUTED)
                        .font(egui::FontId::new(10.0, egui::FontFamily::Monospace)),
                );
                ui.add_space(16.0);
                ui.separator();
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new(format!("PAN: {:.0}, {:.0}", app.pan.x, app.pan.y))
                        .size(10.0)
                        .color(theme::MUTED)
                        .font(egui::FontId::new(10.0, egui::FontFamily::Monospace)),
                );
            });
        });
}

/// Left tool rail: tool chips, brush controls, color swatches.
pub fn left_panel(app: &mut SolemnApp, ctx: &egui::Context) {
    egui::SidePanel::left("left_tools")
        .exact_width(220.0)
        .resizable(false)
        .frame(
            egui::Frame::none()
                .fill(theme::PANEL_BG)
                .inner_margin(egui::Margin::symmetric(14.0, 12.0))
                .stroke(egui::Stroke::new(1.0_f32, theme::BORDER)),
        )
        .show(ctx, |ui| {
            let rect = ui.available_rect_before_wrap();
            theme::wireframe_panel(ui.painter(), rect, theme::BORDER_STRONG);
            theme::corner_marks(ui.painter(), rect, 14.0, theme::PRIMARY_RED);

            ui.add_space(8.0);
            ui.label(
                egui::RichText::new("TOOLS")
                    .strong()
                    .size(10.0)
                    .color(theme::MUTED)
                    .font(egui::FontId::new(10.0, egui::FontFamily::Monospace)),
            );
            ui.add_space(8.0);

            egui::Grid::new("tools_grid")
                .num_columns(4)
                .spacing(egui::vec2(8.0, 8.0))
                .show(ui, |ui| {
                    for tool in Tool::ALL {
                        let selected = app.tool == tool;
                        let icon = match tool {
                            Tool::Select => "↗",
                            Tool::Pen => "●",
                            Tool::Eraser => "○",
                            Tool::Line => "─",
                            Tool::Rect => "▭",
                            Tool::Ellipse => "○",
                            Tool::Text => "T",
                            Tool::Pan => "⇆",
                            Tool::PanelCutter => "✂",
                            Tool::Perspective => "∠",
                            Tool::Screentone => "▣",
                            Tool::EffectLines => "═",
                            Tool::Bubble => "💬",
                        };
                        if theme::tool_chip(ui, icon, tool.label(), selected).clicked() {
                            app.tool = tool;
                            app.status = format!("TOOL // {}", tool.label().to_uppercase());
                            app.selection = Selection::None;
                        }
                        ui.end_row();
                    }
                });

            ui.add_space(16.0);
            ui.separator();
            ui.add_space(8.0);

            ui.label(
                egui::RichText::new("BRUSH")
                    .strong()
                    .size(10.0)
                    .color(theme::MUTED)
                    .font(egui::FontId::new(10.0, egui::FontFamily::Monospace)),
            );
            ui.add_space(4.0);
            egui::ComboBox::from_id_source("brush_combo")
                .width(184.0)
                .selected_text(app.brush.label())
                .show_ui(ui, |ui| {
                    for brush in BrushType::ALL {
                        ui.selectable_value(&mut app.brush, brush, brush.label());
                    }
                });
            ui.add(egui::Slider::new(&mut app.width, 0.5..=48.0).text("WIDTH"));
            ui.add(egui::Slider::new(&mut app.opacity, 0.05..=1.0).text("OPACITY"));

            ui.add_space(16.0);
            ui.separator();
            ui.add_space(8.0);

            ui.label(
                egui::RichText::new("COLOR")
                    .strong()
                    .size(10.0)
                    .color(theme::MUTED)
                    .font(egui::FontId::new(10.0, egui::FontFamily::Monospace)),
            );
            ui.add_space(4.0);
            egui::Grid::new("swatches")
                .num_columns(5)
                .spacing(egui::vec2(6.0, 6.0))
                .show(ui, |ui| {
                    for (i, (_name, rgba)) in command::palette().iter().enumerate() {
                        let color = color_from_array(*rgba);
                        let (rect, response) = ui.allocate_exact_size(
                            egui::vec2(28.0, 20.0),
                            egui::Sense::click(),
                        );
                        let selected = app.color == color;
                        ui.painter().rect_filled(rect.shrink(1.0), Rounding::ZERO, color);
                        ui.painter().rect_stroke(
                            rect.shrink(1.0),
                            Rounding::ZERO,
                            Stroke::new(
                                if selected { 2.0_f32 } else { 1.0_f32 },
                                if selected { theme::PRIMARY_RED } else { theme::BORDER_STRONG },
                            ),
                        );
                        theme::corner_marks(ui.painter(), rect, 4.0, theme::PRIMARY_RED);
                        if response.clicked() {
                            app.color = color;
                            app.status = format!(
                                "COLOR // #{:02X}{:02X}{:02X}",
                                color.r(), color.g(), color.b()
                            );
                        }
                        if i % 5 == 4 {
                            ui.end_row();
                        }
                    }
                });
            ui.horizontal(|ui| {
                ui.color_edit_button_srgba(&mut app.color);
                ui.label(
                    egui::RichText::new(format!(
                        "#{:02X}{:02X}{:02X}",
                        app.color.r(), app.color.g(), app.color.b()
                    ))
                    .size(9.0)
                    .color(theme::MUTED)
                    .font(egui::FontId::new(10.0, egui::FontFamily::Monospace)),
                );
            });
        });
}

/// Right inspector: tab grid, layer controls, panels, bubbles, SFX, text, AI/MCP.
pub fn right_panel(app: &mut SolemnApp, ctx: &egui::Context) {
    egui::SidePanel::right("inspector")
        .exact_width(340.0)
        .resizable(false)
        .frame(
            egui::Frame::none()
                .fill(theme::PANEL_BG)
                .inner_margin(egui::Margin::symmetric(14.0, 12.0))
                .stroke(egui::Stroke::new(1.0_f32, theme::BORDER)),
        )
        .show(ctx, |ui| {
            let rect = ui.available_rect_before_wrap();
            theme::wireframe_panel(ui.painter(), rect, theme::BORDER_STRONG);
            theme::corner_marks(ui.painter(), rect, 14.0, theme::PRIMARY_RED);

            ui.add_space(8.0);

            egui::Grid::new("inspector_tabs")
                .num_columns(3)
                .spacing(egui::vec2(6.0, 6.0))
                .show(ui, |ui| {
                    let tabs = [
                        (RightTab::Layers, "LAYERS"),
                        (RightTab::Panels, "PANELS"),
                        (RightTab::Bubbles, "BUBBLES"),
                        (RightTab::Sfx, "SFX"),
                        (RightTab::Text, "TEXT"),
                        (RightTab::Ai, "AI / MCP"),
                    ];
                    for (tab, label) in tabs {
                        let selected = app.right_tab == tab;
                        let btn = egui::Button::new(label).min_size(egui::vec2(80.0, 32.0));
                        let response = if selected {
                            ui.add_enabled(false, btn.fill(theme::PRIMARY_RED))
                        } else {
                            ui.add(btn)
                        };
                        if response.clicked() {
                            app.right_tab = tab;
                        }
                        ui.end_row();
                    }
                });

            ui.add_space(16.0);
            ui.separator();
            ui.add_space(8.0);

            match app.right_tab {
                RightTab::Layers => app.layer_inspector(ui),
                RightTab::Panels => app.panel_inspector(ui),
                RightTab::Bubbles => app.bubble_inspector(ui),
                RightTab::Sfx => app.sfx_inspector(ui),
                RightTab::Text => app.text_inspector(ui),
                RightTab::Ai => app.ai_inspector(ui),
            }
        });
}
