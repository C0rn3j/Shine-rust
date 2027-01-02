#!/usr/bin/env python3
"""Relocation-masked byte matcher for COFF .obj vs original PE DLL."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import os
import re
import struct
import subprocess
import sys
from pathlib import Path

DECOMP_ROOT = Path(__file__).resolve().parent.parent
BUILD_DIR = (
    Path(os.environ["DECOMP_BUILD_DIR"]).resolve()
    if os.environ.get("DECOMP_BUILD_DIR")
    else DECOMP_ROOT / "build"
)
CONFIG_PATH = DECOMP_ROOT / "config" / "rendogl_symbols.json"
TARGET_CONFIGS = {
    "RendOGL": DECOMP_ROOT / "config" / "rendogl_symbols.json",
    "ShineEng": DECOMP_ROOT / "config" / "shineeng_symbols.json",
    "RendD3D8": DECOMP_ROOT / "config" / "rendd3d8_symbols.json",
    "ShineMap_v50": DECOMP_ROOT / "config" / "shinemap_v50_symbols.json",
    "ShineMap_v51": DECOMP_ROOT / "config" / "shinemap_v51_symbols.json",
}
DEFAULT_PROGRESS_PATH = DECOMP_ROOT / "progress.json"


def set_build_dir(path: Path | None) -> Path:
    global BUILD_DIR
    if path is not None:
        BUILD_DIR = path.resolve()
    return BUILD_DIR


def obj_path_for(unit: dict, build_dir: Path | None = None) -> Path:
    src = Path(unit["source"])
    rel = src.relative_to("src") if src.parts and src.parts[0] == "src" else src
    base = build_dir if build_dir is not None else BUILD_DIR
    return base / rel.with_suffix(".obj")


def resolve_configs(config: Path | None, target: str | None) -> list[Path]:
    if config is not None:
        return [config]
    if target is not None and target.lower() != "all":
        lookup = {k.lower(): v for k, v in TARGET_CONFIGS.items()}
        key = target.lower()
        if key not in lookup:
            raise ValueError(
                f"Unknown target {target!r} (expected one of: {', '.join(TARGET_CONFIGS)}, all)"
            )
        return [lookup[key]]
    return [p for p in TARGET_CONFIGS.values() if p.exists()]


_IMAGE_SCN_CNT_CODE = 0x20
_IMAGE_SCN_MEM_EXECUTE = 0x20000000
_IMAGE_SCN_LNK_NRELOC_OVFL = 0x01000000
_IMAGE_REL_I386_DIR32 = 6
_IMAGE_REL_I386_REL32 = 20
_IMAGE_SYM_CLASS_EXTERNAL = 2
_IMAGE_SYM_CLASS_STATIC = 3


def parse_obj_functions(obj_path: Path) -> tuple[dict[str, bytes], dict[str, set[int]]]:
    data = obj_path.read_bytes()
    if len(data) < 20:
        return {}, {}
    _machine, nsec, _ts, symtab, nsyms, opt_size, _chars = struct.unpack_from("<HHIIIHH", data, 0)
    sec_off = 20 + opt_size
    strtab_off = symtab + nsyms * 18

    def read_name(raw8: bytes) -> str:
        zero, off = struct.unpack_from("<II", raw8, 0)
        if zero == 0:
            end = data.index(b"\x00", strtab_off + off)
            return data[strtab_off + off : end].decode("ascii", errors="replace")
        return raw8.rstrip(b"\x00").decode("ascii", errors="replace")

    sections: list[tuple[bool, bytes, list[int]]] = []
    for i in range(nsec):
        off = sec_off + i * 40
        _vsize, _vaddr, raw_sz, raw_ptr, rel_ptr, _lnum_ptr, nrel, _nlnum, flags = (
            struct.unpack_from("<IIIIIIHHI", data, off + 8)
        )
        is_code = bool(flags & (_IMAGE_SCN_CNT_CODE | _IMAGE_SCN_MEM_EXECUTE))
        body = data[raw_ptr : raw_ptr + raw_sz] if (is_code and raw_sz and raw_ptr) else b""
        if is_code and nrel == 0xFFFF and (flags & _IMAGE_SCN_LNK_NRELOC_OVFL):
            real_nrel = struct.unpack_from("<I", data, rel_ptr)[0]
            rel_start = rel_ptr + 10
            rel_count = max(0, real_nrel - 1)
        else:
            rel_start = rel_ptr
            rel_count = nrel if is_code else 0
        rel_offs: list[int] = []
        if is_code and rel_count:
            for j in range(rel_count):
                rva, _symidx, rtype = struct.unpack_from("<IIH", data, rel_start + j * 10)
                if rtype in (_IMAGE_REL_I386_DIR32, _IMAGE_REL_I386_REL32):
                    rel_offs.append(rva)
        sections.append((is_code, body, rel_offs))

    sec_syms: dict[int, list[tuple[int, int, int, str]]] = {}
    idx = 0
    while idx < nsyms:
        pos = symtab + idx * 18
        raw_name, val, sec_num, _sym_type, storage, naux = struct.unpack_from("<8sIhHBB", data, pos)
        if 1 <= sec_num <= nsec and sections[sec_num - 1][0]:
            if storage in (_IMAGE_SYM_CLASS_EXTERNAL, _IMAGE_SYM_CLASS_STATIC):
                name = read_name(raw_name)
                if not (storage == _IMAGE_SYM_CLASS_STATIC and naux > 0) and not name.startswith("$"):
                    prio = 0 if storage == _IMAGE_SYM_CLASS_EXTERNAL else 1
                    sec_syms.setdefault(sec_num - 1, []).append((val, prio, idx, name))
        idx += 1 + naux

    raw_funcs: dict[str, bytes] = {}
    raw_relocs: dict[str, set[int]] = {}
    for sidx, syms in sec_syms.items():
        _is_code, body, rel_offs = sections[sidx]
        syms.sort(key=lambda t: (t[0], t[1], t[2]))
        dedup: list[tuple[int, str]] = []
        for val, _prio, _s_idx, name in syms:
            if dedup and dedup[-1][0] == val:
                continue
            dedup.append((val, name))
        for k, (start, name) in enumerate(dedup):
            end = dedup[k + 1][0] if k + 1 < len(dedup) else len(body)
            raw_funcs[name] = body[start:end]
            mask: set[int] = set()
            for r in rel_offs:
                if start <= r < end:
                    off = r - start
                    mask.add(off)
                    mask.add(off + 1)
                    mask.add(off + 2)
                    mask.add(off + 3)
            raw_relocs[name] = mask

    funcs: dict[str, bytes] = {}
    relocs: dict[str, set[int]] = {}
    for raw_name, body in raw_funcs.items():
        mask = raw_relocs[raw_name]
        funcs[raw_name] = body
        relocs[raw_name] = mask
        stripped = raw_name.lstrip("_")
        if stripped not in funcs:
            funcs[stripped] = body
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


def _target_match_totals(entry: dict) -> tuple[int, int]:
    funcs = 0
    bytes_matched = 0
    for unit in entry.get("units", []):
        for fn in unit.get("functions", []):
            if fn.get("exact"):
                funcs += 1
                bytes_matched += int(fn.get("orig_bytes", 0))
    return funcs, bytes_matched


def format_progress_delta(
    before: dict[str, dict],
    after: dict[str, dict],
    target_entries: list[dict],
) -> str:
    parts: list[str] = []
    updated_names = {e["name"] for e in target_entries if e.get("name")}
    for entry in target_entries:
        name = entry.get("name", "?")
        after_f, after_b = _target_match_totals(entry)
        prev = before.get(name)
        if prev is None:
            parts.append(f"{name} +{after_f} funcs (+{after_b}B, new)")
            continue
        prev_f, prev_b = _target_match_totals(prev)
        df = after_f - prev_f
        db = after_b - prev_b
        if df or db:
            parts.append(f"{name} {df:+d} funcs ({db:+d}B)")
    other_modified = sum(
        1 for k in set(before) | set(after) if k not in updated_names and before.get(k) != after.get(k)
    )
    if not parts:
        return f"no match delta; {other_modified} other targets modified"
    return f"{', '.join(parts)}; {other_modified} other targets modified"


def write_progress(path: Path, target_entries: list[dict]) -> str:
    revision = subprocess.check_output(
        ["git", "rev-parse", "HEAD"], cwd=DECOMP_ROOT, text=True
    ).strip()
    by_name: dict[str, dict] = {}
    if path.exists():
        data = json.loads(path.read_text(encoding="utf-8"))
        for t in data.get("targets", []):
            name = t.get("name")
            if name:
                by_name[name] = t
    before = dict(by_name)
    for entry in target_entries:
        by_name[entry["name"]] = entry

    delta_summary = format_progress_delta(before, by_name, target_entries)

    canonical_order = list(TARGET_CONFIGS.keys())
    ordered_targets: list[dict] = []
    for name in canonical_order:
        if name in by_name:
            ordered_targets.append(by_name.pop(name))
    ordered_targets.extend(by_name.values())

    payload = {
        "schema_version": 1,
        "revision": revision,
        "targets": ordered_targets,
    }
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(payload, indent=2) + "\n", encoding="utf-8")
    return delta_summary


def _unit_matches_filter(unit: dict, filters: list[str]) -> bool:
    src = unit["source"]
    stem = Path(src).stem
    return any(f in (src, stem) for f in filters)


def diff_config(
    config_path: Path,
    verbose: bool,
    only_diffs: bool,
    unit_filters: list[str] | None = None,
    summary: bool = False,
) -> tuple[dict, int, int, int, int, int] | None:
    cfg = json.loads(config_path.read_text(encoding="utf-8"))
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
        return None

    target_name = cfg.get("name") or dll_path.stem
    inventory_name = cfg.get("inventory") or target_name
    try:
        config_rel = str(config_path.resolve().relative_to(DECOMP_ROOT))
    except ValueError:
        config_rel = str(config_path)

    total_funcs = 0
    exact_funcs = 0
    total_bytes = 0
    exact_bytes = 0
    masked_bytes = 0
    progress_units: list[dict] = []

    units = cfg.get("units", [])
    if unit_filters:
        units = [u for u in units if _unit_matches_filter(u, unit_filters)]
        if not units:
            print(
                f"No unit matching {', '.join(unit_filters)!r} in {config_path.name}",
                file=sys.stderr,
            )
            return None
    obj_paths: list[Path] = []
    for unit in units:
        obj_path = obj_path_for(unit)
        if not obj_path.exists():
            print(f"MISSING OBJ: {obj_path} (run scripts/build.py first)")
            return None
        obj_paths.append(obj_path)

    workers = min(8, os.cpu_count() or 1, max(1, len(obj_paths)))
    if workers > 1:
        with ThreadPoolExecutor(max_workers=workers) as pool:
            parsed_objs = list(pool.map(parse_obj_functions, obj_paths))
    else:
        parsed_objs = [parse_obj_functions(p) for p in obj_paths]

    suppress_matches = only_diffs or summary
    for unit, (funcs, relocs) in zip(units, parsed_objs):
        compiler = unit.get("compiler", "msvc6.4")
        header = f"=== {unit['source']} ({compiler}) ==="
        unit_lines: list[str] = []
        unit_has_diff = False
        if not summary:
            print(header)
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
                unit_has_diff = True
                unit_lines.append(f"  {name:34s} MISSING in obj (symbol: {symbol})")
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
            else:
                unit_has_diff = True

            status = "MATCH" if is_exact else "DIFF "
            if not (suppress_matches and is_exact):
                unit_lines.append(
                    f"  [{status}] {name:34s} orig={len(orig):3d}B comp={len(comp):3d}B "
                    f"raw={raw_count:3d} masked={m_count:3d}/{len(orig):3d} ({pct:5.1f}%) "
                    f"reloc={len(mask)}B"
                )
            if not is_exact:
                summary_txt = first_diff_summary(orig, comp, mask)
                if summary_txt:
                    unit_lines.append(f"          diffs: {summary_txt}")
                if verbose:
                    unit_lines.append(f"          orig: {orig.hex(' ')}")
                    unit_lines.append(f"          comp: {comp.hex(' ')}")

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

        if summary:
            if unit_has_diff:
                print(header)
                for line in unit_lines:
                    print(line)
        else:
            for line in unit_lines:
                print(line)

        progress_units.append({
            "source": unit["source"],
            "compiler": compiler,
            "flags": list(unit.get("flags", [])),
            "functions": progress_funcs,
        })

    target_entry = {
        "name": target_name,
        "binary": cfg.get("binary_name") or dll_path.name,
        "sha256": actual_sha256,
        "image_base": cfg["image_base"],
        "config": config_rel,
        "inventory": inventory_name,
        "units": progress_units,
    }
    return target_entry, exact_funcs, total_funcs, exact_bytes, masked_bytes, total_bytes


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--config", type=Path, default=None)
    parser.add_argument(
        "--target",
        help="Target to diff (RendOGL, ShineEng, RendD3D8, ShineMap_v50, ShineMap_v51, or all; default: all)",
    )
    parser.add_argument("--verbose", "-v", action="store_true", help="Dump hex bytes on mismatch")
    parser.add_argument(
        "--only-diffs",
        "-q",
        action="store_true",
        help="Suppress [MATCH] lines (print headers, diffs, and totals only)",
    )
    parser.add_argument(
        "--summary",
        "-s",
        action="store_true",
        help="Implies --only-diffs and hides unit headers that have no diffs",
    )
    parser.add_argument(
        "--unit",
        action="append",
        default=None,
        help="Filter to unit stem or source path (repeatable or comma-separated)",
    )
    parser.add_argument(
        "--write-progress",
        nargs="?",
        const=DEFAULT_PROGRESS_PATH,
        default=None,
        type=Path,
        help="Write/update decomp progress JSON (default: decomp/progress.json)",
    )
    parser.add_argument(
        "--build-dir",
        type=Path,
        default=None,
        help="Directory containing compiled .obj files (default: $DECOMP_BUILD_DIR or decomp/build)",
    )
    args = parser.parse_args()
    set_build_dir(args.build_dir)

    unit_filters: list[str] = []
    for raw in args.unit or []:
        for part in raw.split(","):
            part = part.strip()
            if part:
                unit_filters.append(part)

    if unit_filters and args.write_progress is not None:
        print(
            "--unit cannot be combined with --write-progress (would write partial progress)",
            file=sys.stderr,
        )
        return 1

    try:
        config_paths = resolve_configs(args.config, args.target)
    except ValueError as exc:
        print(str(exc), file=sys.stderr)
        return 1

    multi = len(config_paths) > 1
    target_entries: list[dict] = []
    grand_exact_funcs = 0
    grand_total_funcs = 0
    grand_exact_bytes = 0
    grand_masked_bytes = 0
    grand_total_bytes = 0

    for idx, config_path in enumerate(config_paths):
        if multi:
            if idx:
                print()
            print(f"######## {config_path.name} ########")
        res = diff_config(
            config_path,
            args.verbose,
            args.only_diffs,
            unit_filters=unit_filters or None,
            summary=args.summary,
        )
        if res is None:
            return 1
        entry, e_funcs, t_funcs, e_bytes, m_bytes, t_bytes = res
        target_entries.append(entry)
        grand_exact_funcs += e_funcs
        grand_total_funcs += t_funcs
        grand_exact_bytes += e_bytes
        grand_masked_bytes += m_bytes
        grand_total_bytes += t_bytes

        exact_pct = 100.0 * e_bytes / t_bytes if t_bytes else 0.0
        masked_pct = 100.0 * m_bytes / t_bytes if t_bytes else 0.0
        print(
            f"\n{entry['name']} Total: {e_funcs}/{t_funcs} functions matched | "
            f"exact={e_bytes}/{t_bytes}B ({exact_pct:.1f}%) | "
            f"masked={m_bytes}/{t_bytes}B ({masked_pct:.1f}%)"
        )

    if multi:
        grand_exact_pct = 100.0 * grand_exact_bytes / grand_total_bytes if grand_total_bytes else 0.0
        grand_masked_pct = 100.0 * grand_masked_bytes / grand_total_bytes if grand_total_bytes else 0.0
        print(
            f"\nGrand Total: {grand_exact_funcs}/{grand_total_funcs} functions matched | "
            f"exact={grand_exact_bytes}/{grand_total_bytes}B ({grand_exact_pct:.1f}%) | "
            f"masked={grand_masked_bytes}/{grand_total_bytes}B ({grand_masked_pct:.1f}%)"
        )

    if args.write_progress is not None:
        delta = write_progress(args.write_progress, target_entries)
        print(f"Wrote {args.write_progress} ({delta})")

    return 0 if grand_exact_funcs == grand_total_funcs else 1


if __name__ == "__main__":
    raise SystemExit(main())
