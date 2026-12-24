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
        old = dict(functions=[dict(address="1000", name="Obj::GetOld")],
                   globals=[dict(address="2000", name="g_old")],
                   structs=[dict(path="/Obj", size="16", fields=json.dumps(old_fields))],
                   enums=[dict(path="/Mode", values='{"OLD_MODE":1}')])
        current = dict(functions=[dict(address="1000", name="Obj::GetNew")],
                       globals=[dict(address="2000", name="g_new")],
                       structs=[dict(path="/Obj", size=20, fields=[
                           dict(old_fields[0], offset=8, type="/float[2]"),
                           dict(old_fields[1], name="knownField", offset=16)])],
                       enums=[dict(path="/Mode", values={"MODE": 1})])
        drift, names = qa.changes(old, current)
        self.assertEqual(names, {"Obj::GetOld", "GetOld", "oldField", "g_old", "OLD_MODE"})
        self.assertEqual({r["kind"] for r in drift},
                         {"structure-size", "field-offset", "removed-field", "array-type"})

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
            save("validation", findings=old["annotations"][:1])
            save("audit", findings=[dict(reason="decompiler-warning", va="1", evidence="new warning")],
                 placeholder_fields=[])
            with patch.object(qa, "baseline", return_value=old):
                r = qa.compare("ShineEng", root, root, "test", [])
            self.assertEqual([x["detail"] for x in r["new"]], ["new warning"])
            self.assertEqual([x["detail"] for x in r["resolved"]], ["old warning"])
            self.assertFalse(r["initial_baseline"])


if __name__ == "__main__":
    unittest.main()
