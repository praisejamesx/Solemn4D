# Solemn4D — Data, Paid-Domain and Free-GPU Strategy (2026-12-25)

Second-pass strategy after the quality audit. Companion files:

- `ml/README.md` — working v0.2 data pipeline + commands + format findings
- `ml/ACTION_DSL.md` — how the model draws on the canvas (ROI part contract)
- `ml/schema/*.schema.json` — machine-readable episode/canonical/version schemas
- `docs/TRAINING_ROADMAP_2026-12.md` — four sources, two lanes, capabilities, free-GPU roadmap and gates
- `docs/SHARED_DRAWING_REPRESENTATION.md` — shared scene/action/observation and inference/logging contract
- `docs/AUDIT_STRATEGY_2026-12.md` — earlier quality audit and research read

## 1. Decision in one page

1. **Paid domain:** 2D character production for small studios. Productised
   offer: **on-model character plates / model sheets** (turnaround views,
   expressions, clean layering, targeted revisions) sold first as a
   human-in-the-loop service to game/animation/webtoon/children's-book studios,
   later as a studio tool.
2. **Why this domain:** it is where the reference corpus and founder taste are
   strongest; buyers pay for consistency + revision + layered deliverables, not
   just one pretty image; frontier image generators are weakest exactly at
   consistent multi-view, editable, identity-preserving character production.
3. **Data moat:** a *process and correction dataset* in one canonical schema:
   observed drawing sessions (Drawpile command logs, recorders), layered art
   (`.kra`, `.ora`, `.psd`, SVG, PSD/anime layers when licensed), and every
   accepted/rejected edit from paying pilots. PDFs/books are a small
   instruction/rubric layer only, not bulk trajectory data.
4. **Hard legal correction:** the biggest open datasets found (OmniSVG's
   MMSVG Icon/Illustration, LottieGPT, time-lapse sets) are **non-commercial**
   (CC-BY-NC-SA / CC-BY-NC). They cannot go into a commercial model. Clean
   data must be owned/commissioned, licensed, public-domain/CC0/CC-BY, or
   permissive-licence. Commercial use is closed by default in our pipeline.
5. **Free-GPU route:** local CPU for pipeline/data; free Kaggle/Colab T4-class
   GPU (16 GB) for a small **4-bit QLoRA ROI part-drawing policy** on short
   sequences (start Qwen2.5-1.5B-Instruct, Apache-2.0). No full 7B SFT, no
   multi-node RLRF, no paid APIs before pilots pay. Revenue/credits come after
   evidence, not before.
6. **What is already real:** `ml/` v0.2 is implemented and tested (14 unit
   tests pass): parses real `.kra`, `.ora`, `.svg`, PDF pages; creates canonical
   layered/vector packages with provenance/rights gates and ROI parts; replays
   trajectory scripts into observation/correction packages; generates
   clearly-labelled synthetic character-construction demos; freezes immutable
   content-hashed dataset versions with group-safe splits. The earlier v0.1
   static smoke run produced 14 valid packages from 12 real SVG-Stack rows + 2
   real Krita fixtures, 13 with vector geometry. Zero were legally cleared for
   commercial use, and zero were process trajectories — both flags are explicit.
   No GPU training or paid pilot has happened yet.

## 2. What we are sure of, and what must be tested

| Variable | Status | Evidence / test |
|---|---|---|
| Local hardware cannot train a capable model | **sure** | 2-core i7-6500U, 7.9 GB RAM, Intel HD 520, no CUDA/torch; RLRF used multi-node H100/A100 |
| Free GPU tier is T4-class (16 GB) with quotas | **sure enough to plan** | Kaggle retired free P100 on 2026-09-15; plan for T4×2, ~30 h/week historically, session caps; Colab free T4 is variable/best-effort; verify on the actual account before a run |
| .kra/.ora/.psd/.svg do not store undo/stroke history | **sure (documented formats; .kra/.ora verified with real files)** | maindoc.xml/stack.xml contain final layers + metadata only |
| Drawpile recordings are the real command-log source | **sure from official docs/source tree; parser not built yet** | `.dprec/.dptxt` command recordings and `.dppr` SQLite+zstd history with snapshots; `drawpile-srv --record` |
| Krita Recorder captures timelapse snapshots, not stroke commands | **sure** | official Krita Recorder docker docs: snapshots per stroke/interval → MP4 |
| Open big datasets are commercially usable | **false** | HF API: MMSVG-Icon/Illustration = CC-BY-NC-SA 4.0; LottieGPT = CC-BY-NC-SA 4.0; SVG-Stack exposes no licence field and is The-Stack-derived |
| Pipeline can package real SVG/KRA/ORA/PDF + replay trajectories | **sure (tested now)** | `ml/tests` 14/14 pass; v0.2 synthetic trajectory smoke 3/3 valid; earlier static smoke 14 valid episodes |
| A small free-GPU policy can draw at the quality bar | **unproven** | first free-GPU pilot; hard gate below |
| Studios will pay for on-model plates | **unproven** | 10 buyer conversations + 3 paid concierge pilots before building GUI |
| Owned/consented process data can be acquired | **unproven** | artist/school/studio partnerships; record first 20–50 sessions with written training consent |

No strategy can be "sure" about model quality or willingness to pay before
spending test cycles. The table fixes which variables are facts (formats,
rights, compute, schemas) and which have falsifiable next tests (quality,
demand, supply).

## 3. Domain choice: character production plates

Scoring is a decision aid, not market research: 1 = poor, 5 = strong.
Weights: buyer pockets 20%, reachability 10%, clean-data bootstrappability 20%,
free-GPU proof feasibility 15%, editability/Pareto-fit 15%, founder/reference
fit 15%, engine/asset reuse 5%.

| Candidate domain | Pockets | Reach | Clean data | Free GPU | Editability fit | Founder fit | Reuse | Weighted |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| **Character plates / model sheets** | 4 | 5 | 2 | 2 | 5 | 5 | 3 | **3.65** |
| Architectural / interior sketch illustration | 5 | 3 | 3 | 3 | 4 | 3 | 4 | 3.60 |
| Storyboard / animatic line art | 4 | 4 | 2 | 3 | 4 | 3 | 4 | 3.30 |
| Motion graphics / Lottie assets | 4 | 4 | 2 | 2 | 4 | 2 | 1 | 2.85 |
| Tattoo design consumer tool | 3 | 4 | 2 | 3 | 3 | 3 | 2 | 2.85 |
| Fashion technical flats | 4 | 3 | 2 | 2 | 4 | 1 | 2 | 2.65 |

Why character plates (slightly ahead, strongest by founder fit):

- **Buyer pain:** studios need the same character from front/3-4/side, with
  matching expressions/poses, separated line/flat/shade layers and quick
  targeted revisions. One-shot image generators produce pretty rasters that
  drift off-model and are hard to edit; manual model sheets take days.
- **What can be sold immediately:** a 24–72 h on-model character plate pack.
  A human (founder/partner artist) cleans the output at first; the model does
  more each cycle. Every correction is logged in the action/ROI schema.
- **ICP:** 1–30-person 2D game, animation, webtoon, children's-book and
  comic-pilot studios with recurring character art and an art budget.
- **First offer (hypothesis to price-test):** "Send brief + references → get
  front/3-4/side + 6 expressions + part-separated source files + two revision
  rounds." Pilot price band to test: roughly $99–$299 per character for
  early design partners, rising to several hundred dollars when quality is
  proven. Avoid claiming freelance market rates until checked with buyers.
- **Reachability:** itch.io/Steam game devs, Webtoon Canvas creators,
  Kickstarter game/book campaigns, ArtStation/LinkedIn studio leads, animation
  school communities. 50 named prospects is a few days of list-building.
- **Pareto claim being tested:** not "prettier one-shot images", but
  *on-model, layered, editable, revision-fast character production* measured
  on multi-view identity consistency, part editability, and time-to-approved
  plate.
- **Why architecture is the fallback, not primary:** it scores almost as high
  and has cleaner bootstrappable geometric data (public-domain drawings +
  synthetic 3D views), but slower conservative buyers, less pull from the
  founder/reference corpus, and crowded AI rendering. If character process
  data cannot be acquired in 3–4 weeks, switch without shame.

**Kill/continue tests (before any GUI):**

1. 10 ICP conversations in 10 days; at least 3 put down a small pilot payment
   for a real character plate within 14 days.
2. A blind review of 10 delivered/pilot plates against the own-reference bar
   (`portfolio-7`, `portfolio-4`, `cat_cartoon`): at least 60% "would ship after
   minor cleanup" on line/anatomy/identity.
3. At least one targeted edit (expression / costume colour / head direction)
   keeps identity and unrelated parts intact in ≥70% of attempts.

Fail 1 → wrong buyer/offer; fail 2 after 30 days of data+model work → wrong
quality route (narrow to architecture line illustration / storyboards or
hybrid). Fail 3 → part/action schema or model design needs fixing before more
data.

## 4. What "drawing process data" actually exists (source ledger)

Verified in this pass unless marked. Full details and file-format notes are in
`ml/README.md`.

### A. Real command/edit history — the gold stratum

| Source | What it gives | History? | Access / rights | Verdict |
|---|---|---|---|---|
| **Drawpile** (GPLv3) | every draw command, layers, colours, brush changes; `.dprec` binary / `.dptxt` text recordings; `.dppr` project = SQLite+zstd with message history + snapshots; `dprectool`, `drawpile-cmd`, `drawpile-timelapse`; server `--record` | **yes, full command log** | open-source tools; recordings must be generated from our/partner sessions with consent; no bundled dataset found in repo tree | **#1 P0 ingestion + recording target** |
| **Own recorder / product edits** | exact actions, layers, state before/after, accept/reject | yes | owned/consented | P1 flywheel; every paid revision becomes gold data |
| Krita Recorder | snapshots of changed canvas per stroke/interval, export MP4/GIF | observed states, not commands | artist/creator consent; recorder is built into Krita (5.x) | P0 secondary: coarse temporal observations |
| Procreate timelapse | ZIP `.procreate` contains `video/segments/segment-*.mp4` if recording enabled (third-party reverse engineering, not official spec) | observed states via video | artist consent; proprietary layer chunks not first priority | P1 secondary |
| Krita animations / `.blend` Grease Pencil etc. | keyframes/layers/vector stroke data | no undo history; timeline frames only | open formats/tools | optional later |

### B. Static structured art — the volume stratum

| Format/source | Gives | Limit | Rights gate |
|---|---|---|---|
| SVG (incl. svg-stack) | groups/layers, paths, transform, styles, bbox | no strokes/history; SVG-Stack exposes 2,283,875 rows (2.17M train / 108k val / 5.71k test; 3.01 GB) with only `Filename`,`Svg`; **no licence field**; sample rows are mostly tiny icons | per-file provenance audit; unknown stays closed |
| Krita `.kra` | full layer tree/groups/masks/opacity/blend; vector shape layers as `content.svg`; merged preview | raster paint tiles not decoded yet; no history | artist licence/own; Krita templates/repo fixtures are not production data |
| OpenRaster `.ora` | nested layers + PNG layer bitmaps | no history; approximate group blending | own/licensed |
| PSD (next) | layers, masks, smart objects, vector masks, type; via `psd-tools` | no history; not implemented yet | own/licensed |
| CC0/PD/CC-BY art & vector libraries | public-domain museum drawings/etchings, CC0 character libraries (e.g. Open Peeps), CC0 game assets, CC-BY icon sets | quality varies; mostly not character model sheets; PD line art has no layers | clean if attribution/terms respected; record per item |
| Own/commissioned studio art | best style/identity match, actual production layers | low initial volume | explicit written training licence + consent |

### C. Instruction / knowledge stratum (tutorial PDFs, books)

- Modern drawing books/tutorials are copyrighted; do **not** bulk-scrape them
  for a commercial model. Use public-domain/CC/owned/publisher-licensed
  material, or artists who grant training rights.
- Even legally clean PDFs are prose + figures, not trajectories. The pipeline ingests
  pages + text + thumbnails as `instruction_record` with
  `has_human_process_actions: false`. Turn a small number (target ~50–200)
  into verified **principle cards** and rubric criteria (e.g. line hierarchy,
  construction, silhouette, value groups, garment folds) used for evaluation,
  planning prompts and annotation guidelines.
- Do not fabricate "step-by-step action logs" from reading a tutorial.

### D. Quarantined research-only corpora (do not enter commercial weights)

| Dataset | Why quarantined |
|---|---|
| OmniSVG MMSVG-Icon / Illustration (`OmniSVG/...`) | HF API reports **CC-BY-NC-SA 4.0**; non-commercial + share-alike; MMSVG-2M is gated |
| LottieGPT / MMLottie datasets | CC-BY-NC-SA 4.0; non-commercial (also motion domain) |
| `maxwellinked/time-lapse-artifacts` | 1,234 artist videos, ~2.33 TB, CC-BY-NC 4.0, manual gate; research-only |
| Layered Temporal Dataset for Anime Drawings | ~20k PSDs / ~1.6 TB reported; access + licence not verified; too large for 632 GB disk anyway |
| SVG-Stack rows without traceable permissive provenance | unknown; closed in our gate |
| ArtStation / Pinterest / pixiv / DeviantArt raster scraping | copyright/ToS risk, no construction/edit history, not a legal commercial foundation |

Research-only data may be used only in separately labelled, non-commercial
exploratory runs; never baked into the product model or shipped weights.

## 5. Free-GPU playbook (assume one 16 GB T4, short sessions)

Free Kaggle has been T4×2 with a weekly GPU-hours quota (P100 retired
2026-09-15); Colab free is a variable T4 allocation. Quotas change and are not
a production SLA. Plan everything to survive session pre-emption and be
restartable.

**What fits**

- Data build, SVG parsing, package QA, evaluation sheets: local CPU (done).
- 1.5B–3B text model, 4-bit QLoRA, sequence ≤1024–1536, batch 1–2 with gradient
  accumulation, paged 8-bit optimizer, gradient checkpointing; save adapters
  every 100–200 steps to a Kaggle Dataset/HF private repo. Use Unsloth/PEFT/TRL
  from pip; no paid APIs.
- Inference/eval: render predictions through the deterministic engine; compute
  schema-valid render rate, coordinate/structure errors, token counts; human
  blind ratings on 20 tasks.
- Start with a text-conditioned ROI part policy (`Qwen2.5-1.5B-Instruct`,
  Apache-2.0). Add a vision context-crop encoder (VLM) only if the text-only
  baseline leaves clear headroom.

**What does not fit**

- Full SFT of 7B–8B VLM on long SVG sequences, full RLRF-style GRPO, training
  an image/vector foundation model from scratch, or paid API-dependent
  pipelines. Those wait for pilot revenue, restricted grants/credits, or
  paying customers.

**Pilot sequence**

1. Clean seed: 300–1,000 ROI examples from owned/commissioned + CC0/CC-BY
   line art (rights open) with `context` renders; 50 held-out prompts.
2. Train `Qwen2.5-1.5B-Instruct` QLoRA 4-bit; target JSON `PartDrawing`
   (`ACTION_DSL.md`); prompt contains brief, part name/role/ROI and limits.
   Measure validity, render quality vs current engine and base-prompted model.
3. If valid and positive: expand to 5k–20k parts, add context crops/VLM or a
   small flow/action-head policy; add best-of-N with render critic.
4. RL with rendering rewards only after SFT + reranking show a measurable lift
   and a sponsor/paid GPU exists. Free-GPU hours are too scarce for multi-node
   RL.
5. In parallel, sell human-in-the-loop pilot plates so data/revenue start
   before the model is autonomous. Human clean-up corrections are logged.

**Training data volume targets (planning hypotheses, to calibrate):**
50–200 full owned sessions for action order/undo/rhythm; 5k–20k ROI part
examples for format/style/structure; 500–2,000 human accepted/rejected edit
pairs for preference learning; 50–200 verified principle cards for rubrics.
Static style/geometry data helps structure, but only observed process +
corrections teach the dynamical drawing skill.

## 6. Pipeline built now and what it proves

Run: `cd solemn4d/ml; python -m unittest discover -s tests -v`.

- **14/14 tests pass** (SVG path/arc/transform, KRA layer scaling, ORA hierarchy,
  PDF instruction records, rights gates, package roundtrip, CLI/validate,
  synthetic trajectory replay, targeted correction isolation, source-honesty
  rejection, observed/user labels, immutable versioning/splits/tamper checks).
- v0.2 synthetic smoke: 3 generated `drawing_trajectory` packages (12 steps,
  13 observations, 3 final layers, 46 shapes, 1 targeted arm correction each),
  all owned/synthetic, 0 counted as human-observed. Synthetic style is
  diagrammatic and is not a quality benchmark.
- Earlier v0.1 static smoke run: 12 `starvector/svg-stack` rows + 2 real KRA
  fixtures → **14 valid episodes, 13 with vector layers, 36 derived ROI parts**.
  Rights all `unknown` → **0 commercial-training episodes**; all `static_only`
  → **0 observed trajectories**. Those legacy local packages predate schema 0.2
  and are reference evidence only.
- Packaged: canonical layered JSON, authoritative final renders, extracted
  ORA layers, Krita vector layer mapping from points to pixel canvas, manifest,
  hashes, warnings, ROI-normalised parts, conservative rights gates, trajectory
  observations/corrections/evaluation, immutable version files and dataset pointer.
- Deliberately not faked: Krita raster layer previews (raw tiles not decoded),
  stroke order, missing instructions, edit history, human aesthetic scores.

**Next pipeline increments (P0):**

1. Drawpile recording reader: `.dptxt`/`.dprec` (via `dprectool` or parser)
   + `.dppr` (SQLite + zstd) → action records; P0 capture our own Drawpile
   sessions with consent; verify real stroke events, undo, layer ops, timestamps.
2. PSD ingest (`psd-tools`); Krita raster layer export helper or tile decoder;
   Procreate timelapse extraction; observed-state timeline from recorder videos.
3. Cumulative `context.composite_crop` renders for every ROI part; instruction
   annotation + accepted/rejected edit logs.
4. Free-GPU training script + eval harness consuming the package format.
5. Product pilot logging endpoints: task brief, part plan, generated part,
   render, human accept/reject/correction with rights consent flag.

## 7. Model-canvas interaction (what the trained model will actually do)

See `ml/ACTION_DSL.md` for full contract. Short version:

- Planner splits a plate into named parts + ROI bboxes + z-order (template
  planner v0; learned later).
- The policy draws **one part per call** in normalized `[0..1000]` ROI
  coordinates; returns editable path items + style JSON, not a flat SVG.
- Engine converts ROI → canvas, creates a layer, renders, checks limits, and
  feeds the next crop.
- Edits regenerate only the affected parts ("angry brows" → brow ROIs only),
  keeping identity and other layers frozen; the user's accept/reject/correction
  is logged as training data.
- This is the operational form of the dynamical-substrate intuition: state
  (render + part tree + brief) → action (paths/style) → visual feedback →
  policy; small free-GPU sequences, native editability, clean data flywheel.

## 8. Immediate execution order (next 10 working days)

1. **Today's state:** pipeline v0.2 + shared representation/roadmap docs done;
   no GPU needed.
2. **Days 1–2 — process capture path:** add Drawpile command/timelapse ingest;
   install/run Drawpile locally as needed; record or obtain 3–5 consented
   sessions (your own or partner artists) → first real trajectory packages.
3. **Days 2–4 — clean seed:** curate 100–300 commercially clean layered/line-art
   items (owned/CC0/PD + artist permission); ingest via pipeline; add PSD/
   Krita raster export where needed.
4. **Days 1–7 — sell test in parallel:** build 50-prospect list; contact 10 ICP
   studios; offer 1–3 paid pilot on-model plates; collect briefs and revision
   feedback.
5. **Days 4–7 — prepare free-GPU pilot:** create/verify Kaggle GPU; upload a
   small clean ROI dataset; QLoRA script; run 1–2 short training jobs; render
   and blind-compare against current engine.
6. **Days 7–10 — gate review:** demand signal (paid pilots), visual quality
   (blind rubric), trace/model lift, and at least one clean targeted edit.
   Proceed to dataset expansion/product shell only if gates pass; otherwise
   narrow or switch domain per §3.

## 9. What not to do

- Do not train or fine-tune on CC-BY-NC / NC-SA datasets, scraped art, or
  copyrighted books for the product.
- Do not spend weeks hand-authoring more Ink forms or adding one-off drawing
  tools; the data/policy is the bottleneck now.
- Do not build the GUI, BCI, or live studio before paid pilots and the quality
  gate.
- Do not copy Krita layer metadata and call it "edit history"; the honesty
  flags are part of the asset.
- Do not chase GPU-heavy RL/foundation-model training on free tiers; earn/borrow
  compute after a small clean pilot shows lift.

## 10. Open legal/technical questions before commercial shipping

- Artist data agreements: explicit scope for model training, derivatives,
  output use, attribution, withdrawal/takedown, and split/leakage rules.
- Base-model/adapter licences (Qwen2.5 Apache-2.0 is the reason it is proposed)
  and whether adapter outputs are unencumbered; re-check every downloaded model
  card at use time.
- CC-BY attribution ledger and whether any share-alike source is avoided
  entirely (current gate says yes).
- Per-file provenance for any The-Stack/SVG-Stack subset before use.
- Krita raster decoding / PSD layer extraction fidelity; vector coordinate
  normalisation on files with non-square DPI or unusual transforms.
- Buyer willingness to pay, pilot pricing, and human clean-up cost per plate.
