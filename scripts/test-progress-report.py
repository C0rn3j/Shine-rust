#!/usr/bin/env python3
import copy
import importlib.util
from pathlib import Path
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


if __name__ == "__main__":
    unittest.main()
