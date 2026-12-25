"""SVG parsing into canonical paths (all geometry in canvas units).

No external SVG library is required. Supports paths (M/L/H/V/C/S/Q/T/A/Z with
arcs converted to cubics), basic shapes, inline presentation attributes,
simple CSS class/id/tag rules, and affine transforms. Embedded rasters,
text and filters are recorded as warnings; they are not turned into vector
data.
"""

from __future__ import annotations

import math
import re
import xml.etree.ElementTree as ET
from typing import Any, Iterable, Optional

NUMBER_RE = re.compile(r"[-+]?(?:\d*\.\d+|\d+\.?)(?:[eE][-+]?\d+)?")
TRANSFORM_RE = re.compile(r"([a-zA-Z]+)\s*\(([^)]*)\)")
KAPPA = 0.5522847498307936
SHAPE_TAGS = {"path", "rect", "circle", "ellipse", "line", "polyline", "polygon"}
SKIP_TAGS = {"defs", "style", "title", "desc", "metadata", "clipPath", "mask", "pattern",
             "linearGradient", "radialGradient", "filter", "symbol", "marker", "script"}
INHERITED = ("fill", "fill-opacity", "fill-rule", "stroke", "stroke-width", "stroke-opacity",
             "stroke-linecap", "stroke-linejoin", "stroke-miterlimit", "color", "visibility")
STYLE_DEFAULTS = {
    "fill": "#000000",
    "fill-opacity": "1",
    "fill-rule": "nonzero",
    "stroke": "none",
    "stroke-width": "1",
    "stroke-opacity": "1",
    "stroke-linecap": "butt",
    "stroke-linejoin": "miter",
    "color": "#000000",
}


def local(tag: str) -> str:
    return tag.rsplit("}", 1)[-1]


def _num(v: Any, default: float = 0.0) -> float:
    if v is None:
        return default
    try:
        m = NUMBER_RE.search(str(v))
        return float(m.group(0)) if m else default
    except Exception:
        return default


def _nums(s: str) -> list[float]:
    return [float(x) for x in NUMBER_RE.findall(s or "")]


# ---------------------------------------------------------------------------
# Affine transforms: (a, b, c, d, e, f) maps x' = a*x + c*y + e, y' = b*x + d*y + f
# ---------------------------------------------------------------------------

IDENTITY = (1.0, 0.0, 0.0, 1.0, 0.0, 0.0)


def mat_mul(m: tuple, n: tuple) -> tuple:
    a, b, c, d, e, f = m
    A, B, C, D, E, F = n
    return (
        a * A + c * B,
        b * A + d * B,
        a * C + c * D,
        b * C + d * D,
        a * E + c * F + e,
        b * E + d * F + f,
    )


def apply_mat(m: tuple, x: float, y: float) -> tuple[float, float]:
    a, b, c, d, e, f = m
    return (a * x + c * y + e, b * x + d * y + f)


def parse_transform(s: Optional[str]) -> tuple:
    m = IDENTITY
    if not s:
        return m
    for name, raw in TRANSFORM_RE.findall(s):
        v = _nums(raw)
        name = name.lower()
        if name == "matrix" and len(v) >= 6:
            t = tuple(v[:6])
        elif name == "translate":
            tx = v[0] if v else 0.0
            ty = v[1] if len(v) > 1 else 0.0
            t = (1, 0, 0, 1, tx, ty)
        elif name == "scale":
            sx = v[0] if v else 1.0
            sy = v[1] if len(v) > 1 else sx
            t = (sx, 0, 0, sy, 0, 0)
        elif name == "rotate":
            ang = math.radians(v[0] if v else 0.0)
            ca, sa = math.cos(ang), math.sin(ang)
            r = (ca, sa, -sa, ca, 0, 0)
            if len(v) >= 3:
                cx, cy = v[1], v[2]
                t = mat_mul(mat_mul((1, 0, 0, 1, cx, cy), r), (1, 0, 0, 1, -cx, -cy))
            else:
                t = r
        elif name == "skewx":
            t = (1, 0, math.tan(math.radians(v[0] if v else 0.0)), 1, 0, 0)
        elif name == "skewy":
            t = (1, math.tan(math.radians(v[0] if v else 0.0)), 0, 1, 0, 0)
        else:
            continue
        m = mat_mul(m, t)
    return m


# ---------------------------------------------------------------------------
# Path parsing to absolute subpaths, then cubic conversion
# ---------------------------------------------------------------------------

class _Scanner:
    def __init__(self, text: str):
        self.s = text
        self.i = 0
        self.n = len(text)

    def skip(self) -> None:
        while self.i < self.n and self.s[self.i] in " \t\r\n,":
            self.i += 1

    def done(self) -> bool:
        self.skip()
        return self.i >= self.n

    def peek_cmd(self) -> Optional[str]:
        self.skip()
        return self.s[self.i] if self.i < self.n and self.s[self.i].isalpha() else None

    def read_cmd(self) -> str:
        self.skip()
        ch = self.s[self.i]
        self.i += 1
        return ch

    def has_number_ahead(self) -> bool:
        self.skip()
        if self.i >= self.n:
            return False
        ch = self.s[self.i]
        return ch.isdigit() or ch in "+-."

    def number(self) -> float:
        self.skip()
        m = NUMBER_RE.match(self.s, self.i)
        if not m:
            raise ValueError(f"expected number at {self.i} in path")
        self.i = m.end()
        return float(m.group(0))

    def flag(self) -> int:
        self.skip()
        if self.i >= self.n or self.s[self.i] not in "01":
            raise ValueError(f"expected arc flag at {self.i} in path")
        v = int(self.s[self.i])
        self.i += 1
        return v


def _angle(ux: float, uy: float, vx: float, vy: float) -> float:
    dot = ux * vx + uy * vy
    n = math.hypot(ux, uy) * math.hypot(vx, vy)
    if n == 0:
        return 0.0
    c = max(-1.0, min(1.0, dot / n))
    ang = math.acos(c)
    return -ang if (ux * vy - uy * vx) < 0 else ang


def _arc_to_cubics(x0: float, y0: float, rx: float, ry: float, phi_deg: float,
                   large_arc: int, sweep: int, x1: float, y1: float) -> list[list[float]]:
    """Endpoint-parameterised SVG arc -> list of cubic [c1x,c1y,c2x,c2y,x,y]."""
    if (x0, y0) == (x1, y1):
        return []
    rx, ry = abs(rx), abs(ry)
    if rx == 0 or ry == 0:
        return [[x0, y0, x1, y1, x1, y1]]
    phi = math.radians(phi_deg % 360.0)
    cp, sp = math.cos(phi), math.sin(phi)
    dx, dy = (x0 - x1) / 2.0, (y0 - y1) / 2.0
    xp = cp * dx + sp * dy
    yp = -sp * dx + cp * dy
    lam = (xp * xp) / (rx * rx) + (yp * yp) / (ry * ry)
    if lam > 1.0:
        s = math.sqrt(lam)
        rx *= s
        ry *= s
    num = (rx * rx * ry * ry - rx * rx * yp * yp - ry * ry * xp * xp)
    den = (rx * rx * yp * yp + ry * ry * xp * xp)
    coef = 0.0
    if den > 0:
        coef = math.sqrt(max(0.0, num / den))
    if large_arc == sweep:
        coef = -coef
    cxp = coef * rx * yp / ry
    cyp = -coef * ry * xp / rx
    cx = cp * cxp - sp * cyp + (x0 + x1) / 2.0
    cy = sp * cxp + cp * cyp + (y0 + y1) / 2.0
    t1 = _angle(1, 0, (xp - cxp) / rx, (yp - cyp) / ry)
    dt = _angle((xp - cxp) / rx, (yp - cyp) / ry, (-xp - cxp) / rx, (-yp - cyp) / ry)
    if not sweep and dt > 0:
        dt -= 2.0 * math.pi
    elif sweep and dt < 0:
        dt += 2.0 * math.pi
    n = max(1, int(math.ceil(abs(dt) / (math.pi / 2.0))))
    delta = dt / n
    alpha = 4.0 / 3.0 * math.tan(delta / 4.0)
    out: list[list[float]] = []

    def point(t: float) -> tuple[float, float]:
        x = cx + rx * math.cos(t) * cp - ry * math.sin(t) * sp
        y = cy + rx * math.cos(t) * sp + ry * math.sin(t) * cp
        return x, y

    for k in range(n):
        a1 = t1 + k * delta
        a2 = a1 + delta
        p1 = point(a1)
        p2 = point(a2)
        # derivative direction at t (scaled by rx/ry already handled)
        d1x = -rx * math.sin(a1) * cp - ry * math.cos(a1) * sp
        d1y = -rx * math.sin(a1) * sp + ry * math.cos(a1) * cp
        d2x = -rx * math.sin(a2) * cp - ry * math.cos(a2) * sp
        d2y = -rx * math.sin(a2) * sp + ry * math.cos(a2) * cp
        out.append([p1[0] + alpha * d1x, p1[1] + alpha * d1y,
                    p2[0] - alpha * d2x, p2[1] - alpha * d2y, p2[0], p2[1]])
    return out


def parse_path_to_subpaths(d: str, matrix: tuple = IDENTITY) -> list[dict]:
    """Parse SVG path d into absolute, canvas-space subpaths.

    Each subpath: {"closed": bool, "start": [x,y], "segments": [["L",[x,y]] | ["C",[x1,y1,x2,y2,x,y]]]}.
    The arc syntax is fully flattened to cubics; Q/T/S are likewise converted.
    """
    sc = _Scanner(d or "")
    subpaths: list[dict] = []
    cur: Optional[dict] = None
    x = y = 0.0
    sx = sy = 0.0
    prev_abs = ""
    last_cubic_cp2: Optional[tuple[float, float]] = None
    last_quad_ctrl: Optional[tuple[float, float]] = None
    cmd: Optional[str] = None
    first_move_of_run = True

    def start_new(nx: float, ny: float) -> None:
        nonlocal cur, sx, sy
        cur = {"closed": False, "start": [nx, ny], "segments": []}
        subpaths.append(cur)
        sx, sy = nx, ny

    def emit_line(nx: float, ny: float, ctrl_reset: bool = True) -> None:
        nonlocal x, y, last_cubic_cp2, last_quad_ctrl
        if cur is None:
            start_new(x, y)
        cur["segments"].append(["L", [nx, ny]])
        x, y = nx, ny
        if ctrl_reset:
            last_cubic_cp2 = None
            last_quad_ctrl = None

    def emit_cubic(c1x: float, c1y: float, c2x: float, c2y: float, nx: float, ny: float) -> None:
        nonlocal x, y, last_cubic_cp2, last_quad_ctrl
        if cur is None:
            start_new(x, y)
        cur["segments"].append(["C", [c1x, c1y, c2x, c2y, nx, ny]])
        x, y = nx, ny
        last_cubic_cp2 = (c2x, c2y)
        last_quad_ctrl = None

    try:
        while not sc.done():
            ch = sc.peek_cmd()
            if ch is not None:
                cmd = sc.read_cmd()
                if sc.done() or sc.peek_cmd() is not None:
                    # command with no args (usually Z) or a new command immediately after
                    if cmd in "Zz":
                        pass
                    else:
                        raise ValueError(f"command {cmd} missing arguments")
                first_move_of_run = True
            else:
                if cmd is None:
                    raise ValueError("path data has numbers before any command")
                if cmd == "M":
                    cmd = "L"
                elif cmd == "m":
                    cmd = "l"
            if cmd in "Zz":
                if cur is not None:
                    cur["closed"] = True
                x, y = sx, sy
                prev_abs = "Z"
                last_cubic_cp2 = None
                last_quad_ctrl = None
                continue
            if cmd in "Mm":
                nx, ny = sc.number(), sc.number()
                if cmd == "m":
                    nx += x
                    ny += y
                start_new(nx, ny)
                x, y = nx, ny
                prev_abs = "M"
                last_cubic_cp2 = None
                last_quad_ctrl = None
                # subsequent coordinate pairs after M are implicit lineto
                # (handled at the top of the loop via cmd rewriting below)
                if cmd == "M":
                    cmd = "L"
                else:
                    cmd = "l"
                # implicit L after M must not itself be treated as a "new command" with
                # missing args, so loop continues to the next iteration reading numbers.
                # To avoid rewriting an explicit M-m followed by a new command, we rely on
                # has_number_ahead before next iteration.
                if not sc.has_number_ahead():
                    continue
                # allow fall-through for the next implicit lineto
                # (loop top will see a number and process cmd=L/l)
                # But we already emitted the move; continue to next iteration.
                continue
            if cmd in "Ll":
                nx, ny = sc.number(), sc.number()
                if cmd == "l":
                    nx += x
                    ny += y
                emit_line(nx, ny)
                prev_abs = "L"
                continue
            if cmd in "Hh":
                nx = sc.number()
                if cmd == "h":
                    nx += x
                emit_line(nx, y)
                prev_abs = "H"
                continue
            if cmd in "Vv":
                ny = sc.number()
                if cmd == "v":
                    ny += y
                emit_line(x, ny)
                prev_abs = "V"
                continue
            if cmd in "Cc":
                x1, y1, x2, y2, nx, ny = [sc.number() for _ in range(6)]
                if cmd == "c":
                    x1 += x; y1 += y; x2 += x; y2 += y; nx += x; ny += y
                emit_cubic(x1, y1, x2, y2, nx, ny)
                prev_abs = "C"
                continue
            if cmd in "Ss":
                x2, y2, nx, ny = [sc.number() for _ in range(4)]
                if cmd == "s":
                    x2 += x; y2 += y; nx += x; ny += y
                if prev_abs in ("C", "S") and last_cubic_cp2 is not None:
                    x1, y1 = 2 * x - last_cubic_cp2[0], 2 * y - last_cubic_cp2[1]
                else:
                    x1, y1 = x, y
                emit_cubic(x1, y1, x2, y2, nx, ny)
                prev_abs = "S"
                continue
            if cmd in "Qq":
                qx, qy, nx, ny = [sc.number() for _ in range(4)]
                if cmd == "q":
                    qx += x; qy += y; nx += x; ny += y
                c1x, c1y = x + 2.0 / 3.0 * (qx - x), y + 2.0 / 3.0 * (qy - y)
                c2x, c2y = nx + 2.0 / 3.0 * (qx - nx), ny + 2.0 / 3.0 * (qy - ny)
                emit_cubic(c1x, c1y, c2x, c2y, nx, ny)
                last_quad_ctrl = (qx, qy)
                prev_abs = "Q"
                continue
            if cmd in "Tt":
                nx, ny = sc.number(), sc.number()
                if cmd == "t":
                    nx += x; ny += y
                if prev_abs in ("Q", "T") and last_quad_ctrl is not None:
                    qx, qy = 2 * x - last_quad_ctrl[0], 2 * y - last_quad_ctrl[1]
                else:
                    qx, qy = x, y
                c1x, c1y = x + 2.0 / 3.0 * (qx - x), y + 2.0 / 3.0 * (qy - y)
                c2x, c2y = nx + 2.0 / 3.0 * (qx - nx), ny + 2.0 / 3.0 * (qy - ny)
                emit_cubic(c1x, c1y, c2x, c2y, nx, ny)
                last_quad_ctrl = (qx, qy)
                prev_abs = "T"
                continue
            if cmd in "Aa":
                rx, ry, rot = sc.number(), sc.number(), sc.number()
                large, sweep = sc.flag(), sc.flag()
                nx, ny = sc.number(), sc.number()
                if cmd == "a":
                    nx += x; ny += y
                cubics = _arc_to_cubics(x, y, rx, ry, rot, large, sweep, nx, ny)
                if not cubics:
                    # identical endpoints: still consume; no segment
                    prev_abs = "A"
                    continue
                for c in cubics:
                    emit_cubic(*c)
                prev_abs = "A"
                continue
            raise ValueError(f"unsupported path command {cmd}")
    except Exception as exc:
        raise ValueError(f"invalid path data: {exc}") from exc

    # transform to canvas space and validate non-empty
    out: list[dict] = []
    for sp in subpaths:
        start = list(apply_mat(matrix, *sp["start"]))
        segs: list[list[Any]] = []
        for kind, vals in sp["segments"]:
            pts: list[float] = []
            for j in range(0, len(vals), 2):
                px, py = apply_mat(matrix, vals[j], vals[j + 1])
                pts.extend([round(px, 4), round(py, 4)])
            segs.append([kind, pts])
        out.append({"closed": bool(sp["closed"]), "start": [round(start[0], 4), round(start[1], 4)],
                    "segments": segs})
    return out


# ---------------------------------------------------------------------------
# Basic shapes -> subpaths
# ---------------------------------------------------------------------------

def _poly_subpaths(points: list[tuple[float, float]], closed: bool, matrix: tuple) -> list[dict]:
    if not points:
        return []
    subs = []
    start = list(apply_mat(matrix, *points[0]))
    segs = []
    for p in points[1:]:
        q = apply_mat(matrix, *p)
        segs.append(["L", [round(q[0], 4), round(q[1], 4)]])
    subs.append({"closed": closed, "start": [round(start[0], 4), round(start[1], 4)], "segments": segs})
    return subs


def _ellipse_subpaths(cx: float, cy: float, rx: float, ry: float, matrix: tuple) -> list[dict]:
    if rx <= 0 or ry <= 0:
        return []
    segs = []
    pts = [
        (cx + rx, cy),
        (cx + rx, cy + KAPPA * ry), (cx + KAPPA * rx, cy + ry), (cx, cy + ry),
        (cx - KAPPA * rx, cy + ry), (cx - rx, cy + KAPPA * ry), (cx - rx, cy),
        (cx - rx, cy - KAPPA * ry), (cx - KAPPA * rx, cy - ry), (cx, cy - ry),
        (cx + KAPPA * rx, cy - ry), (cx + rx, cy - KAPPA * ry), (cx + rx, cy),
    ]
    # 4 cubic segments: cubics consume 3 points each (c1,c2,end)
    for k in range(4):
        c1 = apply_mat(matrix, *pts[1 + 3 * k])
        c2 = apply_mat(matrix, *pts[2 + 3 * k])
        end = apply_mat(matrix, *pts[3 + 3 * k])
        segs.append(["C", [round(c1[0], 4), round(c1[1], 4), round(c2[0], 4), round(c2[1], 4),
                           round(end[0], 4), round(end[1], 4)]])
    start = apply_mat(matrix, cx + rx, cy)
    return [{"closed": True, "start": [round(start[0], 4), round(start[1], 4)], "segments": segs}]


def _rect_subpaths(x: float, y: float, w: float, h: float, rx: float, ry: float,
                   matrix: tuple) -> list[dict]:
    if w == 0 or h == 0:
        return []
    rx = min(max(rx, 0.0), w / 2.0)
    ry = min(max(ry, 0.0), h / 2.0)
    if rx <= 0 or ry <= 0:
        pts = [(x, y), (x + w, y), (x + w, y + h), (x, y + h)]
        subs = _poly_subpaths(pts, True, matrix)
        return subs
    # rounded rectangle, clockwise, cubic corners
    raw = [
        ("M", [(x + rx, y)]),
        ("L", [(x + w - rx, y)]),
        ("C", [(x + w - rx + KAPPA * rx, y), (x + w, y + ry - KAPPA * ry), (x + w, y + ry)]),
        ("L", [(x + w, y + h - ry)]),
        ("C", [(x + w, y + h - ry + KAPPA * ry), (x + w - rx + KAPPA * rx, y + h), (x + w - rx, y + h)]),
        ("L", [(x + rx, y + h)]),
        ("C", [(x + rx - KAPPA * rx, y + h), (x, y + h - ry + KAPPA * ry), (x, y + h - ry)]),
        ("L", [(x, y + ry)]),
        ("C", [(x, y + ry - KAPPA * ry), (x + rx - KAPPA * rx, y), (x + rx, y)]),
    ]
    start = apply_mat(matrix, *raw[0][1][0])
    segs = []
    for kind, args in raw[1:]:
        if kind == "L":
            p = apply_mat(matrix, *args[0]); segs.append(["L", [round(p[0], 4), round(p[1], 4)]])
        else:
            vals = []
            for p0 in args:
                p = apply_mat(matrix, *p0); vals.extend([round(p[0], 4), round(p[1], 4)])
            segs.append(["C", vals])
    return [{"closed": True, "start": [round(start[0], 4), round(start[1], 4)], "segments": segs}]


def _shape_subpaths(tag: str, a: dict[str, str], matrix: tuple) -> list[dict]:
    if tag == "path":
        return parse_path_to_subpaths(a.get("d", ""), matrix)
    if tag == "rect":
        x, y = _num(a.get("x")), _num(a.get("y"))
        w, h = _num(a.get("width")), _num(a.get("height"))
        rxv = a.get("rx")
        ryv = a.get("ry")
        rx = _num(rxv) if rxv is not None else (_num(ryv) if ryv is not None else 0.0)
        ry = _num(ryv) if ryv is not None else rx
        return _rect_subpaths(x, y, w, h, rx, ry, matrix)
    if tag == "circle":
        r = _num(a.get("r"))
        return _ellipse_subpaths(_num(a.get("cx")), _num(a.get("cy")), r, r, matrix)
    if tag == "ellipse":
        return _ellipse_subpaths(_num(a.get("cx")), _num(a.get("cy")), _num(a.get("rx")), _num(a.get("ry")), matrix)
    if tag == "line":
        p0 = (_num(a.get("x1")), _num(a.get("y1")))
        p1 = (_num(a.get("x2")), _num(a.get("y2")))
        return _poly_subpaths([p0, p1], False, matrix)
    if tag == "polyline":
        pts = _nums(a.get("points", ""))
        return _poly_subpaths([(pts[i], pts[i + 1]) for i in range(0, len(pts) - 1, 2)], False, matrix)
    if tag == "polygon":
        pts = _nums(a.get("points", ""))
        return _poly_subpaths([(pts[i], pts[i + 1]) for i in range(0, len(pts) - 1, 2)], True, matrix)
    return []


def _seg_points(sp: dict) -> Iterable[tuple[float, float]]:
    yield (sp["start"][0], sp["start"][1])
    for kind, vals in sp["segments"]:
        if kind == "L":
            yield (vals[0], vals[1])
        else:
            for j in range(0, len(vals), 2):
                yield (vals[j], vals[j + 1])


def subpaths_bbox(subpaths: list[dict]) -> Optional[list[float]]:
    xs: list[float] = []
    ys: list[float] = []
    for sp in subpaths:
        for x, y in _seg_points(sp):
            xs.append(x); ys.append(y)
    if not xs:
        return None
    return [round(min(xs), 3), round(min(ys), 3), round(max(xs), 3), round(max(ys), 3)]


def transform_subpaths(subpaths: list[dict], sx: float, sy: float, dx: float = 0.0, dy: float = 0.0) -> list[dict]:
    """Apply a scale+translate to already-parsed subpaths in-place-safe copy."""
    m = (sx, 0.0, 0.0, sy, dx, dy)
    out = []
    for sp in subpaths:
        start = list(apply_mat(m, *sp["start"]))
        segs = []
        for kind, vals in sp["segments"]:
            pts: list[float] = []
            for j in range(0, len(vals), 2):
                p = apply_mat(m, vals[j], vals[j + 1])
                pts.extend([round(p[0], 4), round(p[1], 4)])
            segs.append([kind, pts])
        out.append({"closed": sp["closed"], "start": [round(start[0], 4), round(start[1], 4)], "segments": segs})
    return out


# ---------------------------------------------------------------------------
# CSS + style resolution
# ---------------------------------------------------------------------------

def _parse_css(text: str) -> list[tuple[str, dict[str, str]]]:
    rules: list[tuple[str, dict[str, str]]] = []
    text = re.sub(r"/\*.*?\*/", "", text or "", flags=re.S)
    for sel, body in re.findall(r"([^{}]+)\{([^{}]*)\}", text):
        decls: dict[str, str] = {}
        for part in body.split(";"):
            if ":" in part:
                k, v = part.split(":", 1)
                decls[k.strip().lower()] = v.strip()
        for one in sel.split(","):
            one = one.strip()
            if one and not one.startswith("@"):
                rules.append((one, decls))
    return rules


def _simple_selectors(sel: str) -> Optional[dict[str, str]]:
    # supports tag, .class, #id combinations like ".ColorScheme-Text" or "path.foo"
    if any(ch in sel for ch in " >+~[]:@"):
        return None
    m = re.match(r"^([a-zA-Z][\w-]*)?((?:\.[\w-]+)*)(#[\w-]+)?$", sel)
    if not m:
        return None
    return {"tag": m.group(1) or "", "classes": [c for c in m.group(2).split(".") if c],
            "id": m.group(3)[1:] if m.group(3) else ""}


def _decls_to_style(decls: dict[str, str]) -> dict[str, str]:
    out = {}
    for k in INHERITED + ("opacity",):
        if k in decls:
            out[k] = decls[k]
    return out


def _presentation(elem: ET.Element) -> dict[str, str]:
    out = {}
    for k in INHERITED + ("opacity",):
        if k in elem.attrib:
            out[k] = elem.attrib[k]
    return out


def _inline_style(s: Optional[str]) -> dict[str, str]:
    out = {}
    for part in (s or "").split(";"):
        if ":" in part:
            k, v = part.split(":", 1)
            k = k.strip().lower()
            if k in INHERITED or k == "opacity":
                out[k] = v.strip()
    return out


def _resolve_style(elem: ET.Element, inherited: dict[str, str], css: list[tuple[str, dict[str, str]]],
                   opacity_parent: float) -> tuple[dict[str, str], float]:
    style = dict(inherited)
    # presentation attributes have lower priority than CSS rules
    style.update(_presentation(elem))
    classes = set((elem.attrib.get("class") or "").split())
    eid = elem.attrib.get("id", "")
    tag = local(elem.tag)
    for sel, decls in css:
        q = _simple_selectors(sel)
        if not q:
            continue
        if q["tag"] and q["tag"] != tag:
            continue
        if any(c not in classes for c in q["classes"]):
            continue
        if q["id"] and q["id"] != eid:
            continue
        style.update(_decls_to_style(decls))
    style.update(_inline_style(elem.attrib.get("style")))
    own_opacity = _num(style.get("opacity"), 1.0)
    own_opacity = max(0.0, min(1.0, own_opacity))
    effective = max(0.0, min(1.0, opacity_parent * own_opacity))
    return style, effective


def _resolve_paint(v: str, style: dict[str, str]) -> str:
    v = (v or "").strip()
    if v.lower() == "currentcolor":
        return style.get("color", "#000000")
    return v


def _clip_opacity(v: Optional[str]) -> float:
    return max(0.0, min(1.0, _num(v, 1.0)))


def _item_style(style: dict[str, str], effective_opacity: float) -> dict[str, Any]:
    fill = _resolve_paint(style.get("fill", STYLE_DEFAULTS["fill"]), style)
    stroke = _resolve_paint(style.get("stroke", STYLE_DEFAULTS["stroke"]), style)
    if fill == "":
        fill = "none"
    if stroke == "":
        stroke = "none"
    return {
        "fill": fill,
        "fill_opacity": round(_clip_opacity(style.get("fill-opacity")), 4),
        "fill_rule": style.get("fill-rule", "nonzero"),
        "stroke": stroke,
        "stroke_width": round(max(0.0, _num(style.get("stroke-width"), 1.0)), 4),
        "stroke_opacity": round(_clip_opacity(style.get("stroke-opacity")), 4),
        "stroke_linecap": style.get("stroke-linecap", "butt"),
        "stroke_linejoin": style.get("stroke-linejoin", "miter"),
        "opacity": round(effective_opacity, 4),
    }


def _style_signature(style: dict[str, Any]) -> tuple:
    return tuple((k, style[k]) for k in sorted(style))


# ---------------------------------------------------------------------------
# SVG document parse
# ---------------------------------------------------------------------------

def _canvas_from_root(root: ET.Element) -> tuple[dict, tuple]:
    vb = root.attrib.get("viewBox") or root.attrib.get("viewbox")
    if vb:
        v = _nums(vb)
        if len(v) == 4 and v[2] > 0 and v[3] > 0:
            minx, miny, w, h = v
            canvas = {"width": round(w, 4), "height": round(h, 4), "unit": "svg_user_unit",
                      "viewBox": [minx, miny, w, h]}
            return canvas, (1.0, 0.0, 0.0, 1.0, -minx, -miny)
    w = _num(root.attrib.get("width"), 0.0)
    h = _num(root.attrib.get("height"), 0.0)
    if w <= 0 or h <= 0:
        raise ValueError("SVG has no usable viewBox or width/height")
    canvas = {"width": round(w, 4), "height": round(h, 4), "unit": "svg_user_unit", "viewBox": [0, 0, w, h]}
    return canvas, IDENTITY


def parse_svg(svg_bytes: bytes, layer_name: str = "") -> dict[str, Any]:
    """Parse SVG bytes into a canonical layer tree (bottom-to-top ordering).

    Returns {"canvas": {...}, "layers": [...], "warnings": [...]}.
    Shape items are in canvas units; layer IDs are assigned later by canonical.py.
    """
    warnings: list[str] = []
    try:
        root = ET.fromstring(svg_bytes)
    except Exception as exc:
        raise ValueError(f"invalid SVG XML: {exc}") from exc
    if local(root.tag) != "svg":
        raise ValueError("root element is not <svg>")
    canvas, base_matrix = _canvas_from_root(root)
    css: list[tuple[str, dict[str, str]]] = []
    for child in root.iter():
        if local(child.tag) == "style":
            css.extend(_parse_css(child.text or ""))
    shape_counter = 0

    def new_shape(tag: str, elem: ET.Element, style: dict[str, Any], matrix: tuple) -> Optional[dict]:
        nonlocal shape_counter
        subs = _shape_subpaths(tag, {local(k): v for k, v in elem.attrib.items()}, matrix)
        if not subs:
            return None
        bbox = subpaths_bbox(subs)
        if bbox is None:
            return None
        shape_counter += 1
        sid = elem.attrib.get("id") or f"p{shape_counter:04d}"
        return {"id": sid, "tag": tag, "subpaths": subs, "style": style, "bbox": bbox}

    def flush_run(run: list[tuple[ET.Element, dict[str, Any], tuple]], name_hint: str) -> list[dict]:
        # group consecutive shapes that share a style signature; this keeps
        # stylised SVGs compact while preserving z-order.
        nodes: list[dict] = []
        if not run:
            return nodes
        warnings_local: list[str] = []
        for elem, style, matrix in run:
            tag = local(elem.tag)
            if tag == "text":
                warnings_local.append("text element kept as non-vector placeholder")
                continue
            if tag == "image":
                warnings_local.append("embedded image skipped (not vector geometry)")
                continue
            item = new_shape(tag, elem, _item_style(style, _num(style.get("opacity"), 1.0)), matrix)
            if item is None:
                continue
            sig = _style_signature(item["style"])
            if nodes and nodes[-1]["_sig"] == sig:
                nodes[-1]["items"].append(item)
                nodes[-1]["bbox"] = _union_bbox(nodes[-1]["bbox"], item["bbox"])
            else:
                layer = _vector_node(f"(shapes) {name_hint}", [item], [item["bbox"]])
                layer["_sig"] = sig
                nodes.append(layer)
        for n in nodes:
            n.pop("_sig", None)
        if warnings_local:
            warnings.extend(warnings_local)
        return nodes

    def _union_bbox(a: Optional[list[float]], b: Optional[list[float]]) -> Optional[list[float]]:
        if a is None:
            return b
        if b is None:
            return a
        return [min(a[0], b[0]), min(a[1], b[1]), max(a[2], b[2]), max(a[3], b[3])]

    def parse_children(parent: ET.Element, parent_name: str, style: dict[str, str], matrix: tuple,
                       opacity: float, depth: int) -> list[dict]:
        nodes: list[dict] = []
        run: list[tuple[ET.Element, dict[str, Any], tuple]] = []
        if depth > 80:
            warnings.append("SVG nesting deeper than 80 levels truncated")
            return nodes

        def close_run():
            nonlocal run
            if run:
                nodes.extend(flush_run(run, parent_name))
                run = []

        for elem in list(parent):
            tag = local(elem.tag)
            if tag in SKIP_TAGS:
                continue
            if tag == "g":
                close_run()
                gstyle, gopacity = _resolve_style(elem, {k: style[k] for k in INHERITED if k in style}, css, opacity)
                gmatrix = mat_mul(matrix, parse_transform(elem.attrib.get("transform")))
                label = (elem.attrib.get("{http://www.inkscape.org/namespaces/inkscape}label")
                         or elem.attrib.get("aria-label") or elem.attrib.get("id") or "group")
                children = parse_children(elem, label, gstyle, gmatrix, gopacity, depth + 1)
                if children:
                    nodes.append({
                        "name": label, "kind": "group", "role": None, "role_source": None,
                        "visible": True, "opacity": 1.0, "blend": "normal", "bbox": None,
                        "children": children, "items": [],
                        "source": {"format": "svg", "tag": "g", "id": elem.attrib.get("id"),
                                   "is_layer": elem.attrib.get("{http://www.inkscape.org/namespaces/inkscape}groupmode") == "layer"},
                    })
            elif tag in SHAPE_TAGS or tag in ("text", "image", "use", "switch", "foreignObject"):
                if tag in ("use", "switch", "foreignObject"):
                    warnings.append(f"SVG <{tag}> ignored (not expanded)")
                    continue
                estyle, eopacity = _resolve_style(elem, style, css, opacity)
                ematrix = mat_mul(matrix, parse_transform(elem.attrib.get("transform")))
                if tag in ("text", "image"):
                    # record counts, don't create vector shapes
                    warnings.append(f"SVG <{tag}> counted but not converted to vector geometry")
                    continue
                estyle = dict(estyle)
                estyle["opacity"] = str(eopacity)
                run.append((elem, estyle, ematrix))
            else:
                # unsupported element inside render tree
                if tag not in ("a",):
                    warnings.append(f"SVG <{tag}> ignored")
                elif tag == "a":
                    # recurse into anchors as transparent groups
                    astyle, aopacity = _resolve_style(elem, style, css, opacity)
                    amatrix = mat_mul(matrix, parse_transform(elem.attrib.get("transform")))
                    close_run()
                    nodes.extend(parse_children(elem, parent_name, astyle, amatrix, aopacity, depth + 1))
        close_run()
        return nodes

    def _vector_node(name: str, items: list[dict], bboxes: list[list[float]]) -> dict:
        bbox = None
        for b in bboxes:
            bbox = _union_bbox(bbox, b)
        return {
            "name": name, "kind": "vector", "role": None, "role_source": None,
            "visible": True, "opacity": 1.0, "blend": "normal", "bbox": bbox,
            "children": [], "items": items,
            "source": {"format": "svg", "tag": "vector"},
        }

    rstyle, ropacity = _resolve_style(root, dict(STYLE_DEFAULTS), css, 1.0)
    rmatrix = mat_mul(base_matrix, parse_transform(root.attrib.get("transform")))
    layers = parse_children(root, layer_name or "Layer", rstyle, rmatrix, ropacity, 0)
    # top-level vector runs produced by flush_run have no explicit opacity-aware wrapper name
    for l in layers:
        if l.get("kind") == "vector" and l["name"].startswith("(shapes)"):
            base = l["name"][len("(shapes) "):].strip()
            l["name"] = f"{base} shapes"
    return {"canvas": canvas, "layers": layers, "warnings": sorted(set(warnings))}


def layer_bbox(items: list[dict]) -> Optional[list[float]]:
    box = None
    for item in items:
        b = item.get("bbox")
        if b is None:
            continue
        box = b if box is None else [min(box[0], b[0]), min(box[1], b[1]), max(box[2], b[2]), max(box[3], b[3])]
    return [round(v, 3) for v in box] if box else None


def shapes_to_svg(items: list[dict], canvas: dict, background: Optional[str] = None) -> str:
    """Lightweight renderer input for previews (no gradients/filters/defs)."""
    w, h = canvas["width"], canvas["height"]
    parts = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}">']
    if background:
        parts.append(f'<rect x="0" y="0" width="{w}" height="{h}" fill="{background}"/>')
    for item in items:
        dchunks = []
        for sp in item["subpaths"]:
            dchunks.append(f"M {sp['start'][0]} {sp['start'][1]}")
            for kind, vals in sp["segments"]:
                if kind == "L":
                    dchunks.append(f"L {vals[0]} {vals[1]}")
                else:
                    dchunks.append("C " + " ".join(str(v) for v in vals[:6]))
            if sp.get("closed"):
                dchunks.append("Z")
        st = item["style"]
        fill = st.get("fill", "#000000")
        if fill.startswith("url("):
            fill = "none"
        stroke = st.get("stroke", "none")
        if stroke.startswith("url("):
            stroke = "none"
        attrs = [f'd="{" ".join(dchunks)}"', f'fill="{fill}"', f'fill-opacity="{st.get("fill_opacity", 1)}"',
                 f'fill-rule="{st.get("fill_rule", "nonzero")}"']
        if stroke != "none" and st.get("stroke_width", 0) > 0:
            attrs += [f'stroke="{stroke}"', f'stroke-width="{st["stroke_width"]}"',
                      f'stroke-opacity="{st.get("stroke_opacity", 1)}"',
                      f'stroke-linecap="{st.get("stroke_linecap", "butt")}"',
                      f'stroke-linejoin="{st.get("stroke_linejoin", "miter")}"']
        attrs.append(f'opacity="{st.get("opacity", 1)}"')
        parts.append("<path " + " ".join(attrs) + "/>")
    parts.append("</svg>")
    return "".join(parts)
