"""PDF/tutorial-page ingestor: instruction records, not drawing trajectories."""

from __future__ import annotations

from pathlib import Path
from typing import Any

from .preview import open_pdf, render_pdf_page_bytes


def extract_pdf_pages(pdf_path: Path, max_pages: int = 30, thumb_side: int = 900) -> tuple[list[dict[str, Any]], dict[str, bytes], list[str]]:
    """Extract per-page text + rendered thumbnails.

    Returns (pages, files, warnings); files keys are 'pages/page-001.png'.
    These pages are instruction/knowledge material, never labelled as action
    trajectories.
    """
    pages: list[dict[str, Any]] = []
    files: dict[str, bytes] = {}
    warnings: list[str] = []
    doc = open_pdf(pdf_path)
    try:
        total = doc.page_count
        n = min(total, max_pages)
        if total > max_pages:
            warnings.append(f"PDF has {total} pages; ingested first {max_pages}")
        for i in range(n):
            page = doc.load_page(i)
            try:
                text = page.get_text("text") or ""
            except Exception as exc:
                text = ""
                warnings.append(f"page {i} text extraction failed: {exc}")
            text = "\n".join(line.rstrip() for line in text.splitlines())
            try:
                image_count = len(page.get_images(full=True))
            except Exception:
                image_count = 0
            rel = f"pages/page-{i + 1:03d}.png"
            ok, msg, png, size = render_pdf_page_bytes(page, max_side=thumb_side, background=None)
            if ok and png:
                files[rel] = png
            else:
                warnings.append(f"page {i} thumbnail failed: {msg}")
            pages.append({
                "page_index": i,
                "page_number": i + 1,
                "text": text,
                "char_count": len(text),
                "embedded_image_count": image_count,
                "preview": ("assets/" + rel) if (ok and png) else None,
                "preview_size": list(size) if (ok and png and size) else None,
            })
    finally:
        doc.close()
    return pages, files, warnings
