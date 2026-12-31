#!/usr/bin/env python3
"""Unit and smoke tests for try_match.py."""

from contextlib import redirect_stdout
import io
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import unittest

SCRIPT_DIR = Path(__file__).resolve().parent
sys.path.insert(0, str(SCRIPT_DIR))
import auto_search
import diff_func
import try_match


def _insn(off: int, text: str, raw: bytes = b"\x90\x90") -> try_match.Insn:
    parts = text.split(None, 1)
    return try_match.Insn(
        offset=off,
        va=0x10001000 + off,
        raw=raw,
        text=text,
        mnemonic=parts[0],
        operands=parts[1] if len(parts) > 1 else "",
        masked_text=text,
    )


class TryMatchTests(unittest.TestCase):
    def test_advance_profile_matches_draft_and_varies_each_axis(self):
        profile = auto_search.PROFILES["advance"]
        draft = (SCRIPT_DIR.parent / "src/ShineEng/wip" / profile.manifest_source).read_text()
        genome = profile.default_genome()
        self.assertEqual(profile.render_fn(draft, genome), draft)
        for axis in profile.axes:
            for choice in axis.choices[1:]:
                with self.subTest(axis=axis.name, choice=choice):
                    source = profile.render_fn(draft, {**genome, axis.name: choice})
                    self.assertNotEqual(source, draft)

    def test_map_extract_cached_class_name(self):
        profile = auto_search.PROFILES["map_extract"]
        draft = SCRIPT_DIR.parent / "src/ShineEng/wip" / profile.manifest_source
        genome = dict(profile.default_genome(), cls_cache="local_cls")
        for driver in ("baseline_rme", "while_1_break"):
            with self.subTest(driver=driver):
                source = profile.render_fn(draft.read_text(), dict(genome, loop_driver=driver))
                self.assertIn("const char* cls = entity->className;", source)
                self.assertEqual(source.count("entity->className"), 1)
                self.assertIn('_stricmp(cls, "info_player_team2")', source)

    def test_resolve_target_from_config_and_csv(self):
        # Matched function from config/shineeng_symbols.json.
        spec = try_match.resolve_target("ShineEng", va=0x100E3760)
        self.assertEqual(spec.va, 0x100E3760)
        self.assertEqual(spec.end_va, 0x100E4238)
        self.assertEqual(spec.orig_len, 2776)
        self.assertIn("CheckBotNavigationObstacleAndTrace", spec.name)
        self.assertIsNotNone(spec.symbol_hint)

        # Unmatched holdout from progress/ShineEng-function-quality.csv.
        holdout = try_match.resolve_target("ShineEng", func="AICallback_R_Fighting")
        self.assertEqual(holdout.va, 0x100C26D0)
        self.assertGreater(holdout.end_va, holdout.va)

        # Explicit --end-va overrides lookup.
        over = try_match.resolve_target("ShineEng", va=0x100C26D0, end_va=0x100C2E05)
        self.assertEqual(over.end_va, 0x100C2E05)
        self.assertEqual(over.orig_len, 1845)

    def test_classify_diff_categories(self):
        # Stack-slot diff + stack_slot_map.
        d_stack = try_match.classify_diff(
            [_insn(0, "mov eax,DWORD PTR [esp+0x30]")],
            [_insn(0, "mov eax,DWORD PTR [esp+0x3c]")],
        )
        self.assertEqual(d_stack["counts"], {"stack-slot": 1})
        self.assertEqual(d_stack["stack_slot_map"], {"[esp+0x30] -> [esp+0x3c]": 1})

        # Reg-alloc diff.
        d_reg = try_match.classify_diff(
            [_insn(0, "mov esi,eax")],
            [_insn(0, "mov edi,eax")],
        )
        self.assertEqual(d_reg["counts"], {"reg-alloc": 1})

        # Scheduling diff.
        d_sched = try_match.classify_diff(
            [_insn(0, "mov eax,0x1"), _insn(5, "mov ecx,0x2")],
            [_insn(0, "mov ecx,0x2"), _insn(5, "mov eax,0x1")],
        )
        self.assertEqual(d_sched["counts"], {"scheduling": 1})

        # Imm-or-disp diff.
        d_imm = try_match.classify_diff(
            [_insn(0, "cmp eax,0x10")],
            [_insn(0, "cmp eax,0x20")],
        )
        self.assertEqual(d_imm["counts"], {"imm-or-disp": 1})

        # Codegen diff (length mismatch).
        d_cg = try_match.classify_diff(
            [_insn(0, "push ebx"), _insn(1, "pop ebx")],
            [_insn(0, "nop")],
        )
        self.assertEqual(d_cg["counts"], {"codegen": 1})

        # Relocation-masked bytes produce 0 diffs.
        o = _insn(0, "mov eax,0x10150000", raw=b"\xb8\x00\x00\x15\x10")
        c = _insn(0, "mov eax,0x00000000", raw=b"\xb8\x00\x00\x00\x00")
        c.masked_text = try_match._mask_instruction_text(c.text, 0, len(c.raw), {1, 2, 3, 4})
        d_rel = try_match.classify_diff([o], [c], mask={1, 2, 3, 4})
        self.assertEqual(d_rel["counts"], {})

    def test_extract_facs_function(self):
        cod = (
            "TITLE test.cpp\n"
            "PUBLIC ?Foo@@YAXXZ\n"
            "_TEXT SEGMENT\n"
            "_x$ = -4\n"
            "?Foo@@YAXXZ PROC NEAR\n"
            "; 10   : int x = 1;\n"
            "  00000 55 push ebp\n"
            "  00001 c3 ret 0\n"
            "?Foo@@YAXXZ ENDP\n"
            "_TEXT ENDS\n"
            "_TEXT SEGMENT\n"
            "?Bar@@YAXXZ PROC NEAR\n"
            "  00000 c3 ret 0\n"
            "?Bar@@YAXXZ ENDP\n"
            "_TEXT ENDS\n"
        )
        extracted = try_match.extract_facs_function(cod, "?Foo@@YAXXZ")
        self.assertIn("_x$ = -4", extracted)
        self.assertIn("?Foo@@YAXXZ PROC NEAR", extracted)
        self.assertIn("?Foo@@YAXXZ ENDP", extracted)
        self.assertNotIn("?Bar@@YAXXZ", extracted)

    def test_smoke_compile_and_facs(self):
        src = try_match.DECOMP_ROOT / "src" / "ShineEng" / "ideal_bot_obstacle.cpp"
        spec = try_match.resolve_target("ShineEng", va=0x100E3760)
        results = try_match.eval_variants(
            [("ideal_bot_obstacle", src)],
            spec,
            flags=["/nologo", "/c", "/O2", "/G5", "/GX"],
        )
        self.assertEqual(len(results), 1)
        self.assertTrue(results[0].exact, f"expected exact match, got {results[0]}")

        cod = try_match.emit_facs(
            src,
            flags=["/nologo", "/c", "/O2", "/G5", "/GX"],
            symbol_substr=spec.symbol_hint,
        )
        self.assertIn("PROC", cod)
        self.assertIn("ENDP", cod)

    def test_resolve_target_end_va_warnings(self):
        # Configured function: wrong --end-va warns, matching --end-va does not.
        bad = try_match.resolve_target("ShineEng", va=0x100E3760, end_va=0x100E4240)
        self.assertTrue(any("0x100e4238" in w for w in bad.warnings), bad.warnings)
        good = try_match.resolve_target("ShineEng", va=0x100E3760, end_va=0x100E4238)
        self.assertEqual(good.warnings, [])

        # Unconfigured function: omits Catch@ rows and strips 8 trailing 0x90 pad bytes.
        auto = try_match.resolve_target("ShineEng", va=0x100dbe50)
        self.assertEqual(auto.end_va, 0x100dc4a8)
        self.assertEqual(auto.orig_len, 1624)
        self.assertEqual(auto.warnings, [])

        padded = try_match.resolve_target("ShineEng", va=0x100dbe50, end_va=0x100dc4b0)
        self.assertTrue(
            any("8 trailing 0x90 pad byte(s)" in w and "0x100dc4a8" in w for w in padded.warnings),
            padded.warnings,
        )

        past = try_match.resolve_target("ShineEng", va=0x100dbe50, end_va=0x100dc4c0)
        self.assertTrue(
            any("extends past next function boundary 0x100dc4b0" in w for w in past.warnings),
            past.warnings,
        )

    def test_include_overlay_quoted_include(self):
        wip_dir = try_match.DECOMP_ROOT / "src" / "ShineEng" / "wip"
        wip_inc = wip_dir / "include"
        self.assertEqual([p.name for p in sorted(wip_inc.iterdir())], ["ideal_object.h"])

        src = wip_dir / "ideal_bot_advance_wip.cpp"
        spec = try_match.resolve_target("ShineEng", va=0x100de9f0)
        results = try_match.eval_variants(
            [("ideal_bot_advance_wip", src)],
            spec,
            flags=["/nologo", "/c", "/O2", "/G5", "/GX"],
            include_dirs=[wip_inc],
        )
        self.assertEqual(len(results), 1)
        self.assertIsNone(results[0].error)
        self.assertEqual(results[0].masked_diffs, 118)

        cod = try_match.emit_facs(
            src,
            flags=["/nologo", "/c", "/O2", "/G5", "/GX"],
            include_dirs=[wip_inc],
            symbol_substr="?AdvanceBotWaypointIndex@CIdealWorld@@QAE_NXZ",
        )
        self.assertIn("PROC", cod)
        self.assertIn("ENDP", cod)

    def test_compile_error_diagnostics(self):
        spec = try_match.resolve_target("ShineEng", va=0x100E3760)
        results = try_match.eval_variants(
            [("broken_cand", "int broken_fn() { return missing_ident; }\n")],
            spec,
            flags=["/nologo", "/c", "/O2", "/G5"],
        )
        self.assertEqual(len(results), 1)
        err = results[0].error or ""
        self.assertIn("error C", err)
        self.assertIn("broken_cand", err)
        self.assertNotIn("v0000.cpp", err)
        self.assertIn("error C", try_match._first_diagnostic_line("v0000.cpp\n" + err))

        buf = io.StringIO()
        with redirect_stdout(buf):
            try_match._print_table(results, top=5)
        out = buf.getvalue()
        self.assertIn("ERR", out)
        self.assertIn("Compiler/error output:", out)
        self.assertIn("error C", out)

    def test_wip_manifest_and_runner(self):
        wip_dir = try_match.DECOMP_ROOT / "src" / "ShineEng" / "wip"
        manifest_path = wip_dir / "manifest.json"
        target, entries = try_match.load_wip_manifest(manifest_path)
        self.assertEqual(target, "ShineEng")
        registered = {e["source"] for e in entries}
        on_disk = {p.name for p in wip_dir.glob("*.cpp")}
        self.assertEqual(on_disk, registered)
        for rel in registered:
            self.assertTrue((wip_dir / rel).is_file(), f"missing {rel}")

        res = try_match.run_wip_manifest(
            manifest_path,
            filters=["server_map_extract_wip.cpp", "ideal_bot_advance_wip.cpp"],
        )
        by_src = {w.source: w for w in res}
        self.assertEqual(set(by_src), {"server_map_extract_wip.cpp", "ideal_bot_advance_wip.cpp"})
        self.assertIsNone(by_src["server_map_extract_wip.cpp"].result.error)
        self.assertEqual(by_src["server_map_extract_wip.cpp"].result.masked_diffs, 19)
        self.assertIsNone(by_src["ideal_bot_advance_wip.cpp"].result.error)
        self.assertEqual(by_src["ideal_bot_advance_wip.cpp"].result.masked_diffs, 118)

    def test_pch_stop_matches_non_pch(self):
        wip_dir = try_match.DECOMP_ROOT / "src" / "ShineEng" / "wip"
        base_src = (wip_dir / "world_trace_brush_wip.cpp").read_text(encoding="utf-8")
        v1 = base_src
        v2 = base_src.replace("static __forceinline ", "static inline ")
        spec = try_match.resolve_target("ShineEng", va=0x10129c00, end_va=0x1012a179)
        flags = ["/nologo", "/c", "/O2", "/G5"]
        base = try_match.eval_variants([("v1", v1), ("v2", v2)], spec, flags=flags)
        pch = try_match.eval_variants(
            [("v1", v1), ("v2", v2)],
            spec,
            flags=flags,
            pch_stop="world_collision.h",
        )
        self.assertEqual(
            [(r.label, r.masked_diffs, r.comp_len, r.first_diff, r.error) for r in base],
            [(r.label, r.masked_diffs, r.comp_len, r.first_diff, r.error) for r in pch],
        )

    def test_pure_python_coff_matches_objdump(self):
        obj_path = try_match.DECOMP_ROOT / "build" / "ShineEng" / "ideal_bot_obstacle.obj"
        if not obj_path.is_file():
            self.skipTest("build/ShineEng/ideal_bot_obstacle.obj not built")
        fast_funcs, fast_relocs = diff_func.parse_obj_functions(obj_path)
        out = subprocess.check_output(
            ["objdump", "-d", "-z", "-r", "-M", "intel", str(obj_path)],
            text=True,
        )
        raw_funcs: dict[str, bytearray] = {}
        raw_relocs: dict[str, set[int]] = {}
        cur = None
        cur_base = 0
        for line in out.splitlines():
            if line.startswith("Disassembly of section "):
                cur = None
                cur_base = 0
                continue
            if line.endswith(">:"):
                raw_name = line.split("<", 1)[1].split(">", 1)[0]
                if raw_name.startswith("$"):
                    continue
                cur_base = int(line.split(None, 1)[0], 16)
                cur = raw_name
                raw_funcs[cur] = bytearray()
                raw_relocs[cur] = set()
                continue
            if cur is None:
                continue
            m_rel = re.match(r"\s*([0-9a-fA-F]+):\s+(dir32|REL32|DISP32)\s+", line)
            if m_rel:
                off = int(m_rel.group(1), 16) - cur_base
                for k in range(4):
                    raw_relocs[cur].add(off + k)
                continue
            if "\t" in line:
                parts = line.split("\t")
                if len(parts) >= 2:
                    for tok in parts[1].strip().split():
                        if len(tok) == 2:
                            try:
                                raw_funcs[cur].append(int(tok, 16))
                            except ValueError:
                                break
        ref_funcs: dict[str, bytes] = {}
        ref_relocs: dict[str, set[int]] = {}
        for raw_name, body in raw_funcs.items():
            data = bytes(body)
            mask = raw_relocs[raw_name]
            ref_funcs[raw_name] = data
            ref_relocs[raw_name] = mask
            stripped = raw_name.lstrip("_")
            if stripped not in ref_funcs:
                ref_funcs[stripped] = data
                ref_relocs[stripped] = mask
        self.assertEqual(fast_funcs, ref_funcs)
        self.assertEqual(fast_relocs, ref_relocs)

    def test_wibo_matches_wine_and_caps_pch_batch(self):
        if not shutil.which("wibo"):
            self.skipTest("wibo not installed")
        wip_dir = try_match.DECOMP_ROOT / "src" / "ShineEng" / "wip"
        base_src = (wip_dir / "world_trace_brush_wip.cpp").read_text(encoding="utf-8")
        spec = try_match.resolve_target("ShineEng", va=0x10129c00, end_va=0x1012a179)
        flags = ["/nologo", "/c", "/O2", "/G5"]
        # 25 variants (>20) with batch_size=32 tests the decompals/wibo#186 cap.
        variants = [(f"v{i:02d}", base_src + f"\n// v{i}\n") for i in range(25)]
        with tempfile.TemporaryDirectory(prefix="try-match-pch-cache-") as cache_dir:
            cache_path = Path(cache_dir)
            wibo_res = try_match.eval_variants(
                variants,
                spec,
                flags=flags,
                pch_stop="world_collision.h",
                pch_cache_dir=cache_path,
                batch_size=32,
                runner="wibo",
            )
            self.assertEqual(len(wibo_res), 25)
            self.assertTrue(all(r.error is None for r in wibo_res), [r.error for r in wibo_res if r.error])
            self.assertEqual(len(list(cache_path.glob("*.pch"))), 1)
            # Second call reuses cached .pch.
            wibo_res2 = try_match.eval_variants(
                variants[:4],
                spec,
                flags=flags,
                pch_stop="world_collision.h",
                pch_cache_dir=cache_path,
                batch_size=32,
                runner="wibo",
            )
            self.assertTrue(all(r.error is None for r in wibo_res2))
        wine_res = try_match.eval_variants(
            variants[:2],
            spec,
            flags=flags,
            pch_stop="world_collision.h",
            runner="wine",
        )
        self.assertEqual(
            [(r.masked_diffs, r.comp_len, r.first_diff, r.error) for r in wibo_res[:2]],
            [(r.masked_diffs, r.comp_len, r.first_diff, r.error) for r in wine_res],
        )


if __name__ == "__main__":
    unittest.main()
