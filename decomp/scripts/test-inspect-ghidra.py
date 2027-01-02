#!/usr/bin/env python3
"""Unit tests for inspect_ghidra.py."""

import contextlib
import io
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

SCRIPT_DIR = Path(__file__).resolve().parent
sys.path.insert(0, str(SCRIPT_DIR))
import inspect_ghidra


class InspectGhidraTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.c50 = self.root / "v50"
        self.c51 = self.root / "v51"
        self.c50.mkdir()
        self.c51.mkdir()

        (self.c50 / "00451040.c").write_text(
            "// 00451040 CResFile::Init\n"
            "// void Init(CResFile * this)\n\n"
            "/* WARNING: some ghidra noise */\n\n\n\n"
            "void Init(void) { return; }\n",
            encoding="utf-8",
        )
        (self.c50 / "004510a0.c").write_text(
            "// 004510a0 CResFile::Open\n"
            "// int Open(void)\n\n"
            "int Open(void) { return 1; }\n",
            encoding="utf-8",
        )
        (self.c51 / "0046cdc0.c").write_text(
            "// 0046cdc0 CResFile::Init\n"
            "// void Init(CResFile * this)\n\n"
            "void Init(void) { return; }\n",
            encoding="utf-8",
        )
        (self.c51 / "0046ce20.c").write_text(
            "// 0046ce20 CResFile::Open\n"
            "// int Open(void)\n\n"
            "int Open(void) { return 2; }\n",
            encoding="utf-8",
        )

    def tearDown(self):
        self.tmp.cleanup()

    def test_list_range_and_pair(self):
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            rc = inspect_ghidra.main([
                "--target", "ShineMap_v50",
                "--cache-dir", str(self.c50),
                "--pair", "ShineMap_v51",
                "--pair-cache-dir", str(self.c51),
                "--range", "0x451040..0x451100",
                "--list",
            ])
        self.assertEqual(rc, 0)
        text = out.getvalue()
        self.assertIn("0x00451040", text)
        self.assertIn("ShineMap_v51: 0x0046cdc0", text)
        self.assertIn("0x004510a0", text)
        self.assertIn("(2 functions)", text)

    def test_pair_identical_strips_warning_and_ignores_va_header(self):
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            rc = inspect_ghidra.main([
                "--target", "ShineMap_v50",
                "--cache-dir", str(self.c50),
                "--pair", "ShineMap_v51",
                "--pair-cache-dir", str(self.c51),
                "--va", "0x451040",
            ])
        self.assertEqual(rc, 0)
        text = out.getvalue()
        self.assertNotIn("WARNING: some ghidra noise", text)
        self.assertIn("[IDENTICAL in ShineMap_v51 @ 0x0046cdc0]", text)

        out_raw = io.StringIO()
        with contextlib.redirect_stdout(out_raw):
            rc = inspect_ghidra.main([
                "--target", "ShineMap_v50",
                "--cache-dir", str(self.c50),
                "--va", "0x451040",
                "--raw",
            ])
        self.assertEqual(rc, 0)
        self.assertIn("WARNING: some ghidra noise", out_raw.getvalue())

    def test_pair_diff_and_func_filter(self):
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            rc = inspect_ghidra.main([
                "--target", "ShineMap_v50",
                "--cache-dir", str(self.c50),
                "--pair", "ShineMap_v51",
                "--pair-cache-dir", str(self.c51),
                "--func", "open",
            ])
        self.assertEqual(rc, 0)
        text = out.getvalue()
        self.assertIn("-int Open(void) { return 1; }", text)
        self.assertIn("+int Open(void) { return 2; }", text)

    def test_disasm_around_window(self):
        insns = [
            inspect_ghidra.tm.Insn(i * 1, 0x00401000 + i, b"\x90", "nop", "nop", "", "nop")
            for i in range(20)
        ]
        spec = inspect_ghidra.tm.TargetSpec(
            target="Fake", dll_path=self.root / "f.bin", image_base=0x00400000,
            va=0x00401000, end_va=0x00401014, name="FakeFn",
        )
        out = io.StringIO()
        with (
            patch.object(inspect_ghidra.tm, "resolve_target", return_value=spec),
            patch.object(inspect_ghidra.tm, "load_target_bytes", return_value=b"\x90" * 20),
            patch.object(inspect_ghidra.tm, "disassemble_bytes", return_value=insns),
            contextlib.redirect_stdout(out),
        ):
            rc = inspect_ghidra.main([
                "--target", "Fake", "--va", "0x401000",
                "--disasm", "--around", "+0x0a", "--window", "2",
            ])
        self.assertEqual(rc, 0)
        text = out.getvalue()
        self.assertIn("8 insns omitted before", text)
        self.assertIn("7 insns omitted after", text)
        self.assertIn("> +000a", text)

    def test_pair_addr_normalization_and_exact_pair(self):
        (self.c50 / "00451200.c").write_text(
            "// 00451200 Helper\n// void Helper(void)\n\n"
            "void Helper(void) {\n"
            "  FUN_00454cd2(DAT_097e10c4, s_Error_msg_00467af8);\n"
            "  goto LAB_00451234;\n"
            "}\n",
            encoding="utf-8",
        )
        (self.c51 / "0046cf00.c").write_text(
            "// 0046cf00 Helper\n// void Helper(void)\n\n"
            "void Helper(void) {\n"
            "  FUN_00470d22(DAT_0b089db4, s_Error_msg_00487a2c);\n"
            "  goto LAB_0046cf34;\n"
            "}\n",
            encoding="utf-8",
        )
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            rc = inspect_ghidra.main([
                "--target", "ShineMap_v50",
                "--cache-dir", str(self.c50),
                "--pair", "ShineMap_v51",
                "--pair-cache-dir", str(self.c51),
                "--va", "0x451200",
            ])
        self.assertEqual(rc, 0)
        self.assertIn("[IDENTICAL (addr-only diff) in ShineMap_v51 @ 0x0046cf00]", out.getvalue())

        out_exact = io.StringIO()
        with contextlib.redirect_stdout(out_exact):
            rc = inspect_ghidra.main([
                "--target", "ShineMap_v50",
                "--cache-dir", str(self.c50),
                "--pair", "ShineMap_v51",
                "--pair-cache-dir", str(self.c51),
                "--va", "0x451200",
                "--exact-pair",
            ])
        self.assertEqual(rc, 0)
        self.assertIn("-  FUN_00454cd2(DAT_097e10c4, s_Error_msg_00467af8);", out_exact.getvalue())
        self.assertIn("+  FUN_00470d22(DAT_0b089db4, s_Error_msg_00487a2c);", out_exact.getvalue())

    def test_strings_and_strings_range(self):
        fake_raw = b"Hello\x00\x00\x01\x02\x00World!\x00"
        sections = [(len(fake_raw), 0x1000, len(fake_raw), 0)]
        (self.c50 / "00451300.c").write_text(
            "// 00451300 StrFn\n// void StrFn(void)\n\n"
            "void StrFn(void) { puts(s_Hello_00401000); puts(&DAT_0040100a); }\n",
            encoding="utf-8",
        )
        out = io.StringIO()
        with (
            patch.object(inspect_ghidra, "_load_pe_image", return_value=(fake_raw, 0x00400000, sections)),
            contextlib.redirect_stdout(out),
        ):
            rc = inspect_ghidra.main([
                "--target", "ShineMap_v50",
                "--cache-dir", str(self.c50),
                "--va", "0x451300",
                "--strings",
            ])
        self.assertEqual(rc, 0)
        text = out.getvalue()
        self.assertIn("// Strings:", text)
        self.assertIn("//   0x00401000: 'Hello'", text)
        self.assertIn("//   0x0040100a: 'World!'", text)

        out_rng = io.StringIO()
        with (
            patch.object(inspect_ghidra, "_load_pe_image", return_value=(fake_raw, 0x00400000, sections)),
            contextlib.redirect_stdout(out_rng),
        ):
            rc = inspect_ghidra.main([
                "--target", "ShineMap_v50",
                "--strings-range", "0x00401000..0x00401011",
            ])
        self.assertEqual(rc, 0)
        rtext = out_rng.getvalue()
        self.assertIn("0x00401000: 'Hello'", rtext)
        self.assertIn("0x0040100a: 'World!'", rtext)


if __name__ == "__main__":
    unittest.main()
