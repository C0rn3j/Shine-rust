#!/usr/bin/env python3
"""Fast batched VC6 variant-search harness with diff classification and /FAcs listing."""

from __future__ import annotations

import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import csv
from dataclasses import asdict, dataclass
import difflib
import json
import os
from pathlib import Path
import re
import shlex
import subprocess
import sys
import tempfile

SCRIPT_DIR = Path(__file__).resolve().parent
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

import build
import diff_func

DECOMP_ROOT = build.DECOMP_ROOT
DEFAULT_FLAGS = ["/nologo", "/c", "/O2", "/G5", "/GX"]
DEFAULT_COMPILER = "msvc6.4"

_REG_NAMES = {
    "eax", "ebx", "ecx", "edx", "esi", "edi", "ebp", "esp",
    "ax", "bx", "cx", "dx", "si", "di", "bp", "sp",
    "al", "bl", "cl", "dl", "ah", "bh", "ch", "dh",
}
_REG_RE = re.compile(r"\b(" + "|".join(sorted(_REG_NAMES, key=len, reverse=True)) + r")\b")
_HEX_RE = re.compile(r"0x[0-9a-fA-F]+|\b[0-9a-fA-F]+\b")
_STACK_DISP_RE = re.compile(r"\[(esp|ebp)([+-]0x[0-9a-fA-F]+)\]")
_OBJDUMP_INSN_RE = re.compile(
    r"^\s*([0-9a-fA-F]+):\s+((?:[0-9a-fA-F]{2}\s+)+)\s*(.*)$"
)
_COD_PROC_RE = re.compile(r"^(\S+)\s+PROC\b", re.MULTILINE)
_COD_ENDP_RE = re.compile(r"^(\S+)\s+ENDP\b", re.MULTILINE)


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

    @property
    def orig_len(self) -> int:
        return self.end_va - self.va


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

    found_va = va
    found_end_va = end_va
    found_name = func or (f"sub_{va:08x}" if va is not None else "")
    symbol_hint: str | None = None
    source_hint: str | None = None

    # 1. Check config/<target>_symbols.json first.
    if cfg_data is not None and (found_va is None or found_end_va is None or not func):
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
                    found_va = fn_va if found_va is None else found_va
                    found_end_va = fn_end if found_end_va is None else found_end_va
                    found_name = fn_name or found_name
                    symbol_hint = fn_sym or None
                    source_hint = unit.get("source")
                    break
            if symbol_hint is not None:
                break

    # 2. Fall back to progress/<target>-function-quality.csv (unmatched holdouts).
    if found_va is None or found_end_va is None or not func:
        inv_name = (cfg_data.get("inventory") if cfg_data else None) or canonical_target
        csv_path = DECOMP_ROOT.parent / "progress" / f"{inv_name}-function-quality.csv"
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
                        if found_end_va is None and row_size > 0:
                            found_end_va = row_va + row_size
                        if not found_name or found_name.startswith("sub_"):
                            found_name = row_name
                        break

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

    add(src_parent)
    add(DECOMP_ROOT / "include")
    add(DECOMP_ROOT / "src" / target)
    for item in extra:
        add(item)
    return dirs


def _warm_wine(env: dict, no_warm: bool) -> None:
    if no_warm:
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


def _compile_staged_batch(
    batch: list[tuple[str, Path, Path, list[Path]]],
    compiler: str,
    flags: list[str],
    out_dir: Path,
    env: dict,
) -> dict[str, tuple[Path | None, str | None]]:
    """Compile a batch sharing the same include dirs via @batch.rsp + /Fo<dir>\\."""
    cl_path = build.TOOLS_DIR / compiler / "Bin" / "CL.EXE"
    if not cl_path.exists():
        raise FileNotFoundError(f"Compiler not found: {cl_path}")

    out_dir.mkdir(parents=True, exist_ok=True)
    inc_dirs = batch[0][3]
    results: dict[str, tuple[Path | None, str | None]] = {}

    with tempfile.TemporaryDirectory(prefix="vc6-try-") as tmp_dir:
        tmp_path = Path(tmp_dir)
        rsp_path = tmp_path / "batch.rsp"
        tokens = [build._rsp_quote(f) for f in flags]
        for inc in inc_dirs:
            tokens.append(build._rsp_quote(f"/I{build.win_path(inc)}"))
        tokens.append(build._rsp_quote(f"/Fo{build.win_path(out_dir)}\\"))
        for _, staged_src, _, _ in batch:
            tokens.append(build._rsp_quote(build.win_path(staged_src)))
        rsp_path.write_text("\r\n".join(tokens) + "\r\n", encoding="utf-8")

        rc, output = _run_cl_logged(
            ["wine", str(cl_path), f"@{build.win_path(rsp_path)}"],
            DECOMP_ROOT,
            env,
            tmp_path,
            "cl.log",
            timeout=max(90, 15 * len(batch)),
        )

    filtered = "\n".join(build._filter_wine_lines(output))
    for label, _, obj_path, _ in batch:
        if obj_path.is_file():
            results[label] = (obj_path, None)
        else:
            err = filtered or f"CL.EXE exited with {rc}"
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


def _rank_key(res: VariantResult) -> tuple:
    if res.error and res.symbol is None:
        return (2, 10**9, 10**9, 10**9)
    return (
        0 if res.exact else 1,
        abs(res.len_delta),
        res.masked_diffs,
        -(res.first_diff if res.first_diff is not None else len(str(res.orig_len)) + res.orig_len),
    )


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
    work_dir: Path | None = None,
) -> list[VariantResult]:
    """Compile one or more C++ files or source strings in parallel VC6 batches and rank them."""
    if not variants:
        return []
    use_flags = list(flags) if flags is not None else list(DEFAULT_FLAGS)
    extra_incs = list(include_dirs or [])
    orig = load_target_bytes(spec)
    n_jobs = jobs if jobs is not None else min(4, os.cpu_count() or 1)
    env = build.wine_env()
    _warm_wine(env, no_warm)

    owns_tmp = work_dir is None
    tmp_ctx = tempfile.TemporaryDirectory(prefix="try-match-") if owns_tmp else None
    root = Path(tmp_ctx.name) if tmp_ctx is not None else work_dir
    assert root is not None
    src_dir = root / "src"
    obj_dir = root / "obj"
    src_dir.mkdir(parents=True, exist_ok=True)
    obj_dir.mkdir(parents=True, exist_ok=True)

    try:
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
            incs = _default_include_dirs(src_parent, spec.target, extra_incs)
            grouped.setdefault(tuple(incs), []).append((label, staged_src, obj_path, incs))

        batches: list[list[tuple[str, Path, Path, list[Path]]]] = []
        for items in grouped.values():
            for i in range(0, len(items), batch_size):
                batches.append(items[i : i + batch_size])

        compiled: dict[str, tuple[Path | None, str | None]] = {}
        if n_jobs > 1 and len(batches) > 1:
            with ThreadPoolExecutor(max_workers=min(n_jobs, len(batches))) as pool:
                futs = [
                    pool.submit(_compile_staged_batch, b, compiler, use_flags, obj_dir, env)
                    for b in batches
                ]
                for fut in futs:
                    compiled.update(fut.result())
        else:
            for b in batches:
                compiled.update(_compile_staged_batch(b, compiler, use_flags, obj_dir, env))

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

        results.sort(key=_rank_key)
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
    return insns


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


def classify_diff(
    orig_insns: list[Insn],
    comp_insns: list[Insn],
    mask: set[int] | None = None,
) -> dict:
    """Align instruction streams and classify each mismatch hunk."""
    use_mask = mask or set()
    _mask_reloc_pair(orig_insns, comp_insns, use_mask)

    a = [i.masked_text for i in orig_insns]
    b = [i.masked_text for i in comp_insns]
    matcher = difflib.SequenceMatcher(None, a, b, autojunk=False)

    hunks: list[dict] = []
    counts: Counter[str] = Counter()
    slot_map: Counter[tuple[str, str]] = Counter()

    opcodes = matcher.get_opcodes()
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
        o_slice = orig_insns[i1:i2]
        c_slice = comp_insns[j1:j2]
        o_texts = [i.masked_text for i in o_slice]
        c_texts = [i.masked_text for i in c_slice]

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

    return {
        "counts": dict(counts),
        "stack_slot_map": {f"{o} -> {c}": n for (o, c), n in slot_map.most_common()},
        "hunks": hunks,
    }


def format_diff_report(diff_info: dict, max_hunks: int = 20) -> str:
    lines: list[str] = []
    counts = diff_info["counts"]
    if not counts:
        return "Instruction diff: 0 hunks (exact masked match)"
    summary = ", ".join(f"{k}={v}" for k, v in sorted(counts.items()))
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


def emit_facs(
    source: Path | str,
    *,
    compiler: str = DEFAULT_COMPILER,
    flags: list[str] | None = None,
    include_dirs: list[Path] | None = None,
    target: str = "ShineEng",
    symbol_substr: str | None = None,
    no_warm: bool = False,
) -> str:
    """Compile a single C++ source with /FAcs and return the (optionally filtered) .cod listing."""
    cl_path = build.TOOLS_DIR / compiler / "Bin" / "CL.EXE"
    if not cl_path.exists():
        raise FileNotFoundError(f"Compiler not found: {cl_path}")
    use_flags = list(flags) if flags is not None else list(DEFAULT_FLAGS)
    env = build.wine_env()
    _warm_wine(env, no_warm)

    with tempfile.TemporaryDirectory(prefix="vc6-facs-") as tmp_dir:
        tmp_path = Path(tmp_dir)
        if isinstance(source, Path):
            src_path = source.resolve()
            src_parent = src_path.parent
            cod_path = tmp_path / f"{src_path.stem}.cod"
        else:
            src_path = tmp_path / "unit.cpp"
            src_path.write_text(source, encoding="utf-8")
            src_parent = None
            cod_path = tmp_path / "unit.cod"
        obj_path = tmp_path / "unit.obj"

        incs = _default_include_dirs(src_parent, target, list(include_dirs or []))
        cmd = ["wine", str(cl_path), *use_flags, "/FAcs"]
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


def _print_table(results: list[VariantResult], top: int) -> None:
    print(f"{'Rank':>4} {'Status':<7} {'Comp/Orig':>11} {'Delta':>6} {'Diffs':>6} {'First':>7} {'Match%':>7}  Label")
    for idx, r in enumerate(results[:top], 1):
        if r.error and r.symbol is None:
            print(f"{idx:>4} {'ERR':<7} {'-':>11} {'-':>6} {'-':>6} {'-':>7} {'-':>7}  {r.label} ({r.error.splitlines()[0]})")
            continue
        status = "MATCH" if r.exact else "DIFF"
        size_s = f"{r.comp_len}/{r.orig_len}"
        delta_s = f"{r.len_delta:+d}"
        first_s = f"+0x{r.first_diff:x}" if r.first_diff is not None else "-"
        print(f"{idx:>4} {status:<7} {size_s:>11} {delta_s:>6} {r.masked_diffs:>6} {first_s:>7} {r.pct:>6.1f}%  {r.label}")
    if len(results) > top:
        print(f"... ({len(results) - top} more result(s) omitted; pass --top)")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("sources", nargs="+", type=Path, help="One or more .cpp candidate files")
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
    parser.add_argument("-j", "--jobs", type=int, default=min(4, os.cpu_count() or 1), help="Parallel CL.EXE batches")
    parser.add_argument("--batch-size", type=int, default=build.DEFAULT_BATCH_SIZE, help="Max files per batch")
    parser.add_argument("--top", type=int, default=15, help="Rows to show in ranked table")
    parser.add_argument("--no-warm", action="store_true", help="Do not pre-warm wineserver")
    parser.add_argument("--diff", action="store_true", help="Show structured instruction diff for best candidate")
    parser.add_argument("--max-hunks", type=int, default=20, help="Max diff hunks to print")
    parser.add_argument("--facs", nargs="?", const="-", default=None, help="Emit VC6 /FAcs listing ('-' for stdout or path)")
    parser.add_argument("--facs-func", default=None, help="Symbol substring to extract from /FAcs listing")
    parser.add_argument("--json", action="store_true", help="Print results as JSON")
    args = parser.parse_args()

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
            work_dir=Path(tmp_dir),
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
            report = format_diff_report(classify_diff(o_insns, c_insns, mask), max_hunks=args.max_hunks)
            print("\n" + report)

        if args.facs is not None and best is not None:
            src_path = Path(best.source_path)
            filter_sym = args.facs_func if args.facs_func is not None else best.symbol
            cod = emit_facs(
                src_path,
                compiler=args.compiler,
                flags=flags,
                include_dirs=args.includes,
                target=spec.target,
                symbol_substr=filter_sym,
                no_warm=args.no_warm,
            )
            if args.facs == "-":
                print("\n" + cod, end="" if cod.endswith("\n") else "\n")
            else:
                out_path = Path(args.facs)
                out_path.write_text(cod, encoding="utf-8")
                print(f"\nWrote /FAcs listing to {out_path}")

    return 0 if (results and results[0].exact) else 1


if __name__ == "__main__":
    raise SystemExit(main())
