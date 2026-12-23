#!/usr/bin/env python3
"""Parse OG ShineEng.dll CIdealWorld CP1251 bot logs (Data/Cache/<Bot><Id>.log).

Extracts winning and rejected sentences along with every `История оценивания:` rule
evaluation (In, Out, d, Rule, Parent) into structured JSON or a concise summary table
for building/verifying golden Rust unit tests in src/engine/bot_logic.rs.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from collections import defaultdict
from pathlib import Path
from typing import Any, Dict, List, Optional


FRAME_RE = re.compile(r"^(\d{5})\.\d\|")
WIN_RE = re.compile(
    r"Run sentence\s+:([^;]+);\s*Ty=(\d+);\s*ST=(\d+);\s*fP=\s*([-0-9.]+);\s*iP=(-?\d+);"
    r"(?:\s*Subj=([^;]+);)?\s*ExRu=(-?\d+);\s*plus=\s*([-0-9.]+);"
)
ALT_RE = re.compile(
    r"^\s*\|\s*\|\s*([A-Za-z0-9_]+):\s*fP=\s*([-0-9.]+);\s*iP=(-?\d+);"
    r"(?:\s*Subj=([^;]+);)?(?:\s*\(\d+\);)?\s*ExRu=(-?\d+);\s*plus=\s*([-0-9.]+);"
)
RULE_RE = re.compile(
    r"In:\s*([-0-9.]+);\s*Out:\s*([-0-9.]+);\s*d:\s*([-0-9.]+);\s*Rule:\s*([^;]+);\s*Rule->Parent:\s*(.+)$"
)


def parse_og_bot_log(path: Path) -> List[Dict[str, Any]]:
    text = path.read_bytes().decode("cp1251", errors="replace")
    records: List[Dict[str, Any]] = []
    cur_frame = 0
    cur_rec: Optional[Dict[str, Any]] = None

    for line_no, line in enumerate(text.splitlines(), 1):
        fm = FRAME_RE.match(line)
        if fm:
            cur_frame = int(fm.group(1))

        wm = WIN_RE.search(line)
        if wm:
            cur_rec = {
                "file": path.name,
                "line": line_no,
                "frame": cur_frame,
                "won": True,
                "sentence": wm.group(1).strip(),
                "ty": int(wm.group(2)),
                "st": int(wm.group(3)),
                "fp": float(wm.group(4)),
                "ip": int(wm.group(5)),
                "subj": wm.group(6).strip() if wm.group(6) else "",
                "exru": int(wm.group(7)),
                "plus": float(wm.group(8)),
                "rules": [],
            }
            records.append(cur_rec)
            continue

        am = ALT_RE.match(line)
        if am:
            cur_rec = {
                "file": path.name,
                "line": line_no,
                "frame": cur_frame,
                "won": False,
                "sentence": am.group(1).strip(),
                "ty": None,
                "st": None,
                "fp": float(am.group(2)),
                "ip": int(am.group(3)),
                "subj": am.group(4).strip() if am.group(4) else "",
                "exru": int(am.group(5)),
                "plus": float(am.group(6)),
                "rules": [],
            }
            records.append(cur_rec)
            continue

        rm = RULE_RE.search(line)
        if rm and cur_rec is not None:
            cur_rec["rules"].append(
                {
                    "in": float(rm.group(1)),
                    "out": float(rm.group(2)),
                    "d": float(rm.group(3)),
                    "rule": rm.group(4).strip(),
                    "parent": rm.group(5).strip(),
                }
            )
    return records


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log_paths", nargs="+", type=Path, help="Path(s) to OG Data/Cache/*.log files (or a Cache directory)")
    parser.add_argument("--rule", default="", help="Only show evaluations touching rule name substring (e.g. R_BaseGetItem)")
    parser.add_argument("--sentence", default="", help="Filter by sentence name substring (e.g. S_TakeItem)")
    parser.add_argument("--frames", default="", help="Optional frame range LO:HI (e.g. 3:10)")
    parser.add_argument("--nonzero-only", action="store_true", help="Only print rules where d != 0.0")
    parser.add_argument("--summary", action="store_true", help="Print per-rule invocation count & min/max delta summary")
    parser.add_argument("--json-out", type=Path, default=None, help="Write extracted evaluations to JSON")
    parser.add_argument("--limit", type=int, default=40, help="Max evaluations to print in table mode (default: 40)")
    args = parser.parse_args()

    files: List[Path] = []
    for p in args.log_paths:
        if p.is_dir():
            files.extend(sorted(p.glob("*.log")))
        elif p.is_file():
            files.append(p)
        else:
            print(f"ERROR: path not found: {p}", file=sys.stderr)
            return 2

    if not files:
        print("ERROR: no .log files found.", file=sys.stderr)
        return 2

    frame_lo, frame_hi = 0, 10**9
    if args.frames:
        if ":" in args.frames:
            a, b = args.frames.split(":", 1)
            frame_lo = int(a) if a else 0
            frame_hi = int(b) if b else 10**9
        else:
            frame_lo = frame_hi = int(args.frames)

    all_recs: List[Dict[str, Any]] = []
    for f in files:
        for rec in parse_og_bot_log(f):
            if not (frame_lo <= rec["frame"] <= frame_hi):
                continue
            if args.sentence and args.sentence.lower() not in rec["sentence"].lower():
                continue
            rules = rec["rules"]
            if args.rule:
                rules = [r for r in rules if args.rule.lower() in r["rule"].lower()]
            if args.nonzero_only:
                rules = [r for r in rules if abs(r["d"]) > 1e-6]
            if (args.rule or args.nonzero_only) and not rules:
                continue
            rec_out = dict(rec)
            rec_out["rules"] = rules
            all_recs.append(rec_out)

    if args.json_out is not None:
        args.json_out.parent.mkdir(parents=True, exist_ok=True)
        args.json_out.write_text(json.dumps(all_recs, indent=2) + "\n", encoding="utf-8")
        print(f"Wrote {len(all_recs)} sentence evaluations to {args.json_out}")

    if args.summary:
        stats: Dict[str, List[float]] = defaultdict(list)
        for rec in all_recs:
            for r in rec["rules"]:
                stats[r["rule"]].append(r["d"])
        print(f"{'Rule':<28} | {'Count':>6} | {'NonZero':>7} | {'Min d':>10} | {'Max d':>10}")
        print("-" * 74)
        for rule in sorted(stats):
            ds = stats[rule]
            nz = sum(1 for x in ds if abs(x) > 1e-6)
            print(f"{rule:<28} | {len(ds):>6} | {nz:>7} | {min(ds):>10.1f} | {max(ds):>10.1f}")
        return 0

    for rec in all_recs[: args.limit]:
        tag = "WIN" if rec["won"] else "ALT"
        print(
            f"[{rec['file']} f={rec['frame']:04d} {tag}] {rec['sentence']} subj={rec['subj'] or '-'} "
            f"fP={rec['fp']:.1f} plus={rec['plus']:.1f}"
        )
        for r in rec["rules"]:
            print(f"    {r['rule']:<22} ({r['parent']:<20}): {r['in']:8.1f} -> {r['out']:8.1f} (d={r['d']:+8.1f})")
    if len(all_recs) > args.limit:
        print(f"... ({len(all_recs) - args.limit} more evaluations omitted; pass --limit N or --json-out)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
