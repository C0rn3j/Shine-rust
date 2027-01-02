#!/usr/bin/env python3
"""Unit tests for diff_func.py --unit and --summary flags."""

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
import diff_func


class DiffFuncCliTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.bld = self.root / "build"
        (self.bld / "Fake").mkdir(parents=True)

        self.dll = self.root / "fake.bin"
        self.dll.write_bytes(b"\x55\x8b\xec\xc3" + b"\xb8\x01\x00\x00\x00\xc3" + b"\x90" * 6)
        self.sha = hashlib.sha256(self.dll.read_bytes()).hexdigest()

        self.cfg_path = self.root / "fake_symbols.json"
        self.cfg = {
            "name": "Fake",
            "binary": "fake.bin",
            "sha256": self.sha,
            "image_base": "0x00400000",
            "units": [
                {
                    "source": "src/Fake/alpha.cpp",
                    "compiler": "msvc6.0",
                    "flags": ["/nologo", "/c", "/O2"],
                    "functions": [
                        {"name": "AlphaFn", "va": "0x00400000", "end_va": "0x00400004"}
                    ],
                },
                {
                    "source": "src/Fake/beta.cpp",
                    "compiler": "msvc6.0",
                    "flags": ["/nologo", "/c", "/O2"],
                    "functions": [
                        {"name": "BetaFn", "va": "0x00400004", "end_va": "0x0040000a"}
                    ],
                },
            ],
        }
        self.cfg_path.write_text(json.dumps(self.cfg), encoding="utf-8")

        (self.bld / "Fake" / "alpha.obj").write_bytes(b"a")
        (self.bld / "Fake" / "beta.obj").write_bytes(b"b")

        self.p_root = patch.object(diff_func, "DECOMP_ROOT", self.root)
        self.p_build = patch.object(diff_func, "BUILD_DIR", self.bld)
        self.p_root.start()
        self.p_build.start()

    def tearDown(self):
        self.p_root.stop()
        self.p_build.stop()
        self.tmp.cleanup()

    def _fake_parse(self, obj_path: Path):
        if obj_path.stem == "alpha":
            return {"AlphaFn": b"\x55\x8b\xec\xc3"}, {"AlphaFn": set()}
        return {"BetaFn": b"\xb8\x02\x00\x00\x00\xc3"}, {"BetaFn": set()}

    def test_unit_filter_by_stem_and_source_and_comma(self):
        with patch.object(diff_func, "parse_obj_functions", side_effect=self._fake_parse):
            buf = io.StringIO()
            with contextlib.redirect_stdout(buf):
                res = diff_func.diff_config(
                    self.cfg_path, False, False, unit_filters=["alpha"]
                )
            self.assertIsNotNone(res)
            self.assertEqual(res[1:3], (1, 1))
            self.assertIn("alpha.cpp", buf.getvalue())
            self.assertNotIn("beta.cpp", buf.getvalue())

            buf = io.StringIO()
            with contextlib.redirect_stdout(buf):
                res = diff_func.diff_config(
                    self.cfg_path, False, False, unit_filters=["src/Fake/beta.cpp"]
                )
            self.assertIsNotNone(res)
            self.assertEqual(res[1:3], (0, 1))
            self.assertIn("beta.cpp", buf.getvalue())
            self.assertNotIn("alpha.cpp", buf.getvalue())

            buf_err = io.StringIO()
            with contextlib.redirect_stderr(buf_err):
                res = diff_func.diff_config(
                    self.cfg_path, False, False, unit_filters=["missing_unit"]
                )
            self.assertIsNone(res)
            self.assertIn("missing_unit", buf_err.getvalue())

    def test_summary_hides_clean_unit_headers(self):
        with patch.object(diff_func, "parse_obj_functions", side_effect=self._fake_parse):
            buf = io.StringIO()
            with contextlib.redirect_stdout(buf):
                res = diff_func.diff_config(self.cfg_path, False, False, summary=True)
            self.assertIsNotNone(res)
            out = buf.getvalue()
            self.assertNotIn("=== src/Fake/alpha.cpp", out)
            self.assertIn("=== src/Fake/beta.cpp", out)
            self.assertIn("[DIFF ] BetaFn", out)

    def test_main_rejects_unit_with_write_progress(self):
        progress = self.root / "progress.json"
        argv = [
            "diff_func.py",
            "--config", str(self.cfg_path),
            "--unit", "alpha",
            "--write-progress", str(progress),
        ]
        err = io.StringIO()
        with patch.object(sys, "argv", argv), contextlib.redirect_stderr(err):
            rc = diff_func.main()
        self.assertEqual(rc, 1)
        self.assertIn("--unit cannot be combined with --write-progress", err.getvalue())
        self.assertFalse(progress.exists())

    def test_write_progress_returns_delta_summary(self):
        progress = self.root / "progress.json"
        existing = {
            "schema_version": 1,
            "revision": "0" * 40,
            "targets": [
                {
                    "name": "Fake",
                    "units": [
                        {
                            "source": "src/Fake/alpha.cpp",
                            "functions": [
                                {"name": "AlphaFn", "orig_bytes": 4, "exact": True}
                            ],
                        }
                    ],
                },
                {
                    "name": "Sibling",
                    "units": [],
                },
            ],
        }
        progress.write_text(json.dumps(existing), encoding="utf-8")
        updated_fake = {
            "name": "Fake",
            "units": [
                {
                    "source": "src/Fake/alpha.cpp",
                    "functions": [
                        {"name": "AlphaFn", "orig_bytes": 4, "exact": True},
                        {"name": "BetaFn", "orig_bytes": 10, "exact": True},
                    ],
                }
            ],
        }
        with patch.object(diff_func.subprocess, "check_output", return_value="abc123\n"):
            delta = diff_func.write_progress(progress, [updated_fake])
        self.assertEqual(delta, "Fake +1 funcs (+10B); 0 other targets modified")
        with patch.object(diff_func.subprocess, "check_output", return_value="abc123\n"):
            delta_same = diff_func.write_progress(progress, [updated_fake])
        self.assertEqual(delta_same, "no match delta; 0 other targets modified")


if __name__ == "__main__":
    unittest.main()
