# Solemn4D — Shared Drawing Representation (v0.2, 2026-12)

**Purpose:** keep the drawing application, renderer, agent, inference gateway,
training environment and data pipeline on one vocabulary for **scene state,
drawing actions and observations**. If each side invents its own geometry or
“history” format, corrections and process data stop transferring and the
flywheel leaks value at every seam.

This document describes the coherent contract implemented in `ml/solemn_data/`
(v0.2) and the migration path into the Rust engine and future product.

## 1. One scene state

Serialized as `canonical_art` 0.2 (`canonical.json` or a trajectory snapshot):

```text
canvas: width, height, unit, viewBox, background
layers: bottom-to-top list
  - id, name, kind (group | vector | raster | text | unknown)
  - role (sketch | background | ink | color | shading | mask | effects | text | group | unknown)
  - visible, opacity, blend, bbox, source
  - items: vector shapes, each with id, subpaths, style, bbox
      subpath: closed, start [x, y], segments [["L", [x, y]], ["C", [x1,y1,x2,y2,x,y]]]
```

Coordinates in canonical state are **canvas units**, y down. Styles are editable
fill/stroke/opacity properties, not baked pixels. A final visible state is what
the renderer draws; layers, shapes and styles are what the user/agent edits.

Static art stores only this final structure/state. A trajectory pairs states
with an ordered action log and observations. Both use the same document schema;
the `kind`, `dataset_lane`, and `trajectory` envelope keep them distinct.

## 2. One action vocabulary

Implemented and replayed by `solemn_data/experience.py` now:

| `op` | `params` | Engine effect |
|---|---|---|
| `add_layer` | `layer_id`, `name`, `role`, `kind` (default `vector`), `z_index` optional, `visible`, `opacity`, `blend` | Insert an editable layer bottom-to-top |
| `draw_paths` | `layer_id`, `items[]` (canvas-space shapes; ids auto-assigned if absent) | Append shapes to a vector layer |
| `replace_shape` | `layer_id`, `shape_id`, `item` | Replace one shape in place |
| `replace_shapes` | `patches[]` of `{layer_id, shape_id, item}` | Atomically regenerate a named set of shapes (targeted corrections) |
| `set_layer_visibility` | `layer_id`, `visible` | Toggle visibility without deleting history |
| `delete_layer` | `layer_id` | Remove a layer (e.g. construction clean-up) |
| `reorder_layer` | `layer_id`, `z_index` | Reorder top-level layers |

Every step has an `action_source` (`observed | synthetic | user | derived`) and
is validated against the package `source_class`:

- `synthetic_demonstration` → all steps `synthetic`, trajectory type `synthetic_process`
- `drawing_demonstration` → all steps `observed`, type `observed_process`
- `user_interaction` → all steps `user`, type `user_process`

The model-facing ROI contract (`ml/ACTION_DSL.md`) is the **policy output
interface**, not a second scene format. When the model emits a normalized ROI
`PartDrawing`, the adapter maps it to canvas units and commits a canonical
action (`draw_paths`, or `replace_shapes` for a targeted edit). Packaged
trajectories store the canonical canvas-space actions; ROI metadata/context can
be attached during training export.

Roadmap ops that must be added to the same dispatcher before product use:
`draw_part` / `replace_part` (macro over ROI normalization + draw/replace),
`set_style`, `transform_shape/layer`, `duplicate_layer`, and explicit
`accept` / `reject` verdict events. Do not log them as separate ad-hoc formats.

## 3. Observations, corrections, evaluation

A trajectory records:

- `task`: brief/instruction, domain, constraints, references and `intent_source`
- `initial_observation`: rendered PNG + scene snapshot before the first action
- `steps[]`: `index`, `phase` (`proportions`, `major_forms`, `pose`,
  `color_block`, `contours`, `details`, `correction`, `cleanup`, `inspection`,
  `other`), `intention`, `action_source`, `action`, and `observation` (render +
  state snapshot after the action)
- `corrections[]`: `step_index` (the correction step), `target_step_index`
  (what it corrects), `reason`, `applied`, `accepted` (bool or **null**),
  `accepted_source` (`human`, `not_human_rated`, etc.)
- `final_state`: final render, final scene snapshot and `canonical.json`
- `evaluation`: rubric version, evaluator, `human_reviewed`, and five metrics —
  `geometry`, `proportions`, `recognizability`, `visual_quality`, `editability`.
  Each score may be `null`; a synthetic deterministic check is never disguised
  as a human aesthetic score.

A correction is linked to a target step and applied through the same action
vocabulary (`replace_shapes` changes only the affected shape ids). Replaying
the action log against the initial snapshot must reproduce the final canonical
document and renders.

## 4. Provenance and gates travel with the episode

Every episode includes `provenance` (source, licence, rights basis, attribution,
consent, SHA-256), `source_class`, `dataset_lane`, `capability_targets`, artifact
hashes, honesty flags and `training_gates`. Rights gates are conservative:
`unknown`, non-commercial, share-alike and incomplete attribution stay closed
for commercial training. Synthetic data is explicitly owned but not
human-quality ground truth. `training_gates.split_group` groups variants of the
same asset/task; dataset versions assign splits by group, never per variant.

## 5. Where this lives now

| Layer | Current implementation | Status |
|---|---|---|
| Schema and validator | `ml/solemn_data/schema.py`, `ml/schema/*.schema.json` | v0.2 working |
| Scene/action replay + renders | `ml/solemn_data/experience.py` | working for implemented ops |
| Synthetic demonstrations | `ml/solemn_data/synthetic.py` | working (diagrammatic character construction + targeted arm correction) |
| Static ingest (SVG/KRA/ORA/PDF instructions) | `ml/solemn_data/ingest_*.py` | working, static knowledge only |
| Packaging, provenance, manifests | `ml/solemn_data/packaging.py` | v0.2 working |
| Immutable versions/splits | `ml/solemn_data/versioning.py` | working; content/artifact hash checks |
| Rust engine and product agent | `crates/solemn-engine` | still on its own Ink/Mark command surface; adapter not yet built |
| Drawpile / product trajectory capture | — | next: `.dprec/.dptxt/.dppr` adapter and app logger |

**Be explicit about the seam:** the Python pipeline is coherent and tested; the
Rust renderer/agent has not yet been migrated to read or emit this schema. The
next integration step is a thin, tested adapter that maps canonical scene
states/actions to engine rendering/commands and back — not a second rewrite of
the engine before the first paid/model gates.

## 6. Product inference and data collection path (target)

```text
[Drawing app / pilot workspace]
  canvas state + canonical action log + brief/references + consent flag
        |
        v
[Planner / template v0]  ->  named parts, roles, z-order, ROI boxes, edit target set
        |
        v
[InferenceGateway.request_part(DrawPartRequest)]
        |                         hosted policy endpoint (later) or local adapter
        v
[PartDrawer policy]  ->  normalized ROI PartDrawing JSON
        |
        v
[ROI adapter]  ->  canvas-space action (draw_paths / replace_shapes)
        |
        v
[Renderer / engine]  ->  canonical scene state + observation render
        |
        v
[Deterministic checks + critic / human accept-reject-correction]
        |
        +--> accepted/rejected/corrected action + render saved to opt-in trajectory log
                    |
                    v
             trajectory script (source_class=user_interaction, action_source=user)
                    |
                    v
             solemn_data ingest-trajectory / packaging / versioning
                    |
                    v
             training/eval environment -> next policy version
```

The request/response shape is specified in `ml/ACTION_DSL.md`. The same replay
engine used to package/validate data is the training environment's simulator
and the evaluation harness's renderer, so an action that cannot replay cannot
silently enter a dataset.

## 7. Consent, labels and ownership rules for product logs

- Log only with explicit, recorded opt-in; customer-owned/confidential art is
  excluded unless the contract grants training rights. Keep the rights basis on
  every episode, not on a vague account-level checkbox.
- `accepted` is `true/false` only after a real human verdict; otherwise it is
  `null` with `accepted_source: "not_human_rated"`. Do not infer approval from
  download, time-on-page, or a non-correction.
- A model-generated part logged in the app is still model output until a human
  edits/accepts it; label the human correction separately.
- A synthetic trace is always `synthetic_demonstration`; never let it pass as a
  human demonstration in training/eval counts.
- Data deletion/withdrawal must propagate to manifest rows and frozen versions:
  keep version hashes immutable, record withdrawals/takedowns in a ledger, and
  never silently mutate a frozen version in place.

## 8. Non-negotiables

1. Static art never becomes an imitation trajectory because it has vector
   layers.
2. ROI-normalized model output is converted to canonical actions; no second
   untracked coordinate system in the dataset.
3. Evaluation scores carry evaluator provenance and `human_reviewed`; null is
   preferred to invented judgement.
4. Do not build the public GUI before paid pilots and the quality gate; the
   eventual GUI exists to deliver plates and collect consented correction data.
