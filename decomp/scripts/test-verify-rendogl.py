#!/usr/bin/env python3
"""Regression tests for the original-address COFF comparison."""

import struct
import unittest
from unittest.mock import patch

from verify_rendogl import HANDLERS, image_vtables, initializers, static_data, verify, verify_startup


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

    def test_constant_table_with_section_offset(self):
        self.known["table"] = 0x100E
        self.symbols[5] = ("table", 3, 2)
        self.sections[3] = (b"xx_GL\0", [])
        args = ({"table": 4}, self.known, self.image, 0x1000)
        obj = self.sections, self.symbols
        self.assertEqual(static_data(obj, *args), 4)
        self.sections[3] = (b"xx_GX\0", [])
        with self.assertRaisesRegex(ValueError, "static data mismatch"):
            static_data(obj, *args)
        self.sections[3] = (b"xx_GL\0", [(0, 2, 6)])
        with self.assertRaisesRegex(ValueError, "unexpected data relocation"):
            static_data(obj, *args)

    @patch("verify_rendogl.IMAGE_CLASSES", (("Image", 0x1100),))
    def test_vtable_requires_correct_weak_fallback_and_target(self):
        obj = ({1: (bytes(4), [(0, 2, 6)])}, {
            1: ("??_7Image@@6B@", 1, 0),
            2: ("??_EImage@@UAEPAXI@Z", 0, 0),
            3: ("??_GImage@@UAEPAXI@Z", 0, 0),
        })
        known = {"??_7Image@@6B@": 0x1000, "??_GImage@@UAEPAXI@Z": 0x1200}
        args = (known, struct.pack("<I", 0x1200), 0x1000)
        self.assertEqual(image_vtables(obj, {2: (3, 2)}, *args), 4)
        for weak in ({}, {2: (1, 2)}, {2: (3, 1)}):
            with self.assertRaisesRegex(ValueError, "weak alias"):
                image_vtables(obj, weak, *args)
        known["??_GImage@@UAEPAXI@Z"] += 1
        with self.assertRaisesRegex(ValueError, "destructor mismatch"):
            image_vtables(obj, {2: (3, 2)}, *args)

    def test_crt_relocations_in_slot_order(self):
        self.symbols.update({5: (".CRT$XCU", 3, 0), 6: ("_$E1", 1, 0), 7: ("_$E2", 4, 0)})
        self.sections[3] = (bytes(8), [(4, 7, 6), (0, 6, 6)])
        args = ((self.sections, self.symbols), {"_$E1": 10, "_$E2": 20})
        self.assertEqual(initializers(*args), [10, 20])
        self.sections[3] = (bytes(8), [(0, 7, 6), (0, 6, 6)])
        with self.assertRaisesRegex(ValueError, "relocation"):
            initializers(*args)
        self.sections[3] = (bytes(8), [(0, 6, 6)])
        with self.assertRaisesRegex(ValueError, "size or addends"):
            initializers(*args)

    def test_crt_table_includes_both_sentinels(self):
        image = bytes(0x9C000) + struct.pack("<28I", 0, *range(1, 27), 0)
        slots = {"a": [1, 2], "b": list(range(3, 27))}
        self.assertEqual(verify_startup(["a", "b"], slots, image), 26)
        with self.assertRaisesRegex(ValueError, "order or count"):
            verify_startup(["b", "a"], slots, image)
        with self.assertRaisesRegex(ValueError, "order or count"):
            verify_startup(["a", "b"], slots, image[:-1] + b"\x01")
        with self.assertRaisesRegex(ValueError, "initializer unit"):
            verify_startup(["a"], slots, image)

    @patch.dict(HANDLERS, {0x1000: (0x1012, 0x101A)})
    def test_handler_offset_and_unwind_targets(self):
        self.symbols.update({
            5: ("$Lhandler", 3, 4),
            6: ("$Tinfo", 4, 0),
            7: ("$Lcleanup", 3, 0),
        })
        self.relocs[1] = (5, 5, 6)
        self.sections[3] = (bytes(8), [(0, 2, 20), (4, 6, 6)])
        self.sections[4] = (bytes(8), [(0, 3, 6), (4, 7, 6)])
        self.image = self.image[:5] + struct.pack("<I", 0x1016) + self.image[9:]
        self.image += struct.pack("<iIII", -38, 0x101A, 0x100D, 0x1012)
        self.assertEqual(self.compare(), (14, 3))
        self.symbols[3] = ("$case", 1, 12)
        with self.assertRaisesRegex(ValueError, "EH mismatch at 0x101a"):
            self.compare()
        self.known["_callee"] += 1
        with self.assertRaisesRegex(ValueError, "EH mismatch at 0x1012"):
            self.compare()


if __name__ == "__main__":
    unittest.main()
