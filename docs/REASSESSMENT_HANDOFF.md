# Solemn4D — Reassessment & Handoff (2026-12-14)

**Status:** Implementation paused by owner decision. This document is the honest
capability assessment requested instead of another art iteration.

**Read with:** `docs/ART_QUALITY_HANDOFF.md` (the earlier authoritative goal note).
That document correctly cites `C:\Users\PRAISE\Downloads\spiderman.jpg` as the
bare-minimum craft benchmark (lines 5, 9, 30, 127) and forbids tracing it.

---

## 1. TL;DR

- The **constructive-DSL idea is sound** and is not the problem.
- The **LLM-commands-the-canvas loop is not a dead end** and is not the problem.
- The **current 3D-primitive renderer is the dead end for art quality.** It
  produces a flat-shaded mannequin, not comic illustration. Parameter tuning
  cannot close the gap to the benchmark.
- **JEPA is not the answer** to this problem (see §5). It is a representation-
  learning architecture, not a controllable drawing engine.
- To reach the benchmark you must replace the *rendering foundation* (2D ink/
  flats system, or a hybrid with an image model). The agent loop can be kept.

---

## 2. Verified evidence (not claims)

Ground truth was produced **headlessly**, bypassing the live MCP/egui path, so
there is no server race or stale-frame ambiguity:

```
scripts/probe_hero.json  --render_parametric_figure-->  export/probe_hero.png
```

Command used:

```powershell
cargo +stable-x86_64-pc-windows-gnu run -p solemn-engine --example draw_probe -- `
  scripts/probe_hero.json export/probe_hero.png 1.0
```

Result: `draw_probe: 1/1 commands ok, 2 layers, wrote export/probe_hero.png`.

**What that image actually shows:** a gray mannequin with tube limbs, ball
hands with scratch marks, a flat trapezoid torso, a featureless dark oval head
with two dot eyes and spiky hair, uniform cross-hatch shading, a red diamond
emblem, and a background of a dark wall plus stray radial floor lines.

**Compare:** the benchmark is a fully inked and colored comic figure — anatomy,
costume construction, line-weight hierarchy, form-following hatching, dramatic
value design, perspective environment, strong silhouette.

This is not "a bit rough." It is a different class of output. Say so plainly.

---

## 3. What actually exists vs. what does not

### Real and working
- Rust workspace: `solemn-engine`, `solemn-app`.
- `Document` / `Page` / `Layer` model, undo, anchors, snapshots.
- `command::apply` / `dispatch` tool layer with JSON params (large surface).
- Headless probe loop: `examples/draw_probe.rs` (script JSON → PNG). **This is
  the fast, trustworthy art-iteration loop. Use it.**
- `form.rs`: parametric 3D figure generator — `FigureSpec`, `Proportions`,
  `PoseTargets`, two-bone IK, camera projection, auto-fit framing, value ladder
  (base/mid/core), tapered strokes, hatching helpers, `build_face`, hair.
- MCP server at `127.0.0.1:7331` (`/health`, `/scene`, `/command`, `/mcp`).
- Bezier shape support across kernel/command/canvas/render/export.
- PNG export; SVG export for shapes.

### Does not exist / does not work well
- **Professional-looking art output.** This is the core failure.
- Reliable synchronous `POST /command` semantics (see §8).
- `render_parametric_figure` honors `cx`/`cy`/`scale` params — **it does not**;
  it auto-fits the page and ignores them. Callers passing them get silent no-ops.
- Real hands/feet (balls and wedges), real face (dots), real costume panels,
  real line-weight hierarchy, form-following hatching at comic quality.
- Environment that reads as a place rather than debug geometry.

---

## 4. Root cause: why the render looks like a mannequin

`form.rs` is a **3D primitive shader**:
- Limbs are swept tubes (`tube_polygon`) filled with 3 flat values.
- Torso is one hand-authored silhouette polygon.
- Head is an oval plus `build_face` screen-space strokes.
- Shading is base/mid/core flat fills with a rotated hatch for `Mat::Suit`.
- Ink is mostly `stroke_uniform` — near-constant width.

Comic craft needs the opposite emphasis: **2D contour design, line hierarchy,
form-following hatching, deliberate value grouping, costume construction, and
perspective.** You can add more 3D parameters forever and still get a mannequin,
because the *drawing* layer (how ink describes form) is missing.

**Conclusion:** stop tuning this renderer for realism. Either rebuild the
renderer as a 2D ink/flats system, or hybridize with an image model.

---

## 5. LLM loop vs. JEPA — straight answer

- **LLM loop:** viable as the *interface*. It can reason about pose, framing,
  palette, and targeted edits, and it can call a DSL. It is only as good as the
  renderer underneath. Keep it.
- **JEPA:** a self-supervised architecture that predicts masked targets in a
  learned latent space. It is excellent for representation learning / world
  models. It is **not** a controllable generative renderer, gives no editable
  strokes, and does not provide reliable "change only the hair color." Adopting
  JEPA would replace a hard, tractable rendering problem with a harder,
  less-controllable one. **It is not the fix for this goal.**
- If the goal ever shifts to "learn a latent art prior and sample from it,"
  that is a different product with different editability guarantees.

---

## 6. Realistic options (pick one before writing more code)

### A. Rebuild the renderer as 2D vector ink/flats  *(aligned with the vision)*
- Replace tube/primitive shading with: tapered contour hierarchy (thick outer,
  thin interior), form-following hatching, flats + shadow shapes, costume panel
  construction, real face construction, perspective environment.
- Keeps the constructive DSL, editability, and no-diffusion stance.
- **Effort:** high (weeks). **Ceiling:** clean professional comic, not
  painterly. **Risk:** medium — craft is hard but deterministic.

### B. Hybrid: constructive structure + image-model finish
- Keep the scene graph/DSL for pose, layout, masks, and targeted edits; let a
  local image model produce the painted look; use masks for edits (hair color).
- **Effort:** medium. **Ceiling:** high visual quality. **Risk:** model
  dependency; weakens pure-constructive purity; edit reliability depends on
  inpainting/masking quality.

### C. Commit to a deliberate flat/graphic comic style on the current engine
- Stop chasing realism; design a clean, flat-color, strong-silhouette look that
  the primitive renderer *can* do well (think flat vector poster art).
- **Effort:** low–medium. **Ceiling:** stylized, not benchmark-level.
  **Risk:** low, but may not satisfy the stated bar.

**Recommendation:** if the benchmark is truly the floor, choose **A**. If speed
to a professional-looking image matters more than purity, choose **B**. Do not
choose C unless the bar is explicitly lowered.

---

## 7. If continuing with A — concrete first steps

1. Freeze `form.rs` as reference; create `ink.rs` (2D drawing layer).
2. Define a 2D `Stroke` with per-point width, taper, and a `role`
   (contour / interior / hatch / accent). Render with a proper width profile,
   not constant width.
3. Build a `Figure2D` from the existing IK skeleton projected to 2D, then draw
   contours from it: outer silhouette thick, interior form lines thin.
4. Implement form-following hatching (direction from a 2D normal field), not
   screen-angle hatching.
5. Add costume construction (panel seams, boots, gloves, chest emblem) as
   explicit shapes, not texture.
6. Rebuild the face as constructed 2D geometry (eye socket, lid, iris, nose
   planes, lip volumes) at readable scale.
7. Keep `draw_probe` as the acceptance loop: render → view PNG → score against
   the benchmark's craft criteria (silhouette, anatomy, line hierarchy, value,
   costume, environment, finish).

---

## 8. Known bugs / risks (fix before trusting the live loop)

- **`POST /command` is fire-and-forget.** `forward()` uses `try_recv()` and
  returns `{"ok":true,"status":"accepted"}` before the job runs. The job is
  applied by `pump_jobs()` on the egui repaint thread. If egui idles, jobs can
  lag; clients must poll `GET /scene`, and even then a subsequent `export_png`
  can race. **This has produced misleading "it didn't change" results.**
  Prefer `draw_probe` for art iteration until this is made deterministic
  (e.g., execute `command::dispatch` directly on `doc_server` with a proper
  version/sync strategy, or block with a generous timeout and forced repaint).
- **Doc sync is one-way.** `pump_jobs` does `*doc_server = self.doc.clone()`,
  so any server-side direct mutation would be overwritten by the UI copy.
  Resolve ownership before making the server authoritative.
- **`render_parametric_figure` ignores `cx`/`cy`/`scale`.** Auto-fit only.
- Build: kill `solemn-app.exe` before rebuilding (file lock). Use the mingw
  toolchain on PATH + `CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER`; cargo often
  exits 1 on success — trust `Finished`.

---

## 9. Uncommitted working-tree state

```
M crates/solemn-engine/src/command.rs   (+7)   render_parametric_figure schema/params
M crates/solemn-engine/src/form.rs      (+363/-108)  hatching rewrite, face rewrite, torso pitch
M crates/solemn-engine/src/server.rs    (+11/-?)  non-blocking forward()
?? docs/ART_QUALITY_HANDOFF.md
?? scripts/probe_hero.json
```

The tree **compiles** (engine + example build cleanly with warnings). The
changes are partial art experiments, not a finished improvement.

---

## 10. Bottom line for the next owner

Do not claim an art-quality milestone from this codebase. The agent loop and
DSL are real; the renderer is not. Decide A vs. B first, then build the drawing
layer before adding any more tools or UI. Use `draw_probe` + the benchmark image
as the only acceptance test.
