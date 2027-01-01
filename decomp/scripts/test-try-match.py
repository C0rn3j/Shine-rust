#!/usr/bin/env python3
"""Unit and smoke tests for try_match.py."""

from contextlib import redirect_stdout
import io
import json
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
import stack_slots
import try_match
import verify_shineeng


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
    def test_branch_report(self):
        a = [_insn(0, "jmp 0x10001002"), _insn(2, "nop"), _insn(4, "ret")]
        b = [_insn(0, "jmp 0x10001004"), *a[1:]]
        for mode in ("raw", "stack", "struct"):
            result = try_match.classify_diff(a, b, diff_mode=mode)
            self.assertEqual(result["branch_diffs"], [(0, 0, "jmp", 2, 4)])
            self.assertIn("compiled +0x0 jmp +0x4", try_match.format_diff_report(result))
        self.assertFalse(try_match.classify_diff(a, b, {1}, diff_mode="struct")["branch_diffs"])
        shifted = [b[0], _insn(2, "inc eax"), _insn(4, "nop"), _insn(6, "ret")]
        self.assertFalse(try_match.classify_diff(a, shifted, diff_mode="struct")["branch_diffs"])

    def test_percent(self):
        self.assertEqual(try_match._percent(4975 / 4977 * 100), "99.96%")
        self.assertEqual(try_match._percent(99.9999), ">99.99%")
        self.assertEqual(try_match._percent(100), "100.0%")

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

        # Unconfigured function: omits Catch@ rows and strips four trailing NOPs.
        auto = try_match.resolve_target("ShineEng", va=0x100ce580)
        self.assertEqual(auto.end_va, 0x100d1b1c)
        self.assertEqual(auto.orig_len, 13724)
        self.assertEqual(auto.warnings, [])

        padded = try_match.resolve_target("ShineEng", va=0x100ce580, end_va=0x100d1b20)
        self.assertTrue(
            any("4 trailing 0x90 pad byte(s)" in w and "0x100d1b1c" in w for w in padded.warnings),
            padded.warnings,
        )

        past = try_match.resolve_target("ShineEng", va=0x100ce580, end_va=0x100d1b30)
        self.assertTrue(
            any("extends past next function boundary 0x100d1b20" in w for w in past.warnings),
            past.warnings,
        )

    def test_include_overlay_quoted_include(self):
        src_dir = try_match.DECOMP_ROOT / "src" / "ShineEng"
        overlay = tempfile.TemporaryDirectory()
        self.addCleanup(overlay.cleanup)
        override = Path(overlay.name)
        (override / "ideal_object.h").write_text(
            (src_dir / "ideal_object.h").read_text() + "\n#define TEST_OVERLAY 1\n"
        )
        src = (src_dir / "ideal_bot_advance.cpp").read_text() + (
            "\n#ifndef TEST_OVERLAY\n#error Missing transitive header override\n#endif\n"
        )
        spec = try_match.resolve_target("ShineEng", va=0x100de9f0)
        results = try_match.eval_variants(
            [("ideal_bot_advance", src)],
            spec,
            flags=["/nologo", "/c", "/O2", "/G5", "/GX"],
            include_dirs=[override],
        )
        self.assertEqual(len(results), 1)
        self.assertIsNone(results[0].error)
        self.assertTrue(results[0].exact)

        cod = try_match.emit_facs(
            src,
            flags=["/nologo", "/c", "/O2", "/G5", "/GX"],
            include_dirs=[override],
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
            filters=["ideal_bot_aim_wip.cpp", "ideal_bot_aim_exact_size_wip.cpp"],
        )
        by_src = {w.source: w for w in res}
        self.assertEqual(set(by_src), {"ideal_bot_aim_wip.cpp", "ideal_bot_aim_exact_size_wip.cpp"})
        self.assertIsNone(by_src["ideal_bot_aim_wip.cpp"].result.error)
        self.assertEqual(by_src["ideal_bot_aim_wip.cpp"].result.masked_diffs, 10398)
        self.assertIsNone(by_src["ideal_bot_aim_exact_size_wip.cpp"].result.error)
        self.assertEqual(by_src["ideal_bot_aim_exact_size_wip.cpp"].result.masked_diffs, 11435)

    def test_pch_stop_matches_non_pch(self):
        base_src = (try_match.DECOMP_ROOT / "src/ShineEng/world_trace_brush.cpp").read_text(encoding="utf-8")
        v1 = base_src
        v2 = base_src.replace("static __forceinline ", "static inline ")
        spec = try_match.resolve_target("ShineEng", va=0x10129c00, end_va=0x1012a179)
        flags = ["/nologo", "/c", "/O2", "/G5"]
        base = try_match.eval_variants([("v1", v1), ("v2", v2)], spec, flags=flags)
        self.assertTrue(next(r for r in base if r.label == "v1").exact)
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
        base_src = (try_match.DECOMP_ROOT / "src/ShineEng/world_trace_brush.cpp").read_text(encoding="utf-8")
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

    def test_normalize_insn_text_modes(self):
        # Raw mode returns input unchanged.
        sample = "mov eax,DWORD PTR [ebp+eax*4-0xfe8]"
        self.assertEqual(try_match.normalize_insn_text(sample, "raw"), sample)
        # Stack mode strips stack displacements, branch targets, and fs:0x0.
        self.assertEqual(
            try_match.normalize_insn_text(sample, "stack"),
            "mov eax,DWORD PTR [ebp+eax*4+STACK]",
        )
        self.assertEqual(
            try_match.normalize_insn_text("jne 0x100d2abc", "stack"),
            "jne <TGT>",
        )
        self.assertEqual(
            try_match.normalize_insn_text("mov eax,DWORD PTR fs:0x0", "stack"),
            "mov eax,DWORD PTR fs:<REL>",
        )
        # Struct mode normalizes GP regs (including index reg) and keeps stack base tags,
        # struct member offsets, numeric constants, and esp.
        self.assertEqual(
            try_match.normalize_insn_text(sample, "struct"),
            "mov <REG>,DWORD PTR [EBP+<REG>*4+STACK]",
        )
        self.assertEqual(
            try_match.normalize_insn_text("mov edx,DWORD PTR [esi+0x4c]", "struct"),
            "mov <REG>,DWORD PTR [<REG>+0x4c]",
        )
        self.assertEqual(
            try_match.normalize_insn_text("mov eax,DWORD PTR [esp+0x1c]", "struct"),
            "mov <REG>,DWORD PTR [ESP+STACK]",
        )
        self.assertEqual(
            try_match.normalize_insn_text("mov ebp,DWORD PTR [ebp-0x24]", "struct"),
            "mov <REG>,DWORD PTR [EBP+STACK]",
        )
        self.assertEqual(
            try_match.normalize_insn_text("sub esp,0x28", "struct"),
            "sub esp,0x28",
        )
        self.assertEqual(
            try_match.normalize_insn_text("je 0x100d1234", "struct"),
            "je <TGT>",
        )
        with self.assertRaises(ValueError):
            try_match.normalize_insn_text("nop", "bogus")

    def test_score_structural_and_classify_diff_modes(self):
        orig = [
            _insn(0, "push ebp", b"\x55"),
            _insn(1, "mov DWORD PTR [ebp-0x10],eax", b"\x89\x45\xf0"),
            _insn(4, "mov eax,DWORD PTR fs:0x0", b"\x64\xa1\x00\x00\x00\x00"),
            _insn(10, "je 0x10001020", b"\x74\x14"),
            _insn(12, "mov esi,DWORD PTR [ebx+0x4c]", b"\x8b\x73\x4c"),
        ]
        comp = [
            _insn(0, "push ebp", b"\x55"),
            _insn(1, "mov DWORD PTR [ebp-0x20],ecx", b"\x89\x4d\xe0"),
            _insn(4, "mov edx,DWORD PTR fs:<REL>", b"\x64\x8b\x15\x00\x00\x00\x00"),
            _insn(11, "je 0x10001025", b"\x74\x12"),
            _insn(13, "mov edi,DWORD PTR [eax+0x4c]", b"\x8b\x78\x4c"),
        ]
        comp[2].masked_text = "mov edx,DWORD PTR fs:<REL>"
        stats_stack = try_match.score_structural(orig, comp, mode="stack")
        self.assertGreater(stats_stack["struct_diffs"], 0)
        stats_struct = try_match.score_structural(orig, comp, mode="struct")
        self.assertEqual(stats_struct["struct_diffs"], 0)
        self.assertEqual(stats_struct["struct_pct"], 100.0)
        self.assertIsNone(stats_struct["struct_first_diff"])

        # Shifted PE relocation + call rel32 masking works via orig_reloc_mask.
        spec = try_match.resolve_target("ShineEng", va=0x100E3760)
        orig_real = try_match.disassemble_bytes(try_match.load_target_bytes(spec), spec.va)
        omask = try_match.orig_reloc_mask(spec, orig_real)
        self.assertGreater(len(omask), 0)
        try_match.apply_orig_reloc_mask(orig_real, omask)
        self.assertTrue(any("<REL>" in i.masked_text for i in orig_real))

        info = try_match.classify_diff(orig, comp, diff_mode="struct")
        self.assertEqual(info["diff_mode"], "struct")
        self.assertEqual(info["counts"], {})
        self.assertIn("100.0% structural match", try_match.format_diff_report(info))

    def test_aim_profile_unpadded(self):
        profile = auto_search.PROFILES["ideal_bot_aim"]
        base = (auto_search.WIP_DIR / profile.manifest_source).read_text()
        self.assertEqual(profile.render_fn(base, profile.default_genome()), base)
        staged = {axis.name: axis.choices[-1] for axis in profile.axes}
        variants = [("all", profile.render_fn(base, staged)),
                    ("early_flags", profile.render_fn(base, dict(staged, flags="original")))]
        results = try_match.eval_variants(
            variants, try_match.resolve_target("ShineEng", va=0x100ce580),
            flags=["/nologo", "/c", "/O2", "/G5", "/GX"],
            compiler="msvc6.4", score_mode="struct",
        )
        self.assertEqual({r.label: (r.error, r.len_delta, r.struct_diffs, r.masked_diffs)
                          for r in results},
                         {"early_flags": (None, -4, 148, 11852), "all": (None, 0, 147, 11298)})

    def test_aim_frame_profile(self):
        profile = auto_search.PROFILES["ideal_bot_aim_frame"]
        base = (auto_search.WIP_DIR / profile.manifest_source).read_text()
        all_axes = {axis.name: axis.choices[-1] for axis in profile.axes}
        best = dict(all_axes, scope="original", turn="original")
        variants = [(label, profile.render_fn(base, genome)) for label, genome in
                    [("base", profile.default_genome()), ("best", best), ("all", all_axes)]]
        results = try_match.eval_variants(
            variants, try_match.resolve_target("ShineEng", va=0x100ce580, end_va=0x100d1b1c),
            flags=["/nologo", "/c", "/O2", "/G5", "/GX"],
            compiler="msvc6.4", score_mode="struct",
        )
        self.assertEqual({r.label: (r.error, r.len_delta, r.struct_diffs, r.masked_diffs)
                          for r in results},
                         {"base": (None, 0, 147, 11298), "best": (None, 52, 136, 11418),
                          "all": (None, -12, 161, 10027)})

    def test_aim_descent_profile(self):
        profile = auto_search.PROFILES["ideal_bot_aim_descent"]
        base = (auto_search.WIP_DIR / profile.manifest_source).read_text()
        exact_size = {axis.name: axis.choices[-1] for axis in profile.axes}
        exact_size["missile"] = "original"
        frame = dict(exact_size, scope="original", correction="xyz")
        variants = [(label, profile.render_fn(base, genome)) for label, genome in
                    [("size", exact_size), ("frame", frame), ("best", dict(frame, loop="original")),
                     ("point", dict(frame, missile="point"))]]
        results = try_match.eval_variants(
            variants, try_match.resolve_target("ShineEng", va=0x100ce580, end_va=0x100d1b1c),
            flags=["/nologo", "/c", "/O2", "/G5", "/GX"],
            compiler="msvc6.4", score_mode="struct",
        )
        self.assertEqual({r.label: (r.error, r.len_delta, r.struct_diffs, r.masked_diffs)
                          for r in results},
                         {"size": (None, 0, 128, 11256), "frame": (None, 32, 123, 11467),
                          "best": (None, 4, 123, 11443), "point": (None, -32, 111, 11359)})

    def test_aim_controls_profile(self):
        profile = auto_search.PROFILES["ideal_bot_aim_controls"]
        base = (auto_search.WIP_DIR / profile.manifest_source).read_text()
        size = {axis.name: axis.choices[-1] for axis in profile.axes}
        variants = [(label, profile.render_fn(base, genome)) for label, genome in
                    [("base", profile.default_genome()), ("size", size),
                     ("best", dict(size, flags="original"))]]
        results = try_match.eval_variants(
            variants, try_match.resolve_target("ShineEng", va=0x100ce580, end_va=0x100d1b1c),
            flags=["/nologo", "/c", "/O2", "/G5", "/GX"],
            compiler="msvc6.4", score_mode="struct",
        )
        self.assertEqual({r.label: (r.error, r.len_delta, r.struct_diffs, r.masked_diffs)
                          for r in results},
                         {"base": (None, -32, 111, 11359), "size": (None, 0, 104, 11056),
                          "best": (None, 4, 103, 11297)})

    def test_aim_vector_profile(self):
        profile = auto_search.PROFILES["ideal_bot_aim_vectors"]
        base = (auto_search.WIP_DIR / profile.manifest_source).read_text()
        spills = {axis.name: axis.choices[-1] for axis in profile.axes}
        spills["vertical"] = "original"
        prefix = dict(spills, vertical="vector", velocity_y="original")
        best = dict(profile.default_genome(), point="reuse")
        variants = [(label, profile.render_fn(base, genome))
                    for label, genome in [("best", best), ("spills", spills), ("prefix", prefix)]]
        descriptor = auto_search.PROFILES["ideal_bot_aim_descriptor"]
        cached = descriptor.default_genome()
        for label, genome in [("cached", cached), ("copies", dict(cached, origin="full", waypoint="direct"))]:
            variants.append((label, descriptor.render_fn(base, genome)))
        target = try_match.resolve_target("ShineEng", va=0x100ce580, end_va=0x100d1b1c)
        with tempfile.TemporaryDirectory(prefix="test-aim-vectors-") as td:
            results = try_match.eval_variants(
                variants, target, flags=["/nologo", "/c", "/O2", "/G5", "/GX"],
                compiler="msvc6.4", score_mode="struct", work_dir=Path(td),
            )
            self.assertEqual({r.label: (r.error, r.len_delta, r.struct_diffs, r.masked_diffs)
                              for r in results},
                             {"best": (None, 0, 97, 11035), "spills": (None, 32, 125, 11221),
                              "prefix": (None, 24, 122, 11212), "cached": (None, 24, 115, 11155),
                              "copies": (None, 32, 133, 10315)})
            for result in results:
                funcs, _ = diff_func.parse_obj_functions(Path(result.obj_path))
                code = diff_func.strip_nop_pad(funcs[result.symbol])
                self.assertEqual(code[0x18:0x1e], bytes.fromhex("81 ec 24 01 00 00"))
                prefixes = {"prefix": 0x9a, "cached": 0xb1, "copies": 0xf3}
                if result.label in prefixes:
                    self.assertEqual(result.first_diff, prefixes[result.label])
                if result.label == "spills" or result.label in prefixes:
                    def double_stores(data):
                        return [i.text for i in try_match.disassemble_bytes(data, target.va)
                                if i.text.startswith("fstp QWORD PTR [ebp")]
                    expected = double_stores(try_match.load_target_bytes(target))
                    self.assertEqual(len(expected), 2)
                    self.assertEqual(double_stores(code), expected)

    def test_aim_waypoint_profile(self):
        profile = auto_search.PROFILES["ideal_bot_aim_waypoint"]
        base = (auto_search.WIP_DIR / profile.manifest_source).read_text()
        prefix = {a.name: a.choices[-1] for a in profile.axes}
        best = dict(profile.default_genome(), vertical="vector", node="branch", flags="local")
        variants = [(label, profile.render_fn(base, g)) for label, g in [
            ("best", best), ("prefix", prefix),
            ("scaled", dict(prefix, node="original", flags="original"))]]
        target = try_match.resolve_target("ShineEng", va=0x100ce580, end_va=0x100d1b1c)
        results = try_match.eval_variants(variants, target, flags=["/nologo", "/c", "/O2", "/G5", "/GX"],
                                          compiler="msvc6.4", score_mode="struct")
        self.assertEqual({r.label: (r.error, r.len_delta, r.struct_diffs, r.masked_diffs, r.first_diff)
                          for r in results},
                         {"best": (None, 24, 89, 11306, 0x33), "prefix": (None, 36, 113, 10994, 0x9a),
                          "scaled": (None, 28, 120, 11302, 0x9a)})

    def test_aim_air_speed_profile(self):
        profile = auto_search.PROFILES["ideal_bot_aim_air_speed"]
        base = (auto_search.WIP_DIR / profile.manifest_source).read_text()
        variants = [(v, profile.render_fn(base, dict(profile.default_genome(), velocity=v, vertical=z)))
                    for v, z in [("local", "original"), ("xy", "vector")]]
        variants.append(("both", profile.render_fn(base, {a.name: a.choices[-1] for a in profile.axes})))
        side = auto_search.PROFILES["ideal_bot_aim_side"]
        variants.append(("side", side.render_fn(base, side.default_genome())))
        target = try_match.resolve_target("ShineEng", va=0x100ce580, end_va=0x100d1b1c)
        with tempfile.TemporaryDirectory(prefix="test-aim-speed-") as td:
            results = try_match.eval_variants(variants, target, flags=["/nologo", "/c", "/O2", "/G5", "/GX"],
                                              compiler="msvc6.4", score_mode="struct", work_dir=Path(td))
            self.assertEqual({r.label: (r.error, r.len_delta, r.struct_diffs, r.masked_diffs)
                              for r in results}, {"local": (None, 140, 78, 11299), "xy": (None, 24, 82, 11384),
                                                  "both": (None, 0, 89, 9532), "side": (None, 0, 88, 9524)})
            for r in results:
                funcs, _ = diff_func.parse_obj_functions(Path(r.obj_path))
                size = int.from_bytes(funcs[r.symbol][0x1a:0x1e], "little")
                self.assertEqual(size, 0x130 if r.label == "local" else 0x124)

    def test_aim_ladder_buffer_profile(self):
        profile = auto_search.PROFILES["ideal_bot_aim_ladder_buffer"]
        base = (auto_search.WIP_DIR / profile.manifest_source).read_text()
        variants = [(v, profile.render_fn(base, dict(profile.default_genome(), velocity=v)))
                    for v in ("local", "xy")]
        neighbors = auto_search.PROFILES["ideal_bot_aim_neighbors"]
        best = neighbors.default_genome()
        for label, genome in [
            ("before", best),
            ("previous", dict(best, offset="previous", velocity="xy", vertical="original")),
            ("exact_size", dict(best, ladder="target", velocity="both", side="aggregate")),
        ]:
            variants.append((label, neighbors.render_fn(base, genome)))
        target = try_match.resolve_target("ShineEng", va=0x100ce580, end_va=0x100d1b1c)
        with tempfile.TemporaryDirectory(prefix="test-aim-ladder-") as td:
            results = try_match.eval_variants(variants, target, flags=["/nologo", "/c", "/O2", "/G5", "/GX"],
                                              compiler="msvc6.4", score_mode="struct", work_dir=Path(td))
            self.assertEqual({r.label: (r.error, r.len_delta, r.struct_diffs, r.masked_diffs)
                              for r in results}, {"local": (None, 12, 72, 11308), "xy": (None, 20, 75, 11417),
                                                 "before": (None, 8, 71, 11327),
                                                 "previous": (None, 28, 74, 11489),
                                                 "exact_size": (None, 0, 85, 11011)})
            for r in results:
                funcs, _ = diff_func.parse_obj_functions(Path(r.obj_path))
                size = int.from_bytes(funcs[r.symbol][0x1a:0x1e], "little")
                self.assertEqual(size, 0x130 if r.label in ("local", "before") else 0x124)

    def test_aim_horizontal_speed(self):
        profile = auto_search.PROFILES["ideal_bot_aim_horizontal_speed"]
        base = (auto_search.WIP_DIR / profile.manifest_source).read_text()
        variants = [(v, profile.render_fn(base, dict(profile.default_genome(), vertical=v)))
                    for v in ("double", "original")]
        climbing = auto_search.PROFILES["ideal_bot_aim_climbing"]
        variants.extend(("climb-" + v, climbing.render_fn(base, dict(climbing.default_genome(), vertical=v)))
                        for v in ("double", "original"))
        velocity = auto_search.PROFILES["ideal_bot_aim_velocity"]
        variants.extend(("velocity-" + layout, velocity.render_fn(base, dict(velocity.default_genome(), layout=layout)))
                        for layout in ("previous", "current"))
        target = try_match.resolve_target("ShineEng", va=0x100ce580, end_va=0x100d1b1c)
        release = try_match.load_target_bytes(target)
        with tempfile.TemporaryDirectory(prefix="test-aim-speed-") as td:
            results = try_match.eval_variants(variants, target, flags=["/nologo", "/c", "/O2", "/G5", "/GX"],
                                              compiler="msvc6.4", score_mode="struct", work_dir=Path(td))
            self.assertEqual({r.label: (r.error, r.len_delta, r.struct_diffs, r.masked_diffs, r.first_diff)
                              for r in results},
                             {"double": (None, -16, 40, 10957, 0x39), "original": (None, -12, 41, 9446, 0x39),
                              "climb-double": (None, 4, 34, 10967, 0x39), "climb-original": (None, 8, 35, 9445, 0x39),
                              "velocity-previous": (None, -8, 27, 9424, 0x39),
                              "velocity-current": (None, -4, 28, 9455, 0x39)})
            for r in results:
                funcs, _ = diff_func.parse_obj_functions(Path(r.obj_path))
                code = funcs[r.symbol]
                self.assertEqual(int.from_bytes(code[0x1a:0x1e], "little"), 0x124)
                # Both loads precede both stores. Only the stack homes differ in these copies.
                for pos in (0xc78, 0xd3e):
                    for begin, end in ((0, 8), (12, 14)):
                        self.assertEqual(code[pos-2+begin:pos-2+end], release[pos+begin:pos+end])
                if r.label.startswith("climb-"):
                    shift = 0 if r.label == "climb-double" else 2
                    self.assertEqual(code[0x2a1f+shift:0x2a33+shift], release[0x29fa:0x2a0e])
                    # The last velocity dot product has different stack homes.
                    for pos in (0x2c82, 0x2c8a, 0x2c92, 0x2c9a):
                        start = pos + 0x19 + shift
                        self.assertEqual(code[start:start+4], release[pos:pos+4])
                if r.label.startswith("velocity-"):
                    shift = 0x19 if r.label == "velocity-previous" else 0x1c
                    for start, end in ((0x29e3, 0x29eb), (0x29fa, 0x2a0e)):
                        self.assertEqual(code[start+shift:end+shift], release[start:end])

    def test_aim_limits(self):
        profile = auto_search.PROFILES["ideal_bot_aim_limits"]
        base = (auto_search.WIP_DIR / profile.manifest_source).read_text()
        variants = [("default", profile.render_fn(base, profile.default_genome()))]
        variants.extend((key, profile.render_fn(base, dict(profile.default_genome(), vertical="cast", compare=key)))
                        for key in ("range", "needed"))
        products = auto_search.PROFILES["ideal_bot_aim_products"]
        variants.append(("products", products.render_fn(base, products.default_genome())))
        target = try_match.resolve_target("ShineEng", va=0x100ce580, end_va=0x100d1b1c)
        release = try_match.load_target_bytes(target)
        with tempfile.TemporaryDirectory(prefix="test-aim-limits-") as td:
            results = try_match.eval_variants(variants, target, flags=["/nologo", "/c", "/O2", "/G5", "/GX"],
                                              compiler="msvc6.4", score_mode="struct", work_dir=Path(td))
            self.assertEqual({r.label: (r.error, r.len_delta, r.struct_diffs, r.masked_diffs, r.first_diff)
                              for r in results},
                             {"default": (None, 0, 14, 8985, 0x39), "range": (None, 0, 14, 9366, 0x39),
                              "needed": (None, -8, 14, 9356, 0x39), "products": (None, 0, 6, 8947, 0x39)})
            for r in results:
                code = diff_func.parse_obj_functions(Path(r.obj_path))[0][r.symbol]
                self.assertEqual(int.from_bytes(code[0x1a:0x1e], "little"), 0x124)
                shift = {"default": 8, "range": 6, "needed": 0, "products": 6}[r.label]
                if r.label == "products":
                    for start, end, delta in ((0x2c0b, 0x2c0f, 0x18), (0x2c13, 0x2c19, 0x18),
                                              (0x2c36, 0x2c3c, 0x15), (0x2c3d, 0x2c40, 0x15)):
                        self.assertEqual(code[start+delta:end+delta], release[start:end])
                if r.label != "default":
                    self.assertEqual(code[0x126f+shift:0x1275+shift], release[0x126d:0x1273])
                # Exclude absolute CVar and constant addresses and stack displacements.
                for start, end, delta in ((0x396, 0x3a4, 0), (0x9e2, 0x9e8, 0),
                                          (0x29fa, 0x2a0e, 0x1b+shift), (0x2a43, 0x2a4d, 0x1b+shift),
                                          (0x2a91, 0x2a95, 0x1b+shift)):
                    self.assertEqual(code[start+delta:end+delta], release[start:end])

    def test_aim_distance_and_jump_slots(self):
        distance = auto_search.PROFILES["ideal_bot_aim_distance"]
        slots = auto_search.PROFILES["ideal_bot_aim_jump_slots"]
        forward = auto_search.PROFILES["ideal_bot_aim_forward"]
        base = (auto_search.WIP_DIR / distance.manifest_source).read_text()
        scale = dict(distance.default_genome(), result="length", test="direct", view="scale")
        variants = [("distance", distance.render_fn(base, distance.default_genome())),
                    ("scale", distance.render_fn(base, scale)),
                    ("slots", slots.render_fn(base, slots.default_genome())),
                    ("forward", forward.render_fn(base, forward.default_genome()))]
        target = try_match.resolve_target("ShineEng", va=0x100ce580, end_va=0x100d1b1c)
        release = try_match.load_target_bytes(target)
        with tempfile.TemporaryDirectory(prefix="test-aim-distance-") as td:
            results = try_match.eval_variants(variants, target, flags=["/nologo", "/c", "/O2", "/G5", "/GX"],
                                              compiler="msvc6.4", score_mode="struct", work_dir=Path(td))
            self.assertEqual({r.label: (r.error, r.len_delta, r.struct_diffs, r.masked_diffs, r.first_diff)
                              for r in results},
                             {"distance": (None, -8, 3, 6448, 0x39), "scale": (None, 28, 3, 9724, 0x33),
                              "slots": (None, 40, 120, 8124, 0x2db), "forward": (None, -8, 1, 6324, 0x39)})
            for r in results:
                code = diff_func.parse_obj_functions(Path(r.obj_path))[0][r.symbol]
                self.assertEqual(int.from_bytes(code[0x1a:0x1e], "little"), 0x124)
                if r.label == "slots":
                    stores = [i.text for i in try_match.disassemble_bytes(code, target.va)
                              if i.text.startswith("fstp QWORD PTR [ebp")]
                    self.assertEqual(stores, ["fstp QWORD PTR [ebp-0x3c]", "fstp QWORD PTR [ebp-0xe0]"])
                    continue
                zero, compare = (0xb82, 0xbaf) if r.label == "scale" else (0xb8b, 0xbbb)
                self.assertEqual(code[zero:zero+2], release[0xb8b:0xb8d])
                self.assertEqual(code[compare:compare+9], release[0xbbb:0xbc4])
                if r.label == "forward":
                    self.assertEqual((r.struct_first_diff, r.struct_hunks), (0x3553, 1))
                    self.assertEqual(code[0x21e8:0x21ec], release[0x21d1:0x21d5])
                    self.assertEqual(code[0x3549:0x354c], bytes.fromhex("8d 49 00"))
                    self.assertEqual(release[0x3553], 0x90)
                if r.label == "scale":
                    self.assertEqual(code[0x19e6:0x19e8], release[0x19dd:0x19df])

    def test_aim_water_registers_and_branches(self):
        profile = auto_search.PROFILES["ideal_bot_aim_water"]
        base = (auto_search.WIP_DIR / profile.manifest_source).read_text()
        variants = [(arg, profile.render_fn(base, dict(profile.default_genome(), water=arg)))
                    for arg in ("world", "entity")]
        travel = auto_search.PROFILES["ideal_bot_aim_travel"]
        variants.append(("travel", travel.render_fn(base, travel.default_genome())))
        target = try_match.resolve_target("ShineEng", va=0x100ce580, end_va=0x100d1b1c)

        def direct_jumps(code, end):
            body = try_match.disassemble_bytes(code[:end], target.va)
            indices = {insn.va: i for i, insn in enumerate(body)}
            return [(i, indices[int(insn.text.split()[1], 16)]) for i, insn in enumerate(body)
                    if insn.text.startswith("j") and " 0x" in insn.text]

        with tempfile.TemporaryDirectory(prefix="test-aim-water-") as td:
            results = try_match.eval_variants(variants, target, flags=["/nologo", "/c", "/O2", "/G5", "/GX"],
                                              compiler="msvc6.4", score_mode="stack", work_dir=Path(td))
            self.assertEqual({r.label: (r.error, r.len_delta, r.struct_diffs, r.struct_first_diff, r.masked_diffs)
                              for r in results},
                             {"entity": (None, -8, 34, 0x1952, 6324), "world": (None, -8, 1, 0x3553, 5759),
                              "travel": (None, 0, 0, None, 7572)})
            world = next(r for r in results if r.label == "world")
            code = diff_func.parse_obj_functions(Path(world.obj_path))[0][world.symbol]
            release = try_match.load_target_bytes(target)
            self.assertEqual(code[0x1952:0x195e], release[0x1952:0x195e])
            self.assertEqual(code[0x354a:0x354c], bytes.fromhex("8b ff"))
            jumps = direct_jumps(release, 0x3553)
            self.assertEqual(len(jumps), 408)
            self.assertEqual(direct_jumps(code, 0x354a), jumps)
            # Stack normalization masks branch targets and skips the jump tables.
            # Verify each dispatch operand and all 18 table entries independently.
            result = next(r for r in results if r.label == "travel")
            sections, symbols = verify_shineeng.read_coff(Path(result.obj_path))
            section, = [sec for name, sec, pos in symbols.values() if name == result.symbol and pos == 0]
            code, records = sections[section]
            self.assertEqual(code[0x3553], 0x90)
            self.assertEqual(direct_jumps(code, 0x3553), jumps)
            local = {pos: target.va + symbols[index][2] + int.from_bytes(code[pos:pos+4], "little")
                     for pos, index, kind in records if kind == 6 and symbols[index][1] == section}
            positions = [0x120, 0x2e5, 0x3413, *range(0x3554, 0x359c, 4)]
            self.assertEqual(local, {pos: int.from_bytes(release[pos:pos+4], "little") for pos in positions})
            image = target.dll_path.read_bytes()
            fn = dict(symbol=result.symbol, va="100ce580", eh={"code": "10154210", "data": "101637b8"})
            config = try_match.DECOMP_ROOT / "config"
            known = verify_shineeng.global_addresses(
                json.loads((config / "shineeng_symbols.json").read_text()),
                json.loads((config / "shineeng_addresses.json").read_text()))
            self.assertEqual(verify_shineeng.verify_unwind(
                fn, (sections, symbols), known, image, target.image_base,
                verify_shineeng.highlow_sites(image, target.image_base)), (10, 104))

    def test_aim_descriptor_prefix(self):
        profile = auto_search.PROFILES["ideal_bot_aim_descriptor_prefix"]
        base = (auto_search.WIP_DIR / profile.manifest_source).read_text()
        variants = [(half, profile.render_fn(base, dict(profile.default_genome(), half=half)))
                    for half in ("double", "float")]
        target = try_match.resolve_target("ShineEng", va=0x100ce580, end_va=0x100d1b1c)
        with tempfile.TemporaryDirectory(prefix="test-aim-prefix-") as td:
            results = try_match.eval_variants(variants, target, flags=["/nologo", "/c", "/O2", "/G5", "/GX"],
                                              compiler="msvc6.4", score_mode="struct", work_dir=Path(td))
            self.assertEqual({r.label: (r.error, r.len_delta, r.struct_diffs, r.masked_diffs, r.first_diff)
                              for r in results},
                             {"double": (None, 56, 144, 5700, 0x676), "float": (None, 44, 146, 5709, 0x2db)})
            for r in results:
                code = diff_func.parse_obj_functions(Path(r.obj_path))[0][r.symbol]
                self.assertEqual(r.struct_first_diff, 0xc7b)
                self.assertEqual(code[0x2db], 0xa8 if r.label == "double" else 0xac)
                stores = [i.operands for i in try_match.disassemble_bytes(code, target.va)
                          if i.text.startswith("fstp QWORD PTR [ebp")]
                offsets = (0xd4, 0xd4, 0x3c, 0xd4) if r.label == "double" else (0x3c, 0xe0)
                self.assertEqual(stores, [f"QWORD PTR [ebp-{off:#x}]" for off in offsets])

    def test_aim_waypoint_scopes(self):
        profile = auto_search.PROFILES["ideal_bot_aim_waypoint_scopes"]
        base = (auto_search.WIP_DIR / profile.manifest_source).read_text()
        cases = {
            "waypoints": {},
            "raw": dict(vertical="jump", previous="local", following="start"),
            "prefix": dict(velocity="end", delta="jump", previous="local", current="shared", following="both"),
        }
        variants = [(name, profile.render_fn(base, dict(profile.default_genome(), **options)))
                    for name, options in cases.items()]
        target = try_match.resolve_target("ShineEng", va=0x100ce580, end_va=0x100d1b1c)
        with tempfile.TemporaryDirectory(prefix="test-aim-scopes-") as td:
            results = try_match.eval_variants(variants, target, flags=["/nologo", "/c", "/O2", "/G5", "/GX"],
                                              compiler="msvc6.4", score_mode="struct", work_dir=Path(td))
            self.assertEqual({r.label: (r.error, r.len_delta, r.struct_diffs, r.masked_diffs, r.first_diff)
                              for r in results},
                             {"waypoints": (None, 36, 146, 4507, 0x43), "raw": (None, 32, 161, 3205, 0x43),
                              "prefix": (None, 80, 106, 10032, 0x83c)})
            for r in results:
                code = diff_func.parse_obj_functions(Path(r.obj_path))[0][r.symbol]
                body = try_match.disassemble_bytes(code, target.va)
                self.assertEqual([x.operands for x in body if x.text.startswith("fstp QWORD PTR [ebp")],
                                 ["QWORD PTR [ebp-0x3c]", "QWORD PTR [ebp-0xe0]"])
                if r.label == "waypoints":
                    self.assertEqual([x.operands for x in body if x.offset in (0x1b90, 0x1ba5, 0x1bea, 0x1c39)],
                                     ["ecx,[ebp-0x68]", "edx,[ebp-0xbc]", "ecx,[ebp-0x94]", "eax,[ebp-0x80]"])

    def test_aim_probe_vectors(self):
        profile = auto_search.PROFILES["ideal_bot_aim_probe_vectors"]
        base = (auto_search.WIP_DIR / profile.manifest_source).read_text()
        variants = [(gap, profile.render_fn(base, dict(profile.default_genome(), gap=gap)))
                    for gap in ("reuse", "local")]
        target = try_match.resolve_target("ShineEng", va=0x100ce580, end_va=0x100d1b1c)
        with tempfile.TemporaryDirectory(prefix="test-aim-probes-") as td:
            results = try_match.eval_variants(variants, target, flags=["/nologo", "/c", "/O2", "/G5", "/GX"],
                                              compiler="msvc6.4", score_mode="struct", work_dir=Path(td))
            self.assertEqual({r.label: (r.error, r.len_delta, r.struct_diffs, r.masked_diffs, r.first_diff)
                              for r in results},
                             {"reuse": (None, 0, 7, 34, 0x533), "local": (None, 0, 7, 96, 0x2db)})
            for r in results:
                code = diff_func.parse_obj_functions(Path(r.obj_path))[0][r.symbol]
                body = try_match.disassemble_bytes(code, target.va)
                self.assertEqual([x.operands for x in body if x.offset in (0x1348, 0x2a4d, 0x2a5e, 0x2ab2, 0x2ac3)],
                                 ["DWORD PTR [ebp-0xb4],ecx", "DWORD PTR [ebp-0x14]", "DWORD PTR [ebp-0x38],edx",
                                  "DWORD PTR [ebp-0x14]", "DWORD PTR [ebp-0x38],eax"])

    def test_aim_diagonal(self):
        profile = auto_search.PROFILES["ideal_bot_aim_diagonal"]
        base = (auto_search.WIP_DIR / profile.manifest_source).read_text()
        source = profile.render_fn(base, profile.default_genome())
        target = try_match.resolve_target("ShineEng", va=0x100ce580, end_va=0x100d1b1c)
        with tempfile.TemporaryDirectory(prefix="test-aim-diagonal-") as td:
            result, = try_match.eval_variants([("diagonal", source)], target,
                                             flags=["/nologo", "/c", "/O2", "/G5", "/GX"],
                                             compiler="msvc6.4", score_mode="struct", work_dir=Path(td))
            self.assertEqual((result.error, result.len_delta, result.struct_diffs,
                              result.masked_diffs, result.first_diff), (None, 0, 0, 2, 0x22ac))

    def test_aim_rocket_profile(self):
        profile = auto_search.PROFILES["ideal_bot_aim_rocket"]
        base = (auto_search.WIP_DIR / profile.manifest_source).read_text()
        best = profile.default_genome()
        prefix = dict(best, layout="descriptor", vertical="original")
        variants = [(label, profile.render_fn(base, g)) for label, g in [("best", best), ("prefix", prefix)]]
        variants.append(("staged", profile.render_fn(base, dict(best, layout="staged"))))
        variants.append(("horizontal", profile.render_fn(base, dict(prefix, layout="horizontal"))))
        registers = auto_search.PROFILES["ideal_bot_aim_registers"]
        defaults = registers.default_genome()
        variants.append(("registers", registers.render_fn(base, defaults)))
        variants.append(("slot", registers.render_fn(base, dict(defaults, layout="current", vertical="double"))))
        objective = auto_search.PROFILES["ideal_bot_aim_objective"]
        defaults = objective.default_genome()
        variants.append(("objective", objective.render_fn(base, defaults)))
        variants.append(("joined", objective.render_fn(base, dict(defaults, layout="current", vertical="double"))))
        variants.append(("spills", objective.render_fn(base, dict(defaults, layout="horizontal", vertical="double"))))
        target = try_match.resolve_target("ShineEng", va=0x100ce580, end_va=0x100d1b1c)
        with tempfile.TemporaryDirectory(prefix="test-aim-rocket-") as td:
            results = try_match.eval_variants(variants, target, flags=["/nologo", "/c", "/O2", "/G5", "/GX"],
                                              compiler="msvc6.4", score_mode="struct", work_dir=Path(td))
            self.assertEqual({r.label: (r.error, r.len_delta, r.struct_diffs, r.masked_diffs, r.first_diff)
                              for r in results},
                             {"best": (None, 28, 60, 11510, 0x33), "prefix": (None, 44, 101, 11336, 0xb1),
                              "staged": (None, 0, 67, 11178, 0x39),
                              "horizontal": (None, 28, 95, 11308, 0xb1),
                              "registers": (None, 48, 51, 11407, 0x33),
                              "slot": (None, 36, 52, 10216, 0x33),
                              "objective": (None, 52, 43, 11152, 0x33),
                              "joined": (None, 40, 44, 11170, 0x33),
                              "spills": (None, 20, 93, 10990, 0xb1)})
            for r in results:
                # Masked comparisons alone cannot detect swapped CVar operands.
                symbols = subprocess.check_output(["objdump", "-r", r.obj_path], text=True)
                loads = re.findall(r"dir32\s+_g_cvar_((?:w_missile_|tct_buhhh_|tct_self_radius_|pl_maxspeed)\w*)", symbols)
                self.assertEqual(loads, ["w_missile_damage", "tct_self_radius_damage_factor",
                                         "tct_buhhh_kick_factor", "pl_maxspeed", "pl_maxspeed",
                                         "w_missile_size", "w_missile_speed"])
                funcs, _ = diff_func.parse_obj_functions(Path(r.obj_path))
                self.assertEqual(int.from_bytes(funcs[r.symbol][0x1a:0x1e], "little"), 0x124)
                if r.label in ("registers", "slot"):
                    code = funcs[r.symbol]
                    release = try_match.load_target_bytes(target)
                    # Check actual register encodings and displacements before relocations.
                    end = 0x2dc if r.label == "slot" else 0x2d9
                    self.assertEqual(code[0x2bc:end-4], release[0x2c0:end])
                    self.assertEqual(code[0x45d:0x494], release[0x463:0x49a])
                    if r.label == "slot":
                        self.assertEqual(code[0x609:0x640], release[0x60f:0x646])
                if r.label in ("objective", "joined", "spills"):
                    code = funcs[r.symbol]
                    release = try_match.load_target_bytes(target)
                    # The enemy joins the owner copy; defended and fallback join carrying.
                    for start, end in ((0x220, 0x225), (0x249, 0x24b), (0x2ad, 0x2b2)):
                        self.assertEqual(code[start:end], release[start:end])
                    self.assertEqual(code[0x461:0x498], release[0x463:0x49a])
                    if r.label == "joined":
                        self.assertEqual(code[0x2c0:0x2dc], release[0x2c0:0x2dc])
                        self.assertEqual(code[0x60d:0x644], release[0x60f:0x646])
                if r.label in ("prefix", "horizontal", "spills"):
                    stores = [i.text for i in try_match.disassemble_bytes(funcs[r.symbol], target.va)
                              if i.text.startswith("fstp QWORD PTR [ebp")]
                    self.assertEqual(stores, ["fstp QWORD PTR [ebp-0x3c]", "fstp QWORD PTR [ebp-0xe0]"])

    def test_auto_search_struct_scoring_and_beam(self):
        a = {
            "genome": {"x": "1"},
            "exact": False,
            "orig_len": 100,
            "comp_len": 100,
            "len_delta": 0,
            "masked_diffs": 500,
            "first_diff": 4,
            "struct_diffs": 3,
            "struct_first_diff": 40,
        }
        b = {
            "genome": {"x": "2"},
            "exact": False,
            "orig_len": 100,
            "comp_len": 100,
            "len_delta": 0,
            "masked_diffs": 200,
            "first_diff": 20,
            "struct_diffs": 10,
            "struct_first_diff": 12,
        }
        self.assertLess(
            auto_search._score_tuple(a, "struct"),
            auto_search._score_tuple(b, "struct"),
        )
        self.assertGreater(
            auto_search._score_tuple(a, "raw"),
            auto_search._score_tuple(b, "raw"),
        )
        beam = auto_search._update_beam([], [b, a], beam_size=4, score_mode="struct")
        self.assertEqual(beam[0]["genome"]["x"], "1")

    def test_parse_facs_slots_and_compare(self):
        cod = (
            "_a$ = -4\n"
            "_vec$ = -16\n"
            "$T123 = -20\n"
            "_Foo PROC NEAR\n"
            "; 10   : a = 1;\n"
            "  00000\t55\t\t push\t ebp\n"
            "  00001\t8b ec\t\t mov\t ebp, esp\n"
            "  00003\t83 ec 14\t sub\t esp, 20\n"
            "; 11   : vec[1] = a;\n"
            "  00006\tc7 45 fc 01 00\n"
            "\t00 00\t\t mov\t DWORD PTR _a$[ebp], 1\n"
            "  0000d\t8b 45 fc\t mov\t eax, DWORD PTR _a$[ebp]\n"
            "  00010\t89 45 f4\t mov\t DWORD PTR _vec$[ebp+4], eax\n"
            "; 12   : tmp = 2;\n"
            "  00013\tc7 45 ec 02 00\n"
            "\t00 00\t\t mov\t DWORD PTR $T123[ebp], 2\n"
            "_Foo ENDP\n"
        )
        parsed = stack_slots.parse_facs_slots(cod)
        self.assertEqual(parsed["vars"]["_a$"]["refs"], 2)
        self.assertEqual(parsed["vars"]["_a$"]["first_line"], 11)
        self.assertEqual(parsed["vars"]["_vec$"]["refs"], 1)
        self.assertEqual(parsed["vars"]["_vec$"]["member_offsets"], [4])
        self.assertEqual(parsed["vars"]["$T123"]["refs"], 1)
        self.assertEqual(parsed["vars"]["$T123"]["first_off"], 0x13)

        orig_insns = [
            _insn(0x00, "push ebp"),
            _insn(0x01, "mov ebp,esp"),
            _insn(0x03, "sub esp,0x14"),
            _insn(0x06, "mov DWORD PTR [ebp-0x8],0x1"),
            _insn(0x0d, "mov eax,DWORD PTR [ebp-0x8]"),
            _insn(0x10, "mov DWORD PTR [ebp-0xc],eax"),
            _insn(0x13, "mov DWORD PTR [ebp-0x14],0x2"),
            _insn(0x1a, "mov DWORD PTR [ebp-0x10],0x3"),
        ]
        comp_insns = [
            _insn(0x00, "push ebp"),
            _insn(0x01, "mov ebp,esp"),
            _insn(0x03, "sub esp,0x14"),
            _insn(0x06, "mov DWORD PTR [ebp-0x4],0x1"),
            _insn(0x0d, "mov eax,DWORD PTR [ebp-0x4]"),
            _insn(0x10, "mov DWORD PTR [ebp-0xc],eax"),
            _insn(0x13, "mov DWORD PTR [ebp-0x14],0x2"),
        ]
        spec = try_match.TargetSpec(
            target="Synthetic",
            dll_path=Path("/nonexistent.dll"),
            image_base=0x10000000,
            va=0x10001000,
            end_va=0x10001020,
            name="Foo",
        )
        rep = stack_slots.compare_stack_slots(spec, orig_insns, comp_insns, cod)
        by_slot = {r["comp_slot"]: r for r in rep["slots"]}
        self.assertEqual(by_slot["[ebp-0x4]"]["status"], "PERM")
        self.assertEqual(by_slot["[ebp-0x4]"]["primary_orig"], "[ebp-0x8]")
        self.assertEqual(by_slot["[ebp-0xc]"]["status"], "MATCH")
        self.assertEqual(by_slot["[ebp-0x14]"]["status"], "MATCH")
        self.assertEqual(rep["counts"]["only_orig"], 1)
        self.assertEqual(rep["unmatched_orig"][0]["orig_slot"], "[ebp-0x10]")

    def test_structural_score_and_stack_slots_real_wips(self):
        src_dir = try_match.DECOMP_ROOT / "src" / "ShineEng"
        step_src = src_dir / "ideal_bot_step.cpp"
        step_spec = try_match.resolve_target("ShineEng", va=0x100d2a20, end_va=0x100d6774)
        step_res = try_match.eval_variants(
            [("step", step_src)],
            step_spec,
            flags=["/nologo", "/c", "/O2", "/G5", "/GX"],
            score_mode="struct",
        )[0]
        self.assertIsNone(step_res.error)
        self.assertEqual(step_res.masked_diffs, 0)
        self.assertTrue(step_res.exact)
        self.assertEqual(step_res.struct_diffs, 0)
        self.assertEqual(step_res.struct_pct, 100.0)
        self.assertIsNone(step_res.struct_first_diff)

        target_src = src_dir / "ideal_descent_search.cpp"
        target_spec = try_match.resolve_target("ShineEng", va=0x100dbe50)
        # A local generation copy changes the register choices in the frontier index.
        local_copy = target_src.read_text().replace(
            "landingGeneration = ++g_nWaypoint_search_gen;",
            "int generation = ++g_nWaypoint_search_gen; landingGeneration = generation;",
        ).replace("targets[0]->searchGeneration = landingGeneration;",
                  "targets[0]->searchGeneration = generation;")
        results = try_match.eval_variants(
            [("target_list", target_src), ("local_copy", local_copy)],
            target_spec,
            flags=["/nologo", "/c", "/O2", "/G5", "/GX"],
            score_mode="struct",
        )
        by_label = {r.label: r for r in results}
        target_res = by_label["target_list"]
        self.assertIsNone(target_res.error)
        self.assertEqual(target_res.comp_len, 1624)
        self.assertEqual(target_res.masked_diffs, 0)
        self.assertEqual(target_res.struct_diffs, 0)
        control = by_label["local_copy"]
        self.assertIsNone(control.error)
        self.assertEqual(control.masked_diffs, 19)
        self.assertLess(control.struct_diffs, control.masked_diffs)
        self.assertGreater(control.struct_pct, 97.0)

        ai_src = src_dir / "ideal_other_deviation.cpp"
        ai_spec = try_match.resolve_target("ShineEng", va=0x100ac8a0, end_va=0x100add34)
        ai_flags = ["/nologo", "/c", "/O2", "/G5", "/GX", "/EHc-"]
        with tempfile.TemporaryDirectory(prefix="test-stack-slots-") as td:
            ai_res = try_match.eval_variants(
                [("ai_other", ai_src)],
                ai_spec,
                symbol="_AICallback_OTHER_Deviation_Think",
                flags=ai_flags,
                work_dir=Path(td),
                score_mode="struct",
            )[0]
            self.assertIsNone(ai_res.error)
            self.assertEqual(ai_res.masked_diffs, 0)
            self.assertTrue(ai_res.exact)
            self.assertEqual(ai_res.struct_diffs, 0)
            self.assertEqual(ai_res.struct_pct, 100.0)
            cod = try_match.emit_facs(ai_src, flags=ai_flags, symbol_substr=ai_res.symbol)
            orig = try_match.load_target_bytes(ai_spec)
            funcs, relocs = diff_func.parse_obj_functions(Path(ai_res.obj_path))
            comp = diff_func.strip_nop_pad(funcs[ai_res.symbol])
            mask = relocs.get(ai_res.symbol, set())
            ai_o_insns = try_match.disassemble_bytes(orig, ai_spec.va)
            ai_c_insns = try_match.disassemble_bytes(comp, ai_spec.va, mask)
            self.assertEqual(
                try_match.classify_diff(ai_o_insns, ai_c_insns, mask, diff_mode="raw", spec=ai_spec)["counts"],
                {},
            )
            self.assertEqual(
                try_match.classify_diff(ai_o_insns, ai_c_insns, mask, diff_mode="struct", spec=ai_spec)["counts"],
                {},
            )
            rep = stack_slots.compare_stack_slots(
                ai_spec,
                ai_o_insns,
                ai_c_insns,
                cod,
            )
            by_slot = {r["comp_slot"]: r for r in rep["slots"]}
            self.assertEqual(rep["counts"]["perm"], 0)
            self.assertEqual(rep["counts"]["split"], 0)
            self.assertEqual(by_slot["[ebp-0x40]"]["status"], "MATCH")
            var_names = [v["name"] for v in by_slot["[ebp-0x40]"]["vars"]]
            self.assertTrue(any("danger" in n for n in var_names), var_names)

    def test_trim_trailing_jump_table(self):
        # 1. Trailing 4B-aligned reloc-covered jump table (>=8B) is trimmed.
        jt_insns = [
            _insn(0x0, "push ebp", b"\x55"),
            _insn(0x1, "mov ebp,esp", b"\x8b\xec"),
            _insn(0x3, "ret", b"\xc3"),
            _insn(0x4, "cmp eax,0x10001000", b"\x3d\x00\x10\x00\x10"),
            _insn(0x9, "add al,0x10", b"\x04\x10\x10"),
        ]
        trimmed = try_match.trim_trailing_jump_table(jt_insns, set(range(4, 12)))
        self.assertEqual([i.offset for i in trimmed], [0x0, 0x1, 0x3])

        # 2. call rel32 immediately preceding a 4B-aligned jump table (0 pad bytes) is kept.
        call_jt = [
            _insn(0x0, "push ebp", b"\x55"),
            _insn(0x1, "push eax", b"\x50"),
            _insn(0x2, "nop", b"\x90"),
            _insn(0x3, "call 0x10002000", b"\xe8\xf8\x0f\x00\x00"),
            _insn(0x8, "xchg al,bl", b"\x86\xd8\x00\x10"),
            _insn(0xc, "dec eax", b"\x48\x00\x00\x10"),
        ]
        trimmed_call = try_match.trim_trailing_jump_table(call_jt, {4, 5, 6, 7} | set(range(8, 16)))
        self.assertEqual([i.offset for i in trimmed_call], [0x0, 0x1, 0x2, 0x3])

        # 3. Single 4B trailing reloc (<8B) is NOT trimmed.
        short_jt = [
            _insn(0x0, "push ebp", b"\x55"),
            _insn(0x1, "mov ebp,esp", b"\x8b\xec"),
            _insn(0x3, "ret", b"\xc3"),
            _insn(0x4, "add eax,0x10001000", b"\x05\x10\x00\x10"),
        ]
        self.assertEqual(len(try_match.trim_trailing_jump_table(short_jt, set(range(4, 8)))), 4)

        # 4. mov DWORD PTR [disp32], imm32 (C7 05 ...) is NOT trimmed.
        mov_imm = [
            _insn(0x0, "push ebp", b"\x55"),
            _insn(0x1, "nop", b"\x90"),
            _insn(0x2, "mov DWORD PTR ds:0x10002000,0x10003000", b"\xc7\x05\x00\x20\x00\x10\x00\x30\x00\x10"),
        ]
        self.assertEqual(len(try_match.trim_trailing_jump_table(mov_imm, set(range(4, 12)))), 3)

        # 5. Partially skipped trailing zero bytes with total_len still trim the bogus entry.
        zero_tail = [
            _insn(0x0, "push ebp", b"\x55"),
            _insn(0x1, "mov ebp,esp", b"\x8b\xec"),
            _insn(0x3, "ret", b"\xc3"),
            _insn(0x4, "add BYTE PTR [eax],al", b"\x00\x00\x00\x00"),
        ]
        trimmed_zero = try_match.trim_trailing_jump_table(
            zero_tail, set(range(4, 16)), total_len=16
        )
        self.assertEqual([i.offset for i in trimmed_zero], [0x0, 0x1, 0x3])

        # Real matched check: ideal_evasion.cpp drops jump-table noise at >=0xbd0.
        rl_src = try_match.DECOMP_ROOT / "src" / "ShineEng" / "ideal_evasion.cpp"
        rl_spec = try_match.resolve_target("ShineEng", va=0x100ab380, end_va=0x100abf7c)
        rl_flags = ["/nologo", "/c", "/O2", "/G5", "/GX", "/EHc-"]
        with tempfile.TemporaryDirectory(prefix="test-rl-jt-") as td:
            rl_res = try_match.eval_variants(
                [("rl", rl_src)],
                rl_spec,
                symbol="_AICallback_RL_Deviation_Think",
                flags=rl_flags,
                work_dir=Path(td),
                score_mode="struct",
            )[0]
            self.assertIsNone(rl_res.error)
            self.assertEqual(rl_res.masked_diffs, 0)
            self.assertTrue(rl_res.exact)
            self.assertEqual(rl_res.struct_diffs, 0)
            orig = try_match.load_target_bytes(rl_spec)
            funcs, relocs = diff_func.parse_obj_functions(Path(rl_res.obj_path))
            comp = diff_func.strip_nop_pad(funcs[rl_res.symbol])
            mask = relocs.get(rl_res.symbol, set())
            o_insns = try_match.disassemble_bytes(orig, rl_spec.va)
            c_insns = try_match.disassemble_bytes(comp, rl_spec.va, mask)
            self.assertTrue(any(i.offset >= 0xbd0 for i in o_insns))
            self.assertTrue(all(i.offset < 0xbd0 for i in c_insns))
            for mode in ("raw", "struct"):
                with self.subTest(mode=mode):
                    diff_info = try_match.classify_diff(
                        o_insns, c_insns, mask, diff_mode=mode, spec=rl_spec
                    )
                    self.assertEqual(diff_info["counts"], {}, (mode, diff_info))

    def test_classify_diff_skips_mask_reloc_pair_in_structural_modes(self):
        orig = [
            _insn(0, "push ebp", b"\x55"),
            _insn(1, "mov eax,DWORD PTR [esi+0x1234]", b"\x8b\x86\x34\x12\x00\x00"),
        ]
        comp = [
            _insn(0, "push ebp", b"\x55"),
            _insn(1, "mov edx,DWORD PTR ds:<REL>", b"\x8b\x15\x00\x00\x00\x00"),
            _insn(7, "mov ecx,DWORD PTR [edi+0x1234]", b"\x8b\x8f\x34\x12\x00\x00"),
        ]
        comp[1].masked_text = "mov edx,DWORD PTR ds:<REL>"
        comp_mask = {3, 4, 5, 6}

        for mode in ("stack", "struct"):
            with self.subTest(mode=mode):
                info = try_match.classify_diff(orig, comp, mask=comp_mask, diff_mode=mode)
                self.assertEqual(orig[1].masked_text, "mov eax,DWORD PTR [esi+0x1234]")
                if mode == "struct":
                    self.assertEqual(len(info["hunks"]), 1)
                    self.assertEqual(info["hunks"][0]["orig"], [])
                    self.assertEqual(len(info["hunks"][0]["comp"]), 1)
                    self.assertEqual(info["hunks"][0]["comp"][0][0], 1)

        # Real TargetSpec check: apply_orig_reloc_mask masks orig's own relocation
        # while a colliding comp reloc mask does not corrupt a non-relocated orig insn.
        spec = try_match.resolve_target("ShineEng", va=0x100E3760)
        orig_real = try_match.disassemble_bytes(try_match.load_target_bytes(spec), spec.va)
        omask = try_match.orig_reloc_mask(spec, orig_real)
        non_reloc = next(
            i for i in orig_real
            if "0x" in i.text and not any((i.offset + k) in omask for k in range(len(i.raw)))
        )
        orig_real_text_before = non_reloc.masked_text
        colliding_mask = {non_reloc.offset + k for k in range(len(non_reloc.raw))}
        comp_fake = [
            _insn(non_reloc.offset, "mov edx,DWORD PTR ds:<REL>", b"\x00" * len(non_reloc.raw))
        ]
        comp_fake[0].masked_text = "mov edx,DWORD PTR ds:<REL>"
        info_real = try_match.classify_diff(
            orig_real, comp_fake, mask=colliding_mask, diff_mode="struct", spec=spec
        )
        # Caller's orig_real is not mutated.
        self.assertEqual(non_reloc.masked_text, orig_real_text_before)
        # Inside classify_diff, non_reloc must remain unmasked (not rewritten to <REL>).
        matched_orig_texts = [
            text
            for hunk in info_real["hunks"]
            for off, text in hunk["orig"]
            if off == non_reloc.offset
        ]
        self.assertEqual(matched_orig_texts, [orig_real_text_before])

    def test_disassemble_long_instruction(self):
        # 10-byte mov DWORD PTR [ebp-0xac], 0xbf800000
        raw_disp = bytes.fromhex("c78554ffffff000080bf")
        insns = try_match.disassemble_bytes(raw_disp, 0x10001000)
        self.assertEqual(len(insns), 1)
        self.assertEqual(len(insns[0].raw), 10)
        self.assertEqual(insns[0].mnemonic, "mov")
        self.assertNotEqual(insns[0].text, "")

        # 10-byte mov DWORD PTR ds:0x10002000, 0x10003000 with reloc mask covering disp+imm
        raw_reloc = bytes.fromhex("c7050020001000300010")
        insns_reloc = try_match.disassemble_bytes(raw_reloc, 0x10001000, mask=set(range(2, 10)))
        self.assertEqual(len(insns_reloc), 1)
        self.assertEqual(len(insns_reloc[0].raw), 10)
        self.assertIn("<REL>", insns_reloc[0].masked_text)


if __name__ == "__main__":
    unittest.main()
