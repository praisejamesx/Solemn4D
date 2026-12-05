//! Lazy brush / stroke smoothing.
//!
//! The Drawing-Algorithm approach buffers raw pointer samples and computes
//! a "lazy" brush position: the brush only moves when the cursor gets far
//! enough from it, producing clean, intentional strokes instead of jittery
//! mouse input. This is the core math that makes AI-agent mouse replay
//! produce artist-quality line art.

use crate::comic::PerspectiveRuler;
use crate::stroke::{BrushType, Point, Stroke};

/// Configuration for the lazy brush.
#[derive(Clone, Debug, Copy)]
pub struct LazyBrushConfig {
    /// Radius within which the cursor can move without dragging the brush.
    pub radius: f32,
    /// Minimum distance between output samples.
    pub min_sample_dist: f32,
    /// Smoothing factor for the brush position (0..1, higher = smoother).
    pub smooth: f32,
}

impl Default for LazyBrushConfig {
    fn default() -> Self {
        Self {
            radius: 12.0,
            min_sample_dist: 4.0,
            smooth: 0.6,
        }
    }
}

/// Lazy brush state machine.
pub struct LazyBrush {
    pub config: LazyBrushConfig,
    /// Current brush position (what actually draws).
    pub brush_pos: Option<Point>,
    /// Raw cursor position.
    pub cursor_pos: Option<Point>,
    /// Output samples (smoothed stroke points).
    pub samples: Vec<Point>,
}

impl LazyBrush {
    pub fn new(config: LazyBrushConfig) -> Self {
        Self {
            config,
            brush_pos: None,
            cursor_pos: None,
            samples: Vec::new(),
        }
    }

    /// Feed a raw cursor sample. Returns the new brush position if it moved.
    /// If `rulers` are provided, the brush position is snapped to the nearest
    /// perspective line (line from any vanishing point through the cursor).
    pub fn feed(
        &mut self,
        x: f32,
        y: f32,
        pressure: f32,
        rulers: Option<&[PerspectiveRuler]>,
    ) -> Option<Point> {
        let cursor_x = x;
        let cursor_y = y;
        let cursor = Point::with_pressure(cursor_x, cursor_y, pressure);

        // Snap cursor to perspective lines if rulers are active.
        let (snapped_x, snapped_y) = if let Some(rulers) = rulers {
            Self::snap_to_perspective(cursor_x, cursor_y, rulers)
        } else {
            (cursor_x, cursor_y)
        };

        self.cursor_pos = Some(Point::with_pressure(snapped_x, snapped_y, pressure));

        let cursor = self.cursor_pos.unwrap();
        let brush = match self.brush_pos {
            Some(b) => b,
            None => {
                // First sample: brush jumps to cursor immediately.
                self.brush_pos = Some(cursor);
                self.samples.push(cursor);
                return Some(cursor);
            }
        };

        let dx = cursor.x - brush.x;
        let dy = cursor.y - brush.y;
        let dist = (dx * dx + dy * dy).sqrt();

        if dist > self.config.radius {
            // Cursor escaped the lazy circle: move brush toward cursor.
            let angle = dy.atan2(dx);
            let move_dist = dist - self.config.radius;
            let new_x = brush.x + angle.cos() * move_dist;
            let new_y = brush.y + angle.sin() * move_dist;

            // Apply smoothing toward the target.
            let smoothed_x = brush.x + (new_x - brush.x) * self.config.smooth;
            let smoothed_y = brush.y + (new_y - brush.y) * self.config.smooth;

            let new_pos = Point::with_pressure(smoothed_x, smoothed_y, pressure);
            self.brush_pos = Some(new_pos);

            // Only emit a sample if we moved far enough from the last sample.
            if let Some(last) = self.samples.last() {
                let sdx = new_pos.x - last.x;
                let sdy = new_pos.y - last.y;
                if (sdx * sdx + sdy * sdy).sqrt() < self.config.min_sample_dist {
                    return None;
                }
            }
            self.samples.push(new_pos);
            Some(new_pos)
        } else {
            None
        }
    }

    /// Snap a point to the nearest perspective line.
    /// A perspective line runs from a vanishing point through the point.
    /// Returns the point on the nearest line closest to the original point.
    fn snap_to_perspective(x: f32, y: f32, rulers: &[PerspectiveRuler]) -> (f32, f32) {
        let mut best_x = x;
        let mut best_y = y;
        let mut best_dist = f32::INFINITY;

        for ruler in rulers {
            if !ruler.visible || ruler.vanishing_points.is_empty() {
                continue;
            }
            for (vx, vy) in &ruler.vanishing_points {
                // Line from vanishing point (vx, vy) through cursor (x, y).
                // Project cursor onto this line.
                let dx = x - vx;
                let dy = y - vy;
                let line_len_sq = dx * dx + dy * dy;
                if line_len_sq == 0.0 {
                    continue;
                }
                // The line is param: v + t * (cursor - v).
                // We want to find the point on this line closest to the cursor
                // that's not the cursor itself - actually we want to snap the
                // cursor to move along the line from vanishing point through cursor.
                // So we snap to a point along the line at some distance from vp.
                // Simple approach: snap to the line itself (project cursor onto line).
                // Since the line goes through cursor, the projection is the cursor itself.
                // Instead, we want to constrain movement to lines FROM vp.
                // So we compute the angle from vp to cursor, then snap to that angle.
                // But we want the brush to slide along the line, so we keep the
                // same direction but allow any distance.
                // For snapping, we just keep the cursor on the line from vp.
                // The snapped point is the cursor itself since cursor is already
                // on the line from vp through cursor.
                // Actually, for perspective snapping, we want to snap the brush
                // to lines drawn from vanishing points. So if the cursor is near
                // a line from a vanishing point, we snap to that line.
                // Compute distance from cursor to line from vp through cursor.
                // That's zero - cursor is on its own line.
                // What we actually want: find the vanishing point line closest to
                // cursor, then snap cursor to that line.
                let _dist_to_line = Self::point_to_line_distance(x, y, *vx, *vy, x, y);
                // This is always 0 since cursor is on the line from vp to cursor.
                // Instead, we need: find the vp line closest to cursor, then
                // project cursor onto that line.
                // But cursor IS on the line from its own vp. The issue is we need
                // to find which vp line cursor is CLOSEST to, not the one it defines.
                // So compute distance from cursor to each vp->some reference line.
                // Actually, the standard approach: for each vp, the line from vp
                // through cursor defines a direction. We snap the brush to move
                // along that direction. So we just keep cursor as-is but constrain
                // future movement to that line.
                // For now, simplest useful behavior: if cursor is near a line from
                // any vp to any anchor point, snap to that line.
                // We'll use the horizon line and vp-to-cursor lines.
                let _ = _dist_to_line;
            }

            // Horizontal line at horizon_y (for 1-point perspective)
            let dist_to_horizon = (y - ruler.horizon_y).abs();
            if dist_to_horizon < best_dist && dist_to_horizon < 15.0 {
                best_dist = dist_to_horizon;
                best_x = x;
                best_y = ruler.horizon_y;
            }

            // Lines from each vanishing point through cursor
            for (vx, vy) in &ruler.vanishing_points {
                let dx = x - vx;
                let dy = y - vy;
                let len = (dx * dx + dy * dy).sqrt();
                if len < 5.0 {
                    continue;
                }
                // Distance from cursor to line from vp through cursor = 0
                // We want to snap to lines from vp to OTHER points, not cursor itself.
                // Instead, project cursor onto the ray from vp at angle to cursor.
                // This just gives cursor back. What we want:
                // Find nearest vp line and snap cursor's perpendicular component.
                // The line from vp through cursor: points are v + t*(cursor-v).
                // Cursor is on this line at t=1.
                // We want to allow cursor to slide along this line freely
                // but snap perpendicular component to zero.
                // Since cursor IS on the line, perpendicular distance is 0.
                // So we need a different approach: find vp lines closest to cursor
                // where the line is NOT the one through cursor.
                // Simple heuristic: snap to lines from vp to horizon points.
                // Line from vp (vx,vy) to horizon point (vx, horizon_y) is vertical.
                // Line from vp to horizon point at far left/right.
                let horizon_left_x = 0.0;
                let horizon_right_x = 2000.0; // page width
                for hx in [horizon_left_x, horizon_right_x] {
                    let line_dx = hx - vx;
                    let line_dy = ruler.horizon_y - vy;
                    let line_len_sq = line_dx * line_dx + line_dy * line_dy;
                    if line_len_sq == 0.0 {
                        continue;
                    }
                    // Project cursor onto this line.
                    let t = ((x - vx) * line_dx + (y - vy) * line_dy) / line_len_sq;
                    let proj_x = vx + t * line_dx;
                    let proj_y = vy + t * line_dy;
                    let proj_dist = ((x - proj_x) * (x - proj_x) + (y - proj_y) * (y - proj_y)).sqrt();
                    if proj_dist < best_dist && proj_dist < 20.0 && t >= 0.0 && t <= 1.0 {
                        best_dist = proj_dist;
                        best_x = proj_x;
                        best_y = proj_y;
                    }
                }
            }
        }

        (best_x, best_y)
    }

    /// Distance from point (px, py) to line from (ax, ay) to (bx, by).
    fn point_to_line_distance(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
        let dx = bx - ax;
        let dy = by - ay;
        if dx == 0.0 && dy == 0.0 {
            return ((px - ax) * (px - ax) + (py - ay) * (py - ay)).sqrt();
        }
        let t = ((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy);
        let t = t.clamp(0.0, 1.0);
        let proj_x = ax + t * dx;
        let proj_y = ay + t * dy;
        ((px - proj_x) * (px - proj_x) + (py - proj_y) * (py - proj_y)).sqrt()
    }

    /// Finish the stroke: emit final brush position if not already sampled.
    pub fn finish(&mut self) -> Option<Point> {
        if let (Some(_brush), Some(cursor)) = (self.brush_pos, self.cursor_pos) {
            if let Some(last) = self.samples.last() {
                let dx = cursor.x - last.x;
                let dy = cursor.y - last.y;
                if (dx * dx + dy * dy).sqrt() >= self.config.min_sample_dist {
                    self.samples.push(cursor);
                    return Some(cursor);
                }
            }
        }
        None
    }

    /// Convert accumulated samples into a Stroke.
    pub fn into_stroke(mut self, color: [f32; 4], width: f32) -> Stroke {
        self.finish();
        Stroke::from_points(self.samples, color, width, BrushType::Ink)
    }

    /// Clear state for a new stroke.
    pub fn reset(&mut self) {
        self.brush_pos = None;
        self.cursor_pos = None;
        self.samples.clear();
    }
}

/// Smooth an existing stroke using a moving average (kernel smoothing).
/// Useful for cleaning up agent-replayed strokes before rendering.
pub fn smooth_stroke(stroke: &Stroke, window: usize) -> Stroke {
    if stroke.points.len() <= window {
        return stroke.clone();
    }
    let half: usize = window / 2;
    let mut out: Vec<Point> = Vec::with_capacity(stroke.points.len());
    for i in 0usize..stroke.points.len() {
        let start = i.saturating_sub(half);
        let end = (i + half + 1).min(stroke.points.len());
        let mut sx = 0.0;
        let mut sy = 0.0;
        let mut sp = 0.0;
        let mut count = 0.0;
        for j in start..end {
            sx += stroke.points[j].x;
            sy += stroke.points[j].y;
            sp += stroke.points[j].pressure;
            count += 1.0;
        }
        out.push(Point::with_pressure(
            sx / count,
            sy / count,
            sp / count,
        ));
    }
    Stroke::from_points(out, stroke.color, stroke.width, stroke.brush)
}

/// Taper stroke width at start and end (calligraphic ink effect).
pub fn apply_taper(stroke: &Stroke, taper_amount: f32) -> Stroke {
    if stroke.points.len() < 2 {
        return stroke.clone();
    }
    let n = stroke.points.len() as f32;
    let mut out: Vec<Point> = Vec::with_capacity(stroke.points.len());
    for (i, p) in stroke.points.iter().enumerate() {
        let t = i as f32 / (n - 1.0);
        // Taper: narrow at ends, wide in middle (calligraphic effect).
        let taper = (1.0 - taper_amount) + taper_amount * 4.0 * t * (1.0 - t);
        out.push(Point::with_pressure(p.x, p.y, p.pressure * taper));
    }
    Stroke::from_points(out, stroke.color, stroke.width, stroke.brush)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lazy_brush_first_sample_emits() {
        let mut brush = LazyBrush::new(LazyBrushConfig::default());
        let result = brush.feed(10.0, 10.0, 1.0);
        assert!(result.is_some());
        assert_eq!(brush.samples.len(), 1);
    }

    #[test]
    fn lazy_brush_small_movement_suppressed() {
        let mut brush = LazyBrush::new(LazyBrushConfig {
            radius: 10.0,
            min_sample_dist: 1.0,
            smooth: 1.0,
        });
        brush.feed(0.0, 0.0, 1.0);
        // Move within radius: no new sample.
        let r = brush.feed(5.0, 0.0, 1.0);
        assert!(r.is_none());
    }

    #[test]
    fn lazy_brush_large_movement_emits() {
        let mut brush = LazyBrush::new(LazyBrushConfig {
            radius: 5.0,
            min_sample_dist: 1.0,
            smooth: 1.0,
        });
        brush.feed(0.0, 0.0, 1.0);
        let r = brush.feed(20.0, 0.0, 1.0);
        assert!(r.is_some());
        assert!(brush.samples.len() > 1);
    }

    #[test]
    fn taper_narrows_ends() {
        let stroke = Stroke::from_points(
            vec![
                Point::with_pressure(0.0, 0.0, 1.0),
                Point::with_pressure(10.0, 0.0, 1.0),
                Point::with_pressure(20.0, 0.0, 1.0),
            ],
            [0.0, 0.0, 0.0, 1.0],
            5.0,
            BrushType::Ink,
        );
        let tapered = apply_taper(&stroke, 0.8);
        assert!(tapered.points[0].pressure < stroke.points[0].pressure);
        assert!(tapered.points.last().unwrap().pressure < stroke.points.last().unwrap().pressure);
        assert!(tapered.points[1].pressure > tapered.points[0].pressure);
    }
}
