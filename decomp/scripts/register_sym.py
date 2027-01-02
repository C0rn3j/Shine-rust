#!/usr/bin/env python3
"""Query unmapped functions and register 100%-matched symbols in config/*_symbols.json."""

from __future__ import annotations

import argparse
import csv
import hashlib
import json
from pathlib import Path
import re
import shlex
import sys
import tempfile

SCRIPT_DIR = Path(__file__).resolve().parent
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

import diff_func
import score_unit
import try_match as tm

DECOMP_ROOT = diff_func.DECOMP_ROOT
_RANGE_RE = re.compile(r"^(?:0x)?([0-9a-fA-F]+)\.\.(?:0x)?([0-9a-fA-F]+)$")


def parse_va_range(raw: str) -> tuple[int, int]:
    m = _RANGE_RE.match(raw.strip())
    if not m:
        raise ValueError(f"Invalid --range {raw!r} (expected 0xSTART..0xEND)")
    start = int(m.group(1), 16)
    end = int(m.group(2), 16)
    if end <= start:
        raise ValueError(f"Invalid --range {raw!r}: end must be greater than start")
    return start, end


def _normalize_unit_source(raw: str) -> str:
    p = Path(raw)
    if p.is_absolute():
        try:
            return p.resolve().relative_to(DECOMP_ROOT.resolve()).as_posix()
        except ValueError:
            return p.as_posix()
    posix = raw.replace("\\", "/").lstrip("./")
    if posix.startswith("src/"):
        return posix
    cand = DECOMP_ROOT / posix
    if cand.exists():
        try:
            return cand.resolve().relative_to(DECOMP_ROOT.resolve()).as_posix()
        except ValueError:
            pass
    return posix


def _registered_vas(cfg: dict) -> set[int]:
    vas: set[int] = set()
    for unit in cfg.get("units", []):
        for fn in unit.get("functions", []):
            vas.add(int(fn["va"], 16))
    return vas


def _load_csv_functions(target: str, cfg: dict, *, skip_thunks: bool = False) -> list[dict]:
    inv_name = cfg.get("inventory") or target
    csv_path = DECOMP_ROOT.parent / "progress" / f"{inv_name}-function-quality.csv"
    if not csv_path.is_file():
        return []
    rows: list[dict] = []
    with csv_path.open(newline="", encoding="utf-8") as fh:
        for row in csv.DictReader(fh):
            name = row.get("name", "")
            if not name or name.startswith("Catch@"):
                continue
            if skip_thunks and row.get("thunk", "").lower() == "true":
                continue
            rows.append({
                "va": int(row["address"], 16),
                "size": int(row["body_size"]),
                "name": name,
                "thunk": row.get("thunk", "").lower() == "true",
            })
    rows.sort(key=lambda r: r["va"])
    return rows


def run_unmapped(args: argparse.Namespace) -> int:
    target = score_unit._canonical_target(args.target)
    cfg_path = diff_func.TARGET_CONFIGS[target]
    cfg = json.loads(cfg_path.read_text(encoding="utf-8"))
    reg_vas = _registered_vas(cfg)

    va_range = parse_va_range(args.range) if args.range else None
    needle = args.search.lower() if args.search else None

    pair_by_name: dict[str, tuple[int, int, bool]] = {}
    pair_target: str | None = None
    if args.pair:
        pair_target = score_unit._canonical_target(args.pair)
        pair_cfg = json.loads(diff_func.TARGET_CONFIGS[pair_target].read_text(encoding="utf-8"))
        pair_reg = _registered_vas(pair_cfg)
        for prow in _load_csv_functions(pair_target, pair_cfg):
            pair_by_name.setdefault(prow["name"], (prow["va"], prow["size"], prow["va"] in pair_reg))

    rows = _load_csv_functions(target, cfg, skip_thunks=args.no_thunks)
    matches: list[dict] = []
    for r in rows:
        if r["va"] in reg_vas:
            continue
        if va_range is not None and not (va_range[0] <= r["va"] < va_range[1]):
            continue
        if needle is not None and needle not in r["name"].lower():
            continue
        matches.append(r)

    total_bytes = sum(m["size"] for m in matches)
    shown = matches[: args.limit]
    for m in shown:
        line = f"0x{m['va']:08x}  {m['size']:5d}B  {m['name']}"
        if pair_target:
            info = pair_by_name.get(m["name"])
            if info is not None:
                pva, psize, pmapped = info
                state = "mapped" if pmapped else "unmapped"
                line += f"  | {pair_target}: 0x{pva:08x} ({psize}B, {state})"
            else:
                line += f"  | {pair_target}: -"
        print(line)
    print(f"Unmapped ({target}): {len(matches)} functions, {total_bytes}B (shown {len(shown)})")
    return 0


def _verify_exact_match(
    dll_bytes: bytes,
    image_base: int,
    va: int,
    end_va: int,
    comp_raw: bytes,
    mask: set[int],
) -> tuple[bool, str]:
    orig = dll_bytes[va - image_base : end_va - image_base]
    comp = diff_func.strip_nop_pad(comp_raw)
    if len(orig) != len(comp):
        return False, f"size mismatch: comp={len(comp)}B vs orig={len(orig)}B"
    unmasked = [
        f"+0x{i:x} ({orig[i]:02x}!={comp[i]:02x})"
        for i in range(len(orig))
        if i not in mask and orig[i] != comp[i]
    ]
    if unmasked:
        preview = ", ".join(unmasked[:6])
        return False, f"{len(unmasked)} unmasked byte diff(s): {preview}"
    return True, f"{len(orig)}B exact"


def _build_func_entry(name: str, raw_sym: str, va: int, end_va: int) -> dict:
    entry: dict = {
        "name": name,
        "va": f"0x{va:08x}",
        "end_va": f"0x{end_va:08x}",
    }
    if raw_sym and raw_sym != name and raw_sym != f"_{name}":
        entry["symbol"] = raw_sym
    return entry


def _upsert_unit_function(
    cfg: dict,
    unit_source: str,
    compiler: str,
    flags: list[str],
    entry: dict,
) -> str:
    """Insert or update entry in cfg['units']; returns 'added', 'updated', or 'unchanged'."""
    target_unit = None
    for unit in cfg.get("units", []):
        if unit.get("source") == unit_source:
            target_unit = unit
            break
    if target_unit is None:
        target_unit = {
            "source": unit_source,
            "compiler": compiler,
            "flags": list(flags),
            "functions": [],
        }
        cfg.setdefault("units", []).append(target_unit)

    new_va = int(entry["va"], 16)
    funcs = target_unit.setdefault("functions", [])
    for idx, existing in enumerate(funcs):
        if int(existing["va"], 16) == new_va:
            if existing == entry:
                return "unchanged"
            funcs[idx] = entry
            funcs.sort(key=lambda fn: int(fn["va"], 16))
            return "updated"

    funcs.append(entry)
    funcs.sort(key=lambda fn: int(fn["va"], 16))
    return "added"


def run_register(args: argparse.Namespace) -> int:
    if not args.unit:
        print("--unit is required when registering symbols", file=sys.stderr)
        return 1
    if not args.func and not args.all_matched:
        print("Specify --func <NameOrSym> (repeatable) or --all-matched", file=sys.stderr)
        return 1
    if (args.va or args.end_va) and (args.all_matched or len(args.func) != 1):
        print("--va/--end-va can only be used with a single --func", file=sys.stderr)
        return 1

    target = score_unit._canonical_target(args.target)
    cfg_path = diff_func.TARGET_CONFIGS[target]
    cfg = json.loads(cfg_path.read_text(encoding="utf-8"))

    dll_path = (DECOMP_ROOT / cfg["binary"]).resolve()
    image_base = int(cfg["image_base"], 16)
    dll_bytes = dll_path.read_bytes()
    expected_sha = cfg.get("sha256")
    actual_sha = hashlib.sha256(dll_bytes).hexdigest()
    if expected_sha and actual_sha != expected_sha.lower():
        print(
            f"SHA-256 mismatch for {dll_path}: expected {expected_sha}, got {actual_sha}",
            file=sys.stderr,
        )
        return 1

    unit_source = _normalize_unit_source(args.unit)
    src_path = DECOMP_ROOT / unit_source
    def_cc, def_flags = score_unit.infer_compiler_and_flags(target, src_path, cfg)
    compiler = args.compiler or def_cc
    flags = shlex.split(args.flags) if args.flags else def_flags

    if args.build_dir:
        diff_func.set_build_dir(Path(args.build_dir))

    obj_path = Path(args.obj) if args.obj else diff_func.obj_path_for({"source": unit_source})
    tmp_dir_ctx = None
    try:
        if args.compile or not obj_path.is_file():
            if not src_path.is_file():
                print(f"Missing .obj ({obj_path}) and source ({src_path})", file=sys.stderr)
                return 1
            runner = tm.resolve_runner(args.runner)
            env = tm._runner_env(runner)
            tm._warm_wine(env, args.no_warm, runner=runner)
            tmp_dir_ctx = tempfile.TemporaryDirectory(prefix=f"regsym-{target}-")
            compiled, err = score_unit._compile_unit_to_obj(
                src_path, target, compiler, flags, [], runner, env, Path(tmp_dir_ctx.name)
            )
            if compiled is None:
                print(f"Compile error: {tm._first_diagnostic_line(err or 'compile failed')}", file=sys.stderr)
                return 1
            obj_path = compiled
        funcs, relocs = diff_func.parse_obj_functions(obj_path)
    finally:
        if tmp_dir_ctx is not None:
            tmp_dir_ctx.cleanup()

    symbols = score_unit.dedupe_obj_symbols(funcs, relocs)
    cfg_lookup, csv_lookup, va_to_csv_name = score_unit._load_target_lookups(target, cfg)
    annotations = score_unit.parse_source_va_annotations(src_path) if src_path.is_file() else {}
    explicit_maps: dict[tuple[str | None, str], tuple[int, int | None]] = {}
    for raw_map in args.maps or []:
        t_scope, m_sym, m_va, m_end = score_unit.parse_map_spec(raw_map)
        explicit_maps[(t_scope, m_sym)] = (m_va, m_end)
    reg_vas = _registered_vas(cfg)

    planned: list[tuple[dict, str]] = []
    errors: list[str] = []

    if args.all_matched:
        for sym, body, mask in symbols:
            disp_name, va, exp_end = score_unit.resolve_symbol_va(
                target,
                sym,
                explicit_maps,
                cfg_lookup,
                csv_lookup,
                annotations=annotations,
                va_to_csv_name=va_to_csv_name,
            )
            if va is None or va in reg_vas:
                continue
            spec = tm.resolve_target(target, va=va, end_va=exp_end)
            ok, _reason = _verify_exact_match(dll_bytes, image_base, spec.va, spec.end_va, body, mask)
            if not ok:
                continue
            entry = _build_func_entry(disp_name, sym, spec.va, spec.end_va)
            planned.append((entry, f"{len(diff_func.strip_nop_pad(body))}B exact"))
    else:
        for req in args.func:
            req_sym = args.symbol or req
            matched_sym = None
            matched_body = None
            matched_mask = None
            for sym, body, mask in symbols:
                cands = score_unit.symbol_candidate_names(sym)
                if req_sym in cands or req in cands:
                    matched_sym, matched_body, matched_mask = sym, body, mask
                    break
            if matched_sym is None or matched_body is None or matched_mask is None:
                errors.append(f"{req}: symbol not found in {obj_path.name}")
                continue

            disp_name, found_va, found_end = score_unit.resolve_symbol_va(
                target,
                matched_sym,
                explicit_maps,
                cfg_lookup,
                csv_lookup,
                annotations=annotations,
                va_to_csv_name=va_to_csv_name,
            )
            va = tm._parse_hex_int(args.va) if args.va else found_va
            end_va = tm._parse_hex_int(args.end_va) if args.end_va else found_end
            if va is None:
                errors.append(f"{req}: could not resolve VA (pass --va 0x...)")
                continue

            spec = tm.resolve_target(target, va=va, end_va=end_va)
            ok, reason = _verify_exact_match(
                dll_bytes, image_base, spec.va, spec.end_va, matched_body, matched_mask
            )
            if not ok:
                errors.append(f"{req} ({spec.va:#x}..{spec.end_va:#x}): NOT 100% match ({reason})")
                continue

            final_name = req if args.symbol else disp_name
            entry = _build_func_entry(final_name, matched_sym, spec.va, spec.end_va)
            planned.append((entry, reason))

    if errors:
        for e in errors:
            print(f"ERROR: {e}", file=sys.stderr)
        return 1

    if not planned:
        print(f"No new 100%-matched symbols to register for {target} ({unit_source}).")
        return 0

    for entry, reason in planned:
        action = _upsert_unit_function(cfg, unit_source, compiler, flags, entry)
        sym_note = f" sym={entry['symbol']}" if "symbol" in entry else ""
        print(f"[{action:9s}] {entry['name']}  {entry['va']}..{entry['end_va']} ({reason}){sym_note}")

    if args.dry_run:
        print(f"Dry run: {cfg_path.name} not modified.")
        return 0

    cfg_path.write_text(json.dumps(cfg, indent=2) + "\n", encoding="utf-8")
    print(f"Updated {cfg_path} ({len(planned)} symbol(s))")
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--target", required=True, help="Target name (e.g. ShineMap_v50)")
    parser.add_argument("--unmapped", action="store_true", help="List unmapped functions from quality CSV")
    parser.add_argument("--range", help="VA range filter 0xSTART..0xEND (with --unmapped)")
    parser.add_argument("--search", help="Case-insensitive name substring filter (with --unmapped)")
    parser.add_argument("--pair", help="Pair unmapped rows against another target (with --unmapped)")
    parser.add_argument("--no-thunks", action="store_true", help="Skip thunk rows (with --unmapped)")
    parser.add_argument("--limit", type=int, default=50, help="Max rows to display (default: 50)")

    parser.add_argument("--unit", help="Unit source path (e.g. src/ShineMap_v50/tjunction.cpp)")
    parser.add_argument("--func", action="append", default=[], help="Function name or symbol (repeatable)")
    parser.add_argument("--all-matched", action="store_true", help="Register all 100%%-matched new symbols in obj")
    parser.add_argument(
        "--map",
        dest="maps",
        action="append",
        default=[],
        help="Explicit symbol mapping [TARGET:]SYMBOL=0xVA[..0xENDVA] (repeatable)",
    )
    parser.add_argument("--va", help="Explicit function start VA (hex, single --func only)")
    parser.add_argument("--end-va", help="Explicit function end VA (hex, single --func only)")
    parser.add_argument("--symbol", help="Explicit COFF symbol name (single --func only)")
    parser.add_argument("--compiler", help="Compiler dir when creating a new unit entry")
    parser.add_argument("--flags", help="Flags string when creating a new unit entry")
    parser.add_argument("--obj", help="Explicit .obj path")
    parser.add_argument("--compile", action="store_true", help="Compile unit to a temp .obj before verifying")
    parser.add_argument("--build-dir", help="Override build directory for default .obj lookup")
    parser.add_argument("--runner", choices=("auto", "wibo", "wine"), default="auto")
    parser.add_argument("--no-warm", action="store_true")
    parser.add_argument("--dry-run", action="store_true", help="Verify and print changes without writing JSON")
    args = parser.parse_args(argv)

    try:
        if args.unmapped:
            return run_unmapped(args)
        return run_register(args)
    except ValueError as exc:
        print(str(exc), file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
