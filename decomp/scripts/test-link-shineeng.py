#!/usr/bin/env python3
"""PE layout checks and negative tests for the ShineEng linker."""

import hashlib
import json
import struct
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import shineeng_pe as pe
from diff_func import DECOMP_ROOT
import link_shineeng
from link_shineeng import Image, align_crt_code, compare, link_crt_sentinels, link_import_thunks, link_unit
from shineeng_crt import members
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

    def test_alignment_between_coff_runs(self):
        start = 0x168000
        for code, pos, path, expected in (
                (4, 0, "other.obj", 4), (3, 0, "other.obj", 0),
                (4, 4, "other.obj", 0), (4, 8, "other.obj", 4),
                (4, 8, "same.obj", 0), (0, 0, "other.obj", 0)):
            image = Image()
            first = bytes(56) + struct.pack("<I", 4 << 20)
            second = bytes(56) + struct.pack("<I", code << 20)
            image.place(start, b"prev")
            image.place(start + 8, b"next")
            image.record_data("same.obj", first, 1, 0, pe.BASE + start, 4, "prev")
            image.record_data(path, second, 1, pos, pe.BASE + start + 8, 4, "next")
            image.align_data_contributions()
            self.assertEqual(sum(image.assigned), 8 + expected)
            self.assertEqual(image.content[start:start + 12], b"prev\0\0\0\0next")

    def test_alignment_preserves_unplaced_symbols(self):
        # Walk_GetTargetsFild subtracts a float between the jump margin
        # and a pooled double. Neither of the adjacent objects owns it.
        start = 0x15a3c8
        headers = bytes(56) + struct.pack("<I", 4 << 20)
        for delta in (4, 6, 8):
            image = Image()
            image.place(start, struct.pack("<f", -500))
            image.place(start + 8, struct.pack("<d", 1 / 64))
            image.record_data("jump.obj", headers, 1, 0, pe.BASE + start, 4, "margin")
            image.record_data("draw.obj", headers, 1, 0, pe.BASE + start + 8, 8, "scale")
            image.align_data_contributions([pe.BASE + start + delta])
            self.assertEqual(sum(image.assigned), 16 if delta == 8 else 12)

    def test_alignment_requires_both_boundaries(self):
        image = Image()
        start = 0x168000
        image.place(start, b"prev")
        image.place(start + 8, b"next")
        headers = bytes(56) + struct.pack("<I", 4 << 20)
        image.record_data("next.obj", headers, 1, 0, pe.BASE + start + 8, 4, "next")
        image.align_data_contributions()
        self.assertEqual(sum(image.assigned), 8)

    def test_initialized_data_end(self):
        image = Image()
        start = 0x19bd50
        descriptor = bytes(8) + b".?AVtype_info@@\0"
        image.place(start, descriptor)
        with self.assertRaisesRegex(ValueError, "final ShineEng"):
            image.finish_initialized_data(pe.BASE + start, len(descriptor) - 1)
        image.finish_initialized_data(pe.BASE + start, len(descriptor))
        self.assertEqual(image.holes(), [(0, start), (0x19c000, len(image.content))])
        image = Image()
        image.place(start, descriptor)
        image.place(start + 40, b"\0")
        with self.assertRaisesRegex(ValueError, "final ShineEng"):
            image.finish_initialized_data(pe.BASE + start, len(descriptor))

    def test_reject_unknown_crt_sentinels(self):
        with self.assertRaisesRegex(ValueError, "VC98"):
            link_crt_sentinels(Image(), {}, b"!<arch>\n")

    def test_archive_members(self):
        def member(name, data):
            return (name.ljust(48) + str(len(data)).encode().ljust(10) +
                    b"`\n" + data + b"\n" * (len(data) % 2))
        index = struct.pack(">III", 2, 88, 88) + b"foo\0bar\0"
        archive = b"!<arch>\n" + member(b"/", index) + member(b"test.obj/", b"obj")
        self.assertEqual(members(archive, {"bar"})["bar"].read_bytes(), b"obj")
        with self.assertRaisesRegex(ValueError, "Missing CRT"):
            members(archive, {"absent"})
        with self.assertRaisesRegex(ValueError, "length"):
            members(archive[:-2], {"foo"})
        with self.assertRaisesRegex(ValueError, "Duplicate"):
            members(archive.replace(b"bar", b"foo"), {"foo"})

    def test_crt_alignment(self):
        image = Image()
        image.place(0x1509bd, b"x")
        with self.assertRaisesRegex(ValueError, "Missing adjacent"):
            align_crt_code(image, 0x1509be, 0x1509c0, 16)
        image.place(0x1509c0, b"y")
        align_crt_code(image, 0x1509be, 0x1509c0, 16)
        self.assertEqual(image.content[0x1509bd:0x1509c1], b"x\xcc\xccy")
        with self.assertRaisesRegex(ValueError, "Unexpected CRT"):
            align_crt_code(image, 0x1509be, 0x1509d0, 16)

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

    def test_shared_asm_section_linking_and_alignment(self):
        # Build a minimal COFF object with two functions in one .text section (len 10).
        code = b"\x55\x90\x90\xc3" + b"\xa1\x00\x00\x00\x00\xc3"
        sec_hdr = struct.pack("<8sIIIIIIHHI", b".text\0\0\0", 0, 0, len(code), 60, 60 + len(code), 0, 1, 0, 0x60300020)
        reloc = struct.pack("<IIH", 5, 3, 6)
        strtab = b"_global\0"
        symtab = (
            struct.pack("<8sIhHBB", b".text\0\0\0", 0, 1, 0, 3, 0) +
            struct.pack("<8sIhHBB", b"_first\0\0", 0, 1, 0x20, 2, 0) +
            struct.pack("<8sIhHBB", b"_second\0", 4, 1, 0x20, 2, 0) +
            struct.pack("<8sIhHBB", b"\0\0\0\0" + struct.pack("<I", 4), 0, 0, 0, 2, 0)
        )
        hdr = struct.pack("<HHIIIHH", 0x14C, 1, 0, 60 + len(code) + len(reloc), 4, 0, 0)
        coff = hdr + sec_hdr + code + reloc + symtab + struct.pack("<I", 4 + len(strtab)) + strtab
        with tempfile.TemporaryDirectory() as tmp:
            obj_path = Path(tmp) / "mix.obj"
            obj_path.write_bytes(coff)
            unit = {
                "source": "src/ShineEng/mix.asm",
                "functions": [
                    {"name": "first", "symbol": "_first", "va": hex(pe.BASE + 0x1000), "end_va": hex(pe.BASE + 0x1004)},
                    {"name": "second", "symbol": "_second", "va": hex(pe.BASE + 0x1004), "end_va": hex(pe.BASE + 0x100a)},
                ],
            }
            image = Image()
            with patch.object(link_shineeng, "obj_path_for", return_value=obj_path):
                inits = link_unit(image, unit, {"_global": pe.BASE + 0x168000}, {})
            self.assertEqual(inits, [])
            self.assertEqual(image.asm_code_ends, [pe.BASE + 0x100a])
            self.assertEqual(image.sites, {pe.BASE + 0x1005})
            # Missing next-function boundary fails alignment.
            with self.assertRaisesRegex(ValueError, "Missing adjacent"):
                align_crt_code(image, 0x100a, 0x1010, 16)
            # Placing the next boundary byte lets 16-byte INT3 alignment succeed.
            image.place(0x1010, b"\xc3")
            align_crt_code(image, 0x100a, 0x1010, 16)
            self.assertEqual(image.content[0x100a:0x1010], b"\xcc" * 6)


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

    def test_crt_sentinels(self):
        library = DECOMP_ROOT / "tools/shineeng-crt/msvcrt.lib"
        if not library.is_file():
            self.skipTest("VC98 SP6 runtime archive unavailable")
        image = Image()
        link_crt_sentinels(image, self.known, library.read_bytes())
        self.assertEqual(sum(image.assigned), 16)
        self.assertTrue(all(image.assigned[0x168000:0x168004]))
        self.assertTrue(all(image.assigned[0x16870c:0x168718]))
        self.assertFalse(image.assigned[0x168718])
        self.assertEqual(compare(image, self.original), 57762)

    def test_merged_crt_data_alignment(self):
        library = DECOMP_ROOT / "tools/shineeng-crt/msvcrt.lib"
        if not library.is_file():
            self.skipTest("VC98 SP6 runtime archive unavailable")
        archive = library.read_bytes()
        image = Image()
        end = link_crt_sentinels(image, self.known, archive)
        first = pe.BASE + 0x168720
        self.assertEqual(end, first - 8)
        with self.assertRaisesRegex(ValueError, "Missing"):
            link_shineeng.align_crt_data(image, end, first, archive, ())
        image.place(image.offset(first, 24), bytes(24))
        image.sites.add(first + 16)
        for start, symbols in [(first + 16, ()), (first, (end + 4,))]:
            with self.assertRaisesRegex(ValueError, "boundary"):
                link_shineeng.align_crt_data(image, end, start, archive, symbols)
        self.assertFalse(any(image.assigned[0x168718:0x168720]))
        link_shineeng.align_crt_data(image, end, first, archive, self.known.values())
        self.assertTrue(all(image.assigned[0x168718:0x168720]))
        self.assertEqual(image.content[0x168718:0x168720], bytes(8))
        with self.assertRaisesRegex(ValueError, "overlapping"):
            link_shineeng.align_crt_data(image, end, first, archive, ())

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
