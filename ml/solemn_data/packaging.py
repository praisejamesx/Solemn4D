"""Package art ingests and instruction PDFs into auditable episode folders."""

from __future__ import annotations

import hashlib
import json
from datetime import datetime, timezone
from pathlib import Path
from typing import Any, Optional

from .canonical import derive_parts, iter_layers
from .ingest_common import ArtIngest
from .ingest_pdf import extract_pdf_pages
from .schema import (SCHEMA_VERSION, provenance_template, validate_canonical,
                     validate_episode)
from . import __name__ as _pkg_name  # noqa: F401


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


def _prepare_package_dir(out_root: Path, eid: str, force: bool) -> Path:
    pkg = out_root / eid
    if pkg.exists():
        if not force:
            raise FileExistsError(f"package already exists: {pkg} (use --force to replace)")
        import shutil
        shutil.rmtree(pkg)
    (pkg / "assets").mkdir(parents=True, exist_ok=True)
    return pkg


def write_art_package(ingest: ArtIngest, out_root: Path, episode_prefix: str,
                      source_filename: str, source_bytes: bytes, provenance: dict[str, Any],
                      task: Optional[dict[str, Any]] = None, force: bool = False) -> Path:
    out_root = Path(out_root)
    out_root.mkdir(parents=True, exist_ok=True)
    src_hash = sha256_bytes(source_bytes)
    eid = f"{episode_prefix}_{src_hash[:12]}"
    doc = ingest.doc
    doc_errors = validate_canonical(doc)
    if doc_errors:
        raise ValueError("canonical document failed validation: " + "; ".join(doc_errors))
    pkg = _prepare_package_dir(out_root, eid, force)

    # assets
    file_manifest: dict[str, str] = {}
    for rel, data in sorted(ingest.files.items()):
        rel_safe = rel.replace("\\", "/").lstrip("/")
        if ".." in rel_safe.split("/"):
            raise ValueError(f"unsafe asset path: {rel}")
        out_path = pkg / "assets" / rel_safe
        out_path.parent.mkdir(parents=True, exist_ok=True)
        out_path.write_bytes(data)
        file_manifest["assets/" + rel_safe] = sha256_bytes(data)

    # canonical doc + manifest inside canonical for asset hash
    canonical_path = pkg / "canonical.json"
    _write_json(canonical_path, doc)
    canonical_hash = sha256_file(canonical_path)

    # ROI parts derived from vector layers (self-supervised structure examples)
    parts = derive_parts(doc) if any(l.get("kind") == "vector" and l.get("items") for l in iter_layers(doc["layers"])) else []
    parts_rel = None
    if parts:
        parts_path = pkg / "derived" / "parts.json"
        _write_json(parts_path, {
            "schema_version": SCHEMA_VERSION,
            "note": "ROI-normalised vector parts for a hierarchical part/ROI drawing policy. "
                    "Instructions are absent for static sources; attach task text during curation.",
            "parts": parts,
        })
        parts_rel = "derived/parts.json"
        file_manifest[parts_rel] = sha256_file(parts_path)

    prov = provenance_template(**{k: v for k, v in provenance.items() if k != "commercial_training_use"})
    prov["source_sha256"] = src_hash
    prov["source_bytes"] = len(source_bytes)
    prov["source_path"] = prov.get("source_path") or source_filename
    commercial = bool(prov["commercial_training_use"])

    has_final = "final.png" in ingest.files
    final_rel = "assets/final.png" if has_final else None
    final_hash = file_manifest.get("assets/final.png") if has_final else None
    ds = doc["stats"]
    episode: dict[str, Any] = {
        "schema_version": SCHEMA_VERSION,
        "kind": "art_episode",
        "episode_id": eid,
        "created_at": utc_now(),
        "provenance": prov,
        "source": {"format": ingest.doc.get("source_format"), "filename": source_filename,
                   "sha256": src_hash, "bytes": len(source_bytes)},
        "task": task or {
            "domain": "character_art", "intent": "", "intent_source": "missing",
            "note": "No instruction is attached by format ingestion; annotate task text before instruction tuning.",
        },
        "trajectory": {
            "type": "static_only",
            "has_human_process_actions": False,
            "has_static_structure": True,
            "has_temporal_observation": False,
            "steps": [{
                "index": 0,
                "source": "native_import",
                "action": {"op": "import_static_structure", "params": {"canonical": "canonical.json"}},
                "observation": {"render": final_rel},
            }],
            "note": "Layer/stroke structure and final visual state only. The source format stores no "
                    "undo/redo or per-stroke history. Do not use this record as an imitation-learning "
                    "trajectory; use it for structure/style/part learning or for derived staging only.",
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
            "warning_count": len(doc.get("warnings") or []),
        },
        "training_gates": {
            "commercial_training_use": commercial,
            "is_static_structure_only": True,
            "has_observed_trajectory": False,
            "needs_instruction_annotation": True,
            "needs_human_review": True,
            "split_group": src_hash[:12],
        },
        "ingest_notes": list(ingest.notes),
        "ingestion_warnings": list(doc.get("warnings") or []),
    }
    ep_errors = validate_episode(episode)
    if ep_errors:
        raise ValueError("episode failed validation: " + "; ".join(ep_errors))
    _write_json(pkg / "episode.json", episode)
    _update_manifest(out_root, {
        "episode_id": eid, "kind": "art_episode", "source_format": episode["source"]["format"],
        "rights_basis": prov["rights_basis"], "commercial_training_use": commercial,
        "has_human_process_actions": False, "commercial_structure_ok": commercial,
        "layers": episode["stats"]["layers"], "vector_layers": episode["stats"]["vector_layers"],
        "shape_count": episode["stats"]["shape_count"], "segment_count": episode["stats"]["segment_count"],
        "derived_parts": len(parts), "created_at": episode["created_at"], "path": eid,
    })
    return pkg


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
    file_manifest: dict[str, str] = {}
    for rel, blob in sorted(files.items()):
        p = pkg / "assets" / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_bytes(blob)
        file_manifest["assets/" + rel] = sha256_bytes(blob)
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
        "provenance": prov,
        "source": {"format": "pdf", "filename": pdf_path.name, "sha256": src_hash, "bytes": len(data)},
        "task": {"domain": "instruction_knowledge", "intent_source": "missing",
                 "note": "Instruction text for rubric/principle extraction; not an action trajectory."},
        "trajectory": {
            "type": "instruction_only",
            "has_human_process_actions": False,
            "has_static_structure": False,
            "has_temporal_observation": False,
            "steps": [],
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
            "warning_count": len(warnings),
        },
        "training_gates": {
            "commercial_training_use": bool(prov["commercial_training_use"]),
            "instruction_only": True,
            "is_static_structure_only": False,
            "has_observed_trajectory": False,
            "needs_instruction_annotation": True,
            "needs_human_review": True,
            "split_group": src_hash[:12],
        },
        "ingestion_warnings": warnings,
    }
    errors = validate_episode(episode)
    if errors:
        raise ValueError("instruction record failed validation: " + "; ".join(errors))
    _write_json(pkg / "episode.json", episode)
    _update_manifest(out_root, {
        "episode_id": eid, "kind": "instruction_record", "source_format": "pdf",
        "rights_basis": prov["rights_basis"], "commercial_training_use": bool(prov["commercial_training_use"]),
        "has_human_process_actions": False, "pages": len(pages), "total_chars": total_chars,
        "created_at": episode["created_at"], "path": eid,
    })
    return pkg


def dataset_summary(out_root: Path) -> dict[str, Any]:
    out_root = Path(out_root)
    manifest = out_root / "manifest.jsonl"
    rows: list[dict[str, Any]] = []
    if manifest.exists():
        for line in manifest.read_text(encoding="utf-8").splitlines():
            if line.strip():
                rows.append(json.loads(line))
    summary: dict[str, Any] = {"root": str(out_root), "episodes": len(rows)}
    by_kind: dict[str, int] = {}
    by_rights: dict[str, int] = {}
    commercial_ok = 0
    with_vec = 0
    total_shapes = 0
    total_segments = 0
    total_parts = 0
    total_tokens = 0
    process_traj = 0
    for r in rows:
        by_kind[r.get("kind", "?")] = by_kind.get(r.get("kind", "?"), 0) + 1
        by_rights[r.get("rights_basis", "?")] = by_rights.get(r.get("rights_basis", "?"), 0) + 1
        commercial_ok += 1 if r.get("commercial_training_use") else 0
        with_vec += 1 if r.get("vector_layers", 0) else 0
        total_shapes += int(r.get("shape_count", 0) or 0)
        total_segments += int(r.get("segment_count", 0) or 0)
        total_parts += int(r.get("derived_parts", 0) or 0)
        process_traj += 1 if r.get("has_human_process_actions") else 0
    summary.update({
        "by_kind": by_kind, "by_rights_basis": by_rights,
        "commercial_training_use_count": commercial_ok,
        "episodes_with_vector_layers": with_vec,
        "total_shapes": total_shapes, "total_segments": total_segments,
        "total_derived_parts": total_parts,
        "episodes_with_human_process_actions": process_traj,
        "commercial_usable_episodes": sum(1 for r in rows if r.get("commercial_training_use")),
    })
    return summary
