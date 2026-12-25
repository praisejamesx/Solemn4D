from __future__ import annotations

import contextlib
import io
import json
import sys
import tempfile
import unittest
import zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from PIL import Image

from solemn_data import SCHEMA_VERSION
from solemn_data.canonical import derive_parts, finalize_layers, iter_layers, make_document
from solemn_data.cli import main as cli_main
from solemn_data.experience import build_trajectory_from_script, ingest_trajectory_script_bytes
from solemn_data.ingest_kra import ingest_kra_bytes
from solemn_data.ingest_ora import ingest_ora_bytes
from solemn_data.ingest_svg import ingest_svg_bytes
from solemn_data.packaging import (dataset_summary, write_art_package,
                                   write_instruction_package, write_trajectory_package)
from solemn_data.schema import (commercial_training_use, provenance_template,
                                validate_canonical, validate_episode)
from solemn_data.svg_parse import parse_path_to_subpaths, parse_svg
from solemn_data.synthetic import build_synthetic_script, serialize_script
from solemn_data.versioning import assign_split, create_dataset_version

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
            self.assertEqual(ep["kind"], "visual_asset")
            self.assertEqual(ep["source_class"], "existing_artwork")
            self.assertEqual(ep["dataset_lane"], "visual_knowledge")
            self.assertEqual(ep["capability_targets"], ["visual_understanding"])
            self.assertFalse(ep["training_gates"]["commercial_training_use"])
            self.assertTrue(ep["provenance"]["commercial_training_use"] is False)
            self.assertEqual(ep["trajectory"]["type"], "static_only")
            self.assertFalse(ep["trajectory"]["has_human_process_actions"])
            self.assertFalse(ep["trajectory"]["has_synthetic_process_actions"])
            self.assertEqual(ep["trajectory"]["steps"], [])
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
            self.assertEqual(ep["dataset_lane"], "visual_knowledge")
            self.assertEqual(ep["capability_targets"], [])
            self.assertEqual(ep["trajectory"]["type"], "instruction_only")
            self.assertFalse(ep["trajectory"]["has_synthetic_process_actions"])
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
            with contextlib.redirect_stdout(io.StringIO()):
                rc = cli_main(["ingest", str(svg), "--out", str(root / "ds"), "--rights", "cc0",
                               "--license-name", "CC0-1.0", "--source-name", "fixture",
                               "--no-previews"])
                self.assertEqual(rc, 0)
                rm = cli_main(["validate", str(root / "ds")])
                self.assertEqual(rm, 0)


def make_minimal_script(source_class: str, action_source: str, with_user_correction: bool = False) -> dict:
    steps = [
        {"phase": "contours", "intention": "Create an ink layer for a simple contour study.",
         "action_source": action_source,
         "action": {"op": "add_layer", "params": {"layer_id": "L0000", "name": "Ink Lineart", "role": "ink"}}},
        {"phase": "contours", "intention": "Draw one simple contour from gesture to finish.",
         "action_source": action_source,
         "action": {"op": "draw_paths", "params": {"layer_id": "L0000", "items": [{
             "id": "contour", "subpaths": [{"closed": False, "start": [10.0, 10.0],
                                             "segments": [["L", [40.0, 40.0]]]}],
             "style": {"fill": "none", "stroke": "#111111", "stroke_width": 2.0}}]}}},
    ]
    if with_user_correction:
        steps.append({
            "phase": "correction",
            "intention": "Extend the contour slightly so it ends cleanly inside the canvas.",
            "action_source": action_source,
            "correction": {"target_step_index": 1, "source_step_index": 1,
                           "reason": "User extended the contour end point.",
                           "applied": True, "accepted": True},
            "action": {"op": "replace_shape", "params": {"layer_id": "L0000", "shape_id": "contour",
                       "item": {"id": "contour", "subpaths": [{"closed": False, "start": [10.0, 10.0],
                                "segments": [["L", [55.0, 30.0]]]}],
                                "style": {"fill": "none", "stroke": "#111111", "stroke_width": 2.0}}}},
        })
    return {
        "schema_version": SCHEMA_VERSION,
        "source_class": source_class,
        "asset_type": "test_trajectory_script",
        "intention": "Produce one editable ink contour.",
        "task": {"domain": "character_art", "instruction": "Draw one simple editable ink contour.",
                 "intent_source": "provided_by_operator", "constraints": {}, "references": []},
        "initial_state": {"canvas": {"width": 100, "height": 100, "unit": "px", "background": "#ffffff"},
                          "layers": []},
        "steps": steps,
    }


class TestTrajectoriesAndVersioning(unittest.TestCase):
    def _prov(self, **kw):
        base = dict(source_type="fixture", source_name="unit-test", source_url="local://fixture",
                    author="test", license_name="", rights_basis="unknown")
        base.update(kw)
        return base

    def _write_synth(self, root: Path, seed: int = 0) -> Path:
        script = build_synthetic_script(seed)
        data = serialize_script(script)
        ingest = ingest_trajectory_script_bytes(data, max_side=192)
        prov = self._prov(rights_basis="owned", source_type="synthetic_generator",
                          source_name="Solemn4D synthetic generator", license_name="in-house synthetic")
        return write_trajectory_package(ingest, root, "synth", f"synthetic_{seed}.json", data, prov, force=True)

    @staticmethod
    def _shapes(state: dict):
        return {(l["id"], it["id"]): it for l in state.get("layers") or []
                if l.get("kind") == "vector" for it in l.get("items") or []}

    def test_synthetic_trajectory_package_and_targeted_correction(self):
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            pkg = self._write_synth(root, 0)
            ep = json.loads((pkg / "episode.json").read_text(encoding="utf-8"))
            self.assertEqual(validate_episode(ep), [])
            self.assertEqual(validate_canonical(json.loads((pkg / "canonical.json").read_text(encoding="utf-8"))), [])
            self.assertEqual(ep["kind"], "drawing_trajectory")
            self.assertEqual(ep["source_class"], "synthetic_demonstration")
            self.assertEqual(ep["dataset_lane"], "drawing_competence")
            self.assertEqual(ep["capability_targets"], ["drawing_policy", "correction_improvement"])
            trav = ep["trajectory"]
            self.assertEqual(trav["type"], "synthetic_process")
            self.assertFalse(trav["has_human_process_actions"])
            self.assertTrue(trav["has_synthetic_process_actions"])
            self.assertTrue(trav["has_static_structure"])
            self.assertTrue(trav["has_temporal_observation"])
            self.assertEqual(len(trav["steps"]), 12)
            self.assertEqual(len(trav["corrections"]), 1)
            self.assertTrue(all(s["action_source"] == "synthetic" for s in trav["steps"]))
            self.assertEqual(trav["corrections"][0]["step_index"], 10)
            self.assertEqual(trav["corrections"][0]["target_step_index"], 3)
            self.assertIsNone(trav["corrections"][0]["accepted"])
            self.assertEqual(trav["corrections"][0]["accepted_source"], "not_human_rated")
            # Deterministic checks are numeric; human/VLM judgements stay null.
            metrics = trav["evaluation"]["metrics"]
            self.assertEqual(metrics["geometry"]["score"], 1.0)
            self.assertEqual(metrics["proportions"]["score"], 1.0)
            self.assertEqual(metrics["editability"]["score"], 1.0)
            self.assertIsNone(metrics["recognizability"]["score"])
            self.assertIsNone(metrics["visual_quality"]["score"])
            self.assertFalse(trav["evaluation"]["human_reviewed"])
            gates = ep["training_gates"]
            self.assertTrue(gates["commercial_training_use"])
            self.assertTrue(gates["has_synthetic_process_actions"])
            self.assertFalse(gates["has_observed_trajectory"])
            self.assertFalse(gates["has_human_process_actions"])
            self.assertTrue(gates["is_synthetic_demonstration"])
            self.assertTrue(gates["needs_human_review"])
            # Every observation is an actual file and the final snapshot matches canonical.
            self.assertTrue((pkg / trav["initial_observation"]["render"]).exists())
            for st in trav["steps"]:
                self.assertTrue((pkg / st["observation"]["render"]).exists())
                self.assertTrue((pkg / st["observation"]["state"]).exists())
            final = trav["final_state"]
            self.assertTrue((pkg / final["render"]).exists())
            self.assertTrue((pkg / final["state"]).exists())
            self.assertEqual(final["canonical"], "canonical.json")
            canon = json.loads((pkg / "canonical.json").read_text(encoding="utf-8"))
            snap = json.loads((pkg / final["state"]).read_text(encoding="utf-8"))
            self.assertEqual([l["id"] for l in snap["layers"]], [l["id"] for l in canon["layers"]])
            self.assertEqual([l["id"] for l in canon["layers"]], ["L0001", "L0002", "L0003"])

            # The correction changes only the raised-arm shapes; every other shape is untouched.
            s10 = json.loads((pkg / "assets/states/step-010.json").read_text(encoding="utf-8"))
            s11 = json.loads((pkg / "assets/states/step-011.json").read_text(encoding="utf-8"))
            before, after = self._shapes(s10), self._shapes(s11)
            self.assertEqual(set(before), set(after))
            changed = {k for k in before if before[k]["bbox"] != after[k]["bbox"]}
            expected = {
                ("L0000", "cons_arm_raise"),
                ("L0001", "flat_arm_raise_upper"), ("L0001", "flat_arm_raise_fore"), ("L0001", "flat_arm_raise_hand"),
                ("L0002", "ink_arm_raise_upper"), ("L0002", "ink_arm_raise_fore"), ("L0002", "ink_arm_raise_hand"),
                ("L0002", "ink_joint_raise_elbow"),
            }
            self.assertEqual(changed, expected)
            hand_before = before[("L0001", "flat_arm_raise_hand")]["bbox"]
            hand_after = after[("L0001", "flat_arm_raise_hand")]["bbox"]
            self.assertLess((hand_after[1] + hand_after[3]) / 2, (hand_before[1] + hand_before[3]) / 2)

            parts = json.loads((pkg / "derived" / "parts.json").read_text(encoding="utf-8"))["parts"]
            self.assertEqual(len(parts), 3)
            for part in parts:
                self.assertTrue(part["roi_canvas"][2] > part["roi_canvas"][0])
                for item in part["target"]["items"]:
                    for sp in item["subpaths"]:
                        self.assertTrue(all(0 <= v <= 1000 for v in sp["start"]))

    def test_trajectory_honesty_rejects_mislabelled_source(self):
        script = build_synthetic_script(0)
        script["steps"][0]["action_source"] = "observed"
        with self.assertRaises(ValueError):
            build_trajectory_from_script(script, max_side=128)

        with tempfile.TemporaryDirectory() as td:
            pkg = self._write_synth(Path(td), 0)
            ep = json.loads((pkg / "episode.json").read_text(encoding="utf-8"))
            ep["trajectory"]["has_human_process_actions"] = True
            self.assertTrue(any("synthetic" in e for e in validate_episode(ep)))
            # A claimed human process cannot be emitted by the synthetic script path.
            bad = build_synthetic_script(1)
            bad["source_class"] = "drawing_demonstration"
            with self.assertRaises(ValueError):
                build_trajectory_from_script(bad, max_side=128)

    def test_observed_and_user_scripts_keep_labels(self):
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            obs = make_minimal_script("drawing_demonstration", "observed")
            data = serialize_script(obs)
            ingest = ingest_trajectory_script_bytes(data, max_side=128)
            pkg = write_trajectory_package(ingest, root, "obs", "observed.json", data,
                                           self._prov(rights_basis="owned", license_name="in-house"))
            ep = json.loads((pkg / "episode.json").read_text(encoding="utf-8"))
            self.assertEqual(validate_episode(ep), [])
            self.assertEqual(ep["source_class"], "drawing_demonstration")
            self.assertEqual(ep["dataset_lane"], "drawing_competence")
            self.assertEqual(ep["trajectory"]["type"], "observed_process")
            self.assertTrue(ep["trajectory"]["has_human_process_actions"])
            self.assertFalse(ep["trajectory"]["has_synthetic_process_actions"])
            self.assertTrue(ep["training_gates"]["has_observed_trajectory"])
            self.assertFalse(ep["training_gates"]["has_synthetic_process_actions"])
            self.assertEqual(ep["capability_targets"], ["drawing_policy"])
            self.assertEqual(ep["trajectory"]["evaluation"]["metrics"]["geometry"]["score"], None)

            user = make_minimal_script("user_interaction", "user", with_user_correction=True)
            udata = serialize_script(user)
            uing = ingest_trajectory_script_bytes(udata, max_side=128)
            upkg = write_trajectory_package(uing, root, "user", "user.json", udata,
                                            self._prov(rights_basis="cc0", license_name="CC0-1.0"))
            uep = json.loads((upkg / "episode.json").read_text(encoding="utf-8"))
            self.assertEqual(validate_episode(uep), [])
            self.assertEqual(uep["source_class"], "user_interaction")
            self.assertEqual(uep["trajectory"]["type"], "user_process")
            self.assertTrue(uep["trajectory"]["has_human_process_actions"])
            self.assertTrue(uep["training_gates"]["is_user_interaction"])
            self.assertTrue(uep["training_gates"]["has_observed_trajectory"])
            self.assertEqual(uep["capability_targets"], ["drawing_policy", "correction_improvement"])
            self.assertEqual(uep["trajectory"]["corrections"][0]["accepted"], True)
            self.assertEqual(uep["trajectory"]["corrections"][0]["accepted_source"], "human")

    def test_versioning_immutable_hash_splits_and_tamper_check(self):
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            res = ingest_svg_bytes(SVG)
            write_art_package(res, root, "svg", "fixture.svg", SVG,
                              self._prov(rights_basis="cc0", license_name="CC0-1.0"))
            write_trajectory_package(
                ingest_trajectory_script_bytes(serialize_script(build_synthetic_script(0)), max_side=160),
                root, "synth", "s0.json", serialize_script(build_synthetic_script(0)),
                self._prov(rights_basis="owned", license_name="in-house synthetic"))
            s1pkg = self._write_synth(root, 1)
            v = create_dataset_version(root, "seed-test-v1", split_salt="unit")
            self.assertEqual(v["kind"], "dataset_version")
            self.assertEqual(v["episode_count"], 3)
            self.assertEqual(v["counts"]["by_kind"], {"drawing_trajectory": 2, "visual_asset": 1})
            self.assertEqual(v["counts"]["by_dataset_lane"], {"drawing_competence": 2, "visual_knowledge": 1})
            vpath = root / "versions" / "seed-test-v1.json"
            self.assertTrue(vpath.exists())
            pointer = json.loads((root / "dataset.json").read_text(encoding="utf-8"))
            self.assertEqual(pointer["latest_version"], "seed-test-v1")
            self.assertEqual(pointer["content_hash"], v["content_hash"])
            # Same name + same content is idempotent and does not rewrite the version.
            raw_before = vpath.read_bytes()
            v2 = create_dataset_version(root, "seed-test-v1", split_salt="unit")
            self.assertEqual(v2["content_hash"], v["content_hash"])
            self.assertEqual(vpath.read_bytes(), raw_before)
            with self.assertRaises(ValueError):
                create_dataset_version(root, "seed-test-v1", split_salt="different-salt")
            # Same split_group always maps to one split (all synthetic variants share a group).
            self.assertEqual(assign_split("group-a", "unit"), assign_split("group-a", "unit"))
            self.assertIn(assign_split("group-a", "unit"), {"train", "val", "test"})
            syn = [e for e in v["episodes"] if e["kind"] == "drawing_trajectory"]
            self.assertEqual(len({e["split_group"] for e in syn}), 1)
            self.assertEqual(len({e["split"] for e in syn}), 1)
            # Adding content changes the hash; reusing an existing name is refused.
            spkg_ep = json.loads((s1pkg / "episode.json").read_text(encoding="utf-8"))
            self.assertEqual(spkg_ep["source_class"], "synthetic_demonstration")
            write_art_package(res, root, "svg2", "fixture2.svg", SVG + b" ", self._prov(rights_basis="cc0"))
            with self.assertRaises(ValueError):
                create_dataset_version(root, "seed-test-v1", split_salt="unit")
            v3 = create_dataset_version(root, "seed-test-v2", split_salt="unit")
            self.assertNotEqual(v3["content_hash"], v["content_hash"])
            # Tampering with an artifact is detected before freezing.
            final_png = next(root.glob("*/assets/final.png"))
            final_png.write_bytes(final_png.read_bytes() + b"tamper")
            with self.assertRaises(ValueError):
                create_dataset_version(root, "seed-test-v3", split_salt="unit")

    def test_cli_synth_version_validate(self):
        with tempfile.TemporaryDirectory() as td:
            ds = Path(td) / "ds"
            with contextlib.redirect_stdout(io.StringIO()):
                self.assertEqual(cli_main(["synth-demo", "--out", str(ds), "--variants", "1",
                                           "--max-side", "160", "--force"]), 0)
                self.assertEqual(cli_main(["validate", str(ds)]), 0)
                self.assertEqual(cli_main(["version", str(ds), "--name", "cli-v1"]), 0)
                self.assertTrue((ds / "dataset.json").exists())
                self.assertEqual(cli_main(["summary", str(ds)]), 0)
                self.assertEqual(len(list(ds.glob("synth_*/episode.json"))), 1)
                # ingest-trajectory CLI path with an explicit script file
                script_path = Path(td) / "script.json"
                script_path.write_bytes(serialize_script(build_synthetic_script(1)))
                ds2 = Path(td) / "ds2"
                self.assertEqual(cli_main(["ingest-trajectory", str(script_path), "--out", str(ds2),
                                           "--rights", "owned", "--license-name", "in-house synthetic",
                                           "--max-side", "128", "--force"]), 0)
                self.assertEqual(cli_main(["validate", str(ds2)]), 0)
            ep = json.loads(next(ds2.glob("traj_*/episode.json")).read_text(encoding="utf-8"))
            self.assertEqual(ep["source_class"], "synthetic_demonstration")
            self.assertEqual(ep["trajectory"]["type"], "synthetic_process")


if __name__ == "__main__":
    unittest.main()
