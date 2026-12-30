#!/usr/bin/env python3
"""Regression tests for the original-address COFF comparison."""

import struct
import unittest

from verify_rendogl import verify


class VerifyTests(unittest.TestCase):
    def setUp(self):
        self.fn = {"name": "Test", "va": "0x1000", "end_va": "0x100e"}
        self.symbols = {
            1: ("_Test", 1, 0),
            2: ("_callee", 0, 0),
            3: ("$case", 1, 13),
            4: ("??_C@label", 2, 0),
        }
        code = b"\xe8" + struct.pack("<III", 0, 0, 1) + b"\xc3\x90\x90"
        self.relocs = [(1, 2, 20), (5, 3, 6), (9, 4, 6)]
        self.sections = {1: (code, self.relocs), 2: (b"_GL\0", [])}
        self.known = {"_callee": 0x0FF0}
        self.image = b"\xe8" + struct.pack("<iII", -21, 0x100D, 0x100F) + b"\xc3_GL\0"

    def compare(self):
        return verify(self.fn, (self.sections, self.symbols), self.known, self.image, 0x1000)

    def test_relative_call_local_label_and_literal_addend(self):
        self.assertEqual(self.compare(), (14, 3))

    def test_wrong_call_target(self):
        self.known["_callee"] += 1
        with self.assertRaisesRegex(ValueError, "Test\\+0x1"):
            self.compare()

    def test_wrong_jump_table_entry(self):
        self.symbols[3] = ("$case", 1, 10)
        with self.assertRaisesRegex(ValueError, "Test\\+0x5"):
            self.compare()

    def test_wrong_string(self):
        self.sections[2] = (b"_GX\0", [])
        with self.assertRaisesRegex(ValueError, "literal mismatch"):
            self.compare()

    def test_missing_symbol(self):
        self.known.clear()
        with self.assertRaisesRegex(ValueError, "unresolved"):
            self.compare()

    def test_unsupported_fixup(self):
        self.relocs[0] = (1, 2, 3)
        with self.assertRaisesRegex(ValueError, "unsupported relocation"):
            self.compare()

    def test_trailing_code(self):
        self.sections[1] = (self.sections[1][0] + b"\xc3", self.relocs)
        with self.assertRaisesRegex(ValueError, "unexpected size"):
            self.compare()


if __name__ == "__main__":
    unittest.main()
