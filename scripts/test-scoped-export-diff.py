#!/usr/bin/env python3
"""Unit tests for scripts/scoped_export_diff.py."""

import csv
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import scoped_export_diff as sed


def write_csv(path: Path, fieldnames, rows):
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("w", encoding="utf-8", newline="") as f:
        w = csv.DictWriter(f, fieldnames=fieldnames, lineterminator="\n")
        w.writeheader()
        for row in rows:
            w.writerow(row)


def read_csv(path: Path):
    with path.open("r", encoding="utf-8", newline="") as f:
        return list(csv.DictReader(f))


class ScopedExportDiffTests(unittest.TestCase):
    def _seed_repo(self, root: Path):
        prog = root / "progress"
        fresh = root / "fresh"
        prog.mkdir()
        fresh.mkdir()

        func_cols = ["address", "rva", "name", "return", "params", "comment", "implementation", "verification", "deployment", "rust", "call_sites", "switch"]
        struct_cols = ["path", "size", "alignment", "packed", "description", "fields", "status", "rust", "evidence", "notes"]
        ann_cols = ["kind", "key", "detail"]
        enum_cols = ["path", "size", "description", "values"]

        base_funcs = [
            {"address": "10001000", "rva": "1000", "name": "Foo", "return": "/void", "params": "/ghidra-mcp/Base * this"},
            {"address": "10002000", "rva": "2000", "name": "Bar", "return": "/void", "params": "/int x"},
            {"address": "10003000", "rva": "3000", "name": "Baz", "return": "/void", "params": "/ghidra-mcp/Child * this"},
        ]
        base_structs = [
            {"path": "/ghidra-mcp/Base", "size": "8", "alignment": "1", "packed": "False", "fields": '[{"offset":0,"type":"/ghidra-mcp/MyEnum"}]'},
            {"path": "/ghidra-mcp/Child", "size": "16", "alignment": "1", "packed": "False", "fields": '[{"offset":0,"type":"/ghidra-mcp/Base"}]'},
            {"path": "/ghidra-mcp/Unrelated", "size": "4", "alignment": "1", "packed": "False", "fields": '[]'},
        ]
        base_enums = [
            {"path": "/ghidra-mcp/MyEnum", "size": "4", "description": "", "values": "{}"},
        ]
        base_anns = [
            {"kind": "untyped-this", "key": "10001000", "detail": "Foo(void * this)"},
            {"kind": "untyped-this", "key": "10002000", "detail": "Bar(void * this)"},
        ]

        write_csv(prog / "ShineEng.csv", func_cols, base_funcs)
        write_csv(prog / "ShineEng-structs.csv", struct_cols, base_structs)
        write_csv(prog / "ShineEng-enums.csv", enum_cols, base_enums)
        write_csv(prog / "ShineEng-annotations.csv", ann_cols, base_anns)

        # Fresh export updates both Foo (selected via enum/struct closure), Bar (out of scope), and Baz (dependent).
        fresh_funcs = [
            {"address": "10001000", "rva": "1000", "name": "FooUpdated", "return": "/void", "params": "/ghidra-mcp/Base * this"},
            {"address": "10002000", "rva": "2000", "name": "BarFresh", "return": "/void", "params": "/int x"},
            {"address": "10003000", "rva": "3000", "name": "BazUpdated", "return": "/void", "params": "/ghidra-mcp/Child * this"},
        ]
        fresh_structs = [
            {"path": "/ghidra-mcp/Base", "size": "12", "alignment": "1", "packed": "False", "fields": '[{"offset":0,"type":"/ghidra-mcp/MyEnum"}]'},
            {"path": "/ghidra-mcp/Child", "size": "20", "alignment": "1", "packed": "False", "fields": '[{"offset":0,"type":"/ghidra-mcp/Base"}]'},
            {"path": "/ghidra-mcp/Unrelated", "size": "99", "alignment": "1", "packed": "False", "fields": '[]'},
        ]
        fresh_enums = [
            {"path": "/ghidra-mcp/MyEnum", "size": "4", "description": "updated", "values": "{}"},
        ]
        fresh_anns = [
            {"kind": "untyped-this", "key": "10002000", "detail": "Bar(void * this)"},
        ]
        write_csv(fresh / "ShineEng.csv", func_cols, fresh_funcs)
        write_csv(fresh / "ShineEng-structs.csv", struct_cols, fresh_structs)
        write_csv(fresh / "ShineEng-enums.csv", enum_cols, fresh_enums)
        write_csv(fresh / "ShineEng-annotations.csv", ann_cols, fresh_anns)

        subprocess.run(["git", "init", "-q", str(root)], check=True)
        subprocess.run(["git", "-C", str(root), "config", "user.email", "t@example.com"], check=True)
        subprocess.run(["git", "-C", str(root), "config", "user.name", "Test"], check=True)
        subprocess.run(["git", "-C", str(root), "add", "progress"], check=True)
        subprocess.run(["git", "-C", str(root), "commit", "-q", "-m", "base"], check=True)
        return prog, fresh, func_cols

    def test_transitive_closure_and_scoped_apply_preserves_unrelated(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            prog, fresh, func_cols = self._seed_repo(root)

            # Simulate an unrelated uncommitted edit to Bar in progress/ShineEng.csv.
            rows = read_csv(prog / "ShineEng.csv")
            for r in rows:
                if r["address"] == "10002000":
                    r["name"] = "BarLocalUserEdit"
            write_csv(prog / "ShineEng.csv", func_cols, rows)

            sel = sed.compute_closure("ShineEng", fresh, prog, [], [], ["MyEnum"])
            self.assertIn("/ghidra-mcp/Base", sel.structs)
            self.assertIn("/ghidra-mcp/Child", sel.structs)
            self.assertNotIn("/ghidra-mcp/Unrelated", sel.structs)
            self.assertIn("10001000", sel.addresses)
            self.assertIn("10003000", sel.addresses)
            self.assertNotIn("10002000", sel.addresses)

            deltas = sed.diff_tables("ShineEng", fresh, prog, sel, repo_root=root, base_rev="HEAD")
            written = sed.apply_deltas("ShineEng", prog, deltas)
            self.assertIn("ShineEng.csv", written)
            self.assertIn("ShineEng-structs.csv", written)
            self.assertIn("ShineEng-enums.csv", written)
            self.assertIn("ShineEng-annotations.csv", written)

            after_funcs = {r["address"]: r["name"] for r in read_csv(prog / "ShineEng.csv")}
            self.assertEqual(after_funcs["10001000"], "FooUpdated")
            self.assertEqual(after_funcs["10003000"], "BazUpdated")
            self.assertEqual(after_funcs["10002000"], "BarLocalUserEdit")

            after_structs = {r["path"]: r["size"] for r in read_csv(prog / "ShineEng-structs.csv")}
            self.assertEqual(after_structs["/ghidra-mcp/Base"], "12")
            self.assertEqual(after_structs["/ghidra-mcp/Child"], "20")
            self.assertEqual(after_structs["/ghidra-mcp/Unrelated"], "4")

            after_anns = read_csv(prog / "ShineEng-annotations.csv")
            self.assertEqual(len(after_anns), 1)
            self.assertEqual(after_anns[0]["key"], "10002000")

    def test_concurrent_edit_conflict_aborts_without_force(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            prog, fresh, func_cols = self._seed_repo(root)

            # Simulate a concurrent edit to Foo (which IS selected).
            rows = read_csv(prog / "ShineEng.csv")
            for r in rows:
                if r["address"] == "10001000":
                    r["name"] = "FooConcurrent"
            write_csv(prog / "ShineEng.csv", func_cols, rows)

            sel = sed.compute_closure("ShineEng", fresh, prog, ["0x10001000"], [], [], include_dependents=False)
            deltas = sed.diff_tables("ShineEng", fresh, prog, sel, repo_root=root, base_rev="HEAD")
            with self.assertRaisesRegex(RuntimeError, "concurrent edit"):
                sed.apply_deltas("ShineEng", prog, deltas)

            # With force=True, selected key is updated cleanly.
            sed.apply_deltas("ShineEng", prog, deltas, force=True)
            after_funcs = {r["address"]: r["name"] for r in read_csv(prog / "ShineEng.csv")}
            self.assertEqual(after_funcs["10001000"], "FooUpdated")


if __name__ == "__main__":
    unittest.main()
