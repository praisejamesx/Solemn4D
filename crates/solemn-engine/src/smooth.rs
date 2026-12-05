//! Lazy brush / stroke smoothing.
//!
//! The Drawing-Algorithm approach buffers raw pointer samples and computes
//! a "lazy" brush position: the brush only moves when the cursor gets far
//! enough from it, producing clean, intentional strokes instead of jittery
//! mouse input. This is the core math that makes AI-agent mouse replay
//! produce artist-quality line art.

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
    pub fn feed(&mut self, x: f32, y: f32, pressure: f32) -> Option<Point> {
        self.cursor_pos = Some(Point::with_pressure(x, y, pressure));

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
