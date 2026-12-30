"""Compare VC6 COFF absolute addresses with the loader's PE32 rebasing sites."""

import struct
from bisect import bisect_left


def highlow_sites(image, base):
    """Read the PE32 base relocation directory, which has a distinct raw offset."""
    pe, = struct.unpack_from("<I", image, 0x3c)
    count, = struct.unpack_from("<H", image, pe + 6)
    optional_size, = struct.unpack_from("<H", image, pe + 20)
    rva, size = struct.unpack_from("<II", image, pe + 24 + 96 + 5 * 8)
    for i in range(count):
        header = pe + 24 + optional_size + i * 40
        start, length, raw = struct.unpack_from("<III", image, header + 12)
        if start <= rva and rva + size <= start + length:
            pos = raw + rva - start
            break
    else:
        raise ValueError("Missing PE base relocation directory")
    end = pos + size
    if not size or end > len(image):
        raise ValueError("Invalid PE base relocation directory")
    sites = set()
    while pos < end:
        if end - pos < 8:
            raise ValueError(f"Truncated PE relocation block at {pos:#x}")
        page, block = struct.unpack_from("<II", image, pos)
        if block < 8 or block % 4 or pos + block > end:
            raise ValueError(f"Invalid PE relocation block at {pos:#x}")
        for entry, in struct.iter_unpack("<H", image[pos + 8:pos + block]):
            kind = entry >> 12
            if not kind:  # IMAGE_REL_BASED_ABSOLUTE padding
                continue
            site = base + page + (entry & 0xfff)
            if kind != 3 or site in sites:
                raise ValueError(f"Unexpected PE relocation at {site:#x}")
            sites.add(site)
        pos += block
    return sorted(sites)


def check_sites(sites, address, length, offsets):
    """Require the same rebasing behavior, including the absence of extra sites."""
    left = bisect_left(sites, address)
    right = bisect_left(sites, address + length)
    expected = sites[left:right]
    actual = sorted(address + offset for offset in offsets)
    if expected != actual:
        raise ValueError(f"{address:#x}: PE HIGHLOW mismatch, "
                         f"missing {sorted(set(expected) - set(actual))}, "
                         f"extra {sorted(set(actual) - set(expected))}")


def check_section_sites(sites, address, length, records, symbols, start=0):
    # __except_list is an absolute FS offset, not an image pointer.
    check_sites(sites, address, length, (
        pos - start for pos, index, kind in records
        if start <= pos < start + length and kind == 6 and symbols[index][0] != "__except_list"
    ))
