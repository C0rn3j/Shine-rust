"""Section layout and VC6 link metadata for RendOGL.dll."""

import struct
import vc6_pe

BASE = 0x20000000
TIMESTAMP = 0x3bf52db0
IAT = 0x8f000
IMPORTS = 0x9a8e0
EXPORTS = 0x9b310
RELOCS = 0x591000
RELOC_SIZE = 0xede8
# Virtual size, RVA, raw size, file position, characteristics. The unprefixed
# text/data segments contain procedural effects and are separate from .text/.data.
SECTIONS = {
    ".text":  (0x08c652, 0x001000, 0x8d000, 0x01000, 0x60000020),
    "text":   (0x0009b5, 0x08e000, 0x01000, 0x8e000, 0x60000020),
    ".rdata": (0x00c367, 0x08f000, 0x0d000, 0x8f000, 0x40000040),
    ".data":  (0x4e3534, 0x09c000, 0x13000, 0x9c000, 0xc0000040),
    "data":   (0x010b95, 0x580000, 0x11000, 0xaf000, 0xc0000040),
    ".reloc": (0x01394c, RELOCS,   0x14000, 0xc0000, 0x42000040),
}
RICH = [
    (14, 7299, 2), (11, 8797, 3), (12, 7291, 9), (10, 8797, 5),
    (4, 8797, 2), (4, 8168, 4), (19, 8034, 9), (1, 0, 128),
    (11, 8966, 7), (5, 8447, 2), (11, 8799, 85), (4, 8447, 8),
]


def import_jumps(image, known, imports):
    """Generate import-library JMPs for calls that do not use dllimport."""
    def jump(rva, library, name, symbol=None):
        symbol = symbol or (name if name.startswith("?") else "_" + name)
        if known.setdefault(symbol, BASE + rva) != BASE + rva:
            raise ValueError(f"Incorrect import jump for {symbol}")
        image.place(rva, struct.pack("<BBI", 0xff, 0x25, imports[library, name]))
        image.sites.add(BASE + rva + 2)

    jump(0x83610, "Sipl.dll", "iplDeallocateHeader", "_iplDeallocateHeader@4")
    jump(0x83616, "Sipl.dll", "iplResize", "_iplResize@28")
    jump(0x8361c, "Sipl.dll", "iplCreateImageHeader", "_iplCreateImageHeader@56")
    image.align_contribution("import jumps", 0x83610, 18)
    crt = {
        0x8b61c: "__CxxFrameHandler", 0x8b630: "_CxxThrowException", 0x8b636: "_ftol",
        0x8b67a: "floor", 0x8b826: "_CIpow", 0x8b82c: "free", 0x8b832: "_purecall",
        0x8b980: "calloc", 0x8b990: "_setjmp3", 0x8b996: "__CxxLongjmpUnwind",
        0x8b99c: "??1type_info@@UAE@XZ", 0x8b9a2: "__dllonexit", 0x8b9a8: "_except_handler3",
        0x8b9ae: "?terminate@@YAXXZ", 0x8b9b4: "_initterm",
    }
    for rva, name in crt.items():
        jump(rva, "MSVCRT.dll", name, "__CxxThrowException@8" if name == "_CxxThrowException" else None)
    # These groups end at a 16-byte contribution boundary. The first
    # includes the preceding /O1 type_info destructor (28 bytes).
    image.align_contribution("import jumps", 0x8b600, 28 + 6)
    image.align_contribution("import jumps", 0x8b980, 6)

    for i, name in enumerate(("TIFFClose", "_TIFFfree", "_TIFFmalloc", "TIFFGetField", "TIFFOpen")):
        jump(0x8b9e0 + i * 6, "tiff.dll", name)
    jump(0x8b9fe, "ijl15.dll", "#3", "_ijlFree@4")
    jump(0x8ba04, "ijl15.dll", "#4", "_ijlRead@8")
    jump(0x8ba0a, "ijl15.dll", "#2", "_ijlInit@4")
    png = ("read_end", "read_image", "destroy_read_struct", "get_rowbytes", "read_update_info",
           "set_packing", "set_filler", "set_gamma", "get_gAMA", "set_gray_to_rgb", "get_valid",
           "set_expand", "set_strip_16", "get_IHDR", "read_info", "set_read_fn", "create_info_struct",
           "create_read_struct", "check_sig", "error")
    for i, name in enumerate(png):
        jump(0x8ba10 + i * 6, "png.dll", "png_" + name)
    image.align_contribution("import jumps", 0x8b9e0, (8 + len(png)) * 6)


def metadata(image, known, root):
    manifest = (root / "config/rendogl_imports.txt").read_text()
    table, descriptors, pool, imports = vc6_pe.imports(manifest, BASE, IAT, IMPORTS)
    vc6_pe.check_imports(known, imports)
    import_jumps(image, known, imports)
    definition = (root / "src/RendOGL/RendOGL.def").read_text()
    exports = vc6_pe.exports(definition, known, BASE, TIMESTAMP, EXPORTS)
    image.place(IAT, table)
    image.place(IMPORTS, vc6_pe.padded(descriptors + table + pool, 16))
    image.place(EXPORTS, exports)
    directories = {0: (EXPORTS, len(exports)), 1: (IMPORTS, len(descriptors)),
                   5: (RELOCS, RELOC_SIZE), 12: (IAT, len(table))}
    linker = (root / "tools/msvc6.4/Bin/LINK.EXE").read_bytes()
    image.place(0, vc6_pe.headers(linker, directories, RICH, SECTIONS, BASE, TIMESTAMP, 0x8b8e3, 0x110))
    for name, (size, _, raw, pos, _) in SECTIONS.items():
        if name == ".reloc":
            size = RELOC_SIZE
        if size < raw:
            image.place(pos + size, bytes(raw - size))
