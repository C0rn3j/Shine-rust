#!/usr/bin/env python3
"""Unit tests for register_sym.py."""

import contextlib
import hashlib
import io
import json
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

SCRIPT_DIR = Path(__file__).resolve().parent
sys.path.insert(0, str(SCRIPT_DIR))
import register_sym


class RegisterSymTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.decomp = self.root / "decomp"
        self.cfg_dir = self.decomp / "config"
        self.prog_dir = self.root / "progress"
        self.cfg_dir.mkdir(parents=True)
        self.prog_dir.mkdir(parents=True)

        self.dll = self.decomp / "fake.bin"
        # 0x401000: mov eax, [0x12345678]; ret (6 bytes)
        # 0x401006: mov eax, 1; ret (6 bytes)
        self.dll.write_bytes(
            b"\xa1\x78\x56\x34\x12\xc3"
            + b"\xb8\x01\x00\x00\x00\xc3"
            + b"\x90" * 4
        )
        self.sha = hashlib.sha256(self.dll.read_bytes()).hexdigest()

        self.cfg_v50 = self.cfg_dir / "v50.json"
        self.cfg_v50.write_text(json.dumps({
            "name": "FakeV50",
            "inventory": "FakeV50",
            "binary": "fake.bin",
            "sha256": self.sha,
            "image_base": "0x00401000",
            "units": [
                {
                    "source": "src/FakeV50/existing.cpp",
                    "compiler": "msvc6.0",
                    "flags": ["/nologo", "/c", "/O2", "/G5", "/Ob2"],
                    "functions": [
                        {"name": "ExistingFn", "va": "0x00401006", "end_va": "0x0040100c"}
                    ],
                }
            ],
        }), encoding="utf-8")

        self.cfg_v51 = self.cfg_dir / "v51.json"
        self.cfg_v51.write_text(json.dumps({
            "name": "FakeV51",
            "inventory": "FakeV51",
            "binary": "fake.bin",
            "sha256": self.sha,
            "image_base": "0x00401000",
            "units": [],
        }), encoding="utf-8")

        (self.prog_dir / "FakeV50-function-quality.csv").write_text(
            "address,rva,name,body_size,calling_convention,thunk,decompiled,issues,dependencies\n"
            "00401000,1000,FooFn,6,__cdecl,False,True,,\n"
            "00401006,1006,ExistingFn,6,__cdecl,False,True,,\n",
            encoding="utf-8",
        )
        (self.prog_dir / "FakeV51-function-quality.csv").write_text(
            "address,rva,name,body_size,calling_convention,thunk,decompiled,issues,dependencies\n"
            "00402000,2000,FooFn,6,__cdecl,False,True,,\n",
            encoding="utf-8",
        )

        self.fake_obj = self.decomp / "foo.obj"
        self.fake_obj.write_bytes(b"obj")

        self.p_root = patch.object(register_sym, "DECOMP_ROOT", self.decomp)
        self.p_su_root = patch.object(register_sym.score_unit, "DECOMP_ROOT", self.decomp)
        self.p_df_root = patch.object(register_sym.diff_func, "DECOMP_ROOT", self.decomp)
        self.p_tm_root = patch.object(register_sym.tm, "DECOMP_ROOT", self.decomp)
        self.p_cfgs = patch.dict(
            register_sym.diff_func.TARGET_CONFIGS,
            {"FakeV50": self.cfg_v50, "FakeV51": self.cfg_v51},
            clear=True,
        )
        self.p_root.start()
        self.p_su_root.start()
        self.p_df_root.start()
        self.p_tm_root.start()
        self.p_cfgs.start()

    def tearDown(self):
        self.p_cfgs.stop()
        self.p_tm_root.stop()
        self.p_df_root.stop()
        self.p_su_root.stop()
        self.p_root.stop()
        self.tmp.cleanup()

    def test_verify_exact_match_gate(self):
        data = self.dll.read_bytes()
        # Masked reloc match passes.
        ok, _ = register_sym._verify_exact_match(
            data, 0x00401000, 0x00401000, 0x00401006,
            b"\xa1\x00\x00\x00\x00\xc3\x90", {1, 2, 3, 4}
        )
        self.assertTrue(ok)
        # 1-byte unmasked diff fails.
        ok, msg = register_sym._verify_exact_match(
            data, 0x00401000, 0x00401006, 0x0040100c,
            b"\xb8\x02\x00\x00\x00\xc3", set()
        )
        self.assertFalse(ok)
        self.assertIn("unmasked byte diff", msg)
        # Length mismatch fails.
        ok, msg = register_sym._verify_exact_match(
            data, 0x00401000, 0x00401006, 0x0040100c,
            b"\xb8\x01\x00\x00\x00", set()
        )
        self.assertFalse(ok)
        self.assertIn("size mismatch", msg)

    def test_upsert_and_symbol_field_rules(self):
        c_entry = register_sym._build_func_entry("FooFn", "_FooFn", 0x00401000, 0x00401006)
        self.assertNotIn("symbol", c_entry)
        cpp_entry = register_sym._build_func_entry("CBar::Baz", "?Baz@CBar@@QAEXXZ", 0x00401020, 0x00401030)
        self.assertEqual(cpp_entry["symbol"], "?Baz@CBar@@QAEXXZ")

        cfg = {"units": []}
        self.assertEqual(
            register_sym._upsert_unit_function(cfg, "src/FakeV50/new.cpp", "msvc6.0", ["/O2"], cpp_entry),
            "added",
        )
        self.assertEqual(
            register_sym._upsert_unit_function(cfg, "src/FakeV50/new.cpp", "msvc6.0", ["/O2"], c_entry),
            "added",
        )
        vas = [fn["va"] for fn in cfg["units"][0]["functions"]]
        self.assertEqual(vas, ["0x00401000", "0x00401020"])

    def test_register_dry_run_and_write(self):
        out = io.StringIO()
        with (
            patch.object(
                register_sym.diff_func,
                "parse_obj_functions",
                return_value=({"_FooFn": b"\xa1\x00\x00\x00\x00\xc3", "FooFn": b"\xa1\x00\x00\x00\x00\xc3"}, {"_FooFn": {1, 2, 3, 4}, "FooFn": {1, 2, 3, 4}}),
            ),
            contextlib.redirect_stdout(out),
        ):
            rc = register_sym.main([
                "--target", "FakeV50",
                "--unit", "src/FakeV50/new.cpp",
                "--func", "FooFn",
                "--obj", str(self.fake_obj),
                "--dry-run",
            ])
        self.assertEqual(rc, 0)
        self.assertIn("Dry run", out.getvalue())
        self.assertEqual(len(json.loads(self.cfg_v50.read_text(encoding="utf-8"))["units"]), 1)

        out = io.StringIO()
        with (
            patch.object(
                register_sym.diff_func,
                "parse_obj_functions",
                return_value=({"_FooFn": b"\xa1\x00\x00\x00\x00\xc3"}, {"_FooFn": {1, 2, 3, 4}}),
            ),
            contextlib.redirect_stdout(out),
        ):
            rc = register_sym.main([
                "--target", "FakeV50",
                "--unit", "src/FakeV50/new.cpp",
                "--func", "FooFn",
                "--obj", str(self.fake_obj),
            ])
        self.assertEqual(rc, 0)
        updated = json.loads(self.cfg_v50.read_text(encoding="utf-8"))
        self.assertEqual(len(updated["units"]), 2)
        self.assertEqual(updated["units"][1]["functions"][0]["name"], "FooFn")
        self.assertNotIn("symbol", updated["units"][1]["functions"][0])

    def test_unmapped_with_pair(self):
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            rc = register_sym.main([
                "--target", "FakeV50",
                "--unmapped",
                "--pair", "FakeV51",
            ])
        self.assertEqual(rc, 0)
        text = out.getvalue()
        self.assertIn("0x00401000", text)
        self.assertIn("FooFn", text)
        self.assertIn("FakeV51: 0x00402000 (6B, unmapped)", text)
        self.assertNotIn("ExistingFn", text)

    def test_all_matched_with_va_annotation_and_batch_map(self):
        src_dir = self.decomp / "src" / "FakeV50"
        src_dir.mkdir(parents=True)
        src_file = src_dir / "annot.cpp"
        src_file.write_text(
            "// @va FakeV50=0x00401000\n"
            "int CBar::Baz() { return 0; }\n",
            encoding="utf-8",
        )
        out = io.StringIO()
        with (
            patch.object(
                register_sym.diff_func,
                "parse_obj_functions",
                return_value=(
                    {"?Baz@CBar@@QAEHXZ": b"\xa1\x00\x00\x00\x00\xc3"},
                    {"?Baz@CBar@@QAEHXZ": {1, 2, 3, 4}},
                ),
            ),
            contextlib.redirect_stdout(out),
        ):
            rc = register_sym.main([
                "--target", "FakeV50",
                "--unit", "src/FakeV50/annot.cpp",
                "--all-matched",
                "--obj", str(self.fake_obj),
                "--dry-run",
            ])
        self.assertEqual(rc, 0)
        self.assertIn("[added    ] FooFn  0x00401000..0x00401006 (6B exact) sym=?Baz@CBar@@QAEHXZ", out.getvalue())

        out_map = io.StringIO()
        with (
            patch.object(
                register_sym.diff_func,
                "parse_obj_functions",
                return_value=(
                    {"?Baz@CBar@@QAEHXZ": b"\xa1\x00\x00\x00\x00\xc3"},
                    {"?Baz@CBar@@QAEHXZ": {1, 2, 3, 4}},
                ),
            ),
            contextlib.redirect_stdout(out_map),
        ):
            rc = register_sym.main([
                "--target", "FakeV50",
                "--unit", "src/FakeV50/nomap.cpp",
                "--all-matched",
                "--map", "CBar::Baz=0x00401000..0x00401006",
                "--obj", str(self.fake_obj),
                "--dry-run",
            ])
        self.assertEqual(rc, 0)
        self.assertIn("[added    ] FooFn  0x00401000..0x00401006 (6B exact) sym=?Baz@CBar@@QAEHXZ", out_map.getvalue())


if __name__ == "__main__":
    unittest.main()
