#!/usr/bin/env python3
"""Regression tests for the original-address COFF comparison."""

import struct
import unittest
from unittest.mock import patch

from verify_rendogl import (HANDLERS, image_vtables, initializers, static_data, verify,
                            verify_descriptors, verify_export, verify_seh, verify_startup,
                            verify_script_data, verify_texture_filters, verify_type_data, verify_vtable)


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

    def test_rebasing_requires_both_absolute_operands_and_excludes_relative_call(self):
        args = (self.fn, (self.sections, self.symbols), self.known, self.image, 0x1000)
        self.assertEqual(verify(*args, sites=[0x1005, 0x1009]), (14, 3))
        for sites in ([], [0x1009], [0x1001, 0x1005, 0x1009]):
            with self.assertRaisesRegex(ValueError, "PE HIGHLOW mismatch"):
                verify(*args, sites=sites)

    def test_operand_crosses_function_end(self):
        self.relocs.append((13, 2, 6))
        with self.assertRaisesRegex(ValueError, "unsupported relocation"):
            self.compare()

    def test_keyword_records_require_correct_token_string_and_rebasing(self):
        data = struct.pack("<IIII", 1, 0, 0, 0)
        symbols = {0: ("_DAT_00001000", 1, 0), 1: ("??_C@word", 2, 0)}
        records = [(4, 1, 6)]
        obj = ({1: (data, records), 2: (b"Wave\0", [])}, symbols)
        image = struct.pack("<IIII", 1, 0x1010, 0, 0) + b"Wave\0"
        def check(binary):
            return verify_script_data(obj, [(0x1000, 1)], binary, 0x1000, [0x1004])
        self.assertEqual(check(image), 16)
        for offset in (0, 4, 8, 16):
            changed = bytearray(image)
            changed[offset] ^= 1
            with self.assertRaises(ValueError):
                check(changed)
        records.clear()
        with self.assertRaisesRegex(ValueError, "script data layout"):
            check(image)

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

    def test_kernel_storage_uses_raw_offset(self):
        image = bytearray(0xd4000)
        image[0xaf9d4] = 17
        obj = ({1: (bytes(image[0xaf9d4:0xbf9d4]), [])}, {1: ("rows", 1, 0)})
        known = {"rows": 0x205809d4}
        args = (obj, {"rows": 65536}, known, image, 0x20000000)
        self.assertEqual(static_data(*args, []), 65536)
        with self.assertRaisesRegex(ValueError, "HIGHLOW"):
            static_data(*args, [0x205809d4])
        known["rows"] = 0x20581001
        with self.assertRaisesRegex(ValueError, "past kernel data"):
            static_data(*args, [])

    def test_rtti_locator_and_destructor_alias(self):
        table, locator = "??_7type_info@@6B@", "??_R4type_info@@6B@"
        scalar = "??_Gtype_info@@UAEPAXI@Z"
        sections = {1: (bytes(8), [(0, 2, 6), (4, 3, 6)])}
        symbols = {1: (table, 1, 4), 2: (locator, 0, 0), 3: ("??_Etype_info@@UAEPAXI@Z", 0, 0),
                   4: (scalar, 0, 0)}
        known = {table: 0x1004, locator: 0x2000, scalar: 0x3000}
        weak = {3: (4, 2)}
        args = ((sections, symbols), "test", known, weak, struct.pack("<II", 0x2000, 0x3000),
                0x1000, [0x1000, 0x1004])
        with patch("verify_rendogl.TYPE_DATA", {"test": {table: 8}}):
            self.assertEqual(verify_type_data(*args), 8)
            weak.clear()
            with self.assertRaisesRegex(ValueError, "destructor alias"):
                verify_type_data(*args)
            symbols[1] = (table, 1, 0)
            with self.assertRaisesRegex(ValueError, "descriptor layout"):
                verify_type_data(*args)

    def test_array_scope_targets_parent_code(self):
        unit = {"functions": [dict(self.fn, symbol="_Test", seh="0x1010")]}
        self.symbols[4] = ("$T123", 2, 0)
        self.sections[2] = (struct.pack("<iII", -1, 0, 0), [(8, 3, 6)])
        image = bytes(16) + struct.pack("<iII", -1, 0, 0x100d)
        args = (unit, (self.sections, self.symbols), image, 0x1000)
        self.assertEqual(verify_seh(*args, [0x1018]), 12)
        with self.assertRaisesRegex(ValueError, "HIGHLOW"):
            verify_seh(*args, [])
        self.symbols[3] = ("$case", 2, 13)
        with self.assertRaisesRegex(ValueError, "SEH handler target"):
            verify_seh(*args, [0x1018])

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

    def test_direct_vtable_slots(self):
        obj = ({3: (bytes(8), [(4, 2, 6), (0, 1, 6)])}, {
            1: ("a", 0, 0), 2: ("b", 0, 0), 3: ("table", 3, 0),
        })
        known = {"a": 0x1010, "b": 0x1020, "table": 0x1000}
        args = (obj, "table", 2, known, struct.pack("<II", 0x1010, 0x1020), 0x1000)
        self.assertEqual(verify_vtable(*args), 8)
        known["a"], known["b"] = known["b"], known["a"]
        with self.assertRaisesRegex(ValueError, "incorrect slot"):
            verify_vtable(*args)
        known["a"], known["b"] = known["b"], known["a"]
        obj[0][3][1][0] = (0, 2, 6)
        with self.assertRaisesRegex(ValueError, "relocation"):
            verify_vtable(*args)

    def test_direct_vtable_weak_deleting_destructor(self):
        obj = ({1: (bytes(4), [(0, 2, 6)])}, {
            1: ("table", 1, 0), 2: ("??_EBase@@UAEPAXI@Z", 0, 0),
            3: ("??_GBase@@UAEPAXI@Z", 2, 0),
        })
        known = {"table": 0x1000, "??_GBase@@UAEPAXI@Z": 0x2000}
        args = obj, "table", 1, known, struct.pack("<I", 0x2000), 0x1000
        self.assertEqual(verify_vtable(*args, {2: (3, 2)}), 4)
        for weak in ({}, {2: (3, 1)}, {2: (1, 2)}):
            with self.assertRaisesRegex(ValueError, "alias"):
                verify_vtable(*args, weak)

    def test_filter_names_enums_and_pointer_relocations(self):
        symbol = "_g_textureFilters"
        records = [(12 * i, i + 2, 6) for i in range(6)]
        table = bytearray().join(struct.pack("<III", 0, i, 1) for i in range(6))
        sections = {1: (table, records)}
        symbols = {1: (symbol, 1, 0)}
        image = table.copy()
        for i in range(6):
            text = f"filter{i}\0".encode()
            symbols[i + 2] = (f"??_C@{i}", i + 2, 0)
            sections[i + 2] = (text, [])
            struct.pack_into("<I", image, 12 * i, 0x1000 + len(image))
            image.extend(text)
        args = (sections, symbols), {symbol: 0x1000}, image, 0x1000
        self.assertEqual(verify_texture_filters(*args), 72)
        for i in range(len(image)):
            image[i] ^= 1
            with self.assertRaises(ValueError):
                verify_texture_filters(*args)
            image[i] ^= 1
        for invalid in ((12, 3, 20), (13, 3, 6), (0, 3, 6), (12, 2, 6)):
            records[1] = invalid
            with self.assertRaises(ValueError):
                verify_texture_filters(*args)

    def test_descriptor_layout_strings_and_flags(self):
        obj = ({1: (bytes(8) + b"\x10" + bytes(31), [(0, 2, 6), (4, 3, 6)]),
                2: (b"example\0", []), 3: (b"0\0", [])}, {
            1: ("_g_cvar_example", 1, 0), 2: ("??_C@name", 2, 0), 3: ("??_C@value", 3, 0),
        })
        image = bytearray(struct.pack("<III", 0x1028, 0x1030, 16) + bytes(28) + b"example\0" + b"0\0")
        args = obj, [(0x1000, "_g_cvar_example")], image, 0x1000
        self.assertEqual(verify_descriptors(*args), 40)
        for i in (0, 4, 8, 39, 40, 48, 49):
            image[i] ^= 1
            with self.assertRaises(ValueError):
                verify_descriptors(*args)
            image[i] ^= 1
        obj[0][1][1][1] = (8, 3, 6)
        with self.assertRaisesRegex(ValueError, "relocation"):
            verify_descriptors(*args)

    def test_single_pe_export(self):
        image = bytearray(0x200)
        struct.pack_into("<I", image, 0x3c, 0x40)
        struct.pack_into("<I", image, 0x40 + 120, 0x100)
        struct.pack_into("<7I", image, 0x10c, 0x160, 1, 1, 1, 0x140, 0x144, 0x148)
        struct.pack_into("<IIH", image, 0x140, 0x20, 0x170, 0)
        image[0x160:0x168] = b"Test.dll"
        image[0x170:0x174] = b"Make"
        definition = "LIBRARY Test.dll\nEXPORTS\n    Make @1\n"
        known = {"_Make": 0x1020}
        self.assertEqual(verify_export(image, 0x1000, known, definition), "Make")
        for original, wrong in (("Test", "Other"), ("Make", "Fake"), ("@1", "@2")):
            with self.assertRaisesRegex(ValueError, "definition"):
                verify_export(image, 0x1000, known, definition.replace(original, wrong))
        image[0x140] += 1
        with self.assertRaisesRegex(ValueError, "address"):
            verify_export(image, 0x1000, known, definition)
        image[0x148] = 1
        with self.assertRaisesRegex(ValueError, "ordinal"):
            verify_export(image, 0x1000, known, definition)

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
    def test_setjmp_funcinfo_must_match_handler_section(self):
        self.symbols.update({5: ("$Lhandler", 3, 0), 6: ("$Tinfo", 4, 0)})
        self.relocs[1:] = [(5, 6, 6), (9, 5, 6)]
        self.sections[3] = (bytes(8), [(0, 6, 6)])
        self.sections[4] = (b"info", [])
        self.image = self.image[:5] + struct.pack("<II", 0x101A, 0x1013) + self.image[13:]
        self.image += struct.pack("<II", 0x101A, 0) + b"info"
        self.assertEqual(self.compare(), (14, 3))
        self.symbols[7] = ("$Tother", 5, 0)
        self.relocs[1] = (5, 7, 6)
        with self.assertRaisesRegex(ValueError, "unresolved"):
            self.compare()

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
