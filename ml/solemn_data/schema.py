"""Data rights, provenance and v0.2 experience validation.

No licence guessing: unknown / non-commercial / share-alike stay closed.
Static art and observed trajectories are separate kinds and honesty flags.
"""

from __future__ import annotations

from typing import Any

from . import SCHEMA_VERSION
from .taxonomy import (ACTION_SOURCES, CAPABILITIES, DATASET_LANES, EVALUATION_METRICS,
                       SOURCE_CLASSES, TRAJECTORY_TYPES, lane_for_kind)

RIGHTS_BASIS = (
    "owned",              # created in-house / commissioned with written rights
    "public_domain",
    "cc0",
    "cc_by",
    "permissive_license", # e.g. MIT/Apache/CC-BY-compatible asset licence
    "cc_by_sa",           # share-alike: needs legal review before commercial training
    "noncommercial",      # research/eval only
    "unknown",
)

COMMERCIAL_OK = {"owned", "public_domain", "cc0", "cc_by", "permissive_license"}
KINDS = ("visual_asset", "drawing_trajectory", "instruction_record")


def commercial_training_use(provenance: dict[str, Any]) -> bool:
    basis = provenance.get("rights_basis")
    if basis not in RIGHTS_BASIS:
        return False
    if basis == "cc_by":
        return bool(provenance.get("attribution") or provenance.get("author"))
    if basis == "permissive_license":
        return bool(provenance.get("license_name"))
    return basis in COMMERCIAL_OK


def provenance_template(**kw: Any) -> dict[str, Any]:
    p = {
        "source_type": kw.get("source_type", "unknown"),
        "source_name": kw.get("source_name", ""),
        "source_url": kw.get("source_url", ""),
        "source_path": kw.get("source_path", ""),
        "author": kw.get("author", ""),
        "attribution": kw.get("attribution", ""),
        "license_name": kw.get("license_name", ""),
        "license_url": kw.get("license_url", ""),
        "rights_basis": kw.get("rights_basis", "unknown"),
        "rights_notes": kw.get("rights_notes", ""),
        "retrieved_at": kw.get("retrieved_at", ""),
        "consent_documented": bool(kw.get("consent_documented", False)),
        "source_sha256": kw.get("source_sha256", ""),
        "source_bytes": int(kw.get("source_bytes", 0)),
    }
    p["commercial_training_use"] = commercial_training_use(p)
    return p


def validate_provenance(p: dict[str, Any], errors: list[str]) -> None:
    if not isinstance(p, dict):
        errors.append("provenance must be an object")
        return
    basis = p.get("rights_basis")
    if basis not in RIGHTS_BASIS:
        errors.append(f"provenance.rights_basis must be one of {RIGHTS_BASIS}, got {basis!r}")
    expected = commercial_training_use(p)
    if p.get("commercial_training_use") != expected:
        errors.append("provenance.commercial_training_use is inconsistent with rights_basis")
    if expected and basis != "owned":
        if not p.get("source_url") and not p.get("source_name"):
            errors.append("commercial provenance needs source_url or source_name for attribution")


def _validate_evaluation(evaluation: dict[str, Any], errors: list[str], trajectory_type: str) -> None:
    if not isinstance(evaluation, dict):
        errors.append("trajectory.evaluation must be an object")
        return
    if trajectory_type in ("synthetic_process", "observed_process", "user_process"):
        metrics = evaluation.get("metrics")
        if not isinstance(metrics, dict):
            errors.append("trajectory.evaluation.metrics must be an object")
            return
        for m in EVALUATION_METRICS:
            if m not in metrics:
                errors.append(f"trajectory.evaluation.metrics.{m} missing")
            elif not isinstance(metrics[m], dict):
                errors.append(f"trajectory.evaluation.metrics.{m} must be an object")
            elif "score" not in metrics[m]:
                errors.append(f"trajectory.evaluation.metrics.{m}.score missing (may be null)")
        if not evaluation.get("rubric_version"):
            errors.append("trajectory.evaluation.rubric_version missing")


def _validate_step(step: dict[str, Any], index: int, expected_source: str | None, errors: list[str]) -> None:
    p = f"trajectory.steps[{index}]"
    if not isinstance(step, dict):
        errors.append(f"{p} is not an object")
        return
    if step.get("index") != index:
        errors.append(f"{p}.index must be {index}")
    for k in ("phase", "intention", "action", "action_source", "observation"):
        if k not in step:
            errors.append(f"{p}.{k} missing")
    if not isinstance(step.get("action"), dict) or not step["action"].get("op"):
        errors.append(f"{p}.action needs op")
    src = step.get("action_source")
    if src not in ACTION_SOURCES:
        errors.append(f"{p}.action_source invalid: {src!r}")
    elif expected_source and src != expected_source:
        errors.append(f"{p}.action_source must be {expected_source!r} for this source_class, got {src!r}")
    obs = step.get("observation")
    if not isinstance(obs, dict) or not obs.get("render"):
        errors.append(f"{p}.observation.render missing")


def validate_episode(ep: dict[str, Any]) -> list[str]:
    errors: list[str] = []
    if not isinstance(ep, dict):
        return ["episode is not an object"]
    if ep.get("schema_version") != SCHEMA_VERSION:
        errors.append(f"schema_version must be {SCHEMA_VERSION!r}")
    for key in ("episode_id", "kind", "created_at", "provenance", "source", "task",
                "source_class", "dataset_lane", "capability_targets", "trajectory",
                "artifacts", "stats", "training_gates"):
        if key not in ep:
            errors.append(f"missing key: {key}")
    kind = ep.get("kind")
    if kind not in KINDS:
        errors.append(f"kind must be one of {KINDS}")
    source_class = ep.get("source_class")
    if source_class not in SOURCE_CLASSES:
        errors.append(f"source_class must be one of {SOURCE_CLASSES}")
    lane = ep.get("dataset_lane")
    if lane not in DATASET_LANES:
        errors.append(f"dataset_lane must be one of {DATASET_LANES}")
    if kind in KINDS and lane != lane_for_kind(kind):
        errors.append(f"dataset_lane {lane!r} is inconsistent with kind {kind!r}")
    caps = ep.get("capability_targets")
    if not isinstance(caps, list) or any(c not in CAPABILITIES for c in caps):
        errors.append(f"capability_targets must be a list drawn from {CAPABILITIES}")

    validate_provenance(ep.get("provenance", {}), errors)
    art = ep.get("artifacts") or {}
    task = ep.get("task") or {}
    trav = ep.get("trajectory")
    if not isinstance(trav, dict):
        errors.append("trajectory must be an object")
        trav = {}

    for flag in ("type", "has_human_process_actions", "has_synthetic_process_actions",
                 "has_static_structure", "has_temporal_observation", "steps", "corrections",
                 "evaluation"):
        if flag not in trav:
            errors.append(f"trajectory.{flag} missing")
    ttype = trav.get("type")
    if ttype not in TRAJECTORY_TYPES:
        errors.append(f"trajectory.type must be one of {TRAJECTORY_TYPES}")
    for flag in ("has_human_process_actions", "has_synthetic_process_actions",
                 "has_static_structure", "has_temporal_observation"):
        if flag in trav and not isinstance(trav[flag], bool):
            errors.append(f"trajectory.{flag} must be boolean")

    # Honesty invariants tying kind/source to trajectory type and flags.
    expected_by_kind_source = {
        ("visual_asset", "existing_artwork"): "static_only",
        ("drawing_trajectory", "drawing_demonstration"): "observed_process",
        ("drawing_trajectory", "synthetic_demonstration"): "synthetic_process",
        ("drawing_trajectory", "user_interaction"): "user_process",
        ("instruction_record", "existing_artwork"): "instruction_only",
    }
    expected_type = expected_by_kind_source.get((kind, source_class))
    if expected_type and ttype != expected_type:
        errors.append(f"trajectory.type {ttype!r} inconsistent with kind/source; expected {expected_type!r}")
    if expected_type is None and kind in KINDS:
        errors.append(f"unsupported kind/source_class pair: {kind!r}/{source_class!r}")

    if ttype == "synthetic_process":
        if trav.get("has_human_process_actions") is not False:
            errors.append("synthetic trajectories must have has_human_process_actions=false")
        if trav.get("has_synthetic_process_actions") is not True:
            errors.append("synthetic trajectories must have has_synthetic_process_actions=true")
    elif ttype in ("observed_process", "user_process"):
        if trav.get("has_human_process_actions") is not True:
            errors.append("observed/user trajectories must have has_human_process_actions=true")
        if trav.get("has_synthetic_process_actions") is not False:
            errors.append("observed/user trajectories must have has_synthetic_process_actions=false")
    elif ttype in ("static_only", "instruction_only"):
        if trav.get("has_human_process_actions") is not False:
            errors.append("static/instruction records must have has_human_process_actions=false")
        if trav.get("has_synthetic_process_actions") is not False:
            errors.append("static/instruction records must have has_synthetic_process_actions=false")
    if ttype in ("observed_process", "synthetic_process", "user_process"):
        if trav.get("has_temporal_observation") is not True:
            errors.append("process trajectories must have has_temporal_observation=true")
        if trav.get("has_static_structure") is not True:
            errors.append("process trajectories must have has_static_structure=true")
    else:
        if trav.get("has_temporal_observation") is not False:
            errors.append(f"{ttype} must have has_temporal_observation=false")

    steps = trav.get("steps")
    corrections = trav.get("corrections")
    if not isinstance(steps, list):
        errors.append("trajectory.steps must be a list")
        steps = []
    if not isinstance(corrections, list):
        errors.append("trajectory.corrections must be a list")
        corrections = []
    _validate_evaluation(trav.get("evaluation") or {}, errors, ttype or "")

    if kind == "drawing_trajectory":
        if not art.get("canonical"):
            errors.append("drawing_trajectory needs artifacts.canonical")
        if not steps:
            errors.append("drawing_trajectory needs at least one step")
        if not isinstance(task.get("instruction"), str) or not task.get("instruction", "").strip():
            errors.append("drawing_trajectory needs a non-empty task.instruction")
        if task.get("intent_source") == "missing":
            errors.append("drawing_trajectory cannot have task.intent_source=missing")
        init = trav.get("initial_observation")
        if not isinstance(init, dict) or not init.get("render"):
            errors.append("trajectory.initial_observation.render missing")
        fs = trav.get("final_state")
        if not isinstance(fs, dict) or not fs.get("render") or not fs.get("canonical"):
            errors.append("trajectory.final_state needs render + canonical")
        expected_action_source = {
            "drawing_demonstration": "observed",
            "synthetic_demonstration": "synthetic",
            "user_interaction": "user",
        }.get(str(source_class))
        for i, step in enumerate(steps):
            _validate_step(step, i, expected_action_source, errors)
        if expected_action_source:
            for c in corrections:
                if not isinstance(c, dict):
                    errors.append("corrections entries must be objects")
                    continue
                for k in ("step_index", "reason", "applied"):
                    if k not in c:
                        errors.append(f"correction missing {k}")
        for k in ("layers", "shape_count", "segment_count"):
            if k not in (ep.get("stats") or {}):
                errors.append(f"stats.{k} missing")
    elif kind == "visual_asset":
        if not art.get("canonical"):
            errors.append("visual_asset needs artifacts.canonical")
        if not isinstance(trav.get("initial_observation"), dict) or not trav["initial_observation"].get("render"):
            errors.append("visual_asset needs trajectory.initial_observation.render")
        fs = trav.get("final_state")
        if not isinstance(fs, dict) or not fs.get("render") or not fs.get("canonical"):
            errors.append("visual_asset needs trajectory.final_state render + canonical")
        if steps:
            errors.append("visual_asset must have no process steps; use drawing_trajectory")
        for k in ("layers", "shape_count", "segment_count"):
            if k not in (ep.get("stats") or {}):
                errors.append(f"stats.{k} missing")
    elif kind == "instruction_record":
        if not art.get("pages_index"):
            errors.append("instruction_record needs artifacts.pages_index")
        if steps:
            errors.append("instruction_record must have no action steps")

    gates = ep.get("training_gates") or {}
    expected = commercial_training_use(ep.get("provenance", {}))
    if gates.get("commercial_training_use") != expected:
        errors.append("training_gates.commercial_training_use inconsistent")
    expected_observed = ttype in ("observed_process", "user_process")
    if gates.get("has_observed_trajectory") != expected_observed:
        errors.append("training_gates.has_observed_trajectory inconsistent with trajectory.type")
    for flag, val in (
        ("has_human_process_actions", trav.get("has_human_process_actions")),
        ("has_synthetic_process_actions", trav.get("has_synthetic_process_actions")),
    ):
        if gates.get(flag) != val:
            errors.append(f"training_gates.{flag} inconsistent with trajectory")
    return errors


def validate_canonical(doc: dict[str, Any]) -> list[str]:
    errors: list[str] = []
    if doc.get("schema_version") != SCHEMA_VERSION:
        errors.append("schema_version mismatch")
    if doc.get("kind") != "canonical_art":
        errors.append("kind must be canonical_art")
    canvas = doc.get("canvas") or {}
    for k in ("width", "height"):
        if not isinstance(canvas.get(k), (int, float)) or canvas.get(k, 0) <= 0:
            errors.append(f"canvas.{k} must be positive number")
    layers = doc.get("layers")
    if not isinstance(layers, list):
        errors.append("layers must be a list")
        return errors

    def walk(nodes: list[dict]) -> None:
        ids = set()
        for n in nodes:
            for k in ("id", "name", "kind", "role", "visible", "opacity"):
                if k not in n:
                    errors.append(f"layer missing {k}")
            nid = n.get("id")
            if nid in ids:
                errors.append(f"duplicate layer id in sibling list: {nid}")
            ids.add(nid)
            if n.get("kind") == "group":
                walk(n.get("children") or [])
            elif n.get("kind") == "vector":
                seen = set()
                for it in n.get("items") or []:
                    if "subpaths" not in it:
                        errors.append(f"shape in {nid} missing subpaths")
                    sid = it.get("id")
                    if sid in seen:
                        errors.append(f"duplicate shape id {sid!r} in layer {nid}")
                    seen.add(sid)
            if not isinstance(n.get("role"), str) or not n.get("role"):
                errors.append(f"layer {nid} has invalid role")
    walk(layers)
    return errors
