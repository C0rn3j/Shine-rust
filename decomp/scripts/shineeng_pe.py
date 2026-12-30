"""Reconstruct the PE32 structures emitted by the ShineEng VC6 link."""

import re
import struct
from itertools import groupby
from struct import pack


BASE = 0x10000000
TIMESTAMP = 0x3bf538f0
PAGE = 0x1000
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


def align(n, boundary):
    return (n + boundary - 1) & -boundary


def padded(data, boundary):
    return data.ljust(align(len(data), boundary), b"\0")


def dos_header(linker):
    # Use the toolchain's standard DOS stub. Rich records preserve the
    # original product IDs, compiler builds and counts in link order.
    stub = bytearray(linker[:128])
    if stub[:2] != b"MZ" or b"This program cannot be run in DOS mode." not in stub:
        raise ValueError("VC6 linker DOS stub missing")
    records = [
        (12, 7291, 9), (11, 8797, 3), (14, 7299, 3), (10, 8797, 4),
        (4, 8797, 2), (28, 8830, 2), (4, 8168, 4), (0, 0, 3),
        (19, 8034, 17), (1, 0, 236), (5, 8447, 1), (10, 8799, 1),
        (11, 8799, 285), (6, 1735, 1), (4, 8447, 8),
    ]

    def rol(word, count):
        count &= 31
        return (word << count | word >> (32 - count)) & 0xffffffff

    key = len(stub) + sum(rol(v, i) for i, v in enumerate(stub) if not 60 <= i < 64)
    words = [int.from_bytes(b"DanS", "little"), 0, 0, 0]
    for product, build, count in records:
        tag = product << 16 | build
        key += rol(tag, count)
        words.extend((tag, count))
    key &= 0xffffffff
    stub += b"".join(pack("<I", word ^ key) for word in words) + pack("<4sI", b"Rich", key)
    stub += bytes(8)
    struct.pack_into("<I", stub, 60, len(stub))
    return stub


def headers(linker, directories):
    out = dos_header(linker)
    out += pack("<4sHHIIIHH", b"PE", 0x14c, len(SECTIONS), TIMESTAMP, 0, 0, 224, 0x210e)
    image_size = align(RELOCS + SECTIONS[".reloc"][0], PAGE)
    out += pack("<HBB9I", 0x10b, 6, 0, SECTIONS[".text"][2], image_size - IAT, 0,
                0x150c9b, PAGE, IAT, BASE, PAGE, PAGE)
    out += pack("<6H4I2H6I", 4, 0, 0, 0, 4, 0, 0, image_size, PAGE, 0, 2, 0,
                0x100000, PAGE, 0x100000, PAGE, 0, 16)
    for index in range(16):
        out += pack("<II", *directories.get(index, (0, 0)))
    for name, (size, rva, length, offset, flags) in SECTIONS.items():
        out += pack("<8sIIIIIIHHI", name.encode(), size, rva, length, offset, 0, 0, 0, 0, flags)
    return padded(out, PAGE)


def imports(manifest):
    """Keep descriptor order, name-pool order and sorted thunk order distinct."""
    libraries = {}
    pool = bytearray()
    names = {}
    for line in manifest.splitlines():
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        if line.startswith("[") and line.endswith("]"):
            dll = line[1:-1]
            if dll in libraries:
                raise ValueError(f"Duplicate library {dll}")
            libraries[dll] = {}
        elif line == "DLL":
            names[dll] = len(pool)
            pool += padded(dll.encode() + b"\0", 2)
        elif line.startswith("unused "):
            pool += padded(line.split()[1].encode() + b"\0", 2)
        else:
            slot, hint, name = line.split()
            slot = int(slot)
            if slot in libraries[dll]:
                raise ValueError(f"Duplicate import slot {dll}:{slot}")
            if hint == "ordinal":
                value = 0x80000000 | int(name)
                name = "#" + name
            else:
                value = len(pool)
                pool += pack("<H", int(hint)) + padded(name.encode() + b"\0", 2)
            libraries[dll][slot] = (name, value)
    table_rva = IMPORTS + 20 * (len(libraries) + 1)
    pool_rva = table_rva + sum(4 * (len(slots) + 1) for slots in libraries.values())
    table = bytearray()
    offsets = {}
    addresses = {}
    for dll, slots in sorted(libraries.items()):
        offsets[dll] = len(table)
        if sorted(slots) != list(range(len(slots))) or dll not in names:
            raise ValueError(f"Incomplete import table for {dll}")
        for i in range(len(slots)):
            name, value = slots[i]
            addresses[dll, name] = BASE + IAT + len(table)
            table += pack("<I", value if value & 0x80000000 else pool_rva + value)
        table += bytes(4)
    descriptors = bytearray()
    for dll in libraries:
        offset = offsets[dll]
        descriptors += pack("<5I", table_rva + offset, 0, 0, pool_rva + names[dll], IAT + offset)
    descriptors += bytes(20)
    return table, descriptors, pool, addresses


def check_imports(known, addresses):
    # Verify the IAT labels used by the compiled objects, including stdcall
    # decoration and the two ordinal-only imports.
    slots = {address: name for (_, name), address in addresses.items()}
    for symbol, address in known.items():
        if symbol.startswith("__imp__"):
            name = re.sub(r"@\d+$", "", symbol[7:])
            name = {"InitCommonControls": "#17", "VideoForWindowsVersion": "#2"}.get(name, name)
            if slots.get(address) != name:
                raise ValueError(f"{symbol} does not match import at {address:#x}")


def exports(definition, known):
    library, keyword, *lines = definition.splitlines()
    if keyword != "EXPORTS":
        raise ValueError("Expected EXPORTS")
    dll = library.split()[1] + ".dll"
    names = {}
    for line in lines:
        name, ordinal, *_ = line.split()
        names[name] = int(ordinal[1:]) - 1
    count = len(names)
    if sorted(names.values()) != list(range(count)):
        raise ValueError("Expected consecutive export ordinals")
    eat = EXPORTS + 40
    strings = eat + 10 * count
    buf = bytearray(pack("<IIHH7I", 0, TIMESTAMP, 0, 0, strings, 1, count, count,
                         eat, eat + 4 * count, eat + 8 * count))
    pool = bytearray(dll.encode() + b"\0")
    offsets = {}
    for name in sorted(names, key=names.get):
        buf += pack("<I", known["_" + name] - BASE)
        offsets[name] = strings + len(pool)
        pool += name.encode() + b"\0"
    for name in sorted(names):
        buf += pack("<I", offsets[name])
    for name in sorted(names):
        buf += pack("<H", names[name])
    return buf + pool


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


def relocations(sites):
    out = bytearray()
    for page, block in groupby(sorted(sites), key=lambda x: (x - BASE) & -PAGE):
        entries = [0x3000 | (site & 4095) for site in block]
        if len(set(entries)) != len(entries):
            raise ValueError(f"Duplicate relocation on page {page:#x}")
        if len(entries) % 2:
            entries.append(0)
        out += pack("<II", page, 8 + len(entries) * 2)
        out += pack(f"<{len(entries)}H", *entries)
    return out
