#!/usr/bin/env python3
import copy
import importlib.util
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

root = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("progress_report", root / "scripts/progress-report.py")
report = importlib.util.module_from_spec(spec)
spec.loader.exec_module(report)


class ProgressTests(unittest.TestCase):
    def setUp(self):
        self.manifest = report.load(root / "progress/shineeng.json")
        self.inventory = {
            "schema": 1,
            "program": {"name": "ShineEng.dll", "sha256": self.manifest["sha256"]},
            "functions": [{"rva": key, "address": key, "name": key}
                          for key in self.manifest["functions"]] +
                         [{"rva": "123", "address": "123", "name": "unknown"}],
            "structs": [{"path": "/test/example", "fields": []}],
        }

    def test_seed_and_unknown(self):
        output = report.generate(self.inventory, self.manifest, root.parent / "Bin/ShineEng.dll")
        self.assertEqual(len(output["functions"]), len(self.manifest["functions"]) + 1)
        self.assertEqual(output["functions"][-1]["progress"]["implementation"], "unknown")
        self.assertEqual(output["structs"][0]["progress"]["status"], "unknown")

    def test_wrong_hash(self):
        self.inventory["program"]["sha256"] = "0" * 64
        with self.assertRaisesRegex(ValueError, "hashes differ"):
            report.generate(self.inventory, self.manifest, None)

    def test_missing_function(self):
        self.inventory["functions"].pop(0)
        with self.assertRaisesRegex(ValueError, "missing from Ghidra"):
            report.generate(self.inventory, self.manifest, None)

    def test_duplicate_rva(self):
        self.inventory["functions"].append(copy.copy(self.inventory["functions"][0]))
        with self.assertRaisesRegex(ValueError, "duplicate inventory RVA"):
            report.generate(self.inventory, self.manifest, None)

    def test_invalid_source(self):
        self.manifest["functions"]["0x260f0"]["rust"] = ["src/main.rs::not_a_function"]
        with self.assertRaisesRegex(ValueError, "symbol not found"):
            report.generate(self.inventory, self.manifest, None)

    def test_bypass_not_full_replacement(self):
        entry = self.manifest["functions"]["0x13d370"]
        entry["deployment"] = "fully_replaced"
        with self.assertRaisesRegex(ValueError, "requires fully implemented"):
            report.generate(self.inventory, self.manifest, None)

    def test_vtable_slots_require_rvas(self):
        entry = self.manifest["functions"]["0x12da20"]
        for slots in ([], ["-1"], ["not-a-slot"], ["0xABCD"]):
            entry["vtable_slots"] = slots
            with self.assertRaisesRegex(ValueError, "vtable"):
                report.generate(self.inventory, self.manifest, None)

    def test_selects_both_manifests_by_hash(self):
        self.assertEqual(report.select_manifest(self.inventory).name, "shineeng.json")
        renderer = report.load(root / "progress/opengl.json")
        self.inventory["program"]["sha256"] = renderer["sha256"]
        self.assertEqual(report.select_manifest(self.inventory).name, "opengl.json")
        self.inventory["program"]["sha256"] = "0" * 64
        with self.assertRaisesRegex(ValueError, "exactly one manifest"):
            report.select_manifest(self.inventory)

    def test_renderer_manifest_and_cli(self):
        renderer = report.load(root / "progress/opengl.json")
        inventory = {
            "schema": 1,
            "program": {"name": "RendOGL.dll", "sha256": renderer["sha256"]},
            "functions": [{"rva": "7b610", "address": "2007b610", "name": "renderer_init"},
                          {"rva": "1000", "address": "20001000", "name": "unknown"}],
            "structs": [],
        }
        result = report.generate(inventory, renderer, root.parent / "Bin/RendOGL.dll")
        self.assertEqual(result["functions"][0]["progress"]["verification"], "unverified")
        self.assertEqual(result["functions"][1]["progress"]["implementation"], "unknown")
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "inventory.json"
            output = Path(directory) / "report.json"
            path.write_text(json.dumps(inventory), encoding="utf-8")
            run = subprocess.run([sys.executable, str(root / "scripts/progress-report.py"),
                                  str(path), "--json", str(output)],
                                 capture_output=True, text=True)
            self.assertEqual(run.returncode, 0, run.stderr)
            self.assertEqual(json.loads(output.read_text())["functions"][0]["progress"]["switch"],
                             "SHINE_FIX_GL_EXTENSIONS")

    def test_ambiguous_manifest_fails(self):
        with tempfile.TemporaryDirectory() as directory:
            duplicate = Path(directory) / "duplicate.json"
            duplicate.write_text(json.dumps(self.manifest), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "found 2"):
                report.select_manifest(self.inventory, [root / "progress/shineeng.json", duplicate])


if __name__ == "__main__":
    unittest.main()
