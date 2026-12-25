#!/usr/bin/env python3
"""Stage Hired Team custom maps for ShineWeb under an isolated /CustomMaps tree.

- Never modifies the source custom-maps directory or the OG Data/ directory.
- Skips non-playable folders without Data/Maps/*.slv (e.g. ht_dm1-source-only).
- Converts Textures/*.stx -> <stem>.7z (lossless PNGs, cached by source SHA-256).
- Skips loose files in Textures/<subdir>/ when <subdir>.stx in the same pack
  already contains that texture entry stem.
- Converts BotMaps/*.map and Scripts/*.map -> <stem>.7z (cached by source SHA-256).
- Copies Overrides/Data/ verbatim inside its owning pack (never deduplicated).
- Deduplicates identical Data/<rel> files shared by >=2 packs into _shared/Data/<rel>;
  conflicting paths with different SHA-256 stay isolated inside their own packs.
"""

from __future__ import annotations

import argparse
import collections
import hashlib
import os
import shutil
import struct
import subprocess
import sys
import tempfile
import zlib


def sha256_file(path: str) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        while chunk := f.read(1024 * 1024):
            h.update(chunk)
    return h.hexdigest()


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
        raw.append(0)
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
        raw.append(0)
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


def parse_stx_entries(stx_path: str) -> tuple[bytes | None, list[tuple[int, str, bytes]]]:
    base = os.path.basename(stx_path)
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
    return shared_pal, entries


def convert_stx_to_7z(stx_path: str, out_7z: str, level: int, tmp_root: str) -> set[str]:
    base = os.path.basename(stx_path)
    shared_pal, entries = parse_stx_entries(stx_path)
    folder = tempfile.mkdtemp(prefix="stx_", dir=tmp_root)
    seen: set[str] = set()
    try:
        for idx, name, p in entries:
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

        os.makedirs(os.path.dirname(out_7z), exist_ok=True)
        if os.path.exists(out_7z):
            os.remove(out_7z)
        res = subprocess.run(
            ["7z", "a", "-t7z", f"-mx={level}", "-bd", out_7z, "."],
            cwd=folder,
            capture_output=True,
            text=True,
        )
        if res.returncode != 0:
            raise RuntimeError(f"7z failed for {base}: {res.stderr.strip() or res.stdout.strip()}")
    finally:
        shutil.rmtree(folder, ignore_errors=True)
    return seen


def convert_map_to_7z(map_path: str, out_7z: str, level: int) -> None:
    os.makedirs(os.path.dirname(out_7z), exist_ok=True)
    if os.path.exists(out_7z):
        os.remove(out_7z)
    res = subprocess.run(
        ["7z", "a", "-t7z", f"-mx={level}", "-bd", out_7z, map_path],
        capture_output=True,
        text=True,
    )
    if res.returncode != 0:
        raise RuntimeError(f"7z failed for {map_path}: {res.stderr.strip() or res.stdout.strip()}")


def find_child_dir_ci(parent: str, name: str) -> str | None:
    if not os.path.isdir(parent):
        return None
    direct = os.path.join(parent, name)
    if os.path.isdir(direct):
        return direct
    low = name.lower()
    for entry in os.listdir(parent):
        full = os.path.join(parent, entry)
        if entry.lower() == low and os.path.isdir(full):
            return full
    return None


def is_playable_pack(pack_dir: str) -> bool:
    data_dir = find_child_dir_ci(pack_dir, "Data")
    maps_dir = find_child_dir_ci(data_dir, "Maps") if data_dir else None
    if not maps_dir:
        return False
    return any(
        fn.lower().endswith(".slv") and os.path.isfile(os.path.join(maps_dir, fn))
        for fn in os.listdir(maps_dir)
    )


def remove_empty_dirs(root: str) -> None:
    for dp, dirs, files in os.walk(root, topdown=False):
        if dp == root:
            continue
        if not dirs and not files:
            try:
                os.rmdir(dp)
            except OSError:
                pass


def main() -> int:
    parser = argparse.ArgumentParser(description="Stage custom maps cleanly for ShineWeb.")
    parser.add_argument("--src", required=True, help="Source custom-maps directory")
    parser.add_argument("--out", required=True, help="Destination staging directory")
    parser.add_argument("--cache", default=None, help="Optional SHA-256 conversion cache directory")
    parser.add_argument("--level", type=int, default=5, choices=range(0, 10), help="7z compression level")
    args = parser.parse_args()

    if not shutil.which("7z"):
        print("error: '7z' command not found on PATH", file=sys.stderr)
        return 1

    src_root = os.path.abspath(args.src)
    out_root = os.path.abspath(args.out)
    cache_root = os.path.abspath(args.cache) if args.cache else None
    if not os.path.isdir(src_root):
        print(f"error: source directory not found: {src_root}", file=sys.stderr)
        return 1

    if os.path.exists(out_root):
        shutil.rmtree(out_root)
    os.makedirs(out_root, exist_ok=True)
    if cache_root:
        os.makedirs(os.path.join(cache_root, "stx"), exist_ok=True)
        os.makedirs(os.path.join(cache_root, "map"), exist_ok=True)

    raw_bytes = 0
    cache_hits = 0
    cache_misses = 0
    stx_converted = 0
    maps_converted = 0
    loose_skipped = 0
    pack_names: list[str] = []

    with tempfile.TemporaryDirectory(prefix="shine_custom_stage_") as tmp_root:
        for entry in sorted(os.listdir(src_root), key=str.lower):
            if entry.startswith(".") or entry.lower() == "_shared":
                continue
            pack_src = os.path.join(src_root, entry)
            if not os.path.isdir(pack_src) or not is_playable_pack(pack_src):
                continue
            pack_names.append(entry)
            pack_dst = os.path.join(out_root, entry)
            os.makedirs(pack_dst, exist_ok=True)

            # Copy preview.png if present.
            for fn in os.listdir(pack_src):
                fp = os.path.join(pack_src, fn)
                if fn.lower() == "preview.png" and os.path.isfile(fp):
                    shutil.copy2(fp, os.path.join(pack_dst, "preview.png"))
                    raw_bytes += os.path.getsize(fp)
                    break

            data_src = find_child_dir_ci(pack_src, "Data")
            data_dst = os.path.join(pack_dst, "Data")
            os.makedirs(data_dst, exist_ok=True)

            # Pass 1: convert top-level Textures/*.stx and record contained entry stems.
            stx_entry_map: dict[str, set[str]] = {}
            textures_src = find_child_dir_ci(data_src, "Textures") if data_src else None
            if textures_src:
                tex_rel_dir = os.path.relpath(textures_src, data_src)
                tex_dst_dir = os.path.join(data_dst, tex_rel_dir)
                os.makedirs(tex_dst_dir, exist_ok=True)
                for fn in sorted(os.listdir(textures_src)):
                    fp = os.path.join(textures_src, fn)
                    if not os.path.isfile(fp) or not fn.lower().endswith(".stx"):
                        continue
                    raw_bytes += os.path.getsize(fp)
                    stem = os.path.splitext(fn)[0]
                    out_7z = os.path.join(tex_dst_dir, f"{stem}.7z")
                    digest = sha256_file(fp)
                    # Record entry stems so redundant loose TGAs can be skipped.
                    _, entries = parse_stx_entries(fp)
                    stx_entry_map[stem.lower()] = {name.lower() for _, name, _ in entries}
                    if cache_root:
                        cached = os.path.join(cache_root, "stx", f"{digest}-mx{args.level}.7z")
                        if os.path.isfile(cached):
                            shutil.copy2(cached, out_7z)
                            cache_hits += 1
                            stx_converted += 1
                            continue
                        convert_stx_to_7z(fp, cached, args.level, tmp_root)
                        shutil.copy2(cached, out_7z)
                        cache_misses += 1
                    else:
                        convert_stx_to_7z(fp, out_7z, args.level, tmp_root)
                        cache_misses += 1
                    stx_converted += 1

            # Pass 2: copy remaining Data/ files (converting BotMaps/*.map and Scripts/*.map -> .7z).
            if data_src:
                for dp, dirs, files in os.walk(data_src):
                    dirs.sort()
                    rel_dir = os.path.relpath(dp, data_src)
                    parts = [] if rel_dir == "." else rel_dir.replace("\\", "/").split("/")
                    parts_low = [p.lower() for p in parts]
                    for fn in sorted(files):
                        src_fp = os.path.join(dp, fn)
                        fn_low = fn.lower()
                        # Already processed top-level Textures/*.stx.
                        if parts_low == ["textures"] and fn_low.endswith(".stx"):
                            continue
                        # Skip loose texture files already present inside <subdir>.stx.
                        if len(parts_low) == 2 and parts_low[0] == "textures":
                            stx_stem = parts_low[1]
                            entry_stem = os.path.splitext(fn)[0].lower()
                            if stx_stem in stx_entry_map and entry_stem in stx_entry_map[stx_stem]:
                                loose_skipped += 1
                                raw_bytes += os.path.getsize(src_fp)
                                continue
                        raw_bytes += os.path.getsize(src_fp)
                        dst_dir = os.path.join(data_dst, rel_dir) if rel_dir != "." else data_dst
                        os.makedirs(dst_dir, exist_ok=True)
                        # Compress BotMaps/*.map and Scripts/*.map to .7z.
                        if len(parts_low) == 1 and parts_low[0] in ("botmaps", "scripts") and fn_low.endswith(".map"):
                            stem = os.path.splitext(fn)[0]
                            out_7z = os.path.join(dst_dir, f"{stem}.7z")
                            digest = sha256_file(src_fp)
                            if cache_root:
                                cached = os.path.join(cache_root, "map", f"{digest}-mx{args.level}.7z")
                                if os.path.isfile(cached):
                                    shutil.copy2(cached, out_7z)
                                    cache_hits += 1
                                    maps_converted += 1
                                    continue
                                convert_map_to_7z(src_fp, cached, args.level)
                                shutil.copy2(cached, out_7z)
                                cache_misses += 1
                            else:
                                convert_map_to_7z(src_fp, out_7z, args.level)
                                cache_misses += 1
                            maps_converted += 1
                        else:
                            shutil.copy2(src_fp, os.path.join(dst_dir, fn))

            # Copy Overrides/Data/ verbatim (never deduplicated across packs).
            ovr_src = find_child_dir_ci(pack_src, "Overrides")
            ovr_data_src = find_child_dir_ci(ovr_src, "Data") if ovr_src else None
            if ovr_data_src:
                ovr_data_dst = os.path.join(pack_dst, "Overrides", "Data")
                shutil.copytree(ovr_data_src, ovr_data_dst, dirs_exist_ok=True)
                for dp, _, files in os.walk(ovr_data_src):
                    for fn in files:
                        raw_bytes += os.path.getsize(os.path.join(dp, fn))

    # Cross-pack deduplication into _shared/Data/ ONLY when every pack sharing a relative path matches byte-for-byte.
    by_rel: dict[str, list[tuple[str, str, str]]] = collections.defaultdict(list)
    for pack in pack_names:
        data_dst = os.path.join(out_root, pack, "Data")
        for dp, _, files in os.walk(data_dst):
            for fn in files:
                fp = os.path.join(dp, fn)
                rel = os.path.relpath(fp, data_dst).replace("\\", "/")
                by_rel[rel.lower()].append((rel, fp, sha256_file(fp)))

    dedup_files = 0
    dedup_saved = 0
    shared_root = os.path.join(out_root, "_shared", "Data")
    for _rel_low, items in sorted(by_rel.items()):
        if len(items) < 2:
            continue
        digests = {d for _, _, d in items}
        if len(digests) != 1:
            continue
        canon_rel, first_fp, _ = items[0]
        dst_fp = os.path.join(shared_root, canon_rel)
        os.makedirs(os.path.dirname(dst_fp), exist_ok=True)
        sz = os.path.getsize(first_fp)
        shutil.move(first_fp, dst_fp)
        for _, dup_fp, _ in items[1:]:
            os.remove(dup_fp)
            dedup_saved += sz
        dedup_files += 1

    for pack in pack_names:
        remove_empty_dirs(os.path.join(out_root, pack))

    staged_bytes = 0
    for dp, _, files in os.walk(out_root):
        for fn in files:
            staged_bytes += os.path.getsize(os.path.join(dp, fn))

    print(
        f"Staged {len(pack_names)} custom maps "
        f"({stx_converted} stx->7z, {maps_converted} map->7z, {loose_skipped} redundant loose skipped, "
        f"{dedup_files} shared files deduped saving {dedup_saved / 1024 / 1024:.2f} MiB, "
        f"cache hits={cache_hits} misses={cache_misses}): "
        f"{raw_bytes / 1024 / 1024:.2f} MiB -> {staged_bytes / 1024 / 1024:.2f} MiB"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
