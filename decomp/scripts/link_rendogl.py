#!/usr/bin/env python3
"""Link reconstructed RendOGL COFF sections independently, then compare the PE."""

import argparse
import hashlib
import json
import re
import struct
from pathlib import Path

import rendogl_pe as pe
import shineeng_crt
import vc6_link
import vc6_pe
import verify_rendogl as verify
from diff_func import CONFIG_PATH, DECOMP_ROOT, obj_path_for


class Image(vc6_link.Image):
    def __init__(self, layout):
        super().__init__(pe.BASE, pe.SECTIONS)
        self.literals = {k: int(v, 16) for k, v in layout["symbols"].items()}
        # VC6 retained separate copies of a few strings with identical symbols.
        self.overrides = {int(k, 16): int(v, 16) for k, v in layout["overrides"].items()}
        self.used_literals = set()
        self.used_overrides = set()

    def literal(self, obj, ref, site):
        sections, symbols = obj
        name, sec, pos = symbols[ref]
        data, records = sections[sec]
        if records or sec <= 0:
            raise ValueError(f"Bad literal section for {name}")
        if name == "??_C@_00A@?$AA@":
            return verify.empty_string_va(obj, ref)
        if name.startswith("??_C@"):
            size = data.index(0, pos) + 1 - pos
        else:
            size = int(name.split("@")[1])
        if pos + size > len(data):
            raise ValueError(f"Truncated literal {name}")
        address = self.literals[name]
        if site in self.overrides:
            self.used_overrides.add(site)
            address = self.overrides[site]
        else:
            self.used_literals.add(name)
        self.place(self.offset(address, size), data[pos:pos+size])
        self.align_contribution(name, address - pe.BASE, size)
        return address

    def contribution(self, obj, weak, sec, address, local, locations, start=0, size=None):
        sections, symbols = obj
        data, records = sections[sec]
        end = len(data) if size is None else start + size
        targets = {}
        for pos, ref, kind in records:
            if not start <= pos < end:
                continue
            name = symbols[ref][0]
            if name.startswith(("??_C@", "__real@")):
                if kind != 6:
                    raise ValueError(f"Unexpected literal relocation {name}")
                targets[pos] = self.literal(obj, ref, address + pos - start)
        self.section(obj, weak, sec, address, local, locations, start, size, targets)


def data_items(stem, defined, local):
    """Yield the initialized COFF slices with established placement and sizes."""
    for symbol, size in verify.STATIC_DATA.get(stem, {}).items():
        yield symbol, local[symbol], size
    for va, count in verify.SCRIPT_DATA.get(stem, ()):
        yield f"_DAT_{va:08x}", va, 4 if count is None else (count + 1) * 8
    if stem == "font_load":
        yield "_s_fontNames", local["_s_fontNames"], 20
    if stem == "texture_state":
        yield "_g_textureFilters", local["_g_textureFilters"], 72
    if stem == "renderer_cvars":
        for name in defined:
            if name.startswith("_g_cvar_"):
                yield name, local[name], 40
    tables = list(verify.ELEMENT_TABLES.get(stem, ()))
    if stem == "image":
        tables.extend((cls, 1) for cls, _ in verify.IMAGE_CLASSES)
    if stem == "renderer_core":
        tables.extend([("OGLRendererBase", 87), ("OGLRenderer", 87)])
    if stem == "procedure_lifetime":
        tables.extend((cls, count) for cls, (_, count) in verify.PROCEDURE_TABLES.items())
    if stem in ("program_lifetime", "program_component"):
        tables.extend((cls, 1 if cls.endswith("Component") else 4) for cls in verify.PROGRAM_TABLES
                      if cls.endswith("Component") == (stem == "program_component"))
    if stem == "factory":
        tables.append(("CLightOGL", 4))
    if stem == "effector_allocate":
        tables.append(("OGLEffector", 1))
    for cls, slots in tables:
        symbol = f"??_7{cls}@@6B@"
        yield symbol, local[symbol], slots * 4


def link_unit(image, unit, known):
    stem = Path(unit["source"]).stem
    weak = {}
    obj = verify.read_coff(obj_path_for(unit), weak)
    sections, symbols = obj
    local = verify.unit_addresses(stem, unit, obj, known)
    if stem == "renderer_core":
        local = verify.renderer_addresses(obj, local)
    defined = {name: (s, pos) for name, s, pos in symbols.values() if s > 0}
    for name, _, _ in symbols.values():
        if re.fullmatch(r"_DAT_20[0-9a-fA-F]{6}", name):
            local[name] = int(name[5:], 16)

    def reference(section, prefix):
        refs = {symbols[i][1] for _, i, kind in sections[section][1]
                if kind == 6 and symbols[i][0].startswith(prefix) and symbols[i][1] != section}
        if len(refs) != 1:
            raise ValueError(f"Expected one {prefix} section referenced from {section}")
        return refs.pop()

    for fn in unit["functions"]:
        va = int(fn["va"], 16)
        if va in verify.PENDING:
            continue
        name = fn.get("symbol", fn["name"])
        sec, pos = defined.get(name) or defined["_" + name]
        length = int(fn["end_va"], 16) - va
        raw = sections[sec][0]
        if pos or length <= 0 or len(raw) < length or raw[length:].strip(b"\x90"):
            raise ValueError(f"Unexpected function extent at {va:#x}")
        locations = {sec: va}
        if va in verify.HANDLERS:
            thunk = reference(sec, "$L")
            info = reference(thunk, "$T")
            locations[thunk], locations[info] = verify.HANDLERS[va]
        # Include the compiler's complete aligned COMDAT and associated EH records.
        for index, address in locations.items():
            image.contribution(obj, weak, index, address, local, locations)
            if index != sec and index == thunk:
                image.align_contribution(".text$x", address - pe.BASE, len(sections[index][0]))
        # /O1 CRT code has no compiler NOP tail. The next imports start
        # on a word boundary (CIpow) or at the next paragraph (TIFFClose).
        if "align_next" in fn:
            end = va + len(raw)
            pad = vc6_pe.align(end, fn["align_next"]) - end
            if pad:
                image.place(image.offset(end, pad), b"\xcc" * pad)
    for name, address, size in data_items(stem, defined, local):
        sec, pos = defined[name]
        image.contribution(obj, weak, sec, address, local, {}, pos, size)

    def aligned_data(sec, address, locations):
        image.contribution(obj, weak, sec, address, local, locations)
        size = len(sections[sec][0])
        pad = vc6_pe.align(size, 8) - size
        if pad:
            image.place(image.offset(address + size, pad), bytes(pad))

    for sec, address in verify.type_sections(obj, stem, local):
        aligned_data(sec, address, {})
    for _, sec, address, body, va in verify.seh_sections(unit, obj):
        aligned_data(sec, address, {body: va})
    return verify.initializers(obj, local)


def link(config, layout, root=DECOMP_ROOT, crt_library=None):
    if int(config["image_base"], 16) != pe.BASE:
        raise ValueError("Incorrect RendOGL image base")
    image = Image(layout)
    known = verify.addresses(config)
    pe.metadata(image, known, root)
    if crt_library is not None:
        shineeng_crt.link_helpers(image, known, crt_library, ("__chkstk",))
    initializers = {}
    for unit in config["units"]:
        try:
            slots = link_unit(image, unit, known)
        except (ValueError, KeyError) as err:
            raise ValueError(f"{unit['source']}: {err}") from err
        if slots:
            initializers[Path(unit["source"]).stem] = slots
    if image.used_literals != image.literals.keys() or image.used_overrides != image.overrides.keys():
        raise ValueError("Unused literal placement or override")
    order = config["crt_order"]
    if len(set(order)) != len(order) or set(order) != initializers.keys():
        raise ValueError("Missing or unexpected CRT initializer unit")
    pointers = [p for stem in order for p in initializers[stem]]
    image.place(0x9c000, struct.pack("<28I", 0, *pointers, 0))
    image.sites.update(pe.BASE + 0x9c004 + 4*i for i in range(len(pointers)))
    # The variable-length blocks shift as sites are recovered. Reserve the
    # directory until it can be constructed completely from generated fixups.
    reloc = vc6_pe.relocations(image.sites, pe.BASE)
    if len(reloc) == pe.RELOC_SIZE:
        image.place(pe.SECTIONS[".reloc"][3], reloc)
    elif len(reloc) > pe.RELOC_SIZE:
        raise ValueError("Too many base relocations")
    return image


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--partial", action="store_true", help="allow gaps for development checks")
    parser.add_argument("--gaps", type=Path, help="write unassigned file ranges as JSON")
    parser.add_argument("--output", type=Path, help="create a DLL only after complete byte equality")
    parser.add_argument("--crt-library", type=Path, help="VC98 SP6 msvcrt.lib containing __chkstk")
    args = parser.parse_args()
    config = json.loads(CONFIG_PATH.read_text())
    layout = json.loads((DECOMP_ROOT / "config/rendogl_literals.json").read_text())
    library = args.crt_library or DECOMP_ROOT / "tools/shineeng-crt/msvcrt.lib"
    if args.partial and args.crt_library is None and not library.is_file():
        print("VC98 msvcrt.lib unavailable; leaving __chkstk unassigned")
        library = None
    image = link(config, layout, crt_library=library)
    original = (DECOMP_ROOT / config["binary"]).read_bytes()
    if hashlib.sha256(original).hexdigest() != config["sha256"]:
        raise SystemExit("Incorrect RendOGL reference image")
    count = vc6_link.compare(image, original)
    gaps = image.holes()
    if args.gaps:
        with args.gaps.open("x") as out:
            json.dump([dict(start=hex(i), end=hex(j), size=j-i) for i, j in gaps], out, indent=2)
            out.write("\n")
    for name, (_, _, raw, pos, _) in pe.SECTIONS.items():
        print(f"{name}: {sum(image.assigned[pos:pos+raw])}/{raw} file bytes")
    print(f"RendOGL: {sum(image.assigned)}/{len(original)} file bytes assigned and equal; "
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
