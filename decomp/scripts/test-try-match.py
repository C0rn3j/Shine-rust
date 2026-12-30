#!/usr/bin/env python3
"""Unit and smoke tests for try_match.py."""

from pathlib import Path
import sys
import unittest

SCRIPT_DIR = Path(__file__).resolve().parent
sys.path.insert(0, str(SCRIPT_DIR))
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


if __name__ == "__main__":
    unittest.main()
