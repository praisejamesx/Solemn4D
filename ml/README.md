# Solemn4D drawing-data pipeline (v0.2)

This is the working data foundation for the Solemn4D flywheel: turn art sources
and drawing experiences into one auditable, replayable package format for
training, evaluation and later product ingestion.

It is deliberately more than “a folder of images”. Each episode carries source
class, dataset lane, provenance/rights gates, canonical scene state, and — for
drawing experiences — ordered actions, intermediate observation renders, linked
corrections and evaluation envelopes. Static art is **never** mislabelled as an
observed drawing process.

See also:
- `../docs/TRAINING_ROADMAP_2026-12.md` — four sources, two lanes, capabilities,
  free-GPU training plan, milestones and gates.
- `../docs/SHARED_DRAWING_REPRESENTATION.md` — shared scene/action/observation
  and product/inference contract.
- `ACTION_DSL.md` — model-facing ROI part-drawing request/response contract.
- `../docs/DATA_STRATEGY_2026-12.md` — paid domain choice and source research.

## Quick start

Run from `solemn4d/ml/` (Python 3.10+; here 3.13). Required packages already on
this machine: `Pillow`, `numpy`, `opencv-python`, `PyMuPDF` (`pymupdf`/`fitz`).
CairoSVG is not required.

```powershell
cd C:\Users\PRAISE\Documents\Code\Solemn4D\solemn4d\ml
python -m unittest discover -s tests -v          # 14 tests

# static art -> visual knowledge (never an action trajectory)
python -m solemn_data.cli ingest <file.svg|file.kra|file.ora|tutorial.pdf> `
  --out .\my_dataset `
  --rights owned --license-name "in-house" --source-name "artist name"

# clearly-labelled synthetic construction trajectories (owned, in-house)
python -m solemn_data.cli synth-demo --out .\my_dataset --variants 3 --force

# replay any trajectory script JSON -> trajectory package
python -m solemn_data.cli ingest-trajectory .\some_script.json --out .\my_dataset `
  --rights owned --license-name "in-house"

python -m solemn_data.cli validate .\my_dataset
python -m solemn_data.cli summary .\my_dataset
python -m solemn_data.cli version .\my_dataset --name seed-0.2-2026-12 --split-salt pilot-0
```

Rights flags (defaults stay closed):

```text
--rights owned | public_domain | cc0 | cc_by | permissive_license
         | cc_by_sa | noncommercial | unknown
--license-name --license-url --author --attribution
--source-type --source-name --source-url --source-path --rights-notes
--consent-documented --retrieved-at
--intent "..."   # optional task instruction attached by an operator, never invented
```

`commercial_training_use` is true only for `owned`, `public_domain`, `cc0`,
`cc_by` (author/attribution present) and `permissive_license` (license name
present). `cc_by_sa`, `noncommercial`, `unknown` and missing attribution stay
closed. This is a conservative engineering gate, not legal advice. Synthetic
demos default to `rights=owned` and are always flagged as synthetic.

## Source classes, lanes and kinds

| `source_class` | `kind` | `dataset_lane` | `trajectory.type` | `action_source` | Meaning |
|---|---|---|---|---|---|
| `existing_artwork` | `visual_asset` | `visual_knowledge` | `static_only` | none | Static SVG/KRA/ORA structure and final state; no stored process history |
| `existing_artwork` | `instruction_record` | `visual_knowledge` | `instruction_only` | none | PDF tutorial/book pages as auxiliary rubrics/knowledge; never fake trajectories |
| `drawing_demonstration` | `drawing_trajectory` | `drawing_competence` | `observed_process` | `observed` | Recorded human drawing actions (Drawpile path is next; script interface ready) |
| `synthetic_demonstration` | `drawing_trajectory` | `drawing_competence` | `synthetic_process` | `synthetic` | Procedural demonstrations with full observations/corrections; not human data |
| `user_interaction` | `drawing_trajectory` | `drawing_competence` | `user_process` | `user` | Opt-in product/pilot interactions and corrections |

Capability targets are explicit: visual assets target `visual_understanding`;
trajectories target `drawing_policy` (plus `correction_improvement` when
corrections exist); instruction PDFs target none of the three directly.
`training_gates` mirrors the honesty flags and contains the `split_group` used
for leakage-safe dataset versions.

## Package format

```text
<dataset_root>/
  manifest.jsonl                     # one summary row per episode (deduped by id)
  dataset.json                       # mutable pointer to the latest frozen version
  versions/<name>.json               # immutable content-hashed dataset version
  <episode_id>/
    episode.json                     # source/lane, provenance, task, trajectory, artifacts, gates, stats
    canonical.json                   # final canonical scene state (layers bottom-to-top)
    pages.json                       # instruction records only
    assets/
      final.png                      # static art final view
      layers/L0003.png               # per-layer preview/bitmap where extractable
      source_vectors/*.svg           # Krita vector layer source, if present
      pages/page-001.png             # PDF instruction pages
      script.json                    # original trajectory script (normalized copy)
      renders/step-000.png           # initial observation render for trajectories
      renders/step-001.png ...       # observation after each action step
      states/step-000.json ...       # optional scene snapshots for replay/inspection
    derived/
      parts.json                     # ROI-normalised vector parts for the part/ROI policy
```

Every RGB/A image and raw third-party fixture stays local under gitignored
paths (`ml/smoke_data/`, `ml/.work/`); do not publish raw third-party fixtures.

### `episode.json` essentials (v0.2)

- Top level: `schema_version`, `kind`, `episode_id`, `created_at`, `source_class`,
  `dataset_lane`, `asset_type`, `provenance`, `source`, `task`,
  `capability_targets`, `trajectory`, `artifacts`, `stats`, `training_gates`.
- `provenance`: source/author/licence/rights basis/SHA-256/timestamp/consent
  plus derived `commercial_training_use`.
- `task`: `domain`, `instruction`, `intent_source`, `constraints`, `references`.
  Static ingestion leaves instruction empty (`intent_source: "missing"`) rather
  than inventing text; trajectory scripts need an explicit instruction.
- `trajectory`: honesty flags and the experience envelope:
  - `type`: `static_only`, `instruction_only`, `observed_process`,
    `synthetic_process` or `user_process`;
  - `has_human_process_actions` / `has_synthetic_process_actions` — mutually
    exclusive with respect to observed/synthetic claims; static/instruction are
    both false;
  - `has_static_structure`, `has_temporal_observation`;
  - `initial_observation` (`render`, optional `state`), `steps[]`, `corrections[]`,
    `final_state` (`render`, optional `state`, `canonical`), `evaluation`.
- Trajectory `steps[]`: `index`, `phase`, `intention`, `action_source`, canonical
  `action` (`op` + `params`), `observation`, optional `correction` metadata.
  Validator enforces sequential indices, non-empty intentions and that action
  sources match `source_class`.
- `corrections[]`: `step_index`, `target_step_index`, `reason`, `applied`,
  `accepted` (bool or `null`), `accepted_source` (`human`,
  `not_human_rated`, etc.).
- `evaluation`: `rubric_version`, `evaluator`, `human_reviewed`, and metrics
  `geometry`, `proportions`, `recognizability`, `visual_quality`, `editability`.
  Scores may be `null`; a synthetic deterministic check is never presented as
  human aesthetic judgement.
- `training_gates`: `commercial_training_use`, `is_static_structure_only`,
  `is_instruction_only`, `has_observed_trajectory`,
  `has_human_process_actions`, `has_synthetic_process_actions`,
  `is_synthetic_demonstration`, `is_user_interaction`,
  `needs_instruction_annotation`, `needs_human_review`, `human_reviewed`,
  `split_group`.
- `artifacts`: canonical doc, renders, derived parts, and SHA-256 for every file.
- `stats`: layers, vector layers, shapes, segments, anchors, rough action-token
  estimate, derived parts; for trajectories also steps, corrections,
  observations, actions-by-op and phases.

Machine-readable schemas: `schema/episode.schema.json`,
`schema/canonical_art.schema.json`, `schema/dataset_version.schema.json`.

### Canonical scene and replayable actions

`canonical.json` (and every state snapshot) is a `canonical_art` 0.2 document:
canvas metadata plus bottom-to-top layers containing vector shapes with subpaths
(`L`/`C` segments), styles and bboxes. The same state machine in
`solemn_data/experience.py` replays trajectory scripts and renders each
observation. Implemented actions:

| op | effect |
|---|---|
| `add_layer` | insert an editable layer at a z-index |
| `draw_paths` | append canvas-space shapes to a vector layer |
| `replace_shape` / `replace_shapes` | targeted in-place shape replacement (correction) |
| `set_layer_visibility` | hide/show a layer |
| `delete_layer` | remove a layer (e.g. construction clean-up) |
| `reorder_layer` | reorder top-level layers |

The model-facing ROI contract (`ACTION_DSL.md`) is normalized to these canonical
actions by the inference adapter; it is not a second scene format. Product
logging and future Drawpile adapters should emit trajectory scripts for this
same replay engine rather than custom dataset layouts.

### `derived/parts.json`

For every non-empty vector layer, the pipeline emits one ROI-normalized part
example:

- `roi_canvas`: padded layer bounding box clipped to canvas;
- `target.items`: shapes with integer coordinates normalized to `[0, 1000]` in
  ROI space, preserving subpaths and styles;
- `stats`: shape/segment counts and rough action-token estimate;
- `instruction: ""` and `instruction_source: "missing"` for static art until
  annotated;
- `context.available: false` until cumulative layered renders/context crops are
  produced.

### Dataset versions and splits

`python -m solemn_data.cli version <root> --name <name>` reads the manifest,
validates every episode and canonical document, verifies recorded artifact
hashes against disk, computes a content hash over episode + artifact hashes and
writes immutable `versions/<name>.json` (plus a `dataset.json` latest pointer).
Reusing a version name with different content is refused. Splits are deterministically
assigned by hashing `training_gates.split_group` + `--split-salt`
(80/10/10 train/val/test), so variants of one asset/task never leak across splits.

## What each static format actually gives us

| Format | v0.2 extraction | Not available |
|---|---|---|
| SVG | layer/group tree, paths (M/L/H/V/C/S/Q/T/A→line/cubic), basic shapes, transforms, simple CSS/currentColor, fill/stroke/opacity, bbox, previews, ROI parts | edit order, text expansion, embedded rasters, filters/gradients (warning only) |
| Krita `.kra` | ZIP maindoc layer tree (groups, masks, roles, visibility, opacity, blend), vector `content.svg` mapped from points to px, merged/preview image, raw raster header metadata | raster paint-layer pixels (not decoded yet), undo/stroke history (format has none) |
| OpenRaster `.ora` | nested stack, layer PNGs extracted in bottom-to-top order, visibility/opacity, approximate composite fallback | undo/stroke history (format has none) |
| PDF | per-page text, embedded-image counts, page thumbnails, page index; `instruction_record` | drawing actions; only ingest PD/CC/owned/licensed PDFs |
| Trajectory script JSON | replayed initial/intermediate/final renders + states, actions, corrections, evaluation, final canonical/ROI parts | origin is only trusted via source_class/action_source checks; synthetic is never counted as human |

## Synthetic smoke and earlier real-file smoke

`python -m solemn_data.cli synth-demo --out .work/synth_smoke --variants 3 --force`
currently produces three valid `drawing_trajectory` packages (3 palettes ×
head-scale variations), each with:

- 12 steps (construction guides → torso/legs → pose/arm axes → flat colour layer
  → block colours → ink lineart layer → contours → details layer → features →
  targeted arm correction → construction clean-up);
- 13 observation renders (initial + after each step), 13 state snapshots,
  3 final editable vector layers (`Flat Color`, `Ink Lineart`, `Ink Details`);
- 46 final shapes and 3 derived ROI parts;
- one linked correction affecting only the 8 raised-arm shapes
  (construction guide + flat/ink arm/hand/elbow), with untouched shapes byte-for-byte
  geometry-identical;
- deterministic evaluation: geometry/proportions/editability scores 1.0 based
  on synthetic checks, recognizability and visual_quality `null`,
  `human_reviewed: false`.

The style is intentionally a clean diagrammatic wooden-mannequin demonstration;
it is **not** a visual-quality benchmark or a trained-model result. It proves
the state/action/trajectory/versioning pipeline works end to end.

The earlier v0.1 real-file smoke run (12 `starvector/svg-stack` rows + 2 real
Krita repo fixtures) produced 14 valid static packages, 13 with vector geometry
and 36 derived parts; all `unknown` rights → **0 commercially usable** and
**0 observed trajectories**. Those legacy local packages under `smoke_data/`
predate schema 0.2 and are kept only as reference evidence; parsers are covered
by the unit fixtures. Re-ingest clean/owned files before treating anything as
v0.2 training data.

## Known limits / next pipeline increments

1. **Recorded process ingestion is not implemented yet.** Next priority is
   Drawpile `.dprec/.dptxt/.dppr` conversion into trajectory scripts, then 3–5
   consented real sessions. Krita Recorder and Procreate timelapse provide
   observed canvas states, not command histories.
2. Krita raster tile decoding and PSD (`psd-tools`) ingestion are not
   implemented; add them so raster artists' layered files become usable.
3. Cumulative layered renders / ROI context crops (`context.available`) are not
   generated yet.
4. No training script yet. The free-GPU plan is a small 4-bit QLoRA ROI
   part-drawing policy on a permissive base (`Qwen2.5-1.5B-Instruct` candidate;
   verify licence/weights at download); see roadmap.
5. Vector CSS is partial; unsupported features warn rather than silently
   fabricating geometry.
6. The Rust engine/agent is not yet wired to this canonical action schema; the
   adapter plan is in `docs/SHARED_DRAWING_REPRESENTATION.md`. The Python replay
   engine is the first implementation of the shared contract.

## Files

- `solemn_data/svg_parse.py` — SVG + path parser/normalizer
- `solemn_data/canonical.py` — roles, canonical doc, summaries, ROI parts
- `solemn_data/ingest_*.py` — SVG, KRA, ORA, PDF ingestors
- `solemn_data/experience.py` — canonical state/action replay, observations, trajectory ingest
- `solemn_data/synthetic.py` — synthetic wooden-mannequin construction trajectory generator
- `solemn_data/taxonomy.py` — source classes, lanes, capabilities, phases
- `solemn_data/schema.py` — rights logic, provenance and episode/canonical validation
- `solemn_data/packaging.py` — static/trajectory packaging, manifests, summary
- `solemn_data/versioning.py` — immutable dataset versions, artifact checks, grouped splits
- `solemn_data/cli.py` — CLI (`ingest`, `ingest-trajectory`, `synth-demo`, `version`, `summary`, `validate`)
- `ACTION_DSL.md` — model-canvas ROI part contract
- `tests/test_pipeline.py` — 14 unit tests covering parsers, packaging, rights, trajectories, corrections, honesty and versioning
- `schema/*.schema.json` — JSON Schema 2020-12 documents
