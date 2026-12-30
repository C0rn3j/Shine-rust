#!/usr/bin/env python3
"""Check ShineEng COFF code and initializer order at the original link addresses."""

import hashlib
import json
import re
import struct
from bisect import bisect_left

from diff_func import DECOMP_ROOT, obj_path_for
from verify_rendogl import read_coff, verify


def bind(table, name, address):
    if table.setdefault(name, address) != address:
        raise ValueError(f"{name}: conflicting addresses {table[name]:#x} and {address:#x}")


def global_addresses(config, layout):
    known = {name: int(va, 16) for name, va in layout["symbols"].items()}
    # These are C-linkage callbacks. Use the actual registered entry, even
    # when the analysis inventory gives two different functions the same name.
    header = DECOMP_ROOT / "src/ShineEng/registration_targets.h"
    for name, va in re.findall(r"__cdecl (\w+)\([^;]*\);\s*// ([\da-f]{8})", header.read_text()):
        bind(known, "_" + name, int(va, 16))
    for unit in config["units"]:
        for fn in unit["functions"]:
            symbol = fn["symbol"]
            if not symbol.startswith("_$E"):
                bind(known, symbol, int(fn["va"], 16))
    return known


def unit_addresses(unit, obj, known, guards):
    _, symbols = obj
    local = known.copy()
    for fn in unit["functions"] + unit.get("data", []):
        bind(local, fn["symbol"], int(fn["va"], 16))
    # VC6 numbers _$E helpers and _$S data independently in each .obj.
    # The guard is a byte in .bss; _$S also labels .CRT$XCU slots.
    source = unit["source"]
    if source in guards:
        bss = {sec for name, sec, _ in symbols.values() if name == ".bss"}
        names = {name for name, sec, _ in symbols.values()
                 if sec in bss and name.startswith("_$S")}
        if len(names) != 1:
            raise ValueError(f"{source}: expected one destructor guard, found {names}")
        bind(local, names.pop(), int(guards[source], 16))
    return local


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


def verify_unwind(fn, obj, local, image, base, sites=None):
    """Resolve the VC6 function's .text$x and .xdata$x, including cleanup calls."""
    sections, symbols = obj
    names = {sec: name for name, sec, _ in symbols.values() if name.startswith(".")}
    (body,) = [sec for name, sec, value in symbols.values()
               if name == fn["symbol"] and sec > 0 and not value]
    handlers = {symbols[i] for _, i, kind in sections[body][1]
                if kind == 6 and names.get(symbols[i][1]) == ".text$x"}
    if not handlers and "eh" not in fn:
        return 0, 0
    if len(handlers) != 1 or "eh" not in fn:
        raise ValueError(f"{fn['va']}: missing or ambiguous exception handler")
    label, thunk, entry = handlers.pop()
    infos = {symbols[i][1] for _, i, kind in sections[thunk][1]
             if kind == 6 and names.get(symbols[i][1]) == ".xdata$x"}
    if len(infos) != 1:
        raise ValueError(f"{fn['va']}: missing or ambiguous exception metadata")
    info = infos.pop()
    locations = {body: int(fn["va"], 16), thunk: int(fn["eh"]["code"], 16),
                 info: int(fn["eh"]["data"], 16)}
    if entry >= len(sections[thunk][0]):
        raise ValueError(f"{fn['va']}: handler label outside code section")
    bind(local, label, locations[thunk] + entry)
    for sec in (thunk, info):
        data, records = sections[sec]
        start = locations[sec]
        linked = bytearray(data)
        for pos, index, kind in records:
            name, target_sec, offset = symbols[index]
            if kind not in (6, 20) or pos + 4 > len(data):
                raise ValueError(f"{fn['va']}: invalid unwind relocation at {pos:#x}")
            if target_sec in locations:
                target = locations[target_sec] + offset
            elif name in local:
                target = local[name]
            else:
                raise ValueError(f"{fn['va']}: unresolved unwind reference {name}")
            if kind == 20:
                target -= start + pos + 4
            addend, = struct.unpack_from("<I", data, pos)
            struct.pack_into("<I", linked, pos, (target + addend) & 0xFFFFFFFF)
        if not data or start < base or linked != image[start - base:start - base + len(data)]:
            raise ValueError(f"{fn['va']}: unwind mismatch at {start:#x}")
        if sites is not None:
            check_section_sites(sites, start, len(data), records, symbols)
    return len(sections[thunk][0]), len(sections[info][0])


def verify_data(unit, obj, local, image, base, raw, sites=None):
    """Resolve static pointers, VC6 SEH scope records and vtables."""
    sections, symbols = obj
    symtab, = struct.unpack_from("<I", raw, 8)
    starts = {}
    for fn in unit["functions"]:
        for name, sec, value in symbols.values():
            if name == fn["symbol"] and sec > 0 and not value:
                starts[sec] = local[name]
    total = 0
    for item in unit["data"]:
        symbol = item["symbol"]
        (sec, start), = [(s, v) for n, s, v in symbols.values() if n == symbol and s > 0]
        data, records = sections[sec]
        end = start + item["size"]
        if end > len(data):
            raise ValueError(f"{symbol}: missing initialized data")
        linked = bytearray(data[start:end])
        for pos, index, kind in records:
            if not start <= pos < end:
                continue
            name, target_sec, offset = symbols[index]
            if kind != 6 or pos + 4 > end:
                raise ValueError(f"{symbol}: invalid data relocation at {pos:#x}")
            if target_sec in starts:
                target = starts[target_sec] + offset
            else:
                # Deleting destructors have a weak vector alias pointing
                # to the scalar implementation in the auxiliary record.
                sym = symtab + 18 * index
                if name not in local and raw[sym + 16:sym + 18] == b"\x69\x01":
                    fallback, = struct.unpack_from("<I", raw, sym + 18)
                    name = symbols[fallback][0]
                target = local[name]
            addend, = struct.unpack_from("<I", data, pos)
            struct.pack_into("<I", linked, pos - start, (target + addend) & 0xFFFFFFFF)
        at = local[symbol] - base
        if at < 0 or image[at:at + len(linked)] != linked:
            raise ValueError(f"{symbol}: data mismatch at {local[symbol]:#x}")
        if sites is not None:
            check_section_sites(sites, local[symbol], len(linked), records, symbols, start)
        total += len(linked)
    return total


def check_exports(image, base, known, definition):
    # ShineEng's export directory and name/address tables reside in .rdata
    # where file offsets equal RVAs. The hash check pins this layout.
    pe, = struct.unpack_from("<I", image, 0x3c)
    directory, = struct.unpack_from("<I", image, pe + 24 + 96)
    first, count, named, funcs, names, ordinals = struct.unpack_from("<6I", image, directory + 16)
    expected = {}
    for i in range(named):
        pos, = struct.unpack_from("<I", image, names + 4 * i)
        name = image[pos:image.index(0, pos)].decode("ascii")
        index, = struct.unpack_from("<H", image, ordinals + 2 * i)
        rva, = struct.unpack_from("<I", image, funcs + 4 * index)
        expected[name] = (first + index, base + rva, rva >= 0x168000)
    declared = {}
    for line in definition.splitlines()[2:]:
        name, ordinal, *rest = line.split()
        declared[name] = (int(ordinal.removeprefix("@")), known["_" + name], rest == ["DATA"])
    if count != len(declared) or declared != expected:
        raise ValueError("Export names, ordinals, types or addresses differ")
    return count


def initializer_targets(obj, local):
    sections, symbols = obj
    for name, sec, _ in symbols.values():
        if name != ".CRT$XCU":
            continue
        data, records = sections[sec]
        if len(data) != len(records) * 4 or any(data):
            raise ValueError("Unexpected CRT initializer table contents")
        for i, (offset, index, kind) in enumerate(sorted(records)):
            if offset != 4 * i or kind != 6:
                raise ValueError(f"Invalid initializer relocation at {offset:#x}")
            yield local[symbols[index][0]]


def check_order(image, base, targets):
    # Linked .data starts at file offset 0x168000, RVA 0x168000.
    original = struct.unpack_from("<450I", image, 0x10168004 - base)
    if len(targets) != len(original):
        raise ValueError(f"Expected {len(original)} initializers, found {len(targets)}")
    for i, (actual, expected) in enumerate(zip(targets, original)):
        if actual != expected:
            raise ValueError(f"Initializer {i}: got {actual:#x}, expected {expected:#x}")


def covered_bytes(ranges, *, allow_overlap=False):
    """Count unique linked bytes; several COFF objects may share a pooled literal."""
    total = end = 0
    for start, length in sorted(ranges):
        if length <= 0 or start < 0:
            raise ValueError(f"Invalid range at {start:#x} of length {length}")
        if start < end and not allow_overlap:
            raise ValueError(f"Overlapping code at {start:#x}")
        total += max(0, start + length - max(end, start))
        end = max(end, start + length)
    return total


def main():
    config = json.loads((DECOMP_ROOT / "config/shineeng_symbols.json").read_text())
    layout = json.loads((DECOMP_ROOT / "config/shineeng_addresses.json").read_text())
    image = (DECOMP_ROOT / config["binary"]).read_bytes()
    if hashlib.sha256(image).hexdigest() != config["sha256"]:
        raise SystemExit("ShineEng.dll SHA-256 mismatch")
    base = int(config["image_base"], 16)
    sites = highlow_sites(image, base)
    known = global_addresses(config, layout)
    targets = []
    code, unwind, data = [], [], []
    fixes = 0
    for unit in config["units"]:
        obj = read_coff(obj_path_for(unit))
        sections, symbols = obj
        bodies = {n: s for n, s, v in symbols.values() if s > 0 and not v}
        local = unit_addresses(unit, obj, known, layout["destructor_guards"])
        if unit.get("data"):
            verify_data(unit, obj, local, image, base, obj_path_for(unit).read_bytes(), sites)
            data.extend((int(item["va"], 16), item["size"]) for item in unit["data"])
        targets.extend(initializer_targets(obj, local))
        for fn in unit["functions"]:
            try:
                cleanup, metadata = verify_unwind(fn, obj, local, image, base, sites)
                if cleanup:
                    unwind.append((int(fn["eh"]["code"], 16), cleanup))
                    data.append((int(fn["eh"]["data"], 16), metadata))
                length, records = verify(fn, obj, local, image, base)
                body = bodies[fn["symbol"]]
                check_section_sites(sites, int(fn["va"], 16), length, sections[body][1], symbols)
            except ValueError as exc:
                raise SystemExit(f"{unit['source']} {fn['va']}: {exc}") from exc
            code.append((int(fn["va"], 16), length))
            fixes += records
    size = covered_bytes(code)
    unwind_size = covered_bytes(code + unwind) - size
    data_size = covered_bytes(data, allow_overlap=True)
    check_order(image, base, targets)
    check_sites(sites, 0x10168004, 4 * len(targets), range(0, 4 * len(targets), 4))
    definition = (DECOMP_ROOT / "src/ShineEng/ShineEng.def").read_text()
    exports = check_exports(image, base, known, definition)
    checked = {site for start, length in code + unwind + data + [(0x10168004, 4 * len(targets))]
               for site in sites[bisect_left(sites, start):bisect_left(sites, start + length)]}
    print(f"ShineEng: {len(code)} functions, {size} bytes identical after {fixes} fixups; "
          f"{unwind_size} unwind code bytes, {data_size} data bytes, {exports} exports mapped; "
          f"{len(targets)}/450 CRT initializers in order; "
          f"{len(checked)}/{len(sites)} PE HIGHLOW sites verified")


if __name__ == "__main__":
    main()
