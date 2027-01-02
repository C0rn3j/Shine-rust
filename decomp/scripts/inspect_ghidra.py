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
import struct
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
_DAT_VA_RE = re.compile(r"\b(_?(?:PTR_)?DAT_)[0-9a-fA-F]{6,8}\b")
_FUN_LAB_VA_RE = re.compile(r"\b(FUN_|LAB_|SUB_)[0-9a-fA-F]{6,8}\b")
_STR_LABEL_VA_RE = re.compile(r"\b((?:s_|u_)[A-Za-z0-9_]+?)_[0-9a-fA-F]{6,8}\b")
_EXTRACT_STR_LABEL_RE = re.compile(r"\b(?:s_|u_)[A-Za-z0-9_]+?_([0-9a-fA-F]{6,8})\b")
_EXTRACT_DAT_RE = re.compile(r"\b(?:PTR_)?DAT_([0-9a-fA-F]{6,8})\b")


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


def normalize_ghidra_addrs(lines: list[str]) -> list[str]:
    """Normalize Ghidra auto-generated hex VA suffixes for clean cross-version diffs."""
    out: list[str] = []
    for line in lines:
        s = _DAT_VA_RE.sub(r"\1<VA>", line)
        s = _FUN_LAB_VA_RE.sub(r"\1<VA>", s)
        s = _STR_LABEL_VA_RE.sub(r"\1_<VA>", s)
        out.append(s)
    return out


def _load_pe_image(target: str) -> tuple[bytes, int, list[tuple[int, int, int, int]]]:
    cfg_path = diff_func.TARGET_CONFIGS.get(target)
    if cfg_path is None or not cfg_path.is_file():
        raise FileNotFoundError(f"Target config not found for {target!r}")
    cfg = json.loads(cfg_path.read_text(encoding="utf-8"))
    bin_path = (DECOMP_ROOT / cfg["binary"]).resolve()
    raw = bin_path.read_bytes()
    pe_off = struct.unpack_from("<I", raw, 0x3C)[0]
    nsec = struct.unpack_from("<H", raw, pe_off + 6)[0]
    opt_sz = struct.unpack_from("<H", raw, pe_off + 20)[0]
    image_base = struct.unpack_from("<I", raw, pe_off + 24 + 28)[0]
    sec_off = pe_off + 24 + opt_sz
    sections: list[tuple[int, int, int, int]] = []
    for i in range(nsec):
        o = sec_off + i * 40
        vsz, vrva, rsz, rptr = struct.unpack_from("<IIII", raw, o + 8)
        sections.append((vsz, vrva, rsz, rptr))
    return raw, image_base, sections


def _read_pe_va(
    raw: bytes,
    image_base: int,
    sections: list[tuple[int, int, int, int]],
    va: int,
    size: int,
) -> bytes:
    rva = va - image_base
    if rva < 0:
        return b""
    for vsz, vrva, rsz, rptr in sections:
        span = max(vsz, rsz)
        if vrva <= rva < vrva + span:
            off = rptr + (rva - vrva)
            if off >= rptr + rsz:
                return b""
            avail = min(size, (rptr + rsz) - off, len(raw) - off)
            if avail <= 0:
                return b""
            return raw[off : off + avail]
    return b""


def _is_printable_byte(b: int) -> bool:
    return (0x20 <= b < 0x7F) or b in (9, 10, 13)


def _read_pe_cstring(
    raw: bytes,
    image_base: int,
    sections: list[tuple[int, int, int, int]],
    va: int,
    max_len: int = 256,
) -> str | None:
    buf = _read_pe_va(raw, image_base, sections, va, max_len)
    if not buf:
        return None
    nul = buf.find(b"\x00")
    if nul <= 0:
        return None
    sbytes = buf[:nul]
    if not all(_is_printable_byte(b) for b in sbytes):
        return None
    return sbytes.decode("ascii")


def extract_ghidra_string_vas(text: str) -> list[int]:
    """Extract deduplicated hex VAs referenced by Ghidra string/DAT labels."""
    seen: set[int] = set()
    out: list[int] = []
    for pat in (_EXTRACT_STR_LABEL_RE, _EXTRACT_DAT_RE):
        for m in pat.finditer(text):
            va = int(m.group(1), 16)
            if va not in seen:
                seen.add(va)
                out.append(va)
    return out


def scan_pe_strings_range(
    raw: bytes,
    image_base: int,
    sections: list[tuple[int, int, int, int]],
    start_va: int,
    end_va: int,
    min_len: int = 2,
) -> list[tuple[int, str]]:
    """Scan a VA range in a PE image and return printable C strings."""
    data = _read_pe_va(raw, image_base, sections, start_va, end_va - start_va)
    results: list[tuple[int, str]] = []
    i = 0
    n = len(data)
    while i < n:
        if data[i] == 0:
            i += 1
            continue
        j = data.find(b"\x00", i)
        if j == -1:
            break
        sbytes = data[i:j]
        if len(sbytes) >= min_len and all(_is_printable_byte(b) for b in sbytes):
            results.append((start_va + i, sbytes.decode("ascii")))
        i = j + 1
    return results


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
    parser.add_argument("--exact-pair", action="store_true", help="Disable hex address normalization in --pair diffs")
    parser.add_argument("--strings", action="store_true", help="Resolve referenced Ghidra string/DAT VAs from the target PE")
    parser.add_argument("--strings-range", help="Scan a PE VA range 0xSTART..0xEND for printable C strings")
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
        strings_range = _parse_va_range(args.strings_range) if args.strings_range else None
        explicit_end_va = tm._parse_hex_int(args.end_va) if args.end_va else None
    except ValueError as exc:
        print(str(exc), file=sys.stderr)
        return 1

    if strings_range is not None:
        try:
            raw, image_base, sections = _load_pe_image(target)
        except FileNotFoundError as exc:
            print(str(exc), file=sys.stderr)
            return 1
        for va, s in scan_pe_strings_range(raw, image_base, sections, strings_range[0], strings_range[1]):
            print(f"0x{va:08x}: {s!r}")
        return 0

    if not vas and va_range is None and not args.func:
        print("Specify at least one of --va, --range, --func, or --strings-range", file=sys.stderr)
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

    pe_data: tuple[bytes, int, list[tuple[int, int, int, int]]] | None = None
    if args.strings:
        try:
            pe_data = _load_pe_image(target)
        except FileNotFoundError as exc:
            print(str(exc), file=sys.stderr)
            return 1

    for idx, e in enumerate(selected):
        if idx:
            print()
        raw_text = e.path.read_text(encoding="utf-8", errors="replace")
        text = raw_text if args.raw else strip_ghidra_boilerplate(raw_text)
        print(text, end="" if text.endswith("\n") else "\n")
        if pe_data is not None:
            raw, image_base, sections = pe_data
            resolved: list[tuple[int, str]] = []
            for sva in extract_ghidra_string_vas(text):
                sval = _read_pe_cstring(raw, image_base, sections, sva)
                if sval is not None:
                    resolved.append((sva, sval))
            if resolved:
                print("// Strings:")
                for sva, sval in resolved:
                    print(f"//   0x{sva:08x}: {sval!r}")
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
            elif not args.exact_pair:
                norm_a = normalize_ghidra_addrs(body_a)
                norm_b = normalize_ghidra_addrs(body_b)
                if norm_a == norm_b:
                    print(f"// [IDENTICAL (addr-only diff) in {pair_target} @ 0x{pe.va:08x}]")
                else:
                    diff_lines = list(
                        difflib.unified_diff(
                            norm_a,
                            norm_b,
                            fromfile=f"{target}:0x{e.va:08x}",
                            tofile=f"{pair_target}:0x{pe.va:08x}",
                            n=3,
                            lineterm="",
                        )
                    )
                    for dl in diff_lines:
                        print(dl)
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
