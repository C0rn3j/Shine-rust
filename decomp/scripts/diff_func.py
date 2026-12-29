#!/usr/bin/env python3
"""Relocation-masked byte matcher for COFF .obj vs original PE DLL."""

import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

DECOMP_ROOT = Path(__file__).resolve().parent.parent
BUILD_DIR = DECOMP_ROOT / "build"
CONFIG_PATH = DECOMP_ROOT / "config" / "rendogl_symbols.json"


def parse_obj_functions(obj_path: Path) -> tuple[dict[str, bytes], dict[str, set[int]]]:
    out = subprocess.check_output(
        ["objdump", "-d", "-r", "-M", "intel", str(obj_path)],
        text=True,
    )
    funcs: dict[str, bytearray] = {}
    relocs: dict[str, set[int]] = {}
    cur: str | None = None
    for line in out.splitlines():
        if line.startswith("Disassembly of section "):
            cur = None
            continue
        if line.endswith(">:"):
            raw_name = line.split("<", 1)[1].split(">", 1)[0]
            if raw_name.startswith("$"):
                # VC6 internal local label inside the current function (e.g. $L346).
                continue
            cur = raw_name.lstrip("_")
            funcs[cur] = bytearray()
            relocs[cur] = set()
            continue
        if cur is None:
            continue
        m_rel = re.match(r"\s*([0-9a-fA-F]+):\s+(dir32|REL32|DISP32)\s+", line)
        if m_rel:
            off = int(m_rel.group(1), 16)
            for k in range(4):
                relocs[cur].add(off + k)
            continue
        if "\t" in line:
            parts = line.split("\t")
            if len(parts) >= 2:
                for tok in parts[1].strip().split():
                    if len(tok) == 2:
                        try:
                            funcs[cur].append(int(tok, 16))
                        except ValueError:
                            break
    return {k: bytes(v) for k, v in funcs.items()}, relocs


def strip_nop_pad(data: bytes) -> bytes:
    while data.endswith(b"\x90"):
        data = data[:-1]
    return data


def first_diff_summary(orig: bytes, comp: bytes, mask: set[int], max_show: int = 8) -> str:
    diffs = []
    limit = min(len(orig), len(comp))
    for i in range(limit):
        if i in mask:
            continue
        if orig[i] != comp[i]:
            diffs.append(f"+0x{i:x}: {orig[i]:02x}!={comp[i]:02x}")
            if len(diffs) >= max_show:
                break
    return ", ".join(diffs)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--config", type=Path, default=CONFIG_PATH)
    parser.add_argument("--verbose", "-v", action="store_true", help="Dump hex bytes on mismatch")
    args = parser.parse_args()

    cfg = json.loads(args.config.read_text())
    dll_path = (DECOMP_ROOT / cfg["binary"]).resolve()
    image_base = int(cfg["image_base"], 16)
    dll_bytes = dll_path.read_bytes()

    total_funcs = 0
    exact_funcs = 0
    total_bytes = 0
    matched_bytes = 0

    for unit in cfg.get("units", []):
        obj_path = BUILD_DIR / (Path(unit["source"]).stem + ".obj")
        if not obj_path.exists():
            print(f"MISSING OBJ: {obj_path} (run scripts/build.py first)")
            return 1
        funcs, relocs = parse_obj_functions(obj_path)
        print(f"=== {unit['source']} ({unit.get('compiler', 'msvc6.4')}) ===")
        for fn in unit.get("functions", []):
            name = fn["name"]
            va = int(fn["va"], 16)
            end_va = int(fn["end_va"], 16)
            orig = dll_bytes[va - image_base : end_va - image_base]
            total_funcs += 1
            total_bytes += len(orig)

            comp_raw = funcs.get(name)
            if comp_raw is None:
                print(f"  {name:34s} MISSING in obj")
                continue
            comp = strip_nop_pad(comp_raw)
            mask = relocs.get(name, set())

            same_len = len(orig) == len(comp)
            cmp_len = min(len(orig), len(comp))
            m_count = sum(
                1 for i in range(cmp_len)
                if i in mask or orig[i] == comp[i]
            )
            matched_bytes += m_count if same_len else min(m_count, len(orig))
            raw_count = sum(1 for i in range(cmp_len) if orig[i] == comp[i])
            pct = 100.0 * m_count / max(len(orig), len(comp)) if max(len(orig), len(comp)) else 100.0
            is_exact = same_len and m_count == len(orig)
            if is_exact:
                exact_funcs += 1

            status = "MATCH" if is_exact else "DIFF "
            print(
                f"  [{status}] {name:34s} orig={len(orig):3d}B comp={len(comp):3d}B "
                f"raw={raw_count:3d} masked={m_count:3d}/{len(orig):3d} ({pct:5.1f}%) "
                f"reloc={len(mask)}B"
            )
            if not is_exact:
                summary = first_diff_summary(orig, comp, mask)
                if summary:
                    print(f"          diffs: {summary}")
                if args.verbose:
                    print(f"          orig: {orig.hex(' ')}")
                    print(f"          comp: {comp.hex(' ')}")

    print(
        f"\nTotal: {exact_funcs}/{total_funcs} functions matched | "
        f"{matched_bytes}/{total_bytes} bytes ({100.0 * matched_bytes / total_bytes if total_bytes else 0.0:.1f}%)"
    )
    return 0 if exact_funcs == total_funcs else 1


if __name__ == "__main__":
    raise SystemExit(main())
