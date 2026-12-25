"""Raster preview helpers (PyMuPDF fallback stack; no Cairo dependency)."""

from __future__ import annotations

import io
from pathlib import Path
from typing import Optional

from PIL import Image

try:  # PyMuPDF >= 1.24 exposes both names
    import pymupdf as _mupdf
except Exception:  # pragma: no cover
    try:
        import fitz as _mupdf
    except Exception:
        _mupdf = None


def mupdf_available() -> bool:
    return _mupdf is not None


def _parse_color(bg: str) -> tuple[int, int, int]:
    s = (bg or "#ffffff").strip().lstrip("#")
    if len(s) == 3:
        s = "".join(c * 2 for c in s)
    if len(s) != 6:
        return (255, 255, 255)
    try:
        return (int(s[0:2], 16), int(s[2:4], 16), int(s[4:6], 16))
    except Exception:
        return (255, 255, 255)


def _pix_to_png(pix, out_path: Path, background: Optional[str] = None) -> tuple[int, int]:
    mode = "RGBA" if pix.n == 4 else "RGB"
    img = Image.frombytes(mode, (pix.width, pix.height), pix.samples)
    if pix.n == 4:
        if background:
            base = Image.new("RGB", img.size, _parse_color(background))
            base.paste(img, mask=img.getchannel("A"))
            img = base
        else:
            img.save(out_path, format="PNG")
            return img.size
    out_path.parent.mkdir(parents=True, exist_ok=True)
    img.save(out_path, format="PNG")
    return img.size


def render_svg_bytes(svg_bytes: bytes, max_side: int = 768,
                     background: Optional[str] = None) -> tuple[bool, str, Optional[bytes], Optional[tuple[int, int]]]:
    """Render SVG bytes to PNG bytes with MuPDF."""
    if _mupdf is None:
        return False, "pymupdf/fitz not installed; SVG preview skipped", None, None
    try:
        doc = _mupdf.open(stream=svg_bytes, filetype="svg")
        try:
            page = doc[0]
            rect = page.rect
            side = max(rect.width, rect.height, 1e-6)
            scale = min(4.0, max(0.05, max_side / side))
            pix = page.get_pixmap(matrix=_mupdf.Matrix(scale, scale), alpha=True)
            return _pix_to_png_bytes(pix, background=background)
        finally:
            doc.close()
    except Exception as exc:
        return False, f"SVG rasterize failed: {type(exc).__name__}: {exc}", None, None


def _pix_to_png_bytes(pix, background: Optional[str] = None) -> tuple[bool, str, bytes, tuple[int, int]]:
    mode = "RGBA" if pix.n == 4 else "RGB"
    img = Image.frombytes(mode, (pix.width, pix.height), pix.samples)
    if pix.n == 4 and background:
        base = Image.new("RGB", img.size, _parse_color(background))
        base.paste(img, mask=img.getchannel("A"))
        img = base
    buf = io.BytesIO()
    img.save(buf, format="PNG")
    return True, "ok", buf.getvalue(), img.size


def rasterize_svg(svg_bytes: bytes, out_path: Path, max_side: int = 768,
                  background: Optional[str] = None) -> tuple[bool, str, Optional[tuple[int, int]]]:
    ok, msg, data, size = render_svg_bytes(svg_bytes, max_side=max_side, background=background)
    if not ok or data is None:
        return False, msg, None
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_bytes(data)
    return True, msg, size


def render_pdf_page_bytes(page, max_side: int = 900,
                          background: Optional[str] = None) -> tuple[bool, str, Optional[bytes], Optional[tuple[int, int]]]:
    if _mupdf is None:
        return False, "pymupdf/fitz not installed; PDF preview skipped", None, None
    try:
        rect = page.rect
        side = max(rect.width, rect.height, 1e-6)
        scale = min(2.5, max(0.2, max_side / side))
        pix = page.get_pixmap(matrix=_mupdf.Matrix(scale, scale), alpha=True)
        return _pix_to_png_bytes(pix, background=background)
    except Exception as exc:
        return False, f"PDF rasterize failed: {type(exc).__name__}: {exc}", None, None


def rasterize_pdf_page(page, out_path: Path, max_side: int = 900,
                       background: Optional[str] = None) -> tuple[bool, str, Optional[tuple[int, int]]]:
    ok, msg, data, size = render_pdf_page_bytes(page, max_side=max_side, background=background)
    if not ok or data is None:
        return False, msg, None
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_bytes(data)
    return True, msg, size


def open_pdf(path: Path):
    if _mupdf is None:
        raise RuntimeError("pymupdf/fitz is required for PDF ingestion")
    return _mupdf.open(str(path))


def extract_pixmap_bytes(page) -> bytes:
    pix = page.get_pixmap(alpha=True)
    return pix.tobytes("png")


def png_bytes_size(data: bytes) -> Optional[tuple[int, int]]:
    try:
        with Image.open(io.BytesIO(data)) as im:
            return im.size
    except Exception:
        return None
