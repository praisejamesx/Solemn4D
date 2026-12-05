//! Fixed chrome: top bar, tool rail, inspector, status bar, file dialog.

use super::*;

use eframe::egui::{
    Align, Align2, Color32, DragValue, FontFamily, FontId, Layout, Margin, RichText, Rounding,
    Stroke, Ui,
};
use solemn_engine::comic::{BubbleShape, Panel};
use solemn_engine::stroke::BrushType;

impl SolemnApp {
    // ── top bar ─────────────────────────────────────────────────────

    pub fn top_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("top_bar")
            .exact_height(56.0)
            .frame(
                egui::Frame::none()
                    .fill(theme::PANEL_BG)
                    .inner_margin(Margin::symmetric(12.0, 0.0))
                    .stroke(Stroke::new(1.0_f32, theme::BORDER)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(30.0, 30.0), egui::Sense::hover());
                    ui.painter()
                        .rect_filled(rect, Rounding::same(6.0), theme::PRIMARY_RED);
                    ui.painter().text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        "S4D",
                        FontId::new(11.0, FontFamily::Monospace),
                        Color32::WHITE,
                    );
                    ui.add_space(6.0);
                    ui.vertical(|ui| {
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new("SOLEMN4D")
                                .strong()
                                .size(14.0)
                                .color(theme::INK),
                        );
                        ui.label(
                            RichText::new("COMIC STUDIO")
                                .size(9.0)
                                .color(theme::MUTED),
                        );
                    });
                    ui.add_space(12.0);
                    ui.separator();
                    if ui.button("New").clicked() {
                        self.new_doc();
                    }
                    if ui.button("Open").clicked() {
                        self.open_project();
                    }
                    if ui.button("Save").clicked() {
                        self.save_project();
                    }
                    if ui.button("Export SVG").clicked() {
                        self.export_svg();
                    }
                    ui.separator();
                    if ui
                        .add_enabled(self.doc.can_undo(), egui::Button::new("Undo"))
                        .clicked()
                    {
                        self.undo();
                    }
                    if ui
                        .add_enabled(self.doc.can_redo(), egui::Button::new("Redo"))
                        .clicked()
                    {
                        self.redo();
                    }
                    ui.separator();
                    if ui.button("Demo").clicked() {
                        self.load_demo();
                    }
                    if ui.button("Agent Demo").clicked() {
                        self.run_agent_demo();
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("File…").clicked() {
                            self.show_file = true;
                        }
                        let running = self.server.is_some();
                        let label = if running {
                            format!("MCP :{}", self.server_port)
                        } else {
                            "MCP OFF".to_string()
                        };
                        ui.label(
                            RichText::new(label)
                                .size(10.0)
                                .color(if running { theme::GREEN } else { theme::FAINT }),
                        );
                        ui.label(
                            RichText::new(if running { "●" } else { "○" })
                                .size(12.0)
                                .color(if running { theme::GREEN } else { theme::FAINT }),
                        );
                        // Agent drawing indicator
                        if let Some(session) = &self.doc.agent_session {
                            let live = self.doc.agent_strokes.len();
                            ui.label(
                                RichText::new(format!("AGENT: {session} ({live} live)"))
                                    .size(10.0)
                                    .color(theme::PRIMARY_RED),
                            );
                            ui.label(
                                RichText::new("●")
                                    .size(12.0)
                                    .color(theme::PRIMARY_RED),
                            );
                        }
                    });
                });
            });
    }

    // ── bottom bar ──────────────────────────────────────────────────

    pub fn bottom_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("status_bar")
            .exact_height(28.0)
            .frame(
                egui::Frame::none()
                    .fill(theme::PANEL_BG)
                    .inner_margin(Margin::symmetric(12.0, 4.0))
                    .stroke(Stroke::new(1.0_f32, theme::BORDER)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(self.status.as_str())
                            .size(10.5)
                            .color(theme::INK),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!(
                                "{}x{}",
                                self.doc.page.width as i32, self.doc.page.height as i32
                            ))
                            .size(10.0)
                            .color(theme::MUTED),
                        );
                        ui.separator();
                        ui.label(
                            RichText::new(format!("{} ITEMS", self.doc.page.total_items()))
                                .size(10.0)
                                .color(theme::MUTED),
                        );
                        ui.separator();
                        if ui.small_button("Fit").clicked() {
                            self.fit_page();
                        }
                        ui.label(
                            RichText::new(format!("{:.0}%", self.zoom * 100.0))
                                .size(10.0)
                                .color(theme::MUTED),
                        );
                        ui.separator();
                        ui.label(
                            RichText::new(self.tool.label().to_uppercase())
                                .size(10.0)
                                .color(theme::PRIMARY_RED),
                        );
                    });
                });
            });
    }

    // ── tool rail ───────────────────────────────────────────────────

    pub fn left_panel(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("left_tools")
            .exact_width(216.0)
            .resizable(false)
            .frame(
                egui::Frame::none()
                    .fill(theme::PANEL_BG)
                    .inner_margin(Margin::symmetric(12.0, 10.0))
                    .stroke(Stroke::new(1.0_f32, theme::BORDER)),
            )
            .show(ctx, |ui| {
                ui.label(
                    RichText::new("TOOLS")
                        .strong()
                        .size(9.5)
                        .color(theme::MUTED),
                );
                ui.add_space(4.0);
                egui::Grid::new("tools_grid")
                    .num_columns(4)
                    .spacing(egui::vec2(8.0, 8.0))
                    .show(ui, |ui| {
                        for tool in Tool::ALL {
                            let selected = self.tool == tool;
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
                                self.tool = tool;
                                self.status = format!("TOOL // {}", tool.label().to_uppercase());
                                self.selection = Selection::None;
                            }
                            ui.end_row();
                        }
                    });

                ui.add_space(8.0);
                ui.separator();
                ui.label(
                    RichText::new("BRUSH")
                        .strong()
                        .size(9.5)
                        .color(theme::MUTED),
                );
                egui::ComboBox::from_id_source("brush_combo")
                    .width(184.0)
                    .selected_text(self.brush.label())
                    .show_ui(ui, |ui| {
                        for brush in BrushType::ALL {
                            ui.selectable_value(&mut self.brush, brush, brush.label());
                        }
                    });
                ui.add(egui::Slider::new(&mut self.width, 0.5..=48.0).text("Width"));
                ui.add(egui::Slider::new(&mut self.opacity, 0.05..=1.0).text("Opacity"));

                ui.add_space(6.0);
                ui.label(
                    RichText::new("COLOR")
                        .strong()
                        .size(9.5)
                        .color(theme::MUTED),
                );
                egui::Grid::new("swatches")
                    .num_columns(5)
                    .spacing(egui::vec2(6.0, 6.0))
                    .show(ui, |ui| {
                        for (i, (_name, rgba)) in command::palette().iter().enumerate() {
                            let color = color_from_array(*rgba);
                            let (rect, response) = ui.allocate_exact_size(
                                egui::vec2(30.0, 24.0),
                                egui::Sense::click(),
                            );
                            let selected = self.color == color;
                            ui.painter().rect_filled(
                                rect.shrink(1.0),
                                Rounding::same(4.0),
                                color,
                            );
                            ui.painter().rect_stroke(
                                rect.shrink(1.0),
                                Rounding::same(4.0),
                                Stroke::new(
                                    if selected { 2.0_f32 } else { 1.0_f32 },
                                    if selected {
                                        theme::PRIMARY_RED
                                    } else {
                                        theme::BORDER_STRONG
                                    },
                                ),
                            );
                            if response.clicked() {
                                self.color = color;
                                self.status = format!(
                                    "COLOR // #{:02X}{:02X}{:02X}",
                                    color.r(),
                                    color.g(),
                                    color.b()
                                );
                            }
                            if i % 5 == 4 {
                                ui.end_row();
                            }
                        }
                    });
                ui.horizontal(|ui| {
                    ui.color_edit_button_srgba(&mut self.color);
                    ui.label(
                        RichText::new(format!(
                            "#{:02X}{:02X}{:02X}",
                            self.color.r(),
                            self.color.g(),
                            self.color.b()
                        ))
                        .size(10.0)
                        .color(theme::MUTED),
                    );
                });

                ui.add_space(4.0);
                ui.checkbox(&mut self.show_grid, "Grid");
                ui.checkbox(&mut self.show_file, "File paths");

                ui.add_space(6.0);
                ui.separator();
                ui.label(
                    RichText::new("PAGE")
                        .strong()
                        .size(9.5)
                        .color(theme::MUTED),
                );
                ui.horizontal(|ui| {
                    if ui.small_button("Portrait").clicked() {
                        self.doc.begin_undo();
                        self.doc.page.width = 720.0;
                        self.doc.page.height = 1080.0;
                        self.centered = false;
                        self.status = "PAGE // PORTRAIT".to_string();
                    }
                    if ui.small_button("Landscape").clicked() {
                        self.doc.begin_undo();
                        self.doc.page.width = 1080.0;
                        self.doc.page.height = 720.0;
                        self.centered = false;
                        self.status = "PAGE // LANDSCAPE".to_string();
                    }
                });
            });
    }

    // ── inspector ───────────────────────────────────────────────────

    pub fn right_panel(&mut self, ctx: &egui::Context) {
        egui::SidePanel::right("inspector")
            .exact_width(324.0)
            .resizable(false)
            .frame(
                egui::Frame::none()
                    .fill(theme::PANEL_BG)
                    .inner_margin(Margin::symmetric(12.0, 10.0))
                    .stroke(Stroke::new(1.0_f32, theme::BORDER)),
            )
            .show(ctx, |ui| {
                egui::Grid::new("inspector_tabs")
                    .num_columns(3)
                    .spacing(egui::vec2(4.0, 4.0))
                    .show(ui, |ui| {
                        for (index, (tab, label)) in [
                            (RightTab::Layers, "Layers"),
                            (RightTab::Panels, "Panels"),
                            (RightTab::Bubbles, "Bubbles"),
                            (RightTab::Sfx, "SFX"),
                            (RightTab::Text, "Text"),
                            (RightTab::Ai, "AI"),
                        ]
                        .into_iter()
                        .enumerate()
                        {
                            let selected = self.right_tab == tab;
                            if ui
                                .add_sized(
                                    [96.0, 24.0],
                                    egui::SelectableLabel::new(selected, label),
                                )
                                .clicked()
                            {
                                self.right_tab = tab;
                            }
                            if index % 3 == 2 {
                                ui.end_row();
                            }
                        }
                    });
                ui.separator();
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| match self.right_tab {
                        RightTab::Layers => self.layers_tab(ui),
                        RightTab::Panels => self.panels_tab(ui),
                        RightTab::Bubbles => self.bubbles_tab(ui),
                        RightTab::Sfx => self.sfx_tab(ui),
                        RightTab::Text => self.text_tab(ui),
                        RightTab::Ai => self.ai_tab(ui),
                    });
            });
    }

    // ── layers ──────────────────────────────────────────────────────

    fn layers_tab(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            if ui.button("+ Layer").clicked() {
                self.doc.add_layer(None);
                self.selection = Selection::None;
                self.status = "LAYER ADDED".to_string();
            }
            let active = self.doc.page.active_layer.clone().unwrap_or_default();
            if ui.button("Duplicate").clicked() {
                if let Some(id) = self.doc.duplicate_layer(&active) {
                    self.status = format!("DUPLICATED // {id}");
                }
            }
            if ui.button("Delete").clicked() {
                if self.doc.delete_layer(&active) {
                    self.selection = Selection::None;
                    self.status = "LAYER DELETED".to_string();
                }
            }
            ui.label(
                RichText::new(format!("{} layers", self.doc.page.layers.len()))
                    .size(9.5)
                    .color(theme::MUTED),
            );
        });
        ui.add_space(4.0);

        let active_id = self.doc.page.active_layer.clone();
        let mut activate: Option<String> = None;
        let mut toggle: Option<String> = None;
        let mut delete: Option<String> = None;
        let mut move_up: Option<String> = None;
        let mut move_down: Option<String> = None;

        for idx in (0..self.doc.page.layers.len()).rev() {
            let layer = &mut self.doc.page.layers[idx];
            let is_active = active_id.as_deref() == Some(layer.id.as_str());
            let layer_id = layer.id.clone();
            let visible = layer.visible;
            let name = format!("{}  ({})", layer.name, layer.item_count());

            ui.horizontal(|ui| {
                let eye = if visible { "ON" } else { "OFF" };
                if ui
                    .add_sized(
                        [34.0, 22.0],
                        egui::Button::new(RichText::new(eye).size(9.0)),
                    )
                    .clicked()
                {
                    toggle = Some(layer_id.clone());
                }
                if ui.selectable_label(is_active, name).clicked() {
                    activate = Some(layer_id.clone());
                }
                if ui.small_button("^").clicked() {
                    move_up = Some(layer_id.clone());
                }
                if ui.small_button("v").clicked() {
                    move_down = Some(layer_id.clone());
                }
                if ui.small_button("x").clicked() {
                    delete = Some(layer_id.clone());
                }
            });
            ui.horizontal(|ui| {
                ui.label(RichText::new("opacity").size(9.0).color(theme::MUTED));
                ui.add(egui::Slider::new(&mut layer.opacity, 0.0..=1.0).show_value(false));
                ui.label(
                    RichText::new(format!("{:.0}%", layer.opacity * 100.0))
                        .size(9.0)
                        .color(theme::MUTED),
                );
            });
            ui.add_space(2.0);
        }

        if let Some(id) = activate {
            self.doc.set_active_layer(&id);
            self.status = format!("ACTIVE // {id}");
        }
        if let Some(id) = toggle {
            if let Some(layer) = self.doc.page.layers.iter_mut().find(|l| l.id == id) {
                layer.visible = !layer.visible;
            }
            self.status = "VISIBILITY".to_string();
        }
        if let Some(id) = delete {
            self.doc.delete_layer(&id);
            self.selection = Selection::None;
            self.status = "LAYER DELETED".to_string();
        }
        if let Some(id) = move_up {
            self.doc.move_layer(&id, 1);
            self.status = "LAYER UP".to_string();
        }
        if let Some(id) = move_down {
            self.doc.move_layer(&id, -1);
            self.status = "LAYER DOWN".to_string();
        }

        ui.separator();
        ui.label(
            RichText::new("DRAW ON")
                .strong()
                .size(9.0)
                .color(theme::MUTED),
        );
        let active_name = self.doc.page.active_layer.clone().unwrap_or_default();
        ui.label(RichText::new(active_name).size(11.0).color(theme::PRIMARY_RED));
        ui.label(
            RichText::new("New strokes, shapes and text land on the active layer.")
                .size(9.5)
                .color(theme::MUTED),
        );
    }

    // ── panels ──────────────────────────────────────────────────────

    fn panels_tab(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            if ui.button("+ Panel").clicked() {
                let idx = self.doc.page.panels.len();
                let offset = 60.0 + (idx as f32 * 24.0) % 180.0;
                self.doc.add_panel(offset, offset, 420.0, 300.0);
                self.selection = Selection::Panel(idx);
                self.status = "PANEL ADDED".to_string();
            }
            if ui.button("2x2").clicked() {
                self.make_grid(2, 2);
            }
            if ui.button("3x2").clicked() {
                self.make_grid(3, 2);
            }
            if ui.button("Splash").clicked() {
                self.make_splash();
            }
        });
        ui.add_space(4.0);

        let mut select: Option<usize> = None;
        for (i, panel) in self.doc.page.panels.iter().enumerate() {
            let selected = self.selection == Selection::Panel(i);
            let text = format!("PANEL {}  {:.0}x{:.0}", i + 1, panel.width, panel.height);
            if ui.selectable_label(selected, text).clicked() {
                select = Some(i);
            }
        }
        if let Some(i) = select {
            self.selection = Selection::Panel(i);
        }

        ui.separator();
        if let Selection::Panel(i) = self.selection {
            let mut delete = false;
            if let Some(panel) = self.doc.page.panels.get_mut(i) {
                ui.label(
                    RichText::new("PANEL PROPERTIES")
                        .strong()
                        .size(9.0)
                        .color(theme::MUTED),
                );
                egui::Grid::new("panel_props")
                    .num_columns(2)
                    .spacing(egui::vec2(8.0, 4.0))
                    .show(ui, |ui| {
                        ui.label("X");
                        ui.add(DragValue::new(&mut panel.x).speed(1.0));
                        ui.end_row();
                        ui.label("Y");
                        ui.add(DragValue::new(&mut panel.y).speed(1.0));
                        ui.end_row();
                        ui.label("W");
                        ui.add(
                            DragValue::new(&mut panel.width)
                                .speed(1.0)
                                .clamp_range(10.0..=4000.0),
                        );
                        ui.end_row();
                        ui.label("H");
                        ui.add(
                            DragValue::new(&mut panel.height)
                                .speed(1.0)
                                .clamp_range(10.0..=4000.0),
                        );
                        ui.end_row();
                        ui.label("Border");
                        ui.add(
                            DragValue::new(&mut panel.border)
                                .speed(0.1)
                                .clamp_range(0.0..=40.0),
                        );
                        ui.end_row();
                        ui.label("Rotate");
                        ui.add(DragValue::new(&mut panel.transform.rotation).speed(0.5).suffix("°"));
                        ui.end_row();
                    });
                ui.horizontal(|ui| {
                    let mut fill = color_from_array(panel.fill_color);
                    if ui.color_edit_button_srgba(&mut fill).changed() {
                        panel.fill_color = color_to_array(fill);
                    }
                    ui.label(RichText::new("fill").size(9.5).color(theme::MUTED));
                    let mut border = color_from_array(panel.border_color);
                    if ui.color_edit_button_srgba(&mut border).changed() {
                        panel.border_color = color_to_array(border);
                    }
                    ui.label(RichText::new("border").size(9.5).color(theme::MUTED));
                });
                if ui.button("Delete panel").clicked() {
                    delete = true;
                }
            }
            if delete {
                self.doc.begin_undo();
                self.doc.page.panels.remove(i);
                self.selection = Selection::None;
                self.status = "PANEL DELETED".to_string();
            }
        } else {
            ui.label(
                RichText::new("Select a panel to edit its geometry and ink.")
                    .size(10.0)
                    .color(theme::MUTED),
            );
        }
    }

    // ── bubbles ─────────────────────────────────────────────────────

    fn bubbles_tab(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            if ui.button("+ Bubble").clicked() {
                let idx = self.doc.page.bubbles.len();
                self.doc.add_bubble(
                    140.0 + idx as f32 * 12.0,
                    140.0 + idx as f32 * 12.0,
                    240.0,
                    100.0,
                    "NEW LINE",
                );
                self.selection = Selection::Bubble(idx);
                self.status = "BUBBLE ADDED".to_string();
            }
            if ui.button("+ Caption").clicked() {
                let idx = self.doc.page.bubbles.len();
                let id = self.doc.add_bubble(60.0, 60.0, 300.0, 70.0, "CAPTION TEXT");
                if let Some(bubble) = self.doc.page.find_bubble_mut(&id) {
                    bubble.shape = BubbleShape::Rect;
                }
                self.selection = Selection::Bubble(idx);
                self.status = "CAPTION ADDED".to_string();
            }
        });
        ui.add_space(4.0);

        let mut select: Option<usize> = None;
        for (i, bubble) in self.doc.page.bubbles.iter().enumerate() {
            let selected = self.selection == Selection::Bubble(i);
            let preview: String = bubble.text.chars().take(18).collect();
            let label = format!("{} // {}", bubble.shape.label(), preview);
            if ui.selectable_label(selected, label).clicked() {
                select = Some(i);
            }
        }
        if let Some(i) = select {
            self.selection = Selection::Bubble(i);
        }

        ui.separator();
        if let Selection::Bubble(i) = self.selection {
            let mut delete = false;
            if let Some(bubble) = self.doc.page.bubbles.get_mut(i) {
                ui.label(
                    RichText::new("LETTERING")
                        .strong()
                        .size(9.0)
                        .color(theme::MUTED),
                );
                ui.add(
                    egui::TextEdit::multiline(&mut bubble.text)
                        .desired_rows(3)
                        .desired_width(f32::INFINITY),
                );
                egui::ComboBox::from_id_source("bubble_shape")
                    .width(180.0)
                    .selected_text(bubble.shape.label())
                    .show_ui(ui, |ui| {
                        for shape in [
                            BubbleShape::Round,
                            BubbleShape::Shout,
                            BubbleShape::Whisper,
                            BubbleShape::Thought,
                            BubbleShape::Rect,
                        ] {
                            ui.selectable_value(&mut bubble.shape, shape, shape.label());
                        }
                    });
                egui::Grid::new("bubble_props")
                    .num_columns(2)
                    .spacing(egui::vec2(8.0, 4.0))
                    .show(ui, |ui| {
                        ui.label("X");
                        ui.add(DragValue::new(&mut bubble.x).speed(1.0));
                        ui.end_row();
                        ui.label("Y");
                        ui.add(DragValue::new(&mut bubble.y).speed(1.0));
                        ui.end_row();
                        ui.label("W");
                        ui.add(DragValue::new(&mut bubble.width).speed(1.0).clamp_range(20.0..=2000.0));
                        ui.end_row();
                        ui.label("H");
                        ui.add(DragValue::new(&mut bubble.height).speed(1.0).clamp_range(20.0..=2000.0));
                        ui.end_row();
                        ui.label("Tail X");
                        ui.add(DragValue::new(&mut bubble.tail_x).speed(1.0));
                        ui.end_row();
                        ui.label("Tail Y");
                        ui.add(DragValue::new(&mut bubble.tail_y).speed(1.0));
                        ui.end_row();
                    });
                if ui.button("Delete bubble").clicked() {
                    delete = true;
                }
            }
            if delete {
                self.doc.begin_undo();
                self.doc.page.bubbles.remove(i);
                self.selection = Selection::None;
                self.status = "BUBBLE DELETED".to_string();
            }
        } else {
            ui.label(
                RichText::new("Select a balloon to edit text, shape and tail.")
                    .size(10.0)
                    .color(theme::MUTED),
            );
        }
    }

    // ── sfx ─────────────────────────────────────────────────────────

    fn sfx_tab(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            if ui.button("+ SFX").clicked() {
                let idx = self.doc.page.sound_effects.len();
                self.doc.add_sfx(
                    200.0 + idx as f32 * 10.0,
                    200.0 + idx as f32 * 10.0,
                    "BOOM",
                );
                self.selection = Selection::Sfx(idx);
                self.status = "SFX ADDED".to_string();
            }
        });
        ui.add_space(4.0);

        let mut select: Option<usize> = None;
        for (i, sfx) in self.doc.page.sound_effects.iter().enumerate() {
            let selected = self.selection == Selection::Sfx(i);
            let label = format!("{}  x{:.1}", sfx.text, sfx.scale);
            if ui.selectable_label(selected, label).clicked() {
                select = Some(i);
            }
        }
        if let Some(i) = select {
            self.selection = Selection::Sfx(i);
        }

        ui.separator();
        if let Selection::Sfx(i) = self.selection {
            let mut delete = false;
            if let Some(sfx) = self.doc.page.sound_effects.get_mut(i) {
                ui.label(
                    RichText::new("SOUND EFFECT")
                        .strong()
                        .size(9.0)
                        .color(theme::MUTED),
                );
                ui.add(egui::TextEdit::singleline(&mut sfx.text).desired_width(f32::INFINITY));
                egui::Grid::new("sfx_props")
                    .num_columns(2)
                    .spacing(egui::vec2(8.0, 4.0))
                    .show(ui, |ui| {
                        ui.label("X");
                        ui.add(DragValue::new(&mut sfx.x).speed(1.0));
                        ui.end_row();
                        ui.label("Y");
                        ui.add(DragValue::new(&mut sfx.y).speed(1.0));
                        ui.end_row();
                        ui.label("Scale");
                        ui.add(DragValue::new(&mut sfx.scale).speed(0.05).clamp_range(0.2..=12.0));
                        ui.end_row();
                        ui.label("Rotate");
                        ui.add(DragValue::new(&mut sfx.rotation).speed(0.5).suffix("°"));
                        ui.end_row();
                    });
                let mut color = color_from_array(sfx.color);
                if ui.color_edit_button_srgba(&mut color).changed() {
                    sfx.color = color_to_array(color);
                }
                if ui.button("Delete SFX").clicked() {
                    delete = true;
                }
            }
            if delete {
                self.doc.begin_undo();
                self.doc.page.sound_effects.remove(i);
                self.selection = Selection::None;
                self.status = "SFX DELETED".to_string();
            }
        } else {
            ui.label(
                RichText::new("Select a sound effect to resize, rotate or recolour it.")
                    .size(10.0)
                    .color(theme::MUTED),
            );
        }
    }

    // ── text ────────────────────────────────────────────────────────

    fn text_tab(&mut self, ui: &mut Ui) {
        ui.label(
            RichText::new("TEXT ITEMS")
                .strong()
                .size(9.0)
                .color(theme::MUTED),
        );
        ui.add_space(2.0);

        let mut select: Option<(usize, usize)> = None;
        for (li, layer) in self.doc.page.layers.iter().enumerate() {
            for (ti, text) in layer.texts.iter().enumerate() {
                let selected = self.selection == Selection::Text(li, ti);
                let preview: String = text.text.chars().take(20).collect();
                let label = format!("L{} // {}", li + 1, preview);
                if ui.selectable_label(selected, label).clicked() {
                    select = Some((li, ti));
                }
            }
        }
        if let Some((li, ti)) = select {
            self.selection = Selection::Text(li, ti);
        }

        ui.separator();
        if let Selection::Text(li, ti) = self.selection {
            let mut delete = false;
            if let Some(text) = self
                .doc
                .page
                .layers
                .get_mut(li)
                .and_then(|layer| layer.texts.get_mut(ti))
            {
                ui.label(
                    RichText::new("CONTENT")
                        .strong()
                        .size(9.0)
                        .color(theme::MUTED),
                );
                ui.add(
                    egui::TextEdit::multiline(&mut text.text)
                        .desired_rows(3)
                        .desired_width(f32::INFINITY),
                );
                egui::Grid::new("text_props")
                    .num_columns(2)
                    .spacing(egui::vec2(8.0, 4.0))
                    .show(ui, |ui| {
                        ui.label("X");
                        ui.add(DragValue::new(&mut text.x).speed(1.0));
                        ui.end_row();
                        ui.label("Y");
                        ui.add(DragValue::new(&mut text.y).speed(1.0));
                        ui.end_row();
                        ui.label("Size");
                        ui.add(
                            DragValue::new(&mut text.size)
                                .speed(0.5)
                                .clamp_range(4.0..=400.0),
                        );
                        ui.end_row();
                        ui.label("Rotate");
                        ui.add(DragValue::new(&mut text.rotation).speed(0.5).suffix("°"));
                        ui.end_row();
                    });
                let mut color = color_from_array(text.color);
                if ui.color_edit_button_srgba(&mut color).changed() {
                    text.color = color_to_array(color);
                }
                if ui.button("Delete text").clicked() {
                    delete = true;
                }
            }
            if delete {
                self.doc.begin_undo();
                if let Some(layer) = self.doc.page.layers.get_mut(li) {
                    if ti < layer.texts.len() {
                        layer.texts.remove(ti);
                    }
                }
                self.selection = Selection::None;
                self.status = "TEXT DELETED".to_string();
            }
        } else {
            ui.label(
                RichText::new(
                    "Pick the Text tool (T) and click the page, or select an item above.",
                )
                .size(10.0)
                .color(theme::MUTED),
            );
        }
    }

    // ── ai / mcp ────────────────────────────────────────────────────

    fn ai_tab(&mut self, ui: &mut Ui) {
        ui.label(
            RichText::new("AI / MCP ACCESS")
                .strong()
                .color(theme::PRIMARY_RED),
        );
        let running = self.server.is_some();
        ui.label(
            RichText::new(if running {
                format!("Server online: {}", self.server_url)
            } else {
                "Server offline".to_string()
            })
            .size(10.0)
            .color(if running { theme::GREEN } else { theme::MUTED }),
        );
        ui.horizontal_wrapped(|ui| {
            if running {
                if ui.button("Stop server").clicked() {
                    self.stop_server();
                }
            } else if ui.button("Start server").clicked() {
                self.start_server();
            }
            if ui.button("Copy MCP config").clicked() {
                let bridge = std::env::current_dir()
                    .map(|dir| dir.join("bridge").join("server.mjs"))
                    .unwrap_or_else(|_| std::path::PathBuf::from("bridge/server.mjs"));
                let bridge = bridge.to_string_lossy().replace('\\', "\\\\");
                let config = format!(
                    "{{\n  \"mcpServers\": {{\n    \"solemn4d\": {{\n      \"command\": \"node\",\n      \"args\": [\"{bridge}\"]\n    }}\n  }}\n}}"
                );
                ui.output_mut(|o| o.copied_text = config);
                self.status = "MCP STDIO CONFIG COPIED".to_string();
            }
            if ui.button("Copy HTTP URL").clicked() {
                let port = self.server_port;
                ui.output_mut(|o| {
                    o.copied_text = format!("http://127.0.0.1:{port}/mcp");
                });
                self.status = "MCP HTTP URL COPIED".to_string();
            }
            if ui.button("Agent Demo").clicked() {
                self.run_agent_demo();
            }
        });

        ui.add_space(6.0);
        ui.label(RichText::new("HOW TO CONNECT").strong().size(10.0));
        ui.label(
            RichText::new(
                "Use the copied stdio config for Claude Desktop, OpenCode, Cursor and other hosts that launch a command. HTTP-capable clients can POST JSON-RPC straight to /mcp. Both paths drive the same live document.",
            )
            .size(9.5)
            .color(theme::MUTED),
        );

        ui.add_space(4.0);
        ui.label(RichText::new("EXAMPLE COMMAND").strong().size(10.0));
        let port = self.server_port;
        let example = format!(
            "POST http://127.0.0.1:{port}/command\n{{\"tool\":\"draw_stroke\",\"params\":{{\"points\":[[100,100],[300,240]],\"width\":4}}}}"
        );
        ui.add(
            egui::Label::new(
                RichText::new(example)
                    .monospace()
                    .size(9.0)
                    .color(theme::MUTED),
            )
            .wrap(true),
        );

        ui.add_space(4.0);
        ui.label(RichText::new("TOOLS (26)").strong().size(10.0));
        for tool in [
            "draw_stroke",
            "draw_line",
            "draw_rect",
            "draw_ellipse",
            "layout_panels",
            "add_panel",
            "add_bubble",
            "add_sfx",
            "add_text",
            "add_layer",
            "set_layer",
            "move_element",
            "set_element",
            "delete_element",
            "export_svg",
            "get_scene",
        ] {
            ui.label(
                RichText::new(format!("• {tool}"))
                    .size(9.5)
                    .color(theme::INK),
            );
        }

        ui.separator();
        ui.label(RichText::new("RECENT AGENT CALLS").strong().size(10.0));
        if self.mcp_log.is_empty() {
            ui.label(
                RichText::new("none yet")
                    .size(9.5)
                    .color(theme::MUTED),
            );
        }
        let lines: Vec<String> = self.mcp_log.iter().rev().take(10).cloned().collect();
        for line in lines {
            ui.label(RichText::new(line).size(9.0).color(theme::MUTED));
        }
    }

    // ── layouts ─────────────────────────────────────────────────────

    fn make_grid(&mut self, cols: usize, rows: usize) {
        self.doc.begin_undo();
        self.doc.page.panels.clear();
        let margin = 32.0;
        let gap = 22.0;
        let w = self.doc.page.width;
        let h = self.doc.page.height;
        let pw = (w - margin * 2.0 - gap * (cols as f32 - 1.0)) / cols as f32;
        let ph = (h - margin * 2.0 - gap * (rows as f32 - 1.0)) / rows as f32;
        let mut n = 0;
        for r in 0..rows {
            for c in 0..cols {
                n += 1;
                let x = margin + c as f32 * (pw + gap);
                let y = margin + r as f32 * (ph + gap);
                self.doc
                    .page
                    .panels
                    .push(Panel::new(format!("panel-{n}"), x, y, pw, ph));
            }
        }
        self.selection = Selection::None;
        self.status = format!("GRID {cols}x{rows}");
    }

    fn make_splash(&mut self) {
        self.doc.begin_undo();
        self.doc.page.panels.clear();
        let w = self.doc.page.width;
        let h = self.doc.page.height;
        self.doc
            .page
            .panels
            .push(Panel::new("panel-1", 28.0, 28.0, w - 56.0, h * 0.62));
        self.doc.page.panels.push(Panel::new(
            "panel-2",
            28.0,
            h * 0.62 + 16.0,
            (w - 72.0) / 2.0,
            h * 0.32,
        ));
        self.doc.page.panels.push(Panel::new(
            "panel-3",
            w * 0.5 + 4.0,
            h * 0.62 + 16.0,
            (w - 72.0) / 2.0,
            h * 0.32,
        ));
        self.selection = Selection::None;
        self.status = "SPLASH LAYOUT".to_string();
    }

    // ── file dialog ─────────────────────────────────────────────────

    pub fn file_dialog(&mut self, ctx: &egui::Context) {
        if !self.show_file {
            return;
        }
        let mut open = self.show_file;
        egui::Window::new("FILE")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(RichText::new("PROJECT PATH").strong().size(9.5));
                ui.add(
                    egui::TextEdit::singleline(&mut self.project_path).desired_width(380.0),
                );
                ui.horizontal(|ui| {
                    if ui.button("Save").clicked() {
                        self.save_project();
                    }
                    if ui.button("Open").clicked() {
                        self.open_project();
                    }
                });
                ui.separator();
                ui.label(RichText::new("SVG EXPORT PATH").strong().size(9.5));
                ui.add(
                    egui::TextEdit::singleline(&mut self.export_path).desired_width(380.0),
                );
                if ui.button("Export SVG").clicked() {
                    self.export_svg();
                }
                ui.separator();
                ui.label(RichText::new("MCP ENDPOINT").strong().size(9.5));
                ui.label(
                    RichText::new(if self.server_url.is_empty() {
                        "offline".to_string()
                    } else {
                        self.server_url.clone()
                    })
                    .color(theme::PRIMARY_RED),
                );
            });
        self.show_file = open;
    }
}
