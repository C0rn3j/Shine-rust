#!/usr/bin/env python3
"""Unit tests for build.py dependency tracking, incremental stamps, and batching."""

import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

SCRIPT_DIR = Path(__file__).resolve().parent
sys.path.insert(0, str(SCRIPT_DIR))
import build


class BuildScriptTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.inc = self.root / "include"
        self.src = self.root / "src" / "ShineEng"
        self.bld = self.root / "build"
        self.inc.mkdir(parents=True)
        self.src.mkdir(parents=True)
        self.bld.mkdir(parents=True)

        self.p_root = patch.object(build, "DECOMP_ROOT", self.root)
        self.p_build = patch.object(build, "BUILD_DIR", self.bld)
        self.p_root.start()
        self.p_build.start()

    def tearDown(self):
        self.p_root.stop()
        self.p_build.stop()
        self.tmp.cleanup()

    def test_collect_local_includes_recursive_and_ignores_missing(self):
        h_deep = self.inc / "deep.h"
        h_deep.write_text("#include <windows.h>\nint deep_val;\n", encoding="utf-8")
        h_top = self.inc / "top.h"
        h_top.write_text('#include "deep.h"\n#include "missing.h"\n', encoding="utf-8")
        h_rel = self.src / "local.h"
        h_rel.write_text('#include "top.h"\n', encoding="utf-8")
        cpp = self.src / "a.cpp"
        cpp.write_text('#include "local.h"\n#include "local.h"\n', encoding="utf-8")

        deps = build._collect_local_includes(cpp, self.inc, {})
        self.assertEqual(deps, sorted([cpp.resolve(), h_rel.resolve(), h_top.resolve(), h_deep.resolve()]))

    def test_incremental_stamp_invalidation(self):
        hdr = self.inc / "common.h"
        hdr.write_text("int x;\n", encoding="utf-8")
        cpp = self.src / "unit.cpp"
        cpp.write_text('#include "common.h"\nint f() { return 1; }\n', encoding="utf-8")
        unit = {"source": "src/ShineEng/unit.cpp", "compiler": "msvc6.4", "flags": ["/nologo", "/c", "/O2"]}
        obj = build.obj_path_for(unit)
        obj.parent.mkdir(parents=True, exist_ok=True)

        # Missing object -> stale.
        self.assertFalse(build._is_up_to_date(unit, self.inc, {}))
        obj.write_bytes(b"obj")
        self.assertFalse(build._is_up_to_date(unit, self.inc, {}))

        # Write stamp -> up to date.
        build._write_stamp(unit, self.inc, {})
        self.assertTrue(build._is_up_to_date(unit, self.inc, {}))

        # Flags change -> stale.
        changed_flags = {**unit, "flags": ["/nologo", "/c", "/O1"]}
        self.assertFalse(build._is_up_to_date(changed_flags, self.inc, {}))

        # Compiler change -> stale.
        changed_cc = {**unit, "compiler": "msvc6.5"}
        self.assertFalse(build._is_up_to_date(changed_cc, self.inc, {}))

        # Header change -> stale.
        hdr.write_text("int x; int y;\n", encoding="utf-8")
        st = hdr.stat()
        os.utime(hdr, ns=(st.st_atime_ns, st.st_mtime_ns + 1_000_000))
        self.assertFalse(build._is_up_to_date(unit, self.inc, {}))

        # Refresh stamp -> up to date again; source change -> stale.
        build._write_stamp(unit, self.inc, {})
        self.assertTrue(build._is_up_to_date(unit, self.inc, {}))
        cpp.write_text('#include "common.h"\nint f() { return 2; }\n', encoding="utf-8")
        st = cpp.stat()
        os.utime(cpp, ns=(st.st_atime_ns, st.st_mtime_ns + 1_000_000))
        self.assertFalse(build._is_up_to_date(unit, self.inc, {}))

        # Deleting .obj -> stale.
        build._write_stamp(unit, self.inc, {})
        obj.unlink()
        self.assertFalse(build._is_up_to_date(unit, self.inc, {}))

    def test_group_units_for_batch(self):
        units = [
            {"source": "src/ShineEng/a.cpp", "compiler": "msvc6.4", "flags": ["/O2"]},
            {"source": "src/ShineEng/b.cpp", "compiler": "msvc6.4", "flags": ["/O2"]},
            {"source": "src/ShineEng/c.cpp", "compiler": "msvc6.4", "flags": ["/O2"]},
            {"source": "src/ShineEng/d.cpp", "compiler": "msvc6.4", "flags": ["/O1"]},
            {"source": "src/ShineEng/sub/e.cpp", "compiler": "msvc6.4", "flags": ["/O2"]},
            {"source": "src/ShineEng/f.cpp", "compiler": "msvc6.5", "flags": ["/O2"]},
            {"source": "src/ShineEng/m1.asm", "compiler": "msvc6.4", "flags": ["/c", "/coff"]},
            {"source": "src/ShineEng/m2.asm", "compiler": "msvc6.4", "flags": ["/c", "/coff"]},
        ]
        batches = build.group_units_for_batch(units, batch_size=2)
        sizes = sorted(len(b) for b in batches)
        self.assertEqual(sizes, [1, 1, 1, 1, 1, 1, 2])
        flattened = sorted(u["source"] for b in batches for u in b)
        self.assertEqual(flattened, sorted(u["source"] for u in units))
        for b in batches:
            if any(build.is_asm_unit(u) for u in b):
                self.assertEqual(len(b), 1)

    def test_asm_stamp_and_includes(self):
        inc = self.inc / "defs.inc"
        inc.write_text("FOO equ 1\n", encoding="utf-8")
        asm = self.src / "mix.asm"
        asm.write_text('include "defs.inc"\ninclude <missing.inc>\n', encoding="utf-8")
        unit = {"source": "src/ShineEng/mix.asm", "compiler": "msvc6.4"}
        self.assertTrue(build.is_asm_unit(unit))
        self.assertEqual(build.default_flags_for(unit), build.DEFAULT_ASM_FLAGS)

        deps = build._collect_local_includes(asm, self.inc, {})
        self.assertEqual(deps, sorted([asm.resolve(), inc.resolve()]))

        obj = build.obj_path_for(unit)
        obj.parent.mkdir(parents=True, exist_ok=True)
        obj.write_bytes(b"obj")
        build._write_stamp(unit, self.inc, {})
        self.assertTrue(build._is_up_to_date(unit, self.inc, {}))

        # Included .inc change invalidates stamp.
        inc.write_text("FOO equ 2\n", encoding="utf-8")
        st = inc.stat()
        os.utime(inc, ns=(st.st_atime_ns, st.st_mtime_ns + 1_000_000))
        self.assertFalse(build._is_up_to_date(unit, self.inc, {}))

        # Explicit flags differing from DEFAULT_ASM_FLAGS invalidate stamp.
        build._write_stamp(unit, self.inc, {})
        self.assertTrue(build._is_up_to_date(unit, self.inc, {}))
        changed = {**unit, "flags": ["/nologo", "/c", "/coff"]}
        self.assertFalse(build._is_up_to_date(changed, self.inc, {}))

    def test_configurable_build_dir(self):
        ext = self.root / "external_build"
        unit = {"source": "src/ShineEng/foo.cpp"}
        self.assertEqual(build.obj_path_for(unit, build_dir=ext), ext / "ShineEng" / "foo.obj")

        orig_dir = build.BUILD_DIR
        try:
            self.assertEqual(build.set_build_dir(ext), ext.resolve())
            self.assertEqual(build.obj_path_for(unit), ext.resolve() / "ShineEng" / "foo.obj")
            self.assertEqual(build.set_build_dir(None), ext.resolve())
        finally:
            build.set_build_dir(orig_dir)

        inside = self.root / "build" / "ShineEng" / "foo.obj"
        outside = Path("/tmp/some-other-dir/ShineEng/foo.obj")
        self.assertEqual(build._display_path(inside), "build/ShineEng/foo.obj")
        self.assertEqual(build._display_path(outside), str(outside))

        env = os.environ.copy()
        env["DECOMP_BUILD_DIR"] = str(ext)
        out = subprocess.check_output(
            [
                sys.executable,
                "-c",
                "import sys; sys.path.insert(0, sys.argv[1]); import build, diff_func; "
                "print(build.BUILD_DIR); print(diff_func.BUILD_DIR)",
                str(SCRIPT_DIR),
            ],
            env=env,
            text=True,
        ).splitlines()
        self.assertEqual(out, [str(ext.resolve()), str(ext.resolve())])


if __name__ == "__main__":
    unittest.main()
