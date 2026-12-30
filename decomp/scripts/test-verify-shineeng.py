#!/usr/bin/env python3
import struct
import unittest

from verify_shineeng import bind, check_order, initializer_targets, unit_addresses


class ShineEngChecks(unittest.TestCase):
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

    def test_initializer_subsequence(self):
        image = struct.pack("<450I", *range(1, 451))
        base = 0x10168004
        check_order(image, base, [1, 10, 450])
        for invalid in [[11, 10], [2, 2], [451]]:
            with self.assertRaises(ValueError):
                check_order(image, base, invalid)


if __name__ == "__main__":
    unittest.main()
