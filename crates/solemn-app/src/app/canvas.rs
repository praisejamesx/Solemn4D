//! The drawing surface: render, draw, select, move and resize.

use super::*;

use eframe::egui::{
    Align2, Color32, CursorIcon, FontFamily, FontId, Pos2, Rect, Rounding, Stroke,
};
use solemn_engine::comic::{BubbleShape, ShapeKind};
use solemn_engine::stroke::{Point, Stroke as InkStroke};
use crate::ui;

impl SolemnApp {
    pub fn canvas(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(theme::CANVAS_BG))
            .show(ctx, |ui| {
                let available = ui.available_size();
                let (response, painter) =
                    ui.allocate_painter(available, egui::Sense::click_and_drag());
                let rect = response.rect;
                self.canvas_rect = rect;

                if !self.centered {
                    self.fit_page();
                }

                // Zoom around the pointer.
                if response.hovered() {
                    let scroll = ui.input(|i| i.raw_scroll_delta.y);
                    if scroll.abs() > 0.01 {
                        let old = self.zoom;
                        let new = (old * (1.0 + scroll * 0.0018)).clamp(0.05, 8.0);
                        if let Some(pointer) = response.hover_pos() {
                            let page = self.screen_to_page(pointer);
                            self.zoom = new;
                            self.pan = egui::vec2(
                                pointer.x - rect.min.x - page.x * new,
                                pointer.y - rect.min.y - page.y * new,
                            );
                        }
                    }
                }

                // Middle-mouse pan works regardless of the active tool.
                let middle = ui.input(|i| i.pointer.middle_down());
                if middle && response.hovered() {
                    self.pan += ui.input(|i| i.pointer.delta());
                }

                self.draw_surface(&painter, rect);
                self.interact(ui, &response);

                let origin = self.page_origin();
                let zoom = self.zoom;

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

                // Guides.
                let page_rect = self.page_rect();
                if self.show_grid {
                    ui::draw_grid(&painter, page_rect, 32.0 * zoom, theme::grid());
                }

                // Drawn layers, bottom to top.
                for layer in &self.doc.page.layers {
                    if !layer.visible {
                        continue;
                    }
                    let opacity = layer.opacity.clamp(0.0, 1.0);
                    for stroke in &layer.strokes {
                        render_stroke(&painter, stroke, origin, zoom, opacity);
                    }
                    for shape in &layer.shapes {
                        if shape.visible {
                            render_shape(&painter, shape, origin, zoom, opacity);
                        }
                    }
                    for text in &layer.texts {
                        if text.visible {
                            render_text_item(&painter, text, origin, zoom, opacity);
                        }
                    }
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

                // Live agent drawing strokes — rendered with a red glow so you
                // can watch the agent draw in real time.
                self.agent_phase += 0.15;
                if self.agent_strokes.is_empty() && self.agent_session.is_some() {
                    self.agent_session = None;
                }
                for stroke in &self.doc.agent_strokes {
                    let points: Vec<Pos2> = stroke
                        .points
                        .iter()
                        .map(|p| to_screen(origin, zoom, p.x, p.y))
                        .collect();
                    if points.len() >= 2 {
                        let width = (stroke.width * zoom).max(1.0);
                        let color = scaled_color(stroke.color, 1.0);
                        // Glow trail
                        let glow_width = width * 2.5;
                        let glow_color = theme::red_alpha(60);
                        painter.add(egui::Shape::line(
                            points.clone(),
                            egui::Stroke::new(glow_width, glow_color),
                        ));
                        // Core stroke
                        painter.add(egui::Shape::line(points, egui::Stroke::new(width, color)));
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
                        self.width,
                    );
                    preview.color[3] = self.opacity;
                    render_shape(&painter, &preview, origin, zoom, 1.0);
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

                // Cursor affordance.
                if response.hovered() {
                    let icon = match self.tool {
                        Tool::Pan => CursorIcon::Grab,
                        Tool::Select => CursorIcon::Default,
                        _ => CursorIcon::Crosshair,
                    };
                    ui.ctx().output_mut(|o| o.cursor_icon = icon);
                }
                if matches!(self.drag, DragState::Pan) {
                    ui.ctx().output_mut(|o| o.cursor_icon = CursorIcon::Grabbing);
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
            if middle || space || self.tool == Tool::Pan {
                self.drag = DragState::Pan;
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
                        let mut stroke = if self.tool == Tool::Eraser {
                            InkStroke::eraser(self.width)
                        } else {
                            let mut color = color_to_array(self.color);
                            color[3] *= self.opacity;
                            InkStroke::new(color, self.width, self.brush)
                        };
                        stroke.points.push(Point::new(page.x, page.y));
                        self.current_stroke = Some(stroke);
                        self.drag = DragState::Stroke;
                    }
                    Tool::Line | Tool::Rect | Tool::Ellipse => {
                        self.doc.begin_undo();
                        self.shape_start = Some(page);
                        self.shape_end = page;
                        self.drag = DragState::Shape;
                    }
                    Tool::Select => {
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
                                    self.drag = DragState::Move;
                                    self.status = "MOVING".to_string();
                                }
                            }
                        }
                    }
                    Tool::Text | Tool::Pan | Tool::PanelCutter | Tool::Perspective | Tool::Screentone | Tool::EffectLines | Tool::Bubble => {}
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
                                stroke.points.push(Point::with_pressure(page.x, page.y, 1.0));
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
                                    self.width,
                                );
                                self.last_paint_pos = if ok { Some(page) } else { None };
                            } else {
                                self.last_paint_pos = Some(page);
                            }
                        }
                    }
                    DragState::Shape => {
                        self.shape_end = page;
                    }
                    DragState::Move => {
                        let dx = page.x - self.last_page.x;
                        let dy = page.y - self.last_page.y;
                        self.move_selection(dx, dy);
                        self.last_page = page;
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
                                self.width,
                            );
                            shape.filled = false;
                            self.doc.page.push_shape(shape);
                            self.status = format!("{} DRAWN", kind.label());
                        }
                    }
                }
                _ => {}
            }
            self.drag = DragState::None;
        }

        if response.clicked() {
            if let Some(page) = pointer_page {
                match self.tool {
                    Tool::Select => {
                        let hit = self.hit_test(page);
                        self.selection = hit;
                        match hit {
                            Selection::Panel(_) => self.right_tab = RightTab::Panels,
                            Selection::Bubble(_) => self.right_tab = RightTab::Bubbles,
                            Selection::Sfx(_) => self.right_tab = RightTab::Sfx,
                            Selection::Text(_, _) => self.right_tab = RightTab::Text,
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
                            InkStroke::eraser(self.width)
                        } else {
                            let mut color = color_to_array(self.color);
                            color[3] *= self.opacity;
                            InkStroke::new(color, self.width, self.brush)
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
    let (width_mult, alpha_mult) = match stroke.brush {
        solemn_engine::stroke::BrushType::Ink => (1.0, 1.0),
        solemn_engine::stroke::BrushType::Pencil => (0.65, 0.9),
        solemn_engine::stroke::BrushType::Marker => (1.7, 0.5),
        solemn_engine::stroke::BrushType::Airbrush => (1.25, 0.28),
    };
    let width = (stroke.width * zoom * width_mult).max(1.0);
    let opacity = if stroke.erase {
        1.0
    } else {
        layer_opacity * alpha_mult
    };
    let color = scaled_color(stroke.color, opacity);

    if stroke.points.len() == 1 {
        if let Some(point) = stroke.points.first() {
            painter.circle_filled(
                to_screen(origin, zoom, point.x, point.y),
                (width * 0.5).max(1.0),
                color,
            );
        }
        return;
    }

    let points: Vec<Pos2> = stroke
        .smoothed()
        .iter()
        .map(|p| to_screen(origin, zoom, p.x, p.y))
        .collect();
    if points.len() >= 2 {
        painter.add(egui::Shape::line(points, Stroke::new(width, color)));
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
        FontId::new((text.size * zoom).max(6.0), FontFamily::Monospace),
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
            FontId::new((14.0 * zoom).max(5.0), FontFamily::Monospace),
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
    let font = FontId::new(size, FontFamily::Monospace);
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
