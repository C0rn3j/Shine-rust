#!/usr/bin/env python3
import csv
from pathlib import Path
import tempfile
import unittest

from re_tracking import EVIDENCE, MILESTONES, category, evidence, priority, tracking


class TrackingTests(unittest.TestCase):
    def test_helpers(self):
        def role(name):
            return category(dict(name=name, address="10001000"))
        self.assertEqual(role("Catch@10001000"), "catch")
        self.assertEqual(role("Unwind@10001000"), "unwind")
        self.assertEqual(role("Catch@10002000"), "unclassified")
        self.assertEqual(role("CrtStackProbe"), "stack-probe")
        self.assertEqual(role("CheckArrayUnwindException"), "crt-helper")
        self.assertEqual(role("ExitCallback_10001000"), "unclassified")
        self.assertEqual(priority({"fallthrough"}, "unwind", []), "high")
        self.assertEqual(priority({"register-or-stack", "no-references"}, "catch", []), "high")

    def test_slot_sources_and_independence(self):
        functions = [dict(address=str(i), name="Named", issues="", entry_pre_comment=text)
                     for i, text in enumerate(["stack-slot reuse", "reuses first animation slot", ""])]
        audit = {"findings": [dict(reason="shared-stack-slot", va="2", evidence="stack[-4] a; b")]}
        with tempfile.TemporaryDirectory() as tmp:
            p = Path(tmp) / "evidence.csv"
            p.write_text("program,address,name,milestone,evidence\nShineEng,0,Named,abi_verified,fixture\n")
            rows = list(tracking("ShineEng", functions, audit, p))
            self.assertEqual([r["slot_reuse"] for r in rows], ["documented", "unknown", "candidate"])
            self.assertEqual(rows[0]["abi_verified"], "verified")
            self.assertEqual(rows[0]["return_verified"], "unknown")
            self.assertEqual(rows[1]["identified"], "named")
            functions[0]["name"] = "Renamed"
            self.assertIsNone(evidence("ShineEng", {"0": functions[0]}, p)["0"]["abi_verified"])
            self.assertEqual(next(tracking("ShineEng", functions, audit, p))["abi_verified"], "unknown")
            with p.open("a") as out:
                out.write("ShineEng,0,Named,abi_verified,duplicate\n")
            with self.assertRaises(ValueError):
                evidence("ShineEng", {}, p)

    def test_every_entry_and_manual_claim(self):
        for dll in ("ShineEng", "RendOGL"):
            def read(suffix):
                with (EVIDENCE.parent / (dll + suffix)).open(newline="", encoding="utf-8") as stream:
                    return list(csv.DictReader(stream))
            rows = read("-re.csv")
            self.assertEqual([r["address"] for r in rows], [r["address"] for r in read(".csv")])
            reviews = evidence(dll, {r["address"]: r for r in rows})
            for r in rows:
                for key in MILESTONES:
                    self.assertEqual(r[key] == "verified", bool(reviews[r["address"]].get(key)))


if __name__ == "__main__":
    unittest.main()
