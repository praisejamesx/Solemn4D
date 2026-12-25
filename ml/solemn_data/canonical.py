"""Canonical art document, role inference, summaries and ROI part derivation."""

from __future__ import annotations

import copy
import re
import uuid
from typing import Any, Iterator, Optional

from . import SCHEMA_VERSION
from .svg_parse import layer_bbox, subpaths_bbox, transform_subpaths

ROLE_KEYWORDS: list[tuple[str, tuple[str, ...]]] = [
    ("sketch", ("sketch", "rough", "draft", "construction", "guideline", "gesture", "lay-in", "layin")),
    ("background", ("background", "backdrop", "bg", "scenery", "environment")),
    ("ink", ("ink", "lineart", "line art", "line-art", "outline", "contour", "linework", "line", "pen", "kure")),
    ("shading", ("shade", "shadow", "shading", "highlight", "light", "render", "gradient", "texture", "hatch", "tone")),
    ("color", ("flat", "color", "colour", "base", "cel", "paint", "fill", "skin", "tone base")),
    ("mask", ("mask", "selection", "alpha", "clip")),
    ("effects", ("fx", "effect", "glow", "blur", "vfx", "sparkle")),
    ("text", ("text", "lettering", "caption", "balloon", "speech", "sfx", "type")),
]


def infer_role(name: Optional[str], kind: Optional[str] = None) -> str:
    n = re.sub(r"[\s_\-]+", " ", (name or "").strip().lower())
    # exact short names first
    for role, keys in ROLE_KEYWORDS:
        for k in keys:
            if n == k or re.search(r"(^|[^a-z])" + re.escape(k) + r"([^a-z]|$)", n):
                return role
    if kind == "group":
        return "group"
    return "unknown"


def new_canvas(width: float, height: float, unit: str = "document_units",
               view_box: Optional[list[float]] = None, background: str = "#ffffff") -> dict[str, Any]:
    return {
        "width": round(float(width), 4),
        "height": round(float(height), 4),
        "unit": unit,
        "viewBox": view_box or [0.0, 0.0, round(float(width), 4), round(float(height), 4)],
        "background": background,
    }


def _clean_name(name: str) -> str:
    n = (name or "").strip()
    if n.startswith("(shapes) "):
        n = n[len("(shapes) "):].strip()
        if n:
            n = n + " shapes"
    return n or "unnamed"


def finalize_layers(nodes: list[dict], dx: float = 0.0, dy: float = 0.0) -> list[dict]:
    """Assign IDs, infer roles, fill defaults, bottom-to-top ordering preserved."""
    counter = {"n": 0}

    def visit(node: dict) -> dict:
        nid = f"L{counter['n']:04d}"
        counter["n"] += 1
        kind = node.get("kind") or "unknown"
        items = node.get("items") or []
        children = node.get("children") or []
        if dx or dy:
            for it in items:
                it["subpaths"] = transform_subpaths(it["subpaths"], 1.0, 1.0, dx, dy)
                it["bbox"] = subpaths_bbox(it["subpaths"])
        bbox = layer_bbox(items) if items else node.get("bbox")
        children = [visit(c) for c in children]
        if bbox is None and children:
            bs = [c["bbox"] for c in children if c.get("bbox")]
            if bs:
                bbox = [min(b[0] for b in bs), min(b[1] for b in bs), max(b[2] for b in bs), max(b[3] for b in bs)]
        name = _clean_name(str(node.get("name") or ""))
        role = node.get("role") or infer_role(name, kind)
        role_source = node.get("role_source") or "inferred_name"
        out = {
            "id": nid,
            "name": name,
            "kind": kind,
            "role": role,
            "role_source": role_source,
            "visible": bool(node.get("visible", True)),
            "opacity": round(float(node.get("opacity", 1.0)), 4),
            "blend": node.get("blend") or "normal",
            "bbox": [round(v, 3) for v in bbox] if bbox else None,
            "source": node.get("source") or {},
        }
        if kind == "group":
            out["children"] = children
        else:
            out["items"] = items
            if children:
                # vector/raster leaves should not have children; keep them as groups
                out["kind"] = "group"
                out["children"] = children
                out.pop("items", None)
        if node.get("raster"):
            out["raster"] = node["raster"]
        if node.get("raw_layer_file"):
            out["raw_layer_file"] = node["raw_layer_file"]
        for k in ("uuid", "nodetype_raw", "src"):
            if k in node and k != "src":
                out[k] = node[k]
        return out

    return [visit(n) for n in nodes]


def iter_layers(layers: list[dict]) -> Iterator[dict]:
    for l in layers:
        yield l
        yield from iter_layers(l.get("children") or [])


def iter_vector_shapes(layers: list[dict]) -> Iterator[tuple[dict, dict]]:
    for l in layers:
        if l.get("kind") == "vector":
            for it in l.get("items") or []:
                yield l, it
        for c in l.get("children") or []:
            yield from _walk_vector(c)


def _walk_vector(l: dict) -> Iterator[tuple[dict, dict]]:
    if l.get("kind") == "vector":
        for it in l.get("items") or []:
            yield l, it
    for c in l.get("children") or []:
        yield from _walk_vector(c)


def summarize(layers: list[dict], warnings: Optional[list[str]] = None) -> dict[str, Any]:
    kinds: dict[str, int] = {}
    roles: dict[str, int] = {}
    shape_count = 0
    segment_count = 0
    subpath_count = 0
    anchors = 0
    vector_layers = 0
    for l in iter_layers(layers):
        kinds[l["kind"]] = kinds.get(l["kind"], 0) + 1
        roles[l["role"]] = roles.get(l["role"], 0) + 1
        if l["kind"] == "vector":
            vector_layers += 1
            for sp in (sp for it in l["items"] for sp in it["subpaths"]):
                subpath_count += 1
                for kind, vals in sp["segments"]:
                    segment_count += 1
                    anchors += (1 if kind == "L" else 3)
            shape_count += len(l["items"])
    # rough token estimate for a serialized vector program: anchors + style tokens
    token_estimate = anchors * 2 + shape_count * 8 + segment_count * 2 + vector_layers * 3
    return {
        "layer_count": sum(kinds.values()),
        "layers_by_kind": kinds,
        "layers_by_role": roles,
        "vector_layers": vector_layers,
        "shape_count": shape_count,
        "subpath_count": subpath_count,
        "segment_count": segment_count,
        "anchor_count": anchors,
        "rough_vector_tokens": int(token_estimate),
        "warnings": list(warnings or []),
    }


def make_document(source_format: str, canvas: dict, layers: list[dict],
                  warnings: Optional[list[str]] = None, source_meta: Optional[dict] = None,
                  extra: Optional[dict] = None) -> dict[str, Any]:
    doc: dict[str, Any] = {
        "schema_version": SCHEMA_VERSION,
        "kind": "canonical_art",
        "canvas": canvas,
        "layers": layers,
        "stats": summarize(layers, warnings),
        "source_format": source_format,
        "source_meta": source_meta or {},
        "warnings": sorted(set(warnings or [])),
    }
    if extra:
        doc.update(extra)
    return doc


def recompute_document(doc: dict[str, Any]) -> dict[str, Any]:
    doc["stats"] = summarize(doc["layers"], doc.get("warnings"))
    return doc


# ---------------------------------------------------------------------------
# ROI part derivation for a hierarchical part/ROI drawing policy
# ---------------------------------------------------------------------------

def _clip_bbox(bbox: list[float], width: float, height: float, pad_frac: float = 0.06) -> list[float]:
    x0, y0, x1, y1 = bbox
    w, h = max(x1 - x0, 1e-6), max(y1 - y0, 1e-6)
    pad = max(w, h) * pad_frac
    x0, y0, x1, y1 = x0 - pad, y0 - pad, x1 + pad, y1 + pad
    x0 = max(0.0, min(width, x0)); y0 = max(0.0, min(height, y0))
    x1 = max(0.0, min(width, x1)); y1 = max(0.0, min(height, y1))
    if x1 - x0 < 1e-3:
        x1 = min(width, x0 + 1.0)
    if y1 - y0 < 1e-3:
        y1 = min(height, y0 + 1.0)
    return [round(x0, 3), round(y0, 3), round(x1, 3), round(y1, 3)]


def _normalize_subpaths(subpaths: list[dict], roi: list[float]) -> list[dict]:
    x0, y0, x1, y1 = roi
    w, h = max(x1 - x0, 1e-6), max(y1 - y0, 1e-6)

    def nx(x: float) -> int:
        return int(round(max(0.0, min(1.0, (x - x0) / w)) * 1000.0))

    def ny(y: float) -> int:
        return int(round(max(0.0, min(1.0, (y - y0) / h)) * 1000.0))

    out = []
    for sp in subpaths:
        segs = []
        for kind, vals in sp["segments"]:
            pts = []
            for j in range(0, len(vals), 2):
                pts.extend([nx(vals[j]), ny(vals[j + 1])])
            segs.append([kind, pts])
        out.append({"closed": sp["closed"], "start": [nx(sp["start"][0]), ny(sp["start"][1])], "segments": segs})
    return out


def derive_parts(doc: dict[str, Any], include_groups: bool = False) -> list[dict[str, Any]]:
    """Turn each vector layer into an ROI-normalised part example.

    The numbers are normalised to integer [0,1000] in ROI space. ROI is the
    layer bbox padded by 6% of its larger side and clipped to canvas.
    """
    cw, ch = float(doc["canvas"]["width"]), float(doc["canvas"]["height"])
    parts: list[dict[str, Any]] = []
    for l in iter_layers(doc["layers"]):
        if l["kind"] != "vector" or not (l.get("items")):
            continue
        bb = l.get("bbox") or layer_bbox(l["items"])
        if not bb:
            continue
        roi = _clip_bbox(bb, cw, ch)
        norm_items = []
        for it in l["items"]:
            ipath_bbox = it.get("bbox")
            if ipath_bbox and (ipath_bbox[2] < roi[0] or ipath_bbox[0] > roi[2] or
                               ipath_bbox[3] < roi[1] or ipath_bbox[1] > roi[3]):
                continue
            norm_items.append({
                "id": it.get("id"),
                "subpaths": _normalize_subpaths(it["subpaths"], roi),
                "style": dict(it.get("style") or {}),
            })
        if not norm_items:
            continue
        seg_count = sum(len(sp["segments"]) for it in norm_items for sp in it["subpaths"])
        shape_count = len(norm_items)
        parts.append({
            "part_id": f"part-{len(parts):03d}",
            "layer_id": l["id"],
            "name": l["name"],
            "role": l["role"],
            "roi_canvas": roi,
            "context": {"available": False, "note": "requires cumulative layered render; attach during export"},
            "instruction": "",
            "instruction_source": "missing",
            "target": {"items": norm_items},
            "stats": {
                "shapes": shape_count,
                "segments": seg_count,
                "rough_action_tokens": int(seg_count * 5 + shape_count * 10),
            },
        })
    return parts


def make_episode_id(prefix: str) -> str:
    return f"{prefix}_{uuid.uuid4().hex[:12]}"
