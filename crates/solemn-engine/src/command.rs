//! Command layer: a single, model-facing vocabulary for driving the document.
//!
//! Every command is a JSON object with a `tool` name and an `arguments` map.
//! The egui app applies commands on the main thread, and the in-app MCP server
//! forwards agent requests through the same dispatcher.

use anyhow::{anyhow, Result};
use serde_json::{json, Value};

use crate::character::{CharacterColorRole, CharacterModel, CharacterPose, PoseStroke, ViewType};
use crate::comic::{
    BlendMode, BubbleShape, EffectLines, Panel, PerspectiveKind, PerspectiveRuler, ShapeItem,
    RasterImage, ShapeKind, Screentone, TextItem, Transform, INK, PAPER, RED,
};
use crate::document::{AgentStroke, Document};
use crate::form::{CameraRig, CharacterDna, FigureSpec, LightRig, PoseTargets, Proportions, Style, V3};
use crate::font::FontContext;
use crate::render_png::render_page_aa;
use crate::stroke::{BrushTip, BrushType, Point, Stroke};
use crate::{smooth, vectorize};
use image::imageops;

// ────────────────────────────────────────────────────────────────────
// Tool catalogue
// ────────────────────────────────────────────────────────────────────

pub fn tool_definitions() -> Value {
    json!([
        tool("get_scene", "Return the full page as JSON (layers, strokes, panels, bubbles, SFX, text).", json!({})),
        tool("describe_scene", "Return a compact, vision-free description of visible marks, their page-coordinate bounds, layer order, and bounding-box overlaps.", json!({
            "max_elements": {"type": "integer", "default": 120, "minimum": 1, "maximum": 400},
            "include_hidden": {"type": "boolean", "default": false}
        })),
        tool("draw_stroke", "Draw a freehand stroke from a list of points. Supports per-point pressure for variable line weight. Points can be [x, y] arrays or {x, y, pressure, tilt_x, tilt_y, rotation, velocity} objects. Taper thins both stroke ends.", json!({
            "points": {"type": "array", "description": "Array of [x, y] pairs or point objects with pressure/tilt/velocity", "items": {}},
            "pressure": {"type": "array", "description": "Optional per-point pressure 0..1, same length as points"},
            "width": {"type": "number", "default": 3},
            "taper": {"type": "boolean", "default": true, "description": "Thin both ends of the stroke (hairline start/end)"},
            "brush": {"type": "string", "enum": ["ink", "pencil", "marker", "airbrush", "gpen", "mapping"]},
            "erase": {"type": "boolean"},
            "layer": {"type": "string"}
        })),
        tool("draw_hatching", "Fill a rectangular region with parallel hatch lines at a given angle and spacing. Combinable cross-hatch by calling twice with different angles.", json!({
            "x": {"type": "number", "description": "Region left X"},
            "y": {"type": "number", "description": "Region top Y"},
            "w": {"type": "number", "description": "Region width"},
            "h": {"type": "number", "description": "Region height"},
            "angle": {"type": "number", "default": 45, "description": "Hatch line angle in degrees"},
            "spacing": {"type": "number", "default": 8, "description": "Distance between hatch lines in page pixels"},
            "width": {"type": "number", "default": 1.0},
            "color": {"type": "array"},
            "layer": {"type": "string"}
        })),
        tool("draw_speed_lines", "Draw speed/impact lines radiating from a centre point into a rectangular region. Used for impact, impact frames, and motion emphasis in comics.", json!({
            "cx": {"type": "number", "description": "Radiation centre X"},
            "cy": {"type": "number", "description": "Radiation centre Y"},
            "x": {"type": "number", "description": "Region left X"},
            "y": {"type": "number", "description": "Region top Y"},
            "w": {"type": "number", "description": "Region width"},
            "h": {"type": "number", "description": "Region height"},
            "count": {"type": "number", "default": 12, "description": "Number of radiating lines"},
            "width": {"type": "number", "default": 1.0},
            "color": {"type": "array"},
            "layer": {"type": "string"}
        })),
        tool("draw_bezier", "Draw a cubic Bezier curve from p0 to p3 with control points p1 and p2. Produces a smooth variable-width stroke.", json!({
            "p0": {"type": "array", "description": "Start point [x, y]", "items": {"type": "number"}},
            "p1": {"type": "array", "description": "First control point [x, y]", "items": {"type": "number"}},
            "p2": {"type": "array", "description": "Second control point [x, y]", "items": {"type": "number"}},
            "p3": {"type": "array", "description": "End point [x, y]", "items": {"type": "number"}},
            "width": {"type": "number", "default": 1.0},
            "color": {"type": "array"},
            "brush": {"type": "string", "enum": ["ink", "pencil", "marker", "airbrush", "gpen", "mapping"]},
            "taper": {"type": "boolean", "default": true},
            "layer": {"type": "string"}
        })),
        tool("draw_composition", "Compile a drawing-kernel composition into pressure-tapered vector strokes. Ops include stroke, line, polyline, bezier, ellipse, arc, hatch, stipple, burst, skeleton and figure. This is the primary tool for authored figure/comic art.", json!({
            "ops": {"type": "array", "description": "Composition ops; see kernel.rs. Example: {\"op\":\"figure\",\"x\":100,\"y\":80,\"height\":420,\"pose\":\"hero\"}", "items": {"type": "object"}},
            "layer": {"type": "string", "description": "Existing layer id or a new layer name"},
            "clear": {"type": "boolean", "description": "Clear the target layer before compiling"}
        })),
        tool("construction_head", "Draw a Loomis head construction scaffold from a center point and scale. Emits cranium ball, center line, brow/eye/nose/mouth/chin lines, five eye-width ticks, and jaw wedge — all anchored and constrained so the whole head moves as one unit when center or scale changes. No hardcoded pixels.", json!({
            "cx": {"type": "number", "description": "Head center X in page pixels"},
            "cy": {"type": "number", "description": "Head center Y in page pixels"},
            "scale": {"type": "number", "default": 120, "description": "Overall head scale (approx. head radius in pixels)"},
            "at": {"type": "string", "description": "Optional anchor name to lock the head centre onto (e.g. fig_hc)"},
            "scale_from": {"type": "string", "enum": ["figure"], "description": "Derive scale/position from figure_skeleton's fig_head_top/fig_chin so a face composes onto a body"},
            "color": {"type": "array", "description": "Construction line RGBA 0..1", "items": {"type": "number"}},
            "width": {"type": "number", "default": 1.0, "description": "Line width"},
            "layer": {"type": "string", "description": "Existing layer id or a new layer name"},
            "clear": {"type": "boolean", "description": "Clear the target layer before drawing"}
        })),
        tool("head_shape", "Draw a clean ink head silhouette (egg-shaped skull tapering to a rounded chin, with ears and neck root) locked to a construction_head's anchors.", json!({
            "head": {"type": "string", "default": "hc", "description": "Head anchor name from construction_head"},
            "ears": {"type": "boolean", "default": true},
            "cx": {"type": "number"}, "cy": {"type": "number"}, "scale": {"type": "number"},
            "color": {"type": "array"}, "width": {"type": "number", "default": 1.4},
            "layer": {"type": "string"}, "clear": {"type": "boolean"}
        })),
        tool("face_features", "Draw facial features (eyes with iris/pupil, brows, nose, mouth, ears, neck) locked to a construction_head's anchors. Auto-locks to the head position and scale.", json!({
            "head": {"type": "string", "default": "hc", "description": "Head anchor name from construction_head"},
            "cx": {"type": "number", "description": "Fallback head center X if no head anchor exists"},
            "cy": {"type": "number", "description": "Fallback head center Y"},
            "scale": {"type": "number", "description": "Fallback scale"},
            "base_only": {"type": "boolean", "default": false, "description": "Draw only nose/ears/neck (skip eyes, brows, mouth) so face_expression can own them"},
            "color": {"type": "array"}, "width": {"type": "number", "default": 1.0},
            "layer": {"type": "string"}, "clear": {"type": "boolean"}
        })),
        tool("face_expression", "Redraw eyes, eyebrows and mouth for an emotion preset (neutral, happy, angry, sad, surprised). Locked to the head's facial landmark anchors.", json!({
            "head": {"type": "string", "default": "hc", "description": "Head anchor name from construction_head"},
            "emotion": {"type": "string", "enum": ["neutral", "happy", "angry", "sad", "surprised"], "default": "neutral"},
            "color": {"type": "array"}, "width": {"type": "number", "default": 1.2},
            "layer": {"type": "string"}, "clear": {"type": "boolean"}
        })),
        tool("face_eyes", "Draw just the eyes for a head, in an emotion preset. Locked to the head's eye anchors.", json!({
            "head": {"type": "string", "default": "hc", "description": "Head anchor name from construction_head"},
            "emotion": {"type": "string", "enum": ["neutral", "happy", "angry", "sad", "surprised"], "default": "neutral"},
            "color": {"type": "array"}, "width": {"type": "number", "default": 1.2},
            "layer": {"type": "string"}, "clear": {"type": "boolean"}
        })),
        tool("face_brows", "Draw just the eyebrows for a head, in an emotion preset.", json!({
            "head": {"type": "string", "default": "hc", "description": "Head anchor name from construction_head"},
            "emotion": {"type": "string", "enum": ["neutral", "happy", "angry", "sad", "surprised"], "default": "neutral"},
            "color": {"type": "array"}, "width": {"type": "number", "default": 1.5},
            "layer": {"type": "string"}, "clear": {"type": "boolean"}
        })),
        tool("face_nose", "Draw just the nose wedge for a head, locked to its nose anchor.", json!({
            "head": {"type": "string", "default": "hc", "description": "Head anchor name from construction_head"},
            "color": {"type": "array"}, "width": {"type": "number", "default": 1.1},
            "layer": {"type": "string"}, "clear": {"type": "boolean"}
        })),
        tool("face_mouth", "Draw just the mouth for a head, in an emotion preset.", json!({
            "head": {"type": "string", "default": "hc", "description": "Head anchor name from construction_head"},
            "emotion": {"type": "string", "enum": ["neutral", "happy", "angry", "sad", "surprised"], "default": "neutral"},
            "color": {"type": "array"}, "width": {"type": "number", "default": 1.3},
            "layer": {"type": "string"}, "clear": {"type": "boolean"}
        })),
        tool("hair", "Draw a styled hair silhouette around a head (short, long, spiky, afro, ponytail, bangs). Auto-locks to the head position and scale.", json!({
            "head": {"type": "string", "default": "hc", "description": "Head anchor name"},
            "style": {"type": "string", "enum": ["short", "long", "spiky", "afro", "ponytail", "bangs"], "default": "short"},
            "cx": {"type": "number"}, "cy": {"type": "number"}, "scale": {"type": "number"},
            "color": {"type": "array"}, "width": {"type": "number", "default": 1.0},
            "layer": {"type": "string"}, "clear": {"type": "boolean"}
        })),
        tool("figure_skeleton", "Draw an 8-head proportion figure construction skeleton (head oval, neck, shoulder line, spine, hips, arms to wrist, legs to feet) from a top point and total height. Emits named fig_* anchors that figure_torso/arm/leg lock onto.", json!({
            "cx": {"type": "number", "description": "Center X of the figure"},
            "cy": {"type": "number", "description": "Top-of-head Y position"},
            "height": {"type": "number", "default": 480, "description": "Total figure height in pixels (top of head to feet)"},
            "pose": {"type": "string", "default": "stand"},
            "color": {"type": "array"}, "width": {"type": "number", "default": 1.0},
            "layer": {"type": "string"}, "clear": {"type": "boolean"}
        })),
        tool("render_parametric_figure", "Render a shaded camera-projected figure from pose targets, proportions, lighting, and style values into a raster layer. Pose vectors use world units; limb joints are solved by IK.", json!({
            "layer": {"type": "string", "default": "FIGURE"},
            "hair_length": {"type": "number", "default": 1.0, "minimum": 0.4, "maximum": 1.8},
            "proportions": {"type": "object", "properties": {
                "height": {"type": "number", "default": 7.6},
                "head_units": {"type": "number", "default": 7.0},
                "shoulder_x": {"type": "number", "default": 0.0},
                "hip_x": {"type": "number", "default": 0.0}
            }},
            "pose": {"type": "object", "description": "World-space [x,y,z] targets in head-height units", "properties": {
                "pelvis": {"type": "array", "items": {"type": "number"}},
                "torso_pitch_degrees": {"type": "number", "default": 0.0, "minimum": -65, "maximum": 65, "description": "Rotate ribcage, shoulders, neck, and attached costume around pelvis; positive leans toward page-right"},
                "hand_r": {"type": "array", "items": {"type": "number"}},
                "hand_l": {"type": "array", "items": {"type": "number"}},
                "foot_r": {"type": "array", "items": {"type": "number"}},
                "foot_l": {"type": "array", "items": {"type": "number"}},
                "spine_lean": {"type": "array", "items": {"type": "number"}},
                "pole_arm_r": {"type": "array", "items": {"type": "number"}},
                "pole_arm_l": {"type": "array", "items": {"type": "number"}},
                "pole_leg": {"type": "array", "items": {"type": "number"}},
                "head_shift": {"type": "array", "items": {"type": "number"}}
            }},
            "camera": {"type": "object", "properties": {
                "eye": {"type": "array", "items": {"type": "number"}},
                "target": {"type": "array", "items": {"type": "number"}},
                "focal": {"type": "number", "default": 1500.0},
                "margin": {"type": "number", "default": 0.06}
            }},
            "light": {"type": "object", "properties": {
                "direction": {"type": "array", "items": {"type": "number"}},
                "shadow_frac": {"type": "number", "default": 0.46},
                "core_frac": {"type": "number", "default": 0.18}
            }},
            "style": {"type": "object", "description": "Palette and three-value ramps; RGB values in 0..1", "properties": {
                "paper": {"type": "array", "items": {"type": "number"}},
                "ink": {"type": "array", "items": {"type": "number"}},
                "suit_base": {"type": "array", "items": {"type": "number"}},
                "suit_shadow": {"type": "array", "items": {"type": "number"}},
                "suit_core": {"type": "array", "items": {"type": "number"}},
                "skin_base": {"type": "array", "items": {"type": "number"}},
                "hair_base": {"type": "array", "items": {"type": "number"}},
                "accent_base": {"type": "array", "items": {"type": "number"}},
                "weight": {"type": "number", "default": 1.0}
            }}
        })),
        tool("costume_torso", "Dress the figure torso in clothing (shirt, jacket, dress, armor) locked to figure_skeleton / figure_torso anchors. Parametric, no hardcoded pixels.", json!({
            "style": {"type": "string", "enum": ["shirt", "jacket", "dress", "armor"], "default": "shirt"},
            "height": {"type": "number", "description": "Fallback figure height if skeleton anchors are absent"},
            "color": {"type": "array"}, "width": {"type": "number", "default": 1.6},
            "layer": {"type": "string"}, "clear": {"type": "boolean"}
        })),
        tool("env_horizon", "Draw a horizon line across the page, optionally with a mountain silhouette.", json!({
            "y": {"type": "number", "description": "Horizon Y in page pixels (default 62% of page height)"},
            "mountains": {"type": "boolean", "default": false},
            "color": {"type": "array"}, "width": {"type": "number", "default": 1.4},
            "layer": {"type": "string"}, "clear": {"type": "boolean"}
        })),
        tool("env_ground_plane", "Draw one-point-perspective ground: a horizon and converging rails/cross-lines toward a vanishing point.", json!({
            "y": {"type": "number", "description": "Horizon Y (default 62% of page height)"},
            "vp_x": {"type": "number", "description": "Vanishing-point X (default page centre)"},
            "lines": {"type": "number", "default": 9, "description": "Number of converging rails"},
            "color": {"type": "array"}, "width": {"type": "number", "default": 1.0},
            "layer": {"type": "string"}, "clear": {"type": "boolean"}
        })),
        tool("env_wall", "Draw a vertical wall segment between two page points, with optional baseboard/top line.", json!({
            "x1": {"type": "number", "description": "Wall start X in page pixels"},
            "y1": {"type": "number", "description": "Wall start Y in page pixels"},
            "x2": {"type": "number", "description": "Wall end X in page pixels"},
            "y2": {"type": "number", "description": "Wall end Y in page pixels"},
            "height": {"type": "number", "default": 240, "description": "Wall height in page pixels"},
            "color": {"type": "array"}, "width": {"type": "number", "default": 1.2},
            "layer": {"type": "string"}, "clear": {"type": "boolean"}
        })),
        tool("env_window", "Draw a window set in a wall: frame, sill, head and panes.", json!({
            "cx": {"type": "number", "description": "Window centre X in page pixels"},
            "cy": {"type": "number", "description": "Window centre Y in page pixels"},
            "width": {"type": "number", "default": 120, "description": "Window width in page pixels"},
            "height": {"type": "number", "default": 100, "description": "Window height in page pixels"},
            "color": {"type": "array"}, "width": {"type": "number", "default": 1.0},
            "layer": {"type": "string"}, "clear": {"type": "boolean"}
        })),
        tool("env_door", "Draw a door set in a wall: frame and an arc indicating swing direction.", json!({
            "cx": {"type": "number", "description": "Door centre X in page pixels"},
            "cy": {"type": "number", "description": "Door centre Y in page pixels"},
            "width": {"type": "number", "default": 90, "description": "Door width in page pixels"},
            "height": {"type": "number", "default": 200, "description": "Door height in page pixels"},
            "swing": {"type": "string", "enum": ["left", "right"], "default": "right", "description": "Which side the door swings toward"},
            "color": {"type": "array"}, "width": {"type": "number", "default": 1.0},
            "layer": {"type": "string"}, "clear": {"type": "boolean"}
        })),
        tool("render_region", "Render a rectangular region of the page (optionally one layer) to PNG for fast sub-area iteration.", json!({
            "rect": {"type": "array", "description": "[x, y, w, h] region in page pixels", "items": {"type": "number"}},
            "layer": {"type": "string", "description": "Optional layer id or name to render alone"},
            "path": {"type": "string", "default": "export/region.png", "description": "Output PNG path"},
            "scale": {"type": "number", "default": 1.5, "description": "Render scale"},
            "color": {"type": "array", "description": "Background RGBA 0..1"}
        })),
        tool("agent_replay", "Replay a JSON command script [{tool, params}] against the live document — deterministic batch work and testing.", json!({
            "script": {"type": "array", "description": "Ordered list of {tool, params} command objects"},
            "stop_on_error": {"type": "boolean", "default": true, "description": "Halt on first failed command"}
        })),
        tool("compile_storyboard", "Page-level drawing compiler. Author comic pages as semantic data (layout, panels, actors, poses, backgrounds, balloons, SFX); the engine generates the editable artwork and returns rendered PNGs plus a structural critique. This is the primary tool for writing comics, not for placing hand-made art.", json!({
            "spec": {"type": "object", "description": "Storyboard spec. Call storyboard_schema first for the exact shape and vocabulary."},
            "file": {"type": "string", "description": "Path to a JSON spec file; used when `spec` is omitted"},
            "page": {"type": "number", "default": 1, "description": "1-based page to load into the live editor"},
            "render": {"type": "boolean", "default": true, "description": "Render every page to PNG"},
            "path": {"type": "string", "default": "export/storyboard", "description": "PNG prefix; pages are written as <path>-p1.png, <path>-p2.png, ..."},
            "scale": {"type": "number", "default": 1}
        })),
        tool("storyboard_schema", "Return the storyboard spec schema, vocabulary and a minimal example. Call this before authoring a spec so the JSON deserializes on the first try.", json!({})),
        tool("draw_line", "Draw a straight line.", json!({
            "x1": {"type": "number"}, "y1": {"type": "number"},
            "x2": {"type": "number"}, "y2": {"type": "number"},
            "color": {"type": "array"}, "width": {"type": "number", "default": 3}, "layer": {"type": "string"}
        })),
        tool("draw_rect", "Draw a rectangle (optionally filled).", json!({
            "x": {"type": "number"}, "y": {"type": "number"}, "w": {"type": "number"}, "h": {"type": "number"},
            "color": {"type": "array"}, "width": {"type": "number"}, "filled": {"type": "boolean"}, "fill": {"type": "array"}, "layer": {"type": "string"}
        })),
        tool("draw_ellipse", "Draw an ellipse (optionally filled).", json!({
            "x": {"type": "number"}, "y": {"type": "number"}, "w": {"type": "number"}, "h": {"type": "number"},
            "color": {"type": "array"}, "width": {"type": "number"}, "filled": {"type": "boolean"}, "fill": {"type": "array"}, "layer": {"type": "string"}
        })),
        tool("fill_polygon", "Fill a polygon region (hair, costume details, filled shapes).", json!({
            "points": {"type": "array", "description": "Array of [x, y] vertex pairs", "items": {"type": "array", "items": {"type": "number"}}},
            "color": {"type": "array", "description": "Stroke RGBA 0..1", "items": {"type": "number"}},
            "width": {"type": "number", "default": 2},
            "fill": {"type": "array", "description": "Fill RGBA 0..1", "items": {"type": "number"}},
            "layer": {"type": "string"}
        })),
        tool("paint_stroke", "Paint pixels directly into a layer's backing bitmap (raster layer).", json!({
            "points": {"type": "array", "description": "Array of [x, y] pairs", "items": {"type": "array", "items": {"type": "number"}}},
            "color": {"type": "array", "description": "RGBA 0..1 or 0..255", "items": {"type": "number"}},
            "width": {"type": "number", "default": 5},
            "layer": {"type": "string", "description": "Target layer id"}
        })),
        tool("set_layer_blend_mode", "Set a layer's blend mode (normal, multiply, screen, overlay, darken, lighten, color_dodge, color_burn).", json!({
            "id": {"type": "string"},
            "mode": {"type": "string", "enum": ["normal", "multiply", "screen", "overlay", "darken", "lighten", "color_dodge", "color_burn"]}
        })),
        tool("add_panel", "Add a comic panel rectangle.", json!({
            "x": {"type": "number"}, "y": {"type": "number"}, "w": {"type": "number"}, "h": {"type": "number"},
            "border": {"type": "number"}, "fill": {"type": "array"}
        })),
        tool("layout_panels", "Replace the page with a clean grid of panels. Use this first when structuring a page.", json!({
            "rows": {"type": "integer", "default": 2},
            "cols": {"type": "integer", "default": 2},
            "margin": {"type": "number", "default": 32},
            "gutter": {"type": "number", "default": 24}
        })),
        tool("add_bubble", "Add a speech balloon with text.", json!({
            "x": {"type": "number"}, "y": {"type": "number"}, "w": {"type": "number"}, "h": {"type": "number"},
            "text": {"type": "string"}, "shape": {"type": "string", "enum": ["round", "shout", "whisper", "thought", "caption"]}
        })),
        tool("add_sfx", "Add a hand-lettered sound effect.", json!({
            "x": {"type": "number"}, "y": {"type": "number"}, "text": {"type": "string"},
            "scale": {"type": "number"}, "rotation": {"type": "number"}, "color": {"type": "array"}
        })),
        tool("add_text", "Add free-standing text.", json!({
            "x": {"type": "number"}, "y": {"type": "number"}, "text": {"type": "string"},
            "size": {"type": "number"}, "color": {"type": "array"}
        })),
        tool("add_layer", "Add a new drawing layer and make it active.", json!({"name": {"type": "string"}})),
        tool("select_layer", "Set the active drawing layer.", json!({"id": {"type": "string"}})),
        tool("set_layer", "Update layer visibility, opacity, or name.", json!({
            "id": {"type": "string"}, "visible": {"type": "boolean"}, "opacity": {"type": "number"}, "name": {"type": "string"}
        })),
        tool("delete_layer", "Delete a layer (never the last one).", json!({"id": {"type": "string"}})),
        tool("clear_layer", "Erase all content on a layer.", json!({"id": {"type": "string"}})),
        tool("move_element", "Move a panel, bubble, SFX, or text by a delta.", json!({
            "kind": {"type": "string", "enum": ["panel", "bubble", "sfx", "text"]},
            "id": {"type": "string"}, "dx": {"type": "number"}, "dy": {"type": "number"}
        })),
        tool("set_element", "Edit fields on a panel, bubble, SFX, or text.", json!({
            "kind": {"type": "string", "enum": ["panel", "bubble", "sfx", "text"]},
            "id": {"type": "string"}, "fields": {"type": "object"}
        })),
        tool("delete_element", "Delete a panel, bubble, SFX, or text.", json!({
            "kind": {"type": "string", "enum": ["panel", "bubble", "sfx", "text"]}, "id": {"type": "string"}
        })),
        tool("set_page", "Resize the page or set its background.", json!({
            "width": {"type": "number"}, "height": {"type": "number"}, "background": {"type": "array"}
        })),
        tool("undo", "Undo the last edit.", json!({})),
        tool("redo", "Redo the last undone edit.", json!({})),
        tool("clear_page", "Remove every panel, bubble, SFX, text, and stroke.", json!({})),
        tool("export_svg", "Export the page to an SVG file.", json!({"path": {"type": "string"}})),
        tool("save_project", "Save the project JSON.", json!({"path": {"type": "string"}})),
        tool("load_project", "Load a project JSON file.", json!({"path": {"type": "string"}})),
        tool("load_demo", "Load the built-in demo comic page.", json!({})),
        tool("import_image", "Import an image file into the asset library and place an instance on the page.", json!({
            "path": {"type": "string", "description": "Path to a PNG/JPG image file"},
            "x": {"type": "number", "default": 100},
            "y": {"type": "number", "default": 100},
            "width": {"type": "number", "default": 0},
            "height": {"type": "number", "default": 0}
        })),
        tool("export_png", "Render the page to a PNG file.", json!({
            "path": {"type": "string", "default": "export/solemn4d.png"},
            "scale": {"type": "number", "default": 2}
        })),
        tool("ai_generate_panel", "Generate panel art from a prompt via the configured image endpoint and place it on the page.", json!({
            "prompt": {"type": "string", "description": "Image generation prompt"},
            "x": {"type": "number", "default": 100},
            "y": {"type": "number", "default": 100},
            "width": {"type": "number", "default": 400},
            "height": {"type": "number", "default": 300},
            "endpoint": {"type": "string", "description": "Optional image-generation service URL"}
        })),
        tool("add_perspective_ruler", "Add a 1/2/3-point perspective ruler with vanishing points for brush snapping.", json!({
            "vanishing_points": {"type": "array", "description": "Array of [x, y] vanishing point pairs", "items": {"type": "array", "items": {"type": "number"}}},
            "horizon_y": {"type": "number", "default": 360},
            "color": {"type": "array", "default": [0.86, 0.15, 0.15, 0.5]}
        })),
        tool("add_screentone", "Add a halftone screentone pattern over a rectangular area.", json!({
            "x": {"type": "number"}, "y": {"type": "number"}, "w": {"type": "number"}, "h": {"type": "number"},
            "lines_per_inch": {"type": "number", "default": 60},
            "density": {"type": "number", "default": 0.5, "description": "0..1 dot density"},
            "angle": {"type": "number", "default": 45, "description": "degrees"},
            "color": {"type": "array", "default": [0.07, 0.09, 0.12, 1]}
        })),
        tool("add_effect_lines", "Add manga speed/impact lines radiating from a center point.", json!({
            "cx": {"type": "number"}, "cy": {"type": "number"}, "radius": {"type": "number", "default": 200},
            "count": {"type": "number", "default": 12}, "width": {"type": "number", "default": 2},
            "color": {"type": "array", "default": [0.86, 0.15, 0.15, 1]}
        })),
        tool("cut_panel", "Slice an existing panel into two by a line (gutter-aware).", json!({
            "panel_id": {"type": "string"}, "x1": {"type": "number"}, "y1": {"type": "number"},
            "x2": {"type": "number"}, "y2": {"type": "number"}, "gutter": {"type": "number", "default": 4}
        })),
        tool("image_to_path", "Convert a raster image file to vector path strokes (Drawing-Algorithm approach). Returns one stroke per connected contour, ready for draw_stroke/replay.", json!({
            "path": {"type": "string", "description": "Path to a PNG/JPG image file"},
            "threshold": {"type": "number", "default": 128, "description": "0..255, pixels darker than this become ink"},
            "epsilon": {"type": "number", "default": 2.0, "description": "RDP simplification tolerance in pixels"},
            "samples_per_segment": {"type": "number", "default": 4, "description": "Catmull-Rom samples per segment"},
            "layer": {"type": "string", "description": "Target layer id"}
        })),
        tool("lazy_brush_stroke", "Draw a stroke using lazy brush smoothing (mouse-trained). Filters jitter from raw pointer samples into clean artist-quality line art.", json!({
            "points": {"type": "array", "description": "Array of [x, y] pairs (raw pointer samples)", "items": {"type": "array", "items": {"type": "number"}}},
            "color": {"type": "array", "default": [0.07, 0.09, 0.12, 1], "description": "Stroke color RGBA 0..1"},
            "width": {"type": "number", "default": 4},
            "radius": {"type": "number", "default": 12, "description": "Lazy brush radius in pixels"},
            "smooth": {"type": "number", "default": 0.6, "description": "0..1 smoothing factor"},
            "layer": {"type": "string", "description": "Target layer id"}
        })),
        tool("replay_path", "Replay a list of path points as a committed stroke (agent draws from path instructions generated by image_to_path).", json!({
            "points": {"type": "array", "description": "Array of [x, y] pairs", "items": {"type": "array", "items": {"type": "number"}}},
            "color": {"type": "array", "default": [0.07, 0.09, 0.12, 1], "description": "Stroke color RGBA 0..1"},
            "width": {"type": "number", "default": 2},
            "layer": {"type": "string", "description": "Target layer id"}
        })),
        tool("create_character", "Create a character model sheet with proportions and palette for cross-panel consistency.", json!({
            "id": {"type": "string", "description": "Character ID (e.g. spider-man, batman)"},
            "name": {"type": "string", "description": "Display name"},
            "height": {"type": "number", "default": 180, "description": "Reference height in page units"}
        })),
        tool("add_character_pose", "Add a pre-built pose to a character's pose library.", json!({
            "character_id": {"type": "string", "description": "Character ID"},
            "pose_id": {"type": "string", "description": "Pose ID (e.g. standing, fighting, sitting)"},
            "pose_name": {"type": "string", "description": "Display name"},
            "x": {"type": "number", "default": 100},
            "y": {"type": "number", "default": 100},
            "scale": {"type": "number", "default": 1.0},
            "strokes": {"type": "array", "description": "Local pose marks with stable palette roles", "items": {"type": "object"}}
        })),
        tool("set_character_color", "Change one semantic palette role and recolor every placed stroke assigned to that role.", json!({
            "character_id": {"type": "string"},
            "role": {"type": "string", "enum": ["skin", "hair", "eyes", "costume_primary", "costume_secondary", "costume_accent"]},
            "color": {"type": "array", "description": "RGBA components in 0..1", "items": {"type": "number"}}
        })),
        tool("place_character", "Place a character from its model sheet onto the page at a given position and scale.", json!({
            "character_id": {"type": "string", "description": "Character ID"},
            "pose_id": {"type": "string", "description": "Pose ID to use (optional, defaults to first pose)"},
            "x": {"type": "number", "default": 100},
            "y": {"type": "number", "default": 100},
            "scale": {"type": "number", "default": 1.0},
            "layer": {"type": "string", "description": "Target layer id"}
        })),
        tool("agent_begin_session", "Begin a live, watchable agent drawing session. Strokes sent next appear progressively on the canvas with a drawing cursor; finish with agent_end_session.", json!({
            "session": {"type": "string", "description": "Agent session ID"},
            "color": {"type": "array", "default": [0.86, 0.15, 0.15, 1], "description": "Agent stroke color RGBA 0..1"}
        })),
        tool("agent_draw_stroke", "Draw one stroke in a live agent session. Send commit=false so the canvas reveals it progressively; agent_end_session commits the batch to the page.", json!({
            "session": {"type": "string", "description": "Agent session ID"},
            "points": {"type": "array", "description": "Array of [x, y] pairs", "items": {"type": "array", "items": {"type": "number"}}},
            "color": {"type": "array", "default": [0.86, 0.15, 0.15, 1], "description": "Agent stroke color RGBA 0..1"},
            "width": {"type": "number", "default": 6},
            "commit": {"type": "boolean", "default": true, "description": "true = commit immediately; false = keep live and animate stroke-by-stroke"}
        })),
        tool("agent_end_session", "End the current live agent drawing session.", json!({
            "session": {"type": "string", "description": "Agent session ID"},
            "commit_all": {"type": "boolean", "default": true, "description": "Commit all remaining live strokes to the document"}
        })),
        tool("layout_3panel_row", "Replace page with 3 horizontal panels (manga tier layout).", json!({
            "margin": {"type": "number", "default": 32},
            "gutter": {"type": "number", "default": 24}
        })),
        tool("layout_4panel_grid", "Replace page with 2x2 grid panels.", json!({
            "margin": {"type": "number", "default": 32},
            "gutter": {"type": "number", "default": 24}
        })),
        tool("layout_6panel_grid", "Replace page with 3x2 grid panels.", json!({
            "margin": {"type": "number", "default": 32},
            "gutter": {"type": "number", "default": 24}
        })),
        tool("layout_splash", "Replace page with single full-page splash panel.", json!({
            "margin": {"type": "number", "default": 32}
        })),
        tool("figure_torso", "Add torso volume (ribcage/pelvis curves) locked to figure_skeleton anchors.", json!({
            "cx": {"type": "number", "default": 540}, "cy": {"type": "number", "default": 360},
            "height": {"type": "number", "default": 480},
            "color": {"type": "array"}, "width": {"type": "number", "default": 1.0},
            "layer": {"type": "string"}, "clear": {"type": "boolean"}
        })),
        tool("figure_arm", "Add arm volume (upper arm + forearm + hand block) locked to skeleton anchors.", json!({
            "side": {"type": "string", "enum": ["l", "r"], "default": "l", "description": "Left or right arm"},
            "cx": {"type": "number", "default": 540}, "cy": {"type": "number", "default": 360},
            "height": {"type": "number", "default": 480},
            "color": {"type": "array"}, "width": {"type": "number", "default": 1.0},
            "layer": {"type": "string"}, "clear": {"type": "boolean"}
        })),
        tool("figure_leg", "Add leg volume (thigh + shin + foot) locked to skeleton anchors.", json!({
            "side": {"type": "string", "enum": ["l", "r"], "default": "l", "description": "Left or right leg"},
            "cx": {"type": "number", "default": 540}, "cy": {"type": "number", "default": 360},
            "height": {"type": "number", "default": 480},
            "color": {"type": "array"}, "width": {"type": "number", "default": 1.0},
            "layer": {"type": "string"}, "clear": {"type": "boolean"}
        })),
        tool("reference_underlay", "Load an image as a dimmed underlay layer for tracing anatomy references.", json!({
            "path": {"type": "string", "description": "Path to a PNG/JPG image file"},
            "x": {"type": "number", "default": 0, "description": "Placement X"},
            "y": {"type": "number", "default": 0, "description": "Placement Y"},
            "width": {"type": "number", "default": 0, "description": "Width in pixels (0 = natural)"},
            "height": {"type": "number", "default": 0, "description": "Height in pixels (0 = natural)"},
            "opacity": {"type": "number", "default": 0.25, "description": "0..1, dimmed for tracing"},
            "layer": {"type": "string", "default": "REFERENCE", "description": "Target layer name"}
        })),
        tool("measure_distance", "Measure pixel distance between two anchors.", json!({
            "a": {"type": "string", "description": "First anchor name"},
            "b": {"type": "string", "description": "Second anchor name"}
        })),
        tool("measure_angle", "Measure angle in degrees between two lines defined by anchors.", json!({
            "a1": {"type": "string"}, "a2": {"type": "string"},
            "b1": {"type": "string"}, "b2": {"type": "string"}
        })),
        tool("check_proportion", "Check a region against a drawing canon (head, figure_8head, five_eye).", json!({
            "region": {"type": "string", "enum": ["head", "figure_8head", "five_eye"]},
            "head_top": {"type": "string", "description": "Anchor name for head top"},
            "head_bottom": {"type": "string", "description": "Anchor name for chin"},
            "eye_l": {"type": "string", "description": "Left eye anchor (for five_eye)"},
            "eye_r": {"type": "string", "description": "Right eye anchor (for five_eye)"},
            "nose": {"type": "string", "description": "Nose anchor"},
            "mouth": {"type": "string", "description": "Mouth anchor"}
        })),
        tool("critique_head", "Automated head proportion critique vs Loomis/anime canon.", json!({
            "head": {"type": "string", "description": "Head anchor name (from construction_head)"},
            "tolerance": {"type": "number", "default": 0.05, "description": "Allowed deviation fraction"}
        })),
        tool("critique_figure", "Automated figure proportion critique vs 8-head canon.", json!({
            "skeleton": {"type": "string", "description": "Skeleton root anchor name"},
            "tolerance": {"type": "number", "default": 0.05}
        })),
        tool("snapshot", "Save a named snapshot of the current document state for undo/rollback.", json!({
            "name": {"type": "string", "description": "Snapshot name"}
        })),
        tool("transform", "Move, scale, or rotate a set of anchor-referenced elements.", json!({
            "anchors": {"type": "array", "description": "Anchor names to transform", "items": {"type": "string"}},
            "dx": {"type": "number", "default": 0},
            "dy": {"type": "number", "default": 0},
            "scale": {"type": "number", "default": 1.0},
            "rotation": {"type": "number", "default": 0.0, "description": "degrees around center of anchors"}
        })),
    ])
}

fn tool(name: &str, description: &str, input_schema: Value) -> Value {
    json!({
        "name": name,
        "description": description,
        "inputSchema": {
            "type": "object",
            "properties": input_schema,
            "additionalProperties": false
        }
    })
}

// ────────────────────────────────────────────────────────────────────
// Dispatch
// ────────────────────────────────────────────────────────────────────

/// Apply a command and return a `{ ok, result | error }` envelope.
pub fn dispatch(doc: &mut Document, name: &str, args: &Value) -> Value {
    match apply(doc, name, args) {
        Ok(result) => json!({ "ok": true, "result": result }),
        Err(err) => json!({ "ok": false, "result": Value::Null, "error": err.to_string() }),
    }
}

pub fn apply(doc: &mut Document, name: &str, args: &Value) -> Result<Value> {
    match name {
        "get_scene" => Ok(scene_json(doc)),
        "describe_scene" => {
            let max_elements = args
                .get("max_elements")
                .and_then(Value::as_u64)
                .unwrap_or(120)
                .clamp(1, 400) as usize;
            let include_hidden = args
                .get("include_hidden")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            Ok(describe_scene(doc, max_elements, include_hidden))
        }

        "draw_stroke" => {
            let mut points = parse_points(args.get("points"))?;
            if points.len() < 2 {
                return Err(anyhow!("draw_stroke needs at least two points"));
            }
            let color = arg_color(args, "color", arg_color(args, "colour", INK));
            let width = arg_f(args, "width", 3.0).max(0.25);
            let taper = args.get("taper").and_then(|v| v.as_bool()).unwrap_or(true);
            let brush = brush_from(args.get("brush").and_then(|v| v.as_str()));
            let tip = match args.get("tip").and_then(|v| v.as_str()) {
                Some("round") => BrushTip::Round,
                Some("flat") => BrushTip::Flat { aspect: arg_f(args, "aspect", 4.0) },
                Some("chisel") => BrushTip::Chisel { angle: arg_f(args, "angle", 0.0) },
                Some("textured") => BrushTip::Textured { grain: arg_f(args, "grain", 0.5) },
                _ => BrushTip::Round,
            };
            let opacity = arg_f(args, "opacity", 1.0).clamp(0.0, 1.0);
            // Optional per-point pressure array overrides the pressure embedded
            // in point objects; enables variable line weight from a script.
            if let Some(pressures) = args.get("pressure").and_then(|v| v.as_array()) {
                for (i, p) in points.iter_mut().enumerate() {
                    if i < pressures.len() {
                        if let Some(pr) = pressures[i].as_f64() {
                            p.pressure = pr.clamp(0.0, 1.0) as f32;
                        }
                    }
                }
            }
            let mut stroke = Stroke::from_points(std::mem::take(&mut points), color, width, brush);
            stroke.tip = tip;
            stroke.opacity = opacity;
            stroke.taper = if taper { 1.0 } else { 0.0 };
            stroke.erase = args.get("erase").and_then(|v| v.as_bool()).unwrap_or(false);
            if stroke.erase {
                stroke.color = PAPER;
            }
            if let Some(layer) = ensure_layer(doc, args) {
                doc.begin_undo();
                if let Some(l) = doc.page.layers.iter_mut().find(|l| l.id == layer) {
                    l.strokes.push(stroke);
                }
            } else {
                doc.add_stroke(stroke);
            }
            Ok(json!({ "ok": true, "layer": doc.page.active_layer, "total": doc.page.total_items() }))
        }

        "draw_hatching" => {
            let layer_id = match args.get("layer").and_then(|v| v.as_str()) {
                Some(_) => ensure_layer(doc, args)
                    .ok_or_else(|| anyhow!("could not resolve target layer"))?,
                None => doc
                    .page
                    .active_layer
                    .clone()
                    .unwrap_or_else(|| doc.add_layer(None)),
            };
            let x = arg_f(args, "x", 0.0);
            let y = arg_f(args, "y", 0.0);
            let w = arg_f(args, "w", 100.0);
            let h = arg_f(args, "h", 100.0);
            let angle_deg = arg_f(args, "angle", 45.0);
            let spacing = arg_f(args, "spacing", 8.0).max(1.0);
            let width = arg_f(args, "width", 1.0).max(0.25);
            let color = arg_color(args, "color", INK);
            let clear = args.get("clear").and_then(|v| v.as_bool()).unwrap_or(false);

            let angle = angle_deg.to_radians();
            let dir = [angle.cos(), angle.sin()];
            let perp = [-dir[1], dir[0]];
            // Project region corners onto the perpendicular axis to find the
            // range of hatch lines.
            let corners = [
                [x, y], [x + w, y], [x, y + h], [x + w, y + h],
            ];
            let mut min_p = f32::INFINITY;
            let mut max_p = f32::NEG_INFINITY;
            for c in &corners {
                let p = c[0] * perp[0] + c[1] * perp[1];
                min_p = min_p.min(p);
                max_p = max_p.max(p);
            }
            let mut ops: Vec<Value> = Vec::new();
            let mut n_lines = 0;
            let mut t = min_p;
            while t <= max_p {
                // Line start = point on perpendicular axis + offset along dir
                let start = [t * perp[0] - 1000.0 * dir[0], t * perp[1] - 1000.0 * dir[1]];
                let end = [t * perp[0] + 1000.0 * dir[0], t * perp[1] + 1000.0 * dir[1]];
                // Clip to region bounds: keep only the segment inside [x,x+w]x[y,y+h].
                let mut segs = clip_segment_to_rect(start, end, x, y, x + w, y + h);
                for (s, e) in segs {
                    ops.push(json!({
                        "op": "line_ref",
                        "from": s,
                        "to": e,
                        "color": color,
                        "width": width,
                        "brush": "ink",
                        "taper": false,
                    }));
                    n_lines += 1;
                }
                t += spacing;
            }

            let strokes = crate::kernel::compile_value(&json!({"ops": ops}))?;
            doc.begin_undo();
            if let Some(layer) = doc.page.layers.iter_mut().find(|l| l.id == layer_id) {
                if clear {
                    layer.strokes.clear();
                }
                layer.strokes.extend(strokes);
                Ok(json!({"ok": true, "layer": layer_id, "strokes": n_lines}))
            } else {
                Err(anyhow!("could not resolve target layer"))
            }
        }

        "draw_speed_lines" => {
            let layer_id = match args.get("layer").and_then(|v| v.as_str()) {
                Some(_) => ensure_layer(doc, args)
                    .ok_or_else(|| anyhow!("could not resolve target layer"))?,
                None => doc
                    .page
                    .active_layer
                    .clone()
                    .unwrap_or_else(|| doc.add_layer(None)),
            };
            let cx = arg_f(args, "cx", 0.0);
            let cy = arg_f(args, "cy", 0.0);
            let x = arg_f(args, "x", 0.0);
            let y = arg_f(args, "y", 0.0);
            let w = arg_f(args, "w", 100.0);
            let h = arg_f(args, "h", 100.0);
            let count = arg_f(args, "count", 12.0).max(1.0) as usize;
            let width = arg_f(args, "width", 1.0).max(0.25);
            let color = arg_color(args, "color", INK);
            let clear = args.get("clear").and_then(|v| v.as_bool()).unwrap_or(false);

            let mut ops: Vec<Value> = Vec::new();
            for i in 0..count {
                let a = i as f32 / count as f32 * std::f32::consts::TAU;
                let dir = [a.cos(), a.sin()];
                // Cast a ray from centre into the region, find intersection with rect.
                let mut best_t = f32::INFINITY;
                // Intersect with each of 4 rect edges.
                // Left edge x=x0: cx + t*dx = x0 -> t = (x0-cx)/dx
                for (edge_x0, edge_y0, edge_x1, edge_y1) in [
                    (x, y, x + w, y),       // top
                    (x + w, y, x + w, y + h), // right
                    (x, y + h, x + w, y + h), // bottom
                    (x, y, x, y + h),       // left
                ] {
                    let ex = edge_x1 - edge_x0;
                    let ey = edge_y1 - edge_y0;
                    let denom = dir[0] * ey - dir[1] * ex;
                    if denom.abs() < 1e-6 { continue; }
                    let t_edge = ((edge_x0 - cx) * ey - (edge_y0 - cy) * ex) / denom;
                    let u_edge = ((edge_x0 - cx) * dir[1] - (edge_y0 - cy) * dir[0]) / denom;
                    if t_edge > 0.0 && u_edge >= 0.0 && u_edge <= 1.0 {
                        best_t = best_t.min(t_edge);
                    }
                }
                if best_t.is_infinite() || best_t <= 0.0 { continue; }
                let end = [cx + best_t * dir[0], cy + best_t * dir[1]];
                // Shorten slightly so lines don't touch the centre point exactly.
                let start = [cx + dir[0] * 4.0, cy + dir[1] * 4.0];
                ops.push(json!({
                    "op": "line_ref",
                    "from": start,
                    "to": end,
                    "color": color,
                    "width": width,
                    "brush": "ink",
                    "taper": true,
                }));
            }

            let strokes = crate::kernel::compile_value(&json!({"ops": ops}))?;
            doc.begin_undo();
            if let Some(layer) = doc.page.layers.iter_mut().find(|l| l.id == layer_id) {
                if clear {
                    layer.strokes.clear();
                }
                layer.strokes.extend(strokes);
                Ok(json!({"ok": true, "layer": layer_id, "strokes": ops.len()}))
            } else {
                Err(anyhow!("could not resolve target layer"))
            }
        }

        "draw_bezier" => {
            let layer_id = match args.get("layer").and_then(|v| v.as_str()) {
                Some(_) => ensure_layer(doc, args)
                    .ok_or_else(|| anyhow!("could not resolve target layer"))?,
                None => doc
                    .page
                    .active_layer
                    .clone()
                    .unwrap_or_else(|| doc.add_layer(None)),
            };
            let p0: [f32; 2] = args.get("p0").and_then(|v| v.as_array())
                .and_then(|a| Some([a[0].as_f64()? as f32, a[1].as_f64()? as f32]))
                .ok_or_else(|| anyhow!("draw_bezier needs p0 [x, y]"))?;
            let p1: [f32; 2] = args.get("p1").and_then(|v| v.as_array())
                .and_then(|a| Some([a[0].as_f64()? as f32, a[1].as_f64()? as f32]))
                .ok_or_else(|| anyhow!("draw_bezier needs p1 [x, y]"))?;
            let p2: [f32; 2] = args.get("p2").and_then(|v| v.as_array())
                .and_then(|a| Some([a[0].as_f64()? as f32, a[1].as_f64()? as f32]))
                .ok_or_else(|| anyhow!("draw_bezier needs p2 [x, y]"))?;
            let p3: [f32; 2] = args.get("p3").and_then(|v| v.as_array())
                .and_then(|a| Some([a[0].as_f64()? as f32, a[1].as_f64()? as f32]))
                .ok_or_else(|| anyhow!("draw_bezier needs p3 [x, y]"))?;
            let width = arg_f(args, "width", 1.0).max(0.25);
            let color = arg_color(args, "color", INK);
            let brush = brush_from(args.get("brush").and_then(|v| v.as_str()));
            let taper = args.get("taper").and_then(|v| v.as_bool()).unwrap_or(true);
            let clear = args.get("clear").and_then(|v| v.as_bool()).unwrap_or(false);

            let ops = json!({
                "ops": [{
                    "op": "bezier",
                    "p0": p0,
                    "p1": p1,
                    "p2": p2,
                    "p3": p3,
                    "color": color,
                    "width": width,
                    "brush": brush.label(),
                    "taper": taper
                }]
            });
            let strokes = crate::kernel::compile_value(&ops)?;
            doc.begin_undo();
            if let Some(layer) = doc.page.layers.iter_mut().find(|l| l.id == layer_id) {
                if clear {
                    layer.strokes.clear();
                }
                layer.strokes.extend(strokes);
                Ok(json!({"ok": true, "layer": layer_id, "strokes": 1}))
            } else {
                Err(anyhow!("could not resolve target layer"))
            }
        }

        "draw_composition" => {
            let strokes = crate::kernel::compile_value(args)?;
            let layer_id = match args.get("layer").and_then(|v| v.as_str()) {
                Some(_) => ensure_layer(doc, args)
                    .ok_or_else(|| anyhow!("could not resolve target layer"))?,
                None => doc
                    .page
                    .active_layer
                    .clone()
                    .unwrap_or_else(|| doc.add_layer(None)),
            };
            doc.begin_undo();
            let clear = args.get("clear").and_then(|v| v.as_bool()).unwrap_or(false);
            if let Some(layer) = doc.page.layers.iter_mut().find(|l| l.id == layer_id) {
                if clear {
                    layer.strokes.clear();
                }
                let count = strokes.len();
                layer.strokes.extend(strokes);
                Ok(json!({ "ok": true, "layer": layer_id, "strokes": count }))
            } else {
                Err(anyhow!("could not resolve target layer"))
            }
        }

        "construction_head" => {
            let layer_id = match args.get("layer").and_then(|v| v.as_str()) {
                Some(_) => ensure_layer(doc, args)
                    .ok_or_else(|| anyhow!("could not resolve target layer"))?,
                None => doc
                    .page
                    .active_layer
                    .clone()
                    .unwrap_or_else(|| doc.add_layer(None)),
            };
            let mut cx = arg_f(args, "cx", 540.0);
            let mut cy = arg_f(args, "cy", 360.0);
            let mut scale = arg_f(args, "scale", 120.0);
            // Optional: lock the head onto an existing anchor, and/or derive its
            // scale from a figure skeleton so head + body compose cleanly.
            if let Some(name) = args.get("at").and_then(|v| v.as_str()) {
                if let Some(p) = anchor_at(doc, name) {
                    cx = p[0];
                    cy = p[1];
                }
            }
            if args.get("scale_from").and_then(|v| v.as_str()) == Some("figure") {
                if let (Some(t), Some(c)) =
                    (anchor_at(doc, "fig_head_top"), anchor_at(doc, "fig_chin"))
                {
                    let hh = (c[1] - t[1]).abs();
                    if hh > 1.0 {
                        scale = hh / 1.77;
                        if args.get("at").and_then(|v| v.as_str()).is_none() {
                            cx = (t[0] + c[0]) * 0.5;
                            cy = t[1] + 0.72 * scale;
                        }
                    }
                }
            }
            let color = arg_color(args, "color", [0.2, 0.3, 0.4, 1.0]);
            let width = arg_f(args, "width", 1.0);
            let clear = args.get("clear").and_then(|v| v.as_bool()).unwrap_or(false);

            let r = scale * 0.72;
            let w = scale * 0.5;
            let chin_dy = scale * 1.05;
            let hair_y = cy - scale * 0.5;
            let brow_y = cy + scale * 0.03;
            let eye_y = cy + scale * 0.20;
            let nose_y = cy + scale * 0.61;
            let mouth_y = cy + scale * 0.83;
            let chin_y = cy + chin_dy;
            let eye_w = scale * 0.18;
            let left_temple = cx - scale * 0.45;

            let mut ops: Vec<Value> = Vec::new();
            ops.push(json!({"op":"anchor","name":"hc","at":[cx, cy]}));
            ops.push(json!({"op":"circle_ref","center":"hc","radius":r,"color":color,"width":width,"brush":"ink"}));
            ops.push(json!({"op":"anchor","name":"chin","rel":{"anchor":"hc","dx":0.0,"dy":chin_dy}}));
            ops.push(json!({"op":"constraint","name":"cx_chin","a":"hc","b":"chin","relation":"same_x"}));
            ops.push(json!({"op":"line_ref","from":"hc","to":"chin","color":color,"width":width,"brush":"ink","taper":false}));
            ops.push(json!({"op":"line_ref","from":[cx-w, hair_y],"to":[cx+w, hair_y],"color":color,"width":width,"brush":"ink","taper":false}));
            ops.push(json!({"op":"line_ref","from":[cx-w, brow_y],"to":[cx+w, brow_y],"color":color,"width":width,"brush":"ink","taper":false}));
            ops.push(json!({"op":"line_ref","from":[cx-w, eye_y],"to":[cx+w, eye_y],"color":color,"width":width,"brush":"ink","taper":false}));
            ops.push(json!({"op":"line_ref","from":[cx-w, nose_y],"to":[cx+w, nose_y],"color":color,"width":width,"brush":"ink","taper":false}));
            ops.push(json!({"op":"line_ref","from":[cx-w, mouth_y],"to":[cx+w, mouth_y],"color":color,"width":width,"brush":"ink","taper":false}));
            ops.push(json!({"op":"line_ref","from":[cx-w, chin_y],"to":[cx+w, chin_y],"color":color,"width":width,"brush":"ink","taper":false}));
            // five eye-width ticks along the eye line
            for i in 0..5 {
                let tx = left_temple + eye_w * i as f32;
                ops.push(json!({"op":"line_ref","from":[tx, eye_y - scale*0.03],"to":[tx, eye_y + scale*0.03],"color":color,"width":width,"brush":"ink","taper":false}));
            }
            // jaw wedge: chin up to the temples at the brow line
            ops.push(json!({"op":"line_ref","from":"chin","to":[left_temple, brow_y],"color":color,"width":width,"brush":"ink","taper":false}));
            ops.push(json!({"op":"line_ref","from":"chin","to":[cx + scale * 0.45, brow_y],"color":color,"width":width,"brush":"ink","taper":false}));

            // ── Facial landmark anchors (for critique / downstream features) ──
            ops.push(json!({"op":"anchor","name":"head_top","at":[cx, cy - r]}));
            ops.push(json!({"op":"anchor","name":"brow_l","at":[cx - scale * 0.27, brow_y]}));
            ops.push(json!({"op":"anchor","name":"brow_r","at":[cx + scale * 0.27, brow_y]}));
            ops.push(json!({"op":"anchor","name":"eye_l","at":[cx - scale * 0.27, eye_y]}));
            ops.push(json!({"op":"anchor","name":"eye_r","at":[cx + scale * 0.27, eye_y]}));
            ops.push(json!({"op":"anchor","name":"nose","at":[cx, nose_y]}));
            ops.push(json!({"op":"anchor","name":"mouth","at":[cx, mouth_y]}));
            ops.push(json!({"op":"anchor","name":"ear_l","at":[cx - r, cy]}));
            ops.push(json!({"op":"anchor","name":"ear_r","at":[cx + r, cy]}));

            let ops_value = json!({"ops": seed_anchors(doc, ops)});
            let (strokes, anchor_table) = crate::kernel::compile_value_with_anchors(&ops_value)?;
            for (name, pos) in &anchor_table {
                doc.set_anchor(name, *pos);
            }
            doc.begin_undo();
            if let Some(layer) = doc.page.layers.iter_mut().find(|l| l.id == layer_id) {
                if clear {
                    layer.strokes.clear();
                }
                let count = strokes.len();
                layer.strokes.extend(strokes);
                Ok(json!({"ok": true, "layer": layer_id, "strokes": count}))
            } else {
                Err(anyhow!("could not resolve target layer"))
            }
        }

        "head_shape" => {
            let layer_id = match args.get("layer").and_then(|v| v.as_str()) {
                Some(_) => ensure_layer(doc, args)
                    .ok_or_else(|| anyhow!("could not resolve target layer"))?,
                None => doc
                    .page
                    .active_layer
                    .clone()
                    .unwrap_or_else(|| doc.add_layer(None)),
            };
            let head = arg_str(args, "head", "hc");
            let color = arg_color(args, "color", [0.06, 0.08, 0.11, 1.0]);
            let width = arg_f(args, "width", 1.4);
            let clear = args.get("clear").and_then(|v| v.as_bool()).unwrap_or(false);
            let ears = args.get("ears").and_then(|v| v.as_bool()).unwrap_or(true);

            let (cx, cy, scale) = if let Some(hc) = anchor_at(doc, &head) {
                let scale = match (anchor_at(doc, "head_top"), anchor_at(doc, "chin")) {
                    (Some(t), Some(c)) => ((c[1] - t[1]).abs() / 1.77).max(1.0),
                    _ => arg_f(args, "scale", 120.0),
                };
                (hc[0], hc[1], scale)
            } else {
                (
                    arg_f(args, "cx", 540.0),
                    arg_f(args, "cy", 360.0),
                    arg_f(args, "scale", 120.0),
                )
            };

            let top = cy - scale * 0.72;
            let chin_y = cy + scale * 1.05;
            let w = scale * 0.66;

            let mut ops: Vec<Value> = Vec::new();
            // Egg-shaped head: cranium wide at the temples, tapering to a
            // rounded chin. Drawn as one smooth closed contour.
            let pts = vec![
                [cx, top],
                [cx + w * 0.55, cy - scale * 0.58],
                [cx + w * 0.98, cy - scale * 0.10],
                [cx + w * 0.96, cy + scale * 0.32],
                [cx + w * 0.72, cy + scale * 0.68],
                [cx + w * 0.38, cy + scale * 0.94],
                [cx, chin_y],
                [cx - w * 0.38, cy + scale * 0.94],
                [cx - w * 0.72, cy + scale * 0.68],
                [cx - w * 0.96, cy + scale * 0.32],
                [cx - w * 0.98, cy - scale * 0.10],
                [cx - w * 0.55, cy - scale * 0.58],
                [cx, top],
            ];
            ops.push(json!({"op":"polyline","points":pts,"closed":false,
                "color":color,"width":width,"brush":"ink","taper":true,"smooth":true}));
            if ears {
                for s in [-1.0f32, 1.0f32] {
                    ops.push(json!({"op":"ellipse","center":[cx + s*w*0.98, cy + scale*0.08],
                        "radius":[scale*0.10, scale*0.18],"rotation":0.0,
                        "color":color,"width":width*0.9,"brush":"ink"}));
                }
            }

            let ops_value = json!({"ops": seed_anchors(doc, ops)});
            let (strokes, anchor_table) = crate::kernel::compile_value_with_anchors(&ops_value)?;
            for (name, pos) in &anchor_table {
                doc.set_anchor(name, *pos);
            }
            doc.begin_undo();
            if let Some(layer) = doc.page.layers.iter_mut().find(|l| l.id == layer_id) {
                if clear {
                    layer.strokes.clear();
                }
                let count = strokes.len();
                layer.strokes.extend(strokes);
                Ok(json!({"ok": true, "layer": layer_id, "strokes": count}))
            } else {
                Err(anyhow!("could not resolve target layer"))
            }
        }

        "face_features" => {
            let layer_id = match args.get("layer").and_then(|v| v.as_str()) {
                Some(_) => ensure_layer(doc, args)
                    .ok_or_else(|| anyhow!("could not resolve target layer"))?,
                None => doc
                    .page
                    .active_layer
                    .clone()
                    .unwrap_or_else(|| doc.add_layer(None)),
            };
            let head = arg_str(args, "head", "hc");
            let color = arg_color(args, "color", [0.2, 0.3, 0.4, 1.0]);
            let width = arg_f(args, "width", 1.0);
            let clear = args.get("clear").and_then(|v| v.as_bool()).unwrap_or(false);
            // When `base_only` is set, skip eyes/brows/mouth so a following
            // `face_expression` can own them without double-drawing.
            let base_only = args.get("base_only").and_then(|v| v.as_bool()).unwrap_or(false);

            // Auto-lock to the head: derive centre + scale from the head anchor
            // and its top/chin landmarks so features stay aligned with
            // construction_head regardless of where it was placed.
            let (cx, cy, scale) = if let Some(hc) = anchor_at(doc, &head) {
                let scale = match (anchor_at(doc, "head_top"), anchor_at(doc, "chin")) {
                    (Some(t), Some(c)) => ((c[1] - t[1]).abs() / 1.77).max(1.0),
                    _ => arg_f(args, "scale", 120.0),
                };
                (hc[0], hc[1], scale)
            } else {
                (
                    arg_f(args, "cx", 540.0),
                    arg_f(args, "cy", 360.0),
                    arg_f(args, "scale", 120.0),
                )
            };

            let brow_y = cy + scale * 0.03;
            let eye_y = cy + scale * 0.20;
            let nose_y = cy + scale * 0.61;
            let mouth_y = cy + scale * 0.83;
            let eye_w = scale * 0.16;
            let eye_h = scale * 0.07;

            let mut ops: Vec<Value> = Vec::new();

            // ── Chin anchor (needed for neck) ──
            ops.push(json!({"op":"anchor","name":"chin","rel":{"anchor":head,"dx":0.0,"dy":scale*1.05}}));
            ops.push(json!({"op":"constraint","name":"ff_chin_x","a":"chin","b":head,"relation":"same_x"}));

            // ── Eye anchors ──
            ops.push(json!({"op":"anchor","name":"eye_l","rel":{"anchor":head,"dx":-scale*0.28,"dy":scale*0.20}}));
            ops.push(json!({"op":"anchor","name":"eye_r","rel":{"anchor":head,"dx":scale*0.28,"dy":scale*0.20}}));
            ops.push(json!({"op":"anchor","name":"brow_l","rel":{"anchor":head,"dx":-scale*0.28,"dy":scale*0.03}}));
            ops.push(json!({"op":"anchor","name":"brow_r","rel":{"anchor":head,"dx":scale*0.28,"dy":scale*0.03}}));
            ops.push(json!({"op":"anchor","name":"nose","rel":{"anchor":head,"dx":0.0,"dy":scale*0.61}}));
            ops.push(json!({"op":"anchor","name":"mouth","rel":{"anchor":head,"dx":0.0,"dy":scale*0.83}}));
            ops.push(json!({"op":"anchor","name":"ear_l","rel":{"anchor":head,"dx":-scale*0.42,"dy":scale*0.30}}));
            ops.push(json!({"op":"anchor","name":"ear_r","rel":{"anchor":head,"dx":scale*0.42,"dy":scale*0.30}}));
            ops.push(json!({"op":"anchor","name":"neck_l","rel":{"anchor":"chin","dx":-scale*0.18,"dy":scale*0.45}}));
            ops.push(json!({"op":"anchor","name":"neck_r","rel":{"anchor":"chin","dx":scale*0.18,"dy":scale*0.45}}));

            // ── Constraints: keep features locked to head center ──
            ops.push(json!({"op":"constraint","name":"ff_eye_l_x","a":"eye_l","b":head,"relation":"same_x"}));
            ops.push(json!({"op":"constraint","name":"ff_eye_r_x","a":"eye_r","b":head,"relation":"same_x"}));
            ops.push(json!({"op":"constraint","name":"ff_nose_x","a":"nose","b":head,"relation":"same_x"}));
            ops.push(json!({"op":"constraint","name":"ff_mouth_x","a":"mouth","b":head,"relation":"same_x"}));

            let eh = eye_h;
            if !base_only {
            // ── Eyes: upper lash (thick), lower lid (thin), iris, pupil ──
            for (e, side) in [("eye_l", -1.0f32), ("eye_r", 1.0f32)] {
                let ex = cx + side * scale * 0.28;
                let ew = eye_w;
                // Upper lash — thick almond curve
                ops.push(json!({
                    "op":"stroke_ref",
                    "points":[
                        [ex - ew/2.0, eye_y],
                        [ex - ew/4.0, eye_y - eh/2.0 * 0.85],
                        [ex, eye_y - eh/2.0],
                        [ex + ew/4.0, eye_y - eh/2.0 * 0.85],
                        [ex + ew/2.0, eye_y]
                    ],
                    "color":color,"width":width*2.2,"brush":"ink","taper":true,"smooth":true
                }));
                // Lower lid — thin curve
                ops.push(json!({
                    "op":"stroke_ref",
                    "points":[
                        [ex - ew/2.0, eye_y],
                        [ex - ew/4.0, eye_y + eh/2.0 * 0.45],
                        [ex, eye_y + eh/2.0 * 0.45],
                        [ex + ew/4.0, eye_y + eh/2.0 * 0.45],
                        [ex + ew/2.0, eye_y]
                    ],
                    "color":color,"width":width*0.6,"brush":"ink","taper":true,"smooth":true
                }));
                // Iris
                ops.push(json!({"op":"circle_ref","center":e,"radius":eh*0.62,"color":color,"width":width*1.1,"brush":"ink"}));
                // Pupil
                ops.push(json!({"op":"circle_ref","center":e,"radius":eh*0.30,"color":[0.05,0.06,0.08,1.0],"width":width*0.9,"brush":"ink"}));
            }

            // ── Eyebrows ──
            for (e, side) in [("brow_l", -1.0f32), ("brow_r", 1.0f32)] {
                let ex = cx + side * scale * 0.28;
                let ew = eye_w * 1.4;
                ops.push(json!({
                    "op":"stroke_ref",
                    "points":[
                        [ex - ew/2.0, brow_y - eh*0.15],
                        [ex - ew/4.0, brow_y - eh*0.45],
                        [ex, brow_y - eh*0.25],
                        [ex + ew/4.0, brow_y - eh*0.45],
                        [ex + ew/2.0, brow_y - eh*0.15]
                    ],
                    "color":color,"width":width*1.4,"brush":"ink","taper":true,"smooth":true
                }));
            }

            // ── Nose ──
            ops.push(json!({
                "op":"line_ref","from":[cx - scale*0.04, nose_y],"to":[cx + scale*0.04, nose_y + scale*0.03],
                "color":color,"width":width*1.2,"brush":"ink","taper":false
            }));
            ops.push(json!({
                "op":"line_ref","from":[cx + scale*0.04, nose_y + scale*0.03],"to":[cx, nose_y + scale*0.09],
                "color":color,"width":width*1.0,"brush":"ink","taper":false
            }));

            // ── Mouth ──
            let mw = scale * 0.18;
            ops.push(json!({
                "op":"stroke_ref",
                "points":[
                    [cx - mw/2.0, mouth_y],
                    [cx - mw/4.0, mouth_y + scale*0.04],
                    [cx, mouth_y + scale*0.07],
                    [cx + mw/4.0, mouth_y + scale*0.04],
                    [cx + mw/2.0, mouth_y]
                ],
                "color":color,"width":width*1.3,"brush":"ink","taper":true,"smooth":true
            }));
            } // end !base_only

            // ── Ears ──
            for (e, side) in [("ear_l", -1.0f32), ("ear_r", 1.0f32)] {
                ops.push(json!({"op":"circle_ref","center":e,"radius":eh*0.55,"color":color,"width":width*1.0,"brush":"ink"}));
            }

            // ── Neck ──
            ops.push(json!({"op":"line_ref","from":"chin","to":"neck_l","color":color,"width":width*1.5,"brush":"ink","taper":false}));
            ops.push(json!({"op":"line_ref","from":"chin","to":"neck_r","color":color,"width":width*1.5,"brush":"ink","taper":false}));
            ops.push(json!({"op":"line_ref","from":"neck_l","to":"neck_r","color":color,"width":width*1.0,"brush":"ink","taper":false}));

            let ops_value = json!({"ops": seed_anchors(doc, ops)});
            let (strokes, anchor_table) = crate::kernel::compile_value_with_anchors(&ops_value)?;
            for (name, pos) in &anchor_table {
                doc.set_anchor(name, *pos);
            }
            doc.begin_undo();
            if let Some(layer) = doc.page.layers.iter_mut().find(|l| l.id == layer_id) {
                if clear {
                    layer.strokes.clear();
                }
                let count = strokes.len();
                layer.strokes.extend(strokes);
                Ok(json!({"ok": true, "layer": layer_id, "strokes": count}))
            } else {
                Err(anyhow!("could not resolve target layer"))
            }
        }

        "face_expression" => {
            let layer_id = match args.get("layer").and_then(|v| v.as_str()) {
                Some(_) => ensure_layer(doc, args)
                    .ok_or_else(|| anyhow!("could not resolve target layer"))?,
                None => doc
                    .page
                    .active_layer
                    .clone()
                    .unwrap_or_else(|| doc.add_layer(None)),
            };
            let head = arg_str(args, "head", "hc");
            let emotion = arg_str(args, "emotion", "neutral");
            let color = arg_color(args, "color", [0.06, 0.08, 0.11, 1.0]);
            let width = arg_f(args, "width", 1.2);
            let clear = args.get("clear").and_then(|v| v.as_bool()).unwrap_or(false);

            let (cx, cy, scale) = if let Some(hc) = anchor_at(doc, &head) {
                let scale = match (anchor_at(doc, "head_top"), anchor_at(doc, "chin")) {
                    (Some(t), Some(c)) => ((c[1] - t[1]).abs() / 1.77).max(1.0),
                    _ => arg_f(args, "scale", 120.0),
                };
                (hc[0], hc[1], scale)
            } else {
                (
                    arg_f(args, "cx", 540.0),
                    arg_f(args, "cy", 360.0),
                    arg_f(args, "scale", 120.0),
                )
            };

            let eye_y = anchor_at(doc, "eye_l").map(|p| p[1]).unwrap_or(cy + scale * 0.20);
            let brow_y = anchor_at(doc, "brow_l").map(|p| p[1]).unwrap_or(cy + scale * 0.03);
            let mouth_y = anchor_at(doc, "mouth").map(|p| p[1]).unwrap_or(cy + scale * 0.83);
            let eye_off = scale * 0.28;
            let ew = scale * 0.17;
            let eh = scale * 0.075;
            let mw = scale * 0.30;

            let mut ops: Vec<Value> = Vec::new();

            // ── Eyes (side-aware, emotion-driven) ──
            for side in [-1.0f32, 1.0f32] {
                let ex = cx + side * eye_off;
                let dir = -side; // direction toward the face centre
                let inner_x = ex + dir * ew / 2.0;
                let outer_x = ex - dir * ew / 2.0;
                match emotion.as_str() {
                    "happy" => {
                        ops.push(json!({"op":"stroke_ref","points":[
                            [outer_x, eye_y + eh*0.15],[ex, eye_y - eh*0.60],[inner_x, eye_y + eh*0.15]
                        ],"color":color,"width":width*2.2,"brush":"ink","taper":true,"smooth":true}));
                    }
                    "angry" => {
                        ops.push(json!({"op":"stroke_ref","points":[
                            [outer_x, eye_y - eh*0.15],[ex, eye_y - eh*0.02],[inner_x, eye_y + eh*0.20]
                        ],"color":color,"width":width*2.2,"brush":"ink","taper":true,"smooth":true}));
                        ops.push(json!({"op":"stroke_ref","points":[
                            [outer_x, eye_y + eh*0.22],[ex, eye_y + eh*0.30],[inner_x, eye_y + eh*0.20]
                        ],"color":color,"width":width*0.6,"brush":"ink","taper":true,"smooth":true}));
                        ops.push(json!({"op":"circle_ref","center":[ex, eye_y + eh*0.05],"radius":eh*0.45,"color":color,"width":width,"brush":"ink"}));
                    }
                    "sad" => {
                        ops.push(json!({"op":"stroke_ref","points":[
                            [inner_x, eye_y - eh*0.30],[ex, eye_y - eh*0.05],[outer_x, eye_y + eh*0.18]
                        ],"color":color,"width":width*2.2,"brush":"ink","taper":true,"smooth":true}));
                        ops.push(json!({"op":"stroke_ref","points":[
                            [inner_x, eye_y + eh*0.15],[ex, eye_y + eh*0.28],[outer_x, eye_y + eh*0.18]
                        ],"color":color,"width":width*0.6,"brush":"ink","taper":true,"smooth":true}));
                        ops.push(json!({"op":"circle_ref","center":[ex, eye_y],"radius":eh*0.55,"color":color,"width":width,"brush":"ink"}));
                    }
                    "surprised" => {
                        ops.push(json!({"op":"stroke_ref","points":[
                            [outer_x, eye_y],[ex, eye_y - eh*0.85],[inner_x, eye_y]
                        ],"color":color,"width":width*2.0,"brush":"ink","taper":true,"smooth":true}));
                        ops.push(json!({"op":"stroke_ref","points":[
                            [outer_x, eye_y],[ex, eye_y + eh*0.55],[inner_x, eye_y]
                        ],"color":color,"width":width*0.7,"brush":"ink","taper":true,"smooth":true}));
                        ops.push(json!({"op":"circle_ref","center":[ex, eye_y],"radius":eh*0.72,"color":color,"width":width*1.1,"brush":"ink"}));
                        ops.push(json!({"op":"circle_ref","center":[ex, eye_y],"radius":eh*0.34,"color":[0.05,0.06,0.08,1.0],"width":width,"brush":"ink"}));
                    }
                    _ => {
                        // neutral almond eye with iris + pupil
                        ops.push(json!({"op":"stroke_ref","points":[
                            [outer_x, eye_y],[ex - ew*0.25, eye_y - eh*0.55],[ex, eye_y - eh*0.62],
                            [ex + ew*0.25, eye_y - eh*0.55],[inner_x, eye_y]
                        ],"color":color,"width":width*2.2,"brush":"ink","taper":true,"smooth":true}));
                        ops.push(json!({"op":"stroke_ref","points":[
                            [outer_x, eye_y],[ex - ew*0.22, eye_y + eh*0.45],[ex, eye_y + eh*0.48],
                            [ex + ew*0.22, eye_y + eh*0.45],[inner_x, eye_y]
                        ],"color":color,"width":width*0.6,"brush":"ink","taper":true,"smooth":true}));
                        ops.push(json!({"op":"circle_ref","center":[ex, eye_y],"radius":eh*0.62,"color":color,"width":width*1.1,"brush":"ink"}));
                        ops.push(json!({"op":"circle_ref","center":[ex, eye_y],"radius":eh*0.30,"color":[0.05,0.06,0.08,1.0],"width":width*0.9,"brush":"ink"}));
                    }
                }
                // ── Eyebrow (side-aware) ──
                let brow_pts: Vec<[f32; 2]> = match emotion.as_str() {
                    "angry" => vec![[outer_x, brow_y - eh*0.20], [inner_x, brow_y + eh*0.40]],
                    "sad" => vec![[outer_x, brow_y + eh*0.18], [ex, brow_y - eh*0.10], [inner_x, brow_y - eh*0.40]],
                    "surprised" => vec![[outer_x, brow_y - eh*0.70], [inner_x, brow_y - eh*0.70]],
                    "happy" => vec![[outer_x, brow_y - eh*0.10], [ex, brow_y - eh*0.35], [inner_x, brow_y - eh*0.15]],
                    _ => vec![[outer_x, brow_y], [ex, brow_y - eh*0.35], [inner_x, brow_y]],
                };
                ops.push(json!({"op":"polyline","points":brow_pts,"color":color,"width":width*1.5,"brush":"ink"}));
            }

            // ── Mouth ──
            let my = mouth_y;
            match emotion.as_str() {
                "happy" => ops.push(json!({"op":"stroke_ref","points":[
                    [cx-mw/2.0, my-scale*0.02],[cx-mw/4.0, my+scale*0.10],[cx, my+scale*0.14],
                    [cx+mw/4.0, my+scale*0.10],[cx+mw/2.0, my-scale*0.02]
                ],"color":color,"width":width*1.5,"brush":"ink","taper":true,"smooth":true})),
                "sad" => ops.push(json!({"op":"stroke_ref","points":[
                    [cx-mw/2.0, my+scale*0.10],[cx-mw/4.0, my+scale*0.02],[cx, my-scale*0.06],
                    [cx+mw/4.0, my+scale*0.02],[cx+mw/2.0, my+scale*0.10]
                ],"color":color,"width":width*1.4,"brush":"ink","taper":true,"smooth":true})),
                "angry" => ops.push(json!({"op":"stroke_ref","points":[
                    [cx-mw/2.0, my+scale*0.03],[cx-mw/4.0, my],[cx, my+scale*0.03],
                    [cx+mw/4.0, my],[cx+mw/2.0, my+scale*0.03]
                ],"color":color,"width":width*1.6,"brush":"ink","taper":true,"smooth":true})),
                "surprised" => ops.push(json!({"op":"ellipse","center":[cx, my+scale*0.04],
                    "radius":[mw*0.38, scale*0.11],"rotation":0.0,"color":color,"width":width*1.4,"brush":"ink"})),
                _ => ops.push(json!({"op":"stroke_ref","points":[
                    [cx-mw/2.0, my],[cx-mw/4.0, my+scale*0.04],[cx, my+scale*0.06],
                    [cx+mw/4.0, my+scale*0.04],[cx+mw/2.0, my]
                ],"color":color,"width":width*1.3,"brush":"ink","taper":true,"smooth":true})),
            }

            let ops_value = json!({"ops": seed_anchors(doc, ops)});
            let (strokes, anchor_table) = crate::kernel::compile_value_with_anchors(&ops_value)?;
            for (name, pos) in &anchor_table {
                doc.set_anchor(name, *pos);
            }
            doc.begin_undo();
            if let Some(layer) = doc.page.layers.iter_mut().find(|l| l.id == layer_id) {
                if clear {
                    layer.strokes.clear();
                }
                let count = strokes.len();
                layer.strokes.extend(strokes);
                Ok(json!({"ok": true, "layer": layer_id, "strokes": count, "emotion": emotion}))
            } else {
                Err(anyhow!("could not resolve target layer"))
            }
        }

        // ── Granular face sub-tools: an agent can compose expression part by part ──

        "face_eyes" => {
            let layer_id = match args.get("layer").and_then(|v| v.as_str()) {
                Some(_) => ensure_layer(doc, args)
                    .ok_or_else(|| anyhow!("could not resolve target layer"))?,
                None => doc
                    .page
                    .active_layer
                    .clone()
                    .unwrap_or_else(|| doc.add_layer(None)),
            };
            let head = arg_str(args, "head", "hc");
            let emotion = arg_str(args, "emotion", "neutral");
            let color = arg_color(args, "color", [0.06, 0.08, 0.11, 1.0]);
            let width = arg_f(args, "width", 1.2);
            let clear = args.get("clear").and_then(|v| v.as_bool()).unwrap_or(false);

            let (cx, cy, scale) = face_landmarks(doc, head.as_str(), args);
            let eye_y = anchor_at(doc, "eye_l").map(|p| p[1]).unwrap_or(cy + scale * 0.20);
            let eye_off = scale * 0.28;
            let ew = scale * 0.17;
            let eh = scale * 0.075;

            let mut ops: Vec<Value> = Vec::new();
            for side in [-1.0f32, 1.0f32] {
                let ex = cx + side * eye_off;
                let dir = -side;
                let inner_x = ex + dir * ew / 2.0;
                let outer_x = ex - dir * ew / 2.0;
                match emotion.as_str() {
                    "happy" => ops.push(json!({"op":"stroke_ref","points":[[outer_x, eye_y + eh*0.15],[ex, eye_y - eh*0.60],[inner_x, eye_y + eh*0.15]],"color":color,"width":width*2.2,"brush":"ink","taper":true,"smooth":true})),
                    "angry" => ops.push(json!({"op":"stroke_ref","points":[[outer_x, eye_y - eh*0.15],[ex, eye_y - eh*0.02],[inner_x, eye_y + eh*0.20]],"color":color,"width":width*2.2,"brush":"ink","taper":true,"smooth":true})),
                    "sad" => ops.push(json!({"op":"stroke_ref","points":[[inner_x, eye_y - eh*0.30],[ex, eye_y - eh*0.05],[outer_x, eye_y + eh*0.18]],"color":color,"width":width*2.2,"brush":"ink","taper":true,"smooth":true})),
                    "surprised" => ops.push(json!({"op":"stroke_ref","points":[[outer_x, eye_y],[ex, eye_y - eh*0.85],[inner_x, eye_y]],"color":color,"width":width*2.0,"brush":"ink","taper":true,"smooth":true})),
                    _ => ops.push(json!({"op":"stroke_ref","points":[[outer_x, eye_y],[ex - ew*0.25, eye_y - eh*0.55],[ex, eye_y - eh*0.62],[ex + ew*0.25, eye_y - eh*0.55],[inner_x, eye_y]],"color":color,"width":width*2.2,"brush":"ink","taper":true,"smooth":true})),
                }
                match emotion.as_str() {
                    "angry" | "sad" => ops.push(json!({"op":"stroke_ref","points":[[outer_x, eye_y + eh*0.22],[ex, eye_y + eh*0.30],[inner_x, eye_y + eh*0.20]],"color":color,"width":width*0.6,"brush":"ink","taper":true,"smooth":true})),
                    "surprised" => ops.push(json!({"op":"stroke_ref","points":[[outer_x, eye_y],[ex, eye_y + eh*0.55],[inner_x, eye_y]],"color":color,"width":width*0.7,"brush":"ink","taper":true,"smooth":true})),
                    _ => ops.push(json!({"op":"stroke_ref","points":[[outer_x, eye_y],[ex - ew*0.22, eye_y + eh*0.45],[ex, eye_y + eh*0.48],[ex + ew*0.22, eye_y + eh*0.45],[inner_x, eye_y]],"color":color,"width":width*0.6,"brush":"ink","taper":true,"smooth":true})),
                }
                let r = match emotion.as_str() {
                    "surprised" => eh*0.72, "angry" => eh*0.45, "sad" => eh*0.55, "happy" => 0.0, _ => eh*0.62,
                };
                if r > 0.0 {
                    ops.push(json!({"op":"circle_ref","center":[ex, eye_y],"radius":r,"color":color,"width":width*1.1,"brush":"ink"}));
                    if emotion == "surprised" {
                        ops.push(json!({"op":"circle_ref","center":[ex, eye_y],"radius":eh*0.34,"color":[0.05,0.06,0.08,1.0],"width":width,"brush":"ink"}));
                    } else if emotion != "happy" {
                        ops.push(json!({"op":"circle_ref","center":[ex, eye_y],"radius":eh*0.30,"color":[0.05,0.06,0.08,1.0],"width":width*0.9,"brush":"ink"}));
                    }
                }
            }

            let ops_value = json!({"ops": seed_anchors(doc, ops)});
            let (strokes, anchor_table) = crate::kernel::compile_value_with_anchors(&ops_value)?;
            for (name, pos) in &anchor_table {
                doc.set_anchor(name, *pos);
            }
            doc.begin_undo();
            if let Some(layer) = doc.page.layers.iter_mut().find(|l| l.id == layer_id) {
                if clear {
                    layer.strokes.clear();
                }
                let count = strokes.len();
                layer.strokes.extend(strokes);
                Ok(json!({"ok": true, "layer": layer_id, "strokes": count, "emotion": emotion}))
            } else {
                Err(anyhow!("could not resolve target layer"))
            }
        }

        "face_brows" => {
            let layer_id = match args.get("layer").and_then(|v| v.as_str()) {
                Some(_) => ensure_layer(doc, args)
                    .ok_or_else(|| anyhow!("could not resolve target layer"))?,
                None => doc
                    .page
                    .active_layer
                    .clone()
                    .unwrap_or_else(|| doc.add_layer(None)),
            };
            let head = arg_str(args, "head", "hc");
            let emotion = arg_str(args, "emotion", "neutral");
            let color = arg_color(args, "color", [0.06, 0.08, 0.11, 1.0]);
            let width = arg_f(args, "width", 1.5);
            let clear = args.get("clear").and_then(|v| v.as_bool()).unwrap_or(false);

            let (cx, cy, scale) = face_landmarks(doc, head.as_str(), args);
            let brow_y = anchor_at(doc, "brow_l").map(|p| p[1]).unwrap_or(cy + scale * 0.03);
            let eh = scale * 0.075;
            let eye_off = scale * 0.28;
            let ew = scale * 0.17;

            let mut ops: Vec<Value> = Vec::new();
            for side in [-1.0f32, 1.0f32] {
                let ex = cx + side * eye_off;
                let dir = -side;
                let inner_x = ex + dir * ew / 2.0;
                let outer_x = ex - dir * ew / 2.0;
                let pts: Vec<[f32; 2]> = match emotion.as_str() {
                    "angry" => vec![[outer_x, brow_y - eh*0.20], [inner_x, brow_y + eh*0.40]],
                    "sad" => vec![[outer_x, brow_y + eh*0.18], [ex, brow_y - eh*0.10], [inner_x, brow_y - eh*0.40]],
                    "surprised" => vec![[outer_x, brow_y - eh*0.70], [inner_x, brow_y - eh*0.70]],
                    "happy" => vec![[outer_x, brow_y - eh*0.10], [ex, brow_y - eh*0.35], [inner_x, brow_y - eh*0.15]],
                    _ => vec![[outer_x, brow_y], [ex, brow_y - eh*0.35], [inner_x, brow_y]],
                };
                ops.push(json!({"op":"polyline","points":pts,"color":color,"width":width,"brush":"ink"}));
            }

            let ops_value = json!({"ops": seed_anchors(doc, ops)});
            let (strokes, anchor_table) = crate::kernel::compile_value_with_anchors(&ops_value)?;
            for (name, pos) in &anchor_table {
                doc.set_anchor(name, *pos);
            }
            doc.begin_undo();
            if let Some(layer) = doc.page.layers.iter_mut().find(|l| l.id == layer_id) {
                if clear {
                    layer.strokes.clear();
                }
                let count = strokes.len();
                layer.strokes.extend(strokes);
                Ok(json!({"ok": true, "layer": layer_id, "strokes": count, "emotion": emotion}))
            } else {
                Err(anyhow!("could not resolve target layer"))
            }
        }

        "face_nose" => {
            let layer_id = match args.get("layer").and_then(|v| v.as_str()) {
                Some(_) => ensure_layer(doc, args)
                    .ok_or_else(|| anyhow!("could not resolve target layer"))?,
                None => doc
                    .page
                    .active_layer
                    .clone()
                    .unwrap_or_else(|| doc.add_layer(None)),
            };
            let head = arg_str(args, "head", "hc");
            let color = arg_color(args, "color", [0.06, 0.08, 0.11, 1.0]);
            let width = arg_f(args, "width", 1.1);
            let clear = args.get("clear").and_then(|v| v.as_bool()).unwrap_or(false);

            let (cx, cy, scale) = face_landmarks(doc, head.as_str(), args);
            let nose_y = anchor_at(doc, "nose").map(|p| p[1]).unwrap_or(cy + scale * 0.61);

            let mut ops: Vec<Value> = Vec::new();
            ops.push(json!({"op":"line_ref","from":[cx - scale*0.04, nose_y],"to":[cx + scale*0.04, nose_y + scale*0.03],"color":color,"width":width*1.2,"brush":"ink","taper":false}));
            ops.push(json!({"op":"line_ref","from":[cx + scale*0.04, nose_y + scale*0.03],"to":[cx, nose_y + scale*0.09],"color":color,"width":width*1.0,"brush":"ink","taper":false}));

            let ops_value = json!({"ops": seed_anchors(doc, ops)});
            let (strokes, anchor_table) = crate::kernel::compile_value_with_anchors(&ops_value)?;
            for (name, pos) in &anchor_table {
                doc.set_anchor(name, *pos);
            }
            doc.begin_undo();
            if let Some(layer) = doc.page.layers.iter_mut().find(|l| l.id == layer_id) {
                if clear {
                    layer.strokes.clear();
                }
                let count = strokes.len();
                layer.strokes.extend(strokes);
                Ok(json!({"ok": true, "layer": layer_id, "strokes": count}))
            } else {
                Err(anyhow!("could not resolve target layer"))
            }
        }

        "face_mouth" => {
            let layer_id = match args.get("layer").and_then(|v| v.as_str()) {
                Some(_) => ensure_layer(doc, args)
                    .ok_or_else(|| anyhow!("could not resolve target layer"))?,
                None => doc
                    .page
                    .active_layer
                    .clone()
                    .unwrap_or_else(|| doc.add_layer(None)),
            };
            let head = arg_str(args, "head", "hc");
            let emotion = arg_str(args, "emotion", "neutral");
            let color = arg_color(args, "color", [0.06, 0.08, 0.11, 1.0]);
            let width = arg_f(args, "width", 1.3);
            let clear = args.get("clear").and_then(|v| v.as_bool()).unwrap_or(false);

            let (cx, cy, scale) = face_landmarks(doc, head.as_str(), args);
            let my = anchor_at(doc, "mouth").map(|p| p[1]).unwrap_or(cy + scale * 0.83);
            let mw = scale * 0.30;

            let mut ops: Vec<Value> = Vec::new();
            match emotion.as_str() {
                "happy" => ops.push(json!({"op":"stroke_ref","points":[[cx-mw/2.0, my-scale*0.02],[cx-mw/4.0, my+scale*0.10],[cx, my+scale*0.14],[cx+mw/4.0, my+scale*0.10],[cx+mw/2.0, my-scale*0.02]],"color":color,"width":width*1.5,"brush":"ink","taper":true,"smooth":true})),
                "sad" => ops.push(json!({"op":"stroke_ref","points":[[cx-mw/2.0, my+scale*0.10],[cx-mw/4.0, my+scale*0.02],[cx, my-scale*0.06],[cx+mw/4.0, my+scale*0.02],[cx+mw/2.0, my+scale*0.10]],"color":color,"width":width*1.4,"brush":"ink","taper":true,"smooth":true})),
                "angry" => ops.push(json!({"op":"stroke_ref","points":[[cx-mw/2.0, my+scale*0.03],[cx-mw/4.0, my],[cx, my+scale*0.03],[cx+mw/4.0, my],[cx+mw/2.0, my+scale*0.03]],"color":color,"width":width*1.6,"brush":"ink","taper":true,"smooth":true})),
                "surprised" => ops.push(json!({"op":"ellipse","center":[cx, my+scale*0.04],"radius":[mw*0.38, scale*0.11],"rotation":0.0,"color":color,"width":width*1.4,"brush":"ink"})),
                _ => ops.push(json!({"op":"stroke_ref","points":[[cx-mw/2.0, my],[cx-mw/4.0, my+scale*0.04],[cx, my+scale*0.06],[cx+mw/4.0, my+scale*0.04],[cx+mw/2.0, my]],"color":color,"width":width*1.3,"brush":"ink","taper":true,"smooth":true})),
            }

            let ops_value = json!({"ops": seed_anchors(doc, ops)});
            let (strokes, anchor_table) = crate::kernel::compile_value_with_anchors(&ops_value)?;
            for (name, pos) in &anchor_table {
                doc.set_anchor(name, *pos);
            }
            doc.begin_undo();
            if let Some(layer) = doc.page.layers.iter_mut().find(|l| l.id == layer_id) {
                if clear {
                    layer.strokes.clear();
                }
                let count = strokes.len();
                layer.strokes.extend(strokes);
                Ok(json!({"ok": true, "layer": layer_id, "strokes": count, "emotion": emotion}))
            } else {
                Err(anyhow!("could not resolve target layer"))
            }
        }

        "hair" => {
            let layer_id = match args.get("layer").and_then(|v| v.as_str()) {
                Some(_) => ensure_layer(doc, args)
                    .ok_or_else(|| anyhow!("could not resolve target layer"))?,
                None => doc
                    .page
                    .active_layer
                    .clone()
                    .unwrap_or_else(|| doc.add_layer(None)),
            };
            let head = arg_str(args, "head", "hc");
            let color = arg_color(args, "color", [0.06, 0.08, 0.11, 1.0]);
            let width = arg_f(args, "width", 1.0);
            let style = arg_str(args, "style", "short");
            let clear = args.get("clear").and_then(|v| v.as_bool()).unwrap_or(false);

            // Auto-lock to the head so hair lands on the face regardless of
            // where construction_head was placed.
            let (cx, cy, scale) = if let Some(hc) = anchor_at(doc, &head) {
                let scale = match (anchor_at(doc, "head_top"), anchor_at(doc, "chin")) {
                    (Some(t), Some(c)) => ((c[1] - t[1]).abs() / 1.77).max(1.0),
                    _ => arg_f(args, "scale", 120.0),
                };
                (hc[0], hc[1], scale)
            } else {
                (
                    arg_f(args, "cx", 540.0),
                    arg_f(args, "cy", 360.0),
                    arg_f(args, "scale", 120.0),
                )
            };
            let pt = |x: f32, y: f32| -> [f32; 2] { [cx + x * scale, cy + y * scale] };

            let mut ops: Vec<Value> = Vec::new();

            // Style-specific outer silhouette in head-relative units.
            let outline_units: Vec<[f32; 2]> = match style.as_str() {
                "long" => vec![
                    [-0.76, 0.00], [-0.58, -0.34], [-0.28, -0.50], [0.0, -0.54], [0.28, -0.50], [0.58, -0.34], [0.76, 0.00],
                    [0.82, 0.45], [0.86, 1.00], [0.72, 1.42], [0.40, 1.50], [-0.40, 1.50], [-0.72, 1.42], [-0.86, 1.00], [-0.82, 0.45],
                ],
                "spiky" => vec![
                    [-0.78, 0.02], [-0.74, -0.34], [-0.52, -0.20], [-0.46, -0.58], [-0.22, -0.34], [0.0, -0.66],
                    [0.22, -0.36], [0.46, -0.58], [0.50, -0.22], [0.74, -0.36], [0.78, 0.02],
                    [0.58, 0.20], [0.32, 0.28], [-0.32, 0.28], [-0.58, 0.20],
                ],
                "afro" => {
                    let mut v = Vec::new();
                    let n = 20;
                    for i in 0..n {
                        let a = (i as f32) / n as f32 * std::f32::consts::TAU;
                        v.push([a.cos() * 0.86, -0.12 + a.sin() * 0.86]);
                    }
                    v
                }
                "ponytail" => vec![
                    [-0.74, 0.00], [-0.56, -0.32], [-0.28, -0.48], [0.0, -0.52], [0.28, -0.48], [0.56, -0.32], [0.74, 0.00],
                    [0.76, 0.18], [0.54, 0.28], [-0.54, 0.28], [-0.76, 0.18],
                    [0.82, 0.14], [1.04, 0.30], [1.14, 0.70], [1.02, 1.10], [0.80, 1.24], [0.66, 0.92], [0.62, 0.46],
                ],
                _ => vec![
                    [-0.76, 0.00], [-0.58, -0.34], [-0.28, -0.48], [0.0, -0.54], [0.28, -0.48], [0.58, -0.34], [0.76, 0.00],
                    [0.80, 0.14], [0.64, 0.26], [0.42, 0.32], [-0.42, 0.32], [-0.64, 0.26], [-0.80, 0.14],
                ],
            };

            let n = outline_units.len();
            for i in 0..n {
                let a = pt(outline_units[i][0], outline_units[i][1]);
                let b = pt(outline_units[(i + 1) % n][0], outline_units[(i + 1) % n][1]);
                ops.push(json!({"op":"line_ref","from":a,"to":b,"color":color,"width":width*1.1,"brush":"ink","taper":false}));
            }

            // Fringe / bangs strands across the forehead.
            if style == "bangs" || style == "short" || style == "ponytail" {
                for (x0, x1, y1) in [(-0.28, -0.12, 0.02), (-0.10, 0.02, 0.06), (0.04, 0.18, 0.06), (0.16, 0.30, 0.0)] {
                    let a = pt(x0, -0.38);
                    let b = pt(x1, y1);
                    ops.push(json!({"op":"line_ref","from":a,"to":b,"color":color,"width":width*1.0,"brush":"ink","taper":false}));
                }
            }
            // Parting line for most styles.
            if style != "afro" {
                ops.push(json!({"op":"line_ref","from":pt(0.0, -0.44),"to":pt(0.06, -0.30),"color":color,"width":width*0.8,"brush":"ink","taper":false}));
            }
            // Long-hair interior strands for depth.
            if style == "long" {
                for s in [-0.30f32, -0.15, 0.15, 0.30] {
                    ops.push(json!({
                        "op":"stroke_ref",
                        "points":[pt(s,0.10), pt(s*1.1,0.6), pt(s*1.05,1.10)],
                        "color":color,"width":width*0.7,"brush":"ink","taper":false,"smooth":true
                    }));
                }
            }

            let ops_value = json!({"ops": seed_anchors(doc, ops)});
            let (strokes, anchor_table) = crate::kernel::compile_value_with_anchors(&ops_value)?;
            for (name, pos) in &anchor_table {
                doc.set_anchor(name, *pos);
            }
            doc.begin_undo();
            if let Some(layer) = doc.page.layers.iter_mut().find(|l| l.id == layer_id) {
                if clear {
                    layer.strokes.clear();
                }
                let count = strokes.len();
                layer.strokes.extend(strokes);
                Ok(json!({"ok": true, "layer": layer_id, "strokes": count}))
            } else {
                Err(anyhow!("could not resolve target layer"))
            }
        }

        "figure_skeleton" => {
            let layer_id = match args.get("layer").and_then(|v| v.as_str()) {
                Some(_) => ensure_layer(doc, args)
                    .ok_or_else(|| anyhow!("could not resolve target layer"))?,
                None => doc
                    .page
                    .active_layer
                    .clone()
                    .unwrap_or_else(|| doc.add_layer(None)),
            };
            let cx = arg_f(args, "cx", 540.0);
            let cy = arg_f(args, "cy", 360.0);
            let height = arg_f(args, "height", 480.0);
            let pose = arg_str(args, "pose", "stand");
            let color = arg_color(args, "color", [0.2, 0.3, 0.4, 1.0]);
            let width = arg_f(args, "width", 1.0);
            let clear = args.get("clear").and_then(|v| v.as_bool()).unwrap_or(false);

            let h = height / 8.0; // one head unit

            let mut ops: Vec<Value> = Vec::new();

            // ── Head ──
            ops.push(json!({"op":"anchor","name":"fig_head_top","at":[cx, cy]}));
            ops.push(json!({"op":"anchor","name":"fig_chin","rel":{"anchor":"fig_head_top","dx":0.0,"dy":h}}));
            ops.push(json!({"op":"constraint","name":"fig_head_cx","a":"fig_head_top","b":"fig_chin","relation":"same_x"}));
            // Head as an oval spanning top -> chin so it reads as a head, not a
            // detached sphere; a jaw taper narrows the lower third.
            ops.push(json!({
                "op":"ellipse","center":[cx, cy + h*0.5],
                "radius":[h*0.40, h*0.5],"rotation":0.0,
                "color":color,"width":width,"brush":"ink"
            }));
            ops.push(json!({"op":"line_ref","from":[cx-h*0.40, cy+h*0.5],"to":"fig_chin","color":color,"width":width,"brush":"ink","taper":false}));
            ops.push(json!({"op":"line_ref","from":[cx+h*0.40, cy+h*0.5],"to":"fig_chin","color":color,"width":width,"brush":"ink","taper":false}));

            // ── Neck ──
            ops.push(json!({"op":"anchor","name":"fig_neck_top","rel":{"anchor":"fig_chin","dx":0.0,"dy":h*0.12}}));
            ops.push(json!({"op":"anchor","name":"fig_neck_bot","rel":{"anchor":"fig_chin","dx":0.0,"dy":h*0.28}}));
            ops.push(json!({"op":"constraint","name":"fig_neck_top_cx","a":"fig_neck_top","b":"fig_chin","relation":"same_x"}));
            ops.push(json!({"op":"constraint","name":"fig_neck_bot_cx","a":"fig_neck_bot","b":"fig_chin","relation":"same_x"}));
            ops.push(json!({"op":"line_ref","from":"fig_neck_top","to":"fig_neck_bot","color":color,"width":width*1.2,"brush":"ink","taper":false}));

            // ── Shoulders ──
            let shoulder_w = h * 1.5;
            ops.push(json!({"op":"anchor","name":"fig_shoulder_l","rel":{"anchor":"fig_neck_top","dx":-shoulder_w/2.0,"dy":h*0.08}}));
            ops.push(json!({"op":"anchor","name":"fig_shoulder_r","rel":{"anchor":"fig_neck_top","dx":shoulder_w/2.0,"dy":h*0.08}}));
            ops.push(json!({"op":"constraint","name":"fig_shoulder_y","a":"fig_shoulder_l","b":"fig_shoulder_r","relation":"same_y"}));
            ops.push(json!({"op":"line_ref","from":"fig_shoulder_l","to":"fig_shoulder_r","color":color,"width":width*1.0,"brush":"ink","taper":false}));

            // ── Torso ──
            ops.push(json!({"op":"anchor","name":"fig_chest","rel":{"anchor":"fig_neck_top","dx":0.0,"dy":h*0.9}}));
            ops.push(json!({"op":"anchor","name":"fig_waist","rel":{"anchor":"fig_chest","dx":0.0,"dy":h*1.0}}));
            ops.push(json!({"op":"anchor","name":"fig_hips","rel":{"anchor":"fig_waist","dx":0.0,"dy":h*0.9}}));
            ops.push(json!({"op":"constraint","name":"fig_torso_cx","a":"fig_chest","b":"fig_neck_top","relation":"same_x"}));
            ops.push(json!({"op":"constraint","name":"fig_waist_cx","a":"fig_waist","b":"fig_chest","relation":"same_x"}));
            ops.push(json!({"op":"constraint","name":"fig_hips_cx","a":"fig_hips","b":"fig_chest","relation":"same_x"}));
            ops.push(json!({"op":"line_ref","from":"fig_shoulder_l","to":"fig_chest","color":color,"width":width*0.9,"brush":"ink","taper":false}));
            ops.push(json!({"op":"line_ref","from":"fig_shoulder_r","to":"fig_chest","color":color,"width":width*0.9,"brush":"ink","taper":false}));
            ops.push(json!({"op":"line_ref","from":"fig_chest","to":"fig_waist","color":color,"width":width*0.9,"brush":"ink","taper":false}));
            ops.push(json!({"op":"line_ref","from":"fig_waist","to":"fig_hips","color":color,"width":width*0.9,"brush":"ink","taper":false}));

            // ── Hips width ──
            let hip_w = h * 1.1;
            ops.push(json!({"op":"anchor","name":"fig_hip_l","rel":{"anchor":"fig_hips","dx":-hip_w/2.0,"dy":0.0}}));
            ops.push(json!({"op":"anchor","name":"fig_hip_r","rel":{"anchor":"fig_hips","dx":hip_w/2.0,"dy":0.0}}));
            ops.push(json!({"op":"constraint","name":"fig_hip_y","a":"fig_hip_l","b":"fig_hips","relation":"same_y"}));
            ops.push(json!({"op":"line_ref","from":"fig_hip_l","to":"fig_hip_r","color":color,"width":width*0.9,"brush":"ink","taper":false}));

            // ── Arms ──
            // 8-head canon: elbow near the waist (~2.75 heads down), wrist near
            // the hip (~3.9 heads down). Fingertips extend below the wrist.
            for (side, sgn) in [("l", -1.0f32), ("r", 1.0f32)] {
                let sh = format!("fig_shoulder_{}", side);
                let el = format!("fig_elbow_{}", side);
                let wr = format!("fig_wrist_{}", side);
                ops.push(json!({"op":"anchor","name":el,"rel":{"anchor":sh,"dx":sgn*h*0.18,"dy":h*1.55}}));
                ops.push(json!({"op":"anchor","name":wr,"rel":{"anchor":el,"dx":sgn*h*0.10,"dy":h*1.15}}));
                ops.push(json!({"op":"line_ref","from":sh.as_str(),"to":el.as_str(),"color":color,"width":width*1.0,"brush":"ink","taper":false}));
                ops.push(json!({"op":"line_ref","from":el.as_str(),"to":wr.as_str(),"color":color,"width":width*0.9,"brush":"ink","taper":false}));
            }

            // ── Legs ──
            // 8-head canon: knee ~1.75 heads below hip, ankle ~2 heads below
            // knee, feet at ~8 heads total from the top of the head.
            for (side, sgn) in [("l", -1.0f32), ("r", 1.0f32)] {
                let ho = format!("fig_hip_outer_{}", side);
                let kn = format!("fig_knee_{}", side);
                let ak = format!("fig_ankle_{}", side);
                let ft = format!("fig_foot_{}", side);
                let hl = format!("fig_hip_{}", side);
                ops.push(json!({"op":"anchor","name":ho,"rel":{"anchor":hl,"dx":sgn*hip_w*0.12,"dy":0.0}}));
                ops.push(json!({"op":"anchor","name":kn,"rel":{"anchor":ho,"dx":sgn*h*0.06,"dy":h*1.75}}));
                ops.push(json!({"op":"anchor","name":ak,"rel":{"anchor":kn,"dx":sgn*h*0.05,"dy":h*2.0}}));
                ops.push(json!({"op":"anchor","name":ft,"rel":{"anchor":ak,"dx":sgn*h*0.12,"dy":h*0.18}}));
                ops.push(json!({"op":"line_ref","from":ho.as_str(),"to":kn.as_str(),"color":color,"width":width*1.0,"brush":"ink","taper":false}));
                ops.push(json!({"op":"line_ref","from":kn.as_str(),"to":ak.as_str(),"color":color,"width":width*0.9,"brush":"ink","taper":false}));
                ops.push(json!({"op":"line_ref","from":ak.as_str(),"to":ft.as_str(),"color":color,"width":width*0.8,"brush":"ink","taper":false}));
            }

            // ── Center line ──
            ops.push(json!({"op":"line_ref","from":"fig_neck_top","to":"fig_hips","color":[0.35,0.45,0.55,1],"width":width*0.4,"brush":"ink","taper":false}));

            let ops_value = json!({"ops": seed_anchors(doc, ops)});
            let (strokes, anchor_table) = crate::kernel::compile_value_with_anchors(&ops_value)?;
            for (name, pos) in &anchor_table {
                doc.set_anchor(name, *pos);
            }
            doc.begin_undo();
            if let Some(layer) = doc.page.layers.iter_mut().find(|l| l.id == layer_id) {
                if clear {
                    layer.strokes.clear();
                }
                let count = strokes.len();
                layer.strokes.extend(strokes);
                Ok(json!({"ok": true, "layer": layer_id, "strokes": count}))
            } else {
                Err(anyhow!("could not resolve target layer"))
            }
        }

        "render_parametric_figure" => {
            let empty = Value::Null;
            let proportions = args.get("proportions").unwrap_or(&empty);
            let pose = args.get("pose").unwrap_or(&empty);
            let camera = args.get("camera").unwrap_or(&empty);
            let light = args.get("light").unwrap_or(&empty);
            let style = args.get("style").unwrap_or(&empty);

            let mut spec = FigureSpec::hero();
            spec.dna.hair_len = arg_f(args, "hair_length", spec.dna.hair_len).clamp(0.4, 1.8);
            spec.dna.proportions = Proportions {
                height: arg_f(proportions, "height", spec.dna.proportions.height).max(1.0),
                head_units: arg_f(proportions, "head_units", spec.dna.proportions.head_units).clamp(4.0, 10.0),
                shoulder_x: arg_f(proportions, "shoulder_x", spec.dna.proportions.shoulder_x).max(0.0),
                hip_x: arg_f(proportions, "hip_x", spec.dna.proportions.hip_x).max(0.0),
            };

            spec.pose.pelvis = arg_v3(pose, "pelvis", spec.pose.pelvis);
            spec.pose.torso_pitch = arg_f(pose, "torso_pitch_degrees", spec.pose.torso_pitch.to_degrees())
                .clamp(-65.0, 65.0)
                .to_radians();
            spec.pose.hand_r = arg_v3(pose, "hand_r", spec.pose.hand_r);
            spec.pose.hand_l = arg_v3(pose, "hand_l", spec.pose.hand_l);
            spec.pose.foot_r = arg_v3(pose, "foot_r", spec.pose.foot_r);
            spec.pose.foot_l = arg_v3(pose, "foot_l", spec.pose.foot_l);
            spec.pose.spine_lean = arg_v3(pose, "spine_lean", spec.pose.spine_lean);
            spec.pose.pole_arm_r = arg_v3(pose, "pole_arm_r", spec.pose.pole_arm_r);
            spec.pose.pole_arm_l = arg_v3(pose, "pole_arm_l", spec.pose.pole_arm_l);
            spec.pose.pole_leg = arg_v3(pose, "pole_leg", spec.pose.pole_leg);
            spec.pose.head_shift = arg_v3(pose, "head_shift", spec.pose.head_shift);

            spec.camera.eye = arg_v3(camera, "eye", spec.camera.eye);
            spec.camera.target = arg_v3(camera, "target", spec.camera.target);
            spec.camera.focal = arg_f(camera, "focal", spec.camera.focal).clamp(300.0, 4000.0);
            spec.camera.margin = arg_f(camera, "margin", spec.camera.margin).clamp(0.02, 0.25);

            spec.light.dir = arg_v2(light, "direction", spec.light.dir);
            spec.light.shadow_frac = arg_f(light, "shadow_frac", spec.light.shadow_frac).clamp(0.1, 0.8);
            spec.light.core_frac = arg_f(light, "core_frac", spec.light.core_frac).clamp(0.0, 0.6);

            spec.style.paper = arg_rgb(style, "paper", spec.style.paper);
            spec.style.ink = arg_rgb(style, "ink", spec.style.ink);
            spec.style.weight = arg_f(style, "weight", spec.style.weight).clamp(0.5, 2.5);
            spec.style.suit.base = arg_rgb(style, "suit_base", spec.style.suit.base);
            spec.style.suit.mid = arg_rgb(style, "suit_shadow", spec.style.suit.mid);
            spec.style.suit.core = arg_rgb(style, "suit_core", spec.style.suit.core);
            spec.style.skin.base = arg_rgb(style, "skin_base", spec.style.skin.base);
            spec.style.hair.base = arg_rgb(style, "hair_base", spec.style.hair.base);
            spec.style.accent.base = arg_rgb(style, "accent_base", spec.style.accent.base);

            let width = doc.page.width.round().clamp(128.0, 2400.0) as u32;
            let height = doc.page.height.round().clamp(128.0, 2400.0) as u32;
            let rendered = crate::form::render_figure(&spec, width, height);
            let layer_name = arg_str(args, "layer", "FIGURE");
            let layer_args = json!({"layer": layer_name});
            let layer_id = ensure_layer(doc, &layer_args)
                .ok_or_else(|| anyhow!("could not resolve raster layer"))?;
            doc.begin_undo();
            let layer = doc.page.layers.iter_mut().find(|layer| layer.id == layer_id)
                .ok_or_else(|| anyhow!("raster layer {layer_id} not found"))?;
            layer.raster = Some(RasterImage {
                width: rendered.width(),
                height: rendered.height(),
                pixels: rendered.into_raw(),
            });
            layer.raster_version = layer.raster_version.wrapping_add(1);

            Ok(json!({
                "ok": true,
                "layer": layer_id,
                "size": [width, height],
                "head_units": spec.dna.proportions.head_units,
                "torso_pitch_degrees": spec.pose.torso_pitch.to_degrees(),
                "camera_focal": spec.camera.focal,
                "lighting_direction": spec.light.dir,
                "render": "supersampled 2x, shaded form with weighted ink"
            }))
        }

        "figure_torso" => {
            let layer_id = match args.get("layer").and_then(|v| v.as_str()) {
                Some(_) => ensure_layer(doc, args)
                    .ok_or_else(|| anyhow!("could not resolve target layer"))?,
                None => doc
                    .page
                    .active_layer
                    .clone()
                    .unwrap_or_else(|| doc.add_layer(None)),
            };
            let cx = arg_f(args, "cx", 540.0);
            let cy = arg_f(args, "cy", 360.0);
            let height = arg_f(args, "height", 480.0);
            let color = arg_color(args, "color", [0.2, 0.3, 0.4, 1.0]);
            let width = arg_f(args, "width", 1.0);
            let clear = args.get("clear").and_then(|v| v.as_bool()).unwrap_or(false);

            let h = fig_head_unit(doc, height / 8.0);
            let build = arg_str(args, "build", "neutral"); // male | female | neutral

            // Resolve required skeleton anchors, with a geometric fallback.
            let sh_l = anchor_at(doc, "fig_shoulder_l").unwrap_or([cx - h * 0.75, cy + h * 1.7]);
            let sh_r = anchor_at(doc, "fig_shoulder_r").unwrap_or([cx + h * 0.75, cy + h * 1.7]);
            let chest = anchor_at(doc, "fig_chest").unwrap_or([cx, cy + h * 2.5]);
            let waist = anchor_at(doc, "fig_waist").unwrap_or([cx, cy + h * 3.5]);
            let hip_l = anchor_at(doc, "fig_hip_l").unwrap_or([cx - h * 0.55, cy + h * 4.4]);
            let hip_r = anchor_at(doc, "fig_hip_r").unwrap_or([cx + h * 0.55, cy + h * 4.4]);

            let span = (sh_r[0] - sh_l[0]).abs().max(1.0);
            let (chest_hw, waist_hw) = match build.as_str() {
                "male" => (span * 0.40, span * 0.28),
                "female" => (span * 0.34, span * 0.26),
                _ => (span * 0.38, span * 0.28),
            };

            // Outer contour anchors (left/right), tapering through chest/waist.
            let chest_l = [chest[0] - chest_hw, chest[1]];
            let chest_r = [chest[0] + chest_hw, chest[1]];
            let waist_l = [waist[0] - waist_hw, waist[1]];
            let waist_r = [waist[0] + waist_hw, waist[1]];

            let mut ops: Vec<Value> = Vec::new();
            ops.push(json!({"op":"anchor","name":"torso_chest_l","at":chest_l}));
            ops.push(json!({"op":"anchor","name":"torso_chest_r","at":chest_r}));
            ops.push(json!({"op":"anchor","name":"torso_waist_l","at":waist_l}));
            ops.push(json!({"op":"anchor","name":"torso_waist_r","at":waist_r}));

            // Left + right silhouette: shoulder -> chest -> waist -> hip.
            ops.push(json!({
                "op":"stroke_ref",
                "points":["fig_shoulder_l","torso_chest_l","torso_waist_l","fig_hip_l"],
                "color":color,"width":width*0.9,"brush":"ink","taper":false,"smooth":true
            }));
            ops.push(json!({
                "op":"stroke_ref",
                "points":["fig_shoulder_r","torso_chest_r","torso_waist_r","fig_hip_r"],
                "color":color,"width":width*0.9,"brush":"ink","taper":false,"smooth":true
            }));
            // Hip-to-hip closure + centerline.
            ops.push(json!({"op":"line_ref","from":"fig_hip_l","to":"fig_hip_r","color":color,"width":width*0.9,"brush":"ink","taper":false}));
            ops.push(json!({"op":"line_ref","from":"fig_neck_top","to":"fig_hips","color":[0.45,0.5,0.58,1.0],"width":width*0.3,"brush":"ink","taper":false}));

            let ops_value = json!({"ops": seed_anchors(doc, ops)});
            let (strokes, anchor_table) = crate::kernel::compile_value_with_anchors(&ops_value)?;
            for (name, pos) in &anchor_table {
                doc.set_anchor(name, *pos);
            }
            doc.begin_undo();
            if let Some(layer) = doc.page.layers.iter_mut().find(|l| l.id == layer_id) {
                if clear {
                    layer.strokes.clear();
                }
                let count = strokes.len();
                layer.strokes.extend(strokes);
                Ok(json!({"ok": true, "layer": layer_id, "strokes": count}))
            } else {
                Err(anyhow!("could not resolve target layer"))
            }
        }

        "figure_arm" => {
            let layer_id = match args.get("layer").and_then(|v| v.as_str()) {
                Some(_) => ensure_layer(doc, args)
                    .ok_or_else(|| anyhow!("could not resolve target layer"))?,
                None => doc
                    .page
                    .active_layer
                    .clone()
                    .unwrap_or_else(|| doc.add_layer(None)),
            };
            let side = arg_str(args, "side", "l"); // "l" or "r"
            let cx = arg_f(args, "cx", 540.0);
            let cy = arg_f(args, "cy", 360.0);
            let height = arg_f(args, "height", 480.0);
            let color = arg_color(args, "color", [0.2, 0.3, 0.4, 1.0]);
            let width = arg_f(args, "width", 1.0);
            let clear = args.get("clear").and_then(|v| v.as_bool()).unwrap_or(false);

            let h = fig_head_unit(doc, height / 8.0);
            let sgn = if side == "r" { 1.0 } else { -1.0 };

            let sh_name = format!("fig_shoulder_{}", side);
            let el_name = format!("fig_elbow_{}", side);
            let wr_name = format!("fig_wrist_{}", side);
            let sh = anchor_at(doc, &sh_name)
                .unwrap_or([cx + sgn * h * 0.75, cy + h * 1.7]);
            let el = anchor_at(doc, &el_name)
                .unwrap_or([sh[0] + sgn * h * 0.5, sh[1] + h * 0.9]);
            let wr = anchor_at(doc, &wr_name)
                .unwrap_or([el[0] + sgn * h * 0.35, el[1] + h * 0.85]);

            // Tapered cylinder contour: shoulder fat -> wrist thin.
            let center = [sh, el, wr];
            let hw = [h * 0.11, h * 0.075, h * 0.05];
            let (outer, inner) = limb_contour(&center, &hw);
            let hand = [wr[0] + sgn * h * 0.02, wr[1] + h * 0.10];

            let mut ops: Vec<Value> = Vec::new();
            for i in 0..3 {
                ops.push(json!({"op":"anchor","name":format!("arm_{side}_o{i}"),"at":outer[i]}));
                ops.push(json!({"op":"anchor","name":format!("arm_{side}_i{i}"),"at":inner[i]}));
            }
            let o0 = format!("arm_{side}_o0");
            let o1 = format!("arm_{side}_o1");
            let o2 = format!("arm_{side}_o2");
            let i0 = format!("arm_{side}_i0");
            let i1 = format!("arm_{side}_i1");
            let i2 = format!("arm_{side}_i2");
            ops.push(json!({
                "op":"stroke_ref",
                "points":[o0.as_str(),o1.as_str(),o2.as_str()],
                "color":color,"width":width*1.0,"brush":"ink","taper":false,"smooth":true
            }));
            ops.push(json!({
                "op":"stroke_ref",
                "points":[i0.as_str(),i1.as_str(),i2.as_str()],
                "color":color,"width":width*1.0,"brush":"ink","taper":false,"smooth":true
            }));
            // Wrist cap + simple hand mass.
            ops.push(json!({"op":"anchor","name":"arm_hand","at":hand}));
            ops.push(json!({"op":"line_ref","from":wr_name.as_str(),"to":"arm_hand","color":color,"width":width*1.0,"brush":"ink","taper":false}));
            ops.push(json!({
                "op":"ellipse","center":[(wr[0]+hand[0])*0.5,(wr[1]+hand[1])*0.5],
                "radius":[h*0.055,h*0.10],"rotation":0.0,
                "color":color,"width":width*0.9,"brush":"ink"
            }));

            let ops_value = json!({"ops": seed_anchors(doc, ops)});
            let (strokes, anchor_table) = crate::kernel::compile_value_with_anchors(&ops_value)?;
            for (name, pos) in &anchor_table {
                doc.set_anchor(name, *pos);
            }
            doc.begin_undo();
            if let Some(layer) = doc.page.layers.iter_mut().find(|l| l.id == layer_id) {
                if clear {
                    layer.strokes.clear();
                }
                let count = strokes.len();
                layer.strokes.extend(strokes);
                Ok(json!({"ok": true, "layer": layer_id, "strokes": count}))
            } else {
                Err(anyhow!("could not resolve target layer"))
            }
        }

        "figure_leg" => {
            let layer_id = match args.get("layer").and_then(|v| v.as_str()) {
                Some(_) => ensure_layer(doc, args)
                    .ok_or_else(|| anyhow!("could not resolve target layer"))?,
                None => doc
                    .page
                    .active_layer
                    .clone()
                    .unwrap_or_else(|| doc.add_layer(None)),
            };
            let side = arg_str(args, "side", "l");
            let cx = arg_f(args, "cx", 540.0);
            let cy = arg_f(args, "cy", 360.0);
            let height = arg_f(args, "height", 480.0);
            let color = arg_color(args, "color", [0.2, 0.3, 0.4, 1.0]);
            let width = arg_f(args, "width", 1.0);
            let clear = args.get("clear").and_then(|v| v.as_bool()).unwrap_or(false);

            let h = fig_head_unit(doc, height / 8.0);
            let sgn = if side == "r" { 1.0 } else { -1.0 };

            let hip_name = format!("fig_hip_outer_{}", side);
            let kn_name = format!("fig_knee_{}", side);
            let ak_name = format!("fig_ankle_{}", side);
            let ft_name = format!("fig_foot_{}", side);
            let hip = if let Some(p) = anchor_at(doc, "fig_hips") {
                [p[0] + sgn * h * 0.22, p[1]]
            } else {
                anchor_at(doc, &hip_name).unwrap_or([cx + sgn * h * 0.22, cy + h * 4.4])
            };
            let knee = anchor_at(doc, &kn_name)
                .unwrap_or([hip[0] + sgn * h * 0.06, hip[1] + h * 1.75]);
            let ankle = anchor_at(doc, &ak_name)
                .unwrap_or([knee[0] + sgn * h * 0.05, knee[1] + h * 2.0]);
            let foot = anchor_at(doc, &ft_name)
                .unwrap_or([ankle[0] + sgn * h * 0.12, ankle[1] + h * 0.18]);

            let center = [hip, knee, ankle];
            let hw = [h * 0.14, h * 0.085, h * 0.055];
            let (outer, inner) = limb_contour(&center, &hw);

            let mut ops: Vec<Value> = Vec::new();
            for i in 0..3 {
                ops.push(json!({"op":"anchor","name":format!("leg_{side}_o{i}"),"at":outer[i]}));
                ops.push(json!({"op":"anchor","name":format!("leg_{side}_i{i}"),"at":inner[i]}));
            }
            let o0 = format!("leg_{side}_o0");
            let o1 = format!("leg_{side}_o1");
            let o2 = format!("leg_{side}_o2");
            let i0 = format!("leg_{side}_i0");
            let i1 = format!("leg_{side}_i1");
            let i2 = format!("leg_{side}_i2");
            ops.push(json!({
                "op":"stroke_ref",
                "points":[o0.as_str(),o1.as_str(),o2.as_str()],
                "color":color,"width":width*1.0,"brush":"ink","taper":false,"smooth":true
            }));
            ops.push(json!({
                "op":"stroke_ref",
                "points":[i0.as_str(),i1.as_str(),i2.as_str()],
                "color":color,"width":width*1.0,"brush":"ink","taper":false,"smooth":true
            }));
            // Ankle -> foot line + flattened foot ellipse.
            ops.push(json!({"op":"line_ref","from":ak_name.as_str(),"to":ft_name.as_str(),"color":color,"width":width*0.9,"brush":"ink","taper":false}));
            ops.push(json!({
                "op":"ellipse","center":[foot[0],foot[1]+h*0.04],
                "radius":[h*0.11,h*0.045],"rotation":0.0,
                "color":color,"width":width*0.9,"brush":"ink"
            }));

            let ops_value = json!({"ops": seed_anchors(doc, ops)});
            let (strokes, anchor_table) = crate::kernel::compile_value_with_anchors(&ops_value)?;
            for (name, pos) in &anchor_table {
                doc.set_anchor(name, *pos);
            }
            doc.begin_undo();
            if let Some(layer) = doc.page.layers.iter_mut().find(|l| l.id == layer_id) {
                if clear {
                    layer.strokes.clear();
                }
                let count = strokes.len();
                layer.strokes.extend(strokes);
                Ok(json!({"ok": true, "layer": layer_id, "strokes": count}))
            } else {
                Err(anyhow!("could not resolve target layer"))
            }
        }

        "costume_torso" => {
            let layer_id = match args.get("layer").and_then(|v| v.as_str()) {
                Some(_) => ensure_layer(doc, args)
                    .ok_or_else(|| anyhow!("could not resolve target layer"))?,
                None => doc
                    .page
                    .active_layer
                    .clone()
                    .unwrap_or_else(|| doc.add_layer(None)),
            };
            let style = arg_str(args, "style", "shirt");
            let color = arg_color(args, "color", [0.10, 0.12, 0.16, 1.0]);
            let width = arg_f(args, "width", 1.6);
            let clear = args.get("clear").and_then(|v| v.as_bool()).unwrap_or(false);

            let h = fig_head_unit(doc, arg_f(args, "height", 480.0) / 8.0);
            let sh_l = anchor_at(doc, "fig_shoulder_l").unwrap_or([540.0 - h * 0.75, 100.0 + h * 1.7]);
            let sh_r = anchor_at(doc, "fig_shoulder_r").unwrap_or([540.0 + h * 0.75, 100.0 + h * 1.7]);
            let cx = (sh_l[0] + sh_r[0]) * 0.5;
            let neck = anchor_at(doc, "fig_neck_top").unwrap_or([cx, sh_l[1] - h * 0.2]);
            let chest_l = anchor_at(doc, "torso_chest_l").unwrap_or([cx - h * 0.68, sh_l[1] + h * 1.2]);
            let chest_r = anchor_at(doc, "torso_chest_r").unwrap_or([cx + h * 0.68, sh_l[1] + h * 1.2]);
            let waist_l = anchor_at(doc, "torso_waist_l").unwrap_or([cx - h * 0.52, sh_l[1] + h * 1.9]);
            let waist_r = anchor_at(doc, "torso_waist_r").unwrap_or([cx + h * 0.52, sh_l[1] + h * 1.9]);
            let hip_l = anchor_at(doc, "fig_hip_l").unwrap_or([cx - h * 0.72, sh_l[1] + h * 2.7]);
            let hip_r = anchor_at(doc, "fig_hip_r").unwrap_or([cx + h * 0.72, sh_l[1] + h * 2.7]);

            let mut ops: Vec<Value> = Vec::new();
            // Collar / neckline (all styles).
            let collar_drop = h * 0.16;
            ops.push(json!({
                "op":"stroke_ref",
                "points":[sh_l, [neck[0]-h*0.20, neck[1]+h*0.04], [neck[0], neck[1]+collar_drop], [neck[0]+h*0.20, neck[1]+h*0.04], sh_r],
                "color":color,"width":width,"brush":"ink","taper":false,"smooth":true
            }));

            match style.as_str() {
                "dress" => {
                    let hem_y = hip_l[1] + h * 1.5;
                    let hem_l = [cx - h * 1.10, hem_y];
                    let hem_r = [cx + h * 1.10, hem_y];
                    ops.push(json!({"op":"stroke_ref","points":[sh_l, waist_l, hem_l],
                        "color":color,"width":width,"brush":"ink","taper":false,"smooth":true}));
                    ops.push(json!({"op":"stroke_ref","points":[sh_r, waist_r, hem_r],
                        "color":color,"width":width,"brush":"ink","taper":false,"smooth":true}));
                    ops.push(json!({"op":"line_ref","from":hem_l,"to":hem_r,
                        "color":color,"width":width,"brush":"ink","taper":false}));
                    // fold hints
                    for s in [-0.55f32, 0.0, 0.55] {
                        ops.push(json!({"op":"line_ref","from":[cx + s*h, waist_l[1]+h*0.2],
                            "to":[cx + s*h*1.5, hem_y - h*0.1],
                            "color":color,"width":width*0.6,"brush":"ink","taper":false}));
                    }
                }
                "jacket" => {
                    ops.push(json!({"op":"stroke_ref","points":[sh_l, chest_l, waist_l, hip_l],
                        "color":color,"width":width,"brush":"ink","taper":false,"smooth":true}));
                    ops.push(json!({"op":"stroke_ref","points":[sh_r, chest_r, waist_r, hip_r],
                        "color":color,"width":width,"brush":"ink","taper":false,"smooth":true}));
                    ops.push(json!({"op":"line_ref","from":hip_l,"to":hip_r,
                        "color":color,"width":width,"brush":"ink","taper":false}));
                    // Open front + lapels.
                    ops.push(json!({"op":"line_ref","from":[neck[0]-h*0.16, neck[1]+collar_drop],
                        "to":[cx - h*0.10, chest_l[1]+h*0.45],
                        "color":color,"width":width*0.9,"brush":"ink","taper":false}));
                    ops.push(json!({"op":"line_ref","from":[neck[0]+h*0.16, neck[1]+collar_drop],
                        "to":[cx + h*0.10, chest_r[1]+h*0.45],
                        "color":color,"width":width*0.9,"brush":"ink","taper":false}));
                    ops.push(json!({"op":"line_ref","from":[cx, chest_l[1]+h*0.45],
                        "to":[cx, hip_l[1]],
                        "color":color,"width":width*0.8,"brush":"ink","taper":false}));
                }
                "armor" => {
                    ops.push(json!({"op":"line_ref","from":chest_l,"to":chest_r,
                        "color":color,"width":width,"brush":"ink","taper":false}));
                    ops.push(json!({"op":"line_ref","from":chest_l,"to":waist_l,
                        "color":color,"width":width,"brush":"ink","taper":false}));
                    ops.push(json!({"op":"line_ref","from":chest_r,"to":waist_r,
                        "color":color,"width":width,"brush":"ink","taper":false}));
                    let keel = [cx, waist_l[1] + h * 0.15];
                    ops.push(json!({"op":"line_ref","from":waist_l,"to":keel,
                        "color":color,"width":width,"brush":"ink","taper":false}));
                    ops.push(json!({"op":"line_ref","from":waist_r,"to":keel,
                        "color":color,"width":width,"brush":"ink","taper":false}));
                    ops.push(json!({"op":"line_ref","from":[cx, chest_l[1]],"to":keel,
                        "color":color,"width":width*0.7,"brush":"ink","taper":false}));
                    // Pauldrons.
                    ops.push(json!({"op":"ellipse","center":sh_l,"radius":[h*0.26,h*0.20],"rotation":0.0,
                        "color":color,"width":width,"brush":"ink"}));
                    ops.push(json!({"op":"ellipse","center":sh_r,"radius":[h*0.26,h*0.20],"rotation":0.0,
                        "color":color,"width":width,"brush":"ink"}));
                }
                _ => {
                    // shirt
                    ops.push(json!({"op":"stroke_ref","points":[sh_l, chest_l, waist_l, hip_l],
                        "color":color,"width":width,"brush":"ink","taper":false,"smooth":true}));
                    ops.push(json!({"op":"stroke_ref","points":[sh_r, chest_r, waist_r, hip_r],
                        "color":color,"width":width,"brush":"ink","taper":false,"smooth":true}));
                    ops.push(json!({"op":"line_ref","from":hip_l,"to":hip_r,
                        "color":color,"width":width,"brush":"ink","taper":false}));
                    // Placket + buttons.
                    ops.push(json!({"op":"line_ref","from":[cx, neck[1]+collar_drop],"to":[cx, hip_l[1]-h*0.08],
                        "color":color,"width":width*0.7,"brush":"ink","taper":false}));
                    for k in 1..4 {
                        let by = neck[1] + collar_drop + (hip_l[1]-neck[1]-collar_drop) * (k as f32 / 4.0);
                        ops.push(json!({"op":"circle_ref","center":[cx, by],"radius":width*0.7,
                            "color":color,"width":width*0.8,"brush":"ink"}));
                    }
                }
            }

            let ops_value = json!({"ops": seed_anchors(doc, ops)});
            let (strokes, anchor_table) = crate::kernel::compile_value_with_anchors(&ops_value)?;
            for (name, pos) in &anchor_table {
                doc.set_anchor(name, *pos);
            }
            doc.begin_undo();
            if let Some(layer) = doc.page.layers.iter_mut().find(|l| l.id == layer_id) {
                if clear {
                    layer.strokes.clear();
                }
                let count = strokes.len();
                layer.strokes.extend(strokes);
                Ok(json!({"ok": true, "layer": layer_id, "strokes": count, "style": style}))
            } else {
                Err(anyhow!("could not resolve target layer"))
            }
        }

        "env_horizon" => {
            let layer_id = match args.get("layer").and_then(|v| v.as_str()) {
                Some(_) => ensure_layer(doc, args)
                    .ok_or_else(|| anyhow!("could not resolve target layer"))?,
                None => doc
                    .page
                    .active_layer
                    .clone()
                    .unwrap_or_else(|| doc.add_layer(None)),
            };
            let w = doc.page.width;
            let y = arg_f(args, "y", doc.page.height * 0.62);
            let color = arg_color(args, "color", [0.12, 0.13, 0.16, 1.0]);
            let width = arg_f(args, "width", 1.4);
            let mountains = args.get("mountains").and_then(|v| v.as_bool()).unwrap_or(false);
            let clear = args.get("clear").and_then(|v| v.as_bool()).unwrap_or(false);

            let mut ops: Vec<Value> = Vec::new();
            ops.push(json!({"op":"line_ref","from":[0.0, y],"to":[w, y],
                "color":color,"width":width,"brush":"ink","taper":false}));
            if mountains {
                let peaks = [(0.10f32, 150.0f32), (0.20, 210.0), (0.32, 160.0), (0.46, 240.0),
                             (0.60, 170.0), (0.74, 220.0), (0.86, 150.0), (0.95, 190.0)];
                let mut pts: Vec<[f32; 2]> = vec![[0.0, y]];
                for (fx, hgt) in peaks {
                    let px = w * fx;
                    pts.push([px - w * 0.05, y]);
                    pts.push([px, y - hgt]);
                    pts.push([px + w * 0.05, y]);
                }
                pts.push([w, y]);
                ops.push(json!({"op":"polyline","points":pts,"closed":false,
                    "color":color,"width":width*0.9,"brush":"ink","taper":false,"smooth":false}));
            }

            let ops_value = json!({"ops": seed_anchors(doc, ops)});
            let (strokes, anchor_table) = crate::kernel::compile_value_with_anchors(&ops_value)?;
            for (name, pos) in &anchor_table {
                doc.set_anchor(name, *pos);
            }
            doc.begin_undo();
            if let Some(layer) = doc.page.layers.iter_mut().find(|l| l.id == layer_id) {
                if clear {
                    layer.strokes.clear();
                }
                let count = strokes.len();
                layer.strokes.extend(strokes);
                Ok(json!({"ok": true, "layer": layer_id, "strokes": count}))
            } else {
                Err(anyhow!("could not resolve target layer"))
            }
        }

        "env_ground_plane" => {
            let layer_id = match args.get("layer").and_then(|v| v.as_str()) {
                Some(_) => ensure_layer(doc, args)
                    .ok_or_else(|| anyhow!("could not resolve target layer"))?,
                None => doc
                    .page
                    .active_layer
                    .clone()
                    .unwrap_or_else(|| doc.add_layer(None)),
            };
            let w = doc.page.width;
            let hpage = doc.page.height;
            let horizon_y = arg_f(args, "y", hpage * 0.62);
            let vp_x = arg_f(args, "vp_x", w * 0.5);
            let line_count = arg_f(args, "lines", 9.0).max(1.0) as usize;
            let color = arg_color(args, "color", [0.16, 0.17, 0.20, 1.0]);
            let width = arg_f(args, "width", 1.0);
            let clear = args.get("clear").and_then(|v| v.as_bool()).unwrap_or(false);

            let mut ops: Vec<Value> = Vec::new();
            // Horizon
            ops.push(json!({"op":"line_ref","from":[0.0, horizon_y],"to":[w, horizon_y],
                "color":color,"width":width*1.3,"brush":"ink","taper":false}));
            // Converging rails from the bottom edge to the vanishing point.
            for i in 0..line_count {
                let t = (i as f32 + 0.5) / line_count as f32;
                let x = t * w;
                ops.push(json!({"op":"line_ref","from":[x, hpage],"to":[vp_x, horizon_y],
                    "color":color,"width":width,"brush":"ink","taper":false}));
            }
            // Receding horizontal cross-lines (denser toward the horizon).
            for k in 1..=4 {
                let t = k as f32 / 4.0;
                let gy = horizon_y + (hpage - horizon_y) * t * t;
                ops.push(json!({"op":"line_ref","from":[0.0, gy],"to":[w, gy],
                    "color":color,"width":width*0.8,"brush":"ink","taper":false}));
            }

            let ops_value = json!({"ops": seed_anchors(doc, ops)});
            let (strokes, anchor_table) = crate::kernel::compile_value_with_anchors(&ops_value)?;
            for (name, pos) in &anchor_table {
                doc.set_anchor(name, *pos);
            }
            doc.begin_undo();
            if let Some(layer) = doc.page.layers.iter_mut().find(|l| l.id == layer_id) {
                if clear {
                    layer.strokes.clear();
                }
                let count = strokes.len();
                layer.strokes.extend(strokes);
                Ok(json!({"ok": true, "layer": layer_id, "strokes": count}))
            } else {
                Err(anyhow!("could not resolve target layer"))
            }
        }

        "env_wall" => {
            let layer_id = match args.get("layer").and_then(|v| v.as_str()) {
                Some(_) => ensure_layer(doc, args)
                    .ok_or_else(|| anyhow!("could not resolve target layer"))?,
                None => doc
                    .page
                    .active_layer
                    .clone()
                    .unwrap_or_else(|| doc.add_layer(None)),
            };
            let x1 = arg_f(args, "x1", doc.page.width * 0.3);
            let y1 = arg_f(args, "y1", doc.page.height * 0.62);
            let x2 = arg_f(args, "x2", doc.page.width * 0.7);
            let y2 = arg_f(args, "y2", doc.page.height * 0.62);
            let height = arg_f(args, "height", 240.0);
            let color = arg_color(args, "color", [0.18, 0.19, 0.22, 1.0]);
            let width = arg_f(args, "width", 1.2);
            let clear = args.get("clear").and_then(|v| v.as_bool()).unwrap_or(false);

            let mut ops: Vec<Value> = Vec::new();
            ops.push(json!({"op":"line_ref","from":[x1,y1],"to":[x2,y2],
                "color":color,"width":width,"brush":"ink","taper":false}));
            // top line of wall
            ops.push(json!({"op":"line_ref","from":[x1,y1-height],"to":[x2,y2-height],
                "color":color,"width":width*0.9,"brush":"ink","taper":false}));
            // end caps
            ops.push(json!({"op":"line_ref","from":[x1,y1-height],"to":[x1,y1],
                "color":color,"width":width*0.9,"brush":"ink","taper":false}));
            ops.push(json!({"op":"line_ref","from":[x2,y2-height],"to":[x2,y2],
                "color":color,"width":width*0.9,"brush":"ink","taper":false}));
            // baseboard
            ops.push(json!({"op":"line_ref","from":[x1,y1+6.0],"to":[x2,y2+6.0],
                "color":color,"width":width*1.1,"brush":"ink","taper":false}));

            let ops_value = json!({"ops": seed_anchors(doc, ops)});
            let (strokes, anchor_table) = crate::kernel::compile_value_with_anchors(&ops_value)?;
            for (name, pos) in &anchor_table {
                doc.set_anchor(name, *pos);
            }
            doc.begin_undo();
            if let Some(layer) = doc.page.layers.iter_mut().find(|l| l.id == layer_id) {
                if clear {
                    layer.strokes.clear();
                }
                let count = strokes.len();
                layer.strokes.extend(strokes);
                Ok(json!({"ok": true, "layer": layer_id, "strokes": count}))
            } else {
                Err(anyhow!("could not resolve target layer"))
            }
        }

        "env_window" => {
            let layer_id = match args.get("layer").and_then(|v| v.as_str()) {
                Some(_) => ensure_layer(doc, args)
                    .ok_or_else(|| anyhow!("could not resolve target layer"))?,
                None => doc
                    .page
                    .active_layer
                    .clone()
                    .unwrap_or_else(|| doc.add_layer(None)),
            };
            let cx = arg_f(args, "cx", doc.page.width * 0.5);
            let cy = arg_f(args, "cy", doc.page.height * 0.55);
            let wdt = arg_f(args, "width", 120.0);
            let hgt = arg_f(args, "height", 100.0);
            let color = arg_color(args, "color", [0.16, 0.17, 0.20, 1.0]);
            let width = arg_f(args, "width", 1.0);
            let clear = args.get("clear").and_then(|v| v.as_bool()).unwrap_or(false);

            let mut ops: Vec<Value> = Vec::new();
            // outer frame
            ops.push(json!({"op":"line_ref","from":[cx-wdt/2.0, cy-hgt/2.0],"to":[cx+wdt/2.0, cy-hgt/2.0],
                "color":color,"width":width,"brush":"ink","taper":false}));
            ops.push(json!({"op":"line_ref","from":[cx+wdt/2.0, cy-hgt/2.0],"to":[cx+wdt/2.0, cy+hgt/2.0],
                "color":color,"width":width,"brush":"ink","taper":false}));
            ops.push(json!({"op":"line_ref","from":[cx+wdt/2.0, cy+hgt/2.0],"to":[cx-wdt/2.0, cy+hgt/2.0],
                "color":color,"width":width,"brush":"ink","taper":false}));
            ops.push(json!({"op":"line_ref","from":[cx-wdt/2.0, cy+hgt/2.0],"to":[cx-wdt/2.0, cy-hgt/2.0],
                "color":color,"width":width,"brush":"ink","taper":false}));
            // sill below frame
            ops.push(json!({"op":"line_ref","from":[cx-wdt/2.0, cy+hgt/2.0+6.0],"to":[cx+wdt/2.0, cy+hgt/2.0+6.0],
                "color":color,"width":width*1.0,"brush":"ink","taper":false}));
            // mullions + transom
            ops.push(json!({"op":"line_ref","from":[cx, cy-hgt/2.0],"to":[cx, cy+hgt/2.0],
                "color":color,"width":width*0.8,"brush":"ink","taper":false}));
            ops.push(json!({"op":"line_ref","from":[cx-wdt/2.0, cy],"to":[cx+wdt/2.0, cy],
                "color":color,"width":width*0.8,"brush":"ink","taper":false}));

            let ops_value = json!({"ops": seed_anchors(doc, ops)});
            let (strokes, anchor_table) = crate::kernel::compile_value_with_anchors(&ops_value)?;
            for (name, pos) in &anchor_table {
                doc.set_anchor(name, *pos);
            }
            doc.begin_undo();
            if let Some(layer) = doc.page.layers.iter_mut().find(|l| l.id == layer_id) {
                if clear {
                    layer.strokes.clear();
                }
                let count = strokes.len();
                layer.strokes.extend(strokes);
                Ok(json!({"ok": true, "layer": layer_id, "strokes": count}))
            } else {
                Err(anyhow!("could not resolve target layer"))
            }
        }

        "env_door" => {
            let layer_id = match args.get("layer").and_then(|v| v.as_str()) {
                Some(_) => ensure_layer(doc, args)
                    .ok_or_else(|| anyhow!("could not resolve target layer"))?,
                None => doc
                    .page
                    .active_layer
                    .clone()
                    .unwrap_or_else(|| doc.add_layer(None)),
            };
            let cx = arg_f(args, "cx", doc.page.width * 0.5);
            let cy = arg_f(args, "cy", doc.page.height * 0.6);
            let wdt = arg_f(args, "width", 90.0);
            let hgt = arg_f(args, "height", 200.0);
            let swing = arg_str(args, "swing", "right");
            let color = arg_color(args, "color", [0.16, 0.17, 0.20, 1.0]);
            let width = arg_f(args, "width", 1.0);
            let clear = args.get("clear").and_then(|v| v.as_bool()).unwrap_or(false);

            let mut ops: Vec<Value> = Vec::new();
            // door frame
            ops.push(json!({"op":"line_ref","from":[cx-wdt/2.0, cy-hgt/2.0],"to":[cx+wdt/2.0, cy-hgt/2.0],
                "color":color,"width":width,"brush":"ink","taper":false}));
            ops.push(json!({"op":"line_ref","from":[cx-wdt/2.0, cy-hgt/2.0],"to":[cx-wdt/2.0, cy+hgt/2.0],
                "color":color,"width":width,"brush":"ink","taper":false}));
            ops.push(json!({"op":"line_ref","from":[cx+wdt/2.0, cy-hgt/2.0],"to":[cx+wdt/2.0, cy+hgt/2.0],
                "color":color,"width":width,"brush":"ink","taper":false}));
            // door slab hinged on one side
            let hinge_x = if swing == "left" { cx + wdt/2.0 } else { cx - wdt/2.0 };
            let open_x = if swing == "left" { cx - wdt/2.0 } else { cx + wdt/2.0 };
            ops.push(json!({"op":"line_ref","from":[hinge_x, cy-hgt/2.0],"to":[hinge_x, cy+hgt/2.0],
                "color":color,"width":width*1.1,"brush":"ink","taper":false}));
            ops.push(json!({"op":"line_ref","from":[open_x, cy-hgt/2.0],"to":[open_x, cy+hgt/2.0],
                "color":color,"width":width*0.9,"brush":"ink","taper":false}));
            // swing arc
            ops.push(json!({"op":"arc","center":[hinge_x, cy],"radius":wdt,
                "start_deg": if swing == "left" { 270.0 } else { 90.0 },
                "end_deg": if swing == "left" { 180.0 } else { 0.0 },
                "color":color,"width":width*0.7,"brush":"ink"}));

            let ops_value = json!({"ops": seed_anchors(doc, ops)});
            let (strokes, anchor_table) = crate::kernel::compile_value_with_anchors(&ops_value)?;
            for (name, pos) in &anchor_table {
                doc.set_anchor(name, *pos);
            }
            doc.begin_undo();
            if let Some(layer) = doc.page.layers.iter_mut().find(|l| l.id == layer_id) {
                if clear {
                    layer.strokes.clear();
                }
                let count = strokes.len();
                layer.strokes.extend(strokes);
                Ok(json!({"ok": true, "layer": layer_id, "strokes": count}))
            } else {
                Err(anyhow!("could not resolve target layer"))
            }
        }

        "render_region" => {
            // Render a rectangular region of the page (optionally a single
            // layer) to PNG — fast iteration on a sub-area without re-rendering
            // the whole sheet.
            let layer_opt = args.get("layer").and_then(|v| v.as_str()).map(String::from);
            let rect = args.get("rect").and_then(|v| v.as_array()).and_then(|a| {
                if a.len() == 4 {
                    Some([
                        a[0].as_f64()? as f32,
                        a[1].as_f64()? as f32,
                        a[2].as_f64()? as f32,
                        a[3].as_f64()? as f32,
                    ])
                } else {
                    None
                }
            }).ok_or_else(|| anyhow!("render_region needs `rect` [x, y, w, h]"))?;
            let path = arg_str(args, "path", "export/region.png");
            let scale = arg_f(args, "scale", 1.5).max(0.1);
            let bg = arg_color(args, "color", [0.996, 0.988, 0.972, 1.0]);

            let mut page = doc.page.clone();
            if let Some(lname) = &layer_opt {
                page.layers.retain(|l| l.id == *lname || l.name == *lname);
            }
            page.background = bg;
            let font = FontContext::new();
            let image = render_page_aa(&page, &font, scale);

            let (iw, ih) = (image.width() as f32, image.height() as f32);
            let x = rect[0].max(0.0).min(iw) as u32;
            let y = rect[1].max(0.0).min(ih) as u32;
            let w = rect[2].max(0.0).min(iw - x as f32) as u32;
            let h = rect[3].max(0.0).min(ih - y as f32) as u32;
            if w == 0 || h == 0 {
                return Err(anyhow!("render_region rect is outside image bounds"));
            }
            let region = imageops::crop_imm(&image, x, y, w, h).to_image();
            if let Some(parent) = std::path::Path::new(&path).parent() {
                if !parent.as_os_str().is_empty() {
                    std::fs::create_dir_all(parent)?;
                }
            }
            region.save(path.as_str())?;
            Ok(json!({
                "ok": true,
                "path": path,
                "rect": [x as f32, y as f32, w as f32, h as f32],
                "size": [w as f32, h as f32],
                "scale": scale,
                "layer": layer_opt
            }))
        }

        "agent_replay" => {
            // Replay a JSON command script [{tool, params}] against the live
            // document — the headless equivalent of the draw probe, exposed to
            // agents for deterministic batch work and testing.
            let script = args
                .get("script")
                .and_then(|v| v.as_array())
                .ok_or_else(|| anyhow!("agent_replay needs `script` array of {{tool, params}} command objects"))?;
            let stop_on_error = args.get("stop_on_error").and_then(|v| v.as_bool()).unwrap_or(true);
            let mut results: Vec<Value> = Vec::with_capacity(script.len());
            let mut ok = 0usize;
            for (i, c) in script.iter().enumerate() {
                let tool = c.get("tool").and_then(|v| v.as_str()).unwrap_or("");
                let params = c.get("params").cloned().unwrap_or(Value::Null);
                match apply(doc, tool, &params) {
                    Ok(result) => {
                        ok += 1;
                        results.push(json!({"index": i, "tool": tool, "ok": true, "result": result}));
                    }
                    Err(e) => {
                        results.push(json!({"index": i, "tool": tool, "ok": false, "error": e.to_string()}));
                        if stop_on_error {
                            return Err(anyhow!("agent_replay stopped at command {i} ({tool}): {e}"));
                        }
                    }
                }
            }
            Ok(json!({"ok": true, "commands": script.len(), "ok": ok, "results": results}))
        }

        "compile_storyboard" => {
            let font = FontContext::new();
            let spec = match args.get("spec") {
                Some(v) if !v.is_null() => v.clone(),
                _ => {
                    let file = arg_str(args, "file", "");
                    if file.is_empty() {
                        return Err(anyhow!("compile_storyboard needs `spec` or `file`"));
                    }
                    let text = std::fs::read_to_string(&file)?;
                    serde_json::from_str(&text)
                        .map_err(|e| anyhow!("invalid storyboard JSON in {file}: {e}"))?
                }
            };
            let board: crate::storyboard::Storyboard = serde_json::from_value(spec)
                .map_err(|e| anyhow!("invalid storyboard spec: {e}"))?;
            let pages = board.compile(&font);
            if pages.is_empty() {
                return Err(anyhow!("storyboard produced no pages"));
            }
            let requested = args
                .get("page")
                .and_then(|v| v.as_u64())
                .unwrap_or(1)
                .max(1) as usize;
            let active = (requested - 1).min(pages.len() - 1);
            doc.begin_undo();
            doc.page = pages[active].clone();
            doc.name = board
                .pages
                .get(active)
                .map(|p| p.title.clone())
                .unwrap_or_else(|| "STORYBOARD".to_string());

            let mut images = Vec::new();
            if args.get("render").and_then(|v| v.as_bool()).unwrap_or(true) {
                let base = arg_str(args, "path", "export/storyboard");
                if let Some(parent) = std::path::Path::new(&base).parent() {
                    if !parent.as_os_str().is_empty() {
                        std::fs::create_dir_all(parent)?;
                    }
                }
                let scale = arg_f(args, "scale", 1.0).max(0.5);
                for (i, page) in pages.iter().enumerate() {
                    let path = format!("{base}-p{}.png", i + 1);
                    page.export_png_aa(&path, scale)?;
                    images.push(json!({ "page": i + 1, "path": path }));
                }
            }

            let report = board.report(&pages, &font);
            Ok(json!({
                "pages": pages.len(),
                "active_page": active + 1,
                "panels": doc.page.panels.len(),
                "bubbles": doc.page.bubbles.len(),
                "sfx": doc.page.sound_effects.len(),
                "images": images,
                "report": report
            }))
        }

        "storyboard_schema" => Ok(storyboard_schema()),

        "draw_line" => {
            let x1 = arg_f(args, "x1", 0.0);
            let y1 = arg_f(args, "y1", 0.0);

            let x2 = arg_f(args, "x2", 100.0);
            let y2 = arg_f(args, "y2", 100.0);
            let color = arg_color(args, "color", INK);
            let width = arg_f(args, "width", 3.0);
            let shape = ShapeItem::new("", ShapeKind::Line, x1, y1, x2, y2, color, width);
            push_shape(doc, shape, args);
            Ok(json!({ "ok": true }))
        }

        "draw_rect" => {
            let x = arg_f(args, "x", 0.0);
            let y = arg_f(args, "y", 0.0);
            let w = arg_f(args, "w", 100.0);
            let h = arg_f(args, "h", 100.0);
            let mut shape = ShapeItem::new(
                "",
                ShapeKind::Rect,
                x,
                y,
                x + w,
                y + h,
                arg_color(args, "color", INK),
                arg_f(args, "width", 2.0),
            );
            shape.filled = args.get("filled").and_then(|v| v.as_bool()).unwrap_or(false);
            shape.fill_color = arg_color(args, "fill", PAPER);
            push_shape(doc, shape, args);
            Ok(json!({ "ok": true }))
        }

        "draw_ellipse" => {
            let x = arg_f(args, "x", 0.0);
            let y = arg_f(args, "y", 0.0);
            let w = arg_f(args, "w", 100.0);
            let h = arg_f(args, "h", 100.0);
            let mut shape = ShapeItem::new(
                "",
                ShapeKind::Ellipse,
                x,
                y,
                x + w,
                y + h,
                arg_color(args, "color", INK),
                arg_f(args, "width", 2.0),
            );
            shape.filled = args.get("filled").and_then(|v| v.as_bool()).unwrap_or(false);
            shape.fill_color = arg_color(args, "fill", PAPER);
            push_shape(doc, shape, args);
            Ok(json!({ "ok": true }))
        }

        "fill_polygon" => {
            let points = parse_points(args.get("points"))?;
            if points.len() < 3 {
                return Err(anyhow!("fill_polygon needs at least 3 points"));
            }
            let mut shape = ShapeItem::new(
                "",
                ShapeKind::Polygon,
                0.0,
                0.0,
                0.0,
                0.0,
                arg_color(args, "color", INK),
                arg_f(args, "width", 2.0),
            );
            shape.filled = true;
            shape.fill_color = arg_color(args, "fill", PAPER);
            shape.vertices = points.iter().map(|p| [p.x, p.y]).collect();
            // Compute bounding rect from vertices.
            let min_x = shape.vertices.iter().map(|v| v[0]).fold(f32::INFINITY, f32::min);
            let min_y = shape.vertices.iter().map(|v| v[1]).fold(f32::INFINITY, f32::min);
            let max_x = shape.vertices.iter().map(|v| v[0]).fold(f32::NEG_INFINITY, f32::max);
            let max_y = shape.vertices.iter().map(|v| v[1]).fold(f32::NEG_INFINITY, f32::max);
            shape.x1 = min_x;
            shape.y1 = min_y;
            shape.x2 = max_x;
            shape.y2 = max_y;
            push_shape(doc, shape, args);
            Ok(json!({ "ok": true, "points": points.len() }))
        }

        "paint_stroke" => {
            let mut points = parse_points(args.get("points"))?;
            if points.len() < 2 {
                return Err(anyhow!("paint_stroke needs at least two points"));
            }
            let color = arg_color(args, "color", INK);
            let width = arg_f(args, "width", 5.0).max(0.5);
            let layer_id = args
                .get("layer")
                .and_then(|v| v.as_str())
                .unwrap_or(doc.page.active_layer.as_deref().unwrap_or("layer-1"))
                .to_string();
            let ok = doc.paint_stroke(&layer_id, &points, color, width);
            Ok(json!({ "ok": ok, "layer": layer_id, "points": points.len() }))
        }

        "set_layer_blend_mode" => {
            let id = args
                .get("id")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow!("set_layer_blend_mode needs an id"))?;
            let mode = match args
                .get("mode")
                .and_then(|v| v.as_str())
                .unwrap_or("normal")
                .to_ascii_lowercase()
                .as_str()
            {
                "multiply" => BlendMode::Multiply,
                "screen" => BlendMode::Screen,
                "overlay" => BlendMode::Overlay,
                "darken" => BlendMode::Darken,
                "lighten" => BlendMode::Lighten,
                "color_dodge" => BlendMode::ColorDodge,
                "color_burn" => BlendMode::ColorBurn,
                _ => BlendMode::Normal,
            };
            let ok = doc.set_layer_blend_mode(id, mode);
            Ok(json!({ "ok": ok, "id": id, "mode": mode.label() }))
        }

        "add_panel" => {
            let id = doc.add_panel(
                arg_f(args, "x", 40.0),
                arg_f(args, "y", 40.0),
                arg_f(args, "w", 400.0),
                arg_f(args, "h", 300.0),
            );
            if let Some(panel) = doc.page.find_panel_mut(&id) {
                panel.border = arg_f(args, "border", panel.border);
                panel.fill_color = arg_color(args, "fill", panel.fill_color);
            }
            Ok(json!({ "id": id }))
        }

        "layout_panels" => {
            let rows = arg_f(args, "rows", 2.0).round().clamp(1.0, 6.0) as usize;
            let cols = arg_f(args, "cols", 2.0).round().clamp(1.0, 6.0) as usize;
            let margin = arg_f(args, "margin", 32.0).max(0.0);
            let gutter = arg_f(args, "gutter", 24.0).max(0.0);
            let page_w = doc.page.width;
            let page_h = doc.page.height;
            let cell_w =
                ((page_w - margin * 2.0 - gutter * (cols as f32 - 1.0)) / cols as f32).max(20.0);
            let cell_h =
                ((page_h - margin * 2.0 - gutter * (rows as f32 - 1.0)) / rows as f32).max(20.0);
            doc.begin_undo();
            doc.page.panels.clear();
            let mut n = 0;
            for row in 0..rows {
                for col in 0..cols {
                    n += 1;
                    let x = margin + col as f32 * (cell_w + gutter);
                    let y = margin + row as f32 * (cell_h + gutter);
                    doc.page
                        .panels
                        .push(Panel::new(format!("panel-{n}"), x, y, cell_w, cell_h));
                }
            }
            Ok(json!({
                "panels": doc.page.panels.len(),
                "cell": [cell_w, cell_h]
            }))
        }

        "layout_3panel_row" => {
            let margin = arg_f(args, "margin", 32.0).max(0.0);
            let gutter = arg_f(args, "gutter", 24.0).max(0.0);
            let page_w = doc.page.width;
            let page_h = doc.page.height;
            let cell_w = ((page_w - margin * 2.0 - gutter * 2.0) / 3.0).max(20.0);
            let cell_h = (page_h - margin * 2.0).max(20.0);
            doc.begin_undo();
            doc.page.panels.clear();
            for i in 0..3 {
                let x = margin + i as f32 * (cell_w + gutter);
                doc.page.panels.push(Panel::new(
                    format!("panel-{}", i + 1),
                    x, margin, cell_w, cell_h,
                ));
            }
            Ok(json!({ "panels": 3, "cell": [cell_w, cell_h] }))
        }

        "layout_4panel_grid" => {
            let margin = arg_f(args, "margin", 32.0).max(0.0);
            let gutter = arg_f(args, "gutter", 24.0).max(0.0);
            let page_w = doc.page.width;
            let page_h = doc.page.height;
            let cell_w = ((page_w - margin * 2.0 - gutter) / 2.0).max(20.0);
            let cell_h = ((page_h - margin * 2.0 - gutter) / 2.0).max(20.0);
            doc.begin_undo();
            doc.page.panels.clear();
            for row in 0..2 {
                for col in 0..2 {
                    let x = margin + col as f32 * (cell_w + gutter);
                    let y = margin + row as f32 * (cell_h + gutter);
                    doc.page.panels.push(Panel::new(
                        format!("panel-{}", row * 2 + col + 1),
                        x, y, cell_w, cell_h,
                    ));
                }
            }
            Ok(json!({ "panels": 4, "cell": [cell_w, cell_h] }))
        }

        "layout_6panel_grid" => {
            let margin = arg_f(args, "margin", 32.0).max(0.0);
            let gutter = arg_f(args, "gutter", 24.0).max(0.0);
            let page_w = doc.page.width;
            let page_h = doc.page.height;
            let cell_w = ((page_w - margin * 2.0 - gutter) / 2.0).max(20.0);
            let cell_h = ((page_h - margin * 2.0 - gutter * 2.0) / 3.0).max(20.0);
            doc.begin_undo();
            doc.page.panels.clear();
            for row in 0..3 {
                for col in 0..2 {
                    let x = margin + col as f32 * (cell_w + gutter);
                    let y = margin + row as f32 * (cell_h + gutter);
                    doc.page.panels.push(Panel::new(
                        format!("panel-{}", row * 2 + col + 1),
                        x, y, cell_w, cell_h,
                    ));
                }
            }
            Ok(json!({ "panels": 6, "cell": [cell_w, cell_h] }))
        }

        "layout_splash" => {
            let margin = arg_f(args, "margin", 32.0).max(0.0);
            let page_w = doc.page.width;
            let page_h = doc.page.height;
            doc.begin_undo();
            doc.page.panels.clear();
            doc.page.panels.push(Panel::new(
                "panel-1",
                margin, margin, page_w - margin * 2.0, page_h - margin * 2.0,
            ));
            Ok(json!({ "panels": 1, "cell": [page_w - margin * 2.0, page_h - margin * 2.0] }))
        }

        "add_bubble" => {
            let id = doc.add_bubble(
                arg_f(args, "x", 60.0),
                arg_f(args, "y", 60.0),
                arg_f(args, "w", 240.0),
                arg_f(args, "h", 100.0),
                args.get("text").and_then(|v| v.as_str()).unwrap_or("TEXT"),
                BubbleShape::Round,
            );
            if let Some(bubble) = doc.page.find_bubble_mut(&id) {
                bubble.shape = shape_from(args.get("shape").and_then(|v| v.as_str()));
            }
            Ok(json!({ "id": id }))
        }

        "add_sfx" => {
            let id = doc.add_sfx(
                arg_f(args, "x", 80.0),
                arg_f(args, "y", 120.0),
                args.get("text").and_then(|v| v.as_str()).unwrap_or("BOOM"),
            );
            if let Some(sfx) = doc.page.find_sfx_mut(&id) {
                sfx.scale = arg_f(args, "scale", sfx.scale);
                sfx.rotation = arg_f(args, "rotation", sfx.rotation);
                sfx.color = arg_color(args, "color", sfx.color);
            }
            Ok(json!({ "id": id }))
        }

        "add_text" => {
            doc.begin_undo();
            let id = doc.page.next_id("text");
            let mut text = TextItem::new(
                id.clone(),
                args.get("text").and_then(|v| v.as_str()).unwrap_or("TEXT"),
                arg_f(args, "x", 80.0),
                arg_f(args, "y", 120.0),
                arg_f(args, "size", 24.0),
            );
            text.color = arg_color(args, "color", INK);
            doc.page.push_text(text);
            Ok(json!({ "id": id }))
        }

        "add_layer" => {
            let id = doc.add_layer(args.get("name").and_then(|v| v.as_str()).map(String::from));
            Ok(json!({ "id": id }))
        }

        "select_layer" => {
            let id = arg_str(args, "id", "");
            if doc.set_active_layer(&id) {
                Ok(json!({ "active": id }))
            } else {
                Err(anyhow!("no layer with id {id}"))
            }
        }

        "set_layer" => {
            let id = arg_str(args, "id", &doc.page.active_layer.clone().unwrap_or_default());
            if !doc.page.layers.iter().any(|l| l.id == id) {
                return Err(anyhow!("no layer with id {id}"));
            }
            doc.begin_undo();
            if let Some(layer) = doc.page.layers.iter_mut().find(|l| l.id == id) {
                if let Some(v) = args.get("visible").and_then(|v| v.as_bool()) {
                    layer.visible = v;
                }
                if let Some(v) = args.get("opacity").and_then(|v| v.as_f64()) {
                    layer.opacity = (v as f32).clamp(0.0, 1.0);
                }
                if let Some(v) = args.get("name").and_then(|v| v.as_str()) {
                    layer.name = v.to_string();
                }
            }
            Ok(json!({ "ok": true }))
        }

        "delete_layer" => {
            let id = arg_str(args, "id", "");
            if doc.delete_layer(&id) {
                Ok(json!({ "ok": true }))
            } else {
                Err(anyhow!("cannot delete layer {id}"))
            }
        }

        "clear_layer" => {
            let id = arg_str(args, "id", &doc.page.active_layer.clone().unwrap_or_default());
            if doc.clear_layer(&id) {
                Ok(json!({ "ok": true }))
            } else {
                Err(anyhow!("no layer with id {id}"))
            }
        }

        "move_element" => {
            let kind = arg_str(args, "kind", "");
            let id = arg_str(args, "id", "");
            let dx = arg_f(args, "dx", 0.0);
            let dy = arg_f(args, "dy", 0.0);
            move_element(doc, &kind, &id, dx, dy)?;
            Ok(json!({ "ok": true }))
        }

        "set_element" => {
            let kind = arg_str(args, "kind", "");
            let id = arg_str(args, "id", "");
            let fields = args.get("fields").cloned().unwrap_or(json!({}));
            set_element(doc, &kind, &id, &fields)?;
            Ok(json!({ "ok": true }))
        }

        "delete_element" => {
            let kind = arg_str(args, "kind", "");
            let id = arg_str(args, "id", "");
            doc.begin_undo();
            match kind.as_str() {
                "panel" => doc.page.panels.retain(|p| p.id != id),
                "bubble" => doc.page.bubbles.retain(|b| b.id != id),
                "sfx" => doc.page.sound_effects.retain(|s| s.id != id),
                "text" => {
                    for layer in &mut doc.page.layers {
                        layer.texts.retain(|t| t.id != id);
                    }
                }
                _ => return Err(anyhow!("unknown element kind {kind}")),
            }
            Ok(json!({ "ok": true }))
        }

        "set_page" => {
            doc.begin_undo();
            if let Some(v) = args.get("width").and_then(|v| v.as_f64()) {
                doc.page.width = (v as f32).max(32.0);
            }
            if let Some(v) = args.get("height").and_then(|v| v.as_f64()) {
                doc.page.height = (v as f32).max(32.0);
            }
            if args.get("background").is_some() {
                doc.page.background = arg_color(args, "background", PAPER);
            }
            Ok(json!({ "width": doc.page.width, "height": doc.page.height }))
        }

        "undo" => Ok(json!({ "ok": doc.undo() })),
        "redo" => Ok(json!({ "ok": doc.redo() })),

        "clear_page" => {
            doc.begin_undo();
            doc.page.panels.clear();
            doc.page.bubbles.clear();
            doc.page.sound_effects.clear();
            doc.page.image_instances.clear();
            for layer in &mut doc.page.layers {
                layer.strokes.clear();
                layer.shapes.clear();
                layer.texts.clear();
                layer.raster = None;
            }
            Ok(json!({ "ok": true }))
        }

        "export_svg" => {
            let path = args
                .get("path")
                .and_then(|v| v.as_str())
                .unwrap_or("export/agent.svg")
                .to_string();
            doc.export_svg(&path)?;
            Ok(json!({ "path": path }))
        }

        "save_project" => {
            let path = args
                .get("path")
                .and_then(|v| v.as_str())
                .unwrap_or("export/project.solemn.json")
                .to_string();
            doc.save(&path)?;
            Ok(json!({ "path": path }))
        }

        "load_project" => {
            let path = args
                .get("path")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow!("load_project needs a path"))?
                .to_string();
            let loaded = Document::load(&path)?;
            *doc = loaded;
            Ok(json!({ "path": path, "items": doc.page.total_items() }))
        }

        "load_demo" => {
            *doc = crate::document::demo_document();
            Ok(json!({ "ok": true }))
        }

        "import_image" => {
            let path = args
                .get("path")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow!("import_image needs a path"))?
                .to_string();
            let x = arg_f(args, "x", 100.0);
            let y = arg_f(args, "y", 100.0);
            let width = arg_f(args, "width", 0.0);
            let height = arg_f(args, "height", 0.0);
            let id = doc.import_image(&path, x, y, width, height)?;
            Ok(json!({ "id": id, "path": path }))
        }

        "export_png" => {
            let path = args
                .get("path")
                .and_then(|v| v.as_str())
                .unwrap_or("export/solemn4d.png")
                .to_string();
            let scale = arg_f(args, "scale", 2.0).max(0.5);
            doc.page.export_png(&path, scale)?;
            Ok(json!({ "path": path, "scale": scale }))
        }

        "ai_generate_panel" => {
            let prompt = args
                .get("prompt")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow!("ai_generate_panel needs a prompt"))?
                .to_string();
            let x = arg_f(args, "x", 100.0);
            let y = arg_f(args, "y", 100.0);
            let width = arg_f(args, "width", 400.0).max(50.0);
            let height = arg_f(args, "height", 300.0).max(50.0);
            let endpoint = args.get("endpoint").and_then(|v| v.as_str());
            if let Some(ep) = endpoint {
                match http_post_image(&ep, &prompt) {
                    Ok(saved_path) => {
                        let placed_id = doc.import_image(&saved_path, x, y, width, height)?;
                        let note = format!("generated from {}", ep);
                        return Ok(json!({ "id": placed_id, "prompt": prompt, "note": note }));
                    }
                    Err(err) => {
                        // fallback: place a red placeholder panel so the page isn't blank
                        let placed_id = doc.add_panel(x, y, width, height);
                        if let Some(p) = doc.page.find_panel_mut(&placed_id) {
                            p.fill_color = [0.86, 0.15, 0.15, 1.0];
                            p.border_color = INK;
                        }
                        let note = format!("endpoint unreachable ({err}), placeholder placed");
                        return Ok(json!({ "id": placed_id, "prompt": prompt, "note": note }));
                    }
                }
            } else {
                let placed_id = doc.add_panel(x, y, width, height);
                if let Some(p) = doc.page.find_panel_mut(&placed_id) {
                    p.fill_color = [0.2, 0.25, 0.3, 1.0];
                    p.border_color = INK;
                }
                let note = "no endpoint configured; placeholder placed".to_string();
                return Ok(json!({ "id": placed_id, "prompt": prompt, "note": note }));
            }
        }

        "add_perspective_ruler" => {
            let points: Vec<(f32, f32)> = args
                .get("vanishing_points")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|p| {
                            let x = p.get(0).and_then(|v| v.as_f64()).map(|v| v as f32)?;
                            let y = p.get(1).and_then(|v| v.as_f64()).map(|v| v as f32)?;
                            Some((x, y))
                        })
                        .collect()
                })
                .unwrap_or_default();
            let horizon_y = arg_f(args, "horizon_y", 360.0);
            let color = arg_color(args, "color", [0.86, 0.15, 0.15, 0.5]);
            let kind = match points.len() {
                1 => PerspectiveKind::OnePoint,
                2 => PerspectiveKind::TwoPoint,
                _ => PerspectiveKind::ThreePoint,
            };
            let id = doc.page.next_id("perspective");
            doc.page.perspective_rulers.push(PerspectiveRuler::new(
                &id, kind, points.clone(), horizon_y,
            ));
            if let Some(r) = doc.page.find_perspective_ruler_mut(&id) {
                r.color = color;
            }
            Ok(json!({ "id": id, "kind": format!("{:?}", kind), "points": points.len() }))
        }

        "add_screentone" => {
            let x = arg_f(args, "x", 40.0);
            let y = arg_f(args, "y", 40.0);
            let w = arg_f(args, "w", 200.0).max(20.0);
            let h = arg_f(args, "h", 200.0).max(20.0);
            let lpi = arg_f(args, "lines_per_inch", 60.0).max(10.0);
            let density = arg_f(args, "density", 0.5).clamp(0.0, 1.0);
            let angle = arg_f(args, "angle", 45.0);
            let color = arg_color(args, "color", [0.07, 0.09, 0.12, 1.0]);
            let id = doc.page.next_id("tone");
            doc.page.screentones.push(Screentone::new(&id, x, y, w, h));
            if let Some(t) = doc.page.find_screentone_mut(&id) {
                t.lines_per_inch = lpi;
                t.density = density;
                t.angle = angle;
                t.color = color;
            }
            Ok(json!({ "id": id, "lpi": lpi, "density": density, "angle": angle }))
        }

        "add_effect_lines" => {
            let cx = arg_f(args, "cx", 540.0);
            let cy = arg_f(args, "cy", 360.0);
            let radius = arg_f(args, "radius", 200.0).max(20.0);
            let count = arg_f(args, "count", 12.0).round() as usize;
            let width = arg_f(args, "width", 2.0).max(0.5);
            let color = arg_color(args, "color", [0.86, 0.15, 0.15, 1.0]);
            let id = doc.page.next_id("fx");
            doc.page.effect_lines.push(EffectLines::new(&id, cx, cy, radius, count));
            if let Some(e) = doc.page.find_effect_lines_mut(&id) {
                e.width = width;
                e.color = color;
            }
            Ok(json!({ "id": id, "count": count, "radius": radius }))
        }

        "cut_panel" => {
            let panel_id = args
                .get("panel_id")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow!("cut_panel needs a panel_id"))?
                .to_string();
            let x1 = arg_f(args, "x1", 0.0);
            let y1 = arg_f(args, "y1", 0.0);
            let x2 = arg_f(args, "x2", 0.0);
            let y2 = arg_f(args, "y2", 0.0);
            let gutter = arg_f(args, "gutter", 4.0).max(0.0);
            let Some(panel) = doc.page.find_panel(&panel_id).cloned() else {
                return Err(anyhow!("no panel {panel_id}"));
            };
            doc.begin_undo();
            // Remove original panel
            doc.page.panels.retain(|p| p.id != panel_id);
            // Compute the cut line in panel-local space, split into two rects
            let (px, py, pw, ph) = (panel.x, panel.y, panel.width, panel.height);
            // Line from (x1,y1) to (x2,y2) - split by which side of line each corner is on
            let line_dx = x2 - x1;
            let line_dy = y2 - y1;
            let side = |px: f32, py: f32| -> f32 {
                (line_dx * (py - y1) - line_dy * (px - x1))
            };
            let corners = [
                (px, py, side(px, py)),
                (px + pw, py, side(px + pw, py)),
                (px + pw, py + ph, side(px + pw, py + ph)),
                (px, py + ph, side(px, py + ph)),
            ];
            let pos: Vec<(f32, f32)> = corners.iter().filter(|(_, _, s)| *s >= 0.0).map(|(x, y, _)| (*x, *y)).collect();
            let neg: Vec<(f32, f32)> = corners.iter().filter(|(_, _, s)| *s < 0.0).map(|(x, y, _)| (*x, *y)).collect();
            if pos.len() >= 2 && neg.len() >= 2 {
                // Simple axis-aligned split fallback: cut at midpoint of line
                let mx = (x1 + x2) / 2.0;
                let my = (y1 + y2) / 2.0;
                let cut_x = mx.clamp(px, px + pw);
                let cut_y = my.clamp(py, py + ph);
                let left_w = (cut_x - px - gutter).max(20.0);
                let right_w = (px + pw - cut_x - gutter).max(20.0);
                let top_h = (cut_y - py - gutter).max(20.0);
                let bottom_h = (py + ph - cut_y - gutter).max(20.0);
                let id1 = doc.page.next_id("panel");
                let id2 = doc.page.next_id("panel");
                doc.page.panels.push(Panel::new(&id1, px, py, left_w, top_h));
                doc.page.panels.push(Panel::new(&id2, cut_x + gutter, py, right_w, top_h));
                doc.page.panels.push(Panel::new(&format!("{id1}-b"), px, cut_y + gutter, left_w, bottom_h));
                doc.page.panels.push(Panel::new(&format!("{id2}-b"), cut_x + gutter, cut_y + gutter, right_w, bottom_h));
                Ok(json!({ "ok": true, "panels": doc.page.panels.len() }))
            } else {
                Err(anyhow!("cut line does not split panel into two sides"))
            }
        }

        "agent_begin_session" => agent_begin_session(doc, args),
        "agent_draw_stroke" => agent_draw_stroke(doc, args),
        "agent_end_session" => agent_end_session(doc, args),
        "image_to_path" => {
            let path = args
                .get("path")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow!("image_to_path needs a path"))?
                .to_string();
            let threshold = arg_f(args, "threshold", 128.0) as u8;
            let epsilon = arg_f(args, "epsilon", 2.0);
            let samples = arg_f(args, "samples_per_segment", 4.0) as usize;
            let layer = args.get("layer").and_then(|v| v.as_str());
            let strokes = vectorize::image_to_strokes(&path, threshold, epsilon, samples)?;
            let mut total = 0;
            for stroke in &strokes {
                let points: Vec<Point> = stroke.points.clone();
                let color = stroke.color;
                let width = stroke.width;
                let layer_id = layer.unwrap_or(doc.page.active_layer.as_deref().unwrap_or("layer-1")).to_string();
                doc.begin_undo();
                doc.add_stroke(crate::stroke::Stroke::from_points(points, color, width, crate::stroke::BrushType::Ink));
                total += 1;
            }
            Ok(json!({ "ok": true, "path": path, "strokes": total, "layer": layer }))
        }
        "lazy_brush_stroke" => {
            let mut points = parse_points(args.get("points"))?;
            if points.len() < 2 {
                return Err(anyhow!("lazy_brush_stroke needs at least two points"));
            }
            let color = arg_color(args, "color", [0.07, 0.09, 0.12, 1.0]);
            let width = arg_f(args, "width", 4.0).max(0.5);
            let radius = arg_f(args, "radius", 12.0);
            let smooth = arg_f(args, "smooth", 0.6).clamp(0.0, 1.0);
            let layer = args.get("layer").and_then(|v| v.as_str());
            let mut brush = smooth::LazyBrush::new(smooth::LazyBrushConfig {
                radius,
                min_sample_dist: 2.0,
                smooth,
                ..Default::default()
            });
            for p in &points {
                brush.feed(p.x, p.y, p.pressure, None);
            }
            let stroke = brush.into_stroke(color, width);
            let smoothed = smooth::smooth_stroke(&stroke, 3);
            let tapered = smooth::apply_taper(&smoothed, 0.6);
            let layer_id = layer.unwrap_or(doc.page.active_layer.as_deref().unwrap_or("layer-1")).to_string();
            doc.begin_undo();
            let points_count = tapered.points.len();
            doc.add_stroke(tapered);
            Ok(json!({ "ok": true, "layer": layer_id, "points": points_count }))
        }
        "replay_path" => {
            let mut points = parse_points(args.get("points"))?;
            if points.len() < 2 {
                return Err(anyhow!("replay_path needs at least two points"));
            }
            let color = arg_color(args, "color", [0.07, 0.09, 0.12, 1.0]);
            let width = arg_f(args, "width", 2.0).max(0.5);
            let layer = args.get("layer").and_then(|v| v.as_str());
            let layer_id = layer.unwrap_or(doc.page.active_layer.as_deref().unwrap_or("layer-1")).to_string();
            doc.begin_undo();
            let points_count = points.len();
            doc.add_stroke(crate::stroke::Stroke::from_points(points, color, width, crate::stroke::BrushType::Ink));
            Ok(json!({ "ok": true, "layer": layer_id, "points": points_count }))
        }
        "create_character" => {
            let id = args
                .get("id")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow!("create_character needs an id"))?
                .to_string();
            let name = args
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or(&id)
                .to_string();
            let height = arg_f(args, "height", 180.0).max(10.0);
            if doc.characters.iter().any(|c| c.id == id) {
                return Err(anyhow!("character {id} already exists"));
            }
            doc.begin_undo();
            doc.characters.push(CharacterModel::new(&id, &name, height));
            Ok(json!({ "ok": true, "id": id, "name": name, "height": height }))
        }
        "add_character_pose" => {
            let character_id = args
                .get("character_id")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow!("add_character_pose needs a character_id"))?
                .to_string();
            let pose_id = args
                .get("pose_id")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow!("add_character_pose needs a pose_id"))?
                .to_string();
            let pose_name = args
                .get("pose_name")
                .and_then(|v| v.as_str())
                .unwrap_or(&pose_id)
                .to_string();
            let x = arg_f(args, "x", 100.0);
            let y = arg_f(args, "y", 100.0);
            let scale = arg_f(args, "scale", 1.0).max(0.1);
            let strokes = args
                .get("strokes")
                .and_then(Value::as_array)
                .map(|strokes| {
                    strokes
                        .iter()
                        .enumerate()
                        .map(|(index, stroke)| {
                            let points = parse_points(stroke.get("points"))?;
                            if points.len() < 2 {
                                return Err(anyhow!("pose stroke {index} needs at least two points"));
                            }
                            let color_role = match stroke.get("color_role").and_then(Value::as_str) {
                                Some(role) => Some(serde_json::from_value::<CharacterColorRole>(json!(role))
                                    .map_err(|_| anyhow!("unknown character color role {role}"))?),
                                None => None,
                            };
                            Ok(PoseStroke {
                                id: stroke.get("id").and_then(Value::as_str)
                                    .map(str::to_string).unwrap_or_else(|| format!("{pose_id}-{index}")),
                                points: points.into_iter().map(|point| (point.x, point.y)).collect(),
                                color: arg_color(stroke, "color", INK),
                                width: arg_f(stroke, "width", 2.0).max(0.25),
                                color_role,
                            })
                        })
                        .collect::<Result<Vec<_>>>()
                })
                .transpose()?
                .unwrap_or_default();
            let character_index = doc
                .characters
                .iter()
                .position(|character| character.id == character_id)
                .ok_or_else(|| anyhow!("character {character_id} not found"))?;
            doc.begin_undo();
            doc.characters[character_index].add_pose(CharacterPose {
                id: pose_id.clone(),
                name: pose_name.clone(),
                view_type: ViewType::Front,
                transform: Transform::new(x, y).with_scale(scale),
                strokes,
            });
            Ok(json!({ "ok": true, "character_id": character_id, "pose_id": pose_id, "name": pose_name }))
        }
        "set_character_color" => {
            let character_id = args
                .get("character_id")
                .and_then(Value::as_str)
                .ok_or_else(|| anyhow!("set_character_color needs a character_id"))?
                .to_string();
            let role_name = args
                .get("role")
                .and_then(Value::as_str)
                .ok_or_else(|| anyhow!("set_character_color needs a role"))?;
            let role = serde_json::from_value::<CharacterColorRole>(json!(role_name))
                .map_err(|_| anyhow!("unknown character color role {role_name}"))?;
            let color = arg_color(args, "color", INK);
            let character_index = doc
                .characters
                .iter()
                .position(|character| character.id == character_id)
                .ok_or_else(|| anyhow!("character {character_id} not found"))?;
            doc.begin_undo();
            role.set_color(&mut doc.characters[character_index].palette, color);
            let mut recolored = 0usize;
            for layer in &mut doc.page.layers {
                for stroke in &mut layer.strokes {
                    if stroke.character_id.as_deref() == Some(character_id.as_str())
                        && stroke.character_color_role == Some(role)
                    {
                        stroke.color = color;
                        recolored += 1;
                    }
                }
            }
            Ok(json!({
                "ok": true,
                "character_id": character_id,
                "role": role_name,
                "color": color,
                "recolored_strokes": recolored
            }))
        }
        "place_character" => {
            let character_id = args
                .get("character_id")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow!("place_character needs a character_id"))?
                .to_string();
            let pose_id = args.get("pose_id").and_then(|v| v.as_str());
            let x = arg_f(args, "x", 100.0);
            let y = arg_f(args, "y", 100.0);
            let scale = arg_f(args, "scale", 1.0).max(0.1);
            let layer = args.get("layer").and_then(|v| v.as_str());
            let character = doc
                .characters
                .iter()
                .find(|c| c.id == character_id)
                .cloned()
                .ok_or_else(|| anyhow!("character {character_id} not found"))?;
            let pose = if let Some(pid) = pose_id {
                character.poses.iter().find(|p| p.id == pid).cloned()
            } else {
                character.poses.first().cloned()
            };
            let Some(pose) = pose else {
                return Err(anyhow!("character {character_id} has no poses"));
            };
            let layer_id = layer.unwrap_or(doc.page.active_layer.as_deref().unwrap_or("layer-1")).to_string();
            // Place the pose strokes on the page, scaled and positioned
            doc.begin_undo();
            let mut placed = 0;
            for stroke in &pose.strokes {
                let points: Vec<Point> = stroke
                    .points
                    .iter()
                    .map(|(px, py)| Point::with_pressure(x + px * scale, y + py * scale, 1.0))
                    .collect();
                let color = stroke.color_role
                    .map(|role| role.color(&character.palette))
                    .unwrap_or(stroke.color);
                let mut placed_stroke = crate::stroke::Stroke::from_points(
                    points,
                    color,
                    stroke.width * scale,
                    crate::stroke::BrushType::Ink,
                );
                placed_stroke.character_id = Some(character_id.clone());
                placed_stroke.character_color_role = stroke.color_role;
                doc.add_stroke(placed_stroke);
                placed += 1;
            }
            Ok(json!({ "ok": true, "character_id": character_id, "pose_id": pose.id, "layer": layer_id, "strokes": placed }))
        }

        "reference_underlay" => {
            let path = args
                .get("path")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow!("reference_underlay needs a path"))?
                .to_string();
            let x = arg_f(args, "x", 0.0);
            let y = arg_f(args, "y", 0.0);
            let width = arg_f(args, "width", 0.0);
            let height = arg_f(args, "height", 0.0);
            let opacity = arg_f(args, "opacity", 0.25).clamp(0.0, 1.0);
            let layer_name = arg_str(args, "layer", "REFERENCE");
            let layer_id = doc.add_layer(Some(layer_name.clone()));
            if let Some(layer) = doc.page.layers.iter_mut().find(|l| l.id == layer_id) {
                layer.opacity = opacity;
                layer.reference_path = Some(std::path::PathBuf::from(&path));
                layer.reference_opacity = opacity;
            }
            Ok(json!({
                "ok": true,
                "layer": layer_id,
                "path": path,
                "x": x,
                "y": y,
                "width": width,
                "height": height,
                "opacity": opacity
            }))
        }

        "measure_distance" => {
            let a = args
                .get("a")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow!("measure_distance needs anchor 'a'"))?;
            let b = args
                .get("b")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow!("measure_distance needs anchor 'b'"))?;
            let table = doc.anchor_table();
            let pa = table.get(a).ok_or_else(|| anyhow!("anchor '{a}' not found"))?;
            let pb = table.get(b).ok_or_else(|| anyhow!("anchor '{b}' not found"))?;
            let dx = pb[0] - pa[0];
            let dy = pb[1] - pa[1];
            let dist = (dx * dx + dy * dy).sqrt();
            Ok(json!({ "a": a, "b": b, "dx": dx, "dy": dy, "distance": dist }))
        }

        "measure_angle" => {
            let a1 = args.get("a1").and_then(|v| v.as_str()).ok_or_else(|| anyhow!("measure_angle needs a1"))?;
            let a2 = args.get("a2").and_then(|v| v.as_str()).ok_or_else(|| anyhow!("measure_angle needs a2"))?;
            let b1 = args.get("b1").and_then(|v| v.as_str()).ok_or_else(|| anyhow!("measure_angle needs b1"))?;
            let b2 = args.get("b2").and_then(|v| v.as_str()).ok_or_else(|| anyhow!("measure_angle needs b2"))?;
            let table = doc.anchor_table();
            let p1 = table.get(a1).ok_or_else(|| anyhow!("anchor '{a1}' not found"))?;
            let p2 = table.get(a2).ok_or_else(|| anyhow!("anchor '{a2}' not found"))?;
            let p3 = table.get(b1).ok_or_else(|| anyhow!("anchor '{b1}' not found"))?;
            let p4 = table.get(b2).ok_or_else(|| anyhow!("anchor '{b2}' not found"))?;
            let v1 = [p2[0] - p1[0], p2[1] - p1[1]];
            let v2 = [p4[0] - p3[0], p4[1] - p3[1]];
            let dot = v1[0] * v2[0] + v1[1] * v2[1];
            let mag1 = (v1[0] * v1[0] + v1[1] * v1[1]).sqrt();
            let mag2 = (v2[0] * v2[0] + v2[1] * v2[1]).sqrt();
            let cos = (dot / (mag1 * mag2)).clamp(-1.0, 1.0);
            let angle = cos.acos().to_degrees();
            Ok(json!({ "a1": a1, "a2": a2, "b1": b1, "b2": b2, "angle_deg": angle }))
        }

        "check_proportion" => {
            let region = args
                .get("region")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow!("check_proportion needs a region"))?;
            let table = doc.anchor_table();
            match region {
                "head" => {
                    let top = args.get("head_top").and_then(|v| v.as_str()).ok_or_else(|| anyhow!("head region needs head_top"))?;
                    let bottom = args.get("head_bottom").and_then(|v| v.as_str()).ok_or_else(|| anyhow!("head region needs head_bottom"))?;
                    let pt = table.get(top).ok_or_else(|| anyhow!("anchor '{top}' not found"))?;
                    let pb = table.get(bottom).ok_or_else(|| anyhow!("anchor '{bottom}' not found"))?;
                    let head_h = (pb[1] - pt[1]).abs();
                    Ok(json!({ "region": "head", "head_height": head_h, "canon": "head_unit", "ok": true }))
                }
                "figure_8head" => {
                    let top = args.get("head_top").and_then(|v| v.as_str()).ok_or_else(|| anyhow!("figure_8head needs head_top"))?;
                    let bottom = args.get("head_bottom").and_then(|v| v.as_str()).ok_or_else(|| anyhow!("figure_8head needs head_bottom"))?;
                    let pt = table.get(top).ok_or_else(|| anyhow!("anchor '{top}' not found"))?;
                    let pb = table.get(bottom).ok_or_else(|| anyhow!("anchor '{bottom}' not found"))?;
                    let head_h = (pb[1] - pt[1]).abs();
                    let total_h = head_h * 8.0;
                    Ok(json!({ "region": "figure_8head", "head_height": head_h, "total_height": total_h, "heads": 8.0, "ok": true }))
                }
                "five_eye" => {
                    let eye_l = args.get("eye_l").and_then(|v| v.as_str()).ok_or_else(|| anyhow!("five_eye needs eye_l"))?;
                    let eye_r = args.get("eye_r").and_then(|v| v.as_str()).ok_or_else(|| anyhow!("five_eye needs eye_r"))?;
                    let pl = table.get(eye_l).ok_or_else(|| anyhow!("anchor '{eye_l}' not found"))?;
                    let pr = table.get(eye_r).ok_or_else(|| anyhow!("anchor '{eye_r}' not found"))?;
                    let eye_w = (pr[0] - pl[0]).abs();
                    let face_w = eye_w * 5.0;
                    Ok(json!({ "region": "five_eye", "eye_width": eye_w, "face_width": face_w, "ok": true }))
                }
                other => Err(anyhow!("unknown region '{other}'")),
            }
        }

        "critique_head" => {
            let head = args
                .get("head")
                .and_then(|v| v.as_str())
                .unwrap_or("hc")
                .to_string();
            let tolerance = arg_f(args, "tolerance", 0.05);
            let table = doc.anchor_table();
            // Resolve a landmark: try "<prefix>_<suffix>", "<head>_<suffix>",
            // then the bare "<suffix>" so both prefixed and global landmark
            // names work.
            let pick = |suffix: &str| -> Option<[f32; 2]> {
                table
                    .get(&format!("{head}_{suffix}"))
                    .or_else(|| table.get(&format!("head_{suffix}")))
                    .or_else(|| table.get(suffix))
                    .copied()
            };
            let mut issues: Vec<String> = Vec::new();
            if let (Some(pt), Some(pb)) = (pick("head_top"), pick("chin")) {
                let head_h = (pb[1] - pt[1]).abs();
                if head_h > 1.0 {
                    let check = |name: &str, expected: f32, label: &str, issues: &mut Vec<String>| {
                        if let Some(p) = pick(name) {
                            let frac = (p[1] - pt[1]) / head_h;
                            if (frac - expected).abs() > tolerance {
                                issues.push(format!(
                                    "{label} at {:.1}% of head height (expected ~{:.1}%)",
                                    frac * 100.0,
                                    expected * 100.0
                                ));
                            }
                        }
                    };
                    check("eye_l", 0.52, "eye line", &mut issues);
                    check("nose", 0.75, "nose", &mut issues);
                    check("mouth", 0.875, "mouth", &mut issues);
                    // Five-eye canon: the two eye centres sit ~2 eye-widths
                    // apart, so face width / centre-span ≈ 2.5.
                    if let (Some(el), Some(er)) = (pick("eye_l"), pick("eye_r")) {
                        let eye_span = (er[0] - el[0]).abs();
                        let head_w = head_h * 0.81;
                        if eye_span > 1.0 {
                            let ratio = head_w / eye_span;
                            if (ratio - 2.5).abs() > 0.45 {
                                issues.push(format!(
                                    "eye centres {:.2} face-widths apart (canon ~2.5; five-eye rule)",
                                    ratio
                                ));
                            }
                        }
                    }
                }
            } else {
                issues.push(format!("missing head landmarks for '{head}' (run construction_head first)"));
            }
            if issues.is_empty() {
                Ok(json!({ "ok": true, "head": head, "issues": [], "message": "head proportions within tolerance" }))
            } else {
                Ok(json!({ "ok": false, "head": head, "issues": issues, "message": format!("{} proportion issue(s) found", issues.len()) }))
            }
        }

        "critique_figure" => {
            let skeleton = args
                .get("skeleton")
                .and_then(|v| v.as_str())
                .unwrap_or("fig")
                .to_string();
            let tolerance = arg_f(args, "tolerance", 0.05);
            let table = doc.anchor_table();
            let pick = |suffix: &str| -> Option<[f32; 2]> {
                table
                    .get(&format!("{skeleton}_{suffix}"))
                    .or_else(|| table.get(suffix))
                    .copied()
            };
            let mut issues: Vec<String> = Vec::new();
            if let (Some(pt), Some(pb)) = (pick("head_top"), pick("chin")) {
                let head_h = (pb[1] - pt[1]).abs();
                if head_h > 1.0 {
                    let check = |name: &str, expected_heads: f32, label: &str, issues: &mut Vec<String>| {
                        if let Some(p) = pick(name) {
                            let heads = (p[1] - pt[1]) / head_h;
                            if (heads - expected_heads).abs() > tolerance * expected_heads.max(1.0) {
                                issues.push(format!(
                                    "{label} at {:.2} heads down (expected ~{:.2})",
                                    heads, expected_heads
                                ));
                            }
                        }
                    };
                    check("neck_top", 1.12, "neck/shoulder line", &mut issues);
                    check("chest", 2.02, "chest", &mut issues);
                    check("waist", 3.02, "waist", &mut issues);
                    check("hips", 3.92, "hips/crotch", &mut issues);
                    check("knee_l", 5.67, "knee", &mut issues);
                    check("ankle_l", 7.67, "ankle", &mut issues);
                    check("foot_l", 7.85, "foot", &mut issues);
                    // Overall stature: foot should sit at ~8 heads.
                    if let Some(pf) = pick("foot_r") {
                        let stature = (pf[1] - pt[1]) / head_h;
                        if (stature - 8.0).abs() > tolerance * 8.0 {
                            issues.push(format!("overall stature {:.2} heads (canon 8)", stature));
                        }
                    }
                }
            } else {
                issues.push(format!("missing figure landmarks for '{skeleton}' (run figure_skeleton first)"));
            }
            if issues.is_empty() {
                Ok(json!({ "ok": true, "skeleton": skeleton, "issues": [], "message": "figure proportions within the 8-head canon" }))
            } else {
                Ok(json!({ "ok": false, "skeleton": skeleton, "issues": issues, "message": format!("{} proportion issue(s) found", issues.len()) }))
            }
        }

        "snapshot" => {
            let name = args
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("snapshot")
                .to_string();
            let scene = scene_json(doc);
            doc.snapshots.insert(name.clone(), scene);
            Ok(json!({ "ok": true, "name": name, "snapshots": doc.snapshots.len() }))
        }

        "transform" => {
            let anchors = args
                .get("anchors")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(|s| s.to_string()))
                        .collect::<Vec<String>>()
                })
                .unwrap_or_default();
            if anchors.is_empty() {
                return Err(anyhow!("transform needs at least one anchor"));
            }
            let dx = arg_f(args, "dx", 0.0);
            let dy = arg_f(args, "dy", 0.0);
            let scale = arg_f(args, "scale", 1.0).max(0.01);
            let rotation_deg = arg_f(args, "rotation", 0.0);
            let rotation = rotation_deg.to_radians();
            // Collect anchor positions first (to release the immutable borrow)
            let anchor_positions: Vec<(String, [f32; 2])> = {
                let table = doc.anchor_table();
                anchors
                    .iter()
                    .filter_map(|a| table.get(a).map(|p| (a.clone(), *p)))
                    .collect()
            };
            if anchor_positions.is_empty() {
                return Err(anyhow!("no valid anchors found for transform"));
            }
            // Compute centroid
            let mut cx = 0.0_f32;
            let mut cy = 0.0_f32;
            for (_, p) in &anchor_positions {
                cx += p[0];
                cy += p[1];
            }
            let n = anchor_positions.len() as f32;
            cx /= n;
            cy /= n;
            let mut moved = 0;
            for (name, p) in &anchor_positions {
                let dx_local = p[0] - cx;
                let dy_local = p[1] - cy;
                let rx = dx_local * rotation.cos() - dy_local * rotation.sin();
                let ry = dx_local * rotation.sin() + dy_local * rotation.cos();
                let new_x = cx + rx * scale + dx;
                let new_y = cy + ry * scale + dy;
                doc.set_anchor(name, [new_x, new_y]);
                moved += 1;
            }
            Ok(json!({ "ok": true, "anchors": anchors.len(), "moved": moved, "dx": dx, "dy": dy, "scale": scale, "rotation_deg": rotation_deg }))
        }

        other => Err(anyhow!("unknown tool: {other}")),
    }
}

fn agent_begin_session(doc: &mut Document, args: &Value) -> Result<Value> {
    let session = args
        .get("session")
        .and_then(|v| v.as_str())
        .ok_or_else(|| anyhow!("agent_begin_session needs a session"))?
        .to_string();
    let color = arg_color(args, "color", [0.86, 0.15, 0.15, 1.0]);
    doc.agent_session = Some(session.clone());
    doc.agent_strokes.clear();
    doc.agent_phase = 0.0;
    Ok(json!({
        "ok": true,
        "session": session,
        "color": color,
        "message": "agent session begun"
    }))
}

fn agent_draw_stroke(doc: &mut Document, args: &Value) -> Result<Value> {
    let session = args
        .get("session")
        .and_then(|v| v.as_str())
        .ok_or_else(|| anyhow!("agent_draw_stroke needs a session"))?;
    if doc.agent_session.as_deref() != Some(session) {
        return Err(anyhow!("no active agent session"));
    }
    let mut points = parse_points(args.get("points"))?;
    if points.len() < 2 {
        return Err(anyhow!("agent_draw_stroke needs at least two points"));
    }
    let color = arg_color(args, "color", [0.86, 0.15, 0.15, 1.0]);
    let width = arg_f(args, "width", 6.0).max(0.5);
    let commit = args.get("commit").and_then(|v| v.as_bool()).unwrap_or(true);
    let stroke = AgentStroke {
        points: points.clone(),
        color,
        width,
        session: session.to_string(),
        t: 1.0,
    };
    if commit {
        // Commit to the document as a real vector stroke on the active layer
        let layer_id = doc.page.active_layer.clone().unwrap_or("layer-1".to_string());
        let n = points.len();
        doc.add_stroke(crate::stroke::Stroke::from_points(
            points,
            color,
            width,
            crate::stroke::BrushType::Ink,
        ));
        Ok(json!({
            "ok": true,
            "session": session,
            "committed": true,
            "layer": layer_id,
            "points": n
        }))
    } else {
        // Keep as live stroke for real-time visualization
        doc.agent_strokes.push(stroke);
        Ok(json!({
            "ok": true,
            "session": session,
            "committed": false,
            "live": doc.agent_strokes.len()
        }))
    }
}

fn agent_end_session(doc: &mut Document, args: &Value) -> Result<Value> {
    let session = args
        .get("session")
        .and_then(|v| v.as_str())
        .ok_or_else(|| anyhow!("agent_end_session needs a session"))?;
    if doc.agent_session.as_deref() != Some(session) {
        return Err(anyhow!("no active agent session"));
    }
    let commit_all = args.get("commit_all").and_then(|v| v.as_bool()).unwrap_or(true);
    let mut committed = 0;
    if commit_all {
        let strokes: Vec<AgentStroke> = doc.agent_strokes.drain(..).collect();
        for stroke in strokes {
            doc.add_stroke(crate::stroke::Stroke::from_points(
                stroke.points,
                stroke.color,
                stroke.width,
                crate::stroke::BrushType::Ink,
            ));
            committed += 1;
        }
    }
    doc.agent_session = None;
    doc.agent_strokes.clear();
    doc.agent_phase = 0.0;
    Ok(json!({
        "ok": true,
        "session": session,
        "committed": committed,
        "message": "agent session ended"
    }))
}

// ────────────────────────────────────────────────────────────────────
// Scene description
// ────────────────────────────────────────────────────────────────────

pub fn scene_json(doc: &Document) -> Value {
    let layers: Vec<Value> = doc
        .page
        .layers
        .iter()
        .map(|l| {
            json!({
                "id": l.id,
                "name": l.name,
                "visible": l.visible,
                "locked": l.locked,
                "opacity": l.opacity,
                "blend_mode": l.blend_mode.label(),
                "strokes": l.strokes.len(),
                "shapes": l.shapes.len(),
                "texts": l.texts.len(),
                "raster": l.raster.is_some(),
            })
        })
        .collect();

    json!({
        "name": doc.name,
        "width": doc.page.width,
        "height": doc.page.height,
        "background": doc.page.background,
        "active_layer": doc.page.active_layer,
        "layers": layers,
        "panels": doc.page.panels,
        "bubbles": doc.page.bubbles,
        "sound_effects": doc.page.sound_effects,
        "image_instances": doc.page.image_instances,
        "perspective_rulers": doc.page.perspective_rulers,
        "screentones": doc.page.screentones,
        "effect_lines": doc.page.effect_lines,
        "agent_session": doc.agent_session,
        "agent_strokes": doc.agent_strokes.len(),
        "agent_phase": doc.agent_phase,
    })
}

struct DescribedElement {
    id: String,
    layer_index: usize,
    layer_name: String,
    kind: &'static str,
    bounds: [f32; 4],
    visible: bool,
    draw_order: usize,
    details: Value,
}

fn describe_scene(doc: &Document, max_elements: usize, include_hidden: bool) -> Value {
    let mut elements = Vec::new();
    let mut total_elements = 0usize;
    let mut layer_bounds = vec![None; doc.page.layers.len()];
    let mut draw_order = 0usize;

    for (layer_index, layer) in doc.page.layers.iter().enumerate() {
        if !layer.visible && !include_hidden {
            continue;
        }

        if let Some(raster) = &layer.raster {
            let bounds = [0.0, 0.0, doc.page.width, doc.page.height];
            push_described_element(
                &mut elements,
                &mut total_elements,
                &mut layer_bounds,
                DescribedElement {
                    id: format!("{}:raster", layer.id),
                    layer_index,
                    layer_name: layer.name.clone(),
                    kind: "raster_layer",
                    bounds,
                    visible: layer.visible,
                    draw_order,
                    details: json!({
                        "pixel_width": raster.width,
                        "pixel_height": raster.height
                    }),
                },
            );
            draw_order += 1;
        }

        for (index, stroke) in layer.strokes.iter().enumerate() {
            let points = stroke.points.iter().map(|point| [point.x, point.y]);
            let Some(bounds) = bounds_of(points, stroke.width * 0.5) else {
                continue;
            };
            push_described_element(
                &mut elements,
                &mut total_elements,
                &mut layer_bounds,
                DescribedElement {
                    id: format!("{}:stroke:{index}", layer.id),
                    layer_index,
                    layer_name: layer.name.clone(),
                    kind: "stroke",
                    bounds,
                    visible: layer.visible,
                    draw_order,
                    details: json!({
                        "point_count": stroke.points.len(),
                        "brush": stroke.brush.label(),
                        "width": stroke.width,
                        "color": stroke.color,
                        "character_id": stroke.character_id,
                        "color_role": stroke.character_color_role
                    }),
                },
            );
            draw_order += 1;
        }

        for shape in &layer.shapes {
            if !shape.visible && !include_hidden {
                continue;
            }
            let points: Vec<[f32; 2]> = if shape.vertices.len() >= 3 {
                shape.vertices.clone()
            } else if shape.kind == ShapeKind::Bezier {
                vec![
                    [shape.x1, shape.y1],
                    shape.bezier_p1,
                    shape.bezier_p2,
                    [shape.x2, shape.y2],
                ]
            } else {
                vec![[shape.x1, shape.y1], [shape.x2, shape.y2]]
            };
            let Some(bounds) = bounds_of(points, shape.width * 0.5) else {
                continue;
            };
            push_described_element(
                &mut elements,
                &mut total_elements,
                &mut layer_bounds,
                DescribedElement {
                    id: shape.id.clone(),
                    layer_index,
                    layer_name: layer.name.clone(),
                    kind: shape.kind.label(),
                    bounds,
                    visible: layer.visible && shape.visible,
                    draw_order,
                    details: json!({
                        "filled": shape.filled,
                        "stroke_width": shape.width,
                        "color": shape.color
                    }),
                },
            );
            draw_order += 1;
        }

        for text in &layer.texts {
            if !text.visible && !include_hidden {
                continue;
            }
            let estimated_width = (text.text.chars().count() as f32 * text.size * 0.58)
                .max(text.size * 0.5);
            let bounds = [text.x, text.y - text.size, estimated_width, text.size * 1.25];
            push_described_element(
                &mut elements,
                &mut total_elements,
                &mut layer_bounds,
                DescribedElement {
                    id: text.id.clone(),
                    layer_index,
                    layer_name: layer.name.clone(),
                    kind: "text",
                    bounds,
                    visible: layer.visible && text.visible,
                    draw_order,
                    details: json!({
                        "text": text.text,
                        "size": text.size,
                        "extent_is_estimated": true
                    }),
                },
            );
            draw_order += 1;
        }

    }

    let mut elements_per_layer = vec![0usize; doc.page.layers.len()];
    for element in &elements {
        elements_per_layer[element.layer_index] += 1;
    }
    let populated_layers = elements_per_layer.iter().filter(|count| **count > 0).count();
    let mut slots = max_elements.min(elements.len());
    let mut layers_left = populated_layers;
    let mut selected = Vec::with_capacity(slots);
    for (layer_index, count) in elements_per_layer.iter().enumerate() {
        if *count == 0 {
            continue;
        }
        let quota = slots.div_ceil(layers_left).min(*count);
        let candidates: Vec<&DescribedElement> = elements
            .iter()
            .filter(|element| element.layer_index == layer_index)
            .collect();
        for sample in 0..quota {
            let index = if quota == 1 {
                candidates.len() / 2
            } else {
                sample * (candidates.len() - 1) / (quota - 1)
            };
            selected.push(candidates[index]);
        }
        slots -= quota;
        layers_left -= 1;
    }
    selected.sort_by_key(|element| element.draw_order);

    let described: Vec<Value> = selected
        .iter()
        .map(|element| {
            json!({
                "id": element.id,
                "layer": element.layer_name,
                "kind": element.kind,
                "bounds": element.bounds,
                "center": [
                    element.bounds[0] + element.bounds[2] * 0.5,
                    element.bounds[1] + element.bounds[3] * 0.5
                ],
                "visible": element.visible,
                "draw_order": element.draw_order,
                "details": element.details
            })
        })
        .collect();

    let mut overlaps = Vec::new();
    for left in 0..selected.len() {
        for right in (left + 1)..selected.len() {
            let a = selected[left].bounds;
            let b = selected[right].bounds;
            let x0 = a[0].max(b[0]);
            let y0 = a[1].max(b[1]);
            let x1 = (a[0] + a[2]).min(b[0] + b[2]);
            let y1 = (a[1] + a[3]).min(b[1] + b[3]);
            if x1 > x0 && y1 > y0 {
                overlaps.push(json!({
                    "kind": "bounds_overlap",
                    "a": selected[left].id,
                    "b": selected[right].id,
                    "intersection": [x0, y0, x1 - x0, y1 - y0],
                    "front_to_back": [selected[right].id, selected[left].id]
                }));
                if overlaps.len() == 128 {
                    break;
                }
            }
        }
        if overlaps.len() == 128 {
            break;
        }
    }

    let layers: Vec<Value> = doc
        .page
        .layers
        .iter()
        .enumerate()
        .map(|(index, layer)| {
            json!({
                "id": layer.id,
                "name": layer.name,
                "visible": layer.visible,
                "opacity": layer.opacity,
                "blend_mode": layer.blend_mode.label(),
                "counts": {
                    "strokes": layer.strokes.len(),
                    "shapes": layer.shapes.len(),
                    "texts": layer.texts.len(),
                    "raster": layer.raster.is_some()
                },
                "bounds": layer_bounds[index]
            })
        })
        .collect();

    let page_bounds = layer_bounds
        .iter()
        .flatten()
        .copied()
        .reduce(union_bounds);

    json!({
        "schema": "solemn.scene-description.v1",
        "coordinate_system": {
            "origin": "top_left",
            "x_axis": "right",
            "y_axis": "down",
            "units": "page_pixels",
            "bounds_format": "[x, y, width, height]",
            "overlap_semantics": "axis-aligned bounding boxes; not pixel-level occlusion"
        },
        "page": {
            "name": doc.name,
            "width": doc.page.width,
            "height": doc.page.height,
            "bounds": page_bounds
        },
        "summary": {
            "total_elements": total_elements,
            "returned_elements": described.len(),
            "truncated": total_elements > described.len(),
            "sampling": "evenly distributed across populated layers",
            "panels": doc.page.panels.len(),
            "bubbles": doc.page.bubbles.len(),
            "sound_effects": doc.page.sound_effects.len(),
            "screentones": doc.page.screentones.len()
        },
        "layers": layers,
        "elements": described,
        "bounds_overlaps": overlaps
    })
}

fn push_described_element(
    elements: &mut Vec<DescribedElement>,
    total_elements: &mut usize,
    layer_bounds: &mut [Option<[f32; 4]>],
    element: DescribedElement,
) {
    *total_elements += 1;
    let layer_bound = &mut layer_bounds[element.layer_index];
    *layer_bound = Some(match *layer_bound {
        Some(bounds) => union_bounds(bounds, element.bounds),
        None => element.bounds,
    });
    elements.push(element);
}

fn bounds_of(points: impl IntoIterator<Item = [f32; 2]>, padding: f32) -> Option<[f32; 4]> {
    let mut points = points.into_iter();
    let first = points.next()?;
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (first[0], first[1], first[0], first[1]);
    for point in points {
        min_x = min_x.min(point[0]);
        min_y = min_y.min(point[1]);
        max_x = max_x.max(point[0]);
        max_y = max_y.max(point[1]);
    }
    let padding = padding.max(0.0);
    Some([
        min_x - padding,
        min_y - padding,
        (max_x - min_x + padding * 2.0).max(1.0),
        (max_y - min_y + padding * 2.0).max(1.0),
    ])
}

fn union_bounds(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    let x = a[0].min(b[0]);
    let y = a[1].min(b[1]);
    let right = (a[0] + a[2]).max(b[0] + b[2]);
    let bottom = (a[1] + a[3]).max(b[1] + b[3]);
    [x, y, right - x, bottom - y]
}

#[cfg(test)]
mod scene_description_tests {
    use super::*;
    use crate::comic::{ShapeItem, ShapeKind};
    use crate::stroke::{BrushType, Point, Stroke};

    #[test]
    fn description_reports_bounds_and_intersections_in_page_coordinates() {
        let mut doc = Document::new("SCENE TEST");
        let layer = &mut doc.page.layers[0];
        layer.shapes.push(ShapeItem::new(
            "rect-a",
            ShapeKind::Rect,
            10.0,
            12.0,
            40.0,
            52.0,
            INK,
            2.0,
        ));
        layer.shapes.push(ShapeItem::new(
            "ellipse-b",
            ShapeKind::Ellipse,
            30.0,
            20.0,
            50.0,
            40.0,
            INK,
            2.0,
        ));
        layer.strokes.push(Stroke::from_points(
            vec![Point::new(1.0, 2.0), Point::new(5.0, 6.0)],
            INK,
            2.0,
            BrushType::Ink,
        ));

        let description = describe_scene(&doc, 20, false);
        assert_eq!(description["summary"]["total_elements"], 3);
        assert_eq!(description["bounds_overlaps"].as_array().unwrap().len(), 1);
        assert_eq!(description["elements"][0]["bounds"], json!([0.0, 1.0, 6.0, 6.0]));
        assert_eq!(description["bounds_overlaps"][0]["kind"], "bounds_overlap");
        assert_eq!(description["coordinate_system"]["y_axis"], "down");
    }

    #[test]
    fn description_limits_returned_elements_but_keeps_total_count() {
        let mut doc = Document::new("SCENE TEST");
        for index in 0..3 {
            doc.page.layers[0].shapes.push(ShapeItem::new(
                format!("shape-{index}"),
                ShapeKind::Rect,
                index as f32 * 20.0,
                0.0,
                index as f32 * 20.0 + 10.0,
                10.0,
                INK,
                1.0,
            ));
        }

        let description = describe_scene(&doc, 2, false);
        assert_eq!(description["summary"]["total_elements"], 3);
        assert_eq!(description["summary"]["returned_elements"], 2);
        assert_eq!(description["summary"]["truncated"], true);
    }

    #[test]
    fn limited_descriptions_sample_across_populated_layers() {
        let mut doc = Document::new("SCENE TEST");
        for index in 0..4 {
            doc.page.layers[0].shapes.push(ShapeItem::new(
                format!("base-{index}"),
                ShapeKind::Rect,
                index as f32 * 20.0,
                0.0,
                index as f32 * 20.0 + 10.0,
                10.0,
                INK,
                1.0,
            ));
        }
        let mut detail = crate::comic::Layer::new("layer-detail", "DETAIL");
        for index in 0..4 {
            detail.shapes.push(ShapeItem::new(
                format!("detail-{index}"),
                ShapeKind::Rect,
                index as f32 * 20.0,
                30.0,
                index as f32 * 20.0 + 10.0,
                40.0,
                INK,
                1.0,
            ));
        }
        doc.page.layers.push(detail);

        let description = describe_scene(&doc, 2, false);
        let layers: std::collections::HashSet<&str> = description["elements"]
            .as_array()
            .unwrap()
            .iter()
            .map(|element| element["layer"].as_str().unwrap())
            .collect();
        assert_eq!(layers.len(), 2);
    }

    #[test]
    fn character_palette_edit_recolors_only_matching_placed_marks() {
        let mut doc = Document::new("CHARACTER TEST");
        apply(
            &mut doc,
            "create_character",
            &json!({"id":"scout","name":"Field Scout","height":180}),
        )
        .unwrap();
        apply(
            &mut doc,
            "add_character_pose",
            &json!({
                "character_id":"scout",
                "pose_id":"three_quarter",
                "strokes":[
                    {"id":"hair-contour","points":[[0,0],[12,3],[20,12]],"color_role":"hair","width":2.0},
                    {"id":"coat-contour","points":[[4,20],[10,32],[18,40]],"color_role":"costume_primary","width":3.0}
                ]
            }),
        )
        .unwrap();
        apply(
            &mut doc,
            "place_character",
            &json!({"character_id":"scout","pose_id":"three_quarter","x":100,"y":80,"scale":2}),
        )
        .unwrap();

        let pink = [1.0, 0.1, 0.55, 1.0];
        let result = apply(
            &mut doc,
            "set_character_color",
            &json!({"character_id":"scout","role":"hair","color":pink}),
        )
        .unwrap();

        assert_eq!(result["recolored_strokes"], 1);
        assert_eq!(doc.page.layers[0].strokes[0].color, pink);
        assert_eq!(doc.page.layers[0].strokes[0].character_color_role, Some(CharacterColorRole::Hair));
        assert_eq!(doc.page.layers[0].strokes[1].color, doc.characters[0].palette.costume_primary);
        assert_eq!(doc.characters[0].palette.hair, pink);

        assert!(doc.undo());
        assert_eq!(doc.characters[0].palette.hair, CharacterModel::new("scout", "Scout", 180.0).palette.hair);
        assert_eq!(doc.page.layers[0].strokes[0].color, doc.characters[0].palette.hair);
        assert!(doc.redo());
        assert_eq!(doc.characters[0].palette.hair, pink);
        assert_eq!(doc.page.layers[0].strokes[0].color, pink);
    }

    #[test]
    fn parametric_figure_tool_renders_to_a_full_page_raster_layer() {
        let mut doc = Document::new("FORM TEST");
        let result = apply(
            &mut doc,
            "render_parametric_figure",
            &json!({
                "layer": "FORM TEST",
                "pose": {
                    "pelvis": [0.0, 3.8, 0.0],
                    "torso_pitch_degrees": 32.0,
                    "hand_r": [2.2, 6.8, -1.7],
                    "hand_l": [-1.4, 4.1, 0.4],
                    "foot_r": [0.8, 0.4, -1.2],
                    "foot_l": [-1.0, 0.3, 0.9]
                },
                "proportions": {"head_units": 7.4},
                "style": {
                    "suit_base": [0.08, 0.22, 0.42],
                    "accent_base": [0.95, 0.58, 0.16],
                    "hair_base": [0.72, 0.79, 0.84]
                }
            }),
        )
        .unwrap();

        assert_eq!(result["size"], json!([1080, 720]));
        assert_eq!(result["torso_pitch_degrees"], json!(32.0));
        let layer = doc.page.layers.iter().find(|layer| layer.name == "FORM TEST").unwrap();
        let raster = layer.raster.as_ref().unwrap();
        assert_eq!((raster.width, raster.height), (1080, 720));
        assert_eq!(raster.pixels.len(), 1080 * 720 * 4);
        assert!(layer.raster_version > 0);
    }
}

// ────────────────────────────────────────────────────────────────────
// Helpers
// ────────────────────────────────────────────────────────────────────

/// The model-facing ontology for the page compiler. Kept as data so an agent
/// can author a valid spec without reading the Rust source.
fn storyboard_schema() -> Value {
    json!({
        "about": "Semantic comic page spec. The engine compiles this data into editable vector pages; nothing is hand-placed. All coordinates inside a panel are 0..1 relative to that panel. Colors are [r,g,b,a] in 0..1. Every field except `pages` has a default.",
        "poses": {
            "stand": "relaxed three-quarter standing figure",
            "stance": "heroic hands-on-hips silhouette",
            "run": "running, arms and legs opposed",
            "swing": "attack / swing with torso twist",
            "landing": "crouched landing",
            "portrait": "front-facing upper body for close-ups"
        },
        "storyboard": {
            "width": "page width, default 1080",
            "height": "page height, default 1560",
            "margin": "paper margin, default 34",
            "gutter": "space between panels, default 20",
            "header_h": "header strip height, default 52",
            "bubble_size": "dialogue font size, default 26",
            "caption_size": "caption font size, default 18",
            "pages": "array of page specs (required)"
        },
        "page": {
            "title": "header title",
            "page_no": "printed page number",
            "layout": "{\"Rows\":[{\"weight\":1.0,\"cols\":[1.0]}]} for grids, or {\"Custom\":[{\"x\":0,\"y\":0,\"w\":500,\"h\":400}]} for absolute panel rects",
            "panels": "array of panel specs, in reading order; each row fills left-to-right, top-to-bottom"
        },
        "panel": {
            "bg": "background spec (see bg)",
            "actors": "array of actor specs",
            "bubbles": "array of balloon specs",
            "sfx": "array of sound-effect specs",
            "border": "panel border width, default 4"
        },
        "bg": {
            "paper": "fill color, default paper white",
            "sun": "{\"cx\":0.66,\"cy\":0.44,\"r\":0.30,\"rim\":[0.80,0.14,0.14,1],\"core\":[0.57,0.055,0.06,1],\"hatch\":true}",
            "horizon": "{\"y\":0.80,\"ground\":[0.055,0.06,0.075,1],\"line\":[0.80,0.14,0.14,1]}",
            "city": "{\"color\":[0.055,0.06,0.075,1],\"window\":[0.80,0.14,0.14,1],\"count\":13,\"min_h\":0.10,\"max_h\":0.34,\"windows\":2} (heights are fractions of panel height)",
            "speed": "{\"cx\":0.5,\"cy\":0.5,\"inner\":0.16,\"count\":64,\"color\":[0.80,0.14,0.14,1],\"width\":2.2} radial speed lines",
            "grid": "{\"spacing\":0.08,\"color\":[0.56,0.55,0.52,0.35],\"width\":1.0} editorial grid",
            "rain": "[r,g,b,a] diagonal rain hatching",
            "ground_hatch": "boolean; hatch the ground plane below the horizon"
        },
        "actor": {
            "pose": "one of poses above, default \"stand\"",
            "look": "appearance spec (see look); omit for the default hero",
            "anchor": "full figure: [centre x, ground y]; bust: [head centre x, head centre y]. Default [0.5,0.95]",
            "height": "full figure: fraction of panel height; bust: head diameter as a fraction of panel height. Default 0.7",
            "flip": "mirror horizontally, default false",
            "bust": "true for a head-and-shoulders close-up, default false"
        },
        "look": {
            "body": "silhouette / clothing ink color, default near-black",
            "accent": "cape / scarf / trim color, default red",
            "eye": "visor or eye color, default paper",
            "coat": "\"None\" | \"Jacket\" | \"Long\" | \"Cape\"",
            "hair": "\"None\" | \"Spiky\" | \"Long\"",
            "visor": "boolean; draw a colored visor band",
            "scarf": "boolean",
            "rim": "boolean; draw a paper rim light",
            "shadow": "boolean; draw the contact shadow",
            "limb_scale": "limb thickness as a fraction of figure height, default 0.048"
        },
        "bubble": {
            "kind": "\"Round\" | \"Shout\" | \"Thought\" | \"Caption\"",
            "text": "lettering content",
            "anchor": "bubble centre, or caption top-left, in panel-relative coords",
            "width": "max width as a fraction of panel width; 0 = auto",
            "tail": "[x,y] panel-relative speaker target for Round/Shout/Thought; null for Caption"
        },
        "sfx": {
            "text": "sound effect, e.g. KRAK",
            "anchor": "[x,y] centre in panel-relative coords",
            "size": "letter height in page units, default 120",
            "color": "RGBA, default red"
        },
        "minimal_example": {
            "pages": [{
                "title": "THE SIGNAL",
                "page_no": 1,
                "layout": {"Rows": [{"weight": 1.0, "cols": [1.0]}]},
                "panels": [{
                    "bg": {"sun": {"cx": 0.64, "cy": 0.42, "r": 0.30, "rim": [0.80,0.14,0.14,1], "core": [0.57,0.055,0.06,1], "hatch": true}},
                    "actors": [{"pose": "stance", "anchor": [0.50, 0.96], "height": 0.62}],
                    "bubbles": [{"kind": "Caption", "text": "THE CITY WAS QUIET.", "anchor": [0.06, 0.06], "width": 0.36}],
                    "sfx": []
                }]
            }]
        }
    })
}

fn arg_f(args: &Value, key: &str, default: f32) -> f32 {
    args.get(key)
        .and_then(|v| v.as_f64())
        .map(|v| v as f32)
        .unwrap_or(default)
}

fn arg_v3(args: &Value, key: &str, default: V3) -> V3 {
    let Some(values) = args.get(key).and_then(Value::as_array) else {
        return default;
    };
    if values.len() < 3 {
        return default;
    }
    V3::new(
        values[0].as_f64().map(|value| value as f32).unwrap_or(default.x),
        values[1].as_f64().map(|value| value as f32).unwrap_or(default.y),
        values[2].as_f64().map(|value| value as f32).unwrap_or(default.z),
    )
}

fn arg_v2(args: &Value, key: &str, default: [f32; 2]) -> [f32; 2] {
    let Some(values) = args.get(key).and_then(Value::as_array) else {
        return default;
    };
    if values.len() < 2 {
        return default;
    }
    [
        values[0].as_f64().map(|value| value as f32).unwrap_or(default[0]),
        values[1].as_f64().map(|value| value as f32).unwrap_or(default[1]),
    ]
}

fn arg_rgb(args: &Value, key: &str, default: [f32; 3]) -> [f32; 3] {
    let color = arg_color(args, key, [default[0], default[1], default[2], 1.0]);
    [color[0], color[1], color[2]]
}

fn arg_str(args: &Value, key: &str, default: &str) -> String {
    args.get(key)
        .and_then(|v| v.as_str())
        .unwrap_or(default)
        .to_string()
}

/// Prepend the document's persistent anchors as absolute `anchor` ops so a
/// primitive that references anchors created by an earlier primitive (e.g.
/// `figure_torso` referencing `fig_neck_top` from `figure_skeleton`) resolves
/// them correctly. Command-defined anchors later in the batch overwrite the
/// seeded values, so this is safe for self-contained primitives too.
fn seed_anchors(doc: &Document, mut ops: Vec<Value>) -> Vec<Value> {
    let mut seeded: Vec<Value> = Vec::with_capacity(doc.anchors.len() + ops.len());
    for (name, pos) in &doc.anchors {
        seeded.push(json!({
            "op": "anchor",
            "name": name.as_str(),
            "at": [pos[0], pos[1]]
        }));
    }
    seeded.append(&mut ops);
    seeded
}

/// Read the head unit (distance from `fig_head_top` to `fig_chin`) from the
/// document's persistent anchors, falling back to a supplied default.
fn fig_head_unit(doc: &Document, fallback: f32) -> f32 {
    if let (Some(t), Some(c)) = (
        doc.anchors.get("fig_head_top"),
        doc.anchors.get("fig_chin"),
    ) {
        let h = (c[1] - t[1]).abs();
        if h > 1.0 {
            return h;
        }
    }
    fallback
}

/// Resolve a head's centre + scale from its landmark anchors (head_top/chin),
/// falling back to explicit cx/cy/scale args. Used by face_* tools so they
/// auto-lock to whichever head anchor was placed by construction_head.
fn face_landmarks(doc: &Document, head: &str, args: &Value) -> (f32, f32, f32) {
    if let Some(hc) = doc.anchors.get(head) {
        let scale = match (
            doc.anchors.get("head_top"),
            doc.anchors.get("chin"),
        ) {
            (Some(t), Some(c)) => ((c[1] - t[1]).abs() / 1.77).max(1.0),
            _ => arg_f(args, "scale", 120.0),
        };
        return (hc[0], hc[1], scale);
    }
    (
        arg_f(args, "cx", 540.0),
        arg_f(args, "cy", 360.0),
        arg_f(args, "scale", 120.0),
    )
}

/// Compute the left/right offset polylines for a tapered limb, given the
/// centerline points and a half-width at each point. Produces a closed-ish
/// contour (outer and inner edge) for a rounded, solid limb.
fn limb_contour(points: &[[f32; 2]], half_widths: &[f32]) -> (Vec<[f32; 2]>, Vec<[f32; 2]>) {
    let n = points.len();
    let mut left = Vec::with_capacity(n);
    let mut right = Vec::with_capacity(n);
    for i in 0..n {
        // Average the normals of the adjacent segments for a smooth joint.
        let mut nx = 0.0f32;
        let mut ny = 0.0f32;
        if i > 0 {
            let dx = points[i][0] - points[i - 1][0];
            let dy = points[i][1] - points[i - 1][1];
            let len = (dx * dx + dy * dy).sqrt().max(1e-6);
            nx += -dy / len;
            ny += dx / len;
        }
        if i + 1 < n {
            let dx = points[i + 1][0] - points[i][0];
            let dy = points[i + 1][1] - points[i][1];
            let len = (dx * dx + dy * dy).sqrt().max(1e-6);
            nx += -dy / len;
            ny += dx / len;
        }
        let nlen = (nx * nx + ny * ny).sqrt().max(1e-6);
        nx /= nlen;
        ny /= nlen;
        let hw = half_widths[i];
        left.push([points[i][0] + nx * hw, points[i][1] + ny * hw]);
        right.push([points[i][0] - nx * hw, points[i][1] - ny * hw]);
    }
    (left, right)
}

/// Extract an anchor position, or `None` if it is not present.
fn anchor_at(doc: &Document, name: &str) -> Option<[f32; 2]> {
    doc.anchors.get(name).copied()
}

/// Accept `[r,g,b,a]` as 0..1 floats or 0..255 ints. Missing alpha = 1.
fn arg_color(args: &Value, key: &str, default: [f32; 4]) -> [f32; 4] {
    let Some(value) = args.get(key) else {
        return default;
    };
    let Some(arr) = value.as_array() else {
        return default;
    };
    let mut out = [0.0f32, 0.0, 0.0, 1.0];
    for (i, v) in arr.iter().take(4).enumerate() {
        out[i] = v.as_f64().unwrap_or(0.0) as f32;
    }
    let max = arr
        .iter()
        .filter_map(|v| v.as_f64())
        .fold(0.0f32, |m, v| m.max(v as f32));
    if max > 1.0 {
        for v in &mut out {
            *v /= 255.0;
        }
    }
    for v in &mut out {
        *v = v.clamp(0.0, 1.0);
    }
    out
}

/// Clip a line segment (p0->p1) to an axis-aligned rectangle [x0,x1]x[y0,y1]
/// using Liang-Barsky. Returns the visible sub-segment(s) — normally one,
/// but we return a Vec for symmetry with potential multi-region clipping.
fn clip_segment_to_rect(
    p0: [f32; 2],
    p1: [f32; 2],
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
) -> Vec<([f32; 2], [f32; 2])> {
    let mut t0 = 0.0f32;
    let mut t1 = 1.0f32;
    let dx = p1[0] - p0[0];
    let dy = p1[1] - p0[1];
    for (p, q) in [
        (-dx, p0[0] - x0),
        (dx, x1 - p0[0]),
        (-dy, p0[1] - y0),
        (dy, y1 - p0[1]),
    ] {
        if p.abs() < 1e-9 {
            if q < 0.0 {
                return Vec::new(); // parallel and outside
            }
        } else {
            let r = q / p;
            if p < 0.0 {
                t0 = t0.max(r);
            } else {
                t1 = t1.min(r);
            }
            if t0 > t1 {
                return Vec::new();
            }
        }
    }
    if t0 > t1 {
        return Vec::new();
    }
    let a = [p0[0] + t0 * dx, p0[1] + t0 * dy];
    let b = [p0[0] + t1 * dx, p0[1] + t1 * dy];
    vec![(a, b)]
}

fn parse_points(value: Option<&Value>) -> Result<Vec<Point>> {
    let value = value.ok_or_else(|| anyhow!("missing points"))?;
    let arr = value.as_array().ok_or_else(|| anyhow!("points must be an array"))?;
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        if let Some(pair) = item.as_array() {
            let x = pair.first().and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
            let y = pair.get(1).and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
            out.push(Point::new(x, y));
        } else if let Some(obj) = item.as_object() {
            let x = obj.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
            let y = obj.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
            let pressure = obj.get("pressure").and_then(|v| v.as_f64()).unwrap_or(1.0) as f32;
            let tilt_x = obj.get("tilt_x").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
            let tilt_y = obj.get("tilt_y").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
            let rotation = obj.get("rotation").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
            let velocity = obj.get("velocity").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
            let timestamp = obj.get("timestamp").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
            out.push(Point::sample(x, y, pressure, tilt_x, tilt_y, rotation, velocity, timestamp));
        }
    }
    Ok(out)
}

fn brush_from(value: Option<&str>) -> BrushType {
    match value.unwrap_or("ink").to_ascii_lowercase().as_str() {
        "pencil" => BrushType::Pencil,
        "marker" => BrushType::Marker,
        "airbrush" => BrushType::Airbrush,
        "round" => BrushType::Round,
        "flat" => BrushType::Flat,
        "chisel" => BrushType::Chisel,
        "gpen" | "g-pen" => BrushType::GPen,
        "mapping" | "mapping-pen" => BrushType::MappingPen,
        "textured" => BrushType::Textured,
        _ => BrushType::Ink,
    }
}

fn shape_from(value: Option<&str>) -> BubbleShape {
    match value.unwrap_or("round").to_ascii_lowercase().as_str() {
        "shout" => BubbleShape::Shout,
        "whisper" => BubbleShape::Whisper,
        "thought" => BubbleShape::Thought,
        "caption" | "rect" => BubbleShape::Rect,
        _ => BubbleShape::Round,
    }
}

/// Resolve a `layer` argument by id *or* display name. Returns `None` when no
/// `layer` argument was supplied.
fn layer_for(doc: &Document, args: &Value) -> Option<String> {
    let key = args.get("layer").and_then(|v| v.as_str())?;
    doc.page
        .layers
        .iter()
        .find(|l| l.id == key || l.name == key)
        .map(|l| l.id.clone())
}

/// Like [`layer_for`], but creates a layer named after the argument when it is
/// missing. This lets scripts and agents target layers by human name
/// (`"layer": "INK"`) without first round-tripping `add_layer` for its id.
fn ensure_layer(doc: &mut Document, args: &Value) -> Option<String> {
    let key = args.get("layer").and_then(|v| v.as_str())?;
    if let Some(l) = doc.page.layers.iter().find(|l| l.id == key || l.name == key) {
        return Some(l.id.clone());
    }
    Some(doc.add_layer(Some(key.to_string())))
}

fn push_shape(doc: &mut Document, mut shape: ShapeItem, args: &Value) {
    doc.begin_undo();
    shape.id = doc.page.next_id("shape");
    if let Some(layer_id) = ensure_layer(doc, args) {
        if let Some(layer) = doc.page.layers.iter_mut().find(|l| l.id == layer_id) {
            layer.shapes.push(shape);
            return;
        }
    }
    doc.page.push_shape(shape);
}

fn move_element(doc: &mut Document, kind: &str, id: &str, dx: f32, dy: f32) -> Result<()> {
    doc.begin_undo();
    match kind {
        "panel" => {
            let p = doc
                .page
                .find_panel_mut(id)
                .ok_or_else(|| anyhow!("no panel {id}"))?;
            p.x += dx;
            p.y += dy;
        }
        "bubble" => {
            let b = doc
                .page
                .find_bubble_mut(id)
                .ok_or_else(|| anyhow!("no bubble {id}"))?;
            b.x += dx;
            b.y += dy;
            b.tail_x += dx;
            b.tail_y += dy;
        }
        "sfx" => {
            let s = doc
                .page
                .find_sfx_mut(id)
                .ok_or_else(|| anyhow!("no sfx {id}"))?;
            s.x += dx;
            s.y += dy;
        }
        "text" => {
            let mut found = false;
            for layer in &mut doc.page.layers {
                if let Some(t) = layer.texts.iter_mut().find(|t| t.id == id) {
                    t.x += dx;
                    t.y += dy;
                    found = true;
                    break;
                }
            }
            if !found {
                return Err(anyhow!("no text {id}"));
            }
        }
        _ => return Err(anyhow!("unknown element kind {kind}")),
    }
    Ok(())
}

fn set_element(doc: &mut Document, kind: &str, id: &str, fields: &Value) -> Result<()> {
    doc.begin_undo();
    let f = |key: &str| fields.get(key).and_then(|v| v.as_f64()).map(|v| v as f32);
    match kind {
        "panel" => {
            let p = doc
                .page
                .find_panel_mut(id)
                .ok_or_else(|| anyhow!("no panel {id}"))?;
            if let Some(v) = f("x") {
                p.x = v;
            }
            if let Some(v) = f("y") {
                p.y = v;
            }
            if let Some(v) = f("width").or_else(|| f("w")) {
                p.width = v.max(1.0);
            }
            if let Some(v) = f("height").or_else(|| f("h")) {
                p.height = v.max(1.0);
            }
            if let Some(v) = f("border") {
                p.border = v.max(0.0);
            }
            if let Some(v) = fields.get("rotation").and_then(|v| v.as_f64()) {
                p.transform.rotation = v as f32;
            }
            if fields.get("fill").is_some() {
                p.fill_color = arg_color(fields, "fill", p.fill_color);
            }
        }
        "bubble" => {
            let b = doc
                .page
                .find_bubble_mut(id)
                .ok_or_else(|| anyhow!("no bubble {id}"))?;
            if let Some(v) = f("x") {
                b.x = v;
            }
            if let Some(v) = f("y") {
                b.y = v;
            }
            if let Some(v) = f("width").or_else(|| f("w")) {
                b.width = v.max(1.0);
            }
            if let Some(v) = f("height").or_else(|| f("h")) {
                b.height = v.max(1.0);
            }
            if let Some(v) = f("tail_x") {
                b.tail_x = v;
            }
            if let Some(v) = f("tail_y") {
                b.tail_y = v;
            }
            if let Some(v) = fields.get("text").and_then(|v| v.as_str()) {
                b.text = v.to_string();
            }
            if let Some(v) = fields.get("shape").and_then(|v| v.as_str()) {
                b.shape = shape_from(Some(v));
            }
        }
        "sfx" => {
            let s = doc
                .page
                .find_sfx_mut(id)
                .ok_or_else(|| anyhow!("no sfx {id}"))?;
            if let Some(v) = f("x") {
                s.x = v;
            }
            if let Some(v) = f("y") {
                s.y = v;
            }
            if let Some(v) = f("scale") {
                s.scale = v.max(0.1);
            }
            if let Some(v) = f("rotation") {
                s.rotation = v;
            }
            if let Some(v) = fields.get("text").and_then(|v| v.as_str()) {
                s.text = v.to_string();
            }
            if fields.get("color").is_some() {
                s.color = arg_color(fields, "color", s.color);
            }
        }
        "text" => {
            let mut found = false;
            for layer in &mut doc.page.layers {
                if let Some(t) = layer.texts.iter_mut().find(|t| t.id == id) {
                    if let Some(v) = f("x") {
                        t.x = v;
                    }
                    if let Some(v) = f("y") {
                        t.y = v;
                    }
                    if let Some(v) = f("size") {
                        t.size = v.max(1.0);
                    }
                    if let Some(v) = f("rotation") {
                        t.rotation = v;
                    }
                    if let Some(v) = fields.get("text").and_then(|v| v.as_str()) {
                        t.text = v.to_string();
                    }
                    if fields.get("color").is_some() {
                        t.color = arg_color(fields, "color", t.color);
                    }
                    found = true;
                    break;
                }
            }
            if !found {
                return Err(anyhow!("no text {id}"));
            }
        }
        _ => return Err(anyhow!("unknown element kind {kind}")),
    }
    Ok(())
}

/// Convenience palette shared by the UI and agents.
pub fn palette() -> Vec<(&'static str, [f32; 4])> {
    vec![
        ("INK", INK),
        ("PAPER", PAPER),
        ("RED", RED),
        ("CRIMSON", [0.65, 0.05, 0.10, 1.0]),
        ("BLUE", [0.12, 0.32, 0.72, 1.0]),
        ("TEAL", [0.05, 0.55, 0.55, 1.0]),
        ("GOLD", [0.93, 0.68, 0.16, 1.0]),
        ("PURPLE", [0.42, 0.22, 0.66, 1.0]),
        ("GREY", [0.45, 0.48, 0.52, 1.0]),
        ("LIGHT GREY", [0.80, 0.82, 0.85, 1.0]),
    ]
}

// ── tiny HTTP client (no external deps) ────────────────────────────────

fn http_post_image(endpoint: &str, prompt: &str) -> Result<String> {
    use std::io::{Read, Write};
    use std::net::TcpStream;

    let url = endpoint.strip_prefix("http://").unwrap_or(endpoint);
    let (host_port, path) = match url.split_once('/') {
        Some((hp, p)) => (hp, format!("/{p}")),
        None => (url, "/".to_string()),
    };
    let (host, port) = match host_port.split_once(':') {
        Some((h, p)) => (h.to_string(), p.parse::<u16>().unwrap_or(80)),
        None => (host_port.to_string(), 80),
    };

    let body = serde_json::json!({ "prompt": prompt }).to_string();
    let request = format!(
        "POST {path} HTTP/1.1\r\nHost: {host}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );

    let mut stream = TcpStream::connect((host.as_str(), port))
        .map_err(|e| anyhow!("connect {endpoint}: {e}"))?;
    stream.set_read_timeout(Some(std::time::Duration::from_secs(10)))?;
    stream.write_all(request.as_bytes())?;

    let mut response = Vec::new();
    stream.read_to_end(&mut response)?;

    let text = String::from_utf8_lossy(&response);
    let (head, body) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
    let status = head.lines().next().unwrap_or("");
    if !status.starts_with("HTTP/1.1 2") && !status.starts_with("HTTP/1.0 2") {
        return Err(anyhow!("image endpoint returned: {status}"));
    }

    // Save body as a PNG. Many endpoints return JSON with a URL; if body isn't
    // PNG magic, treat it as JSON and look for an image url field.
    if body.starts_with("\u{89}PNG") {
        let out = format!("export/generated-{}.png", slug(prompt));
        std::fs::create_dir_all("export")?;
        std::fs::write(&out, body.as_bytes())?;
        return Ok(out);
    }
    // JSON response: try to extract an image url
    let json: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let img_url = json.get("url").or_else(|| json.get("image")).and_then(|v| v.as_str());
    if let Some(url) = img_url {
        return Err(anyhow!("endpoint returned image url {url}; download not yet wired"));
    }
    Err(anyhow!("image endpoint returned no usable image body"))
}

fn slug(input: &str) -> String {
    let mut out = String::new();
    for ch in input.chars() {
        if ch.is_ascii_alphanumeric() || ch == ' ' {
            out.push(ch);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').replace(' ', "-").to_lowercase()
}

