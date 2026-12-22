//! Solemn4D application shell.

mod canvas;
pub mod form_derivation;
mod panels;
mod terminal;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::sync::mpsc::{channel, Receiver, Sender};

use eframe::egui::{self, Color32, FontFamily, FontId, Pos2, Rect, Rounding, Stroke, Vec2};
use image::GenericImageView;
use solemn_engine::asset::AssetLibrary;
use solemn_engine::comic::{Bubble, BubbleShape, Panel, ShapeItem, ShapeKind, SoundEffect, TextItem};
use solemn_engine::command;
use solemn_engine::document::Document;
use solemn_engine::server::{self, Job, ServerHandle};
use solemn_engine::smooth::{self, BrushPreset, PressureCurve, LazyBrush, LazyBrushConfig, stroke_width};
use solemn_engine::stroke::{Point, BrushType};
use solemn_engine::stroke::Stroke as EngineStroke;
use solemn_engine::kernel;
use solemn_engine::kernel::document::MarkId;
use solemn_engine::construct::fieldlang::Backdrop;
use solemn_engine::construct::plate::{Plate, PLATE_VERSION};

use crate::icons::{self, Icon};
use crate::theme;
use panels::{top_bar, bottom_bar, left_panel, right_panel};
use serde_json;

/// Key of the Form plate inside the project's `snapshots` map.
const FORM_PLATE_KEY: &str = "construct.plate";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Select,
    Hand,
    Move,
    Pen,
    Eraser,
    Line,
    Rect,
    Ellipse,
    Bezier,
    Text,
    Bubble,
    PanelCutter,
    Perspective,
    Screentone,
    EffectLines,
    Eyebrow,
    Mask,
    FormEdit,
    FormDerive,
}

impl Tool {
    pub const ALL: [Tool; 19] = [
        Tool::Select,
        Tool::Hand,
        Tool::Move,
        Tool::Pen,
        Tool::Eraser,
        Tool::Line,
        Tool::Rect,
        Tool::Ellipse,
        Tool::Bezier,
        Tool::Text,
        Tool::Bubble,
        Tool::PanelCutter,
        Tool::Perspective,
        Tool::Screentone,
        Tool::EffectLines,
        Tool::Eyebrow,
        Tool::Mask,
        Tool::FormEdit,
        Tool::FormDerive,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Tool::Select => "Select",
            Tool::Hand => "Pan",
            Tool::Move => "Move",
            Tool::Pen => "Pen",
            Tool::Eraser => "Eraser",
            Tool::Line => "Line",
            Tool::Rect => "Rect",
            Tool::Ellipse => "Ellipse",
            Tool::Bezier => "Bezier",
            Tool::Text => "Text",
            Tool::Bubble => "Bubble",
            Tool::PanelCutter => "Panel",
            Tool::Perspective => "Perspective",
            Tool::Screentone => "Screentone",
            Tool::EffectLines => "FX Lines",
            Tool::Eyebrow => "Eyebrow",
            Tool::Mask => "Mask",
            Tool::FormEdit => "Form Edit",
            Tool::FormDerive => "Derive",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Tool::Select => "V",
            Tool::Hand => "H",
            Tool::Move => "M",
            Tool::Pen => "B",
            Tool::Eraser => "E",
            Tool::Line => "L",
            Tool::Rect => "R",
            Tool::Ellipse => "O",
            Tool::Bezier => "Z",
            Tool::Text => "T",
            Tool::Bubble => "Q",
            Tool::PanelCutter => "C",
            Tool::Perspective => "P",
            Tool::Screentone => "S",
            Tool::EffectLines => "F",
            Tool::Eyebrow => "Y",
            Tool::Mask => "K",
            Tool::FormEdit => "X",
            Tool::FormDerive => "D",
        }
    }

    pub fn icon(self) -> crate::icons::Icon {
        use crate::icons::Icon;
        match self {
            Tool::Select => Icon::Cursor,
            Tool::Hand => Icon::Hand,
            Tool::Move => Icon::Move,
            Tool::Pen => Icon::Pen,
            Tool::Eraser => Icon::Eraser,
            Tool::Line => Icon::Line,
            Tool::Rect => Icon::Rect,
            Tool::Ellipse => Icon::Ellipse,
            Tool::Bezier => Icon::Pen,
            Tool::Text => Icon::Text,
            Tool::Bubble => Icon::Bubble,
            Tool::PanelCutter => Icon::Panel,
            Tool::Perspective => Icon::Perspective,
            Tool::Screentone => Icon::Halftone,
            Tool::EffectLines => Icon::Burst,
            Tool::Eyebrow => Icon::Pen,
            Tool::Mask => Icon::Mask,
            Tool::FormEdit => Icon::Cursor,
            Tool::FormDerive => Icon::Spark,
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
    Terminal,
    Form,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Selection {
    None,
    Panel(usize),
    Bubble(usize),
    Sfx(usize),
    Text(usize, usize),
    Bezier(usize, bool), // shape index, true=p1, false=p2
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DragState {
    None,
    Stroke,
    Shape,
    Move,
    Resize(usize),
    BezierHandle(usize, bool), // shape index, true=p1, false=p2
    Pan,
}

/// A composed opening study for the drawing language. The script lives in the
/// engine so it can be validated in unit tests (see `kernel::compiler`).
pub const DEMO_KERNEL_SCRIPT: &str = solemn_engine::kernel::compiler::DEMO_SCRIPT;

pub struct SolemnApp {
    pub doc: Document,
    pub doc_server: Arc<Mutex<Document>>,
    pub library: AssetLibrary,
    pub tool: Tool,
    pub color: Color32,
    pub opacity: f32,
    pub brush_preset: BrushPreset,
    pub active_preset: usize,
    pub brush_presets: Vec<BrushPreset>,
    pub zoom: f32,
    pub pan: Vec2,
    pub centered: bool,
    pub fit_zoom: f32,
    pub show_grid: bool,
    pub show_inspector: bool,
    pub show_command: bool,
    pub command_query: String,
    pub cursor_page: Pos2,
    pub page_number: u32,
    pub right_tab: RightTab,
    // ── built-in AI draw frontend (no opencode/PTY/tokens required to start) ──
    pub ai_prompt: String,
    pub ai_spec: String,
    pub ai_endpoint: String,
    pub ai_api_key: String,
    pub ai_model: String,
    pub ai_log: Vec<String>,
    pub selection: Selection,
    pub drag: DragState,
    pub current_stroke: Option<EngineStroke>,
    pub lazy_brush: LazyBrush,
    pub shape_start: Option<Pos2>,
    pub shape_end: Pos2,
    pub bezier_p1: Pos2,
    pub bezier_p2: Pos2,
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
    /// Shapes held back while a page replay assembles them in order.
    pub replay_shapes: Vec<(ShapeItem, f32)>,
    // ── side terminal ──────────────────────────────────────────────
    pub terminal: Option<terminal::TerminalState>,
    pub terminal_error: Option<String>,
    // ── kernel drawing language ────────────────────────────────────
    pub kernel_doc: solemn_engine::kernel::Document,
    pub kernel_prompt: String,
    pub kernel_log: Vec<String>,
    pub kernel_file: String,
    pub kernel_image_path: String,
    pub kernel_component_name: String,
    pub kernel_component_scale: f32,
    pub kernel_component_dx: f32,
    pub kernel_component_dy: f32,
    pub kernel_style_preset: String,
    pub kernel_extract_mode: String,
    pub kernel_image_dir: String,
    pub kernel_image_list: Vec<String>,
    /// Active live redraw animation: a swarm of virtual pens drawing the
    /// freshly vectorized kernel document stroke by stroke.
    pub kernel_anim: Option<KernelAnim>,
    /// Background redraw worker (keeps the UI responsive while vectorizing).
    pub kernel_job_rx: Option<std::sync::mpsc::Receiver<RedrawJobResult>>,
    pub kernel_job_pending: bool,
    /// Coarse source-colour underpainting drawn beneath the ink.
    pub kernel_wash: Option<solemn_engine::vectorize::ColorWash>,
    pub kernel_wash_on: bool,
    /// When true the canvas hides the demo comic and shows only the redraw.
    pub redraw_focus: bool,
    /// Original demo page size, restored when leaving redraw focus.
    pub demo_page_size: (f32, f32),
    /// Dev hook: `SOLEMN_REDRAW_PATH` triggers one redraw on the first frame.
    pub autorun_redraw_done: bool,
    /// Ink Studio: the editable Ink→Mark plate mode.
    pub ink: crate::ink_studio::InkStudio,
    pub ink_mode: bool,
    /// Form Derivation: the live Form → Project → Select → Hand pipeline.
    pub form: crate::app::form_derivation::FormDerivation,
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

/// One compiled stroke queued for the live redraw animation.
#[derive(Clone, Debug)]
pub struct KernelAnimStroke {
    /// x, y, pressure — already in kernel page coordinates.
    pub points: Vec<[f32; 3]>,
    pub color: [f32; 4],
    pub width: f32,
    /// Seconds after the animation starts before this stroke begins.
    pub start: f32,
    /// Seconds this stroke takes to draw.
    pub duration: f32,
    /// Which virtual pen draws it (0..buckets-1).
    pub bucket: usize,
}

/// A live "agent swarm" redraw: compiled strokes plus playback clock.
#[derive(Clone, Debug, Default)]
pub struct KernelAnim {
    pub strokes: Vec<KernelAnimStroke>,
    pub elapsed: f32,
    pub buckets: usize,
    pub total: f32,
    pub done: bool,
}

/// What the background redraw worker sends back to the UI thread.
pub struct RedrawJobResult {
    pub ops: Vec<solemn_engine::kernel::Op>,
    /// Coarse source-colour underpainting cells (already fitted to the page).
    pub wash: Option<solemn_engine::vectorize::ColorWash>,
    pub marks: usize,
    pub width: u32,
    pub height: u32,
    pub file: String,
    pub mode: String,
    pub preset_label: String,
    pub error: Option<String>,
}

impl SolemnApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let library = AssetLibrary::load("assets/library.json").unwrap_or_default();
        // The studio opens on a blank sheet. The boot-time "THE CARTOGRAPHER"
        // comic is deliberately NOT loaded: the first marks on screen should be
        // the agent's own construction, not a hardcoded demo.
        let mut doc = Document::new("UNTITLED");
        if doc.page.layers.is_empty() {
            doc.add_layer(Some("INK".to_string()));
        }
        doc.library = library.clone();
        let demo_page_size = (doc.page.width, doc.page.height);
        let (job_tx, job_rx) = channel();
        let doc_server = Arc::new(Mutex::new(doc.clone()));

        let mut app = Self {
            doc,
            doc_server,
            library,
            tool: Tool::Pen,
            color: theme::INK,
            opacity: 1.0,
            brush_preset: BrushPreset::ink(),
            active_preset: 0,
            brush_presets: vec![
                BrushPreset::ink(),
                BrushPreset::pencil(),
                BrushPreset::marker(),
                BrushPreset::airbrush(),
                BrushPreset::eraser(),
            ],
            zoom: 1.0,
            pan: Vec2::ZERO,
            centered: false,
            fit_zoom: 0.0,
            show_grid: false,
            show_inspector: true,
            show_command: false,
            command_query: String::new(),
            cursor_page: Pos2::ZERO,
            page_number: 1,
            right_tab: RightTab::Layers,
            ai_prompt: String::new(),
            ai_spec: String::new(),
            ai_endpoint: String::new(),
            ai_api_key: String::new(),
            ai_model: String::new(),
            ai_log: vec!["AI DRAW // ready".to_string()],
            selection: Selection::None,
            drag: DragState::None,
            current_stroke: None,
            lazy_brush: LazyBrush::new(LazyBrushConfig::default()),
            shape_start: None,
            shape_end: Pos2::ZERO,
            bezier_p1: Pos2::ZERO,
            bezier_p2: Pos2::ZERO,
            last_page: Pos2::ZERO,
            last_paint_pos: None,
            resize_orig: None,
            status: "READY // BLANK CANVAS".to_string(),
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
            replay_shapes: Vec::new(),
            terminal: None,
            terminal_error: None,
              kernel_doc: solemn_engine::kernel::Document::new(),
              kernel_prompt: String::new(),
              kernel_log: vec!["KERNEL // ready".to_string()],
              kernel_file: "drawing.solemn".to_string(),
              kernel_image_path: String::new(),
              kernel_component_name: String::new(),
              kernel_component_scale: 1.0,
              kernel_component_dx: 0.0,
              kernel_component_dy: 0.0,
              kernel_style_preset: "Manga Ink".to_string(),
              kernel_extract_mode: "auto".to_string(),
              kernel_image_dir: "C:\\Users\\PRAISE\\Downloads\\Solemn4D_demo".to_string(),
              kernel_image_list: Vec::new(),
              kernel_anim: None,
              kernel_job_rx: None,
              kernel_job_pending: false,
              kernel_wash: None,
              kernel_wash_on: true,
              redraw_focus: false,
              demo_page_size,
              autorun_redraw_done: false,
              ink: crate::ink_studio::InkStudio::new(),
              ink_mode: false,
              form: crate::app::form_derivation::FormDerivation::new(),
        };
        app.kernel_refresh_images();
        app.status = "READY // BLANK CANVAS".to_string();
        if std::env::var_os("SOLEMN_INK").is_some() {
            // Live drawing demo: land directly on the FORM plate with the
            // select tool armed, not inside the legacy Ink Studio.
            app.tool = Tool::FormEdit;
            app.right_tab = RightTab::Form;
            app.show_inspector = true;
            app.status = "FORM // LIVE INK".to_string();
        }
        if std::env::var_os("SOLEMN_STUDIO").is_some() {
            app.ink_mode = true;
        }
        if std::env::var_os("SOLEMN4D_TERM").is_some() {
            app.right_tab = RightTab::Terminal;
        }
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
            match server::spawn(&addr, self.job_tx.clone(), wake, self.doc_server.clone()) {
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
                    let result = if name.starts_with("ink_") {
                        self.dispatch_ink(&name, &job.args)
                    } else {
                        command::dispatch(&mut self.doc, &job.name, &job.args)
                    };
                    let ok = result
                        .get("ok")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    if name != "get_scene" {
                        self.status = if ok {
                            format!("MCP // {name} OK")
                        } else {
                            format!("MCP // {name} FAILED")
                        };
                        self.push_log(format!("{name} {}", if ok { "ok" } else { "failed" }));
                    }
                    if ok && matches!(name.as_str(), "compile_storyboard" | "agent_replay") {
                        // Agent-authored work lands on the board and replays
                        // its real marks instead of snapping in fully formed.
                        self.start_replay();
                    }
                    let _ = job.reply.send(result);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => break,
            }
        }
        // Sync to server document so MCP readers don't block on egui frames.
        *self.doc_server.lock().unwrap() = self.doc.clone();
    }

    /// Synchronous live Ink ops handled on the UI thread. Every op mutates the
    /// structured form log, draws only its delta, and journals the source.
    fn dispatch_ink(&mut self, name: &str, args: &serde_json::Value) -> serde_json::Value {
        let res = match name {
            "ink_append" => args
                .get("form")
                .and_then(|v| v.as_str())
                .ok_or_else(|| "ink_append needs `form`".to_string())
                .and_then(|form| self.form.ink_append(form)),
            "ink_replace" => {
                let id = args.get("id").and_then(|v| v.as_u64());
                let form = args.get("form").and_then(|v| v.as_str());
                match (id, form) {
                    (Some(id), Some(form)) => self.form.ink_replace(id, form),
                    _ => Err("ink_replace needs `id` and `form`".into()),
                }
            }
            "ink_erase" => {
                let id = args.get("id").and_then(|v| v.as_u64());
                let mark = args.get("mark").and_then(|v| v.as_u64()).map(|v| v as usize);
                self.form.ink_erase(id, mark)
            }
            "ink_undo" => {
                self.form.undo();
                Ok(serde_json::json!({"ok": true, "total": self.form.marks.len()}))
            }
            "ink_redo" => {
                self.form.redo();
                Ok(serde_json::json!({"ok": true, "total": self.form.marks.len()}))
            }
            "ink_clear" => {
                self.form.clear_canvas();
                Ok(serde_json::json!({"ok": true, "total": 0}))
            }
            "ink_state" => Ok(self.form.ink_state()),
            "ink_forms" => Ok(self.form.ink_forms()),
            "ink_export" => {
                let path = args.get("path").and_then(|v| v.as_str());
                self.form.ink_export(path)
            }
            "ink_ping" => Ok(serde_json::json!({"ok": true, "pong": true})),
            _ => Err(format!("unknown ink op {name}")),
        };
        match res {
            Ok(mut v) => {
                if v.get("ok").is_none() {
                    v["ok"] = serde_json::json!(true);
                }
                self.ctx.request_repaint();
                v
            }
            Err(e) => {
                self.form.error = Some(e.clone());
                self.ctx.request_repaint();
                serde_json::json!({"ok": false, "error": e})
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
        if self.form_view_active() {
            self.form.undo();
            self.form.invalidate_all();
            self.status = "FORM UNDO".to_string();
            return;
        }
        if self.doc.undo() {
            self.selection = Selection::None;
            self.status = "UNDO".to_string();
        } else {
            self.status = "NOTHING TO UNDO".to_string();
        }
    }

    pub fn redo(&mut self) {
        if self.form_view_active() {
            self.form.redo();
            self.form.invalidate_all();
            self.status = "FORM REDO".to_string();
            return;
        }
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
                // The Form plate travels with the document in `snapshots`.
                let mut note = String::new();
                if let Some(v) = self.doc.snapshots.get(FORM_PLATE_KEY) {
                    match serde_json::from_value::<Plate>(v.clone()) {
                        Ok(plate) if plate.version <= PLATE_VERSION => {
                            self.form.restore_plate(&plate);
                            note = format!(" · FORM {} MARKS", self.form.marks.len());
                        }
                        Ok(plate) => {
                            self.status = format!(
                                "OPENED // {} · FORM FORMAT {} UNSUPPORTED",
                                self.project_path, plate.version
                            );
                            return;
                        }
                        Err(err) => {
                            self.status = format!(
                                "OPENED // {} · FORM RESTORE FAILED // {err}",
                                self.project_path
                            );
                            return;
                        }
                    }
                }
                self.status = format!("OPENED // {}{note}", self.project_path);
            }
            Err(err) => self.status = format!("OPEN FAILED // {err}"),
        }
    }

    pub fn save_project(&mut self) {
        // Persist the Form plate (source + params + marks + layer state) in
        // the project file alongside the document.
        let plate = self.form.to_plate();
        match serde_json::to_value(&plate) {
            Ok(v) => {
                self.doc.snapshots.insert(FORM_PLATE_KEY.to_string(), v);
            }
            Err(err) => {
                self.status = format!("SAVE FAILED // {err}");
                return;
            }
        }
        match self.doc.save(&self.project_path) {
            Ok(()) => {
                self.status = format!(
                    "SAVED // {} ({} form marks)",
                    self.project_path,
                    plate.marks.len()
                )
            }
            Err(err) => self.status = format!("SAVE FAILED // {err}"),
        }
    }

    pub fn export_svg(&mut self) {
        // When a Form derivation is on the canvas it is the content of the
        // page, so export the plate through the engine's vector backend,
        // respecting the FORM panel's layer visibility / opacity / order.
        if !self.form.marks.is_empty() {
            let marks: Vec<solemn_engine::construct::Mark> = self
                .form
                .marks
                .iter()
                .filter_map(|m| {
                    let li = form_derivation::layer_of(m.role);
                    if !self.form.vis[li] {
                        return None;
                    }
                    let mut m = m.clone();
                    m.color[3] *= self.form.op[li].clamp(0.0, 1.0);
                    Some(m)
                })
                .collect();
            let order: Vec<solemn_engine::construct::Role> = self
                .form
                .order
                .iter()
                .map(|&l| match l {
                    0 => solemn_engine::construct::Role::Flat,
                    1 => solemn_engine::construct::Role::Construction,
                    2 => solemn_engine::construct::Role::Hatch,
                    3 => solemn_engine::construct::Role::Interior,
                    4 => solemn_engine::construct::Role::Contour,
                    _ => solemn_engine::construct::Role::Accent,
                })
                .collect();
            let svg = solemn_engine::construct::svg::marks_to_svg_ordered(
                &marks,
                Some(&self.form.backdrop),
                form_derivation::FORM_W,
                form_derivation::FORM_H,
                &order,
            );
            let res = std::path::Path::new(&self.export_path)
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .map(std::fs::create_dir_all)
                .unwrap_or(Ok(()))
                .and_then(|_| std::fs::write(&self.export_path, svg));
            match res {
                Ok(()) => self.status = format!("EXPORTED // {} (form plate)", self.export_path),
                Err(err) => self.status = format!("EXPORT FAILED // {err}"),
            }
            return;
        }
        match self.doc.export_svg(&self.export_path) {
            Ok(()) => self.status = format!("EXPORTED // {}", self.export_path),
            Err(err) => self.status = format!("EXPORT FAILED // {err}"),
        }
    }

    pub fn load_demo(&mut self) {
        self.load_storyboard_demo();
    }

    /// Load the data-authored page from `docs/storyboard-spec.json` through
    /// the same `compile_storyboard` tool an external agent uses. The old
    /// hand-coded demo is gone: startup art is a spec, not a Rust scene.
    pub fn load_storyboard_demo(&mut self) {
        self.doc = Document::new("THE CARTOGRAPHER");
        let Some(path) = storyboard_spec_path() else {
            self.status = "DEMO FAILED // docs/storyboard-spec.json not found".to_string();
            return;
        };
        let args = serde_json::json!({
            "file": path.to_string_lossy(),
            "page": 1,
            "render": false
        });
        match command::apply(&mut self.doc, "compile_storyboard", &args) {
            Ok(_) => {
                self.library = self.doc.library.clone();
                self.selection = Selection::None;
                self.centered = false;
                self.status = "STORYBOARD // THE CARTOGRAPHER".to_string();
                self.push_log(format!(
                    "storyboard demo: {} panels // spec-driven",
                    self.doc.page.panels.len()
                ));
                self.start_replay();
            }
            Err(err) => {
                self.status = format!("DEMO FAILED // {err}");
                self.push_log(format!("storyboard demo failed: {err}"));
            }
        }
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

    pub fn screen_to_form_page(&self, p: Pos2) -> solemn_engine::construct::V2 {
        self.form.screen_to_form_page(self.canvas_rect, p)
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
        self.fit_zoom = self.zoom;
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
            Selection::Bezier(_, _) => None,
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
        // Hit-test Bezier handles: check distance to control points.
        // Both p and shape.bezier_p1/p2 are in page space.
        for (li, layer) in self.doc.page.layers.iter().enumerate().rev() {
            if !layer.visible {
                continue;
            }
            for (si, shape) in layer.shapes.iter().enumerate().rev() {
                if !shape.visible {
                    continue;
                }
                if let ShapeKind::Bezier = shape.kind {
                    let handle_dist = 10.0 / self.zoom;
                    let hp1 = egui::pos2(shape.bezier_p1[0], shape.bezier_p1[1]);
                    let hp2 = egui::pos2(shape.bezier_p2[0], shape.bezier_p2[1]);
                    if (p - hp1).length() < handle_dist {
                        return Selection::Bezier(si, true);
                    }
                    if (p - hp2).length() < handle_dist {
                        return Selection::Bezier(si, false);
                    }
                }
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
            Selection::Bezier(si, _) => {
                if let Some(layer) = self.doc.page.layers.iter_mut().find(|l| l.visible) {
                    if let Some(shape) = layer.shapes.get_mut(si) {
                        if let ShapeKind::Bezier = shape.kind {
                            shape.x1 += dx;
                            shape.y1 += dy;
                            shape.x2 += dx;
                            shape.y2 += dy;
                            shape.bezier_p1[0] += dx;
                            shape.bezier_p1[1] += dy;
                            shape.bezier_p2[0] += dx;
                            shape.bezier_p2[1] += dy;
                        }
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
            Selection::Text(li, ti) => {
                if let Some(layer) = self.doc.page.layers.get_mut(li) {
                    if let Some(t) = layer.texts.get_mut(ti) {
                        t.x = min_x;
                        t.y = min_y;
                    }
                }
            }
            Selection::Sfx(i) => {
                if let Some(s) = self.doc.page.sound_effects.get_mut(i) {
                    s.x = min_x;
                    s.y = min_y;
                }
            }
            Selection::Bezier(_, _) => {}
            Selection::None => {}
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
            Selection::Bezier(si, _) => {
                let layer_idx = self.doc.page.layers.iter().position(|l| l.visible);
                if let Some(li) = layer_idx {
                    if si < self.doc.page.layers[li].shapes.len() {
                        self.doc.begin_undo();
                        self.doc.page.layers[li].shapes.remove(si);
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
        // A focused side terminal owns the keyboard: every keystroke belongs
        // to the shell/opencode, not to canvas tools or app shortcuts.
        if self.right_tab == RightTab::Terminal
            && self
                .terminal
                .as_ref()
                .map(|t| t.focused)
                .unwrap_or(false)
        {
            return;
        }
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
        if ctrl && ctx.input(|i| i.key_pressed(egui::Key::N)) {
            self.new_doc();
        }
        if ctrl && ctx.input(|i| i.key_pressed(egui::Key::K)) {
            self.show_command = true;
            self.command_query.clear();
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.show_command = false;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Delete)) && !ctx.wants_keyboard_input() {
            if self.form_view_active() {
                self.form.delete_selected();
                self.form.invalidate_all();
            } else {
                self.delete_selection();
            }
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Tab)) && !ctx.wants_keyboard_input() {
            self.show_inspector = !self.show_inspector;
        }

        if !ctx.wants_keyboard_input() && !self.show_command {
            for (key, tool) in [
                (egui::Key::V, Tool::Select),
                (egui::Key::B, Tool::Pen),
                (egui::Key::E, Tool::Eraser),
                (egui::Key::L, Tool::Line),
                (egui::Key::R, Tool::Rect),
                (egui::Key::O, Tool::Ellipse),
                (egui::Key::T, Tool::Text),
                (egui::Key::H, Tool::Hand),
                (egui::Key::M, Tool::Move),
                (egui::Key::Q, Tool::Bubble),
                (egui::Key::C, Tool::PanelCutter),
                (egui::Key::P, Tool::Perspective),
                (egui::Key::S, Tool::Screentone),
                (egui::Key::F, Tool::EffectLines),
                (egui::Key::Y, Tool::Eyebrow),
                (egui::Key::K, Tool::Mask),
            ] {
                if ctx.input(|i| i.key_pressed(key)) && !ctrl {
                    self.tool = tool;
                }
            }
        }
    }

    // ── agent showcase ──────────────────────────────────────────────

    pub fn run_agent_demo(&mut self) {
        self.load_storyboard_demo();
        self.right_tab = RightTab::Ai;
        self.status = "AGENT DEMO // SPEC-DRIVEN STORYBOARD".to_string();
        self.push_log("storyboard demo: semantic spec -> compiled page".to_string());
    }

    /// Replay the page's committed art as a live agent drawing. Committed
    /// strokes and shapes are hidden while the replay assembles them in order,
    /// then the real page is revealed when the replay ends.
    pub fn start_replay(&mut self) {
        let mut live = Vec::new();
        let mut shapes = Vec::new();
        for layer in &self.doc.page.layers {
            if !layer.visible {
                continue;
            }
            let opacity = layer.opacity.clamp(0.0, 1.0);
            for shape in &layer.shapes {
                if shape.visible {
                    shapes.push((shape.clone(), opacity));
                }
            }
            for s in &layer.strokes {
                if s.points.len() >= 2 {
                    live.push(solemn_engine::document::AgentStroke {
                        points: s.points.clone(),
                        color: s.color,
                        width: s.width,
                        session: "replay".to_string(),
                        t: 1.0,
                    });
                }
            }
        }
        if live.is_empty() && shapes.is_empty() {
            self.status = "REPLAY // NOTHING TO DRAW".to_string();
            return;
        }
        let strokes = live.len();
        let shape_count = shapes.len();
        self.doc.agent_strokes = live;
        self.replay_shapes = shapes;
        self.doc.agent_session = Some("replay".to_string());
        self.doc.agent_phase = 0.0;
        self.agent_phase = 0.0;
        self.agent_session = None; // force the canvas to reset its clock
        self.status = format!("REPLAY // {shape_count} SHAPES // {strokes} STROKES");
        self.push_log(format!("replay: {shape_count} shapes, {strokes} strokes"));
    }
    pub fn form_inspector(&mut self, ui: &mut egui::Ui) {
        use panels::{mini_button, section_header};

        section_header(ui, icons::Icon::Nodes, "FORM DERIVATION");
        ui.add_space(2.0);

        // Live pipeline status.
        ui.horizontal_wrapped(|ui| {
            let tag = if self.form.error.is_some() { "ERROR" } else { "LIVE" };
            ui.label(micro_text(tag));
            ui.label(micro_text(&format!("· {}", self.form.status)));
        });
        if let Some(err) = &self.form.error {
            ui.colored_label(theme::PRIMARY_RED, err);
        }
        ui.label(micro_text(&format!("SRC  {}", self.form.name)));
        ui.add_space(4.0);

        // ── form parameters (live re-derive) ──
        ui.label(micro_text("FORM PARAMETERS"));
        let mut changed = false;
        for (p, v) in self.form.params.iter_mut() {
            ui.horizontal(|ui| {
                ui.add_sized(
                    [80.0, 16.0],
                    egui::Label::new(micro_text(&p.name.to_uppercase())),
                );
                let resp = ui.add(
                    egui::Slider::new(v, p.min..=p.max)
                        .show_value(true)
                        .fixed_decimals(2),
                );
                if resp.changed() {
                    changed = true;
                }
            });
        }
        if changed {
            self.form.params_dirty = true;
            // Non-blocking: a draft streams in while dragging, full quality
            // follows automatically once the drag settles.
            self.form.mark_dirty();
        }
        if !ui.input(|i| i.pointer.any_down()) {
            self.form.params_dirty = false;
        }

        ui.add_space(6.0);

        // ── authoring tools ──
        ui.label(micro_text("EDIT MARKS"));
        ui.horizontal_wrapped(|ui| {
            let erase_active =
                self.tool == Tool::FormEdit && matches!(self.form.drag, form_derivation::FormDrag::Erase);
            let brush_active =
                self.tool == Tool::FormEdit && matches!(self.form.drag, form_derivation::FormDrag::Brush);
            if mini_button(ui, "SELECT / DRAG", self.tool == Tool::FormEdit && !erase_active && !brush_active)
                .clicked()
            {
                self.tool = Tool::FormEdit;
                self.form.drag = form_derivation::FormDrag::None;
            }
            if mini_button(ui, "BRUSH", brush_active)
                .on_hover_text("Draw on the plate: the stroke is appended to the Ink source as a (gesture ...) form and re-evaluated")
                .clicked()
            {
                self.tool = Tool::FormEdit;
                self.form.drag = form_derivation::FormDrag::Brush;
            }
            if mini_button(ui, "ERASE", erase_active).clicked() {
                self.tool = Tool::FormEdit;
                self.form.drag = form_derivation::FormDrag::Erase;
            }
            if mini_button(ui, "UNDO", false).clicked() {
                self.form.undo();
            }
            if mini_button(ui, "REDO", false).clicked() {
                self.form.redo();
            }
            if mini_button(ui, "CLEAR", false)
                .on_hover_text("Blank the canvas: drops marks and writes a blank Ink source")
                .clicked()
            {
                self.form.clear_canvas();
                self.tool = Tool::FormEdit;
            }
            if mini_button(ui, "DELETE", self.form.sel.is_some())
                .on_hover_text("Delete the selected mark")
                .clicked()
            {
                self.form.delete_selected();
            }
        });
        if let Some(i) = self.form.sel {
            if let Some(m) = self.form.marks.get(i) {
                let info = format!(
                    "SEL {:03} · {} · {}",
                    i,
                    format!("{:?}", m.role).to_uppercase(),
                    if m.fill { "FILL" } else { "STROKE" }
                );
                ui.label(micro_text(&info));
            }
        } else {
            ui.label(micro_text("NO SELECTION"));
        }

        ui.add_space(6.0);

        // ── layers ──
        ui.label(micro_text("LAYERS  ·  BOTTOM -> TOP"));
        let names = ["FLAT", "CONSTRUCTION", "HATCH", "INTERIOR", "CONTOUR", "ACCENT"];
        let mut mutated = false;
        let mut toggle: Option<usize> = None;
        let mut swap: Option<(usize, usize)> = None;
        let mut op_changed = false;
        for k in (0..6).rev() {
            let l = self.form.order[k];
            ui.horizontal(|ui| {
                let eye = if self.form.vis[l] { Icon::Eye } else { Icon::EyeOff };
                if panels::icon_button(ui, eye, 18.0, false, "Toggle layer visibility").clicked() {
                    toggle = Some(l);
                }
                ui.add_sized([64.0, 16.0], egui::Label::new(micro_text(names[l])));
                let resp = ui.add(
                    egui::Slider::new(&mut self.form.op[l], 0.0..=1.0)
                        .show_value(true)
                        .fixed_decimals(1),
                );
                if resp.changed() {
                    op_changed = true;
                }
                if k < 5 && mini_button(ui, "UP", false).clicked() {
                    swap = Some((k, k + 1));
                }
                if k > 0 && mini_button(ui, "DN", false).clicked() {
                    swap = Some((k, k - 1));
                }
            });
        }
        if let Some(l) = toggle {
            self.form.push_undo();
            self.form.vis[l] = !self.form.vis[l];
            mutated = true;
        }
        if let Some((a, b)) = swap {
            self.form.push_undo();
            self.form.order.swap(a, b);
            mutated = true;
        }
        if op_changed {
            mutated = true;
        }
        if mutated {
            self.form.invalidate_all();
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if mini_button(ui, "RELOAD INK", false).clicked() {
                if let Some(path) = self.form.path.clone() {
                    if let Ok(src) = std::fs::read_to_string(&path) {
                        self.form.load("FORM: HEAD", &src, Some(path));
                    }
                }
            }
        });
    }

    pub fn layer_inspector(&mut self, ui: &mut egui::Ui) {
        use panels::{icon_button, list_row, mini_button, section_header};

        section_header(ui, icons::Icon::Brush, "MEDIUM");
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            for (i, preset) in self.brush_presets.iter().enumerate() {
                let name = preset.name.to_uppercase();
                if mini_button(ui, &name, self.active_preset == i).clicked() {
                    self.active_preset = i;
                    self.brush_preset = self.brush_presets[i].clone();
                }
            }
        });
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.label(micro_text("SIZE"));
            ui.add(
                egui::Slider::new(&mut self.brush_preset.base_width, 0.5..=48.0)
                    .show_value(true)
                    .fixed_decimals(1),
            );
        });
        ui.horizontal(|ui| {
            ui.label(micro_text("FLOW"));
            ui.add(egui::Slider::new(&mut self.opacity, 0.05..=1.0).show_value(true));
        });
        ui.horizontal(|ui| {
            ui.label(micro_text("PRESSURE"));
            ui.add(
                egui::Slider::new(&mut self.brush_preset.pressure_sensitivity, 0.0..=1.0)
                    .show_value(true)
                    .fixed_decimals(1),
            );
        });
        ui.horizontal(|ui| {
            ui.label(micro_text("MIN WIDTH"));
            ui.add(
                egui::Slider::new(&mut self.brush_preset.min_width_factor, 0.0..=1.0)
                    .show_value(true)
                    .fixed_decimals(1),
            );
        });
        ui.horizontal(|ui| {
            ui.label(micro_text("STABILIZE"));
            ui.add(
                egui::Slider::new(&mut self.brush_preset.stabilizer_radius, 0.0..=30.0)
                    .show_value(true)
                    .fixed_decimals(1),
            );
        });
        ui.horizontal(|ui| {
            ui.label(micro_text("CURVE"));
            ui.label(match self.brush_preset.curve {
                solemn_engine::smooth::PressureCurve::Linear => "LINEAR",
                solemn_engine::smooth::PressureCurve::Squared => "SQUARED",
                solemn_engine::smooth::PressureCurve::Cubed => "CUBED",
                solemn_engine::smooth::PressureCurve::Log => "LOG",
            });
        });

        ui.add_space(6.0);
        section_header(ui, icons::Icon::Layers, "LAYER STACK");
        ui.horizontal(|ui| {
            if icon_button(ui, Icon::Plus, 20.0, false, "Add layer").clicked() {
                self.doc.add_layer(None);
            }
            if icon_button(ui, Icon::Trash, 20.0, false, "Delete active layer").clicked() {
                let active = self.doc.page.active_layer.clone();
                if let Some(id) = active {
                    self.doc.delete_layer(&id);
                }
            }
            if icon_button(ui, Icon::Duplicate, 20.0, false, "Clear active layer").clicked() {
                let active = self.doc.page.active_layer.clone();
                if let Some(id) = active {
                    self.doc.clear_layer(&id);
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(micro_text(&format!("{:02} LAYERS", self.doc.page.layers.len())));
            });
        });
        ui.add_space(1.0);

        let mut toggle_vis: Option<usize> = None;
        let mut select: Option<usize> = None;
        let rows: Vec<(String, String, bool, bool, String)> = self
            .doc
            .page
            .layers
            .iter()
            .map(|l| {
                (
                    l.id.clone(),
                    l.name.clone(),
                    l.visible,
                    self.doc.page.active_layer.as_deref() == Some(l.id.as_str()),
                    l.blend_mode.label().to_string(),
                )
            })
            .collect();
        for (idx, (_id, name, visible, active, blend)) in rows.iter().enumerate().rev() {
            ui.horizontal(|ui| {
                let eye = if *visible { Icon::Eye } else { Icon::EyeOff };
                if icon_button(ui, eye, 18.0, false, "Toggle visibility").clicked() {
                    toggle_vis = Some(idx);
                }
                let count = self.doc.page.layers[idx].item_count();
                if list_row(ui, Icon::Layers, name, &format!("· {}", count), *active, blend)
                    .clicked()
                {
                    select = Some(idx);
                }
            });
        }
        if let Some(idx) = toggle_vis {
            if let Some(l) = self.doc.page.layers.get_mut(idx) {
                l.visible = !l.visible;
            }
        }
        if let Some(idx) = select {
            if let Some(id) = self.doc.page.layers.get(idx).map(|l| l.id.clone()) {
                self.doc.set_active_layer(&id);
            }
        }

        ui.add_space(6.0);
        section_header(ui, icons::Icon::Palette, "PALETTE");
        ui.add_space(2.0);
        egui::Grid::new("palette_grid")
            .num_columns(10)
            .spacing(egui::vec2(2.0, 2.0))
            .show(ui, |ui| {
                for (i, (_name, rgba)) in command::palette().iter().enumerate() {
                    let color = color_from_array(*rgba);
                    let (rect, response) =
                        ui.allocate_exact_size(egui::vec2(24.0, 18.0), egui::Sense::click());
                    ui.painter().rect_filled(rect, Rounding::ZERO, color);
                    ui.painter().rect_stroke(
                        rect,
                        Rounding::ZERO,
                        Stroke::new(
                            1.0_f32,
                            if self.color == color {
                                theme::INK
                            } else {
                                theme::BORDER
                            },
                        ),
                    );
                    if response.clicked() {
                        self.color = color;
                        self.status = format!(
                            "COLOUR // #{:02X}{:02X}{:02X}",
                            color.r(),
                            color.g(),
                            color.b()
                        );
                    }
                    if i % 10 == 9 {
                        ui.end_row();
                    }
                }
            });
        ui.horizontal(|ui| {
            ui.color_edit_button_srgba(&mut self.color);
            ui.label(micro_text(&format!(
                "#{:02X}{:02X}{:02X}",
                self.color.r(),
                self.color.g(),
                self.color.b()
            )));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icon_button(ui, Icon::Grid, 20.0, self.show_grid, "Toggle grid").clicked() {
                    self.show_grid = !self.show_grid;
                }
                if icon_button(ui, Icon::Fit, 20.0, false, "Fit page").clicked() {
                    self.centered = false;
                    self.fit_page();
                }
            });
        });

        ui.add_space(6.0);
        section_header(ui, icons::Icon::Panel, "PAGE FORMAT");
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            for (label, w, h) in [
                ("SCREEN", 1080.0, 720.0),
                ("US COMIC", 1080.0, 1620.0),
                ("A4", 1080.0, 1527.0),
                ("WEBTOON", 800.0, 1280.0),
                ("SQUARE", 1080.0, 1080.0),
            ] {
                if mini_button(ui, label, false).clicked() {
                    self.doc.begin_undo();
                    self.doc.page.width = w;
                    self.doc.page.height = h;
                    self.centered = false;
                    self.fit_page();
                    self.status = format!("PAGE // {}×{}", w, h);
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label(micro_text("STOCK"));
            for stock in [
                [1.0, 1.0, 1.0, 1.0],
                [0.984, 0.976, 0.953, 1.0],
                [0.941, 0.956, 0.976, 1.0],
            ] {
                let c = color_from_array(stock);
                let (r, resp) =
                    ui.allocate_exact_size(egui::vec2(22.0, 16.0), egui::Sense::click());
                ui.painter().rect_filled(r, Rounding::ZERO, c);
                ui.painter().rect_stroke(
                    r,
                    Rounding::ZERO,
                    Stroke::new(1.0_f32, theme::BORDER_STRONG),
                );
                if resp.clicked() {
                    self.doc.page.background = stock;
                }
            }
        });
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            if mini_button(ui, "EXPORT PNG", false).clicked() {
                self.export_png("export/solemn4d.png", 2.0);
            }
            if mini_button(ui, "EXPORT SVG", false).clicked() {
                self.export_svg();
            }
            if mini_button(ui, "LOAD DEMO", false).clicked() {
                self.load_demo();
            }
            if mini_button(ui, "AGENT DEMO", true).clicked() {
                self.run_agent_demo();
            }
        });
    }

    // ── panel inspector ─────────────────────────────────────────────

    pub fn panel_inspector(&mut self, ui: &mut egui::Ui) {
        use panels::{list_row, mini_button, section_header};

        section_header(ui, icons::Icon::Panel, "PAGE GRID");
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            for (name, rows, cols) in [
                ("4·GRID", 2, 2),
                ("3·ROW", 1, 3),
                ("3·COL", 3, 1),
                ("6·WIDE", 2, 3),
                ("6·TALL", 3, 2),
                ("SPLASH", 1, 1),
            ] {
                if mini_button(ui, name, false).clicked() {
                    self.doc.begin_undo();
                    self.doc.page.panels.clear();
                    self.doc.page.layout_panels(rows, cols, 30.0, 20.0);
                    self.status = "PANEL GRID // LAYOUT".to_string();
                }
            }
        });
        ui.add_space(6.0);
        section_header(ui, icons::Icon::Panel, &format!("PANELS  {:02}", self.doc.page.panels.len()));
        ui.add_space(2.0);
        for (i, panel) in self.doc.page.panels.iter().enumerate() {
            let active = matches!(self.selection, Selection::Panel(p) if p == i);
            if list_row(
                ui,
                Icon::Panel,
                &panel.id,
                &format!("{:.0}×{:.0}", panel.width, panel.height),
                active,
                if panel.visible { "ON" } else { "OFF" },
            )
            .clicked()
            {
                self.selection = Selection::Panel(i);
            }
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if mini_button(ui, "ADD PANEL", false).clicked() {
                self.doc.page.panels.push(Panel::new(
                    format!("panel-{}", self.doc.page.panels.len() + 1),
                    60.0,
                    60.0,
                    320.0,
                    220.0,
                ));
            }
            if mini_button(ui, "DELETE", false).clicked() {
                if let Selection::Panel(i) = self.selection {
                    if i < self.doc.page.panels.len() {
                        self.doc.begin_undo();
                        self.doc.page.panels.remove(i);
                        self.selection = Selection::None;
                    }
                }
            }
        });
    }

    // ── bubble inspector ────────────────────────────────────────────

    pub fn bubble_inspector(&mut self, ui: &mut egui::Ui) {
        use panels::{list_row, mini_button, section_header};

        section_header(ui, icons::Icon::Bubble, &format!("BALLOONS  {:02}", self.doc.page.bubbles.len()));
        ui.add_space(2.0);
        for (i, bubble) in self.doc.page.bubbles.iter().enumerate() {
            let active = matches!(self.selection, Selection::Bubble(b) if b == i);
            let preview: String = bubble.text.chars().take(22).collect();
            if list_row(ui, Icon::Bubble, &bubble.id, &preview, active, &format!("{:?}", bubble.shape).to_uppercase())
                .clicked()
            {
                self.selection = Selection::Bubble(i);
            }
        }
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            for (name, shape) in [
                ("SPEECH", BubbleShape::Round),
                ("SHOUT", BubbleShape::Shout),
                ("WHISPER", BubbleShape::Whisper),
                ("CAPTION", BubbleShape::Rect),
            ] {
                if mini_button(ui, name, false).clicked() {
                    self.doc.add_bubble(100.0, 100.0, 240.0, 96.0, "NEW LINE", shape);
                    self.selection = Selection::Bubble(self.doc.page.bubbles.len().saturating_sub(1));
                }
            }
        });

        if let Selection::Bubble(i) = self.selection {
            if i < self.doc.page.bubbles.len() {
                ui.add_space(6.0);
                section_header(ui, icons::Icon::Text, "COPY");
                let mut text = self.doc.page.bubbles[i].text.clone();
                let resp = ui.add(
                    egui::TextEdit::multiline(&mut text)
                        .desired_rows(3)
                        .desired_width(f32::INFINITY)
                        .font(egui::FontId::new(10.0, egui::FontFamily::Monospace)),
                );
                if resp.changed() {
                    self.doc.page.bubbles[i].text = text;
                }
                ui.horizontal(|ui| {
                    ui.label(micro_text("W"));
                    ui.add(egui::DragValue::new(&mut self.doc.page.bubbles[i].width).speed(1.0));
                    ui.label(micro_text("H"));
                    ui.add(egui::DragValue::new(&mut self.doc.page.bubbles[i].height).speed(1.0));
                });
            }
        }
    }

    // ── sfx inspector ───────────────────────────────────────────────

    pub fn sfx_inspector(&mut self, ui: &mut egui::Ui) {
        use panels::{list_row, mini_button, section_header};

        section_header(
            ui,
            icons::Icon::Burst,
            &format!("SOUND FX  {:02}", self.doc.page.sound_effects.len()),
        );
        ui.add_space(2.0);
        for (i, sfx) in self.doc.page.sound_effects.iter().enumerate() {
            let active = matches!(self.selection, Selection::Sfx(s) if s == i);
            if list_row(ui, Icon::Burst, &sfx.text, &sfx.id, active, &format!("{:.1}×", sfx.scale)).clicked()
            {
                self.selection = Selection::Sfx(i);
            }
        }
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            for (label, word) in [("THWIP", "THWIP"), ("KRAKOOM", "KRAKOOM"), ("WHAM", "WHAM")] {
                if mini_button(ui, label, false).clicked() {
                    self.doc.add_sfx(120.0, 160.0, word);
                    self.selection = Selection::Sfx(self.doc.page.sound_effects.len().saturating_sub(1));
                }
            }
        });

        if let Selection::Sfx(i) = self.selection {
            if i < self.doc.page.sound_effects.len() {
                ui.add_space(6.0);
                section_header(ui, icons::Icon::Burst, "LETTERING");
                let mut text = self.doc.page.sound_effects[i].text.clone();
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut text)
                            .desired_width(f32::INFINITY)
                            .font(egui::FontId::new(11.0, egui::FontFamily::Monospace)),
                    )
                    .changed()
                {
                    self.doc.page.sound_effects[i].text = text;
                }
                ui.horizontal(|ui| {
                    ui.label(micro_text("SCALE"));
                    ui.add(
                        egui::Slider::new(&mut self.doc.page.sound_effects[i].scale, 0.5..=6.0)
                            .show_value(true),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label(micro_text("ROT"));
                    ui.add(
                        egui::Slider::new(&mut self.doc.page.sound_effects[i].rotation, -45.0..=45.0)
                            .suffix("°")
                            .show_value(true),
                    );
                });
            }
        }
    }

    // ── text inspector ──────────────────────────────────────────────

    pub fn text_inspector(&mut self, ui: &mut egui::Ui) {
        use panels::{list_row, mini_button, section_header};

        section_header(ui, icons::Icon::Text, "TYPE SET");
        ui.add_space(2.0);
        let mut pick: Option<(usize, usize)> = None;
        for (li, layer) in self.doc.page.layers.iter().enumerate() {
            for (ti, text) in layer.texts.iter().enumerate() {
                let active = matches!(self.selection, Selection::Text(l, t) if l == li && t == ti);
                let preview: String = text.text.chars().take(20).collect();
                if list_row(ui, Icon::Text, &preview, &text.id, active, &format!("{:.0}pt", text.size))
                    .clicked()
                {
                    pick = Some((li, ti));
                }
            }
        }
        if let Some((li, ti)) = pick {
            self.selection = Selection::Text(li, ti);
        }
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            for (label, size) in [("CAPTION 12", 12.0), ("BODY 18", 18.0), ("TITLE 36", 36.0), ("SFX 64", 64.0)] {
                if mini_button(ui, label, false).clicked() {
                    let id = self.doc.page.next_id("text");
                    let text = TextItem::new(id, "TYPE", 120.0, 120.0, size);
                    self.doc.page.push_text(text);
                }
            }
        });

        if let Selection::Text(li, ti) = self.selection {
            if let Some(layer) = self.doc.page.layers.get_mut(li) {
                if let Some(item) = layer.texts.get_mut(ti) {
                    ui.add_space(6.0);
                    section_header(ui, icons::Icon::Text, "CONTENT");
                    ui.add(
                        egui::TextEdit::multiline(&mut item.text)
                            .desired_rows(2)
                            .desired_width(f32::INFINITY)
                            .font(egui::FontId::new(11.0, egui::FontFamily::Monospace)),
                    );
                    ui.horizontal(|ui| {
                        ui.label(micro_text("SIZE"));
                        ui.add(egui::Slider::new(&mut item.size, 6.0..=220.0).show_value(true));
                    });
                }
            }
        }
    }

    // ── AI / MCP inspector ──────────────────────────────────────────

    pub fn ai_inspector(&mut self, ui: &mut egui::Ui) {
        use panels::{mini_button, section_header};

        let running = self.server.is_some();
        let port = self.server_port;

        section_header(ui, icons::Icon::Terminal, "MCP LINK");
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            theme::led(
                ui.painter(),
                egui::pos2(ui.cursor().left() + 4.0, ui.cursor().top() + 9.0),
                running,
                theme::GREEN,
            );
            ui.add_space(12.0);
            ui.label(
                egui::RichText::new(if running { "ENDPOINT LIVE" } else { "ENDPOINT OFFLINE" })
                    .size(9.0)
                    .color(if running { theme::GREEN } else { theme::MUTED })
                    .font(egui::FontId::new(9.0, egui::FontFamily::Monospace)),
            );
        });
        if running {
            ui.label(
                egui::RichText::new(format!("127.0.0.1:{port}/mcp"))
                    .size(9.0)
                    .color(theme::INK)
                    .font(egui::FontId::new(9.0, egui::FontFamily::Monospace)),
            );
        }
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            if mini_button(ui, if running { "STOP" } else { "START" }, running).clicked() {
                if running {
                    self.stop_server();
                } else {
                    self.start_server();
                }
            }
            if mini_button(ui, "COPY STDIO", false).clicked() {
                let config = "{\n  \"mcpServers\": {\n    \"solemn4d\": {\n      \"command\": \"node\",\n      \"args\": [\"bridge/server.mjs\"]\n    }\n  }\n}";
                ui.output_mut(|o| o.copied_text = config.to_string());
                self.status = "MCP STDIO CONFIG COPIED".to_string();
            }
            if mini_button(ui, "COPY HTTP", false).clicked() {
                ui.output_mut(|o| o.copied_text = format!("http://127.0.0.1:{port}/mcp"));
                self.status = "MCP HTTP URL COPIED".to_string();
            }
        });

        ui.add_space(6.0);
        section_header(ui, icons::Icon::Spark, "AGENT");
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            if mini_button(ui, "RUN SHOWCASE", true).clicked() {
                self.run_agent_demo();
            }
            if mini_button(ui, "WATCH DRAW", self.doc.agent_session.is_some()).clicked() {
                self.start_replay();
            }
        });
        ui.label(
            egui::RichText::new("Agents draw through native MCP tools; every call lands in the live document and renders stroke by stroke.")
                .size(8.5)
                .color(theme::MUTED)
                .font(egui::FontId::new(8.5, egui::FontFamily::Monospace)),
        );

        ui.add_space(6.0);
        section_header(ui, icons::Icon::Terminal, "AI DRAW — TYPE → DRAW");
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.label(micro_text("endpoint"));
            ui.text_edit_singleline(&mut self.ai_endpoint);
            ui.add_space(4.0);
            ui.label(micro_text("key"));
            ui.add(egui::TextEdit::singleline(&mut self.ai_api_key).password(true));
            ui.add_space(4.0);
            ui.label(micro_text("model"));
            ui.text_edit_singleline(&mut self.ai_model);
        });
        ui.label(
            micro_text("leave endpoint empty to use built-in templates — no tokens, no opencode, works offline")
        );
        ui.add_space(2.0);
        ui.label(micro_text("prompt"));
        ui.add(egui::TextEdit::multiline(&mut self.ai_prompt).desired_rows(3));
        ui.add_space(2.0);
        if mini_button(ui, "GENERATE SPEC", false).clicked() {
            let prompt = self.ai_prompt.clone();
            match self.ai_generate_spec(&prompt) {
                Ok(spec) => {
                    self.ai_spec = spec;
                    self.ai_log_push("GENERATE SPEC // ok".into());
                }
                Err(err) => {
                    self.ai_log_push(format!("GENERATE SPEC // {err}"));
                    self.status = format!("AI // {err}");
                }
            }
        }
        ui.add_space(2.0);
        ui.label(micro_text("storyboard spec (edit or paste)"));
        egui::ScrollArea::vertical()
            .max_height(150.0)
            .show(ui, |ui| {
                ui.add(
                    egui::TextEdit::multiline(&mut self.ai_spec)
                        .desired_rows(10)
                        .font(egui::FontId::new(9.0, egui::FontFamily::Monospace)),
                );
            });
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            if mini_button(ui, "DRAW PAGE", false).clicked() {
                self.ai_draw_spec();
            }
            if mini_button(ui, "CLEAR LOG", false).clicked() {
                self.ai_log.clear();
                self.ai_log_push("AI DRAW // log cleared".into());
            }
        });

        ui.add_space(6.0);
        section_header(ui, icons::Icon::Terminal, "KERNEL DRAWING LANGUAGE");
        ui.add_space(2.0);
        ui.label(
            micro_text("kernel commands → vector geometry. Each line is one drawing op.")
        );
        ui.add_space(2.0);
        ui.label(micro_text("kernel script"));
        egui::ScrollArea::vertical()
            .max_height(120.0)
            .show(ui, |ui| {
                ui.add(
                    egui::TextEdit::multiline(&mut self.kernel_prompt)
                        .desired_rows(4)
                        .font(egui::FontId::new(9.0, egui::FontFamily::Monospace)),
                );
            });
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            if mini_button(ui, "KERNEL DRAW", false).clicked() {
                self.kernel_draw_prompt();
            }
            if mini_button(ui, "DEMO", false).clicked() {
                self.kernel_load_demo();
            }
            if mini_button(ui, "CLEAR", false).clicked() {
                self.kernel_doc = solemn_engine::kernel::Document::new();
                self.kernel_prompt.clear();
                self.kernel_log.clear();
                self.kernel_log_push("KERNEL // reset".into());
            }
        });
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.label(micro_text("file"));
            ui.add(
                egui::TextEdit::singleline(&mut self.kernel_file)
                    .desired_width(120.0)
                    .font(egui::FontId::new(9.0, egui::FontFamily::Monospace)),
            );
            if mini_button(ui, "SAVE", false).clicked() {
                match self.kernel_doc.save(&self.kernel_file) {
                    Ok(()) => self.kernel_log_push(format!("KERNEL // saved {}", self.kernel_file)),
                    Err(e) => self.kernel_log_push(format!("KERNEL // SAVE ERROR: {e}")),
                }
            }
            if mini_button(ui, "LOAD", false).clicked() {
                match solemn_engine::kernel::Document::load(&self.kernel_file) {
                    Ok(doc) => {
                        self.kernel_doc = doc;
                        self.kernel_log_push(format!("KERNEL // loaded {}", self.kernel_file));
                    }
                    Err(e) => self.kernel_log_push(format!("KERNEL // LOAD ERROR: {e}")),
                }
            }
        });
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.label(micro_text("image → vector"));
            ui.add(
                egui::TextEdit::singleline(&mut self.kernel_image_path)
                    .desired_width(200.0)
                    .font(egui::FontId::new(9.0, egui::FontFamily::Monospace)),
            );
            if mini_button(ui, "EXTRACT IMAGE", false).clicked() {
                self.kernel_extract_image();
            }
        });
        ui.horizontal(|ui| {
            ui.label(micro_text("redraw style"));
            egui::ComboBox::from_id_source("kernel_extract_mode")
                .selected_text(match self.kernel_extract_mode.as_str() {
                    "ink" => "ink (centerline)",
                    "edge" => "edges (clean contours)",
                    "fill" => "fills (posterize)",
                    _ => "auto (detect)",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut self.kernel_extract_mode,
                        "auto".to_string(),
                        "auto (detect)",
                    );
                    ui.selectable_value(
                        &mut self.kernel_extract_mode,
                        "ink".to_string(),
                        "ink (centerline)",
                    );
                    ui.selectable_value(
                        &mut self.kernel_extract_mode,
                        "edge".to_string(),
                        "edges (clean contours)",
                    );
                    ui.selectable_value(
                        &mut self.kernel_extract_mode,
                        "fill".to_string(),
                        "fills (posterize)",
                    );
                });
            let drawing = self.kernel_anim.is_some() || self.kernel_job_pending;
            let label = if drawing { "DRAWING…" } else { "REDRAW →" };
            if mini_button(ui, label, drawing).clicked() && !drawing {
                self.kernel_redraw_image();
            }
        });
        ui.horizontal(|ui| {
            ui.checkbox(
                &mut self.kernel_wash_on,
                egui::RichText::new("color wash")
                    .size(8.0)
                    .font(egui::FontId::new(8.0, egui::FontFamily::Monospace)),
            );
            if self.redraw_focus && mini_button(ui, "SHOW DEMO", false).clicked() {
                self.redraw_focus = false;
                self.doc.page.width = self.demo_page_size.0;
                self.doc.page.height = self.demo_page_size.1;
                // Drop the redraw so the comic page is not overdrawn by it.
                self.kernel_doc = solemn_engine::kernel::Document::new();
                self.kernel_anim = None;
                self.kernel_wash = None;
                self.centered = false;
            }
        });
        ui.horizontal(|ui| {
            ui.label(micro_text("image folder"));
            ui.add(
                egui::TextEdit::singleline(&mut self.kernel_image_dir)
                    .desired_width(220.0)
                    .font(egui::FontId::new(9.0, egui::FontFamily::Monospace)),
            );
            if mini_button(ui, "REFRESH", false).clicked() {
                self.kernel_refresh_images();
            }
        });
        if !self.kernel_image_list.is_empty() {
            ui.label(micro_text("pick image"));
            let names = self.kernel_image_list.clone();
            let dir = self.kernel_image_dir.clone();
            egui::ScrollArea::vertical()
                .max_height(140.0)
                .show(ui, |ui| {
                    for name in names {
                        let selected = self.kernel_image_path.ends_with(&name);
                        if ui
                            .selectable_label(
                                selected,
                                egui::RichText::new(format!("  {name}"))
                                    .size(8.0)
                                    .font(egui::FontId::new(8.0, egui::FontFamily::Monospace)),
                            )
                            .clicked()
                        {
                            let sep = if dir.contains('\\') { '\\' } else { '/' };
                            self.kernel_image_path = format!(
                                "{}{}{}",
                                dir.trim_end_matches(|c| c == '\\' || c == '/'),
                                sep,
                                name
                            );
                            // One click = select + redraw + live draw. Smooth.
                            self.kernel_redraw_image();
                        }
                    }
                });
        }
        ui.add_space(2.0);

        // ── Component controls ────────────────────────────────────────
        if !self.kernel_doc.components.is_empty() {
            ui.label(micro_text("components"));
            for (name, r#type, mark_count, bbox) in self.kernel_doc.component_summary() {
                let type_str: String = match r#type {
                    solemn_engine::kernel::document::ComponentType::Head => "head".to_string(),
                    solemn_engine::kernel::document::ComponentType::Body => "body".to_string(),
                    solemn_engine::kernel::document::ComponentType::Tail => "tail".to_string(),
                    solemn_engine::kernel::document::ComponentType::Limb => "limb".to_string(),
                    solemn_engine::kernel::document::ComponentType::Eye => "eye".to_string(),
                    solemn_engine::kernel::document::ComponentType::Nucleus => "nucleus".to_string(),
                    solemn_engine::kernel::document::ComponentType::Membrane => "membrane".to_string(),
                    solemn_engine::kernel::document::ComponentType::Generic => "generic".to_string(),
                    solemn_engine::kernel::document::ComponentType::Other(s) => s,
                };
                let bbox_str = bbox.map_or("[none]".to_string(), |b| format!("[{:.0},{:.0},{:.0},{:.0}]", b[0][0], b[0][1], b[1][0], b[1][1]));
                ui.label(
                    egui::RichText::new(format!("  {name} ({type_str}): {mark_count} marks, {bbox_str}"))
                        .size(8.0)
                        .color(theme::INK_SOFT)
                        .font(egui::FontId::new(8.0, egui::FontFamily::Monospace)),
                );
            }
            ui.add_space(2.0);
        }

        ui.horizontal(|ui| {
            ui.label(micro_text("comp name"));
            ui.add(
                egui::TextEdit::singleline(&mut self.kernel_component_name)
                    .desired_width(100.0)
                    .font(egui::FontId::new(9.0, egui::FontFamily::Monospace)),
            );
            ui.label(micro_text("scale ×"));
            ui.add(
                egui::DragValue::new(&mut self.kernel_component_scale)
                    .speed(0.1)
                    .clamp_range(0.1..=10.0),
            );
            if mini_button(ui, "SCALE COMP", false).clicked() {
                let name = self.kernel_component_name.clone();
                let scale = self.kernel_component_scale;
                self.kernel_scale_component(&name, scale);
            }
            if mini_button(ui, "ADD COMP", false).clicked() {
                let name = self.kernel_component_name.clone();
                self.kernel_add_component(&name, "generic");
            }
        });
        ui.horizontal(|ui| {
            ui.label(micro_text("move dx"));
            ui.add(
                egui::DragValue::new(&mut self.kernel_component_dx)
                    .speed(1.0)
                    .clamp_range(-500.0..=500.0),
            );
            ui.label(micro_text("dy"));
            ui.add(
                egui::DragValue::new(&mut self.kernel_component_dy)
                    .speed(1.0)
                    .clamp_range(-500.0..=500.0),
            );
            if mini_button(ui, "MOVE COMP", false).clicked() {
                let name = self.kernel_component_name.clone();
                let dx = self.kernel_component_dx;
                let dy = self.kernel_component_dy;
                self.kernel_translate_component(&name, dx, dy);
            }
        });
        ui.add_space(2.0);

        // ── Style restyle ─────────────────────────────────────────────
        ui.label(micro_text("redraw style"));
        egui::ComboBox::from_label("")
            .selected_text(&self.kernel_style_preset)
            .show_ui(ui, |ui| {
                for preset in [
                    "Manga Ink",
                    "Pencil Sketch",
                    "Technical Blueprint",
                    "Screentone",
                    "Marker Rough",
                ] {
                    ui.selectable_value(&mut self.kernel_style_preset, preset.to_string(), preset);
                }
            });
        if mini_button(ui, "REDRAW STYLE", false).clicked() {
            self.kernel_redraw_style();
        }

        if !self.kernel_log.is_empty() {
            ui.add_space(2.0);
            ui.label(micro_text("kernel log"));
            for line in self.kernel_log.iter().rev().take(6) {
                ui.label(
                    egui::RichText::new(format!("› {line}"))
                        .size(8.0)
                        .color(theme::MUTED)
                        .font(egui::FontId::new(8.0, egui::FontFamily::Monospace)),
                );
            }
        }

        let tool_count = command::tool_definitions()
            .get("tools")
            .and_then(|t| t.as_array())
            .map(|a| a.len())
            .unwrap_or(0);
        ui.add_space(6.0);
        section_header(ui, icons::Icon::Nodes, &format!("TOOL SURFACE  {:02}", tool_count));
        ui.add_space(2.0);
        let names: Vec<String> = command::tool_definitions()
            .get("tools")
            .and_then(|t| t.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.get("name").and_then(|n| n.as_str()).map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default();
        ui.label(
            egui::RichText::new(names.join("  ·  "))
                .size(8.0)
                .color(theme::INK_SOFT)
                .font(egui::FontId::new(8.0, egui::FontFamily::Monospace)),
        );

        ui.add_space(6.0);
        section_header(ui, icons::Icon::Terminal, "LIVE LOG");
        ui.add_space(2.0);
        if self.mcp_log.is_empty() {
            ui.label(micro_text("waiting for agent traffic…"));
        } else {
            for line in self.mcp_log.iter().rev().take(9) {
                ui.label(
                    egui::RichText::new(format!("› {line}"))
                        .size(8.0)
                        .color(theme::MUTED)
                        .font(egui::FontId::new(8.0, egui::FontFamily::Monospace)),
                );
            }
        }
    }

    // ── ai draw helpers ──────────────────────────────────────────────
    /// Append a line to the AI draw log and the shared MCP log.
    pub fn ai_log_push(&mut self, line: String) {
        self.ai_log.push(line.clone());
        if self.ai_log.len() > 24 {
            self.ai_log.remove(0);
        }
        self.push_log(line);
    }

    pub fn kernel_log_push(&mut self, line: String) {
        self.kernel_log.push(line.clone());
        if self.kernel_log.len() > 24 {
            self.kernel_log.remove(0);
        }
        self.push_log(line);
    }

    pub fn kernel_load_demo(&mut self) {
        self.kernel_prompt = DEMO_KERNEL_SCRIPT.to_string();
        self.kernel_doc = solemn_engine::kernel::Document::new();
        self.kernel_draw_prompt();
    }

    pub fn kernel_draw_prompt(&mut self) {
        let text = self.kernel_prompt.trim().to_string();
        if text.is_empty() {
            return;
        }

        // `clear` as the first command wipes the document before drawing.
        let first_cmd = text
            .lines()
            .map(|l| l.split('#').next().unwrap_or("").trim())
            .find(|l| !l.is_empty())
            .unwrap_or("")
            .to_ascii_lowercase();
        if first_cmd == "clear" || first_cmd == "reset" {
            self.kernel_doc = solemn_engine::kernel::Document::new();
        }
        let script = if first_cmd == "clear" || first_cmd == "reset" {
            text.lines()
                .filter(|l| !l.trim().eq_ignore_ascii_case("clear"))
                .collect::<Vec<_>>()
                .join("\n")
        } else {
            text.clone()
        };

        match kernel::compiler::compile(&script, &self.kernel_doc) {
            Ok(result) => {
                let count = result.mark_count();
                match kernel::compiler::apply(&mut self.kernel_doc, &result) {
                    Ok(_) => {
                        let report = self.kernel_doc.senses_report();
                        self.kernel_log_push(format!(
                            "KERNEL // drew {count} marks | strokes≈{} | layers={}",
                            report.total_strokes_estimate,
                            report.layers.len()
                        ));
                        for lr in &report.layers {
                            self.kernel_log_push(format!(
                                "  layer '{}': {} marks, bbox [{:.0},{:.0},{:.0},{:.0}], ink≈{:.0}px",
                                lr.name,
                                lr.mark_count,
                                lr.bbox.map_or(0.0, |b| b[0][0]),
                                lr.bbox.map_or(0.0, |b| b[0][1]),
                                lr.bbox.map_or(0.0, |b| b[1][0]),
                                lr.bbox.map_or(0.0, |b| b[1][1]),
                                lr.ink_coverage_estimate
                            ));
                        }
                        if !report.overlaps.is_empty() {
                            self.kernel_log_push(format!(
                                "  overlaps: {} mark pairs intersect",
                                report.overlaps.len()
                            ));
                        }
                        if !report.constraint_violations.is_empty() {
                            for v in &report.constraint_violations {
                                self.kernel_log_push(format!("  constraint: {v}"));
                            }
                        }
                        self.status = format!("KERNEL // DREW {count} MARKS");
                    }
                    Err(err) => {
                        self.kernel_log_push(format!("KERNEL // APPLY ERROR: {err}"));
                        self.status = format!("KERNEL // ERROR: {err}");
                    }
                }
            }
            Err(err) => {
                self.kernel_log_push(format!("KERNEL // COMPILE ERROR: {err}"));
                self.status = format!("KERNEL // ERROR: {err}");
            }
        }
    }

    /// Extract vector geometry from a raster image and apply it to the kernel
    /// Document. This is the image → vector bridge: a sketch, photo, or
    /// diagram becomes editable kernel marks (lines, ellipses, polylines)
    /// that can be tweaked, restyled, and saved as .solemn.
    pub fn kernel_extract_image(&mut self) {
        let path = self.kernel_image_path.trim();
        if path.is_empty() {
            self.kernel_log_push("KERNEL // EXTRACT: no image path".into());
            return;
        }
        match solemn_engine::vectorize::image_to_document(
            path,
            &mut self.kernel_doc,
            128,   // threshold
            2.0,   // epsilon (RDP simplification tolerance)
            Some("extracted"),
        ) {
            Ok(id_map) => {
                let mark_count = id_map.len();
                // Auto-group extracted marks into components by proximity.
                let comp_count = self.kernel_doc.group_by_proximity(25.0, "extracted");
                let report = self.kernel_doc.senses_report();
                self.kernel_log_push(format!(
                    "KERNEL // extracted {mark_count} marks from image | {comp_count} components | strokes≈{} | layers={}",
                    report.total_strokes_estimate,
                    report.layers.len()
                ));
                // Log component summary
                let summary: Vec<_> = self.kernel_doc.component_summary();
                for (name, r#type, mark_count, bbox) in summary {
                    let type_str: String = match r#type {
                        solemn_engine::kernel::document::ComponentType::Head => "head".to_string(),
                        solemn_engine::kernel::document::ComponentType::Body => "body".to_string(),
                        solemn_engine::kernel::document::ComponentType::Tail => "tail".to_string(),
                        solemn_engine::kernel::document::ComponentType::Limb => "limb".to_string(),
                        solemn_engine::kernel::document::ComponentType::Eye => "eye".to_string(),
                        solemn_engine::kernel::document::ComponentType::Nucleus => "nucleus".to_string(),
                        solemn_engine::kernel::document::ComponentType::Membrane => "membrane".to_string(),
                        solemn_engine::kernel::document::ComponentType::Generic => "generic".to_string(),
                        solemn_engine::kernel::document::ComponentType::Other(s) => s,
                    };
                    let bbox_str = bbox.map_or("[none]".to_string(), |b| format!("[{:.0},{:.0},{:.0},{:.0}]", b[0][0], b[0][1], b[1][0], b[1][1]));
                    self.kernel_log_push(format!(
                        "  component '{}' ({}): {} marks, bbox {}",
                        name, type_str, mark_count, bbox_str
                    ));
                }
                self.status = format!("KERNEL // EXTRACTED {mark_count} MARKS, {comp_count} COMPONENTS");
            }
            Err(err) => {
                self.kernel_log_push(format!("KERNEL // EXTRACT ERROR: {err}"));
                self.status = format!("KERNEL // EXTRACT ERROR: {err}");
            }
        }
    }

    /// Scan `kernel_image_dir` for image files and populate the pick list.
    pub fn kernel_refresh_images(&mut self) {
        self.kernel_image_list.clear();
        let dir = self.kernel_image_dir.trim().to_string();
        if dir.is_empty() {
            return;
        }
        if let Ok(entries) = std::fs::read_dir(&dir) {
            let mut names: Vec<String> = entries
                .filter_map(|e| e.ok())
                .filter_map(|e| {
                    let p = e.path();
                    let ext = p
                        .extension()
                        .and_then(|s| s.to_str())
                        .map(|s| s.to_ascii_lowercase());
                    match ext.as_deref() {
                        Some("png") | Some("jpg") | Some("jpeg") | Some("webp")
                        | Some("bmp") | Some("gif") | Some("tif") | Some("tiff")
                        | Some("jfif") => {
                            p.file_name().and_then(|s| s.to_str()).map(|s| s.to_string())
                        }
                        _ => None,
                    }
                })
                .collect();
            names.sort();
            self.kernel_image_list = names;
        }
        self.kernel_log_push(format!(
            "KERNEL // scanned {} ({} images)",
            dir,
            self.kernel_image_list.len()
        ));
    }

    /// One-click redraw: load the chosen image, vectorize with the selected
    /// mode (edge line-art or fill posterize), apply the selected style
    /// preset, and replace the kernel document. This is the "select an image
    /// and turn it into a drawing in front of me" flow.
    pub fn kernel_redraw_image(&mut self) {
        let path = self.kernel_image_path.trim().to_string();
        if path.is_empty() {
            self.kernel_log_push("KERNEL // REDRAW: no image path".into());
            return;
        }
        if self.kernel_job_pending {
            return;
        }
        // Match the drawing page to the upload's aspect so a landscape photo
        // fills the canvas instead of becoming a small strip on a portrait page.
        if let Ok((iw, ih)) = image::image_dimensions(&path) {
            if iw > 0 && ih > 0 {
                let s = 1400.0 / iw.max(ih) as f32;
                self.doc.page.width = (iw as f32 * s).max(320.0);
                self.doc.page.height = (ih as f32 * s).max(320.0);
                self.centered = false;
            }
        }
        let preset = match self.kernel_style_preset.as_str() {
            "Pencil Sketch" => solemn_engine::vectorize::StylePreset::PencilSketch,
            "Technical Blueprint" => solemn_engine::vectorize::StylePreset::TechnicalBlueprint,
            "Screentone" => solemn_engine::vectorize::StylePreset::Screentone,
            "Marker Rough" => solemn_engine::vectorize::StylePreset::MarkerRough,
            _ => solemn_engine::vectorize::StylePreset::MangaInk,
        };
        let preset_label = self.kernel_style_preset.clone();
        let mode = self.kernel_extract_mode.clone();
        let wash = self.kernel_wash_on;
        let page_w = self.doc.page.width;
        let page_h = self.doc.page.height;
        self.kernel_anim = None;
        self.kernel_job_pending = true;
        self.status = "KERNEL // VECTORIZING…".to_string();
        let (tx, rx) = std::sync::mpsc::channel();
        self.kernel_job_rx = Some(rx);
        let ctx = self.ctx.clone();
        self.ctx.request_repaint();
        std::thread::spawn(move || {
            let mut result = match compute_redraw(&path, &mode, preset, wash, page_w, page_h) {
                Ok(r) => r,
                Err(e) => RedrawJobResult {
                    ops: Vec::new(),
                    wash: None,
                    marks: 0,
                    width: 0,
                    height: 0,
                    file: String::new(),
                    mode: mode.clone(),
                    preset_label: preset_label.clone(),
                    error: Some(e.to_string()),
                },
            };
            result.preset_label = preset_label;
            let _ = tx.send(result);
            ctx.request_repaint();
        });
    }

    /// Poll the background redraw worker. When a fresh document arrives, swap
    /// it in and start the swarm animation.
    pub fn pump_kernel_job(&mut self) {
        let mut received: Option<RedrawJobResult> = None;
        let mut disconnected = false;
        if let Some(rx) = &self.kernel_job_rx {
            match rx.try_recv() {
                Ok(res) => received = Some(res),
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    self.ctx.request_repaint();
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => disconnected = true,
            }
        } else {
            return;
        }
        if disconnected {
            self.kernel_job_rx = None;
            self.kernel_job_pending = false;
            self.doc.page.width = self.demo_page_size.0;
            self.doc.page.height = self.demo_page_size.1;
            self.centered = false;
            self.kernel_log_push("KERNEL // REDRAW ERROR: worker disconnected".into());
            self.status = "KERNEL // REDRAW ERROR".into();
            return;
        }
        let Some(res) = received else { return; };
        self.kernel_job_rx = None;
        self.kernel_job_pending = false;
        if let Some(err) = res.error {
            // Put the demo page back so a failed upload never leaves a
            // mis-sized blank canvas.
            self.doc.page.width = self.demo_page_size.0;
            self.doc.page.height = self.demo_page_size.1;
            self.centered = false;
            self.kernel_log_push(format!("KERNEL // REDRAW ERROR: {err}"));
            self.status = "KERNEL // REDRAW ERROR".into();
            self.ctx.request_repaint();
            return;
        }
        self.kernel_wash = res.wash;
        self.redraw_focus = true;
        let mut doc = solemn_engine::kernel::Document::new();
        for op in res.ops {
            let mut sm = solemn_engine::kernel::document::StyledMark::new(op);
            sm.layer = Some("redraw".to_string());
            doc.add_mark_to(sm, Some("redraw"));
        }
        let comps = doc.group_by_proximity(25.0, "redraw");
        let strokes = doc.senses_report().total_strokes_estimate;
        self.kernel_doc = doc;
        self.kernel_anim = Some(self.kernel_build_anim(4));
        self.kernel_log_push(format!(
            "KERNEL // redraw '{}' as {} [{}] | {} marks | {} components | ~{} strokes | {}x{}",
            res.file, res.preset_label, res.mode, res.marks, comps, strokes, res.width, res.height
        ));
        self.status = format!("KERNEL // DRAWING {} MARKS…", res.marks);
        self.ctx.request_repaint();
    }

    /// Compile the current kernel document into a swarm animation: strokes are
    /// distributed across `buckets` virtual pens, each drawing its share in
    /// sequence. The schedule is normalized to ~2.6s so the page lands fast
    /// but stays legible.
    fn kernel_build_anim(&self, buckets: usize) -> KernelAnim {
        let mut compiled: Vec<solemn_engine::stroke::Stroke> = Vec::new();
        for sm in self.kernel_doc.ordered_marks() {
            compiled.extend(solemn_engine::kernel::compile_ops(std::slice::from_ref(&sm.op)));
        }
        let buckets = buckets.max(1);
        let mut bucket_t = vec![0.0_f32; buckets];
        let mut strokes: Vec<KernelAnimStroke> = Vec::with_capacity(compiled.len());
        for (i, st) in compiled.into_iter().enumerate() {
            let n = st.points.len();
            if n < 2 {
                continue;
            }
            let mut len = 0.0;
            for j in 1..n {
                let dx = st.points[j].x - st.points[j - 1].x;
                let dy = st.points[j].y - st.points[j - 1].y;
                len += (dx * dx + dy * dy).sqrt();
            }
            let dur = (len * 0.00045).clamp(0.006, 0.09);
            let bucket = i % buckets;
            let start = bucket_t[bucket];
            bucket_t[bucket] = start + dur + 0.0015;
            strokes.push(KernelAnimStroke {
                points: st.points.iter().map(|p| [p.x, p.y, p.pressure]).collect(),
                color: st.color,
                width: st.width,
                start,
                duration: dur,
                bucket,
            });
        }
        let raw_total = bucket_t.iter().cloned().fold(0.0_f32, f32::max);
        let scale = if raw_total > 0.0001 {
            (2.6 / raw_total).clamp(0.15, 12.0)
        } else {
            1.0
        };
        for s in &mut strokes {
            s.start *= scale;
            s.duration *= scale;
        }
        KernelAnim {
            strokes,
            elapsed: 0.0,
            buckets,
            total: raw_total * scale,
            done: false,
        }
    }

    /// Scale a named component by factor s (e.g. "make the tail longer").
    pub fn kernel_scale_component(&mut self, component_name: &str, s: f32) {
        let comp_id = self
            .kernel_doc
            .get_component_by_name(component_name)
            .map(|c| c.id.clone());
        if let Some(id) = comp_id {
            self.kernel_doc.scale_component(&id, s);
            self.kernel_log_push(format!(
                "KERNEL // scaled component '{component_name}' by {s}x"
            ));
            self.status = format!("KERNEL // SCALED '{component_name}'");
        } else {
            self.kernel_log_push(format!(
                "KERNEL // component '{component_name}' not found"
            ));
        }
    }

    /// Translate a named component by (dx, dy).
    pub fn kernel_translate_component(&mut self, component_name: &str, dx: f32, dy: f32) {
        let comp_id = self
            .kernel_doc
            .get_component_by_name(component_name)
            .map(|c| c.id.clone());
        if let Some(id) = comp_id {
            self.kernel_doc.translate_component(&id, dx, dy);
            self.kernel_log_push(format!(
                "KERNEL // moved component '{component_name}' by ({dx:.0}, {dy:.0})"
            ));
            self.status = format!("KERNEL // MOVED '{component_name}'");
        } else {
            self.kernel_log_push(format!(
                "KERNEL // component '{component_name}' not found"
            ));
        }
    }

    /// Re-style every mark in the document with the selected style preset.
    /// This is the "redraw in style" operation: same geometry, new look.
    pub fn kernel_redraw_style(&mut self) {
        let preset = match self.kernel_style_preset.as_str() {
            "Manga Ink" => solemn_engine::vectorize::StylePreset::MangaInk,
            "Pencil Sketch" => solemn_engine::vectorize::StylePreset::PencilSketch,
            "Technical Blueprint" => solemn_engine::vectorize::StylePreset::TechnicalBlueprint,
            "Screentone" => solemn_engine::vectorize::StylePreset::Screentone,
            "Marker Rough" => solemn_engine::vectorize::StylePreset::MarkerRough,
            _ => solemn_engine::vectorize::StylePreset::MangaInk,
        };

        let marks: Vec<MarkId> = self.kernel_doc.marks.keys().copied().collect();
        let mut restyled = 0;
        for mid in marks {
            if let Some(mark) = self.kernel_doc.marks.get_mut(&mid) {
                mark.op = solemn_engine::vectorize::apply_style_preset(&mark.op, preset);
                restyled += 1;
            }
        }

        let report = self.kernel_doc.senses_report();
        self.kernel_log_push(format!(
            "KERNEL // restyled {restyled} marks as '{}' | strokes≈{}",
            self.kernel_style_preset,
            report.total_strokes_estimate
        ));
        self.status = format!("KERNEL // RESTYLED AS {}", self.kernel_style_preset);
    }

    /// Create a new empty component.
    pub fn kernel_add_component(&mut self, name: &str, r#type: &str) {
        let ctype = match r#type.to_lowercase().as_str() {
            "head" => solemn_engine::kernel::document::ComponentType::Head,
            "body" => solemn_engine::kernel::document::ComponentType::Body,
            "tail" => solemn_engine::kernel::document::ComponentType::Tail,
            "limb" => solemn_engine::kernel::document::ComponentType::Limb,
            "eye" => solemn_engine::kernel::document::ComponentType::Eye,
            "nucleus" => solemn_engine::kernel::document::ComponentType::Nucleus,
            "membrane" => solemn_engine::kernel::document::ComponentType::Membrane,
            _ => solemn_engine::kernel::document::ComponentType::Generic,
        };
        let id = format!("comp_{}", self.kernel_doc.components.len());
        self.kernel_doc.add_component(id, name.to_string(), ctype);
        let type_label = r#type;
        self.kernel_log_push(format!(
            "KERNEL // created component '{name}' ({type_label})"
        ));
    }

    /// Turn a natural-language prompt into a storyboard spec JSON string.
    /// With no endpoint configured, uses built-in templates (offline, no tokens).
    /// With an endpoint, shells out to `curl` to call the configured model.
    pub fn ai_generate_spec(&mut self, prompt: &str) -> Result<String, String> {
        if self.ai_endpoint.is_empty() {
            return Ok(serde_json::to_string(&default_spec_for_prompt(prompt)).unwrap_or_default());
        }
        let system = "You are a storyboard author for Solemn4D. Output ONLY a raw JSON storyboard spec object — no markdown fences, no prose. The spec needs a \"pages\" array; each page needs title, page_no, layout({Rows:[{weight,cols}]}), and panels[]. Panels may have bg({sun,horizon,city,grid}), actors([{pose,anchor,height,look}]), bubbles([{kind,text,anchor,width,tail}]), sfx([]). Coordinates are 0..1. Do not add explanations.";
        let body = serde_json::json!({
            "model": self.ai_model,
            "messages": [
                {"role": "system", "content": system},
                {"role": "user", "content": prompt},
            ],
            "temperature": 0.2,
        });
        let payload = serde_json::to_string(&body).unwrap_or_default();
        let output = std::process::Command::new("curl")
            .args([
                "-sS", "-X", "POST", &self.ai_endpoint,
                "-H", &format!("Authorization: Bearer {}", self.ai_api_key),
                "-H", "Content-Type: application/json",
                "-d", &payload,
            ])
            .output()
            .map_err(|e| format!("curl spawn failed: {e}"))?;
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(format!("LLM call failed ({}): {stderr}", output.status));
        }
        let cleaned = strip_llm_fences(&stdout);
        let _value: serde_json::Value =
            serde_json::from_str(&cleaned).map_err(|e| format!("LLM returned invalid JSON: {e}\n{cleaned}"))?;
        Ok(cleaned)
    }

    /// Compile the current spec into the live document and start the watchable replay.
    pub fn ai_draw_spec(&mut self) {
        let spec: serde_json::Value = match serde_json::from_str(&self.ai_spec) {
            Ok(v) => v,
            Err(e) => {
                self.ai_log_push(format!("SPEC PARSE ERROR: {e}"));
                self.status = format!("AI DRAW // SPEC PARSE ERROR: {e}");
                return;
            }
        };
        let args = serde_json::json!({ "spec": spec, "page": 1, "render": false });
        match command::apply(&mut self.doc, "compile_storyboard", &args) {
            Ok(r) if r.get("ok").and_then(|v| v.as_bool()) == Some(true) => {
                self.library = self.doc.library.clone();
                self.selection = Selection::None;
                self.centered = false;
                self.start_replay();
                self.ai_log_push("DRAW PAGE // compiled and replaying".into());
                self.status = "AI DRAW // PAGE COMPILED".to_string();
            }
            Ok(r) => {
                let err = r
                    .get("error")
                    .and_then(|v| v.as_str())
                    .unwrap_or("unknown")
                    .to_string();
                self.ai_log_push(format!("DRAW PAGE // FAILED: {err}"));
                self.status = format!("AI DRAW // FAILED: {err}");
            }
            Err(e) => {
                self.ai_log_push(format!("DRAW PAGE // ERROR: {e}"));
                self.status = format!("AI DRAW // ERROR: {e}");
            }
        }
    }

}

// ── ai draw helpers (free functions, no self needed) ──────────────
fn strip_llm_fences(s: &str) -> String {
    let s = s.trim();
    if s.starts_with("```") {
        let rest = &s[3..];
        let start = rest.find('\n').map(|i| i + 1).unwrap_or(0);
        let after = &rest[start..];
        if let Some(end) = after.rfind("```") {
            return after[..end].trim().to_string();
        }
        return after.trim().to_string();
    }
    s.to_string()
}

/// Built-in template specs used when no model endpoint is configured.
fn default_spec_for_prompt(prompt: &str) -> serde_json::Value {
    let p = prompt.to_lowercase();
    let (title, bubble) = if p.contains("convers") || p.contains("talk") {
        ("CONVERSATION", "THEN WE DRAW A NEW ONE.")
    } else if p.contains("city") {
        ("CITY", "THE CITY ENDS HERE. THE MAP DOESN'T.")
    } else {
        ("HERO", "NIGHT SHIFT")
    };
    let panels: serde_json::Value = if p.contains("convers") || p.contains("talk") {
        serde_json::json!([
            {
                "bg": { "horizon": { "y": 0.8 }, "city": { "count": 8 } },
                "actors": [{ "pose": "portrait", "bust": true, "anchor": [0.35, 0.34], "height": 0.58 }],
                "bubbles": [{ "kind": "Round", "text": bubble, "anchor": [0.72, 0.22], "width": 0.4, "tail": [0.46, 0.42] }],
            },
            {
                "bg": { "horizon": { "y": 0.82 } },
                "actors": [{ "pose": "stance", "anchor": [0.55, 0.96], "height": 0.68 }],
                "bubbles": [{ "kind": "Caption", "text": "THE CITY ENDS HERE.", "anchor": [0.06, 0.06], "width": 0.4 }],
            },
        ])
    } else {
        serde_json::json!([
            {
                "bg": {
                    "horizon": { "y": 0.82 },
                    "city": { "count": 11, "min_h": 0.1, "max_h": 0.34, "windows": 2 }
                },
                "actors": [{ "pose": "stance", "anchor": [0.5, 0.97], "height": 0.55 }],
                "bubbles": [{ "kind": "Caption", "text": bubble, "anchor": [0.05, 0.05], "width": 0.44 }],
            },
        ])
    };
    serde_json::json!({
        "pages": [{
            "title": title,
            "page_no": 1,
            "layout": { "Rows": [{ "weight": 1.0, "cols": [1.0] }] },
            "panels": panels,
        }]
    })
}

// ── colour helpers ──────────────────────────────────────────────────

fn micro_text(text: &str) -> egui::RichText {
    egui::RichText::new(text)
        .size(8.5)
        .color(theme::MUTED)
        .font(egui::FontId::new(8.5, egui::FontFamily::Monospace))
}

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

impl SolemnApp {
    fn command_palette(&mut self, ctx: &egui::Context) {
        use crate::icons::Icon;
        if !self.show_command {
            return;
        }

        #[derive(Clone, Copy)]
        enum Cmd {
            New,
            Open,
            Save,
            ExportSvg,
            ExportPng,
            Demo,
            AgentDemo,
            Undo,
            Redo,
            Fit,
            Grid,
            Inspector,
            AddLayer,
            Layout6,
            Clear,
            Mcp,
        }

        let commands: [(&str, &str, Icon, Cmd); 16] = [
            ("New page", "Ctrl N", Icon::New, Cmd::New),
            ("Open project", "Ctrl O", Icon::Open, Cmd::Open),
            ("Save project", "Ctrl S", Icon::Save, Cmd::Save),
            ("Export SVG", "Ctrl E", Icon::Export, Cmd::ExportSvg),
            ("Export PNG @2x", "", Icon::Image, Cmd::ExportPng),
            ("Load demo page", "", Icon::Play, Cmd::Demo),
            ("Run agent showcase", "", Icon::Spark, Cmd::AgentDemo),
            ("Undo", "Ctrl Z", Icon::Undo, Cmd::Undo),
            ("Redo", "Ctrl Shift Z", Icon::Redo, Cmd::Redo),
            ("Fit page", "", Icon::Fit, Cmd::Fit),
            ("Toggle grid", "", Icon::Grid, Cmd::Grid),
            ("Toggle inspector", "Tab", Icon::Layers, Cmd::Inspector),
            ("Add layer", "", Icon::Plus, Cmd::AddLayer),
            ("6-panel grid", "", Icon::Panel, Cmd::Layout6),
            ("Clear page", "", Icon::Trash, Cmd::Clear),
            ("Toggle MCP server", "", Icon::Terminal, Cmd::Mcp),
        ];

        let q = self.command_query.to_lowercase();
        let filtered: Vec<usize> = commands
            .iter()
            .enumerate()
            .filter(|(_, (label, _, _, _))| q.is_empty() || label.to_lowercase().contains(&q))
            .map(|(i, _)| i)
            .collect();

        let mut chosen: Option<Cmd> = None;
        let mut close = false;

        egui::Area::new(egui::Id::new("command_palette"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 56.0))
            .show(ctx, |ui| {
                let frame = egui::Frame::none()
                    .fill(theme::SURFACE)
                    .stroke(Stroke::new(1.0_f32, theme::BORDER_STRONG))
                    .inner_margin(egui::Margin::same(8.0))
                    .shadow(egui::epaint::Shadow {
                        offset: egui::vec2(0.0, 10.0),
                        blur: 26.0,
                        spread: 0.0,
                        color: Color32::from_rgba_unmultiplied(15, 23, 42, 40),
                    });
                frame.show(ui, |ui| {
                    ui.set_width(430.0);
                    let (head, _) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 16.0),
                        egui::Sense::hover(),
                    );
                    theme::corner_marks(ui.painter(), head, 5.0, theme::PRIMARY_RED);
                    ui.painter().text(
                        egui::pos2(head.left() + 6.0, head.center().y),
                        egui::Align2::LEFT_CENTER,
                        "COMMAND DECK",
                        egui::FontId::new(8.5, egui::FontFamily::Monospace),
                        theme::MUTED,
                    );
                    ui.painter().text(
                        egui::pos2(head.right() - 4.0, head.center().y),
                        egui::Align2::RIGHT_CENTER,
                        "ESC TO CLOSE",
                        egui::FontId::new(8.0, egui::FontFamily::Monospace),
                        theme::FAINT,
                    );
                    ui.add_space(4.0);

                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.command_query)
                            .hint_text("type a command…")
                            .desired_width(f32::INFINITY)
                            .font(egui::FontId::new(12.0, egui::FontFamily::Monospace)),
                    );
                    resp.request_focus();
                    ui.add_space(4.0);

                    let mut enter = false;
                    ui.input(|i| enter = i.key_pressed(egui::Key::Enter));

                    for (rank, idx) in filtered.iter().enumerate() {
                        let (label, shortcut, icon, cmd) = commands[*idx];
                        let (r, row) = ui.allocate_exact_size(
                            egui::vec2(ui.available_width(), 22.0),
                            egui::Sense::click(),
                        );
                        let hot = row.hovered() || (rank == 0 && resp.has_focus());
                        if hot {
                            ui.painter().rect_filled(r, Rounding::ZERO, theme::PRIMARY_RED_SOFT);
                        }
                        ui.painter().line_segment(
                            [egui::pos2(r.left(), r.bottom()), egui::pos2(r.right(), r.bottom())],
                            Stroke::new(1.0_f32, theme::HAIR),
                        );
                        icons::draw(
                            ui.painter(),
                            Rect::from_center_size(
                                egui::pos2(r.left() + 12.0, r.center().y),
                                egui::vec2(12.0, 12.0),
                            ),
                            icon,
                            if hot { theme::PRIMARY_RED } else { theme::INK_SOFT },
                            1.1,
                        );
                        ui.painter().text(
                            egui::pos2(r.left() + 24.0, r.center().y),
                            egui::Align2::LEFT_CENTER,
                            label,
                            egui::FontId::new(10.0, egui::FontFamily::Monospace),
                            theme::INK,
                        );
                        ui.painter().text(
                            egui::pos2(r.right() - 4.0, r.center().y),
                            egui::Align2::RIGHT_CENTER,
                            shortcut,
                            egui::FontId::new(8.0, egui::FontFamily::Monospace),
                            theme::FAINT,
                        );
                        if row.clicked() || (enter && rank == 0) {
                            chosen = Some(cmd);
                        }
                    }

                    if filtered.is_empty() {
                        ui.label(
                            egui::RichText::new("no matching command")
                                .size(9.0)
                                .color(theme::FAINT)
                                .font(egui::FontId::new(9.0, egui::FontFamily::Monospace)),
                        );
                    }

                    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        close = true;
                    }
                });
            });

        if let Some(cmd) = chosen {
            match cmd {
                Cmd::New => self.new_doc(),
                Cmd::Open => self.open_project(),
                Cmd::Save => self.save_project(),
                Cmd::ExportSvg => self.export_svg(),
                Cmd::ExportPng => self.export_png("export/solemn4d.png", 2.0),
                Cmd::Demo => self.load_demo(),
                Cmd::AgentDemo => self.run_agent_demo(),
                Cmd::Undo => self.undo(),
                Cmd::Redo => self.redo(),
                Cmd::Fit => {
                    self.centered = false;
                    self.fit_page();
                }
                Cmd::Grid => self.show_grid = !self.show_grid,
                Cmd::Inspector => self.show_inspector = !self.show_inspector,
                Cmd::AddLayer => {
                    self.doc.add_layer(None);
                }
                Cmd::Layout6 => {
                    self.doc.page.panels.clear();
                    self.doc.page.layout_panels(2, 3, 34.0, 22.0);
                }
                Cmd::Clear => {
                    self.doc.begin_undo();
                    self.doc.page.layers.iter_mut().for_each(|l| {
                        l.strokes.clear();
                        l.shapes.clear();
                        l.texts.clear();
                        l.raster = None;
                    });
                    self.doc.page.bubbles.clear();
                    self.doc.page.sound_effects.clear();
                }
                Cmd::Mcp => {
                    if self.server.is_some() {
                        self.stop_server();
                    } else {
                        self.start_server();
                    }
                }
            }
            close = true;
        }
        if close {
            self.show_command = false;
            self.command_query.clear();
        }
    }
}

impl eframe::App for SolemnApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Form Derivation: hot reload, worker pump, draft/full scheduling
        self.form.maybe_hot_reload();
        self.form.tick(ctx);

        // Ink Studio takes the whole window while active.
        if self.ink_mode {
            if self.ink.ui(ctx) {
                self.ink_mode = false;
            }
            return;
        }
        // Dev hook: kick off one redraw from an env var so headless verification
        // and demos can show the real canvas without manual clicking.
        if !self.autorun_redraw_done {
            self.autorun_redraw_done = true;
            if let Ok(path) = std::env::var("SOLEMN_REDRAW_PATH") {
                if !path.trim().is_empty() {
                    self.kernel_image_path = path.trim().to_string();
                    self.kernel_redraw_image();
                }
            }
        }
        // Drag-and-drop an image straight from the OS: select + redraw instantly.
        let dropped: Option<std::path::PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .find(|p| {
                    p.extension()
                        .and_then(|e| e.to_str())
                        .map(|e| {
                            matches!(
                                e.to_ascii_lowercase().as_str(),
                                "png" | "jpg" | "jpeg" | "webp" | "bmp" | "gif" | "tif"
                                    | "tiff" | "jfif"
                            )
                        })
                        .unwrap_or(false)
                })
        });
        if let Some(path) = dropped {
            self.kernel_image_path = path.to_string_lossy().to_string();
            if let Some(parent) = path.parent() {
                self.kernel_image_dir = parent.to_string_lossy().to_string();
                self.kernel_refresh_images();
            }
            self.kernel_log_push(format!("KERNEL // dropped {}", path.display()));
            self.kernel_redraw_image();
        }
        self.pump_jobs();
        self.pump_kernel_job();
        if let Some(term) = self.terminal.as_mut() {
            term.pump();
        }
        self.shortcuts(ctx);

        top_bar(self, ctx);
        bottom_bar(self, ctx);
        left_panel(self, ctx);
        right_panel(self, ctx);
        self.canvas(ctx);
        self.command_palette(ctx);

        let frame_ms = 16;
        ctx.request_repaint_after(std::time::Duration::from_millis(frame_ms));
    }
}

/// Heavy redraw work: load, normalize, vectorize, fit to the page, and build a
/// coarse color underpainting. Runs on a worker thread so the UI stays live.
fn compute_redraw(
    path: &str,
    mode: &str,
    preset: solemn_engine::vectorize::StylePreset,
    wash: bool,
    page_w: f32,
    page_h: f32,
) -> anyhow::Result<RedrawJobResult> {
    let gray = solemn_engine::vectorize::load_gray_normalized(
        path,
        solemn_engine::vectorize::DEFAULT_MAX_DIM,
    )?;
    let (width, height) = gray.dimensions();
    let resolved = if mode == "auto" {
        solemn_engine::vectorize::recommend_mode(&gray)
    } else {
        mode
    };
    let mut raw = match resolved {
        "edge" => solemn_engine::vectorize::gray_to_edge_sketch_ops(&gray, 0, 1.2),
        "fill" => solemn_engine::vectorize::gray_image_to_ops(&gray, 128, 2.0),
        _ => solemn_engine::vectorize::gray_to_sketch_ops(&gray, 0, 1.2),
    };
    // Fit the image geometry into the comic page, preserving aspect ratio.
    solemn_engine::vectorize::fit_ops(
        &mut raw,
        width as f32,
        height as f32,
        page_w,
        page_h,
        0.04,
    );
    let marks = raw.len();
    let ops: Vec<solemn_engine::kernel::Op> = raw
        .iter()
        .map(|op| solemn_engine::vectorize::apply_style_preset(op, preset))
        .collect();

    // Coarse color underpainting from the source (skipped for B&W art).
    let mut wash_grid = None;
    if wash {
        if let Ok(rgb) =
            solemn_engine::vectorize::load_rgb_normalized(path, solemn_engine::vectorize::DEFAULT_MAX_DIM)
        {
            if let Some(mut grid) =
                solemn_engine::vectorize::color_wash_grid(&rgb, 40, 0.40)
            {
                // Same fit as the ink so the colour sits exactly under the lines.
                let avail_w = page_w * 0.92;
                let avail_h = page_h * 0.92;
                let s = (avail_w / width as f32).min(avail_h / height as f32);
                let tx = (page_w - width as f32 * s) * 0.5;
                let ty = (page_h - height as f32 * s) * 0.5;
                grid.x = grid.x * s + tx;
                grid.y = grid.y * s + ty;
                grid.w *= s;
                grid.h *= s;
                wash_grid = Some(grid);
            }
        }
    }

    let file = path
        .rsplit(|c| c == '\\' || c == '/')
        .next()
        .unwrap_or(path)
        .to_string();
    Ok(RedrawJobResult {
        ops,
        wash: wash_grid,
        marks,
        width,
        height,
        file,
        mode: resolved.to_string(),
        preset_label: String::new(),
        error: None,
    })
}

/// Resolve the shipped storyboard fixture both when running from the repo
/// (`cargo run`) and when the executable lives under `target/debug`.
fn storyboard_spec_path() -> Option<std::path::PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("docs/storyboard-spec.json"));
    }
    candidates.push(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/storyboard-spec.json"),
    );
    candidates.into_iter().find(|p| p.exists())
}

#[cfg(test)]
mod redraw_tests {
    use super::*;
    use solemn_engine::kernel::Op;

    fn out_dir() -> std::path::PathBuf {
        let d = std::env::temp_dir().join("solemn4d_redraw_test");
        let _ = std::fs::create_dir_all(&d);
        d
    }

    fn line_art_png() -> String {
        let p = out_dir().join("line_art.png");
        let img = image::RgbImage::from_fn(400, 300, |x, y| {
            let dx = x as f32 - 200.0;
            let dy = y as f32 - 150.0;
            let r = (dx * dx + dy * dy).sqrt();
            let ring = (r - 80.0).abs() < 4.0;
            let bar = y >= 250 && y <= 258;
            if ring || bar {
                image::Rgb([10, 10, 10])
            } else {
                image::Rgb([252, 250, 245])
            }
        });
        img.save(&p).unwrap();
        p.to_string_lossy().to_string()
    }

    fn color_png() -> String {
        let p = out_dir().join("color.png");
        let img = image::RgbImage::from_fn(320, 240, |x, y| match (x < 160, y < 120) {
            (true, true) => image::Rgb([200, 30, 30]),
            (true, false) => image::Rgb([30, 160, 60]),
            (false, true) => image::Rgb([30, 60, 200]),
            (false, false) => image::Rgb([220, 180, 20]),
        });
        img.save(&p).unwrap();
        p.to_string_lossy().to_string()
    }

    fn photo_png() -> String {
        let p = out_dir().join("photo.png");
        let img = image::RgbImage::from_fn(360, 260, |x, y| {
            let base = x as f32 / 360.0 * 150.0 + 20.0;
            let dx = x as f32 - 260.0;
            let dy = y as f32 - 90.0;
            let glow = (1.0 - ((dx * dx + dy * dy).sqrt() / 90.0)).clamp(0.0, 1.0) * 220.0;
            // A dark portrait-ish silhouette gives the edge detector real
            // contours instead of a featureless gradient.
            let sx = (x as f32 - 170.0) / 72.0;
            let sy = (y as f32 - 130.0) / 92.0;
            let head = sx * sx + sy * sy < 1.0;
            let v = if head { 28.0 } else { (base + glow).min(255.0) };
            image::Rgb([v as u8, v as u8, v as u8])
        });
        img.save(&p).unwrap();
        p.to_string_lossy().to_string()
    }

    fn add_bounds(op: &Op, min: &mut [f32; 2], max: &mut [f32; 2]) {
        let mut add = |x: f32, y: f32| {
            min[0] = min[0].min(x);
            min[1] = min[1].min(y);
            max[0] = max[0].max(x);
            max[1] = max[1].max(y);
        };
        match op {
            Op::Line { from, to, .. } => {
                add(from[0], from[1]);
                add(to[0], to[1]);
            }
            Op::Polyline { points, .. } | Op::Stroke { points, .. } => {
                for p in points {
                    add(p[0], p[1]);
                }
            }
            _ => {}
        }
    }

    #[test]
    fn auto_line_art_is_fitted_vector_without_wash() {
        let path = line_art_png();
        let r = compute_redraw(
            &path,
            "auto",
            solemn_engine::vectorize::StylePreset::MangaInk,
            true,
            600.0,
            600.0,
        )
        .expect("redraw should succeed");
        assert!(r.error.is_none());
        assert!(r.marks > 0, "expected vector marks");
        assert!(r.wash.is_none(), "B&W line art should skip the wash");
        assert_eq!(r.mode, "ink", "auto should classify line art as ink");

        let mut min = [f32::INFINITY; 2];
        let mut max = [f32::NEG_INFINITY; 2];
        for op in &r.ops {
            add_bounds(op, &mut min, &mut max);
        }
        assert!(min[0].is_finite(), "expected some point geometry");
        assert!(min[0] >= -6.0 && min[1] >= -6.0, "fitted min out of page");
        assert!(max[0] <= 606.0 && max[1] <= 606.0, "fitted max out of page");
    }

    #[test]
    fn color_upload_produces_dense_wash() {
        let path = color_png();
        let r = compute_redraw(
            &path,
            "auto",
            solemn_engine::vectorize::StylePreset::MangaInk,
            true,
            600.0,
            600.0,
        )
        .expect("redraw should succeed");
        assert!(r.marks > 0);
        let w = r.wash.expect("colour image should produce a wash");
        assert!(w.cols >= 8 && w.rows >= 8);
        assert_eq!(w.colors.len(), (w.cols * w.rows) as usize);
        assert!(w.w > 0.0 && w.h > 0.0);
        assert!(w.colors.iter().any(|c| c[3] > 0.0), "wash should not be empty");
    }

    #[test]
    fn auto_photo_chooses_edge_mode() {
        let path = photo_png();
        let gray = solemn_engine::vectorize::load_gray_normalized(
            &path,
            solemn_engine::vectorize::DEFAULT_MAX_DIM,
        )
        .expect("load photo");
        assert_eq!(
            solemn_engine::vectorize::recommend_mode(&gray),
            "edge",
            "photo-like content should route to edges"
        );
        let r = compute_redraw(
            &path,
            "auto",
            solemn_engine::vectorize::StylePreset::MangaInk,
            false,
            600.0,
            600.0,
        )
        .expect("redraw should succeed");
        assert_eq!(r.mode, "edge");
        assert!(r.marks > 0);
    }
}
