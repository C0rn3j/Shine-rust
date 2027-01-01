#!/usr/bin/env python3
"""Place VC6 COFF contributions at their assigned ShineEng PE32 addresses.

The link stage never reads the reference image. Unassigned ranges remain
holes. Only the comparison stage opens the DLL, after all bytes are generated.
"""

import argparse
import hashlib
import json
import struct
from pathlib import Path

import shineeng_pe as pe
import shineeng_crt
from diff_func import DECOMP_ROOT, obj_path_for, set_build_dir
import vc6_link
from vc6_link import compare
from verify_shineeng import bind, data_start, global_addresses, initializer_targets, read_coff, unit_addresses


class Image(vc6_link.Image):
    def __init__(self):
        super().__init__(pe.BASE, pe.SECTIONS)
        self.data_starts = {}
        self.data_ends = {}
        self.asm_code_ends = []

    def record_data(self, path, headers, sec, pos, va, size, symbol):
        """Track the original COFF alignment of each mapped data contribution."""
        flags, = struct.unpack_from("<I", headers, 20 + 40 * (sec - 1) + 36)
        code = (flags >> 20) & 15
        if code not in (3, 4):  # VC6 IMAGE_SCN_ALIGN_4BYTES / ALIGN_8BYTES
            return
        # A nonzero offset can reduce the symbol's guaranteed alignment.
        alignment = 1 << (code - 1)
        if pos:
            alignment = min(alignment, pos & -pos)
        offset = self.offset(va, size)
        # A single reconstructed section may be split across multiple
        # original objects. Equal displacement identifies an intact run.
        run = (path, sec, va - pos)
        if alignment >= 4 and not va % alignment:
            self.data_starts.setdefault(offset, []).append((run, alignment))
        end = offset + size
        if symbol.startswith(("??_C@", "_?functionName@")):
            end = pe.align(end, 4)
        self.data_ends.setdefault(end, set()).add(run)

    def align_data_contributions(self, known_addresses=()):
        """Align distinct COFF runs after all pooled/overlapping data is placed."""
        # A partial link may still lack an entire four-byte global before
        # an eight-byte boundary. A known symbol inside the gap rules out
        # alignment, even when both surrounding runs have been placed.
        occupied = set()
        for section in (".rdata", ".data"):
            _, start, raw, pos, _ = pe.SECTIONS[section]
            base = pe.BASE + start
            occupied.update(pos + va - base for va in known_addresses if base <= va < base + raw)
        for start, end in self.holes():
            if end - start >= 8 or start not in self.data_ends:
                continue
            if not occupied.isdisjoint(range(start, end)):
                continue
            for run, alignment in self.data_starts.get(end, ()):
                if run in self.data_ends[start]:
                    # Intra-section gaps require the stricter byte, symbol and
                    # relocation checks in place_data_alignment.
                    continue
                if pe.align(start, alignment) == end:
                    self.place(start, bytes(end - start))
                    break

    def finish_initialized_data(self, descriptor, size):
        """The final initialized contribution is the type_info RTTI descriptor."""
        _, _, raw, pos, _ = pe.SECTIONS[".data"]
        start = self.offset(descriptor, size)
        end = start + size
        # LINK rounds initialized data to FileAlignment. BSS shares this
        # section, so VirtualSize cannot be used to find the last file page.
        if (size != 24 or start < pos or pe.align(end - pos, pe.PAGE) != raw or
                not all(self.assigned[start:end]) or any(self.assigned[end:pos + raw]) or
                self.content[start + 8:end] != b".?AVtype_info@@\0"):
            raise ValueError("Unexpected final ShineEng data contribution")
        if end < pos + raw:
            self.place(end, bytes(pos + raw - end))

    def place_data_alignment(self, obj, ranges):
        """Retain VC6 alignment between adjacent globals in one COFF section."""
        sections, symbols = obj
        ordered = sorted(ranges)
        for (sec, start, end, va), (other, pos, _, next_va) in zip(ordered, ordered[1:]):
            # Some reconstructed units collect data from multiple original
            # objects. Keep the gap only when both layouts agree on its size.
            if sec != other or next_va - va != pos - start or not 0 < pos - end < 8:
                continue
            if pos not in (pe.align(end, 4), pe.align(end, 8)) or next_va % 4:
                continue
            raw, relocs = sections[sec]
            if any(s == sec and end <= value < pos for _, s, value in symbols.values()):
                continue
            if any(end <= at < pos for at, _, _ in relocs) or any(raw[end:pos]):
                continue
            self.place(self.offset(va + end - start, pos - end), raw[end:pos])


def link_unit(image, unit, known, guards):
    weak = {}
    path = obj_path_for(unit)
    obj = read_coff(path, weak)
    sections, symbols = obj
    with path.open("rb") as stream:
        headers = stream.read(20 + 40 * len(sections))
    local = unit_addresses(unit, obj, known, guards)
    defined = {n: (s, v) for n, s, v in symbols.values() if s > 0}
    kinds = {s: n for n, s, _ in symbols.values() if n.startswith(".")}
    code = {}
    by_body = {}
    for fn in unit["functions"]:
        body, offset = defined[fn["symbol"]]
        by_body.setdefault(body, []).append((offset, fn))
    is_asm = unit["source"].lower().endswith(".asm")
    for body, entries in by_body.items():
        raw = sections[body][0]
        if len(entries) == 1 and entries[0][0] == 0:
            offset, fn = entries[0]
            va = int(fn["va"], 16)
            length = int(fn["end_va"], 16) - va
            if offset or length <= 0 or len(raw) < length or raw[length:].strip(b"\x90"):
                raise ValueError(f"Unexpected function extent at {va:#x}")
            code[body] = va
        else:
            entries.sort(key=lambda item: item[0])
            sec_va = int(entries[0][1]["va"], 16)
            if entries[0][0] != 0:
                raise ValueError(f"Shared code section {body} starts at offset {entries[0][0]:#x}")
            prev_end = 0
            for offset, fn in entries:
                va = int(fn["va"], 16)
                length = int(fn["end_va"], 16) - va
                if length <= 0 or offset != prev_end or va != sec_va + offset:
                    raise ValueError(f"Unexpected shared function extent at {va:#x}")
                if "eh" in fn:
                    raise ValueError(f"Exception handler unsupported in shared section at {va:#x}")
                prev_end = offset + length
            if len(raw) < prev_end or raw[prev_end:].strip(b"\x90"):
                raise ValueError(f"Unexpected shared section extent at {sec_va:#x}")
            code[body] = sec_va

    def referenced_section(source, kind):
        refs = {symbols[i][1] for _, i, reloc in sections[source][1]
                if reloc == 6 and kinds.get(symbols[i][1]) == kind}
        (target,) = refs
        return target

    for body, entries in by_body.items():
        if len(entries) > 1 or entries[0][0] != 0:
            sec_va = code[body]
            image.section(obj, weak, body, sec_va, local, {body: sec_va})
            if is_asm and (sec_va + len(sections[body][0])) % 16:
                image.asm_code_ends.append(sec_va + len(sections[body][0]))
            continue
        _, fn = entries[0]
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
        if is_asm and (code[body] + len(sections[body][0])) % 16:
            image.asm_code_ends.append(code[body] + len(sections[body][0]))
    ranges = []
    for item in unit.get("data", []):
        sec, start = defined[item["symbol"]]
        start = data_start(item, start)
        address = int(item["va"], 16)
        image.section(obj, weak, sec, address, local, code, start, item["size"])
        image.record_data(path, headers, sec, start, address, item["size"], item["symbol"])
        image.align_contribution(item["symbol"], address - pe.BASE, item["size"])
        if kinds[sec] in (".data", ".rdata"):
            ranges.append((sec, start, start + item["size"], address))
    image.place_data_alignment(obj, ranges)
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


def align_crt_code(image, start, end, alignment):
    if start >= end or pe.align(start, alignment) != end:
        raise ValueError("Unexpected CRT code alignment")
    if not image.assigned[start - 1] or not image.assigned[end]:
        raise ValueError("Missing adjacent CRT code")
    image.place(start, b"\xcc" * (end - start))


def align_crt_data(image, crt_end, first_data, archive, known_addresses):
    """Align the .data group following the merged .CRT$XI contributions."""
    # Even the zero-length .data sections in the MASM helpers participate
    # in LINK's group alignment. The callback's own alignment is only 8.
    helpers = shineeng_crt.members(archive, ("__chkstk", "__allmul"))
    for member in helpers.values():
        sections, symbols = read_coff(member)
        sec, = [s for name, s, pos in symbols.values() if name == ".data" and s > 0 and not pos]
        flags, = struct.unpack_from("<I", member.data, 20 + 40 * (sec - 1) + 36)
        if sections[sec] != (b"", []) or flags & 0x00f00040 != 0x00500040:
            raise ValueError(f"{member}: expected empty 16-byte aligned .data")
    if pe.align(crt_end, 16) != first_data or any(crt_end <= v < first_data for v in known_addresses):
        raise ValueError("Unexpected CRT/data boundary")
    start = image.offset(crt_end - 4, 4) + 4
    end = image.offset(first_data, 24)
    if (not all(image.assigned[start - 4:start]) or any(image.assigned[start:end])
            or not all(image.assigned[end:end + 24]) or first_data + 16 not in image.sites):
        raise ValueError("Missing or overlapping CRT/data contributions")
    if end > start:
        image.place(start, bytes(end - start))


def link_crt_sentinels(image, known, archive):
    """VC98 cinitexe.obj merges .CRT into .data in suffix order."""
    if hashlib.sha256(archive).hexdigest() != shineeng_crt.LIB_SHA256:
        raise ValueError("Unexpected VC98 runtime archive")
    suffixes = ("XCA", "XCZ", "XIA", "XIZ")
    names = ("___xc_a", "___xc_z", "___xi_a", "___xi_z")
    members = shineeng_crt.members(archive, names)
    if len({member.data for member in members.values()}) != 1:
        raise ValueError("Expected a single CRT initializer object")
    obj = read_coff(members[names[0]])
    sections, symbols = obj
    defined = {name: sec for name, sec, pos in symbols.values() if sec > 0 and not pos}
    if b"/merge:.CRT=.data" not in sections[defined[".drectve"]][0].split():
        raise ValueError("Missing .CRT merge directive")
    address = known["___xc_a"]
    for name, suffix in zip(names, suffixes):
        if name == "___xc_z":
            address = known[name]
        sec = defined[name]
        if sec != defined[".CRT$" + suffix] or sections[sec] != (bytes(4), []):
            raise ValueError(f"Bad CRT sentinel {name}")
        image.section(obj, {}, sec, address, known, {})
        address += 4
    return address


def link(config, layout, root=DECOMP_ROOT, crt_library=None):
    image = Image()
    known = global_addresses(config, layout)
    iat, descriptors, pool, imports = pe.imports((root / "config/shineeng_imports.txt").read_text())
    pe.check_imports(known, imports)
    link_import_thunks(image, known, imports)
    image.place(pe.IAT, iat)
    # The following .rdata contribution supplies the required alignment.
    image.data_ends[pe.IAT + len(iat)] = {("IAT", 0, pe.IAT)}
    import_data = descriptors + iat + pool
    if pe.align(pe.IMPORTS + len(import_data), 16) != pe.EXPORTS:
        raise ValueError("Unexpected export directory alignment")
    image.place(pe.IMPORTS, import_data.ljust(pe.EXPORTS - pe.IMPORTS, b"\0"))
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
    if (len(initializers) != 450 or known["___xc_a"] != pe.BASE + pe.SECTIONS[".data"][1]
            or known["___xc_z"] != known["___xc_a"] + 4 * (len(initializers) + 1)):
        raise ValueError("Unexpected CRT initializer count")
    first = known["___xc_a"] + 4
    image.place(image.offset(first, 4 * len(initializers)), struct.pack("<450I", *initializers))
    image.sites.update(first + 4 * i for i in range(len(initializers)))
    image.align_data_contributions(known.values())
    for end_va in image.asm_code_ends:
        start = end_va - pe.BASE
        align_crt_code(image, start, pe.align(start, 16), 16)
    # The import library emits word-aligned, six-byte i386 jumps. The
    # preceding C filter is byte-aligned; chkstk.obj requires 16 bytes.
    filter_end, = (int(f["end_va"], 16) for unit in config["units"] for f in unit["functions"]
                   if f["symbol"] == "_FilterArrayException")
    align_crt_code(image, filter_end - pe.BASE, known["__purecall"] - pe.BASE, 2)
    if crt_library is not None:
        shineeng_crt.link_helpers(image, known, crt_library)
        archive = crt_library.read_bytes()
        crt_end = link_crt_sentinels(image, known, archive)
        first_data, = (int(item["va"], 16) for unit in config["units"] for item in unit.get("data", [])
                       if item["symbol"] == "_g_discoverySendScheduledCallback" and item["size"] == 24)
        align_crt_data(image, crt_end, first_data, archive, known.values())
        align_crt_code(image, known["__CxxThrowException@8"] - pe.BASE + 6,
                       known["__chkstk"] - pe.BASE, 16)
    else:
        # The initializer verifier independently establishes the two XC bounds.
        for name in ("___xc_a", "___xc_z"):
            image.place(image.offset(known[name], 4), bytes(4))
    descriptor, = (item for unit in config["units"] for item in unit.get("data", [])
                   if item["symbol"] == "??_R0?AVtype_info@@@8")
    image.finish_initialized_data(int(descriptor["va"], 16), descriptor["size"])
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


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--gaps", type=Path, help="write unassigned file ranges as JSON")
    parser.add_argument("--output", type=Path, help="create a new DLL only after complete byte equality")
    parser.add_argument("--partial", action="store_true", help="allow missing ranges for development checks")
    parser.add_argument("--crt-library", type=Path, help="VC98 SP6 msvcrt.lib with i386 helpers and CRT sentinels")
    parser.add_argument(
        "--build-dir",
        type=Path,
        default=None,
        help="Directory containing compiled .obj files (default: $DECOMP_BUILD_DIR or decomp/build)",
    )
    args = parser.parse_args()
    set_build_dir(args.build_dir)
    config = json.loads((DECOMP_ROOT / "config/shineeng_symbols.json").read_text())
    layout = json.loads((DECOMP_ROOT / "config/shineeng_addresses.json").read_text())
    library = args.crt_library or DECOMP_ROOT / "tools/shineeng-crt/msvcrt.lib"
    if args.partial and args.crt_library is None and not library.is_file():
        print("VC98 msvcrt.lib unavailable; leaving __chkstk, __allmul and XI sentinels unassigned")
        library = None
    image = link(config, layout, crt_library=library)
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
