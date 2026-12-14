# Solemn4D Art-Quality Research and Handoff

**Updated:** 2026-12-14  
**Purpose:** Durable takeover note for the next coding/research model. Read this before changing the character renderer or claiming a quality milestone.  
**Current judgment:** the current renderer does **not** meet the user's minimum. The supplied Spider-Man image is a benchmark, not an output to trace or reproduce.

## User Goal

Build a live co-creative drawing studio where a text-only model can create, inspect, and edit complex art on the same canvas as a human. Visual models may be an optional higher tier, but are not a prerequisite for the agent loop. The immediate quality test is a professional-looking, dynamic comic figure composition comparable in craft and finish to the Spider-Man reference in the user's Downloads, then a targeted edit such as changing only the character's hair color.

The user is not asking for more UI scaffolding, a feature inventory, or a staged image-processing demo. A milestone counts only when the artwork itself is visibly better and the agent can explain and edit it reliably.

## Benchmark Read

The reference is a portrait comic illustration with these observable properties:

- One unmistakable action silhouette, with the crouched figure dominating the frame.
- Ribcage, pelvis, shoulders, head, and limbs are visibly rotated and foreshortened relative to each other; the torso is not a fixed upright template.
- Strong depth ordering: foreground limbs overlap the torso and architecture; the moon sits behind the figure; city structures recede.
- Red/blue costume regions follow the body surfaces. The web pattern bends with the head, torso, and limbs rather than sitting as screen-space decoration.
- A small value palette, large dark masses, deliberate contour-weight hierarchy, controlled highlights, and selective detail keep the figure readable at thumbnail size.
- The moon, city lights, roof edge, and perspective support the character and the eye path instead of competing with the focal figure.

The target is **quality of process and result**, not pixel similarity to this image. Do not copy its composition, costume design, or linework. Build an original hero design and compare against the benchmark's craft criteria.

## What Was Actually Inspected

### User Downloads

`C:\Users\PRAISE\Downloads\spiderman.jpg` was opened and visually inspected. The Spider-Man reference is substantially more sophisticated than the project's previous generic hero render.

`C:\Users\PRAISE\Downloads\Solemn4D_demo\redraw_out\` contains staged images such as `manga_tokyo__pencil_sketch.png`, `manga_tokyo__manga_ink.png`, `manga_tokyo__screentone.png`, and `portrait_jack_london__manga_ink.png`. The manga-ink street image is a dense edge/threshold-style output, not a constructed comic drawing. The demo folder contains input images and outputs, but the recursive scan found no `.py`, `.rs`, `.md`, `.json`, or `.toml` source/spec files there. Do not represent these outputs as evidence of professional constructive generation.

The older `Drawing-Algorithm` repository converts a thresholded raster into ordered neighboring-pixel paths, simplifies some collinear points, and replays them through mouse automation. It is an ancestor for the idea of a drawing *performance*, not a model of figure construction, art direction, or quality.

### Current Code Reality

The active procedural renderer is `crates/solemn-engine/src/form.rs`. It projects a parametric 3D figure, solves two-bone limb IK, builds stylized torso/limb/head polygons, applies three-value material shading, weighted contours, and small face/hair presets. It is materially stronger than the old line skeleton, but it is still a compact stylized generator, not a production comic-illustration renderer.

A live MCP tool, `render_parametric_figure`, now exposes pose targets, proportions, camera, light, and palette, then writes a raster layer. This makes the renderer callable by an agent. The raster result is **not yet a fully semantic editable character**: subsequent character-color changes do not recolor the raster's internal hair/skin/costume regions. The role-aware recolor operation currently works on authored pose strokes tagged with semantic color roles.

A bug was found and fixed: the pose solver ignored `spine_lean.y`, and the torso silhouette, belt, collar, emblem, shoulder seams, and neck used fixed canonical Y coordinates. A pelvis-centred `torso_pitch` transform is now applied to the upper-body landmarks and corresponding drawn torso details. MCP accepts `pose.torso_pitch_degrees` and clamps it to +/-65 degrees. This is an enabling fix, not proof that crouching/anatomy are solved.

Other prior work in this workspace:

- `describe_scene` returns page-coordinate bounds, element samples balanced across layers, character IDs and color roles, and explicitly labelled bounding-box overlap relations. It does not claim pixel-accurate occlusion.
- MCP command forwarding returns the real UI-thread result with a bounded timeout rather than always replying "accepted".
- `agent_replay` starts the canvas replay after a batch, so marks are visibly drawn rather than only appearing fully rendered.
- PNG rendering respects `filled: false` for rectangles/ellipses.
- The dev PowerShell wrapper no longer recursively shadows the Cargo executable.

## External Research: Verified and Not Yet Verified

### Verified Source Material Consulted

1. [Blender Grease Pencil Structure](https://docs.blender.org/manual/en/latest/grease_pencil/structure.html): editable points carry 3D location and appearance attributes such as thickness, alpha, weight, and UV rotation; connected points form edit lines and strokes render with materials. **Takeaway:** preserve stroke samples and appearance attributes as first-class editable data.
2. [Blender Grease Pencil Modifiers](https://docs.blender.org/manual/en/latest/grease_pencil/modifiers/index.html): the system separates generation, deformation, color, and edit modifiers, including armature deformation and thickness changes. **Takeaway:** edits should be non-destructive operations on semantic marks, not destructive repainting of flattened pixels.
3. [Blender Grease Pencil Introduction](https://docs.blender.org/manual/en/latest/grease_pencil/introduction.html): Grease Pencil is used for 2D animation, cut-out animation, motion graphics, and storyboarding, and supports pressure-sensitive drawing. **Takeaway:** the live timeline and layered stroke model are as important as the final still.
4. [Krita paint-op utility source](https://github.com/KDE/krita/blob/master/plugins/paintops/libpaintop/kis_paintop_plugin_utils.h), [hairy paint-op source](https://github.com/KDE/krita/blob/master/plugins/paintops/hairy/kis_hairy_paintop.cpp), and [freehand input helper](https://github.com/KDE/krita/blob/master/libs/ui/tool/kis_tool_freehand_helper.cpp) were located by source search. Search hits expose timing/spacing helpers, pressure-based rates, dab density, and cursor-position history. **Only search excerpts were inspected, not the complete implementation.** Read the full files and verify the GPL license/compatibility before adapting code; do not copy source without license review.

### Research Still Required

The attempted direct fetches of Proko and Drawabox pages did not produce extractable content. Do **not** claim a comprehensive external study has already happened. A takeover model should consult the actual books/manuals or accessible author pages and extract operational rules, with page/URL references:

- Andrew Loomis, *Figure Drawing for All It's Worth*: proportion and mass construction.
- Michael Hampton, *Figure Drawing: Design and Invention*: gesture, mannequinization, anatomical forms.
- Michael Mattesi, *Force: Dynamic Life Drawing*: action lines, rhythm, compression/stretch.
- Scott Robertson, *How to Draw*: perspective, camera, and constructed forms.
- Marcos Mateu-Mestre, *Framed Ink*: focal hierarchy, value grouping, composition, eye path.
- James Gurney, *Color and Light*: light-source logic, local color vs illumination, reflected light.
- Klaus Janson, *The DC Comics Guide to Inking Comics*: contour/detail hierarchy and ink craft.
- Stan Lee and John Buscema, *How to Draw Comics the Marvel Way*: comic staging and simplified anatomy.

Use these as sources of general principles, not as permission to reproduce a living artist's signature style or a copyrighted character sheet. Record exact editions/pages/URLs in this file when actually consulted.

## Programmed Drawing Process

The renderer should be driven by a semantic scene/character model. JSON is a transport/persistence format; it is not the drawing ontology. The authoring model needs typed objects, transforms, constraints, appearance roles, and provenance.

A proposed figure graph is:

```text
CharacterInstance
  DNA: proportion canon, build, head design, palette, costume regions
  Pose: pelvis, ribcage, head, shoulder/hip pivots, joint targets, contact points
  Camera: view transform, focal length, projection, framing
  Surface regions: skin, hair masses, costume panels, props
  Appearance: materials, value ramps, contour rules, pattern fields
  Marks: semantic ink paths, flats, shadows, highlights, textures, lettering
  Derivation: source intent, tool, parameters, parent marks, edit history
```

A comic-figure image should be compiled in this order; each stage has an inspectable result and can be replayed as actual commands:

1. **Brief and thumbnail:** logline, focal subject, action verb, panel aspect, camera angle, lighting key, 3-value silhouette. Reject the frame if the action is ambiguous at thumbnail size.
2. **Gesture and balance:** line of action; pelvis and ribcage as independent masses; planted/contact points; projected centre of mass and support polygon. Solve joint targets, then expose the pose skeleton for inspection without leaking it into the final render.
3. **Camera and foreshortening:** project 3D joint/mass points through the same camera. For perspective camera coordinates, `x_screen = f*x/z`, `y_screen = f*y/z`, followed by viewport fit; do not fake a near hand by scaling a 2D circle independently of the arm.
4. **Primary forms and silhouette:** ribcage, pelvis, skull/jaw, limbs, hands/feet, overlaps. Test silhouette and tangencies before costume seams or texture.
5. **Costume/props:** define surface patches attached to body segments; seams and patterns inherit transforms and projection. Spider-web motifs must be generated in a local surface frame then projected, not drawn as arbitrary screen-space lines.
6. **Lighting/value:** choose key/fill/rim; derive terminators from normals; group into 2-3 values for a graphic-comic pass; add cast/occlusion shadows separately. Check grayscale and thumbnail readability.
7. **Ink:** use heavy outer contour and overlap accents, medium structural folds, sparse fine detail. Taper and pressure/velocity shape the stroke; hatching follows form and is clipped to masks.
8. **Color and finish:** flats by semantic region, shadow/highlight layers, limited palette, background detail level-of-detail, lettering/SFX and final composition check.
9. **Human/agent correction:** expose errors with location and evidence; edits target a region, role, pose target, surface, or style parameter. Re-render only affected dependencies and animate the actual operations.

A finite grammar can generate many compositions, but does not guarantee beauty. Each operation needs causal semantics and a visible test, and the renderer needs a way to reject unreadable output instead of piling on detail.

## Mathematical/Engineering Model

### Camera

For camera-space point `P=(X,Y,Z)` and focal length `f`, perspective projection is `(fX/Z, fY/Z)` before viewport fitting. Orthographic/isometric/curvilinear camera models should be explicit alternatives, not hand-adjusted coordinates.

### Rig

Store joints in a hierarchy and solve limbs from target constraints. A 2-bone chain with lengths `l1,l2` and root-target distance `d` is reachable only if `|l1-l2| <= d <= l1+l2`; clamp with a visible diagnostic rather than silently accepting broken posing. Pole vectors select the bend plane. Torso pitch/roll and pelvis orientation must transform both landmarks **and the actual body geometry** around a pivot; moving only the skeleton is a rendering bug.

### Ink and shading

Stroke width should be a function of pressure, tilt, velocity, brush profile, and style-specific contour role. The current point sampling supports several of these inputs but does not yet create a full traditional brush engine. Shading must be attached to a surface/material region and light model. Screen-space uniform hatching is not a substitute for form-following tone.

### Blind-Model Feedback

`describe_scene` is a deterministic spatial record, not a vision model. It can report exact stroke points/bounds, named character roles, layer order, and approximate text extents. Bounding-box intersections are only candidates for overlap; they are not true pixel occlusion or aesthetic critique. Add region render/mask statistics and structured critique, but label heuristics honestly. Visual models can provide a premium perception tier; all agent actions should still remain semantic/editable.

## Quality Gate

The supplied image is a craft benchmark, not a tracing source. For each original pose, score 0-5 and save the rendered image and evaluator notes:

1. Thumbnail silhouette reads instantly.
2. Weight/balance and contact points are plausible.
3. Ribcage/pelvis/head orientation and foreshortening agree with the camera.
4. Hands, feet, neck/shoulder junction, and costume overlaps read cleanly.
5. Value hierarchy focuses attention and separates figure/background.
6. Ink weight, taper, pattern alignment, and detail density feel intentional.
7. The pose can be revised semantically (e.g. change torso pitch, hand target, hair color) without rebuilding unrelated marks.
8. Replay shows real authoring operations in a useful time-compressed sequence.

Do not label the demo professional/comparable until an independent comic illustrator or a clearly documented human review accepts it. A useful immediate gate is *one original crouched action pose with correct torso pitch and limb overlap*, not a large tool-count target.

## Code Status and Next Work

### Implemented in Current Workspace

- `render_parametric_figure` accepts body proportions, pose targets, camera, lighting, and palette, then inserts a raster layer.
- `PoseTargets.torso_pitch` rotates upper-body landmarks and the torso mesh/detail geometry around the pelvis; MCP accepts `torso_pitch_degrees`.
- Scene description, live synchronous MCP results, post-batch replay, character semantic color roles, and undo/redo coverage were added in prior work.
- A semantic `hair` recolor updates tagged vector marks. It does not yet recolor hair inside a rendered raster figure.

### Immediate Next Tasks

1. Add unit tests to confirm torso pitch keeps the pelvis fixed, moves torso landmarks, and rotates silhouette/detail consistently.
2. Render the same original character in upright, crouch, and leap poses with one shared character model and compare the results. Do not reuse the Spider-Man composition/design.
3. Improve the pose representation: pelvis rotation, ribcage orientation, separate joint targets, contact constraints, torso compression, camera-space limb depth, hand/foot articulation. The current 2-bone IK and torso pitch are only a start.
4. Replace generic fixed head/hair construction with semantic, transformable head and hair regions; move character palette edits onto those semantic surfaces so a pink-hair edit changes raster and vector outputs alike.
5. Add a layer/mask-aware costume pattern field for surface-following seams/webbing and separate flats, shadow, ink, and highlight passes.
6. Only after the pose reads, add composition/value checks and a prompt-only evaluation set. Have a human reviewer score it against the Quality Gate.
7. Update stale docs (`BUILD_PLAN.md`, `PRODUCT_REPORT.md`, `DRAWING-COMPILER.md`) after current code is verified; do not make those aspirational documents the source of truth again.

### Current Workspace Commands

Run from the `solemn4d` repository directory:

```powershell
.\scripts\dev.ps1 check
cargo +stable-x86_64-pc-windows-gnu test -p solemn-engine --lib
.\scripts\dev.ps1 run
```

The Windows dev script sets the local MinGW linker `PATH`. Running raw Cargo without that setup previously failed to find `ld`. The app uses `http://127.0.0.1:7331` (may select 7332-7340 if occupied); query `/health` and `tools/list` instead of hard-coding tool counts.

Generated `export/original-hero-cover.png` is inspectable. Its `.solemn.json` counterpart is very large because raster pixel buffers are serialized as JSON; do not load that 72 MB file into model context or commit it blindly. The source change has not been pushed to GitHub. Do not commit unless the user asks.

## Handoff Instructions

For the next model:

1. Read this file first, then inspect current `git status` and the torso implementation in `form.rs`.
2. Do not claim a professional-art result from the generic procedural figure or from the downloaded edge-extraction demo.
3. Keep the next slice narrow: make the crouch read, inspect pixels, correct the pose, and save the MCP request/result plus the image.
4. Preserve the user's reference image as a visual benchmark only. Do not auto-trace it or reproduce the exact composition.
5. Tell the user exactly what changed and what the rendered result still fails.
