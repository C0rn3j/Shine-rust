#!/usr/bin/env python3
"""Fast batched VC6 variant-search harness with diff classification and /FAcs listing."""

from __future__ import annotations

import argparse
from bisect import bisect_left
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import csv
from dataclasses import asdict, dataclass, field
import difflib
import hashlib
import json
import os
from pathlib import Path
import re
import shlex
import shutil
import subprocess
import sys
import tempfile

SCRIPT_DIR = Path(__file__).resolve().parent
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

import build
import diff_func
import pe_relocations

DECOMP_ROOT = build.DECOMP_ROOT
DEFAULT_FLAGS = ["/nologo", "/c", "/O2", "/G5", "/GX"]
DEFAULT_COMPILER = "msvc6.4"
DEFAULT_JOBS = os.cpu_count() or 1
DEFAULT_RUNNER = os.environ.get("DECOMP_RUNNER", "auto")
# Limit exposure to the >=21-file crash in decompals/wibo#186.
# Smaller /Yu batches can still fail; see _compile_staged_batch.
WIBO_MAX_PCH_BATCH = 8

_REG_NAMES = {
    "eax", "ebx", "ecx", "edx", "esi", "edi", "ebp", "esp",
    "ax", "bx", "cx", "dx", "si", "di", "bp", "sp",
    "al", "bl", "cl", "dl", "ah", "bh", "ch", "dh",
}
_REG_RE = re.compile(r"\b(" + "|".join(sorted(_REG_NAMES, key=len, reverse=True)) + r")\b")
_HEX_RE = re.compile(r"0x[0-9a-fA-F]+|\b[0-9a-fA-F]+\b")
_STACK_DISP_RE = re.compile(r"\[(esp|ebp)([+-]0x[0-9a-fA-F]+)\]")
_STACK_EXPR_RE = re.compile(r"\[(esp|ebp)((?:[+-][a-z0-9*]+)?)([+-]0x[0-9a-fA-F]+)\]")
_GP_REG_NAMES = _REG_NAMES - {"esp", "sp"}
_GP_REG_RE = re.compile(r"\b(" + "|".join(sorted(_GP_REG_NAMES, key=len, reverse=True)) + r")\b")
_BRANCH_TARGET_RE = re.compile(r"^((?:j[a-z]+|loop[a-z]*)\s+)0x[0-9a-fA-F]+$", re.IGNORECASE)
_FS_ZERO_RE = re.compile(r"\bfs:0x0\b", re.IGNORECASE)
_VALID_DIFF_MODES = ("raw", "stack", "struct")
_PE_HIGHLOW_CACHE: dict[tuple[Path, int], list[int] | None] = {}
_OBJDUMP_INSN_RE = re.compile(
    r"^\s*([0-9a-fA-F]+):\s+((?:[0-9a-fA-F]{2}\s+)+)\s*(.*)$"
)
_COD_PROC_RE = re.compile(r"^(\S+)\s+PROC\b", re.MULTILINE)
_COD_ENDP_RE = re.compile(r"^(\S+)\s+ENDP\b", re.MULTILINE)
_CL_ERR_LINE_RE = re.compile(r"(?:error\s+C\d+|fatal\s+error|error:)", re.IGNORECASE)
_CL_BANNER_RE = re.compile(r"^[^\s:]+\.(?:cpp|c|cxx)$", re.IGNORECASE)
_HEADER_SUFFIXES = {".h", ".hpp", ".hh", ".hxx", ".inl", ".inc", ".def"}
_NON_HEADER_SUFFIXES = {
    ".cpp", ".c", ".cc", ".cxx", ".asm", ".obj", ".cod", ".json", ".py", ".md", ".txt", ".log",
}
_OVERLAY_SKIP_DIRS = {"wip", "__pycache__", ".git"}


@dataclass
class TargetSpec:
    target: str
    dll_path: Path
    image_base: int
    va: int
    end_va: int
    name: str
    symbol_hint: str | None = None
    source_hint: str | None = None
    warnings: list[str] = field(default_factory=list)

    @property
    def orig_len(self) -> int:
        return self.end_va - self.va


@dataclass
class WipEntryResult:
    source: str
    name: str
    spec: TargetSpec
    result: VariantResult
    baseline_diffs: int | None
    primary: bool
    notes: str = ""
    compiler: str = DEFAULT_COMPILER
    flags: list[str] = field(default_factory=list)
    include_dirs: list[Path] = field(default_factory=list)


@dataclass
class VariantResult:
    label: str
    source_path: str
    symbol: str | None
    exact: bool
    orig_len: int
    comp_len: int
    len_delta: int
    masked_diffs: int
    first_diff: int | None
    reloc_bytes: int
    raw_matched: int
    masked_matched: int
    pct: float
    obj_path: str | None = None
    error: str | None = None
    struct_diffs: int | None = None
    struct_pct: float | None = None
    struct_first_diff: int | None = None
    struct_hunks: int | None = None


@dataclass
class Insn:
    offset: int
    va: int
    raw: bytes
    text: str
    mnemonic: str
    operands: str
    masked_text: str


def _parse_hex_int(val: str) -> int:
    val = val.strip().lower()
    if val.startswith("0x"):
        return int(val, 16)
    return int(val, 16)


def _normalize_va_hex(va: int) -> str:
    return f"{va:08x}"


def _find_next_function_va(
    va: int,
    cfg_data: dict | None,
    csv_path: Path | None,
) -> int | None:
    """Return the lowest known function start VA strictly greater than va."""
    candidates: list[int] = []
    if cfg_data is not None:
        for unit in cfg_data.get("units", []):
            for fn in unit.get("functions", []):
                fn_va = int(fn["va"], 16)
                if fn_va > va:
                    candidates.append(fn_va)
    if csv_path is not None and csv_path.is_file():
        with csv_path.open(newline="", encoding="utf-8") as fh:
            for row in csv.DictReader(fh):
                if row["name"].startswith("Catch@"):
                    continue
                row_va = int(row["address"], 16)
                if row_va > va:
                    candidates.append(row_va)
    return min(candidates) if candidates else None


def _read_dll_slice(
    dll_path: Path,
    image_base: int,
    start_va: int,
    end_va: int,
) -> bytes | None:
    """Read a VA slice from dll_path, returning None if out of bounds or missing."""
    if not dll_path.is_file():
        return None
    start = start_va - image_base
    end = end_va - image_base
    if start < 0 or end <= start or end > dll_path.stat().st_size:
        return None
    with dll_path.open("rb") as fh:
        fh.seek(start)
        return fh.read(end - start)


def _infer_unpadded_end_va(
    dll_path: Path,
    image_base: int,
    va: int,
    next_va: int,
) -> int | None:
    """Infer an unpadded function end VA by stripping trailing 0x90 pad bytes."""
    chunk = _read_dll_slice(dll_path, image_base, va, next_va)
    if chunk is None:
        return None
    stripped = diff_func.strip_nop_pad(chunk)
    return va + len(stripped) if stripped else None


def resolve_target(
    target: str = "ShineEng",
    *,
    dll_path: Path | None = None,
    base: int | None = None,
    va: int | None = None,
    end_va: int | None = None,
    func: str | None = None,
) -> TargetSpec:
    """Resolve binary path, image base, VA range, and optional symbol hint."""
    cfg_lookup = {k.lower(): (k, v) for k, v in diff_func.TARGET_CONFIGS.items()}
    cfg_data = None
    canonical_target = target
    if target.lower() in cfg_lookup:
        canonical_target, cfg_path = cfg_lookup[target.lower()]
        if cfg_path.is_file():
            cfg_data = json.loads(cfg_path.read_text(encoding="utf-8"))

    resolved_dll = dll_path
    resolved_base = base
    if resolved_dll is None:
        if cfg_data is None:
            raise ValueError(f"Unknown target {target!r} and no --dll specified")
        resolved_dll = (DECOMP_ROOT / cfg_data["binary"]).resolve()
    if resolved_base is None:
        if cfg_data is None:
            raise ValueError(f"Unknown target {target!r} and no --base specified")
        resolved_base = int(cfg_data["image_base"], 16)

    explicit_end_va = end_va
    config_end_va: int | None = None
    csv_end_va: int | None = None
    found_va = va
    found_end_va = end_va
    found_name = func or (f"sub_{va:08x}" if va is not None else "")
    symbol_hint: str | None = None
    source_hint: str | None = None

    # 1. Always check config/<target>_symbols.json when va or func is provided.
    matched_cfg = False
    if cfg_data is not None and (found_va is not None or func):
        for unit in cfg_data.get("units", []):
            for fn in unit.get("functions", []):
                fn_va = int(fn["va"], 16)
                fn_end = int(fn["end_va"], 16)
                fn_name = fn.get("name", "")
                fn_sym = fn.get("symbol", "")
                va_match = found_va is not None and fn_va == found_va
                func_match = bool(
                    func
                    and (
                        func == fn_name
                        or func == fn_sym
                        or func.lower() == fn_name.lower()
                        or fn_name.endswith("::" + func)
                    )
                )
                if va_match or (found_va is None and func_match):
                    config_end_va = fn_end
                    found_va = fn_va if found_va is None else found_va
                    found_end_va = fn_end if found_end_va is None else found_end_va
                    found_name = fn_name or found_name
                    symbol_hint = fn_sym or None
                    source_hint = unit.get("source")
                    matched_cfg = True
                    break
            if matched_cfg:
                break

    # 2. Fall back to progress/<target>-function-quality.csv (unmatched holdouts).
    inv_name = (cfg_data.get("inventory") if cfg_data else None) or canonical_target
    csv_path = DECOMP_ROOT.parent / "progress" / f"{inv_name}-function-quality.csv"
    if found_va is None or (
        config_end_va is None
        and (found_end_va is None or not func or found_name.startswith("sub_"))
    ):
        if csv_path.is_file():
            with csv_path.open(newline="", encoding="utf-8") as fh:
                for row in csv.DictReader(fh):
                    row_va = int(row["address"], 16)
                    row_name = row["name"]
                    row_size = int(row["body_size"])
                    va_match = found_va is not None and row_va == found_va
                    func_match = bool(
                        func
                        and (
                            func == row_name
                            or func.lower() == row_name.lower()
                            or row_name.endswith("::" + func)
                        )
                    )
                    if va_match or (found_va is None and func_match):
                        found_va = row_va if found_va is None else found_va
                        if row_size > 0:
                            csv_end_va = row_va + row_size
                        if not found_name or found_name.startswith("sub_"):
                            found_name = row_name
                        break

    spec_warnings: list[str] = []
    if config_end_va is not None:
        if explicit_end_va is not None and explicit_end_va != config_end_va:
            spec_warnings.append(
                f"--end-va {explicit_end_va:#x} differs from configured end_va "
                f"{config_end_va:#x} in {canonical_target} symbols config for "
                f"{found_name} ({explicit_end_va - config_end_va:+d} B)"
            )
    elif found_va is not None:
        next_va = _find_next_function_va(found_va, cfg_data, csv_path)
        inferred_end = (
            _infer_unpadded_end_va(resolved_dll, resolved_base, found_va, next_va)
            if next_va is not None
            else None
        )
        if found_end_va is None:
            if inferred_end is not None and (csv_end_va is None or inferred_end >= csv_end_va):
                found_end_va = inferred_end
            elif csv_end_va is not None:
                found_end_va = csv_end_va
        else:
            chunk = _read_dll_slice(resolved_dll, resolved_base, found_va, explicit_end_va)
            stripped_explicit = explicit_end_va
            if chunk is not None:
                stripped_explicit = found_va + len(diff_func.strip_nop_pad(chunk))
            if stripped_explicit < explicit_end_va:
                spec_warnings.append(
                    f"--end-va {explicit_end_va:#x} includes "
                    f"{explicit_end_va - stripped_explicit} trailing 0x90 pad byte(s) "
                    f"(unpadded end: {stripped_explicit:#x}); compiled bodies strip trailing NOPs"
                )
            if next_va is not None and explicit_end_va > next_va:
                spec_warnings.append(
                    f"--end-va {explicit_end_va:#x} extends past next function boundary "
                    f"{next_va:#x} ({explicit_end_va - next_va:+d} B)"
                )
            elif (
                inferred_end is not None
                and explicit_end_va != inferred_end
                and stripped_explicit == explicit_end_va
            ):
                spec_warnings.append(
                    f"--end-va {explicit_end_va:#x} differs from inferred boundary "
                    f"{inferred_end:#x} (next function at {next_va:#x}, "
                    f"{explicit_end_va - inferred_end:+d} B)"
                )

    if found_va is None:
        raise ValueError(f"Could not resolve VA for func={func!r} in target {canonical_target}")
    if found_end_va is None or found_end_va <= found_va:
        raise ValueError(
            f"Could not resolve valid end VA for {found_va:#x} ({found_name}); pass --end-va"
        )

    return TargetSpec(
        target=canonical_target,
        dll_path=resolved_dll,
        image_base=resolved_base,
        va=found_va,
        end_va=found_end_va,
        name=found_name or f"sub_{_normalize_va_hex(found_va)}",
        symbol_hint=symbol_hint,
        source_hint=source_hint,
        warnings=spec_warnings,
    )


def load_target_bytes(spec: TargetSpec) -> bytes:
    dll_bytes = spec.dll_path.read_bytes()
    start = spec.va - spec.image_base
    end = spec.end_va - spec.image_base
    if start < 0 or end > len(dll_bytes) or end <= start:
        raise ValueError(
            f"VA range {spec.va:#x}..{spec.end_va:#x} outside {spec.dll_path.name}"
        )
    return dll_bytes[start:end]


def _pick_symbol(
    funcs: dict[str, bytes],
    requested: str | None,
    spec: TargetSpec,
) -> str | None:
    if not funcs:
        return None
    if requested:
        if requested in funcs:
            return requested
        stripped = requested.lstrip("_")
        if stripped in funcs:
            return stripped
        matches = sorted(k for k in funcs if requested in k)
        if len(matches) == 1:
            return matches[0]
        if matches:
            return max(matches, key=lambda k: len(funcs[k]))
        return None

    if spec.symbol_hint and spec.symbol_hint in funcs:
        return spec.symbol_hint

    # Deduplicate raw vs stripped aliases produced by parse_obj_functions().
    unique: dict[tuple[int, bytes], str] = {}
    for sym, body in funcs.items():
        if sym.startswith(("_$E", "$L")):
            continue
        key = (len(body), body)
        prev = unique.get(key)
        if prev is None or (sym.startswith(("?", "_")) and not prev.startswith(("?", "_"))):
            unique[key] = sym

    if len(unique) == 1:
        return next(iter(unique.values()))

    candidates = list(unique.values())
    if spec.name:
        short = spec.name.split("::")[-1]
        named = [s for s in candidates if short in s]
        if len(named) == 1:
            return named[0]
        if named:
            return max(named, key=lambda s: len(funcs[s]))

    return max(candidates, key=lambda s: len(funcs[s])) if candidates else None


def _run_cl_logged(
    cmd: list[str],
    cwd: Path,
    env: dict,
    tmp_path: Path,
    log_name: str,
    timeout: int,
) -> tuple[int, str]:
    unit_env = env.copy()
    win_tmp = build.win_path(tmp_path)
    unit_env["TMP"] = win_tmp
    unit_env["TEMP"] = win_tmp
    log_path = tmp_path / log_name
    with log_path.open("w", encoding="utf-8", errors="replace") as log_file:
        res = subprocess.run(
            cmd,
            cwd=cwd,
            env=unit_env,
            stdin=subprocess.DEVNULL,
            stdout=log_file,
            stderr=subprocess.STDOUT,
            timeout=timeout,
        )
    return res.returncode, log_path.read_text(encoding="utf-8", errors="replace")


def _populate_overlay_layer(
    overlay_dir: Path,
    src_dir: Path,
    *,
    mode: str,
    skip_dirs: set[str],
    recursive: bool = True,
) -> None:
    """Symlink files from src_dir into overlay_dir, overwriting earlier layers."""
    if not src_dir.is_dir():
        return
    if recursive:
        for dirpath, dirnames, filenames in os.walk(src_dir):
            dirnames[:] = sorted(d for d in dirnames if d not in skip_dirs)
            cur = Path(dirpath)
            rel_dir = cur.relative_to(src_dir)
            for fname in sorted(filenames):
                p = cur / fname
                suf = p.suffix.lower()
                if mode == "headers" and suf not in _HEADER_SUFFIXES:
                    continue
                if mode == "override" and suf in _NON_HEADER_SUFFIXES:
                    continue
                dst = overlay_dir / rel_dir / fname
                dst.parent.mkdir(parents=True, exist_ok=True)
                if dst.is_symlink() or dst.exists():
                    dst.unlink()
                os.symlink(p.resolve(), dst)
    else:
        for p in sorted(src_dir.iterdir()):
            if not p.is_file():
                continue
            suf = p.suffix.lower()
            if mode == "headers" and suf not in _HEADER_SUFFIXES:
                continue
            if mode == "override" and suf in _NON_HEADER_SUFFIXES:
                continue
            dst = overlay_dir / p.name
            dst.parent.mkdir(parents=True, exist_ok=True)
            if dst.is_symlink() or dst.exists():
                dst.unlink()
            os.symlink(p.resolve(), dst)


def _build_include_overlay(
    overlay_root: Path,
    src_parent: Path | None,
    target: str,
    extra: list[Path],
) -> Path:
    """Build a symlink overlay combining live headers with -I overrides.

    Because quoted #include "..." resolves relative to the including header's
    directory before /I search paths, overlaying headers into one directory
    ensures overrides apply transitively without duplicating the full header set.
    """
    inc_dir = overlay_root / "inc"
    inc_dir.mkdir(parents=True, exist_ok=True)

    src_target_dir = (DECOMP_ROOT / "src" / target).resolve()
    live_inc_dir = (DECOMP_ROOT / "include").resolve()

    # Layer 1 (lowest): live target source headers.
    _populate_overlay_layer(
        inc_dir,
        src_target_dir,
        mode="headers",
        skip_dirs=_OVERLAY_SKIP_DIRS,
        recursive=True,
    )
    # Layer 2: shared decomp/include headers.
    _populate_overlay_layer(
        inc_dir,
        live_inc_dir,
        mode="all",
        skip_dirs=_OVERLAY_SKIP_DIRS,
        recursive=True,
    )
    # Layer 3: source parent dir (if outside the two live roots).
    if src_parent is not None:
        rp = src_parent.resolve()
        if rp.is_dir() and rp not in {src_target_dir, live_inc_dir}:
            _populate_overlay_layer(
                inc_dir,
                rp,
                mode="headers",
                skip_dirs=_OVERLAY_SKIP_DIRS | {"include"},
                recursive=False,
            )
    # Layer 4 (highest): -I override dirs, earlier entries take priority.
    for ext in reversed(extra):
        _populate_overlay_layer(
            inc_dir,
            ext.resolve(),
            mode="override",
            skip_dirs=_OVERLAY_SKIP_DIRS,
            recursive=True,
        )

    # Support parent-relative includes such as ../src/<target>/cycle_timer.h.
    rel_src_link = overlay_root / "src" / target
    rel_src_link.parent.mkdir(parents=True, exist_ok=True)
    if rel_src_link.is_symlink():
        rel_src_link.unlink()
    os.symlink(inc_dir, rel_src_link)
    return inc_dir


def _is_cl_source_banner(line: str) -> bool:
    return bool(_CL_BANNER_RE.match(line.strip()))


def _split_cl_output_by_stem(output: str, stems: list[str]) -> dict[str, str]:
    """Split batched CL.EXE output into per-source diagnostics keyed by stem."""
    stem_lookup = {f"{s}.cpp".lower(): s for s in stems}
    per_stem: dict[str, list[str]] = {}
    cur_stem: str | None = None
    for line in build._filter_wine_lines(output):
        key = line.strip().lower()
        if key in stem_lookup:
            cur_stem = stem_lookup[key]
            per_stem.setdefault(cur_stem, [])
            continue
        if cur_stem is not None:
            per_stem[cur_stem].append(line)
    return {s: "\n".join(lines).strip() for s, lines in per_stem.items() if lines}


def _rewrite_staged_names(text: str, stem_to_label: dict[str, str]) -> str:
    """Replace staged v0000.cpp / w0000.cpp paths with original labels."""
    out = text
    for stem, label in stem_to_label.items():
        display = Path(label).name if ("/" in label or "\\" in label) else label
        pat = re.compile(
            rf"(?:[A-Za-z]:\\[^\s(:]*\\)?{re.escape(stem)}\.cpp",
            re.IGNORECASE,
        )
        out = pat.sub(display, out)
    return out


def _diagnostic_lines(error_text: str) -> list[str]:
    """Return non-empty diagnostic lines excluding bare CL.EXE filename banners."""
    return [
        line.strip()
        for line in error_text.splitlines()
        if line.strip() and not _is_cl_source_banner(line)
    ]


def _first_diagnostic_line(error_text: str) -> str:
    """Pick the most informative single diagnostic line from compiler output."""
    lines = [line.strip() for line in error_text.splitlines() if line.strip()]
    for line in lines:
        if _CL_ERR_LINE_RE.search(line):
            return line
    for line in lines:
        if not _is_cl_source_banner(line):
            return line
    return lines[0] if lines else "compile failed"


def _default_include_dirs(src_parent: Path | None, target: str, extra: list[Path]) -> list[Path]:
    dirs: list[Path] = []
    seen: set[Path] = set()

    def add(p: Path | None) -> None:
        if p is None:
            return
        rp = p.resolve()
        if rp.is_dir() and rp not in seen:
            seen.add(rp)
            dirs.append(rp)

    for item in extra:
        add(item)
    add(src_parent)
    add(DECOMP_ROOT / "include")
    add(DECOMP_ROOT / "src" / target)
    return dirs


def resolve_runner(runner: str | None = None) -> str:
    """Resolve Windows PE runner: 'wibo' when available in 'auto' mode, else 'wine'."""
    req = (runner or DEFAULT_RUNNER or "auto").lower()
    if req == "auto":
        return "wibo" if shutil.which("wibo") else "wine"
    if req in ("wibo", "wine"):
        if not shutil.which(req):
            raise FileNotFoundError(f"Requested runner not found on PATH: {req}")
        return req
    raise ValueError(f"Unknown runner {runner!r} (expected auto, wibo, or wine)")


def _runner_env(runner: str) -> dict:
    if runner == "wine":
        return build.wine_env()
    return os.environ.copy()


def _warm_wine(env: dict, no_warm: bool, runner: str = "wine") -> None:
    if no_warm or runner != "wine":
        return
    subprocess.run(
        ["wineserver", "-p", "10"],
        env=env,
        stdin=subprocess.DEVNULL,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
        start_new_session=True,
        check=False,
    )


def _pch_cache_key(
    compiler: str,
    flags: list[str],
    pch_stop: str,
    inc_dirs: list[Path],
    first_src: Path,
) -> str:
    h = hashlib.sha256()
    h.update(compiler.encode("utf-8"))
    h.update(b"\0")
    h.update("\0".join(flags).encode("utf-8"))
    h.update(b"\0")
    h.update(pch_stop.encode("utf-8"))
    h.update(b"\0")
    for inc in inc_dirs:
        h.update(str(inc.resolve()).encode("utf-8"))
        h.update(b"\0")
    text = first_src.read_text(encoding="utf-8", errors="replace")
    pat = re.compile(rf'^\s*#\s*include\s+"{re.escape(pch_stop)}"[^\n]*\n', re.MULTILINE)
    m = pat.search(text)
    prefix = text[: m.end()] if m else text
    h.update(prefix.encode("utf-8"))
    return h.hexdigest()[:16]


def _compile_staged_batch(
    batch: list[tuple[str, Path, Path, list[Path]]],
    compiler: str,
    flags: list[str],
    out_dir: Path,
    env: dict,
    *,
    extra_flags: list[str] | None = None,
    runner: str = "wine",
) -> dict[str, tuple[Path | None, str | None]]:
    """Compile a batch sharing the same include dirs via @batch.rsp + /Fo<dir>\\."""
    cl_path = build.TOOLS_DIR / compiler / "Bin" / "CL.EXE"
    if not cl_path.exists():
        raise FileNotFoundError(f"Compiler not found: {cl_path}")

    out_dir.mkdir(parents=True, exist_ok=True)
    inc_dirs = batch[0][3]
    results: dict[str, tuple[Path | None, str | None]] = {}
    all_flags = list(flags) + (list(extra_flags) if extra_flags else [])

    with tempfile.TemporaryDirectory(prefix="vc6-try-") as tmp_dir:
        tmp_path = Path(tmp_dir)
        rsp_path = tmp_path / "batch.rsp"
        tokens = [build._rsp_quote(f) for f in all_flags]
        for inc in inc_dirs:
            tokens.append(build._rsp_quote(f"/I{build.win_path(inc)}"))
        tokens.append(build._rsp_quote(f"/Fo{build.win_path(out_dir)}\\"))
        for _, staged_src, _, _ in batch:
            tokens.append(build._rsp_quote(build.win_path(staged_src)))
        rsp_path.write_text("\r\n".join(tokens) + "\r\n", encoding="utf-8")

        rc, output = _run_cl_logged(
            [runner, str(cl_path), f"@{build.win_path(rsp_path)}"],
            DECOMP_ROOT,
            env,
            tmp_path,
            "cl.log",
            timeout=max(90, 15 * len(batch)),
        )

    filtered = "\n".join(build._filter_wine_lines(output))
    stems = [staged_src.stem for _, staged_src, _, _ in batch]
    stem_to_label = {staged_src.stem: label for label, staged_src, _, _ in batch}
    per_stem = _split_cl_output_by_stem(output, stems)
    fallback_err = _rewrite_staged_names(filtered, stem_to_label) or f"CL.EXE exited with {rc}"
    # wibo 1.3.0 can report bogus syntax errors partway through a /Yu
    # batch. Retry only missing objects, once each in a fresh CL process.
    retry_missing = runner == "wibo" and len(batch) > 1 and any(
        flag.startswith("/Yu") for flag in extra_flags or ()
    )
    for entry in batch:
        label, staged_src, obj_path, _ = entry
        if obj_path.is_file():
            results[label] = (obj_path, None)
        elif retry_missing:
            results.update(_compile_staged_batch(
                [entry], compiler, flags, out_dir, env, extra_flags=extra_flags, runner=runner
            ))
        else:
            raw_err = per_stem.get(staged_src.stem, "")
            err = _rewrite_staged_names(raw_err, stem_to_label) if raw_err else fallback_err
            results[label] = (None, err)
    return results


def _score_obj(
    label: str,
    source_path: str,
    obj_path: Path,
    orig: bytes,
    symbol: str | None,
    spec: TargetSpec,
) -> VariantResult:
    funcs, relocs = diff_func.parse_obj_functions(obj_path)
    chosen = _pick_symbol(funcs, symbol, spec)
    if chosen is None:
        return VariantResult(
            label=label,
            source_path=source_path,
            symbol=None,
            exact=False,
            orig_len=len(orig),
            comp_len=0,
            len_delta=-len(orig),
            masked_diffs=len(orig),
            first_diff=0,
            reloc_bytes=0,
            raw_matched=0,
            masked_matched=0,
            pct=0.0,
            obj_path=str(obj_path),
            error=f"symbol not found (available: {', '.join(sorted(funcs)[:8])})",
        )

    comp = diff_func.strip_nop_pad(funcs[chosen])
    mask = relocs.get(chosen, set())
    cmp_len = min(len(orig), len(comp))
    raw_matched = sum(1 for i in range(cmp_len) if orig[i] == comp[i])
    masked_matched = sum(1 for i in range(cmp_len) if i in mask or orig[i] == comp[i])
    masked_diffs = (cmp_len - masked_matched) + abs(len(orig) - len(comp))
    first_diff: int | None = None
    for i in range(cmp_len):
        if i not in mask and orig[i] != comp[i]:
            first_diff = i
            break
    if first_diff is None and len(orig) != len(comp):
        first_diff = cmp_len
    max_len = max(len(orig), len(comp))
    pct = (100.0 * masked_matched / max_len) if max_len else 100.0
    exact = (len(orig) == len(comp)) and (masked_matched == len(orig))
    return VariantResult(
        label=label,
        source_path=source_path,
        symbol=chosen,
        exact=exact,
        orig_len=len(orig),
        comp_len=len(comp),
        len_delta=len(comp) - len(orig),
        masked_diffs=masked_diffs,
        first_diff=first_diff,
        reloc_bytes=len(mask),
        raw_matched=raw_matched,
        masked_matched=masked_matched,
        pct=pct,
        obj_path=str(obj_path),
    )


def _rank_key(res: VariantResult, score_mode: str = "raw") -> tuple:
    if res.error and res.symbol is None:
        return (2, 10**9, 10**9, 10**9)
    if score_mode != "raw" and res.struct_diffs is not None:
        return (
            0 if res.exact else 1,
            res.struct_diffs,
            abs(res.len_delta),
            res.masked_diffs,
            -(res.struct_first_diff if res.struct_first_diff is not None else res.orig_len),
        )
    return (
        0 if res.exact else 1,
        abs(res.len_delta),
        res.masked_diffs,
        -(res.first_diff if res.first_diff is not None else len(str(res.orig_len)) + res.orig_len),
    )


def _populate_structural_score(
    res: VariantResult,
    orig_insns: list[Insn],
    spec: TargetSpec,
    score_mode: str,
) -> None:
    if res.error or not res.obj_path or not res.symbol:
        return
    funcs, relocs = diff_func.parse_obj_functions(Path(res.obj_path))
    comp = diff_func.strip_nop_pad(funcs[res.symbol])
    mask = relocs.get(res.symbol, set())
    comp_insns = disassemble_bytes(comp, spec.va, mask)
    stats = score_structural(orig_insns, comp_insns, mode=score_mode)
    res.struct_diffs = stats["struct_diffs"]
    res.struct_pct = stats["struct_pct"]
    res.struct_first_diff = stats["struct_first_diff"]
    res.struct_hunks = stats["struct_hunks"]


def eval_variants(
    variants: list[tuple[str, str | Path]],
    spec: TargetSpec,
    *,
    symbol: str | None = None,
    compiler: str = DEFAULT_COMPILER,
    flags: list[str] | None = None,
    include_dirs: list[Path] | None = None,
    jobs: int | None = None,
    batch_size: int = build.DEFAULT_BATCH_SIZE,
    no_warm: bool = False,
    pch_stop: str | None = None,
    pch_cache_dir: Path | None = None,
    runner: str = DEFAULT_RUNNER,
    work_dir: Path | None = None,
    score_mode: str = "raw",
) -> list[VariantResult]:
    """Compile one or more C++ files or source strings in parallel VC6 batches and rank them."""
    if not variants:
        return []
    use_flags = list(flags) if flags is not None else list(DEFAULT_FLAGS)
    extra_incs = list(include_dirs or [])
    orig = load_target_bytes(spec)
    n_jobs = jobs if jobs is not None else DEFAULT_JOBS
    resolved_runner = resolve_runner(runner)
    env = _runner_env(resolved_runner)
    _warm_wine(env, no_warm, resolved_runner)
    eff_batch_size = (
        min(batch_size, WIBO_MAX_PCH_BATCH)
        if (resolved_runner == "wibo" and pch_stop)
        else batch_size
    )

    owns_tmp = work_dir is None
    tmp_ctx = tempfile.TemporaryDirectory(prefix="try-match-") if owns_tmp else None
    root = Path(tmp_ctx.name) if tmp_ctx is not None else work_dir
    assert root is not None
    src_dir = root / "src"
    obj_dir = root / "obj"
    src_dir.mkdir(parents=True, exist_ok=True)
    obj_dir.mkdir(parents=True, exist_ok=True)

    try:
        overlay_cache: dict[tuple[Path | None, tuple[Path, ...]], Path] = {}
        extra_resolved = tuple(p.resolve() for p in extra_incs)
        grouped: dict[tuple[Path, ...], list[tuple[str, Path, Path, list[Path]]]] = {}
        label_to_src: dict[str, str] = {}
        for idx, (label, item) in enumerate(variants):
            stem = f"v{idx:04d}"
            staged_src = src_dir / f"{stem}.cpp"
            obj_path = obj_dir / f"{stem}.obj"
            if isinstance(item, Path):
                src_text = item.read_text(encoding="utf-8", errors="replace")
                staged_src.write_text(src_text, encoding="utf-8")
                src_parent = item.resolve().parent
                label_to_src[label] = str(item)
            else:
                staged_src.write_text(item, encoding="utf-8")
                src_parent = None
                label_to_src[label] = label
            if extra_resolved:
                ov_key = (src_parent, extra_resolved)
                if ov_key not in overlay_cache:
                    ov_root = root / "overlays" / f"ov{len(overlay_cache):03d}"
                    overlay_cache[ov_key] = _build_include_overlay(
                        ov_root, src_parent, spec.target, list(extra_resolved)
                    )
                incs = [overlay_cache[ov_key]]
            else:
                incs = _default_include_dirs(src_parent, spec.target, [])
            grouped.setdefault(tuple(incs), []).append((label, staged_src, obj_path, incs))

        compiled: dict[str, tuple[Path | None, str | None]] = {}
        batch_jobs: list[tuple[list[tuple[str, Path, Path, list[Path]]], list[str] | None]] = []
        if pch_stop:
            pch_dir = pch_cache_dir if pch_cache_dir is not None else (root / "pch")
            pch_dir.mkdir(parents=True, exist_ok=True)
            for g_idx, items in enumerate(grouped.values()):
                if pch_cache_dir is not None:
                    key = _pch_cache_key(compiler, use_flags, pch_stop, items[0][3], items[0][1])
                    pch_path = pch_dir / f"{key}.pch"
                else:
                    pch_path = pch_dir / f"g{g_idx:03d}.pch"
                win_pch = build.win_path(pch_path)
                yc_flags = [f"/Yc{pch_stop}", f"/Fp{win_pch}"]
                yu_flags = [f"/Yu{pch_stop}", f"/Fp{win_pch}"]
                if pch_cache_dir is not None and pch_path.is_file():
                    rest = items
                else:
                    first = items[0]
                    compiled.update(
                        _compile_staged_batch(
                            [first],
                            compiler,
                            use_flags,
                            obj_dir,
                            env,
                            extra_flags=yc_flags,
                            runner=resolved_runner,
                        )
                    )
                    rest = items[1:]
                use_extra = yu_flags if pch_path.is_file() else None
                for i in range(0, len(rest), eff_batch_size):
                    batch_jobs.append((rest[i : i + eff_batch_size], use_extra))
        else:
            for items in grouped.values():
                for i in range(0, len(items), eff_batch_size):
                    batch_jobs.append((items[i : i + eff_batch_size], None))

        if n_jobs > 1 and len(batch_jobs) > 1:
            with ThreadPoolExecutor(max_workers=min(n_jobs, len(batch_jobs))) as pool:
                futs = [
                    pool.submit(
                        _compile_staged_batch,
                        b,
                        compiler,
                        use_flags,
                        obj_dir,
                        env,
                        extra_flags=extra,
                        runner=resolved_runner,
                    )
                    for b, extra in batch_jobs
                ]
                for fut in futs:
                    compiled.update(fut.result())
        else:
            for b, extra in batch_jobs:
                compiled.update(
                    _compile_staged_batch(
                        b,
                        compiler,
                        use_flags,
                        obj_dir,
                        env,
                        extra_flags=extra,
                        runner=resolved_runner,
                    )
                )

        results: list[VariantResult] = []
        for label, _ in variants:
            obj_path, err = compiled[label]
            if obj_path is None:
                results.append(
                    VariantResult(
                        label=label,
                        source_path=label_to_src[label],
                        symbol=None,
                        exact=False,
                        orig_len=len(orig),
                        comp_len=0,
                        len_delta=-len(orig),
                        masked_diffs=len(orig),
                        first_diff=None,
                        reloc_bytes=0,
                        raw_matched=0,
                        masked_matched=0,
                        pct=0.0,
                        error=err or "compile failed",
                    )
                )
            else:
                results.append(_score_obj(label, label_to_src[label], obj_path, orig, symbol, spec))

        if score_mode in ("stack", "struct"):
            valid = [r for r in results if not r.error and r.obj_path and r.symbol]
            if valid:
                orig_insns = disassemble_bytes(orig, spec.va)
                orig_mask = orig_reloc_mask(spec, orig_insns)
                orig_insns = trim_trailing_jump_table(orig_insns, orig_mask)
                apply_orig_reloc_mask(orig_insns, orig_mask)
                if n_jobs > 1 and len(valid) > 1:
                    with ThreadPoolExecutor(max_workers=min(n_jobs, len(valid))) as pool:
                        futs = [
                            pool.submit(_populate_structural_score, r, orig_insns, spec, score_mode)
                            for r in valid
                        ]
                        for fut in futs:
                            fut.result()
                else:
                    for r in valid:
                        _populate_structural_score(r, orig_insns, spec, score_mode)

        results.sort(key=lambda r: _rank_key(r, score_mode))
        return results
    finally:
        if tmp_ctx is not None:
            tmp_ctx.cleanup()


def _reloc_mask_token(text: str, raw: bytes, insn_off: int, insn_va: int, mask: set[int]) -> str:
    """Replace 32-bit relocated literals/targets in one instruction with <REL>."""
    rel_offs = sorted(i for i in range(len(raw)) if (insn_off + i) in mask)
    if not rel_offs:
        return text
    # Group contiguous 4-byte relocation slots within this instruction.
    out = text
    idx = 0
    while idx < len(rel_offs):
        pos = rel_offs[idx]
        if pos + 4 <= len(raw) and all((insn_off + pos + k) in mask for k in range(4)):
            imm = int.from_bytes(raw[pos : pos + 4], "little", signed=False)
            simm = int.from_bytes(raw[pos : pos + 4], "little", signed=True)
            candidates = [f"0x{imm:x}"]
            # Handle REL32 call/jmp target formatted by objdump as adjusted VA.
            target = (insn_va + pos + 4 + simm) & 0xFFFFFFFF
            if target != imm:
                candidates.append(f"0x{target:x}")
            replaced = False
            for cand in candidates:
                pat = re.compile(r"\b" + re.escape(cand) + r"\b", re.IGNORECASE)
                # Replace from the right so an earlier disp like [eax+0x0] stays intact.
                matches = list(pat.finditer(out))
                if matches:
                    m = matches[-1]
                    out = out[: m.start()] + "<REL>" + out[m.end() :]
                    replaced = True
                    break
            if not replaced:
                out = re.sub(r"0x[0-9a-fA-F]{1,8}", "<REL>", out, count=1)
            idx += 4
        else:
            out = re.sub(r"0x[0-9a-fA-F]{1,8}", "<REL>", out, count=1)
            idx += 1
    return out


def _mask_instruction_text(text: str, insn_off: int, raw_len: int, mask: set[int]) -> str:
    if not mask:
        return text
    has_reloc = any((insn_off + i) in mask for i in range(raw_len))
    if not has_reloc:
        return text
    # Mask immediate/displacement literals in relocated instructions.
    return re.sub(r"0x[0-9a-fA-F]{1,8}", "<REL>", text)


def trim_trailing_jump_table(
    insns: list[Insn],
    reloc_bytes: set[int] | None,
    *,
    total_len: int | None = None,
) -> list[Insn]:
    """Drop trailing 4-byte-aligned relocation-covered switch jump table entries."""
    if not insns or not reloc_bytes:
        return insns
    last_end = insns[-1].offset + len(insns[-1].raw)
    end = max(total_len, last_end) if total_len is not None else last_end
    if end < 8 or (end % 4) != 0:
        return insns
    cut = len(insns)
    while cut > 0:
        insn = insns[cut - 1]
        if all((insn.offset + k) in reloc_bytes for k in range(len(insn.raw))):
            cut -= 1
        else:
            break
    if cut == len(insns):
        return insns
    code_end = insns[cut - 1].offset + len(insns[cut - 1].raw) if cut > 0 else 0
    if (code_end % 4) != 0 or (end - code_end) < 8:
        return insns
    if not all(off in reloc_bytes for off in range(code_end, end)):
        return insns
    return insns[:cut]


def disassemble_bytes(data: bytes, base_va: int, mask: set[int] | None = None) -> list[Insn]:
    """Disassemble raw x86 bytes with objdump into structured instructions."""
    if not data:
        return []
    use_mask = mask or set()
    with tempfile.NamedTemporaryFile(suffix=".bin", delete=False) as tmp:
        tmp.write(data)
        bin_path = Path(tmp.name)
    try:
        out = subprocess.check_output(
            [
                "objdump",
                "-D",
                "-b",
                "binary",
                "-m",
                "i386",
                "-M",
                "intel",
                "--insn-width=16",
                f"--adjust-vma={base_va:#x}",
                str(bin_path),
            ],
            text=True,
        )
    finally:
        bin_path.unlink(missing_ok=True)

    insns: list[Insn] = []
    for line in out.splitlines():
        m = _OBJDUMP_INSN_RE.match(line)
        if not m:
            continue
        va = int(m.group(1), 16)
        raw = bytes.fromhex(m.group(2).strip())
        text = " ".join(m.group(3).split())
        if not text and insns:
            prev = insns[-1]
            merged_raw = prev.raw + raw
            merged_masked = (
                _reloc_mask_token(prev.text, merged_raw, prev.offset, prev.va, use_mask)
                if use_mask
                else prev.text
            )
            insns[-1] = Insn(
                offset=prev.offset,
                va=prev.va,
                raw=merged_raw,
                text=prev.text,
                mnemonic=prev.mnemonic,
                operands=prev.operands,
                masked_text=merged_masked,
            )
            continue
        parts = text.split(None, 1)
        mnemonic = parts[0] if parts else ""
        operands = parts[1] if len(parts) > 1 else ""
        off = va - base_va
        masked_text = _reloc_mask_token(text, raw, off, va, use_mask) if use_mask else text
        insns.append(
            Insn(
                offset=off,
                va=va,
                raw=raw,
                text=text,
                mnemonic=mnemonic,
                operands=operands,
                masked_text=masked_text,
            )
        )
    if use_mask:
        return trim_trailing_jump_table(insns, use_mask, total_len=len(data))
    return insns


def _get_pe_highlow_sites(dll_path: Path, image_base: int) -> list[int] | None:
    key = (dll_path.resolve(), image_base)
    if key not in _PE_HIGHLOW_CACHE:
        try:
            sites = pe_relocations.highlow_sites(key[0].read_bytes(), image_base) if key[0].is_file() else None
        except ValueError:
            sites = None
        _PE_HIGHLOW_CACHE[key] = sites
    return _PE_HIGHLOW_CACHE[key]


def orig_reloc_mask(spec: TargetSpec, orig_insns: list[Insn]) -> set[int]:
    """Compute byte offsets in orig needing relocation masking independent of comp offsets."""
    mask: set[int] = set()
    sites = _get_pe_highlow_sites(spec.dll_path, spec.image_base)
    if sites is not None:
        idx = bisect_left(sites, spec.va)
        end_limit = spec.end_va - 4
        while idx < len(sites) and sites[idx] <= end_limit:
            off = sites[idx] - spec.va
            mask.add(off)
            mask.add(off + 1)
            mask.add(off + 2)
            mask.add(off + 3)
            idx += 1

    for insn in orig_insns:
        if insn.mnemonic == "call" and len(insn.raw) == 5 and insn.raw[0] == 0xE8:
            base_off = insn.offset + 1
            mask.update((base_off, base_off + 1, base_off + 2, base_off + 3))
        elif insn.mnemonic == "jmp" and len(insn.raw) == 5 and insn.raw[0] == 0xE9:
            rel = int.from_bytes(insn.raw[1:5], "little", signed=True)
            target = (insn.va + 5 + rel) & 0xFFFFFFFF
            if target < spec.va or target >= spec.end_va:
                base_off = insn.offset + 1
                mask.update((base_off, base_off + 1, base_off + 2, base_off + 3))
    return mask


def apply_orig_reloc_mask(orig_insns: list[Insn], orig_mask: set[int]) -> None:
    """Apply PE/call/tail-jmp relocation masking and fs:0x0 normalization to orig_insns."""
    for insn in orig_insns:
        if orig_mask and any((insn.offset + i) in orig_mask for i in range(len(insn.raw))):
            insn.masked_text = _reloc_mask_token(insn.text, insn.raw, insn.offset, insn.va, orig_mask)
        if _FS_ZERO_RE.search(insn.masked_text):
            insn.masked_text = _FS_ZERO_RE.sub("fs:<REL>", insn.masked_text)


def normalize_insn_text(text: str, mode: str) -> str:
    """Normalize an already relocation-masked instruction string for structural comparison."""
    if mode == "raw":
        return text
    if mode == "stack":
        out = _FS_ZERO_RE.sub("fs:<REL>", text)
        out = _STACK_EXPR_RE.sub(lambda m: f"[{m.group(1)}{m.group(2)}+STACK]", out)
        out = _BRANCH_TARGET_RE.sub(r"\1<TGT>", out)
        return out
    if mode == "struct":
        out = _FS_ZERO_RE.sub("fs:<REL>", text)
        out = _STACK_EXPR_RE.sub(lambda m: f"[{m.group(1).upper()}{m.group(2)}+STACK]", out)
        out = _BRANCH_TARGET_RE.sub(r"\1<TGT>", out)
        out = _GP_REG_RE.sub("<REG>", out)
        return out
    raise ValueError(f"Unknown diff/score mode {mode!r} (expected one of: {', '.join(_VALID_DIFF_MODES)})")


def align_normalized(
    orig_insns: list[Insn],
    comp_insns: list[Insn],
    mode: str = "struct",
) -> list[tuple[str, int, int, int, int]]:
    """Return SequenceMatcher opcodes aligning normalized instruction streams."""
    a = [normalize_insn_text(i.masked_text, mode) for i in orig_insns]
    b = [normalize_insn_text(i.masked_text, mode) for i in comp_insns]
    return difflib.SequenceMatcher(None, a, b, autojunk=False).get_opcodes()


def score_structural(
    orig_insns: list[Insn],
    comp_insns: list[Insn],
    mode: str = "struct",
    *,
    orig_mask: set[int] | None = None,
    comp_mask: set[int] | None = None,
) -> dict:
    """Compute structural alignment metrics (read-only on orig_insns and comp_insns)."""
    orig_work = trim_trailing_jump_table(orig_insns, orig_mask) if orig_mask else orig_insns
    comp_work = trim_trailing_jump_table(comp_insns, comp_mask) if comp_mask else comp_insns
    opcodes = align_normalized(orig_work, comp_work, mode=mode)
    diffs = 0
    matched = 0
    hunks = 0
    first_diff: int | None = None
    for tag, i1, i2, j1, j2 in opcodes:
        if tag == "equal":
            matched += i2 - i1
        else:
            hunks += 1
            diffs += max(i2 - i1, j2 - j1)
            if first_diff is None:
                if i1 < len(orig_work):
                    first_diff = orig_work[i1].offset
                elif j1 < len(comp_work):
                    first_diff = comp_work[j1].offset
    total = max(len(orig_work), len(comp_work))
    pct = (100.0 * matched / total) if total else 100.0
    return {
        "struct_diffs": diffs,
        "struct_matched": matched,
        "struct_total": total,
        "struct_pct": pct,
        "struct_first_diff": first_diff,
        "struct_hunks": hunks,
    }


def _mask_reloc_pair(orig_insns: list[Insn], comp_insns: list[Insn], mask: set[int]) -> None:
    """Propagate compiled relocation masking to matching-offset original instructions."""
    if not mask:
        return
    comp_by_off = {insn.offset: insn for insn in comp_insns}
    for insn in orig_insns:
        c = comp_by_off.get(insn.offset)
        if c is not None and len(c.raw) == len(insn.raw) and any(
            (insn.offset + i) in mask for i in range(len(insn.raw))
        ):
            insn.masked_text = _reloc_mask_token(insn.text, insn.raw, insn.offset, insn.va, mask)


def _strip_stack_disps(text: str) -> tuple[str, list[str]]:
    disps = [m.group(0) for m in _STACK_DISP_RE.finditer(text)]
    skel = _STACK_DISP_RE.sub(lambda m: f"[{m.group(1)}+STACK]", text)
    return skel, disps


def _strip_regs(text: str) -> str:
    return _REG_RE.sub("<REG>", text)


def _strip_hex(text: str) -> str:
    return _HEX_RE.sub("<IMM>", text)


def _classify_pair(orig_text: str, comp_text: str) -> tuple[str, list[tuple[str, str]]]:
    o_skel, o_disps = _strip_stack_disps(orig_text)
    c_skel, c_disps = _strip_stack_disps(comp_text)
    if o_skel == c_skel and o_disps != c_disps:
        pairs = [(o, c) for o, c in zip(o_disps, c_disps) if o != c]
        return "stack-slot", pairs

    o_parts = orig_text.split(None, 1)
    c_parts = comp_text.split(None, 1)
    if o_parts and c_parts and o_parts[0] == c_parts[0]:
        o_ops = o_parts[1] if len(o_parts) > 1 else ""
        c_ops = c_parts[1] if len(c_parts) > 1 else ""
        if _strip_regs(o_ops) == _strip_regs(c_ops):
            return "reg-alloc", []
        if _strip_hex(o_ops) == _strip_hex(c_ops):
            return "imm-or-disp", []
    return "codegen", []


def _branch_diffs(orig, comp, opcodes, mask):
    """Compare local jump destinations by aligned instruction, ignoring layout shifts."""
    aligned = {}
    for tag, i, end, j, stop in opcodes:
        if tag == "equal" or (tag == "replace" and end - i == stop - j):
            aligned.update((orig[k].offset, comp[j + k - i]) for k in range(i, end))
    destinations = {i.offset for i in comp}
    changes = []
    for a in orig:
        b = aligned.get(a.offset)
        if not b or a.mnemonic != b.mnemonic or not a.mnemonic.startswith(("j", "loop")):
            continue
        if any(off in mask for off in range(b.offset, b.offset + len(b.raw))):
            continue
        if not all(re.fullmatch(r"0x[0-9a-fA-F]+", i.operands) for i in (a, b)):
            continue
        old, new = (int(i.operands, 16) - i.va + i.offset for i in (a, b))
        if old in aligned and new in destinations and aligned[old].offset != new:
            changes.append((a.offset, b.offset, a.mnemonic, old, new))
    return changes


def _percent(value: float) -> str:
    if value < 100 and f"{value:.1f}" == "100.0":
        return f"{value:.2f}%" if value < 99.995 else ">99.99%"
    return f"{value:.1f}%"


def classify_diff(
    orig_insns: list[Insn],
    comp_insns: list[Insn],
    mask: set[int] | None = None,
    *,
    diff_mode: str = "raw",
    spec: TargetSpec | None = None,
) -> dict:
    """Align instruction streams and classify each mismatch hunk."""
    if diff_mode not in _VALID_DIFF_MODES:
        raise ValueError(
            f"Unknown diff_mode {diff_mode!r} (expected one of: {', '.join(_VALID_DIFF_MODES)})"
        )
    use_mask = mask or set()
    orig_work = [
        Insn(i.offset, i.va, i.raw, i.text, i.mnemonic, i.operands, i.masked_text)
        for i in orig_insns
    ]
    comp_work = trim_trailing_jump_table(comp_insns, use_mask)
    if diff_mode in ("stack", "struct"):
        # Never run _mask_reloc_pair in stack/struct modes: comp offsets may be
        # shifted by size deltas and would corrupt non-relocated orig instructions.
        if spec is not None:
            omask = orig_reloc_mask(spec, orig_work)
            orig_work = trim_trailing_jump_table(orig_work, omask)
            apply_orig_reloc_mask(orig_work, omask)
        elif use_mask:
            orig_work = trim_trailing_jump_table(orig_work, use_mask)
    else:
        orig_trim_mask = orig_reloc_mask(spec, orig_work) if spec is not None else use_mask
        orig_work = trim_trailing_jump_table(orig_work, orig_trim_mask)
        _mask_reloc_pair(orig_work, comp_work, use_mask)

    a = [normalize_insn_text(i.masked_text, diff_mode) for i in orig_work]
    b = [normalize_insn_text(i.masked_text, diff_mode) for i in comp_work]
    matcher = difflib.SequenceMatcher(None, a, b, autojunk=False)

    hunks: list[dict] = []
    counts: Counter[str] = Counter()
    slot_map: Counter[tuple[str, str]] = Counter()

    opcodes = matcher.get_opcodes()
    struct_diffs = 0
    struct_matched = 0
    struct_first_diff: int | None = None
    if diff_mode != "raw":
        for tag, i1, i2, j1, j2 in opcodes:
            if tag == "equal":
                struct_matched += i2 - i1
            else:
                struct_diffs += max(i2 - i1, j2 - j1)
                if struct_first_diff is None:
                    if i1 < len(orig_work):
                        struct_first_diff = orig_work[i1].offset
                    elif j1 < len(comp_work):
                        struct_first_diff = comp_work[j1].offset
    struct_total = max(len(orig_work), len(comp_work))
    struct_pct = (100.0 * struct_matched / struct_total) if struct_total else 100.0

    merged: list[tuple[str, int, int, int, int]] = []
    k = 0
    while k < len(opcodes):
        tag, i1, i2, j1, j2 = opcodes[k]
        if (
            k + 2 < len(opcodes)
            and opcodes[k + 1][0] == "equal"
            and {tag, opcodes[k + 2][0]} == {"delete", "insert"}
            and Counter(a[i1:i2] + a[opcodes[k + 2][1]:opcodes[k + 2][2]])
            == Counter(b[j1:j2] + b[opcodes[k + 2][3]:opcodes[k + 2][4]])
        ):
            _, _, ei2, _, ej2 = opcodes[k + 2]
            merged.append(("schedule", i1, ei2, j1, ej2))
            k += 3
            continue
        merged.append((tag, i1, i2, j1, j2))
        k += 1

    for tag, i1, i2, j1, j2 in merged:
        if tag == "equal":
            continue
        o_slice = orig_work[i1:i2]
        c_slice = comp_work[j1:j2]
        o_texts = a[i1:i2]
        c_texts = b[j1:j2]

        if tag == "schedule" or (len(o_texts) == len(c_texts) and Counter(o_texts) == Counter(c_texts)):
            category = "scheduling"
        elif len(o_texts) == len(c_texts):
            pair_cats = []
            for ot, ct in zip(o_texts, c_texts):
                cat, pairs = _classify_pair(ot, ct)
                pair_cats.append(cat)
                for p in pairs:
                    slot_map[p] += 1
            unique_cats = set(pair_cats)
            if len(unique_cats) == 1:
                category = next(iter(unique_cats))
            elif unique_cats <= {"stack-slot", "reg-alloc"}:
                category = "stack-slot" if "stack-slot" in unique_cats else "reg-alloc"
            else:
                category = "codegen"
        else:
            category = "codegen"

        counts[category] += 1
        hunks.append(
            {
                "category": category,
                "orig": [(i.offset, i.masked_text) for i in o_slice],
                "comp": [(i.offset, i.masked_text) for i in c_slice],
            }
        )

    out = {
        "counts": dict(counts),
        "branch_diffs": _branch_diffs(orig_work, comp_work, opcodes, use_mask),
        "stack_slot_map": {f"{o} -> {c}": n for (o, c), n in slot_map.most_common()},
        "hunks": hunks,
    }
    if diff_mode != "raw":
        out["diff_mode"] = diff_mode
        out["struct_diffs"] = struct_diffs
        out["struct_pct"] = struct_pct
        out["struct_first_diff"] = struct_first_diff
        out["struct_total"] = struct_total
    return out


def format_diff_report(diff_info: dict, max_hunks: int = 20) -> str:
    lines: list[str] = []
    counts = diff_info["counts"]
    diff_mode = diff_info.get("diff_mode", "raw")
    branches = diff_info.get("branch_diffs", [])
    for src, dst, mnemonic, old, new in branches[:max_hunks]:
        lines.append(f"Branch target: original +0x{src:x} {mnemonic} +0x{old:x}, "
                     f"compiled +0x{dst:x} {mnemonic} +0x{new:x}")
    if len(branches) > max_hunks:
        lines.append(f"... ({len(branches) - max_hunks} more branch targets)")
    if not counts:
        if diff_mode != "raw":
            detail = "targets normalized" if branches else "100.0% structural match"
            lines.insert(0, f"Instruction diff [{diff_mode}]: 0 hunks ({detail})")
        else:
            lines.insert(0, "Instruction diff: 0 hunks (exact masked match)")
        return "\n".join(lines)
    summary = ", ".join(f"{k}={v}" for k, v in sorted(counts.items()))
    if diff_mode != "raw":
        sd = diff_info.get("struct_diffs", 0)
        st = diff_info.get("struct_total", 0)
        sp = diff_info.get("struct_pct", 0.0)
        sf = diff_info.get("struct_first_diff")
        first_s = f"+0x{sf:x}" if sf is not None else "-"
        lines.append(
            f"Instruction diff [{diff_mode}]: {sum(counts.values())} hunk(s), "
            f"{sd}/{st} insns ({_percent(sp)} match, first @{first_s}) ({summary})"
        )
    else:
        lines.append(f"Instruction diff: {sum(counts.values())} hunk(s) ({summary})")
    slot_map = diff_info["stack_slot_map"]
    if slot_map:
        pairs = ", ".join(f"{k} (x{v})" for k, v in slot_map.items())
        lines.append(f"Stack slot map: {pairs}")
    for idx, hunk in enumerate(diff_info["hunks"][:max_hunks], 1):
        lines.append(f"\n[{idx}] {hunk['category']}:")
        for off, text in hunk["orig"]:
            lines.append(f"  - +{off:04x}: {text}")
        for off, text in hunk["comp"]:
            lines.append(f"  + +{off:04x}: {text}")
    omitted = len(diff_info["hunks"]) - max_hunks
    if omitted > 0:
        lines.append(f"\n... ({omitted} more hunk(s) omitted; pass --max-hunks)")
    return "\n".join(lines)


def extract_facs_function(cod_text: str, symbol_substr: str | None) -> str:
    """Extract a function's stack-variable header and PROC..ENDP block from a VC6 .cod file."""
    if not symbol_substr:
        return cod_text
    lines = cod_text.splitlines()
    proc_indices = [
        (i, m.group(1))
        for i, line in enumerate(lines)
        if (m := _COD_PROC_RE.match(line)) is not None
    ]
    target_idx = None
    target_sym = None
    for line_idx, sym in proc_indices:
        if sym == symbol_substr:
            target_idx, target_sym = line_idx, sym
            break
    if target_idx is None:
        for line_idx, sym in proc_indices:
            if symbol_substr in sym:
                target_idx, target_sym = line_idx, sym
                break
    if target_idx is None or target_sym is None:
        return cod_text

    # Include VC6 stack-frame variable lines immediately preceding PROC.
    start = target_idx
    while start > 0:
        prev = lines[start - 1]
        if prev.startswith("PUBLIC") or prev.startswith("_TEXT\tSEGMENT") or prev.startswith("END"):
            break
        if prev.startswith(";") or prev.strip() == "" or " = " in prev or prev.startswith("EXTRN"):
            if prev.startswith("EXTRN"):
                break
            start -= 1
            continue
        break
    while start < target_idx and not lines[start].strip():
        start += 1

    end = len(lines)
    for i in range(target_idx + 1, len(lines)):
        m = _COD_ENDP_RE.match(lines[i])
        if m and m.group(1) == target_sym:
            end = i + 1
            break
    return "\n".join(lines[start:end]) + "\n"


def load_wip_manifest(manifest_path: Path) -> tuple[str, list[dict]]:
    """Load a WIP draft manifest JSON file."""
    data = json.loads(manifest_path.read_text(encoding="utf-8"))
    target = data.get("target", "ShineEng")
    entries = data.get("entries")
    if not isinstance(entries, list):
        raise ValueError(f"Manifest {manifest_path} missing 'entries' list")
    return target, entries


def run_wip_manifest(
    manifest_path: Path,
    *,
    filters: list[str] | None = None,
    primary_only: bool = False,
    jobs: int | None = None,
    batch_size: int = build.DEFAULT_BATCH_SIZE,
    no_warm: bool = False,
    runner: str = DEFAULT_RUNNER,
    work_dir: Path | None = None,
    score_mode: str = "raw",
) -> list[WipEntryResult]:
    """Compile and score all (or filtered) WIP drafts described by manifest_path."""
    target, entries = load_wip_manifest(manifest_path)
    manifest_dir = manifest_path.resolve().parent
    selected: list[dict] = []
    for entry in entries:
        is_primary = bool(entry.get("primary", True))
        if primary_only and not is_primary:
            continue
        if filters:
            hay = " ".join([
                entry.get("source", ""),
                Path(entry.get("source", "")).name,
                entry.get("name", ""),
                entry.get("va", ""),
            ]).lower()
            if not any(f.lower() in hay for f in filters):
                continue
        selected.append(entry)

    if not entries and not filters:
        return []
    if not selected:
        raise ValueError(f"No manifest entries matched filters={filters!r} in {manifest_path}")

    n_jobs = jobs if jobs is not None else DEFAULT_JOBS
    resolved_runner = resolve_runner(runner)
    env = _runner_env(resolved_runner)
    _warm_wine(env, no_warm, resolved_runner)

    owns_tmp = work_dir is None
    tmp_ctx = tempfile.TemporaryDirectory(prefix="try-match-wip-") if owns_tmp else None
    root = Path(tmp_ctx.name) if tmp_ctx is not None else work_dir
    assert root is not None
    src_dir = root / "src"
    obj_dir = root / "obj"
    src_dir.mkdir(parents=True, exist_ok=True)
    obj_dir.mkdir(parents=True, exist_ok=True)

    try:
        overlay_cache: dict[tuple[Path | None, tuple[Path, ...]], Path] = {}
        grouped: dict[
            tuple[str, tuple[str, ...], tuple[Path, ...]],
            list[tuple[str, Path, Path, list[Path]]],
        ] = {}
        prepared: list[tuple[dict, Path, TargetSpec, str, list[str], list[Path]]] = []
        orig_cache: dict[tuple[Path, int, int], bytes] = {}

        for idx, entry in enumerate(selected):
            rel_src = entry["source"]
            src_path = (manifest_dir / rel_src).resolve()
            va = _parse_hex_int(entry["va"]) if entry.get("va") else None
            end_va = _parse_hex_int(entry["end_va"]) if entry.get("end_va") else None
            spec = resolve_target(
                entry.get("target", target),
                va=va,
                end_va=end_va,
                func=entry.get("name"),
            )
            compiler = entry.get("compiler", DEFAULT_COMPILER)
            flags = list(entry.get("flags", DEFAULT_FLAGS))
            raw_incs = [manifest_dir / p for p in entry.get("include_dirs", [])]
            extra_resolved = tuple(p.resolve() for p in raw_incs)

            stem = f"w{idx:04d}"
            staged_src = src_dir / f"{stem}.cpp"
            obj_path = obj_dir / f"{stem}.obj"
            label = rel_src

            if not src_path.is_file():
                prepared.append((entry, src_path, spec, compiler, flags, list(extra_resolved)))
                continue

            staged_src.write_text(src_path.read_text(encoding="utf-8", errors="replace"), encoding="utf-8")
            src_parent = src_path.parent
            if extra_resolved:
                ov_key = (src_parent, extra_resolved)
                if ov_key not in overlay_cache:
                    ov_root = root / "overlays" / f"ov{len(overlay_cache):03d}"
                    overlay_cache[ov_key] = _build_include_overlay(
                        ov_root, src_parent, spec.target, list(extra_resolved)
                    )
                incs = [overlay_cache[ov_key]]
            else:
                incs = _default_include_dirs(src_parent, spec.target, [])

            group_key = (compiler, tuple(flags), tuple(incs))
            grouped.setdefault(group_key, []).append((label, staged_src, obj_path, incs))
            prepared.append((entry, src_path, spec, compiler, flags, list(extra_resolved)))

        batches: list[tuple[str, list[str], list[tuple[str, Path, Path, list[Path]]]]] = []
        for (compiler, flags_t, _), items in grouped.items():
            flags_l = list(flags_t)
            for i in range(0, len(items), batch_size):
                batches.append((compiler, flags_l, items[i : i + batch_size]))

        compiled: dict[str, tuple[Path | None, str | None]] = {}
        if n_jobs > 1 and len(batches) > 1:
            with ThreadPoolExecutor(max_workers=min(n_jobs, len(batches))) as pool:
                futs = [
                    pool.submit(
                        _compile_staged_batch,
                        b_items,
                        b_comp,
                        b_flags,
                        obj_dir,
                        env,
                        runner=resolved_runner,
                    )
                    for b_comp, b_flags, b_items in batches
                ]
                for fut in futs:
                    compiled.update(fut.result())
        else:
            for b_comp, b_flags, b_items in batches:
                compiled.update(
                    _compile_staged_batch(
                        b_items, b_comp, b_flags, obj_dir, env, runner=resolved_runner
                    )
                )

        results: list[WipEntryResult] = []
        orig_insns_cache: dict[tuple[Path, int, int], list[Insn]] = {}
        struct_tasks: list[tuple[VariantResult, list[Insn], TargetSpec]] = []
        for entry, src_path, spec, compiler, flags, inc_dirs in prepared:
            label = entry["source"]
            orig_key = (spec.dll_path, spec.va, spec.end_va)
            if orig_key not in orig_cache:
                orig_cache[orig_key] = load_target_bytes(spec)
            orig = orig_cache[orig_key]

            if not src_path.is_file():
                vres = VariantResult(
                    label=label,
                    source_path=str(src_path),
                    symbol=None,
                    exact=False,
                    orig_len=len(orig),
                    comp_len=0,
                    len_delta=-len(orig),
                    masked_diffs=len(orig),
                    first_diff=None,
                    reloc_bytes=0,
                    raw_matched=0,
                    masked_matched=0,
                    pct=0.0,
                    error=f"source file not found: {src_path}",
                )
            else:
                obj_path, err = compiled[label]
                if obj_path is None:
                    vres = VariantResult(
                        label=label,
                        source_path=str(src_path),
                        symbol=None,
                        exact=False,
                        orig_len=len(orig),
                        comp_len=0,
                        len_delta=-len(orig),
                        masked_diffs=len(orig),
                        first_diff=None,
                        reloc_bytes=0,
                        raw_matched=0,
                        masked_matched=0,
                        pct=0.0,
                        error=err or "compile failed",
                    )
                else:
                    vres = _score_obj(label, str(src_path), obj_path, orig, entry.get("symbol"), spec)
                    if score_mode in ("stack", "struct") and not vres.error and vres.obj_path and vres.symbol:
                        if orig_key not in orig_insns_cache:
                            insns = disassemble_bytes(orig, spec.va)
                            omask = orig_reloc_mask(spec, insns)
                            insns = trim_trailing_jump_table(insns, omask)
                            apply_orig_reloc_mask(insns, omask)
                            orig_insns_cache[orig_key] = insns
                        struct_tasks.append((vres, orig_insns_cache[orig_key], spec))

            results.append(
                WipEntryResult(
                    source=label,
                    name=entry.get("name", spec.name),
                    spec=spec,
                    result=vres,
                    baseline_diffs=entry.get("baseline_diffs"),
                    primary=bool(entry.get("primary", True)),
                    notes=entry.get("notes", ""),
                    compiler=compiler,
                    flags=flags,
                    include_dirs=inc_dirs,
                )
            )
        if struct_tasks:
            if n_jobs > 1 and len(struct_tasks) > 1:
                with ThreadPoolExecutor(max_workers=min(n_jobs, len(struct_tasks))) as pool:
                    futs = [
                        pool.submit(_populate_structural_score, vr, oi, sp, score_mode)
                        for vr, oi, sp in struct_tasks
                    ]
                    for fut in futs:
                        fut.result()
            else:
                for vr, oi, sp in struct_tasks:
                    _populate_structural_score(vr, oi, sp, score_mode)
        return results
    finally:
        if tmp_ctx is not None:
            tmp_ctx.cleanup()


def emit_facs(
    source: Path | str,
    *,
    compiler: str = DEFAULT_COMPILER,
    flags: list[str] | None = None,
    include_dirs: list[Path] | None = None,
    target: str = "ShineEng",
    symbol_substr: str | None = None,
    no_warm: bool = False,
    runner: str = DEFAULT_RUNNER,
) -> str:
    """Compile a single C++ source with /FAcs and return the (optionally filtered) .cod listing."""
    cl_path = build.TOOLS_DIR / compiler / "Bin" / "CL.EXE"
    if not cl_path.exists():
        raise FileNotFoundError(f"Compiler not found: {cl_path}")
    use_flags = list(flags) if flags is not None else list(DEFAULT_FLAGS)
    extra_incs = list(include_dirs or [])
    resolved_runner = resolve_runner(runner)
    env = _runner_env(resolved_runner)
    _warm_wine(env, no_warm, resolved_runner)

    with tempfile.TemporaryDirectory(prefix="vc6-facs-") as tmp_dir:
        tmp_path = Path(tmp_dir)
        if isinstance(source, Path):
            orig_src = source.resolve()
            src_parent = orig_src.parent
            cod_path = tmp_path / f"{orig_src.stem}.cod"
            if extra_incs:
                src_path = tmp_path / orig_src.name
                src_path.write_text(orig_src.read_text(encoding="utf-8", errors="replace"), encoding="utf-8")
            else:
                src_path = orig_src
        else:
            src_path = tmp_path / "unit.cpp"
            src_path.write_text(source, encoding="utf-8")
            src_parent = None
            cod_path = tmp_path / "unit.cod"
        obj_path = tmp_path / "unit.obj"

        if extra_incs:
            overlay_inc = _build_include_overlay(
                tmp_path / "overlay", src_parent, target, extra_incs
            )
            incs = [overlay_inc]
        else:
            incs = _default_include_dirs(src_parent, target, [])
        cmd = [resolved_runner, str(cl_path), *use_flags, "/FAcs"]
        for inc in incs:
            cmd.append(f"/I{build.win_path(inc)}")
        cmd.append(f"/Fa{build.win_path(cod_path)}")
        cmd.append(f"/Fo{build.win_path(obj_path)}")
        cmd.append(build.win_path(src_path))

        rc, output = _run_cl_logged(cmd, DECOMP_ROOT, env, tmp_path, "cl.log", timeout=90)
        if rc != 0 or not cod_path.is_file():
            filtered = "\n".join(build._filter_wine_lines(output))
            raise RuntimeError(f"/FAcs compile failed (exit {rc}): {filtered}")
        cod_text = cod_path.read_text(encoding="utf-8", errors="replace")
    return extract_facs_function(cod_text, symbol_substr)


def _print_error_block(err_items: list[tuple[str, str]], max_err_lines: int) -> None:
    if not err_items:
        return
    print("\nCompiler/error output:")
    for label, err_text in err_items:
        print(f"  [{label}]")
        lines = _diagnostic_lines(err_text)
        if not lines:
            print("    (no diagnostic text captured)")
            continue
        for line in lines[:max_err_lines]:
            print(f"    {line}")
        omitted = len(lines) - max_err_lines
        if omitted > 0:
            print(f"    ... ({omitted} more line(s) omitted)")


def _print_table(results: list[VariantResult], top: int, *, max_err_lines: int = 8) -> None:
    show_struct = any(r.struct_diffs is not None for r in results)
    if show_struct:
        print(
            f"{'Rank':>4} {'Status':<7} {'Comp/Orig':>11} {'Delta':>6} {'Diffs':>6} "
            f"{'First':>7} {'Match%':>7} {'StrDiff':>7} {'StrFirst':>8} {'Str%':>6}  Label"
        )
    else:
        print(f"{'Rank':>4} {'Status':<7} {'Comp/Orig':>11} {'Delta':>6} {'Diffs':>6} {'First':>7} {'Match%':>7}  Label")
    err_items: list[tuple[str, str]] = []
    for idx, r in enumerate(results[:top], 1):
        if r.error and r.symbol is None:
            summary = _first_diagnostic_line(r.error)
            if len(summary) > 96:
                summary = summary[:93] + "..."
            if show_struct:
                print(
                    f"{idx:>4} {'ERR':<7} {'-':>11} {'-':>6} {'-':>6} "
                    f"{'-':>7} {'-':>7} {'-':>7} {'-':>8} {'-':>6}  {r.label} ({summary})"
                )
            else:
                print(f"{idx:>4} {'ERR':<7} {'-':>11} {'-':>6} {'-':>6} {'-':>7} {'-':>7}  {r.label} ({summary})")
            err_items.append((r.label, r.error))
            continue
        status = "MATCH" if r.exact else "DIFF"
        size_s = f"{r.comp_len}/{r.orig_len}"
        delta_s = f"{r.len_delta:+d}"
        first_s = f"+0x{r.first_diff:x}" if r.first_diff is not None else "-"
        if show_struct:
            sd_s = str(r.struct_diffs) if r.struct_diffs is not None else "-"
            sf_s = f"+0x{r.struct_first_diff:x}" if r.struct_first_diff is not None else "-"
            sp_s = _percent(r.struct_pct) if r.struct_pct is not None else "-"
            print(
                f"{idx:>4} {status:<7} {size_s:>11} {delta_s:>6} {r.masked_diffs:>6} "
                f"{first_s:>7} {_percent(r.pct):>7} {sd_s:>7} {sf_s:>8} {sp_s:>6}  {r.label}"
            )
        else:
            print(f"{idx:>4} {status:<7} {size_s:>11} {delta_s:>6} {r.masked_diffs:>6} {first_s:>7} {_percent(r.pct):>7}  {r.label}")
        if r.error:
            err_items.append((r.label, r.error))
    if len(results) > top:
        print(f"... ({len(results) - top} more result(s) omitted; pass --top)")
    _print_error_block(err_items, max_err_lines)


def _print_wip_table(wip_results: list[WipEntryResult], *, max_err_lines: int = 8) -> None:
    show_struct = any(w.result.struct_diffs is not None for w in wip_results)
    if show_struct:
        print(
            f"{'#':>3} {'Status':<7} {'Comp/Orig':>11} {'Delta':>6} {'Diffs':>6} "
            f"{'Base':>6} {'First':>7} {'Match%':>7} {'StrDiff':>7} {'StrFirst':>8} {'Str%':>6}  Draft"
        )
    else:
        print(f"{'#':>3} {'Status':<7} {'Comp/Orig':>11} {'Delta':>6} {'Diffs':>6} {'Base':>6} {'First':>7} {'Match%':>7}  Draft")
    err_items: list[tuple[str, str]] = []
    ok = 0
    errs = 0
    exact = 0
    regr = 0
    for idx, w in enumerate(wip_results, 1):
        r = w.result
        base_s = str(w.baseline_diffs) if w.baseline_diffs is not None else "-"
        tags: list[str] = []
        if not w.primary:
            tags.append("[alt]")
        if r.error and r.symbol is None:
            errs += 1
            summary = _first_diagnostic_line(r.error)
            if len(summary) > 96:
                summary = summary[:93] + "..."
            tag_s = (" " + " ".join(tags)) if tags else ""
            if show_struct:
                print(
                    f"{idx:>3} {'ERR':<7} {'-':>11} {'-':>6} {'-':>6} {base_s:>6} "
                    f"{'-':>7} {'-':>7} {'-':>7} {'-':>8} {'-':>6}  {w.source}{tag_s} ({summary})"
                )
            else:
                print(f"{idx:>3} {'ERR':<7} {'-':>11} {'-':>6} {'-':>6} {base_s:>6} {'-':>7} {'-':>7}  {w.source}{tag_s} ({summary})")
            err_items.append((w.source, r.error))
            continue
        ok += 1
        if r.exact:
            exact += 1
        if w.baseline_diffs is not None:
            diff_delta = r.masked_diffs - w.baseline_diffs
            if diff_delta > 0:
                regr += 1
                tags.append(f"(+{diff_delta} REGR)")
            elif diff_delta < 0:
                tags.append(f"({diff_delta})")
        status = "MATCH" if r.exact else "DIFF"
        size_s = f"{r.comp_len}/{r.orig_len}"
        delta_s = f"{r.len_delta:+d}"
        first_s = f"+0x{r.first_diff:x}" if r.first_diff is not None else "-"
        tag_s = (" " + " ".join(tags)) if tags else ""
        if show_struct:
            sd_s = str(r.struct_diffs) if r.struct_diffs is not None else "-"
            sf_s = f"+0x{r.struct_first_diff:x}" if r.struct_first_diff is not None else "-"
            sp_s = _percent(r.struct_pct) if r.struct_pct is not None else "-"
            print(
                f"{idx:>3} {status:<7} {size_s:>11} {delta_s:>6} {r.masked_diffs:>6} {base_s:>6} "
                f"{first_s:>7} {_percent(r.pct):>7} {sd_s:>7} {sf_s:>8} {sp_s:>6}  {w.source}{tag_s}"
            )
        else:
            print(f"{idx:>3} {status:<7} {size_s:>11} {delta_s:>6} {r.masked_diffs:>6} {base_s:>6} {first_s:>7} {_percent(r.pct):>7}  {w.source}{tag_s}")
        if r.error:
            err_items.append((w.source, r.error))
    _print_error_block(err_items, max_err_lines)
    print(f"\nWIP summary: {ok}/{len(wip_results)} compiled, {errs} ERR, {exact} MATCH, {regr} regression(s) vs baseline")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("sources", nargs="*", type=Path, help="One or more .cpp candidate files (or filter terms with --wip)")
    parser.add_argument("--wip", action="store_true", help="Run all drafts in src/<target>/wip/manifest.json")
    parser.add_argument("--wip-manifest", type=Path, default=None, help="Explicit path to a WIP manifest.json")
    parser.add_argument("--primary-only", action="store_true", help="With --wip, run only primary entries")
    parser.add_argument("--check-regression", action="store_true", help="With --wip, exit nonzero if any draft exceeds baseline_diffs")
    parser.add_argument("--target", default="ShineEng", help="Target name (default: ShineEng)")
    parser.add_argument("--dll", type=Path, default=None, help="Explicit reference DLL path")
    parser.add_argument("--base", default=None, help="Explicit image base (hex)")
    parser.add_argument("--va", default=None, help="Target function start VA (hex)")
    parser.add_argument("--end-va", default=None, help="Target function end VA (hex)")
    parser.add_argument("--func", default=None, help="Function name lookup (config or CSV)")
    parser.add_argument("--symbol", default=None, help="COFF symbol name or substring to score")
    parser.add_argument("--compiler", default=DEFAULT_COMPILER, help=f"VC6 compiler dir (default: {DEFAULT_COMPILER})")
    parser.add_argument("--flags", action="append", default=None, help="Compiler flags (repeatable or space-separated)")
    parser.add_argument("-I", "--include", dest="includes", action="append", type=Path, default=[], help="Extra include dir")
    parser.add_argument("-j", "--jobs", type=int, default=DEFAULT_JOBS, help="Parallel CL.EXE batches")
    parser.add_argument("--batch-size", type=int, default=build.DEFAULT_BATCH_SIZE, help="Max files per batch")
    parser.add_argument("--top", type=int, default=15, help="Rows to show in ranked table")
    parser.add_argument("--no-warm", action="store_true", help="Do not pre-warm wineserver")
    parser.add_argument(
        "--runner",
        choices=("auto", "wibo", "wine"),
        default=DEFAULT_RUNNER,
        help=f"Windows PE runner (default: {DEFAULT_RUNNER}; auto prefers wibo if installed)",
    )
    parser.add_argument(
        "--pch-stop",
        default=None,
        help="Header name for VC6 /Yc + /Yu precompiled header across candidates in each group",
    )
    parser.add_argument("--diff", action="store_true", help="Show structured instruction diff for best candidate")
    parser.add_argument(
        "--score-mode",
        choices=_VALID_DIFF_MODES,
        default="raw",
        help="Scoring mode: raw bytes (default), stack-normalized, or struct (stack+reg-normalized)",
    )
    parser.add_argument(
        "--diff-mode",
        choices=_VALID_DIFF_MODES,
        default=None,
        help="Diff normalization mode (defaults to --score-mode)",
    )
    parser.add_argument("--stack-report", action="store_true", help="Show /FAcs stack-slot & live-range comparison for best candidate")
    parser.add_argument("--all-slots", action="store_true", help="With --stack-report, include matched stack slots")
    parser.add_argument("--max-hunks", type=int, default=20, help="Max diff hunks to print")
    parser.add_argument("--facs", nargs="?", const="-", default=None, help="Emit VC6 /FAcs listing ('-' for stdout or path)")
    parser.add_argument("--facs-func", default=None, help="Symbol substring to extract from /FAcs listing")
    parser.add_argument("--json", action="store_true", help="Print results as JSON")
    args = parser.parse_args()
    eff_diff_mode = args.diff_mode or args.score_mode

    if args.wip or args.wip_manifest is not None:
        manifest_path = args.wip_manifest or (
            DECOMP_ROOT / "src" / args.target / "wip" / "manifest.json"
        )
        filters = [str(p) for p in args.sources] or None
        with tempfile.TemporaryDirectory(prefix="try-match-wip-") as tmp_dir:
            wip_results = run_wip_manifest(
                manifest_path,
                filters=filters,
                primary_only=args.primary_only,
                jobs=args.jobs,
                batch_size=args.batch_size,
                no_warm=args.no_warm,
                runner=args.runner,
                work_dir=Path(tmp_dir),
                score_mode=args.score_mode,
            )
            for w in wip_results:
                for msg in w.spec.warnings:
                    print(f"WARNING ({w.source}): {msg}", file=sys.stderr)

            if args.json:
                payload = [
                    {
                        "source": w.source,
                        "name": w.name,
                        "va": f"{w.spec.va:#x}",
                        "end_va": f"{w.spec.end_va:#x}",
                        "primary": w.primary,
                        "baseline_diffs": w.baseline_diffs,
                        "warnings": w.spec.warnings,
                        "result": asdict(w.result),
                    }
                    for w in wip_results
                ]
                print(json.dumps(payload, indent=2))
            else:
                _print_wip_table(wip_results)

            first = wip_results[0] if wip_results else None
            if args.diff and first is not None and first.result.obj_path and first.result.symbol:
                orig = load_target_bytes(first.spec)
                funcs, relocs = diff_func.parse_obj_functions(Path(first.result.obj_path))
                comp = diff_func.strip_nop_pad(funcs[first.result.symbol])
                mask = relocs.get(first.result.symbol, set())
                o_insns = disassemble_bytes(orig, first.spec.va)
                c_insns = disassemble_bytes(comp, first.spec.va, mask)
                report = format_diff_report(
                    classify_diff(o_insns, c_insns, mask, diff_mode=eff_diff_mode, spec=first.spec),
                    max_hunks=args.max_hunks,
                )
                print("\n" + report)

            cached_cod: str | None = None
            if (args.facs is not None or args.stack_report) and first is not None:
                src_path = Path(first.result.source_path)
                filter_sym = args.facs_func if args.facs_func is not None else first.result.symbol
                cached_cod = emit_facs(
                    src_path,
                    compiler=first.compiler,
                    flags=first.flags,
                    include_dirs=first.include_dirs,
                    target=first.spec.target,
                    symbol_substr=filter_sym,
                    no_warm=args.no_warm,
                    runner=args.runner,
                )

            if args.stack_report and first is not None and first.result.obj_path and first.result.symbol and cached_cod is not None:
                import stack_slots

                orig = load_target_bytes(first.spec)
                funcs, relocs = diff_func.parse_obj_functions(Path(first.result.obj_path))
                comp = diff_func.strip_nop_pad(funcs[first.result.symbol])
                mask = relocs.get(first.result.symbol, set())
                o_insns = disassemble_bytes(orig, first.spec.va)
                c_insns = disassemble_bytes(comp, first.spec.va, mask)
                align_mode = eff_diff_mode if eff_diff_mode in ("stack", "struct") else "struct"
                srep = stack_slots.compare_stack_slots(
                    first.spec, o_insns, c_insns, cached_cod, align_mode=align_mode
                )
                print("\n" + stack_slots.format_stack_report(srep, show_all=args.all_slots))

            if args.facs is not None and cached_cod is not None:
                if args.facs == "-":
                    print("\n" + cached_cod, end="" if cached_cod.endswith("\n") else "\n")
                else:
                    out_path = Path(args.facs)
                    out_path.write_text(cached_cod, encoding="utf-8")
                    print(f"\nWrote /FAcs listing to {out_path}")

        has_err = any(w.result.error and w.result.symbol is None for w in wip_results)
        has_regr = args.check_regression and any(
            w.baseline_diffs is not None and w.result.masked_diffs > w.baseline_diffs
            for w in wip_results
        )
        return 1 if (has_err or has_regr) else 0

    if not args.sources:
        parser.error("the following arguments are required: sources (or pass --wip)")

    va = _parse_hex_int(args.va) if args.va else None
    end_va = _parse_hex_int(args.end_va) if args.end_va else None
    base = _parse_hex_int(args.base) if args.base else None
    flags: list[str] | None = None
    if args.flags:
        flags = []
        for entry in args.flags:
            flags.extend(shlex.split(entry))

    spec = resolve_target(
        args.target,
        dll_path=args.dll,
        base=base,
        va=va,
        end_va=end_va,
        func=args.func,
    )
    for msg in spec.warnings:
        print(f"WARNING: {msg}", file=sys.stderr)
    variants = [(str(p), p) for p in args.sources]

    with tempfile.TemporaryDirectory(prefix="try-match-cli-") as tmp_dir:
        results = eval_variants(
            variants,
            spec,
            symbol=args.symbol,
            compiler=args.compiler,
            flags=flags,
            include_dirs=args.includes,
            jobs=args.jobs,
            batch_size=args.batch_size,
            no_warm=args.no_warm,
            pch_stop=args.pch_stop,
            runner=args.runner,
            work_dir=Path(tmp_dir),
            score_mode=args.score_mode,
        )

        if args.json:
            print(json.dumps([asdict(r) for r in results], indent=2))
        else:
            print(
                f"Target: {spec.name} ({spec.va:#x}..{spec.end_va:#x}, {spec.orig_len} B) "
                f"in {spec.dll_path.name}"
            )
            _print_table(results, args.top)

        best = results[0] if results else None
        if args.diff and best is not None and best.obj_path and best.symbol:
            orig = load_target_bytes(spec)
            funcs, relocs = diff_func.parse_obj_functions(Path(best.obj_path))
            comp = diff_func.strip_nop_pad(funcs[best.symbol])
            mask = relocs.get(best.symbol, set())
            o_insns = disassemble_bytes(orig, spec.va)
            c_insns = disassemble_bytes(comp, spec.va, mask)
            report = format_diff_report(
                classify_diff(o_insns, c_insns, mask, diff_mode=eff_diff_mode, spec=spec),
                max_hunks=args.max_hunks,
            )
            print("\n" + report)

        cached_cod = None
        if (args.facs is not None or args.stack_report) and best is not None:
            src_path = Path(best.source_path)
            filter_sym = args.facs_func if args.facs_func is not None else best.symbol
            cached_cod = emit_facs(
                src_path,
                compiler=args.compiler,
                flags=flags,
                include_dirs=args.includes,
                target=spec.target,
                symbol_substr=filter_sym,
                no_warm=args.no_warm,
                runner=args.runner,
            )

        if args.stack_report and best is not None and best.obj_path and best.symbol and cached_cod is not None:
            import stack_slots

            orig = load_target_bytes(spec)
            funcs, relocs = diff_func.parse_obj_functions(Path(best.obj_path))
            comp = diff_func.strip_nop_pad(funcs[best.symbol])
            mask = relocs.get(best.symbol, set())
            o_insns = disassemble_bytes(orig, spec.va)
            c_insns = disassemble_bytes(comp, spec.va, mask)
            align_mode = eff_diff_mode if eff_diff_mode in ("stack", "struct") else "struct"
            srep = stack_slots.compare_stack_slots(
                spec, o_insns, c_insns, cached_cod, align_mode=align_mode
            )
            print("\n" + stack_slots.format_stack_report(srep, show_all=args.all_slots))

        if args.facs is not None and cached_cod is not None:
            if args.facs == "-":
                print("\n" + cached_cod, end="" if cached_cod.endswith("\n") else "\n")
            else:
                out_path = Path(args.facs)
                out_path.write_text(cached_cod, encoding="utf-8")
                print(f"\nWrote /FAcs listing to {out_path}")

    return 0 if (results and results[0].exact) else 1


if __name__ == "__main__":
    raise SystemExit(main())
