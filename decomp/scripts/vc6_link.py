"""Sparse PE32 image, VC6 COMDAT placement and comparison with rebasing checks."""

import re
import struct

from pe_relocations import highlow_sites
from vc6_pe import align


class Image:
    def __init__(self, base, sections):
        self.base = base
        self.sections = sections
        length = max(pos + size for _, _, size, pos, _ in sections.values())
        self.content = bytearray(length)
        self.assigned = bytearray(length)
        self.sites = set()

    def offset(self, address, size):
        rva = address - self.base
        for _, start, raw, pos, _ in self.sections.values():
            if start <= rva and rva + size <= start + raw:
                return pos + rva - start
        raise ValueError(f"COFF contribution outside initialized sections: {address:#x}")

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
        end = rva + size
        if kind in (".text$x", "adjustor thunk", "import jumps"):
            length, start, *_ = self.sections[".text"]
            if size <= 0 or rva % 16 or rva < start or end > start + length:
                label = "handler" if kind == ".text$x" else kind
                raise ValueError(f"Bad {label} contribution at {rva:#x}")
            stop = min(align(end, 16), start + length)
            fill = 0xcc
        elif kind.startswith(("??_C@", "_?functionName@")):
            if rva % 4 or self.content[self.offset(self.base + end - 1, 1)]:
                raise ValueError(f"Bad string contribution at {rva:#x}")
            stop = align(end, 4)
            fill = 0
        else:
            return
        if stop > end:
            self.place(self.offset(self.base + end, stop - end), bytes([fill]) * (stop - end))

    def section(self, obj, weak, section, address, local, locations, start=0, size=None,
                literal_targets=None):
        sections, symbols = obj
        raw, records = sections[section]
        end = len(raw) if size is None else start + size
        if not 0 <= start < end <= len(raw):
            raise ValueError(f"Invalid COFF range {section}:{start}..{end}")
        offset = self.offset(address, end - start)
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
            elif literal_targets is not None and name.startswith(("??_C@", "__real@")):
                target = literal_targets[pos]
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
        self.place(offset, linked)


def compare(image, original):
    if len(image.content) != len(original):
        raise ValueError("File sizes differ")
    for i, (got, expected) in enumerate(zip(image.content, original)):
        if image.assigned[i] and got != expected:
            raise ValueError(f"File offset {i:#x}: linked {got:02x}, expected {expected:02x}")
    expected_sites = set(highlow_sites(original, image.base))
    if image.sites - expected_sites:
        raise ValueError(f"Extra HIGHLOW at {min(image.sites - expected_sites):#x}")
    for site in expected_sites - image.sites:
        offset = image.offset(site, 4)
        if any(image.assigned[offset:offset+4]):
            raise ValueError(f"Missing HIGHLOW at {site:#x}")
    return len(expected_sites)
