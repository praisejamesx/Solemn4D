# SOLEMN4D // Product & Capability Report

**What we're actually building:** a professional comic/diagram studio where art is commanded through a **constructive drawing language** — anchors, constraints, and primitives — not pixel generation. LLMs (eventually BCI) issue drawing commands; the app resolves them into clean vector geometry and renders them. The product is the DSL + component system + clean render + a closed AI loop, with the document itself as the single source of truth.

This report covers the three deliverables that were outstanding:

1. **Research canon** — proportions, geometry, and drawing math the DSL should expose.
2. **Harness tool spec** — the command/app tools agents need to iterate reliably.
3. **Honest verdict & plan** — where this DSL approach lands vs. frontier ML labs, and a concrete checkpointed path forward.

---

## 1. What exists today (ground truth)

Do not overclaim. The following are real, verified capabilities:

- **Blank startup**: `SolemnApp::new` opens `Document::new("UNTITLED")`, one `INK` layer, status `READY // BLANK CANVAS`, empty `kernel_prompt`. The hardcoded "THE CARTOGRAPHER" boot demo is removed from startup. (Commits `45837fc`, `e1c1ea9`, pushed to `main`.)
- **MCP loop**: HTTP at `127.0.0.1:7331` — `POST /command {"tool","params"}`, `GET /scene`, `GET /health`. `export_png` renders the whole page to a path. Verified end-to-end: draw → export → inspect PNG → correct.
- **Primitives**: `draw_composition` (strokes via `compile_value`), `fill_polygon`, `draw_ellipse`, hatch/cross-hatch, text. Layers resolve by **name or id** (new in `e1c1ea9`).
- **Render order**: page background → layers bottom→top; within a layer strokes→shapes→texts; later shapes on top.
- **Headless probe**: `crates/solemn-engine/examples/draw_probe.rs` renders command JSON to PNG without linking egui (~0.6–1.5s warm re-render).
- **Verified scaffolds**: Loomis head construction (ball, center line, brow/eye/nose/mouth lines, jaw wedge, five-eye ticks) renders correctly.
- **Verified output class**: bold graphic/manga-cover style — black silhouettes, red sun, halftone grid, impact text (`sb-p1.png`).

**Known ceiling**: hand-plotted coordinate art via current primitives tops out at flat vector / "sticker" quality. It does not yet produce detailed anime faces with convincing anatomy, appealing hair, or expressive line quality reliably. The engine's genuine strength is **bold silhouettes and layout**, not rendered detail.

---

## 2. Research canon (drawing math / proportions / specs)

This is the reference vocabulary the DSL and agents should be able to target. It is aspirational for now — these constants are the spec, not all implemented as built-in primitives.

### 2.1 Head construction (Loomis)
```
ball (cranium sphere)
├─ center line   (vertical, splits face left/right)
├─ brow line     (horizontal, ~ upper third of ball)
├─ eye line      (~ horizontal through ball center)
├─ nose line     (~ 3/4 down head height)
├─ mouth line    (~ 7/8 down head height)
└─ chin / jaw wedge below ball
```
Five-eye-width rule: the face is five eye-widths wide; eyes sit one eye-width apart and one eye-width from each temple. Eye centers ~ at 52% of head height (for the portrait geometry used: head top ~60, chin ~403 on a 720-tall page → eye line ~52% down).

### 2.2 Anime proportions
| Feature | Approx position (of head height) |
|---|---|
| Eyes | ~1/2 (50%) |
| Nose | ~3/4 (75%) |
| Mouth | ~7/8 (87.5%) |
| Face width | five eye-widths |

### 2.3 Figure canon (8-head)
| Unit | Landmark |
|---|---|
| Head (1) | top of head to chin |
| 2 | nipple line |
| 3 | navel / waist |
| 4 | crotch / pubic bone |
| 5 | mid-thigh |
| 6 | just above knees |
| 7 | mid-shin |
| 8 | feet |

### 2.4 Stroke / primitive math the DSL should expose
- **Bezier / Catmull-Rom interpolation** for smooth tapered ink strokes (current `brush:"ink"` with taper).
- **Hatch spans**: polygon scanline filling at angle/spacing/jitter (kernel `hatch_polygon`).
- **Ellipse points**: `ellipse_points(center, rx, ry, rotation, segments=64)`.
- **Arc**: sampled points between start/end degrees with optional taper.
- **Stipple**: jittered point distribution inside a polygon.
- **Fill**: polygon fill color + stroke color + width; filled=true renders a chord/hatch fill (vector strokes, not true vector fill — a limitation).
- **Anchor/constraint**: `AnchorRef` + constraint system in `kernel.rs` (partially wired) — lets agents place features relative to construction lines instead of absolute pixels.

### 2.5 Color / theme spec (light theme only)
- Paper: `#FBFAF6` (`[0.996, 0.988, 0.972]`)
- Ink: `#111827` (`[0.06, 0.08, 0.11]`)
- Red accent: `#DC2626` (`[0.82, 0.14, 0.16]`)
- Monospace UI font

**Rule**: no dark theme, no raster→vector auto-trace as a primary path (ill-posed; demoted to reference/underlay).

---

## 3. Harness tool spec

The commands below are what agents need to iterate *reliably* without rebuilding. Each should exist as an MCP tool (`POST /command`) and/or a headless probe capability.

### 3.1 Core render tools (exist today)
| Tool | Purpose | Status |
|---|---|---|
| `draw_composition` | Compile op list → strokes on a layer | Implemented |
| `fill_polygon` | Solid filled polygon on a layer | Implemented |
| `draw_ellipse` | Ellipse stroke/fill on a layer | Implemented |
| `export_png` | Render whole page to PNG | Implemented |
| `add_layer` | Create a named layer | Implemented |
| `GET /scene` | Inspect document state (layers, strokes, ids) | Implemented |

### 3.2 Tools to add (harness spec)
| Tool | Purpose | Why |
|---|---|---|
| `snapshot` | Return a serializable JSON snapshot of the current page/layers | Lets agents "save state" and revert; enables try/correct loops |
| `render_region(bbox)` | Render only a rectangular region to PNG | Fast feedback on a face/hand without re-rendering the whole page |
| `measure(region)` | Report pixel bounds, centerlines, symmetry deviations, stroke counts in a region | Quantitative feedback for proportions (e.g., "is the jaw too long?") |
| `construction_head(anchor, scale)` | Emit a Loomis scaffold (ball + lines + jaw + five-eye ticks) as strokes on a `CONSTRUCTION` layer | One primitive instead of hand-plotting ~15 construction strokes |
| `reference_underlay(path, opacity, blend)` | Load a reference image/sketch as a dimmed underlay layer | Agents draw over anatomy references; auto-trace is demoted to this |
| `transform_anchors(ids, dx,dy, scale, rotate)` | Move/scale/rotate existing strokes by id | Reuse and adjust construction instead of re-plotting |
| `critique(region)` | Heuristic feedback: symmetry, proportion vs canon, line confidence | Gives agents a "teacher" signal before they export |
| `clear_page` / `reset_document` | Wipe to blank `UNTITLED` with one `INK` layer | Recover after a bad storyboard compile (stale layer ids) |

### 3.3 The reliable loop (now feasible)
```
draw_composition → export_png → (agent reads PNG) → measure/critique →
transform_anchors or redraw → export_png → inspect → commit
```
This is the "seeing model" loop: the agent can see its output, measure it, and correct. It is slower than diffusion but **fully editable and controllable**.

---

## 4. Honest verdict: DSL vs frontier ML labs

### What the DSL approach actually is good at
- **Full editability**: every mark is a command; change one number and the whole drawing updates.
- **Exact proportions**: anchors and constraints enforce canons (Loomis, 8-head, five-eye) mathematically.
- **Clean output**: vector strokes render crisply at any scale; no diffusion artifacts.
- **Mixed tools**: silhouette + ink line + flat color + halftone + hatch in one page (the engine's demonstrated strength).
- **Zero-generation cost**: no GPU, no sampling latency, no prompt lottery.

### What it cannot realistically match
- **Raw visual fidelity / detail**: hand-plotted vector art tops out at flat "sticker" quality. Diffusion models render appealing hair, subsurface skin, expressive eyes, and atmospheric lighting in one forward pass. We cannot match that with current primitives.
- **Anime-style appeal**: detailed faces, appealing proportions with style, dynamic hair — these are where diffusion excels and the DSL currently struggles (verified: jaw/neck/collar looked broken in v4; hair helmet-ish).
- **Speed of a finished image**: one diffusion sample beats dozens of hand-plotted corrections.

### The credible path: hybrid
**DSL for structure, model for texture.** Use the constructive language for the scaffolding, proportions, panel layout, silhouettes, and ink line work — the things that need to be controllable — and treat detail/rendering as an optional layer (reference underlay first; potentially a local diffusion detail pass later). Do not promise to beat Midjourney/Stable Diffusion on beauty. Promise to beat them on **control, editability, and reproducibility**.

**Bottom line**: the DSL is a *comic/diagram studio*, not a *picture generator*. That is a narrower but more defensible product.

---

## 5. Concrete plan with checkpoints

### Phase 1 — Stabilize the harness (this month)
- [x] Blank startup, no boot demo (committed `45837fc`)
- [x] Dev loop: lld + lean debug profile + headless probe + dev.ps1 (committed `e1c1ea9`)
- [ ] Add `snapshot`, `clear_page`, `reference_underlay` tools
- [ ] Add `construction_head` primitive (Loomis scaffold)
- [ ] Verify layer id reset works after `compile_storyboard` (stale ids currently break re-draws)

### Phase 2 — Prove visible capability (next 1–2 months)
- [ ] Draw one character live using construction + proportions + mixed tools (INK + FLATS + CONSTRUCTION layers)
- [ ] Reach "impressive but honest" level: bold graphic portrait with correct Loomis scaffold visible, five-eye spacing, clean silhouettes
- [ ] Document the draw→export→inspect→correct loop with captured PNGs at each stage
- [ ] Do **not** ship any hardcoded demo on app load

### Phase 3 — Honest capability boundary (ongoing)
- [ ] Publish the verdict (this document) with the hybrid position
- [ ] If pursuing detail, add a reference-underlay + optional local diffusion detail pass — explicitly optional, never the default
- [ ] Keep light theme, HUD, full pan/zoom

### Phase 4 — Scale (later)
- [ ] Panel/bubble system for multi-page comics
- [ ] BCI command layer (long-term; same MCP protocol, different input)
- [ ] `critique` heuristic tool for proportion feedback

---

## Immediate next moves
1. Read `v4_final.png` honestly — it was drawn over the storyboard page (stale layer ids after `compile_storyboard`), so treat it as invalid, not as a finished portrait.
2. Reset to clean page: `clear_page`, recreate `BACKHAIR, FLATS, INK, FRONTHAIR, DETAIL, CONSTRUCTION`, capture new ids.
3. Decide direction: keep polishing the vector portrait, pivot to bold graphic/ink-manga, or hybrid (DSL structure + optional diffusion detail).
4. Write the harness tools (`snapshot`, `clear_page`, `reference_underlay`, `construction_head`).
5. Present this verdict and plan to the user for acceptance.
