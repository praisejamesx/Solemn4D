//! Fixed chrome: command deck, tool rail, inspector, status strip.
//!
//! The layout is intentionally dense: a 40 px command deck, a 52 px tool rail,
//! a 296 px inspector and a 22 px instrument strip. Every control is a vector
//! icon on a hairline grid so the whole shell reads as an instrument, not a
//! generic desktop app.

use super::*;
use crate::icons::{self, Icon};
use crate::theme;

// ── Shared chrome primitives ────────────────────────────────────────────

pub fn icon_button(
    ui: &mut egui::Ui,
    icon: Icon,
    size: f32,
    active: bool,
    tooltip: &str,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::click());
    let hovered = response.hovered();
    let fill = if active {
        theme::PRIMARY_RED
    } else if hovered {
        theme::PRIMARY_RED_SOFT
    } else {
        Color32::TRANSPARENT
    };
    let edge = if active {
        theme::PRIMARY_RED_DARK
    } else if hovered {
        theme::PRIMARY_RED
    } else {
        Color32::TRANSPARENT
    };
    if fill != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, Rounding::ZERO, fill);
        ui.painter()
            .rect_stroke(rect, Rounding::ZERO, Stroke::new(1.0_f32, edge));
    }
    if active {
        theme::corner_marks(ui.painter(), rect, 4.0, theme::PRIMARY_RED_DARK);
    }
    let ink = if active {
        Color32::WHITE
    } else if hovered {
        theme::PRIMARY_RED_DARK
    } else {
        theme::INK_SOFT
    };
    let pad = (size * 0.22).max(4.0);
    icons::draw(ui.painter(), rect.shrink(pad), icon, ink, 1.35);
    if tooltip.is_empty() {
        response
    } else {
        response.on_hover_text(
            egui::RichText::new(tooltip)
                .size(9.0)
                .font(egui::FontId::new(9.0, egui::FontFamily::Monospace))
                .color(theme::INK),
        )
    }
}

pub fn text_icon_button(
    ui: &mut egui::Ui,
    icon: Icon,
    label: &str,
    active: bool,
    tooltip: &str,
) -> egui::Response {
    let text_w = label.len() as f32 * 6.2 + 18.0;
    let size = egui::vec2((26.0 + text_w).max(44.0), 24.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let hovered = response.hovered();
    let fill = if active {
        theme::PRIMARY_RED_SOFT
    } else if hovered {
        theme::SURFACE_RAISED
    } else {
        Color32::TRANSPARENT
    };
    let edge = if active {
        theme::PRIMARY_RED
    } else if hovered {
        theme::BORDER_STRONG
    } else {
        theme::HAIR
    };
    ui.painter().rect_filled(rect, Rounding::ZERO, fill);
    ui.painter()
        .rect_stroke(rect, Rounding::ZERO, Stroke::new(1.0_f32, edge));
    let ink = if active {
        theme::PRIMARY_RED_DARK
    } else {
        theme::INK_SOFT
    };
    icons::draw(
        ui.painter(),
        Rect::from_center_size(
            egui::pos2(rect.left() + 13.0, rect.center().y),
            egui::vec2(13.0, 13.0),
        ),
        icon,
        ink,
        1.2,
    );
    ui.painter().text(
        egui::pos2(rect.left() + 24.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::new(9.0, egui::FontFamily::Monospace),
        ink,
    );
    response.on_hover_text(
        egui::RichText::new(tooltip)
            .size(9.0)
            .font(egui::FontId::new(9.0, egui::FontFamily::Monospace)),
    )
}

fn hairline_v(ui: &mut egui::Ui, height: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(9.0, height), egui::Sense::hover());
    theme::vline(
        ui.painter(),
        rect.center().x,
        rect.top() + 6.0,
        rect.bottom() - 6.0,
        theme::BORDER,
    );
}

fn micro_label(ui: &mut egui::Ui, text: &str, color: Color32) {
    ui.label(
        egui::RichText::new(text)
            .size(8.5)
            .color(color)
            .font(egui::FontId::new(8.5, egui::FontFamily::Monospace)),
    );
}

/// Compact list row used by layers, panels, balloons, SFX and type.
pub fn list_row(
    ui: &mut egui::Ui,
    icon: Icon,
    title: &str,
    meta: &str,
    active: bool,
    right: &str,
) -> egui::Response {
    let (r, response) = ui.allocate_exact_size(
        egui::vec2((ui.available_width() - 10.0).max(40.0), 21.0),
        egui::Sense::click(),
    );
    let hot = response.hovered();
    let fill = if active {
        theme::PRIMARY_RED_SOFT
    } else if hot {
        theme::SURFACE_RAISED
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(r, Rounding::ZERO, fill);
    if active {
        ui.painter().rect_filled(
            Rect::from_min_size(r.min, egui::vec2(2.0, r.height())),
            Rounding::ZERO,
            theme::PRIMARY_RED,
        );
    }
    icons::draw(
        ui.painter(),
        Rect::from_center_size(
            egui::pos2(r.left() + 11.0, r.center().y),
            egui::vec2(11.0, 11.0),
        ),
        icon,
        if active { theme::PRIMARY_RED } else { theme::MUTED },
        1.05,
    );
    ui.painter().text(
        egui::pos2(r.left() + 20.0, r.center().y),
        egui::Align2::LEFT_CENTER,
        title,
        egui::FontId::new(9.5, egui::FontFamily::Monospace),
        if active { theme::INK } else { theme::INK_SOFT },
    );
    if !meta.is_empty() {
        ui.painter().text(
            egui::pos2(r.left() + 20.0 + title.chars().count() as f32 * 5.9, r.center().y),
            egui::Align2::LEFT_CENTER,
            meta,
            egui::FontId::new(8.0, egui::FontFamily::Monospace),
            theme::FAINT,
        );
    }
    if !right.is_empty() {
        ui.painter().text(
            egui::pos2(r.right() - 3.0, r.center().y),
            egui::Align2::RIGHT_CENTER,
            right,
            egui::FontId::new(8.0, egui::FontFamily::Monospace),
            theme::MUTED,
        );
    }
    ui.painter().line_segment(
        [egui::pos2(r.left(), r.bottom()), egui::pos2(r.right(), r.bottom())],
        Stroke::new(1.0_f32, theme::HAIR),
    );
    response
}

/// Small flat action button for inspector toolbars.
pub fn mini_button(ui: &mut egui::Ui, label: &str, active: bool) -> egui::Response {
    let w = (label.chars().count() as f32 * 5.6 + 10.0).max(30.0);
    let (r, response) = ui.allocate_exact_size(egui::vec2(w, 18.0), egui::Sense::click());
    let hot = response.hovered();
    ui.painter().rect_filled(
        r,
        Rounding::ZERO,
        if active {
            theme::PRIMARY_RED
        } else if hot {
            theme::PRIMARY_RED_SOFT
        } else {
            theme::SURFACE_RAISED
        },
    );
    ui.painter().rect_stroke(
        r,
        Rounding::ZERO,
        Stroke::new(
            1.0_f32,
            if active {
                theme::PRIMARY_RED_DARK
            } else if hot {
                theme::PRIMARY_RED
            } else {
                theme::BORDER
            },
        ),
    );
    ui.painter().text(
        r.center(),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::new(8.0, egui::FontFamily::Monospace),
        if active { Color32::WHITE } else { theme::INK_SOFT },
    );
    response
}

/// Inspector section header with icon, title and a rule that reaches the edge.
pub fn section_header(ui: &mut egui::Ui, icon: Icon, title: &str) {
    ui.add_space(2.0);
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 18.0), egui::Sense::hover());
    icons::draw(
        ui.painter(),
        Rect::from_center_size(
            egui::pos2(rect.left() + 8.0, rect.center().y),
            egui::vec2(11.0, 11.0),
        ),
        icon,
        theme::PRIMARY_RED,
        1.2,
    );
    ui.painter().text(
        egui::pos2(rect.left() + 18.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        title,
        egui::FontId::new(9.0, egui::FontFamily::Monospace),
        theme::INK,
    );
    let rule_x = rect.left() + 20.0 + title.len() as f32 * 5.6;
    ui.painter().line_segment(
        [egui::pos2(rule_x, rect.center().y), egui::pos2(rect.right(), rect.center().y)],
        Stroke::new(1.0_f32, theme::HAIR),
    );
}

// ── Top command deck ────────────────────────────────────────────────────

pub fn top_bar(app: &mut SolemnApp, ctx: &egui::Context) {
    egui::TopBottomPanel::top("top_bar")
        .exact_height(theme::TOP_HEIGHT)
        .frame(
            egui::Frame::none()
                .fill(theme::SURFACE)
                .inner_margin(egui::Margin {
                    left: 8.0,
                    right: 8.0,
                    top: 0.0,
                    bottom: 0.0,
                }),
        )
        .show(ctx, |ui| {
            let rect = ui.available_rect_before_wrap();
            theme::hline(ui.painter(), rect, rect.bottom() - 0.5, theme::BORDER_STRONG);
            // A red datum tick anchors the left edge of the deck.
            ui.painter().rect_filled(
                Rect::from_min_size(egui::pos2(rect.left(), rect.bottom() - 2.0), egui::vec2(54.0, 2.0)),
                Rounding::ZERO,
                theme::PRIMARY_RED,
            );

            ui.horizontal_centered(|ui| {
                // Brand: mark + wordmark, no tagline.
                let (mark_rect, _) = ui.allocate_exact_size(egui::vec2(20.0, 20.0), egui::Sense::hover());
                icons::draw(ui.painter(), mark_rect, Icon::Brand, theme::PRIMARY_RED, 1.4);
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.label(
                        egui::RichText::new("SOLEMN")
                            .size(11.0)
                            .strong()
                            .color(theme::INK)
                            .font(egui::FontId::new(11.0, egui::FontFamily::Monospace)),
                    );
                    ui.label(
                        egui::RichText::new("4D")
                            .size(11.0)
                            .strong()
                            .color(theme::PRIMARY_RED)
                            .font(egui::FontId::new(11.0, egui::FontFamily::Monospace)),
                    );
                });

                hairline_v(ui, theme::TOP_HEIGHT);

                // File cluster.
                if icon_button(ui, Icon::New, 24.0, false, "New page   Ctrl+N").clicked() {
                    app.new_doc();
                }
                if icon_button(ui, Icon::Open, 24.0, false, "Open project   Ctrl+O").clicked() {
                    app.open_project();
                }
                if icon_button(ui, Icon::Save, 24.0, false, "Save project   Ctrl+S").clicked() {
                    app.save_project();
                }
                if icon_button(ui, Icon::Export, 24.0, false, "Export SVG   Ctrl+E").clicked() {
                    app.export_svg();
                }

                hairline_v(ui, theme::TOP_HEIGHT);

                if icon_button(ui, Icon::Undo, 24.0, false, "Undo   Ctrl+Z")
                    .clicked()
                {
                    app.undo();
                }
                if icon_button(ui, Icon::Redo, 24.0, false, "Redo   Ctrl+Shift+Z")
                    .clicked()
                {
                    app.redo();
                }

                hairline_v(ui, theme::TOP_HEIGHT);

                // Document identity.
                let page = format!(
                    "P{:02}  ·  {:.0}×{:.0}",
                    app.page_number,
                    app.doc.page.width,
                    app.doc.page.height
                );
                micro_label(ui, &page, theme::MUTED);

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // FORM: the live derivation pipeline controls
                    {
                        let (r, resp) = ui.allocate_exact_size(egui::vec2(108.0, 24.0), egui::Sense::click());
                        let hot = resp.hovered();
                        let pts = vec![
                            egui::pos2(r.left() + 7.0, r.top()),
                            egui::pos2(r.right(), r.top()),
                            egui::pos2(r.right(), r.bottom() - 7.0),
                            egui::pos2(r.right() - 7.0, r.bottom()),
                            egui::pos2(r.left(), r.bottom()),
                            egui::pos2(r.left(), r.top() + 7.0),
                        ];
                        ui.painter().add(egui::Shape::convex_polygon(
                            pts,
                            if hot { theme::PRIMARY_RED_DARK } else { theme::PRIMARY_RED },
                            Stroke::new(1.0_f32, if hot { theme::PRIMARY_RED } else { theme::PRIMARY_RED_DARK }),
                        ));
                        ui.painter().circle_filled(egui::pos2(r.left() + 12.0, r.center().y), 2.4, Color32::from_rgb(255, 255, 255));
                        ui.painter().text(
                            egui::pos2(r.center().x + 5.0, r.center().y),
                            egui::Align2::CENTER_CENTER,
                            "FORM  /  DERIVE",
                            egui::FontId::new(8.5, egui::FontFamily::Monospace),
                            Color32::from_rgb(255, 255, 255),
                        );
                        if resp.on_hover_text("Form → Project → Select → Hand  //  Live derivation pipeline").clicked() {
                            app.tool = Tool::FormEdit;
                            app.right_tab = RightTab::Form;
                            app.show_inspector = true;
                            app.status = "FORM // DERIVE".to_string();
                        }
                    }
                    if icon_button(ui, Icon::Settings, 24.0, false, "System").clicked() {
                        app.right_tab = RightTab::Ai;
                        app.show_inspector = true;
                    }
                    if icon_button(
                        ui,
                        Icon::Layers,
                        24.0,
                        app.show_inspector,
                        "Toggle inspector   Tab",
                    )
                    .clicked()
                    {
                        app.show_inspector = !app.show_inspector;
                    }

                    // Agent activity.
                    let live = app.doc.agent_strokes.len();
                    if app.doc.agent_session.is_some() || live > 0 {
                        let (r, _) = ui.allocate_exact_size(egui::vec2(74.0, 20.0), egui::Sense::hover());
                        ui.painter()
                            .rect_filled(r, Rounding::ZERO, theme::PRIMARY_RED_SOFT);
                        ui.painter().rect_stroke(
                            r,
                            Rounding::ZERO,
                            Stroke::new(1.0_f32, theme::PRIMARY_RED),
                        );
                        theme::led(
                            ui.painter(),
                            egui::pos2(r.left() + 8.0, r.center().y),
                            true,
                            theme::PRIMARY_RED,
                        );
                        ui.painter().text(
                            egui::pos2(r.left() + 15.0, r.center().y),
                            egui::Align2::LEFT_CENTER,
                            format!("AGENT {:02}", live),
                            egui::FontId::new(8.5, egui::FontFamily::Monospace),
                            theme::PRIMARY_RED_DARK,
                        );
                    }

                    // MCP state.
                    let running = app.server.is_some();
                    let (r, resp) =
                        ui.allocate_exact_size(egui::vec2(66.0, 20.0), egui::Sense::click());
                    ui.painter().rect_stroke(
                        r,
                        Rounding::ZERO,
                        Stroke::new(1.0_f32, theme::HAIR),
                    );
                    theme::led(
                        ui.painter(),
                        egui::pos2(r.left() + 8.0, r.center().y),
                        running,
                        theme::GREEN,
                    );
                    ui.painter().text(
                        egui::pos2(r.left() + 14.0, r.center().y),
                        egui::Align2::LEFT_CENTER,
                        if running { "MCP LIVE" } else { "MCP OFF" },
                        egui::FontId::new(8.5, egui::FontFamily::Monospace),
                        if running { theme::GREEN } else { theme::FAINT },
                    );
                    if resp
                        .on_hover_text(format!(
                            "Model Context Protocol endpoint\n{}",
                            if running { &app.server_url } else { "not running" }
                        ))
                        .clicked()
                    {
                        app.right_tab = RightTab::Ai;
                        app.show_inspector = true;
                    }

                    // Command palette.
                    let (r, resp) =
                        ui.allocate_exact_size(egui::vec2(48.0, 22.0), egui::Sense::click());
                    let hot = resp.hovered();
                    ui.painter().rect_filled(
                        r,
                        Rounding::ZERO,
                        if hot { theme::PRIMARY_RED_SOFT } else { theme::SURFACE_RAISED },
                    );
                    ui.painter().rect_stroke(
                        r,
                        Rounding::ZERO,
                        Stroke::new(1.0_f32, if hot { theme::PRIMARY_RED } else { theme::BORDER_STRONG }),
                    );
                    icons::draw(
                        ui.painter(),
                        Rect::from_center_size(
                            egui::pos2(r.left() + 10.0, r.center().y),
                            egui::vec2(12.0, 12.0),
                        ),
                        Icon::Command,
                        theme::INK_SOFT,
                        1.1,
                    );
                    ui.painter().text(
                        egui::pos2(r.left() + 18.0, r.center().y),
                        egui::Align2::LEFT_CENTER,
                        "K",
                        egui::FontId::new(9.0, egui::FontFamily::Monospace),
                        theme::MUTED,
                    );
                    if resp.on_hover_text("Command palette   Ctrl+K").clicked() {
                        app.show_command = true;
                        app.command_query.clear();
                    }
                });
            });
        });
}

// ── Bottom instrument strip ─────────────────────────────────────────────

pub fn bottom_bar(app: &mut SolemnApp, ctx: &egui::Context) {
    egui::TopBottomPanel::bottom("status_bar")
        .exact_height(theme::STATUS_HEIGHT)
        .frame(
            egui::Frame::none()
                .fill(theme::INK)
                .inner_margin(egui::Margin {
                    left: 8.0,
                    right: 8.0,
                    top: 0.0,
                    bottom: 0.0,
                }),
        )
        .show(ctx, |ui| {
            let rect = ui.available_rect_before_wrap();
            ui.painter().rect_filled(
                Rect::from_min_size(rect.min, egui::vec2(rect.width(), 1.0)),
                Rounding::ZERO,
                theme::PRIMARY_RED,
            );
            let dim = Color32::from_rgb(148, 156, 170);
            let hot = Color32::from_rgb(238, 240, 244);
            let f = egui::FontId::new(8.5, egui::FontFamily::Monospace);

            ui.horizontal_centered(|ui| {
                theme::led(ui.painter(), egui::pos2(ui.cursor().left() + 4.0, ui.cursor().top() + 11.0), true, theme::PRIMARY_RED);
                ui.add_space(10.0);
                ui.label(egui::RichText::new(&app.status).size(8.5).color(hot).font(f.clone()));

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(format!("{:.0}%", app.zoom * 100.0))
                            .size(8.5)
                            .color(hot)
                            .font(f.clone()),
                    );
                    ui.label(egui::RichText::new("ZOOM").size(8.5).color(dim).font(f.clone()));
                    ui.add_space(10.0);
                    ui.label(
                        egui::RichText::new(format!(
                            "{:.0},{:.0}",
                            app.cursor_page.x, app.cursor_page.y
                        ))
                        .size(8.5)
                        .color(dim)
                        .font(f.clone()),
                    );
                    ui.label(egui::RichText::new("XY").size(8.5).color(dim).font(f.clone()));
                    ui.add_space(10.0);
                    let layer = app
                        .doc
                        .page
                        .active_layer
                        .clone()
                        .unwrap_or_else(|| "—".to_string());
                    ui.label(
                        egui::RichText::new(layer)
                            .size(8.5)
                            .color(hot)
                            .font(f.clone()),
                    );
                    ui.label(egui::RichText::new("LAYER").size(8.5).color(dim).font(f.clone()));
                    ui.add_space(10.0);
                    ui.label(
                        egui::RichText::new(app.brush_presets[app.active_preset].name.to_uppercase())
                            .size(8.5)
                            .color(hot)
                            .font(f.clone()),
                    );
                    ui.label(egui::RichText::new("BRUSH").size(8.5).color(dim).font(f.clone()));
                    ui.add_space(10.0);
                    ui.label(
                        egui::RichText::new(app.tool.label().to_uppercase())
                            .size(8.5)
                            .color(theme::PRIMARY_RED)
                            .font(f.clone()),
                    );
                    ui.label(egui::RichText::new("TOOL").size(8.5).color(dim).font(f));
                });
            });
        });
}

// ── Left tool rail ──────────────────────────────────────────────────────

pub fn left_panel(app: &mut SolemnApp, ctx: &egui::Context) {
    egui::SidePanel::left("left_tools")
        .exact_width(theme::RAIL_WIDTH)
        .resizable(false)
        .frame(
            egui::Frame::none()
                .fill(theme::SURFACE)
                .inner_margin(egui::Margin::symmetric(4.0, 4.0)),
        )
        .show(ctx, |ui| {
            let rect = ui.available_rect_before_wrap();
            theme::vline(
                ui.painter(),
                rect.right() - 0.5,
                rect.top(),
                rect.bottom(),
                theme::BORDER,
            );

            let well_h = 30.0;
            let scroll_h = (rect.height() - well_h - 4.0).max(60.0);

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .max_height(scroll_h)
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(1.0, 1.0);
                    rail_tool(ui, app, Tool::Select);
                    rail_tool(ui, app, Tool::Hand);
                    rail_tool(ui, app, Tool::Move);
                    rail_rule(ui);
                    rail_tool(ui, app, Tool::Pen);
                    rail_tool(ui, app, Tool::Eraser);
                    rail_tool(ui, app, Tool::Line);
                    rail_tool(ui, app, Tool::Rect);
                    rail_tool(ui, app, Tool::Ellipse);
                    rail_tool(ui, app, Tool::Bezier);
                    rail_rule(ui);
                    rail_tool(ui, app, Tool::Text);
                    rail_tool(ui, app, Tool::Bubble);
                    rail_tool(ui, app, Tool::PanelCutter);
                    rail_tool(ui, app, Tool::Perspective);
                    rail_tool(ui, app, Tool::Screentone);
                    rail_tool(ui, app, Tool::EffectLines);
                    rail_tool(ui, app, Tool::Eyebrow);
                    rail_tool(ui, app, Tool::Mask);
                });

            // Colour well pinned to the bottom of the rail.
            if rect.height() > well_h + 20.0 {
                let well = Rect::from_min_size(
                    egui::pos2(rect.left() + 4.0, rect.bottom() - well_h + 2.0),
                    egui::vec2(rect.width() - 8.0, well_h - 4.0),
                );
                ui.painter().rect_filled(well, Rounding::ZERO, theme::SURFACE_RAISED);
                ui.painter()
                    .rect_stroke(well, Rounding::ZERO, Stroke::new(1.0_f32, theme::BORDER_STRONG));
                let chip = Rect::from_min_size(well.min + egui::vec2(3.0, 2.0), egui::vec2(22.0, well.height() - 4.0));
                ui.painter().rect_filled(chip, Rounding::ZERO, app.color);
                ui.painter()
                    .rect_stroke(chip, Rounding::ZERO, Stroke::new(1.0_f32, theme::INK));
                ui.painter().text(
                    egui::pos2(chip.right() + 4.0, well.center().y),
                    egui::Align2::LEFT_CENTER,
                    format!("{:02X}{:02X}{:02X}", app.color.r(), app.color.g(), app.color.b()),
                    egui::FontId::new(6.5, egui::FontFamily::Monospace),
                    theme::MUTED,
                );
                let resp = ui.interact(well, egui::Id::new("colour_well"), egui::Sense::click());
                if resp.clicked() {
                    app.show_inspector = true;
                    app.right_tab = RightTab::Layers;
                }
            }
        });
}

fn rail_tool(ui: &mut egui::Ui, app: &mut SolemnApp, t: Tool) {
    let active = app.tool == t;
    let resp = icon_button(
        ui,
        t.icon(),
        theme::RAIL_WIDTH - 22.0,
        active,
        &format!("{}   {}", t.label(), t.key()),
    );
    if resp.clicked() {
        app.tool = t;
        app.selection = Selection::None;
        app.status = format!("TOOL // {}", t.label().to_uppercase());
    }
}

fn rail_rule(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 7.0), egui::Sense::hover());
    ui.painter().line_segment(
        [egui::pos2(rect.left() + 8.0, rect.center().y), egui::pos2(rect.right() - 8.0, rect.center().y)],
        Stroke::new(1.0_f32, theme::HAIR),
    );
}

// ── Right inspector ─────────────────────────────────────────────────────

pub fn right_panel(app: &mut SolemnApp, ctx: &egui::Context) {
    if !app.show_inspector {
        return;
    }
    let terminal = app.right_tab == RightTab::Terminal;
    // Separate persisted width for the terminal: the narrow inspector width
    // would make an 80-column TUI unusable.
    let panel_id = if terminal { "inspector_terminal" } else { "inspector" };
    let mut panel = egui::SidePanel::right(panel_id);
    panel = if terminal {
        panel
            .resizable(true)
            .default_width(500.0)
            .min_width(360.0)
            .max_width((ctx.screen_rect().width() * 0.68).max(360.0))
    } else {
        panel
            .exact_width(theme::INSPECTOR_WIDTH)
            .resizable(false)
    };
    panel
        .frame(
            egui::Frame::none()
                .fill(theme::SURFACE)
                .inner_margin(egui::Margin {
                    left: 8.0,
                    right: 14.0,
                    top: 4.0,
                    bottom: 4.0,
                }),
        )
        .show(ctx, |ui| {
            let rect = ui.available_rect_before_wrap();
            theme::vline(
                ui.painter(),
                rect.left() + 0.5,
                rect.top(),
                rect.bottom(),
                theme::BORDER,
            );

            // Tab strip: icon + micro label, active gets a red datum bar.
            let tabs = [
                (RightTab::Layers, Icon::Layers, "LAYERS", "Layers"),
                (RightTab::Panels, Icon::Panel, "PANELS", "Panel layout"),
                (RightTab::Bubbles, Icon::Bubble, "BALLOON", "Speech balloons"),
                (RightTab::Sfx, Icon::Burst, "SFX", "Sound effects"),
                (RightTab::Text, Icon::Text, "TYPE", "Lettering"),
                (RightTab::Ai, Icon::Spark, "AGENT", "AI / MCP"),
                (RightTab::Terminal, Icon::Terminal, "TERM", "Terminal / agent CLI"),
                (RightTab::Form, Icon::Nodes, "FORM", "Form derivation"),
            ];
            let tab_w = (rect.width() - 4.0) / tabs.len() as f32;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                for (tab, icon, label, tip) in tabs {
                    let active = app.right_tab == tab;
                    let w = tab_w;
                    let (r, resp) = ui.allocate_exact_size(egui::vec2(w, 34.0), egui::Sense::click());
                    let hot = resp.hovered();
                    if active {
                        ui.painter().rect_filled(
                            Rect::from_min_size(
                                egui::pos2(r.left(), r.bottom() - 2.0),
                                egui::vec2(r.width(), 2.0),
                            ),
                            Rounding::ZERO,
                            theme::PRIMARY_RED,
                        );
                    }
                    let ink = if active {
                        theme::INK
                    } else if hot {
                        theme::PRIMARY_RED_DARK
                    } else {
                        theme::MUTED
                    };
                    icons::draw(
                        ui.painter(),
                        Rect::from_center_size(
                            egui::pos2(r.center().x, r.top() + 12.0),
                            egui::vec2(13.0, 13.0),
                        ),
                        icon,
                        ink,
                        1.15,
                    );
                    ui.painter().text(
                        egui::pos2(r.center().x, r.bottom() - 8.0),
                        egui::Align2::CENTER_CENTER,
                        label,
                        egui::FontId::new(7.0, egui::FontFamily::Monospace),
                        if active { theme::PRIMARY_RED } else { theme::FAINT },
                    );
                    if resp.on_hover_text(tip).clicked() {
                        app.right_tab = tab;
                    }
                }
            });
            theme::hline(ui.painter(), ui.available_rect_before_wrap(), ui.cursor().top(), theme::HAIR);
            ui.add_space(4.0);

            if terminal {
                app.terminal_panel(ui);
            } else {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| match app.right_tab {
                        RightTab::Layers => app.layer_inspector(ui),
                        RightTab::Panels => app.panel_inspector(ui),
                        RightTab::Bubbles => app.bubble_inspector(ui),
                        RightTab::Sfx => app.sfx_inspector(ui),
                        RightTab::Text => app.text_inspector(ui),
                        RightTab::Ai => app.ai_inspector(ui),
                        RightTab::Terminal => {}
                        RightTab::Form => app.form_inspector(ui),
                    });
            }
        });
}
