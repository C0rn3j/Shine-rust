#!/usr/bin/env python3
"""Convert Hired Team: Trial Gold .stx (SPCK v1) texture archives into .7z PNG archives.

Reproducible replacement for Data/Textures/*.stx used by ShineNative / ShineWeb:
- Original .stx files are left untouched.
- Every texture is decoded to a self-contained PNG (stored zlib level 0 so 7z LZMA2
  compresses across the raw pixels directly).
- Shared `Palette` entries (Common.stx, interface.stx) are baked into the PNGs and dropped.
- Removes the 3 known unused/duplicate entries:
  * interface2.stx/hired_menu_tc (unused DXT5 copy of interface2/hired_menu)
  * T00.stx/WHITE idx 15 (32x32 RGB24 duplicate; keeps engine-picked 64x64 WHITE.GIF idx 2)
  * T98.stx/flor05d3 idx 0 (indexed PCX duplicate; keeps cleaner 24-bit FLOR05D3.TGA idx 2)
- Fails on any other case-insensitive duplicate entry name.

Usage:
    python3 scripts/convert-stx-to-7z.py [--dir ../NMG/HTT/Data/Textures] [--out DIR] [--level 5]
"""

import argparse
import glob
import os
import shutil
import struct
import subprocess
import sys
import tempfile
import zlib


def png_chunk(tag: bytes, data: bytes) -> bytes:
    body = tag + data
    return (
        struct.pack(">I", len(data))
        + body
        + struct.pack(">I", zlib.crc32(body) & 0xFFFFFFFF)
    )


def write_png(path: str, width: int, height: int, rgba: bytes, with_alpha: bool) -> None:
    raw = bytearray()
    for y in range(height):
        raw.append(0)  # PNG filter type 0 (None)
        row = rgba[y * width * 4 : (y + 1) * width * 4]
        if with_alpha:
            raw.extend(row)
        else:
            for i in range(0, len(row), 4):
                raw.extend(row[i : i + 3])

    color_type = 6 if with_alpha else 2
    ihdr = struct.pack(">IIBBBBB", width, height, 8, color_type, 0, 0, 0)
    with open(path, "wb") as f:
        f.write(b"\x89PNG\r\n\x1a\n")
        f.write(png_chunk(b"IHDR", ihdr))
        f.write(png_chunk(b"IDAT", zlib.compress(bytes(raw), 0)))
        f.write(png_chunk(b"IEND", b""))


def write_indexed_png(path: str, width: int, height: int, palette_rgba: bytes, indices: bytes) -> None:
    """Write an 8-bit indexed PNG (color type 3) preserving all 256 palette entries and optional tRNS."""
    plte = bytearray(256 * 3)
    trns = bytearray(256)
    last_non_opaque = -1
    for i in range(256):
        plte[i * 3 : i * 3 + 3] = palette_rgba[i * 4 : i * 4 + 3]
        a = palette_rgba[i * 4 + 3]
        trns[i] = a
        if a != 255:
            last_non_opaque = i

    raw = bytearray()
    for y in range(height):
        raw.append(0)  # PNG filter type 0 (None)
        raw.extend(indices[y * width : (y + 1) * width])

    ihdr = struct.pack(">IIBBBBB", width, height, 8, 3, 0, 0, 0)
    with open(path, "wb") as f:
        f.write(b"\x89PNG\r\n\x1a\n")
        f.write(png_chunk(b"IHDR", ihdr))
        f.write(png_chunk(b"PLTE", bytes(plte)))
        if last_non_opaque >= 0:
            f.write(png_chunk(b"tRNS", bytes(trns[: last_non_opaque + 1])))
        f.write(png_chunk(b"IDAT", zlib.compress(bytes(raw), 0)))
        f.write(png_chunk(b"IEND", b""))


def convert_archive(stx_path: str, out_dir: str, level: int, tmp_root: str) -> tuple[int, int]:
    base = os.path.basename(stx_path)
    stem = os.path.splitext(base)[0]
    data = open(stx_path, "rb").read()
    if len(data) < 20 or data[:4] != b"SPCK":
        raise RuntimeError(f"{base}: not an SPCK archive")
    version, _field8, count, head = struct.unpack_from("<IIII", data, 4)
    if version != 1:
        raise RuntimeError(f"{base}: unsupported SPCK version {version}")

    shared_pal = None
    entries = []
    off = head
    for idx in range(count):
        rec = data[off : off + 88]
        name = rec[:64].split(b"\x00", 1)[0].decode("ascii", errors="replace")
        sz, foff, nxt, _prv, _meta, comp = struct.unpack_from("<IIiiII", rec, 64)
        if comp != 0:
            raise RuntimeError(f"{base}/{name}: unsupported compression {comp}")
        payload = data[foff : foff + sz]
        if name.lower() == "palette":
            shared_pal = payload
        else:
            entries.append((idx, name, payload))
        off = nxt

    folder = os.path.join(tmp_root, stem)
    os.makedirs(folder, exist_ok=True)
    seen: set[str] = set()
    png_count = 0

    for idx, name, p in entries:
        if base.lower() == "interface2.stx" and name.lower() == "hired_menu_tc":
            continue
        if base.lower() == "t00.stx" and name.lower() == "white" and idx == 15:
            continue
        if base.lower() == "t98.stx" and name.lower() == "flor05d3" and idx == 0:
            continue

        key = name.lower()
        if key in seen:
            raise RuntimeError(f"{base}: unexpected duplicate entry '{name}' at index {idx}")
        seen.add(key)

        w, h, start = struct.unpack_from("<III", p, 0x20)
        fmt = struct.unpack_from("<I", p, 0x4C)[0]
        flags = struct.unpack_from("<I", p, 0x54)[0]
        if fmt == 0:
            if flags & 1:
                pal = p[start : start + 1024]
                idxs = p[start + 1024 : start + 1024 + w * h]
            else:
                if shared_pal is None or len(shared_pal) < 1024:
                    raise RuntimeError(f"{base}/{name}: missing shared Palette")
                pal = shared_pal
                idxs = p[start : start + w * h]
            write_indexed_png(os.path.join(folder, f"{name}.png"), w, h, pal, idxs)
            png_count += 1
            continue
        elif fmt == 2:
            rgba = bytearray(w * h * 4)
            rgb = p[start : start + w * h * 3]
            for i in range(w * h):
                rgba[i * 4 : i * 4 + 3] = rgb[i * 3 : i * 3 + 3]
                rgba[i * 4 + 3] = 255
        elif fmt == 3:
            rgba = bytearray(w * h * 4)
            rgba[:] = p[start : start + w * h * 4]
        else:
            raise RuntimeError(f"{base}/{name}: unsupported texture format {fmt}")

        has_alpha = any(rgba[i] != 255 for i in range(3, len(rgba), 4))
        write_png(os.path.join(folder, f"{name}.png"), w, h, rgba, has_alpha)
        png_count += 1

    out_7z = os.path.join(out_dir, f"{stem}.7z")
    if os.path.exists(out_7z):
        os.remove(out_7z)
    res = subprocess.run(
        ["7z", "a", "-t7z", f"-mx={level}", "-bd", out_7z, "."],
        cwd=folder,
        capture_output=True,
        text=True,
    )
    if res.returncode != 0:
        raise RuntimeError(f"7z failed for {stem}: {res.stderr.strip() or res.stdout.strip()}")
    shutil.rmtree(folder, ignore_errors=True)
    return png_count, os.path.getsize(out_7z)


def main() -> int:
    parser = argparse.ArgumentParser(description="Convert .stx texture archives to .7z PNG archives.")
    parser.add_argument(
        "--dir",
        default="../NMG/HTT/Data/Textures",
        help="Input directory containing .stx files (default: ../NMG/HTT/Data/Textures)",
    )
    parser.add_argument(
        "--out",
        default=None,
        help="Output directory for .7z files (default: same as --dir)",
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

    src_dir = os.path.abspath(args.dir)
    out_dir = os.path.abspath(args.out) if args.out else src_dir
    os.makedirs(out_dir, exist_ok=True)

    stx_files = sorted(glob.glob(os.path.join(src_dir, "*.stx")))
    if not stx_files:
        print(f"error: no .stx files found in {src_dir}", file=sys.stderr)
        return 1

    total_pngs = 0
    total_bytes = 0
    tmp_root = tempfile.mkdtemp(prefix="htt_stx_to_7z_")
    try:
        for path in stx_files:
            count, size = convert_archive(path, out_dir, args.level, tmp_root)
            total_pngs += count
            total_bytes += size
    finally:
        shutil.rmtree(tmp_root, ignore_errors=True)

    print(
        f"Converted {len(stx_files)} .stx archives -> {total_pngs} PNGs "
        f"({total_bytes:,} B / {total_bytes / 1024 / 1024:.2f} MiB) in {out_dir}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
