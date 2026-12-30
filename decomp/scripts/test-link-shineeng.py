#!/usr/bin/env python3
"""PE layout checks and negative tests for the ShineEng linker."""

import hashlib
import json
import struct
import unittest

import shineeng_pe as pe
from diff_func import DECOMP_ROOT
from link_shineeng import Image, compare, link_import_thunks
from pe_relocations import highlow_sites
from verify_shineeng import global_addresses


class LinkTests(unittest.TestCase):
    def test_handler_alignment(self):
        image = Image()
        image.align_contribution(".text$x", 0x150d50, 10)
        self.assertEqual(image.content[0x150d5a:0x150d60], b"\xcc" * 6)
        self.assertEqual(sum(image.assigned), 6)
        image.align_contribution(".text$x", 0x155260, 18)
        self.assertFalse(image.assigned[0x155272])
        for rva in (0x150d51, 0x155270):
            with self.assertRaisesRegex(ValueError, "Bad handler"):
                image.align_contribution(".text$x", rva, 10)

    def test_thunk_alignment(self):
        image = Image()
        image.align_contribution("adjustor thunk", 0x135000, 11)
        self.assertEqual(image.content[0x13500b:0x135010], b"\xcc" * 5)
        self.assertEqual(sum(image.assigned), 5)
        self.assertFalse(image.assigned[0x135010])
        with self.assertRaisesRegex(ValueError, "Bad adjustor thunk"):
            image.align_contribution("adjustor thunk", 0x135008, 8)

    def test_string_alignment(self):
        image = Image()
        image.place(0x169000, b"test\0")
        image.align_contribution("??_C@literal", 0x169000, 5)
        self.assertEqual(sum(image.assigned), 8)
        image.align_contribution("_arbitrary", 0x169008, 1)
        self.assertEqual(sum(image.assigned), 8)
        with self.assertRaisesRegex(ValueError, "Bad string"):
            image.align_contribution("_?functionName@context", 0x169000, 4)
        with self.assertRaisesRegex(ValueError, "Conflicting"):
            image.place(0x169007, b"x")

    def test_data_alignment(self):
        va = pe.BASE + 0x168000
        for gap, relocs, symbols, shift, count in (
                (bytes(4), [], {}, 0, 4),
                (bytes(4), [], {}, 8, 0),
                (bytes(4), [], {1: ("omitted", 1, 36)}, 0, 0),
                (bytes(4), [(36, 1, 6)], {}, 0, 0),
                (b"data", [], {}, 0, 0)):
            image = Image()
            obj = ({1: (bytes(36) + gap + bytes(8), relocs)}, symbols)
            image.place_data_alignment(obj, [(1, 40, 48, va + 40 + shift), (1, 0, 36, va)])
            self.assertEqual(sum(image.assigned), count)
            self.assertEqual(sum(image.assigned[0x168024:0x168028]), count)

    def test_pooling(self):
        image = Image()
        image.place(10, b"alpha\0")
        image.place(13, b"ha\0")
        self.assertEqual(image.holes(), [(0, 10), (16, len(image.content))])
        with self.assertRaisesRegex(ValueError, "Conflicting"):
            image.place(15, b"x")
        with self.assertRaisesRegex(ValueError, "Bad contribution"):
            image.place(-1, b"x")

    def test_local_and_external_relocations(self):
        image = Image()
        obj = ({1: (struct.pack("<4I", 4, 0, 0, 0),
                    [(0, 1, 6), (4, 2, 20), (8, 3, 6), (12, 4, 6)])},
               {1: ("$L", 1, 8), 2: ("call", 0, 0), 3: ("__except_list", 0, 0),
                4: ("weak", 0, 0), 5: ("scalar", 0, 0)})
        va = pe.BASE + 4096
        image.section(obj, {4: (5, 2)}, 1, va,
                      {"call": va - 4, "__except_list": 0, "scalar": va + 128}, {1: va})
        self.assertEqual(struct.unpack_from("<IiII", image.content, 4096), (va + 12, -12, 0, va + 128))
        self.assertEqual(image.sites, {va, va + 12})

    def test_invalid_coff(self):
        for kind, at in [(6, 1), (7, 0)]:
            with self.assertRaisesRegex(ValueError, "Invalid relocation"):
                Image().section(({1: (bytes(4), [(at, 1, kind)])}, {}), {}, 1,
                                pe.BASE + 4096, {}, {})

    def test_invalid_imports(self):
        with self.assertRaisesRegex(ValueError, "Duplicate import slot"):
            pe.imports("[foo.dll]\n0 0 First\n0 1 Second\nDLL")
        with self.assertRaisesRegex(ValueError, "Incomplete import"):
            pe.imports("[foo.dll]\n1 0 Test\nDLL")
        with self.assertRaisesRegex(ValueError, "does not match"):
            pe.check_imports({"__imp__Foo@4": 42}, {("foo.dll", "Bar"): 42})

    def test_relocation_encoding(self):
        sites = [pe.BASE + 0x3008, pe.BASE + 0x2040, pe.BASE + 0x2008]
        self.assertEqual(pe.relocations(sites), struct.pack(
            "<IIHHIIHH", 0x2000, 12, 0x3008, 0x3040, 0x3000, 12, 0x3008, 0))
        with self.assertRaisesRegex(ValueError, "Duplicate relocation"):
            pe.relocations(sites * 2)


class ReferenceTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        root = DECOMP_ROOT
        config = json.loads((root / "config/shineeng_symbols.json").read_text())
        layout = json.loads((root / "config/shineeng_addresses.json").read_text())
        cls.known = global_addresses(config, layout)
        cls.original = (root / config["binary"]).read_bytes()
        if hashlib.sha256(cls.original).hexdigest() != config["sha256"]:
            raise ValueError("Unexpected reference DLL")
        cls.sites = highlow_sites(cls.original, pe.BASE)

    def test_pe(self):
        root = DECOMP_ROOT
        table, desc, pool, imports = pe.imports((root / "config/shineeng_imports.txt").read_text())
        self.assertEqual(len(imports), 204)
        pe.check_imports(self.known, imports)
        exports = pe.exports((root / "src/ShineEng/ShineEng.def").read_text(), self.known)
        resources = pe.resources((root.parent / "shine.ico").read_bytes())
        # Encoder round trip only: the production linker must derive sites
        # from COFF records and import-library entries.
        reloc = pe.relocations(self.sites)
        header = pe.headers((root / "tools/msvc6.4/Bin/LINK.EXE").read_bytes(), {
            0: (pe.EXPORTS, len(exports)), 1: (pe.IMPORTS, len(desc)),
            2: (pe.RESOURCES, len(resources)), 5: (pe.RELOCS, len(reloc)), 12: (pe.IAT, len(table))})
        for pos, buf in [(0, header), (pe.IAT, table), (pe.IMPORTS, desc + table + pool),
                         (pe.EXPORTS, exports), (0x19c000, resources), (0x19e000, reloc)]:
            with self.subTest(offset=hex(pos)):
                self.assertEqual(buf, self.original[pos:pos + len(buf)])
        image = Image()
        link_import_thunks(image, self.known.copy(), imports)
        self.assertEqual(len(image.sites), 35)
        self.assertEqual(sum(image.assigned), 35 * 6 + 4 + 12)
        self.assertEqual(image.content[0x14c47c:0x14c480], b"\xcc" * 4)
        self.assertEqual(image.content[0x14c834:0x14c840], b"\xcc" * 12)
        self.assertFalse(image.assigned[0x150996])  # CRT code immediately follows _ftol.
        self.assertEqual(compare(image, self.original), 57762)
        image.sites.pop()
        with self.assertRaisesRegex(ValueError, "Missing HIGHLOW"):
            compare(image, self.original)

    def test_import_jump_layout(self):
        imports = pe.imports((DECOMP_ROOT / "config/shineeng_imports.txt").read_text())[3]
        known = self.known.copy()
        del known["_VideoForWindowsVersion@0"]
        with self.assertRaisesRegex(ValueError, "Unexpected executable or AVI"):
            link_import_thunks(Image(), known, imports)
        known["_VideoForWindowsVersion@0"] = known["_AVIFileInit@0"]
        with self.assertRaisesRegex(ValueError, "Duplicate import jump"):
            link_import_thunks(Image(), known, imports)

    def test_unassigned_zero_does_not_count(self):
        image = Image()
        image.place(0, b"MZ")
        compare(image, self.original)
        self.assertEqual(sum(image.assigned), 2)
        image.place(2, b"\0")
        with self.assertRaisesRegex(ValueError, "File offset"):
            compare(image, self.original)


if __name__ == "__main__":
    unittest.main()
