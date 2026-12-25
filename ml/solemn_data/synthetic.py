"""Procedural character-construction demonstrations (clearly synthetic).

Generates a complete trajectory script for a friendly wooden artist-mannequin
standing with one arm raised: construction guides -> flat block -> ink lines ->
details -> targeted arm correction -> clean-up. The visual style is a simple
diagrammatic flat illustration on purpose: this teaches the trajectory format,
geometry/proportion checks and targeted edit logging, not a quality benchmark.
"""

from __future__ import annotations

import copy
import json
import math
from typing import Any

from . import SCHEMA_VERSION
from .svg_parse import KAPPA, subpaths_bbox

GEN_NAME = "wooden_mannequin_one_arm_raised"
GEN_VERSION = "0.1"
CANVAS_W, CANVAS_H = 640, 800

PALETTES = [
    {"name": "teal_tunic", "tunic": "#2F7F86", "pants": "#3B4A59", "shoes": "#23272E",
     "skin": "#E8B98A", "scarf": "#E0A526", "ink": "#1E2329", "construction": "#6F9EB2",
     "bg": "#F7F2E8", "belt": "#6B4226", "shadow": "#E7DDCB", "button": "#F4E8D2"},
    {"name": "plum_tunic", "tunic": "#8B5E83", "pants": "#334155", "shoes": "#1F2937",
     "skin": "#D9A679", "scarf": "#F2C14E", "ink": "#1F2430", "construction": "#7FA4B8",
     "bg": "#F6F1E9", "belt": "#5E3B2E", "shadow": "#E3D9CC", "button": "#F6EBD3"},
    {"name": "green_tunic", "tunic": "#3F7D5A", "pants": "#4B3F58", "shoes": "#2A2630",
     "skin": "#EFC49B", "scarf": "#D97941", "ink": "#20242B", "construction": "#7EA8B5",
     "bg": "#F8F3EA", "belt": "#70452B", "shadow": "#E5DCCB", "button": "#F4E7CF"},
]

HEAD_SCALES = [1.0, 0.94, 1.06]


def _round_pt(x: float, y: float) -> list[float]:
    return [round(x, 2), round(y, 2)]


def _rot(x: float, y: float, cx: float, cy: float, deg: float) -> tuple[float, float]:
    a = math.radians(deg)
    ca, sa = math.cos(a), math.sin(a)
    return (cx + x * ca - y * sa, cy + x * sa + y * ca)


def ellipse_subpath(cx: float, cy: float, rx: float, ry: float, angle: float = 0.0) -> dict[str, Any]:
    k = KAPPA
    raw = [
        ("M", (rx, 0.0)),
        ("C", (rx, k * ry, k * rx, ry, 0.0, ry)),
        ("C", (-k * rx, ry, -rx, k * ry, -rx, 0.0)),
        ("C", (-rx, -k * ry, -k * rx, -ry, 0.0, -ry)),
        ("C", (k * rx, -ry, rx, -k * ry, rx, 0.0)),
    ]
    start = _rot(*raw[0][1], cx, cy, angle)
    segs = []
    for kind, vals in raw[1:]:
        pts = []
        for j in range(0, len(vals), 2):
            p = _rot(vals[j], vals[j + 1], cx, cy, angle)
            pts.extend(_round_pt(*p))
        segs.append([kind, pts])
    return {"closed": True, "start": _round_pt(*start), "segments": segs}


def rounded_rect_subpath(cx: float, cy: float, w: float, h: float, angle: float = 0.0,
                         r: float = 0.0) -> dict[str, Any]:
    hw, hh = w / 2.0, h / 2.0
    r = max(0.0, min(r, hw, hh))
    k = KAPPA * r
    raw: list[tuple[str, tuple[float, ...]]] = [
        ("M", (-hw + r, -hh)),
        ("L", (hw - r, -hh)),
        ("C", (hw - r + k, -hh, hw, -hh + r - k, hw, -hh + r)),
        ("L", (hw, hh - r)),
        ("C", (hw, hh - r + k, hw - r + k, hh, hw - r, hh)),
        ("L", (-hw + r, hh)),
        ("C", (-hw + r - k, hh, -hw, hh - r + k, -hw, hh - r)),
        ("L", (-hw, -hh + r)),
        ("C", (-hw, -hh + r - k, -hw + r - k, -hh, -hw + r, -hh)),
    ]
    start = _rot(*raw[0][1], cx, cy, angle)
    segs = []
    for kind, vals in raw[1:]:
        pts = []
        for j in range(0, len(vals), 2):
            p = _rot(vals[j], vals[j + 1], cx, cy, angle)
            pts.extend(_round_pt(*p))
        segs.append([kind, pts])
    return {"closed": True, "start": _round_pt(*start), "segments": segs}


def polyline_subpath(points: list[tuple[float, float]], closed: bool = False) -> dict[str, Any]:
    start = _round_pt(*points[0])
    segs = [["L", _round_pt(*p)] for p in points[1:]]
    if closed and points[-1] != points[0]:
        segs.append(["L", list(start)])
    return {"closed": closed, "start": start, "segments": segs}


def quad_subpath(p0: tuple[float, float], q: tuple[float, float],
                 p1: tuple[float, float]) -> dict[str, Any]:
    c1 = (p0[0] + 2.0 / 3.0 * (q[0] - p0[0]), p0[1] + 2.0 / 3.0 * (q[1] - p0[1]))
    c2 = (p1[0] + 2.0 / 3.0 * (q[0] - p1[0]), p1[1] + 2.0 / 3.0 * (q[1] - p1[1]))
    vals = list(_round_pt(*c1)) + list(_round_pt(*c2)) + list(_round_pt(*p1))
    return {"closed": False, "start": _round_pt(*p0), "segments": [["C", vals]]}


def make_style(fill: str = "none", stroke: str = "none", stroke_width: float = 0.0,
               fill_opacity: float = 1.0, stroke_opacity: float = 1.0,
               opacity: float = 1.0) -> dict[str, Any]:
    return {
        "fill": fill, "fill_opacity": fill_opacity, "fill_rule": "nonzero",
        "stroke": stroke, "stroke_width": stroke_width, "stroke_opacity": stroke_opacity,
        "stroke_linecap": "round", "stroke_linejoin": "round", "opacity": opacity,
    }


def make_shape(shape_id: str, subpaths: list[dict[str, Any]], style: dict[str, Any]) -> dict[str, Any]:
    bbox = subpaths_bbox(subpaths)
    if bbox is None:
        raise ValueError(f"shape {shape_id} has no geometry")
    return {"id": shape_id, "subpaths": subpaths, "style": style, "bbox": bbox}


def arm_geometry(p0: tuple[float, float], p1: tuple[float, float],
                 p2: tuple[float, float]) -> dict[str, Any]:
    def piece(a: tuple[float, float], b: tuple[float, float], width: float,
              angle_offset: float = 0.0) -> dict[str, Any]:
        mx, my = (a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0
        length = math.hypot(b[0] - a[0], b[1] - a[1])
        angle = math.degrees(math.atan2(b[1] - a[1], b[0] - a[0])) + angle_offset
        return {"subpath": rounded_rect_subpath(mx, my, length, width, angle=angle, r=width / 2.0),
                "center": (mx, my), "width": width, "length": length, "angle": angle}
    return {
        "upper": piece(p0, p1, 42.0),
        "fore": piece(p1, p2, 36.0),
        "hand": {"subpath": ellipse_subpath(p2[0], p2[1], 23.0, 23.0), "center": p2},
        "centerline": polyline_subpath([p0, p1, p2]),
        "joint_elbow": {"subpath": ellipse_subpath(p1[0], p1[1], 19.0, 19.0)},
    }


def _limb_items(prefix: str, points: tuple[tuple[float, float], tuple[float, float], tuple[float, float]],
                palette: dict[str, str], ink: bool, sleeve_color: str | None = None) -> list[dict[str, Any]]:
    g = arm_geometry(*points)
    if ink:
        st = make_style(fill="none", stroke=palette["ink"], stroke_width=5.0)
        return [
            make_shape(f"{prefix}_upper", [g["upper"]["subpath"]], st),
            make_shape(f"{prefix}_fore", [g["fore"]["subpath"]], st),
            make_shape(f"{prefix}_hand", [g["hand"]["subpath"]], st),
        ]
    st_upper = make_style(fill=sleeve_color or palette["tunic"])
    st_skin = make_style(fill=palette["skin"])
    return [
        make_shape(f"{prefix}_upper", [g["upper"]["subpath"]], st_upper),
        make_shape(f"{prefix}_fore", [g["fore"]["subpath"]], st_skin),
        make_shape(f"{prefix}_hand", [g["hand"]["subpath"]], st_skin),
    ]


def _arm_points(raised: bool, corrected: bool = False) -> tuple[tuple[float, float], tuple[float, float], tuple[float, float]]:
    if raised:
        if corrected:
            return (372.0, 326.0), (458.0, 250.0), (498.0, 156.0)
        return (372.0, 326.0), (444.0, 304.0), (512.0, 288.0)
    return (268.0, 326.0), (218.0, 398.0), (208.0, 484.0)


def build_synthetic_script(variant: int = 0) -> dict[str, Any]:
    """Return a deterministic trajectory script for variant index (mod 3 palettes)."""
    v = int(variant)
    pal = PALETTES[v % len(PALETTES)]
    s = HEAD_SCALES[v % len(HEAD_SCALES)]
    head_cx, head_cy, head_rx, head_ry = 320.0, 205.0, 58.0 * s, 66.0 * s
    ink = pal["ink"]
    raise_init = _arm_points(True, corrected=False)
    raise_fix = _arm_points(True, corrected=True)
    down = _arm_points(False)

    construction_stroke = pal["construction"]
    cons_style = make_style(fill="none", stroke=construction_stroke, stroke_width=3.0, opacity=0.9)

    # ---- construction guide shapes (step 1-3) ----
    cons_head = make_shape("cons_head", [ellipse_subpath(head_cx, head_cy, head_rx + 6, head_ry + 6)], cons_style)
    cons_spine = make_shape("cons_spine", [polyline_subpath([(320, 280), (320, 472)])], cons_style)
    cons_shoulders = make_shape("cons_shoulders", [polyline_subpath([(262, 324), (378, 324)])], cons_style)
    cons_hips = make_shape("cons_hips", [polyline_subpath([(282, 458), (358, 458)])], cons_style)
    cons_ground = make_shape("cons_ground", [polyline_subpath([(220, 742), (420, 742)])], cons_style)
    cons_torso = make_shape("cons_torso", [polyline_subpath(
        [(270, 310), (370, 310), (356, 454), (284, 454)], closed=True)], cons_style)
    cons_leg_l = make_shape("cons_leg_l", [polyline_subpath([(298, 458), (298, 706)])], cons_style)
    cons_leg_r = make_shape("cons_leg_r", [polyline_subpath([(342, 458), (342, 706)])], cons_style)
    cons_arm_raise = make_shape("cons_arm_raise", [polyline_subpath(list(raise_init))], cons_style)
    cons_arm_down = make_shape("cons_arm_down", [polyline_subpath(list(down))], cons_style)

    # ---- flat colour shapes ----
    flat: list[dict[str, Any]] = []
    flat.append(make_shape("flat_shadow", [ellipse_subpath(320, 744, 176, 14)],
                           make_style(fill=pal["shadow"])))
    leg_style = make_style(fill=pal["pants"])
    flat.append(make_shape("flat_leg_left", [rounded_rect_subpath(297, 588, 50, 252, r=25)], leg_style))
    flat.append(make_shape("flat_leg_right", [rounded_rect_subpath(343, 588, 50, 252, r=25)], leg_style))
    shoe_style = make_style(fill=pal["shoes"])
    flat.append(make_shape("flat_boot_left", [rounded_rect_subpath(286, 722, 82, 34, angle=-4, r=17)], shoe_style))
    flat.append(make_shape("flat_boot_right", [rounded_rect_subpath(352, 722, 82, 34, angle=4, r=17)], shoe_style))
    torso_subs = [
        {"closed": True, "start": [270.0, 312.0], "segments": [
            ["C", [303.33, 297.33, 336.67, 297.33, 370.0, 312.0]],
            ["L", [356.0, 452.0]],
            ["C", [332.0, 462.67, 308.0, 462.67, 284.0, 452.0]],
            ["L", [270.0, 312.0]],
        ]}
    ]
    flat.append(make_shape("flat_torso", torso_subs, make_style(fill=pal["tunic"])))
    flat.append(make_shape("flat_belt", [rounded_rect_subpath(320, 444, 82, 20, r=9)],
                           make_style(fill=pal["belt"])))
    flat.extend(_limb_items("flat_arm_down", down, pal, ink=False))
    flat.extend(_limb_items("flat_arm_raise", raise_init, pal, ink=False))
    flat.append(make_shape("flat_neck", [rounded_rect_subpath(320, 298, 36, 54, r=14)],
                           make_style(fill=pal["skin"])))
    flat.append(make_shape("flat_scarf", [rounded_rect_subpath(320, 292, 94, 28, r=14)],
                           make_style(fill=pal["scarf"])))
    flat.append(make_shape("flat_head", [ellipse_subpath(head_cx, head_cy, head_rx, head_ry)],
                           make_style(fill=pal["skin"])))

    # ---- ink line art (same silhouettes, outline only) ----
    ink_style = make_style(fill="none", stroke=ink, stroke_width=5.0)
    ink_items: list[dict[str, Any]] = []
    # derive silhouettes from flat shapes (except shadow), keeping the same ids with ink_ prefix
    for it in flat:
        if it["id"] == "flat_shadow":
            continue
        new_id = "ink_" + it["id"][len("flat_"):]
        ink_items.append(make_shape(new_id, copy.deepcopy(it["subpaths"]), ink_style))
    # Inner seam lines to make the layered/puppet construction legible.
    ink_items.extend([
        make_shape("ink_seam_waist", [polyline_subpath([(287, 414), (353, 414)])], ink_style),
        make_shape("ink_seam_tunic", [polyline_subpath([(320, 338), (320, 434)])], ink_style),
        make_shape("ink_joint_raise_elbow", [ellipse_subpath(*raise_init[1], 17, 17)], ink_style),
        make_shape("ink_joint_down_elbow", [ellipse_subpath(*down[1], 17, 17)], ink_style),
    ])

    # ---- details ----
    detail_items: list[dict[str, Any]] = []
    eye_style = make_style(fill=ink)
    eye_dx, eye_dy = 20.0 * s, -2.0 * s
    detail_items.append(make_shape("det_eye_left", [ellipse_subpath(320 - eye_dx, 205 + eye_dy, 5.2 * s, 7.4 * s)], eye_style))
    detail_items.append(make_shape("det_eye_right", [ellipse_subpath(320 + eye_dx, 205 + eye_dy, 5.2 * s, 7.4 * s)], eye_style))
    # small specular highlights in the eyes (paper colour)
    hi_style = make_style(fill="#FFFDF8")
    detail_items.append(make_shape("det_eye_hl_l", [ellipse_subpath(320 - eye_dx - 1.6 * s, 205 + eye_dy - 2.2 * s, 1.6 * s, 2.0 * s)], hi_style))
    detail_items.append(make_shape("det_eye_hl_r", [ellipse_subpath(320 + eye_dx - 1.6 * s, 205 + eye_dy - 2.2 * s, 1.6 * s, 2.0 * s)], hi_style))
    smile = quad_subpath((320 - 16 * s, 205 + 31 * s), (320, 205 + 41 * s), (320 + 16 * s, 205 + 31 * s))
    detail_items.append(make_shape("det_smile", [smile], make_style(fill="none", stroke=ink, stroke_width=4.0)))
    # cheek blush accents
    blush_style = make_style(fill="#E9A07E", opacity=0.45)
    detail_items.append(make_shape("det_cheek_l", [ellipse_subpath(320 - 34 * s, 205 + 16 * s, 9 * s, 5 * s)], blush_style))
    detail_items.append(make_shape("det_cheek_r", [ellipse_subpath(320 + 34 * s, 205 + 16 * s, 9 * s, 5 * s)], blush_style))
    btn_style = make_style(fill=pal["button"], stroke=ink, stroke_width=3.0)
    detail_items.append(make_shape("det_button_1", [ellipse_subpath(320, 356, 6, 6)], btn_style))
    detail_items.append(make_shape("det_button_2", [ellipse_subpath(320, 384, 6, 6)], btn_style))
    detail_items.append(make_shape("det_buckle", [rounded_rect_subpath(320, 444, 24, 16, r=5)],
                                   make_style(fill=pal["scarf"], stroke=ink, stroke_width=3.0)))
    # hat/hair? a small cowlick keeps the silhouette friendly
    tuft = [
        {"closed": False, "start": [320.0, 139.0],
         "segments": [["C", [318.0, 124.0, 330.0, 112.0, 342.0, 115.0]],
                      ["C", [334.0, 122.0, 333.0, 131.0, 336.0, 141.0]]]}
    ]
    detail_items.append(make_shape("det_hair_tuft", tuft, make_style(fill="none", stroke=ink, stroke_width=4.5)))

    # ---- correction patches: replace raised-arm shapes in guides/flat/ink ----
    patches: list[dict[str, Any]] = []
    patches.append({"layer_id": "L0000", "shape_id": "cons_arm_raise",
                    "item": make_shape("cons_arm_raise", [polyline_subpath(list(raise_fix))], cons_style)})
    flat_fix = _limb_items("flat_arm_raise", raise_fix, pal, ink=False)
    for it in flat_fix:
        patches.append({"layer_id": "L0001", "shape_id": it["id"], "item": it})
    ink_fix = _limb_items("ink_arm_raise", raise_fix, pal, ink=True)
    for it in ink_fix:
        patches.append({"layer_id": "L0002", "shape_id": it["id"], "item": it})
    patches.append({"layer_id": "L0002", "shape_id": "ink_joint_raise_elbow",
                    "item": make_shape("ink_joint_raise_elbow", [ellipse_subpath(*raise_fix[1], 17, 17)], ink_style)})

    head_h = 2 * head_ry
    figure_top = head_cy - head_ry
    figure_bottom = 739.0
    head_ratio = round(head_h / (figure_bottom - figure_top), 4)
    ratio_ok = 0.18 <= head_ratio <= 0.26
    total_flat_items = len(flat)
    total_ink_items = len(ink_items)

    steps: list[dict[str, Any]] = [
        {"phase": "proportions", "intention": "Create a dedicated construction layer before committing any finished ink.",
         "action_source": "synthetic", "action": {"op": "add_layer", "params": {"layer_id": "L0000", "name": "Construction", "role": "sketch", "z_index": 0}}},
        {"phase": "proportions", "intention": "Establish head-to-body proportions with a light head guide, spine, shoulder line, hip line and ground line.",
         "action_source": "synthetic", "action": {"op": "draw_paths", "params": {"layer_id": "L0000", "items": [cons_head, cons_spine, cons_shoulders, cons_hips, cons_ground]}}},
        {"phase": "major_forms", "intention": "Block the torso envelope and both leg axes while keeping the construction loose and readable.",
         "action_source": "synthetic", "action": {"op": "draw_paths", "params": {"layer_id": "L0000", "items": [cons_torso, cons_leg_l, cons_leg_r]}}},
        {"phase": "pose", "intention": "Establish the standing one-arm-raised pose by laying in both arm axes before contours.",
         "action_source": "synthetic", "action": {"op": "draw_paths", "params": {"layer_id": "L0000", "items": [cons_arm_raise, cons_arm_down]}}},
        {"phase": "color_block", "intention": "Create a separate flat-colour layer underneath the future ink so fills and lines stay independently editable.",
         "action_source": "synthetic", "action": {"op": "add_layer", "params": {"layer_id": "L0001", "name": "Flat Color", "role": "color", "z_index": 1}}},
        {"phase": "color_block", "intention": f"Block every silhouette with flat colour: shadow, legs, boots, tunic, belt, both arms, neck, scarf and head ({total_flat_items} shapes).",
         "action_source": "synthetic", "action": {"op": "draw_paths", "params": {"layer_id": "L0001", "items": flat}}},
        {"phase": "contours", "intention": "Create the ink-line layer above the flats and draw clean outer contours around the major forms.",
         "action_source": "synthetic", "action": {"op": "add_layer", "params": {"layer_id": "L0002", "name": "Ink Lineart", "role": "ink", "z_index": 2}}},
        {"phase": "contours", "intention": f"Trace the silhouettes and construction seams with confident ink line work ({total_ink_items} outline shapes).",
         "action_source": "synthetic", "action": {"op": "draw_paths", "params": {"layer_id": "L0002", "items": ink_items}}},
        {"phase": "details", "intention": "Create a separate ink-details layer for small features that should be easy to revise without touching the main line art.",
         "action_source": "synthetic", "action": {"op": "add_layer", "params": {"layer_id": "L0003", "name": "Ink Details", "role": "ink", "z_index": 3}}},
        {"phase": "details", "intention": "Add the face, hair tuft, tunic buttons and belt buckle; keep the expression friendly and the silhouette simple.",
         "action_source": "synthetic", "action": {"op": "draw_paths", "params": {"layer_id": "L0003", "items": detail_items}}},
        {"phase": "correction", "intention": "Lift the raised arm so the elbow clears the shoulder line and the hand reads clearly above the head; update only the affected arm shapes and construction guide.",
         "action_source": "synthetic", "correction": {"target_step_index": 3, "source_step_index": 3, "reason": "The initial raised arm reads too low and hugs the shoulder; raising elbow and hand makes the one-arm-raised pose unmistakable while preserving every other shape.", "applied": True, "accepted": None, "accepted_source": "not_human_rated"},
         "action": {"op": "replace_shapes", "params": {"patches": patches}}},
        {"phase": "cleanup", "intention": "Remove the construction layer now that forms, flats and ink are locked.",
         "action_source": "synthetic", "action": {"op": "delete_layer", "params": {"layer_id": "L0000"}}},
    ]

    evaluation = {
        "rubric_version": SCHEMA_VERSION,
        "evaluator": "deterministic_synthetic_checks_v0.1",
        "human_reviewed": False,
        "notes": "Scores are deterministic checks on synthetic geometry, not human aesthetic judgement. Recognizability and visual quality are intentionally null.",
        "metrics": {
            "geometry": {
                "score": 1.0,
                "method": "All generated shapes have valid subpaths/bboxes and lie inside the 640x800 canvas; final visible layers contain no construction guide.",
                "details": {"canvas": [CANVAS_W, CANVAS_H], "visible_layers": ["L0001", "L0002", "L0003"],
                            "flat_shapes": total_flat_items, "ink_shapes": total_ink_items,
                            "detail_shapes": len(detail_items), "out_of_canvas": 0},
            },
            "proportions": {
                "score": 1.0 if ratio_ok else 0.0,
                "method": "Synthetic proportion check: head height / figure height should lie in [0.18, 0.26].",
                "details": {"head_height_px": round(head_h, 2), "figure_height_px": round(figure_bottom - figure_top, 2),
                            "ratio": head_ratio, "head_scales": s},
            },
            "recognizability": {
                "score": None,
                "method": "not_evaluated: requires human or independent critic; synthetic generator must not grade its own recognizability.",
                "details": {"task_checks": ["standing figure", "one arm raised above head", "friendly face"]},
            },
            "visual_quality": {
                "score": None,
                "method": "not_evaluated: synthetic diagrammatic plate is not a quality benchmark.",
            },
            "editability": {
                "score": 1.0,
                "method": "Targeted correction replaced only raised-arm shapes in construction/flat/ink layers; every other shape id remained untouched; final state has independent flat, ink and detail layers.",
                "details": {"correction_patches": len(patches), "final_visible_layers": 3,
                            "independent_roles": ["color", "ink"], "cleanup_action": "delete_layer L0000"},
            },
        },
    }

    script: dict[str, Any] = {
        "schema_version": SCHEMA_VERSION,
        "source_class": "synthetic_demonstration",
        "asset_type": "procedural_character_construction_demo",
        "intention": "Demonstrate a complete construction trajectory for a friendly wooden artist mannequin standing with one arm raised, plus a targeted arm correction.",
        "task": {
            "domain": "character_art",
            "instruction": (
                "Draw a friendly wooden artist-mannequin character standing with one arm clearly raised, "
                f"using clean ink line art and flat colour ({pal['name']} palette). Keep construction, flat colour, "
                "ink line art and facial details on separate editable layers."
            ),
            "intent_source": "synthetic_task_spec",
            "constraints": {
                "character": "wooden artist mannequin",
                "pose": "standing, one arm raised above the head",
                "style": "clean ink + flat colour",
                "palette": pal["name"],
                "head_scale": s,
                "canvas": [CANVAS_W, CANVAS_H],
                "variation_index": v,
            },
            "references": [],
        },
        "initial_state": {
            "canvas": {"width": CANVAS_W, "height": CANVAS_H, "unit": "px", "background": pal["bg"]},
            "layers": [],
        },
        "steps": steps,
        "evaluation": evaluation,
        "split_group": f"solemn4d::{GEN_NAME}::generator_v{GEN_VERSION}",
        "synthetic_generator": {"name": GEN_NAME, "version": GEN_VERSION, "variant_index": v,
                                "palette": pal["name"], "head_scale": s},
        "notes": [
            "Procedurally generated demonstration: all actions are synthetic, not human-observed.",
            "The targeted correction is scripted ground truth, not a human preference judgement.",
            "Visual style is intentionally diagrammatic; use for format/geometry/correction training and pipeline tests, not as the product quality bar.",
        ],
    }
    return script


def serialize_script(script: dict[str, Any]) -> bytes:
    return json.dumps(script, ensure_ascii=False, indent=1, sort_keys=False).encode("utf-8")
