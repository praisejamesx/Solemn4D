# Solemn4D — Data, Model and Product Flywheel Roadmap (2026-12)

**Status note (2026-12-25):** this is an engineering roadmap, not a claim of
trained-model quality or buyer demand. The v0.2 data/replay infrastructure is
implemented and tested; no GPU training run, paid pilot or buyer interview has
been completed yet. The visual bar remains unproven.

## 0. The thesis in one paragraph

Own the drawing process, not just scraped pictures. Package four source
classes into one provenance-honest trajectory schema, keep two non-interchangeable
dataset lanes (visual knowledge vs drawing competence), train a small
part/ROI drawing policy on free GPUs, and put it inside a paid character-plate
workflow where accepted/rejected corrections become the next training data.
The compounding advantage only exists if the collected experiences measurably
improve drawing competence; every phase below has a falsifiable gate.

## 1. Current build state (v0.2)

- `ml/` is a working Python package (`solemn_data`) with **14 passing unit tests**
  (`python -m unittest discover -s tests -v` from `ml/`).
- Static ingest: SVG, Krita `.kra`, OpenRaster `.ora`, PDF instruction pages —
  canonical layered/vector scene state, hashes, warnings, conservative rights
  gate, ROI-normalised derived parts. No source format is mislabelled as an
  observed process.
- Experience layer: replayable trajectory packages with initial/intermediate/
  final renders, scene snapshots, step intentions, action-source labels,
  corrections linked to target steps, five-metric evaluation envelopes and
  honesty/provenance gates.
- Synthetic demonstration generator: a complete 12-step character construction
  trajectory (46 final shapes across 3 editable layers, 13 observation renders,
  one targeted arm correction affecting only 8 arm shapes, construction-guide
  clean-up) in 3 palette/head-scale variations. It is intentionally
  diagrammatic; it validates format, geometry checks and edit mechanics, not
  product aesthetics.
- Dataset versioning: immutable `versions/<name>.json` with content hash over
  episode files + artifacts, artifact-hash verification, deterministic
  `split_group`-safe train/val/test splits and a `dataset.json` latest pointer.
- Schemas: `ml/schema/episode.schema.json`, `canonical_art.schema.json`
  (JSON Schema 2020-12) and `ml/ACTION_DSL.md`.
- Not built yet: Drawpile `.dprec/.dptxt/.dppr` ingestion, PSD ingestion, Krita
  raster tile decoding, cumulative ROI context crops, free-GPU training/eval
  harness, Rust-product adapter, GUI/payment/consent logging.
- The earlier v0.1 static smoke run (12 SVG-Stack rows + 2 real KRA fixtures,
  all `unknown` rights, 0 commercial-usable, 0 trajectories) remains evidence
  for parser coverage only; those local packages are not a training set.

## 2. Four data sources, kept distinct

| Source class | What we collect | Dataset lane | Episode kind / trajectory type | Action source | Capability taught | Current status / acquisition rule |
|---|---|---|---|---|---|---|
| `existing_artwork` | Images, layered art (`.kra`, `.ora`, PSD, SVG), illustrations, diagrams, instruction PDFs | `visual_knowledge` (+ `instruction_record` auxiliary) | `visual_asset` / `static_only`; PDF `instruction_record` / `instruction_only` | none (derived structure only) | Structure, style, shapes, composition, part vocabulary; rubrics from verified instruction material | SVG/KRA/ORA/PDF ingest working; raster tiles/PSD next. Rights: owned, commissioned, CC0, PD, CC-BY with attribution, permissive. NC/SA/unknown prohibited |
| `drawing_demonstration` | Ordered strokes, paths, layer ops, transformations, undo/redo, timestamps, construction steps | `drawing_competence` | `drawing_trajectory` / `observed_process` | `observed` | Action order, drawing policy, actual construction dynamics | Not implemented yet. Priority: Drawpile `.dprec/.dptxt/.dppr`; Krita Recorder/Procreate timelapse provide observed states only, not command histories. Capture 3–5 consented sessions locally |
| `synthetic_demonstration` | Procedurally generated scenes and full action histories with controlled variations | `drawing_competence` | `drawing_trajectory` / `synthetic_process` | `synthetic` | Geometry, proportions, spatial relationships, schema/format, edit/replay mechanics | Generator + 3 variants working. Always owns rights (in-house), always labelled synthetic, never counted as human data or a visual-quality benchmark |
| `user_interaction` | Drawing requests, agent trajectories, intermediate renders, user corrections, accepted/rejected outcomes in product/pilot | `drawing_competence` | `drawing_trajectory` / `user_process` | `user` | Practical drawing competence, targeted editing, correction and preferences | Minimal replay path tested with a script; real product logging blocked until paid pilots/consent flow. Opt-in and contract-scoped only |

**Why the split matters.** An SVG preserves paths/geometry, but not why a stroke
was chosen or what it intended. Even a vector file does not tell us construction
order. We preserve construction whenever it exists, and label its absence
honestly. PDFs/books are auxiliary instruction/knowledge records — never faked
as action logs.

## 3. The two datasets

| Lane (`dataset_lane`) | Contains | Teaches | Can support | Cannot silently support |
|---|---|---|---|---|
| `visual_knowledge` | `visual_asset` and `instruction_record` episodes: static renders, layered structures, vector parts, verified rubrics | What things look like, their structures, proportions, styles and spatial relationships | Visual understanding/representation, derived ROI part extraction, style/context retrieval, rubric principles | Imitation of a human construction sequence; observed-process metrics; “human-reviewed” correction claims |
| `drawing_competence` | `drawing_trajectory` episodes from observed, synthetic and user sources, including observations and corrections | How to construct, manipulate, inspect, correct and finish work step by step | Drawing policy, targeted correction policy, preference/critic training on logged outcomes | Being pooled with static art in human-process counts; being treated as commercially clean without a rights basis |

The lanes overlap in content but are not interchangeable. `capability_targets`
records intended use (`visual_understanding`, `drawing_policy`,
`correction_improvement`); `training_gates` and `trajectory` flags record what
the evidence actually supports. Splits are assigned by `training_gates.split_group`
and frozen per version so variants of the same asset/task never leak across
train/val/test.

## 4. Fundamental unit: a drawing trajectory

The schema maps the intended trajectory format into `episode.json`:

| Experience field | v0.2 location |
|---|---|
| TASK | `task`: `instruction`, `domain`, `constraints`, `references`, `intent_source` |
| INITIAL STATE | `trajectory.initial_observation` render + scene snapshot; initial canonical state |
| OBSERVATION | `trajectory.initial_observation.render` and per-step renders |
| INTENTION | `trajectory.intention` (overall) and each `steps[].intention` |
| ACTIONS | ordered `steps[]` with `phase`, `action_source`, canonical `action` (`op` + `params`) |
| OBSERVATIONS | each `steps[].observation` (`render`, optional `state` snapshot); final `final_state` |
| CORRECTIONS | steps with `phase: correction` plus `trajectory.corrections[]` entries linking `step_index`, `target_step_index`, `reason`, `applied`, `accepted`/`accepted_source` |
| FINAL STATE | `trajectory.final_state` (`render`, `state`, `canonical`) and `canonical.json` |
| EVALUATION | `trajectory.evaluation`: `rubric_version`, `evaluator`, `human_reviewed`, metrics for `geometry`, `proportions`, `recognizability`, `visual_quality`, `editability` (scores may be `null`) |

Exact state/action vocabulary and the product/inference seam are in
`docs/SHARED_DRAWING_REPRESENTATION.md`; model prompt/response shapes are in
`ml/ACTION_DSL.md`.

## 5. Three capabilities and how each is learned

1. **Visual understanding** — recognize shapes, objects, spatial relationships,
   proportions, composition and existing constructions. Fed by the
   visual-knowledge lane and by observation renders/context crops from both
   lanes. In the narrow pilot, deterministic geometry/proportion checks and
   human/independent rubric review supply evaluation before any VLM critic is
   trained. Do not let a model grade its own recognizability.
2. **Drawing policy** — choose which action to take, in what order, with what
   parameters, given a visual objective and current canvas state. Fed by
   drawing-competence trajectories replayed through the shared action engine.
   First learned component: ROI-normalized part drawing (`PartDrawing` JSON) on
   a small permissive base; the planner can start as a deterministic template.
3. **Correction and improvement** — inspect results, recognize errors, make
   targeted edits that preserve identity, and improve through experience. Fed
   by step-linked correction records, accepted/rejected verdicts and product
   edit logs. First evaluated as a targeted-edit benchmark (only affected part
   shapes change; accepted plates preserve identity); preference/reward methods
   come only after SFT + reranking show measurable lift.

## 6. Free-GPU model and training roadmap

Hardware/reality: local machine is a 2-core i7-6500U, 7.9 GB RAM, Intel HD 520,
no CUDA/torch; no paid APIs or paid cloud before product revenue. Free GPU is
assumed T4-class (~16 GB) with quotas/session limits (Kaggle/Colab tiers and
availability must be rechecked at run time). A 4-bit QLoRA run over short JSON
sequences is the target; foundation-model training, full 7B SFT, multi-node RL
and paid API dependencies are out of scope before revenue/credits.

**Training stages (model-agnostic adapters):**

- **Stage 0 — format/replay smoke:** consume v0.2 synthetic + derived ROI
  examples; train a tiny LoRA sanity run (or overfit) only to prove data loading,
  valid JSON generation, ROI→canvas replay and render scoring work. A successful
  overfit is not a product result.
- **Stage 1 — clean-seed baseline:** 4-bit QLoRA on a small permissive
  instruction model (candidate: `Qwen2.5-1.5B-Instruct`, model card Apache-2.0;
  re-verify licence/weights at download). Supervised next-token loss on
  `PartDrawing` JSON for one named part per call, ROI `[0..1000]` coordinates.
  Prompt = task brief, part spec, ROI, limits; text-only first. Branch to a
  small VLM/context-crop variant only if text-only policy cannot close the gap.
- **Stage 2 — context and expansion:** add cumulative ROI context crops and
  expand the clean seed according to measured weaknesses (not indiscriminately).
  Measure validity, geometry/proportion, blind ratings vs current engine and
  prompted base model, and editability.
- **Stage 3 — correction/critic:** once SFT + best-of-N reranking show signal,
  add correction-pair training (targeted edits) and small-scale preference
  optimization/reranking using human accept/reject labels. Use rendering rewards
  only after SFT/reranking lift is demonstrated and GPU budget exists.
- **Stage 4 — continual improvement from the app:** versioned, consented
  user-interaction trajectories flow through the same ingest → version → eval
  loop. Quarterly/retrain cycles are gated by regression and blind comparisons;
  a version is promoted only if it improves the narrow target task without
  violating rights/consent or regressing protected splits.

**Planning hypotheses for data volume (calibrate with evidence, do not
pretend these are known):** 50–200 full owned/consented drawing sessions for
action order/undo/rhythm; 5k–20k clean ROI part examples for part policy;
500–2,000 human accepted/rejected correction pairs for preference/targeted edit
learning; 50–200 verified principle cards for rubrics. Start with a small
high-quality seed (roughly 300–1,000 ROI examples and a handful of real
sessions), establish a baseline and expand by measured weakness.

**Evaluation dimensions:** valid/replayable action rate, geometry correctness,
proportion/identity preservation under multi-view/pose, recognizability,
blind visual quality vs baseline/engine, editability/targeted-edit success,
and provenance/consent compliance. Synthetic rubric scores are deterministic
checks only; recognizability/visual quality stay `null` until a human or
independent evaluator rates them.

## 7. Product integration and flywheel

The eventual commercial product is a drawing application for character
production (starting with paid on-model character plates) where the AI
constructs editable work through the same scene/action contract as the
renderer and dataset. Hosted inference is allowed initially if needed (after
revenue/credentials exist); local inference is an option once small adapters
and quantization are validated. The app does not ship a flat image generator
and does not expose free-form pixel painting by a model.

Pilot-first sequence:

1. Sell a human-in-the-loop service: brief + references → front/three-quarter/
   side plate, expressions, separated line/fill/shade layers, targeted
   revisions. Delivery can be partially assisted by existing tools; every
   accepted/rejected correction is logged with consent.
2. Convert those corrections and any recorded process data into trajectory
   scripts, ingest, validate and freeze a version.
3. Train/evaluate the narrow policy on free GPU; compare blind against the
   current workflow and base model.
4. Only after demand and quality gates pass, build the thin product shell:
   onboarding, payment, consent-based logging and local/hosted inference
   gateway reusing the same contract. Then the app itself scales the flywheel.

```text
existing/owned art + process + synthetic + opted-in product edits
        -> canonical packages (v0.2)
        -> versioned clean seed / eval sets
        -> small policy/correction training on free GPU
        -> better part drawing + targeted edits
        -> paid pilot/product delivers plates
        -> consented interactions/corrections
        -> better dataset -> next model version -> ...
```

The advantage compounds only through the last arrow. Measure whether logged
interactions actually improve held-out/edit performance; if they do not, fix
the logging or the model before expanding collection.

## 8. Execution milestones and exit gates

| Milestone | Required outcome | Current status | Exit gate / next evidence |
|---|---|---|---|
| 1. Data infrastructure | Research, rights, extraction, shared trajectory/scene contract, manifest, immutable versions/splits | **v0.2 implemented and tested (14 tests)**; synthetic demo + versioning working; real process/source gaps remain | Clean seed of 300–1,000 ROI examples + 3–5 consented real drawing sessions (Drawpile) ingested and frozen; 0 NC/unknown items in commercial lane |
| 2. Baseline model | A measurable model performing a narrow drawing task (ROI part drawing) on free GPU | Not started | Valid/replayable JSON rate, geometry/render checks, blind comparison vs base/engine; measurable lift and at least one targeted edit preserving identity |
| 3. Product demonstration | A polished character-plate workflow producing commercially compelling results | Not started | **3 paid pilots**, at least **60%** of pilot plates rated “would ship after minor cleanup”, at least one clean targeted revision; buyer willingness-to-pay evidence |
| 4. Commercial release | Installation/packaging, onboarding, payment, consent-based logging, hosted/local inference path | Blocked until M1–M3 gates | Paying users, rights/consent audit passes, no third-party copyrighted/NC data in weights, working deletion/withdrawal process |
| 5. Model improvement | Regular retraining, evaluation and deployment of better models from opted-in interactions | Blocked until M4 | Repeated held-out/regression lift from newly collected data; version promotion/rollback process; data flywheel measured |

**In parallel from day one:** contact 10 target studios (2D game, animation,
webtoon, children's-book/comic pilots) and close 3 paid pilots; record buyer
objections and accepted/rejected corrections. Do not wait for a complete
dataset or the product shell before these conversations or the small baseline.

## 9. Next ten days — concrete order

1. **Process capture:** implement Drawpile `.dprec/.dptxt/.dppr` ingestion
   (SQLite+zstd or documented text export) to the trajectory schema; record or
   obtain 3–5 consented sessions; keep original logs untouched alongside
   derived packages. Krita Recorder/Procreate timelapse are observed-state
   inputs only.
2. **Clean seed acquisition:** curate 100–300 commercially clean layered/line
   art items (owned/commissioned/CC0/PD/CC-BY/permissive) with explicit rights;
   add PSD ingest (`psd-tools`) and Krita raster decoding/export; add cumulative
   ROI context crops for part examples. Do not use NC/SA/unknown scraped art.
3. **Paid demand test in parallel:** build a 50-prospect list, contact 10
   studios, offer 3 paid character-plate pilots; capture accepted/rejected
   corrections with consent and record them as user-interaction trajectories.
4. **Free-GPU baseline:** verify current free GPU/quota; upload versioned clean
   ROI data to Kaggle/Colab; run a 4-bit QLoRA pilot on a small permissive base
   (`Qwen2.5-1.5B-Instruct` candidate); use the replay engine as the eval harness.
5. **Gate review:** proceed to dataset expansion/context variants/product shell
   only if demand, blind quality, validity and targeted-edit gates pass;
   otherwise narrow the task or switch to the scored architecture/interior
   illustration fallback. No public GUI/platform before that review.

## 10. Guardrails, risks and unknowns

- **Rights/consent:** CC-BY-NC, CC-BY-NC-SA, unknown-rights and unverified
  scraped art cannot enter commercial training. CC-BY requires attribution;
  permissive licence requires its licence record. Customer art is usable for
  training only under explicit written consent/contract scoped to that use.
- **Honesty:** synthetic vs observed vs user vs derived labels, null unrated
  scores, no self-graded recognizability, no layer metadata sold as edit
  history, and immutable versions with withdrawal ledger.
- **Technical unknowns:** free GPU availability/quotas and session limits;
  viability of a 1.5B text-only policy at the visual bar; value of vision
  context; quality/scale of attainable clean character data; Drawpile schema
  coverage and partner recording friction.
- **Market unknowns:** willingness to pay, acceptable pilot price, human clean-up
  cost per plate, repeat usage and IP/confidentiality terms. These are tested by
  10 conversations + 3 paid pilots, not assumed.
- **Do not repeat rejected detours:** no full-model training from scratch, no
  paid APIs before revenue, no scraping millions of images, no tracing/repainting
  the demo corpus (`spiderman.jpg` etc.), no directable-head/3D primitive
  mannequin as the foundation, no public product shell before the gates.
