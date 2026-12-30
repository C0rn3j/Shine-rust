#!/usr/bin/env python3
"""Compile decomp C++ units with MSVC 6.0 SP4/SP5 under Wine."""

import argparse
import json
import os
import subprocess
import sys
from pathlib import Path

DECOMP_ROOT = Path(__file__).resolve().parent.parent
TOOLS_DIR = DECOMP_ROOT / "tools"
BUILD_DIR = DECOMP_ROOT / "build"
CONFIG_PATH = DECOMP_ROOT / "config" / "rendogl_symbols.json"
DEFAULT_FLAGS = ["/nologo", "/c", "/O2", "/G5"]


def wine_env() -> dict:
    env = os.environ.copy()
    env["WINEPREFIX"] = str(TOOLS_DIR / "wineprefix")
    env["WINEDEBUG"] = "-all"
    env.pop("DISPLAY", None)
    env.pop("WAYLAND_DISPLAY", None)
    return env


def win_path(path: Path) -> str:
    return "Z:" + str(path.resolve()).replace("/", "\\")


def compile_unit(unit: dict, env: dict, keep_wine: bool = False) -> Path:
    compiler = unit.get("compiler", "msvc6.4")
    cl_path = TOOLS_DIR / compiler / "Bin" / "CL.EXE"
    if not cl_path.exists():
        raise FileNotFoundError(f"Compiler not found: {cl_path}")

    src_path = DECOMP_ROOT / unit["source"]
    obj_path = BUILD_DIR / (Path(unit["source"]).stem + ".obj")
    obj_path.parent.mkdir(parents=True, exist_ok=True)

    flags = list(unit.get("flags", DEFAULT_FLAGS))
    inc_dir = DECOMP_ROOT / "include"
    if inc_dir.is_dir():
        flags.append(f"/I{win_path(inc_dir)}")
    # MSVC 6.0 /Fo must NOT have a colon between /Fo and the path.
    flags.append(f"/Fo{win_path(obj_path)}")
    flags.append(win_path(src_path))

    cmd = ["wine", str(cl_path), *flags]
    print(f"[{compiler}] {unit['source']} -> {obj_path.relative_to(DECOMP_ROOT)}", flush=True)
    res = subprocess.run(
        cmd,
        cwd=DECOMP_ROOT,
        env=env,
        text=True,
        stdin=subprocess.DEVNULL,
        capture_output=True,
        timeout=90,
    )
    # Filter noisy Mesa/DRI lines from headless Wine output.
    for line in (res.stdout + res.stderr).splitlines():
        if line.strip() and not line.startswith(("MESA-EGL:", "pci id for fd")):
            print(f"  {line}")
    if res.returncode != 0:
        raise RuntimeError(f"Compile failed for {unit['source']} (exit {res.returncode})")
    return obj_path


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--config", type=Path, default=CONFIG_PATH)
    parser.add_argument("--unit", help="Compile only the unit matching this stem or source path")
    parser.add_argument("--no-warm", action="store_true", help="Do not pre-warm wineserver")
    args = parser.parse_args()

    cfg = json.loads(args.config.read_text())
    units = cfg.get("units", [])
    if args.unit:
        units = [
            u for u in units
            if args.unit in (u["source"], Path(u["source"]).stem)
        ]
        if not units:
            print(f"No unit matching {args.unit!r}", file=sys.stderr)
            return 1

    env = wine_env()
    if not args.no_warm:
        subprocess.run(
            ["wineserver", "-p"],
            env=env,
            stdin=subprocess.DEVNULL,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            check=False,
        )

    for unit in units:
        compile_unit(unit, env)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
