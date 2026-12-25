"""Common result container for art source ingestors."""

from __future__ import annotations

from dataclasses import dataclass, field
from typing import Any, Optional


@dataclass
class ArtIngest:
    doc: dict[str, Any]
    files: dict[str, bytes] = field(default_factory=dict)  # relative to package/assets/
    notes: list[str] = field(default_factory=list)
    final_png_rel: Optional[str] = None  # e.g. "final.png" under assets/
