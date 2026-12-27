#!/usr/bin/env python3
import contextlib
import importlib.util
import io
import sys
import tempfile
import unittest
import urllib.error
from pathlib import Path
from unittest.mock import patch

spec = importlib.util.spec_from_file_location(
    "export_progress_mcp", Path(__file__).with_name("export_progress_mcp.py")
)
exporter = importlib.util.module_from_spec(spec)
spec.loader.exec_module(exporter)


class ExportTests(unittest.TestCase):
    def test_compiler_baseline(self):
        session = exporter.Session("http://localhost", "/ShineMap_v50.exe")
        self.assertEqual(session.binary, (exporter.ROOT / "Shine-archive/tools/ShineTools_extracted/ShineMap.exe").resolve())
        newer = exporter.Session("http://localhost", "/ShineMap_v51.exe")
        self.assertEqual(newer.binary, (exporter.ROOT / "Bin/srad/ShineRadiant/ShineMap.exe").resolve())
        self.assertNotEqual(session.digest, newer.digest)
        self.assertIn(session.program, exporter.REPORT_BINARIES)
        self.assertIn(newer.program, exporter.REPORT_BINARIES)
        editor = exporter.Session("http://localhost", "/ShineRadiant.exe")
        self.assertEqual(editor.binary, (exporter.ROOT / "Bin/srad/ShineRadiant/ShineRadiant.exe").resolve())
        self.assertIn(editor.program, exporter.REPORT_BINARIES)
        d3d8 = exporter.Session("http://localhost", "/RendD3D8.dll")
        self.assertEqual(d3d8.binary, (exporter.ROOT / "NMG/HTT/Bin/RendD3D8.dll").resolve())
        self.assertIn(d3d8.program, exporter.REPORT_BINARIES)
        with self.assertRaises(ValueError):
            exporter.Session("http://localhost", "/ShineMap.exe")
        with self.assertRaises(ValueError):
            exporter.Session("http://localhost", "/ShineMap.dll")

    def run_main(self, side_effect):
        with tempfile.TemporaryDirectory() as directory:
            with patch.object(sys, "argv", ["export", "http://localhost:8089", directory]):
                with patch.object(exporter, "request", side_effect=side_effect):
                    with contextlib.redirect_stderr(io.StringIO()):
                        return exporter.main()

    def test_connection_refused_requests_fallback(self):
        self.assertEqual(self.run_main(urllib.error.URLError(ConnectionRefusedError())), 75)

    def test_timeout_does_not_request_fallback(self):
        with self.assertRaises(urllib.error.URLError):
            self.run_main(urllib.error.URLError(TimeoutError()))

    def test_reachable_server_missing_script_endpoint_fails(self):
        with self.assertRaisesRegex(RuntimeError, "does not advertise"):
            self.run_main([{"tools": []}])

    def test_wrong_project_path_fails(self):
        with self.assertRaisesRegex(RuntimeError, "unexpected executable path"):
            self.run_main([
                {"tools": [{"path": "/run_ghidra_script"}]},
                {"executable_path": "/wrong/ShineEng.dll"},
            ])

    def test_wrong_hash_fails(self):
        with self.assertRaisesRegex(RuntimeError, "unexpected recorded SHA-256"):
            self.run_main([
                {"tools": [{"path": "/run_ghidra_script"}]},
                {"executable_path": str(exporter.ROOT / "Bin/ShineEng.dll")},
                {"options": [{"name": "Executable SHA256", "value": "wrong"}]},
            ])


if __name__ == "__main__":
    unittest.main()
