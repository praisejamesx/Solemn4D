"""OpenRaster (.ora) ingestor.

.ora is a ZIP with stack.xml and PNG layer bitmaps. Provides layer hierarchy,
visibility, opacity, blend mode and decoded raster layers. Like .kra, .ora
stores no undo/stroke history.
"""

from __future__ import annotations

import io
import zipfile
from typing import Optional
from urllib.parse import unquote

from PIL import Image

from .canonical import finalize_layers, iter_layers, make_document
from .ingest_common import ArtIngest
from .svg_parse import local

MAX_SOURCE_BYTES = 512 * 1024 * 1024


def _parse_xml(data: bytes):
    import xml.etree.ElementTree as ET
    return ET.fromstring(data)


def _attr(el, key: str, default: str = "") -> str:
    for k, v in el.attrib.items():
        if local(k).lower() == key.lower():
            return v
    return default


def ingest_ora_bytes(ora_bytes: bytes) -> ArtIngest:
    if len(ora_bytes) > MAX_SOURCE_BYTES:
        raise ValueError("ORA exceeds size safety limit")
    z = zipfile.ZipFile(io.BytesIO(ora_bytes))
    names = z.namelist()
    stack_name = None
    for n in ("stack.xml", "mimetype"):
        if n == "stack.xml" and n in names:
            stack_name = n
            break
    if stack_name is None:
        for n in names:
            if n.endswith("/stack.xml"):
                stack_name = n
                break
    if stack_name is None:
        raise ValueError("not an OpenRaster file: stack.xml missing")
    root = _parse_xml(z.read(stack_name))
    image = root
    if local(root.tag).lower() != "image":
        for el in root.iter():
            if local(el.tag).lower() == "image":
                image = el
                break
    width = float(_attr(image, "w", _attr(image, "width", "0")) or 0)
    height = float(_attr(image, "h", _attr(image, "height", "0")) or 0)
    if width <= 0 or height <= 0:
        raise ValueError("ORA image has invalid dimensions")
    stack_el = None
    for el in list(image):
        if local(el.tag).lower() == "stack":
            stack_el = el
            break
    warnings: list[str] = []

    def find_entry(src: str) -> Optional[str]:
        if not src:
            return None
        for cand in (src, unquote(src), src.lstrip("./")):
            if cand in names:
                return cand
        for n in names:
            if n.endswith("/" + unquote(src).lstrip("./")) or n.endswith("/" + src.lstrip("./")):
                return n
        return None

    def parse_container(container) -> list[dict]:
        """Return nodes in source (top-to-bottom) order; nested stacks kept inline."""
        nodes: list[dict] = []
        for child in list(container):
            tag = local(child.tag).lower()
            if tag == "layer":
                nodes.append(parse_layer(child))
            elif tag == "stack":
                nodes.extend(parse_container(child))
        return nodes

    def parse_children(container) -> list[dict]:
        # ORA stores top-to-bottom; canonical is bottom-to-top
        return list(reversed(parse_container(container)))

    def parse_layer(el) -> dict:
        name = _attr(el, "name", "layer")
        src = _attr(el, "src", "")
        x = float(_attr(el, "x", "0") or 0)
        y = float(_attr(el, "y", "0") or 0)
        op = float(_attr(el, "opacity", "1") or 1.0)
        if op > 1.0:
            op = min(1.0, op / 255.0)
        op = max(0.0, min(1.0, op))
        vis_raw = _attr(el, "visibility", "visible").lower()
        visible = vis_raw not in ("hidden", "0", "false")
        comp = _attr(el, "composite-op", "svg:src-over")
        if comp.startswith("svg:"):
            comp = comp[4:]
        child_nodes: list[dict] = []
        for c in list(el):
            ctag = local(c.tag).lower()
            if ctag == "stack":
                child_nodes.extend(parse_children(c))
            elif ctag == "layer":
                child_nodes.append(parse_layer(c))
        if child_nodes:
            return {
                "name": name, "kind": "group", "children": child_nodes, "items": [],
                "visible": visible, "opacity": op, "blend": "normal" if comp in ("src-over", "") else comp,
                "source": {"format": "ora", "src": src, "x": x, "y": y},
            }
        entry = find_entry(src) if src else None
        if src and entry is None:
            warnings.append(f"ORA layer {name!r} bitmap missing from archive: {src}")
        return {
            "name": name, "kind": "raster" if entry else "unknown", "children": [], "items": [],
            "visible": visible, "opacity": op, "blend": "normal" if comp in ("src-over", "") else comp,
            "raster": {"src": entry or "", "decoded": False, "missing": entry is None},
            "source": {"format": "ora", "src": src, "x": x, "y": y},
        }

    raw_layers = parse_children(stack_el) if stack_el is not None else []
    layers = finalize_layers(raw_layers)
    files: dict[str, bytes] = {}
    flat_rasters: list[tuple[dict, bytes]] = []
    for l in iter_layers(layers):
        if l.get("kind") == "raster":
            r = l.get("raster") or {}
            entry = r.pop("src", None)
            if entry:
                try:
                    data = z.read(entry)
                    # validate as PNG/image; keep original bytes
                    with Image.open(io.BytesIO(data)) as im:
                        w, h = im.size
                    files[f"layers/{l['id']}.png"] = data
                    l["raster"] = {"decoded": True, "file": f"assets/layers/{l['id']}.png", "width": w, "height": h}
                    flat_rasters.append((l, data))
                except Exception as exc:
                    warnings.append(f"ORA layer bitmap {entry!r} failed to open: {exc}")
                    l["raster"] = {"decoded": False, "error": str(exc)}
            else:
                l["raster"] = {"decoded": False, "note": "no bitmap"}
    # Final composite: prefer mergedimage.png; otherwise composite layers approximately.
    final_bytes: Optional[bytes] = None
    if "mergedimage.png" in names:
        final_bytes = z.read("mergedimage.png")
    elif flat_rasters:
        try:
            canvas = Image.new("RGBA", (int(round(width)), int(round(height))), (255, 255, 255, 255))
            for l, data in flat_rasters:
                if not l.get("visible", True):
                    continue
                with Image.open(io.BytesIO(data)) as im:
                    layer = im.convert("RGBA")
                op = float(l.get("opacity", 1.0))
                if op < 0.999:
                    alpha = layer.getchannel("A").point(lambda a, o=op: int(a * o))
                    layer.putalpha(alpha)
                srcx = int(round(l.get("source", {}).get("x", 0)))
                srcy = int(round(l.get("source", {}).get("y", 0)))
                canvas.alpha_composite(layer, (max(0, srcx), max(0, srcy)))
            white = Image.new("RGB", canvas.size, (255, 255, 255))
            white.paste(canvas, mask=canvas.getchannel("A"))
            buf = io.BytesIO(); white.save(buf, format="PNG"); final_bytes = buf.getvalue()
            warnings.append("final.png composited from raster layers (group opacity/blend approximated)")
        except Exception as exc:
            warnings.append(f"ORA final composite failed: {exc}")
    if final_bytes:
        files["final.png"] = final_bytes
    else:
        warnings.append("no mergedimage.png or composited final available")
    doc = make_document(
        "ora", {"width": round(width, 4), "height": round(height, 4), "unit": "px",
                "viewBox": [0.0, 0.0, round(width, 4), round(height, 4)], "background": "#ffffff"},
        layers, warnings=warnings,
        source_meta={"ora_root": local(root.tag), "note": "layer bitmaps extracted; no stroke history in format"},
    )
    return ArtIngest(doc=doc, files=files, notes=["Static layered document only: .ora has no edit history."],
                     final_png_rel=("final.png" if final_bytes else None))
