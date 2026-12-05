#!/usr/bin/env python3
"""Build an experimental function manifest from complete Ghidra list JSON pages."""
import argparse
import hashlib
import json
from pathlib import Path
import struct

EXPECTED = "0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("dll", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("pages", type=Path, nargs="+")
    args = parser.parse_args()
    data = args.dll.read_bytes()
    if hashlib.sha256(data).hexdigest() != EXPECTED:
        parser.error("DLL hash does not match the selected engine")
    pages = sorted((json.loads(path.read_text()) for path in args.pages), key=lambda p: p["offset"])
    entries = []
    for page in pages:
        if page["offset"] != len(entries) or page["total"] != pages[0]["total"]:
            parser.error("function pages are missing, overlapping, or inconsistent")
        entries.extend(page["items"])
    if len(entries) != pages[0]["total"] or pages[-1]["has_more"]:
        parser.error("function inventory is incomplete")

    def u16(offset):
        return struct.unpack_from("<H", data, offset)[0]

    def u32(offset):
        return struct.unpack_from("<I", data, offset)[0]

    pe = u32(0x3c)
    if data[pe:pe + 4] != b"PE\0\0" or u16(pe + 4) != 0x14c:
        parser.error("expected a 32-bit x86 PE")
    optional = pe + 24
    image_base = u32(optional + 28)
    if image_base != 0x10000000:
        parser.error("unexpected preferred image base")
    table = optional + u16(pe + 20)
    sections = []
    for i in range(u16(pe + 6)):
        section = table + 40 * i
        virtual = u32(section + 12)
        size = u32(section + 16)
        raw = u32(section + 20)
        flags = u32(section + 36)
        if flags & 0x20000000:
            sections.append((virtual, size, raw))

    rows = []
    skipped = 0
    for entry in entries:
        # Exclude exception helpers, import thunks and identified/replaced
        # functions rather than pretending they are all game functionality.
        if not entry["name"].startswith("FUN_"):
            skipped += 1
            continue
        rva = int(entry["address"], 16) - image_base
        found = next(((raw + rva - virtual) for virtual, size, raw in sections
                      if virtual <= rva and rva + 8 <= virtual + size), None)
        if found is None or found + 8 > len(data) or data[found] == 0xcc:
            skipped += 1
            continue
        rows.append(f"0x{rva:x} {data[found:found + 8].hex()} {entry['name']}\n")
    with args.output.open("x", encoding="utf-8") as output:
        output.write(f"# Ghidra inventory; engine SHA-256 {EXPECTED}\n")
        output.write(f"# {len(entries)} entries; {len(rows)} FUN_ candidates; {skipped} excluded.\n")
        output.writelines(rows)
    print(f"wrote {len(rows)} candidates; excluded {skipped} of {len(entries)}")


if __name__ == "__main__":
    main()
