"""CLI: python -m solemn_data.cli ingest <file> --out <dataset_dir> [rights flags]."""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path
from typing import Any, Optional

from .ingest_kra import ingest_kra_bytes
from .ingest_ora import ingest_ora_bytes
from .ingest_svg import ingest_svg_bytes
from .packaging import (dataset_summary, sha256_bytes, utc_now, write_art_package,
                        write_instruction_package)
from .schema import RIGHTS_BASIS, validate_canonical, validate_episode


def _add_rights_args(p: argparse.ArgumentParser) -> None:
    p.add_argument("--rights", choices=RIGHTS_BASIS, default="unknown",
                   help="Rights basis. Unknown/NC/SA stay closed for commercial training.")
    p.add_argument("--license-name", default="")
    p.add_argument("--license-url", default="")
    p.add_argument("--author", default="")
    p.add_argument("--attribution", default="")
    p.add_argument("--source-type", default="document",
                   help="e.g. document, dataset, owned_capture, commissioned, public_domain, web")
    p.add_argument("--source-name", default="")
    p.add_argument("--source-url", default="")
    p.add_argument("--source-path", default="")
    p.add_argument("--rights-notes", default="")
    p.add_argument("--consent-documented", action="store_true")
    p.add_argument("--retrieved-at", default="")


def _prov_from_args(args: argparse.Namespace) -> dict[str, Any]:
    return {
        "source_type": args.source_type,
        "source_name": args.source_name,
        "source_url": args.source_url,
        "source_path": args.source_path,
        "author": args.author,
        "attribution": args.attribution,
        "license_name": args.license_name,
        "license_url": args.license_url,
        "rights_basis": args.rights,
        "rights_notes": args.rights_notes,
        "retrieved_at": args.retrieved_at or utc_now(),
        "consent_documented": bool(args.consent_documented),
    }


def _detect_format(path: Path, fmt: str) -> str:
    if fmt != "auto":
        return fmt
    ext = path.suffix.lower().lstrip(".")
    if ext in ("kra", "ora", "svg", "pdf"):
        return ext
    raise SystemExit(f"cannot detect format from extension {path.suffix!r}; pass --format")


def cmd_ingest(args: argparse.Namespace) -> int:
    in_path = Path(args.input)
    if not in_path.exists():
        raise SystemExit(f"input not found: {in_path}")
    fmt = _detect_format(in_path, args.format)
    out_root = Path(args.out)
    prov = _prov_from_args(args)
    if fmt == "pdf":
        pkg = write_instruction_package(in_path, out_root, prov, max_pages=args.max_pages, force=args.force)
        ep = json.loads((pkg / "episode.json").read_text(encoding="utf-8"))
        print(json.dumps({"episode_id": ep["episode_id"], "kind": ep["kind"], "path": str(pkg),
                          "stats": ep["stats"], "commercial_training_use": ep["training_gates"]["commercial_training_use"]}, ensure_ascii=False))
        return 0
    data = in_path.read_bytes()
    task: Optional[dict[str, Any]] = None
    if args.intent:
        task = {"domain": args.domain, "intent": args.intent, "intent_source": args.intent_source}
    if fmt == "svg":
        res = ingest_svg_bytes(data, make_layer_previews=not args.no_previews)
    elif fmt == "kra":
        res = ingest_kra_bytes(data)
    elif fmt == "ora":
        res = ingest_ora_bytes(data)
    else:
        raise SystemExit(f"unsupported format: {fmt}")
    pkg = write_art_package(res, out_root, fmt, in_path.name, data, prov, task=task, force=args.force)
    ep = json.loads((pkg / "episode.json").read_text(encoding="utf-8"))
    print(json.dumps({"episode_id": ep["episode_id"], "kind": ep["kind"], "path": str(pkg),
                      "stats": ep["stats"], "commercial_training_use": ep["training_gates"]["commercial_training_use"],
                      "final_render": ep["artifacts"]["final_render"]}, ensure_ascii=False))
    return 0


def cmd_summary(args: argparse.Namespace) -> int:
    print(json.dumps(dataset_summary(Path(args.root)), ensure_ascii=False, indent=1))
    return 0


def cmd_validate(args: argparse.Namespace) -> int:
    root = Path(args.root)
    errs_total = 0
    checked = 0
    for ep_path in sorted(root.glob("*/episode.json")):
        ep = json.loads(ep_path.read_text(encoding="utf-8"))
        errs = validate_episode(ep)
        art = ep.get("artifacts") or {}
        if art.get("canonical"):
            cpath = ep_path.parent / art["canonical"]
            if cpath.exists():
                errs += validate_canonical(json.loads(cpath.read_text(encoding="utf-8")))
            else:
                errs.append("canonical file missing")
        if art.get("pages_index"):
            if not (ep_path.parent / art["pages_index"]).exists():
                errs.append("pages index missing")
        checked += 1
        if errs:
            errs_total += len(errs)
            print(f"FAIL {ep_path.parent.name}: {errs}")
    print(json.dumps({"checked": checked, "errors": errs_total}))
    return 0 if errs_total == 0 else 1


def build_parser() -> argparse.ArgumentParser:
    ap = argparse.ArgumentParser(prog="solemn_data", description="Solemn4D drawing-data pipeline (v0.1)")
    sub = ap.add_subparsers(dest="cmd", required=True)
    pi = sub.add_parser("ingest", help="ingest one SVG/KRA/ORA/PDF into an episode package")
    pi.add_argument("input")
    pi.add_argument("--out", required=True, help="dataset root directory")
    pi.add_argument("--format", choices=["auto", "svg", "kra", "ora", "pdf"], default="auto")
    pi.add_argument("--force", action="store_true")
    pi.add_argument("--no-previews", action="store_true", help="skip per-layer SVG previews")
    pi.add_argument("--max-pages", type=int, default=30, help="max PDF pages for instruction records")
    pi.add_argument("--intent", default="", help="attach a natural-language task to an art source")
    pi.add_argument("--domain", default="character_art")
    pi.add_argument("--intent-source", default="provided_by_operator")
    _add_rights_args(pi)
    pi.set_defaults(func=cmd_ingest)
    ps = sub.add_parser("summary", help="summarize manifest.jsonl at dataset root")
    ps.add_argument("root")
    ps.set_defaults(func=cmd_summary)
    pv = sub.add_parser("validate", help="validate all episodes under dataset root")
    pv.add_argument("root")
    pv.set_defaults(func=cmd_validate)
    return ap


def main(argv: Optional[list[str]] = None) -> int:
    ap = build_parser()
    args = ap.parse_args(argv)
    try:
        return int(args.func(args))
    except (ValueError, FileExistsError) as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    raise SystemExit(main())
