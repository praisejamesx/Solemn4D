"""SVG source ingestor -> canonical art + previews."""

from __future__ import annotations

from typing import Any

from .canonical import finalize_layers, iter_layers, make_document
from .ingest_common import ArtIngest
from .preview import render_svg_bytes
from .svg_parse import parse_svg, shapes_to_svg


def ingest_svg_bytes(svg_bytes: bytes, make_layer_previews: bool = True,
                     max_previews: int = 48, preview_side: int = 768) -> ArtIngest:
    parsed = parse_svg(svg_bytes)
    layers = finalize_layers(parsed["layers"])
    warnings = list(parsed.get("warnings") or [])
    doc = make_document(
        "svg", parsed["canvas"], layers, warnings=warnings,
        source_meta={"unit": "svg_user_unit", "note": "Coordinates normalised into the SVG viewBox space."},
    )
    files: dict[str, bytes] = {}
    notes: list[str] = []
    final_rel = None
    ok, msg, png, _size = render_svg_bytes(svg_bytes, max_side=preview_side, background="#ffffff")
    if ok and png:
        files["final.png"] = png
        final_rel = "final.png"
    else:
        warnings.append(msg)
        notes.append(msg)
    if make_layer_previews:
        done = 0
        for l in iter_layers(layers):
            if done >= max_previews:
                warnings.append(f"layer previews truncated at {max_previews}")
                break
            if l["kind"] != "vector" or not l.get("items"):
                continue
            svg = shapes_to_svg(l["items"], parsed["canvas"], background="#ffffff").encode("utf-8")
            ok2, msg2, png2, _ = render_svg_bytes(svg, max_side=512, background=None)
            if ok2 and png2:
                files[f"layers/{l['id']}.png"] = png2
                l.setdefault("raster", {})["layer_preview"] = f"assets/layers/{l['id']}.png"
                done += 1
            else:
                notes.append(f"layer preview failed for {l['id']}: {msg2}")
                break
    # warnings may have grown after make_document; refresh stats warnings
    doc["warnings"] = sorted(set(warnings))
    doc["stats"]["warnings"] = doc["warnings"]
    return ArtIngest(doc=doc, files=files, notes=notes, final_png_rel=final_rel)
