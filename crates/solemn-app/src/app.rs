use std::fs;

use eframe::egui::{self, Color32, FontId, Pos2, RichText, Sense};
use solemn_engine::asset::AssetLibrary;
use solemn_engine::canvas::Canvas;
use solemn_engine::comic::{Bubble, BubbleShape, Page, Panel, SoundEffect};
use solemn_engine::project::Project;
use solemn_engine::stroke::{BrushType, Point, Stroke as InkStroke};

use crate::theme;
use crate::ui;

#[derive(Clone, Copy, PartialEq, Eq)]
enum ToolTab {
    Draw,
    Panels,
    Bubbles,
    SFX,
    Ai,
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
    AddPanel,
    AddBubble,
    AddSFX,
    ReloadLibrary,
}

pub struct SolemnApp {
    canvas: Canvas,
    page: Page,
    library: AssetLibrary,
    tab: ToolTab,
    brush: BrushType,
    color: Color32,
    width: f32,
    show_grid: bool,
    show_scanlines: bool,
    theme: theme::Theme,
    current_stroke: Option<InkStroke>,
    status: String,
    canvas_size: egui::Vec2,
    zoom: f32,
    pan: egui::Vec2,
    selected_panel_id: Option<String>,
    selected_bubble_id: Option<String>,
    selected_sfx_id: Option<String>,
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
            tab: ToolTab::Draw,
            brush: BrushType::Ink,
            color: theme::CYAN,
            width: 2.5,
            show_grid: true,
            show_scanlines: true,
            theme: theme::Theme::default(),
            current_stroke: None,
            status: "SYSTEM READY".to_string(),
            canvas_size: egui::vec2(1080.0, 720.0),
            zoom: 1.0,
            pan: egui::Vec2::ZERO,
            selected_panel_id: None,
            selected_bubble_id: None,
            selected_sfx_id: None,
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
                    theme::ThemeVariant::Light => theme::ThemeVariant::Dark,
                    theme::ThemeVariant::Dark => theme::ThemeVariant::Light,
                };
                self.status = format!("THEME SWITCHED // {:?}", self.theme.variant);
            }
            Action::AddPanel => {
                let id = format!("panel-{}", self.page.panels.len() + 1);
                self.page.panels.push(Panel::new(&id, 100.0, 100.0, 400.0, 300.0));
                self.status = format!("PANEL ADDED // {}", id);
            }
            Action::AddBubble => {
                let id = format!("bubble-{}", self.page.bubbles.len() + 1);
                self.page.bubbles.push(Bubble::new(&id, "TEXT"));
                self.status = format!("BUBBLE ADDED // {}", id);
            }
            Action::AddSFX => {
                let id = format!("sfx-{}", self.page.sound_effects.len() + 1);
                self.page.sound_effects.push(SoundEffect::new("BANG"));
                self.status = format!("SFX ADDED // {}", id);
            }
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
        let background = match self.theme.variant {
            theme::ThemeVariant::Light => "#fafbfc",
            theme::ThemeVariant::Dark => "#0c0e12",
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

    fn draw_hud_bar(&self, ctx: &egui::Context, response: &egui::Response, painter: &egui::Painter) -> Option<Action> {
        let bar_height = 70.0;
        let screen_rect = ctx.screen_rect();
        let bar_rect = egui::Rect::from_min_size(
            egui::pos2(0.0, screen_rect.bottom() - bar_height),
            egui::vec2(screen_rect.width(), bar_height),
        );

        painter.rect_filled(bar_rect, 0.0, self.theme.panel());
        theme::hud_corner(&painter, bar_rect.shrink(4.0), 24.0, theme::CYAN_DIM);

        let mid_y = bar_rect.center().y;
        let line = egui::Stroke::new(1.0_f32, theme::CYAN_DIM);
        painter.line_segment(
            [egui::pos2(bar_rect.left() + 20.0, mid_y), egui::pos2(bar_rect.right() - 20.0, mid_y)],
            line,
        );

        painter.text(
            bar_rect.left_top() + egui::vec2(24.0, 14.0),
            egui::Align2::LEFT_TOP,
            "SOLEMN4D".to_string(),
            FontId::new(22.0, egui::FontFamily::Monospace),
            theme::PRIMARY_RED,
        );
        painter.text(
            bar_rect.left_top() + egui::vec2(24.0, 38.0),
            egui::Align2::LEFT_TOP,
            "// COMIC STUDIO".to_string(),
            FontId::new(11.0, egui::FontFamily::Monospace),
            self.theme.muted(),
        );

        let btn_w = 110.0;
        let btn_h = 36.0;
        let btn_y = bar_rect.center().y - btn_h / 2.0;
        let mut btn_x = bar_rect.left() + 280.0;
        let mut clicked: Option<Action> = None;

        let buttons = [
            ("UNDO", Action::Undo),
            ("CLEAR", Action::Clear),
            ("EXPORT", Action::ExportSvg),
            ("DEMO", Action::DemoComic),
            ("SAVE", Action::SaveProject),
            ("LOAD", Action::LoadProject),
            ("MODE", Action::ThemeToggle),
        ];

        for (label, action) in buttons.iter() {
            let btn_rect = egui::Rect::from_min_size(
                egui::pos2(btn_x, btn_y),
                egui::vec2(btn_w, btn_h),
            );
            let hovered = response.hover_pos().map_or(false, |p| btn_rect.contains(p));
            let active = matches!(action, Action::ThemeToggle) && self.theme.variant == theme::ThemeVariant::Dark;

            theme::hud_button(&painter, btn_rect, hovered || active, theme::CYAN_DIM);

            let text_color = if hovered || active { theme::PRIMARY_RED } else { self.theme.text() };
            painter.text(
                btn_rect.center(),
                egui::Align2::CENTER_CENTER,
                label.to_string(),
                FontId::new(12.0, egui::FontFamily::Monospace),
                text_color,
            );

            if hovered && response.drag_stopped() {
                clicked = Some(action.clone());
            }

            btn_x += btn_w + 14.0;
        }

        painter.text(
            bar_rect.right_bottom() - egui::vec2(24.0, 28.0),
            egui::Align2::RIGHT_BOTTOM,
            self.status.clone(),
            FontId::new(11.0, egui::FontFamily::Monospace),
            self.theme.text(),
        );
        painter.text(
            bar_rect.right_bottom() - egui::vec2(24.0, 12.0),
            egui::Align2::RIGHT_BOTTOM,
            "LINK OFFLINE".to_string(),
            FontId::new(11.0, egui::FontFamily::Monospace),
            theme::CYAN_DIM,
        );

        painter.text(
            bar_rect.left_top() + egui::vec2(300.0, 28.0),
            egui::Align2::LEFT_TOP,
            format!("STROKES {:03}", self.canvas.len()),
            FontId::new(11.0, egui::FontFamily::Monospace),
            theme::CYAN_DIM,
        );
        painter.text(
            bar_rect.left_top() + egui::vec2(300.0, 12.0),
            egui::Align2::LEFT_TOP,
            format!("ZOOM {:.0}x", self.zoom * 100.0),
            FontId::new(11.0, egui::FontFamily::Monospace),
            self.theme.muted(),
        );

        clicked
    }

    fn draw_tool_strip(&self, ctx: &egui::Context, painter: &egui::Painter) {
        let strip_width = 160.0;
        let strip_rect = egui::Rect::from_min_size(
            egui::pos2(0.0, 70.0),
            egui::vec2(strip_width, ctx.screen_rect().height() - 130.0),
        );

        painter.rect_filled(strip_rect, 0.0, self.theme.panel());
        theme::hud_corner(&painter, strip_rect.shrink(4.0), 20.0, theme::CYAN_DIM);

        painter.text(
            strip_rect.left_top() + egui::vec2(12.0, 14.0),
            egui::Align2::LEFT_TOP,
            "TOOLS".to_string(),
            FontId::new(12.0, egui::FontFamily::Monospace),
            theme::CYAN,
        );

        // Brush toggle
        let brush_rect = egui::Rect::from_min_size(
            egui::pos2(strip_rect.left() + 12.0, strip_rect.top() + 40.0),
            egui::vec2(strip_width - 24.0, 32.0),
        );
        let brush_hovered = ctx.input(|i| i.pointer.hover_pos()).map_or(false, |p| brush_rect.contains(p));
        let brush_active = self.tab == ToolTab::Draw;
        theme::hud_button(&painter, brush_rect, brush_hovered || brush_active, theme::CYAN_DIM);
        painter.text(
            brush_rect.center(),
            egui::Align2::CENTER_CENTER,
            "BRUSH".to_string(),
            FontId::new(11.0, egui::FontFamily::Monospace),
            if brush_hovered || brush_active { theme::PRIMARY_RED } else { self.theme.text() },
        );

        // Panels toggle
        let panels_rect = egui::Rect::from_min_size(
            egui::pos2(strip_rect.left() + 12.0, strip_rect.top() + 78.0),
            egui::vec2(strip_width - 24.0, 32.0),
        );
        let panels_hovered = ctx.input(|i| i.pointer.hover_pos()).map_or(false, |p| panels_rect.contains(p));
        let panels_active = self.tab == ToolTab::Panels;
        theme::hud_button(&painter, panels_rect, panels_hovered || panels_active, theme::CYAN_DIM);
        painter.text(
            panels_rect.center(),
            egui::Align2::CENTER_CENTER,
            "PANELS".to_string(),
            FontId::new(11.0, egui::FontFamily::Monospace),
            if panels_hovered || panels_active { theme::PRIMARY_RED } else { self.theme.text() },
        );

        // Bubbles toggle
        let bubbles_rect = egui::Rect::from_min_size(
            egui::pos2(strip_rect.left() + 12.0, strip_rect.top() + 116.0),
            egui::vec2(strip_width - 24.0, 32.0),
        );
        let bubbles_hovered = ctx.input(|i| i.pointer.hover_pos()).map_or(false, |p| bubbles_rect.contains(p));
        let bubbles_active = self.tab == ToolTab::Bubbles;
        theme::hud_button(&painter, bubbles_rect, bubbles_hovered || bubbles_active, theme::CYAN_DIM);
        painter.text(
            bubbles_rect.center(),
            egui::Align2::CENTER_CENTER,
            "BUBBLES".to_string(),
            FontId::new(11.0, egui::FontFamily::Monospace),
            if bubbles_hovered || bubbles_active { theme::PRIMARY_RED } else { self.theme.text() },
        );

        // SFX toggle
        let sfx_rect = egui::Rect::from_min_size(
            egui::pos2(strip_rect.left() + 12.0, strip_rect.top() + 154.0),
            egui::vec2(strip_width - 24.0, 32.0),
        );
        let sfx_hovered = ctx.input(|i| i.pointer.hover_pos()).map_or(false, |p| sfx_rect.contains(p));
        let sfx_active = self.tab == ToolTab::SFX;
        theme::hud_button(&painter, sfx_rect, sfx_hovered || sfx_active, theme::CYAN_DIM);
        painter.text(
            sfx_rect.center(),
            egui::Align2::CENTER_CENTER,
            "SFX".to_string(),
            FontId::new(11.0, egui::FontFamily::Monospace),
            if sfx_hovered || sfx_active { theme::PRIMARY_RED } else { self.theme.text() },
        );

        // AI toggle
        let ai_rect = egui::Rect::from_min_size(
            egui::pos2(strip_rect.left() + 12.0, strip_rect.top() + 192.0),
            egui::vec2(strip_width - 24.0, 32.0),
        );
        let ai_hovered = ctx.input(|i| i.pointer.hover_pos()).map_or(false, |p| ai_rect.contains(p));
        let ai_active = self.tab == ToolTab::Ai;
        theme::hud_button(&painter, ai_rect, ai_hovered || ai_active, theme::CYAN_DIM);
        painter.text(
            ai_rect.center(),
            egui::Align2::CENTER_CENTER,
            "AI".to_string(),
            FontId::new(11.0, egui::FontFamily::Monospace),
            if ai_hovered || ai_active { theme::PRIMARY_RED } else { self.theme.text() },
        );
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

                // Tech corner brackets around canvas
                theme::hud_corner(&painter, rect.shrink(4.0), 30.0, theme::CYAN_DIM);

                // Diagonal tech scanlines
                theme::draw_tech_lines(&painter, rect, self.theme.scanline_color(), self.theme.scanline_spacing());

                if self.show_grid {
                    ui::draw_grid(&painter, rect, 32.0, grid_color);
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

                // Panel/bubble/SFX selection & drag
                if let Some(pos) = response.interact_pointer_pos() {
                    let local_click_pos = egui::pos2(pos.x - self.pan.x, pos.y - self.pan.y) / self.zoom;
                    let mut selected_panel_id = None;
                    let mut selected_bubble_id = None;
                    let mut selected_sfx_id = None;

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

                    if selected_panel_id.is_none() && selected_bubble_id.is_none() {
                        for sfx in &self.page.sound_effects {
                            let sfx_rect = egui::Rect::from_min_size(
                                egui::pos2(sfx.x, sfx.y),
                                egui::vec2(60.0 * sfx.scale, 40.0 * sfx.scale),
                            );
                            if sfx_rect.contains(local_click_pos) {
                                selected_sfx_id = Some(sfx.text.clone());
                                break;
                            }
                        }
                    }

                    self.selected_panel_id = selected_panel_id;
                    self.selected_bubble_id = selected_bubble_id;
                    self.selected_sfx_id = selected_sfx_id;
                }

                // Selection overlay (red outline)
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
                            egui::Stroke::new(2.0_f32, theme::PRIMARY_RED),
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
                            egui::Stroke::new(2.0_f32, theme::PRIMARY_RED),
                        );
                    }
                }

                // Draw HUD bar inside canvas panel for response access
                let hud_action = self.draw_hud_bar(ctx, &response, &painter);
                if let Some(action) = hud_action {
                    self.action = Some(action);
                }
            });

        // Draw tool strip overlay
        let strip_width = 160.0;
        let screen_rect = ctx.screen_rect();
        let strip_rect = egui::Rect::from_min_size(
            egui::pos2(0.0, 70.0),
            egui::vec2(strip_width, screen_rect.height() - 130.0),
        );
        egui::Window::new("tool_strip")
            .title_bar(false)
            .resizable(false)
            .movable(false)
            .anchor(egui::Align2::LEFT_TOP, egui::vec2(0.0, 70.0))
            .frame(egui::Frame::none())
            .fixed_size(egui::vec2(strip_width, screen_rect.height() - 130.0))
            .show(ctx, |ui| {
                let desired = ui.available_size();
                let (_, painter) = ui.allocate_painter(desired, Sense::hover());
                self.draw_tool_strip(ctx, &painter);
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