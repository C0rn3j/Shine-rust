#!/usr/bin/env python3
"""Check generated analysis inventories and failure handling without a running project."""
import csv
import json
import unittest

from analysis_report import VIRTUAL_CALLS, PROGRAMS, annotate_virtual_calls, quality


def rows(filename):
    with (VIRTUAL_CALLS.parent / filename).open(encoding="utf-8", newline="") as stream:
        return list(csv.DictReader(stream))


class AnalysisTests(unittest.TestCase):
    def test_quality_join(self):
        funcs = [{"address": "10001000"}]
        audit = {"decompiled_entries": ["10001000"], "findings": [
            {"va": "10001000", "reason": "no-references"},
            {"va": "10001000", "reason": "register-or-stack", "evidence": "unaff_ESI"},
            {"va": "10001003", "reason": "unowned-code"},
        ]}
        sig = {"findings": [{"key": "10001000", "kind": "undefined-return"}]}
        result, = quality(funcs, audit, sig)
        self.assertEqual(result["issues"], "no-references|register-or-stack|undefined-return")
        self.assertEqual(result["dependencies"], "unaff_ESI")
        audit["decompiled_entries"] = []
        with self.assertRaisesRegex(ValueError, "Incomplete"):
            list(quality(funcs, audit, sig))

    def test_virtual_target_mismatch(self):
        calls = [{"va": "2", "caller": "1", "kind": "indirect", "operand": "CALL [ECX + 0x80]"}]
        slots = [{"table": "3", "offset": 128, "target": "4"}]
        review = [{"program": "test", "caller": "1", "site": "2", "table": "3",
                   "offset": "128", "target": "5"}]
        with self.assertRaisesRegex(ValueError, "Stale"):
            annotate_virtual_calls("test", calls, slots, review)

    def test_inventory_consistency(self):
        for name, digest in PROGRAMS.items():
            with self.subTest(dll=name):
                functions = {r["address"] for r in rows(name + ".csv")}
                checks = rows(name + "-function-quality.csv")
                self.assertEqual(len(checks), len(functions))
                self.assertEqual({r["address"] for r in checks}, functions)
                graph = json.loads((VIRTUAL_CALLS.parent / (name + "-callgraph.json")).read_text())
                self.assertEqual(graph["program"]["sha256"].lower(), digest)
                slots = {(s["table"], int(s["offset"])): s["target"]
                         for s in rows(name + "-vtables.csv")}
                for site in graph["calls"]:
                    self.assertIn(site["caller"], functions)
                    if site["kind"] == "virtual":
                        for t in site["reviewed_targets"]:
                            self.assertEqual(slots[t["table"], t["offset"]], t["target"])
                for cb in rows(name + "-callbacks.csv"):
                    if cb["table"]:
                        self.assertEqual(slots[cb["table"], int(cb["offset"])], cb["target"])
                for alias in rows(name + "-typedefs.csv"):
                    for use in json.loads(alias["uses"] or "[]"):
                        self.assertIn(use["va"], functions)

    def test_sonic_evidence(self):
        aliases = rows("ShineEng-typedefs.csv")
        self.assertTrue(any(r["component_offset"] == "36" and
                            r["pointee"] == "/ghidra-mcp/VolumeBuhhRayContribution" and
                            any(u["va"] == "10060e30" and u["name"] == "directionZ"
                                for u in json.loads(r["uses"] or "[]")) for r in aliases))
        self.assertTrue(any(r["va"] == "10340350" and r["parent"] == "103401b8"
                            for r in rows("ShineEng-classes.csv")))


if __name__ == "__main__":
    unittest.main()
