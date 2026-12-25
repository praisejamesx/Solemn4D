# Solemn4D drawing-data pipeline (v0.1)

This is the first working piece of the data moat: a small, dependency-light
pipeline that turns real art files into one auditable package format for
training, evaluation and later product ingestion.

It exists because "collect a pile of images" is not a dataset. The model we
want to train needs: structured layers/parts, vector geometry, provenance,
rights status, and an honest separation between **observed drawing actions**
and **static final art**.

## Quick start

Run from `solemn4d/ml/` (Python 3.10+; here 3.13). Required packages available
on this machine: `Pillow`, `numpy`, `opencv-python`, `PyMuPDF` (`pymupdf`/`fitz`).
CairoSVG is not required.

```powershell
cd C:\Users\PRAISE\Documents\Code\Solemn4D\solemn4d\ml
python -m unittest discover -s tests -v

# one file -> one episode package under the dataset root
python -m solemn_data.cli ingest <file.svg|file.kra|file.ora|tutorial.pdf> `
  --out .\my_dataset `
  --rights owned --license-name "in-house" --source-name "artist name"

python -m solemn_data.cli validate .\my_dataset
python -m solemn_data.cli summary .\my_dataset
```

Rights flags (defaults stay closed):

```text
--rights owned | public_domain | cc0 | cc_by | permissive_license
         | cc_by_sa | noncommercial | unknown
--license-name --license-url --author --attribution
--source-type --source-name --source-url --source-path --rights-notes
--consent-documented --retrieved-at
--intent "..."   # optional task text attached by an operator, never invented
```

`commercial_training_use` is true only for `owned`, `public_domain`, `cc0`,
`cc_by` (author/attribution present) and `permissive_license` (license name
present). `cc_by_sa`, `noncommercial`, `unknown` and missing attribution stay
closed. This is a conservative engineering gate, not legal advice.

## Package format

```text
<dataset_root>/
  manifest.jsonl                     # one summary row per episode (deduped by id)
  <episode_id>/
    episode.json                     # provenance, task, trajectory, artifacts, gates, stats
    canonical.json                   # layers bottom-to-top, shapes, subpaths, styles, bbox
    assets/
      final.png                      # authoritative final view if source provides it
      layers/L0003.png               # per-layer preview/bitmap where extractable
      source_vectors/*.svg           # Krita vector layer source, if present
      pages/page-001.png             # PDF instruction pages
    derived/
      parts.json                     # ROI-normalised vector parts for the part/ROI policy
    pages.json                       # instruction records only
```

Every RGB/A image stays local under `ml/smoke_data/` (gitignored); do not
publish raw third-party fixtures.

### `episode.json` essentials

- `provenance`: source, author, licence, `rights_basis`, SHA-256, timestamp,
  consent flag, derived `commercial_training_use`.
- `task`: optional natural-language intent and its `intent_source`; static
  format ingestion leaves it `missing` and `""` rather than inventing text.
- `artifacts`: canonical document, renders, derived parts, hashes of every file.
- `stats`: layers, vector layers, shapes, segments, anchors, rough action token estimate, derived parts.
- `training_gates`: `commercial_training_use`, `is_static_structure_only`,
  `has_observed_trajectory`, `needs_instruction_annotation`, `needs_human_review`, `split_group`.
- `trajectory`:
  - `type: "static_only"` for `.svg`, `.kra`, `.ora` now;
  - `has_human_process_actions: false` and a note saying the source stores no
    undo/redo/per-stroke history;
  - a single `native_import` step, not a fake stroke sequence.
  Recorded process (Drawpile, timelapse) and derived staging get their own
  types and must never be merged into observed-action counts.

The machine-readable definitions are in `schema/episode.schema.json` and
`schema/canonical_art.schema.json`.

### `derived/parts.json`

For every non-empty vector layer, the pipeline emits one part example with:

- `roi_canvas`: padded layer bounding box clipped to the canvas;
- `target.items`: the layer's shapes with coordinates normalised to integer
  `[0, 1000]` in ROI space, preserving subpaths and styles;
- `stats`: shape/segment counts and a rough action-token estimate;
- `instruction: ""`, `instruction_source: "missing"` until annotated;
- `context.available: false` pending cumulative layered renders.

This is the start of the model's low-token, part-level action format.

## What each format actually gives us

| Format | v0.1 extraction | Not available |
|---|---|---|
| SVG | layer/group tree, paths (M/L/H/V/C/S/Q/T/A→line/cubic), basic shapes, transforms, simple CSS/currentColor, fill/stroke/opacity, bbox, previews, ROI parts | edit order, text expansion, embedded rasters, filters/gradients (warning only) |
| Krita `.kra` | ZIP maindoc layer tree (groups, masks, roles, visibility, opacity, blend), vector `content.svg` mapped from points to px, merged/preview image, raw raster header metadata | raster paint-layer pixels, undo/stroke history (format has none) |
| OpenRaster `.ora` | nested stack, layer PNGs extracted in bottom-to-top order, visibility/opacity, approximate composite fallback | undo/stroke history (format has none) |
| PDF | per-page text, embedded-image count, page thumbnails, page index; `kind: instruction_record` | drawing actions; only ingest PD/CC/owned/licensed PDFs |

## Real-file smoke run (not training data)

`smoke_data/` was built from:

- 12 rows from `starvector/svg-stack` (HF datasets-server, 2026-12-25), mostly
  small icons; marked `rights_basis: unknown` because the dataset card exposes
  no licence field and the data is derived from The Stack;
- two real Krita `.kra` files from `KDE/krita` used purely as parser fixtures
  (a manga-panel template with a vector shape layer + five raster layers, and
  an old one-layer test file), also marked `unknown` and not for training.

Result: 14 valid episodes, 13 with vector geometry, 36 derived parts, **0
commercial-usable episodes, 0 recorded process trajectories**. That is the
correct output of a rights-honest pipeline. See `docs/DATA_STRATEGY_2026-12.md`.

## Known limits / next pipeline increments

1. **Recorded process ingestion is not implemented yet.** The top priority is
   Drawpile recordings (`.dprec`/`.dptxt`/`.dppr`), the only source found so far
   that stores actual drawing commands and history; then Krita Recorder /
   Procreate timelapse frames as *observed states* (not stroke commands).
2. Krita raster layer tile decoding and PSD (`psd-tools`) ingestion are next so
   raster artists' layered files become usable.
3. `context.available` / target previews for ROI examples need cumulative
   layered renders (requires decoded raster layers or process snapshots).
4. No training scripts yet. Free-GPU plan: QLoRA on a small permissive base
   model over short ROI part sequences; see the strategy document.
5. Vector CSS support is intentionally partial; unusual SVGs warn instead of
   silently producing bad geometry.

## Files

- `solemn_data/svg_parse.py` — SVG + path parser/normaliser
- `solemn_data/canonical.py` — roles, canonical doc, summaries, ROI parts
- `solemn_data/ingest_*.py` — SVG, KRA, ORA, PDF ingestors
- `solemn_data/packaging.py` — packages + manifest + dataset summary
- `solemn_data/schema.py` — rights logic + validators
- `solemn_data/cli.py` — CLI
- `ACTION_DSL.md` — how the model will interact with the canvas and be trained
- `tests/test_pipeline.py` — 9 unit tests (all passing on v0.1)
- `schema/*.schema.json` — JSON Schema 2020-12 documents
