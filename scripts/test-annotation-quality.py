#!/usr/bin/env python3
"""Regression tests for the annotation comparison and rename checks."""
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import annotation_quality as qa


class QualityTests(unittest.TestCase):
    def test_layout_and_obsolete_names(self):
        old_fields = [{"name": "item", "offset": 4, "length": 8, "type": "/int[2]"},
                      {"name": "oldField", "offset": 12, "length": 4, "type": "/int"}]
        old = dict(functions=[dict(address="1000", name="Obj::GetOld"),
                              dict(address="1001", name="Qualified"),
                              dict(address="1002", name="ObjA::Keep")],
                   globals=[dict(address="2000", name="g_old")],
                   structs=[dict(path="/Obj", size="16", fields=json.dumps(old_fields))],
                   enums=[dict(path="/Mode", values='{"OLD_MODE":1}')])
        current = dict(functions=[dict(address="1000", name="Obj::GetNew"),
                                  dict(address="1001", name="Obj::Qualified"),
                                  dict(address="1002", name="ObjB::Keep")],
                       globals=[dict(address="2000", name="g_new")],
                       structs=[dict(path="/Obj", size=20, fields=[
                           dict(old_fields[0], offset=8, type="/float[2]"),
                           dict(old_fields[1], name="knownField", offset=16)])],
                       enums=[dict(path="/Mode", values={"MODE": 1})])
        drift, names = qa.changes(old, current)
        self.assertEqual(names, {"Obj::GetOld", "GetOld", "ObjA::Keep", "oldField", "g_old", "OLD_MODE"})
        self.assertEqual({r["kind"] for r in drift},
                         {"structure-size", "field-offset", "removed-field", "added-field", "array-type"})

    def test_downstream(self):
        def struct(path, target):
            return dict(path=path, fields=[dict(name="value", type=target)])
        def function(va, ret):
            return dict(address=va, return_type=ret, parameters=[], calling_convention="__cdecl")
        funcs = [function("1", "/Outer *"), function("2", "/Holder *"), function("3", "/int")]
        old = dict(functions=[{"address": f["address"], "return": f["return_type"], "params": ""}
                              for f in funcs], quality=[dict(address="3", calling_convention="__stdcall")])
        inv = dict(structs=[struct("/Outer", "/Leaf[4]"), struct("/Holder", "/Outer *")],
                   functions=funcs, globals=[dict(address="4", type="/Outer *32")])
        analysis = dict(typedefs=[dict(path="/Cursor", target="/Leaf *32", uses=[dict(va="5")])],
                        calls=[dict(caller="2", va="11", kind="direct", target="1"),
                               dict(caller="2", va="12", kind="virtual", reviewed_targets=[dict(target="3")]),
                               dict(caller="2", va="13", kind="indirect")])
        result = qa.downstream(old, inv, analysis, [dict(kind="field-type", key="/Leaf.x")])
        self.assertEqual(result["functions"], {"1": ["type-dependency"], "3": ["calling-convention"],
                                               "5": ["typedef-use"]})
        self.assertEqual(result["globals"], ["4"])
        self.assertEqual([r["site"] for r in result["callers"]], ["11", "12"])
        self.assertTrue(any(r["owner"] == "/Holder" and r["pointer"] for r in result["dependencies"]))

    def test_rename_locations(self):
        sources = ["PLATE", "bookmark", "field-comment", "function"]
        rows = [dict(kind=k, key="1", text="oldCount and oldCount") for k in sources]
        rows.append(dict(kind="EOL", key="2", text="oldCounter unrelated_oldCount"))
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            files = ["progress/shineeng.json", "docs/API.md", "src/lib.rs"]
            for name in files:
                path = root / name
                path.parent.mkdir(exist_ok=True)
                path.write_text("before\noldCount\n")
            with patch.object(qa, "REPO", root), patch.object(qa, "git", return_value="\0".join(files)):
                hits = list(qa.stale({"oldCount"}, rows + list(qa.repository_lines())))
        self.assertEqual(len(hits), 7)
        self.assertEqual({r["key"] for r in hits if r["kind"] == "repository"},
                         {f + ":2" for f in files})

    def test_inferred_rename_crosses_dll_boundary(self):
        old = dict(functions=[], globals=[dict(address="1", name="g_nPrevious")],
                   structs=[], enums=[], annotations=[])
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for name in qa.PROGRAMS:
                texts = [] if name == "RendOGL" else [dict(kind="bookmark", key="2", text="g_nPrevious")]
                (root / f"{name}-texts.json").write_text(json.dumps(dict(
                    program=dict(sha256=qa.PROGRAMS[name]), annotations=texts)))
            for kind, data in {
                "inventory": dict(functions=[], globals=[], structs=[], enums=[]),
                "analysis": dict(calls=[], typedefs=[], vtable_candidates=[]),
                "audit": dict(findings=[], placeholder_fields=[]),
                "validation": dict(findings=[]),
            }.items():
                data["program"] = dict(sha256=qa.PROGRAMS["RendOGL"])
                (root / f"RendOGL-{kind}.json").write_text(json.dumps(data))
            empty_calls = root / "empty"
            empty_calls.touch()
            with patch.object(qa, "baseline", return_value=old), patch.object(qa, "repository_lines", return_value=[]), \
                    patch.object(qa, "VIRTUAL_CALLS", empty_calls):
                result = qa.compare("RendOGL", root, root, "test", [])
            self.assertCountEqual([(h["program"], h["key"], h["kind"]) for h in result["stale"]],
                                  [("ShineEng", "2", "bookmark"), ("RendD3D8", "2", "bookmark"),
                                   ("ShineMap_v50", "2", "bookmark"),
                                   ("ShineMap_v51", "2", "bookmark"), ("ShineRadiant", "2", "bookmark")])

    def test_initial_inventory_requires_no_existing_exports(self):
        with patch.object(qa, "git", return_value="progress/shinemap_v51.json\n"):
            self.assertEqual(qa.baseline("ShineMap_v51", "HEAD")["functions"], [])
        with patch.object(qa, "git", return_value="progress/ShineMap_v51-globals.csv\n"):
            with self.assertRaisesRegex(ValueError, "Missing baseline"):
                qa.baseline("ShineMap_v51", "HEAD")
        with patch.object(qa, "git", return_value="progress/shineradiant.json\n"):
            self.assertEqual(qa.baseline("ShineRadiant", "HEAD")["functions"], [])
        with patch.object(qa, "git", return_value="progress/ShineRadiant-globals.csv\n"):
            with self.assertRaisesRegex(ValueError, "Missing baseline"):
                qa.baseline("ShineRadiant", "HEAD")
        with patch.object(qa, "git", return_value="progress/d3d8.json\n"):
            self.assertEqual(qa.baseline("RendD3D8", "HEAD")["functions"], [])
        with patch.object(qa, "git", return_value="progress/RendD3D8-globals.csv\n"):
            with self.assertRaisesRegex(ValueError, "Missing baseline"):
                qa.baseline("RendD3D8", "HEAD")

    def test_new_warning_separate_from_backlog(self):
        old = dict(functions=[], globals=[], enums=[], structs=[], annotations=[
            dict(kind="generic-parameter", key="1", detail="param_1"),
            dict(kind="decompiler-warning", key="1", detail="old warning")])
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            def save(kind, **fields):
                fields["program"] = {"sha256": qa.PROGRAMS["ShineEng"]}
                (root / f"ShineEng-{kind}.json").write_text(json.dumps(fields))
            save("inventory", functions=[], globals=[], enums=[], structs=[])
            save("analysis", calls=[], typedefs=[], vtable_candidates=[])
            save("validation", findings=old["annotations"][:1])
            save("audit", findings=[dict(reason="decompiler-warning", va="1", evidence="new warning")],
                 placeholder_fields=[])
            with patch.object(qa, "baseline", return_value=old), patch.object(qa, "VIRTUAL_CALLS", root / "empty"), \
                    patch.object(qa, "evidence", return_value={}):
                (root / "empty").touch()
                r = qa.compare("ShineEng", root, root, "test", [])
            self.assertEqual([x["detail"] for x in r["new"]], ["new warning"])
            self.assertEqual([x["detail"] for x in r["resolved"]], ["old warning"])
            self.assertFalse(r["initial_baseline"])


if __name__ == "__main__":
    unittest.main()
