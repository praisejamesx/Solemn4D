"""Krita .kra ingestor.

A .kra file is a ZIP with maindoc.xml, layer data and optional previews.
Extracted:
  * full layer tree / groups / visibility / opacity / blend mode / roles
  * vector shape layers: content.svg parsed into canonical paths, rescaled from
    points into the Krita pixel canvas
  * final preview: mergedimage.png or preview.png
Not extracted in v0.1:
  * raster paint-layer pixel tiles (Krita's custom tile encoding is not
    decoded here; no fake layer preview is produced)
  * edit history: .kra does not store undo/redo or per-stroke history.
    Krita's Recorder docker records timestamped canvas snapshots separately.
"""

from __future__ import annotations

import io
import zipfile
from typing import Any, Optional

from .canonical import finalize_layers, iter_layers, make_document
from .ingest_common import ArtIngest
from .svg_parse import parse_svg, subpaths_bbox, transform_subpaths, local

MAX_SOURCE_BYTES = 512 * 1024 * 1024
MAX_LAYER_RAW_NOTE = 1024 * 1024 * 1024


def _parse_xml(data: bytes):
    import xml.etree.ElementTree as ET
    return ET.fromstring(data)


def _a(elem, key: str, default: str = "") -> str:
    for k, v in elem.attrib.items():
        if local(k).lower() == key.lower():
            return v
    return default


def _flatten_raw_items(raw_layers: list[dict]) -> list[dict]:
    out: list[dict] = []
    for l in raw_layers:
        if l.get("kind") == "vector":
            out.extend(l.get("items") or [])
        out.extend(_flatten_raw_items(l.get("children") or []))
    return out


def _read_layer_header(data: bytes) -> dict[str, Any]:
    text = data[:256].decode("ascii", "replace")
    head = {}
    for line in text.splitlines():
        if " " in line:
            k, v = line.split(" ", 1)
            if k in ("VERSION", "TILEWIDTH", "TILEHEIGHT", "PIXELSIZE"):
                try:
                    head[k.lower()] = int(v.strip())
                except ValueError:
                    head[k.lower()] = v.strip()
    return head


def ingest_kra_bytes(kra_bytes: bytes, make_layer_previews: bool = False) -> ArtIngest:
    if len(kra_bytes) > MAX_SOURCE_BYTES:
        raise ValueError("KRA exceeds size safety limit")
    z = zipfile.ZipFile(io.BytesIO(kra_bytes))
    names = z.namelist()
    if "maindoc.xml" not in names:
        raise ValueError("not a Krita .kra: maindoc.xml missing")
    root = _parse_xml(z.read("maindoc.xml"))
    image = None
    for el in root.iter():
        if local(el.tag).lower() == "image":
            image = el
            break
    if image is None:
        raise ValueError("maindoc.xml has no IMAGE element")
    width = float(_a(image, "width", "0") or 0)
    height = float(_a(image, "height", "0") or 0)
    if width <= 0 or height <= 0:
        raise ValueError("Krita image has invalid dimensions")
    image_name = _a(image, "name", "")
    layers_root = None
    for el in list(image):
        if local(el.tag).lower() == "layers":
            layers_root = el
            break
    raw_layers: list[dict] = []
    warnings: list[str] = []
    notes: list[str] = []
    vector_layers_count = 0
    raster_layers_count = 0
    source_vector_files: dict[str, bytes] = {}
    name_set = set(names)

    def find_entry(suffix: str) -> Optional[str]:
        for n in names:
            if n == suffix or n.endswith("/" + suffix):
                return n
        return None

    def parse_layer(el) -> dict:
        nonlocal vector_layers_count, raster_layers_count
        nodetype = _a(el, "nodetype", "paintlayer") or "paintlayer"
        lname = _a(el, "name", "layer")
        filename = _a(el, "filename", "")
        x = float(_a(el, "x", "0") or 0)
        y = float(_a(el, "y", "0") or 0)
        opacity = max(0.0, min(1.0, (float(_a(el, "opacity", "255") or 255)) / 255.0))
        visible = _a(el, "visible", "1") not in ("0", "false", "False")
        blend = _a(el, "compositeop", "normal") or "normal"
        uuid = _a(el, "uuid", "")
        children: list[dict] = []
        for child in list(el):
            if local(child.tag).lower() == "layers":
                child_els = [c for c in list(child) if local(c.tag).lower() == "layer"]
                for c in reversed(child_els):
                    children.append(parse_layer(c))
        is_group = nodetype.lower() == "grouplayer" or bool(children)
        if is_group:
            return {
                "name": lname, "kind": "group", "children": children, "items": [],
                "visible": visible, "opacity": opacity, "blend": blend,
                "uuid": uuid, "nodetype_raw": nodetype,
                "source": {"format": "kra", "filename": filename, "x": x, "y": y},
            }
        if nodetype.lower() == "shapelayer":
            vector_layers_count += 1
            entry = find_entry(f"{filename}.shapelayer/content.svg") if filename else None
            items: list[dict] = []
            if entry:
                try:
                    svg_bytes = z.read(entry)
                    source_vector_files[entry] = svg_bytes
                    parsed = parse_svg(svg_bytes)
                    raw_items = _flatten_raw_items(parsed["layers"])
                    vw = float(parsed["canvas"]["width"]); vh = float(parsed["canvas"]["height"])
                    if vw > 0 and vh > 0:
                        sx, sy = width / vw, height / vh
                        for it in raw_items:
                            it = dict(it)
                            it["subpaths"] = transform_subpaths(it["subpaths"], sx, sy, x, y)
                            it["bbox"] = subpaths_bbox(it["subpaths"])
                            items.append(it)
                    warnings.extend(parsed.get("warnings") or [])
                except Exception as exc:
                    warnings.append(f"shape layer {lname!r} SVG parse failed: {type(exc).__name__}: {exc}")
            else:
                warnings.append(f"shape layer {lname!r} has no content.svg in archive")
            return {
                "name": lname, "kind": "vector", "items": items, "children": [],
                "visible": visible, "opacity": opacity, "blend": blend,
                "uuid": uuid, "nodetype_raw": nodetype,
                "source": {"format": "kra", "filename": filename, "x": x, "y": y},
            }
        # raster / clone / mask / other
        raster_layers_count += 1
        entry = find_entry(f"layers/{filename}") if filename else None
        raster_meta: dict[str, Any] = {
            "decoded": False,
            "raw_entry": entry or "",
            "has_raster_data": bool(entry),
        }
        if entry:
            try:
                with z.open(entry) as fh:
                    head = fh.read(256)
                raster_meta["header"] = _read_layer_header(head)
                raster_meta["raw_bytes"] = z.getinfo(entry).file_size
            except Exception as exc:
                warnings.append(f"raster layer {lname!r} header read failed: {exc}")
        else:
            raster_meta["note"] = "no layer data entry found"
        return {
            "name": lname, "kind": "raster" if nodetype.lower() in ("paintlayer", "clonelayer", "filelayer") else "unknown",
            "items": [], "children": [], "visible": visible, "opacity": opacity, "blend": blend,
            "uuid": uuid, "nodetype_raw": nodetype, "raster": raster_meta,
            "source": {"format": "kra", "filename": filename, "x": x, "y": y},
        }

    if layers_root is not None:
        layer_els = [c for c in list(layers_root) if local(c.tag).lower() == "layer"]
        # Krita stores top-to-bottom; canonical is bottom-to-top
        for el in reversed(layer_els):
            raw_layers.append(parse_layer(el))
    layers = finalize_layers(raw_layers)
    if raster_layers_count:
        warnings.append(f"krita raster layer pixels not decoded ({raster_layers_count} layer(s)); no false layer previews generated")
    files: dict[str, bytes] = {}
    final_bytes = None
    final_src = None
    for cand in ("mergedimage.png", "preview.png"):
        if cand in names:
            final_bytes = z.read(cand)
            final_src = cand
            break
    if final_bytes is None:
        warnings.append("no mergedimage.png or preview.png found in .kra")
    else:
        files["final.png"] = final_bytes
    for entry, data in source_vector_files.items():
        base = entry.rsplit("/", 2)[-2] if "/" in entry else "vector"
        safe = "".join(c if c.isalnum() or c in "-_." else "_" for c in base)
        files[f"source_vectors/{safe}.svg"] = data
    # Layer previews for vector layers can be reconstructed from canonical
    # items; skip by default here because Krita's merged preview is authoritative.
    doc = make_document(
        "kra", {"width": round(width, 4), "height": round(height, 4), "unit": "px",
                "viewBox": [0.0, 0.0, round(width, 4), round(height, 4)], "background": "#ffffff"},
        layers, warnings=warnings,
        source_meta={"krita_image_name": image_name, "final_preview_source": final_src,
                     "coordinates": "canvas pixels; Krita vector points rescaled into pixel canvas"},
    )
    notes.append("Static layered document only: no edit history is stored in .kra.")
    return ArtIngest(doc=doc, files=files, notes=notes, final_png_rel=("final.png" if final_bytes else None))
