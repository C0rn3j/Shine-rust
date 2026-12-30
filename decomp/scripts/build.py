#!/usr/bin/env python3
"""Compile decomp C++ units with MSVC 6.0 SP4/SP5 under Wine."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import os
import re
import subprocess
import sys
import tempfile
import threading
from pathlib import Path

DECOMP_ROOT = Path(__file__).resolve().parent.parent
TOOLS_DIR = DECOMP_ROOT / "tools"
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
DEFAULT_FLAGS = ["/nologo", "/c", "/O2", "/G5"]
DEFAULT_ASM_FLAGS = ["/nologo", "/c", "/coff", "/Cx"]
DEFAULT_BATCH_SIZE = 32
_INCLUDE_RE = re.compile(r'^\s*#\s*include\s*"([^"]+)"', re.MULTILINE)
_ASM_INCLUDE_RE = re.compile(r'^\s*include\s+([^\s;]+)', re.IGNORECASE | re.MULTILINE)
_STAMP_LOCK = threading.Lock()


def is_asm_unit(unit: dict) -> bool:
    return Path(unit["source"]).suffix.lower() == ".asm"


def default_flags_for(unit: dict) -> list[str]:
    return DEFAULT_ASM_FLAGS if is_asm_unit(unit) else DEFAULT_FLAGS


def set_build_dir(path: Path | None) -> Path:
    global BUILD_DIR
    if path is not None:
        BUILD_DIR = path.resolve()
    return BUILD_DIR


def _display_path(path: Path) -> str:
    try:
        return str(path.relative_to(DECOMP_ROOT))
    except ValueError:
        return str(path)


def obj_path_for(unit: dict, build_dir: Path | None = None) -> Path:
    src = Path(unit["source"])
    rel = src.relative_to("src") if src.parts and src.parts[0] == "src" else src
    base = build_dir if build_dir is not None else BUILD_DIR
    return base / rel.with_suffix(".obj")


def stamp_path_for(obj_path: Path) -> Path:
    return obj_path.with_suffix(obj_path.suffix + ".stamp.json")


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


def wine_env() -> dict:
    env = os.environ.copy()
    env["WINEPREFIX"] = str(TOOLS_DIR / "wineprefix")
    env["WINEDEBUG"] = "-all"
    env.pop("DISPLAY", None)
    env.pop("WAYLAND_DISPLAY", None)
    return env


def win_path(path: Path) -> str:
    return "Z:" + str(path.resolve()).replace("/", "\\")


def _rsp_quote(token: str) -> str:
    if any(ch in token for ch in (" ", "\t")):
        return f'"{token}"'
    return token


def _parse_includes(path: Path, cache: dict) -> list[str]:
    resolved = path.resolve()
    key = ("raw", resolved)
    if key in cache:
        return cache[key]
    try:
        text = resolved.read_text(encoding="utf-8", errors="ignore")
    except OSError:
        includes: list[str] = []
    else:
        if resolved.suffix.lower() in (".asm", ".inc"):
            includes = [m.strip('"<>') for m in _ASM_INCLUDE_RE.findall(text)]
        else:
            includes = _INCLUDE_RE.findall(text)
    cache[key] = includes
    return includes


def _collect_local_includes(src_path: Path, inc_dir: Path, cache: dict) -> list[Path]:
    root = src_path.resolve()
    key = ("deps", root, inc_dir.resolve())
    if key in cache:
        return cache[key]
    seen: set[Path] = set()
    stack = [root]
    while stack:
        cur = stack.pop()
        if cur in seen or not cur.is_file():
            continue
        seen.add(cur)
        for inc in _parse_includes(cur, cache):
            inc_rel = inc.replace("\\", "/")
            for base in (cur.parent, inc_dir):
                candidate = (base / inc_rel).resolve()
                if candidate.is_file():
                    if candidate not in seen:
                        stack.append(candidate)
                    break
    deps = sorted(seen)
    cache[key] = deps
    return deps


def _unit_fingerprint(unit: dict, inc_dir: Path, cache: dict) -> dict:
    src_path = DECOMP_ROOT / unit["source"]
    compiler = unit.get("compiler", "msvc6.4")
    flags = list(unit.get("flags", default_flags_for(unit)))
    deps = _collect_local_includes(src_path, inc_dir, cache)
    files: list[list[object]] = []
    for dep in deps:
        st = dep.stat()
        files.append([str(dep), st.st_mtime_ns, st.st_size])
    return {
        "compiler": compiler,
        "flags": flags,
        "files": files,
    }


def _is_up_to_date(unit: dict, inc_dir: Path, cache: dict) -> bool:
    src_path = DECOMP_ROOT / unit["source"]
    if not src_path.is_file():
        return False
    obj_path = obj_path_for(unit)
    stamp_path = stamp_path_for(obj_path)
    if not obj_path.is_file() or not stamp_path.is_file():
        return False
    try:
        stored = json.loads(stamp_path.read_text(encoding="utf-8"))
        return stored == _unit_fingerprint(unit, inc_dir, cache)
    except (OSError, ValueError, TypeError):
        return False


def _write_stamp(unit: dict, inc_dir: Path, cache: dict) -> None:
    obj_path = obj_path_for(unit)
    stamp_path = stamp_path_for(obj_path)
    payload = _unit_fingerprint(unit, inc_dir, cache)
    stamp_path.write_text(json.dumps(payload, separators=(",", ":")) + "\n", encoding="utf-8")


def _filter_wine_lines(output: str) -> list[str]:
    return [
        line
        for line in output.splitlines()
        if line.strip() and not line.startswith(("MESA-EGL:", "pci id for fd"))
    ]


def compile_unit(unit: dict, env: dict, keep_wine: bool = False) -> Path:
    compiler = unit.get("compiler", "msvc6.4")
    asm = is_asm_unit(unit)
    bin_dir = TOOLS_DIR / compiler / "Bin"
    if asm:
        tool_path = bin_dir / "ml.exe"
        if not tool_path.exists():
            tool_path = bin_dir / "ML.EXE"
        if not tool_path.exists():
            raise FileNotFoundError(f"Assembler not found: {bin_dir / 'ml.exe'}")
        log_name = "ml.log"
        tmp_prefix = "vc6-asm-"
    else:
        tool_path = bin_dir / "CL.EXE"
        if not tool_path.exists():
            raise FileNotFoundError(f"Compiler not found: {tool_path}")
        log_name = "cl.log"
        tmp_prefix = "vc6-unit-"

    src_path = DECOMP_ROOT / unit["source"]
    obj_path = obj_path_for(unit)
    obj_path.parent.mkdir(parents=True, exist_ok=True)

    flags = list(unit.get("flags", default_flags_for(unit)))
    inc_dir = DECOMP_ROOT / "include"
    if inc_dir.is_dir():
        flags.append(f"/I{win_path(inc_dir)}")
    # MSVC 6.0 /Fo must NOT have a colon between /Fo and the path.
    flags.append(f"/Fo{win_path(obj_path)}")
    flags.append(win_path(src_path))

    cmd = ["wine", str(tool_path), *flags]
    print(f"[{compiler}] {unit['source']} -> {_display_path(obj_path)}", flush=True)
    with tempfile.TemporaryDirectory(prefix=tmp_prefix) as tmp_dir:
        tmp_path = Path(tmp_dir)
        log_path = tmp_path / log_name
        unit_env = env.copy()
        win_tmp = win_path(tmp_path)
        unit_env["TMP"] = win_tmp
        unit_env["TEMP"] = win_tmp
        # Redirect to a regular file so background winedevice.exe cannot keep a pipe open.
        with log_path.open("w", encoding="utf-8", errors="replace") as log_file:
            res = subprocess.run(
                cmd,
                cwd=DECOMP_ROOT,
                env=unit_env,
                stdin=subprocess.DEVNULL,
                stdout=log_file,
                stderr=subprocess.STDOUT,
                timeout=90,
            )
        output = log_path.read_text(encoding="utf-8", errors="replace")
    for line in _filter_wine_lines(output):
        print(f"  {line}")
    if res.returncode != 0:
        raise RuntimeError(f"Compile failed for {unit['source']} (exit {res.returncode})")
    with _STAMP_LOCK:
        _write_stamp(unit, inc_dir, {})
    return obj_path


def group_units_for_batch(units: list[dict], batch_size: int = DEFAULT_BATCH_SIZE) -> list[list[dict]]:
    if batch_size < 1:
        raise ValueError(f"batch_size must be >= 1, got {batch_size}")
    grouped: dict[tuple[str, tuple[str, ...], Path], list[dict]] = {}
    singles: list[list[dict]] = []
    for unit in units:
        src_path = DECOMP_ROOT / unit["source"]
        obj_path = obj_path_for(unit)
        if is_asm_unit(unit) or obj_path.stem != src_path.stem:
            singles.append([unit])
            continue
        key = (
            unit.get("compiler", "msvc6.4"),
            tuple(unit.get("flags", DEFAULT_FLAGS)),
            obj_path.parent,
        )
        grouped.setdefault(key, []).append(unit)
    batches: list[list[dict]] = []
    for items in grouped.values():
        for i in range(0, len(items), batch_size):
            batches.append(items[i : i + batch_size])
    batches.extend(singles)
    return batches


def compile_batch(units: list[dict], env: dict, batch_size: int = DEFAULT_BATCH_SIZE) -> list[Path]:
    if not units:
        return []
    if len(units) == 1:
        return [compile_unit(units[0], env)]

    inc_dir = DECOMP_ROOT / "include"
    out_paths: list[Path] = []
    for chunk in group_units_for_batch(units, batch_size):
        if len(chunk) == 1:
            out_paths.append(compile_unit(chunk[0], env))
            continue
        compiler = chunk[0].get("compiler", "msvc6.4")
        cl_path = TOOLS_DIR / compiler / "Bin" / "CL.EXE"
        if not cl_path.exists():
            raise FileNotFoundError(f"Compiler not found: {cl_path}")
        flags = list(chunk[0].get("flags", DEFAULT_FLAGS))
        obj_paths = [obj_path_for(u) for u in chunk]
        obj_dir = obj_paths[0].parent
        obj_dir.mkdir(parents=True, exist_ok=True)
        for u, op in zip(chunk, obj_paths):
            if op.parent != obj_dir or op.stem != (DECOMP_ROOT / u["source"]).stem:
                raise ValueError(f"Incompatible batch unit: {u['source']}")

        with tempfile.TemporaryDirectory(prefix="vc6-batch-") as tmp_dir:
            tmp_path = Path(tmp_dir)
            rsp_path = tmp_path / "batch.rsp"
            tokens = [_rsp_quote(f) for f in flags]
            if inc_dir.is_dir():
                tokens.append(_rsp_quote(f"/I{win_path(inc_dir)}"))
            # Trailing backslash is mandatory for VC6 /Fo directory mode.
            tokens.append(_rsp_quote(f"/Fo{win_path(obj_dir)}\\"))
            for u in chunk:
                tokens.append(_rsp_quote(win_path(DECOMP_ROOT / u["source"])))
            rsp_path.write_text("\r\n".join(tokens) + "\r\n", encoding="utf-8")

            batch_env = env.copy()
            win_tmp = win_path(tmp_path)
            batch_env["TMP"] = win_tmp
            batch_env["TEMP"] = win_tmp
            log_path = tmp_path / "cl.log"
            rel_dir = _display_path(obj_dir)
            print(f"[{compiler}] batch({len(chunk)}) -> {rel_dir}/", flush=True)
            # Redirect to a regular file so background winedevice.exe cannot keep a pipe open.
            with log_path.open("w", encoding="utf-8", errors="replace") as log_file:
                res = subprocess.run(
                    ["wine", str(cl_path), f"@{win_path(rsp_path)}"],
                    cwd=DECOMP_ROOT,
                    env=batch_env,
                    stdin=subprocess.DEVNULL,
                    stdout=log_file,
                    stderr=subprocess.STDOUT,
                    timeout=max(90, 15 * len(chunk)),
                )
            output = log_path.read_text(encoding="utf-8", errors="replace")

        filtered = _filter_wine_lines(output)
        for line in filtered:
            print(f"  {line}", flush=True)
        if res.returncode != 0:
            raise RuntimeError(
                f"Batch compile failed ({len(chunk)} units -> {obj_dir}, exit {res.returncode})"
            )
        missing = [str(p) for p in obj_paths if not p.is_file()]
        if missing:
            raise RuntimeError(f"Batch compile missing expected objects: {', '.join(missing)}")
        cache: dict = {}
        with _STAMP_LOCK:
            for u in chunk:
                _write_stamp(u, inc_dir, cache)
        out_paths.extend(obj_paths)
    return out_paths


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--config", type=Path, default=None)
    parser.add_argument(
        "--target",
        help="Target to compile (RendOGL, ShineEng, RendD3D8, ShineMap_v50, ShineMap_v51, or all; default: all)",
    )
    parser.add_argument("--unit", help="Compile only the unit matching this stem or source path")
    parser.add_argument("--no-warm", action="store_true", help="Do not pre-warm wineserver")
    parser.add_argument(
        "--force", "-f", action="store_true", help="Rebuild even if .obj is up to date"
    )
    parser.add_argument(
        "--jobs",
        "-j",
        type=int,
        default=min(4, os.cpu_count() or 1),
        help="Parallel batched CL.EXE workers (default: min(4, CPUs))",
    )
    parser.add_argument(
        "--batch-size",
        type=int,
        default=DEFAULT_BATCH_SIZE,
        help=f"Maximum .cpp files per CL.EXE invocation (default: {DEFAULT_BATCH_SIZE})",
    )
    parser.add_argument(
        "--build-dir",
        type=Path,
        default=None,
        help="Output directory for compiled .obj files (default: $DECOMP_BUILD_DIR or decomp/build)",
    )
    args = parser.parse_args()
    set_build_dir(args.build_dir)
    if args.jobs < 1:
        parser.error("--jobs must be >= 1")
    if args.batch_size < 1:
        parser.error("--batch-size must be >= 1")

    try:
        config_paths = resolve_configs(args.config, args.target)
    except ValueError as exc:
        print(str(exc), file=sys.stderr)
        return 1

    units: list[dict] = []
    for cfg_path in config_paths:
        cfg = json.loads(cfg_path.read_text(encoding="utf-8"))
        units.extend(cfg.get("units", []))
    if args.unit:
        units = [
            u for u in units
            if args.unit in (u["source"], Path(u["source"]).stem)
        ]
        if not units:
            print(f"No unit matching {args.unit!r}", file=sys.stderr)
            return 1

    inc_dir = DECOMP_ROOT / "include"
    if args.force:
        stale = list(units)
        skipped = 0
    else:
        cache: dict = {}
        stale = [u for u in units if not _is_up_to_date(u, inc_dir, cache)]
        skipped = len(units) - len(stale)

    if not stale:
        print(f"Up to date: {len(units)}/{len(units)} units (0 rebuilt)", flush=True)
        return 0

    env = wine_env()
    if not args.no_warm:
        subprocess.run(
            ["wineserver", "-p", "10"],
            env=env,
            stdin=subprocess.DEVNULL,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            start_new_session=True,
            check=False,
        )

    batches = group_units_for_batch(stale, args.batch_size)
    if args.jobs > 1 and len(batches) > 1:
        workers = min(args.jobs, len(batches))
        with ThreadPoolExecutor(max_workers=workers) as pool:
            futures = [pool.submit(compile_batch, chunk, env, args.batch_size) for chunk in batches]
            for fut in futures:
                fut.result()
    else:
        for chunk in batches:
            compile_batch(chunk, env, args.batch_size)

    if skipped:
        print(f"Rebuilt {len(stale)} units ({skipped} skipped, up to date)", flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
