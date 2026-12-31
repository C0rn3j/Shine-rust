#!/usr/bin/env python3
"""Regression checks for the independent RendOGL PE layout and COFF link."""

import contextlib
import hashlib
import io
import json
from pathlib import Path
import struct
import tempfile
import unittest
from unittest.mock import patch

import link_rendogl as link
import rendogl_pe as pe
import vc6_link
import vc6_pe
from pe_relocations import highlow_sites


class LinkTests(unittest.TestCase):
    def setUp(self):
        self.image = link.Image({"symbols": {}, "overrides": {}})

    def test_kernel_segment_and_bss(self):
        image = self.image
        self.assertEqual(image.offset(0x205809d4, 65536), 0xaf9d4)
        self.assertEqual(image.offset(0x20591000, pe.RELOC_SIZE), 0xc0000)
        for address, size in [(0x204bd5d4, 4), (0x20590fff, 2)]:
            with self.assertRaisesRegex(ValueError, "outside initialized"):
                image.offset(address, size)
        image.section(({1: (b"ab\0", [])}, {}), {}, 1, 0x20580000, {}, {})
        self.assertEqual(image.holes(), [(0, 0xaf000), (0xaf003, 868352)])
        with self.assertRaisesRegex(ValueError, "Conflicting"):
            image.place(0xaf002, b"x")

    def test_empty_string_in_bss(self):
        obj = ({1: (b"", [])}, {1: (".bss", 1, 0), 2: ("??_C@_00A@?$AA@", 1, 0)})
        self.assertEqual(self.image.literal(obj, 2, 0x2007a10f), 0x2021469c)
        self.assertEqual(self.image.holes(), [(0, 868352)])
        obj[1][1] = (".data", 1, 0)
        with self.assertRaisesRegex(ValueError, "Invalid empty string"):
            self.image.literal(obj, 2, 0x2007a10f)

    def test_relocations_and_duplicate_string_sites(self):
        name = "??_C@label"
        image = link.Image({"symbols": {name: "0x2009d000"},
                            "overrides": {"0x2000100c": "0x2009d010"}})
        obj = ({1: (struct.pack("<4I", 1, 0, 0, 0),
                    [(0, 1, 6), (4, 2, 20), (8, 3, 6), (12, 3, 6)]),
                2: (b"word\0", [])},
               {1: ("$local", 1, 4), 2: ("callee", 0, 0), 3: (name, 2, 0)})
        image.contribution(obj, {}, 1, 0x20001000, {"callee": 0x20001100}, {1: 0x20001000})
        self.assertEqual(struct.unpack_from("<4I", image.content, 0x1000),
                         (0x20001005, 0xf8, 0x2009d000, 0x2009d010))
        self.assertEqual(image.sites, {0x20001000, 0x20001008, 0x2000100c})
        self.assertEqual(image.used_literals, {name})
        self.assertEqual(image.used_overrides, {0x2000100c})
        for pos in [0x9d000, 0x9d010]:
            self.assertEqual(image.content[pos:pos+8], b"word\0\0\0\0")
            self.assertEqual(sum(image.assigned[pos:pos+16]), 8)

    def test_reject_literal_with_relocations_or_incomplete_float(self):
        for name, records in [("??_C@label", [(0, 1, 6)]), ("__real@8@value", [])]:
            obj = ({1: (bytes(4), records)}, {1: (name, 1, 0)})
            with self.assertRaisesRegex(ValueError, "literal"):
                self.image.literal(obj, 1, 0x20001000)

    def test_wrong_import_jump(self):
        with self.assertRaisesRegex(ValueError, "Incorrect import jump"):
            pe.import_jumps(self.image, {"_iplDeallocateHeader@4": 0x20083616}, {})

    def test_handler_alignment(self):
        self.image.align_contribution(".text$x", 0x8c700, 40)
        self.assertEqual(self.image.content[0x8c728:0x8c730], b"\xcc" * 8)
        with self.assertRaisesRegex(ValueError, "Bad handler"):
            self.image.align_contribution(".text$x", 0x8c71e, 10)


class ReferenceTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.config = json.loads(link.CONFIG_PATH.read_bytes())
        cls.original = (link.DECOMP_ROOT / cls.config["binary"]).read_bytes()
        if hashlib.sha256(cls.original).hexdigest() != cls.config["sha256"]:
            raise ValueError("Wrong RendOGL reference")

    def setUp(self):
        self.image = link.Image({"symbols": {}, "overrides": {}})

    def test_headers_imports_export_and_thunks(self):
        pe.metadata(self.image, link.verify.addresses(self.config), link.DECOMP_ROOT)
        self.assertEqual(vc6_link.compare(self.image, self.original), 29708)
        self.assertEqual(len(self.image.sites), 46)
        self.assertEqual(self.image.content[:0x1000], self.original[:0x1000])
        self.assertEqual(sum(self.image.assigned), 37110)
        self.assertFalse(any(self.image.assigned[0xc0000:0xc0000+pe.RELOC_SIZE]))

    def test_relocation_encoding(self):
        sites = highlow_sites(self.original, pe.BASE)
        encoded = vc6_pe.relocations(sites, pe.BASE)
        self.assertEqual(len(encoded), pe.RELOC_SIZE)
        self.assertEqual(encoded, self.original[0xc0000:0xc0000+pe.RELOC_SIZE])

    def test_stack_probe_member(self):
        library = link.DECOMP_ROOT / "tools/shineeng-crt/msvcrt.lib"
        if not library.is_file():
            self.skipTest("VC98 runtime library unavailable")
        known = link.verify.addresses(self.config)
        link.shineeng_crt.link_helpers(self.image, known, library, ("__chkstk",))
        self.assertEqual(self.image.holes(), [(0, 0x8b680), (0x8b6af, len(self.original))])
        self.assertEqual(self.image.content[0x8b680:0x8b6af], self.original[0x8b680:0x8b6af])
        self.assertFalse(self.image.sites)

    def test_missing_and_extra_relocations(self):
        site = 0x20083612
        self.image.place(0x83612, self.original[0x83612:0x83616])
        with self.assertRaisesRegex(ValueError, "Missing HIGHLOW"):
            vc6_link.compare(self.image, self.original)
        self.image.sites.update([site, site + 4])
        with self.assertRaisesRegex(ValueError, "Extra HIGHLOW"):
            vc6_link.compare(self.image, self.original)

    def test_partial_link_refuses_output(self):
        with tempfile.TemporaryDirectory() as tmp:
            output = Path(tmp) / "RendOGL.dll"
            with patch.object(link, "link", return_value=self.image), \
                    patch("sys.argv", ["link_rendogl", "--partial", "--output", str(output)]), \
                    contextlib.redirect_stdout(io.StringIO()):
                with self.assertRaisesRegex(SystemExit, "Incomplete link"):
                    link.main()
            self.assertFalse(output.exists())


if __name__ == "__main__":
    unittest.main()
