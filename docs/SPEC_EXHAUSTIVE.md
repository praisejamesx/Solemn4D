# SOLEMN4D // EXHAUSTIVE SYSTEM SPECIFICATION

**Purpose:** Finite primitives + constraint ontology → infinite comic/diagram compositions commanded by LLMs/BCI.  
**Status:** Specification. Implement against this.  
**Theme:** Light only (paper `#FBFAF6`, ink `#111827`, red `#DC2626`, monospace). Blank canvas on startup. No hardcoded demos.

---

## 1. PHILOSOPHY: FINITE MEANS, INFINITE ENDS

Solemn4D is a constructive drawing studio, not a pixel generator. Every mark on screen is the output of a named primitive resolved through a constraint graph. The agent (LLM or BCI) never touches pixels; it issues semantic operations against a finite primitive vocabulary, and the engine resolves them into vector geometry.

This is the same principle that makes CAD, PostScript, SVG, and constraint-based layout systems composable: a small, closed set of well-defined parts, combined through relationships, produces an unbounded design space.

**Invariant:** If a feature cannot be expressed as (primitive + constraint + parameter), it does not belong in the core language. Layer it as a macro on top, not as a special case in the renderer.

---

## 2. DATA MODEL (THE ONTOLOGY)

### 2.1 Document
```
Document {
  name: String
  width: f32
  height: f32
  background: [f32; 4]      // paper #FBFAF6 by default
  layers: Vec<Layer>
  anchors: AnchorTable      // name -> [f32; 2]
  constraints: Vec<Constraint>
  panels: Vec<Panel>
  bubbles: Vec<Bubble>
  sfx: Vec<SFX>
  undo_stack: Vec<Edit>
  redo_stack: Vec<Edit>
  metadata: DocumentMeta    // author, version, created, modified, tags
}
```

### 2.2 Layer
```
Layer {
  id: String
  name: String              // human-readable, unique within doc
  kind: LayerKind           // INK, FLATS, CONSTRUCTION, REFERENCE, DETAIL, FRONT_HAIR, BACK_HAIR, TEXT, PANEL, BUBBLE, SFX
  z_index: i32              // bottom → top render order
  strokes: Vec<Stroke>
  shapes: Vec<ShapeItem>
  texts: Vec<TextItem>
  blend_mode: BlendMode     // normal, multiply, screen, overlay, darken, lighten, color_dodge, color_burn
  opacity: f32              // 0..1
  visible: bool
  locked: bool
  reference_path: Option<PathBuf>   // for REFERENCE layers (underlay)
  reference_opacity: f32
}
```

### 2.3 Stroke (vector)
```
Stroke {
  id: String
  points: Vec<Point>        // sampled with pressure, tilt, velocity, timestamp
  color: [f32; 4]
  width: f32
  brush: BrushType          // ink, pencil, marker, airbrush, dry_brush, calligraphy
  taper: bool               // pressure-tapered ends
  smooth: bool              // Catmull-Rom interpolation
  cap: CapStyle             // butt, round, square
  join: JoinStyle           // round, bevel, miter
  layer_id: String
}
```

### 2.4 Point (sampled input)
```
Point {
  x: f32, y: f32
  pressure: f32             // 0..1
  tilt_x: f32, tilt_y: f32
  rotation: f32
  velocity: f32
  timestamp: f32
}
```

### 2.5 ShapeItem (filled geometry)
```
ShapeItem {
  id: String
  kind: ShapeKind           // rect, ellipse, polygon, path
  fill: bool
  fill_color: [f32; 4]
  stroke_color: [f32; 4]
  width: f32
  vertices: Vec<[f32; 2]>   // for polygon/path
  x1,y1,x2,y2: f32          // bounding rect for rect/ellipse
  layer_id: String
}
```

### 2.6 Anchor & Constraint (the constructive core)
```
Anchor {
  name: String              // unique within doc
  at: Option<[f32; 2]>      // absolute position
  rel: Option<AnchorRel>    // relative to another anchor
}

AnchorRel {
  anchor: String            // base anchor name
  dx: f32, dy: f32
}

Constraint {
  name: String
  a: String, b: String      // anchor names
  relation: ConstraintRelation
  value: Option<f32>
}

ConstraintRelation =
  | same_x | same_y | same        // coincidence / alignment
  | distance(f32)              // fixed separation
  | ratio(f32)                 // proportional division (a:b = value:1)
  | parallel                   // two lines share angle
  | perpendicular              // 90° relationship
  | tangent(curve, point)      // curve touches point/line
  | midpoint(a, b, m)          // m exactly between a and b
  | on_curve(point, curve)     // point constrained to path
  | symmetric(axis, a, b)      // mirror across axis
  | equal_length(seg1, seg2)   // same segment length
  | angle(line1, line2, f32)   // fixed angle between lines
```

The solver iterates to a fixed point (max 50 iterations, tolerance 0.5px). Cyclic constraints are detected and rejected at compile time.

### 2.7 Panel, Bubble, SFX (comic-specific)
```
Panel {
  id: String
  rect: [f32; 4]            // x, y, w, h
  border_width: f32
  border_color: [f32; 4]
  gutter: f32
  reading_order: u32
}

Bubble {
  id: String
  tail_anchor: String       // points to character anchor
  rect: [f32; 4]
  shape: BubbleShape        // round, shout, whisper, thought, caption
  text: String
  font: String
  size: f32
  color: [f32; 4]
  tail_curve: Vec<[f32; 2]>
}

SFX {
  id: String
  text: String
  anchor: String
  scale: f32
  rotation: f32
  color: [f32; 4]
  style: SFXStyle           // hand_lettered, impact, manga, comic
}
```

---

## 3. PRIMITIVE TAXONOMY (EXHAUSTIVE INVENTORY)

Every primitive below accepts a `layer` parameter (existing id or new layer name) and a `color`/`width`/`brush` where applicable. All composite primitives emit `Anchor` and `Constraint` ops so they reposition as a unit when any parameter changes.

### 3.1 CORE GEOMETRIC PRIMITIVES (atomic)

| # | Primitive | Inputs | Outputs | Notes |
|---|-----------|--------|---------|-------|
| 1 | `anchor` | name, x, y | named point | base of all construction |
| 2 | `anchor_rel` | name, base_anchor, dx, dy | named point offset from base | relative positioning |
| 3 | `constraint` | name, a, b, relation, value | constraint relation | solver-maintained |
| 4 | `line_ref` | from, to, color, width, brush, taper | straight stroke | between two anchors |
| 5 | `stroke_ref` | points[anchor], color, width, brush, taper, smooth | freehand/vector stroke | through anchor-referenced points |
| 6 | `circle_ref` | center, radius, color, width, brush | circular stroke | 16-segment approximation |
| 7 | `ellipse_ref` | center, rx, ry, rotation, color, width, brush | elliptical stroke | 64-segment approximation |
| 8 | `arc_ref` | center, radius, start_deg, end_deg, color, width, brush | arc segment | partial circle |
| 9 | `polyline` | points[], color, width, brush, taper | multi-segment stroke | open or closed |
| 10 | `bezier` | cp[], color, width, brush, taper | cubic Bézier curve | organic contours |
| 11 | `fill_polygon` | points[], fill_color, stroke_color, width | filled shape | solid flats |
| 12 | `text` | content, font, size, x, y, color | text item | monospace UI font |
| 13 | `hatch` | polygon, angle, spacing, jitter, color, width | cross-hatch strokes | shadow/tone |
| 14 | `stipple` | polygon, spacing, radius, color | dot tone | halftone texture |
| 15 | `burst` | center, inner, outer, rays, color, width | radial lines | impact/SFX |
| 16 | `skeleton` | joints{}, pose, color, width | figure skeleton | pose-driven limb chain |

### 3.2 HEAD / FACE CONSTRUCTION (Loomis + anime canon)

| # | Primitive | Inputs | Outputs | Notes |
|---|-----------|--------|---------|-------|
| 17 | `construction_head` | cx, cy, scale | cranium ball + center line + brow/eye/nose/mouth/chin lines + five-eye ticks + jaw wedge | ✅ implemented |
| 18 | `face_eyes` | head, scale, look_direction | upper/lower lids, irises, pupils, eye-width spacing | |
| 19 | `face_eyebrows` | head, scale, expression | arched/flat/angry/sad brow curves | |
| 20 | `face_nose` | head, scale, view_type | bridge, tip, nostrils (front/3-view/side) | |
| 21 | `face_mouth` | head, scale, expression | upper/lower lip, cupid's bow, open/closed variants | |
| 22 | `face_ears` | head, scale, view_type | outer/inner ear, helix, lobe | |
| 23 | `face_hairline` | head, scale, hair_style | forehead hairline curve | |
| 24 | `face_jawline` | head, scale, gender/age | chin, jaw angle, neck junction | |
| 25 | `face_neck` | head, scale, build | neck muscles, trapezius, collarbone hints | |
| 26 | `face_glasses` | head, scale, frame_style | eyewear frames, bridge, temples | |
| 27 | `face_facial_hair` | head, scale, style | beard, mustache, sideburns mass | |
| 28 | `face_expression` | head, scale, emotion | eyebrow angle, eye shape, mouth shape deltas | |

### 3.3 FIGURE / BODY (8-HEAD CANON)

| # | Primitive | Inputs | Outputs | Notes |
|---|-----------|--------|---------|-------|
| 29 | `figure_skeleton` | cx, cy, height, pose | 8-head skeleton: head, neck, torso, pelvis, limbs, joints | ✅ implemented |
| 30 | `figure_torso` | neck_anchor, height, build, gender | ribcage, pelvis, spine line, shoulder girdle | |
| 31 | `figure_arm` | shoulder, height, pose, side | upper arm, elbow, forearm, wrist, hand | |
| 32 | `figure_hand` | wrist, scale, pose, side | palm, fingers, knuckles, thumb | |
| 33 | `figure_leg` | hip, height, pose, side | thigh, knee, shin, ankle, foot | |
| 34 | `figure_foot` | ankle, scale, pose, side | heel, arch, toes, shoe mass | |
| 35 | `figure_clavicle` | neck, width | collarbone line | |
| 36 | `figure_spine` | neck, pelvis, pose | spinal curve (C/S/posture) | |
| 37 | `figure_muscle_groups` | torso, definition_level | pectoral, abdominal, deltoid, lat lines | |
| 38 | `figure_pose_apply` | skeleton, pose_name, intensity | joint deltas for pose (stand, walk, run, sit, fight, etc.) | |

### 3.4 HAIR (structure + style)

| # | Primitive | Inputs | Outputs | Notes |
|---|-----------|--------|---------|-------|
| 39 | `hair_short` | head, scale | cropped silhouette | ✅ basic outline |
| 40 | `hair_long` | head, scale | shoulder/back-length silhouette | |
| 41 | `hair_spiky` | head, scale | sharp peaked silhouette | |
| 42 | `hair_bangs` | forehead, scale, style | across-forehead fringe strands | |
| 43 | `hair_part` | crown, scale, part_type | side-part or center-part division line | |
| 44 | `hair_strands` | anchor, count, length, curl | individual lock lines | detail layer |
| 45 | `hair_ponytail` | head, scale, position | gathered back mass + tie | |
| 46 | `hair_braids` | anchor, count, width | interlaced lock geometry | |
| 47 | `hair_underlay` | head, opacity | reference dim for drawing over | |

### 3.5 CLOTHING & COSTUME

| # | Primitive | Inputs | Outputs | Notes |
|---|-----------|--------|---------|-------|
| 48 | `costume_torso` | figure, style, fit | shirt/jacket block lines | |
| 49 | `costume_sleeve` | arm, length, style | sleeve edge, cuff | |
| 50 | `costume_pants` | legs, fit, length | trouser outlines, crease lines | |
| 51 | `costume_skirt` | hips, length, pleats | skirt silhouette, pleat folds | |
| 52 | `costume_dress` | figure, length, style | full dress block | |
| 53 | `costume_collar` | neck, style | collar points, edge | |
| 54 | `costume_accessory` | anchor, type | tie, belt, scarf, gloves, hat | |
| 55 | `drapery_fold` | anchor, direction, tension | fabric fold lines | hatching-compatible |
| 56 | `costume_armor` | torso, style, plates | armor segments, rivets | |
| 57 | `costume_cape` | neck, back, flow | cape silhouette, edge lines | |

### 3.6 PROPS & OBJECTS

| # | Primitive | Inputs | Outputs | Notes |
|---|-----------|--------|---------|-------|
| 57 | `prop_weapon` | hand, type, scale | sword/gun/staff outline | |
| 58 | `prop_food` | table, type | plate/cup/utensil block | |
| 59 | `prop_furniture` | room, type | chair/table/bed block | |
| 60 | `prop_vehicle` | anchor, type, scale | car/bike/plane silhouette | |
| 61 | `prop_technology` | anchor, type | phone/computer/robot block | |
| 62 | `prop_nature` | anchor, type | tree/rock/flower mass | |
| 63 | `prop_building` | anchor, floors, style | structure block, windows, doors | |

### 3.7 ENVIRONMENT & BACKGROUND

| # | Primitive | Inputs | Outputs | Notes |
|---|-----------|--------|---------|-------|
| 64 | `env_horizon` | width, height, vanishing_point | horizon line + vanishing point anchor | |
| 65 | `env_ground_plane` | rect, grid_size | floor tiles/perspective grid | |
| 66 | `env_wall` | rect, material | wall block, baseboard | |
| 67 | `env_window` | wall, size, style | window frame, glass reflection | |
| 68 | `env_door` | wall, size, swing | door frame, arc, handle | |
| 69 | `env_street` | width, lanes | road surface, lane markings | |
| 70 | `env_sky` | rect, time_of_day | gradient/sun/moon/stars | |
| 71 | `env_weather` | rect, type | rain lines, snow dots, fog mask | |

### 3.8 PANEL & LAYOUT (comic page)

| # | Primitive | Inputs | Outputs | Notes |
|---|-----------|--------|---------|-------|
| 72 | `panel_grid` | rows, cols, margin, gutter | panel rectangles | ✅ exists |
| 73 | `panel_single` | x, y, w, h | one panel | |
| 74 | `panel_splash` | page_rect | full-bleed panel | |
| 75 | `panel_inset` | parent, offset, size | inset panel within panel | |
| 76 | `panel_bleed` | page_rect, edge | edge-bleed panel | |
| 77 | `gutter_system` | panels, width | gutter spacing | |
| 78 | `reading_order` | panels, sequence | number labels | |
| 79 | `page_template` | name, layout | preset grid (4-panel, 6-panel, manga, webtoon) | |

### 3.9 TEXT & LETTERING

| # | Primitive | Inputs | Outputs | Notes |
|---|-----------|--------|---------|-------|
| 80 | `text_caption` | anchor, text, size, style | narration box | |
| 81 | `text_dialogue` | bubble, text, size | speech text | |
| 82 | `text_sfx` | anchor, text, scale, style | sound effect lettering | ✅ exists |
| 83 | `text_onomatopoeia` | anchor, sound, style | stylized SFX glyphs | |
| 84 | `text_sign` | anchor, text, size | environmental signage | |

### 3.10 EFFECTS & FX

| # | Primitive | Inputs | Outputs | Notes |
|---|-----------|--------|---------|-------|
| 85 | `fx_speed_lines` | anchor, direction, count | motion lines | |
| 86 | `fx_impact` | anchor, intensity | burst + shockwave | ✅ exists |
| 87 | `fx_glow` | anchor, radius, color | soft glow mask | |
| 88 | `fx_halftone` | rect, pattern, density | dot/line halftone screen | |
| 89 | `fx_rain` | rect, intensity | rain streaks | |
| 90 | `fx_sparkle` | anchor, count | sparkle stars | |

### 3.11 MACRO / COMPOSITE PRIMITIVES (parameterized assemblies)

| # | Primitive | Composed From | Notes |
|---|-----------|---------------|-------|
| 91 | `character_front` | construction_head + face_features + hair + figure_skeleton + costume | full front-facing character |
| 92 | `character_three_quarter` | head rotated + body angled | 3/4 view |
| 93 | `character_profile` | head side + body side | profile view |
| 94 | `character_back` | head back + body back | rear view |
| 95 | `character_sit` | figure_skeleton + pose=sit | seated pose |
| 96 | `character_walk` | figure_skeleton + pose=walk | walking cycle keyframe |
| 97 | `character_run` | figure_skeleton + pose=run | running cycle keyframe |
| 98 | `character_fight` | figure_skeleton + pose=fight | combat stance |
| 99 | `scene_intimate` | 2 characters + close panel | dialogue scene |
| 100 | `scene_action` | 1-3 characters + speed lines | action moment |

---

## 4. AGENT COMMAND SURFACE (MCP TOOLS)

These are the *only* entry points for LLMs/BCI. Every tool returns structured JSON. No pixel access.

### 4.1 Scene Inspection
| Tool | Inputs | Output |
|------|--------|--------|
| `get_scene` | none | full JSON: layers, anchors, constraints, strokes, panels, bubbles, sfx, metadata |
| `get_layer` | layer_id | layer contents + stats |
| `get_anchor` | name | resolved [x,y] + constraints |
| `get_constraint` | name | relation + participants + current value |
| `find_by_color` | [r,g,b,a] | all strokes/shapes matching |
| `find_by_layer` | layer_name | all items on layer |
| `measure_distance` | anchor_a, anchor_b | px distance |
| `measure_angle` | line_a, line_b | degrees |
| `check_proportion` | region, canon_type | pass/fail + deviation report |

### 4.2 Drawing Commands
| Tool | Inputs | Output |
|------|--------|--------|
| `draw_composition` | ops[], layer, clear | stroke count, layer id |
| `construction_head` | cx, cy, scale, layer, color, width, clear | stroke count |
| `face_features` | head, cx, cy, scale, layer, color, width, clear | stroke count |
| `hair` | head, cx, cy, scale, layer, color, fill, width, style, clear | stroke count |
| `figure_skeleton` | cx, cy, height, pose, layer, color, width, clear | stroke count |
| `fill_polygon` | points, fill, color, width, layer | shape count |
| `draw_ellipse` | x, y, w, h, filled, fill, color, width, layer | shape count |
| `add_layer` | name, kind, blend, opacity | layer id |
| `delete_layer` | layer_id | ok |
| `clear_page` | none | ok (resets to blank UNTITLED + INK layer) |
| `reset_document` | none | ok |

### 4.3 Constraint Operations
| Tool | Inputs | Output |
|------|--------|--------|
| `add_constraint` | name, a, b, relation, value | constraint id |
| `remove_constraint` | name | ok |
| `snap` | anchor, target, relation | new constraint + resolved position |
| `solve` | none | resolved anchor table + changed list |
| `validate_constraints` | none | cycle report + unsatisfied list |

### 4.4 Reference & Underlay
| Tool | Inputs | Output |
|------|--------|--------|
| `reference_underlay` | path, opacity, layer, blend | layer id + image bounds |
| `remove_reference` | layer_id | ok |
| `set_reference_opacity` | layer_id, value | ok |

### 4.5 Transform & Edit
| Tool | Inputs | Output |
|------|--------|--------|
| `transform` | ids[], dx, dy, scale, rotation | moved count |
| `group` | ids[], name | group id |
| `ungroup` | group_id | member ids |
| `duplicate` | ids[], offset | new ids |
| `delete` | ids[] | deleted count |
| `undo` | none | ok |
| `redo` | none | ok |

### 4.6 Export & Render
| Tool | Inputs | Output |
|------|--------|--------|
| `export_png` | path, scale, region?, layers? | file written + dimensions |
| `export_svg` | path, layers? | file written |
| `export_json` | path | scene serialized |
| `render_region` | bbox, path, scale | cropped render |
| `render_all_pages` | path, prefix | multi-page PNGs |

### 4.7 Verification
| Tool | Inputs | Output |
|------|--------|--------|
| `critique_head` | head_anchor | proportion report vs Loomis canon |
| `critique_figure` | skeleton_anchor | 8-head ratio report |
| `critique_symmetry` | axis, left_anchors, right_anchors | deviation report |
| `golden_check` | name, expected_hash | pass/fail |
| `agent_replay` | commands_json, expected_result | pass/fail + diff |

---

## 5. RENDER PIPELINE

```
Page background (paper #FBFAF6)
  → Layers bottom→top by z_index
    → Strokes (order: creation, then z within layer)
    → Shapes (fill then stroke)
    → Texts
  → Panels (borders on top of content within panel bounds)
  → Bubbles (tails anchored to characters, text inside)
  → SFX (on top of panels, below bubbles or above per z)
  → Overlay: HUD (layer selector, zoom, pan, status bar)
```

**Render order within a layer:** strokes → shapes → texts. Later items paint on top.

**Export:** `export_png` renders whole page at scale; `render_region` crops to bbox. SVG export preserves vector data.

---

## 6. VERIFICATION & QA PIPELINE

### 6.1 Unit Tests (per primitive)
Each primitive has a test that checks:
- Output stroke count > 0
- Bounds within expected range
- Constraints resolve without cycles
- Changing one parameter moves all dependent anchors

### 6.2 Canon Validation (automated)
After drawing a head:
- Eye line at 50-52% of head height
- Nose at 72-75%
- Mouth at 85-87.5%
- Face width = 5 × eye width
- Left/right eye symmetry within 2px

After drawing a figure:
- Head-to-height ratio = 1:8
- Shoulder width = 1.5-2 head widths
- Hip width = 1-1.5 head widths
- Elbow at waist level, wrist at hip level

### 6.3 Golden-Image Regression
Known compositions render to PNG; hash stored in CI. Any change to the engine that alters output fails the build.

### 6.4 Agent Replay Test
Feed an LLM a natural-language prompt ("draw a three-quarter face at 1.5x scale"), capture its commands, re-render, verify against canon. If it cannot reproduce, the language is too low-level.

---

## 7. FILE FORMATS

### 7.1 `.solemn` (native JSON)
```json
{
  "version": "0.1.0",
  "document": { "name": "...", "width": 1080, "height": 720, "background": [...] },
  "layers": [...],
  "anchors": {...},
  "constraints": [...],
  "panels": [...],
  "bubbles": [...],
  "sfx": [...],
  "metadata": {...}
}
```

### 7.2 Command Script (for agents/probe)
```json
{
  "page": { "width": 1080, "height": 720 },
  "commands": [
    { "tool": "add_layer", "params": { "name": "INK" } },
    { "tool": "construction_head", "params": { "cx": 540, "cy": 360, "scale": 120, "layer": "CONSTRUCTION" } }
  ]
}
```

### 7.3 Export
- PNG (rasterized at scale)
- SVG (vector paths preserved)
- JSON (scene data)

---

## 8. SCALING ROADMAP

### Phase 0 — Foundation (DONE)
- [x] Blank canvas startup
- [x] Dev loop: lld, lean debug profile, headless probe, dev.ps1
- [x] Command layer: draw_composition, fill_polygon, draw_ellipse, add_layer, export_png, get_scene
- [x] Constraint/anchor solver (fixed-point)
- [x] `construction_head` primitive
- [x] `face_features` primitive
- [x] `hair` primitive
- [x] `figure_skeleton` primitive (8-head canon)

### Phase 1 — Face Completion
- [ ] `face_eyes`, `face_eyebrows`, `face_nose`, `face_mouth`, `face_ears` as separate callable tools
- [ ] `face_expression` emotion presets
- [ ] `face_glasses`, `face_facial_hair`
- [ ] Canon validation tests for head proportions
- [ ] Golden-image regression for face

### Phase 2 — Body & Clothing
- [ ] `figure_torso`, `figure_arm`, `figure_hand`, `figure_leg`, `figure_foot`
- [ ] `figure_pose_apply` (stand, walk, run, sit, fight)
- [ ] `costume_torso`, `costume_sleeve`, `costume_pants`, `costume_dress`
- [ ] `drapery_fold`
- [ ] Canon validation for 8-head figure

### Phase 3 — Hair & Detail
- [ ] `hair_long`, `hair_spiky`, `hair_bangs`, `hair_strands`
- [ ] `hair_underlay` (reference image support)
- [ ] Layer stack: BACKHAIR, FLATS, INK, FRONTHAIR, DETAIL, CONSTRUCTION

### Phase 4 — Props & Environment
- [ ] `prop_weapon`, `prop_furniture`, `prop_building`
- [ ] `env_horizon`, `env_ground_plane`, `env_wall`, `env_window`, `env_door`
- [ ] `env_sky`, `env_weather`

### Phase 5 — Comic Page
- [ ] `panel_grid`, `panel_single`, `panel_splash`, `panel_inset`
- [ ] `text_caption`, `text_dialogue`, `text_sfx`
- [ ] `bubble_system` (round, shout, whisper, thought, caption)
- [ ] `page_template` presets
- [ ] Multi-page document support

### Phase 6 — Agent Loop & Verification
- [ ] `measure_distance`, `measure_angle`, `check_proportion`
- [ ] `critique_head`, `critique_figure`, `critique_symmetry`
- [ ] `agent_replay` test harness
- [ ] Natural-language → command mapping examples (few-shot)

### Phase 7 — BCI & Collaboration
- [ ] BCI input layer (same MCP protocol, different input source)
- [ ] Collaborative editing (operations-based CRDT on document)
- [ ] Real-time multi-cursor

---

## 9. IMPLEMENTATION NOTES (RUST)

- **Engine crate** (`solemn-engine`): kernel.rs (ops, anchor/constraint solver, compile), command.rs (MCP tool handlers), render_png.rs (PNG output), document.rs, stroke.rs, comic.rs
- **App crate** (`solemn-app`): eframe/egui GUI, MCP server, HUD, pan/zoom, layer panel
- **Build**: `cargo +stable-x86_64-pc-windows-gnu`, mingw64 linker, lld via `-fuse-ld=lld`, `CARGO_NET_OFFLINE=true`
- **Dev script**: `scripts/dev.ps1` with `start`, `check`, `probe`, `watch`, `app`, `run`
- **Headless probe**: `crates/solemn-engine/examples/draw_probe.rs` — renders command JSON to PNG without egui

**Rule:** No primitive is added without a unit test and a golden-image render. No demo art is committed to the repo.

---

## 10. HONEST STATUS

**Done:** blank startup, dev loop, anchor/constraint solver, `construction_head`, `face_features`, `hair`, `figure_skeleton`, layer name/id resolution, headless probe.

**Not done:** everything in sections 3.2-3.11 except the four primitives above. No reference underlay, no measure/critique, no agent replay tests, no golden-image regression, no panel/text integration with the constructive system, no BCI layer.

**Path forward:** Build primitives in order from the taxonomy. Each one is finite, parameterized, and constraint-driven. The infinite comes from composition, not from adding infinite special cases.
