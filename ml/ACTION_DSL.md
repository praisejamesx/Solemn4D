# Model ↔ canvas contract: ROI part drawing (v0.1)

The model does **not** emit one giant flat SVG and does not paint pixels. It
draws one editable part at a time, inside a told region of interest (ROI), and
the engine renders the result back. That keeps token sequences short enough for
free T4 GPUs, makes coordinates easier to learn, and makes targeted edits
native instead of impossible.

This contract is the target for both data extraction (`derived/parts.json`)
and the future free-GPU policy pilot. It is intentionally small enough to
implement in a single Python training script and map to Rust/Mark IR later.

## 1. Why part/ROI instead of flat SVG

- Real illustrations are thousands of path points. A flat SVG dump can be
  5k–30k tokens; a T4 cannot cheaply fine-tune 3B+ models on that, and the
  model wastes capacity learning global page scale.
- Global coordinates make small errors visible everywhere. A local `[0..1000]`
  ROI makes a head, eye, or lapel a self-contained drawing problem.
- Flat outputs have no part boundaries: recolouring a jacket or changing one
  eyebrow means regenerating/tracing everything.
- With layers + ROIs, each part is a separate call and a separate training
  example. More data from the same assets, and targeted edits become one new
  part call while the rest stay frozen.

## 2. Three roles around the canvas

```text
brief / reference / current plate
        |
        v
[1] PLANNER  -> part plan: names, roles, bboxes in canvas coords, z-order
        |
        v  for each part (bottom-to-top, or requested edit)
[2] PART DRAWER (the trained model)
        input:  intent + part spec + ROI context crop / prior layer state
        output: paths + style in normalized ROI coordinates
        |
        v
[3] ENGINE -> validate ROI -> map to canvas -> layer/part in canonical doc
        -> render new composite -> critic checks -> next part / targeted edit
        -> log accepted/rejected correction as preference/trajectory data
```

Planner v0 can be a deterministic template (e.g. front bust: hair-back,
neck, head, skin-flat, eyes, brows, nose, mouth, hair-front, clothing...). The
Part Drawer is the first learned constructive component. Critic v0 is
deterministic geometry/render checks plus human accept/reject; a learned VLM
critic comes only when free-GPU/local inference allows it.

## 3. Drawing a part

### Request (`DrawPartRequest`)

```json
{
  "contract": "roi_part_v0.1",
  "plate": {
    "task_intent": "bust of a young masked cartographer, clean ink + flat colour, 3/4 view",
    "style_tags": ["clean ink", "flat colour", "limited palette"],
    "canvas": [1024, 1024],
    "palette": ["#1b1b22", "#e7b88f", "#2f6f7e", "#f4efe4"]
  },
  "part": {
    "name": "brow_left",
    "role": "ink",
    "z": 14,
    "instruction": "left eyebrow, determined/angled down toward the nose",
    "roi_canvas": [312, 418, 196, 84]
  },
  "context": {
    "composite_crop": "renders/ctx_brow_left_001.png",
    "context_kind": "layers_below_plus_target_roi",
    "scale": "600 px max side crop",
    "layers_below": ["sketch", "head_flat", "eye_left", "eye_right"]
  },
  "limits": {"max_shapes": 12, "max_segments": 120, "closed_fills": true}
}
```

`roi_canvas = [x0, y0, width, height]` in canvas units. `composite_crop` is the
current canvas clipped to that ROI, showing whatever is already drawn. The
model never sees unbounded pixel coordinates for its output.

### Response (`PartDrawing`)

```json
{
  "contract": "roi_part_v0.1",
  "layer": {"name": "brow_left", "role": "ink", "blend": "normal", "opacity": 1.0},
  "items": [
    {
      "id": "brow_left_main",
      "style": {
        "fill": "none", "fill_opacity": 1.0, "fill_rule": "nonzero",
        "stroke": "#1b1b22", "stroke_width": 5.0, "stroke_opacity": 1.0,
        "stroke_linecap": "round", "stroke_linejoin": "round",
        "opacity": 1.0
      },
      "subpaths": [
        {
          "closed": false,
          "start": [120, 620],
          "segments": [["C", [340, 310, 620, 250, 880, 430]]]
        }
      ]
    }
  ]
}
```

- `subpaths` is the same normalized shape as `derived/parts.json`:
  integers `[0..1000]` in ROI space, y down, `L` segments as 2 ints, `C`
  segments as 6 ints (two control points + endpoint). Closed fills use
  `closed: true`; strokes are independent — a part may mix open ink paths and
  closed colour fills in z-order inside `items`.
- `stroke_width` is in ROI-normalized units (e.g. `5.0` = 0.5% of ROI width;
  the engine converts to canvas units). A future schema may add per-vertex
  pressure widths; v0 uses constant stroke width + round caps as the learned
  baseline.
- `limits` are enforced by the engine: reject/repair overlong sequences rather
  than letting malformed output corrupt the plate.

### Engine mapping

```text
X = x0 + (u / 1000) * width
Y = y0 + (v / 1000) * height
stroke_width_canvas = stroke_width_norm * width / 1000
```

Then: clip to ROI; add layer above the layers listed in `layers_below` and
below blocking parts; attach to canonical document/part graph; render; return
a new crop + complete composite for the next call.

## 4. Operations for edits and trajectories

Part drawing is the first operation. The action vocabulary for session logs
and later policies:

| op | meaning | data source |
|---|---|---|
| `add_part` / `draw_part` | create layer/part with normalized paths | static layer extraction or recorded strokes |
| `set_style` | change fill/stroke/width/opacity | recorded actions, or derived |
| `replace_part` | regenerate one part from a new instruction (ROI call) | product edit logs |
| `delete_part` / `reorder_part` | remove/re-z part | recorded actions |
| `transform_part` | move/scale/rotate a layer/part | recorded actions |
| `accept` / `reject` | human verdict on a generated part/edit | product feedback |

A **targeted edit** is: planner identifies the minimal affected part set (e.g.
`brow_left`, `brow_right` for "make him angry"); freeze all other parts;
regenerate only those ROIs with the edit instruction; render; user accepts /
rejects / draws correction. Each attempt is a preference/trajectory record.

## 5. What the data pipeline must supply per example

From static layered/vector art (already started):

- `target.items` = normalized ROI paths of a layer (from `canonical.json`);
- `roi_canvas` = padded layer bbox clipped to canvas;
- `part` metadata (name, role, z);
- `context.composite_crop` = cumulative render of layers below, clipped to ROI
  (**next pipeline increment**: currently `context.available=false`);
- `instruction`: only if from task text/annotation; static layer names are not
  a substitute for an instruction;
- accepted/rejected labels if the example came from human correction.

From observed drawing process (Drawpile commands, recorder observations):

- canvas state before/after; actions with timestamps, brush, colour, layer;
- convert stroke batches to the same ROI/path schema where possible; keep
  original action log untouched alongside derived training examples;
- `trajectory.type: observed_process`, `has_human_process_actions: true` only
  when commands are truly recorded. Video snapshots are `video_observation`
  and never labelled as per-stroke actions.

From synthetic data:

- mark `source: "synthetic"` and `action_source: "synthetic"`; never mix with
  human-observed counts in evaluation reports.

## 6. Free-GPU training shape (pilot)

- Model: a small permissive text/code LLM first (e.g. Qwen2.5-1.5B-Instruct,
  Apache-2.0) with 4-bit QLoRA; input = compact request JSON/prompt (intent,
  part metadata, ROI, limits; text-only v0), output = `PartDrawing` JSON.
- A vision-conditioned variant (VLM with the 600 px context crop) is the next
  step if the text-only policy cannot close the gap; it is heavier on a T4, so
  it is not the first run.
- Target sequences aim for ~150–800 tokens per part; cap max length near
  1024–1536. Everything longer is split into more parts by the planner, not
  truncated mid-path.
- Loss: supervised next-token prediction over the serialized `PartDrawing`
  (valid structured output is enforced by the engine parser); later try
  action-chunk/continuous flow heads or rendering-feedback reranking/GRPO only
  after SFT + best-of-N show signal.
- Pilot acceptance: valid render rate, coordinate/structure error, blind
  human rating of complete plates vs current engine, and targeted-edit success.
- Adapters are tiny and checkpointed per run so Kaggle/Colab session limits do
  not lose progress. Datasets and code live in a Kaggle Dataset/Notebook; no
  paid API is required for the pilot.

## 7. Mapping to the product and engine

- `canonical.json` is the contract between the data pipeline and any trainer.
- A thin adapter converts `PartDrawing` ↔ canonical layer → existing mark/Ink/
  SVG export in Solemn4D (later Rust-native; no need to wait for the GUI).
- Long-term, this ROI/part contract is also the GUI's natural editing unit:
  selection, regeneration, recolouring and undo operate on parts, not on a
  flattened image or one anonymous SVG soup.
