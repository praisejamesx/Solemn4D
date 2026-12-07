//! A real PTY terminal living in the inspector.
//!
//! The model does not need to be wired into the app: the user can run any
//! agent CLI (opencode, claude, etc.) in this shell, point it at the MCP
//! endpoint, and watch its tool calls land on the board. The terminal is a
//! ConPTY on Windows, parsed with `vt100`, so full-screen TUIs work.

use std::io::{Read, Write};
use std::num::NonZeroU16;
use std::sync::mpsc::{self, Receiver};
use std::thread;

use egui::{
    self, Align, Color32, FontFamily, FontId, Pos2, Rect, Rounding, Stroke, TextFormat,
};
use portable_pty::{native_pty_system, CommandBuilder, MasterPty, PtySize};
use vt100::Color as TermColor;

use crate::theme;
use super::panels::{mini_button, section_header};
use super::SolemnApp;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TerminalProgram {
    Shell,
    Opencode,
}

pub struct TerminalState {
    parser: vt100::Parser,
    master: Box<dyn MasterPty + Send>,
    /// Keep the slave side alive for the lifetime of the session; ConPTY
    /// closes the output pipe if the pseudoconsole handle is dropped.
    _slave: Box<dyn portable_pty::SlavePty + Send>,
    writer: Box<dyn Write + Send>,
    rx: Receiver<Vec<u8>>,
    child: Box<dyn portable_pty::Child + Send + Sync>,
    rows: u16,
    cols: u16,
    pub focused: bool,
    pub dark: bool,
    pub exited: bool,
    pub title: String,
}

impl TerminalState {
    pub fn spawn(program: TerminalProgram) -> anyhow::Result<Self> {
        let rows = 30;
        let cols = 100;
        let pty = native_pty_system();
        let pair = pty.openpty(PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        })?;

        let mut cmd = match program {
            TerminalProgram::Shell => {
                let mut c = CommandBuilder::new("powershell.exe");
                c.arg("-NoLogo");
                c
            }
            TerminalProgram::Opencode => {
                // opencode is usually a .cmd shim on Windows, which
                // CreateProcess cannot launch directly. Let PowerShell own it.
                let mut c = CommandBuilder::new("powershell.exe");
                c.args(["-NoLogo", "-NoExit", "-Command", "opencode"]);
                c
            }
        };
        cmd.cwd(workspace_root());
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");

        let child = pair.slave.spawn_command(cmd)?;
        let mut reader = pair.master.try_clone_reader()?;
        let writer = pair.master.take_writer()?;
        let (tx, rx) = mpsc::channel::<Vec<u8>>();
        thread::spawn(move || {
            let mut buf = [0u8; 8192];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        if tx.send(buf[..n].to_vec()).is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
        });

        Ok(Self {
            parser: vt100::Parser::new(
                NonZeroU16::new(rows).unwrap(),
                NonZeroU16::new(cols).unwrap(),
                4000,
            ),
            master: pair.master,
            _slave: pair.slave,
            writer,
            rx,
            child,
            rows,
            cols,
            focused: false,
            dark: false,
            exited: false,
            title: match program {
                TerminalProgram::Shell => "POWERSHELL".to_string(),
                TerminalProgram::Opencode => "OPENCODE".to_string(),
            },
        })
    }

    pub fn pump(&mut self) {
        while let Ok(chunk) = self.rx.try_recv() {
            self.parser.process(&chunk);
            self.respond(&chunk);
        }
        if !self.exited {
            if let Ok(Some(_)) = self.child.try_wait() {
                self.exited = true;
            }
        }
    }

    pub fn send(&mut self, text: &str) {
        let _ = self.writer.write_all(text.as_bytes());
        let _ = self.writer.flush();
    }

    /// Answer the handful of terminal queries that blocking CLIs (PSReadLine,
    /// opencode, full-screen TUIs) wait for. Without DSR/DA replies the child
    /// stops after its first `ESC[6n` and the panel looks blank forever.
    fn respond(&mut self, chunk: &[u8]) {
        let mut replies = String::new();
        let mut i = 0;
        while i < chunk.len() {
            if chunk[i] == 0x1b && i + 1 < chunk.len() {
                match chunk[i + 1] {
                    b'[' => {
                        let start = i + 2;
                        let mut j = start;
                        while j < chunk.len() && !(0x40..=0x7e).contains(&chunk[j]) {
                            j += 1;
                        }
                        if j >= chunk.len() {
                            break;
                        }
                        let params = &chunk[start..j];
                        match chunk[j] {
                            b'n' if params == b"6" => {
                                let (r, c) = self.parser.screen().cursor_position();
                                replies.push_str(&format!("\x1b[{};{}R", r + 1, c + 1));
                            }
                            b'n' if params == b"5" => replies.push_str("\x1b[0n"),
                            b'c' if params.first() == Some(&b'>') => {
                                replies.push_str("\x1b[>0;10;1c")
                            }
                            b'c' => replies.push_str("\x1b[?1;2c"),
                            b't' if params == b"18" => {
                                replies.push_str(&format!("\x1b[8;{};{}t", self.rows, self.cols))
                            }
                            _ => {}
                        }
                        i = j + 1;
                        continue;
                    }
                    b']' => {
                        let start = i + 2;
                        let mut j = start;
                        while j < chunk.len() {
                            if chunk[j] == 0x07 {
                                break;
                            }
                            if chunk[j] == 0x1b
                                && j + 1 < chunk.len()
                                && chunk[j + 1] == b'\\'
                            {
                                break;
                            }
                            j += 1;
                        }
                        if j >= chunk.len() {
                            break;
                        }
                        let content = &chunk[start..j];
                        if content.starts_with(b"10;") && content.contains(&b'?') {
                            replies.push_str("\x1b]10;rgb:1111/1818/2727\x1b\\");
                        } else if content.starts_with(b"11;") && content.contains(&b'?') {
                            replies.push_str("\x1b]11;rgb:FEFE/FCFC/F8F8\x1b\\");
                        }
                        i = if chunk[j] == 0x07 { j + 1 } else { j + 2 };
                        continue;
                    }
                    _ => {}
                }
            }
            i += 1;
        }
        if !replies.is_empty() {
            let _ = self.writer.write_all(replies.as_bytes());
            let _ = self.writer.flush();
        }
    }

    fn write_bytes(&mut self, bytes: &[u8]) {
        if bytes.is_empty() {
            return;
        }
        let _ = self.writer.write_all(bytes);
        let _ = self.writer.flush();
    }

    fn resize(&mut self, rows: u16, cols: u16) {
        let rows = rows.max(2);
        let cols = cols.max(20);
        if rows == self.rows && cols == self.cols {
            return;
        }
        self.rows = rows;
        self.cols = cols;
        self.parser.set_size(
            NonZeroU16::new(rows).unwrap(),
            NonZeroU16::new(cols).unwrap(),
        );
        let _ = self.master.resize(PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        });
    }

    /// Render the terminal surface and route keyboard events into the PTY.
    /// `enabled` is false while a modal (command palette) owns the keyboard.
    pub fn draw(&mut self, ui: &mut egui::Ui, enabled: bool) {
        let font_size = 10.0;
        let font_id = FontId::new(font_size, FontFamily::Monospace);
        let (char_w, line_h) = ui.fonts(|f| {
            let g = f.layout_no_wrap("M".to_owned(), font_id.clone(), Color32::WHITE);
            (g.size().x.max(1.0), (font_size * 1.34).max(g.size().y))
        });

        let avail = ui.available_size();
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(avail.x, avail.y.max(80.0)), egui::Sense::click());
        if response.clicked() {
            response.request_focus();
        }
        let focused = response.has_focus();
        self.focused = focused;

        let pad = 6.0;
        let inner = rect.shrink(pad);
        let cols = ((inner.width() / char_w).floor() as u16).max(20);
        let rows = ((inner.height() / line_h).floor() as u16).max(4);
        self.resize(rows, cols);

        let bg = if self.dark {
            Color32::from_rgb(11, 16, 24)
        } else {
            theme::PAPER
        };
        let edge = if focused {
            theme::PRIMARY_RED
        } else if self.exited {
            theme::FAINT
        } else {
            theme::BORDER_STRONG
        };
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, Rounding::ZERO, bg);
        painter.rect_stroke(rect, Rounding::ZERO, Stroke::new(1.0, edge));
        theme::corner_marks(&painter, rect, 8.0, if focused { theme::PRIMARY_RED } else { theme::HAIR });

        if focused && enabled {
            self.route_input(ui);
        }

        let screen = self.parser.screen();
        let (cursor_row, cursor_col) = screen.cursor_position();
        let default_fg = if self.dark { Color32::from_rgb(226, 232, 240) } else { theme::INK };

        for row in 0..rows {
            let mut job = egui::text::LayoutJob::default();
            job.wrap.max_width = f32::INFINITY;
            job.wrap.max_rows = 1;
            job.wrap.break_anywhere = false;
            job.break_on_newline = false;
            let mut run = String::new();
            let mut fmt: Option<TextFormat> = None;
            let mut col = 0;
            while col < cols {
                let Some(cell) = screen.cell(row, col) else {
                    col += 1;
                    continue;
                };
                if cell.is_wide_continuation() {
                    col += 1;
                    continue;
                }
                let text = if cell.has_contents() { cell.contents() } else { " " };
                let mut fg = map_color(cell.fgcolor(), false, self.dark);
                let mut bgc = map_color(cell.bgcolor(), true, self.dark);
                if cell.inverse() {
                    std::mem::swap(&mut fg, &mut bgc);
                }
                let background = if !cell.inverse() && cell.bgcolor() == TermColor::Default {
                    Color32::TRANSPARENT
                } else {
                    bgc
                };
                let next = TextFormat {
                    font_id: font_id.clone(),
                    color: fg,
                    background,
                    italics: cell.italic(),
                    underline: if cell.underline() {
                        Stroke::new(1.0, fg)
                    } else {
                        Stroke::NONE
                    },
                    line_height: Some(line_h),
                    valign: Align::BOTTOM,
                    ..Default::default()
                };
                if fmt.as_ref() != Some(&next) {
                    if let Some(prev) = fmt.take() {
                        if !run.is_empty() {
                            job.append(&run, 0.0, prev);
                            run.clear();
                        }
                    }
                    fmt = Some(next);
                }
                run.push_str(text);
                col += if cell.is_wide() { 2 } else { 1 };
            }
            if let Some(prev) = fmt.take() {
                if run.is_empty() {
                    run.push(' ');
                }
                job.append(&run, 0.0, prev);
            }
            // Layout and paint this row immediately. Keeping the galleys
            // local avoids building a frame-sized cache every repaint.
            let galley = ui.fonts(|f| f.layout_job(job));
            let y = inner.top() + row as f32 * line_h;
            if y + line_h > rect.bottom() {
                break;
            }
            painter.galley(Pos2::new(inner.left(), y), galley, default_fg);
        }

        // Cursor: a solid red block when active, hollow when unfocused.
        if !screen.hide_cursor() && cursor_row < rows && cursor_col < cols {
            let crect = Rect::from_min_size(
                Pos2::new(
                    inner.left() + cursor_col as f32 * char_w,
                    inner.top() + cursor_row as f32 * line_h,
                ),
                egui::vec2(char_w.max(2.0), line_h.max(2.0)),
            );
            let blink = (ui.input(|i| i.time) * 2.0).fract() < 0.55;
            if focused && blink {
                painter.rect_filled(crect, Rounding::ZERO, theme::red_alpha(170));
                painter.rect_stroke(
                    crect,
                    Rounding::ZERO,
                    Stroke::new(1.0, theme::PRIMARY_RED),
                );
            } else {
                painter.rect_stroke(
                    crect,
                    Rounding::ZERO,
                    Stroke::new(1.0, theme::red_alpha(120)),
                );
            }
        }

        if self.exited {
            let r = Rect::from_min_size(
                Pos2::new(rect.right() - 92.0, rect.top() + 6.0),
                egui::vec2(82.0, 16.0),
            );
            painter.rect_filled(r, Rounding::ZERO, theme::SURFACE);
            painter.rect_stroke(r, Rounding::ZERO, Stroke::new(1.0, theme::AMBER));
            painter.text(
                r.center(),
                egui::Align2::CENTER_CENTER,
                "EXITED",
                theme::mono(8.0),
                theme::AMBER,
            );
        }
    }

    fn route_input(&mut self, ui: &mut egui::Ui) {
        let bracketed = self.parser.screen().bracketed_paste();
        let events = ui.input(|i| i.events.clone());
        let mut out: Vec<u8> = Vec::new();
        for event in events {
            match event {
                egui::Event::Text(t) => {
                    if t != "\n" && t != "\r" {
                        out.extend_from_slice(t.as_bytes());
                    }
                }
                egui::Event::Paste(t) => {
                    if bracketed {
                        out.extend_from_slice(b"\x1b[200~");
                        out.extend_from_slice(t.as_bytes());
                        out.extend_from_slice(b"\x1b[201~");
                    } else {
                        out.extend_from_slice(t.as_bytes());
                    }
                }
                egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => {
                    if let Some(bytes) = key_bytes(key, modifiers) {
                        out.extend_from_slice(&bytes);
                    }
                }
                _ => {}
            }
        }
        self.write_bytes(&out);
    }

    pub fn contents(&self) -> String {
        self.parser.screen().contents()
    }
}

impl Drop for TerminalState {
    fn drop(&mut self) {
        let _ = self.child.kill();
    }
}

impl SolemnApp {
    pub fn terminal_start(&mut self, program: TerminalProgram) {
        self.terminal_error = None;
        match TerminalState::spawn(program) {
            Ok(term) => {
                let title = term.title.clone();
                self.terminal = Some(term);
                self.status = format!("TERM // {title} ONLINE");
                self.push_log(format!("terminal: {title} online"));
            }
            Err(err) => {
                self.terminal = None;
                let msg = format!("{err:#}");
                self.terminal_error = Some(msg.clone());
                self.status = "TERM // SPAWN FAILED".to_string();
                self.push_log(format!("terminal failed: {msg}"));
            }
        }
    }

    /// Write a project-local opencode config that points at this app's MCP
    /// endpoint. Existing hand-authored configs are never clobbered.
    pub fn wire_opencode(&mut self) {
        let root = workspace_root();
        let path = root.join("opencode.json");
        if path.exists() {
            let existing = std::fs::read_to_string(&path).unwrap_or_default();
            if !existing.contains("\"solemn4d\"") {
                self.status = "OPENCODE // config exists, not overwritten".to_string();
                self.push_log(format!(
                    "opencode config at {} already exists; add the MCP entry manually",
                    path.display()
                ));
                return;
            }
        }
        let url = if self.server_url.is_empty() {
            format!("http://127.0.0.1:{}/mcp", self.server_port)
        } else {
            self.server_url.clone()
        };
        let bridge = root.join("scripts/solemn4d-mcp.mjs");
        // opencode's remote transport expects an SSE handshake this tiny
        // server does not implement. A local stdio bridge is universal.
        let server = if bridge.exists() {
            serde_json::json!({
                "type": "local",
                "command": ["node", bridge.to_string_lossy().to_string()],
                "environment": { "SOLEMN4D_MCP_URL": url },
                "timeout": 20000,
                "enabled": true
            })
        } else {
            serde_json::json!({
                "type": "remote",
                "url": url,
                "timeout": 20000,
                "enabled": true
            })
        };
        let config = serde_json::json!({
            "$schema": "https://opencode.ai/config.json",
            "mcp": { "solemn4d": server }
        });
        let text = serde_json::to_string_pretty(&config).unwrap_or_default();
        match std::fs::write(&path, text) {
            Ok(_) => {
                self.status = format!("MCP WIRED // {}", path.display());
                self.push_log(format!("wired opencode MCP at {url}"));
            }
            Err(err) => {
                self.status = format!("MCP WIRE FAILED // {err}");
                self.push_log(format!("opencode config write failed: {err}"));
            }
        }
    }

    pub fn terminal_panel(&mut self, ui: &mut egui::Ui) {
        section_header(ui, crate::icons::Icon::Terminal, "TERMINAL // AGENT SHELL");
        ui.add_space(2.0);

        let running = self.terminal.is_some();
        let dark = self.terminal.as_ref().map(|t| t.dark).unwrap_or(false);
        ui.horizontal_wrapped(|ui| {
            if mini_button(ui, "OPENCODE", false).clicked() {
                self.terminal = None;
                self.terminal_start(TerminalProgram::Opencode);
            }
            if mini_button(ui, "SHELL", running).clicked() {
                self.terminal = None;
                self.terminal_start(TerminalProgram::Shell);
            }
            if mini_button(ui, "INK/PAPER", dark).clicked() {
                if let Some(term) = self.terminal.as_mut() {
                    term.dark = !term.dark;
                }
            }
            if mini_button(ui, "COPY", false).clicked() {
                if let Some(term) = self.terminal.as_ref() {
                    let text = term.contents();
                    ui.ctx().output_mut(|o| o.copied_text = text);
                }
            }
            if mini_button(ui, "WIRE MCP", false).clicked() {
                self.wire_opencode();
            }
        });

        let url = self.server_url.clone();
        let live = self.server.is_some();
        ui.horizontal(|ui| {
            theme::led(
                ui.painter(),
                egui::pos2(ui.cursor().left() + 4.0, ui.cursor().top() + 8.0),
                live,
                theme::GREEN,
            );
            ui.add_space(12.0);
            let label = if live {
                format!("MCP {url}")
            } else {
                "MCP OFFLINE — start it in AGENT".to_string()
            };
            ui.label(
                egui::RichText::new(label)
                    .size(8.0)
                    .color(if live { theme::MUTED } else { theme::AMBER })
                    .font(FontId::new(8.0, FontFamily::Monospace)),
            );
            if live && mini_button(ui, "COPY URL", false).clicked() {
                ui.ctx().output_mut(|o| o.copied_text = url);
            }
        });
        ui.add(
            egui::Label::new(
                egui::RichText::new(
                    "Run opencode here. WIRE MCP writes the local bridge; restart opencode after wiring. Its tool calls draw on the board.",
                )
                .size(8.0)
                .color(theme::FAINT)
                .font(FontId::new(8.0, FontFamily::Monospace)),
            )
            .wrap(true),
        );
        ui.add_space(2.0);

        if self.terminal.is_none() && self.terminal_error.is_none() {
            self.terminal_start(TerminalProgram::Shell);
        }

        if let Some(err) = self.terminal_error.clone() {
            ui.label(
                egui::RichText::new(format!("SPAWN FAILED // {err}"))
                    .size(8.5)
                    .color(theme::PRIMARY_RED_DARK)
                    .font(FontId::new(8.5, FontFamily::Monospace)),
            );
            if mini_button(ui, "RETRY SHELL", true).clicked() {
                self.terminal_start(TerminalProgram::Shell);
            }
            return;
        }

        let enabled = !self.show_command;
        if let Some(term) = self.terminal.as_mut() {
            term.draw(ui, enabled);
        }
    }
}

pub(crate) fn workspace_root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .map(|p| p.to_path_buf())
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| std::path::PathBuf::from("."))
}

fn is_ctrl(modifiers: egui::Modifiers) -> bool {
    modifiers.ctrl || modifiers.command
}

fn key_bytes(key: egui::Key, modifiers: egui::Modifiers) -> Option<Vec<u8>> {
    if is_ctrl(modifiers) {
        let b = match key {
            egui::Key::A => 0x01,
            egui::Key::B => 0x02,
            egui::Key::C => 0x03,
            egui::Key::D => 0x04,
            egui::Key::E => 0x05,
            egui::Key::F => 0x06,
            egui::Key::G => 0x07,
            egui::Key::H => 0x08,
            egui::Key::I => 0x09,
            egui::Key::J => 0x0a,
            egui::Key::K => 0x0b,
            egui::Key::L => 0x0c,
            egui::Key::M => 0x0d,
            egui::Key::N => 0x0e,
            egui::Key::O => 0x0f,
            egui::Key::P => 0x10,
            egui::Key::Q => 0x11,
            egui::Key::R => 0x12,
            egui::Key::S => 0x13,
            egui::Key::T => 0x14,
            egui::Key::U => 0x15,
            egui::Key::V => 0x16,
            egui::Key::W => 0x17,
            egui::Key::X => 0x18,
            egui::Key::Y => 0x19,
            egui::Key::Z => 0x1a,
            egui::Key::Space => 0x00,
            _ => return None,
        };
        return Some(vec![b]);
    }

    let seq: Vec<u8> = match key {
        egui::Key::Enter => b"\r".to_vec(),
        egui::Key::Backspace => b"\x7f".to_vec(),
        egui::Key::Tab => {
            if modifiers.shift {
                b"\x1b[Z".to_vec()
            } else {
                b"\t".to_vec()
            }
        }
        egui::Key::Escape => b"\x1b".to_vec(),
        egui::Key::ArrowUp => arrow(b'A', modifiers),
        egui::Key::ArrowDown => arrow(b'B', modifiers),
        egui::Key::ArrowRight => arrow(b'C', modifiers),
        egui::Key::ArrowLeft => arrow(b'D', modifiers),
        egui::Key::Home => nav(b'H', modifiers),
        egui::Key::End => nav(b'F', modifiers),
        egui::Key::Insert => b"\x1b[2~".to_vec(),
        egui::Key::Delete => b"\x1b[3~".to_vec(),
        egui::Key::PageUp => b"\x1b[5~".to_vec(),
        egui::Key::PageDown => b"\x1b[6~".to_vec(),
        egui::Key::F1 => b"\x1bOP".to_vec(),
        egui::Key::F2 => b"\x1bOQ".to_vec(),
        egui::Key::F3 => b"\x1bOR".to_vec(),
        egui::Key::F4 => b"\x1bOS".to_vec(),
        egui::Key::F5 => b"\x1b[15~".to_vec(),
        egui::Key::F6 => b"\x1b[17~".to_vec(),
        egui::Key::F7 => b"\x1b[18~".to_vec(),
        egui::Key::F8 => b"\x1b[19~".to_vec(),
        egui::Key::F9 => b"\x1b[20~".to_vec(),
        egui::Key::F10 => b"\x1b[21~".to_vec(),
        egui::Key::F11 => b"\x1b[23~".to_vec(),
        egui::Key::F12 => b"\x1b[24~".to_vec(),
        _ => return None,
    };
    Some(seq)
}

fn modifier_code(modifiers: egui::Modifiers) -> u8 {
    let mut code = 1;
    if modifiers.shift {
        code += 1;
    }
    if modifiers.alt {
        code += 2;
    }
    if is_ctrl(modifiers) {
        code += 4;
    }
    code
}

fn arrow(final_byte: u8, modifiers: egui::Modifiers) -> Vec<u8> {
    let code = modifier_code(modifiers);
    if code == 1 {
        vec![0x1b, b'[', final_byte]
    } else {
        format!("\x1b[1;{code}{}", final_byte as char).into_bytes()
    }
}

fn nav(final_byte: u8, modifiers: egui::Modifiers) -> Vec<u8> {
    let code = modifier_code(modifiers);
    if code == 1 {
        vec![0x1b, b'[', final_byte]
    } else {
        format!("\x1b[1;{code}{}", final_byte as char).into_bytes()
    }
}

/// Map ANSI colors onto the light paper palette. White text becomes ink so
/// TUIs designed for dark terminals stay legible on paper; the INK/PAPER
/// toggle swaps to a conventional dark surface when a theme needs it.
fn map_color(c: TermColor, is_bg: bool, dark: bool) -> Color32 {
    if dark {
        return match c {
            TermColor::Default => {
                if is_bg {
                    Color32::from_rgb(11, 16, 24)
                } else {
                    Color32::from_rgb(226, 232, 240)
                }
            }
            TermColor::Idx(i) => ansi(dark, i),
            TermColor::Rgb(r, g, b) => {
                if r as u16 + g as u16 + (b as u16) < 40 {
                    Color32::from_rgb(148, 163, 184)
                } else {
                    Color32::from_rgb(r, g, b)
                }
            }
        };
    }
    match c {
        TermColor::Default => {
            if is_bg {
                theme::PAPER
            } else {
                theme::INK
            }
        }
        TermColor::Idx(i) => ansi(dark, i),
        TermColor::Rgb(r, g, b) => {
            let lum = 0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32;
            if lum > 205.0 {
                Color32::from_rgb(55, 65, 81)
            } else if lum < 18.0 {
                theme::INK
            } else {
                Color32::from_rgb(r, g, b)
            }
        }
    }
}

fn ansi(dark: bool, i: u8) -> Color32 {
    if i >= 232 {
        let v = 8 + (i - 232) * 10;
        return Color32::from_gray(v);
    }
    if i >= 16 {
        let i = i - 16;
        let r = i / 36;
        let g = (i % 36) / 6;
        let b = i % 6;
        let level = |v: u8| -> u8 {
            match v {
                0 => 0,
                1 => 95,
                2 => 135,
                3 => 175,
                4 => 215,
                _ => 255,
            }
        };
        return Color32::from_rgb(level(r), level(g), level(b));
    }
    if dark {
        const DARK: [(u8, u8, u8); 16] = [
            (17, 24, 39),
            (248, 113, 113),
            (74, 222, 128),
            (250, 204, 21),
            (96, 165, 250),
            (192, 132, 252),
            (34, 211, 238),
            (229, 231, 235),
            (107, 114, 128),
            (252, 165, 165),
            (134, 239, 172),
            (253, 224, 71),
            (147, 197, 253),
            (216, 180, 254),
            (103, 232, 249),
            (255, 255, 255),
        ];
        let (r, g, b) = DARK[(i as usize).min(15)];
        Color32::from_rgb(r, g, b)
    } else {
        const LIGHT: [(u8, u8, u8); 16] = [
            (17, 24, 39),
            (185, 28, 28),
            (21, 128, 61),
            (161, 98, 7),
            (29, 78, 216),
            (126, 34, 206),
            (14, 116, 144),
            (55, 65, 81),
            (107, 114, 128),
            (220, 38, 38),
            (22, 163, 74),
            (202, 138, 4),
            (37, 99, 235),
            (147, 51, 234),
            (8, 145, 178),
            (156, 163, 175),
        ];
        let (r, g, b) = LIGHT[(i as usize).min(15)];
        Color32::from_rgb(r, g, b)
    }
}
