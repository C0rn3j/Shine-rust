#!/usr/bin/env python3
"""Compile one translation unit per target and score all its functions in one shot."""

from __future__ import annotations

import argparse
from collections import Counter
import csv
from dataclasses import asdict, dataclass
import json
import os
from pathlib import Path
import re
import shlex
import sys
import tempfile

SCRIPT_DIR = Path(__file__).resolve().parent
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

import diff_func
import try_match as tm

DECOMP_ROOT = diff_func.DECOMP_ROOT
_MAP_RE = re.compile(r"^(?:(?P<target>[A-Za-z0-9_]+):(?!:))?(?P<sym>[^=]+)=(?P<va>(?:0x)?[0-9a-fA-F]+)(?:\.\.(?P<end>(?:0x)?[0-9a-fA-F]+))?$")
_MSVC_METHOD_RE = re.compile(r"^\?([A-Za-z0-9_]+)@([A-Za-z0-9_]+)@@")
_MSVC_CTOR_RE = re.compile(r"^\?\?0([A-Za-z0-9_]+)@@")
_MSVC_DTOR_RE = re.compile(r"^\?\?1([A-Za-z0-9_]+)@@")
_MSVC_SDTOR_RE = re.compile(r"^\?\?_G([A-Za-z0-9_]+)@@")
_VA_ANNOT_RE = re.compile(r"^\s*//\s*@va\s+(.+)$")
_LOCAL_INCLUDE_RE = re.compile(r'^\s*#\s*include\s+"([^"]+)"')
_DECL_NAME_RE = re.compile(r"([A-Za-z_][A-Za-z0-9_]*(?:::\~?[A-Za-z_][A-Za-z0-9_]*)?)\s*\(")
_TARGET_ALIASES = {
    "v50": "ShineMap_v50",
    "v51": "ShineMap_v51",
}


@dataclass
class FuncScoreRow:
    target: str
    symbol: str
    name: str
    status: str  # MATCH | DIFF | UNMAP
    va: str | None
    end_va: str | None
    orig_bytes: int
    comp_bytes: int
    masked_diffs: int
    reloc_bytes: int
    first_diff: str | None
    pct: float
    diff_report: str | None = None


def _canonical_target(name: str) -> str:
    alias = _TARGET_ALIASES.get(name.lower())
    if alias is not None:
        return alias
    lookup = {k.lower(): k for k in diff_func.TARGET_CONFIGS}
    key = name.lower()
    if key not in lookup:
        raise ValueError(
            f"Unknown target {name!r} (expected one of: {', '.join(diff_func.TARGET_CONFIGS)})"
        )
    return lookup[key]


def _infer_decl_sym_after(lines: list[str], start_idx: int) -> str | None:
    for line in lines[start_idx + 1 :]:
        s = line.strip()
        if not s or s.startswith("//") or s.startswith("/*"):
            continue
        m = _DECL_NAME_RE.search(s)
        if m:
            return m.group(1)
        return None
    return None


def _parse_va_annotations_file(
    path: Path,
    out: dict[tuple[str | None, str], tuple[int, int | None, str | None]],
) -> list[Path]:
    includes: list[Path] = []
    if not path.is_file():
        return includes
    lines = path.read_text(encoding="utf-8", errors="replace").splitlines()
    for idx, line in enumerate(lines):
        inc = _LOCAL_INCLUDE_RE.match(line)
        if inc:
            cand = (path.parent / inc.group(1)).resolve()
            if cand.is_file():
                includes.append(cand)
            continue
        m = _VA_ANNOT_RE.match(line)
        if not m:
            continue
        tokens = shlex.split(m.group(1))
        sym_key: str | None = None
        display_name: str | None = None
        target_specs: list[tuple[str | None, int, int | None]] = []
        for tok in tokens:
            if "=" not in tok:
                continue
            k, v = tok.split("=", 1)
            k_low = k.lower()
            if k_low == "sym":
                sym_key = v
            elif k_low == "name":
                display_name = v
            else:
                try:
                    t_name = _canonical_target(k)
                except ValueError:
                    continue
                if ".." in v:
                    va_s, end_s = v.split("..", 1)
                    va = tm._parse_hex_int(va_s)
                    end_va: int | None = tm._parse_hex_int(end_s)
                else:
                    va = tm._parse_hex_int(v)
                    end_va = None
                target_specs.append((t_name, va, end_va))
        if not target_specs:
            continue
        if sym_key is None:
            sym_key = _infer_decl_sym_after(lines, idx)
        if not sym_key:
            continue
        for t_name, va, end_va in target_specs:
            out[(t_name, sym_key)] = (va, end_va, display_name)
    return includes


def parse_source_va_annotations(
    source_path: Path,
) -> dict[tuple[str | None, str], tuple[int, int | None, str | None]]:
    """Parse `// @va [sym=...] [name=...] <target>=0xVA[..0xEND] ...` comments.

    Follows up to 1 level of local `#include "..."` so wrapper files inherit
    annotations from their included primary source.
    """
    out: dict[tuple[str | None, str], tuple[int, int | None, str | None]] = {}
    includes = _parse_va_annotations_file(source_path, out)
    for inc in includes:
        if inc != source_path.resolve():
            _parse_va_annotations_file(inc, out)
    return out


def _resolve_source_path(raw: str) -> Path:
    p = Path(raw)
    if p.is_absolute():
        return p
    cand = DECOMP_ROOT / p
    if cand.exists():
        return cand
    return p.resolve()


def _rel_source_str(path: Path) -> str:
    try:
        return path.resolve().relative_to(DECOMP_ROOT.resolve()).as_posix()
    except ValueError:
        return path.as_posix()


def infer_targets_from_source(source: Path) -> list[str]:
    rel = _rel_source_str(source)
    parts = Path(rel).parts
    if len(parts) >= 2 and parts[0] == "src":
        folder = parts[1].lower()
        for t in diff_func.TARGET_CONFIGS:
            if t.lower() == folder:
                return [t]
    raise ValueError(
        f"Cannot infer target from {rel!r}; pass --targets (e.g. --targets ShineMap_v50,ShineMap_v51)"
    )


def resolve_source_for_target(
    primary_source: Path,
    target: str,
    overrides: dict[str, Path],
) -> tuple[Path, list[str]]:
    """Return (source_path, extra_flags) for a target, handling v50->v51 auto-pairing."""
    if target in overrides:
        return overrides[target], []
    rel = _rel_source_str(primary_source)
    parts = Path(rel).parts
    if (
        target == "ShineMap_v51"
        and len(parts) >= 3
        and parts[0] == "src"
        and parts[1].lower() == "shinemap_v50"
    ):
        v51_cand = DECOMP_ROOT / "src" / "ShineMap_v51" / Path(*parts[2:])
        if v51_cand.is_file():
            return v51_cand, []
        return primary_source, ["/DSHINEMAP_V51"]
    return primary_source, []


def _load_target_config(target: str) -> dict:
    cfg_path = diff_func.TARGET_CONFIGS[target]
    if not cfg_path.is_file():
        return {}
    return json.loads(cfg_path.read_text(encoding="utf-8"))


def infer_compiler_and_flags(
    target: str,
    source_path: Path,
    cfg: dict | None = None,
) -> tuple[str, list[str]]:
    """Infer default compiler and flags from the unit's config entry or target majority."""
    if cfg is None:
        cfg = _load_target_config(target)
    rel = _rel_source_str(source_path)
    stem = source_path.stem
    units = cfg.get("units", [])
    for unit in units:
        if unit.get("source") == rel or Path(unit.get("source", "")).stem == stem:
            cc = unit.get("compiler") or ("msvc6.0" if target == "ShineMap_v50" else "msvc6.4")
            fl = list(unit.get("flags") or ["/nologo", "/c", "/O2", "/G5"])
            return cc, fl

    compilers = Counter(u.get("compiler") for u in units if u.get("compiler"))
    default_cc = compilers.most_common(1)[0][0] if compilers else (
        "msvc6.0" if target == "ShineMap_v50" else "msvc6.4"
    )
    flag_counts = Counter(tuple(u.get("flags", [])) for u in units if u.get("flags"))
    default_flags = list(flag_counts.most_common(1)[0][0]) if flag_counts else [
        "/nologo", "/c", "/O2", "/G5",
    ]
    return default_cc, default_flags


def parse_map_spec(raw: str) -> tuple[str | None, str, int, int | None]:
    m = _MAP_RE.match(raw.strip())
    if not m:
        raise ValueError(
            f"Invalid --map {raw!r} (expected [TARGET:]SYMBOL=0xVA[..0xENDVA])"
        )
    target = _canonical_target(m.group("target")) if m.group("target") else None
    sym = m.group("sym").strip()
    va = tm._parse_hex_int(m.group("va"))
    end_va = tm._parse_hex_int(m.group("end")) if m.group("end") else None
    return target, sym, va, end_va


def parse_source_for_spec(raw: str) -> tuple[str, Path]:
    if "=" not in raw:
        raise ValueError(f"Invalid --source-for {raw!r} (expected TARGET=PATH)")
    t_raw, p_raw = raw.split("=", 1)
    return _canonical_target(t_raw.strip()), _resolve_source_path(p_raw.strip())


def dedupe_obj_symbols(
    funcs: dict[str, bytes],
    relocs: dict[str, set[int]],
) -> list[tuple[str, bytes, set[int]]]:
    """Undo diff_func.parse_obj_functions underscore-stripped duplicate aliases."""
    out: list[tuple[str, bytes, set[int]]] = []
    for sym, body in funcs.items():
        mask = relocs.get(sym, set())
        if not sym.startswith("_"):
            if any(
                cand in funcs and funcs[cand] == body and relocs.get(cand, set()) == mask
                for cand in (f"_{sym}", f"__{sym}", f"___{sym}")
            ):
                continue
        out.append((sym, body, mask))
    return out


def symbol_candidate_names(sym: str) -> list[str]:
    """Generate clean lookup names for raw C/C++ COFF symbol names."""
    cands: list[str] = [sym]
    stripped = sym.lstrip("_")
    if stripped and stripped not in cands:
        cands.append(stripped)
    m = _MSVC_METHOD_RE.match(sym)
    if m:
        method, cls = m.group(1), m.group(2)
        for c in (f"{cls}::{method}", method):
            if c not in cands:
                cands.append(c)
    else:
        mc = _MSVC_CTOR_RE.match(sym)
        if mc:
            cls = mc.group(1)
            for c in (f"{cls}::{cls}", f"{cls}::ctor"):
                if c not in cands:
                    cands.append(c)
        md = _MSVC_DTOR_RE.match(sym)
        if md:
            cls = md.group(1)
            for c in (f"{cls}::~{cls}", f"{cls}::dtor"):
                if c not in cands:
                    cands.append(c)
        ms = _MSVC_SDTOR_RE.match(sym)
        if ms:
            cls = ms.group(1)
            cands.append(f"{cls}::`scalar deleting destructor'")
    # Handle stdcall/fastcall decoration like _Foo@8 or @Foo@8
    if "@" in sym and not sym.startswith("?"):
        base = sym.lstrip("@_").split("@", 1)[0]
        if base and base not in cands:
            cands.append(base)
    return cands


def _load_target_lookups(
    target: str,
    cfg: dict,
) -> tuple[
    dict[str, tuple[str, int, int]],
    dict[str, tuple[str, int, int | None]],
    dict[int, str],
]:
    """Build (cfg_lookup, csv_lookup, va_to_csv_name) lookup dicts."""
    cfg_lookup: dict[str, tuple[str, int, int]] = {}
    for unit in cfg.get("units", []):
        for fn in unit.get("functions", []):
            name = fn["name"]
            sym = fn.get("symbol", name)
            va = int(fn["va"], 16)
            end_va = int(fn["end_va"], 16)
            entry = (name, va, end_va)
            for key in (sym, sym.lstrip("_"), name, name.lstrip("_")):
                cfg_lookup.setdefault(key, entry)

    inv_name = cfg.get("inventory") or target
    csv_path = DECOMP_ROOT.parent / "progress" / f"{inv_name}-function-quality.csv"
    csv_lookup: dict[str, tuple[str, int, int | None]] = {}
    va_to_csv_name: dict[int, str] = {}
    if csv_path.is_file():
        with csv_path.open(newline="", encoding="utf-8") as fh:
            for row in csv.DictReader(fh):
                rname = row.get("name", "")
                if not rname or rname.startswith("Catch@"):
                    continue
                rva = int(row["address"], 16)
                rsize = int(row["body_size"])
                rend = rva + rsize if rsize > 0 else None
                entry = (rname, rva, rend)
                va_to_csv_name.setdefault(rva, rname)
                csv_lookup.setdefault(rname, entry)
                if "::" in rname:
                    tail = rname.rsplit("::", 1)[1]
                    csv_lookup.setdefault(tail, entry)
    return cfg_lookup, csv_lookup, va_to_csv_name


def resolve_symbol_va(
    target: str,
    sym: str,
    explicit_maps: dict[tuple[str | None, str], tuple[int, int | None]],
    cfg_lookup: dict[str, tuple[str, int, int]],
    csv_lookup: dict[str, tuple[str, int, int | None]],
    *,
    annotations: dict[tuple[str | None, str], tuple[int, int | None, str | None]] | None = None,
    va_to_csv_name: dict[int, str] | None = None,
) -> tuple[str, int | None, int | None]:
    """Return (display_name, va, explicit_end_va)."""
    cands = symbol_candidate_names(sym)
    va_names = va_to_csv_name or {}
    for scope in (target, None):
        for c in cands:
            if (scope, c) in explicit_maps:
                va, end_va = explicit_maps[(scope, c)]
                return va_names.get(va, c), va, end_va
    if annotations:
        for scope in (target, None):
            for c in cands:
                if (scope, c) in annotations:
                    va, end_va, annot_name = annotations[(scope, c)]
                    disp = annot_name or va_names.get(va) or c
                    return disp, va, end_va
    for c in cands:
        if c in cfg_lookup:
            name, va, end_va = cfg_lookup[c]
            return name, va, end_va
    for c in cands:
        if c in csv_lookup:
            name, va, _rend = csv_lookup[c]
            return name, va, None
    display = cands[-1] if sym.startswith("?") and len(cands) > 1 else sym.lstrip("_") or sym
    return display, None, None


def _compile_unit_to_obj(
    source_path: Path,
    target: str,
    compiler: str,
    flags: list[str],
    extra_inc: list[Path],
    runner: str,
    env: dict,
    out_dir: Path,
) -> tuple[Path | None, str | None]:
    inc_dirs = tm._default_include_dirs(source_path.parent, target, extra_inc)
    obj_path = out_dir / f"{source_path.stem}.obj"
    label = str(source_path)
    results = tm._compile_staged_batch(
        [(label, source_path, obj_path, inc_dirs)],
        compiler,
        flags,
        out_dir,
        env,
        runner=runner,
    )
    return results.get(label, (None, "missing compile result"))


def _score_single_symbol(
    target: str,
    sym: str,
    comp_raw: bytes,
    mask: set[int],
    display_name: str,
    va: int | None,
    explicit_end_va: int | None,
    *,
    want_diff: bool,
    diff_mode: str,
    max_hunks: int,
) -> FuncScoreRow:
    comp = diff_func.strip_nop_pad(comp_raw)
    if va is None:
        return FuncScoreRow(
            target=target,
            symbol=sym,
            name=display_name,
            status="UNMAP",
            va=None,
            end_va=None,
            orig_bytes=0,
            comp_bytes=len(comp),
            masked_diffs=0,
            reloc_bytes=len(mask),
            first_diff=None,
            pct=0.0,
        )

    spec = tm.resolve_target(target, va=va, end_va=explicit_end_va)
    orig = tm.load_target_bytes(spec)
    same_len = len(orig) == len(comp)
    cmp_len = min(len(orig), len(comp))
    m_count = sum(1 for i in range(cmp_len) if i in mask or orig[i] == comp[i])
    unmasked_diffs = sum(1 for i in range(cmp_len) if i not in mask and orig[i] != comp[i])
    unmasked_diffs += abs(len(orig) - len(comp))
    denom = max(len(orig), len(comp))
    pct = 100.0 * m_count / denom if denom else 100.0
    is_exact = same_len and m_count == len(orig)

    first_diff: str | None = None
    if not is_exact:
        for i in range(cmp_len):
            if i not in mask and orig[i] != comp[i]:
                first_diff = f"+0x{i:x}"
                break
        if first_diff is None and not same_len:
            first_diff = f"+0x{cmp_len:x}(len)"

    report: str | None = None
    if want_diff and not is_exact:
        orig_insns = tm.disassemble_bytes(orig, spec.va)
        comp_insns = tm.disassemble_bytes(comp, spec.va, mask)
        diff_info = tm.classify_diff(orig_insns, comp_insns, mask, diff_mode=diff_mode, spec=spec)
        report = tm.format_diff_report(diff_info, max_hunks=max_hunks)

    return FuncScoreRow(
        target=target,
        symbol=sym,
        name=display_name or spec.name,
        status="MATCH" if is_exact else "DIFF",
        va=f"0x{spec.va:08x}",
        end_va=f"0x{spec.end_va:08x}",
        orig_bytes=len(orig),
        comp_bytes=len(comp),
        masked_diffs=unmasked_diffs,
        reloc_bytes=len(mask),
        first_diff=first_diff,
        pct=pct,
        diff_report=report,
    )


def _row_matches_func_filters(row_sym: str, row_name: str, filters: list[str]) -> bool:
    if not filters:
        return True
    s_lo = row_sym.lower()
    n_lo = row_name.lower()
    return any(f.lower() in s_lo or f.lower() in n_lo for f in filters)


def _format_row(row: FuncScoreRow) -> str:
    if row.status == "UNMAP":
        return f"  [UNMAP] {row.name:34s} comp={row.comp_bytes:4d}B  sym={row.symbol}"
    fd = f"first@{row.first_diff}" if row.first_diff else "-"
    return (
        f"  [{row.status:5s}] {row.name:34s} {row.comp_bytes:4d}/{row.orig_bytes:<4d}B  "
        f"({row.pct:5.1f}%)  diffs={row.masked_diffs:<4d}  {fd}"
    )


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", help="C/C++ source path (relative to decomp/ or absolute)")
    parser.add_argument("--targets", help="Comma-separated target names (e.g. ShineMap_v50,ShineMap_v51)")
    parser.add_argument(
        "--source-for",
        action="append",
        default=[],
        help="Override source file for a target: TARGET=PATH (repeatable)",
    )
    parser.add_argument("--compiler", help="Override VC6 compiler dir (e.g. msvc6.0, msvc6.4)")
    parser.add_argument("--flags", help="Replace compiler flags (space-separated)")
    parser.add_argument("--extra-flags", help="Append compiler flags (space-separated)")
    parser.add_argument("-I", "--include", action="append", default=[], help="Extra include dir")
    parser.add_argument(
        "--map",
        dest="maps",
        action="append",
        default=[],
        help="Explicit symbol mapping [TARGET:]SYMBOL=0xVA[..0xENDVA] (repeatable)",
    )
    parser.add_argument(
        "--func",
        action="append",
        default=[],
        help="Filter to function/symbol substring (repeatable)",
    )
    parser.add_argument("-u", "--unmatched-only", action="store_true", help="Hide [MATCH] rows")
    parser.add_argument(
        "--list-obj",
        action="store_true",
        help="Compile and list unique code symbols in the .obj with sizes (no VA lookup)",
    )
    parser.add_argument(
        "--diff",
        nargs="?",
        const="__first__",
        default=None,
        help="Print instruction diff for named function (or first non-exact function)",
    )
    parser.add_argument("--max-hunks", type=int, default=5, help="Max diff hunks (default: 5)")
    parser.add_argument(
        "--diff-mode",
        choices=("raw", "stack", "struct"),
        default="raw",
        help="Diff normalization mode (default: raw)",
    )
    parser.add_argument("--runner", choices=("auto", "wibo", "wine"), default="auto")
    parser.add_argument("--no-warm", action="store_true", help="Do not pre-warm wineserver")
    parser.add_argument("--json", action="store_true", help="Output JSON instead of text table")
    args = parser.parse_args(argv)

    primary_src = _resolve_source_path(args.source)
    if not primary_src.is_file():
        print(f"Source file not found: {primary_src}", file=sys.stderr)
        return 1

    try:
        if args.targets:
            targets = [_canonical_target(t.strip()) for t in args.targets.split(",") if t.strip()]
        else:
            targets = infer_targets_from_source(primary_src)
        overrides = dict(parse_source_for_spec(s) for s in args.source_for)
        explicit_maps: dict[tuple[str | None, str], tuple[int, int | None]] = {}
        for m in args.maps:
            t_scope, sym, va, end_va = parse_map_spec(m)
            explicit_maps[(t_scope, sym)] = (va, end_va)
    except ValueError as exc:
        print(str(exc), file=sys.stderr)
        return 1

    extra_inc = [_resolve_source_path(p) for p in args.include]
    extra_flags = shlex.split(args.extra_flags) if args.extra_flags else []
    runner = tm.resolve_runner(args.runner)
    env = tm._runner_env(runner)
    tm._warm_wine(env, args.no_warm, runner=runner)

    all_payload: dict[str, list[dict]] = {}
    exit_code = 0

    for target in targets:
        src_path, auto_flags = resolve_source_for_target(primary_src, target, overrides)
        if not src_path.is_file():
            print(f"[{target}] Source file not found: {src_path}", file=sys.stderr)
            exit_code = 1
            continue
        cfg = _load_target_config(target)
        def_cc, def_flags = infer_compiler_and_flags(target, src_path, cfg)
        compiler = args.compiler or def_cc
        base_flags = shlex.split(args.flags) if args.flags else def_flags
        flags = list(base_flags) + auto_flags + extra_flags

        with tempfile.TemporaryDirectory(prefix=f"score-{target}-") as tmp_dir:
            obj_path, err = _compile_unit_to_obj(
                src_path, target, compiler, flags, extra_inc, runner, env, Path(tmp_dir)
            )
            if obj_path is None:
                msg = tm._first_diagnostic_line(err or "compile failed")
                print(f"=== {target}: {_rel_source_str(src_path)} ({compiler}) COMPILE ERROR ===", file=sys.stderr)
                print(f"  {msg}", file=sys.stderr)
                exit_code = 1
                continue
            funcs, relocs = diff_func.parse_obj_functions(obj_path)

        symbols = dedupe_obj_symbols(funcs, relocs)
        if args.list_obj:
            items = []
            if not args.json:
                print(f"=== {target}: {_rel_source_str(src_path)} ({compiler}) [{len(symbols)} symbols] ===")
            for sym, body, mask in symbols:
                comp = diff_func.strip_nop_pad(body)
                if args.func and not _row_matches_func_filters(sym, sym, args.func):
                    continue
                items.append({"symbol": sym, "comp_bytes": len(comp), "reloc_bytes": len(mask)})
                if not args.json:
                    print(f"  {len(comp):5d}B  reloc={len(mask):2d}B  {sym}")
            all_payload[target] = items
            continue

        cfg_lookup, csv_lookup, va_to_csv_name = _load_target_lookups(target, cfg)
        annotations = parse_source_va_annotations(src_path)
        rows: list[FuncScoreRow] = []
        diff_emitted = False
        for sym, body, mask in symbols:
            disp_name, va, exp_end = resolve_symbol_va(
                target,
                sym,
                explicit_maps,
                cfg_lookup,
                csv_lookup,
                annotations=annotations,
                va_to_csv_name=va_to_csv_name,
            )
            if not _row_matches_func_filters(sym, disp_name, args.func):
                continue
            want_diff = False
            if args.diff is not None and not diff_emitted:
                if args.diff == "__first__":
                    want_diff = True
                else:
                    want_diff = _row_matches_func_filters(sym, disp_name, [args.diff])
            row = _score_single_symbol(
                target,
                sym,
                body,
                mask,
                disp_name,
                va,
                exp_end,
                want_diff=want_diff,
                diff_mode=args.diff_mode,
                max_hunks=args.max_hunks,
            )
            if row.diff_report is not None:
                diff_emitted = True
            rows.append(row)

        matched = sum(1 for r in rows if r.status == "MATCH")
        diffed = sum(1 for r in rows if r.status == "DIFF")
        unmapped = sum(1 for r in rows if r.status == "UNMAP")
        if diffed > 0:
            exit_code = 1

        if args.json:
            all_payload[target] = [asdict(r) for r in rows]
        else:
            print(
                f"=== {target}: {_rel_source_str(src_path)} ({compiler} {' '.join(flags)}) "
                f"| {matched}/{matched + diffed} matched, {unmapped} unmapped ==="
            )
            quiet_unmap = args.diff not in (None, "__first__") and not args.func
            for r in rows:
                if args.unmatched_only and r.status == "MATCH":
                    continue
                if quiet_unmap and r.status == "UNMAP":
                    continue
                print(_format_row(r))
            for r in rows:
                if r.diff_report:
                    print(f"\n--- Diff: {target} {r.name} ({r.va}..{r.end_va}) ---")
                    print(r.diff_report)

    if args.json:
        print(json.dumps(all_payload, indent=2))
    return exit_code


if __name__ == "__main__":
    raise SystemExit(main())
