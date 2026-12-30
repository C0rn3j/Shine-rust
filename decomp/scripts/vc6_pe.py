"""VC6 PE32 headers, import and export directories, and i386 relocations."""

import re
import struct
from itertools import groupby
from struct import pack


PAGE = 0x1000


def align(n, boundary):
    return (n + boundary - 1) & -boundary


def padded(data, boundary):
    return data.ljust(align(len(data), boundary), b"\0")


def dos_header(linker, records, pe_offset):
    # Use the toolchain's standard DOS stub. Rich records preserve the
    # original product IDs, compiler builds and counts in link order.
    stub = bytearray(linker[:128])
    if stub[:2] != b"MZ" or b"This program cannot be run in DOS mode." not in stub:
        raise ValueError("VC6 linker DOS stub missing")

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
    if len(stub) > pe_offset:
        raise ValueError("Rich records exceed the DOS stub reservation")
    stub += bytes(pe_offset - len(stub))
    struct.pack_into("<I", stub, 60, len(stub))
    return stub


def headers(linker, directories, records, sections, base, timestamp, entry, pe_offset):
    out = dos_header(linker, records, pe_offset)
    out += pack("<4sHHIIIHH", b"PE", 0x14c, len(sections), timestamp, 0, 0, 224, 0x210e)
    image_size = align(max(rva + size for size, rva, *_ in sections.values()), PAGE)
    data_rva = sections[".rdata"][1]
    out += pack("<HBB9I", 0x10b, 6, 0, data_rva - PAGE, image_size - data_rva, 0,
                entry, PAGE, data_rva, base, PAGE, PAGE)
    out += pack("<6H4I2H6I", 4, 0, 0, 0, 4, 0, 0, image_size, PAGE, 0, 2, 0,
                0x100000, PAGE, 0x100000, PAGE, 0, 16)
    for index in range(16):
        out += pack("<II", *directories.get(index, (0, 0)))
    for name, (size, rva, length, offset, flags) in sections.items():
        out += pack("<8sIIIIIIHHI", name.encode(), size, rva, length, offset, 0, 0, 0, 0, flags)
    return padded(out, PAGE)


def imports(manifest, base, iat, directory):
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
        elif line.startswith("continue "):
            dll = line.split()[1]
            if dll not in libraries:
                raise ValueError(f"Unknown library {dll}")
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
    table_rva = directory + 20 * (len(libraries) + 1)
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
            addresses[dll, name] = base + iat + len(table)
            table += pack("<I", value if value & 0x80000000 else pool_rva + value)
        table += bytes(4)
    descriptors = bytearray()
    for dll in libraries:
        offset = offsets[dll]
        descriptors += pack("<5I", table_rva + offset, 0, 0, pool_rva + names[dll], iat + offset)
    descriptors += bytes(20)
    return table, descriptors, pool, addresses


def check_imports(known, addresses, aliases=None):
    # Verify the IAT labels used by the compiled objects, including stdcall
    # decoration and any ordinal-only imports.
    slots = {address: name for (_, name), address in addresses.items()}
    for symbol, address in known.items():
        if symbol.startswith("__imp__"):
            name = re.sub(r"@\d+$", "", symbol[7:])
            name = (aliases or {}).get(name, name)
            if slots.get(address) != name:
                raise ValueError(f"{symbol} does not match import at {address:#x}")


def exports(definition, known, base, timestamp, directory):
    library, keyword, *lines = definition.splitlines()
    if keyword != "EXPORTS":
        raise ValueError("Expected EXPORTS")
    dll = library.split()[1]
    if not dll.lower().endswith(".dll"):
        dll += ".dll"
    names = {}
    for line in lines:
        name, ordinal, *_ = line.split()
        names[name] = int(ordinal[1:]) - 1
    count = len(names)
    if sorted(names.values()) != list(range(count)):
        raise ValueError("Expected consecutive export ordinals")
    eat = directory + 40
    strings = eat + 10 * count
    buf = bytearray(pack("<IIHH7I", 0, timestamp, 0, 0, strings, 1, count, count,
                         eat, eat + 4 * count, eat + 8 * count))
    pool = bytearray(dll.encode() + b"\0")
    offsets = {}
    for name in sorted(names, key=names.get):
        buf += pack("<I", known["_" + name] - base)
        offsets[name] = strings + len(pool)
        pool += name.encode() + b"\0"
    for name in sorted(names):
        buf += pack("<I", offsets[name])
    for name in sorted(names):
        buf += pack("<H", names[name])
    return buf + pool


def relocations(sites, base):
    out = bytearray()
    for page, block in groupby(sorted(sites), key=lambda x: (x - base) & -PAGE):
        entries = [0x3000 | (site & 4095) for site in block]
        if len(set(entries)) != len(entries):
            raise ValueError(f"Duplicate relocation on page {page:#x}")
        if len(entries) % 2:
            entries.append(0)
        out += pack("<II", page, 8 + len(entries) * 2)
        out += pack(f"<{len(entries)}H", *entries)
    return out
