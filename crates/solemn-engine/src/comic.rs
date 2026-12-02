//! Comic-domain primitives: pages, panels, bubbles, sound effects, layers, gradients, transforms.
//! These are deliberately plain data so they can be serialized into the
//! project format, sent over MCP, or rendered by any frontend.

use serde::{Deserialize, Serialize};

// ────────────────────────────────────────────────────────────────────
// Transform
// ────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Transform {
    pub x: f32,
    pub y: f32,
    pub scale_x: f32,
    pub scale_y: f32,
    pub rotation: f32, // degrees
}

impl Transform {
    pub fn new(x: f32, y: f32) -> Self {
        Self {
            x,
            y,
            scale_x: 1.0,
            scale_y: 1.0,
            rotation: 0.0,
        }
    }
}

// ────────────────────────────────────────────────────────────────────
// Gradient
// ────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Gradient {
    None,
    Linear {
        angle: f32, // degrees
        stops: Vec<GradientStop>,
    },
    Radial {
        center_x: f32,
        center_y: f32,
        radius: f32,
        stops: Vec<GradientStop>,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GradientStop {
    pub offset: f32, // 0.0 .. 1.0
    pub color: [f32; 4], // RGBA
}

impl Default for Gradient {
    fn default() -> Self {
        Gradient::None
    }
}

// ────────────────────────────────────────────────────────────────────
// Panel
// ────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Panel {
    pub id: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub border: f32,
    pub border_color: [f32; 4],
    pub fill_color: [f32; 4],
    pub gradient: Gradient,
    pub transform: Transform,
    pub visible: bool,
    pub locked: bool,
}

impl Panel {
    pub fn new(id: impl Into<String>, x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            id: id.into(),
            x,
            y,
            width,
            height,
            border: 2.5,
            border_color: [0.0, 0.94, 1.0, 1.0], // cyan
            fill_color: [0.043, 0.043, 0.071, 1.0], // dark panel fill
            gradient: Gradient::None,
            transform: Transform::new(x, y),
            visible: true,
            locked: false,
        }
    }

}
// ────────────────────────────────────────────────────────────────────
// Bubble
// ────────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum BubbleShape {
    Round,
    Shout,
    Whisper,
    Thought,
}

impl Default for BubbleShape {
    fn default() -> Self {
        BubbleShape::Round
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Bubble {
    pub id: String,
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub shape: BubbleShape,
    pub tail_x: f32,
    pub tail_y: f32,
    pub border_color: [f32; 4],
    pub fill_color: [f32; 4],
    pub text_color: [f32; 4],
    pub gradient: Gradient,
    pub transform: Transform,
    pub visible: bool,
    pub locked: bool,
}

impl Bubble {
    pub fn new(id: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            x: 24.0,
            y: 24.0,
            width: 220.0,
            height: 96.0,
            shape: BubbleShape::Round,
            tail_x: 48.0,
            tail_y: 120.0,
            border_color: [0.0, 0.94, 1.0, 1.0], // cyan
            fill_color: [0.043, 0.043, 0.071, 1.0],
            text_color: [0.824, 0.894, 0.933, 1.0],
            gradient: Gradient::None,
            transform: Transform::new(24.0, 24.0),
            visible: true,
            locked: false,
        }
    }

}
// ────────────────────────────────────────────────────────────────────
// SoundEffect
// ────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SoundEffect {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub scale: f32,
    pub rotation: f32,
    pub style: String,
    pub color: [f32; 4],
    pub visible: bool,
    pub locked: bool,
}

impl SoundEffect {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            x: 0.0,
            y: 0.0,
            scale: 1.0,
            rotation: 0.0,
            style: "spiky".to_string(),
            color: [1.0, 0.0, 0.67, 1.0], // magenta/red
            visible: true,
            locked: false,
        }
    }
}

// ────────────────────────────────────────────────────────────────────
// Layer
// ────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Layer {
    pub id: String,
    pub name: String,
    pub visible: bool,
    pub locked: bool,
    pub opacity: f32,
}

impl Layer {
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            visible: true,
            locked: false,
            opacity: 1.0,
        }
    }
}

impl Default for Layer {
    fn default() -> Self {
        Self {
            id: "layer-1".to_string(),
            name: "Layer 1".to_string(),
            visible: true,
            locked: false,
            opacity: 1.0,
        }
    }
}

// ────────────────────────────────────────────────────────────────────
// Page
// ────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Page {
    pub width: f32,
    pub height: f32,
    pub panels: Vec<Panel>,
    pub bubbles: Vec<Bubble>,
    pub sound_effects: Vec<SoundEffect>,
    pub layers: Vec<Layer>,
    pub active_layer: Option<String>,
}

impl Page {
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            width,
            height,
            panels: Vec::new(),
            bubbles: Vec::new(),
            sound_effects: Vec::new(),
            layers: vec![Layer::new("layer-1", "Layer 1")],
            active_layer: Some("layer-1".to_string()),
        }
    }

    pub fn find_panel_mut(&mut self, id: &str) -> Option<&mut Panel> {
        self.panels.iter_mut().find(|p| p.id == id)
    }

    pub fn find_bubble_mut(&mut self, id: &str) -> Option<&mut Bubble> {
        self.bubbles.iter_mut().find(|b| b.id == id)
    }

    pub fn find_panel(&self, id: &str) -> Option<&Panel> {
        self.panels.iter().find(|p| p.id == id)
    }

    pub fn find_bubble(&self, id: &str) -> Option<&Bubble> {
        self.bubbles.iter().find(|b| b.id == id)
    }

    /// Render the comic page to SVG: panels, balloons, tails, and lettering.
    pub fn to_svg(&self, width: f32, height: f32, background: &str) -> String {
        let mut svg = String::new();
        svg.push_str(&format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\">",
            w = width,
            h = height,
        ));
        svg.push_str(&format!(
            "<rect width=\"100%\" height=\"100%\" fill=\"{bg}\"/>",
            bg = background,
        ));

        // ── Layers group ──
        svg.push_str("<g id=\"layers\">");

        for layer in &self.layers {
            if !layer.visible {
                continue;
            }
            svg.push_str(&format!(
                "<g id=\"{}\" opacity=\"{:.2}\">",
                layer.id, layer.opacity
            ));

            // ── Panels ──
            for panel in &self.panels {
                if !panel.visible || panel.locked {
                    continue;
                }
                let fill = format!(
                    "#{:02x}{:02x}{:02x}",
                    (panel.fill_color[0] * 255.0) as u8,
                    (panel.fill_color[1] * 255.0) as u8,
                    (panel.fill_color[2] * 255.0) as u8,
                );
                let stroke = format!(
                    "#{:02x}{:02x}{:02x}",
                    (panel.border_color[0] * 255.0) as u8,
                    (panel.border_color[1] * 255.0) as u8,
                    (panel.border_color[2] * 255.0) as u8,
                );
                svg.push_str(&format!(
                    "<rect x=\"{x:.2}\" y=\"{y:.2}\" width=\"{w:.2}\" height=\"{h:.2}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"{b:.2}\" transform=\"translate({tx:.2},{ty:.2}) scale({sx:.2},{sy:.2}) rotate({r:.1})\"/>",
                    x = panel.x,
                    y = panel.y,
                    w = panel.width,
                    h = panel.height,
                    fill = fill,
                    stroke = stroke,
                    b = panel.border,
                    tx = panel.transform.x,
                    ty = panel.transform.y,
                    sx = panel.transform.scale_x,
                    sy = panel.transform.scale_y,
                    r = panel.transform.rotation,
                ));
            }

            // ── Bubbles ──
            for bubble in &self.bubbles {
                if !bubble.visible || bubble.locked {
                    continue;
                }
                let rx = bubble.width * 0.5;
                let ry = bubble.height * 0.5;
                let cx = bubble.x + rx;
                let cy = bubble.y + ry;

                let fill = format!(
                    "#{:02x}{:02x}{:02x}",
                    (bubble.fill_color[0] * 255.0) as u8,
                    (bubble.fill_color[1] * 255.0) as u8,
                    (bubble.fill_color[2] * 255.0) as u8,
                );
                let stroke = format!(
                    "#{:02x}{:02x}{:02x}",
                    (bubble.border_color[0] * 255.0) as u8,
                    (bubble.border_color[1] * 255.0) as u8,
                    (bubble.border_color[2] * 255.0) as u8,
                );
                let text_fill = format!(
                    "#{:02x}{:02x}{:02x}",
                    (bubble.text_color[0] * 255.0) as u8,
                    (bubble.text_color[1] * 255.0) as u8,
                    (bubble.text_color[2] * 255.0) as u8,
                );

                match bubble.shape {
                    BubbleShape::Shout => {
                        let mut points = Vec::with_capacity(24);
                        for i in 0..24 {
                            let angle =
                                i as f32 * std::f32::consts::TAU / 24.0;
                            let radius = if i % 2 == 0 { 1.0 } else { 1.14 };
                            points.push(format!(
                                "{:.2},{:.2}",
                                cx + rx * radius * angle.cos(),
                                cy + ry * radius * angle.sin()
                            ));
                        }
                        svg.push_str(&format!(
                            "<polygon points=\"{points}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"2.5\"/>",
                            points = points.join(" "),
                            fill = fill,
                            stroke = stroke,
                        ));
                    }
                    BubbleShape::Whisper => {
                        svg.push_str(&format!(
                            "<ellipse cx=\"{cx:.2}\" cy=\"{cy:.2}\" rx=\"{rx:.2}\" ry=\"{ry:.2}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"1.25\" stroke-dasharray=\"6 4\"/>",
                            cx = cx,
                            cy = cy,
                            rx = rx,
                            ry = ry,
                            fill = fill,
                            stroke = stroke,
                        ));
                    }
                    BubbleShape::Thought => {
                        svg.push_str(&format!(
                            "<ellipse cx=\"{cx:.2}\" cy=\"{cy:.2}\" rx=\"{rx:.2}\" ry=\"{ry:.2}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"1.5\"/>",
                            cx = cx,
                            cy = cy,
                            rx = rx,
                            ry = ry,
                            fill = fill,
                            stroke = stroke,
                        ));
                        for i in 0..3 {
                            let t = i as f32;
                            svg.push_str(&format!(
                                "<circle cx=\"{x:.2}\" cy=\"{y:.2}\" r=\"{r:.2}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"1.2\"/>",
                                x = bubble.x + rx * 0.35 + t * 14.0,
                                y = bubble.y + bubble.height + 8.0 + t * 10.0,
                                r = 6.0 - t * 1.2,
                                fill = fill,
                                stroke = stroke,
                            ));
                        }
                    }
                    BubbleShape::Round => {
                        svg.push_str(&format!(
                            "<ellipse cx=\"{cx:.2}\" cy=\"{cy:.2}\" rx=\"{rx:.2}\" ry=\"{ry:.2}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"2\"/>",
                            cx = cx,
                            cy = cy,
                            rx = rx,
                            ry = ry,
                            fill = fill,
                            stroke = stroke,
                        ));
                    }
                }

                if bubble.shape != BubbleShape::Thought {
                    svg.push_str(&format!(
                        "<line x1=\"{x1:.2}\" y1=\"{y1:.2}\" x2=\"{x2:.2}\" y2=\"{y2:.2}\" stroke=\"{stroke}\" stroke-width=\"2\" stroke-linecap=\"round\"/>",
                        x1 = cx,
                        y1 = cy + ry,
                        x2 = bubble.tail_x,
                        y2 = bubble.tail_y,
                        stroke = stroke,
                    ));
                }

                let lines = wrap_text(&bubble.text, 22);
                let line_height = 18.0;
                let start_y = cy - (lines.len().saturating_sub(1) as f32 * line_height) * 0.5;
                for (i, line) in lines.iter().enumerate() {
                    svg.push_str(&format!(
                        "<text x=\"{cx:.2}\" y=\"{y:.2}\" fill=\"{text_fill}\" font-family=\"monospace\" font-size=\"14\" text-anchor=\"middle\">{line}</text>",
                        cx = cx,
                        y = start_y + i as f32 * line_height + 5.0,
                        text_fill = text_fill,
                        line = escape_xml(line),
                    ));
                }
            }

            // ── Sound Effects ──
            for sfx in &self.sound_effects {
                if !sfx.visible || sfx.locked {
                    continue;
                }
                let size = 28.0 * sfx.scale.max(0.25);
                let sfx_fill = format!(
                    "#{:02x}{:02x}{:02x}",
                    (sfx.color[0] * 255.0) as u8,
                    (sfx.color[1] * 255.0) as u8,
                    (sfx.color[2] * 255.0) as u8,
                );
                svg.push_str(&format!(
                    "<text x=\"{x:.2}\" y=\"{y:.2}\" fill=\"{sfx_fill}\" font-family=\"monospace\" font-size=\"{size:.1}\" font-weight=\"bold\" transform=\"rotate({r:.1} {x:.2} {y:.2})\">{text}</text>",
                    x = sfx.x,
                    y = sfx.y,
                    sfx_fill = sfx_fill,
                    size = size,
                    r = sfx.rotation,
                    text = escape_xml(&sfx.text),
                ));
            }

            svg.push_str("</g>"); // layer group
        }

        svg.push_str("</g>"); // layers group
        svg.push_str("</svg>");
        svg
    }
}

fn escape_xml(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn wrap_text(input: &str, max_chars: usize) -> Vec<String> {
    let mut lines = Vec::new();

    for raw in input.split('\n') {
        let mut current = String::new();
        for word in raw.split_whitespace() {
            if current.is_empty() {
                current.push_str(word);
            } else if current.len() + 1 + word.len() <= max_chars {
                current.push(' ');
                current.push_str(word);
            } else {
                lines.push(current);
                current = word.to_string();
            }
        }
        lines.push(current);
    }

    if lines.is_empty() {
        lines.push(String::new());
    }

    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_svg_contains_panels_and_bubbles() {
        let mut page = Page::new(1080.0, 720.0);
        page.panels
            .push(Panel::new("panel-1", 24.0, 24.0, 500.0, 320.0));

        let mut bubble = Bubble::new("bubble-1", "HELLO, SYBIL");
        bubble.text = "HELLO, SYBIL".to_string();
        page.bubbles.push(bubble);
        page.sound_effects.push(SoundEffect::new("BANG"));

        let svg = page.to_svg(1080.0, 720.0, "#070b10");

        assert!(svg.starts_with("<svg"));
        assert!(svg.contains("<rect"));
        assert!(svg.contains("<ellipse"));
        assert!(svg.contains("HELLO, SYBIL"));
        assert!(svg.contains("BANG"));
        assert!(svg.ends_with("</svg>"));
    }
}