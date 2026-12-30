#!/usr/bin/env python3
"""Check ShineEng COFF code and initializer order at the original link addresses."""

import hashlib
import json
import re
import struct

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
    for fn in unit["functions"]:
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
    # Linked .data starts at file offset 0x168000, RVA 0x168000. Gaps are
    # unimplemented initializers; the reconstructed subset must stay in order.
    original = struct.unpack_from("<450I", image, 0x10168004 - base)
    remaining = iter(original)
    for target in targets:
        if target not in remaining:
            raise ValueError(f"Initializer {target:#x} absent or out of order")


def main():
    config = json.loads((DECOMP_ROOT / "config/shineeng_symbols.json").read_text())
    layout = json.loads((DECOMP_ROOT / "config/shineeng_addresses.json").read_text())
    image = (DECOMP_ROOT / config["binary"]).read_bytes()
    if hashlib.sha256(image).hexdigest() != config["sha256"]:
        raise SystemExit("ShineEng.dll SHA-256 mismatch")
    base = int(config["image_base"], 16)
    known = global_addresses(config, layout)
    targets = []
    count = size = fixes = 0
    for unit in config["units"]:
        obj = read_coff(obj_path_for(unit))
        local = unit_addresses(unit, obj, known, layout["destructor_guards"])
        targets.extend(initializer_targets(obj, local))
        for fn in unit["functions"]:
            try:
                length, records = verify(fn, obj, local, image, base)
            except ValueError as exc:
                raise SystemExit(f"{unit['source']} {fn['va']}: {exc}") from exc
            count += 1
            size += length
            fixes += records
    check_order(image, base, targets)
    print(f"ShineEng: {count} functions, {size} bytes identical after {fixes} fixups; "
          f"{len(targets)}/450 CRT initializers in order")


if __name__ == "__main__":
    main()
