#!/usr/bin/env python3
"""Verify VC6 function bytes at RendOGL's original addresses, including fixups."""

import argparse
import csv
import hashlib
import json
import re
import struct
from pathlib import Path

from diff_func import CONFIG_PATH, DECOMP_ROOT, obj_path_for


UNITS = ("gl_driver", "path_util", "qgl_log", "color", "script_values")

# VC6 handler thunks in .text$x, keyed by the protected routine's entry VA.
HANDLERS = {
    0x2005AC90: 0x2008D130,
    0x2005B4C0: 0x2008D150,
    0x2005B550: 0x2008D160,
    0x2005B640: 0x2008D170,
}


def addresses(config):
    with (DECOMP_ROOT.parent / "progress/RendOGL-globals.csv").open(newline="") as stream:
        globals_by_name = {r["name"]: int(r["address"], 16) for r in csv.DictReader(stream)}
    result = {"_" + name: va for name, va in globals_by_name.items()}
    result.update({
        "__except_list": 0,  # FS:[0]
        "__TI2PAD": 0x20095878,
        "__CxxThrowException@8": 0x2008B630,
        "__imp__FreeLibrary@4": 0x2008F030,
        "__imp__LoadLibraryA@4": 0x2008F034,
        "__imp__GetProcAddress@8": 0x2008F038,
        "__imp__vsprintf": 0x2008F040,
        "__imp__ftell": 0x2008F04C,
        "__imp___stricmp": 0x2008F050,
        "__imp__fseek": 0x2008F054,
        "__imp__strchr": 0x2008F0C4,
        "__imp__sscanf": 0x2008F0C8,
        "__imp__strstr": 0x2008F0F0,
        "__imp__vfprintf": 0x2008F104,
        "__imp__isalpha": 0x2008F11C,
        "_g_shared_string_buffer": 0x2049EC44,
        "?g_aNamed_colors@@3PAUOGLNamedColor@@A": globals_by_name["g_aNamed_colors"],
        "_g_bHasExtGL": globals_by_name["g_bHasExtGL_CORE"],
    })
    for unit in config["units"]:
        for fn in unit["functions"]:
            symbol = fn.get("symbol", fn["name"])
            if not symbol.startswith(("?", "_", "@")):
                symbol = "_" + symbol
            result[symbol] = int(fn["va"], 16)

    # The Ghidra export uses the actual GL/GDI name. The source distinguishes
    # the active and saved pointers with the corresponding logging wrapper.
    registry = (DECOMP_ROOT / "include/ogl_driver.inc").read_text()
    slots = re.findall(r"^OGL_PROC\(\w+, (\w+), (\w+)\)", registry, re.M)
    if len(set(slots)) != 500:
        raise ValueError("Unexpected GL procedure inventory")
    for name, wrapper in slots:
        suffix = name[0].upper() + name[1:]
        result["_g_pfn_" + wrapper] = globals_by_name["g_pfn" + suffix]
        aliases = ("g_pfnActive" + suffix, "g_p" + suffix, "p" + name, "g_" + name)
        active = [globals_by_name[n] for n in aliases if n in globals_by_name]
        if len(active) != 1:
            raise ValueError(f"{name}: ambiguous or missing active slot: {active}")
        result["_g_pfnActive_" + wrapper] = active[0]
    return result


def read_coff(path):
    """Keep section-relative offsets; many VC6 COMDATs share a section name."""
    data = path.read_bytes()
    machine, count, _, symtab, nsyms, optional, _ = struct.unpack_from("<HHIIIHH", data)
    if machine != 0x14C or optional:
        raise ValueError(f"{path}: expected an i386 COFF object")
    sections = {}
    for index in range(count):
        size, start, rel, _, nrel = struct.unpack_from("<IIIIH", data, 20 + 40 * index + 16)
        records = [struct.unpack_from("<IIH", data, rel + 10 * j) for j in range(nrel)]
        sections[index + 1] = (data[start:start + size] if start else b"", records)
    symbols = {}
    index = 0
    while index < nsyms:
        name, value, section, _, _, aux = struct.unpack_from("<8sIhHBB", data, symtab + 18 * index)
        if name[:4] == bytes(4):
            pos = symtab + 18 * nsyms + int.from_bytes(name[4:], "little")
            name = data[pos:data.index(0, pos)]
        symbols[index] = (name.rstrip(b"\0").decode("ascii"), section, value)
        index += 1 + aux
    return sections, symbols


def verify(fn, obj, known, image, base):
    sections, symbols = obj
    name = fn.get("symbol", fn["name"])
    va, end = int(fn["va"], 16), int(fn["end_va"], 16)
    expected = image[va - base:end - base]
    matches = [s for n, s, v in symbols.values() if s > 0 and not v and n in (name, "_" + name)]
    if len(matches) != 1 or not expected or len(expected) != end - va:
        raise ValueError(f"{name}: missing or ambiguous code range")
    section = matches[0]
    code, records = sections[section]
    if len(code) < len(expected) or code[len(expected):].strip(b"\x90"):
        raise ValueError(f"{name}: unexpected size, {len(code)} including alignment vs {len(expected)}")
    linked = bytearray(code[:len(expected)])
    for pos, index, kind in records:
        sym, sec, value = symbols[index]
        addend, = struct.unpack_from("<I", code, pos)
        if kind not in (6, 20) or pos + 4 > len(linked):
            raise ValueError(f"{name}+{pos:#x}: unsupported relocation {kind}")
        if sec == section:
            target = va + value
        elif sym.startswith(("??_C@", "__real@")) and kind == 6:
            # Pooled literals can have multiple valid locations. Require the
            # full object literal at the referenced VA, including the NUL.
            literal = sections[sec][0][value:]
            if sym.startswith("??_C@"):
                literal = literal[:literal.index(0) + 1]
            else:
                literal = literal[:int(sym.split("@")[1])]
            target = struct.unpack_from("<I", expected, pos)[0] - addend
            offset = target - base
            if not literal or offset < 0 or image[offset:offset + len(literal)] != literal:
                raise ValueError(f"{name}+{pos:#x}: literal mismatch at {target:#x}: {literal!r}")
        elif pos == 6 and sym.startswith("$L") and va in HANDLERS and sections[sec][0][:1] == b"\xb8":
            target = HANDLERS[va]
        elif sym in known:
            target = known[sym]
        else:
            raise ValueError(f"{name}+{pos:#x}: unresolved {sym}")
        if kind == 20:
            target -= va + pos + 4
        struct.pack_into("<I", linked, pos, (target + addend) & 0xFFFFFFFF)
    if linked != expected:
        pos = next(i for i, byte in enumerate(linked) if byte != expected[i])
        raise ValueError(f"{name}+{pos:#x}: got {linked[pos]:02x}, expected {expected[pos]:02x}")
    return len(linked), len(records)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--unit", action="append", help="Unit stem; repeat for multiple units")
    args = parser.parse_args()
    config = json.loads(CONFIG_PATH.read_text())
    image = (DECOMP_ROOT / config["binary"]).read_bytes()
    if hashlib.sha256(image).hexdigest() != config["sha256"]:
        raise SystemExit("RendOGL.dll SHA-256 mismatch")
    known = addresses(config)
    units = {Path(u["source"]).stem: u for u in config["units"]}
    failures = 0
    for stem in args.unit or UNITS:
        if stem not in units:
            parser.error(f"Unknown unit: {stem}")
        unit = units[stem]
        obj = read_coff(obj_path_for(unit))
        count = size = relocs = 0
        for fn in unit["functions"]:
            try:
                length, fixes = verify(fn, obj, known, image, int(config["image_base"], 16))
            except ValueError as error:
                print(f"FAIL {error}")
                failures += 1
                continue
            count += 1
            size += length
            relocs += fixes
        print(f"{stem}: {count}/{len(unit['functions'])} verified, {size} bytes, {relocs} relocations")
    return int(bool(failures))


if __name__ == "__main__":
    raise SystemExit(main())
