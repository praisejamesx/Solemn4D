//! The drawing surface: render, draw, select, move and resize.

use super::*;

use eframe::egui::{
    Align2, Color32, CursorIcon, FontFamily, FontId, Pos2, Rect, Rounding, Sense, Stroke, Vec2,
};
use image::RgbaImage;
use solemn_engine::comic::{BubbleShape, EffectLines, PAPER, ShapeKind, Screentone, PerspectiveRuler};
use solemn_engine::construct::{Mark, Path, Role, Segment, V2};
use solemn_engine::stroke::{Point, Stroke as InkStroke};
use crate::app::form_derivation::{path_info, build_path, FormDrag};
use crate::ui;

/// Pen pressure for a live hand stroke, 0.2..1.0. egui 0.27's PointerState
/// does not expose stylus pressure, so this falls back to speed (slower =
/// heavier) until raw pen pressure is wired through the window layer.
fn stylus_pressure(ui: &egui::Ui) -> f32 {
    let v = ui.input(|i| i.pointer.velocity().length());
    (1.0 - (v / 700.0)).clamp(0.2, 1.0)
}

impl SolemnApp {
    pub fn canvas(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(theme::CANVAS_BG))
            .show(ctx, |ui| {
                let available = ui.available_size();
                let (response, painter) =
                    ui.allocate_painter(available, egui::Sense::click_and_drag());
                let rect = response.rect;
                let old_canvas_size = self.canvas_rect.size();
                self.canvas_rect = rect;

                if !self.centered {
                    self.fit_page();
                } else if old_canvas_size != rect.size() {
                    // If the user has not manually zoomed, keep the whole page
                    // fitted as the inspector/terminal/window changes size.
                    // Otherwise just re-anchor the existing zoom in the middle.
                    if (self.zoom - self.fit_zoom).abs() < 0.001 {
                        self.fit_page();
                    } else {
                        self.pan += (rect.size() - old_canvas_size) * 0.5;
                    }
                }

                // Wheel zooms around the pointer; Shift+wheel pans horizontally.
                // In FORM mode the wheel drives the plate viewport instead.
                if response.hovered() {
                    let (scroll, shift) =
                        ui.input(|i| (i.raw_scroll_delta.y, i.modifiers.shift));
                    let form_view = self.form_view_active();
                    if shift && scroll.abs() > 0.01 {
                        if form_view {
                            self.form.view_pan.x += scroll;
                        } else {
                            self.pan.x += scroll;
                        }
                    } else if scroll.abs() > 0.01 {
                        if let Some(pointer) = response.hover_pos() {
                            if form_view {
                                let factor = (1.0 + scroll * 0.0018).clamp(0.5, 2.0);
                                self.form.zoom_at(factor, pointer, rect);
                            } else {
                                let old = self.zoom;
                                let new = (old * (1.0 + scroll * 0.0018)).clamp(0.05, 8.0);
                                let page = self.screen_to_page(pointer);
                                self.zoom = new;
                                self.pan = egui::vec2(
                                    pointer.x - rect.min.x - page.x * new,
                                    pointer.y - rect.min.y - page.y * new,
                                );
                                self.centered = true;
                            }
                        }
                    }
                }

                // Middle-mouse pan works regardless of the active tool.
                let middle = ui.input(|i| i.pointer.middle_down());
                if middle && response.hovered() {
                    let d = ui.input(|i| i.pointer.delta());
                    if self.form_view_active() {
                        self.form.view_pan += d;
                    } else {
                        self.pan += d;
                    }
                }
                if response.hovered() {
                    if let Some(p) = response.hover_pos() {
                        self.cursor_page = self.screen_to_page(p);
                    }
                }

                self.draw_surface(&painter, rect);
                self.interact(ui, &response);

                let origin = self.page_origin();
                let zoom = self.zoom;

                // Demo page content is hidden while a redraw owns the canvas.
                if !self.redraw_focus {
                // Panels are backgrounds, so they go down first.
                for panel in &self.doc.page.panels {
                    if panel.visible {
                        render_panel(&painter, panel, origin, zoom);
                    }
                }

                // Placed image instances (imported or AI-generated plate art).
                let instances: Vec<(String, f32, f32, f32, f32, String)> =
                    self.doc.page.image_instances.iter()
                        .filter(|i| i.visible)
                        .filter_map(|i| {
                            let path = self.library.images.iter().find_map(|a| {
                                if a.id == i.asset_id {
                                    a.data.get("path").and_then(|v| v.as_str()).map(|s| s.to_string())
                                } else { None }
                            })?;
                            Some((i.asset_id.clone(), i.x, i.y, i.width, i.height, path))
                        })
                        .collect();

                for (asset_id, x, y, w, h, path) in instances {
                    let Some(handle) = self.load_image_texture(ctx, &asset_id, &path) else {
                        continue;
                    };
                    let min = to_screen(origin, zoom, x, y);
                    let max = to_screen(origin, zoom, x + w, y + h);
                    let screen_rect = Rect::from_min_max(min, max);
                    let uv = egui::Rect::from_x_y_ranges(0.0..=1.0, 0.0..=1.0);
                    painter.image(handle.id(), screen_rect, uv, Color32::WHITE);
                }

                // Raster paint layers (full-page backing bitmaps), bottom to top.
                // Drawn after panels so raster art sits on top of panel fills,
                // but before vector strokes/shapes/text of the same layer.
                let rasters: Vec<(String, u32, u32, Vec<u8>, u64)> =
                    self.doc.page.layers.iter()
                        .filter(|l| l.visible)
                        .filter_map(|l| {
                            let raster = l.raster.as_ref()?;
                            Some((
                                l.id.clone(),
                                raster.width,
                                raster.height,
                                raster.pixels.clone(),
                                l.raster_version,
                            ))
                        })
                        .collect();
                for (layer_id, w, h, pixels, version) in rasters {
                    let Some(handle) = self.load_raster_texture(
                        ctx,
                        &layer_id,
                        w,
                        h,
                        &pixels,
                        version,
                    ) else { continue; };
                    let origin = self.page_origin();
                    let min = to_screen(origin, zoom, 0.0, 0.0);
                    let max = to_screen(origin, zoom, self.doc.page.width, self.doc.page.height);
                    let screen_rect = Rect::from_min_max(min, max);
                    let uv = egui::Rect::from_x_y_ranges(0.0..=1.0, 0.0..=1.0);
                    painter.image(handle.id(), screen_rect, uv, Color32::WHITE);
                }
                }

                // Guides.
                let page_rect = self.page_rect();
                if !self.redraw_focus && self.show_grid {
                    ui::draw_grid(&painter, page_rect, 32.0 * zoom, theme::grid());
                }

                // Drawn layers, bottom to top. During a replay the committed
                // strokes are hidden; the live replay strokes below draw them in.
                let replaying = self.doc.agent_session.as_deref() == Some("replay");
                if self.doc.agent_session != self.agent_session {
                    self.agent_session = self.doc.agent_session.clone();
                    self.agent_phase = 0.0;
                }
                if !self.redraw_focus {
                    for layer in &self.doc.page.layers {
                        if !layer.visible {
                            continue;
                        }
                        let opacity = layer.opacity.clamp(0.0, 1.0);
                        if !replaying {
                            for stroke in &layer.strokes {
                                render_stroke(&painter, stroke, origin, zoom, opacity);
                            }
                            for shape in &layer.shapes {
                                if shape.visible {
                                    render_shape(&painter, shape, origin, zoom, opacity);
                                }
                            }
                        }
                        for text in &layer.texts {
                            if text.visible {
                                render_text_item(&painter, text, origin, zoom, opacity);
                            }
                        }
                    }
                }

                // Render Bezier control handles for the selected shape.
                if !self.redraw_focus && matches!(self.selection, Selection::Bezier(_, _)) {
                    if let Selection::Bezier(si, is_p1) = self.selection {
                        if let Some(layer) = self.doc.page.layers.iter().find(|l| l.visible) {
                            if let Some(shape) = layer.shapes.get(si) {
                                if let ShapeKind::Bezier = shape.kind {
                                    let p0 = to_screen(origin, zoom, shape.x1, shape.y1);
                                    let p3 = to_screen(origin, zoom, shape.x2, shape.y2);
                                    let h1 = to_screen(origin, zoom, shape.bezier_p1[0], shape.bezier_p1[1]);
                                    let h2 = to_screen(origin, zoom, shape.bezier_p2[0], shape.bezier_p2[1]);
                                    // Draw handles as small circles connected to endpoints.
                                    painter.circle_filled(h1, 5.0 * zoom, theme::PRIMARY_RED);
                                    painter.circle_stroke(h1, 6.0 * zoom, egui::Stroke::new(1.0, Color32::WHITE));
                                    painter.line_segment([h1, p0], egui::Stroke::new(1.0, theme::red_alpha(100)));
                                    painter.circle_filled(h2, 5.0 * zoom, theme::PRIMARY_RED);
                                    painter.circle_stroke(h2, 6.0 * zoom, egui::Stroke::new(1.0, Color32::WHITE));
                                    painter.line_segment([h2, p3], egui::Stroke::new(1.0, theme::red_alpha(100)));
                                }
                            }
                        }
                    }
                }

                // Replay assembles committed shapes in document order with a
                // short fade, so the page visibly constructs itself.
                if !self.redraw_focus && replaying && !self.replay_shapes.is_empty() {
                    let n = self.replay_shapes.len() as f32;
                    let shape_step = (6.0 / n).clamp(0.02, 0.14);
                    for (i, (shape, op)) in self.replay_shapes.iter().enumerate() {
                        let t = ((self.agent_phase - i as f32 * shape_step) / 0.20).clamp(0.0, 1.0);
                        if t <= 0.0 {
                            continue;
                        }
                        render_shape(&painter, shape, origin, zoom, *op * t);
                    }
                }

                if !self.redraw_focus {
                    // Screentones (halftone tones) — page-level, drawn above layers.
                    for tone in &self.doc.page.screentones {
                        if tone.visible {
                            render_screentone(&painter, tone, origin, zoom);
                        }
                    }

                    // Effect lines (speed lines, impact bursts) — page-level.
                    for effect in &self.doc.page.effect_lines {
                        if effect.visible {
                            render_effect_lines(&painter, effect, origin, zoom);
                        }
                    }

                    // Perspective rulers — page-level construction guides.
                    for ruler in &self.doc.page.perspective_rulers {
                        render_perspective_ruler(&painter, ruler, origin, zoom);
                    }

                    // Lettering and SFX sit above the art.
                    for bubble in &self.doc.page.bubbles {
                        if bubble.visible {
                            render_bubble(&painter, bubble, origin, zoom);
                        }
                    }
                    for sfx in &self.doc.page.sound_effects {
                        if sfx.visible {
                            render_sfx(&painter, sfx, origin, zoom);
                        }
                    }
                }

                // Live agent drawing strokes — revealed progressively along the
                // path with a hot red glow so you can watch the machine draw.
                self.agent_phase += ctx.input(|i| i.stable_dt).clamp(0.0, 0.1);
                let live_count = self.doc.agent_strokes.len();
                let step = if live_count > 0 {
                    (7.0 / live_count as f32).clamp(0.04, 0.22)
                } else {
                    0.18
                };
                let mut last_tip: Option<Pos2> = None;
                for (si, stroke) in self.doc.agent_strokes.iter().enumerate() {
                    if self.redraw_focus {
                        continue;
                    }
                    let n = stroke.points.len();
                    if n < 2 {
                        continue;
                    }
                    let delay = si as f32 * step;
                    let duration = (0.35 + n as f32 * 0.0035).clamp(0.35, 1.6);
                    let phase = ((self.agent_phase - delay) / duration).clamp(0.0, 1.0);
                    if phase <= 0.0 {
                        continue;
                    }
                    let reveal = ((n as f32 * phase).ceil() as usize).clamp(2, n);
                    let base = (stroke.width * zoom).max(1.4);
                    let color = scaled_color(stroke.color, 1.0);

                    let mut draw: Vec<(Pos2, f32)> = Vec::with_capacity(reveal);
                    for (i, p) in stroke.points.iter().take(reveal).enumerate() {
                        let t = i as f32 / (n - 1) as f32;
                        let edge = (t * 7.0).clamp(0.0, 1.0).min(((1.0 - t) * 7.0).clamp(0.0, 1.0));
                        let taper = 0.55 + 0.45 * edge;
                        let pressure = 0.55 + 0.75 * p.pressure.clamp(0.05, 1.4);
                        let w = (base * pressure * taper).max(1.0);
                        draw.push((to_screen(origin, zoom, p.x, p.y), w));
                    }

                    // Live sessions get the hot pen bloom; a page replay shows
                    // the real ink/color so the drawing reads as it lands.
                    if !replaying {
                        let bloom: Vec<(Pos2, f32)> = draw.iter().map(|(p, w)| (*p, w * 3.4)).collect();
                        render_tapered_polyline(&painter, &bloom, origin, zoom, theme::red_alpha(48));
                        let inner: Vec<(Pos2, f32)> = draw.iter().map(|(p, w)| (*p, w * 1.8)).collect();
                        render_tapered_polyline(&painter, &inner, origin, zoom, theme::red_alpha(74));
                    }
                    render_tapered_polyline(&painter, &draw, origin, zoom, color);

                    if phase < 1.0 {
                        if let Some((tip, _)) = draw.last() {
                            last_tip = Some(*tip);
                        }
                    }
                }

                // One drawing cursor on whichever stroke is currently moving.
                if let Some(tip) = last_tip {
                    let pulse = (self.agent_phase * 6.0).sin() * 1.5 + 6.5;
                    painter.circle_filled(tip, pulse, theme::PRIMARY_RED);
                    painter.circle_stroke(
                        tip,
                        pulse + 2.0,
                        egui::Stroke::new(1.2, Color32::WHITE),
                    );
                    painter.circle_stroke(
                        tip,
                        pulse + 6.0,
                        egui::Stroke::new(1.0, theme::red_alpha(110)),
                    );
                }

                let shape_total = if self.replay_shapes.is_empty() {
                    0.0
                } else {
                    let n = self.replay_shapes.len() as f32;
                    (n - 1.0) * (6.0 / n).clamp(0.02, 0.14) + 0.20
                };
                if replaying && (live_count > 0 || shape_total > 0.0) {
                    let last_n = self
                        .doc
                        .agent_strokes
                        .last()
                        .map(|s| s.points.len())
                        .unwrap_or(2) as f32;
                    let last_dur = (0.35 + last_n * 0.0035).clamp(0.35, 1.6);
                    let stroke_total = if live_count > 0 {
                        (live_count as f32 - 1.0) * step + last_dur
                    } else {
                        0.0
                    };
                    if self.agent_phase > stroke_total.max(shape_total) + 0.5 {
                        self.doc.agent_session = None;
                        self.doc.agent_strokes.clear();
                        self.replay_shapes.clear();
                        self.agent_phase = 0.0;
                        self.status = "REPLAY // COMPLETE".to_string();
                    }
                }

                // In-progress stroke / shape previews.
                if let Some(stroke) = &self.current_stroke {
                    render_stroke(&painter, stroke, origin, zoom, 1.0);
                }
                if let Some(start) = self.shape_start {
                    let kind = match self.tool {
                        Tool::Line => ShapeKind::Line,
                        Tool::Rect => ShapeKind::Rect,
                        Tool::Ellipse => ShapeKind::Ellipse,
                        Tool::Bezier => ShapeKind::Bezier,
                        _ => ShapeKind::Line,
                    };
                    let mut preview = ShapeItem::new(
                        "preview",
                        kind,
                        start.x,
                        start.y,
                        self.shape_end.x,
                        self.shape_end.y,
                        color_to_array(self.color),
                        self.brush_preset.base_width,
                    );
                    if matches!(kind, ShapeKind::Bezier) {
                        preview.bezier_p1 = [self.bezier_p1.x, self.bezier_p1.y];
                        preview.bezier_p2 = [self.bezier_p2.x, self.bezier_p2.y];
                    }
                    preview.color[3] = self.opacity;
                    render_shape(&painter, &preview, origin, zoom, 1.0);
                }

                // ── Kernel drawing language ──────────────────────────────
                // Each mark is an `Op`; resolve it through the real kernel
                // compiler so taper, hatching, figures and brushes all match
                // the exported art rather than a simplified re-draw.
                // ── Color wash (underpainting) ───────────────────────────
                // Sweeps in top-to-bottom during the first part of a redraw,
                // then remains as a soft colour base beneath the ink.
                if let Some(wash) = &self.kernel_wash {
                    if self.redraw_focus {
                        let wash_progress = if let Some(anim) = &self.kernel_anim {
                            (anim.elapsed / 0.85).clamp(0.0, 1.0)
                        } else {
                            1.0
                        };
                        // One vertex-coloured mesh with *shared* vertices: the
                        // colour interpolates across cells, so there are no
                        // translucent-rect seams or blocks.
                        let cols = wash.cols.max(1);
                        let rows = wash.rows.max(1);
                        let vw = cols + 1;
                        let vh = rows + 1;
                        let dx = wash.w / cols as f32;
                        let dy = wash.h / rows as f32;
                        let mut mesh = egui::Mesh::default();
                        mesh.vertices.reserve((vw * vh) as usize);
                        for vy in 0..vh {
                            for vx in 0..vw {
                                let px = wash.x + vx as f32 * dx;
                                let py = wash.y + vy as f32 * dy;
                                // Vertex colour = average of up to four adjacent cells.
                                let mut acc = [0.0f32; 4];
                                let mut n = 0.0f32;
                                for cy in [vy as i32 - 1, vy as i32] {
                                    for cx in [vx as i32 - 1, vx as i32] {
                                        if cx >= 0 && cy >= 0 && (cx as u32) < cols && (cy as u32) < rows {
                                            let c = wash.color_at(cx as u32, cy as u32);
                                            for k in 0..4 {
                                                acc[k] += c[k];
                                            }
                                            n += 1.0;
                                        }
                                    }
                                }
                                let color = if n > 0.0 {
                                    scaled_color(
                                        [acc[0] / n, acc[1] / n, acc[2] / n, acc[3] / n],
                                        1.0,
                                    )
                                } else {
                                    egui::Color32::TRANSPARENT
                                };
                                mesh.vertices.push(egui::epaint::Vertex {
                                    pos: to_screen(origin, zoom, px, py),
                                    uv: egui::Pos2::ZERO,
                                    color,
                                });
                            }
                        }
                        for cy in 0..rows {
                            for cx in 0..cols {
                                let i = (cy * vw + cx) as u32;
                                let b = i + 1;
                                let c = i + vw as u32;
                                let d = c + 1;
                                mesh.indices.extend_from_slice(&[i, b, d, i, d, c]);
                            }
                        }
                        // Reveal top-to-bottom with a growing clip rect.
                        let clip = Rect::from_min_max(
                            page_rect.min,
                            egui::pos2(
                                page_rect.right(),
                                page_rect.top() + page_rect.height() * wash_progress,
                            ),
                        );
                        painter.with_clip_rect(clip).add(egui::Shape::mesh(mesh));
                        if wash_progress < 1.0 {
                            let y = page_rect.top() + page_rect.height() * wash_progress;
                            painter.line_segment(
                                [
                                    egui::pos2(page_rect.left(), y),
                                    egui::pos2(page_rect.right(), y),
                                ],
                                egui::Stroke::new(1.0_f32, theme::red_alpha(110)),
                            );
                        }
                    }
                }

                let mut anim_finished = false;
                if let Some(anim) = &mut self.kernel_anim {
                    anim.elapsed += ctx.input(|i| i.stable_dt).clamp(0.0, 0.08);
                    let t_now = anim.elapsed;
                    let mut tips: Vec<Option<Pos2>> = vec![None; anim.buckets];
                    for s in &anim.strokes {
                        let t = ((t_now - s.start) / s.duration.max(0.001)).clamp(0.0, 1.0);
                        if t <= 0.0 {
                            continue;
                        }
                        let n = s.points.len();
                        let reveal = ((n as f32 * t).ceil() as usize).clamp(2, n);
                        let mut draw: Vec<(Pos2, f32)> = Vec::with_capacity(reveal);
                        for i in 0..reveal {
                            let p = s.points[i];
                            let tt = i as f32 / (n - 1).max(1) as f32;
                            let edge = (tt * 6.0)
                                .clamp(0.0, 1.0)
                                .min(((1.0 - tt) * 6.0).clamp(0.0, 1.0));
                            let pressure = 0.55 + 0.6 * p[2].clamp(0.05, 1.4);
                            let w = (s.width * zoom * pressure * (0.6 + 0.4 * edge)).max(1.0);
                            draw.push((to_screen(origin, zoom, p[0], p[1]), w));
                        }
                        render_tapered_polyline(
                            &painter,
                            &draw,
                            origin,
                            zoom,
                            scaled_color(s.color, 1.0),
                        );
                        if t < 1.0 {
                            if let Some((tip, _)) = draw.last() {
                                if s.bucket < tips.len() {
                                    tips[s.bucket] = Some(*tip);
                                }
                            }
                        }
                    }
                    for tip in tips.iter().flatten() {
                        // A small, steady pen nib: no pulsing halo, no bloom.
                        painter.circle_filled(*tip, 2.4, theme::PRIMARY_RED);
                        painter.circle_stroke(
                            *tip,
                            3.8,
                            egui::Stroke::new(1.0_f32, Color32::WHITE),
                        );
                    }
                    if t_now > anim.total + 0.25 {
                        anim_finished = true;
                    }
                    ctx.request_repaint();
                } else {
                    for sm in self.kernel_doc.ordered_marks() {
                        let strokes =
                            solemn_engine::kernel::compile_ops(std::slice::from_ref(&sm.op));
                        for stroke in &strokes {
                            render_stroke(&painter, stroke, origin, zoom, sm.style.opacity);
                        }
                    }
                }
                if anim_finished {
                    let n = self.kernel_anim.as_ref().map(|a| a.strokes.len()).unwrap_or(0);
                    self.kernel_anim = None;
                    self.status = format!("REDRAW // COMPLETE · {n} STROKES");
                    ctx.request_repaint();
                }
                if self.kernel_job_pending || self.kernel_anim.is_some() {
                    let msg = if self.kernel_job_pending {
                        "VECTORIZING…".to_string()
                    } else if let Some(a) = &self.kernel_anim {
                        format!(
                            "SWARM ×{} · {:.0}%",
                            a.buckets,
                            (a.elapsed / a.total.max(0.01) * 100.0).clamp(0.0, 100.0)
                        )
                    } else {
                        String::new()
                    };
                    if !msg.is_empty() {
                        let pos = egui::pos2(rect.center().x, rect.top() + 16.0);
                        painter.text(
                            pos,
                            Align2::CENTER_CENTER,
                            msg,
                            FontId::new(11.0, FontFamily::Monospace),
                            theme::PRIMARY_RED,
                        );
                    }
                }

                // Page frame and selection handles.
                painter.rect_stroke(
                    page_rect,
                    Rounding::ZERO,
                    Stroke::new(1.0_f32, theme::BORDER_STRONG),
                );
                theme::corner_marks(&painter, page_rect.expand(6.0), 16.0, theme::red_alpha(150));

                if let Some(selected) = self.selection_rect() {
                    let min = self.page_to_screen(selected.min);
                    let max = self.page_to_screen(selected.max);
                    let screen_rect = Rect::from_min_max(min, max);
                    painter.rect_stroke(
                        screen_rect.expand(1.0),
                        Rounding::same(2.0),
                        Stroke::new(1.5_f32, theme::PRIMARY_RED),
                    );
                    if matches!(
                        self.selection,
                        Selection::Panel(_) | Selection::Bubble(_)
                    ) {
                        for corner in [
                            screen_rect.left_top(),
                            screen_rect.right_top(),
                            screen_rect.right_bottom(),
                            screen_rect.left_bottom(),
                        ] {
                            let handle = Rect::from_center_size(corner, egui::vec2(9.0, 9.0));
                            painter.rect_filled(handle, Rounding::same(2.0), theme::PRIMARY_RED);
                            painter.rect_stroke(
                                handle,
                                Rounding::same(2.0),
                                Stroke::new(1.0_f32, Color32::WHITE),
                            );
                        }
                        painter.text(
                            screen_rect.left_top() + egui::vec2(0.0, -5.0),
                            Align2::LEFT_BOTTOM,
                            "SELECTED",
                            FontId::new(9.0, FontFamily::Monospace),
                            theme::PRIMARY_RED,
                        );
                    }
                }

                // ── Floating viewport HUD ─────────────────────────────
                {
                    // Tool plate (top-left).
                    let plate = Rect::from_min_size(
                        rect.left_top() + egui::vec2(10.0, 10.0),
                        egui::vec2(150.0, 26.0),
                    );
                    painter.rect_filled(
                        plate,
                        Rounding::ZERO,
                        Color32::from_rgba_unmultiplied(255, 255, 255, 226),
                    );
                    painter.rect_stroke(
                        plate,
                        Rounding::ZERO,
                        Stroke::new(1.0_f32, theme::BORDER_STRONG),
                    );
                    theme::corner_marks(&painter, plate, 5.0, theme::PRIMARY_RED);
                    icons::draw(
                        &painter,
                        Rect::from_center_size(
                            egui::pos2(plate.left() + 14.0, plate.center().y),
                            egui::vec2(13.0, 13.0),
                        ),
                        self.tool.icon(),
                        theme::PRIMARY_RED,
                        1.2,
                    );
                    painter.text(
                        egui::pos2(plate.left() + 24.0, plate.center().y),
                        Align2::LEFT_CENTER,
                        self.tool.label().to_uppercase(),
                        FontId::new(9.0, FontFamily::Monospace),
                        theme::INK,
                    );
                    painter.text(
                        egui::pos2(plate.right() - 8.0, plate.center().y),
                        Align2::RIGHT_CENTER,
                        self.tool.key(),
                        FontId::new(8.0, FontFamily::Monospace),
                        theme::FAINT,
                    );

                    // Grid + fit toggles beside the plate.
                    let grid_r = Rect::from_min_size(
                        egui::pos2(plate.right() + 6.0, plate.top()),
                        egui::vec2(26.0, 26.0),
                    );
                    let fit_r = grid_r.translate(egui::vec2(30.0, 0.0));
                    for (r, icon, on, id, tip) in [
                        (grid_r, icons::Icon::Grid, self.show_grid, "grid", "Toggle grid"),
                        (fit_r, icons::Icon::Fit, false, "fit", "Fit page"),
                    ] {
                        painter.rect_filled(
                            r,
                            Rounding::ZERO,
                            if on {
                                theme::PRIMARY_RED_SOFT
                            } else {
                                Color32::from_rgba_unmultiplied(255, 255, 255, 210)
                            },
                        );
                        painter.rect_stroke(
                            r,
                            Rounding::ZERO,
                            Stroke::new(1.0_f32, if on { theme::PRIMARY_RED } else { theme::HAIR }),
                        );
                        icons::draw(
                            &painter,
                            r.shrink(7.0),
                            icon,
                            if on { theme::PRIMARY_RED } else { theme::INK_SOFT },
                            1.1,
                        );
                        let resp = ui.interact(
                            r,
                            egui::Id::new(("canvas_hud", id)),
                            egui::Sense::click(),
                        );
                        if resp.on_hover_text(tip).clicked() {
                            if id == "grid" {
                                self.show_grid = !self.show_grid;
                            } else {
                                self.centered = false;
                                self.fit_page();
                            }
                        }
                    }

                    // Zoom cluster (bottom-right).
                    let cluster = Rect::from_min_size(
                        egui::pos2(rect.right() - 156.0, rect.bottom() - 34.0),
                        egui::vec2(146.0, 24.0),
                    );
                    painter.rect_filled(
                        cluster,
                        Rounding::ZERO,
                        Color32::from_rgba_unmultiplied(17, 24, 39, 232),
                    );
                    painter.rect_stroke(
                        cluster,
                        Rounding::ZERO,
                        Stroke::new(1.0_f32, theme::PRIMARY_RED),
                    );
                    painter.text(
                        egui::pos2(cluster.left() + 8.0, cluster.center().y),
                        Align2::LEFT_CENTER,
                        format!("{:.0}%", self.zoom * 100.0),
                        FontId::new(8.5, FontFamily::Monospace),
                        Color32::WHITE,
                    );
                    let mut zoom_action: Option<f32> = None;
                    let mut fit_clicked = false;
                    for (i, icon) in [
                        icons::Icon::ZoomOut,
                        icons::Icon::ZoomIn,
                        icons::Icon::Target,
                    ]
                    .iter()
                    .enumerate()
                    {
                        let r = Rect::from_min_size(
                            egui::pos2(cluster.right() - 72.0 + i as f32 * 24.0, cluster.top()),
                            egui::vec2(24.0, 24.0),
                        );
                        icons::draw(
                            &painter,
                            r.shrink(7.0),
                            *icon,
                            Color32::from_rgb(226, 230, 238),
                            1.1,
                        );
                        if ui
                            .interact(r, egui::Id::new(("zoom_btn", i)), egui::Sense::click())
                            .clicked()
                        {
                            match i {
                                0 => zoom_action = Some(0.8),
                                1 => zoom_action = Some(1.25),
                                _ => fit_clicked = true,
                            }
                        }
                    }
                    if let Some(factor) = zoom_action {
                        let pointer = rect.center();
                        let page = self.screen_to_page(pointer);
                        self.zoom = (self.zoom * factor).clamp(0.05, 8.0);
                        self.pan = egui::vec2(
                            pointer.x - rect.min.x - page.x * self.zoom,
                            pointer.y - rect.min.y - page.y * self.zoom,
                        );
                        self.centered = true;
                    }
                    if fit_clicked {
                        self.centered = false;
                        self.fit_page();
                    }
                }

                // Cursor affordance.
                if response.hovered() {
                    let icon = match self.tool {
                        Tool::Hand => CursorIcon::Grab,
                        Tool::Select => CursorIcon::Default,
                        Tool::Move => CursorIcon::Move,
                        Tool::Text => CursorIcon::Text,
                        _ => CursorIcon::Crosshair,
                    };
                    ui.ctx().output_mut(|o| o.cursor_icon = icon);
                }
                if matches!(self.drag, DragState::Pan) {
                    ui.ctx().output_mut(|o| o.cursor_icon = CursorIcon::Grabbing);
                }

                // FORM plate owns the canvas in live drawing mode: cover the
                // legacy comic page and draw the derived plate centered on the
                // workspace, even with zero marks (CLEAR leaves clean paper).
                if !self.form.marks.is_empty() || self.tool == Tool::FormEdit {
                    self.draw_form(&painter, rect, ctx);
                    self.form_toolbar(ctx, rect.left_bottom() + egui::vec2(12.0, -38.0));
                }
            });
    }

    fn draw_surface(&self, painter: &egui::Painter, rect: Rect) {
        painter.rect_filled(rect, Rounding::ZERO, theme::CANVAS_BG);

        // A very quiet dot grid keeps the workspace from feeling empty.
        let dot = theme::ink_alpha(12);
        let step = 26.0;
        let mut y = rect.top() - rect.top() % step;
        while y < rect.bottom() {
            let mut x = rect.left() - rect.left() % step;
            while x < rect.right() {
                painter.circle_filled(egui::pos2(x, y), 1.0, dot);
                x += step;
            }
            y += step;
        }

        let page = self.page_rect();
        painter.rect_filled(
            page.translate(egui::vec2(0.0, 10.0)).expand(3.0),
            Rounding::same(3.0),
            Color32::from_rgba_unmultiplied(15, 23, 42, 18),
        );
        painter.rect_filled(
            page.translate(egui::vec2(0.0, 4.0)),
            Rounding::same(2.0),
            Color32::from_rgba_unmultiplied(15, 23, 42, 16),
        );
        painter.rect_filled(page, Rounding::same(2.0), theme::PAPER);

        // Safe-area guide (24 page px inset).
        let inset = 24.0 * self.zoom;
        if page.width() > inset * 2.0 + 20.0 && page.height() > inset * 2.0 + 20.0 {
            painter.rect_stroke(
                page.shrink(inset),
                Rounding::ZERO,
                Stroke::new(1.0_f32, theme::red_alpha(26)),
            );
        }
    }

    fn interact(&mut self, ui: &egui::Ui, response: &egui::Response) {
        let space = ui.input(|i| i.key_down(egui::Key::Space));
        let middle = ui.input(|i| i.pointer.middle_down());
        let pointer_screen = response.interact_pointer_pos();
        let pointer_page = pointer_screen.map(|p| self.screen_to_page(p));

        if response.drag_started() {
            let secondary = ui.input(|i| i.pointer.secondary_down());
            if middle || secondary || space || self.tool == Tool::Hand {
                if self.form_view_active() {
                    self.form.drag = FormDrag::Pan;
                } else {
                    self.drag = DragState::Pan;
                }
            } else if let Some(page) = pointer_page {
                match self.tool {
                    Tool::Pen | Tool::Eraser => {
                        self.doc.begin_undo();
                        let active_layer_id = self
                            .doc
                            .page
                            .active_layer
                            .clone()
                            .unwrap_or("layer-1".to_string());
                        self.doc.ensure_raster(&active_layer_id);
                        self.last_paint_pos = Some(page);
                        self.lazy_brush.reset();

                        let stroke_color = if self.tool == Tool::Eraser {
                            PAPER
                        } else {
                            let mut c = color_to_array(self.color);
                            c[3] *= self.opacity;
                            c
                        };

                        let mut stroke = InkStroke::new(
                            stroke_color,
                            self.brush_preset.base_width,
                            self.brush_preset.brush_type,
                        );
                        stroke.erase = self.tool == Tool::Eraser;

                        // Seed the lazy brush with the first point.
                        if let Some(emitted) = self.lazy_brush.feed(page.x, page.y, 1.0, None) {
                            stroke.points.push(Point::with_pressure(emitted.x, emitted.y, emitted.pressure));
                        }
                        self.current_stroke = Some(stroke);
                        self.drag = DragState::Stroke;
                    }
                    Tool::Line | Tool::Rect | Tool::Ellipse | Tool::Bezier => {
                        self.doc.begin_undo();
                        self.shape_start = Some(page);
                        self.shape_end = page;
                        self.bezier_p1 = page;
                        self.bezier_p2 = page;
                        self.drag = DragState::Shape;
                    }
                    Tool::FormEdit => {
                        if let Some(screen) = pointer_screen {
                            let form_page = self.screen_to_form_page(screen);
                            let tol = 8.0 / self.form.page_scale(self.canvas_rect).max(0.01);
                            if matches!(self.form.drag, FormDrag::Brush) {
                                // Hand → Ink: collect the stroke in form-page
                                // coordinates; it becomes a `(gesture …)` form
                                // on release.
                                let press = stylus_pressure(ui);
                                self.form.hand_stroke.clear();
                                self.form.hand_stroke.push((form_page, press));
                            } else if matches!(self.form.drag, FormDrag::Erase) {
                                if let Some(idx) = self.form.hit(form_page, tol) {
                                    self.form.push_undo();
                                    self.form.erase_index(idx);
                                    self.form.invalidate_all();
                                }
                            } else if ui.input(|i| i.pointer.primary_down()) {
                                self.form.push_undo();
                                if let Some((mark_idx, knot_idx)) = self.form.knot_near(form_page, tol) {
                                    self.form.drag = FormDrag::Knot { mark: mark_idx, knot: knot_idx };
                                } else if let Some(idx) = self.form.hit(form_page, tol) {
                                    if self.form.sel != Some(idx) {
                                        self.form.sel = Some(idx);
                                    } else {
                                        self.form.drag = FormDrag::Mark { mark: idx, start: form_page };
                                    }
                                } else {
                                    self.form.sel = None;
                                    self.form.drag = FormDrag::Pan;
                                }
                            }
                        }
                    }
                    Tool::Select | Tool::Move => {
                        if let Some(screen) = pointer_screen {
                            if let Some(corner) = self.handle_at(screen) {
                                if matches!(
                                    self.selection,
                                    Selection::Panel(_) | Selection::Bubble(_)
                                ) {
                                    self.doc.begin_undo();
                                    self.resize_orig = self.selection_rect();
                                    self.last_page = page;
                                    self.drag = DragState::Resize(corner);
                                }
                            } else {
                                let hit = self.hit_test(page);
                                self.selection = hit;
                                if !matches!(hit, Selection::None) {
                                    self.doc.begin_undo();
                                    self.last_page = page;
                                    match hit {
                                        Selection::Bezier(si, is_p1) => {
                                            self.drag =
                                                DragState::BezierHandle(si, is_p1);
                                            self.status = format!(
                                                "BEZIER HANDLE {}",
                                                if is_p1 { "P1" } else { "P2" }
                                            );
                                        }
                                        _ => {
                                            self.drag = DragState::Move;
                                            self.status = "MOVING".to_string();
                                        }
                                    }
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }

        if response.dragged() {
            if let Some(page) = pointer_page {
                match self.drag {
                    DragState::Stroke => {
                        if let Some(stroke) = &mut self.current_stroke {
                            let should_add = match stroke.points.last() {
                                Some(last) => {
                                    let dx = page.x - last.x;
                                    let dy = page.y - last.y;
                                    dx * dx + dy * dy > 2.0
                                }
                                None => true,
                            };
                            if should_add {
                                // Simulate pressure: faster = lighter touch (mouse has no real pressure).
                                let dt = 1.0 / 60.0;
                                let speed = ((page.x - stroke.points.last().unwrap().x).powi(2)
                                    + (page.y - stroke.points.last().unwrap().y).powi(2)).sqrt();
                                let pressure = (1.0 - (speed * 0.02).clamp(0.0, 1.0)).clamp(0.3, 1.0);

                                if let Some(emitted) = self.lazy_brush.feed(page.x, page.y, pressure, None) {
                                    stroke.points.push(Point::with_pressure(emitted.x, emitted.y, pressure));
                                }
                            }
                        }
                        // Paint into the active layer's raster bitmap (live paint).
                        if matches!(self.tool, Tool::Pen | Tool::Eraser) {
                            if let Some(last) = self.last_paint_pos.take() {
                                let active_layer_id = self
                                    .doc
                                    .page
                                    .active_layer
                                    .clone()
                                    .unwrap_or("layer-1".to_string());
                                let color = if self.tool == Tool::Eraser {
                                    [1.0, 1.0, 1.0, 1.0]
                                } else {
                                    let mut c = color_to_array(self.color);
                                    c[3] *= self.opacity;
                                    c
                                };
                                let ok = self.doc.paint_stroke(
                                    &active_layer_id,
                                    &[
                                        Point::new(last.x, last.y),
                                        Point::new(page.x, page.y),
                                    ],
                                    color,
                                    self.brush_preset.base_width,
                                );
                                self.last_paint_pos = if ok { Some(page) } else { None };
                            } else {
                                self.last_paint_pos = Some(page);
                            }
                        }
                    }
                    DragState::Shape => {
                        self.shape_end = page;
                        if let Some(start) = self.shape_start {
                            let d = page - start;
                            let len = d.length().max(1.0);
                            let dir = d / len;
                            let perp = egui::vec2(-dir.y, dir.x);
                            // Control points at 1/3 and 2/3 along the line,
                            // offset perpendicular to create a natural curve.
                            let offset = perp * (len * 0.3);
                            self.bezier_p1 = start + dir * (len * 0.33) + offset * 0.5;
                            self.bezier_p2 = page - dir * (len * 0.33) + offset * 0.5;
                        }
                    }
                    DragState::Move => {
                        let dx = page.x - self.last_page.x;
                        let dy = page.y - self.last_page.y;
                        self.move_selection(dx, dy);
                        self.last_page = page;
                    }
                    DragState::BezierHandle(si, is_p1) => {
                        if let Some(layer) = self.doc.page.layers.iter_mut().find(|l| l.visible) {
                            if let Some(shape) = layer.shapes.get_mut(si) {
                                if let ShapeKind::Bezier = shape.kind {
                                    if is_p1 {
                                        shape.bezier_p1 = [page.x, page.y];
                                    } else {
                                        shape.bezier_p2 = [page.x, page.y];
                                    }
                                }
                            }
                        }
                    }
                    DragState::Resize(corner) => {
                        if let Some(orig) = self.resize_orig {
                            let mut min = orig.min;
                            let mut max = orig.max;
                            match corner {
                                0 => min = page,
                                1 => {
                                    min.y = page.y;
                                    max.x = page.x;
                                }
                                2 => max = page,
                                3 => {
                                    min.x = page.x;
                                    max.y = page.y;
                                }
                                _ => {}
                            }
                            self.set_selection_rect(Rect::from_min_max(min, max));
                        }
                    }
                    DragState::Pan => {
                        self.pan += ui.input(|i| i.pointer.delta());
                    }
                    DragState::None => {}
                }

                // FormDrag handling (form-page coordinates)
                let form_pt = pointer_screen.map(|p| self.screen_to_form_page(p));
                let form_tol = 8.0 / self.form.page_scale(self.canvas_rect).max(0.01);
                match &mut self.form.drag {
                    FormDrag::Pan => {
                        self.form.view_pan += ui.input(|i| i.pointer.delta());
                    }
                    FormDrag::Mark { mark, start } => {
                        if let Some(page) = form_pt {
                            let d = V2::new(page.x - start.x, page.y - start.y);
                            if let Some(m) = self.form.marks.get_mut(*mark) {
                                let (kind, mut knots) = path_info(&m.path);
                                for kn in &mut knots {
                                    *kn = kn.add(d);
                                }
                                m.path = build_path(kind, &knots);
                            }
                            // Live raster feedback: the base excludes the
                            // selected mark, so only the moved mark redraws.
                            self.form.invalidate_img();
                        }
                    }
                    FormDrag::Knot { mark, knot } => {
                        if let Some(page) = form_pt {
                            if let Some(m) = self.form.marks.get_mut(*mark) {
                                let (kind, mut knots) = path_info(&m.path);
                                if *knot < knots.len() {
                                    knots[*knot] = page;
                                    m.path = build_path(kind, &knots);
                                }
                            }
                            self.form.invalidate_img();
                        }
                    }
                    FormDrag::Erase => {
                        if let Some(page) = form_pt {
                            for _ in 0..6 {
                                if let Some(idx) = self.form.hit(page, form_tol) {
                                    self.form.erase_index(idx);
                                    self.form.invalidate_all();
                                } else {
                                    break;
                                }
                            }
                        }
                    }
                    FormDrag::Brush => {
                        if let Some(page) = form_pt {
                            let far = self
                                .form
                                .hand_stroke
                                .last()
                                .map(|l| l.0.sub(page).len() >= 2.0)
                                .unwrap_or(true);
                            if far && self.form.hand_stroke.len() < 512 {
                                let press = stylus_pressure(ui);
                                self.form.hand_stroke.push((page, press));
                            }
                        }
                    }
                    FormDrag::None => {}
                }
            }
        }

        if response.drag_stopped() {
            match self.drag {
                DragState::Stroke => {
                    self.last_paint_pos = None;
                    if let Some(stroke) = self.current_stroke.take() {
                        if !stroke.points.is_empty() {
                            self.doc.page.push_stroke(stroke);
                            self.status = "STROKE".to_string();
                        }
                    }
                }
                DragState::Shape => {
                    if let Some(start) = self.shape_start.take() {
                        let end = self.shape_end;
                        let dx = end.x - start.x;
                        let dy = end.y - start.y;
                        if dx.abs() > 2.0 || dy.abs() > 2.0 {
                            let kind = match self.tool {
                                Tool::Line => ShapeKind::Line,
                                Tool::Rect => ShapeKind::Rect,
                                Tool::Ellipse => ShapeKind::Ellipse,
                                Tool::Bezier => ShapeKind::Bezier,
                                _ => ShapeKind::Line,
                            };
                            let id = self.doc.page.next_id("shape");
                            let mut color = color_to_array(self.color);
                            color[3] *= self.opacity;
                            let mut shape = ShapeItem::new(
                                id,
                                kind,
                                start.x,
                                start.y,
                                end.x,
                                end.y,
                                color,
                                self.brush_preset.base_width,
                            );
                            if matches!(kind, ShapeKind::Bezier) {
                                shape.bezier_p1 = [self.bezier_p1.x, self.bezier_p1.y];
                                shape.bezier_p2 = [self.bezier_p2.x, self.bezier_p2.y];
                            }
                            shape.filled = false;
                            self.doc.page.push_shape(shape);
                            self.status = format!("{} DRAWN", kind.label());
                        }
                    }
                }
                _ => {}
            }
            self.drag = DragState::None;

            // Hand → Ink: a stroke drawn on the plate is appended to the Ink
            // source and re-evaluated like any other edit.
            if matches!(self.form.drag, FormDrag::Brush) {
                if let Some(line) = self.form.commit_hand_stroke() {
                    self.status = format!("HAND → INK · {} CHARS", line.len());
                }
            }

            // Persist drag edits: rewrite the owning form so the edit survives
            // reload. (Erase and brush are sticky tool modes; keep them.)
            match self.form.drag {
                FormDrag::Mark { mark, .. } | FormDrag::Knot { mark, .. } => {
                    if self.form.persist_mark_edit(mark) {
                        self.status = "EDIT PERSISTED · OWNING FORM REWRITTEN".to_string();
                    } else {
                        self.status = "EDIT IN MEMORY (GENERATOR FORM)".to_string();
                    }
                    self.form.drag = FormDrag::None;
                }
                FormDrag::Erase | FormDrag::Brush => {
                    self.form.invalidate_all();
                }
                _ => {
                    self.form.drag = FormDrag::None;
                }
            }
        }

        if response.clicked() {
            if self.tool == Tool::FormEdit
                && !matches!(self.form.drag, FormDrag::Brush | FormDrag::Erase)
            {
                if let Some(screen) = pointer_screen {
                    let form_page = self.screen_to_form_page(screen);
                    let tol = 8.0 / self.form.page_scale(self.canvas_rect).max(0.01);
                    self.form.sel = self.form.hit(form_page, tol);
                    self.form.drag = FormDrag::None;
                    self.form.invalidate_all();
                    self.status = match self.form.sel {
                        Some(i) => format!("SELECT MARK {i}"),
                        None => "DESELECT".to_string(),
                    };
                }
            }
            if let Some(page) = pointer_page {
                match self.tool {
                    Tool::Select | Tool::Move => {
                        let hit = self.hit_test(page);
                        self.selection = hit;
                        match hit {
                            Selection::Panel(_) => self.right_tab = RightTab::Panels,
                            Selection::Bubble(_) => self.right_tab = RightTab::Bubbles,
                            Selection::Sfx(_) => self.right_tab = RightTab::Sfx,
                            Selection::Text(_, _) => self.right_tab = RightTab::Text,
                            Selection::Bezier(_, _) => self.right_tab = RightTab::Layers,
                            Selection::None => {}
                        }
                    }
                    Tool::Text => {
                        self.doc.begin_undo();
                        let id = self.doc.page.next_id("text");
                        let text = TextItem::new(id, "TEXT", page.x, page.y, 28.0);
                        self.doc.page.push_text(text);
                        let layer_index = self.doc.page.active_layer_index();
                        let item_index = self
                            .doc
                            .page
                            .layers
                            .get(layer_index)
                            .map(|l| l.texts.len().saturating_sub(1))
                            .unwrap_or(0);
                        self.selection = Selection::Text(layer_index, item_index);
                        self.right_tab = RightTab::Text;
                        self.status = "TEXT PLACED".to_string();
                    }
                    Tool::Pen | Tool::Eraser => {
                        self.doc.begin_undo();
                        let mut stroke = if self.tool == Tool::Eraser {
                            InkStroke::eraser(self.brush_preset.base_width)
                        } else {
                            let mut color = color_to_array(self.color);
                            color[3] *= self.opacity;
                            InkStroke::new(color, self.brush_preset.base_width, self.brush_preset.brush_type)
                        };
                        stroke.points.push(Point::new(page.x, page.y));
                        self.doc.page.push_stroke(stroke);
                        self.status = "DOT".to_string();
                    }
                    _ => {}
                }
            }
        }

        if response.double_clicked() {
            if let Some(page) = pointer_page {
                let hit = self.hit_test(page);
                match hit {
                    Selection::Bubble(_) => {
                        self.selection = hit;
                        self.right_tab = RightTab::Bubbles;
                    }
                    Selection::Sfx(_) => {
                        self.selection = hit;
                        self.right_tab = RightTab::Sfx;
                    }
                    Selection::Text(_, _) => {
                        self.selection = hit;
                        self.right_tab = RightTab::Text;
                    }
                    _ => {}
                }
            }
        }
    }

    fn handle_at(&self, screen: Pos2) -> Option<usize> {
        let rect = self.selection_rect()?;
        let min = self.page_to_screen(rect.min);
        let max = self.page_to_screen(rect.max);
        let screen_rect = Rect::from_min_max(min, max);
        let corners = [
            screen_rect.left_top(),
            screen_rect.right_top(),
            screen_rect.right_bottom(),
            screen_rect.left_bottom(),
        ];
        for (index, corner) in corners.iter().enumerate() {
            if (*corner - screen).length() < 11.0 {
                return Some(index);
            }
        }
        None
    }
}

// ────────────────────────────────────────────────────────────────────
// Rendering helpers
// ────────────────────────────────────────────────────────────────────

fn to_screen(origin: Pos2, zoom: f32, x: f32, y: f32) -> Pos2 {
    egui::pos2(origin.x + x * zoom, origin.y + y * zoom)
}

fn render_stroke(
    painter: &egui::Painter,
    stroke: &InkStroke,
    origin: Pos2,
    zoom: f32,
    layer_opacity: f32,
) {
    use solemn_engine::stroke::BrushType;
    let mesh = solemn_engine::tess::tessellate_stroke(stroke);
    if mesh.vtx.is_empty() {
        return;
    }

    let (alpha_mult, _) = match stroke.brush {
        BrushType::Ink => (1.0, 0.55),
        BrushType::Pencil => (0.88, 0.35),
        BrushType::Marker => (0.46, 0.18),
        BrushType::Airbrush => (0.22, 0.30),
        _ => (0.7, 0.4),
    };
    let opacity = if stroke.erase {
        1.0
    } else {
        layer_opacity * alpha_mult
    };
    let color = scaled_color(stroke.color, opacity);

    render_mesh(painter, &mesh, origin, zoom, color);
}

/// Render an indexed triangle mesh as solid filled triangles. Each triangle
/// is a convex polygon; egui anti-aliases the edges.
fn render_mesh(
    painter: &egui::Painter,
    mesh: &solemn_engine::tess::Mesh,
    origin: Pos2,
    zoom: f32,
    color: Color32,
) {
    for tri in &mesh.tri {
        let a = to_screen(
            origin,
            zoom,
            mesh.vtx[tri.a as usize].pos[0],
            mesh.vtx[tri.a as usize].pos[1],
        );
        let b = to_screen(
            origin,
            zoom,
            mesh.vtx[tri.b as usize].pos[0],
            mesh.vtx[tri.b as usize].pos[1],
        );
        let c = to_screen(
            origin,
            zoom,
            mesh.vtx[tri.c as usize].pos[0],
            mesh.vtx[tri.c as usize].pos[1],
        );
        painter.add(egui::Shape::convex_polygon(
            vec![a, b, c],
            color,
            egui::Stroke::new(0.0, Color32::TRANSPARENT),
        ));
    }
}

/// Render a pre-tapered polyline (per-point widths already computed) as solid
/// geometry. Used for the agent bloom / glow passes.
fn render_tapered_polyline(
    painter: &egui::Painter,
    pts: &[(Pos2, f32)],
    origin: Pos2,
    zoom: f32,
    color: Color32,
) {
    if pts.len() < 2 {
        return;
    }
    let pts_f: Vec<[f32; 2]> = pts.iter().map(|(p, _)| [p.x, p.y]).collect();
    let widths: Vec<f32> = pts.iter().map(|(_, w)| *w).collect();
    let mesh = solemn_engine::tess::tessellate_polyline(&pts_f, &widths);
    if mesh.vtx.is_empty() {
        return;
    }
    render_mesh(painter, &mesh, origin, zoom, color);
}

/// Render a halftone screentone as a rotated dot grid. Each dot is a small
/// filled square; dot size varies with density. Matches the PNG rasterizer's
/// halftone math so canvas and export agree.
fn render_screentone(
    painter: &egui::Painter,
    tone: &Screentone,
    origin: Pos2,
    zoom: f32,
) {
    let angle_rad = tone.angle.to_radians();
    let cos_a = angle_rad.cos();
    let sin_a = angle_rad.sin();

    // Dot spacing in screen pixels.
    let spacing_px = (96.0 / tone.lines_per_inch.max(1.0)) * zoom;
    let max_dot = spacing_px * 0.9;
    let dot_radius = max_dot * tone.density.clamp(0.0, 1.0);
    if dot_radius <= 0.5 {
        return;
    }

    let color = scaled_color(tone.color, 1.0);

    let min = to_screen(origin, zoom, tone.x, tone.y);
    let max = to_screen(origin, zoom, tone.x + tone.width, tone.y + tone.height);

    // Cover a 1-cell margin so dots at the edge aren't clipped.
    let start_x = (min.x - spacing_px) as i32;
    let end_x = (max.x + spacing_px) as i32;
    let start_y = (min.y - spacing_px) as i32;
    let end_y = (max.y + spacing_px) as i32;

    let ox = tone.x;
    let oy = tone.y;

    for yy in start_y..=end_y {
        for xx in start_x..=end_x {
            let px = xx as f32;
            let py = yy as f32;
            // Relative position in screentone space.
            let rel_x = px - ox * zoom - origin.x;
            let rel_y = py - oy * zoom - origin.y;
            // Rotate by angle.
            let rx = rel_x * cos_a - rel_y * sin_a;
            let ry = rel_x * sin_a + rel_y * cos_a;
            let gx = rx / spacing_px;
            let gy = ry / spacing_px;
            let cx = gx.round();
            let cy = gy.round();
            let dist = ((gx - cx) * (gx - cx) + (gy - cy) * (gy - cy)).sqrt() * spacing_px;
            if dist <= dot_radius {
                let dot_w = dot_radius * 2.0;
                painter.rect_filled(
                    Rect::from_center_size(egui::pos2(px, py), egui::vec2(dot_w, dot_w)),
                    Rounding::ZERO,
                    color,
                );
            }
        }
    }
}

/// Render manga effect lines: radial strokes from a center point outward.
/// Used for speed lines, impact bursts, and concentration lines.
fn render_effect_lines(
    painter: &egui::Painter,
    effect: &EffectLines,
    origin: Pos2,
    zoom: f32,
) {
    let center = to_screen(origin, zoom, effect.cx, effect.cy);
    let radius = effect.radius * zoom;
    let color = scaled_color(effect.color, 1.0);
    let stroke_w = (effect.width * zoom).max(0.8);

    for i in 0..effect.count {
        let angle = i as f32 * std::f32::consts::TAU / effect.count as f32;
        let dx = angle.cos();
        let dy = angle.sin();
        let len_vary = 0.85 + (i as f32 * 0.37).sin() * 0.15;
        let end = egui::pos2(
            center.x + dx * radius * len_vary,
            center.y + dy * radius * len_vary,
        );
        painter.line_segment([center, end], egui::Stroke::new(stroke_w, color));
    }
}

/// Render perspective rulers: horizon line + vanishing point markers +
/// construction lines from each vanishing point to page corners.
fn render_perspective_ruler(
    painter: &egui::Painter,
    ruler: &PerspectiveRuler,
    origin: Pos2,
    zoom: f32,
) {
    if !ruler.visible {
        return;
    }
    let color = scaled_color(ruler.color, 1.0);
    let stroke_w = 0.8 * zoom;
    let page_w = 1080.0; // default page width; use actual if available
    let page_h = 720.0;

    // Horizon line across the page.
    let hx0 = to_screen(origin, zoom, 0.0, ruler.horizon_y);
    let hx1 = to_screen(origin, zoom, page_w, ruler.horizon_y);
    painter.line_segment([hx0, hx1], egui::Stroke::new(stroke_w * 1.5, color));

    // Vanishing point markers + lines to page corners.
    for (vx, vy) in &ruler.vanishing_points {
        let vp = to_screen(origin, zoom, *vx, *vy);
        // Vanishing point dot.
        painter.circle_filled(vp, stroke_w * 3.0, color);
        // Lines from vp to page corners (construction guides).
        let corners = [
            (0.0, 0.0),
            (page_w, 0.0),
            (0.0, page_h),
            (page_w, page_h),
        ];
        for (cx, cy) in corners {
            let c = to_screen(origin, zoom, cx, cy);
            painter.line_segment([vp, c], egui::Stroke::new(stroke_w * 0.6, color));
        }
    }
}

fn render_shape(
    painter: &egui::Painter,
    shape: &ShapeItem,
    origin: Pos2,
    zoom: f32,
    layer_opacity: f32,
) {
    let p1 = to_screen(origin, zoom, shape.x1, shape.y1);
    let p2 = to_screen(origin, zoom, shape.x2, shape.y2);
    let stroke = Stroke::new(
        (shape.width * zoom).max(1.0),
        scaled_color(shape.color, layer_opacity),
    );
    let fill = if shape.filled {
        Some(scaled_color(shape.fill_color, layer_opacity))
    } else {
        None
    };

    match shape.kind {
        ShapeKind::Line => {
            painter.line_segment([p1, p2], stroke);
        }
        ShapeKind::Rect => {
            let rect = Rect::from_two_pos(p1, p2);
            if let Some(fill) = fill {
                painter.rect_filled(rect, Rounding::ZERO, fill);
            }
            painter.rect_stroke(rect, Rounding::ZERO, stroke);
        }
        ShapeKind::Ellipse => {
            let rect = Rect::from_two_pos(p1, p2);
            ui::draw_ellipse(painter, rect, fill, stroke);
        }
        ShapeKind::Polygon => {
            if shape.vertices.len() >= 3 {
                let color = fill.unwrap_or_else(|| scaled_color(shape.color, layer_opacity));
                // Triangulate fan from first vertex for fill.
                let mut tris: Vec<[egui::Pos2; 3]> = Vec::new();
                for i in 1..shape.vertices.len()-1 {
                    let a = to_screen(origin, zoom, shape.vertices[0][0], shape.vertices[0][1]);
                    let b = to_screen(origin, zoom, shape.vertices[i][0], shape.vertices[i][1]);
                    let c = to_screen(origin, zoom, shape.vertices[i+1][0], shape.vertices[i+1][1]);
                    tris.push([a, b, c]);
                }
                for tri in &tris {
                    painter.add(egui::Shape::convex_polygon(
                        tri.to_vec(),
                        color,
                        egui::Stroke::new(0.0, Color32::TRANSPARENT),
                    ));
                }
                // Stroke outline.
                let n = shape.vertices.len();
                for i in 0..n {
                    let a = to_screen(origin, zoom, shape.vertices[i][0], shape.vertices[i][1]);
                    let b = to_screen(origin, zoom, shape.vertices[(i+1)%n][0], shape.vertices[(i+1)%n][1]);
                    painter.line_segment([a, b], stroke);
                }
            }
        }
        ShapeKind::Bezier => {
            // Sample cubic Bezier at 32 points and draw as line segments.
            let n_samples = 32;
            let mut prev: Option<Pos2> = None;
            for i in 0..=n_samples {
                let t = i as f32 / n_samples as f32;
                // Cubic Bezier: B(t) = (1-t)^3*P0 + 3(1-t)^2*t*P1 + 3(1-t)*t^2*P2 + t^3*P3
                let u = 1.0 - t;
                let u2 = u * u;
                let u3 = u2 * u;
                let t2 = t * t;
                let t3 = t2 * t;
                let x = u3 * shape.x1 + 3.0 * u2 * t * shape.bezier_p1[0] + 3.0 * u * t2 * shape.bezier_p2[0] + t3 * shape.x2;
                let y = u3 * shape.y1 + 3.0 * u2 * t * shape.bezier_p1[1] + 3.0 * u * t2 * shape.bezier_p2[1] + t3 * shape.y2;
                let p = to_screen(origin, zoom, x, y);
                if let Some(a) = prev {
                    painter.line_segment([a, p], stroke);
                }
                prev = Some(p);
            }
        }
    }
}

fn render_text_item(
    painter: &egui::Painter,
    text: &TextItem,
    origin: Pos2,
    zoom: f32,
    layer_opacity: f32,
) {
    draw_text(
        painter,
        to_screen(origin, zoom, text.x, text.y),
        &text.text,
        theme::letter_font((text.size * zoom).max(6.0)),
        scaled_color(text.color, layer_opacity),
        text.rotation,
        false,
    );
}

fn draw_text(
    painter: &egui::Painter,
    pos: Pos2,
    text: &str,
    font: FontId,
    color: Color32,
    angle_degrees: f32,
    anchor_bottom: bool,
) {
    let galley = painter.layout_no_wrap(text.to_owned(), font, color);
    let mut top_left = pos;
    if anchor_bottom {
        top_left.y -= galley.size().y;
    }
    let shape = egui::epaint::TextShape::new(top_left, galley, color);
    if angle_degrees.abs() > 0.01 {
        painter.add(shape.with_angle(angle_degrees.to_radians()));
    } else {
        painter.add(shape);
    }
}

fn render_panel(
    painter: &egui::Painter,
    panel: &Panel,
    origin: Pos2,
    zoom: f32,
) {
    let min = to_screen(origin, zoom, panel.x, panel.y);
    let max = to_screen(origin, zoom, panel.x + panel.width, panel.y + panel.height);
    let rect = Rect::from_min_max(min, max);
    let fill = scaled_color(panel.fill_color, 1.0);
    let border = Stroke::new(
        (panel.border * zoom).max(0.5),
        scaled_color(panel.border_color, 1.0),
    );

    if panel.transform.rotation.abs() > 0.01 {
        let points = rotated_rect(rect, panel.transform.rotation);
        painter.add(egui::Shape::convex_polygon(points, fill, border));
    } else {
        painter.rect_filled(rect, Rounding::ZERO, fill);
        painter.rect_stroke(rect, Rounding::ZERO, border);
    }
}

fn rotated_rect(rect: Rect, degrees: f32) -> Vec<Pos2> {
    let center = rect.center();
    let angle = degrees.to_radians();
    let (sin, cos) = angle.sin_cos();
    [
        rect.left_top(),
        rect.right_top(),
        rect.right_bottom(),
        rect.left_bottom(),
    ]
    .iter()
    .map(|p| {
        let dx = p.x - center.x;
        let dy = p.y - center.y;
        egui::pos2(center.x + dx * cos - dy * sin, center.y + dx * sin + dy * cos)
    })
    .collect()
}

fn render_bubble(
    painter: &egui::Painter,
    bubble: &Bubble,
    origin: Pos2,
    zoom: f32,
) {
    let min = to_screen(origin, zoom, bubble.x, bubble.y);
    let max = to_screen(
        origin,
        zoom,
        bubble.x + bubble.width,
        bubble.y + bubble.height,
    );
    let rect = Rect::from_min_max(min, max);
    let fill = scaled_color(bubble.fill_color, 1.0);
    let border = Stroke::new(
        (2.0 * zoom).max(1.0),
        scaled_color(bubble.border_color, 1.0),
    );
    let text_color = scaled_color(bubble.text_color, 1.0);

    // Tail first, so the balloon body covers its base.
    if !matches!(bubble.shape, BubbleShape::Thought | BubbleShape::Rect) {
        let base_y = rect.center().y + rect.height() * 0.42;
        let tail = to_screen(origin, zoom, bubble.tail_x, bubble.tail_y);
        let base_left = egui::pos2(rect.center().x - 10.0 * zoom, base_y);
        let base_right = egui::pos2(rect.center().x + 10.0 * zoom, base_y);
        painter.add(egui::Shape::convex_polygon(
            vec![base_left, base_right, tail],
            fill,
            border,
        ));
    }

    match bubble.shape {
        BubbleShape::Round => ui::draw_ellipse(painter, rect, Some(fill), border),
        BubbleShape::Shout => ui::draw_shout(painter, rect, Some(fill), border),
        BubbleShape::Whisper => {
            ui::draw_ellipse(
                painter,
                rect,
                Some(fill),
                Stroke::new(border.width.max(0.75), border.color),
            );
        }
        BubbleShape::Thought => {
            ui::draw_ellipse(painter, rect, Some(fill), border);
            for i in 0..3 {
                let t = i as f32;
                let center = egui::pos2(
                    rect.center().x - rect.width() * 0.18 + t * 14.0 * zoom,
                    rect.bottom() + (10.0 + t * 8.0) * zoom,
                );
                let radius = (6.0 - t * 1.2) * zoom;
                painter.circle_filled(center, radius.max(1.5), fill);
                painter.circle_stroke(
                    center,
                    radius.max(1.5),
                    Stroke::new(border.width.max(0.75), border.color),
                );
            }
        }
        BubbleShape::Rect => {
            painter.rect_filled(rect, Rounding::ZERO, fill);
            painter.rect_stroke(rect, Rounding::ZERO, border);
        }
    }

    // Lettering.
    let max_chars = ((bubble.width / 9.5).max(8.0)) as usize;
    let lines = ui::wrap_text(&bubble.text, max_chars);
    let line_height = 18.0 * zoom;
    let center = rect.center();
    let start_y = center.y - (lines.len().saturating_sub(1) as f32 * line_height) * 0.5;
    for (i, line) in lines.iter().enumerate() {
        painter.text(
            egui::pos2(center.x, start_y + i as f32 * line_height),
            Align2::CENTER_CENTER,
            line,
            theme::letter_font((14.0 * zoom).max(5.0)),
            text_color,
        );
    }
}

fn render_sfx(
    painter: &egui::Painter,
    sfx: &SoundEffect,
    origin: Pos2,
    zoom: f32,
) {
    let pos = to_screen(origin, zoom, sfx.x, sfx.y);
    let size = (28.0 * sfx.scale * zoom).max(6.0);
    let font = theme::display_font(size);
    // A soft knock-out keeps the effect readable over art.
    draw_text(
        painter,
        pos + egui::vec2(2.0, 2.0),
        &sfx.text,
        font.clone(),
        Color32::from_rgba_unmultiplied(255, 255, 255, 210),
        sfx.rotation,
        true,
    );
    draw_text(
        painter,
        pos,
        &sfx.text,
        font,
        scaled_color(sfx.color, 1.0),
        sfx.rotation,
        true,
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// Form Derivation: render & edit derived marks on the canvas
// ─────────────────────────────────────────────────────────────────────────────

const FORM_W: f32 = 1190.0;
const FORM_H: f32 = 1400.0;

fn layer_of(r: Role) -> usize {
    match r {
        Role::Flat => 0,
        Role::Construction => 1,
        Role::Hatch => 2,
        Role::Interior => 3,
        Role::Contour => 4,
        Role::Accent => 5,
    }
}

impl SolemnApp {
    /// Render the form derivation raster (engine paper + pen) onto the canvas.
    fn form_toolbar(&mut self, ctx: &egui::Context, pos: Pos2) {
        egui::Area::new(egui::Id::new("form_toolbar"))
            .fixed_pos(pos)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame::none()
                    .fill(theme::SURFACE)
                    .stroke(egui::Stroke::new(1.0_f32, theme::PRIMARY_RED))
                    .inner_margin(egui::Margin::symmetric(5.0, 3.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let erase_active = self.tool == Tool::FormEdit
                                && matches!(self.form.drag, FormDrag::Erase);
                            let brush_active = self.tool == Tool::FormEdit
                                && matches!(self.form.drag, FormDrag::Brush);
                            if crate::app::panels::mini_button(
                                ui,
                                "SELECT",
                                self.tool == Tool::FormEdit && !erase_active && !brush_active,
                            )
                            .clicked()
                            {
                                self.tool = Tool::FormEdit;
                                self.form.drag = FormDrag::None;
                            }
                            if crate::app::panels::mini_button(ui, "BRUSH", brush_active).clicked()
                            {
                                self.tool = Tool::FormEdit;
                                self.form.drag = FormDrag::Brush;
                            }
                            if crate::app::panels::mini_button(ui, "ERASE", erase_active).clicked()
                            {
                                self.tool = Tool::FormEdit;
                                self.form.drag = FormDrag::Erase;
                            }
                            if crate::app::panels::mini_button(ui, "CLEAR", false).clicked() {
                                self.form.clear_canvas();
                                self.tool = Tool::FormEdit;
                                self.form.drag = FormDrag::None;
                                self.status = "CANVAS CLEARED".to_string();
                            }
                            let has_sel = self.form.sel.is_some();
                            if crate::app::panels::mini_button(ui, "DELETE", has_sel).clicked()
                                && has_sel
                            {
                                self.form.delete_selected();
                            }
                            let guides_on = self.form.vis[1];
                            if crate::app::panels::mini_button(ui, "GUIDES", guides_on).clicked() {
                                self.form.vis[1] = !guides_on;
                                self.form.invalidate_all();
                            }
                            ui.separator();
                            if crate::app::panels::mini_button(ui, "FIT", false).clicked() {
                                self.form.fit_view();
                            }
                            ui.label(micro_text(&format!(
                                "{:.0}%",
                                self.form.view_zoom * 100.0
                            )));
                        });
                    });
            });
    }

    /// True while the canvas is showing the live FORM plate (Ink document)
    /// rather than the legacy comic page.
    pub(crate) fn form_view_active(&self) -> bool {
        !self.form.marks.is_empty() || self.tool == Tool::FormEdit
    }

    fn draw_form(&mut self, painter: &egui::Painter, rect: Rect, ctx: &egui::Context) {
        painter.rect_filled(rect, Rounding::ZERO, theme::CANVAS_BG);
        let (scale, origin) = self.form.viewport_transform(rect);
        let offset_x = origin.x;
        let offset_y = origin.y;
        let dst = Rect::from_min_size(origin, egui::vec2(FORM_W * scale, FORM_H * scale));
        if let Some(tex) = self.form.texture(ctx) {
            let uv = egui::Rect::from_x_y_ranges(0.0..=1.0, 0.0..=1.0);
            painter.image(tex.id(), dst, uv, Color32::WHITE);
        }
        // Live overlay for the hand stroke being drawn in FORM mode: each
        // segment is drawn at the stylus pressure it was captured with, so the
        // preview matches the ink that lands on release.
        if self.form.hand_stroke.len() >= 2 {
            let stroke = &self.form.hand_stroke;
            for w in stroke.windows(2) {
                let a = egui::pos2(offset_x + w[0].0.x * scale, offset_y + w[0].0.y * scale);
                let b = egui::pos2(offset_x + w[1].0.x * scale, offset_y + w[1].0.y * scale);
                let pr = (w[0].1 + w[1].1) * 0.5;
                let width = (5.0 * scale * (0.35 + 1.3 * pr)).max(1.0);
                painter.line_segment([a, b], Stroke::new(width, Color32::from_rgb(20, 20, 26)));
            }
            let tip = &stroke[stroke.len() - 1];
            let p = egui::pos2(offset_x + tip.0.x * scale, offset_y + tip.0.y * scale);
            painter.circle_filled(p, 2.6 * scale, Color32::from_rgb(207, 69, 49));
        } else if let Some(tip) = self.form.hand_stroke.first() {
            let p = egui::pos2(offset_x + tip.0.x * scale, offset_y + tip.0.y * scale);
            painter.circle_filled(p, 2.6 * scale, Color32::from_rgb(207, 69, 49));
        }
        if let Some(i) = self.form.sel {
            if let Some(m) = self.form.marks.get(i).cloned() {
                self.draw_selection_outline(painter, &m, offset_x, offset_y, scale);
            }
        }
    }

    /// Draw a single mark at the given transform.
    fn draw_mark(&self, painter: &egui::Painter, m: &Mark, ox: f32, oy: f32, scale: f32, op: f32) {
        if m.fill {
            self.draw_fill(painter, m, ox, oy, scale, op);
        } else if let Some(g) = &m.gesture {
            self.draw_gesture(painter, m, g, ox, oy, scale, op);
        } else {
            self.draw_stroke(painter, m, ox, oy, scale, op);
        }
    }

    fn draw_fill(&self, painter: &egui::Painter, m: &Mark, ox: f32, oy: f32, scale: f32, op: f32) {
        let mut pts = Vec::new();
        for seg in &m.path.segments {
            match seg {
                Segment::Line { from, .. } => {
                    pts.push(egui::pos2(ox + from.x * scale, oy + from.y * scale));
                }
                Segment::Cubic { p0, p1, p2, p3 } => {
                    if pts.is_empty() {
                        pts.push(egui::pos2(ox + p0.x * scale, oy + p0.y * scale));
                    }
                    // Subdivide cubic
                    for k in 1..=8 {
                        let t = k as f32 / 8.0;
                        let u = 1.0 - t;
                        let u2 = u * u;
                        let u3 = u2 * u;
                        let t2 = t * t;
                        let t3 = t2 * t;
                        let x = p0.x * u3 + 3.0 * p1.x * u2 * t + 3.0 * p2.x * u * t2 + p3.x * t3;
                        let y = p0.y * u3 + 3.0 * p1.y * u2 * t + 3.0 * p2.y * u * t2 + p3.y * t3;
                        pts.push(egui::pos2(ox + x * scale, oy + y * scale));
                    }
                }
            }
        }
        if pts.len() >= 3 {
            let mut color = m.color;
            color[3] *= op;
            let c = Color32::from_rgba_premultiplied(
                (color[0] * 255.0) as u8,
                (color[1] * 255.0) as u8,
                (color[2] * 255.0) as u8,
                (color[3] * 255.0) as u8,
            );
            painter.add(egui::Shape::convex_polygon(pts, c, Stroke::NONE));
        }
    }

    fn draw_stroke(&self, painter: &egui::Painter, m: &Mark, ox: f32, oy: f32, scale: f32, op: f32) {
        let mut pts = Vec::new();
        for seg in &m.path.segments {
            match seg {
                Segment::Line { from, to } => {
                    if pts.is_empty() {
                        pts.push(egui::pos2(ox + from.x * scale, oy + from.y * scale));
                    }
                    pts.push(egui::pos2(ox + to.x * scale, oy + to.y * scale));
                }
                Segment::Cubic { p0, p1, p2, p3 } => {
                    if pts.is_empty() {
                        pts.push(egui::pos2(ox + p0.x * scale, oy + p0.y * scale));
                    }
                    for k in 1..=8 {
                        let t = k as f32 / 8.0;
                        let u = 1.0 - t;
                        let u2 = u * u;
                        let u3 = u2 * u;
                        let t2 = t * t;
                        let t3 = t2 * t;
                        let x = p0.x * u3 + 3.0 * p1.x * u2 * t + 3.0 * p2.x * u * t2 + p3.x * t3;
                        let y = p0.y * u3 + 3.0 * p1.y * u2 * t + 3.0 * p2.y * u * t2 + p3.y * t3;
                        pts.push(egui::pos2(ox + x * scale, oy + y * scale));
                    }
                }
            }
        }
        if pts.len() >= 2 {
            let mut color = m.color;
            color[3] *= op;
            let width = m.width.default * scale;
            let c = Color32::from_rgba_premultiplied(
                (color[0] * 255.0) as u8,
                (color[1] * 255.0) as u8,
                (color[2] * 255.0) as u8,
                (color[3] * 255.0) as u8,
            );
            painter.add(egui::Shape::line(pts, Stroke::new(width, c)));
        }
    }

    fn draw_gesture(&self, painter: &egui::Painter, m: &Mark, g: &solemn_engine::construct::pen::Gesture, ox: f32, oy: f32, scale: f32, op: f32) {
        // Simplified: just stroke the path with the pen's base width
        self.draw_stroke(painter, m, ox, oy, scale, op);
    }

    /// Draw selection outline (thin red ghost) and knot handles for selected mark.
    fn draw_selection_outline(&self, painter: &egui::Painter, m: &Mark, ox: f32, oy: f32, scale: f32) {
        // Collect knots from path
        let mut knots = Vec::new();
        for seg in &m.path.segments {
            match seg {
                Segment::Line { from, to } => {
                    if knots.is_empty() { knots.push(*from); }
                    knots.push(*to);
                }
                Segment::Cubic { p0, p3, .. } => {
                    if knots.is_empty() { knots.push(*p0); }
                    knots.push(*p3);
                }
            }
        }
        // Close loop if needed
        if knots.len() >= 3 && knots.first().unwrap().sub(*knots.last().unwrap()).len() < 0.75 {
            knots.pop();
        }

        // Selection outline
        let mut outline = Vec::new();
        for kn in &knots {
            outline.push(egui::pos2(ox + kn.x * scale, oy + kn.y * scale));
        }
        if outline.len() >= 2 {
            painter.add(egui::Shape::line(outline, Stroke::new(1.5, Color32::from_rgb(224, 36, 36))));
        }

        // Knot handles
        for kn in knots {
            let sp = egui::pos2(ox + kn.x * scale, oy + kn.y * scale);
            let r = 5.0;
            let dia = vec![
                egui::pos2(sp.x, sp.y - r),
                egui::pos2(sp.x + r, sp.y),
                egui::pos2(sp.x, sp.y + r),
                egui::pos2(sp.x - r, sp.y),
            ];
            painter.add(egui::Shape::convex_polygon(dia, Color32::WHITE, Stroke::new(2.0, Color32::from_rgb(224, 36, 36))));
        }
    }
}

