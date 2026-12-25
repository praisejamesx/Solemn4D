"""Data rights + episode validation. No licence guessing: unknown stays closed."""

from __future__ import annotations

from typing import Any

SCHEMA_VERSION = "0.1"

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


def validate_episode(ep: dict[str, Any]) -> list[str]:
    errors: list[str] = []
    if not isinstance(ep, dict):
        return ["episode is not an object"]
    if ep.get("schema_version") != SCHEMA_VERSION:
        errors.append(f"schema_version must be {SCHEMA_VERSION!r}")
    for key in ("episode_id", "kind", "provenance", "artifacts", "training_gates"):
        if key not in ep:
            errors.append(f"missing key: {key}")
    if ep.get("kind") not in ("art_episode", "instruction_record"):
        errors.append("kind must be art_episode or instruction_record")
    validate_provenance(ep.get("provenance", {}), errors)
    art = ep.get("artifacts", {})
    if ep.get("kind") == "art_episode":
        if not art.get("canonical"):
            errors.append("art_episode needs artifacts.canonical")
        trav = ep.get("trajectory") or {}
        if "has_human_process_actions" not in trav:
            errors.append("trajectory.has_human_process_actions flag is required (honesty flag)")
        for k in ("layers", "shape_count", "segment_count"):
            if k not in (ep.get("stats") or {}):
                errors.append(f"stats.{k} missing")
    elif ep.get("kind") == "instruction_record":
        if not art.get("pages_index"):
            errors.append("instruction_record needs artifacts.pages_index")
    gates = ep.get("training_gates") or {}
    expected = commercial_training_use(ep.get("provenance", {}))
    if gates.get("commercial_training_use") != expected:
        errors.append("training_gates.commercial_training_use inconsistent")
    if expected and (ep.get("provenance", {}).get("rights_basis") in ("noncommercial", "unknown", "cc_by_sa")):
        errors.append("non-commercial/unknown rights cannot pass commercial gate")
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

    def walk(nodes: list[dict], top: bool = False) -> None:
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
                for it in n.get("items") or []:
                    if "subpaths" not in it:
                        errors.append(f"shape in {nid} missing subpaths")
            # role values are open for future; require non-empty string
            if not isinstance(n.get("role"), str) or not n.get("role"):
                errors.append(f"layer {nid} has invalid role")
    walk(layers, True)
    return errors
