from __future__ import annotations

import io
import json
import sys
import tempfile
import unittest
import zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from PIL import Image

from solemn_data.canonical import derive_parts, finalize_layers, iter_layers, make_document
from solemn_data.cli import main as cli_main
from solemn_data.ingest_kra import ingest_kra_bytes
from solemn_data.ingest_ora import ingest_ora_bytes
from solemn_data.ingest_svg import ingest_svg_bytes
from solemn_data.packaging import (dataset_summary, write_art_package,
                                   write_instruction_package)
from solemn_data.schema import (commercial_training_use, provenance_template,
                                validate_canonical, validate_episode)
from solemn_data.svg_parse import parse_path_to_subpaths, parse_svg

SVG = b'''<svg xmlns="http://www.w3.org/2000/svg" xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape" viewBox="0 0 200 100">
<style>.skin{fill:#f0c8a0;stroke:#111111;stroke-width:2}</style>
<g id="gsketch" inkscape:label="Sketch"><path d="M10 10 L 30 10 Q 40 20 30 30 A 15 15 0 0 1 10 30 Z" fill="none" stroke="#888888" stroke-width="1"/></g>
<g id="gink" inkscape:label="Ink Lineart">
  <rect x="50" y="20" width="40" height="30" rx="5" fill="#ffffff" stroke="#000000" stroke-width="2"/>
  <path d="M60 60 C 70 50, 80 70, 90 60 S 100 70 110 60" fill="none" stroke="#000000" stroke-width="2"/>
</g>
<g id="gcolor" inkscape:label="Flat Color"><circle class="skin" cx="120" cy="50" r="20" transform="translate(5 0)"/></g>
</svg>'''


def png_bytes(size=(64, 48), color=(255, 0, 0, 200)) -> bytes:
    im = Image.new("RGBA", size, color)
    buf = io.BytesIO()
    im.save(buf, format="PNG")
    return buf.getvalue()


def make_ora() -> bytes:
    stack = '''<?xml version="1.0" encoding="UTF-8"?>
<image w="64" h="48" name="Test" version="0.0.3"><stack>
  <layer name="Ink Lineart" src="data/ink.png" x="0" y="0" opacity="1" visibility="visible" composite-op="svg:src-over"/>
  <layer name="Flat Color" src="data/color.png" x="0" y="0" opacity="1" visibility="visible" composite-op="svg:src-over"/>
  <layer name="Group" opacity="1" visibility="visible"><stack>
     <layer name="Sketch" src="data/sketch.png" opacity="1" visibility="visible" composite-op="svg:src-over"/>
  </stack></layer>
</stack></image>'''
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr("mimetype", "image/openraster")
        z.writestr("stack.xml", stack)
        z.writestr("data/ink.png", png_bytes(color=(0, 0, 0, 255)))
        z.writestr("data/color.png", png_bytes(color=(255, 0, 0, 200)))
        z.writestr("data/sketch.png", png_bytes(color=(128, 128, 128, 255)))
        z.writestr("mergedimage.png", png_bytes(color=(255, 255, 255, 255)))
    return buf.getvalue()


def make_kra() -> bytes:
    maindoc = '''<?xml version="1.0" encoding="UTF-8"?>
<DOC xmlns="http://www.calligra.org/DTD/krita" editor="Krita" syntaxVersion="2">
 <IMAGE height="100" width="200" name="Fixture Doc" colorspacename="RGBA">
  <layers>
   <layer name="Color" nodetype="paintlayer" filename="layer1" opacity="255" visible="1" x="0" y="0"/>
   <layer name="Ink" nodetype="grouplayer" filename="layer2" opacity="255" visible="1" x="0" y="0">
    <layers>
     <layer name="Ink Lineart" nodetype="shapelayer" filename="layer3" opacity="255" visible="1" x="0" y="0"/>
    </layers>
   </layer>
  </layers>
 </IMAGE>
</DOC>'''
    vec_svg = b'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 50"><path d="M5 5 L 20 5 C 22 5 22 10 20 10 Z" fill="none" stroke="#000000" stroke-width="1"/></svg>'''
    layer_raw = b"VERSION 2\nTILEWIDTH 64\nTILEHEIGHT 64\nPIXELSIZE 4\n" + b"\x00" * 16
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr("mimetype", "application/x-krita")
        z.writestr("maindoc.xml", maindoc)
        z.writestr("Fixture Doc/layers/layer1", layer_raw)
        z.writestr("Fixture Doc/layers/layer3.shapelayer/content.svg", vec_svg)
        z.writestr("preview.png", png_bytes(size=(40, 20), color=(255, 255, 255, 255)))
    return buf.getvalue()


class TestSvg(unittest.TestCase):
    def test_path_arcs_and_curves(self):
        subs = parse_path_to_subpaths("M10 10 L 30 10 Q 40 20 30 30 A 15 15 0 0 1 10 30 Z")
        self.assertEqual(len(subs), 1)
        kinds = [k for k, _ in subs[0]["segments"]]
        self.assertEqual(kinds[0], "L")
        self.assertIn("C", kinds)  # Q -> C and A -> C
        self.assertTrue(subs[0]["closed"])
        # L + C (from Q) + 1*C (the 15-radius arc subtends <90deg) = 3; Z is a closed flag
        self.assertEqual(len(subs[0]["segments"]), 3)

    def test_path_arc_segment_count_exact(self):
        subs = parse_path_to_subpaths("M10 10 L 30 10 Q 40 20 30 30 A 15 15 0 0 1 10 30 Z")
        kinds = [k for k, _ in subs[0]["segments"]]
        self.assertEqual(kinds, ["L", "C", "C"])

    def test_parse_svg_roles_and_transform(self):
        parsed = parse_svg(SVG)
        layers = finalize_layers(parsed["layers"])
        self.assertEqual(parsed["canvas"]["width"], 200.0)
        self.assertEqual(validate_canonical(make_document("svg", parsed["canvas"], layers, parsed["warnings"])), [])
        roles = {l["name"]: l["role"] for l in iter_layers(layers)}
        self.assertEqual(roles.get("Sketch"), "sketch")
        self.assertEqual(roles.get("Ink Lineart"), "ink")
        self.assertEqual(roles.get("Flat Color"), "color")
        flat_group = [l for l in iter_layers(layers) if l["name"] == "Flat Color"][0]
        flat_leaf = [l for l in iter_layers(layers) if l["kind"] == "vector" and l["name"].startswith("Flat Color")][0]
        self.assertTrue(flat_leaf["name"].endswith("shapes"))
        circ_bbox = flat_leaf["items"][0]["bbox"]
        # cx=120 + translate(5) -> 125; r=20 -> [105,30,145,70]
        self.assertAlmostEqual(circ_bbox[0], 105.0, places=2)
        self.assertAlmostEqual(circ_bbox[2], 145.0, places=2)
        self.assertEqual(flat_leaf["items"][0]["style"]["fill"], "#f0c8a0")
        self.assertEqual(flat_group["role"], "color")


class TestIngestAndPackage(unittest.TestCase):
    def _prov(self, **kw):
        base = dict(source_type="fixture", source_name="unit-test", source_url="local://fixture",
                    author="test", license_name="", rights_basis="unknown")
        base.update(kw)
        return base

    def test_svg_package_roundtrip_and_gates(self):
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            res = ingest_svg_bytes(SVG)
            self.assertIn("final.png", res.files)
            pkg = write_art_package(res, root, "svg", "fixture.svg", SVG, self._prov())
            ep = json.loads((pkg / "episode.json").read_text(encoding="utf-8"))
            self.assertEqual(validate_episode(ep), [])
            self.assertFalse(ep["training_gates"]["commercial_training_use"])
            self.assertTrue(ep["provenance"]["commercial_training_use"] is False)
            self.assertEqual(ep["trajectory"]["type"], "static_only")
            self.assertTrue((pkg / "assets" / "final.png").exists())
            parts = json.loads((pkg / "derived" / "parts.json").read_text(encoding="utf-8"))["parts"]
            self.assertGreaterEqual(len(parts), 3)
            for part in parts:
                x0, y0, x1, y1 = part["roi_canvas"]
                self.assertLessEqual(x0, x1); self.assertLessEqual(y0, y1)
                for item in part["target"]["items"]:
                    for sp in item["subpaths"]:
                        self.assertTrue(all(0 <= v <= 1000 for v in sp["start"]))
                        for _k, vals in sp["segments"]:
                            self.assertTrue(all(0 <= v <= 1000 for v in vals))
            # own/commissioned fixture opens the commercial gate
            pkg2 = write_art_package(res, root, "svg", "fixture.svg", SVG,
                                     self._prov(rights_basis="owned", license_name="owned"), force=True)
            ep2 = json.loads((pkg2 / "episode.json").read_text(encoding="utf-8"))
            self.assertTrue(ep2["training_gates"]["commercial_training_use"])
            self.assertEqual(ep2["episode_id"], ep["episode_id"])
            summary = dataset_summary(root)
            self.assertEqual(summary["episodes"], 1)  # same source hash dedupes in manifest

    def test_ora_hierarchy_and_layers(self):
        with tempfile.TemporaryDirectory() as td:
            res = ingest_ora_bytes(make_ora())
            layers = res.doc["layers"]
            self.assertEqual([l["name"] for l in layers], ["Group", "Flat Color", "Ink Lineart"])
            roles = {l["name"]: l["role"] for l in iter_layers(layers)}
            self.assertEqual(roles["Sketch"], "sketch")
            self.assertEqual(roles["Flat Color"], "color")
            self.assertEqual(roles["Ink Lineart"], "ink")
            self.assertIn("layers/L0001.png", res.files)  # Sketch inside Group
            self.assertIn("layers/L0003.png", res.files)  # Ink Lineart
            pkg = write_art_package(res, Path(td), "ora", "fixture.ora", make_ora(), self._prov())
            ep = json.loads((pkg / "episode.json").read_text(encoding="utf-8"))
            self.assertEqual(validate_episode(ep), [])
            self.assertTrue((pkg / "assets" / "final.png").exists())

    def test_kra_vector_layer_scaling(self):
        kra = make_kra()
        res = ingest_kra_bytes(kra)
        layers = res.doc["layers"]
        self.assertEqual([l["name"] for l in layers], ["Ink", "Color"])  # bottom-to-top
        group = layers[0]
        self.assertEqual(group["kind"], "group")
        vec = group["children"][0]
        self.assertEqual(vec["kind"], "vector")
        self.assertEqual(vec["role"], "ink")
        self.assertTrue(vec["items"])
        # 100x50 svg mapped to 200x100 px canvas: x 5..22 -> 10..44
        bb = vec["items"][0]["bbox"]
        self.assertAlmostEqual(bb[0], 10.0, places=1)
        self.assertAlmostEqual(bb[2], 44.0, places=1)
        self.assertIn("final.png", res.files)
        self.assertTrue(any("not decoded" in w for w in res.doc["warnings"]))
        with tempfile.TemporaryDirectory() as td:
            pkg = write_art_package(res, Path(td), "kra", "fixture.kra", kra, self._prov())
            ep = json.loads((pkg / "episode.json").read_text(encoding="utf-8"))
            self.assertEqual(validate_episode(ep), [])
            self.assertEqual(ep["stats"]["vector_layers"], 1)
            self.assertEqual(ep["training_gates"]["commercial_training_use"], False)

    def test_instruction_pdf(self):
        try:
            import pymupdf
        except Exception:
            try:
                import fitz as pymupdf
            except Exception:
                self.skipTest("pymupdf/fitz unavailable")
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            pdf = root / "tutorial.pdf"
            doc = pymupdf.open()
            page = doc.new_page(width=300, height=400)
            page.insert_text((30, 50), "Step 1: gesture. Step 2: ink. Step 3: flat colour.")
            doc.save(str(pdf)); doc.close()
            pkg = write_instruction_package(pdf, root / "ds", {
                "source_type": "public_domain", "source_name": "synthetic", "source_url": "local://synthetic",
                "author": "test", "license_name": "public_domain", "rights_basis": "public_domain"})
            ep = json.loads((pkg / "episode.json").read_text(encoding="utf-8"))
            self.assertEqual(validate_episode(ep), [])
            self.assertEqual(ep["kind"], "instruction_record")
            self.assertEqual(ep["stats"]["pages"], 1)
            self.assertGreater(ep["stats"]["total_chars"], 0)
            self.assertTrue(ep["training_gates"]["commercial_training_use"])
            self.assertFalse(ep["training_gates"]["has_observed_trajectory"])
            pages = json.loads((pkg / "pages.json").read_text(encoding="utf-8"))
            self.assertIn("gesture", pages["pages"][0]["text"])
            self.assertTrue((pkg / pages["pages"][0]["preview"]).exists())

    def test_rights_logic(self):
        self.assertFalse(commercial_training_use({"rights_basis": "unknown"}))
        self.assertFalse(commercial_training_use({"rights_basis": "noncommercial"}))
        self.assertFalse(commercial_training_use({"rights_basis": "cc_by_sa"}))
        self.assertFalse(commercial_training_use({"rights_basis": "cc_by"}))  # attribution missing
        self.assertTrue(commercial_training_use({"rights_basis": "cc_by", "author": "Artist"}))
        self.assertTrue(commercial_training_use({"rights_basis": "cc0"}))
        self.assertTrue(commercial_training_use({"rights_basis": "owned"}))
        self.assertFalse(commercial_training_use({"rights_basis": "permissive_license"}))

    def test_cli_ingest(self):
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            svg = root / "a.svg"; svg.write_bytes(SVG)
            rc = cli_main(["ingest", str(svg), "--out", str(root / "ds"), "--rights", "cc0",
                           "--license-name", "CC0-1.0", "--source-name", "fixture",
                           "--no-previews"])
            self.assertEqual(rc, 0)
            rm = cli_main(["validate", str(root / "ds")])
            self.assertEqual(rm, 0)


if __name__ == "__main__":
    unittest.main()
