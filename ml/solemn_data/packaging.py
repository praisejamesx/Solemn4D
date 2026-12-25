"""Package static art, instruction PDFs and replayed trajectories (v0.2).

Every episode is self-describing: source class, dataset lane, task, provenance,
trajectory honesty flags, observations, evaluation and training gates. Static
art is packaged as a visual asset (no process steps). Synthetic and observed
trajectories keep their action-source labels separately.
"""

from __future__ import annotations

import hashlib
import json
from datetime import datetime, timezone
from pathlib import Path
from typing import Any, Optional

from . import SCHEMA_VERSION
from .canonical import derive_parts, iter_layers
from .experience import TrajectoryIngest, trajectory_capability_targets
from .ingest_common import ArtIngest
from .ingest_pdf import extract_pdf_pages
from .schema import (provenance_template, validate_canonical, validate_episode)
from .taxonomy import TRAJECTORY_TYPE_BY_SOURCE, lane_for_kind


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def utc_now() -> str:
    return datetime.now(timezone.utc).replace(microsecond=0).isoformat().replace("+00:00", "Z")


def _write_json(path: Path, obj: Any) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(obj, ensure_ascii=False, indent=1), encoding="utf-8")


def _normalise_task(task: Optional[dict[str, Any]], default_domain: str = "character_art") -> dict[str, Any]:
    t = dict(task or {})
    if "instruction" not in t and "intent" in t:
        t["instruction"] = t.pop("intent")
    instruction = str(t.get("instruction") or "").strip()
    t["domain"] = t.get("domain") or default_domain
    t["instruction"] = instruction
    if "intent_source" not in t:
        t["intent_source"] = "missing" if not instruction else "provided_by_operator"
    t.setdefault("constraints", {})
    t.setdefault("references", [])
    return t


def _update_manifest(out_root: Path, entry: dict[str, Any]) -> None:
    manifest = out_root / "manifest.jsonl"
    lines: list[dict[str, Any]] = []
    if manifest.exists():
        for raw in manifest.read_text(encoding="utf-8").splitlines():
            if not raw.strip():
                continue
            try:
                obj = json.loads(raw)
                if obj.get("episode_id") != entry["episode_id"]:
                    lines.append(obj)
            except Exception:
                continue
    lines.append(entry)
    lines.sort(key=lambda o: o.get("episode_id", ""))
    manifest.write_text("".join(json.dumps(o, ensure_ascii=False) + "\n" for o in lines), encoding="utf-8")


def _manifest_row(episode: dict[str, Any]) -> dict[str, Any]:
    art = episode.get("artifacts") or {}
    st = episode.get("stats") or {}
    trav = episode.get("trajectory") or {}
    gates = episode.get("training_gates") or {}
    return {
        "episode_id": episode["episode_id"],
        "kind": episode.get("kind"),
        "source_class": episode.get("source_class"),
        "dataset_lane": episode.get("dataset_lane"),
        "asset_type": episode.get("asset_type", ""),
        "trajectory_type": trav.get("type"),
        "capability_targets": list(episode.get("capability_targets") or []),
        "source_format": (episode.get("source") or {}).get("format", ""),
        "rights_basis": (episode.get("provenance") or {}).get("rights_basis", "unknown"),
        "commercial_training_use": bool(gates.get("commercial_training_use")),
        "has_observed_trajectory": bool(gates.get("has_observed_trajectory")),
        "has_human_process_actions": bool(trav.get("has_human_process_actions")),
        "has_synthetic_process_actions": bool(trav.get("has_synthetic_process_actions")),
        "steps": int(st.get("steps", 0) or 0),
        "corrections": int(st.get("corrections", 0) or 0),
        "observations": int(st.get("observations", 0) or 0),
        "layers": int(st.get("layers", 0) or 0),
        "vector_layers": int(st.get("vector_layers", 0) or 0),
        "shape_count": int(st.get("shape_count", 0) or 0),
        "segment_count": int(st.get("segment_count", 0) or 0),
        "derived_parts": int(st.get("derived_parts", 0) or 0),
        "created_at": episode.get("created_at", ""),
        "path": episode["episode_id"],
        "episode_sha256": "",
    }


def _prepare_package_dir(out_root: Path, eid: str, force: bool) -> Path:
    pkg = out_root / eid
    if pkg.exists():
        if not force:
            raise FileExistsError(f"package already exists: {pkg} (use --force to replace)")
        import shutil
        shutil.rmtree(pkg)
    (pkg / "assets").mkdir(parents=True, exist_ok=True)
    return pkg


def _write_assets(pkg: Path, files: dict[str, bytes]) -> dict[str, str]:
    file_manifest: dict[str, str] = {}
    for rel, data in sorted(files.items()):
        rel_safe = rel.replace("\\", "/").lstrip("/")
        if ".." in rel_safe.split("/"):
            raise ValueError(f"unsafe asset path: {rel}")
        out_path = pkg / "assets" / rel_safe
        out_path.parent.mkdir(parents=True, exist_ok=True)
        out_path.write_bytes(data)
        file_manifest["assets/" + rel_safe] = sha256_bytes(data)
    return file_manifest


def _write_parts_if_any(pkg: Path, doc: dict[str, Any], file_manifest: dict[str, str],
                        note: str) -> tuple[str | None, list[dict[str, Any]]]:
    parts = derive_parts(doc) if any(l.get("kind") == "vector" and l.get("items")
                                     for l in iter_layers(doc["layers"])) else []
    parts_rel: str | None = None
    if parts:
        parts_path = pkg / "derived" / "parts.json"
        _write_json(parts_path, {
            "schema_version": SCHEMA_VERSION,
            "note": note,
            "parts": parts,
        })
        parts_rel = "derived/parts.json"
        file_manifest[parts_rel] = sha256_file(parts_path)
    return parts_rel, parts


def _finish_episode(pkg: Path, out_root: Path, episode: dict[str, Any]) -> Path:
    ep_errors = validate_episode(episode)
    if ep_errors:
        raise ValueError("episode failed validation: " + "; ".join(ep_errors))
    _write_json(pkg / "episode.json", episode)
    row = _manifest_row(episode)
    row["episode_sha256"] = sha256_file(pkg / "episode.json")
    _update_manifest(out_root, row)
    return pkg


def write_art_package(ingest: ArtIngest, out_root: Path, episode_prefix: str,
                      source_filename: str, source_bytes: bytes, provenance: dict[str, Any],
                      task: Optional[dict[str, Any]] = None, force: bool = False,
                      source_class: str = "existing_artwork") -> Path:
    """Package static artwork as visual knowledge (never as a process trajectory)."""
    if source_class != "existing_artwork":
        raise ValueError("static art ingestion currently supports source_class=existing_artwork only")
    out_root = Path(out_root)
    out_root.mkdir(parents=True, exist_ok=True)
    src_hash = sha256_bytes(source_bytes)
    eid = f"{episode_prefix}_{src_hash[:12]}"
    doc = ingest.doc
    doc_errors = validate_canonical(doc)
    if doc_errors:
        raise ValueError("canonical document failed validation: " + "; ".join(doc_errors))
    pkg = _prepare_package_dir(out_root, eid, force)

    file_manifest = _write_assets(pkg, ingest.files)
    canonical_path = pkg / "canonical.json"
    _write_json(canonical_path, doc)
    canonical_hash = sha256_file(canonical_path)

    parts_rel, parts = _write_parts_if_any(
        pkg, doc, file_manifest,
        "ROI-normalised vector parts derived from static layers. `instruction` is empty in derived "
        "parts; attach task text during curation. These are visual-knowledge structure examples, "
        "not observed drawing actions.",
    )

    prov = provenance_template(**{k: v for k, v in provenance.items() if k != "commercial_training_use"})
    prov["source_sha256"] = src_hash
    prov["source_bytes"] = len(source_bytes)
    prov["source_path"] = prov.get("source_path") or source_filename
    commercial = bool(prov["commercial_training_use"])

    final_rel = "assets/final.png" if "final.png" in ingest.files else None
    if final_rel is None:
        raise ValueError("art ingest has no final.png render; visual assets require a final render")
    final_hash = file_manifest.get(final_rel)
    task_obj = _normalise_task(task)
    ds = doc["stats"]
    kind = "visual_asset"
    episode: dict[str, Any] = {
        "schema_version": SCHEMA_VERSION,
        "kind": kind,
        "episode_id": eid,
        "created_at": utc_now(),
        "source_class": "existing_artwork",
        "dataset_lane": lane_for_kind(kind),
        "asset_type": f"{ingest.doc.get('source_format')}_static_artwork",
        "provenance": prov,
        "source": {"format": ingest.doc.get("source_format"), "filename": source_filename,
                   "sha256": src_hash, "bytes": len(source_bytes)},
        "task": task_obj,
        "capability_targets": ["visual_understanding"],
        "trajectory": {
            "type": "static_only",
            "has_human_process_actions": False,
            "has_synthetic_process_actions": False,
            "has_static_structure": True,
            "has_temporal_observation": False,
            "intention": "",
            "initial_observation": {"render": final_rel},
            "steps": [],
            "corrections": [],
            "final_state": {"render": final_rel, "canonical": "canonical.json"},
            "evaluation": {"rubric_version": SCHEMA_VERSION, "evaluator": "none",
                           "human_reviewed": False, "metrics": {}},
            "note": "Layer/stroke structure and final visual state only. The source format stores no "
                    "undo/redo or per-stroke history. Do not use this record as an imitation-learning "
                    "trajectory; use it for visual knowledge, structure/style learning or derived parts.",
        },
        "artifacts": {
            "canonical": "canonical.json",
            "canonical_sha256": canonical_hash,
            "final_render": final_rel,
            "final_sha256": final_hash,
            "derived_parts": parts_rel,
            "files": file_manifest,
        },
        "stats": {
            "layers": ds.get("layer_count", 0),
            "vector_layers": ds.get("vector_layers", 0),
            "shape_count": ds.get("shape_count", 0),
            "subpath_count": ds.get("subpath_count", 0),
            "segment_count": ds.get("segment_count", 0),
            "anchor_count": ds.get("anchor_count", 0),
            "rough_vector_tokens": ds.get("rough_vector_tokens", 0),
            "derived_parts": len(parts),
            "layers_by_kind": ds.get("layers_by_kind", {}),
            "layers_by_role": ds.get("layers_by_role", {}),
            "steps": 0,
            "corrections": 0,
            "observations": 1,
            "warning_count": len(doc.get("warnings") or []),
        },
        "training_gates": {
            "commercial_training_use": commercial,
            "is_static_structure_only": True,
            "is_instruction_only": False,
            "has_observed_trajectory": False,
            "has_human_process_actions": False,
            "has_synthetic_process_actions": False,
            "needs_instruction_annotation": not bool(task_obj.get("instruction")),
            "needs_human_review": True,
            "human_reviewed": False,
            "split_group": src_hash[:12],
        },
        "ingest_notes": list(ingest.notes),
        "ingestion_warnings": list(doc.get("warnings") or []),
    }
    return _finish_episode(pkg, out_root, episode)


def write_instruction_package(pdf_path: Path, out_root: Path, provenance: dict[str, Any],
                              max_pages: int = 30, force: bool = False) -> Path:
    pdf_path = Path(pdf_path)
    out_root = Path(out_root)
    out_root.mkdir(parents=True, exist_ok=True)
    data = pdf_path.read_bytes()
    src_hash = sha256_bytes(data)
    eid = f"pdf_{src_hash[:12]}"
    pages, files, warnings = extract_pdf_pages(pdf_path, max_pages=max_pages)
    pkg = _prepare_package_dir(out_root, eid, force)
    file_manifest = _write_assets(pkg, files)
    pages_index = pkg / "pages.json"
    _write_json(pages_index, {
        "schema_version": SCHEMA_VERSION,
        "note": "Instruction/knowledge pages (tutorials/books). Not stroke trajectories; do not treat as action logs.",
        "page_count_ingested": len(pages),
        "pages": pages,
    })
    file_manifest["pages.json"] = sha256_file(pages_index)
    prov = provenance_template(**{k: v for k, v in provenance.items() if k != "commercial_training_use"})
    prov["source_sha256"] = src_hash
    prov["source_bytes"] = len(data)
    prov["source_path"] = prov.get("source_path") or str(pdf_path.name)
    total_chars = sum(p["char_count"] for p in pages)
    episode: dict[str, Any] = {
        "schema_version": SCHEMA_VERSION,
        "kind": "instruction_record",
        "episode_id": eid,
        "created_at": utc_now(),
        "source_class": "existing_artwork",
        "dataset_lane": lane_for_kind("instruction_record"),
        "asset_type": "instruction_document",
        "provenance": prov,
        "source": {"format": "pdf", "filename": pdf_path.name, "sha256": src_hash, "bytes": len(data)},
        "task": {"domain": "instruction_knowledge", "instruction": "", "intent_source": "missing",
                 "constraints": {}, "references": [],
                 "note": "Auxiliary instruction/rubric material (tutorial/book), not a trajectory."},
        "capability_targets": [],
        "trajectory": {
            "type": "instruction_only",
            "has_human_process_actions": False,
            "has_synthetic_process_actions": False,
            "has_static_structure": False,
            "has_temporal_observation": False,
            "intention": "",
            "initial_observation": {"pages_index": "pages.json"},
            "steps": [],
            "corrections": [],
            "final_state": {"pages_index": "pages.json"},
            "evaluation": {"rubric_version": SCHEMA_VERSION, "evaluator": "none",
                           "human_reviewed": False, "metrics": {}},
            "note": "PDF pages carry prose/figures. Any step-by-step procedure must be extracted and "
                    "verified by a human; never fabricate observable stroke history.",
        },
        "artifacts": {
            "pages_index": "pages.json",
            "pages_index_sha256": sha256_file(pages_index),
            "files": file_manifest,
        },
        "stats": {
            "pages": len(pages),
            "pages_with_text": sum(1 for p in pages if p["char_count"] > 0),
            "total_chars": total_chars,
            "embedded_images": sum(p["embedded_image_count"] for p in pages),
            "steps": 0,
            "corrections": 0,
            "observations": 0,
            "warning_count": len(warnings),
        },
        "training_gates": {
            "commercial_training_use": bool(prov["commercial_training_use"]),
            "instruction_only": True,
            "is_static_structure_only": False,
            "is_instruction_only": True,
            "has_observed_trajectory": False,
            "has_human_process_actions": False,
            "has_synthetic_process_actions": False,
            "needs_instruction_annotation": True,
            "needs_human_review": True,
            "human_reviewed": False,
            "split_group": src_hash[:12],
        },
        "ingestion_warnings": warnings,
    }
    return _finish_episode(pkg, out_root, episode)


def _asset_ref(rel: Any) -> Any:
    if not isinstance(rel, str) or not rel:
        return rel
    if rel.startswith("assets/") or rel == "canonical.json":
        return rel
    return "assets/" + rel.replace("\\", "/").lstrip("/")


def _rewrite_observation(obs: Any) -> dict[str, Any]:
    out = dict(obs or {})
    for key in ("render", "state"):
        if key in out:
            out[key] = _asset_ref(out[key])
    return out


def write_trajectory_package(ingest: TrajectoryIngest, out_root: Path, episode_prefix: str,
                             source_filename: str, source_bytes: bytes,
                             provenance: dict[str, Any], force: bool = False) -> Path:
    """Package a replayed trajectory with observations, corrections and evaluation."""
    out_root = Path(out_root)
    out_root.mkdir(parents=True, exist_ok=True)
    src_hash = sha256_bytes(source_bytes)
    eid = f"{episode_prefix}_{src_hash[:12]}"
    doc = ingest.final_doc
    doc_errors = validate_canonical(doc)
    if doc_errors:
        raise ValueError("final canonical document failed validation: " + "; ".join(doc_errors))
    pkg = _prepare_package_dir(out_root, eid, force)

    file_manifest = _write_assets(pkg, ingest.files)
    canonical_path = pkg / "canonical.json"
    _write_json(canonical_path, doc)
    canonical_hash = sha256_file(canonical_path)

    parts_rel, parts = _write_parts_if_any(
        pkg, doc, file_manifest,
        "ROI-normalised vector parts derived from the trajectory's final state. For policy training, "
        "match these parts to the recorded steps/actions and attach ROI context crops during export.",
    )

    prov = provenance_template(**{k: v for k, v in provenance.items() if k != "commercial_training_use"})
    prov["source_sha256"] = src_hash
    prov["source_bytes"] = len(source_bytes)
    prov["source_path"] = prov.get("source_path") or source_filename
    commercial = bool(prov["commercial_training_use"])

    task = _normalise_task(ingest.task)
    if not task.get("instruction") or task.get("intent_source") == "missing":
        raise ValueError("trajectory task needs instruction and non-missing intent_source")

    source_class = ingest.source_class
    trajectory_type = TRAJECTORY_TYPE_BY_SOURCE[source_class]
    human_process = source_class in ("drawing_demonstration", "user_interaction")
    synthetic_process = source_class == "synthetic_demonstration"

    initial_obs = _rewrite_observation(ingest.initial_observation)
    steps_out: list[dict[str, Any]] = []
    for st in ingest.steps:
        s = dict(st)
        s["observation"] = _rewrite_observation(s.get("observation") or {})
        if "correction" in s:
            s["correction"] = dict(s["correction"])
        steps_out.append(s)
    final_state = dict(ingest.final_state)
    final_state["render"] = _asset_ref(final_state.get("render"))
    if final_state.get("state"):
        final_state["state"] = _asset_ref(final_state.get("state"))
    final_state["canonical"] = "canonical.json"

    final_rel = final_state.get("render")
    final_hash = file_manifest.get(final_rel) if isinstance(final_rel, str) else None
    evaluation = dict(ingest.evaluation)
    human_reviewed = bool(evaluation.get("human_reviewed"))
    if source_class == "synthetic_demonstration":
        traj_note = ("Procedurally generated demonstration with scripted corrections. It teaches the "
                     "action/observation schema and geometry/correction mechanics, not human style or "
                     "validated product quality.")
    elif source_class == "user_interaction":
        traj_note = ("User-interaction trajectory with per-step user actions; preserve consent/retention "
                     "scope and never infer human labels where acceptance is null.")
    else:
        traj_note = ("Drawing demonstration replayed from recorded actions; source/consent and action "
                     "source must be auditable before training.")

    ds = doc["stats"]
    extra = dict(ingest.stats_extra)
    stats: dict[str, Any] = {
        "layers": ds.get("layer_count", 0),
        "vector_layers": ds.get("vector_layers", 0),
        "shape_count": ds.get("shape_count", 0),
        "subpath_count": ds.get("subpath_count", 0),
        "segment_count": ds.get("segment_count", 0),
        "anchor_count": ds.get("anchor_count", 0),
        "rough_vector_tokens": ds.get("rough_vector_tokens", 0),
        "derived_parts": len(parts),
        "layers_by_kind": ds.get("layers_by_kind", {}),
        "layers_by_role": ds.get("layers_by_role", {}),
        "steps": len(steps_out),
        "corrections": len(ingest.corrections),
        "observations": len(steps_out) + 1,
        "renders": int(extra.get("renders", len(steps_out) + 1)),
        "actions_by_op": extra.get("actions_by_op", {}),
        "phases": extra.get("phases", {}),
        "has_snapshots": bool(extra.get("has_snapshots", False)),
        "warning_count": len(doc.get("warnings") or []) + len(ingest.warnings),
    }

    episode: dict[str, Any] = {
        "schema_version": SCHEMA_VERSION,
        "kind": "drawing_trajectory",
        "episode_id": eid,
        "created_at": utc_now(),
        "source_class": source_class,
        "dataset_lane": lane_for_kind("drawing_trajectory"),
        "asset_type": ingest.asset_type,
        "provenance": prov,
        "source": {"format": "trajectory_json", "filename": source_filename,
                   "sha256": src_hash, "bytes": len(source_bytes)},
        "task": task,
        "capability_targets": trajectory_capability_targets(ingest),
        "trajectory": {
            "type": trajectory_type,
            "has_human_process_actions": human_process,
            "has_synthetic_process_actions": synthetic_process,
            "has_static_structure": True,
            "has_temporal_observation": True,
            "intention": ingest.intention,
            "initial_observation": initial_obs,
            "steps": steps_out,
            "corrections": [dict(c) for c in ingest.corrections],
            "final_state": final_state,
            "evaluation": evaluation,
            "note": traj_note,
        },
        "artifacts": {
            "canonical": "canonical.json",
            "canonical_sha256": canonical_hash,
            "final_render": final_rel,
            "final_sha256": final_hash,
            "derived_parts": parts_rel,
            "files": file_manifest,
        },
        "stats": stats,
        "training_gates": {
            "commercial_training_use": commercial,
            "is_static_structure_only": False,
            "is_instruction_only": False,
            "has_observed_trajectory": human_process,
            "has_human_process_actions": human_process,
            "has_synthetic_process_actions": synthetic_process,
            "is_synthetic_demonstration": synthetic_process,
            "is_user_interaction": source_class == "user_interaction",
            "has_scripted_ground_truth_corrections": source_class == "synthetic_demonstration" and bool(ingest.corrections),
            "needs_instruction_annotation": False,
            "needs_human_review": not human_reviewed,
            "human_reviewed": human_reviewed,
            "split_group": ingest.split_group or src_hash[:12],
        },
        "ingest_notes": list(ingest.notes),
        "ingestion_warnings": list(ingest.warnings) + list(doc.get("warnings") or []),
    }
    return _finish_episode(pkg, out_root, episode)


def dataset_summary(out_root: Path) -> dict[str, Any]:
    out_root = Path(out_root)
    manifest = out_root / "manifest.jsonl"
    rows: list[dict[str, Any]] = []
    if manifest.exists():
        for line in manifest.read_text(encoding="utf-8").splitlines():
            if line.strip():
                rows.append(json.loads(line))
    summary: dict[str, Any] = {"schema_version": SCHEMA_VERSION, "root": str(out_root), "episodes": len(rows)}
    by_kind: dict[str, int] = {}
    by_rights: dict[str, int] = {}
    by_source_class: dict[str, int] = {}
    by_lane: dict[str, int] = {}
    by_traj_type: dict[str, int] = {}
    commercial_ok = 0
    with_vec = 0
    total_shapes = 0
    total_segments = 0
    total_parts = 0
    total_steps = 0
    total_corrections = 0
    human_process = 0
    synthetic_process = 0
    for r in rows:
        by_kind[r.get("kind", "?")] = by_kind.get(r.get("kind", "?"), 0) + 1
        by_rights[r.get("rights_basis", "?")] = by_rights.get(r.get("rights_basis", "?"), 0) + 1
        by_source_class[r.get("source_class", "?")] = by_source_class.get(r.get("source_class", "?"), 0) + 1
        by_lane[r.get("dataset_lane", "?")] = by_lane.get(r.get("dataset_lane", "?"), 0) + 1
        tt = r.get("trajectory_type", "?")
        by_traj_type[tt] = by_traj_type.get(tt, 0) + 1
        commercial_ok += 1 if r.get("commercial_training_use") else 0
        with_vec += 1 if r.get("vector_layers", 0) else 0
        total_shapes += int(r.get("shape_count", 0) or 0)
        total_segments += int(r.get("segment_count", 0) or 0)
        total_parts += int(r.get("derived_parts", 0) or 0)
        total_steps += int(r.get("steps", 0) or 0)
        total_corrections += int(r.get("corrections", 0) or 0)
        human_process += 1 if r.get("has_human_process_actions") else 0
        synthetic_process += 1 if r.get("has_synthetic_process_actions") else 0
    summary.update({
        "by_kind": by_kind,
        "by_source_class": by_source_class,
        "by_dataset_lane": by_lane,
        "by_trajectory_type": by_traj_type,
        "by_rights_basis": by_rights,
        "commercial_training_use_count": commercial_ok,
        "episodes_with_vector_layers": with_vec,
        "total_shapes": total_shapes, "total_segments": total_segments,
        "total_derived_parts": total_parts,
        "total_steps": total_steps, "total_corrections": total_corrections,
        "episodes_with_human_process_actions": human_process,
        "episodes_with_synthetic_process_actions": synthetic_process,
        "episodes_with_observed_trajectory": sum(1 for r in rows if r.get("has_observed_trajectory")),
        "commercial_usable_episodes": sum(1 for r in rows if r.get("commercial_training_use")),
    })
    return summary
