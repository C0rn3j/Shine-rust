#!/usr/bin/env python3
"""Place VC6 COFF contributions at their assigned ShineEng PE32 addresses.

The link stage never reads the reference image. Unassigned ranges remain
holes. Only the comparison stage opens the DLL, after all bytes are generated.
"""

import argparse
import hashlib
import json
import re
import struct
from pathlib import Path

import shineeng_pe as pe
from diff_func import DECOMP_ROOT, obj_path_for
from pe_relocations import highlow_sites
from verify_shineeng import bind, global_addresses, initializer_targets, read_coff, unit_addresses


class Image:
    def __init__(self):
        length = max(pos + size for _, _, size, pos, _ in pe.SECTIONS.values())
        self.content = bytearray(length)
        self.assigned = bytearray(length)
        self.sites = set()

    def place(self, offset, data):
        end = offset + len(data)
        if not data or offset < 0 or end > len(self.content):
            raise ValueError(f"Bad contribution at file offset {offset:#x}, size {len(data)}")
        # String pooling can share a suffix. Every byte shared by two inputs
        # must agree, even when the previous contribution wrote zeroes.
        if self.assigned.find(1, offset, end) >= 0:
            for i, byte in enumerate(data, offset):
                if self.assigned[i] and self.content[i] != byte:
                    raise ValueError(f"Conflicting contributions at file offset {i:#x}")
        self.content[offset:end] = data
        self.assigned[offset:end] = b"\1" * len(data)

    def holes(self):
        return [(m.start(), m.end()) for m in re.finditer(b"\0+", self.assigned)]

    def align_contribution(self, kind, rva, size):
        # VC6 aligns the next code contribution with INT3 after handlers,
        # adjustor thunks and contiguous groups of import-library jumps.
        # The rest of the last file page is zero-filled separately.
        end = rva + size
        if kind in (".text$x", "adjustor thunk", "import jumps"):
            length, start, *_ = pe.SECTIONS[".text"]
            if size <= 0 or rva % 16 or rva < start or end > start + length:
                label = "handler" if kind == ".text$x" else kind
                raise ValueError(f"Bad {label} contribution at {rva:#x}")
            stop = min(pe.align(end, 16), start + length)
            fill = 0xcc
        elif kind.startswith(("??_C@", "_?functionName@")):
            if rva % 4 or self.content[end - 1]:
                raise ValueError(f"Bad string contribution at {rva:#x}")
            stop = pe.align(end, 4)
            fill = 0
        else:
            return
        if stop > end:
            self.place(end, bytes([fill]) * (stop - end))

    def section(self, obj, weak, section, address, local, locations, start=0, size=None):
        sections, symbols = obj
        raw, records = sections[section]
        end = len(raw) if size is None else start + size
        if not 0 <= start < end <= len(raw):
            raise ValueError(f"Invalid COFF range {section}:{start}..{end}")
        if not any(rva <= address - pe.BASE and address - pe.BASE + end - start <= rva + length
                   for _, rva, length, pos, _ in pe.SECTIONS.values() if pos == rva):
            raise ValueError(f"COFF contribution outside initialized sections: {address:#x}")
        linked = bytearray(raw[start:end])
        for pos, index, kind in records:
            if not start <= pos < end:
                continue
            at = pos - start
            if kind not in (6, 20) or pos + 4 > end:
                raise ValueError(f"Invalid relocation at {address + at:#x}")
            name, sec, value = symbols[index]
            if sec in locations:
                target = locations[sec] + value
            else:
                if index in weak and name not in local:
                    name = symbols[weak[index][0]][0]
                target = local[name]
            if kind == 20:
                target -= address + at + 4
            elif name != "__except_list":
                self.sites.add(address + at)
            addend, = struct.unpack_from("<I", raw, pos)
            struct.pack_into("<I", linked, at, (target + addend) & 0xffffffff)
        self.place(address - pe.BASE, linked)


def link_unit(image, unit, known, guards):
    weak = {}
    obj = read_coff(obj_path_for(unit), weak)
    sections, symbols = obj
    local = unit_addresses(unit, obj, known, guards)
    defined = {n: (s, v) for n, s, v in symbols.values() if s > 0}
    kinds = {s: n for n, s, _ in symbols.values() if n.startswith(".")}
    code = {}
    for fn in unit["functions"]:
        body, offset = defined[fn["symbol"]]
        va = int(fn["va"], 16)
        length = int(fn["end_va"], 16) - va
        raw = sections[body][0]
        if offset or length <= 0 or len(raw) < length or raw[length:].strip(b"\x90"):
            raise ValueError(f"Unexpected function extent at {va:#x}")
        code[body] = va

    def referenced_section(source, kind):
        refs = {symbols[i][1] for _, i, reloc in sections[source][1]
                if reloc == 6 and kinds.get(symbols[i][1]) == kind}
        (target,) = refs
        return target

    for fn in unit["functions"]:
        body, _ = defined[fn["symbol"]]
        locations = {body: code[body]}
        if "eh" in fn:
            thunk = referenced_section(body, ".text$x")
            info = referenced_section(thunk, ".xdata$x")
            locations[thunk] = int(fn["eh"]["code"], 16)
            locations[info] = int(fn["eh"]["data"], 16)
        # Include the alignment actually emitted in each function's COMDAT.
        for section, address in locations.items():
            image.section(obj, weak, section, address, local, locations)
            if section != body and kinds[section] == ".text$x":
                image.align_contribution(".text$x", address - pe.BASE, len(sections[section][0]))
            elif section == body and fn["symbol"].startswith("??_E") and "@@W" in fn["symbol"]:
                image.align_contribution("adjustor thunk", address - pe.BASE, len(sections[body][0]))
    for item in unit.get("data", []):
        sec, start = defined[item["symbol"]]
        address = int(item["va"], 16)
        image.section(obj, weak, sec, address, local, code, start, item["size"])
        image.align_contribution(item["symbol"], address - pe.BASE, item["size"])
    return list(initializer_targets(obj, local))


def link_import_thunks(image, known, imports):
    # Each i386 import-library jump uses the absolute address of its IAT slot.
    def jump(rva, dll, name):
        image.place(rva, struct.pack("<BBI", 0xff, 0x25, imports[dll, name]))
        image.sites.add(pe.BASE + rva + 2)

    # The executable and AVI wrappers use ordinary calls to import thunks.
    # VideoForWindowsVersion is the sole MSVFW32 ordinal used by the DLL.
    wrappers = {}
    for symbol, address in known.items():
        if not symbol.startswith(("_EXEget_", "_AVI", "_VideoForWindowsVersion@")):
            continue
        name = symbol[1:].split("@")[0]
        dll = "Shine.exe" if name.startswith("EXEget_") else "AVIFIL32.dll"
        if name == "VideoForWindowsVersion":
            dll, name = "MSVFW32.dll", "#2"
        rva = address - pe.BASE
        if rva in wrappers:
            raise ValueError(f"Duplicate import jump at {rva:#x}")
        wrappers[rva] = dll, name
    groups = (range(0x14c470, 0x14c47c, 6), range(0x14c7b0, 0x14c834, 6))
    expected = {rva for group in groups for rva in group}
    if wrappers.keys() != expected:
        raise ValueError("Unexpected executable or AVI import jumps")
    for rva, (dll, name) in wrappers.items():
        jump(rva, dll, name)
    for group in groups:
        image.align_contribution("import jumps", group.start, len(group) * 6)

    crt = {
        0x150990: "_ftol", 0x1509b2: "__CxxFrameHandler", 0x1509b8: "_CxxThrowException",
        0x150ba4: "_purecall", 0x150baa: "_CIpow", 0x150be4: "_except_handler3",
        0x150bea: "_CIacos", 0x150d38: "??1type_info@@UAE@XZ", 0x150d3e: "__dllonexit",
        0x150d44: "?terminate@@YAXXZ", 0x150d4a: "_initterm",
    }
    for rva, name in crt.items():
        symbol = name if name.startswith("?") else "_" + name
        if name == "_CxxThrowException":
            symbol += "@8"
        bind(known, symbol, pe.BASE + rva)
        jump(rva, "MSVCRT.dll", name)


def link(config, layout, root=DECOMP_ROOT):
    image = Image()
    known = global_addresses(config, layout)
    iat, descriptors, pool, imports = pe.imports((root / "config/shineeng_imports.txt").read_text())
    pe.check_imports(known, imports)
    link_import_thunks(image, known, imports)
    image.place(pe.IAT, iat)
    image.place(pe.IMPORTS, descriptors + iat + pool)
    exports = pe.exports((root / "src/ShineEng/ShineEng.def").read_text(), known)
    image.place(pe.EXPORTS, exports)
    resources = pe.resources((root.parent / "shine.ico").read_bytes())
    image.place(pe.SECTIONS[".rsrc"][3], resources)
    initializers = []
    for unit in config["units"]:
        try:
            initializers.extend(link_unit(image, unit, known, layout["destructor_guards"]))
        except (ValueError, KeyError) as err:
            raise ValueError(f"{unit['source']}: {err}") from err
    if len(initializers) != 450:
        raise ValueError("Unexpected CRT initializer count")
    image.place(0x168000, struct.pack("<452I", 0, *initializers, 0))
    image.sites.update(pe.BASE + 0x168004 + 4 * i for i in range(len(initializers)))
    # The original directory size is a layout constraint. A partial set of
    # sites cannot yet determine the offsets of subsequent relocation blocks.
    reloc_size = 0x1d128
    reloc = pe.relocations(image.sites)
    if len(reloc) == reloc_size:
        image.place(pe.SECTIONS[".reloc"][3], reloc)
    elif len(reloc) > reloc_size:
        raise ValueError("Too many base relocations")
    directories = {0: (pe.EXPORTS, len(exports)), 1: (pe.IMPORTS, len(descriptors)),
                   2: (pe.RESOURCES, len(resources)), 5: (pe.RELOCS, reloc_size),
                   12: (pe.IAT, len(iat))}
    image.place(0, pe.headers((root / "tools/msvc6.4/Bin/LINK.EXE").read_bytes(), directories))
    for name, (size, _, raw, pos, _) in pe.SECTIONS.items():
        if name == ".reloc":
            size = reloc_size
        if size < raw:
            image.place(pos + size, bytes(raw - size))
    return image


def compare(image, original):
    if len(image.content) != len(original):
        raise ValueError("File sizes differ")
    for i, (got, expected) in enumerate(zip(image.content, original)):
        if image.assigned[i] and got != expected:
            raise ValueError(f"File offset {i:#x}: linked {got:02x}, expected {expected:02x}")
    expected_sites = set(highlow_sites(original, pe.BASE))
    if image.sites - expected_sites:
        raise ValueError(f"Extra HIGHLOW at {min(image.sites - expected_sites):#x}")
    for site in expected_sites - image.sites:
        if image.assigned[site - pe.BASE]:
            raise ValueError(f"Missing HIGHLOW at {site:#x}")
    return len(expected_sites)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--gaps", type=Path, help="write unassigned file ranges as JSON")
    parser.add_argument("--output", type=Path, help="create a new DLL only after complete byte equality")
    parser.add_argument("--partial", action="store_true", help="allow missing ranges for development checks")
    args = parser.parse_args()
    config = json.loads((DECOMP_ROOT / "config/shineeng_symbols.json").read_text())
    layout = json.loads((DECOMP_ROOT / "config/shineeng_addresses.json").read_text())
    image = link(config, layout)
    original = (DECOMP_ROOT / config["binary"]).read_bytes()
    if hashlib.sha256(original).hexdigest() != config["sha256"]:
        raise SystemExit("Incorrect ShineEng reference image")
    count = compare(image, original)
    gaps = image.holes()
    if args.gaps:
        with args.gaps.open("x") as out:
            json.dump([dict(start=hex(i), end=hex(j), size=j-i) for i, j in gaps], out, indent=2)
            out.write("\n")
    for section, (_, _, raw, pos, _) in pe.SECTIONS.items():
        print(f"{section}: {sum(image.assigned[pos:pos+raw])}/{raw} file bytes")
    print(f"ShineEng: {sum(image.assigned)}/{len(original)} file bytes assigned and equal; "
          f"{len(image.sites)}/{count} HIGHLOW sites; {len(gaps)} gaps")
    if gaps:
        if args.output or not args.partial:
            raise SystemExit("Incomplete link; no DLL written")
        return
    if image.content != original or len(image.sites) != count:
        raise SystemExit("Linked image differs")
    if args.output:
        with args.output.open("xb") as out:
            out.write(image.content)
    print(f"Verified whole-file SHA-256: {hashlib.sha256(image.content).hexdigest()}")


if __name__ == "__main__":
    main()
