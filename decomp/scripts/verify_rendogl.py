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


UNITS = ("allocator", "gl_driver", "path_util", "qgl_log", "color", "script_values",
         "proc_base", "smd_util", "resource_file")

# VC6 .text$x section start and FuncInfo VA, keyed by the protected routine.
# The two SMD handlers follow an eight-byte destructor cleanup in .text$x.
HANDLERS = {
    0x20001000: (0x2008BA90, 0x20095888),
    0x200010A0: (0x2008BAA0, 0x200958F0),
    0x200048C0: (0x2008BBC0, 0x20095CE0),
    0x20004A90: (0x2008BBD0, 0x20095D48),
    0x2001C690: (0x2008C230, 0x20096DD8),
    0x2001C740: (0x2008C250, 0x20096E00),
    0x2005AC90: (0x2008D130, 0x20099AB8),
    0x2005B4C0: (0x2008D150, 0x20099B88),
    0x2005B550: (0x2008D160, 0x20099BF0),
    0x2005B640: (0x2008D170, 0x20099C58),
}


def addresses(config):
    with (DECOMP_ROOT.parent / "progress/RendOGL-globals.csv").open(newline="") as stream:
        globals_by_name = {}
        duplicates = set()
        for row in csv.DictReader(stream):
            name = row["name"]
            if name in globals_by_name:
                duplicates.add(name)
            globals_by_name[name] = int(row["address"], 16)
        for name in duplicates:
            del globals_by_name[name]
    result = {"_" + name: va for name, va in globals_by_name.items()}
    result.update({
        "__except_list": 0,  # FS:[0]
        "__TI2PAD": 0x20095878,
        "___CxxFrameHandler": 0x2008B61C,
        "??_R0PAD@8": 0x2009C098,
        "??1OGLSmdVertex@@QAE@XZ": 0x2001CB10,
        "??1OGLSmdTexCoord@@QAE@XZ": 0x2001CB10,
        "__CxxThrowException@8": 0x2008B630,
        "__ftol": 0x2008B636,
        "__CIpow": 0x2008B826,
        "__chkstk": 0x2008B680,
        "_atexit": 0x2008B668,
        "??_L@YGXPAXIHP6EX0@Z1@Z": 0x2008B6AF,
        "??_M@YGXPAXIHP6EX0@Z@Z": 0x2008B731,
        "__imp__ceil": 0x2008F0AC,
        "__imp__fclose": 0x2008F0B8,
        "_DecomposeMatrixTransform": 0x20001130,
        "_g_aNormalTable": 0x2009C0DC,
        "_BuildPaletteByHistogramBoxSplitting": 0x20086B60,
        "_DitherPixelsToQuantizedPalette": 0x20088290,
        "?LoadResourceEntryToCache@OGLResourceFileHandle@@QAEIH@Z": 0x200856A0,
        "?ReadResourceEntryIntoBuffer@OGLResourceFileHandle@@QAEIHPAX@Z": 0x20085930,
        "?ReadResourceEntryChunkAllocated@OGLResourceFileHandle@@QAEIHI@Z": 0x20085B70,
        "_g_aWave_sawtooth_table": 0x204B1944,
        "_g_aWave_inv_sawtooth_table": 0x204B0944,
        "_g_aWave_square_table": 0x204B3944,
        "_g_aWave_triangle_table": 0x204B2944,
        "_g_aWave_hill_table": 0x204AF944,
        "_g_flSpecular_pow_exponent": globals_by_name["g_cvar_r_Shininess"] + 12,
        "_g_dwRenderFrameFlags": 0x204BE374,
        "_g_pActiveDlights": 0x204BE398,
        "_g_aFog_table": 0x204AF044,
        "_g_cvar_r_FogNoTess_value": globals_by_name["g_cvar_r_FogNoTess"] + 16,
        "_g_cvar_r_WaveScale_value": globals_by_name["g_cvar_r_WaveScale"] + 12,
        "__imp__rand": 0x2008F0A4,
        "__imp__sprintf": 0x2008F09C,
        "_OGLProcedureRegistry_2012ec90": 0x2012EC90,
        "_g_sOGLTextureProcedureVtable": 0x2008F4F8,  # 13-slot base
        "_RunPatchedWaterKernelEvenFrame": 0x2008E35F,
        "_RunPatchedWaterKernelOddFrame": 0x2008E708,
        "??_7OGLRenderElementBase@@6B@": 0x2008F878,
        "?ResetSmdRenderElementBaseVtable@@YIXPAUOGLRenderElementBase@@@Z": 0x200194E0,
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
            if not symbol.startswith("_$E"):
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


def verify_handler(obj, known, image, base, va, section, thunk):
    """Relocate the two associated COMDATs, including back-references to catch blocks."""
    sections, symbols = obj
    thunk_va, info_va = HANDLERS[va]
    infos = {symbols[i][1] for _, i, _ in sections[thunk][1] if symbols[i][0].startswith("$T")}
    if len(infos) != 1:
        raise ValueError(f"{va:#x}: missing or ambiguous FuncInfo")
    info = infos.pop()
    locations = {section: va, thunk: thunk_va, info: info_va}
    for index in (thunk, info):
        data, records = sections[index]
        start = locations[index]
        linked = bytearray(data)
        for pos, ref, kind in records:
            symbol, sec, value = symbols[ref]
            if sec in locations:
                target = locations[sec] + value
            elif symbol in known:
                target = known[symbol]
            else:
                raise ValueError(f"{va:#x}: unresolved EH reference {symbol}")
            addend, = struct.unpack_from("<I", data, pos)
            if kind == 20:
                target -= start + pos + 4
            elif kind != 6:
                raise ValueError(f"{va:#x}: unsupported EH relocation {kind}")
            struct.pack_into("<I", linked, pos, (target + addend) & 0xFFFFFFFF)
        if not data or linked != image[start - base:start - base + len(data)]:
            raise ValueError(f"{va:#x}: EH mismatch at {start:#x}")
    return thunk_va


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
        elif sym.startswith("$L") and va in HANDLERS and kind == 6:
            target = verify_handler(obj, known, image, base, va, section, sec) + value
        elif re.fullmatch(r"_DAT_20[0-9a-fA-F]{6}", sym):
            target = int(sym[5:], 16)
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
    selection = parser.add_mutually_exclusive_group()
    selection.add_argument("--unit", action="append", help="Unit stem; repeat for multiple units")
    selection.add_argument("--all", action="store_true", help="Include partially matched units")
    args = parser.parse_args()
    config = json.loads(CONFIG_PATH.read_text())
    image = (DECOMP_ROOT / config["binary"]).read_bytes()
    if hashlib.sha256(image).hexdigest() != config["sha256"]:
        raise SystemExit("RendOGL.dll SHA-256 mismatch")
    known = addresses(config)
    units = {Path(u["source"]).stem: u for u in config["units"]}
    failures = 0
    for stem in (units if args.all else args.unit or UNITS):
        if stem not in units:
            parser.error(f"Unknown unit: {stem}")
        unit = units[stem]
        obj = read_coff(obj_path_for(unit))
        # VC6 recycles the same internal names for each unit's CRT helpers.
        local = known.copy()
        for fn in unit["functions"]:
            symbol = fn.get("symbol", "")
            if symbol.startswith("_$E"):
                local[symbol] = int(fn["va"], 16)
        count = size = relocs = 0
        for fn in unit["functions"]:
            try:
                length, fixes = verify(fn, obj, local, image, int(config["image_base"], 16))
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
