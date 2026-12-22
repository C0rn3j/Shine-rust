#!/usr/bin/env python3
"""Convert Hired Team: Trial Gold .avi (Cinepak + PCM) movies into AV1 + Opus .webm files.

Reproducible replacement for Data/Video/*.avi used by ShineNative / ShineWeb:
- Original .avi files are left untouched.
- Uses SVT-AV1 (libsvtav1) CRF 14 / preset 4 + Opus 128 kbps for visually transparent
  playback while cutting file size by ~60-65% vs the raw Cinepak + PCM originals.

Usage:
    python3 scripts/convert-avi-to-webm.py [--dir ../NMG/HTT/Data/Video] [--out DIR]
        [--crf 14] [--preset 4] [--audio-bitrate 128k]
"""

import argparse
import glob
import os
import shutil
import subprocess
import sys


def convert_video(
    avi_path: str,
    out_dir: str,
    crf: int,
    preset: int,
    audio_bitrate: str,
) -> tuple[int, int]:
    base = os.path.basename(avi_path)
    stem = os.path.splitext(base)[0]
    out_path = os.path.join(out_dir, f"{stem}.webm")

    cmd = [
        "ffmpeg",
        "-y",
        "-hide_banner",
        "-loglevel",
        "error",
        "-i",
        avi_path,
        "-c:v",
        "libsvtav1",
        "-crf",
        str(crf),
        "-preset",
        str(preset),
        "-pix_fmt",
        "yuv420p",
        "-c:a",
        "libopus",
        "-b:a",
        audio_bitrate,
        out_path,
    ]
    subprocess.run(cmd, check=True)
    return os.path.getsize(avi_path), os.path.getsize(out_path)


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Convert .avi game videos to AV1 + Opus .webm files."
    )
    parser.add_argument(
        "--dir",
        default="../NMG/HTT/Data/Video",
        help="Input directory containing .avi files (default: %(default)s)",
    )
    parser.add_argument(
        "--out",
        default=None,
        help="Output directory for .webm files (default: same as --dir)",
    )
    parser.add_argument(
        "--crf",
        type=int,
        default=14,
        help="SVT-AV1 CRF value, lower is higher quality (default: %(default)s)",
    )
    parser.add_argument(
        "--preset",
        type=int,
        default=4,
        help="SVT-AV1 speed/quality preset, lower is slower/better (default: %(default)s)",
    )
    parser.add_argument(
        "--audio-bitrate",
        default="128k",
        help="Opus audio bitrate (default: %(default)s)",
    )
    args = parser.parse_args()

    if shutil.which("ffmpeg") is None:
        print("Error: ffmpeg not found on PATH.", file=sys.stderr)
        return 1

    in_dir = os.path.abspath(args.dir)
    out_dir = os.path.abspath(args.out) if args.out else in_dir
    if not os.path.isdir(in_dir):
        print(f"Error: input directory does not exist: {in_dir}", file=sys.stderr)
        return 1
    os.makedirs(out_dir, exist_ok=True)

    avi_files = sorted(
        p for p in glob.glob(os.path.join(in_dir, "*")) if p.lower().endswith(".avi")
    )
    if not avi_files:
        print(f"Error: no .avi files found in {in_dir}", file=sys.stderr)
        return 1

    total_orig = 0
    total_new = 0
    for avi_path in avi_files:
        name = os.path.basename(avi_path)
        orig_sz, new_sz = convert_video(
            avi_path, out_dir, args.crf, args.preset, args.audio_bitrate
        )
        total_orig += orig_sz
        total_new += new_sz
        pct = (new_sz * 100.0 / orig_sz) if orig_sz else 0.0
        print(
            f"{name}: {orig_sz / (1024 * 1024):.2f} MiB -> "
            f"{new_sz / (1024 * 1024):.2f} MiB ({pct:.1f}%)"
        )

    total_pct = (total_new * 100.0 / total_orig) if total_orig else 0.0
    print(
        f"Total ({len(avi_files)} files): "
        f"{total_orig / (1024 * 1024):.2f} MiB -> "
        f"{total_new / (1024 * 1024):.2f} MiB ({total_pct:.1f}%)"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
