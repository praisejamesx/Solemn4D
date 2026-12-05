//! Solemn4D application shell.

mod canvas;
mod panels;

use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, Sender};

use eframe::egui::{self, Color32, FontFamily, FontId, Pos2, Rect, Rounding, Stroke, Vec2};
use image::GenericImageView;
use solemn_engine::asset::AssetLibrary;
use solemn_engine::comic::{Bubble, BubbleShape, Panel, ShapeItem, SoundEffect, TextItem};
use solemn_engine::command;
use solemn_engine::document::{demo_document, Document};
use solemn_engine::server::{self, Job, ServerHandle};
use solemn_engine::stroke::{BrushType, Point};
use solemn_engine::stroke::Stroke as EngineStroke;

use crate::theme;
use panels::{top_bar, bottom_bar, left_panel, right_panel};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Select,
    Pen,
    Eraser,
    Line,
    Rect,
    Ellipse,
    Text,
    Pan,
    PanelCutter,
    Perspective,
    Screentone,
    EffectLines,
    Bubble,
}

impl Tool {
    pub const ALL: [Tool; 13] = [
        Tool::Select,
        Tool::Pen,
        Tool::Eraser,
        Tool::Line,
        Tool::Rect,
        Tool::Ellipse,
        Tool::Text,
        Tool::Pan,
        Tool::PanelCutter,
        Tool::Perspective,
        Tool::Screentone,
        Tool::EffectLines,
        Tool::Bubble,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Tool::Select => "Select",
            Tool::Pen => "Pen",
            Tool::Eraser => "Eraser",
            Tool::Line => "Line",
            Tool::Rect => "Rect",
            Tool::Ellipse => "Ellipse",
            Tool::Text => "Text",
            Tool::Pan => "Pan",
            Tool::PanelCutter => "Panel Cutter",
            Tool::Perspective => "Perspective",
            Tool::Screentone => "Screentone",
            Tool::EffectLines => "Effect Lines",
            Tool::Bubble => "Bubble",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Tool::Select => "V",
            Tool::Pen => "B",
            Tool::Eraser => "E",
            Tool::Line => "L",
            Tool::Rect => "R",
            Tool::Ellipse => "O",
            Tool::Text => "T",
            Tool::Pan => "H",
            Tool::PanelCutter => "C",
            Tool::Perspective => "P",
            Tool::Screentone => "S",
            Tool::EffectLines => "F",
            Tool::Bubble => "Q",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RightTab {
    Layers,
    Panels,
    Bubbles,
    Sfx,
    Text,
    Ai,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Selection {
    None,
    Panel(usize),
    Bubble(usize),
    Sfx(usize),
    Text(usize, usize),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DragState {
    None,
    Stroke,
    Shape,
    Move,
    Resize(usize),
    Pan,
}

pub struct SolemnApp {
    pub doc: Document,
    pub library: AssetLibrary,
    pub tool: Tool,
    pub color: Color32,
    pub width: f32,
    pub opacity: f32,
    pub brush: BrushType,
    pub zoom: f32,
    pub pan: Vec2,
    pub centered: bool,
    pub show_grid: bool,
    pub right_tab: RightTab,
    pub selection: Selection,
    pub drag: DragState,
    pub current_stroke: Option<EngineStroke>,
    pub shape_start: Option<Pos2>,
    pub shape_end: Pos2,
    pub last_page: Pos2,
    pub last_paint_pos: Option<Pos2>,
    pub resize_orig: Option<Rect>,
    pub project_path: String,
    pub status: String,
    pub export_path: String,
    pub show_file: bool,
    pub job_tx: Sender<Job>,
    pub job_rx: Receiver<Job>,
    pub server: Option<ServerHandle>,
    pub server_url: String,
    pub server_port: u16,
    pub canvas_rect: Rect,
    pub mcp_log: Vec<String>,
    pub ctx: egui::Context,
    pub image_textures: HashMap<String, egui::TextureHandle>,
    /// Cached raster textures per layer id, paired with the last uploaded
    /// raster_version so we only re-upload when the bitmap changes.
    pub raster_textures: HashMap<String, (egui::TextureHandle, u64)>,
    // ── live agent drawing ─────────────────────────────────────────
    pub agent_session: Option<String>,
    pub agent_strokes: Vec<AgentStroke>,
    pub agent_phase: f32,
}

/// A stroke being drawn live by an MCP agent.
#[derive(Clone, Debug)]
pub struct AgentStroke {
    pub points: Vec<Point>,
    pub color: [f32; 4],
    pub width: f32,
    pub session: String,
    pub t: f32, // 0..1 completion along the stroke
}

impl SolemnApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let library = AssetLibrary::load("assets/library.json").unwrap_or_default();
        let mut doc = demo_document();
        doc.library = library.clone();
        let (job_tx, job_rx) = channel();

        let mut app = Self {
            doc,
            library,
            tool: Tool::Pen,
            color: theme::INK,
            width: 3.0,
            opacity: 1.0,
            brush: BrushType::Ink,
            zoom: 1.0,
            pan: Vec2::ZERO,
            centered: false,
            show_grid: false,
            right_tab: RightTab::Layers,
            selection: Selection::None,
            drag: DragState::None,
            current_stroke: None,
            shape_start: None,
            shape_end: Pos2::ZERO,
            last_page: Pos2::ZERO,
            last_paint_pos: None,
            resize_orig: None,
            status: "READY // DEMO PAGE LOADED".to_string(),
            project_path: "export/project.solemn.json".to_string(),
            export_path: "export/solemn4d.svg".to_string(),
            show_file: false,
            job_tx,
            job_rx,
            server: None,
            server_url: String::new(),
            server_port: 7331,
            canvas_rect: Rect::NOTHING,
            mcp_log: Vec::new(),
            ctx: cc.egui_ctx.clone(),
            image_textures: HashMap::new(),
            raster_textures: HashMap::new(),
            agent_session: None,
            agent_strokes: Vec::new(),
            agent_phase: 0.0,
        };
        app.start_server();
        app
    }

    // ── MCP server ──────────────────────────────────────────────────

    pub fn start_server(&mut self) {
        if self.server.is_some() {
            return;
        }
        for port in 7331..=7340u16 {
            let addr = format!("127.0.0.1:{port}");
            let ctx = self.ctx.clone();
            let wake: server::Wake = std::sync::Arc::new(move || ctx.request_repaint());
            match server::spawn(&addr, self.job_tx.clone(), wake) {
                Ok(handle) => {
                    self.server_url = handle.url();
                    self.server_port = port;
                    self.server = Some(handle);
                    self.status = format!("MCP ONLINE // {}", self.server_url);
                    return;
                }
                Err(_) => continue,
            }
        }
        self.status = "MCP FAILED // PORTS 7331-7340 BUSY".to_string();
    }

    pub fn stop_server(&mut self) {
        if let Some(mut handle) = self.server.take() {
            handle.stop();
            self.status = "MCP OFFLINE".to_string();
        }
    }

    pub fn pump_jobs(&mut self) {
        loop {
            match self.job_rx.try_recv() {
                Ok(job) => {
                    let name = job.name.clone();
                    let result = command::dispatch(&mut self.doc, &job.name, &job.args);
                    if name != "get_scene" {
                        let ok = result
                            .get("ok")
                            .and_then(|v| v.as_bool())
                            .unwrap_or(false);
                        self.status = if ok {
                            format!("MCP // {name} OK")
                        } else {
                            format!("MCP // {name} FAILED")
                        };
                        self.push_log(format!("{name} {}", if ok { "ok" } else { "failed" }));
                    }
                    let _ = job.reply.send(result);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => break,
            }
        }
    }

    pub fn push_log(&mut self, line: String) {
        self.mcp_log.push(line);
        if self.mcp_log.len() > 40 {
            self.mcp_log.remove(0);
        }
    }

    // ── history ─────────────────────────────────────────────────────

    pub fn undo(&mut self) {
        if self.doc.undo() {
            self.selection = Selection::None;
            self.status = "UNDO".to_string();
        } else {
            self.status = "NOTHING TO UNDO".to_string();
        }
    }

    pub fn redo(&mut self) {
        if self.doc.redo() {
            self.selection = Selection::None;
            self.status = "REDO".to_string();
        } else {
            self.status = "NOTHING TO REDO".to_string();
        }
    }

    // ── file actions ────────────────────────────────────────────────

    pub fn new_doc(&mut self) {
        self.doc = Document::with_library("UNTITLED", self.library.clone());
        self.selection = Selection::None;
        self.centered = false;
        self.status = "NEW PAGE".to_string();
    }

    pub fn open_project(&mut self) {
        match Document::load(&self.project_path) {
            Ok(doc) => {
                self.doc = doc;
                self.library = self.doc.library.clone();
                self.selection = Selection::None;
                self.centered = false;
                self.status = format!("OPENED // {}", self.project_path);
            }
            Err(err) => self.status = format!("OPEN FAILED // {err}"),
        }
    }

    pub fn save_project(&mut self) {
        match self.doc.save(&self.project_path) {
            Ok(()) => self.status = format!("SAVED // {}", self.project_path),
            Err(err) => self.status = format!("SAVE FAILED // {err}"),
        }
    }

    pub fn export_svg(&mut self) {
        match self.doc.export_svg(&self.export_path) {
            Ok(()) => self.status = format!("EXPORTED // {}", self.export_path),
            Err(err) => self.status = format!("EXPORT FAILED // {err}"),
        }
    }

    pub fn load_demo(&mut self) {
        self.doc = demo_document();
        self.library = self.doc.library.clone();
        self.selection = Selection::None;
        self.centered = false;
        self.status = "DEMO PAGE LOADED".to_string();
    }

    // ── geometry ────────────────────────────────────────────────────

    pub fn page_origin(&self) -> Pos2 {
        self.canvas_rect.min + self.pan
    }

    pub fn page_to_screen(&self, p: Pos2) -> Pos2 {
        let origin = self.page_origin();
        egui::pos2(
            origin.x + p.x * self.zoom,
            origin.y + p.y * self.zoom,
        )
    }

    pub fn screen_to_page(&self, p: Pos2) -> Pos2 {
        let origin = self.page_origin();
        egui::pos2(
            (p.x - origin.x) / self.zoom,
            (p.y - origin.y) / self.zoom,
        )
    }

    pub fn page_rect(&self) -> Rect {
        Rect::from_min_size(
            self.page_origin(),
            egui::vec2(
                self.doc.page.width * self.zoom,
                self.doc.page.height * self.zoom,
            ),
        )
    }

    pub fn fit_page(&mut self) {
        if self.canvas_rect == Rect::NOTHING {
            return;
        }
        let w = self.doc.page.width.max(1.0);
        let h = self.doc.page.height.max(1.0);
        let fit_x = (self.canvas_rect.width() - 80.0) / w;
        let fit_y = (self.canvas_rect.height() - 80.0) / h;
        self.zoom = fit_x.min(fit_y).clamp(0.05, 4.0);
        let size = egui::vec2(w * self.zoom, h * self.zoom);
        self.pan = (self.canvas_rect.size() - size) * 0.5;
        self.centered = true;
        self.status = format!("FIT // {:.0}%", self.zoom * 100.0);
    }

    /// Load (and cache) an egui texture for an image asset. Returns None if the
    /// file can't be read. Textures are keyed by asset id and reloaded if the
    /// handle is lost.
    pub fn load_image_texture(
        &mut self,
        ctx: &egui::Context,
        asset_id: &str,
        path: &str,
    ) -> Option<egui::TextureHandle> {
        if let Some(handle) = self.image_textures.get(asset_id) {
            return Some(handle.clone());
        }
        let img = image::ImageReader::open(path).ok()?.decode().ok()?;
        let (w, h) = img.dimensions();
        let rgba = img.to_rgba8();
        let size = [w as usize, h as usize];
        let pixels: Vec<egui::Color32> = rgba
            .as_raw()
            .chunks_exact(4)
            .map(|c| egui::Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]))
            .collect();
        let color_image = egui::ColorImage { size, pixels };
        let handle = ctx.load_texture(asset_id, color_image, Default::default());
        self.image_textures.insert(asset_id.to_string(), handle.clone());
        Some(handle)
    }

    /// Upload (or re-upload when `version` changed) a layer's raster bitmap as
    /// an egui texture. Returns the texture handle.
    pub fn load_raster_texture(
        &mut self,
        ctx: &egui::Context,
        layer_id: &str,
        width: u32,
        height: u32,
        pixels: &[u8],
        version: u64,
    ) -> Option<egui::TextureHandle> {
        if let Some((handle, cached_version)) = self.raster_textures.get(layer_id) {
            if *cached_version == version {
                return Some(handle.clone());
            }
        }
        let size = [width as usize, height as usize];
        let tex_pixels: Vec<egui::Color32> = pixels
            .chunks_exact(4)
            .map(|c| egui::Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]))
            .collect();
        let color_image = egui::ColorImage { size, pixels: tex_pixels };
        let handle = ctx.load_texture(layer_id, color_image, Default::default());
        self.raster_textures.insert(layer_id.to_string(), (handle.clone(), version));
        Some(handle)
    }

    pub fn export_png(&mut self, path: &str, scale: f32) {
        self.doc.page.export_png(path, scale).ok();
        self.status = format!("EXPORT PNG // {}", path);
    }

    // ── selection ───────────────────────────────────────────────────

    pub fn selection_rect(&self) -> Option<Rect> {
        match self.selection {
            Selection::Panel(i) => self.doc.page.panels.get(i).map(|p| {
                Rect::from_min_size(
                    egui::pos2(p.x, p.y),
                    egui::vec2(p.width.max(1.0), p.height.max(1.0)),
                )
            }),
            Selection::Bubble(i) => self.doc.page.bubbles.get(i).map(|b| {
                Rect::from_min_size(
                    egui::pos2(b.x, b.y),
                    egui::vec2(b.width.max(1.0), b.height.max(1.0)),
                )
            }),
            Selection::Sfx(i) => self.doc.page.sound_effects.get(i).map(sfx_rect),
            Selection::Text(li, ti) => self
                .doc
                .page
                .layers
                .get(li)
                .and_then(|l| l.texts.get(ti))
                .map(text_rect),
            Selection::None => None,
        }
    }

    pub fn hit_test(&self, p: Pos2) -> Selection {
        for (li, layer) in self.doc.page.layers.iter().enumerate().rev() {
            if !layer.visible {
                continue;
            }
            for (ti, text) in layer.texts.iter().enumerate().rev() {
                if text.visible && text_rect(text).expand(2.0).contains(p) {
                    return Selection::Text(li, ti);
                }
            }
        }
        for (i, sfx) in self.doc.page.sound_effects.iter().enumerate().rev() {
            if sfx.visible && sfx_rect(sfx).contains(p) {
                return Selection::Sfx(i);
            }
        }
        for (i, bubble) in self.doc.page.bubbles.iter().enumerate().rev() {
            if bubble.visible && bubble_rect(bubble).contains(p) {
                return Selection::Bubble(i);
            }
        }
        for (i, panel) in self.doc.page.panels.iter().enumerate().rev() {
            if panel.visible && panel_rect(panel).contains(p) {
                return Selection::Panel(i);
            }
        }
        Selection::None
    }

    pub fn move_selection(&mut self, dx: f32, dy: f32) {
        match self.selection {
            Selection::Panel(i) => {
                if let Some(p) = self.doc.page.panels.get_mut(i) {
                    p.x += dx;
                    p.y += dy;
                }
            }
            Selection::Bubble(i) => {
                if let Some(b) = self.doc.page.bubbles.get_mut(i) {
                    b.x += dx;
                    b.y += dy;
                    b.tail_x += dx;
                    b.tail_y += dy;
                }
            }
            Selection::Sfx(i) => {
                if let Some(s) = self.doc.page.sound_effects.get_mut(i) {
                    s.x += dx;
                    s.y += dy;
                }
            }
            Selection::Text(li, ti) => {
                if let Some(layer) = self.doc.page.layers.get_mut(li) {
                    if let Some(t) = layer.texts.get_mut(ti) {
                        t.x += dx;
                        t.y += dy;
                    }
                }
            }
            Selection::None => {}
        }
    }

    pub fn set_selection_rect(&mut self, rect: Rect) {
        let min_x = rect.min.x.min(rect.max.x);
        let min_y = rect.min.y.min(rect.max.y);
        let width = (rect.max.x - rect.min.x).abs().max(12.0);
        let height = (rect.max.y - rect.min.y).abs().max(12.0);
        match self.selection {
            Selection::Panel(i) => {
                if let Some(p) = self.doc.page.panels.get_mut(i) {
                    p.x = min_x;
                    p.y = min_y;
                    p.width = width;
                    p.height = height;
                }
            }
            Selection::Bubble(i) => {
                if let Some(b) = self.doc.page.bubbles.get_mut(i) {
                    b.x = min_x;
                    b.y = min_y;
                    b.width = width;
                    b.height = height;
                    b.tail_x = min_x + width * 0.4;
                    b.tail_y = min_y + height + 34.0;
                }
            }
            _ => {}
        }
    }

    pub fn delete_selection(&mut self) {
        match self.selection {
            Selection::Panel(i) => {
                if i < self.doc.page.panels.len() {
                    self.doc.begin_undo();
                    self.doc.page.panels.remove(i);
                }
            }
            Selection::Bubble(i) => {
                if i < self.doc.page.bubbles.len() {
                    self.doc.begin_undo();
                    self.doc.page.bubbles.remove(i);
                }
            }
            Selection::Sfx(i) => {
                if i < self.doc.page.sound_effects.len() {
                    self.doc.begin_undo();
                    self.doc.page.sound_effects.remove(i);
                }
            }
            Selection::Text(li, ti) => {
                if let Some(layer) = self.doc.page.layers.get(li) {
                    if ti < layer.texts.len() {
                        self.doc.begin_undo();
                        if let Some(layer) = self.doc.page.layers.get_mut(li) {
                            layer.texts.remove(ti);
                        }
                    }
                }
            }
            Selection::None => {}
        }
        self.selection = Selection::None;
        self.status = "DELETED".to_string();
    }

    // ── shortcuts ───────────────────────────────────────────────────

    pub fn shortcuts(&mut self, ctx: &egui::Context) {
        let ctrl = ctx.input(|i| i.modifiers.ctrl || i.modifiers.command);
        let shift = ctx.input(|i| i.modifiers.shift);

        if ctrl && ctx.input(|i| i.key_pressed(egui::Key::Z)) {
            if shift {
                self.redo();
            } else {
                self.undo();
            }
        }
        if ctrl && ctx.input(|i| i.key_pressed(egui::Key::Y)) {
            self.redo();
        }
        if ctrl && ctx.input(|i| i.key_pressed(egui::Key::S)) {
            self.save_project();
        }
        if ctrl && ctx.input(|i| i.key_pressed(egui::Key::E)) {
            self.export_svg();
        }
        if ctrl && ctx.input(|i| i.key_pressed(egui::Key::O)) {
            self.open_project();
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Delete)) && !ctx.wants_keyboard_input() {
            self.delete_selection();
        }

        if !ctx.wants_keyboard_input() {
            if ctx.input(|i| i.key_pressed(egui::Key::V)) {
                self.tool = Tool::Select;
            }
            if ctx.input(|i| i.key_pressed(egui::Key::B)) {
                self.tool = Tool::Pen;
            }
            if ctx.input(|i| i.key_pressed(egui::Key::E)) && !ctrl {
                self.tool = Tool::Eraser;
            }
            if ctx.input(|i| i.key_pressed(egui::Key::L)) {
                self.tool = Tool::Line;
            }
            if ctx.input(|i| i.key_pressed(egui::Key::R)) {
                self.tool = Tool::Rect;
            }
            if ctx.input(|i| i.key_pressed(egui::Key::O)) && !ctrl {
                self.tool = Tool::Ellipse;
            }
            if ctx.input(|i| i.key_pressed(egui::Key::T)) {
                self.tool = Tool::Text;
            }
            if ctx.input(|i| i.key_pressed(egui::Key::H)) {
                self.tool = Tool::Pan;
            }
        }
    }

    // ── agent showcase ──────────────────────────────────────────────

    pub fn run_agent_demo(&mut self) {
        use serde_json::json;

        let id = self.doc.add_layer(Some("AGENT INK".to_string()));
        let _ = self.doc.set_active_layer(&id);

        let commands: Vec<(&str, serde_json::Value)> = vec![
            ("draw_line", json!({"x1": 50.0, "y1": 618.0, "x2": 1030.0, "y2": 618.0, "color": [0.07,0.09,0.12,1.0], "width": 3.0})),
            ("draw_rect", json!({"x": 90.0, "y": 420.0, "w": 130.0, "h": 198.0, "filled": true, "fill": [0.82,0.85,0.88,1.0], "color": [0.07,0.09,0.12,1.0], "width": 2.0})),
            ("draw_rect", json!({"x": 240.0, "y": 360.0, "w": 120.0, "h": 258.0, "filled": true, "fill": [0.90,0.92,0.94,1.0], "color": [0.07,0.09,0.12,1.0], "width": 2.0})),
            ("draw_rect", json!({"x": 380.0, "y": 460.0, "w": 150.0, "h": 158.0, "filled": true, "fill": [0.76,0.80,0.84,1.0], "color": [0.07,0.09,0.12,1.0], "width": 2.0})),
            ("draw_rect", json!({"x": 550.0, "y": 400.0, "w": 110.0, "h": 218.0, "filled": true, "fill": [0.86,0.88,0.90,1.0], "color": [0.07,0.09,0.12,1.0], "width": 2.0})),
            ("draw_rect", json!({"x": 690.0, "y": 330.0, "w": 150.0, "h": 288.0, "filled": true, "fill": [0.72,0.76,0.80,1.0], "color": [0.07,0.09,0.12,1.0], "width": 2.0})),
            ("draw_rect", json!({"x": 870.0, "y": 480.0, "w": 120.0, "h": 138.0, "filled": true, "fill": [0.88,0.90,0.92,1.0], "color": [0.07,0.09,0.12,1.0], "width": 2.0})),
            ("draw_ellipse", json!({"x": 840.0, "y": 90.0, "w": 130.0, "h": 130.0, "filled": true, "fill": [0.98,0.90,0.78,1.0], "color": [0.86,0.15,0.15,1.0], "width": 2.0})),
            ("draw_stroke", json!({"points": [[120,380],[200,340],[260,360],[320,320]], "color": [0.07,0.09,0.12,1.0], "width": 2.0, "brush": "pencil"})),
            ("draw_stroke", json!({"points": [[700,120],[760,170],[820,140],[880,200]], "color": [0.86,0.15,0.15,1.0], "width": 3.0, "brush": "marker"})),
            ("add_text", json!({"x": 70.0, "y": 80.0, "text": "NIGHT SHIFT", "size": 46.0, "color": [0.07,0.09,0.12,1.0]})),
            ("add_bubble", json!({"x": 120.0, "y": 170.0, "w": 300.0, "h": 92.0, "text": "THE CITY NEVER SLEEPS.", "shape": "round"})),
            ("add_sfx", json!({"x": 640.0, "y": 210.0, "text": "SKREEE", "scale": 2.6, "rotation": -9.0, "color": [0.86,0.15,0.15,1.0]})),
        ];

        let mut ok = 0;
        for (name, args) in commands {
            if command::apply(&mut self.doc, name, &args).is_ok() {
                ok += 1;
            }
        }
        self.selection = Selection::None;
        self.right_tab = RightTab::Ai;
        self.status = format!("AGENT DEMO // {ok} COMMANDS APPLIED");
        self.push_log(format!("agent demo: {ok} commands"));
    }

    // ── layer inspector ─────────────────────────────────────────────

    pub fn layer_inspector(&mut self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new("LAYERS")
                .strong()
                .size(10.0)
                .color(theme::MUTED)
                .font(egui::FontId::new(10.0, egui::FontFamily::Monospace)),
        );
        ui.add_space(8.0);

        let active_id = self.doc.page.active_layer.clone();
        for idx in (0..self.doc.page.layers.len()).rev() {
            let mut layer = self.doc.page.layers[idx].clone();
            let active = self.doc.page.active_layer.as_deref() == Some(&layer.id);

            ui.horizontal(|ui| {
                let vis_btn = if layer.visible { "●" } else { "○" };
                if ui.button(vis_btn).clicked() {
                    if let Some(l) = self.doc.page.layers.get_mut(idx) {
                        l.visible = !l.visible;
                    }
                }

                egui::ComboBox::from_id_source(format!("blend_{idx}"))
                    .width(80.0)
                    .selected_text(layer.blend_mode.label())
                    .show_ui(ui, |ui| {
                        for bm in [
                            solemn_engine::comic::BlendMode::Normal,
                            solemn_engine::comic::BlendMode::Multiply,
                            solemn_engine::comic::BlendMode::Screen,
                            solemn_engine::comic::BlendMode::Overlay,
                        ] {
                            ui.selectable_value(&mut layer.blend_mode, bm, bm.label());
                        }
                    });

                ui.add_space(4.0);

                ui.label(
                    egui::RichText::new(&layer.id)
                        .size(10.0)
                        .color(if active { theme::PRIMARY_RED } else { theme::INK })
                        .font(egui::FontId::new(10.0, egui::FontFamily::Monospace)),
                );
                ui.label(
                    egui::RichText::new(format!("({} items)", layer.item_count()))
                        .size(9.0)
                        .color(theme::MUTED)
                        .font(egui::FontId::new(10.0, egui::FontFamily::Monospace)),
                );
            });
        }

        ui.add_space(16.0);
        ui.separator();
        ui.add_space(8.0);

        ui.horizontal(|ui| {
            if ui.button("ADD LAYER").clicked() {
                self.doc.add_layer(None);
            }
            if ui.button("DELETE LAYER").clicked() {
                let active = self.doc.page.active_layer.clone();
                if let Some(active_id) = active {
                    self.doc.delete_layer(&active_id);
                }
            }
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if ui.button("CLEAR LAYER").clicked() {
                let active = self.doc.page.active_layer.clone();
                if let Some(active_id) = active {
                    self.doc.clear_layer(&active_id);
                }
            }
        });
    }

    // ── panel inspector ─────────────────────────────────────────────

    pub fn panel_inspector(&mut self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new("PANELS")
                .strong()
                .size(10.0)
                .color(theme::MUTED)
                .font(egui::FontId::new(10.0, egui::FontFamily::Monospace)),
        );
        ui.add_space(8.0);

        for (i, panel) in self.doc.page.panels.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(&panel.id)
                        .size(9.0)
                        .color(theme::MUTED)
                        .font(egui::FontId::new(10.0, egui::FontFamily::Monospace)),
                );
                ui.label(
                    egui::RichText::new(format!("{:.0}×{:.0}", panel.width, panel.height))
                        .size(9.0)
                        .color(theme::MUTED)
                        .font(egui::FontId::new(10.0, egui::FontFamily::Monospace)),
                );
            });
        }

        ui.add_space(16.0);
        ui.separator();
        ui.add_space(8.0);

        ui.label(
            egui::RichText::new("LAYOUTS")
                .strong()
                .size(10.0)
                .color(theme::MUTED)
                .font(egui::FontId::new(10.0, egui::FontFamily::Monospace)),
        );
        ui.add_space(4.0);

        let templates = [
            ("4-Panel Grid", 2, 2),
            ("3-Panel Row", 1, 3),
            ("3-Panel Col", 3, 1),
            ("6-Panel Grid", 3, 2),
            ("6-Panel Grid", 2, 3),
            ("Full Splash", 1, 1),
        ];
        for (name, rows, cols) in templates {
            if ui.button(name).clicked() {
                self.doc.page.panels.clear();
                self.doc.page.layout_panels(rows, cols, 32.0, 24.0);
            }
        }
    }

    // ── bubble inspector ────────────────────────────────────────────

    pub fn bubble_inspector(&mut self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new("BUBBLES")
                .strong()
                .size(10.0)
                .color(theme::MUTED)
                .font(egui::FontId::new(10.0, egui::FontFamily::Monospace)),
        );
        ui.add_space(8.0);

        for (i, bubble) in self.doc.page.bubbles.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(&bubble.id)
                        .size(9.0)
                        .color(theme::MUTED)
                        .font(egui::FontId::new(10.0, egui::FontFamily::Monospace)),
                );
                ui.label(
                    egui::RichText::new(&bubble.text)
                        .size(9.0)
                        .color(theme::INK)
                        .font(egui::FontId::new(10.0, egui::FontFamily::Monospace)),
                );
            });
        }

        ui.add_space(16.0);
        ui.separator();
        ui.add_space(8.0);

        ui.label(
            egui::RichText::new("ADD BUBBLE")
                .strong()
                .size(10.0)
                .color(theme::MUTED)
                .font(egui::FontId::new(10.0, egui::FontFamily::Monospace)),
        );
        ui.add_space(4.0);

        let types = [
            ("Speech", BubbleShape::Round),
            ("Shout", BubbleShape::Shout),
            ("Whisper", BubbleShape::Whisper),
            ("Caption", BubbleShape::Rect),
        ];
        for (name, shape) in types {
            if ui.button(name).clicked() {
                self.doc.add_bubble(100.0, 100.0, 240.0, 100.0, "TEXT", shape);
            }
        }
    }

    // ── sfx inspector ───────────────────────────────────────────────

    pub fn sfx_inspector(&mut self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new("SFX")
                .strong()
                .size(10.0)
                .color(theme::MUTED)
                .font(egui::FontId::new(10.0, egui::FontFamily::Monospace)),
        );
        ui.add_space(8.0);

        for sfx in &self.doc.page.sound_effects {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(&sfx.id)
                        .size(9.0)
                        .color(theme::MUTED)
                        .font(egui::FontId::new(10.0, egui::FontFamily::Monospace)),
                );
                ui.label(
                    egui::RichText::new(&sfx.text)
                        .size(9.0)
                        .color(theme::INK)
                        .font(egui::FontId::new(10.0, egui::FontFamily::Monospace)),
                );
            });
        }

        ui.add_space(16.0);
        ui.separator();
        ui.add_space(8.0);

        ui.label(
            egui::RichText::new("ADD SFX")
                .strong()
                .size(10.0)
                .color(theme::MUTED)
                .font(egui::FontId::new(10.0, egui::FontFamily::Monospace)),
        );
        ui.add_space(4.0);

        if ui.button("ADD SFX").clicked() {
            self.doc.add_sfx(100.0, 100.0, "SFX");
        }
    }

    // ── text inspector ──────────────────────────────────────────────

    pub fn text_inspector(&mut self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new("TEXT")
                .strong()
                .size(10.0)
                .color(theme::MUTED)
                .font(egui::FontId::new(10.0, egui::FontFamily::Monospace)),
        );
        ui.add_space(8.0);

        for layer in &self.doc.page.layers {
            for text in &layer.texts {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(&text.id)
                            .size(9.0)
                            .color(theme::MUTED)
                            .font(egui::FontId::new(10.0, egui::FontFamily::Monospace)),
                    );
                    ui.label(
                        egui::RichText::new(&text.text)
                            .size(9.0)
                            .color(theme::INK)
                            .font(egui::FontId::new(10.0, egui::FontFamily::Monospace)),
                    );
                });
            }
        }

        ui.add_space(16.0);
        ui.separator();
        ui.add_space(8.0);

        ui.label(
            egui::RichText::new("ADD TEXT")
                .strong()
                .size(10.0)
                .color(theme::MUTED)
                .font(egui::FontId::new(10.0, egui::FontFamily::Monospace)),
        );
        ui.add_space(4.0);

        if ui.button("ADD TEXT").clicked() {
            self.doc.page.push_text(solemn_engine::comic::TextItem::new(
                "text",
                "TEXT",
                100.0,
                100.0,
                28.0,
            ));
        }
    }

    // ── AI / MCP inspector ──────────────────────────────────────────

    pub fn ai_inspector(&mut self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new("AI / MCP")
                .strong()
                .size(10.0)
                .color(theme::MUTED)
                .font(egui::FontId::new(10.0, egui::FontFamily::Monospace)),
        );
        ui.add_space(8.0);

        let running = self.server.is_some();
        let port = self.server_port;

        ui.horizontal(|ui| {
            if running {
                if ui.button("STOP SERVER").clicked() {
                    self.stop_server();
                }
            } else if ui.button("START SERVER").clicked() {
                self.start_server();
            }
            if ui.button("COPY MCP CONFIG").clicked() {
                let config = format!(
                    "{{\n  \"mcpServers\": {{\n    \"solemn4d\": {{\n      \"command\": \"node\",\n      \"args\": [\"bridge/server.mjs\"]\n    }}\n  }}\n}}"
                );
                ui.output_mut(|o| o.copied_text = config);
                self.status = "MCP STDIO CONFIG COPIED".to_string();
            }
            if ui.button("COPY HTTP URL").clicked() {
                ui.output_mut(|o| {
                    o.copied_text = format!("http://127.0.0.1:{port}/mcp");
                });
                self.status = "MCP HTTP URL COPIED".to_string();
            }
        });

        ui.add_space(16.0);
        ui.separator();
        ui.add_space(8.0);

        ui.label(
            egui::RichText::new("HOW TO CONNECT")
                .strong()
                .size(10.0)
                .color(theme::MUTED)
                .font(egui::FontId::new(10.0, egui::FontFamily::Monospace)),
        );
        ui.label(
            egui::RichText::new(
                "Use the copied stdio config for Claude Desktop, OpenCode, Cursor and other hosts that launch a command. HTTP-capable clients can POST JSON-RPC straight to /mcp. Both paths drive the same live document.",
            )
            .size(9.5)
            .color(theme::MUTED)
            .font(egui::FontId::new(10.0, egui::FontFamily::Monospace)),
        );

        ui.add_space(16.0);
        ui.separator();
        ui.add_space(8.0);

        ui.label(
            egui::RichText::new("TOOLS (26)")
                .strong()
                .size(10.0)
                .color(theme::MUTED)
                .font(egui::FontId::new(10.0, egui::FontFamily::Monospace)),
        );
        ui.add_space(4.0);

        let categories = [
            ("Structure", vec!["layout_panels", "add_panel", "delete_element"]),
            ("Drawing", vec!["draw_stroke", "draw_line", "draw_rect", "draw_ellipse"]),
            ("Lettering", vec!["add_bubble", "add_text", "add_sfx"]),
            ("Layers", vec!["add_layer", "select_layer", "set_layer", "delete_layer", "clear_layer"]),
            ("Editing", vec!["move_element", "set_element", "undo", "redo", "clear_page"]),
            ("IO", vec!["export_svg", "export_png", "save_project", "load_project", "load_demo"]),
        ];
        for (name, tools) in categories {
            ui.label(
                egui::RichText::new(name)
                    .size(9.0)
                    .color(theme::PRIMARY_RED)
                    .font(egui::FontId::new(10.0, egui::FontFamily::Monospace)),
            );
            ui.label(
                egui::RichText::new(tools.join(", "))
                    .size(9.0)
                    .color(theme::INK)
                    .font(egui::FontId::new(10.0, egui::FontFamily::Monospace)),
            );
            ui.add_space(4.0);
        }
    }
}

// ── colour helpers ──────────────────────────────────────────────────

pub fn color_to_array(color: Color32) -> [f32; 4] {
    [
        color.r() as f32 / 255.0,
        color.g() as f32 / 255.0,
        color.b() as f32 / 255.0,
        color.a() as f32 / 255.0,
    ]
}

pub fn color_from_array(color: [f32; 4]) -> Color32 {
    Color32::from_rgba_unmultiplied(
        (color[0].clamp(0.0, 1.0) * 255.0) as u8,
        (color[1].clamp(0.0, 1.0) * 255.0) as u8,
        (color[2].clamp(0.0, 1.0) * 255.0) as u8,
        (color[3].clamp(0.0, 1.0) * 255.0) as u8,
    )
}

pub fn scaled_color(color: [f32; 4], opacity: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(
        (color[0].clamp(0.0, 1.0) * 255.0) as u8,
        (color[1].clamp(0.0, 1.0) * 255.0) as u8,
        (color[2].clamp(0.0, 1.0) * 255.0) as u8,
        (color[3].clamp(0.0, 1.0) * opacity.clamp(0.0, 1.0) * 255.0) as u8,
    )
}

pub fn panel_rect(panel: &Panel) -> Rect {
    Rect::from_min_size(
        egui::pos2(panel.x, panel.y),
        egui::vec2(panel.width.max(1.0), panel.height.max(1.0)),
    )
}

pub fn bubble_rect(bubble: &Bubble) -> Rect {
    Rect::from_min_size(
        egui::pos2(bubble.x, bubble.y),
        egui::vec2(bubble.width.max(1.0), bubble.height.max(1.0)),
    )
}

pub fn sfx_rect(sfx: &SoundEffect) -> Rect {
    let size = (28.0 * sfx.scale.max(0.25)).max(10.0);
    let width = size * 0.62 * sfx.text.chars().count().max(1) as f32;
    Rect::from_min_size(
        egui::pos2(sfx.x, sfx.y - size * 0.9),
        egui::vec2(width.max(size), size * 1.25),
    )
}

pub fn text_rect(text: &TextItem) -> Rect {
    let size = text.size.max(1.0);
    let width = size * 0.62 * text.text.chars().count().max(1) as f32;
    Rect::from_min_size(
        egui::pos2(text.x, text.y),
        egui::vec2(width.max(size), size * 1.25),
    )
}

impl eframe::App for SolemnApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.pump_jobs();
        self.shortcuts(ctx);

        top_bar(self, ctx);
        bottom_bar(self, ctx);
        left_panel(self, ctx);
        right_panel(self, ctx);
        self.canvas(ctx);

        ctx.request_repaint_after(std::time::Duration::from_millis(60));
    }
}
