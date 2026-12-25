# Solemn4D — Quality Audit, Research Read, and Route Forward (2026-12-25)

Status: first-pass audit + research matrix completed. No architecture rewrite started.
Scope: repository, rendered outputs, local machine capability, visual references, listed literature.
Artifacts: `export/audit/quality_gap.png`, `reference_corpus.png`, `reference_screenshots.png`,
`repo_outputs.png`, `current_ink_outputs.png`.

## 1. Verdict

The repository is a competent **deterministic vector-plate engine** with a weak **art brain**.
Its visual ceiling is low, and that ceiling is caused by the representation of drawing competence
(hand-authored Ink forms, primitive 3D shading, 87 bespoke MCP tools), not by the agent loop.

- Pure procedural/parametric authoring has produced its best possible result: clean flat posters and
  simple line drawings (`sentinel_cover`, `cover`, `k07`). It is not in the quality class of the own
  references (`portfolio-7`, `portfolio-4`, `cat_cartoon`), let alone the professional references.
- Better prompting or more MCP tools cannot lift this ceiling. The three-arm experiment therefore
  reduces to a ceiling test: arms 1 and 2 share the same renderer and the same authored forms.
- The only route to a step-change in visual quality is a **learned drawing competence** operating on a
  structured mark representation, trained on drawing trajectories and judged by rendered feedback.
  A new language or hardware paradigm is not a prerequisite; a GPU is.

## 2. Evidence

### 2.1 Build and functional audit

| Item | Result |
|---|---|
| `cargo test -p solemn-engine --lib` | **95 passed, 0 failed** (0.68 s) |
| `inkctl` debug build | works, `render` supports `param=value` overrides |
| Debug build from cold-ish state | ~5 min on this machine |
| MCP tool surface | **87 unique tools** in `command.rs` (README still says 26) |
| `ink/*.ink` rendered via `inkctl render ... 1190 1400` | 8 of 9 ok; `hero.ink` fails (`unknown operator bg`); `demo.ink` is empty |
| `export/probe_hero.png` | renders, but is a flat-gray mannequin |
| Live egui app + full MCP agent loop | **not exercised in this audit**; prior handoff documents `/command` race and sync issues |

Existing self-assessment in `docs/REASSESSMENT_HANDOFF.md` already reached the same conclusion:
the 3D primitive renderer is a mannequin generator and parameter tuning cannot close the gap.

### 2.2 Visual audit (what the engine actually produces)

See `export/audit/quality_gap.png` and `current_ink_outputs.png`.

- Strongest outputs: `sentinel_cover.ink` and `cover.ink` are competent flat-vector posters made from
  hundreds of hand-placed shapes. They read as designed graphics, not constructed drawings.
- `k07.ink` is a simple robot line drawing; `figure.ink` is an anatomical mannequin sketch;
  `portrait_study.ink` is a flat monochrome bust; `head_form.ink` is a stylised head poster.
- `head_form.ink` parameter sweep (previous session): holds roughly up to yaw ±0.55 / pitch ±0.2;
  at yaw 1.05 or pitch 0.45 facial features slide off the form. Expressions are not real parameters.
- `probe_hero.png` (parametric figure) has no real hands, face, costume construction or line hierarchy.
- The best outputs are ceiling cases that depend on hand-authored coordinates. That is the opposite of
  a scalable source of drawing competence and does not generalize to new views, poses or subjects.

### 2.3 Reference corpus in `C:\Users\PRAISE\Downloads\Solemn4D_demo`

- Own/reference line and graphic works: `portfolio-7.jpg` (robot line art), `portfolio-4.jpg` (flat-color
  masked bust), `cat_cartoon.jpg`, `anatomy_appendix.png`, `arch_police_station.jpg`, etc.
- Environmental/craft references: `portfolio-8.jpg` (CSP screen), `botanical_lily.jpg`,
  `engraving_portrait.jpg`, `portrait_jack_london.jpg`, `cell_colony.jpg`, photographs, Spider-Man.
- 14 phone screenshots show character construction sheets/roughs/poses/expressions (mostly image-model
  or artist references).
- Use policy: reference/evaluation only unless ownership/licence is explicit. Do not train on or
  redistribute the unowned references, screenshots, or third-party images.

### 2.4 Machine and tooling reality

- CPU: Intel Core i7-6500U, 2 cores / 4 threads.
- RAM: 7.9 GB. GPU: Intel HD Graphics 520 (no CUDA). Disk free: ~632 GB.
- Python 3.13.3 with cv2/numpy/Pillow; **no torch, transformers, diffusers, diffvg, scipy, skimage**.
- Consequence: all training/fine-tuning of capable drawing models must run on rented or free cloud
  GPUs. Local machine is for data preparation, orchestration, evaluation and the Rust app.
- Reference compute from the literature: RLRF SVG-SFT used 4×8 H100 (3B) or 8×8 H100 (7B) for ~4 days;
  RLRF RL used 4 nodes × 8 H100 for ~3 days (Im2SVG) or 8×A100 for 4 days (Text2SVG). A full replication
  is out of reach now. Parameter-efficient fine-tuning on one 24–48 GB GPU and best-of-N reranking
  are the affordable version of the same idea.

## 3. Research matrix (official sources/claims vs. what matters for Solemn4D)

Verified from project pages/papers/official repos during this audit. Performance numbers are published
claims, not reproduced here. Licence/data/hardware must be rechecked before use.

| Work | What it solves | Method / base | Code + data | Hardware reality | What it gives Solemn4D | What it does not give |
|---|---|---|---|---|---|---|
| SketchAgent (CVPR 2025) | text-driven sequential sketches | frozen multimodal LLM (Claude 3.5 Sonnet) outputs grid-cell string strokes; fitted to Béziers; CairoSVG; ~20 s/sketch at ~600²; no training | `yael-vinker/SketchAgent` | hosted LLM only | simple sequential stroke protocol; LLM collaboration | detailed art, layers, edits, consistency; quality is doodle-level |
| RLRF (NeurIPS 2025) | align SVG-generating VLMs with rendered output | SVG-SFT then GRPO with reward = L2 + Canny-L2 + DreamSim + length; CairoSVG; Qwen2.5-VL-3B/7B, StarVector-1B | paper + project page; public training code not confirmed in this audit | multi-node H100/A100 in paper | render-feedback reward design; SFT→RL recipe; proves visual feedback helps | cheap training; semantic construction; editability guarantees |
| Bézier Splatting (NeurIPS 2025) | fast differentiable vector rasterisation | 2D Gaussians along Bézier curves, adaptive densify/prune, SVG export; built on gsplat | `xiliu8006/Bezier_splatting` (MIT) | CUDA GPU (benchmarks on RTX 4090); custom kernels | potential fast differentiable renderer for stroke optimisation/policy training | a generative model; semantic structure; works out-of-box on CPU |
| DiffVG (SIGGRAPH Asia 2020) | differentiable vector graphics | differentiable rasteriser for Bézier/polygon/stroke optimisation | `BachiLi/diffvg` | CUDA/PyTorch, older stack | foundation for inverse/optimisation experiments | speed; generation; no per-image optimisation product |
| LIVE (CVPR 2022) | layer-wise vectorization | progressive Bézier reconstruction of an image | `ma-xu/LIVE`; typical data = icons/logos/illustrations | slow per-image optimisation (hours in Bézier-Splatting comparison) | layer ordering/initialisation ideas; training-data generation | real-time or intent-driven generation; construction steps |
| CLIPasso (SIGGRAPH 2022) | semantic sketch abstraction | optimise Bézier strokes against CLIP + DiffVG; stroke count controls abstraction; ~6 min / 2000 iters on V100; all strokes optimised jointly | `yael-vinker/CLIPasso` | GPU, minutes per image | shows perceptual semantics can guide strokes; baseline for sketch quality | speed, expressive widths, fine character detail, sequential drawing |
| VectorFusion (CVPR 2023) | text-to-SVG via diffusion prior | Score Distillation Sampling through differentiable renderer, per-prompt optimisation | project + official code | minutes–hours per prompt on GPU | pretrained visual prior can teach vector output | interaction speed; robust complex character detail; free data |
| DeepSVG (2020) | hierarchical vector generation | SVG-VAE/Transformer over icons/fonts; learned latent hierarchy | official code | small models | representation lessons (hierarchy, command/coordinate tokens) | complex illustrations; scalability |
| HiVG (arXiv Apr 2026) | compact SVG program generation | 3B VLM; hierarchical atomic + learned segment tokens (2.76× compression, up to 63.8% vs generic tokenizer); HMN init + curriculum; 784×784 | `ximinng/HiVG` (MIT), HF `xingxm/HiVG-3B-Base`; claims beat 7/7 proprietary models incl. GPT-5/Gemini 2.5 on image-to-SVG (unreproduced) | 3B weights; GPU inference (likely ≥8–12 GB, cloud) | closest open base for structured vector generation; tokenizer/representation reusable | semantic layers/parts, edit operations, proven comic-grade quality; recent claims need independent reproduction |
| StarVector (CVPR 2025) | image/text → SVG code | VLM adapted to SVG primitives; models 1B and 8B; SVG-Bench | `joanrod/star-vector`, `starvector/starvector-1b-im2svg`, `-8b-im2svg`; SVG-Stack dataset 2.28M rows (~3 GB), plus fonts/icons/diagrams | 1B feasible on 16–24 GB; 8B needs ~24–48 GB or quantization | trained vector base + largest open SVG dataset + eval protocol; direct LoRA/fine-tune candidate | rich character art quality; layout/edit semantics; license/provenance of The Stack SVGs needs filtering |
| OmniSVG (NeurIPS 2025) | end-to-end multimodal SVG generation | VLM parameterising SVG commands/coords; OmniSVG 3B, 4B, 8B (1.1); MMSVG-2M incl. icons, illustrations, **anime characters** (Character 400k; Illustration 255k in v2.0) | `OmniSVG/OmniSVG` (Apache-2.0 code), HF weights; dataset sources Iconfont/IconScout/Freepik + generated | 4B weights ~7.6 GB; cloud GPU for inference/LoRA | most relevant trained base for character/illustration SVG; strong candidate for first base-model benchmark | raw paths not semantic construction/consistency; licence of source art must be checked before commercial training; claims unverified |

Also useful datasets (not yet licence-audited): QuickDraw (stroke-order sketches, simple concepts),
FIGR-8 / SVG-Icons / SVG-Fonts (icons/fonts), Manga109 (manga panels research licence). Raster scraping
(Pinterest, ArtStation, DeviantArt, pixiv, etc.) mostly gives finished images without construction or
edits, and carries copyright/ToS risk; it is not the first dataset for constructive drawing.

## 4. On the "dynamical substrate" intuition

The intuition is partly right: drawing competence is a **closed-loop visuomotor skill** — state,
action, observation, correction, memory — not a static formula. The current project fails because it
encodes knowledge as hardcoded coordinates and one-off shapes.

The operational translation is:
- state: current rendering + structured parts/layers + style/identity embedding + task goal;
- action: a stroke or structured part operation (Bézier control points, width/pressure profile, layer/role);
- observation: rendered canvas/state after the action (plus differentiable or evaluator feedback);
- policy/world model: predicts next action chunk from goal + observation + memory;
- reward/critic: rendering resemblance + semantic alignment + line/composition quality + human preference.

This does not require a new programming language or new hardware first. Existing SVG-VLM bases
(StarVector/HiVG/OmniSVG), autoregressive/continuous action policies, and rendering-feedback training
(RLRF) are usable stepping stones. Continuous-control/diffusion policies over stroke parameters and
recurrent state can be researched once a baseline and data pipeline exist. Prematurely declaring a new
substrate would repeat the pattern of building an elaborate engine without evidence it draws better.

## 5. Recommended product direction and first demonstration

**Keep:** deterministic Mark IR, exact raster/vector export, edit/session substrate, Rust app shell as an
execution/edit surface and eventual product surface.
**Demote/freeze:** hand-authored Ink plates as a source of drawing competence, 3D primitive mannequin
renderer, adding subject-specific MCP tools (face_brows/hair/figure_arm/…), BCI and UI polish.
**Build instead:** a learned drawing policy that emits structured vector/stroke actions into the Solemn4D
mark model, trained and judged on rendered results.

### Primary demonstration candidate

**Working name: "Solemn4D Character Plate" — brief → detailed, editable character illustration plate →
targeted directed edits.**

- Target user: comic/illustration artists, character designers, small studios that need consistent
  characters/panels and editability, not just one-off raster generations.
- Wedge: compared with image generators — structured, editable, consistent output; compared with
  Illustrator/CSP — intent-driven draftsmanship and rapid variants; compared with ZBrush/Maya/C4D —
  do not compete head-on now; those are 3D production suites. Enter through 2D drafting/illustration.
- Acceptance demo: one character/plate generated from a brief at or above the own-reference bar
  (`portfolio-7`/`portfolio-4`/`cat_cartoon`), plus one surgical edit (e.g. change head turn/expression
  or costume color) that keeps identity and unrelated parts intact, in a shareable short clip.
- Fallback if character quality cannot pass the gate: narrow to technical/scientific/diagram
  illustration, where precision and editability already align with the engine.

### The smallest end-to-end task and shortest measurable route

**Task T1:** from a short text brief, produce a clean, detailed, single-character vector illustration
(line art + flat colors + controlled shading, optionally on a simple background), 512–1024 px,
structured enough to recolor/repose one part without redrawing the rest.

**Route (staged, each stage has a kill/continue test):**

1. **Benchmark first (local CPU).** 20 prompts in 4 tiers (icon/bust, half-body character, character
   with prop, character + simple scene). Fixed seeds/eval sheet. Measure: prompt fidelity, recognisability,
   anatomy/proportion, line quality, composition, human preference, edit success, runtime, mark count,
   provider dependence. Save output sheets. Include the three arms:
   - Arm 1: existing LLM + existing tools (run when an LLM budget/connection is available).
   - Arm 2: improved agent loop + existing engine (ceiling probe; max can only reach hand-authored Ink).
   - Arm 3: best available SVG-native model + structured prompting/best-of-N (then fine-tuned policy).
2. **Base-model probe on cloud GPU (1–3 days, small budget).** Run OmniSVG1.1-4B, StarVector-8B/1B and
   HiVG-3B on the benchmark (text-to-SVG; optionally image-to-SVG on *non-product* reference tests).
   Produce side-by-side sheets. This tells us whether an existing base is already better than our engine
   and how far it is from the own-reference bar.
3. **Structured data + lightweight fine-tune (1–3 weeks).** Curate ~5–10k character/illustration SVGs in
   our action/layer schema from open datasets with licence review plus owned/commissioned examples.
   LoRA/QLoRA fine-tune the best base on a rented 24–48 GB GPU. Add best-of-N sampling with a render-based
   critic (pixel/edge + semantic + SVG-length + optional VLM judge) before attempting RL.
4. **Render-feedback RL only if step 3 shows real lift.** Small-scale GRPO/rejection-training with
   rendering rewards (RLRF-like) on cloud GPUs; compare against SFT and reranking baselines.
5. **Product integration only after passing the visual gate.** Wire structured outputs into Solemn4D's
   editable marks, add directed edit operations, then GUI/live collab and data flywheel.

### Go/no-go gate

- Continue only if Arm 3 visibly beats the current engine AND reaches the own-reference quality bar in
  blind review, with at least one targeted edit preserving unrelated parts.
- If open bases and small fine-tunes cannot approach the bar, do not invest in GUI/BCI or large RL:
  either narrow the task (technical/diagram illustration), or shift to a raster-generator + structured
  control hybrid and revisit constructive policies after securing data/compute.

## 6. Data strategy

Priority order:
1. **Open SVG datasets** for bootstrapping format/scale: SVG-Stack (2.28M rows; The Stack licences vary,
   filter per-source), MMSVG-2M (icons/illustrations/characters; verify source licences), FIGR/SVG-Icons/
   Fonts, QuickDraw for sequential strokes. Audit licences before any commercial training.
2. **Owned/licensed professional vector art** for style/character quality: buy/licence or commission a
   seed set with explicit training rights; do not mix with reference-only images.
3. **Owned process data:** screen recordings/timelapses, or the product's own opt-in user edits:
   each accepted/rejected edit is a preference/trajectory signal.
4. **Synthetic construction data** from the procedural engine for ground-truth geometry/occlusion/camera
   labels and for data augmentation; not the style/quality target by itself.
5. Raster scraping only for evaluation or with explicit licence; never as a substitute for construction
   trajectories.

Trajectory record (minimum): `{episode_id, task_id, prompt/goal, reference_image, initial_state,
observations, actions:[{type, params, layer, role}], intermediate_renders, final_structured_art, metrics,
human_correction, model_version, engine_version, provenance, licence, consent}`.

## 7. Resource estimate (rough, verify before spending)

- First base-model inference/eval: rent a 24–48 GB GPU (RTX 4090/A6000 class, typically ~$0.3–1/hr) for
  a few hours; budget ~$10–40. Free Colab/Kaggle may suffice for smoke tests but not reliable for 4B+.
- LoRA/QLoRA fine-tune on 5–10k examples: ~$30–150 depending on base/model and tuning; exact numbers
  require a trial.
- Full RLRF-style multi-node RL: not affordable now; skip until product revenue or a grant/credits.
- Human blind-review panel: small (e.g. 3–5 artists × 20 tasks) and paid/credited; this is the ground
  truth for "banger" quality.

## 8. Backlog (prioritized)

| # | Task | Output / acceptance | Depends |
|---|---|---|---|
| P0 | Benchmark task set + rubric | 20 prompts, fixed seeds, eval template; baseline outputs for current engine | none |
| P0 | Arm 1/2 audit of current MCP loop | transcript + failure cases + timing + rendered outputs | app/API access |
| P0 | Base-model probe (OmniSVG/StarVector/HiVG) | 3×20 side-by-side sheets, metrics, cost/time report | cloud GPU budget |
| P1 | Licence-audited structured dataset (5–10k) | episode JSONs + provenance manifest | data licences/approval |
| P1 | Action schema mapping SVG↔Mark/roles/layers | round-trip renderer parity tests | dataset sample |
| P1 | LoRA/SFT experiment + best-of-N reranker | score lift vs base; held-out evaluation | GPU, dataset |
| P2 | Directed-edit operations (recolor/repose/expression) | % successful edits preserving unrelated parts | model + Mark IR |
| P2 | Product integration / web or app demo | 30-second brief→plate→edit clip | visual gate passed |
| P3 | Render-feedback RL / continuous stroke policy | report vs SFT baseline | P1 lift, more compute |
| — | Stop: new hand-coded forms, new subject tools, GUI/BCI polish | — | — |

## 9. Open / not verified

- Live GUI behavior, MCP agent end-to-end reliability, and cross-provider LLM control were not measured.
- SOTA model quality claims (OmniSVG/HiVG/StarVector) were not independently reproduced; no GPU run yet.
- Licences of MMSVG-2M, SVG-Stack subsets, and any scraped/own reference data are not audited.
- Cost/time figures for cloud GPU are planning estimates, not quotes.
- The 3D/BCI/dynamic-substrate research directions remain future options behind product evidence.
