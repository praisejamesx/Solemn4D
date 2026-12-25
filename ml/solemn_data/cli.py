"""CLI for the Solemn4D drawing-data pipeline (v0.2).

Commands:
  ingest            static SVG/KRA/ORA/PDF -> visual knowledge / instruction package
  ingest-trajectory replay a trajectory script JSON -> observation/correction package
  synth-demo        generate clearly-labelled synthetic character-construction trajectories
  version           freeze the dataset root into an immutable, content-hashed version
  summary           summarize manifest.jsonl
  validate          validate every episode and its canonical reference
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path
from typing import Any, Optional

from . import SCHEMA_VERSION
from .experience import ingest_trajectory_script_bytes
from .ingest_kra import ingest_kra_bytes
from .ingest_ora import ingest_ora_bytes
from .ingest_svg import ingest_svg_bytes
from .packaging import (dataset_summary, sha256_bytes, utc_now, write_art_package,
                        write_instruction_package, write_trajectory_package)
from .schema import RIGHTS_BASIS, validate_canonical, validate_episode
from .synthetic import build_synthetic_script, serialize_script
from .versioning import create_dataset_version, dataset_version_summary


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
    prov = {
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
    if args.rights == "owned" and not prov["license_name"]:
        prov["license_name"] = "owned / in-house"
    if args.rights == "public_domain" and not prov["license_name"]:
        prov["license_name"] = "public domain"
    if args.rights == "cc0" and not prov["license_name"]:
        prov["license_name"] = "CC0-1.0"
    return prov


def _detect_format(path: Path, fmt: str) -> str:
    if fmt != "auto":
        return fmt
    ext = path.suffix.lower().lstrip(".")
    if ext in ("kra", "ora", "svg", "pdf"):
        return ext
    raise SystemExit(f"cannot detect format from extension {path.suffix!r}; pass --format")


def _episode_public(ep: dict[str, Any], pkg: Path) -> dict[str, Any]:
    trav = ep.get("trajectory") or {}
    ev = trav.get("evaluation") or {}
    return {
        "episode_id": ep["episode_id"],
        "kind": ep["kind"],
        "source_class": ep.get("source_class"),
        "dataset_lane": ep.get("dataset_lane"),
        "trajectory_type": trav.get("type"),
        "path": str(pkg),
        "stats": ep.get("stats"),
        "capability_targets": ep.get("capability_targets"),
        "commercial_training_use": (ep.get("training_gates") or {}).get("commercial_training_use"),
        "final_render": (ep.get("artifacts") or {}).get("final_render"),
        "evaluation_scores": {k: v.get("score") for k, v in (ev.get("metrics") or {}).items()},
    }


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
        print(json.dumps(_episode_public(ep, pkg), ensure_ascii=False))
        return 0
    data = in_path.read_bytes()
    task: Optional[dict[str, Any]] = None
    if args.intent:
        task = {"domain": args.domain, "instruction": args.intent, "intent_source": args.intent_source,
                "constraints": {}, "references": []}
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
    print(json.dumps(_episode_public(ep, pkg), ensure_ascii=False))
    return 0


def cmd_ingest_trajectory(args: argparse.Namespace) -> int:
    in_path = Path(args.input)
    if not in_path.exists():
        raise SystemExit(f"input not found: {in_path}")
    data = in_path.read_bytes()
    ingest = ingest_trajectory_script_bytes(data, max_side=args.max_side)
    pkg = write_trajectory_package(ingest, Path(args.out), args.prefix, in_path.name, data,
                                   _prov_from_args(args), force=args.force)
    ep = json.loads((pkg / "episode.json").read_text(encoding="utf-8"))
    print(json.dumps(_episode_public(ep, pkg), ensure_ascii=False))
    return 0


def cmd_synth_demo(args: argparse.Namespace) -> int:
    if args.variants < 1 or args.variants > 24:
        raise ValueError("--variants must be between 1 and 24")
    out_root = Path(args.out)
    prov = _prov_from_args(args)
    generated: list[dict[str, Any]] = []
    for seed in range(args.start_seed, args.start_seed + args.variants):
        script = build_synthetic_script(seed)
        data = serialize_script(script)
        ingest = ingest_trajectory_script_bytes(data, max_side=args.max_side)
        pkg = write_trajectory_package(ingest, out_root, args.prefix, f"synthetic_{seed}.json",
                                       data, prov, force=args.force)
        ep = json.loads((pkg / "episode.json").read_text(encoding="utf-8"))
        item = _episode_public(ep, pkg)
        item["synthetic_variant"] = {
            "seed": seed,
            "palette": script["synthetic_generator"]["palette"],
            "head_scale": script["synthetic_generator"]["head_scale"],
        }
        generated.append(item)
    print(json.dumps({"out": str(out_root), "generated": generated}, ensure_ascii=False, indent=1))
    return 0


def cmd_version(args: argparse.Namespace) -> int:
    root = Path(args.root)
    version = create_dataset_version(root, args.name, split_salt=args.split_salt)
    out = dataset_version_summary(version, root / "versions" / f"{args.name}.json")
    out["dataset_pointer"] = str(root / "dataset.json")
    print(json.dumps(out, ensure_ascii=False, indent=1))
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
        if art.get("pages_index") and not (ep_path.parent / art["pages_index"]).exists():
            errs.append("pages index missing")
        for rel in (art.get("files") or {}):
            if not (ep_path.parent / rel).exists():
                errs.append(f"artifact missing: {rel}")
        trav = ep.get("trajectory") or {}
        observations: list[dict[str, Any]] = []
        if isinstance(trav.get("initial_observation"), dict):
            observations.append(trav["initial_observation"])
        for step in trav.get("steps") or []:
            if isinstance(step, dict) and isinstance(step.get("observation"), dict):
                observations.append(step["observation"])
        if isinstance(trav.get("final_state"), dict):
            observations.append(trav["final_state"])
        for obs in observations:
            for key in ("render", "state"):
                rel = obs.get(key)
                if isinstance(rel, str) and rel and not (ep_path.parent / rel).exists():
                    errs.append(f"observation {key} missing: {rel}")
        checked += 1
        if errs:
            errs_total += len(errs)
            print(f"FAIL {ep_path.parent.name}: {errs}")
    print(json.dumps({"checked": checked, "errors": errs_total}))
    return 0 if errs_total == 0 else 1


def build_parser() -> argparse.ArgumentParser:
    ap = argparse.ArgumentParser(prog="solemn_data", description=f"Solemn4D drawing-data pipeline (v{SCHEMA_VERSION})")
    sub = ap.add_subparsers(dest="cmd", required=True)

    pi = sub.add_parser("ingest", help="ingest one static SVG/KRA/ORA/PDF into a visual-knowledge/instruction package")
    pi.add_argument("input")
    pi.add_argument("--out", required=True, help="dataset root directory")
    pi.add_argument("--format", choices=["auto", "svg", "kra", "ora", "pdf"], default="auto")
    pi.add_argument("--force", action="store_true")
    pi.add_argument("--no-previews", action="store_true", help="skip per-layer SVG previews")
    pi.add_argument("--max-pages", type=int, default=30, help="max PDF pages for instruction records")
    pi.add_argument("--intent", default="", help="attach natural-language task instruction to an art source")
    pi.add_argument("--domain", default="character_art")
    pi.add_argument("--intent-source", default="provided_by_operator")
    _add_rights_args(pi)
    pi.set_defaults(func=cmd_ingest)

    pt = sub.add_parser("ingest-trajectory", help="replay a trajectory script JSON into an episode package")
    pt.add_argument("input")
    pt.add_argument("--out", required=True, help="dataset root directory")
    pt.add_argument("--prefix", default="traj", help="episode id prefix")
    pt.add_argument("--max-side", type=int, default=512, help="max render side in pixels")
    pt.add_argument("--force", action="store_true")
    _add_rights_args(pt)
    pt.set_defaults(func=cmd_ingest_trajectory, source_type="trajectory_script")

    pg = sub.add_parser("synth-demo", help="generate synthetic wooden-mannequin construction trajectories")
    pg.add_argument("--out", required=True, help="dataset root directory")
    pg.add_argument("--variants", type=int, default=1)
    pg.add_argument("--start-seed", type=int, default=0)
    pg.add_argument("--prefix", default="synth")
    pg.add_argument("--max-side", type=int, default=512)
    pg.add_argument("--force", action="store_true")
    _add_rights_args(pg)
    pg.set_defaults(func=cmd_synth_demo)
    # Synthetic demos are authored in-house by default; explicit flags still override.
    pg.set_defaults(rights="owned", source_type="synthetic_generator", source_name="Solemn4D synthetic generator",
                    license_name="in-house synthetic", author="Solemn4D")

    pv = sub.add_parser("version", help="freeze dataset root into an immutable content-hashed version")
    pv.add_argument("root")
    pv.add_argument("--name", required=True, help="version name, e.g. seed-0.2-2026-12")
    pv.add_argument("--split-salt", default="", help="optional salt for deterministic group splits")
    pv.set_defaults(func=cmd_version)

    ps = sub.add_parser("summary", help="summarize manifest.jsonl at dataset root")
    ps.add_argument("root")
    ps.set_defaults(func=cmd_summary)

    pval = sub.add_parser("validate", help="validate all episodes under dataset root")
    pval.add_argument("root")
    pval.set_defaults(func=cmd_validate)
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
