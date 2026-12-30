#!/usr/bin/env python3
"""Relocation-masked byte matcher for COFF .obj vs original PE DLL."""

import argparse
import hashlib
import json
import re
import subprocess
import sys
from pathlib import Path

DECOMP_ROOT = Path(__file__).resolve().parent.parent
BUILD_DIR = DECOMP_ROOT / "build"
CONFIG_PATH = DECOMP_ROOT / "config" / "rendogl_symbols.json"
DEFAULT_PROGRESS_PATH = DECOMP_ROOT / "progress.json"


def parse_obj_functions(obj_path: Path) -> tuple[dict[str, bytes], dict[str, set[int]]]:
    out = subprocess.check_output(
        ["objdump", "-d", "-z", "-r", "-M", "intel", str(obj_path)],
        text=True,
    )
    raw_funcs: dict[str, bytearray] = {}
    raw_relocs: dict[str, set[int]] = {}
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
            cur = raw_name
            raw_funcs[cur] = bytearray()
            raw_relocs[cur] = set()
            continue
        if cur is None:
            continue
        m_rel = re.match(r"\s*([0-9a-fA-F]+):\s+(dir32|REL32|DISP32)\s+", line)
        if m_rel:
            off = int(m_rel.group(1), 16)
            for k in range(4):
                raw_relocs[cur].add(off + k)
            continue
        if "\t" in line:
            parts = line.split("\t")
            if len(parts) >= 2:
                for tok in parts[1].strip().split():
                    if len(tok) == 2:
                        try:
                            raw_funcs[cur].append(int(tok, 16))
                        except ValueError:
                            break
    funcs: dict[str, bytes] = {}
    relocs: dict[str, set[int]] = {}
    for raw_name, body in raw_funcs.items():
        data = bytes(body)
        mask = raw_relocs[raw_name]
        funcs[raw_name] = data
        relocs[raw_name] = mask
        stripped = raw_name.lstrip("_")
        if stripped not in funcs:
            funcs[stripped] = data
            relocs[stripped] = mask
    return funcs, relocs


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


def write_progress(path: Path, target_entry: dict) -> None:
    revision = subprocess.check_output(
        ["git", "rev-parse", "HEAD"], cwd=DECOMP_ROOT, text=True
    ).strip()
    if path.exists():
        data = json.loads(path.read_text(encoding="utf-8"))
        targets = [t for t in data.get("targets", []) if t.get("name") != target_entry["name"]]
    else:
        targets = []
    targets.append(target_entry)
    payload = {
        "schema_version": 1,
        "revision": revision,
        "targets": targets,
    }
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(payload, indent=2) + "\n", encoding="utf-8")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--config", type=Path, default=CONFIG_PATH)
    parser.add_argument("--verbose", "-v", action="store_true", help="Dump hex bytes on mismatch")
    parser.add_argument(
        "--only-diffs",
        "-q",
        action="store_true",
        help="Suppress [MATCH] lines (print headers, diffs, and totals only)",
    )
    parser.add_argument(
        "--write-progress",
        nargs="?",
        const=DEFAULT_PROGRESS_PATH,
        default=None,
        type=Path,
        help="Write/update decomp progress JSON (default: decomp/progress.json)",
    )
    args = parser.parse_args()

    cfg = json.loads(args.config.read_text(encoding="utf-8"))
    dll_path = (DECOMP_ROOT / cfg["binary"]).resolve()
    image_base = int(cfg["image_base"], 16)
    dll_bytes = dll_path.read_bytes()

    expected_sha256 = cfg.get("sha256")
    actual_sha256 = hashlib.sha256(dll_bytes).hexdigest()
    if expected_sha256 and actual_sha256 != expected_sha256.lower():
        print(
            f"SHA-256 mismatch for {dll_path}: expected {expected_sha256}, got {actual_sha256}",
            file=sys.stderr,
        )
        return 1

    target_name = cfg.get("name") or dll_path.stem
    inventory_name = cfg.get("inventory") or target_name
    try:
        config_rel = str(args.config.resolve().relative_to(DECOMP_ROOT))
    except ValueError:
        config_rel = str(args.config)

    total_funcs = 0
    exact_funcs = 0
    total_bytes = 0
    exact_bytes = 0
    masked_bytes = 0
    progress_units: list[dict] = []

    for unit in cfg.get("units", []):
        obj_path = BUILD_DIR / (Path(unit["source"]).stem + ".obj")
        if not obj_path.exists():
            print(f"MISSING OBJ: {obj_path} (run scripts/build.py first)")
            return 1
        funcs, relocs = parse_obj_functions(obj_path)
        compiler = unit.get("compiler", "msvc6.4")
        print(f"=== {unit['source']} ({compiler}) ===")
        progress_funcs: list[dict] = []
        for fn in unit.get("functions", []):
            name = fn["name"]
            symbol = fn.get("symbol", name)
            va = int(fn["va"], 16)
            end_va = int(fn["end_va"], 16)
            orig = dll_bytes[va - image_base : end_va - image_base]
            total_funcs += 1
            total_bytes += len(orig)

            comp_raw = funcs.get(symbol)
            if comp_raw is None:
                print(f"  {name:34s} MISSING in obj (symbol: {symbol})")
                progress_funcs.append({
                    "name": name,
                    "va": fn["va"],
                    "end_va": fn["end_va"],
                    "orig_bytes": len(orig),
                    "comp_bytes": 0,
                    "raw_matched_bytes": 0,
                    "masked_matched_bytes": 0,
                    "reloc_bytes": 0,
                    "exact": False,
                    "status": "missing",
                })
                continue
            comp = strip_nop_pad(comp_raw)
            mask = relocs.get(symbol, set())

            same_len = len(orig) == len(comp)
            cmp_len = min(len(orig), len(comp))
            m_count = sum(
                1 for i in range(cmp_len)
                if i in mask or orig[i] == comp[i]
            )
            masked_bytes += min(m_count, len(orig))
            raw_count = sum(1 for i in range(cmp_len) if orig[i] == comp[i])
            pct = 100.0 * m_count / max(len(orig), len(comp)) if max(len(orig), len(comp)) else 100.0
            is_exact = same_len and m_count == len(orig)
            if is_exact:
                exact_funcs += 1
                exact_bytes += len(orig)

            status = "MATCH" if is_exact else "DIFF "
            if not (args.only_diffs and is_exact):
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

            progress_funcs.append({
                "name": name,
                "va": fn["va"],
                "end_va": fn["end_va"],
                "orig_bytes": len(orig),
                "comp_bytes": len(comp),
                "raw_matched_bytes": raw_count,
                "masked_matched_bytes": min(m_count, len(orig)),
                "reloc_bytes": len(mask),
                "exact": is_exact,
                "status": "match" if is_exact else "diff",
            })

        progress_units.append({
            "source": unit["source"],
            "compiler": compiler,
            "flags": list(unit.get("flags", [])),
            "functions": progress_funcs,
        })

    exact_pct = 100.0 * exact_bytes / total_bytes if total_bytes else 0.0
    masked_pct = 100.0 * masked_bytes / total_bytes if total_bytes else 0.0
    print(
        f"\nTotal: {exact_funcs}/{total_funcs} functions matched | "
        f"exact={exact_bytes}/{total_bytes}B ({exact_pct:.1f}%) | "
        f"masked={masked_bytes}/{total_bytes}B ({masked_pct:.1f}%)"
    )

    if args.write_progress is not None:
        target_entry = {
            "name": target_name,
            "binary": dll_path.name,
            "sha256": actual_sha256,
            "image_base": cfg["image_base"],
            "config": config_rel,
            "inventory": inventory_name,
            "units": progress_units,
        }
        write_progress(args.write_progress, target_entry)
        print(f"Wrote {args.write_progress}")

    return 0 if exact_funcs == total_funcs else 1


if __name__ == "__main__":
    raise SystemExit(main())
