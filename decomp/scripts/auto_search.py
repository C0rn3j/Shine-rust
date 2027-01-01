#!/usr/bin/env python3
"""Multi-core, PCH-accelerated automated local search over clean C++ variants.

Built on top of try_match.py. Evaluates batches of deduplicated C++ source
variants using VC6 precompiled headers (/Yc + /Yu) across all CPU cores,
tracks a diverse beam, logs improvements and exact matches, and supports
checkpointing / --resume for long unattended runs.
"""

from __future__ import annotations

import argparse
from dataclasses import asdict, dataclass
import hashlib
import itertools
import json
import math
import os
from pathlib import Path
import random
import re
import signal
import sys
import tempfile
import time
from typing import Callable

SCRIPT_DIR = Path(__file__).resolve().parent
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

import try_match as tm

DECOMP_ROOT = tm.DECOMP_ROOT
WIP_DIR = DECOMP_ROOT / "src" / "ShineEng" / "wip"
MANIFEST_PATH = WIP_DIR / "manifest.json"


# ---------------------------------------------------------------------------
# Helpers for safe, explicit source transformations
# ---------------------------------------------------------------------------

def must_replace(src: str, old: str, new: str, ctx: str = "") -> str:
    if old not in src:
        label = f" ({ctx})" if ctx else ""
        raise ValueError(f"Expected snippet not found{label}: {old[:100]!r}")
    return src.replace(old, new, 1)


def insert_inline_depth(src: str, depth: str, anchor: str) -> str:
    if depth == "default":
        return src
    n = depth.lstrip("d")
    pragma = f"#pragma inline_depth({n})\n"
    return must_replace(src, anchor, pragma + anchor, f"inline_depth anchor {anchor[:40]}")


def _pch_prefix(src: str, pch_stop: str) -> str:
    pat = re.compile(rf'^\s*#\s*include\s+"{re.escape(pch_stop)}"[^\n]*\n', re.MULTILINE)
    m = pat.search(src)
    if not m:
        raise ValueError(f'PCH stop header "{pch_stop}" not found in source')
    return src[: m.end()]


def _src_hash(src: str) -> str:
    return hashlib.sha256(src.encode("utf-8")).hexdigest()[:16]


def _format_duration(seconds: float) -> str:
    s = int(seconds)
    h, s = divmod(s, 3600)
    m, s = divmod(s, 60)
    if h:
        return f"{h}h{m:02d}m{s:02d}s"
    if m:
        return f"{m}m{s:02d}s"
    return f"{seconds:.1f}s"


def _genome_diff(genome: dict[str, str], default: dict[str, str]) -> dict[str, str]:
    return {k: v for k, v in genome.items() if default.get(k) != v}


# ---------------------------------------------------------------------------
# Generic template-driven axis parser (for any target DLL)
# ---------------------------------------------------------------------------

_AXES_BLOCK_RE = re.compile(r"/\*@AXES\s*(\{.*?\})\s*@\*/\s*", re.DOTALL)
_INLINE_AXIS_RE = re.compile(r"/\*@([A-Za-z_][A-Za-z0-9_]*)\s*:\s*(.*?)\s*@\*/", re.DOTALL)
_PLACEHOLDER_RE = re.compile(r"/\*@([A-Za-z_][A-Za-z0-9_]*)@\*/")


def _parse_template_axes(template_text: str) -> tuple[tuple[Axis, ...], Callable[[str, dict[str, str]], str], str]:
    """Parse /*@AXES {...} @*/ and /*@name: a | b @*/ axes from a C++ template.

    Returns (axes, render_fn, clean_template_for_pch_scan).
    """
    axes_map: dict[str, tuple[str, ...]] = {}
    text = template_text

    def _consume_axes_block(m: re.Match[str]) -> str:
        raw = json.loads(m.group(1))
        if not isinstance(raw, dict):
            raise ValueError("/*@AXES ... @*/ must be a JSON object mapping axis name -> list of strings")
        for k, vals in raw.items():
            if not isinstance(vals, list) or not vals or not all(isinstance(v, str) for v in vals):
                raise ValueError(f"Axis {k!r} must map to a non-empty list of strings")
            tup = tuple(vals)
            if k in axes_map and axes_map[k] != tup:
                raise ValueError(f"Conflicting definitions for axis {k!r}")
            axes_map[k] = tup
        return ""

    text = _AXES_BLOCK_RE.sub(_consume_axes_block, text)

    def _replace_inline_def(m: re.Match[str]) -> str:
        name = m.group(1)
        choices = tuple(part.strip() for part in m.group(2).split("|"))
        if not choices:
            raise ValueError(f"Inline axis {name!r} has no choices")
        if name in axes_map and axes_map[name] != choices:
            raise ValueError(f"Conflicting definitions for inline axis {name!r}")
        axes_map[name] = choices
        return f"/*@{name}@*/"

    text = _INLINE_AXIS_RE.sub(_replace_inline_def, text)

    # Check that all placeholders have definitions
    for ph in _PLACEHOLDER_RE.findall(text):
        if ph not in axes_map:
            raise ValueError(f"Placeholder /*@{ph}@*/ has no matching axis definition")

    if not axes_map:
        axes = (Axis("_single", ("0",)),)
    else:
        axes = tuple(Axis(k, v) for k, v in axes_map.items())

    def render_fn(_base: str, genome: dict[str, str]) -> str:
        return _PLACEHOLDER_RE.sub(lambda m: genome[m.group(1)], text)

    return axes, render_fn, text


def _detect_template_pch(clean_text: str) -> str | None:
    """Return last quoted #include header appearing before the first /*@ placeholder."""
    first_ph = clean_text.find("/*@")
    prefix = clean_text if first_ph < 0 else clean_text[:first_ph]
    includes = re.findall(r'^\s*#\s*include\s+"([^"]+)"', prefix, re.MULTILINE)
    return includes[-1] if includes else None


def _default_flags_for_target(
    dll_target: str,
    va: int | None,
    func: str | None,
) -> list[str]:
    cfg_path = tm.diff_func.TARGET_CONFIGS.get(dll_target)
    if cfg_path and cfg_path.is_file():
        cfg = json.loads(cfg_path.read_text(encoding="utf-8"))
        for unit in cfg.get("units", []):
            for f in unit.get("functions", []):
                f_va = tm._parse_hex_int(f["va"]) if "va" in f else None
                if (va is not None and f_va == va) or (
                    func and (f.get("name") == func or f.get("symbol") == func)
                ):
                    if unit.get("flags"):
                        return list(unit["flags"])
    if dll_target.lower() == "rendogl":
        return ["/nologo", "/c", "/O2", "/G5", "/GX", "/Ob2", "/EHsc-"]
    return list(tm.DEFAULT_FLAGS)


def _print_diff_best(
    best_src: str,
    spec: tm.TargetSpec,
    symbol: str | None,
    compiler: str,
    flags: list[str],
    include_dirs: list[Path],
    runner: str,
    max_hunks: int,
    diff_mode: str = "raw",
) -> None:
    with tempfile.TemporaryDirectory(prefix="auto-diff-") as td:
        res = tm.eval_variants(
            [("best", best_src)],
            spec,
            symbol=symbol,
            compiler=compiler,
            flags=flags,
            include_dirs=include_dirs,
            no_warm=True,
            runner=runner,
            work_dir=Path(td),
        )
        if not res or not res[0].obj_path or not res[0].symbol:
            err = res[0].error if res else "no result"
            print(f"diff-best unavailable: {err}")
            return
        r = res[0]
        obj_p = Path(r.obj_path)
        if not obj_p.is_file():
            print(f"diff-best unavailable: obj missing at {obj_p}")
            return
        orig = tm.load_target_bytes(spec)
        funcs, relocs = tm.diff_func.parse_obj_functions(obj_p)
        comp = tm.diff_func.strip_nop_pad(funcs[r.symbol])
        mask = relocs.get(r.symbol, set())
        o_insns = tm.disassemble_bytes(orig, spec.va)
        c_insns = tm.disassemble_bytes(comp, spec.va, mask)
        report = tm.format_diff_report(
            tm.classify_diff(o_insns, c_insns, mask, diff_mode=diff_mode, spec=spec),
            max_hunks=max_hunks,
        )
        print(report)


# ---------------------------------------------------------------------------
# Profile data model
# ---------------------------------------------------------------------------

@dataclass(frozen=True)
class Axis:
    name: str
    choices: tuple[str, ...]

    @property
    def default(self) -> str:
        return self.choices[0]


@dataclass(frozen=True)
class TargetProfile:
    key: str
    manifest_source: str
    pch_stop: str | None
    description: str
    axes: tuple[Axis, ...]
    render_fn: Callable[[str, dict[str, str]], str]

    def default_genome(self) -> dict[str, str]:
        return {ax.name: ax.default for ax in self.axes}

    def space_size(self) -> int:
        n = 1
        for ax in self.axes:
            n *= len(ax.choices)
        return n


# ---------------------------------------------------------------------------
# 1. VolumeBuhhApplyDamageToObjects (sub10 & primary 6-diff variants)
# ---------------------------------------------------------------------------

def _volume_render_center(g: dict[str, str]) -> str:
    style = g["center_style"]
    add_a, add_b = ("e->mins", "e->maxs") if g["add_order"] == "mins_maxs" else ("e->maxs", "e->mins")
    comp = [int(c) for c in g["comp_order"]]

    def mul_expr(v: str) -> str:
        m = g["mul_order"]
        if m == "val_half":
            return f"{v} * 0.5f"
        if m == "half_val":
            return f"0.5f * {v}"
        return f"{v} / 2.0f"

    def orig_expr(v: str, i: int) -> str:
        return f"{v} + e->origin[{i}]" if g["orig_order"] == "mid_orig" else f"e->origin[{i}] + {v}"

    if style == "baseline_x_c12":
        lines = [
            "        float center[3];",
            "        float x = e->mins[0];",
            "        center[1] = e->mins[1];",
            "        center[2] = e->mins[2];",
        ]
        # Preserve exact baseline order when default
        if g["add_order"] == "mins_maxs" and g["mul_order"] == "val_half" and g["orig_order"] == "mid_orig" and g["comp_order"] == "012":
            return "\n".join([
                "        float center[3];",
                "        float x = e->mins[0];",
                "        center[1] = e->mins[1];",
                "        center[2] = e->mins[2];",
                "        center[2] = center[2] + e->maxs[2];",
                "        center[1] = center[1] + e->maxs[1];",
                "        x = x + e->maxs[0];",
                "        x = x * 0.5f;",
                "        center[1] = center[1] * 0.5f;",
                "        center[2] = center[2] * 0.5f;",
                "        center[0] = x + e->origin[0];",
                "        center[1] = center[1] + e->origin[1];",
                "        center[2] = center[2] + e->origin[2];",
            ])
        names = ["x", "center[1]", "center[2]"]
        for i in comp:
            lines.append(f"        {names[i]} = {add_a}[{i}] + {add_b}[{i}];")
        for i in comp:
            lines.append(f"        {names[i]} = {mul_expr(names[i])};")
        for i in comp:
            lines.append(f"        center[{i}] = {orig_expr(names[i], i)};")
        return "\n".join(lines)

    if style == "vec3_ops":
        # Value-returning operator struct matching typical Shine2 math idiom
        def add_v(a: str, b: str) -> str:
            return f"({a} + {b})"
        def mul_v(v: str) -> str:
            if g["mul_order"] == "val_half":
                return f"({v} * 0.5f)"
            if g["mul_order"] == "half_val":
                return f"(0.5f * {v})"
            return f"({v} / 2.0f)"
        s = add_v(f"BuhhVec({add_a})", f"BuhhVec({add_b})")
        mid = mul_v(s)
        c = f"({mid} + BuhhVec(e->origin))" if g["orig_order"] == "mid_orig" else f"(BuhhVec(e->origin) + {mid})"
        return "\n".join([
            f"        BuhhVec c = {c};",
            "        float center[3];",
            *[f"        center[{i}] = c.v[{i}];" for i in comp],
        ])

    if style == "xyz_locals":
        lines = ["        float center[3];"]
        for i in comp:
            lines.append(f"        float c{i} = {add_a}[{i}] + {add_b}[{i}];")
        for i in comp:
            lines.append(f"        center[{i}] = {orig_expr(mul_expr(f'c{i}'), i)};")
        return "\n".join(lines)

    if style == "inplace_center":
        lines = ["        float center[3];"]
        for i in comp:
            lines.append(f"        center[{i}] = {add_a}[{i}];")
        for i in comp:
            lines.append(f"        center[{i}] += {add_b}[{i}];")
        for i in comp:
            lines.append(f"        center[{i}] = {mul_expr(f'center[{i}]')};")
        for i in comp:
            lines.append(f"        center[{i}] = {orig_expr(f'center[{i}]', i)};")
        return "\n".join(lines)

    if style == "mid_array":
        lines = ["        float center[3], mid[3];"]
        for i in comp:
            lines.append(f"        mid[{i}] = {mul_expr(f'({add_a}[{i}] + {add_b}[{i}])')};")
        for i in comp:
            lines.append(f"        center[{i}] = {orig_expr(f'mid[{i}]', i)};")
        return "\n".join(lines)

    if style == "inline_out":
        return "\n".join([
            "        float center[3];",
            f"        BuhhCenterOut(e, center);",
        ])

    if style == "inline_ret":
        return "\n".join([
            "        float center[3];",
            "        for (int ci = 0; ci < 3; ++ci)",
            f"            center[ci] = {orig_expr(mul_expr(f'({add_a}[ci] + {add_b}[ci])'), 'ci')};",
        ])

    if style == "sub_add_macros":
        lines = [
            "        float center[3], tmp[3];",
            "        Copy3(e->mins, tmp);",
            f"        Add3(tmp, e->maxs, tmp);",
            "        Scale3(tmp, 0.5f, tmp);",
            "        Add3(tmp, e->origin, center);",
        ]
        if g["add_order"] == "maxs_mins":
            lines[1] = "        Copy3(e->maxs, tmp);"
            lines[2] = "        Add3(tmp, e->mins, tmp);"
        if g["orig_order"] == "orig_mid":
            lines[4] = "        Add3(e->origin, tmp, center);"
        return "\n".join(lines)

    raise ValueError(f"Unknown center_style: {style}")


def _make_volume_renderer(is_sub10: bool) -> Callable[[str, dict[str, str]], str]:
    old_center = (
        "        float center[3];\n"
        "        float x = e->mins[0];\n"
        "        center[1] = e->mins[1];\n"
        "        center[2] = e->mins[2];\n"
        "        center[2] = center[2] + e->maxs[2];\n"
        "        center[1] = center[1] + e->maxs[1];\n"
        "        x = x + e->maxs[0];\n"
        "        x = x * 0.5f;\n"
        "        center[1] = center[1] * 0.5f;\n"
        "        center[2] = center[2] * 0.5f;\n"
        "        center[0] = x + e->origin[0];\n"
        "        center[1] = center[1] + e->origin[1];\n"
        "        center[2] = center[2] + e->origin[2];"
    ) if is_sub10 else (
        "        float center[3], tmp[3];\n"
        "        Copy3(e->mins, tmp);\n"
        "        Add3(tmp, e->maxs, tmp);\n"
        "        Scale3(tmp, 0.5f, tmp);\n"
        "        Add3(tmp, e->origin, center);"
    )

    old_body = (
        f"    for (int i = 1; i < g_nNum_server_entities; ++i) {{\n"
        f"        CEntity* e = g_ppServer_entities[i];\n"
        f"        if (!e || e->removedOrInvalid || !e->takeDamage || e->health <= 0)\n"
        f"            continue;\n"
        f"{old_center}\n"
        f"        float amount = VolumeBuhhEvaluateEffectAtPoint(center, reflections) * 0.05;\n"
        f"        float maxDamage = g_cvar_w_sonicmaxshockwavedamage.GetInteger();\n"
        f"        if (amount > maxDamage)\n"
        f"            amount = maxDamage;\n"
        f"        g_nMeans_of_death = 11;\n"
        f"        ApplyEntityDamageAndKnockback(e, this, owner, g_vectorOrigin, origin, g_vectorOrigin,\n"
        f"                                     amount, (int)amount, 1, 0, 0, -2);\n"
        f"    }}"
    )

    def render(base_src: str, g: dict[str, str]) -> str:
        s = base_src
        helpers = ""
        if g["center_style"] == "vec3_ops":
            helpers += (
                "struct BuhhVec {\n"
                "    float v[3];\n"
                "    BuhhVec(const float* p) { v[0]=p[0]; v[1]=p[1]; v[2]=p[2]; }\n"
                "    BuhhVec(float x, float y, float z) { v[0]=x; v[1]=y; v[2]=z; }\n"
                "    BuhhVec operator+(const BuhhVec& o) const { return BuhhVec(v[0]+o.v[0], v[1]+o.v[1], v[2]+o.v[2]); }\n"
                "    BuhhVec operator*(float f) const { return BuhhVec(v[0]*f, v[1]*f, v[2]*f); }\n"
                "    BuhhVec operator/(float f) const { return BuhhVec(v[0]/f, v[1]/f, v[2]/f); }\n"
                "};\n"
                "static inline BuhhVec operator*(float f, const BuhhVec& a) { return BuhhVec(a.v[0]*f, a.v[1]*f, a.v[2]*f); }\n"
            )
        elif g["center_style"] == "inline_out":
            comp = [int(c) for c in g["comp_order"]]
            aa, ab = ("e->mins", "e->maxs") if g["add_order"] == "mins_maxs" else ("e->maxs", "e->mins")
            def me(v: str) -> str:
                if g["mul_order"] == "val_half": return f"{v} * 0.5f"
                if g["mul_order"] == "half_val": return f"0.5f * {v}"
                return f"{v} / 2.0f"
            def oe(v: str, i: int) -> str:
                return f"{v} + e->origin[{i}]" if g["orig_order"] == "mid_orig" else f"e->origin[{i}] + {v}"
            body = "\n".join([f"    out[{i}] = {oe(me(f'({aa}[{i}] + {ab}[{i}])'), i)};" for i in comp])
            helpers += f"static inline void BuhhCenterOut(CEntity* e, float* out) {{\n{body}\n}}\n"

        if g["validate_inline"] == "forceinline":
            s = must_replace(s, "static inline void ValidateOwner(", "static __forceinline void ValidateOwner(", "validate")

        center_code = _volume_render_center(g)
        ae = g["amount_expr"]
        if ae == "dbl_005":
            amt_code = "        float amount = VolumeBuhhEvaluateEffectAtPoint(center, reflections) * 0.05;"
        elif ae == "flt_005f":
            amt_code = "        float amount = VolumeBuhhEvaluateEffectAtPoint(center, reflections) * 0.05f;"
        elif ae == "div_20":
            amt_code = "        float amount = VolumeBuhhEvaluateEffectAtPoint(center, reflections) / 20.0;"
        else:
            amt_code = (
                "        float eff = VolumeBuhhEvaluateEffectAtPoint(center, reflections);\n"
                "        float amount = eff * 0.05;"
            )

        cs = g["clamp_style"]
        if cs == "if_gt":
            clamp_code = (
                "        float maxDamage = g_cvar_w_sonicmaxshockwavedamage.GetInteger();\n"
                "        if (amount > maxDamage)\n"
                "            amount = maxDamage;\n"
                "        g_nMeans_of_death = 11;\n"
                "        ApplyEntityDamageAndKnockback(e, this, owner, g_vectorOrigin, origin, g_vectorOrigin,\n"
                "                                     amount, (int)amount, 1, 0, 0, -2);"
            )
        elif cs == "if_lt":
            clamp_code = (
                "        float maxDamage = g_cvar_w_sonicmaxshockwavedamage.GetInteger();\n"
                "        if (maxDamage < amount)\n"
                "            amount = maxDamage;\n"
                "        g_nMeans_of_death = 11;\n"
                "        ApplyEntityDamageAndKnockback(e, this, owner, g_vectorOrigin, origin, g_vectorOrigin,\n"
                "                                     amount, (int)amount, 1, 0, 0, -2);"
            )
        elif cs == "ternary":
            clamp_code = (
                "        float maxDamage = g_cvar_w_sonicmaxshockwavedamage.GetInteger();\n"
                "        amount = (amount > maxDamage) ? maxDamage : amount;\n"
                "        g_nMeans_of_death = 11;\n"
                "        ApplyEntityDamageAndKnockback(e, this, owner, g_vectorOrigin, origin, g_vectorOrigin,\n"
                "                                     amount, (int)amount, 1, 0, 0, -2);"
            )
        else:
            clamp_code = (
                "        int maxDamage = g_cvar_w_sonicmaxshockwavedamage.GetInteger();\n"
                "        if (amount > maxDamage)\n"
                "            amount = (float)maxDamage;\n"
                "        g_nMeans_of_death = 11;\n"
                "        ApplyEntityDamageAndKnockback(e, this, owner, g_vectorOrigin, origin, g_vectorOrigin,\n"
                "                                     amount, (int)amount, 1, 0, 0, -2);"
            )

        inner = f"{center_code}\n{amt_code}\n{clamp_code}"
        ls = g["loop_style"]
        if ls == "cont_pre":
            loop_code = (
                "    for (int i = 1; i < g_nNum_server_entities; ++i) {\n"
                "        CEntity* e = g_ppServer_entities[i];\n"
                "        if (!e || e->removedOrInvalid || !e->takeDamage || e->health <= 0)\n"
                "            continue;\n"
                f"{inner}\n"
                "    }"
            )
        elif ls == "cont_post":
            loop_code = (
                "    for (int i = 1; i < g_nNum_server_entities; i++) {\n"
                "        CEntity* e = g_ppServer_entities[i];\n"
                "        if (!e || e->removedOrInvalid || !e->takeDamage || e->health <= 0)\n"
                "            continue;\n"
                f"{inner}\n"
                "    }"
            )
        elif ls == "pos_if":
            indented = "\n".join("    " + l for l in inner.splitlines())
            loop_code = (
                "    for (int i = 1; i < g_nNum_server_entities; ++i) {\n"
                "        CEntity* e = g_ppServer_entities[i];\n"
                "        if (e && !e->removedOrInvalid && e->takeDamage && e->health > 0) {\n"
                f"{indented}\n"
                "        }\n"
                "    }"
            )
        else:
            indented = "\n".join("    " + l for l in inner.splitlines())
            loop_code = (
                "    for (int i = 1; i < g_nNum_server_entities; ++i) {\n"
                "        CEntity* e = g_ppServer_entities[i];\n"
                "        if (e && !e->removedOrInvalid) {\n"
                "            if (e->takeDamage && e->health > 0) {\n"
                f"    {indented.replace(chr(10), chr(10) + '    ')}\n"
                "            }\n"
                "        }\n"
                "    }"
            )

        s = must_replace(s, old_body, loop_code, "volume loop body")
        anchor = "void CSVolumeBuhhObject::VolumeBuhhApplyDamageToObjects()"
        if helpers:
            s = must_replace(s, anchor, helpers + anchor, "volume helpers")
        s = insert_inline_depth(s, g["inline_depth"], anchor)
        return s

    return render


def _volume_axes(primary_default: bool) -> tuple[Axis, ...]:
    styles = (
        ("sub_add_macros", "baseline_x_c12", "vec3_ops", "xyz_locals", "inplace_center", "mid_array", "inline_out", "inline_ret")
        if primary_default
        else ("baseline_x_c12", "vec3_ops", "xyz_locals", "inplace_center", "mid_array", "inline_out", "inline_ret", "sub_add_macros")
    )
    return (
        Axis("center_style", styles),
        Axis("add_order", ("mins_maxs", "maxs_mins")),
        Axis("mul_order", ("val_half", "half_val", "div_two")),
        Axis("orig_order", ("mid_orig", "orig_mid")),
        Axis("comp_order", ("012", "021", "102", "120", "201", "210")),
        Axis("amount_expr", ("dbl_005", "flt_005f", "div_20", "temp_eff")),
        Axis("clamp_style", ("if_gt", "if_lt", "ternary", "int_max")),
        Axis("loop_style", ("cont_pre", "cont_post", "pos_if", "nested_if")),
        Axis("validate_inline", ("static_inline", "forceinline")),
        Axis("inline_depth", ("default", "d1", "d2", "d3", "d8")),
    )


# ---------------------------------------------------------------------------
# Profile registry
# ---------------------------------------------------------------------------

def _render_bot_aim(src: str, g: dict[str, str]) -> str:
    if g["flags"] == "after_view":
        flags = "        bool slow = false, enteringLadder = false;\n"
        copy = "        Copy(view, ps->viewAngles);\n"
        src = must_replace(src, flags, "")
        src = must_replace(src, copy, copy + flags)
    # Keep the original three-load helper available for pursuit and item copies.
    for helper, kind, arg in (("CopyEnt", "CEntity", "e"), ("CopyNode", "CWaypointNode", "n")):
        if g[helper] == "original":
            continue
        name = "CopyTargetOrigin" if helper == "CopyEnt" else helper
        staged = f"""static __forceinline void {name}(float* out, {kind}* {arg}) {{
    unsigned x = ((unsigned*){arg}->origin)[0];
    unsigned y = ((unsigned*){arg}->origin)[1];
    ((unsigned*)out)[0] = x;
    unsigned z = ((unsigned*){arg}->origin)[2];
    ((unsigned*)out)[1] = y;
    ((unsigned*)out)[2] = z;
}}"""
        if helper == "CopyNode":
            line = next(line for line in src.splitlines() if "void CopyNode(" in line)
            src = must_replace(src, line, staged)
        else:
            anchor = "void CIdealWorld::UpdateBotMovementAndAimControls()"
            src = must_replace(src, anchor, staged + "\n" + anchor)
            for entity in ("owner", "(CEntity*)mainObjective->enemy",
                           "(CEntity*)mainObjective->defended", "owner"):
                src = must_replace(src, f"CopyEnt(target, {entity});", f"{name}(target, {entity});")
    if g["pursuit"] == "entity":
        src = must_replace(src, "Copy(target, owner->enemy->origin);", "CopyEnt(target, owner->enemy);")
    if g["velocity"] == "early":
        src = must_replace(src, """if (projection < -0.7) {
                                Copy(offset, owner->velocity);
                                offset[2] = 0;""", """Copy(offset, owner->velocity);
                            offset[2] = 0;
                            if (projection < -0.7) {""")
    if g["horizontal"] == "clear":
        for vec, length in (("travel", "range"), ("correction", "needed")):
            src = must_replace(src, f"float {length} = Normalize({vec}, true);",
                               f"{vec}[2] = 0;\n                    float {length} = Normalize({vec});")
    if g["ladder"] == "xy":
        src = must_replace(src, "float inv = InvSqrtSq(direction);",
                           "float square = SquareXY(direction);\n                float inv = InvSqrt(square);")
    if g["needed"] == "condition":
        call = "Normalize(correction)" if g["horizontal"] == "clear" else "Normalize(correction, true)"
        src = must_replace(src, f"float needed = {call};\n                    if (needed <",
                           f"float needed;\n                    if ((needed = {call}) <")
    if g["flight"] == "z_first":
        vertical = "            correction[2] = owner->origin[2];\n"
        horizontal = "            correction[0] = end[0] * flight"
        src = must_replace(src, vertical, "")
        src = must_replace(src, horizontal, vertical + horizontal)
    return src


def _render_aim_frame(src: str, g: dict[str, str]) -> str:
    # Start at the exact-size result of the copy and steering search.
    base = PROFILES["ideal_bot_aim"]
    src = base.render_fn(src, {ax.name: ax.choices[-1] for ax in base.axes})
    if g["loop"] == "separate":
        start = src.rindex("for (i = 0; i <= 3; ++i)")
        end = src.index("            if (choice == -1) {", start)
        body = re.sub(r"\bi\b", "j", src[start:end])
        src = src[:start] + must_replace(body, "for (j =", "for (int j =") + src[end:]
    if g["turn"] == "target":
        src = must_replace(src, "            Vector3 turn;\n", "")
        src = re.sub(r"\bturn\b", "target", src)
    if g["next"] == "offset":
        src = must_replace(src, "Vector3 next, outgoing, incoming;", "Vector3 outgoing, incoming;")
        src = re.sub(r"\bnext\b", "offset", src)
    if g["delta"] == "repeat":
        start = src.index("                float x = target[0] - landing[0];")
        end = src.index("                if (Dot(offset, offset)", start)
        src = src[:start] + "                Sub(offset, target, landing);\n" + src[end:]
        for i, var in enumerate("xy"):
            for _ in range(2):
                src = must_replace(src, f"wish[{i}] = {var};",
                                   f"wish[{i}] = target[{i}] - landing[{i}];")
    if g["sqrt"] == "helper":
        start = src.index("static __forceinline float Normalize(")
        body = src.index("    float length = flat", start)
        end = src.index("    if (dbl)", body)
        helper = """static __forceinline float FastSqrt(float square) {
    unsigned& bits = *(unsigned*)&square;
    if (!bits) return 0;
    bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
           ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
    float value = *(float*)&bits;
    return value;
}
"""
        src = src[:start] + helper + src[start:body] + """    float length = FastSqrt(flat ? SquareXY(v) : Dot(v, v));
    if (length == 0) return 0;
""" + src[end:]
    if g["inverse"] == "split":
        start = src.index("static __forceinline float InvSqrt(")
        end = src.index("static __forceinline void FastNormalize(", start)
        src = src[:start] + """static __forceinline float InvSqrt(float value) {
    float y = value;
    float half = y * 0.5f;
    unsigned bits = 0x5f3759df - (*(unsigned*)&y >> 1);
    float& scale = *(float*)&bits;
    scale *= 1.5f - scale * (scale * half);
    return scale;
}
""" + src[end:]
        start = src.index("static __forceinline float InvSqrtSq(")
        direction = """static __forceinline float DirectionInvSqrt(float value) {
    float y = value;
    float half = y * 0.5f;
    *(unsigned*)&y = 0x5f3759df - (*(unsigned*)&y >> 1);
    return y * (1.5f - half * y * y);
}
"""
        src = src[:start] + direction + src[start:]
        for arg in ("sq", "square"):
            src = must_replace(src, f"InvSqrt({arg});", f"DirectionInvSqrt({arg});")
    return _scope_aim_offset(src, g["scope"])


def _scope_aim_offset(src: str, scope: str) -> str:
    if scope == "view":
        src = must_replace(src, "        Vector3 offset;\n", "")
        src = must_replace(src, "bool keepView = false, face = false;", "keepView = false;\n        bool face = false;")
        src = must_replace(src, "float turnLimit =", "turnLimit =")
        start = src.index("        if (!(motionFlags & Airborne)) {")
        end = src.index("        Vector3 angles,", start)
        body = "".join("    " + line if line.strip() else line for line in src[start:end].splitlines(True))
        src = src[:start] + """        bool keepView;
        float turnLimit;
        {
            Vector3 offset;
""" + body + "        }\n" + src[end:]
    return src


def _render_aim_descent(src: str, g: dict[str, str]) -> str:
    frame = PROFILES["ideal_bot_aim_frame"]
    genome = dict(frame.default_genome(), delta="repeat", sqrt="helper", inverse="split",
                  loop=g["loop"], scope=g["scope"], next=g["next"])
    src = frame.render_fn(src, genome)
    if g["descriptor"] == "index":
        src = must_replace(src, """                            GetEnvironmentPoint(node, desc.subIndex, target);
                            if (node->envFlags[desc.subIndex] & 3) slow = true;""",
                           """                            int index = desc.subIndex;
                            GetEnvironmentPoint(desc.node, index, target);
                            if (desc.node->envFlags[index] & 3) slow = true;""")
    if g["correction"] != "original":
        # Keep the caller's saved length single precision. Only the inline
        # return type changes how C2 carries the result into the comparison.
        xy = g["correction"] == "xy"
        square = "SquareXY(v)" if xy else "Dot(v, v)"
        vertical = "v[2] = 0;" if xy else "v[2] *= inv;"
        helper = f"""static __forceinline double NormalizeHorizontal(float* v) {{
    float length = FastSqrt({square});
    if (length == 0) return 0;
    float inv = 1 / length;
    v[0] *= inv;
    v[1] *= inv;
    {vertical}
    return length;
}}
"""
        anchor = "static __forceinline float Normalize(float* v, bool flat"
        src = must_replace(src, anchor, helper + anchor)
        src = must_replace(src, "needed = Normalize(correction)", "needed = NormalizeHorizontal(correction)")
    if g["missile"] == "point":
        start = src.index("end[0] = owner->velocity[0];")
        end = src.index("Normalize(view);", start)
        indent = src[src.rindex("\n", 0, start) + 1:start]
        flight = src[start:end].replace("correction", "point")
        for i, name in enumerate(("vx", "vy")):
            flight = must_replace(flight, f"end[{i}] =", f"float {name} =")
            flight = must_replace(flight, f"end[{i}]", name)
        src = src[:start] + "Vector3 point;\n" + indent + flight + src[end:]
    return src


def _render_aim_controls(src: str, g: dict[str, str]) -> str:
    descent = PROFILES["ideal_bot_aim_descent"]
    src = descent.render_fn(src, dict(loop="separate", scope="original", next="offset",
                                      descriptor="index", correction="xyz", missile="point"))
    if g["pitch"] == "direct":
        start = src.index("    if (delta[1] > 0)", src.index("void Turn("))
        end = src.index("\n}", start)
        writes = src[start:end].replace("delta[", "correction[")
        src = must_replace(src, "            Turn(input, correction);",
                           "\n".join("        " + line for line in writes.splitlines()))
    if g["cursor"] == "before_count":
        start = src.index("            else if (path.count > 0) {\n                int i = path.cursor;")
        body = src.index("                Vector3 previous, before;", start)
        end = src.index("            }\n            if (view[2] > 0.3)", body)
        nested = "".join("    " + line for line in src[body:end].splitlines(True))
        src = src[:start] + """            else {
                int i = path.cursor;
                if (path.count > 0) {
""" + nested + "                }\n" + src[end:]
    if g["index"] == "byte":
        src = must_replace(src, "int index = desc.subIndex;", "unsigned char index = desc.subIndex;")
    if g["node"] == "cached":
        src = must_replace(src, "GetEnvironmentPoint(desc.node, index, target);",
                           "GetEnvironmentPoint(node, index, target);")
        src = must_replace(src, "if (desc.node->envFlags[index]", "if (node->envFlags[index]")
    if g["flags"] == "before_view":
        flags = "        bool slow = false, enteringLadder = false;\n"
        copy = "        Copy(view, ps->viewAngles);\n"
        src = must_replace(src, copy + flags, flags + copy)
    return src


def _render_aim_vectors(src: str, g: dict[str, str]) -> str:
    controls = PROFILES["ideal_bot_aim_controls"]
    src = controls.render_fn(src, dict(pitch="direct", cursor="before_count", index=g["index"],
                                       node="cached", flags="original"))
    # The candidate velocity and incoming segment are dead before the next
    # correction is computed. Keep a distinct buffer for reverse step probes.
    src = must_replace(src, "                        Vector3 cand;\n", "")
    src = must_replace(src, "Vector3 outgoing, incoming;", "Vector3 outgoing;")
    src = re.sub(r"\b(cand|incoming)\b", "correction", src)
    src = must_replace(src, "Vector3 stepDir;", "Vector3 stepDir, reverseStep;")
    start = src.index("Vector3 stepDir, reverseStep;")
    src = src[:start] + re.sub(r"\bcorrection\b", "reverseStep", src[start:])
    src = must_replace(src, "Vector3 previous, before;", "Vector3 current, previous, before;")
    start = src.index("Vector3 current, previous, before;")
    end = src.index("if (view[2] > 0.3)", start)
    src = src[:start] + re.sub(r"\bcorrection\b", "current", src[start:end]) + src[end:]
    if g["turn"] == "target":
        src = must_replace(src, "            Vector3 turn;\n", "")
        src = re.sub(r"\bturn\b", "target", src)
    if g["point"] == "reuse":
        start = src.index("            Vector3 point;\n")
        end = src.index("Normalize(view);", start)
        flight = must_replace(src[start:end], "            Vector3 point;\n", "")
        src = src[:start] + re.sub(r"\bpoint\b", "correction", flight) + src[end:]
    if g["jump"] == "local":
        src = must_replace(src, "Vector3 end;", "Vector3 jump, end;")
        start = src.index("Vector3 jump, end;")
        end = src.index("goto emitCommand;", start)
        src = src[:start] + re.sub(r"\bcorrection\b", "jump", src[start:end]) + src[end:]
    if g["vertical"] == "vector":
        vec = "jump" if g["jump"] == "local" else "correction"
        src = must_replace(src, "float vertical = owner->velocity[2];", f"{vec}[2] = owner->velocity[2];")
        src = must_replace(src, "vertical += jumpSpeed;", f"float vertical = {vec}[2] + jumpSpeed;")
    if g["velocity_y"] == "end":
        src = must_replace(src, "float vy = owner->velocity[1];", "end[1] = owner->velocity[1];")
        src = must_replace(src, "flight * vy", "flight * end[1]")
    if g["direction"] == "bits":
        start = src.index("static __forceinline float DirectionInvSqrt(")
        end = src.index("static __forceinline float InvSqrtSq(", start)
        src = src[:start] + """static __forceinline float DirectionInvSqrt(float value) {
    float y = value;
    float half = y * 0.5f;
    unsigned bits = 0x5f3759df - (*(unsigned*)&y >> 1);
    float scale = *(float*)&bits;
    return scale * (1.5f - half * scale * scale);
}
""" + src[end:]
    return _scope_aim_offset(src, "view")


def _render_aim_waypoint(src: str, g: dict[str, str]) -> str:
    vectors = PROFILES["ideal_bot_aim_vectors"]
    options = vectors.default_genome()
    options.update(index=g["index"], jump=g["jump"], vertical=g["vertical"], point="reuse")
    if g["turn"] != "original":
        options.update(turn="target", direction="bits")
    src = vectors.render_fn(src, options)
    if g["turn"] == "scaled":
        src = must_replace(src, "target[axis] *= ((rand()", "float scaled = target[axis] * (((rand()")
        src = must_replace(src, "* gain + 1;\n                    target[axis] += ",
                           "* gain + 1);\n                    target[axis] = scaled;\n"
                           "                    target[axis] = scaled + ")
    if g["node"] == "branch":
        src = must_replace(src, "CWaypointNode* node = desc.node;", "CWaypointNode* node;")
        for use in ("if (Near(node->origin", "GetEnvironmentPoint(node, index, target);"):
            src = must_replace(src, use, "node = desc.node;\n                            " + use)
    if g["flags"] == "local":
        start = src.index("                    case 5:", src.index("switch (desc.type)"))
        src = src[:start] + must_replace(src[start:], "if (owner->flags & 0x400) slow = true;",
                                         "{\n                            unsigned state = owner->flags;\n"
                                         "                            if (state & 0x400) slow = true;\n"
                                         "                        }")
    return src


def _render_aim_air_speed(src: str, g: dict[str, str]) -> str:
    waypoint = PROFILES["ideal_bot_aim_waypoint"]
    options = dict(waypoint.default_genome(), node="branch", flags=g["flags"],
                   vertical=g["vertical"], index=g["index"], jump=g["jump"])
    src = waypoint.render_fn(src, options)
    if g["order"] == "before_view":
        flags = "        bool slow = false, enteringLadder = false;\n"
        copy = "        Copy(view, ps->viewAngles);\n"
        src = must_replace(src, copy + flags, flags + copy)
    return _aim_air_velocity(src, g["velocity"])


def _aim_air_velocity(src: str, velocity: str) -> str:
    start = src.index("                                Copy(offset, owner->velocity);")
    end = src.index("                                float gap =", start)
    body = src[start:end]
    if velocity == "local":
        body = "                                Vector3 flat;\n" + body.replace("offset", "flat")
    elif velocity in ("xy", "both"):
        copy = "Copy(offset, owner->velocity);\n                                offset[2] = 0;"
        if velocity == "both":
            body = body.replace(copy, "offset[0] = owner->velocity[0];\n"
                                "                                offset[1] = owner->velocity[1];")
            body = body.replace("TooFast(offset, maximum)", "TooFastFlat(offset, maximum)")
        else:
            body = must_replace(body, copy, """unsigned x = ((unsigned*)owner->velocity)[0];
                                unsigned y = ((unsigned*)owner->velocity)[1];
                                ((unsigned*)offset)[0] = x;
                                ((unsigned*)offset)[1] = y;""")
            body = must_replace(body, "!TooFast(offset, maximum)", "!TooFastFlat(offset, maximum)")
        helper = src[src.index("static __forceinline bool TooFast("):src.index("static __forceinline void CopyEnt(")]
        # Preserve both comparisons against zero, including negative limits.
        flat = helper.replace("TooFast(", "TooFastFlat(").replace("v[2]", "0.0f")
        src = src[:start] + body + src[end:]
        return must_replace(src, helper, helper + flat)
    return src[:start] + body + src[end:]


def _render_aim_ladder_buffer(src: str, g: dict[str, str]) -> str:
    air = PROFILES["ideal_bot_aim_air_speed"]
    src = air.render_fn(src, dict(air.default_genome(), **g))
    # The waypoint is dead by the time the view delta is computed.
    start = src.index("            Vector3 turn;\n")
    end = src.index("            // The path target", start)
    turn = src[start:end].removeprefix("            Vector3 turn;\n")
    ladder = src[src.index("\n", end) + 1:]
    return (src[:start] + re.sub(r"\bturn\b", "target", turn)
            + "            Vector3 ladderDir;\n" + re.sub(r"\btarget\b", "ladderDir", ladder))


def _aim_side_initializer(src: str, style: str) -> str:
    if style == "aggregate":
        src = must_replace(src, """Vector3 side, travel;
                        side[0] = 0;
                        side[1] = 0;
                        side[2] = 0;""", """Vector3 travel;
                        Vector3 side = {0};""")
    return src


def _render_aim_side(src: str, g: dict[str, str]) -> str:
    air = PROFILES["ideal_bot_aim_air_speed"]
    options = {axis.name: axis.choices[-1] for axis in air.axes}
    options.update(flags=g["flags"], order=g["order"])
    src = air.render_fn(src, options)
    src = _aim_side_initializer(src, g["side"])
    if g["type"] == "local":
        src = must_replace(src, "switch (desc.type) {", "int type = desc.type;\n                    switch (type) {")
    return src


def _render_aim_descriptor(src: str, g: dict[str, str]) -> str:
    waypoint = PROFILES["ideal_bot_aim_waypoint"]
    src = waypoint.render_fn(src, dict(turn="scaled", index=g["index"], jump="local",
                                       vertical="vector", node="branch", flags=g.get("flags", "local")))
    if g["position"] == "cached":
        src = must_replace(src, "target[2] = path.targets[path.cursor].position[2];",
                           "target[2] = desc.position[2];")
    if g["origin"] == "full":
        src = src.replace("CopyTargetOrigin(target, owner);", "CopyEnt(target, owner);")
    if g["waypoint"] == "direct":
        src = must_replace(src, "CopyNode(target, (CWaypointNode*)mainObjective->waypoint);",
                           "Copy(target, ((CWaypointNode*)mainObjective->waypoint)->origin);")
    return src


def _render_aim_neighbors(src: str, g: dict[str, str]) -> str:
    if g["ladder"] == "separate":
        profile = PROFILES["ideal_bot_aim_ladder_buffer"]
        options = dict(profile.default_genome(), velocity=g["velocity"], vertical=g["vertical"])
    else:
        profile = PROFILES["ideal_bot_aim_air_speed"]
        options = dict(profile.default_genome(), velocity=g["velocity"], vertical=g["vertical"],
                       index="byte", jump="local")
    src = _aim_side_initializer(profile.render_fn(src, options), g["side"])
    return _aim_waypoint_offset(src, "following", g["offset"])


def _aim_waypoint_offset(src: str, original: str, role: str) -> str:
    # Keep the four waypoint positions distinct; vary which one uses the
    # longer-lived offset vector from the descent and view calculations.
    if role != original:
        other = "previous" if original == "following" else "following"
        start = src.index(f"Vector3 current, {other}, before;")
        end = src.index("if (view[2] > 0.3)", start)
        names = {role: "offset", "offset": original}
        decl, body = src[start:end].split(";", 1)
        decl = decl.replace(role, original)
        body = re.sub(r"\b(?:offset|" + role + r")\b", lambda m: names[m[0]], body)
        src = src[:start] + decl + ";" + body + src[end:]
    return src


def _render_aim_rocket(src: str, g: dict[str, str]) -> str:
    if g["layout"] in ("descriptor", "horizontal"):
        profile = PROFILES["ideal_bot_aim_descriptor"]
        options = profile.default_genome()
        if g["layout"] == "horizontal":
            options["flags"] = "original"
        src = profile.render_fn(src, options)
        if g["layout"] == "horizontal":
            src = _aim_air_velocity(src, "both")
    else:
        profile = PROFILES["ideal_bot_aim_neighbors"]
        staged = g["layout"] == "staged"
        options = dict(profile.default_genome(), offset="previous" if staged else g["layout"], velocity="both")
        src = profile.render_fn(src, options)
        if staged:
            src = must_replace(src, "int index = desc.subIndex;", "unsigned char index = desc.subIndex;")
            src = must_replace(src, """offset[0] = owner->velocity[0];
                                offset[1] = owner->velocity[1];
                                bool speeding = false;
                                if (TooFastFlat(offset, maximum)) speeding = true;""", """{
                                    float x = owner->velocity[0], y = owner->velocity[1];
                                    offset[0] = x;
                                    offset[1] = y;
                                }
                                offset[2] = 0;
                                bool speeding = false;
                                if (TooFast(offset, maximum)) speeding = true;""")
    if g["vertical"] == "double":
        src = must_replace(src, "float vertical =", "double vertical =")
    if g["impact"] == "double":
        start = src.index("float impact =")
        end = src.index("float mass =", start)
        src = src[:start] + """double damage = g_cvar_w_missile_damage.numericValue;
                    double radius = g_cvar_tct_self_radius_damage_factor.numericValue;
                    float impact = g_cvar_tct_buhhh_kick_factor.numericValue * radius * damage;
                    """ + src[end:]
    if g["limit"] == "double":
        src = must_replace(src, "if (speed > g_cvar_pl_maxspeed.numericValue)",
                           "double maximum = g_cvar_pl_maxspeed.numericValue;\n"
                           "                    if (speed > maximum)")
    if g["flight"] == "double":
        start = src.index("float flight =")
        end = src.index(";", start) + 1
        src = src[:start] + """double missileSize = g_cvar_w_missile_size.numericValue;
                double missileSpeed = g_cvar_w_missile_speed.numericValue;
                float flight = (owner->playerState->viewHeight - missileSize) / missileSpeed;""" + src[end:]
    return src


def _render_aim_registers(src: str, g: dict[str, str]) -> str:
    rocket = PROFILES["ideal_bot_aim_rocket"]
    options = dict(rocket.default_genome(), layout=g["layout"], vertical=g["vertical"])
    src = rocket.render_fn(src, options)
    # Component copies change both the global live ranges and local scratch
    # rotation before the descriptor switch. Leave the switch itself alone.
    for helper, source in (("CopyEnt", "e->origin"), ("CopyNode", "n->origin"), ("CopyObjPt", "o->point")):
        if g[helper] == "components":
            start = src.index("{", src.index("void " + helper + "("))
            end = src.index("}", start)
            src = src[:start] + "{\n    Copy(out, " + source + ");\n" + src[end:]
    return src


def _render_aim_objective(src: str, g: dict[str, str]) -> str:
    registers = PROFILES["ideal_bot_aim_registers"]
    options = dict(registers.default_genome(), layout=g["layout"], vertical=g["vertical"],
                   CopyObjPt="components")
    src = registers.render_fn(src, options)
    start = src.index("static __forceinline void CopyTargetOrigin(")
    end = src.index("void CIdealWorld::", start)
    src = (src[:start] + src[end:]).replace("CopyTargetOrigin(", "CopyEnt(")
    if g["item"] != "components":
        item = "CopyEnt(target, (CEntity*)mainObjective->item);"
        helper = """static __forceinline void CopyItem(float* out, CEntity* e) {
    float x = e->origin[0], y = e->origin[1], z = e->origin[2];
    out[0] = x;
    out[1] = y;
    out[2] = z;
}
"""
        if g["item"] == "words":
            helper = helper.replace("float x", "unsigned x").replace("e->origin[", "((unsigned*)e->origin)[")
            helper = helper.replace("out[", "((unsigned*)out)[")
        start = src.index("static __forceinline void CopyEnt(")
        src = must_replace(src[:start] + helper + src[start:], item, item.replace("CopyEnt", "CopyItem"))
    # An explicit edge to the join changes which common copy tails survive.
    if g["join"] == "explicit":
        boundary = "                } else if (path.count > 0) {\n                    CWaypointTargetDescriptor& desc"
        src = must_replace(src, boundary, "                    goto targetSelected;\n" + boundary)
        sub = "            Sub(wish, target, owner->origin);\n        } else if ((flags & MoveEnemy)"
        src = must_replace(src, sub, "        targetSelected:\n" + sub)
    return src


def _render_aim_horizontal_speed(src: str, g: dict[str, str]) -> str:
    objective = PROFILES["ideal_bot_aim_objective"]
    src = objective.render_fn(src, dict(objective.default_genome(), layout=g["layout"], vertical=g["vertical"]))
    start = src.index("static __forceinline void CopyItem(")
    src = src[:start] + """static __forceinline void CopyFlat(float* out, const float* v) {
    out[0] = v[0];
    out[1] = v[1];
}
""" + src[start:]
    start = src.index("                                offset[0] = owner->velocity[0];")
    end = src.index("                                float gap =", start)
    body = src[start:end]
    copy = "offset[0] = owner->velocity[0];\n                                offset[1] = owner->velocity[1];"
    if body.count(copy) != 2:
        raise ValueError("expected two horizontal velocity copies")
    body = body.replace(copy, "CopyFlat(offset, owner->velocity);")
    if g["buffer"] != "offset":
        decl = "float flat[2];" if g["buffer"] == "xy" else "Vector3 flat;"
        body = "                                " + decl + "\n" + body.replace("offset", "flat")
    return src[:start] + body + src[end:]


def _render_aim_climbing(src: str, g: dict[str, str]) -> str:
    speed = PROFILES["ideal_bot_aim_horizontal_speed"]
    src = speed.render_fn(src, dict(speed.default_genome(), layout=g["layout"], vertical=g["vertical"],
                                    buffer=g["buffer"]))
    if g["basis"] == "explicit":
        for v in ("forward", "right"):
            src = src.replace(f"FastNormalizeXY({v});", f"{v}[2] = 0;\n        FastNormalize({v});")
    # The release retains both flag reads, even though neither changes the direction decision.
    return src.replace("if (ladder && Dot(ladderDir, wish) > -0.05) {", """bool climbing = ladder &&
                ((owner->flags & OnLadder) ||
                 ((controlFlags & Descending) && Dot(ladderDir, wish) > -0.05));
            if ((climbing || ladder) && Dot(ladderDir, wish) > -0.05) {""")


def _render_aim_velocity(src: str, g: dict[str, str]) -> str:
    climbing = PROFILES["ideal_bot_aim_climbing"]
    src = climbing.render_fn(src, dict(climbing.default_genome(), layout=g["layout"], vertical=g["vertical"],
                                       basis=g["basis"]))
    if g["jump"] == "direct":
        src = must_replace(src, "float jumpSpeed = owner->GetEntityJumpSpeed();\n                    ", "")
        src = must_replace(src, "correction[2] + jumpSpeed", "correction[2] + owner->GetEntityJumpSpeed()")
    if g["cursor"] == "direct":
        start = src.index("                        short cursor = path.cursor;")
        end = src.index("g_nBotControlsDebugLine = 3267;", start)
        body = src[src.index("\n", start)+1:end]
        src = src[:start] + re.sub(r"\bcursor\b", "path.cursor", body) + src[end:]
    return must_replace(src, "speed = Normalize(velocity);", """float length = FastSqrt(Dot(velocity, velocity));
                if (length == 0) speed = 0;
                else {
                    float inv = 1 / length;
                    velocity[0] *= inv;
                    velocity[1] *= inv;
                    velocity[2] *= inv;
                    speed = length;
                }""")


def _render_aim_limits(src: str, g: dict[str, str]) -> str:
    velocity = PROFILES["ideal_bot_aim_velocity"]
    vertical = "double" if g["vertical"] == "cast" else g["vertical"]
    src = velocity.render_fn(src, dict(velocity.default_genome(), layout=g["layout"], vertical=vertical,
                                       basis=g["basis"]))
    if g["vertical"] == "cast":
        src = must_replace(src, "if (vertical > 0)", "if ((float)vertical > 0)")
    if g["compare"] == "range":
        src = must_replace(src, "(needed = NormalizeHorizontal(correction)) < range + 16",
                           "range + 16 > (needed = NormalizeHorizontal(correction))")
    anchor = "static __forceinline bool Near("
    src = must_replace(src, anchor, """static __forceinline bool BelowSpeed(double limit, double velocity) {
    return limit > fabs(velocity);
}
""" + anchor)
    src = must_replace(src, "fabs(owner->velocity[2]) < g_cvar_pl_jump_speed.numericValue",
                       "BelowSpeed(g_cvar_pl_jump_speed.numericValue, owner->velocity[2])")
    src = must_replace(src, "if (rate < g_cvar_pl_AirAccelerate.numericValue * 12.0)",
                       "double acceleration = g_cvar_pl_AirAccelerate.numericValue;\n"
                       "                        if (rate < acceleration * 12.0)")
    src = must_replace(src, "float xy = SquareXY(view);\n                if (xy < 10000) view[2] *= xy",
                       "if (SquareXY(view) < 10000) view[2] *= SquareXY(view)")
    if g["flags"] == "direct":
        src = must_replace(src, "unsigned state = owner->flags;\n                            if (state & 0x400)",
                           "if (owner->flags & 0x400)")
    if g["outgoing"] == "direct":
        src = must_replace(src, "                        double halfOut = outLength * 0.5;\n", "")
        src = src.replace(" * halfOut)", " * (outLength * 0.5))")
    if g["square"] == "staged":
        src = must_replace(src, "float square = SquareXY(direction);",
                           "float square = direction[0] * direction[0];\n"
                           "                square += direction[1] * direction[1];")
    elif g["square"] == "separate":
        src = must_replace(src, "float square = SquareXY(direction);",
                           "float square = direction[1] * direction[1];\n"
                           "                float squareX = direction[0] * direction[0];\n"
                           "                square += squareX;")
    return src


def _render_aim_products(src: str, g: dict[str, str]) -> str:
    limits = PROFILES["ideal_bot_aim_limits"]
    src = limits.render_fn(src, dict(limits.default_genome(), layout=g["layout"], vertical=g["vertical"],
                                     compare=g["compare"]))
    terms = [f"direction[{i}] * right[{i}]" for i in g["order"]]
    if g["sum"] == "pair":
        lines = ["desired[3] = " + " + ".join(terms[:2]), "desired[3] += " + terms[2]]
    else:
        lines = ["desired[3] = " + terms[0]] + ["desired[3] += " + term for term in terms[1:]]
    return must_replace(src, "desired[3] = Dot(direction, right);", ";\n            ".join(lines) + ";")


def _render_aim_distance(src: str, g: dict[str, str]) -> str:
    products = PROFILES["ideal_bot_aim_products"]
    src = products.render_fn(src, products.default_genome())
    start = src.index("static __forceinline double NormalizeHorizontal(")
    end = src.index("static __forceinline float Normalize(", start)
    src = src[:start] + src[end:]
    result = "distance = len;\n    return len;" if g["result"] == "length" else "return distance = len;"
    anchor = "// The 3D"
    src = must_replace(src, anchor, """static __forceinline double HorizontalDistance(float* v, float& distance) {
    %s len = Normalize(v);
    %s
}
""" % (g["length"], result) + anchor)
    call = "HorizontalDistance(correction, needed)"
    if g["test"] == "local":
        src = must_replace(src, "float needed;", "float needed;\n                        double test = " + call + ";")
        call = "test"
    src = must_replace(src, "range + 16 > (needed = NormalizeHorizontal(correction))", call + " < range + 16")
    if g["view"] == "scale":
        src = must_replace(src, "if (SquareXY(view) < 10000) view[2] *= SquareXY(view) * 0.0001f * 0.8 + 0.2;",
                           """if (SquareXY(view) < 10000) {
                    float scale = SquareXY(view) * 0.0001f * 0.8 + 0.2;
                    view[2] *= scale;
                }""")
    if g["climbing"] == "inline":
        src = must_replace(src, "bool climbing = ladder &&", "if (((ladder &&")
        src = must_replace(src, "> -0.05));\n            if ((climbing || ladder)", "> -0.05))) || ladder)")
    return src


def _render_aim_forward(src: str, g: dict[str, str]) -> str:
    distance = PROFILES["ideal_bot_aim_distance"]
    options = distance.default_genome()
    if g["distance"] == "direct":
        options.update(result="length", test="direct")
    src = distance.render_fn(src, options)
    if g["speed"] == "reuse":
        src = must_replace(src, """float inv = 1 / length;
                    velocity[0] *= inv;
                    velocity[1] *= inv;
                    velocity[2] *= inv;
                    speed = length;""", """speed = length;
                    length = 1 / length;
                    velocity[0] *= length;
                    velocity[1] *= length;
                    velocity[2] *= length;""")
    inv = "static __forceinline float InvSqrt("
    src = must_replace(src, inv, """static __forceinline float FlatInvSqrt(float value) {
    float y = value;
    float half = y * 0.5f;
    unsigned bits = 0x5f3759df - (*(unsigned*)&y >> 1);
    float& scale = *(float*)&bits;
    return scale * (1.5f - half * scale * scale);
}
""" + inv)
    normalize = "static __forceinline float InvSqrtSq("
    src = must_replace(src, normalize, """static __forceinline void NormalizeForward(float* v) {
    v[2] = 0;
    float inv = FlatInvSqrt(Dot(v, v));
    if (inv) {
        v[0] *= inv;
        v[1] *= inv;
        v[2] *= inv;
    }
}
""" + normalize)
    src = must_replace(src, "forward[2] = 0;\n        FastNormalize(forward);", "NormalizeForward(forward);")
    if g["copy"] == "tail":
        src = must_replace(src, "Copy(aim, forward);", """aim[0] = forward[0];
        {
            const float* yz = forward + 1;
            aim[1] = yz[0];
            aim[2] = yz[1];
        }""")
    if g["scale"] == "helper":
        anchor = "static __forceinline bool BelowSpeed("
        src = must_replace(src, anchor, """static __forceinline float ViewScale(float square) {
    return square * 0.0001f * 0.8 + 0.2;
}
""" + anchor)
        src = must_replace(src, "view[2] *= SquareXY(view) * 0.0001f * 0.8 + 0.2;",
                           "view[2] = view[2] * ViewScale(SquareXY(view));")
    return src


def _render_aim_water(src: str, g: dict[str, str]) -> str:
    forward = PROFILES["ideal_bot_aim_forward"]
    src = forward.render_fn(src, dict(forward.default_genome(), distance=g["distance"], speed=g["speed"]))
    if g["water"] == "world":
        src = must_replace(src, "AdjustWater(float* p, CWaypointNode* node, CEntity* bot)",
                           "AdjustWater(float* p, CWaypointNode* node, CIdealWorld* world)")
        src = must_replace(src, "bot->playerState->airFinishedTime", "world->owner->playerState->airFinishedTime")
        for args in ("target, desc.node", "view, path.targets[path.cursor].node"):
            src = must_replace(src, f"AdjustWater({args}, owner);", f"AdjustWater({args}, this);")
    return src


def _render_aim_travel(src: str, g: dict[str, str]) -> str:
    water = PROFILES["ideal_bot_aim_water"]
    src = water.render_fn(src, water.default_genome())
    if g["vertical"] == "travel":
        src = must_replace(src, "Vector3 offset;", "Vector3 offset, travel;")
        src = must_replace(src, "Vector3 side, travel;", "Vector3 side;")
        src = must_replace(src, "correction[2] = owner->velocity[2];", "travel[2] = owner->velocity[2];")
        src = must_replace(src, "vertical = correction[2]", "vertical = travel[2]")
    return _aim_waypoint_offset(src, "previous", g["offset"])


def _render_aim_jump_slots(src: str, g: dict[str, str]) -> str:
    if g["distance"] == "range":
        products = PROFILES["ideal_bot_aim_products"]
        src = products.render_fn(src, products.default_genome())
    else:
        distance = PROFILES["ideal_bot_aim_distance"]
        options = dict(distance.default_genome(), test=g["distance"], climbing="local")
        src = distance.render_fn(src, options)
    return _aim_split_jump(src, g["start"], g["neighbor"])


def _aim_split_jump(src: str, start_point: str, neighbor: str) -> str:
    src = must_replace(src, "                                float flat[2];\n", "")
    src = src.replace("Flat(flat,", "Flat(offset,")
    src = must_replace(src, """*(unsigned*)&y = 0x5f3759df - (*(unsigned*)&y >> 1);
    return y * (1.5f - half * y * y);""", """unsigned bits = 0x5f3759df - (*(unsigned*)&y >> 1);
    float scale = *(float*)&bits;
    return scale * (1.5f - half * scale * scale);""")
    start = src.index("                Vector3 end;")
    end = src.index("goto emitCommand;", start)
    jump = re.sub(r"\bcorrection\b", "jump", src[start:end])
    decl = "                Vector3 jump;\n"
    if start_point == "local":
        decl += "                Vector3 startPoint;\n"
        jump = re.sub(r"\boffset\b", "startPoint", jump)
    src = src[:start] + decl + jump + src[end:]
    if neighbor == "local":
        start = src.index("                        Vector3 current, following, before;")
        end = src.index("if (view[2] > 0.3)", start)
        body = re.sub(r"\boffset\b", "previous", src[start:end])
        src = src[:start] + "                        Vector3 previous;\n" + body + src[end:]
    return src


def _render_aim_descriptor_prefix(src: str, g: dict[str, str]) -> str:
    water = PROFILES["ideal_bot_aim_water"]
    src = water.render_fn(src, water.default_genome())
    src = _aim_split_jump(src, "local", "local")
    if g["vertical"] == "side":
        src = must_replace(src, "Vector3 offset;", "Vector3 offset, side;")
        src = must_replace(src, "Vector3 side, travel;", "Vector3 travel;")
        src = must_replace(src, "jump[2] = owner->velocity[2];", "side[2] = owner->velocity[2];")
        src = must_replace(src, "vertical = jump[2]", "vertical = side[2]")
    start = src.index("static __forceinline float DirectionInvSqrt(")
    end = src.index("static __forceinline void NormalizeForward(", start)
    body = must_replace(src[start:end], "float half =", g["half"] + " half =")
    if g["product"] == "square":
        body = must_replace(body, "half * scale * scale", "scale * scale * half")
    return src[:start] + body + src[end:]


def _render_aim_waypoint_scopes(src: str, g: dict[str, str]) -> str:
    prefix = PROFILES["ideal_bot_aim_descriptor_prefix"]
    src = prefix.render_fn(src, dict(half="float", product="half", vertical=g["vertical"]))

    def split(start, stop, old, new, declare=True):
        nonlocal src
        i = src.index(start)
        j = src.index(stop, i)
        block = re.sub(r"\b" + old + r"\b", new, src[i:j])
        if declare:
            indent = src[src.rindex("\n", 0, i) + 1:i]
            block = f"Vector3 {new};\n{indent}" + block
        src = src[:i] + block + src[j:]

    # Keep the direction, the proposed velocity and the speed test independent.
    split("Scale(correction, offset, rate);", "Sub(travel, landing", "correction", "candidate")
    split("CopyFlat(offset,", "bool speeding", "offset", "flat")
    src = must_replace(src, "TooFastFlat(offset, maximum)", "TooFastFlat(flat, maximum)")
    split("Sub(correction, view, owner->origin);", "Scale(view, view, 0.5f);", "correction", "incoming")
    split("if ((owner->flags & Grounded) && !path.direct", "float vx =", "jump", "launch")
    if g["velocity"] == "end":
        src = must_replace(src, "float vy = owner->velocity[1];", "end[1] = owner->velocity[1];")
        src = must_replace(src, "flight * vy", "flight * end[1]")
    if g["delta"] == "local":
        split("Sub(jump, view, ps->viewAngles);", "goto emitCommand;", "jump", "delta")

    # Address-taken waypoint buffers begin at the view selection block.
    # Sharing the endpoint with previous and sharing jump with current are
    # independent choices, as is keeping the following point across lookups.
    shared = []
    following = g["following"]
    for role, name in (("current", "jump"), ("following", "nextPoint" if following == "next" else "startPoint"),
                       ("previous", "end")):
        if g[role] != "local":
            if name != "nextPoint":
                src = must_replace(src, f"                Vector3 {name};\n", "")
            shared.append(name)
            split("path.targets[i].node->ComputeWaypointDirectionAlignment", "if (view[2] > 0.3)",
                  role, name, False)
    if g["previous"] == "shared":
        src = must_replace(src, "                        Vector3 previous;\n", "")
    neighbors = [role for role in ("current", "following") if g[role] == "local"] + ["before"]
    src = must_replace(src, "Vector3 current, following, before;", "Vector3 " + ", ".join(neighbors) + ";")
    split("GetTargetDescriptorPosition(view, &path.targets[path.cursor]);", "float outLength",
          "offset", "startPoint" if following == "both" else "nextPoint", following in ("local", "start"))
    if shared:
        src = must_replace(src, "        chooseView:\n", "        chooseView:\n        {\n"
                           "            Vector3 " + ", ".join(shared) + ";\n")
        src = must_replace(src, "        Vector3 angles, forward,", "        }\n        Vector3 angles, forward,")
    return src


def _render_aim_probe_vectors(src: str, g: dict[str, str]) -> str:
    scopes = PROFILES["ideal_bot_aim_waypoint_scopes"]
    src = scopes.render_fn(src, dict(scopes.default_genome(), previous="local"))
    src = must_replace(src, "    float value = *(float*)&bits;\n    return value;", "    return *(float*)&bits;")
    start = src.index("static __forceinline float DirectionInvSqrt(")
    src = src[:start] + must_replace(src[start:], """    float half = y * 0.5f;
    unsigned bits = 0x5f3759df - (*(unsigned*)&y >> 1);
    float scale = *(float*)&bits;""", """    unsigned bits = 0x5f3759df - (*(unsigned*)&y >> 1);
    float scale = *(float*)&bits;
    float half = y * 0.5f;""")
    src = must_replace(src, "Scale(landing, travel, projection);\n                                    Sub(side, correction, landing);",
                       """Vector3 projected;
                                    Scale(projected, travel, projection);
                                    Sub(side, correction, projected);""")
    if g["gap"] == "reuse":
        start = src.index("float maximum = g_cvar_pl_maxairspeed")
        stop = src.index("if (across > 10)", start)
        body = must_replace(src[start:stop], "float gap =", "gap =")
        src = src[:start] + re.sub(r"\b(maximum|gap)\b", "limit", body) + src[stop:]
    src = must_replace(src, "                Vector3 end;\n", "")
    src = must_replace(src, "GetTargetDescriptorPosition(startPoint,", "Vector3 end;\n                    GetTargetDescriptorPosition(startPoint,")
    src = must_replace(src, "float vx = owner->velocity[0];", "Vector3 motion;\n                float vx = owner->velocity[0];")
    src = must_replace(src, "float vy = owner->velocity[1];", "motion[1] = owner->velocity[1];")
    src = must_replace(src, "flight * vy", "flight * motion[1]")
    src = must_replace(src, "Vector3 stepDir, reverseStep;", "Vector3 reverseStep;")
    src = must_replace(src, "GetTargetDescriptorPosition(stepDir,", "Vector3 stepDir;\n                GetTargetDescriptorPosition(stepDir,")
    for index in ("i", "j"):
        call = f"Negate(stepDir, samples[{index}]);"
        src = must_replace(src, call, "Vector3 stepDir;\n                                " + call)
    anchor = "static __forceinline void Scale("
    src = must_replace(src, anchor, """static __forceinline void AddVectors(float* out, const float* a, const float* b) {
    Add(out, a, b);
}
""" + anchor)
    for args in ("jump, jump, owner->origin", "view, incoming, outgoing", "view, view, headAngles"):
        src = must_replace(src, f"Add({args});", f"AddVectors({args});")
    if g["basis"] == "inline":
        src = must_replace(src, "Add(forwardRight,", "AddVectors(forwardRight,")
    return src


def _render_aim_diagonal(src: str, g: dict[str, str]) -> str:
    probes = PROFILES["ideal_bot_aim_probe_vectors"]
    src = probes.render_fn(src, dict(probes.default_genome(), basis="macro"))
    anchor = "void CIdealWorld::UpdateBotMovementAndAimControls()"
    src = must_replace(src, anchor, """static __forceinline void FollowLadder(float* wish, const float* ladder, bool& found) {
    if (!(wish[2] > 0)) {
        found = true;
    } else {
        if (Dot(ladder, wish) > 0) {
            Add(wish, ladder, wish);
            FastNormalize(wish);
        }
        found = true;
    }
}

""" + anchor)
    src = src.replace("ApproachLadder(wish, ladderDir);\n                            ladder = true;",
                      "FollowLadder(wish, ladderDir, ladder);", 1)
    src = must_replace(src, "        bool restrictAir = false;",
                       "        float launchSpeed, along;\n        bool restrictAir = false;")
    start = src.index("        bool restrictAir = false;")
    stop = src.index("                jump[1] = flight", start)
    body = src[start:stop]
    for var in ("impact", "speed", "along", "vx"):
        body = must_replace(body, f"float {var} =", f"{var} =")
    body = re.sub(r"\b(impact|speed)\b", "launchSpeed", body)
    src = src[:start] + re.sub(r"\bvx\b", "along", body) + src[stop:]
    if g["order"] == "forward":
        src = must_replace(src, "Add(forwardRight, right, forward);", "Add(forwardRight, forward, right);")
    return src


PROFILES: dict[str, TargetProfile] = {
    "ideal_bot_aim_diagonal": TargetProfile(
        key="ideal_bot_aim_diagonal",
        manifest_source="ideal_bot_aim_exact_size_wip.cpp",
        pch_stop="console_variables.h",
        description="Share launch scalars and test diagonal addition order",
        axes=(Axis("order", ("forward", "right")),),
        render_fn=_render_aim_diagonal,
    ),
    "ideal_bot_aim_probe_vectors": TargetProfile(
        key="ideal_bot_aim_probe_vectors",
        manifest_source="ideal_bot_aim_exact_size_wip.cpp",
        pch_stop="console_variables.h",
        description="Use local probe vectors and compute the direction half after the reciprocal seed",
        axes=(Axis("gap", ("reuse", "local")), Axis("basis", ("inline", "macro"))),
        render_fn=_render_aim_probe_vectors,
    ),
    "ideal_bot_aim_waypoint_scopes": TargetProfile(
        key="ideal_bot_aim_waypoint_scopes",
        manifest_source="ideal_bot_aim_exact_size_wip.cpp",
        pch_stop="console_variables.h",
        description="Separate airborne and jump vectors, then vary waypoint buffer lifetimes",
        axes=(Axis("vertical", ("side", "jump")), Axis("velocity", ("scalar", "end")),
              Axis("delta", ("local", "jump")), Axis("previous", ("shared", "local")),
              Axis("current", ("local", "shared")), Axis("following", ("local", "start", "next", "both"))),
        render_fn=_render_aim_waypoint_scopes,
    ),
    "ideal_bot_aim_travel": TargetProfile(
        key="ideal_bot_aim_travel",
        manifest_source="ideal_bot_aim_exact_size_wip.cpp",
        pch_stop="console_variables.h",
        description="Balance jump velocity and waypoint stack displacements before jump-table alignment",
        axes=(Axis("vertical", ("travel", "correction")),
              Axis("offset", ("following", "current", "previous", "before"))),
        render_fn=_render_aim_travel,
    ),
    "ideal_bot_aim_descriptor_prefix": TargetProfile(
        key="ideal_bot_aim_descriptor_prefix",
        manifest_source="ideal_bot_aim_exact_size_wip.cpp",
        pch_stop="console_variables.h",
        description="Track the descriptor home as direction reciprocal spills change frame packing",
        axes=(Axis("half", ("double", "float")), Axis("product", ("square", "half")),
              Axis("vertical", ("side", "jump"))),
        render_fn=_render_aim_descriptor_prefix,
    ),
    "ideal_bot_aim_water": TargetProfile(
        key="ideal_bot_aim_water",
        manifest_source="ideal_bot_aim_exact_size_wip.cpp",
        pch_stop="console_variables.h",
        description="Load the bot through the world inside the water adjustment helper",
        axes=(Axis("water", ("world", "entity")), Axis("distance", ("local", "direct")),
              Axis("speed", ("reuse", "local"))),
        render_fn=_render_aim_water,
    ),
    "ideal_bot_aim_forward": TargetProfile(
        key="ideal_bot_aim_forward",
        manifest_source="ideal_bot_aim_exact_size_wip.cpp",
        pch_stop="console_variables.h",
        description="Separate forward reciprocal, aim copy and view scale before x87 lowering",
        axes=(Axis("distance", ("local", "direct")), Axis("speed", ("reuse", "local")),
              Axis("copy", ("tail", "full")), Axis("scale", ("helper", "direct"))),
        render_fn=_render_aim_forward,
    ),
    "ideal_bot_aim_jump_slots": TargetProfile(
        key="ideal_bot_aim_jump_slots",
        manifest_source="ideal_bot_aim_exact_size_wip.cpp",
        pch_stop="console_variables.h",
        description="Split jump and waypoint locals while reusing the airborne offset for XY speed",
        axes=(Axis("distance", ("local", "direct", "range")), Axis("start", ("local", "offset")),
              Axis("neighbor", ("local", "offset"))),
        render_fn=_render_aim_jump_slots,
    ),
    "ideal_bot_aim_distance": TargetProfile(
        key="ideal_bot_aim_distance",
        manifest_source="ideal_bot_aim_exact_size_wip.cpp",
        pch_stop="console_variables.h",
        description="Return the horizontal length while retaining the normalized distance for air control",
        axes=(Axis("length", ("double", "float")), Axis("result", ("assignment", "length")),
              Axis("test", ("local", "direct")), Axis("view", ("direct", "scale")),
              Axis("climbing", ("inline", "local"))),
        render_fn=_render_aim_distance,
    ),
    "ideal_bot_aim_products": TargetProfile(
        key="ideal_bot_aim_products",
        manifest_source="ideal_bot_aim_exact_size_wip.cpp",
        pch_stop="console_variables.h",
        description="Stage the right-vector direction dot product before the velocity scores",
        axes=(Axis("layout", ("previous", "current")), Axis("vertical", ("cast", "original", "double")),
              Axis("compare", ("range", "needed")), Axis("sum", ("pair", "individual")),
              Axis("order", ("210", "120", "012", "102", "021", "201"))),
        render_fn=_render_aim_products,
    ),
    "ideal_bot_aim_limits": TargetProfile(
        key="ideal_bot_aim_limits",
        manifest_source="ideal_bot_aim_exact_size_wip.cpp",
        pch_stop="console_variables.h",
        description="Jump speed and acceleration CVar loads with local product ordering",
        axes=(Axis("layout", ("previous", "current", "before", "following")),
              Axis("vertical", ("original", "cast", "double")), Axis("basis", ("explicit", "helper")),
              Axis("flags", ("direct", "local")), Axis("outgoing", ("direct", "local")),
              Axis("square", ("staged", "separate", "combined")), Axis("compare", ("range", "needed"))),
        render_fn=_render_aim_limits,
    ),
    "ideal_bot_aim_velocity": TargetProfile(
        key="ideal_bot_aim_velocity",
        manifest_source="ideal_bot_aim_exact_size_wip.cpp",
        pch_stop="console_variables.h",
        description="Velocity normalization using a local reciprocal before the ladder check",
        axes=(Axis("layout", ("previous", "current", "before", "following")),
              Axis("vertical", ("original", "double")), Axis("basis", ("explicit", "helper")),
              Axis("jump", ("direct", "local")), Axis("cursor", ("direct", "local"))),
        render_fn=_render_aim_velocity,
    ),
    "ideal_bot_aim_climbing": TargetProfile(
        key="ideal_bot_aim_climbing",
        manifest_source="ideal_bot_aim_exact_size_wip.cpp",
        pch_stop="console_variables.h",
        description="Short-circuit ladder flags and horizontal basis normalization",
        axes=(Axis("layout", ("current", "previous", "before", "following")),
              Axis("vertical", ("double", "original")), Axis("buffer", ("xy", "vector", "offset")),
              Axis("basis", ("explicit", "helper"))),
        render_fn=_render_aim_climbing,
    ),
    "ideal_bot_aim_horizontal_speed": TargetProfile(
        key="ideal_bot_aim_horizontal_speed",
        manifest_source="ideal_bot_aim_exact_size_wip.cpp",
        pch_stop="console_variables.h",
        description="Horizontal velocity copy scheduling in both airborne speed checks",
        axes=(Axis("layout", ("current", "previous", "before", "following")),
              Axis("vertical", ("double", "original")), Axis("buffer", ("xy", "vector", "offset"))),
        render_fn=_render_aim_horizontal_speed,
    ),
    "ideal_bot_aim_objective": TargetProfile(
        key="ideal_bot_aim_objective",
        manifest_source="ideal_bot_aim_exact_size_wip.cpp",
        pch_stop="console_variables.h",
        description="Direct objective selection, item origin copy and common switch tails",
        axes=(Axis("layout", ("previous", "current", "before", "following", "horizontal", "staged")),
              Axis("vertical", ("original", "double")), Axis("item", ("words", "floats", "components")),
              Axis("join", ("explicit", "implicit"))),
        render_fn=_render_aim_objective,
    ),
    "ideal_bot_aim_registers": TargetProfile(
        key="ideal_bot_aim_registers",
        manifest_source="ideal_bot_aim_exact_size_wip.cpp",
        pch_stop="console_variables.h",
        description="Objective vector copies and waypoint switch register allocation",
        axes=(Axis("layout", ("previous", "current", "before", "following")),
              Axis("vertical", ("original", "double")),
              Axis("CopyEnt", ("components", "original")), Axis("CopyNode", ("components", "original")),
              Axis("CopyObjPt", ("original", "components"))),
        render_fn=_render_aim_registers,
    ),
    "ideal_bot_aim_rocket": TargetProfile(
        key="ideal_bot_aim_rocket",
        manifest_source="ideal_bot_aim_exact_size_wip.cpp",
        pch_stop="console_variables.h",
        description="Rocket jump x87 tuning loads and vertical speed precision",
        axes=(Axis("layout", ("current", "previous", "before", "following", "descriptor", "staged", "horizontal")),
              *(Axis(key, ("double", "original")) for key in ("vertical", "impact", "limit", "flight"))),
        render_fn=_render_aim_rocket,
    ),
    "ideal_bot_aim_neighbors": TargetProfile(
        key="ideal_bot_aim_neighbors",
        manifest_source="ideal_bot_aim_exact_size_wip.cpp",
        pch_stop="console_variables.h",
        description="Reuse the descent offset for one of four neighboring waypoint positions",
        axes=(Axis("offset", ("before", "previous", "current", "following")),
              Axis("ladder", ("separate", "target")), Axis("velocity", ("local", "xy", "both")),
              Axis("vertical", ("vector", "original")), Axis("side", ("original", "aggregate"))),
        render_fn=_render_aim_neighbors,
    ),
    "ideal_bot_aim_descriptor": TargetProfile(
        key="ideal_bot_aim_descriptor",
        manifest_source="ideal_bot_aim_exact_size_wip.cpp",
        pch_stop="console_variables.h",
        description="Waypoint descriptor lifetime and objective copy scheduling",
        axes=(Axis("position", ("cached", "original")), Axis("index", ("original", "byte")),
              Axis("origin", ("original", "full")), Axis("waypoint", ("original", "direct"))),
        render_fn=_render_aim_descriptor,
    ),
    "ideal_bot_aim_side": TargetProfile(
        key="ideal_bot_aim_side",
        manifest_source="ideal_bot_aim_exact_size_wip.cpp",
        pch_stop="console_variables.h",
        description="Airborne side vector initialization and waypoint type promotion",
        axes=(Axis("side", ("aggregate", "original")), Axis("type", ("local", "original")),
              Axis("flags", ("original", "local")), Axis("order", ("before_view", "original"))),
        render_fn=_render_aim_side,
    ),
    "ideal_bot_aim_ladder_buffer": TargetProfile(
        key="ideal_bot_aim_ladder_buffer",
        manifest_source="ideal_bot_aim_exact_size_wip.cpp",
        pch_stop="console_variables.h",
        description="Reuse the waypoint for turning and keep ladder direction separate",
        axes=(Axis("velocity", ("local", "xy", "both", "original")), Axis("index", ("original", "byte")),
              Axis("jump", ("original", "local")), Axis("vertical", ("vector", "original")),
              Axis("flags", ("local", "original")), Axis("order", ("original", "before_view"))),
        render_fn=_render_aim_ladder_buffer,
    ),
    "ideal_bot_aim_air_speed": TargetProfile(
        key="ideal_bot_aim_air_speed",
        manifest_source="ideal_bot_aim_exact_size_wip.cpp",
        pch_stop="console_variables.h",
        description="Horizontal velocity storage during airborne speed checks",
        axes=(Axis("velocity", ("original", "local", "xy", "both")), Axis("index", ("original", "byte")),
              Axis("jump", ("original", "local")), Axis("vertical", ("original", "vector")),
              Axis("flags", ("local", "original")), Axis("order", ("original", "before_view"))),
        render_fn=_render_aim_air_speed,
    ),
    "ideal_bot_aim_waypoint": TargetProfile(
        key="ideal_bot_aim_waypoint",
        manifest_source="ideal_bot_aim_exact_size_wip.cpp",
        pch_stop="console_variables.h",
        description="Waypoint loads and the turn scalar live across the second rand call",
        axes=(Axis("turn", ("original", "target", "scaled")),
              Axis("index", ("original", "byte")), Axis("jump", ("original", "local")),
              Axis("vertical", ("original", "vector")), Axis("node", ("original", "branch")),
              Axis("flags", ("original", "local"))),
        render_fn=_render_aim_waypoint,
    ),
    "ideal_bot_aim_vectors": TargetProfile(
        key="ideal_bot_aim_vectors",
        manifest_source="ideal_bot_aim_exact_size_wip.cpp",
        pch_stop="console_variables.h",
        description="Aim vector reuse, rocket jump temporaries and direction inverse square root",
        axes=tuple(Axis(key, ("original", variant)) for key, variant in (
            ("index", "byte"), ("turn", "target"), ("point", "reuse"), ("jump", "local"),
            ("velocity_y", "end"), ("direction", "bits"), ("vertical", "vector"),
        )),
        render_fn=_render_aim_vectors,
    ),
    "ideal_bot_aim_controls": TargetProfile(
        key="ideal_bot_aim_controls",
        manifest_source="ideal_bot_aim_exact_size_wip.cpp",
        pch_stop="console_variables.h",
        description="Aim button writes, ladder cursor timing and waypoint sub-index storage",
        axes=tuple(Axis(key, ("original", variant)) for key, variant in (
            ("pitch", "direct"), ("cursor", "before_count"), ("index", "byte"),
            ("node", "cached"), ("flags", "before_view"),
        )),
        render_fn=_render_aim_controls,
    ),
    "ideal_bot_aim_descent": TargetProfile(
        key="ideal_bot_aim_descent",
        manifest_source="ideal_bot_aim_exact_size_wip.cpp",
        pch_stop="console_variables.h",
        description="Aim waypoint sub-index and horizontal descent normalization",
        axes=(Axis("loop", ("original", "separate")), Axis("scope", ("original", "view")),
              Axis("next", ("original", "offset")), Axis("descriptor", ("original", "index")),
              Axis("correction", ("original", "xyz", "xy")), Axis("missile", ("original", "point"))),
        render_fn=_render_aim_descent,
    ),
    "ideal_bot_aim_frame": TargetProfile(
        key="ideal_bot_aim_frame",
        manifest_source="ideal_bot_aim_exact_size_wip.cpp",
        pch_stop="console_variables.h",
        description="Aim vector lifetimes, sample loop indices and normalization helpers",
        axes=tuple(Axis(key, ("original", variant)) for key, variant in (
            ("loop", "separate"), ("scope", "view"), ("turn", "target"), ("next", "offset"),
            ("delta", "repeat"), ("sqrt", "helper"), ("inverse", "split"),
        )),
        render_fn=_render_aim_frame,
    ),
    "ideal_bot_aim": TargetProfile(
        key="ideal_bot_aim",
        manifest_source="ideal_bot_aim_exact_size_wip.cpp",
        pch_stop="console_variables.h",
        description="Objective copies, airborne steering and ladder direction",
        axes=(
            Axis("CopyEnt", ("original", "staged")),
            Axis("CopyNode", ("original", "staged")),
            Axis("pursuit", ("original", "entity")),
            Axis("velocity", ("original", "early")),
            Axis("horizontal", ("original", "clear")),
            Axis("ladder", ("original", "xy")),
            Axis("needed", ("original", "condition")),
            Axis("flight", ("original", "z_first")),
            Axis("flags", ("original", "after_view")),
        ),
        render_fn=_render_bot_aim,
    ),
}


# ---------------------------------------------------------------------------
# Evolutionary / grid search engine
# ---------------------------------------------------------------------------

def _score_tuple(entry: dict, score_mode: str = "raw") -> tuple:
    if entry.get("error"):
        return (2, 10**9, 10**9, 10**9)
    if score_mode != "raw" and entry.get("struct_diffs") is not None:
        return (
            0 if entry["exact"] else 1,
            entry["struct_diffs"],
            abs(entry["len_delta"]),
            entry["masked_diffs"],
            -(entry["struct_first_diff"] if entry.get("struct_first_diff") is not None else entry["orig_len"]),
        )
    return (
        0 if entry["exact"] else 1,
        abs(entry["len_delta"]),
        entry["masked_diffs"],
        -(entry["first_diff"] if entry["first_diff"] is not None else entry["orig_len"]),
    )


def _genome_key(genome: dict[str, str], axes: tuple[Axis, ...]) -> tuple[str, ...]:
    return tuple(genome[ax.name] for ax in axes)


def _random_genome(axes: tuple[Axis, ...], rng: random.Random) -> dict[str, str]:
    return {ax.name: rng.choice(ax.choices) for ax in axes}


def _mutate(genome: dict[str, str], axes: tuple[Axis, ...], k: int, rng: random.Random) -> dict[str, str]:
    out = dict(genome)
    mutable = [ax for ax in axes if len(ax.choices) > 1]
    if not mutable:
        return out
    chosen = rng.sample(mutable, min(k, len(mutable)))
    for ax in chosen:
        alts = [c for c in ax.choices if c != out[ax.name]]
        out[ax.name] = rng.choice(alts)
    return out


def _crossover(a: dict[str, str], b: dict[str, str], axes: tuple[Axis, ...], rng: random.Random) -> dict[str, str]:
    out = {ax.name: (a[ax.name] if rng.random() < 0.5 else b[ax.name]) for ax in axes}
    if rng.random() < 0.5:
        out = _mutate(out, axes, 1, rng)
    return out


def _one_axis_neighbors(base: dict[str, str], axes: tuple[Axis, ...]) -> list[dict[str, str]]:
    out = []
    for ax in axes:
        for ch in ax.choices:
            if ch != base[ax.name]:
                g = dict(base)
                g[ax.name] = ch
                out.append(g)
    return out


def _two_axis_samples(base: dict[str, str], axes: tuple[Axis, ...], rng: random.Random, limit: int) -> list[dict[str, str]]:
    pairs = []
    mutable = [ax for ax in axes if len(ax.choices) > 1]
    for a1, a2 in itertools.combinations(mutable, 2):
        for c1 in a1.choices:
            if c1 == base[a1.name]:
                continue
            for c2 in a2.choices:
                if c2 == base[a2.name]:
                    continue
                pairs.append((a1.name, c1, a2.name, c2))
    rng.shuffle(pairs)
    out = []
    for n1, c1, n2, c2 in pairs[:limit]:
        g = dict(base)
        g[n1] = c1
        g[n2] = c2
        out.append(g)
    return out


def _update_beam(beam: list[dict], new_entries: list[dict], beam_size: int, score_mode: str = "raw") -> list[dict]:
    merged = sorted(beam + new_entries, key=lambda e: _score_tuple(e, score_mode))
    kept: list[dict] = []
    sig_counts: dict[tuple, int] = {}
    seen_genomes: set[tuple] = set()
    best_exact_size: dict | None = None
    for e in merged:
        if e.get("error"):
            continue
        if e["len_delta"] == 0 and best_exact_size is None:
            best_exact_size = e
        gk = tuple(sorted(e["genome"].items()))
        if gk in seen_genomes:
            continue
        if score_mode != "raw":
            sig = (e.get("struct_diffs"), e["comp_len"], e["masked_diffs"], e["first_diff"])
        else:
            sig = (e["comp_len"], e["masked_diffs"], e["first_diff"])
        if sig_counts.get(sig, 0) >= 2:
            continue
        seen_genomes.add(gk)
        sig_counts[sig] = sig_counts.get(sig, 0) + 1
        kept.append(e)
        if len(kept) >= beam_size:
            break
    if best_exact_size is not None and best_exact_size not in kept:
        kept.append(best_exact_size)
    return kept


def _save_state(out_dir: Path, state: dict) -> None:
    tmp = out_dir / "state.json.tmp"
    tmp.write_text(json.dumps(state, indent=2), encoding="utf-8")
    tmp.replace(out_dir / "state.json")


def _load_manifest_entry(source_name: str) -> tuple[str, dict]:
    target, entries = tm.load_wip_manifest(MANIFEST_PATH)
    for e in entries:
        if e.get("source") == source_name:
            return target, e
    raise KeyError(f"Manifest entry not found for {source_name!r} in {MANIFEST_PATH}")


def _resolve_profile(selector: str) -> TargetProfile:
    if selector in PROFILES:
        return PROFILES[selector]
    low = selector.lower()
    matches = [p for p in PROFILES.values() if low in p.key.lower() or low in p.manifest_source.lower()]
    if len(matches) == 1:
        return matches[0]
    if not matches:
        raise SystemExit(f"Unknown target {selector!r}. Use --list to see available profiles.")
    raise SystemExit(f"Ambiguous target {selector!r}: {', '.join(m.key for m in matches)}")


def _list_profiles() -> int:
    _, entries = tm.load_wip_manifest(MANIFEST_PATH)
    by_src = {e["source"]: e for e in entries}
    print(f"{'Key':14s} {'Base':>5s} {'Axes':>4s} {'Space':>12s}  {'PCH Header':22s}  Description")
    for p in PROFILES.values():
        e = by_src.get(p.manifest_source, {})
        base = str(e.get("baseline_diffs", "?"))
        print(f"{p.key:14s} {base:>5s} {len(p.axes):>4d} {p.space_size():>12,}  {str(p.pch_stop or '-'):22s}  {p.description}")
    return 0


def _exhaustive_genomes(axes: tuple[Axis, ...]) -> list[dict[str, str]]:
    names = [ax.name for ax in axes]
    return [dict(zip(names, combo)) for combo in itertools.product(*(ax.choices for ax in axes))]


def run_search(args: argparse.Namespace) -> int:
    template_mode = args.template is not None
    if template_mode:
        tpl_path: Path = args.template
        if not tpl_path.is_file():
            raise SystemExit(f"Template file not found: {tpl_path}")
        raw_tpl = tpl_path.read_text(encoding="utf-8", errors="replace")
        axes, render_fn, clean_tpl = _parse_template_axes(raw_tpl)
        target_name = args.dll_target or "RendOGL"
        va_arg = tm._parse_hex_int(args.va) if args.va is not None else None
        end_va_arg = tm._parse_hex_int(args.end_va) if args.end_va is not None else None
        spec = tm.resolve_target(target_name, va=va_arg, end_va=end_va_arg, func=args.func)
        va = spec.va
        end_va = spec.end_va
        base_src = clean_tpl
        source_label = str(tpl_path.name)
        auto_pch = _detect_template_pch(clean_tpl)
        profile = TargetProfile(
            key=f"{target_name}_{tpl_path.stem}",
            manifest_source=source_label,
            pch_stop=auto_pch,
            description=f"template {tpl_path}",
            axes=axes,
            render_fn=render_fn,
        )
        flags = (
            args.flags.split()
            if args.flags
            else _default_flags_for_target(target_name, va, args.func or args.symbol)
        )
        if args.include_dir:
            include_dirs = list(args.include_dir)
        elif target_name.lower() in ("rendogl", "rendd3d8", "shinemap_v50", "shinemap_v51"):
            include_dirs = [DECOMP_ROOT / "include"]
        else:
            include_dirs = []
        symbol = args.symbol or spec.symbol_hint
        entry = {"source": source_label}
    else:
        profile = _resolve_profile(args.target)
        target_name, entry = _load_manifest_entry(profile.manifest_source)
        wip_path = WIP_DIR / entry["source"]
        base_src = wip_path.read_text(encoding="utf-8", errors="replace")
        va = tm._parse_hex_int(entry["va"])
        end_va = tm._parse_hex_int(args.end_va if args.end_va is not None else entry["end_va"])
        spec = tm.resolve_target(target_name, va=va, end_va=end_va)
        flags = args.flags.split() if args.flags else list(entry.get("flags", tm.DEFAULT_FLAGS))
        include_dirs = (
            list(args.include_dir)
            if args.include_dir
            else [WIP_DIR / d for d in entry.get("include_dirs", [])]
        )
        symbol = args.symbol or entry.get("symbol")

    pch_stop = None if args.no_pch else (args.pch_stop if args.pch_stop is not None else profile.pch_stop)
    expected_prefix = _pch_prefix(base_src, pch_stop) if pch_stop else None
    resolved_runner = tm.resolve_runner(args.runner)

    jobs = max(1, args.jobs)
    if args.smoke:
        pop_size = 32
    elif args.pop_size > 0:
        pop_size = args.pop_size
    elif resolved_runner == "wibo" and pch_stop:
        pop_size = max(64, jobs * tm.WIBO_MAX_PCH_BATCH)
    else:
        pop_size = max(64, jobs * 12)
    exhaustive_auto = (
        args.mode == "exhaustive"
        or (args.mode == "hybrid" and profile.space_size() <= max(pop_size, 512))
    )
    max_gens = 2 if (args.smoke and args.max_gens == 0) else args.max_gens
    if args.batch_size > 0:
        batch_size = args.batch_size
    elif resolved_runner == "wibo" and pch_stop:
        batch_size = min(tm.WIBO_MAX_PCH_BATCH, max(4, math.ceil(pop_size / jobs)))
    else:
        batch_size = max(4, min(24, math.ceil(pop_size / jobs)))
    beam_size = max(2, args.beam_size)

    out_dir: Path = args.out_dir or (DECOMP_ROOT / "build" / "auto_search" / profile.key)
    out_dir.mkdir(parents=True, exist_ok=True)
    state_path = out_dir / "state.json"
    imp_path = out_dir / "improvements.jsonl"

    rng = random.Random(args.seed)
    default_genome = profile.default_genome()

    seen_hashes: set[str] = set()
    beam: list[dict] = []
    best: dict | None = None
    best_src: str | None = None
    total_evals = 0
    gen = 0

    if args.resume and state_path.is_file():
        saved = json.loads(state_path.read_text(encoding="utf-8"))
        seen_hashes = set(saved.get("seen_hashes", []))
        beam = saved.get("beam", [])
        best = saved.get("best")
        total_evals = int(saved.get("total_evals", 0))
        gen = int(saved.get("gen", 0))
        print(f"Resumed {profile.key} at gen={gen}, evals={total_evals}, seen={len(seen_hashes)}")
        if best is not None:
            print(f"  Current best: {best['comp_len']}/{best['orig_len']} ({best['len_delta']:+d}) {best['masked_diffs']} diffs @+{best['first_diff']:#x}")

    score_mode = args.score_mode
    sm_banner = f" score_mode={score_mode}" if score_mode != "raw" else ""
    print(
        f"auto_search: target={profile.key} ({entry['source']}) "
        f"va=0x{va:x}..0x{end_va:x} ({spec.orig_len} B) "
        f"mode={args.mode}{sm_banner} runner={resolved_runner} jobs={jobs} pop={pop_size} batch={batch_size} "
        f"pch={pch_stop or 'off'} space={profile.space_size():,} out={out_dir}"
    )

    stop_requested = False

    def _on_sigint(_sig, _frame):
        nonlocal stop_requested
        stop_requested = True

    old_handler = signal.signal(signal.SIGINT, _on_sigint)
    t_start = time.monotonic()

    # Warm Wine once at startup (no-op under wibo)
    if resolved_runner == "wine":
        tm._warm_wine(tm._runner_env(resolved_runner), False, resolved_runner)
    pch_cache_ctx = (
        tempfile.TemporaryDirectory(prefix=f"auto-pch-{profile.key}-")
        if pch_stop
        else None
    )
    pch_cache_dir = Path(pch_cache_ctx.name) if pch_cache_ctx is not None else None

    def render_checked(genome: dict[str, str]) -> str:
        src = profile.render_fn(base_src, genome)
        if expected_prefix is not None and not src.startswith(expected_prefix):
            raise ValueError(f'PCH soundness violation: genome {genome} modified prefix before "{pch_stop}"')
        return src

    def eval_wave(genomes: list[dict[str, str]]) -> tuple[list[dict], int, float]:
        nonlocal total_evals
        variants: list[tuple[str, str]] = []
        lbl_to_genome: dict[str, dict[str, str]] = {}
        lbl_to_src: dict[str, str] = {}
        for idx, g in enumerate(genomes):
            src = render_checked(g)
            h = _src_hash(src)
            if h in seen_hashes:
                continue
            seen_hashes.add(h)
            lbl = f"g{gen}_{idx}_{h}"
            variants.append((lbl, src))
            lbl_to_genome[lbl] = g
            lbl_to_src[lbl] = src
        if not variants:
            return [], 0, 0.0

        tw0 = time.monotonic()
        results = tm.eval_variants(
            variants,
            spec,
            symbol=symbol,
            compiler=args.compiler,
            flags=flags,
            include_dirs=include_dirs,
            jobs=jobs,
            batch_size=batch_size,
            no_warm=True,
            pch_stop=pch_stop,
            pch_cache_dir=pch_cache_dir,
            runner=resolved_runner,
            score_mode=score_mode,
        )
        dt = time.monotonic() - tw0
        total_evals += len(results)

        entries_out: list[dict] = []
        errs = 0
        for r in results:
            if r.error and r.symbol is None:
                errs += 1
            rec = {
                "label": r.label,
                "genome": lbl_to_genome[r.label],
                "exact": r.exact,
                "orig_len": r.orig_len,
                "comp_len": r.comp_len,
                "len_delta": r.len_delta,
                "masked_diffs": r.masked_diffs,
                "first_diff": r.first_diff,
                "pct": round(r.pct, 2),
                "error": r.error,
                "src": lbl_to_src[r.label],
            }
            if score_mode != "raw":
                rec["struct_diffs"] = r.struct_diffs
                rec["struct_pct"] = round(r.struct_pct, 2) if r.struct_pct is not None else None
                rec["struct_first_diff"] = r.struct_first_diff
                rec["struct_hunks"] = r.struct_hunks
            entries_out.append(rec)
        return entries_out, errs, dt

    def record_if_best(entries_out: list[dict]) -> bool:
        nonlocal best, best_src
        found_exact = False
        for rec in entries_out:
            if rec.get("error"):
                continue
            if best is None or _score_tuple(rec, score_mode) < _score_tuple(best, score_mode):
                src_text = rec["src"]
                best_src = src_text
                best = {k: v for k, v in rec.items() if k != "src"}
                diff_map = _genome_diff(best["genome"], default_genome)
                if best["exact"]:
                    fname = "EXACT_0diffs.cpp"
                elif score_mode != "raw" and best.get("struct_diffs") is not None:
                    fname = f"best_s{best['struct_diffs']}_{best['masked_diffs']}diffs_{best['comp_len']}B.cpp"
                else:
                    fname = f"best_{best['masked_diffs']}diffs_{best['comp_len']}B.cpp"
                save_path = out_dir / fname
                save_path.write_text(src_text, encoding="utf-8")
                tag = "*** EXACT MATCH (0 DIFFS!) ***" if best["exact"] else "*** NEW BEST ***"
                fd_s = f"+0x{best['first_diff']:x}" if best["first_diff"] is not None else "none"
                struct_s = (
                    f" struct={best['struct_diffs']} ({best['struct_pct']:.1f}%)"
                    if score_mode != "raw" and best.get("struct_diffs") is not None
                    else ""
                )
                print(
                    f"{tag} {best['comp_len']}/{best['orig_len']} ({best['len_delta']:+d}) "
                    f"{best['masked_diffs']} diffs ({best['pct']:.1f}%){struct_s} first={fd_s} "
                    f"changes={diff_map} -> {save_path}"
                )
                imp_rec = dict(best)
                imp_rec["changes"] = diff_map
                imp_rec["saved"] = str(save_path)
                imp_rec["evals"] = total_evals
                imp_rec["gen"] = gen
                with imp_path.open("a", encoding="utf-8") as fh:
                    fh.write(json.dumps(imp_rec) + "\n")
                if best["exact"]:
                    found_exact = True
        return found_exact

    def persist() -> None:
        clean_beam = [{k: v for k, v in b.items() if k != "src"} for b in beam]
        _save_state(
            out_dir,
            {
                "profile": profile.key,
                "source": entry["source"],
                "gen": gen,
                "total_evals": total_evals,
                "seen_hashes": sorted(seen_hashes),
                "best": best,
                "beam": clean_beam,
            },
        )

    def make_wave_genomes() -> list[dict[str, str]]:
        cands: list[dict[str, str]] = []
        if gen == 1 and exhaustive_auto:
            return _exhaustive_genomes(profile.axes)
        if gen == 1 and args.mode in ("hybrid", "grid"):
            cands.append(default_genome)
            cands.extend(_one_axis_neighbors(default_genome, profile.axes))
            rem = max(0, pop_size - len(cands))
            if rem > 0:
                cands.extend(_two_axis_samples(default_genome, profile.axes, rng, rem))
            return cands

        if args.mode == "grid":
            # Random unseen samples across full space
            attempts = 0
            while len(cands) < pop_size and attempts < pop_size * 20:
                attempts += 1
                cands.append(_random_genome(profile.axes, rng))
            return cands

        # Evolutionary wave seeded from current beam
        parents = [b["genome"] for b in beam] if beam else [default_genome]
        attempts = 0
        local_seen: set[tuple[str, ...]] = set()
        while len(cands) < pop_size and attempts < pop_size * 15:
            attempts += 1
            r = rng.random()
            if r < 0.45:
                g = _mutate(rng.choice(parents), profile.axes, 1, rng)
            elif r < 0.75:
                g = _mutate(rng.choice(parents), profile.axes, 2, rng)
            elif r < 0.90 and len(parents) >= 2:
                p1, p2 = rng.sample(parents, 2)
                g = _crossover(p1, p2, profile.axes, rng)
            else:
                g = _random_genome(profile.axes, rng)
            gk = _genome_key(g, profile.axes)
            if gk not in local_seen:
                local_seen.add(gk)
                cands.append(g)
        return cands

    # If resuming with no beam yet or fresh evolve mode, evaluate default genome first
    try:
        if best is None and args.mode == "evolve":
            gen += 1
            res, errs, dt = eval_wave([default_genome])
            found = record_if_best(res)
            beam = _update_beam(beam, res, beam_size, score_mode=score_mode)
            persist()
            if found and not args.keep_going:
                return 0

        while not stop_requested:
            if max_gens > 0 and gen >= max_gens:
                break
            if args.max_evals > 0 and total_evals >= args.max_evals:
                break
            if args.max_seconds > 0 and (time.monotonic() - t_start) >= args.max_seconds:
                break

            gen += 1
            wave = make_wave_genomes()
            res, errs, dt = eval_wave(wave)
            if not res:
                print(f"[gen {gen:02d}] no unseen candidates left; stopping.")
                break
            if errs == len(res):
                first_err = next((rec["error"] for rec in res if rec.get("error")), "unknown error")
                print(f"[gen {gen:02d}] ALL {len(res)} variant(s) failed to compile! First error:\n  {first_err}", flush=True)

            found_exact = record_if_best(res)
            beam = _update_beam(beam, res, beam_size, score_mode=score_mode)
            persist()

            rate = len(res) / dt if dt > 0 else 0.0
            elapsed = _format_duration(time.monotonic() - t_start)
            if best is not None:
                fd_s = f"+0x{best['first_diff']:x}" if best["first_diff"] is not None else "none"
                struct_s = (
                    f" struct={best['struct_diffs']} ({best['struct_pct']:.1f}%)"
                    if score_mode != "raw" and best.get("struct_diffs") is not None
                    else ""
                )
                best_s = f"{best['comp_len']}/{best['orig_len']} ({best['len_delta']:+d}) {best['masked_diffs']} diffs{struct_s} @{fd_s}"
            else:
                best_s = "none"
            if not args.quiet:
                print(
                    f"[gen {gen:02d} | {total_evals:5d} evals | {rate:5.1f} var/s | {elapsed:>8s} | "
                    f"errs={errs} | best: {best_s}]",
                    flush=True,
                )

            if found_exact and not args.keep_going:
                print("Stopping after finding exact match (pass --keep-going to continue).")
                break
            if exhaustive_auto:
                break
    finally:
        signal.signal(signal.SIGINT, old_handler)
        if pch_cache_ctx is not None:
            pch_cache_ctx.cleanup()
        persist()

    print(
        f"Done: {total_evals} evals in {_format_duration(time.monotonic() - t_start)}; "
        f"state saved to {state_path}"
    )
    if best is not None:
        struct_s = (
            f", struct={best['struct_diffs']} ({best['struct_pct']:.1f}%)"
            if score_mode != "raw" and best.get("struct_diffs") is not None
            else ""
        )
        print(f"Best: {best['comp_len']}/{best['orig_len']} ({best['len_delta']:+d}), {best['masked_diffs']} diffs{struct_s}")
        if args.diff_best > 0 and not best["exact"] and best_src is not None:
            _print_diff_best(
                best_src,
                spec,
                symbol,
                args.compiler,
                flags,
                include_dirs,
                resolved_runner,
                args.diff_best,
                diff_mode=score_mode,
            )
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("target", nargs="?", help="Profile key or WIP filename substring")
    parser.add_argument("--list", action="store_true", help="List available search profiles and exit")
    parser.add_argument("--template", type=Path, default=None, help="Generic C++ template with /*@AXES...@*/ or /*@axis: a | b @*/")
    parser.add_argument("--dll-target", default="RendOGL", help="Target DLL for --template mode (default: RendOGL)")
    parser.add_argument("--va", default=None, help="Target function start VA (hex) for --template mode")
    parser.add_argument("--end-va", default=None, help="Exclusive function end VA (hex); overrides a profile's manifest boundary")
    parser.add_argument("--func", default=None, help="Target function name/VA lookup for --template mode")
    parser.add_argument("--symbol", default=None, help="Mangled symbol hint")
    parser.add_argument("--flags", default=None, help="Space-separated VC6 compiler flags override")
    parser.add_argument("--include-dir", type=Path, action="append", default=None, help="Include directory (repeatable)")
    parser.add_argument("--mode", choices=("hybrid", "grid", "evolve", "exhaustive"), default="hybrid")
    parser.add_argument(
        "--score-mode",
        choices=tm._VALID_DIFF_MODES,
        default="raw",
        help="Scoring mode: raw bytes (default), stack-normalized, or struct (stack+reg-normalized)",
    )
    parser.add_argument("-j", "--jobs", type=int, default=os.cpu_count() or 1, help="Parallel CL.EXE batches")
    parser.add_argument("--batch-size", type=int, default=0, help="Candidates per batch (0 = auto)")
    parser.add_argument("--pop-size", type=int, default=0, help="Candidates per wave (0 = auto)")
    parser.add_argument("--beam-size", type=int, default=12, help="Diverse elite beam size")
    parser.add_argument("--max-evals", type=int, default=0, help="Stop after N evaluations (0 = unlimited)")
    parser.add_argument("--max-gens", type=int, default=0, help="Stop after N waves (0 = unlimited)")
    parser.add_argument("--max-seconds", type=float, default=0.0, help="Stop after N seconds (0 = unlimited)")
    parser.add_argument("--seed", type=int, default=42)
    parser.add_argument("--compiler", default=tm.DEFAULT_COMPILER)
    parser.add_argument(
        "--runner",
        choices=("auto", "wibo", "wine"),
        default=tm.DEFAULT_RUNNER,
        help=f"Windows PE runner (default: {tm.DEFAULT_RUNNER}; auto prefers wibo if installed)",
    )
    parser.add_argument("--pch-stop", default=None, help="Override PCH stop header")
    parser.add_argument("--no-pch", action="store_true", help="Disable VC6 PCH")
    parser.add_argument("--out-dir", type=Path, default=None, help="Output/checkpoint directory")
    parser.add_argument("--resume", action="store_true", help="Resume from state.json in --out-dir")
    parser.add_argument("--keep-going", action="store_true", help="Do not stop on exact match")
    parser.add_argument("--diff-best", nargs="?", const=3, default=0, type=int, help="Show top N diff hunks for best non-exact match")
    parser.add_argument("--quiet", action="store_true", help="Suppress per-wave progress lines")
    parser.add_argument("--smoke", action="store_true", help="Quick 2-wave, 32-candidate smoke test")
    args = parser.parse_args()

    if args.list or (not args.target and not args.template):
        return _list_profiles()
    return run_search(args)


if __name__ == "__main__":
    raise SystemExit(main())
