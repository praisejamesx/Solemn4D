"""Replayable drawing experiences: canonical state + actions -> observations.

This is the shared state machine used by synthetic demonstrations now, and by
future Drawpile adapters, product logging and the training/inference harness.
It intentionally works on canonical canvas-space paths; ROI-normalised policy
outputs are converted to these canonical actions by the inference adapter.

Synthetic scripts are labelled synthetic everywhere. Replay never upgrades a
source to observed human process.
"""

from __future__ import annotations

import copy
import json
from dataclasses import dataclass, field
from typing import Any, Optional

from . import SCHEMA_VERSION
from .canonical import infer_role, make_document, recompute_document
from .preview import render_svg_bytes
from .schema import validate_canonical
from .svg_parse import layer_bbox, shapes_to_svg, subpaths_bbox
from .taxonomy import (ACTION_SOURCES, EVALUATION_METRICS, PHASES, TRAJECTORY_TYPE_BY_SOURCE,
                       capability_targets_for)

DEFAULT_STYLE: dict[str, Any] = {
    "fill": "#000000",
    "fill_opacity": 1.0,
    "fill_rule": "nonzero",
    "stroke": "none",
    "stroke_width": 1.0,
    "stroke_opacity": 1.0,
    "stroke_linecap": "round",
    "stroke_linejoin": "round",
    "opacity": 1.0,
}

SCRIPT_SOURCE_CLASSES = ("drawing_demonstration", "synthetic_demonstration", "user_interaction")
INTENT_SOURCES = ("provided_by_operator", "artist_caption", "auto_captioned",
                  "extracted_instruction", "synthetic_task_spec", "missing")


@dataclass
class TrajectoryIngest:
    final_doc: dict[str, Any]
    files: dict[str, bytes]
    source_class: str
    asset_type: str
    task: dict[str, Any]
    initial_observation: dict[str, Any]
    steps: list[dict[str, Any]]
    corrections: list[dict[str, Any]]
    final_state: dict[str, Any]
    evaluation: dict[str, Any]
    intention: str
    split_group: str = ""
    notes: list[str] = field(default_factory=list)
    warnings: list[str] = field(default_factory=list)
    stats_extra: dict[str, Any] = field(default_factory=dict)


def _all_layers(state: dict[str, Any]) -> list[dict[str, Any]]:
    out: list[dict[str, Any]] = []

    def walk(nodes: list[dict]) -> None:
        for n in nodes:
            out.append(n)
            walk(n.get("children") or [])
    walk(state.get("layers") or [])
    return out


def _find_layer(state: dict[str, Any], layer_id: str) -> Optional[dict[str, Any]]:
    for l in _all_layers(state):
        if l.get("id") == layer_id:
            return l
    return None


def _remove_layer(state: dict[str, Any], layer_id: str) -> Optional[dict[str, Any]]:
    def walk(nodes: list[dict]) -> tuple[list[dict], Optional[dict]]:
        kept: list[dict] = []
        removed: Optional[dict] = None
        for n in nodes:
            if n.get("id") == layer_id and removed is None:
                removed = n
                continue
            if n.get("kind") == "group":
                n = dict(n)
                n["children"], r = walk(n.get("children") or [])
                if r is not None and removed is None:
                    removed = r
            kept.append(n)
        return kept, removed
    state["layers"], removed = walk(state.get("layers") or [])
    return removed


def normalize_item(item: dict[str, Any], fallback_id: str) -> dict[str, Any]:
    if not isinstance(item, dict) or not isinstance(item.get("subpaths"), list) or not item["subpaths"]:
        raise ValueError("shape item needs a non-empty subpaths list")
    out = copy.deepcopy(item)
    out["id"] = str(out.get("id") or fallback_id)
    style = dict(DEFAULT_STYLE)
    style.update(out.get("style") or {})
    out["style"] = style
    bbox = subpaths_bbox(out["subpaths"])
    if bbox is None:
        raise ValueError("shape has no usable points")
    out["bbox"] = bbox
    return out


def empty_state(canvas: dict[str, Any], background: str = "#ffffff") -> dict[str, Any]:
    canvas = dict(canvas)
    canvas.setdefault("unit", "canvas_units")
    canvas.setdefault("viewBox", [0.0, 0.0, float(canvas["width"]), float(canvas["height"])])
    canvas.setdefault("background", background)
    return make_document("trajectory_replay", canvas, [], warnings=[])


def _refresh(state: dict[str, Any]) -> dict[str, Any]:
    for l in _all_layers(state):
        if l.get("kind") == "vector":
            l["bbox"] = layer_bbox(l.get("items") or [])
    recompute_document(state)
    return state


def _patch_replaces_shapes(state: dict[str, Any], patches: list[dict[str, Any]]) -> dict[str, Any]:
    if not isinstance(patches, list) or not patches:
        raise ValueError("replace_shapes needs a non-empty patches list")
    changed: list[dict[str, str]] = []
    for p in patches:
        layer_id = p.get("layer_id")
        shape_id = p.get("shape_id")
        layer = _find_layer(state, layer_id)
        if layer is None or layer.get("kind") != "vector":
            raise ValueError(f"vector layer not found: {layer_id!r}")
        found = False
        for i, it in enumerate(layer.get("items") or []):
            if it.get("id") == shape_id:
                new_item = normalize_item(p.get("item") or {}, shape_id)
                new_item["id"] = shape_id
                layer["items"][i] = new_item
                found = True
                break
        if not found:
            raise ValueError(f"shape {shape_id!r} not found in layer {layer_id!r}")
        changed.append({"layer_id": layer_id, "shape_id": shape_id})
    _refresh(state)
    return {"patches": changed}


def apply_action(state: dict[str, Any], action: dict[str, Any]) -> dict[str, Any]:
    """Apply one canonical drawing action to state in place and return a result."""
    if not isinstance(action, dict) or not action.get("op"):
        raise ValueError("action must be an object with op")
    op = action["op"]
    params = action.get("params") or {}

    if op == "add_layer":
        layer_id = str(params.get("layer_id") or params.get("id") or "")
        name = str(params.get("name") or "").strip()
        if not layer_id or not name:
            raise ValueError("add_layer needs layer_id and name")
        if _find_layer(state, layer_id) is not None:
            raise ValueError(f"layer id already exists: {layer_id}")
        kind = params.get("kind", "vector")
        layer: dict[str, Any] = {
            "id": layer_id,
            "name": name,
            "kind": kind,
            "role": params.get("role") or infer_role(name, kind),
            "role_source": "action",
            "visible": bool(params.get("visible", True)),
            "opacity": max(0.0, min(1.0, float(params.get("opacity", 1.0)))),
            "blend": params.get("blend", "normal"),
            "bbox": None,
            "source": {"format": "trajectory_action"},
        }
        if kind == "group":
            layer["children"] = []
            layer["role"] = params.get("role") or "group"
        else:
            layer["items"] = []
        layers = state["layers"]
        z = params.get("z_index")
        if z is None:
            z = len(layers)
        z = max(0, min(len(layers), int(z)))
        layers.insert(z, layer)
        _refresh(state)
        return {"layer_id": layer_id, "z_index": z}

    if op == "draw_paths":
        layer_id = params.get("layer_id")
        layer = _find_layer(state, layer_id)
        if layer is None or layer.get("kind") != "vector":
            raise ValueError(f"vector layer not found for draw_paths: {layer_id!r}")
        items_in = params.get("items")
        if not isinstance(items_in, list) or not items_in:
            raise ValueError("draw_paths needs a non-empty items list")
        existing = {it.get("id") for it in layer.get("items") or []}
        ids: list[str] = []
        for i, raw in enumerate(items_in):
            fallback = f"{layer_id}-s{len(layer['items']) + i:03d}"
            item = normalize_item(raw, fallback)
            if item["id"] in existing:
                raise ValueError(f"duplicate shape id {item['id']!r} in layer {layer_id!r}")
            existing.add(item["id"])
            layer["items"].append(item)
            ids.append(item["id"])
            if isinstance(params.get("roi_canvas"), (list, tuple)):
                item["roi_canvas"] = list(params["roi_canvas"])
        _refresh(state)
        return {"layer_id": layer_id, "shape_ids": ids}

    if op == "replace_shapes":
        return _patch_replaces_shapes(state, params.get("patches") or [])

    if op == "replace_shape":
        return _patch_replaces_shapes(state, [{
            "layer_id": params.get("layer_id"),
            "shape_id": params.get("shape_id"),
            "item": params.get("item") or {},
        }])

    if op == "set_layer_visibility":
        layer = _find_layer(state, params.get("layer_id"))
        if layer is None:
            raise ValueError(f"layer not found: {params.get('layer_id')!r}")
        layer["visible"] = bool(params.get("visible"))
        return {"layer_id": layer["id"], "visible": layer["visible"]}

    if op == "delete_layer":
        layer_id = params.get("layer_id")
        removed = _remove_layer(state, layer_id)
        if removed is None:
            raise ValueError(f"layer not found for delete_layer: {layer_id!r}")
        _refresh(state)
        return {"layer_id": layer_id, "removed": True}

    if op == "reorder_layer":
        layer_id = params.get("layer_id")
        z = int(params.get("z_index"))
        layers = state.get("layers") or []
        idx = next((i for i, l in enumerate(layers) if l.get("id") == layer_id), None)
        if idx is None:
            raise ValueError(f"top-level layer not found for reorder_layer: {layer_id!r}")
        layer = layers.pop(idx)
        z = max(0, min(len(layers), z))
        layers.insert(z, layer)
        return {"layer_id": layer_id, "z_index": z}

    raise ValueError(f"unsupported action op: {op!r}")


def flatten_visible_items(state: dict[str, Any]) -> list[dict[str, Any]]:
    """Flatten visible layers bottom-to-top into drawable items, applying layer opacity."""
    out: list[dict[str, Any]] = []

    def walk(nodes: list[dict], parent_opacity: float) -> None:
        for l in nodes:
            if not l.get("visible", True):
                continue
            op = parent_opacity * float(l.get("opacity", 1.0))
            if l.get("kind") == "vector":
                for it in l.get("items") or []:
                    cp = copy.deepcopy(it)
                    cp["style"] = dict(cp.get("style") or {})
                    cp["style"]["opacity"] = round(float(cp["style"].get("opacity", 1.0)) * op, 4)
                    out.append(cp)
            elif l.get("kind") == "group":
                walk(l.get("children") or [], op)
    walk(state.get("layers") or [], 1.0)
    return out


def render_state_png(state: dict[str, Any], max_side: int = 512) -> bytes:
    items = flatten_visible_items(state)
    bg = state.get("canvas", {}).get("background", "#ffffff")
    svg = shapes_to_svg(items, state["canvas"], background=bg).encode("utf-8")
    ok, msg, data, _size = render_svg_bytes(svg, max_side=max_side, background=None)
    if not ok or data is None:
        raise ValueError(f"could not render trajectory state: {msg}")
    return data


def _json_bytes(obj: Any) -> bytes:
    return json.dumps(obj, ensure_ascii=False, indent=1).encode("utf-8")


def default_evaluation() -> dict[str, Any]:
    return {
        "rubric_version": SCHEMA_VERSION,
        "evaluator": "not_evaluated",
        "human_reviewed": False,
        "metrics": {m: {"score": None, "method": "not_evaluated"} for m in EVALUATION_METRICS},
    }


def ensure_evaluation(raw: Optional[dict[str, Any]]) -> dict[str, Any]:
    out = default_evaluation()
    if isinstance(raw, dict):
        out.update(copy.deepcopy(raw))
        metrics = out.get("metrics")
        if not isinstance(metrics, dict):
            metrics = {}
        for m in EVALUATION_METRICS:
            if m not in metrics or not isinstance(metrics[m], dict):
                metrics[m] = {"score": None, "method": "not_evaluated"}
            elif "score" not in metrics[m]:
                metrics[m] = dict(metrics[m], score=None)
        out["metrics"] = metrics
    if not isinstance(out.get("human_reviewed"), bool):
        out["human_reviewed"] = False
    out.setdefault("rubric_version", SCHEMA_VERSION)
    out.setdefault("evaluator", "not_evaluated")
    return out


def _initial_state_from_script(raw: Any) -> dict[str, Any]:
    if raw is None:
        raw = {"canvas": {"width": 1024, "height": 1024, "unit": "px", "background": "#ffffff"},
               "layers": []}
    if not isinstance(raw, dict) or not isinstance(raw.get("canvas"), dict):
        raise ValueError("initial_state must be an object with canvas")
    canvas_raw = raw["canvas"]
    if "width" not in canvas_raw or "height" not in canvas_raw:
        raise ValueError("initial_state.canvas needs width and height")
    canvas = dict(canvas_raw)
    canvas.setdefault("unit", "px")
    canvas.setdefault("viewBox", [0.0, 0.0, float(canvas["width"]), float(canvas["height"])])
    canvas.setdefault("background", "#ffffff")
    layers = copy.deepcopy(raw.get("layers") or [])
    state = make_document("trajectory_replay", canvas, layers,
                          warnings=list(raw.get("warnings") or []))
    errs = validate_canonical(state)
    if errs:
        raise ValueError("initial_state invalid: " + "; ".join(errs))
    return state


def build_trajectory_from_script(script: dict[str, Any], max_side: int = 512,
                                 store_state_snapshots: bool = True) -> TrajectoryIngest:
    """Replay a source-agnostic trajectory script into a complete observation log.

    The script is *not* trusted to claim human origin: source_class + per-step
    action_source are checked and mapped to honesty flags.
    """
    if not isinstance(script, dict):
        raise ValueError("trajectory script must be an object")
    source_class = script.get("source_class")
    if source_class not in SCRIPT_SOURCE_CLASSES:
        raise ValueError(f"trajectory source_class must be one of {SCRIPT_SOURCE_CLASSES}")
    trajectory_type = TRAJECTORY_TYPE_BY_SOURCE[source_class]
    expected_action_source = {"drawing_demonstration": "observed",
                              "synthetic_demonstration": "synthetic",
                              "user_interaction": "user"}[source_class]
    task_raw = script.get("task")
    if not isinstance(task_raw, dict):
        raise ValueError("trajectory needs task object")
    instruction = str(task_raw.get("instruction") or "").strip()
    if not instruction:
        raise ValueError("trajectory task.instruction must be non-empty")
    intent_source = task_raw.get("intent_source", "")
    if intent_source not in INTENT_SOURCES or intent_source == "missing":
        raise ValueError("trajectory needs an explicit non-missing task.intent_source")
    task = {
        "domain": task_raw.get("domain", "character_art"),
        "instruction": instruction,
        "intent_source": intent_source,
        "constraints": dict(task_raw.get("constraints") or {}),
        "references": list(task_raw.get("references") or []),
    }
    raw_steps = script.get("steps")
    if not isinstance(raw_steps, list) or not raw_steps:
        raise ValueError("trajectory needs a non-empty steps list")

    state = _initial_state_from_script(script.get("initial_state"))
    warnings: list[str] = list(script.get("warnings") or [])
    notes: list[str] = list(script.get("notes") or [])
    files: dict[str, bytes] = {}

    def snapshot(prefix: str, index: int, max_png_side: int) -> dict[str, Any]:
        png = render_state_png(state, max_side=max_png_side)
        render_rel = f"renders/{prefix}-{index:03d}.png"
        files[render_rel] = png
        obs: dict[str, Any] = {"render": render_rel}
        if store_state_snapshots:
            st_rel = f"states/{prefix}-{index:03d}.json"
            files[st_rel] = _json_bytes(state)
            obs["state"] = st_rel
        return obs

    initial_obs = snapshot("step", 0, max_side)
    steps_out: list[dict[str, Any]] = []
    corrections: list[dict[str, Any]] = []

    for i, raw in enumerate(raw_steps):
        if not isinstance(raw, dict):
            raise ValueError(f"step {i} is not an object")
        phase = raw.get("phase")
        if phase not in PHASES:
            raise ValueError(f"step {i} phase invalid: {phase!r}")
        intention = str(raw.get("intention") or "").strip()
        if not intention:
            raise ValueError(f"step {i} needs intention")
        action_source = raw.get("action_source")
        if action_source not in ACTION_SOURCES:
            raise ValueError(f"step {i} action_source invalid: {action_source!r}")
        if action_source != expected_action_source:
            raise ValueError(
                f"step {i} action_source {action_source!r} contradicts source_class {source_class!r}; "
                f"expected {expected_action_source!r}")
        action = raw.get("action")
        if not isinstance(action, dict):
            raise ValueError(f"step {i} needs action object")
        apply_action(state, action)
        obs = snapshot("step", i + 1, max_side)
        step_out: dict[str, Any] = {
            "index": i,
            "phase": phase,
            "intention": intention,
            "action_source": action_source,
            "action": copy.deepcopy(action),
            "observation": obs,
        }
        corr = raw.get("correction")
        if phase == "correction" and not isinstance(corr, dict):
            raise ValueError(f"step {i} has phase correction but no correction metadata")
        if isinstance(corr, dict):
            accepted = corr.get("accepted")
            if accepted is not None and not isinstance(accepted, bool):
                raise ValueError(f"step {i} correction.accepted must be bool or null")
            c = {
                "step_index": i,
                "target_step_index": corr.get("target_step_index"),
                "source_step_index": corr.get("source_step_index"),
                "reason": str(corr.get("reason") or "unspecified correction"),
                "applied": bool(corr.get("applied", True)),
                "accepted": accepted,
                "accepted_source": corr.get("accepted_source") or ("human" if accepted is not None else "not_human_rated"),
            }
            corrections.append(c)
            step_out["correction"] = copy.deepcopy(c)
        steps_out.append(step_out)

    # Final canonical document is the final visible state (recomputed/hashes later by packaging).
    final_doc = copy.deepcopy(state)
    final_doc["source_format"] = "trajectory_replay"
    final_doc["warnings"] = sorted(set(final_doc.get("warnings") or []) | set(warnings))
    final_doc = recompute_document(final_doc)
    errs = validate_canonical(final_doc)
    if errs:
        raise ValueError("final trajectory state invalid: " + "; ".join(errs))

    final_render = f"renders/step-{len(steps_out):03d}.png"
    final_state = {"render": final_render, "canonical": "canonical.json"}
    if store_state_snapshots:
        final_state["state"] = f"states/step-{len(steps_out):03d}.json"

    eval_raw = script.get("evaluation")
    evaluation = ensure_evaluation(eval_raw)
    if not eval_raw:
        notes.append("No evaluation supplied; all metric scores are null (not_evaluated).")
    elif not evaluation.get("human_reviewed"):
        notes.append("Evaluation supplied by script/generator; human_reviewed=false. Do not treat as human ground truth.")

    intention = str(script.get("intention") or instruction).strip()
    ops: dict[str, int] = {}
    phases: dict[str, int] = {}
    for s in steps_out:
        op = s["action"].get("op", "?")
        ops[op] = ops.get(op, 0) + 1
        phases[s["phase"]] = phases.get(s["phase"], 0) + 1
    stats_extra = {
        "steps": len(steps_out),
        "corrections": len(corrections),
        "initial_observations": 1,
        "renders": len(steps_out) + 1,
        "actions_by_op": ops,
        "phases": phases,
        "has_snapshots": bool(store_state_snapshots),
    }
    files["script.json"] = _json_bytes(script)
    return TrajectoryIngest(
        final_doc=final_doc,
        files=files,
        source_class=source_class,
        asset_type=str(script.get("asset_type") or "drawing_trajectory"),
        task=task,
        initial_observation=initial_obs,
        steps=steps_out,
        corrections=corrections,
        final_state=final_state,
        evaluation=evaluation,
        intention=intention,
        split_group=str(script.get("split_group") or ""),
        notes=notes,
        warnings=warnings,
        stats_extra=stats_extra,
    )


def ingest_trajectory_script_bytes(script_bytes: bytes, max_side: int = 512) -> TrajectoryIngest:
    try:
        script = json.loads(script_bytes.decode("utf-8"))
    except Exception as exc:
        raise ValueError(f"trajectory script is not valid UTF-8 JSON: {exc}") from exc
    return build_trajectory_from_script(script, max_side=max_side)


def trajectory_capability_targets(ingest: TrajectoryIngest) -> list[str]:
    return capability_targets_for("drawing_trajectory", ingest.source_class, ingest.corrections)
