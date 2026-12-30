#!/usr/bin/env python3
import struct
import unittest

from verify_shineeng import (
    bind, check_exports, check_order, check_section_sites, covered_bytes, highlow_sites,
    initializer_targets, unit_addresses, validate_shared_code_sections, verify_data,
    verify_function, verify_unwind,
)


class ShineEngChecks(unittest.TestCase):
    def test_base_relocation_directory(self):
        image = bytearray(512)
        struct.pack_into("<I", image, 0x3c, 64)
        struct.pack_into("<H", image, 64 + 6, 1)
        struct.pack_into("<H", image, 64 + 20, 224)
        struct.pack_into("<II", image, 64 + 24 + 96 + 40, 0x5008, 12)
        struct.pack_into("<III", image, 64 + 24 + 224 + 12, 0x5000, 64, 400)
        struct.pack_into("<IIHH", image, 408, 0x1000, 12, 0x3024, 0)
        self.assertEqual(highlow_sites(image, 0x10000000), [0x10001024])
        for size, second in [(0, 0), (16, 0), (12, 0x3024), (12, 0xa040)]:
            struct.pack_into("<IHH", image, 412, size, 0x3024, second)
            with self.assertRaises(ValueError):
                highlow_sites(image, 0x10000000)

    def test_absolute_relocations_only(self):
        symbols = {0: ("__except_list", 0, 0), 1: ("_data", 2, 0)}
        records = [(0, 1, 6), (4, 0, 6), (8, 1, 6), (12, 1, 20)]
        args = (0x1000, 12, records, symbols, 4)
        check_section_sites([0xffc, 0x1004, 0x100c], *args)
        for wrong in [[], [0x1000, 0x1004], [0x1004, 0x1008]]:
            with self.assertRaises(ValueError):
                check_section_sites(wrong, *args)

    def test_linked_coverage(self):
        self.assertEqual(covered_bytes([(16, 8), (0, 4), (4, 5)]), 17)
        pooled = [(8, 6), (0, 10), (0, 10), (2, 4), (20, 1)]
        self.assertEqual(covered_bytes(pooled, allow_overlap=True), 15)
        for invalid in [pooled, [(0, 5), (4, 2)], [(4, 0)], [(4, -1)]]:
            with self.assertRaises(ValueError):
                covered_bytes(invalid)

    def test_local_helpers_and_guard(self):
        known = {"_atexit": 0x10150A1B}
        unit = {"source": "a.cpp", "functions": [{"symbol": "_$E4", "va": "0x10006570"}]}
        symbols = {1: (".bss", 1, 0), 2: ("_$S2", 1, 4), 3: ("_$S3", 2, 0)}
        guards = {"a.cpp": "0x102a7b30"}
        local = unit_addresses(unit, ({}, symbols), known, guards)
        self.assertEqual(local["_$S2"], 0x102A7B30)
        self.assertEqual(local["_$E4"], 0x10006570)
        self.assertNotIn("_$S3", local)
        self.assertNotIn("_$E4", known)
        symbols[4] = ("_$S5", 1, 8)
        with self.assertRaises(ValueError):
            unit_addresses(unit, ({}, symbols), known, guards)

    def test_conflicting_address(self):
        known = {}
        bind(known, "_SPI_jnmInit", 0x100041F0)
        with self.assertRaises(ValueError):
            bind(known, "_SPI_jnmInit", 0x10132310)

    def test_initializer_relocations(self):
        symbols = {0: (".CRT$XCU", 1, 0), 1: ("_$E4", 2, 0), 2: ("_$E9", 3, 0)}
        known = {"_$E4": 0x10006570, "_$E9": 0x10007190}
        section = {1: (bytes(8), [(4, 2, 6), (0, 1, 6)])}
        self.assertEqual(list(initializer_targets((section, symbols), known)), list(known.values()))
        for records in [[(0, 1, 6)], [(0, 1, 6), (4, 2, 20)], [(4, 1, 6), (4, 2, 6)]]:
            with self.assertRaises(ValueError):
                list(initializer_targets(({1: (bytes(8), records)}, symbols), known))

    def test_initializer_table(self):
        image = struct.pack("<450I", *range(1, 451))
        base = 0x10168004
        targets = list(range(1, 451))
        check_order(image, base, targets)
        for invalid in [targets[1:], targets + [451], [2, 1] + targets[2:], [2] + targets[1:]]:
            with self.assertRaises(ValueError):
                check_order(image, base, invalid)

    def test_scope_record(self):
        unit = {"functions": [{"symbol": "_fn"}],
                "data": [{"symbol": "$T1", "size": 12}]}
        symbols = {0: ("_fn", 1, 0), 1: ("$L1", 1, 16), 2: ("$L2", 1, 28), 3: ("$T1", 2, 0)}
        sections = {2: (struct.pack("<iII", -1, 0, 0), [(4, 1, 6), (8, 2, 6)])}
        image = struct.pack("<iII", -1, 0x1010, 0x101c)
        args = (unit, (sections, symbols), {"_fn": 0x1000, "$T1": 0x2000}, image, 0x2000, bytes(20))
        self.assertEqual(verify_data(*args), 12)
        symbols[1] = ("$L1", 1, 17)
        with self.assertRaises(ValueError):
            verify_data(*args)

    def test_vtable_with_complete_object_locator(self):
        name = "??_7type_info@@6B@"
        item = {"symbol": name, "va": "0x2000", "size": 8, "locator_size": 4}
        unit = {"source": "type.cpp", "functions": [], "data": [item]}
        symbols = {0: (name, 1, 4), 1: ("locator", 2, 0), 2: ("destructor", 0, 0)}
        obj = ({1: (bytes(8), [(0, 1, 6), (4, 2, 6)])}, symbols)
        local = unit_addresses(unit, obj, {"locator": 0x2100, "destructor": 0x1200}, {})
        self.assertEqual(local[name], 0x2004)
        image = struct.pack("<II", 0x2100, 0x1200)
        args = (unit, obj, local, image, 0x2000, bytes(80))
        self.assertEqual(verify_data(*args, [0x2000, 0x2004]), 8)
        with self.assertRaises(ValueError):
            verify_data(*args, [0x2004])
        symbols[0] = (name, 1, 0)
        with self.assertRaisesRegex(ValueError, "locator prefix"):
            verify_data(*args)

    def test_cpp_cleanup_and_unwind_map(self):
        fn = {"symbol": "_ctor", "va": "0x1000", "eh": {"code": "0x1010", "data": "0x1020"}}
        symbols = {0: ("_ctor", 1, 0), 1: (".text$x", 2, 0), 2: (".xdata$x", 3, 0),
                   3: ("$L1", 2, 4), 4: ("$T1", 3, 0), 5: ("cleanup", 0, 0),
                   6: ("$L2", 2, 0)}
        sections = {1: (bytes(4), [(0, 3, 6)]),
                    2: (bytes(8), [(0, 5, 20), (4, 4, 6)]),
                    3: (bytes(4), [(0, 6, 6)])}
        image = bytearray(36)
        struct.pack_into("<II", image, 16, 0x2000 - 0x1014, 0x1020)
        struct.pack_into("<I", image, 32, 0x1010)
        local = {"cleanup": 0x2000}
        args = (fn, (sections, symbols), local, image, 0x1000)
        self.assertEqual(verify_unwind(*args), (8, 4))
        self.assertEqual(local["$L1"], 0x1014)
        for i in [16, 20, 32]:
            image[i] ^= 1
            with self.assertRaises(ValueError):
                verify_unwind(*args)
            image[i] ^= 1
        del fn["eh"]
        with self.assertRaises(ValueError):
            verify_unwind(*args)

    def test_weak_destructor_alias(self):
        unit = {"functions": [], "data": [{"symbol": "vtable", "size": 4}]}
        symbols = {0: ("vector", 0, 0), 2: ("scalar", 0, 0), 3: ("vtable", 4, 0)}
        sections = {4: (bytes(4), [(0, 0, 6)])}
        raw = bytearray(56)
        struct.pack_into("<I", raw, 8, 20)
        struct.pack_into("<BBII", raw, 36, 105, 1, 2, 2)
        image = struct.pack("<I", 0x1010)
        known = {"scalar": 0x1010, "vtable": 0x2000}
        self.assertEqual(verify_data(unit, (sections, symbols), known, image, 0x2000, raw), 4)
        known["vector"] = 0x1020
        with self.assertRaises(ValueError):
            verify_data(unit, (sections, symbols), known, image, 0x2000, raw)

    def test_export_ordinals_and_data(self):
        image = bytearray(400)
        struct.pack_into("<I", image, 0x3c, 64)
        struct.pack_into("<I", image, 64 + 24 + 96, 200)
        struct.pack_into("<6I", image, 216, 1, 2, 2, 240, 248, 256)
        struct.pack_into("<4I2H", image, 240, 0x1010, 0x200000, 260, 265, 1, 0)
        image[260:268] = b"data\0fn\0"
        args = (image, 0x10000000, {"_data": 0x10200000, "_fn": 0x10001010})
        definition = "LIBRARY test\nEXPORTS\nfn @1\ndata @2 DATA\n"
        self.assertEqual(check_exports(*args, definition), 2)
        for invalid in [definition.replace(" DATA", ""), definition.replace("@1", "@2")]:
            with self.assertRaises(ValueError):
                check_exports(*args, invalid)

    def test_shared_code_section_verification(self):
        # Two functions packed into one COFF .text section; second has dir32 at offset +1.
        code = b"\x55\x90\x90\xc3" + b"\xa1\x00\x00\x00\x00\xc3"
        records = [(5, 3, 6)]
        symbols = {
            0: (".text", 1, 0),
            1: ("_first", 1, 0),
            2: ("_second", 1, 4),
            3: ("_global", 0, 0),
        }
        obj = ({1: (code, records)}, symbols)
        unit = {
            "source": "mix.asm",
            "functions": [
                {"name": "first", "symbol": "_first", "va": "0x1000", "end_va": "0x1004"},
                {"name": "second", "symbol": "_second", "va": "0x1004", "end_va": "0x100a"},
            ],
        }
        image = bytearray(b"\x55\x90\x90\xc3" + b"\xa1" + struct.pack("<I", 0x2000) + b"\xc3")
        local = {"_global": 0x2000}
        shared = validate_shared_code_sections(unit, obj)
        self.assertEqual(shared, {1: 0x1000})
        self.assertEqual(
            verify_function(unit["functions"][0], obj, local, image, 0x1000, [0x1005], shared),
            (4, 0),
        )
        self.assertEqual(
            verify_function(unit["functions"][1], obj, local, image, 0x1000, [0x1005], shared),
            (6, 1),
        )
        self.assertEqual(verify_unwind(unit["functions"][1], obj, local, image, 0x1000), (0, 0))
        # Extra HIGHLOW site fails.
        with self.assertRaises(ValueError):
            verify_function(unit["functions"][1], obj, local, image, 0x1000, [0x1005, 0x1008], shared)
        # Byte mismatch fails.
        image[9] ^= 1
        with self.assertRaises(ValueError):
            verify_function(unit["functions"][1], obj, local, image, 0x1000, [0x1005], shared)
        # Gap between functions fails validation.
        gapped = {
            "source": "mix.asm",
            "functions": [
                {"name": "first", "symbol": "_first", "va": "0x1000", "end_va": "0x1003"},
                {"name": "second", "symbol": "_second", "va": "0x1004", "end_va": "0x100a"},
            ],
        }
        with self.assertRaisesRegex(ValueError, "noncontiguous"):
            validate_shared_code_sections(gapped, obj)


if __name__ == "__main__":
    unittest.main()
