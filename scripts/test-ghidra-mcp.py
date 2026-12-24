#!/usr/bin/env python3
"""Offline tests; set SHINE_TEST_GHIDRA=1 for read-only live regressions."""
import base64
import json
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import Mock, patch

from ghidra_mcp import SCRIPTS, Session, assert_layout, diagnostics


class HelperTests(unittest.TestCase):
    def setUp(self):
        self.api = Mock()
        self.s = Session("http://localhost", "/ShineEng.dll", self.api)

    def test_explicit_target(self):
        with self.assertRaises(ValueError):
            Session("http://localhost", "ShineEng.dll")

    def test_disk_mismatch(self):
        with tempfile.TemporaryDirectory() as tmp:
            self.s.binary = Path(tmp) / "wrong.dll"
            self.s.binary.write_bytes(b"wrong")
            self.api.side_effect = [
                {"executable_path": str(self.s.binary)},
                {"options": [{"name": "Executable SHA256", "value": self.s.digest}]},
                {"token": "1:epoch:2"},
            ]
            with self.assertRaisesRegex(RuntimeError, "on-disk"):
                self.s.verify()

    def test_batches_and_stale_snapshot(self):
        addresses = [f"{0x10000000+i:x}" for i in range(21)]
        self.s.verify = Mock(return_value="one")
        def fake(base, path, query, **kwargs):
            self.assertEqual(query["program"], "/ShineEng.dll")
            if path == "/get_change_token":
                return {"token": "two"}
            batch = query["functions"].split(",")
            self.assertLessEqual(len(batch), 20)
            return {"functions": {a: {"entry_point": a, "decompiled_code": "code"} for a in batch}}
        self.api.side_effect = fake
        with self.assertRaisesRegex(RuntimeError, "changed"):
            self.s.decompile(addresses)
        self.assertEqual(self.api.call_count, 3)

    def test_failed_script_preserves_output(self):
        self.s.verify = Mock(return_value="same")
        self.api.side_effect = [{"token": "same"}, {"success": False, "error": "scripts disabled"}]
        with tempfile.TemporaryDirectory() as tmp:
            output = Path(tmp) / "old.json"
            output.write_text("original")
            with self.assertRaisesRegex(RuntimeError, "scripts disabled"):
                self.s.script("test.java", output)
            self.assertEqual(output.read_text(), "original")

    def test_preview_binding_and_partial_failure(self):
        a = "1005fb90"
        self.s.decompile = Mock(return_value=("one", {a: {"signature": "old"}}))
        variables = {"v": {"name": "radius"}}
        ticket = self.s.edit(a, variables=variables)["token"]
        with self.assertRaisesRegex(RuntimeError, "preview"):
            self.s.edit(a, prototype="void f(void)", apply=True, expected=ticket)
        self.api.assert_not_called()
        self.api.side_effect = [{"token": "one"}, {"success": True, "failed": ["v"]}]
        with self.assertRaisesRegex(RuntimeError, "failed"):
            self.s.edit(a, variables=variables, apply=True, expected=ticket)
        self.assertEqual(self.api.call_count, 2)

    def test_layout_drift(self):
        data = {"structs": [{"path": "/s", "size": 8, "fields": [{"name": "x", "offset": 4}]}]}
        assert_layout(data, "/s", 8, {"x": 4})
        with self.assertRaises(ValueError):
            assert_layout(data, "/s", 8, {"x": 0})

    def test_combined_edit_is_one_revision_bound_script(self):
        a = "1005fb90"
        def snapshot(rev, text):
            return (f"1:epoch:{rev}", {a: {"signature": text, "decompiled_code": text}})
        old = snapshot(5, "old\n")
        self.s.decompile = Mock(side_effect=[old, old, snapshot(6, "new\n")])
        edits = {"prototype": "int __cdecl F(int count)", "variables": {"count": {"name": "length"}}}
        ticket = self.s.edit(a, **edits)["token"]
        self.api.assert_not_called()
        self.api.side_effect = [{"token": old[0]}, {"success": True,
                                "console_output": "SHINE_FUNCTION_EDITS_APPLIED"}]
        result = self.s.edit(a, apply=True, expected=ticket, **edits)
        self.assertIn("+new", result["diff"])
        self.assertEqual(self.api.call_count, 2)
        call = self.api.call_args
        self.assertEqual(call.args[1], "/run_ghidra_script")
        payload = json.loads(base64.b64decode(call.kwargs["body"]["args"].split()[1]))
        self.assertEqual(payload, dict(edits, revision=5, function=a, sha256=self.s.digest))

    def test_diagnostics(self):
        self.assertEqual(diagnostics("// WARNING: foo\nunaff_EBP + unaff_EBP + extraout_EAX"),
                         ["WARNING: foo", "extraout_EAX", "unaff_EBP"])


@unittest.skipUnless(os.getenv("SHINE_TEST_GHIDRA") == "1", "requires live Ghidra MCP")
class SonicTests(unittest.TestCase):
    def test_sonic(self):
        s = Session(os.getenv("GHIDRA_MCP_URL", "http://127.0.0.1:8089"), "/ShineEng.dll")
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            token = s.verify()
            progress = s.script(SCRIPTS / "ExportProgressInventory.java", root / "progress.json")
            entries = {f["address"] for f in progress["functions"]}
            self.assertTrue(entries.isdisjoint({"1005fa60", "1011db50"}))
            for entry in ("1005f970 1011daa0 1005e080 1005e370 1005e3d0 1005f830 1005f890 "
                          "10060750 100609c0 10060ac0 10067f10 1015319b 101531fb 1015325b").split():
                self.assertIn(entry, entries)
            assert_layout(progress, "/ghidra-mcp/CSVolumeBuhhObject", 0xfb8,
                          {"aTraces": 0x518, "aReflections": 0xb30, "stage": 0xfac})
            script = SCRIPTS / "ghidra" / "ExportAnalysis.java"
            report = s.script(script, root / "first.json")
            slots = {(r["table"], r["offset"]): r["target"] for r in report["vtable_candidates"]}
            self.assertEqual(slots["10157b1c", 160], "1005fb90")
            self.assertEqual(slots["10157db0", 160], "10060bf0")
            parents = {r["va"]: r["parent"] for r in report["registrations"]}
            self.assertEqual(parents["10340350"], "103401b8")
            for scope, key in [("calls", "calls"), ("classes", "registrations"),
                               ("vtables", "vtable_candidates")]:
                subset = s.report(scope, root / f"{scope}.json")
                self.assertEqual(subset[key], report[key])
            for scope, kinds in {
                "callbacks": {"possible-callback", "interior-pointer", "nonentry-reference"},
                "unregistered": {"unowned-code", "executable-gap"},
                "signatures": {"undefined-return", "generic-parameter", "untyped-this", "stack-cleanup",
                               "comment-arguments", "comment-return", "comment-convention"},
                "globals": {"undefined-global", "shadowed-global", "pointer-cvar", "global-prefix",
                            "missing-callback"},
            }.items():
                findings = s.report(scope, root / f"{scope}.json")["findings"]
                self.assertTrue(findings)
                self.assertLessEqual({r.get("reason", r.get("kind")) for r in findings}, kinds)
            self.assertEqual(report, s.script(script, root / "second.json"))
            s.check(token)


if __name__ == "__main__":
    unittest.main()
