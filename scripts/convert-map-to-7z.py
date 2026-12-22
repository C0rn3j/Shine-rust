#!/usr/bin/env python3
"""Compress Hired Team: Trial Gold .map files (BotMaps/ and Scripts/) into per-file .7z archives.

Reproducible replacement for Data/BotMaps/*.map and Data/Scripts/*.map used by
ShineNative / ShineWeb:
- Original .map files are left untouched.
- Each `<name>.map` is compressed into `<name>.7z` in the same directory (or mirroring
  the relative structure under --out) using default 7z LZMA2 settings (-mx=5).

Usage:
    python3 scripts/convert-map-to-7z.py [--data ../NMG/HTT/Data] [--out DIR] [--level 5]
"""

import argparse
import os
import shutil
import subprocess
import sys

MAP_SUBDIRS = ("BotMaps", "Scripts")


def compress_map(map_path: str, out_7z: str, level: int) -> int:
    os.makedirs(os.path.dirname(out_7z), exist_ok=True)
    if os.path.exists(out_7z):
        os.remove(out_7z)
    res = subprocess.run(
        ["7z", "a", "-t7z", f"-mx={level}", "-bd", out_7z, map_path],
        capture_output=True,
        text=True,
    )
    if res.returncode != 0:
        raise RuntimeError(
            f"7z failed for {map_path}: {res.stderr.strip() or res.stdout.strip()}"
        )
    return os.path.getsize(out_7z)


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Compress .map files in Data/BotMaps and Data/Scripts to per-file .7z archives."
    )
    parser.add_argument(
        "--data",
        default="../NMG/HTT/Data",
        help="Input Data directory containing BotMaps/ and Scripts/ (default: ../NMG/HTT/Data)",
    )
    parser.add_argument(
        "--out",
        default=None,
        help="Optional output Data directory mirroring BotMaps/ and Scripts/ (default: same as --data)",
    )
    parser.add_argument(
        "--level",
        type=int,
        default=5,
        choices=range(0, 10),
        help="7z compression level 0..9 (default: 5)",
    )
    args = parser.parse_args()

    if not shutil.which("7z"):
        print("error: '7z' command not found on PATH", file=sys.stderr)
        return 1

    data_dir = os.path.abspath(args.data)
    out_dir = os.path.abspath(args.out) if args.out else data_dir

    targets: list[tuple[str, str]] = []
    for sub in MAP_SUBDIRS:
        sub_dir = os.path.join(data_dir, sub)
        if not os.path.isdir(sub_dir):
            continue
        for name in sorted(os.listdir(sub_dir)):
            full = os.path.join(sub_dir, name)
            if os.path.isfile(full) and name.lower().endswith(".map"):
                stem = os.path.splitext(name)[0]
                out_7z = os.path.join(out_dir, sub, f"{stem}.7z")
                targets.append((full, out_7z))

    if not targets:
        print(f"error: no .map files found under {data_dir}/{{{','.join(MAP_SUBDIRS)}}}", file=sys.stderr)
        return 1

    orig_total = 0
    out_total = 0
    for src, dst in targets:
        orig_size = os.path.getsize(src)
        out_size = compress_map(src, dst, args.level)
        orig_total += orig_size
        out_total += out_size
        rel = os.path.relpath(src, data_dir)
        pct = (out_size / orig_size * 100.0) if orig_size else 0.0
        print(f"  {rel}: {orig_size:,} B -> {out_size:,} B ({pct:.1f}%)")

    pct_total = (out_total / orig_total * 100.0) if orig_total else 0.0
    print(
        f"Converted {len(targets)} .map files -> .7z: "
        f"{orig_total:,} B ({orig_total / 1024 / 1024:.2f} MiB) -> "
        f"{out_total:,} B ({out_total / 1024 / 1024:.2f} MiB) "
        f"({pct_total:.1f}%, saved {(orig_total - out_total) / 1024 / 1024:.2f} MiB)"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
