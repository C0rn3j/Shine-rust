#!/usr/bin/env python3
"""Unit tests for score_unit.py."""

import contextlib
import io
import json
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

SCRIPT_DIR = Path(__file__).resolve().parent
sys.path.insert(0, str(SCRIPT_DIR))
import score_unit


class ScoreUnitTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        (self.root / "src" / "ShineMap_v50").mkdir(parents=True)
        (self.root / "src" / "ShineMap_v51").mkdir(parents=True)
        self.v50_src = self.root / "src" / "ShineMap_v50" / "sample.cpp"
        self.v50_src.write_text("int Foo() { return 1; }\n", encoding="utf-8")
        self.v51_src = self.root / "src" / "ShineMap_v51" / "sample.cpp"
        self.v51_src.write_text('#define SHINEMAP_V51\n#include "../ShineMap_v50/sample.cpp"\n', encoding="utf-8")

        self.p_root = patch.object(score_unit, "DECOMP_ROOT", self.root)
        self.p_root.start()

    def tearDown(self):
        self.p_root.stop()
        self.tmp.cleanup()

    def test_infer_target_and_v51_auto_pairing(self):
        self.assertEqual(score_unit.infer_targets_from_source(self.v50_src), ["ShineMap_v50"])
        src, flags = score_unit.resolve_source_for_target(self.v50_src, "ShineMap_v51", {})
        self.assertEqual(src, self.v51_src)
        self.assertEqual(flags, [])

        self.v51_src.unlink()
        src2, flags2 = score_unit.resolve_source_for_target(self.v50_src, "ShineMap_v51", {})
        self.assertEqual(src2, self.v50_src)
        self.assertEqual(flags2, ["/DSHINEMAP_V51"])

    def test_infer_compiler_and_flags(self):
        cfg = {
            "units": [
                {"source": "src/ShineMap_v50/a.cpp", "compiler": "msvc6.0", "flags": ["/nologo", "/c", "/O2", "/G5", "/Ob2"]},
                {"source": "src/ShineMap_v50/b.cpp", "compiler": "msvc6.0", "flags": ["/nologo", "/c", "/O2", "/G5", "/Ob2"]},
                {"source": "src/ShineMap_v50/sample.cpp", "compiler": "msvc6.0", "flags": ["/nologo", "/c", "/O2", "/G5", "/GX"]},
            ]
        }
        self.assertEqual(
            score_unit.infer_compiler_and_flags("ShineMap_v50", self.v50_src, cfg),
            ("msvc6.0", ["/nologo", "/c", "/O2", "/G5", "/GX"]),
        )
        other = self.root / "src" / "ShineMap_v50" / "newunit.cpp"
        self.assertEqual(
            score_unit.infer_compiler_and_flags("ShineMap_v50", other, cfg),
            ("msvc6.0", ["/nologo", "/c", "/O2", "/G5", "/Ob2"]),
        )

    def test_parse_map_spec(self):
        self.assertEqual(
            score_unit.parse_map_spec("ShineMap_v50:_Foo=0x00401000..0x00401020"),
            ("ShineMap_v50", "_Foo", 0x00401000, 0x00401020),
        )
        self.assertEqual(
            score_unit.parse_map_spec("Bar=402000"),
            (None, "Bar", 0x00402000, None),
        )

    def test_dedupe_obj_symbols_and_mangled_candidates(self):
        funcs = {
            "_Foo": b"\xc3",
            "Foo": b"\xc3",
            "?LookupIniString@CIniFile@@QAEPBDPBD00@Z": b"\x90\xc3",
        }
        relocs = {k: set() for k in funcs}
        deduped = score_unit.dedupe_obj_symbols(funcs, relocs)
        syms = [s for s, _, _ in deduped]
        self.assertEqual(syms, ["_Foo", "?LookupIniString@CIniFile@@QAEPBDPBD00@Z"])

        cands = score_unit.symbol_candidate_names("?LookupIniString@CIniFile@@QAEPBDPBD00@Z")
        self.assertIn("CIniFile::LookupIniString", cands)
        self.assertIn("LookupIniString", cands)

    def test_list_obj_mode(self):
        fake_obj = self.root / "sample.obj"
        fake_obj.write_bytes(b"obj")
        out = io.StringIO()
        with (
            patch.object(score_unit, "_compile_unit_to_obj", return_value=(fake_obj, None)),
            patch.object(
                score_unit.diff_func,
                "parse_obj_functions",
                return_value=({"_Foo": b"\x55\x8b\xec\xc3\x90", "Foo": b"\x55\x8b\xec\xc3\x90"}, {"_Foo": set(), "Foo": set()}),
            ),
            patch.object(score_unit, "_load_target_config", return_value={}),
            patch.object(score_unit.tm, "resolve_runner", return_value="wibo"),
            contextlib.redirect_stdout(out),
        ):
            rc = score_unit.main([str(self.v50_src), "--targets", "ShineMap_v50", "--list-obj", "--no-warm"])
        self.assertEqual(rc, 0)
        text = out.getvalue()
        self.assertIn("[1 symbols]", text)
        self.assertIn("4B", text)
        self.assertIn("_Foo", text)

    def test_parse_source_va_annotations_and_wrapper_inheritance(self):
        self.v50_src.write_text(
            "// @va sym=CResFile::mfOpen name=CResFile::OpenArchive v50=0x451170 v51=0x46cef0\n"
            "int CResFile::mfOpen(int mode) { return mode; }\n"
            "// @va v50=0x451090 v51=0x46ce10..0x46cece\n"
            "CResFile::~CResFile() {}\n",
            encoding="utf-8",
        )
        ann = score_unit.parse_source_va_annotations(self.v51_src)
        self.assertEqual(
            ann[("ShineMap_v50", "CResFile::mfOpen")],
            (0x00451170, None, "CResFile::OpenArchive"),
        )
        self.assertEqual(
            ann[("ShineMap_v51", "CResFile::mfOpen")],
            (0x0046cef0, None, "CResFile::OpenArchive"),
        )
        self.assertEqual(
            ann[("ShineMap_v51", "CResFile::~CResFile")],
            (0x0046ce10, 0x0046cece, None),
        )
        disp, va, end_va = score_unit.resolve_symbol_va(
            "ShineMap_v51",
            "?mfOpen@CResFile@@QAEHH@Z",
            {},
            {},
            {},
            annotations=ann,
            va_to_csv_name={0x0046cef0: "CsvFallback"},
        )
        self.assertEqual((disp, va, end_va), ("CResFile::OpenArchive", 0x0046cef0, None))

        # Without name=, va_to_csv_name provides the canonical CSV name.
        disp2, va2, end_va2 = score_unit.resolve_symbol_va(
            "ShineMap_v51",
            "??1CResFile@@QAE@XZ",
            {},
            {},
            {},
            annotations=ann,
            va_to_csv_name={0x0046ce10: "CResFile_Destroy"},
        )
        self.assertEqual((disp2, va2, end_va2), ("CResFile_Destroy", 0x0046ce10, 0x0046cece))

    def test_diff_named_suppresses_unmap_rows(self):
        fake_obj = self.root / "sample.obj"
        fake_obj.write_bytes(b"obj")
        spec = score_unit.tm.TargetSpec(
            target="ShineMap_v50", dll_path=self.root / "f.bin",
            image_base=0x00400000, va=0x00401000, end_va=0x00401002, name="Foo",
        )
        out = io.StringIO()
        with (
            patch.object(score_unit, "_compile_unit_to_obj", return_value=(fake_obj, None)),
            patch.object(
                score_unit.diff_func,
                "parse_obj_functions",
                return_value=(
                    {"_Foo": b"\x90\xc3", "_Mystery": b"\xc3"},
                    {"_Foo": set(), "_Mystery": set()},
                ),
            ),
            patch.object(score_unit, "_load_target_config", return_value={}),
            patch.object(
                score_unit,
                "_load_target_lookups",
                return_value=({}, {"Foo": ("Foo", 0x00401000, 0x00401002)}, {0x00401000: "Foo"}),
            ),
            patch.object(score_unit.tm, "resolve_target", return_value=spec),
            patch.object(score_unit.tm, "load_target_bytes", return_value=b"\x33\xc0"),
            patch.object(score_unit.tm, "disassemble_bytes", return_value=[]),
            patch.object(score_unit.tm, "classify_diff", return_value={}),
            patch.object(score_unit.tm, "format_diff_report", return_value="fake diff"),
            patch.object(score_unit.tm, "resolve_runner", return_value="wibo"),
            contextlib.redirect_stdout(out),
        ):
            rc = score_unit.main([str(self.v50_src), "--targets", "ShineMap_v50", "--diff", "Foo", "--no-warm"])
        self.assertEqual(rc, 1)
        text = out.getvalue()
        self.assertIn("1 unmapped", text)
        self.assertNotIn("[UNMAP] Mystery", text)
        self.assertIn("fake diff", text)


if __name__ == "__main__":
    unittest.main()
