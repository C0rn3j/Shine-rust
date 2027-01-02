#!/usr/bin/env python3
"""Token-efficient query/diff/disasm helper over .cache/ghidra/ and target binaries."""

from __future__ import annotations

import argparse
import csv
from dataclasses import dataclass
import difflib
import json
from pathlib import Path
import re
import sys

SCRIPT_DIR = Path(__file__).resolve().parent
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

import diff_func
import try_match as tm

DECOMP_ROOT = diff_func.DECOMP_ROOT
GHIDRA_CACHE_ROOT = DECOMP_ROOT.parent / ".cache" / "ghidra"
_RANGE_RE = re.compile(r"^(?:0x)?([0-9a-fA-F]+)\.\.(?:0x)?([0-9a-fA-F]+)$")
_HEADER_VA_NAME_RE = re.compile(r"^//\s*(?:0x)?([0-9a-fA-F]+)\s+(.*)$")
_WARNING_LINE_RE = re.compile(r"^\s*/\*\s*WARNING:.*?\*/\s*$")


@dataclass
class GhidraEntry:
    va: int
    name: str
    signature: str
    path: Path
    size: int | None = None


def _canonical_target(name: str) -> str:
    lookup = {k.lower(): k for k in diff_func.TARGET_CONFIGS}
    key = name.lower()
    if key in lookup:
        return lookup[key]
    return name


def _target_inventory(target: str) -> str:
    if target in diff_func.TARGET_CONFIGS and diff_func.TARGET_CONFIGS[target].is_file():
        cfg = json.loads(diff_func.TARGET_CONFIGS[target].read_text(encoding="utf-8"))
        return cfg.get("inventory") or target
    return target


def _cache_dir_for(target: str, override: Path | None = None) -> Path:
    if override is not None:
        return override
    inv = _target_inventory(target)
    cand = GHIDRA_CACHE_ROOT / inv
    if cand.is_dir():
        return cand
    return GHIDRA_CACHE_ROOT / target


def _load_sizes(target: str) -> dict[int, int]:
    inv = _target_inventory(target)
    csv_path = DECOMP_ROOT.parent / "progress" / f"{inv}-function-quality.csv"
    sizes: dict[int, int] = {}
    if csv_path.is_file():
        with csv_path.open(newline="", encoding="utf-8") as fh:
            for row in csv.DictReader(fh):
                try:
                    sizes[int(row["address"], 16)] = int(row["body_size"])
                except (KeyError, ValueError):
                    continue
    return sizes


def index_cache(cache_dir: Path, sizes: dict[int, int] | None = None) -> list[GhidraEntry]:
    if not cache_dir.is_dir():
        raise FileNotFoundError(f"Ghidra cache dir not found: {cache_dir}")
    entries: list[GhidraEntry] = []
    size_map = sizes or {}
    for p in sorted(cache_dir.glob("*.c")):
        stem = p.stem
        try:
            va = int(stem, 16)
        except ValueError:
            continue
        name = stem
        sig = ""
        with p.open(encoding="utf-8", errors="replace") as fh:
            line1 = fh.readline().strip()
            line2 = fh.readline().strip()
        m = _HEADER_VA_NAME_RE.match(line1)
        if m:
            name = m.group(2).strip()
        if line2.startswith("//"):
            sig = line2[2:].strip()
        entries.append(GhidraEntry(va=va, name=name, signature=sig, path=p, size=size_map.get(va)))
    return entries


def strip_ghidra_boilerplate(text: str) -> str:
    """Strip /* WARNING: ... */ lines and collapse runs of >2 blank lines."""
    out_lines: list[str] = []
    blank_run = 0
    for line in text.splitlines():
        if _WARNING_LINE_RE.match(line):
            continue
        if not line.strip():
            blank_run += 1
            if blank_run > 2:
                continue
        else:
            blank_run = 0
        out_lines.append(line)
    return "\n".join(out_lines).rstrip() + "\n"


def _body_lines_without_header(text: str) -> list[str]:
    lines = text.splitlines()
    idx = 0
    while idx < len(lines) and (lines[idx].startswith("//") or not lines[idx].strip()):
        idx += 1
    return lines[idx:]


def _build_pair_map(entries: list[GhidraEntry]) -> tuple[dict[str, GhidraEntry], dict[str, GhidraEntry]]:
    by_exact: dict[str, GhidraEntry] = {}
    by_tail: dict[str, GhidraEntry] = {}
    for e in entries:
        by_exact.setdefault(e.name, e)
        if "::" in e.name:
            by_tail.setdefault(e.name.rsplit("::", 1)[1], e)
    return by_exact, by_tail


def _find_pair(entry: GhidraEntry, by_exact: dict[str, GhidraEntry], by_tail: dict[str, GhidraEntry]) -> GhidraEntry | None:
    if entry.name in by_exact:
        return by_exact[entry.name]
    if "::" in entry.name:
        tail = entry.name.rsplit("::", 1)[1]
        if tail in by_exact:
            return by_exact[tail]
        if tail in by_tail:
            return by_tail[tail]
    elif entry.name in by_tail:
        return by_tail[entry.name]
    return None


def _parse_va_range(raw: str) -> tuple[int, int]:
    m = _RANGE_RE.match(raw.strip())
    if not m:
        raise ValueError(f"Invalid --range {raw!r} (expected 0xSTART..0xEND)")
    start = int(m.group(1), 16)
    end = int(m.group(2), 16)
    if end <= start:
        raise ValueError(f"Invalid --range {raw!r}: end must be greater than start")
    return start, end


def _select_entries(
    entries: list[GhidraEntry],
    vas: list[int],
    va_range: tuple[int, int] | None,
    funcs: list[str],
) -> list[GhidraEntry]:
    va_set = set(vas)
    needles = [f.lower() for f in funcs]
    selected: list[GhidraEntry] = []
    for e in entries:
        if e.va in va_set:
            selected.append(e)
        elif va_range is not None and va_range[0] <= e.va < va_range[1]:
            selected.append(e)
        elif needles and any(n in e.name.lower() for n in needles):
            selected.append(e)
    return selected


def _parse_around_offset(raw: str, base_va: int, image_base: int) -> int:
    s = raw.strip().lower()
    if s.startswith("+"):
        return int(s[1:], 16)
    val = int(s, 16)
    if val >= image_base:
        return val - base_va
    return val


def run_disasm(
    target: str,
    vas: list[int],
    *,
    explicit_end_va: int | None,
    around_raw: str | None,
    window: int,
    max_insns: int,
) -> int:
    if explicit_end_va is not None and len(vas) != 1:
        print("--end-va can only be used with a single --va", file=sys.stderr)
        return 1
    for va in vas:
        spec = tm.resolve_target(target, va=va, end_va=explicit_end_va)
        data = tm.load_target_bytes(spec)
        insns = tm.disassemble_bytes(data, spec.va)
        print(f"=== {target} {spec.name} (0x{spec.va:08x}..0x{spec.end_va:08x}, {len(data)}B, {len(insns)} insns) ===")
        if around_raw is not None:
            target_off = _parse_around_offset(around_raw, spec.va, spec.image_base)
            center = 0
            for idx, insn in enumerate(insns):
                if insn.offset >= target_off:
                    center = idx
                    break
                center = idx
            lo = max(0, center - window)
            hi = min(len(insns), center + window + 1)
            sliced = insns[lo:hi]
            if lo > 0:
                print(f"  ... ({lo} insns omitted before)")
            for insn in sliced:
                marker = ">" if insn.offset == insns[center].offset else " "
                print(f" {marker} +{insn.offset:04x} (0x{insn.va:08x}): {insn.raw.hex(' '):24s} {insn.text}")
            if hi < len(insns):
                print(f"  ... ({len(insns) - hi} insns omitted after)")
        else:
            shown = insns[:max_insns]
            for insn in shown:
                print(f"   +{insn.offset:04x} (0x{insn.va:08x}): {insn.raw.hex(' '):24s} {insn.text}")
            if len(insns) > max_insns:
                print(f"  ... ({len(insns) - max_insns} insns omitted; pass --max-insns or --around)")
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--target", default="ShineMap_v50", help="Target name (default: ShineMap_v50)")
    parser.add_argument("--cache-dir", type=Path, default=None, help="Override Ghidra .c cache dir")
    parser.add_argument("--pair", help="Pair functions against another target's Ghidra cache")
    parser.add_argument("--pair-cache-dir", type=Path, default=None, help="Override paired Ghidra .c cache dir")
    parser.add_argument("--va", action="append", default=[], help="Function VA (hex, repeatable)")
    parser.add_argument("--range", help="VA range 0xSTART..0xEND")
    parser.add_argument("--func", action="append", default=[], help="Case-insensitive name substring (repeatable)")
    parser.add_argument("--list", action="store_true", help="Compact 1-line-per-function listing")
    parser.add_argument("--raw", action="store_true", help="Keep verbatim Ghidra output (no warning stripping)")
    parser.add_argument("--disasm", action="store_true", help="Disassemble original PE bytes instead of dumping .c")
    parser.add_argument("--end-va", help="Explicit end VA for --disasm (single --va only)")
    parser.add_argument("--around", help="Offset (+0xXX) or VA to center --disasm output on")
    parser.add_argument("--window", type=int, default=15, help="Insns before/after --around (default: 15)")
    parser.add_argument("--max-insns", type=int, default=80, help="Max insns for --disasm without --around (default: 80)")
    args = parser.parse_args(argv)

    target = _canonical_target(args.target)
    try:
        vas = [tm._parse_hex_int(v) for v in args.va]
        va_range = _parse_va_range(args.range) if args.range else None
        explicit_end_va = tm._parse_hex_int(args.end_va) if args.end_va else None
    except ValueError as exc:
        print(str(exc), file=sys.stderr)
        return 1

    if not vas and va_range is None and not args.func:
        print("Specify at least one of --va, --range, or --func", file=sys.stderr)
        return 1

    if args.disasm:
        if not vas:
            cache_dir = _cache_dir_for(target, args.cache_dir)
            entries = index_cache(cache_dir, _load_sizes(target))
            sel = _select_entries(entries, vas, va_range, args.func)
            vas = [e.va for e in sel]
        if not vas:
            print("No matching functions found for --disasm", file=sys.stderr)
            return 1
        return run_disasm(
            target,
            vas,
            explicit_end_va=explicit_end_va,
            around_raw=args.around,
            window=args.window,
            max_insns=args.max_insns,
        )

    cache_dir = _cache_dir_for(target, args.cache_dir)
    try:
        entries = index_cache(cache_dir, _load_sizes(target))
    except FileNotFoundError as exc:
        print(str(exc), file=sys.stderr)
        return 1

    selected = _select_entries(entries, vas, va_range, args.func)
    if not selected:
        print("No matching cached Ghidra functions found", file=sys.stderr)
        return 1

    pair_target = _canonical_target(args.pair) if args.pair else None
    pair_exact: dict[str, GhidraEntry] = {}
    pair_tail: dict[str, GhidraEntry] = {}
    if pair_target:
        pair_dir = _cache_dir_for(pair_target, args.pair_cache_dir)
        pair_entries = index_cache(pair_dir, _load_sizes(pair_target))
        pair_exact, pair_tail = _build_pair_map(pair_entries)

    if args.list:
        for e in selected:
            sz = f"{e.size:4d}B" if e.size is not None else "   ?B"
            line = f"0x{e.va:08x}  {sz}  {e.name}"
            if e.signature:
                line += f"  | {e.signature}"
            if pair_target:
                pe = _find_pair(e, pair_exact, pair_tail)
                if pe is not None:
                    psz = f"{pe.size}B" if pe.size is not None else "?B"
                    line += f"  || {pair_target}: 0x{pe.va:08x} ({psz})"
                else:
                    line += f"  || {pair_target}: -"
            print(line)
        print(f"({len(selected)} functions)")
        return 0

    for idx, e in enumerate(selected):
        if idx:
            print()
        raw_text = e.path.read_text(encoding="utf-8", errors="replace")
        text = raw_text if args.raw else strip_ghidra_boilerplate(raw_text)
        print(text, end="" if text.endswith("\n") else "\n")
        if pair_target:
            pe = _find_pair(e, pair_exact, pair_tail)
            if pe is None:
                print(f"// [NO PAIR in {pair_target}]")
                continue
            p_raw = pe.path.read_text(encoding="utf-8", errors="replace")
            p_text = p_raw if args.raw else strip_ghidra_boilerplate(p_raw)
            body_a = _body_lines_without_header(text)
            body_b = _body_lines_without_header(p_text)
            if body_a == body_b:
                print(f"// [IDENTICAL in {pair_target} @ 0x{pe.va:08x}]")
            else:
                diff_lines = list(
                    difflib.unified_diff(
                        body_a,
                        body_b,
                        fromfile=f"{target}:0x{e.va:08x}",
                        tofile=f"{pair_target}:0x{pe.va:08x}",
                        n=3,
                        lineterm="",
                    )
                )
                for dl in diff_lines:
                    print(dl)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
