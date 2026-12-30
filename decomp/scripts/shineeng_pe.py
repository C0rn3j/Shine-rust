"""Reconstruct the PE32 structures emitted by the ShineEng VC6 link."""

import struct
from struct import pack

import vc6_pe
from vc6_pe import PAGE, align, padded


BASE = 0x10000000
TIMESTAMP = 0x3bf538f0
IAT = 0x156000
IMPORTS = 0x165f68
EXPORTS = 0x167060
RESOURCES = 0x4d6000
RELOCS = 0x4d8000
# Virtual size, RVA, file size, file position, characteristics. VC6 reserves
# more room for .reloc than the number of records in its data directory.
SECTIONS = {
    ".text":  (0x154272, 0x001000, 0x155000, 0x001000, 0x60000020),
    ".rdata": (0x01110a, 0x156000, 0x012000, 0x156000, 0x40000040),
    ".data":  (0x36d1b0, 0x168000, 0x034000, 0x168000, 0xc0000040),
    ".rsrc":  (0x001128, RESOURCES, 0x002000, 0x19c000, 0x40000040),
    ".reloc": (0x023378, RELOCS, 0x024000, 0x19e000, 0x42000040),
}
RICH = [
    (12, 7291, 9), (11, 8797, 3), (14, 7299, 3), (10, 8797, 4),
    (4, 8797, 2), (28, 8830, 2), (4, 8168, 4), (0, 0, 3),
    (19, 8034, 17), (1, 0, 236), (5, 8447, 1), (10, 8799, 1),
    (11, 8799, 285), (6, 1735, 1), (4, 8447, 8),
]


def dos_header(linker):
    return vc6_pe.dos_header(linker, RICH, 0x118)


def headers(linker, directories):
    return vc6_pe.headers(linker, directories, RICH, SECTIONS, BASE, TIMESTAMP, 0x150c9b, 0x118)


def imports(manifest):
    return vc6_pe.imports(manifest, BASE, IAT, IMPORTS)


def check_imports(known, addresses):
    vc6_pe.check_imports(known, addresses, {"InitCommonControls": "#17", "VideoForWindowsVersion": "#2"})


def exports(definition, known):
    return vc6_pe.exports(definition, known, BASE, TIMESTAMP, EXPORTS)


def relocations(sites):
    return vc6_pe.relocations(sites, BASE)


def version_info():
    def wide(text):
        return (text + "\0").encode("utf-16le")

    def block(key, value=b"", text=True, children=()):
        body = padded(bytes(6) + wide(key), 4) + value
        for child in children:
            body = padded(body, 4) + child
        length = len(value) // 2 if text else len(value)
        return pack("<3H", len(body), length, text) + body[6:]

    fields = {
        "Comments": "", "CompanyName": "New Media Generation",
        "FileDescription": "ShineEng", "FileVersion": "1, 0, 0, 1",
        "InternalName": "ShineEng", "LegalCopyright": "Copyright © 1998",
        "LegalTrademarks": "", "OriginalFilename": "ShineEng.dll", "PrivateBuild": "",
        "ProductName": "New Media Generation ShineEng", "ProductVersion": "1, 0, 0, 1",
        "SpecialBuild": "",
    }
    strings = [block(k, wide(v) if v else b"") for k, v in fields.items()]
    table = block("041904b0", children=strings)
    translation = block("Translation", pack("<HH", 0x419, 1200), False)
    fixed = pack("<13I", 0xfeef04bd, 0x10000, 0x10000, 1, 0x10000, 1, 63, 0, 0x40004, 2, 0, 0, 0)
    return block("VS_VERSION_INFO", fixed, False, (
        block("StringFileInfo", children=[table]), block("VarFileInfo", children=[translation])))


def resources(ico):
    """Rebuild the version resource, 32x32 icon and its group directory."""
    if struct.unpack_from("<HHHBBBBHHII", ico) != (0, 1, 1, 32, 32, 0, 0, 1, 24, 3240, 22):
        raise ValueError("Unexpected shine.ico format")
    icon = bytearray(ico[22:])
    if len(icon) != 3240:
        raise ValueError("Invalid icon length")
    # The DLL's 24-bit DIB uses channels expanded from RGB565. The mask
    # and BITMAPINFOHEADER in the existing project icon are unchanged.
    for i in range(40, 40 + 32 * 32 * 3):
        shift = 2 if (i - 40) % 3 == 1 else 3
        icon[i] = (icon[i] >> shift << shift) | (icon[i] >> (8 - shift))
    group = ico[:18] + pack("<H", 1)
    items = [(3, 1, 0x409, icon), (14, 101, 0x409, group), (16, 1, 0x419, version_info())]
    root = 16 + 8 * len(items)
    entries = root + 48 * len(items)
    payload = align(entries + 16 * len(items), 16)
    out = bytearray(payload)
    struct.pack_into("<H", out, 14, len(items))
    for i, (kind, name, lang, _) in enumerate(items):
        second = root + i * 24
        third = second + len(items) * 24
        struct.pack_into("<II", out, 16 + 8 * i, kind, 0x80000000 | second)
        struct.pack_into("<HII", out, second + 14, 1, name, 0x80000000 | third)
        struct.pack_into("<HII", out, third + 14, 1, lang, entries + 16 * i)
    for i in (2, 0, 1):
        data = items[i][-1]
        struct.pack_into("<II", out, entries + i * 16, RESOURCES + len(out), len(data))
        out += padded(data, 8)
    return out
