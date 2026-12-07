# The Drawing Compiler

> Solemn4D's thesis: a comic page is a **compiler output**, not a pile of shapes.
> Input = intent (semantic, textual). Output = inked, lit, lettered art.
> The agent edits *meaning*, the engine resolves *form → light → line → tone → type*.
> And because the engine can *describe its own output in structured language*, a blind
> text model can read the drawing with granular detail and iterate like a vision model would.

This document is the complete capability map and the build order. It is deliberately
exhaustive: the goal is the *whole* craft of comic-making, not a demo.

---

## 0. Why the current demo is ugly (the diagnosis that drives everything)

The demo renders **symbols of shapes** — an ellipse for a head, a rectangle for a torso,
a capsule for a limb — uniformly stroked, with decorative offset shadows and the
construction skeleton still visible. That is a diagram, not a drawing.

Drawing quality is three things we don't reliably have yet:

1. **Form** — bodies are *volumes in a camera*, not 2D symbols. Silhouette is a projection.
2. **Light** — one key light, form shadow from normals, quantized to 2–3 values (notan).
3. **Weight hierarchy** — contour lines 3–5× interior detail lines, tapering, occlusion thickening.

Everything below exists to serve those three, plus the agent layer that lets a text model
drive them blind.

---

## 1. The compiler stages

```
 intent ─▶ layout ─▶ scene/camera ─▶ construction ─▶ costume/hair/face
        ─▶ light/value ─▶ ink ─▶ tone/texture ─▶ background ─▶ color?
        ─▶ lettering ─▶ composition checks ─▶ consistency ─▶ export
                                   ▲
                        the Senses (structured feedback) ▲
                                   │
                          agent edits intent / IR ◀──────┘
```

Each stage is a real transformation with its own math — not a styling pass. A stage can be
skipped (e.g. color), re-ordered by style presets, and every stage emits both **geometry**
and a **description** the agent can read.

### The agent surface

The page compiler is exposed to models as two MCP tools:

- `storyboard_schema` — the complete spec vocabulary (layouts, poses, backgrounds,
  balloons, SFX) plus a minimal valid example. Call it before authoring.
- `compile_storyboard` — takes `{ "spec": <storyboard JSON> }` (or `"file"`), compiles
  every page, loads the requested page into the live editor, writes PNGs, and returns
  the Senses report. The same call works from the in-app terminal and an external agent.

The spec is plain JSON. `docs/storyboard-spec.json` is a complete page authored only as
data; `cargo run -p solemn-engine --example storyboard_json` compiles and renders it
without any Rust scene code. This is the point: the model writes meaning, the engine
writes the drawing.

### Watching it draw

- Startup art is `docs/storyboard-spec.json` compiled through the same
  `compile_storyboard` path an agent uses. The old hand-coded kernel demo is a fixture
  only; it is no longer the product showcase.
- **RUN SHOWCASE** reloads that spec-driven page and replays it: committed art is hidden
  and the canvas re-draws every shape and stroke in document order.
- **WATCH DRAW** replays the current page the same way — shapes fade in and strokes
  reveal along their paths with one agent cursor.
- An external MCP agent can draw live without the showcase: `agent_begin_session`, then
  `agent_draw_stroke` with `commit:false` for each stroke, then `agent_end_session`.
  The canvas animates the batch and commits it at the end.
- A successful `compile_storyboard` call starts the same replay automatically, so an
  agent-authored page assembles on the board instead of snapping in fully formed.

### The embedded terminal

The **TERM** tab is a real PTY (ConPTY on Windows), not a fake log. It starts a shell in
the workspace and can relaunch directly into `opencode`.

1. Click **WIRE MCP** once. This writes `opencode.json` for the current workspace with
   the live server port.
2. Click **OPENCODE** (or run `opencode` in the shell). The terminal forwards keyboard
   input, paste, resize and ANSI colour; the app keeps repainting while the TUI runs.
3. Prompt the agent to use `storyboard_schema` then `compile_storyboard`. The compiled
   page loads into the editor and auto-replays on the canvas beside the terminal.

opencode's remote MCP transport expects an SSE handshake that the tiny in-process Rust
server does not implement, so `scripts/solemn4d-mcp.mjs` is a stdio ↔ HTTP bridge. The
project `opencode.json` launches it with Node and points it at the app's `/mcp` endpoint;
`WIRE MCP` writes an absolute path when the bridge is present. Use **INK/PAPER** to flip
the terminal surface for dark or light TUIs.

---

## 2. Complete capability catalog

Checkboxes are build-tracking. Grouped by stage; within a stage, "techniques" are the craft
knowledge the engine must encode, "tools" are what an agent/human operates.

### Stage 0 — Intent & script
- [ ] Script / beat model: scenes, beats, dialogue, captions, SFX cues.
- [ ] Page-turn / reveal planning (what the reader learns when).
- [ ] Pacing model: decompression vs compression (which beats get space).
- [ ] Tone/genre tag → selects style preset (manga shonen / seinen / shojo / gekiga / chibi;
      superhero; indie; noir; ligne claire; webtoon; manhwa; realist; cartoon).

### Stage 1 — Layout, thumbnails, page design
- [ ] Panel grid types: regular, staggered, splash, inset, bleed, borderless, freeform.
- [ ] Panel size ∝ narrative importance; page rhythm (gutter density).
- [ ] Reading flow: Z-pattern (west) / right-to-left (manga) / webtoon vertical.
- [ ] Thumbnail pass: value-block the page before any detail (notan of the whole page).
- [ ] Page templates: screen / US comic / A4 / webtoon / square; bleed + safe margins + DPI.
- [ ] Gutter / border / frame styles: clean, hand-inked, rough, angled, torn.

### Stage 2 — Scene, camera, perspective
- [ ] 3D camera: position, target, focal length (lens), roll (dutch), aspect, DOF.
- [ ] Perspective systems: 1/2/3-point, 4/5-point curvilinear, fisheye, isometric.
- [ ] Perspective rulers feed the *camera*, so figures/backgrounds share one space.
- [ ] Shot sizes: extreme wide → wide → medium → close → extreme close.
- [ ] Angles: eye, low (hero), high (vulnerable), dutch tilt, over-shoulder, POV, worm/bird.
- [ ] Depth staging: foreground / midground / background, overlap, aerial perspective.
- [ ] Lens effects: foreshortening, wide-angle distortion, compression (tele), DOF blur.

### Stage 3 — Construction (the figure)
- [ ] Proportion canons: 8-head heroic, 7.5-head realistic, 6-head manga, 4-head chibi (parametric).
- [ ] Volumes: ribcage (egg), pelvis (box), head (sphere + jaw wedge), hands, feet.
- [ ] Limb chains as tapered, overlapping capsules; joint pivots; elbow/knee cap offsets.
- [ ] Gesture / line of action; contrapposto; weight shift; balance; S-curve.
- [ ] Pose library + procedural pose blending + IK targets (hands/feet plant points).
- [ ] Anatomy landmarks & muscle forms (clavicle, SCM, deltoid, pecs, abs, ASIS, scapula...).
- [ ] Body variation: build (ecto/meso/endo), age, gender, height, stylization level.
- [ ] Foreshortening via projection (no hand-faked "toward camera" hacks).
- [ ] The hard parts: hands (pose library + parametric), feet, neck/shoulder junction.

### Stage 4 — Costume, hair, props
- [ ] Cloth simulation-lite: drape categories — pipe, tension, compression, spiral, half-lock, diaper.
- [ ] Fabric model: weight/stiffness → fold frequency & amplitude; gravity vs motion.
- [ ] Costume as flat shapes + seams + trim + closures, conforming to body volumes.
- [ ] Hair: clumps with flow direction, part, taper-to-point, negative-space gaps, volume,
      sheen highlight cuts; styles library; wind/motion.
- [ ] Props: parametric library + attachment to hands/body; perspective-consistent.
- [ ] Materials: fabric patterns, metal sheen, leather, glass, energy/glow.

### Stage 5 — Light & value (notan)
- [ ] Key/fill/rim/ambient rig; direction, intensity, softness, color temp.
- [ ] Form shadow from surface normals → terminator; core shadow; reflected light; occlusion.
- [ ] Cast shadows: occluder → receiver projection (per panel light).
- [ ] **Value quantization**: 2 / 3 / 5 tone ladder per style preset (manga = 2–3).
- [ ] Notan check: panel must read as a value poster at thumbnail size.
- [ ] Local value vs light value; value grouping; focal value contrast.
- [ ] Special lighting: rim/backlight, underlight, chiaroscuro, god rays, silhouette.
- [ ] Atmospheric perspective: contrast/value falloff with depth.

### Stage 6 — Inking (line)
- [ ] **Line-weight hierarchy**: contour/silhouette (heavy) > crease/overlap (medium) > detail
      (light); weight ∝ 1/depth; heavier on shadow side; occlusion thickening; taper along stroke.
- [ ] Line quality: confident, slight overshoot at corners, speed variation, intentional ends.
- [ ] Hatching: parallel, cross, contour/form-following, feathering; density = value.
- [ ] Spot blacks: design silhouette masses; negative-space carving; white-out highlights.
- [ ] Inking style presets: bold manga, feather/quill, dry-brush, technical* (Moebius), brush.
- [ ] Construction never leaks into the final ink layer (guide layer only).

### Stage 7 — Tone, texture, screentone
- [ ] Halftone: LPI, angle, dot shape (round/line/ellipse/square), tone-on-tone, gradients.
- [ ] Tone must respect form: tones conform to body/background masks, not screen-space boxes.
- [ ] Texture library: skin, hair sheen, fabric weave, metal, stone, ground, sky, energy.
- [ ] Pattern fills for clothing/backgrounds; procedural patterns.
- [ ] Tone vs hatch arbitration (avoid moiré: coordinate angles).
- [ ] Digital blend modes: multiply, screen, overlay for tone/shading integration.

### Stage 8 — Background & environment
- [ ] Set builder: buildings (roofline rhythm, facade detail LOD), interiors, nature.
- [ ] Background simplification: abstract to silhouette/shape block (comic convention).
- [ ] Establishing shots & background plates reused across panels (consistency).
- [ ] Atmosphere: fog, rain, snow, dust, particles, light shafts, reflections.
- [ ] Detail LOD by distance-to-focal and depth (selective detail in the world too).

### Stage 9 — Color (optional path)
- [ ] Palette theory: hue/shade/tint, limited palettes, spot color, duotone.
- [ ] Color script per scene (mood, temperature arc).
- [ ] Flat color + cel shading + ambient occlusion tint; rim color.
- [ ] Color as narrative (warm/cool contrast, focus saturation).

### Stage 10 — Lettering & SFX
- [ ] Balloons: speech, thought, whisper, shout/burst, narration box, caption.
- [ ] Tail logic: speaker targeting, reading order (top-left / top-right manga), collision avoidance.
- [ ] Font system per genre; hand-lettering feel; weight/emphasis; drop shadow/outline.
- [ ] Lettering placement respects art (never cover the focal face; flow with the eye).
- [ ] SFX: integrated (drawn into the art) vs overlaid; custom drawn SFX; impact bursts.
- [ ] Word balloons as shape language (jagged = loud, round = calm, wavy = weak).

### Stage 11 — Composition & cinematography checks (the "taste" layer)
- [ ] Rule of thirds / golden ratio / dynamic symmetry guides (construction, not final).
- [ ] Leading lines, framing-within-framing, figure-ground separation.
- [ ] Silhouette readability; pose clarity (no ambiguous reads).
- [ ] Focal hierarchy: one clear primary read, secondary, tertiary.
- [ ] Balance: visual mass distribution vs panel center.
- [ ] Tangent detection (kissing edges, crowding, mergers) — a classic amateur tell.
- [ ] Negative space & tension; breath room around figures and balloons.
- [ ] Eye path through the page; panel-to-panel continuity of direction.

### Stage 12 — Consistency & model sheets
- [ ] Character DNA: parametric face/body/costume/hair record; proportion lock.
- [ ] Model sheets: front / side / 3-4 / back / expression sheet / costume sheet / prop sheet.
- [ ] Cross-panel consistency: same character renders from same DNA + same camera rules.
- [ ] Set/background consistency; palette consistency; line-weight consistency.
- [ ] Deviation budget report (what drifted between panels).

### Stage 13 — Style system
- [ ] Style = parameter vector over every stage: proportion canon, value scheme, line-weight
      curve, hatch density/angle, tone LPI/angle, detail allocation, palette, lettering, composition bias.
- [ ] Presets: manga families, superhero, indie, noir, ligne claire, webtoon, cartoon, realist.
- [ ] Style blending / custom style capture from a reference description.
- [ ] "Selective detail" dial = the master style lever (how much to omit).

### Stage 14 — Production & export
- [ ] Layer stack: construction / flats / tone / ink / color / lettering (non-destructive).
- [ ] Undo/redo, versioning, branch comparison.
- [ ] Export: PNG (print + web), SVG (vector), webtoon strip, print PDF (bleed/CMYK-ready).
- [ ] Resolution/DPI/bleed/safe-margin enforcement; page templates.
- [ ] Asset import (reference images → construction guides), palette import.

---

## 3. The agent layer (this is the product)

### 3.1 Semantic IR / scene graph
The agent edits **meaning**, never pixels:

```json
{"page":"P01","panels":[
  {"id":"p1","shot":"low_wide","camera":{"focal":24,"tilt":8},
   "light":{"key":"rim_upper_left","contrast":"high","value_ladder":"manga_3"},
   "subjects":[
     {"char":"hero","pose":"swing","loa":"rising_diagonal",
      "foreshorten":"right_arm_fwd","costume":"night_suit","hair":"wind_swept"}]}]}
```

Poses, characters, cameras, lights, styles are **named and parametric**, so a text model
reasons symbolically ("make it a low hero angle, rim light, three-value manga, focus on the
fist") and the engine expands it to geometry. This is the drawing compiler's front end.

### 3.2 Live, watchable execution
- Every op is streamed with timing; canvas does **progressive stroke-by-stroke reveal**.
- **Watch mode** plays the real pipeline as a timelapse: block-in → forms → value → ink →
  tone → lettering. Watching the agent draw = watching the compiler run stage by stage.
- Fills animate into closed regions (the old "fill the shapes as it draws" vibe).
- **Human-in-loop**: pause / scrub / branch / edit any stage, then resume or redirect.

### 3.3 The Senses — a description language for drawings
This is how a **blind text model reads a drawing with granular detail**. Three layers:

**(a) Structural report (facts from the scene graph)** — deterministic, symbolic:
proportions, landmarks, pose trees, cameras, layer hygiene, construction-leak, reading order.

**(b) Perceptual report (image-space measures)** — computed from the render:
per-region value histogram, ink coverage, line-density heatmap, contrast-to-background,
silhouette readability, focal-mass centroid, tangent count, edge coherence at thumbnail size.

**(c) Critique (judgment)** — named issues with location, severity, evidence, and a fix op.

A region reads like this to the model:

```
REGION face_a  (bbox 423,310,180,210)  role=face  material=skin
  value_hist {paper 0.62, tone 0.30, black 0.08}
  line_density 0.14/px   contrast_to_bg 0.41
  features {eyes 2, brows 2, nose 1, mouth 1}
  issues  [LINE_UNIFORM(0.7), FOCAL_DRIFT(0.3)]
```

**Controlled vocabulary (the dictionary).** Named, prescriptive issues — machine-actionable:

| id | meaning | fix |
|---|---|---|
| `SIL_MERGE` | subject silhouette value ≈ background | rim/border, bg value shift, spot black behind |
| `LINE_UNIFORM` | stroke widths lack hierarchy in region | raise contour weight, thin details |
| `TANGENT` | two edges kiss/crowd | offset one silhouette |
| `ANATOMY_RATIO` | head:body or limb ratio off canon | adjust proportions |
| `VALUE_CRUSH` | >X% area below value 0.1 | open shadows, lift reflected light |
| `FOCAL_DRIFT` | ink mass centroid far from intended focus | reallocate detail/contrast |
| `CONSTRUCTION_LEAK` | skeleton strokes on final layer | hide guide layer |
| `TONE_CLASH` | hatch angle ≈ tone angle (moiré) | re-angle tone |
| `BALLOON_ORDER` | balloons out of reading order | reflow tails/positions |
| `CROSS_PANEL_DRIFT` | same char differs beyond tolerance | re-instantiate from DNA |
| `STIFF_POSE` | low line-of-action curvature | re-pose gesture |
| `MUD` | overworked mid-density region | clear + rebuild value grouping |

The model reads the report, picks issues, and either edits the IR or calls a fix op — the
same loop a vision model would run, but auditable and reproducible.

### 3.4 Planning hierarchy
`page → panel → subject → part → stroke`. The agent plans top-down and the engine can
re-render any subtree without regenerating the whole page.

### 3.5 Retrieval + procedural hybrid
Pose library, expression library, background plates, style presets, prop bundles — retrievable
by tag; procedural fallback when nothing matches. (Finite means, infinite output.)

### 3.6 In-app agent console
- Built: dockable **TERM** tab backed by a real ConPTY. Run `opencode` or a shell beside
  the canvas; input, paste, resize, ANSI colour and TUI redraws all work.
- `WIRE MCP` + `scripts/solemn4d-mcp.mjs` connect opencode's local stdio transport to the
  app's `/mcp` endpoint, so the agent's `compile_storyboard` call lands on the same board.
- The AGENT tab keeps the MCP endpoint, live log and replay controls; the human and the
  agent share one canvas and one history.

---

## 4. Build order (milestones)

The order is chosen so each milestone is *visible* and *not ugly*, and the agent loop comes
online early so the art improves *under* it.

- **M0 — One panel, done right (the "not ugly" gate).** One hero figure from 3D volumes in a
  camera; one key light + 3-value notan; line-weight hierarchy ink; construction hidden.
  Success = a single panel that reads as *drawn*, not schemed.
- **M1 — The Senses v1.** Structural + perceptual report + issue lexicon for the core defects
  (SIL_MERGE, LINE_UNIFORM, TANGENT, VALUE_CRUSH, FOCAL_DRIFT, CONSTRUCTION_LEAK).
- **M2 — In-app agent console + live watch.** Chat + streaming log + progressive render +
  timelapse + pause/edit/branch.
- **M3 — Critic loop.** Text agent iterates on M0's scene against the M1 report until thresholds
  pass; optional vision critic as second reader.
- **M4 — Construction library.** Pose/proportion/anatomy system, costume drape, hair clumps.
- **M5 — Faces & expressions.** Loomis/Reilly planes, eyes/nose/mouth/ears, expression set.
- **M6 — Backgrounds, camera, perspective.** Sets, LOD, atmosphere, shared camera.
- **M7 — Tone & texture.** Form-conforming masks, halftone variants, textures, moiré guard.
- **M8 — Lettering, SFX, layout.** Balloons, tails, reading order, SFX, page rhythm.
- **M9 — Style system + model sheets + cross-panel consistency.**
- **M10 — Color (optional) + print export.**

---

## 5. Decisions still open

1. **Primary target style** for the quality gate: one flagship style (manga seinen? superhero?)
   tuned to a high bar, with others as presets — or spread evenly?
2. **Gate discipline**: do we refuse to move past M0 until one panel is genuinely good, or
   build breadth in parallel?
3. **Agent model wiring**: local (Ollama, already on machine) vs hosted; text-only vs
   text + vision critic; how much compute we assume per iteration.
4. **Color**: is the product primarily B/W ink (manga) with color as a mode, or color-first?
