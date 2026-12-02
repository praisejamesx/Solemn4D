use std::fs;

use eframe::egui::{self, Color32, Pos2, RichText, Sense};
use solemn_engine::asset::{Asset, AssetLibrary};
use solemn_engine::canvas::Canvas;
use solemn_engine::comic::{Bubble, BubbleShape, Page, Panel, SoundEffect};
use solemn_engine::mcp::{McpClient, McpRequest};
use solemn_engine::project::Project;
use solemn_engine::stroke::{BrushType, Point, Stroke as InkStroke};

use crate::theme;
use crate::ui;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tool {
    Brush,
    Select,
}

#[derive(Clone, Debug)]
enum Action {
    Undo,
    Clear,
    ExportSvg,
    DemoComic,
    SaveProject,
    LoadProject,
    ThemeToggle,
    PingMcp,
    PoseGuide,
    BubbleLayout,
    Consistency,
    ReloadLibrary,
}

pub struct SolemnApp {
    canvas: Canvas,
    page: Page,
    library: AssetLibrary,
    tool: Tool,
    brush: BrushType,
    color: Color32,
    width: f32,
    show_grid: bool,
    show_scanlines: bool,
    theme: theme::Theme,
    current_stroke: Option<InkStroke>,
    mcp_endpoint: String,
    mcp_status: String,
    status: String,
    search: String,
    canvas_size: egui::Vec2,
    zoom: f32,
    pan: egui::Vec2,
    selected_panel_id: Option<String>,
    selected_bubble_id: Option<String>,
    is_text_editing: bool,
    action: Option<Action>,
}

impl SolemnApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let library = AssetLibrary::load("assets/library.json").unwrap_or_default();

        Self {
            canvas: Canvas::new(),
            page: Page::new(1080.0, 720.0),
            library,
            tool: Tool::Brush,
            brush: BrushType::Ink,
            color: theme::CYAN,
            width: 2.5,
            show_grid: true,
            show_scanlines: true,
            theme: theme::Theme::default(),
            current_stroke: None,
            mcp_endpoint: "http://localhost:3000/mcp".to_string(),
            mcp_status: "LINK OFFLINE".to_string(),
            status: "READY".to_string(),
            search: String::new(),
            canvas_size: egui::vec2(1080.0, 720.0),
            zoom: 1.0,
            pan: egui::Vec2::ZERO,
            selected_panel_id: None,
            selected_bubble_id: None,
            is_text_editing: false,
            action: None,
        }
    }

    fn run_action(&mut self, action: Action) {
        match action {
            Action::Undo => {
                if self.canvas.undo() {
                    self.status = format!("UNDO // {} STROKES", self.canvas.len());
                } else {
                    self.status = "NOTHING TO UNDO".to_string();
                }
            }
            Action::Clear => {
                self.canvas.clear();
                self.status = "CANVAS CLEARED".to_string();
            }
            Action::ExportSvg => self.export_svg(),
            Action::DemoComic => self.export_demo_comic(),
            Action::SaveProject => self.save_project(),
            Action::LoadProject => self.load_project(),
            Action::ThemeToggle => {
                self.theme.variant = match self.theme.variant {
                    theme::ThemeVariant::Dark => theme::ThemeVariant::Light,
                    theme::ThemeVariant::Light => theme::ThemeVariant::Dark,
                };
                self.status = format!("THEME // {:?}", self.theme.variant);
            }
            Action::PingMcp => self.ping_mcp(),
            Action::PoseGuide => self.call_mcp("pose_guide"),
            Action::BubbleLayout => self.call_mcp("bubble_layout"),
            Action::Consistency => self.call_mcp("consistency"),
            Action::ReloadLibrary => {
                match AssetLibrary::load("assets/library.json") {
                    Ok(lib) => {
                        self.library = lib;
                        self.status = format!("LIBRARY // {} NODES", self.library.all_len());
                    }
                    Err(err) => self.status = format!("LOAD FAILED // {err}"),
                }
            }
        }
    }

    fn export_svg(&mut self) {
        let width = self.page.width.max(1.0);
        let height = self.page.height.max(1.0);
        let background = if self.theme.light_canvas {
            "#fafbfc"
        } else {
            "#0c0e12"
        };
        let svg = self.page.to_svg(width, height, background);
        let dir = std::path::Path::new("export");
        if let Err(err) = fs::create_dir_all(dir) {
            self.status = format!("EXPORT FAILED // {err}");
            return;
        }
        let path = dir.join("solemn4d.svg");
        match fs::write(&path, svg) {
            Ok(()) => self.status = format!("EXPORTED // {}", path.display()),
            Err(err) => self.status = format!("EXPORT FAILED // {err}"),
        }
    }

    fn export_demo_comic(&mut self) {
        let mut page = Page::new(1080.0, 720.0);

        page.panels.push(Panel::new("panel-1", 32.0, 32.0, 496.0, 300.0));
        page.panels.push(Panel::new("panel-2", 552.0, 32.0, 496.0, 300.0));
        page.panels.push(Panel::new("panel-3", 32.0, 356.0, 496.0, 332.0));
        page.panels.push(Panel::new("panel-4", 552.0, 356.0, 496.0, 332.0));

        let mut narration = Bubble::new("bubble-1", "SECTOR 4 IS QUIET TONIGHT.");
        narration.x = 56.0;
        narration.y = 56.0;
        narration.width = 320.0;
        narration.height = 92.0;
        narration.tail_x = 110.0;
        narration.tail_y = 178.0;
        page.bubbles.push(narration);

        let mut shout = Bubble::new("bubble-2", "WHO'S THERE?");
        shout.shape = BubbleShape::Shout;
        shout.x = 580.0;
        shout.y = 70.0;
        shout.width = 250.0;
        shout.height = 96.0;
        shout.tail_x = 660.0;
        shout.tail_y = 186.0;
        page.bubbles.push(shout);

        let svg = page.to_svg(1080.0, 720.0, "#0c0e12");
        let dir = std::path::Path::new("export");
        if let Err(err) = fs::create_dir_all(dir) {
            self.status = format!("DEMO FAILED // {err}");
            return;
        }
        let path = dir.join("demo-comic.svg");
        match fs::write(&path, svg) {
            Ok(()) => {
                self.page = page;
                self.status = format!("DEMO // {}", path.display());
            }
            Err(err) => self.status = format!("DEMO FAILED // {err}"),
        }
    }

    fn save_project(&mut self) {
        let mut project = Project::new("SOLEMN4D");
        project.canvas = self.canvas.clone();
        project.page = self.page.clone();
        project.library = self.library.clone();

        match project.save("export/project.solemn.json") {
            Ok(()) => {
                self.status = "PROJECT SAVED".to_string();
            }
            Err(err) => self.status = format!("SAVE FAILED // {err}"),
        }
    }

    fn load_project(&mut self) {
        match Project::load("export/project.solemn.json") {
            Ok(project) => {
                self.canvas = project.canvas;
                self.page = project.page;
                self.library = project.library;
                self.status = format!("PROJECT LOADED // {} STROKES", self.canvas.len());
            }
            Err(err) => self.status = format!("LOAD FAILED // {err}"),
        }
    }

    fn ping_mcp(&mut self) {
        let client = McpClient::new(self.mcp_endpoint.clone());
        if client.health() {
            self.mcp_status = "LINK ACTIVE".to_string();
        } else {
            self.mcp_status = "LINK OFFLINE".to_string();
        }
        self.status = self.mcp_status.clone();
    }

    fn call_mcp(&mut self, tool: &str) {
        let request = McpRequest {
            tool: tool.to_string(),
            params: serde_json::json!({
                "strokes": self.canvas.len(),
                "brush": self.brush.label(),
                "width": self.width,
            }),
        };

        let client = McpClient::new(self.mcp_endpoint.clone());
        match client.call(&request) {
            Ok(response) => {
                self.process_mcp_response(tool, response);
            }
            Err(err) => {
                self.mcp_status = "LINK OFFLINE".to_string();
                self.status = format!("MCP FAILED // {err}");
            }
        }
    }

    fn process_mcp_response(&mut self, tool: &str, response: solemn_engine::mcp::McpResponse) {
        if !response.ok {
            self.mcp_status = "LINK ERROR".to_string();
            self.status = format!("MCP {} FAILED", tool);
            return;
        }

        let result = &response.result;

        match tool {
            "pose_guide" => {
                if let Some(panel_id) = result.get("panel_id").and_then(|v| v.as_str()) {
                    if let Some(panel) = self.page.find_panel_mut(panel_id) {
                        if let Some(x) = result.get("x").and_then(|v| v.as_f64()) {
                            panel.x = x as f32;
                        }
                        if let Some(y) = result.get("y").and_then(|v| v.as_f64()) {
                            panel.y = y as f32;
                        }
                        self.status = format!("POSE // {} UPDATED", panel_id);
                        self.mcp_status = "LINK ACTIVE".to_string();
                    }
                }
            }
            "bubble_layout" => {
                if let Some(bubble_id) = result.get("bubble_id").and_then(|v| v.as_str()) {
                    if let Some(bubble) = self.page.find_bubble_mut(bubble_id) {
                        if let Some(x) = result.get("x").and_then(|v| v.as_f64()) {
                            bubble.x = x as f32;
                        }
                        if let Some(y) = result.get("y").and_then(|v| v.as_f64()) {
                            bubble.y = y as f32;
                        }
                        self.status = format!("BUBBLE // {} UPDATED", bubble_id);
                        self.mcp_status = "LINK ACTIVE".to_string();
                    }
                }
            }
            _ => {
                self.status = format!("MCP {} COMPLETE", tool);
                self.mcp_status = "LINK ACTIVE".to_string();
            }
        }
    }
}

impl eframe::App for SolemnApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if ctx.input(|i| {
            i.key_pressed(egui::Key::Z) && (i.modifiers.ctrl || i.modifiers.command)
        }) {
            self.action = Some(Action::Undo);
        }

        // --- BUBBLE TEXT EDITING ---
        if self.selected_bubble_id.is_some() && self.is_text_editing {
            if let Some(bubble) = self.page.bubbles.iter_mut().find(|b| {
                b.id == *self.selected_bubble_id.as_ref().unwrap()
            }) {
                egui::Window::new("EDIT TEXT")
                    .title_bar(false)
                    .resizable(false)
                    .movable(false)
                    .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                    .frame(egui::Frame::none().fill(self.theme.panel()))
                    .show(ctx, |ui| {
                        ui.label(RichText::new("EDIT BUBBLE TEXT").small().color(theme::CYAN));
                        ui.add(
                            egui::TextEdit::singleline(&mut bubble.text)
                                .desired_width(400.0),
                        );
                        if ui.button("DONE").clicked() {
                            self.is_text_editing = false;
                        }
                        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                            self.is_text_editing = false;
                        }
                    });
            }
        }

        // --- TOP HUD BAR ---
        egui::TopBottomPanel::top("top_bar")
            .frame(egui::Frame::none().fill(self.theme.panel()))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("SOLEMN4D")
                            .heading()
                            .color(theme::PRIMARY_RED)
                            .strong(),
                    );
                    ui.label(
                        RichText::new("// COMIC STUDIO")
                            .small()
                            .color(self.theme.muted()),
                    );

                    ui.add_space(20.0);
                    ui.separator();
                    ui.add_space(20.0);

                    if ui.button("UNDO").clicked() {
                        self.action = Some(Action::Undo);
                    }
                    if ui.button("CLEAR").clicked() {
                        self.action = Some(Action::Clear);
                    }
                    if ui.button("EXPORT SVG").clicked() {
                        self.action = Some(Action::ExportSvg);
                    }
                    if ui.button("DEMO").clicked() {
                        self.action = Some(Action::DemoComic);
                    }
                    if ui.button("SAVE").clicked() {
                        self.action = Some(Action::SaveProject);
                    }
                    if ui.button("LOAD").clicked() {
                        self.action = Some(Action::LoadProject);
                    }

                    ui.add_space(20.0);
                    ui.separator();
                    ui.add_space(20.0);

                    let theme_label = if self.theme.variant == theme::ThemeVariant::Dark {
                        "LIGHT MODE"
                    } else {
                        "DARK MODE"
                    };
                    if ui.button(theme_label).clicked() {
                        self.action = Some(Action::ThemeToggle);
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("STROKES {:03}", self.canvas.len()))
                                .small()
                                .color(theme::CYAN_DIM),
                        );
                        ui.label(
                            RichText::new(format!("ZOOM {:.0}x", self.zoom * 100.0))
                                .small()
                                .color(self.theme.muted()),
                        );
                    });
                });
            });

        // --- LEFT TOOL STRIP ---
        egui::SidePanel::left("tool_strip")
            .resizable(false)
            .default_width(140.0)
            .frame(egui::Frame::none().fill(self.theme.panel()))
            .show(ctx, |ui| {
                ui.add_space(10.0);
                ui.label(RichText::new("TOOLS").small().color(self.theme.muted()));
                ui.add_space(8.0);

                let brush_selected = self.tool == Tool::Brush;
                let select_selected = self.tool == Tool::Select;

                if ui.selectable_label(brush_selected, "BRUSH").clicked() {
                    self.tool = Tool::Brush;
                }
                if ui.selectable_label(select_selected, "SELECT").clicked() {
                    self.tool = Tool::Select;
                }

                ui.add_space(16.0);
                ui.label(RichText::new("BRUSH").small().color(self.theme.muted()));
                ui.add_space(4.0);
                for b in BrushType::ALL {
                    if ui.selectable_label(self.brush == b, b.label()).clicked() {
                        self.brush = b;
                    }
                }

                ui.add_space(16.0);
                ui.label(RichText::new("WIDTH").small().color(self.theme.muted()));
                ui.add(egui::Slider::new(&mut self.width, 0.5..=24.0).text(""));

                ui.add_space(16.0);
                ui.label(RichText::new("COLOR").small().color(self.theme.muted()));
                ui.color_edit_button_srgba(&mut self.color);

                ui.add_space(24.0);
                ui.checkbox(&mut self.show_grid, "GRID");
                ui.checkbox(&mut self.show_scanlines, "SCANLINES");
                ui.checkbox(&mut self.theme.light_canvas, "PAPER");

                ui.add_space(24.0);
                ui.label(RichText::new("ZOOM").small().color(self.theme.muted()));
                ui.add(egui::DragValue::new(&mut self.zoom).speed(0.01));
            });

        // --- CENTER CANVAS ---
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(self.theme.bg()))
            .show(ctx, |ui| {
                let desired = ui.available_size();
                let (response, painter) =
                    ui.allocate_painter(desired, Sense::click_and_drag());
                let rect = response.rect;
                self.canvas_size = rect.size();

                let canvas_bg = self.theme.canvas_bg();
                let grid_color = self.theme.grid();
                let cross_color = self.theme.cross_color();

                painter.rect_filled(rect, egui::Rounding::same(0.0), canvas_bg);

                if self.show_grid {
                    ui::draw_grid(&painter, rect, 32.0, grid_color);
                }
                if self.show_scanlines {
                    let scan = egui::Stroke::new(1.0_f32, self.theme.scanline_color());
                    let mut y = rect.top();
                    while y <= rect.bottom() {
                        painter.line_segment(
                            [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
                            scan,
                        );
                        y += self.theme.scanline_spacing();
                    }
                }

                // Tech corner brackets around canvas
                theme::hud_corner(&painter, rect.shrink(4.0), 24.0, theme::CYAN_DIM);

                // Draw strokes
                for stroke in self
                    .canvas
                    .strokes
                    .iter()
                    .chain(self.current_stroke.iter())
                {
                    let points: Vec<Pos2> = stroke
                        .points
                        .iter()
                        .map(|p| egui::pos2(p.x * self.zoom + self.pan.x, p.y * self.zoom + self.pan.y))
                        .collect();
                    if points.len() < 2 {
                        continue;
                    }
                    painter.add(egui::Shape::line(
                        points,
                        egui::Stroke::new(stroke.width.max(0.5), color_from_array(stroke.color)),
                    ));
                }

                // Crosshair
                if let Some(pos) = response.hover_pos() {
                    let cross = egui::Stroke::new(1.0_f32, cross_color);
                    painter.line_segment(
                        [egui::pos2(pos.x, rect.top()), egui::pos2(pos.x, rect.bottom())],
                        cross,
                    );
                    painter.line_segment(
                        [egui::pos2(rect.left(), pos.y), egui::pos2(rect.right(), pos.y)],
                        cross,
                    );
                }

                // Drawing interaction
                if response.drag_started() {
                    if let Some(pos) = response.interact_pointer_pos() {
                        let local_pos = egui::pos2(pos.x - self.pan.x, pos.y - self.pan.y) / self.zoom;
                        let mut stroke =
                            InkStroke::new(color_to_array(self.color), self.width, self.brush);
                        stroke.push(Point::new(local_pos.x, local_pos.y));
                        self.current_stroke = Some(stroke);
                    }
                }

                if response.dragged() {
                    if let (Some(pos), Some(stroke)) =
                        (response.interact_pointer_pos(), self.current_stroke.as_mut())
                    {
                        let local_pos = egui::pos2(pos.x - self.pan.x, pos.y - self.pan.y) / self.zoom;
                        let point = Point::new(local_pos.x, local_pos.y);
                        let should_push = stroke.points.last().map_or(true, |last| {
                            (last.x - point.x).abs() + (last.y - point.y).abs() > 0.75
                        });
                        if should_push {
                            stroke.push(point);
                        }
                    }
                }

                if response.drag_stopped() {
                    if let Some(stroke) = self.current_stroke.take() {
                        if stroke.points.len() > 1 {
                            self.canvas.add_stroke(stroke);
                            self.status = format!("STROKE // {} TOTAL", self.canvas.len());
                        }
                    }
                }

                // Panel/bubble selection & drag
                if let Some(pos) = response.interact_pointer_pos() {
                    let local_click_pos = egui::pos2(pos.x - self.pan.x, pos.y - self.pan.y) / self.zoom;
                    let mut selected_panel_id = None;
                    let mut selected_bubble_id = None;

                    for panel in &self.page.panels {
                        let panel_rect = egui::Rect::from_min_size(
                            egui::pos2(panel.x, panel.y),
                            egui::vec2(panel.width, panel.height),
                        );
                        if panel_rect.contains(local_click_pos) {
                            selected_panel_id = Some(panel.id.clone());
                            break;
                        }
                    }

                    if selected_panel_id.is_none() {
                        for bubble in &self.page.bubbles {
                            let bubble_rect = egui::Rect::from_min_size(
                                egui::pos2(bubble.x, bubble.y),
                                egui::vec2(bubble.width, bubble.height),
                            );
                            if bubble_rect.contains(local_click_pos) {
                                selected_bubble_id = Some(bubble.id.clone());
                                if !self.is_text_editing {
                                    self.is_text_editing = true;
                                }
                                break;
                            }
                        }
                    }

                    self.selected_panel_id = selected_panel_id;
                    self.selected_bubble_id = selected_bubble_id;
                }

                // Selection overlay
                if self.selected_panel_id.is_some() {
                    if let Some(panel) = self
                        .page
                        .panels
                        .iter()
                        .find(|p| p.id == *self.selected_panel_id.as_ref().unwrap())
                    {
                        let panel_rect = egui::Rect::from_min_size(
                            egui::pos2(panel.x, panel.y),
                            egui::vec2(panel.width, panel.height),
                        );
                        painter.rect_stroke(
                            panel_rect,
                            2.0,
                            egui::Stroke::new(2.0, theme::PRIMARY_RED),
                        );
                    }
                } else if self.selected_bubble_id.is_some() {
                    if let Some(bubble) = self
                        .page
                        .bubbles
                        .iter()
                        .find(|b| b.id == *self.selected_bubble_id.as_ref().unwrap())
                    {
                        let bubble_rect = egui::Rect::from_min_size(
                            egui::pos2(bubble.x, bubble.y),
                            egui::vec2(bubble.width, bubble.height),
                        );
                        painter.rect_stroke(
                            bubble_rect,
                            2.0,
                            egui::Stroke::new(2.0, theme::PRIMARY_RED),
                        );
                    }
                }
            });

        // --- BOTTOM STATUS BAR ---
        egui::TopBottomPanel::bottom("bottom_bar")
            .frame(egui::Frame::none().fill(self.theme.panel()))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("SYS")
                            .small()
                            .color(theme::CYAN)
                            .strong(),
                    );
                    ui.label(RichText::new(&self.status).small().color(self.theme.text()));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(&self.mcp_status)
                                .small()
                                .color(if self.mcp_status.contains("ACTIVE") {
                                    theme::CYAN
                                } else {
                                    self.theme.muted()
                                }),
                        );
                    });
                });
            });

        if let Some(action) = self.action.take() {
            self.run_action(action);
        }
    }
}

fn color_to_array(color: Color32) -> [f32; 4] {
    [
        color.r() as f32 / 255.0,
        color.g() as f32 / 255.0,
        color.b() as f32 / 255.0,
        color.a() as f32 / 255.0,
    ]
}

fn color_from_array(color: [f32; 4]) -> Color32 {
    Color32::from_rgba_unmultiplied(
        (color[0].clamp(0.0, 1.0) * 255.0) as u8,
        (color[1].clamp(0.0, 1.0) * 255.0) as u8,
        (color[2].clamp(0.0, 1.0) * 255.0) as u8,
        (color[3].clamp(0.0, 1.0) * 255.0) as u8,
    )
}