"""Immutable dataset versions, deterministic grouped splits and artifact checks.

A version freezes one dataset root's manifest contents into `versions/<name>.json`
with a content hash over every episode file and artifact. Re-using a version name
with different content is refused. `dataset.json` is a mutable pointer to the
latest frozen version; earlier version files stay immutable.
"""

from __future__ import annotations

import hashlib
import json
import re
from pathlib import Path
from typing import Any

from . import SCHEMA_VERSION
from .packaging import sha256_bytes, sha256_file, utc_now
from .schema import validate_canonical, validate_episode

_VERSION_NAME_RE = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._-]{0,79}$")


def _write_json(path: Path, obj: Any) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(obj, ensure_ascii=False, indent=1), encoding="utf-8")


def assign_split(split_group: str, salt: str = "") -> str:
    """Deterministically assign a split from a group key; the same group never splits."""
    digest = hashlib.sha256(f"{salt}\0{split_group}".encode("utf-8")).hexdigest()
    bucket = int(digest[:8], 16) % 100
    if bucket < 10:
        return "test"
    if bucket < 20:
        return "val"
    return "train"


def _hash_artifacts(pkg: Path, ep: dict[str, Any]) -> tuple[str, dict[str, str]]:
    """Verify recorded artifact hashes against disk and hash the package content."""
    art = ep.get("artifacts") or {}
    recorded = art.get("files")
    if not isinstance(recorded, dict):
        raise ValueError(f"{pkg.name}: artifacts.files missing or invalid")
    actual: dict[str, str] = {}
    for rel, expected in sorted(recorded.items()):
        rel_safe = str(rel).replace("\\", "/").lstrip("/")
        if ".." in rel_safe.split("/"):
            raise ValueError(f"{pkg.name}: unsafe artifact path {rel!r}")
        fp = pkg / rel_safe
        if not fp.exists():
            raise ValueError(f"{pkg.name}: artifact missing on disk: {rel_safe}")
        got = sha256_file(fp)
        if expected and got != expected:
            raise ValueError(f"{pkg.name}: artifact hash mismatch: {rel_safe}")
        actual[rel_safe] = got
    canonical_rel = art.get("canonical")
    if canonical_rel:
        cp = pkg / str(canonical_rel)
        if not cp.exists():
            raise ValueError(f"{pkg.name}: canonical missing on disk")
        got = sha256_file(cp)
        expected = art.get("canonical_sha256")
        if expected and got != expected:
            raise ValueError(f"{pkg.name}: canonical hash mismatch")
        actual[str(canonical_rel)] = got
    h = hashlib.sha256()
    for rel in sorted(actual):
        h.update(rel.encode("utf-8"))
        h.update(b"\0")
        h.update(actual[rel].encode("ascii"))
        h.update(b"\n")
    return h.hexdigest(), actual


def _read_manifest(root: Path) -> list[dict[str, Any]]:
    manifest = root / "manifest.jsonl"
    if not manifest.exists():
        raise ValueError(f"dataset manifest not found: {manifest}")
    rows: list[dict[str, Any]] = []
    for i, raw in enumerate(manifest.read_text(encoding="utf-8").splitlines(), start=1):
        if not raw.strip():
            continue
        try:
            obj = json.loads(raw)
        except Exception as exc:
            raise ValueError(f"manifest line {i} is not valid JSON: {exc}") from exc
        rows.append(obj)
    if not rows:
        raise ValueError("dataset manifest has no episodes to version")
    return rows


def _counts(items: list[dict[str, Any]], key: str) -> dict[str, int]:
    out: dict[str, int] = {}
    for it in items:
        val = it.get(key)
        if isinstance(val, list):
            for v in val:
                out[str(v)] = out.get(str(v), 0) + 1
        else:
            out[str(val)] = out.get(str(val), 0) + 1
    return dict(sorted(out.items()))


def create_dataset_version(root: Path, name: str, split_salt: str = "") -> dict[str, Any]:
    root = Path(root)
    if not _VERSION_NAME_RE.match(name or ""):
        raise ValueError("version name must match [A-Za-z0-9][A-Za-z0-9._-]{0,79}")
    rows = _read_manifest(root)
    seen: set[str] = set()
    freeze_entries: list[dict[str, Any]] = []
    content_hasher = hashlib.sha256()

    for row in rows:
        eid = row.get("episode_id")
        if not isinstance(eid, str) or not eid:
            raise ValueError("manifest row missing episode_id")
        if eid in seen:
            raise ValueError(f"duplicate episode_id in manifest: {eid}")
        seen.add(eid)
        rel = str(row.get("path") or eid).replace("\\", "/").lstrip("/")
        if ".." in rel.split("/"):
            raise ValueError(f"unsafe episode path in manifest: {rel!r}")
        pkg = root / rel
        ep_path = pkg / "episode.json"
        if not ep_path.exists():
            raise ValueError(f"episode file missing on disk: {ep_path}")
        ep_bytes = ep_path.read_bytes()
        try:
            ep = json.loads(ep_bytes.decode("utf-8"))
        except Exception as exc:
            raise ValueError(f"{eid}: episode.json invalid: {exc}") from exc
        errs = validate_episode(ep)
        art = ep.get("artifacts") or {}
        if art.get("canonical"):
            cp = pkg / str(art["canonical"])
            if cp.exists():
                try:
                    errs = errs + validate_canonical(json.loads(cp.read_text(encoding="utf-8")))
                except Exception as exc:
                    errs.append(f"canonical unreadable: {exc}")
            else:
                errs.append("canonical missing")
        if errs:
            raise ValueError(f"{eid}: episode invalid: " + "; ".join(errs))
        ep_sha = sha256_bytes(ep_bytes)
        artifact_sha, _actual = _hash_artifacts(pkg, ep)
        trav = ep.get("trajectory") or {}
        gates = ep.get("training_gates") or {}
        stats = ep.get("stats") or {}
        prov = ep.get("provenance") or {}
        split_group = str(gates.get("split_group") or prov.get("source_sha256") or eid)
        split = assign_split(split_group, split_salt)
        entry = {
            "episode_id": eid,
            "path": rel,
            "kind": ep.get("kind"),
            "source_class": ep.get("source_class"),
            "dataset_lane": ep.get("dataset_lane"),
            "asset_type": ep.get("asset_type", ""),
            "trajectory_type": trav.get("type"),
            "capability_targets": list(ep.get("capability_targets") or []),
            "rights_basis": prov.get("rights_basis", "unknown"),
            "commercial_training_use": bool(gates.get("commercial_training_use")),
            "has_observed_trajectory": bool(gates.get("has_observed_trajectory")),
            "has_human_process_actions": bool(trav.get("has_human_process_actions")),
            "has_synthetic_process_actions": bool(trav.get("has_synthetic_process_actions")),
            "steps": int(stats.get("steps", 0) or 0),
            "corrections": int(stats.get("corrections", 0) or 0),
            "layers": int(stats.get("layers", 0) or 0),
            "shape_count": int(stats.get("shape_count", 0) or 0),
            "derived_parts": int(stats.get("derived_parts", 0) or 0),
            "episode_sha256": ep_sha,
            "artifact_sha256": artifact_sha,
            "split": split,
            "split_group": split_group,
        }
        freeze_entries.append(entry)
        content_hasher.update(f"{eid}:{ep_sha}:{artifact_sha}:{split_group}\n".encode("utf-8"))

    freeze_entries.sort(key=lambda e: e["episode_id"])
    content_hash = content_hasher.hexdigest()
    counts = {
        "by_kind": _counts(freeze_entries, "kind"),
        "by_dataset_lane": _counts(freeze_entries, "dataset_lane"),
        "by_source_class": _counts(freeze_entries, "source_class"),
        "by_trajectory_type": _counts(freeze_entries, "trajectory_type"),
        "by_rights_basis": _counts(freeze_entries, "rights_basis"),
        "by_capability": _counts(freeze_entries, "capability_targets"),
        "by_split": _counts(freeze_entries, "split"),
    }
    version = {
        "schema_version": SCHEMA_VERSION,
        "kind": "dataset_version",
        "name": name,
        "created_at": utc_now(),
        "content_hash": content_hash,
        "episode_count": len(freeze_entries),
        "counts": counts,
        "split_policy": {
            "method": "sha256-bucket-v1",
            "salt": split_salt,
            "groups": {"train": 80, "val": 10, "test": 10},
            "group_field": "training_gates.split_group",
            "leakage_rule": "episodes sharing a split_group always receive the same split",
        },
        "episodes": freeze_entries,
    }
    versions_dir = root / "versions"
    versions_dir.mkdir(parents=True, exist_ok=True)
    vpath = versions_dir / f"{name}.json"
    if vpath.exists():
        existing = json.loads(vpath.read_text(encoding="utf-8"))
        existing_salt = (existing.get("split_policy") or {}).get("salt")
        if existing.get("content_hash") != content_hash or existing_salt != split_salt:
            raise ValueError(f"version {name!r} already exists with different content or split policy; use a new version name")
        version = existing
    else:
        _write_json(vpath, version)
    pointer = {
        "schema_version": SCHEMA_VERSION,
        "kind": "dataset_version_pointer",
        "latest_version": version["name"],
        "content_hash": version["content_hash"],
        "episode_count": version["episode_count"],
        "counts": version["counts"],
        "version_path": f"versions/{version['name']}.json",
        "updated_at": utc_now(),
    }
    _write_json(root / "dataset.json", pointer)
    return version


def dataset_version_summary(version: dict[str, Any], version_file: Path | None = None) -> dict[str, Any]:
    out = {k: version.get(k) for k in ("schema_version", "name", "created_at", "content_hash",
                                       "episode_count", "counts", "split_policy")}
    if version_file is not None:
        out["version_file"] = str(version_file)
    return out
