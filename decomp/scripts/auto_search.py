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
        report = tm.format_diff_report(tm.classify_diff(o_insns, c_insns, mask), max_hunks=max_hunks)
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
# 2. AICallback_Walk_GetTargetsFild
# ---------------------------------------------------------------------------

def _render_walk(base_src: str, g: dict[str, str]) -> str:
    s = base_src

    hi = g["history_init"]
    old_hi = (
        "        int history = 8;\n"
        "        if (g_sBotWaypointGraph.clusterCount < 24) history = g_sBotWaypointGraph.clusterCount / 3;"
    )
    if hi == "ternary":
        s = must_replace(s, old_hi,
            "        int history = g_sBotWaypointGraph.clusterCount < 24 ? g_sBotWaypointGraph.clusterCount / 3 : 8;", "walk hi")
    elif hi == "if_else":
        s = must_replace(s, old_hi,
            "        int history;\n        if (g_sBotWaypointGraph.clusterCount < 24) history = g_sBotWaypointGraph.clusterCount / 3;\n        else history = 8;", "walk hi")

    ih = g["inner_hist"]
    old_ih = (
        "            if (history > 0) for (j = 0; j < history; ++j) {\n"
        "                CIdealObjective* source = (*(CIdealObjective* volatile*)&obj);\n"
        "                if (source->GetStorageDword(j) && node->cluster == (CWaypointCluster*)obj->GetStorageDword(j)) {\n"
        "                    node->landingScore -= 500;\n"
        "                    break;\n"
        "                }\n"
        "            }"
    )
    if ih == "plain_for":
        s = must_replace(s, old_ih,
            "            for (j = 0; j < history; ++j) {\n"
            "                if (obj->GetStorageDword(j) && node->cluster == (CWaypointCluster*)obj->GetStorageDword(j)) {\n"
            "                    node->landingScore -= 500;\n"
            "                    break;\n"
            "                }\n"
            "            }", "walk inner_hist")
    elif ih == "cached_prev":
        s = must_replace(s, old_ih,
            "            for (j = 0; j < history; ++j) {\n"
            "                unsigned prev = obj->GetStorageDword(j);\n"
            "                if (prev && node->cluster == (CWaypointCluster*)prev) {\n"
            "                    node->landingScore -= 500;\n"
            "                    break;\n"
            "                }\n"
            "            }", "walk inner_hist")
    elif ih == "plain_obj_no_vol":
        s = must_replace(s, old_ih,
            "            if (history > 0) for (j = 0; j < history; ++j) {\n"
            "                if (obj->GetStorageDword(j) && node->cluster == (CWaypointCluster*)obj->GetStorageDword(j)) {\n"
            "                    node->landingScore -= 500;\n"
            "                    break;\n"
            "                }\n"
            "            }", "walk inner_hist")

    old_tail = (
        "        CWaypointNode* best = nodes[n];\n"
        "        float dest[3];\n"
        "        COPY3(dest, best->origin);\n"
        "        obj->point[0] = dest[0];\n"
        "        obj->point[1] = dest[1];\n"
        "        obj->moveTo = 2;\n"
        "        obj->point[2] = dest[2];\n"
        "        obj->waypoint = best;\n"
        "        for (n = *(volatile int*)&history - 1; n > 0; --n)\n"
        "            obj->SetStorageDword(n, obj->GetStorageDword(n-1));\n"
        "        obj->SetStorageDword(0, (unsigned)best->cluster);"
    )

    co = g["copy_order"]
    if co == "direct_no_dest":
        copy_lines = []
        src_arr = "best->origin"
    else:
        copy_lines = ["        float dest[3];"] + [
            f"        dest[{i}] = best->origin[{i}];" for i in [int(c) for c in co]
        ]
        src_arr = "dest"

    store_map = {
        "0": f"        obj->point[0] = {src_arr}[0];",
        "1": f"        obj->point[1] = {src_arr}[1];",
        "2": f"        obj->point[2] = {src_arr}[2];",
        "m": "        obj->moveTo = 2;",
        "w": "        obj->waypoint = best;",
    }
    store_lines = [store_map[ch] for ch in g["store_order"]]

    h_expr = "*(volatile int*)&history" if g["history_mode"] == "baseline_vol" else "history"
    lv = "n" if g["n_scope"] == "reuse_n" else "int hi"
    ln = "n" if g["n_scope"] == "reuse_n" else "hi"
    tl = g["tail_loop"]
    if tl == "for_h_minus_1":
        loop_lines = [
            f"        for ({lv} = {h_expr} - 1; {ln} > 0; --{ln})",
            f"            obj->SetStorageDword({ln}, obj->GetStorageDword({ln}-1));",
        ]
    elif tl == "while_predec":
        # CZ_DISC clue: back-edge jumps straight to `dec ecx; test ecx, ecx; jle`
        loop_lines = [
            f"        {lv} = {h_expr};",
            f"        while (--{ln} > 0)",
            f"            obj->SetStorageDword({ln}, obj->GetStorageDword({ln}-1));",
        ]
    elif tl == "for_predec":
        loop_lines = [
            f"        for ({lv} = {h_expr}; --{ln} > 0; )",
            f"            obj->SetStorageDword({ln}, obj->GetStorageDword({ln}-1));",
        ]
    elif tl == "while_h_gt_0":
        loop_lines = [
            f"        {lv} = {h_expr} - 1;",
            f"        while ({ln} > 0) {{",
            f"            obj->SetStorageDword({ln}, obj->GetStorageDword({ln}-1));",
            f"            --{ln};",
            "        }",
        ]
    elif tl == "for_split_prev":
        loop_lines = [
            f"        for ({lv} = {h_expr} - 1; {ln} > 0; --{ln}) {{",
            f"            unsigned prev = obj->GetStorageDword({ln}-1);",
            f"            obj->SetStorageDword({ln}, prev);",
            "        }",
        ]
    else:  # dowhile_guard
        loop_lines = [
            f"        {lv} = {h_expr} - 1;",
            f"        if ({ln} > 0) do {{",
            f"            obj->SetStorageDword({ln}, obj->GetStorageDword({ln}-1));",
            f"            --{ln};",
            f"        }} while ({ln} > 0);",
        ]

    new_tail = "\n".join(
        ["        CWaypointNode* best = nodes[n];"]
        + copy_lines
        + store_lines
        + loop_lines
        + ["        obj->SetStorageDword(0, (unsigned)best->cluster);"]
    )
    s = must_replace(s, old_tail, new_tail, "walk tail")
    s = insert_inline_depth(s, g["inline_depth"], 'extern "C" {\nvoid AICallback_Walk_GetTargetsFild')
    return s


# ---------------------------------------------------------------------------
# 3. CIdealWorld::FindBotPathToTargetList
# ---------------------------------------------------------------------------

def _render_target_list(base_src: str, g: dict[str, str]) -> str:
    s = base_src
    old_bfs = (
        "            int current = 0, added = 0, depth = 0;\n"
        "            targets[0]->searchGeneration = generation;\n"
        "            frontier[0][0] = targets[0];\n"
        "            targets[0]->hops = 0;\n"
        "            int next = 1, n = 1;\n"
        "            for (; depth < 10; ++depth) {\n"
        "                for (int p = 0; p < n; ++p) {\n"
        "                    int idx = *(volatile int*)&current * 300 + p;\n"
        "                    CWaypointNode* node = (&frontier[0][0])[idx];\n"
        "                    for (int j = 0; j < node->neighborCount; ++j) {\n"
        "                        CWaypointNode* other = node->neighbors[j];\n"
        "                        if (other->searchGeneration == g_nWaypoint_search_gen) continue;\n"
        "                        other->hops = depth + 1;\n"
        "                        frontier[next][added++] = other;\n"
        "                        other->searchGeneration = g_nWaypoint_search_gen;\n"
        "                    }\n"
        "                }\n"
        "                n = added;\n"
        "                added = 0;\n"
        "                if (!next) { next = 1; current = 0; }\n"
        "                else { next = 0; current = 1; }\n"
        "                if (!n) break;\n"
        "            }"
    )

    helper = ""
    ff = g["frontier_form"]
    if ff == "baseline_vol":
        node_code = (
            "                    int idx = *(volatile int*)&current * 300 + p;\n"
            "                    CWaypointNode* node = (&frontier[0][0])[idx];"
        )
    elif ff == "plain_2d":
        node_code = "                    CWaypointNode* node = frontier[current][p];"
    elif ff == "flat_1d":
        node_code = "                    CWaypointNode* node = (&frontier[0][0])[current * 300 + p];"
    elif ff == "row_ptr":
        node_code = (
            "                    CWaypointNode** row = frontier[current];\n"
            "                    CWaypointNode* node = row[p];"
        )
    elif ff == "struct_row":
        helper = "struct FrontierRow { CWaypointNode* items[300]; };\n"
        node_code = "                    CWaypointNode* node = ((FrontierRow*)frontier)[current].items[p];"
    elif ff == "inline_at":
        helper = "static inline CWaypointNode* FrontierAt(CWaypointNode* f[2][300], int c, int p) { return f[c][p]; }\n"
        node_code = "                    CWaypointNode* node = FrontierAt(frontier, current, p);"
    else:  # ptr_arith
        node_code = "                    CWaypointNode* node = *(frontier[current] + p);"

    gen_sym = "g_nWaypoint_search_gen" if g["gen_var"] == "global_gen" else "generation"
    jl = g["j_loop"]
    if jl == "direct_cnt":
        j_code = (
            "                    for (int j = 0; j < node->neighborCount; ++j) {\n"
            "                        CWaypointNode* other = node->neighbors[j];\n"
            f"                        if (other->searchGeneration == {gen_sym}) continue;\n"
            "                        other->hops = depth + 1;\n"
            "                        frontier[next][added++] = other;\n"
            f"                        other->searchGeneration = {gen_sym};\n"
            "                    }"
        )
    elif jl == "cached_cnt":
        j_code = (
            "                    int nc = node->neighborCount;\n"
            "                    for (int j = 0; j < nc; ++j) {\n"
            "                        CWaypointNode* other = node->neighbors[j];\n"
            f"                        if (other->searchGeneration == {gen_sym}) continue;\n"
            "                        other->hops = depth + 1;\n"
            "                        frontier[next][added++] = other;\n"
            f"                        other->searchGeneration = {gen_sym};\n"
            "                    }"
        )
    elif jl == "while_j":
        j_code = (
            "                    int j = 0;\n"
            "                    while (j < node->neighborCount) {\n"
            "                        CWaypointNode* other = node->neighbors[j++];\n"
            f"                        if (other->searchGeneration == {gen_sym}) continue;\n"
            "                        other->hops = depth + 1;\n"
            "                        frontier[next][added++] = other;\n"
            f"                        other->searchGeneration = {gen_sym};\n"
            "                    }"
        )
    else:
        j_code = (
            "                    for (int j = 0; j < node->neighborCount; ++j) {\n"
            f"                        if (node->neighbors[j]->searchGeneration == {gen_sym}) continue;\n"
            "                        node->neighbors[j]->hops = depth + 1;\n"
            "                        frontier[next][added++] = node->neighbors[j];\n"
            f"                        node->neighbors[j]->searchGeneration = {gen_sym};\n"
            "                    }"
        )

    pl = g["p_loop"]
    outer_p_decl = ""
    if pl == "for_int_pre":
        p_head, p_tail = "                for (int p = 0; p < n; ++p) {", "                }"
    elif pl == "for_int_post":
        p_head, p_tail = "                for (int p = 0; p < n; p++) {", "                }"
    elif pl == "outer_p":
        outer_p_decl = "            int p;\n"
        p_head, p_tail = "                for (p = 0; p < n; ++p) {", "                }"
    elif pl == "while_p":
        p_head, p_tail = "                int p = 0;\n                while (p < n) {", "                    ++p;\n                }"
    else:
        p_head, p_tail = "                for (int p = 0; n > p; ++p) {", "                }"

    sw = g["swap_style"]
    if sw == "if_not_next":
        swap_code = (
            "                if (!next) { next = 1; current = 0; }\n"
            "                else { next = 0; current = 1; }"
        )
    elif sw == "xor_toggle":
        swap_code = "                current ^= 1; next ^= 1;"
    else:
        swap_code = "                int tmp = current; current = next; next = tmp;"

    do = g["decl_order"]
    if do == "cur_add_dep":
        decls = (
            "            int current = 0, added = 0, depth = 0;\n"
            "            targets[0]->searchGeneration = generation;\n"
            "            frontier[0][0] = targets[0];\n"
            "            targets[0]->hops = 0;\n"
            "            int next = 1, n = 1;\n"
        )
    elif do == "dep_cur_add":
        decls = (
            "            int depth = 0, current = 0, added = 0;\n"
            "            targets[0]->searchGeneration = generation;\n"
            "            frontier[0][0] = targets[0];\n"
            "            targets[0]->hops = 0;\n"
            "            int n = 1, next = 1;\n"
        )
    else:
        decls = (
            "            int n = 1, current = 0, next = 1, added = 0, depth = 0;\n"
            "            targets[0]->searchGeneration = generation;\n"
            "            frontier[0][0] = targets[0];\n"
            "            targets[0]->hops = 0;\n"
        )

    new_bfs = (
        decls
        + outer_p_decl
        + "            for (; depth < 10; ++depth) {\n"
        + f"{p_head}\n{node_code}\n{j_code}\n{p_tail}\n"
        + "                n = added;\n"
        + "                added = 0;\n"
        + f"{swap_code}\n"
        + "                if (!n) break;\n"
        + "            }"
    )
    s = must_replace(s, old_bfs, new_bfs, "target_list bfs")
    anchor = "bool CIdealWorld::FindBotPathToTargetList("
    if helper:
        s = must_replace(s, anchor, helper + anchor, "target_list helper")
    s = insert_inline_depth(s, g["inline_depth"], anchor)
    return s


# ---------------------------------------------------------------------------
# 4. ServerExtractMapNameAndIntermissionSpawn
# ---------------------------------------------------------------------------

def _render_map_extract(base_src: str, g: dict[str, str]) -> str:
    s = base_src
    if g["release_style"] == "forceinline":
        s = must_replace(s, "static inline void ReleaseMapEntity(", "static __forceinline void ReleaseMapEntity(", "release")

    cz = '    memset(counts, 0, sizeof(counts));' if g["counts_zero"] == "memset" else '    counts[0] = counts[1] = counts[2] = counts[3] = 0;'
    io = g["init_order"]
    old_init = (
        "    CEntity* spawns[4][8];\n"
        "    int counts[4];\n"
        "    int total = 0;\n"
        "    mapName[0] = 0;\n"
        "    memset(spawns, 0, sizeof(spawns));\n"
        "    char* volatile text = g_worldBsp->entityText;\n"
        "    int types = 0;\n"
        "    memset(counts, 0, sizeof(counts));\n"
        "    int found = 0;\n"
        "    g_allowMapCvarOverrides = 0;\n"
        "    CSObjectParser parser;\n"
        "    CEntity* entity;"
    )

    vol_text = g["loop_driver"] == "baseline_rme"
    text_decl = "    char* volatile text = g_worldBsp->entityText;" if vol_text else "    char* text = g_worldBsp->entityText;"
    ent_decl = "    CEntity* entity;\n" if g["entity_scope"] == "outer" else ""
    ent_in = "" if g["entity_scope"] == "outer" else "        CEntity* "

    if io == "baseline":
        new_init = "\n".join([
            "    CEntity* spawns[4][8];",
            "    int counts[4];",
            "    int total = 0;",
            "    mapName[0] = 0;",
            "    memset(spawns, 0, sizeof(spawns));",
            text_decl,
            "    int types = 0;",
            cz,
            "    int found = 0;",
            "    g_allowMapCvarOverrides = 0;",
            "    CSObjectParser parser;",
        ]) + "\n" + ent_decl
    elif io == "spawns_counts_text":
        new_init = "\n".join([
            "    CEntity* spawns[4][8];",
            "    int counts[4];",
            "    int total = 0;",
            "    mapName[0] = 0;",
            "    memset(spawns, 0, sizeof(spawns));",
            cz,
            text_decl,
            "    int types = 0;",
            "    int found = 0;",
            "    g_allowMapCvarOverrides = 0;",
            "    CSObjectParser parser;",
        ]) + "\n" + ent_decl
    elif io == "text_first":
        new_init = "\n".join([
            "    CEntity* spawns[4][8];",
            "    int counts[4];",
            text_decl,
            "    int total = 0;",
            "    int types = 0;",
            "    int found = 0;",
            "    mapName[0] = 0;",
            "    memset(spawns, 0, sizeof(spawns));",
            cz,
            "    g_allowMapCvarOverrides = 0;",
            "    CSObjectParser parser;",
        ]) + "\n" + ent_decl
    elif io == "counts_before_text":
        new_init = "\n".join([
            "    CEntity* spawns[4][8];",
            "    int counts[4];",
            "    mapName[0] = 0;",
            "    memset(spawns, 0, sizeof(spawns));",
            cz,
            "    int total = 0, types = 0, found = 0;",
            text_decl,
            "    g_allowMapCvarOverrides = 0;",
            "    CSObjectParser parser;",
        ]) + "\n" + ent_decl
    elif io == "allow_before_text":
        new_init = "\n".join([
            "    CEntity* spawns[4][8];",
            "    int counts[4];",
            "    int total = 0;",
            "    mapName[0] = 0;",
            "    memset(spawns, 0, sizeof(spawns));",
            cz,
            "    int types = 0, found = 0;",
            "    g_allowMapCvarOverrides = 0;",
            text_decl,
            "    CSObjectParser parser;",
        ]) + "\n" + ent_decl
    else:  # found_after_counts
        new_init = "\n".join([
            "    CEntity* spawns[4][8];",
            "    int counts[4];",
            "    int total = 0;",
            "    mapName[0] = 0;",
            "    memset(spawns, 0, sizeof(spawns));",
            "    int types = 0;",
            cz,
            text_decl,
            "    int found = 0;",
            "    g_allowMapCvarOverrides = 0;",
            "    CSObjectParser parser;",
        ]) + "\n" + ent_decl

    s = must_replace(s, old_init, new_init, "map_extract init")

    ld = g["loop_driver"]
    if ld == "baseline_rme":
        if g["entity_scope"] == "inner":
            # ReadMapEntity binds CEntity*& so keep outer decl if baseline_rme
            s = must_replace(s, "    CSObjectParser parser;\n", "    CSObjectParser parser;\n    CEntity* entity;\n", "rme ent")
    elif ld == "while_1_break":
        s = must_replace(
            s,
            "    while (ReadMapEntity(parser, text, entity)) {",
            "    while (1) {\n        if (!text) break;\n"
            f"        {ent_in.strip() + ' ' if ent_in else ''}entity = ServerAllocateGenericIndexedObject();\n"
            "        parser.Reset();\n        text = parser.Parse(text);\n        entity->ApplyMapKeyValuePairs(&parser);",
            "while_1_break",
        )
    elif ld == "while_text":
        s = must_replace(
            s,
            "    while (ReadMapEntity(parser, text, entity)) {",
            "    while (text) {\n"
            f"        {ent_in.strip() + ' ' if ent_in else ''}entity = ServerAllocateGenericIndexedObject();\n"
            "        parser.Reset();\n        text = parser.Parse(text);\n        entity->ApplyMapKeyValuePairs(&parser);",
            "while_text",
        )
    elif ld == "for_text":
        s = must_replace(
            s,
            "    while (ReadMapEntity(parser, text, entity)) {",
            "    for (; text; ) {\n"
            f"        {ent_in.strip() + ' ' if ent_in else ''}entity = ServerAllocateGenericIndexedObject();\n"
            "        parser.Reset();\n        text = parser.Parse(text);\n        entity->ApplyMapKeyValuePairs(&parser);",
            "for_text",
        )
    elif ld == "rme_plain_ref":
        s = must_replace(s, "char* volatile& text, CEntity*& entity", "char*& text, CEntity*& entity", "rme_plain_ref")
        if g["entity_scope"] == "inner":
            s = must_replace(s, "    CSObjectParser parser;\n", "    CSObjectParser parser;\n    CEntity* entity;\n", "rme ent2")

    if g["cls_cache"] == "local_cls":
        old_if = '        if (entity->className && !_stricmp(entity->className, "worldspawn")) {'
        new_if = (
            '        const char* cls = entity->className;\n'
            '        if (cls && !_stricmp(cls, "worldspawn")) {'
        )
        s = must_replace(s, old_if, new_if, "cls_cache")
        s = s.replace("entity->className", "cls")

    s = insert_inline_depth(s, g["inline_depth"], "void ServerExtractMapNameAndIntermissionSpawn(")
    return s


# ---------------------------------------------------------------------------
# 5. CIdealWorld::AdvanceBotWaypointIndex
# ---------------------------------------------------------------------------

def _render_advance(base_src: str, g: dict[str, str]) -> str:
    s = base_src

    if g["overlap_inline"] == "static_inline":
        s = must_replace(s, "static __forceinline bool OverlapMover(", "static inline bool OverlapMover(", "overlap_inline")

    ap = g["add_points"]
    old_ap = (
        "static inline void AddPoints(float* out, float* a, float* b) {\n"
        "    float t = b[0]; out[0] = t + a[0]; out[1] = a[1]+b[1]; out[2] = a[2]+b[2];\n"
        "}"
    )
    if ap == "plain_ab":
        s = must_replace(s, old_ap,
            "static inline void AddPoints(float* out, float* a, float* b) {\n    out[0] = a[0]+b[0]; out[1] = a[1]+b[1]; out[2] = a[2]+b[2];\n}", "ap")
    elif ap == "t_a0":
        s = must_replace(s, old_ap,
            "static inline void AddPoints(float* out, float* a, float* b) {\n    float t = a[0]; out[0] = t + b[0]; out[1] = a[1]+b[1]; out[2] = a[2]+b[2];\n}", "ap")
    elif ap == "plain_ba":
        s = must_replace(s, old_ap,
            "static inline void AddPoints(float* out, float* a, float* b) {\n    out[0] = b[0]+a[0]; out[1] = b[1]+a[1]; out[2] = b[2]+a[2];\n}", "ap")

    oc = g["overlap_cd"]
    old_oc = "    AddPoints(c, mover->mins, mover->origin); AddPoints(d, mover->maxs, mover->origin);"
    if oc == "orig_mins":
        s = must_replace(s, old_oc, "    AddPoints(c, mover->origin, mover->mins); AddPoints(d, mover->maxs, mover->origin);", "oc")
    elif oc == "orig_maxs":
        s = must_replace(s, old_oc, "    AddPoints(c, mover->mins, mover->origin); AddPoints(d, mover->origin, mover->maxs);", "oc")
    elif oc == "both_orig":
        s = must_replace(s, old_oc, "    AddPoints(c, mover->origin, mover->mins); AddPoints(d, mover->origin, mover->maxs);", "oc")

    old_loop = (
        "        int i = path.count - 1;\n"
        "        if (i >= 0) {\n"
        "            CWaypointTargetDescriptor* target = path.targets + i;\n"
        "            do {\n"
        "                if (target->type != 4 && target->type != 8) {\n"
        "                    if (HasBotReachedPathDescriptor(target, owner->origin, owner->velocity)) return true;\n"
        "                } else {\n"
        "                    if (target->node == predictedWaypoint) goto hitExact;\n"
        "                    int count = predictedWaypoint->neighborCount;\n"
        "                    for (int j = 0; j < count; ++j)\n"
        "                        if (predictedWaypoint->neighbors[j] == target->node) goto reached;\n"
        "                }\n"
        "                --target;\n"
        "                --i;\n"
        "            } while (i >= 0);\n"
        "            goto searchDir;"
    )

    sl = g["scan_loop"]
    use_arr = sl in ("for_arr_goto", "for_arr_break", "while_arr")
    node_ref = "path.targets[i].node" if use_arr else "target->node"
    type_ref = "path.targets[i].type" if use_arr else "target->type"
    ptr_ref = "&path.targets[i]" if use_arr else "target"

    ne = g["node_expr"]
    pre_node = ""
    if ne == "cse_direct":
        n_sym = node_ref
        eq_hit = f"{n_sym} == predictedWaypoint"
        eq_nb = f"predictedWaypoint->neighbors[j] == {n_sym}"
    elif ne == "local_tnode":
        pre_node = f"                    CWaypointNode* tnode = {node_ref};\n"
        n_sym = "tnode"
        eq_hit = "tnode == predictedWaypoint"
        eq_nb = "predictedWaypoint->neighbors[j] == tnode"
    elif ne == "outer_tnode":
        n_sym = "tnode"
        eq_hit = "tnode == predictedWaypoint"
        eq_nb = "predictedWaypoint->neighbors[j] == tnode"
        pre_node = f"                    tnode = {node_ref};\n"
    else:  # cmp_flipped
        n_sym = node_ref
        eq_hit = f"predictedWaypoint == {n_sym}"
        eq_nb = f"{n_sym} == predictedWaypoint->neighbors[j]"

    hit_stmt = "break;" if sl == "for_arr_break" else "goto hitExact;"
    if g["neighbor_cnt"] == "cached":
        nb_loop = (
            "                    int count = predictedWaypoint->neighborCount;\n"
            "                    for (int j = 0; j < count; ++j)\n"
            f"                        if ({eq_nb}) goto reached;"
        )
    else:
        nb_loop = (
            "                    for (int j = 0; j < predictedWaypoint->neighborCount; ++j)\n"
            f"                        if ({eq_nb}) goto reached;"
        )

    else_body = f"{pre_node}                    if ({eq_hit}) {hit_stmt}\n{nb_loop}"
    if g["branch_order"] == "ne_first":
        body = (
            f"                if ({type_ref} != 4 && {type_ref} != 8) {{\n"
            f"                    if (HasBotReachedPathDescriptor({ptr_ref}, owner->origin, owner->velocity)) return true;\n"
            "                } else {\n"
            f"{else_body}\n"
            "                }"
        )
    else:
        body = (
            f"                if ({type_ref} == 4 || {type_ref} == 8) {{\n"
            f"{else_body}\n"
            "                } else {\n"
            f"                    if (HasBotReachedPathDescriptor({ptr_ref}, owner->origin, owner->velocity)) return true;\n"
            "                }"
        )

    i_decl_kind = g["i_decl"]
    if i_decl_kind == "fn_top_int":
        s = must_replace(s, "    Vector3 center, origin;", "    Vector3 center, origin;\n    int i;", "adv fn_top_int")
        i_lhs = "i"
    elif i_decl_kind == "outer_if_int":
        s = must_replace(s, "    if (!predictedWaypoint) {\n        UpdateBotPredictedWaypoint();",
                         "    if (!predictedWaypoint) {\n        int i;\n        UpdateBotPredictedWaypoint();", "adv outer_if_int")
        i_lhs = "i"
    elif i_decl_kind == "reg_int":
        i_lhs = "register int i"
    else:
        i_lhs = "int i"

    outer_tnode = "        CWaypointNode* tnode;\n" if ne == "outer_tnode" else ""
    t_before = g["target_decl"] == "before_i" and not use_arr
    t_init = "target = path.targets + i;" if t_before else "CWaypointTargetDescriptor* target = path.targets + i;"
    t_pre = "        CWaypointTargetDescriptor* target;\n" if t_before else ""

    if sl in ("dowhile_t_first", "dowhile_i_first"):
        decs = "                --target;\n                --i;" if sl == "dowhile_t_first" else "                --i;\n                --target;"
        new_loop = (
            f"{outer_tnode}{t_pre}        {i_lhs} = path.count - 1;\n"
            "        if (i >= 0) {\n"
            f"            {t_init}\n"
            "            do {\n"
            f"{body}\n"
            f"{decs}\n"
            "            } while (i >= 0);\n"
            "            goto searchDir;"
        )
    elif sl == "for_dual":
        new_loop = (
            f"{outer_tnode}{t_pre}        {i_lhs} = path.count - 1;\n"
            "        if (i >= 0) {\n"
            f"            {t_init}\n"
            "            for (; i >= 0; --i, --target) {\n"
            f"{body}\n"
            "            }\n"
            "            goto searchDir;"
        )
    elif sl == "for_arr_goto":
        new_loop = (
            f"{outer_tnode}        {i_lhs} = path.count - 1;\n"
            "        if (i >= 0) {\n"
            "            for (; i >= 0; --i) {\n"
            f"{body}\n"
            "            }\n"
            "            goto searchDir;"
        )
    elif sl == "for_arr_break":
        new_loop = (
            f"{outer_tnode}        {i_lhs} = path.count - 1;\n"
            "        if (i >= 0) {\n"
            "            for (; i >= 0; --i) {\n"
            f"{body}\n"
            "            }\n"
            "            if (i < 0) goto searchDir;"
        )
    elif sl == "while_target":
        new_loop = (
            f"{outer_tnode}{t_pre}        {i_lhs} = path.count - 1;\n"
            "        if (i >= 0) {\n"
            f"            {t_init}\n"
            "            while (i >= 0) {\n"
            f"{body}\n"
            "                --i;\n"
            "                --target;\n"
            "            }\n"
            "            goto searchDir;"
        )
    else:  # while_arr
        new_loop = (
            f"{outer_tnode}        {i_lhs} = path.count - 1;\n"
            "        if (i >= 0) {\n"
            "            while (i >= 0) {\n"
            f"{body}\n"
            "                --i;\n"
            "            }\n"
            "            goto searchDir;"
        )

    s = must_replace(s, old_loop, new_loop, "advance scan loop")
    s = insert_inline_depth(s, g["inline_depth"], "bool CIdealWorld::AdvanceBotWaypointIndex()")
    return s


# ---------------------------------------------------------------------------
# 6. CServer::GameRulesUpdateMatchStateAndLimits
# ---------------------------------------------------------------------------

def _render_rules(base_src: str, g: dict[str, str]) -> str:
    s = base_src

    old_rl = (
        "inline char* RuleLocalized(NameHandle name) {\n"
        "    RuleLocalizedText* entry;\n"
        "    if (name.index < Localization::overrides.count &&\n"
        "        (entry = ((RuleLocalizedText**)Localization::overrides.data)[name.index]) != 0)\n"
        "        return entry->text;\n"
        "    return (char*)name.Text();\n"
        "}"
    )
    rs = g["rl_style"]
    if rs == "cref":
        s = must_replace(s, "inline char* RuleLocalized(NameHandle name)", "inline char* RuleLocalized(const NameHandle& name)", "rl")
    elif rs == "nested_if":
        s = must_replace(s, old_rl,
            "inline char* RuleLocalized(NameHandle name) {\n"
            "    if (name.index < Localization::overrides.count) {\n"
            "        RuleLocalizedText* entry = ((RuleLocalizedText**)Localization::overrides.data)[name.index];\n"
            "        if (entry) return entry->text;\n"
            "    }\n"
            "    return (char*)name.Text();\n"
            "}", "rl")
    elif rs == "ternary":
        s = must_replace(s, old_rl,
            "inline char* RuleLocalized(NameHandle name) {\n"
            "    RuleLocalizedText* entry = (name.index < Localization::overrides.count) ? ((RuleLocalizedText**)Localization::overrides.data)[name.index] : 0;\n"
            "    return entry ? entry->text : (char*)name.Text();\n"
            "}", "rl")
    elif rs == "else_ret":
        s = must_replace(s, old_rl,
            "inline char* RuleLocalized(NameHandle name) {\n"
            "    RuleLocalizedText* entry;\n"
            "    if (name.index < Localization::overrides.count &&\n"
            "        (entry = ((RuleLocalizedText**)Localization::overrides.data)[name.index]) != 0)\n"
            "        return entry->text;\n"
            "    else\n"
            "        return (char*)name.Text();\n"
            "}", "rl")
    elif rs == "flag_2lvl_cref":
        s = must_replace(s, old_rl,
            "static inline RuleLocalizedText* FindRuleOverride(const NameHandle& name) {\n"
            "    if (name.index >= Localization::overrides.count) return 0;\n"
            "    return ((RuleLocalizedText**)Localization::overrides.data)[name.index];\n"
            "}\n"
            "static inline char* RuleLocalized(const NameHandle& name) {\n"
            "    RuleLocalizedText* entry = FindRuleOverride(name);\n"
            "    if (entry) return entry->text;\n"
            "    return (char*)name.Text();\n"
            "}", "rl")
    elif rs == "flag_3lvl_cref":
        s = must_replace(s, old_rl,
            "static inline RuleLocalizedText* RuleOverrideAt(const NameHandle& name) {\n"
            "    return ((RuleLocalizedText**)Localization::overrides.data)[name.index];\n"
            "}\n"
            "static inline RuleLocalizedText* FindRuleOverride(const NameHandle& name) {\n"
            "    if (name.index >= Localization::overrides.count || !RuleOverrideAt(name)) return 0;\n"
            "    return RuleOverrideAt(name);\n"
            "}\n"
            "static inline char* RuleLocalized(const NameHandle& name) {\n"
            "    if (FindRuleOverride(name)) return FindRuleOverride(name)->text;\n"
            "    return (char*)name.Text();\n"
            "}", "rl")
    elif rs == "static_method":
        s = must_replace(s, old_rl,
            "struct RuleLocHelper {\n"
            "    static inline char* Get(const NameHandle& name) {\n"
            "        RuleLocalizedText* entry;\n"
            "        if (name.index < Localization::overrides.count &&\n"
            "            (entry = ((RuleLocalizedText**)Localization::overrides.data)[name.index]) != 0)\n"
            "            return entry->text;\n"
            "        return (char*)name.Text();\n"
            "    }\n"
            "};\n"
            "#define RuleLocalized(x) RuleLocHelper::Get(x)", "rl")

    ols = g["one_left_style"]
    old_ol = (
        "#define RULE_ONE_LEFT(remaining, bit, timer, sound, label)                      \\\n"
        "    if ((remaining) <= 1 && !(announcementFlags & bit)) {                       \\\n"
        "        if (timer == 0) timer = matchTime + 2;                                  \\\n"
        "        else if (g_flServer_sim_time > timer) {                                 \\\n"
        "            announcementFlags |= bit;                                           \\\n"
        "            ServerCreateGlobalSoundEvent(-1, sound, 0);                         \\\n"
        "            ServerBroadcastFormattedPrint((CServer*)&g_serverServices, 1, 20,   \\\n"
        '                "\\n\\n\\n\\n\\n\\n%s", RuleToken(label));                            \\\n'
        "        }                                                                       \\\n"
        "    } else timer = 0"
    )
    if ols in ("static_inline", "forceinline"):
        kw = "static __forceinline" if ols == "forceinline" else "static inline"
        s = must_replace(s, old_ol,
            f"{kw} void RuleOneLeft(int& announcementFlags, float matchTime, int remaining, int bit, float& timer, char* sound, char* label) {{\n"
            "    if (remaining <= 1 && !(announcementFlags & bit)) {\n"
            "        if (timer == 0) timer = matchTime + 2;\n"
            "        else if (g_flServer_sim_time > timer) {\n"
            "            announcementFlags |= bit;\n"
            "            ServerCreateGlobalSoundEvent(-1, sound, 0);\n"
            '            ServerBroadcastFormattedPrint((CServer*)&g_serverServices, 1, 20, "\\n\\n\\n\\n\\n\\n%s", RuleToken(label));\n'
            "        }\n"
            "    } else timer = 0;\n"
            "}\n"
            "#define RULE_ONE_LEFT(r, b, t, s, l) RuleOneLeft(announcementFlags, matchTime, r, b, t, s, l)", "one_left")

    if g["lead_style"] == "static_inline":
        old_lead = (
            "#define RULE_LEAD(condition, timer, clearBits, setBits, sound)                  \\\n"
            "    if (condition) {                                                            \\\n"
            "        if (timer == 0) timer = matchTime + 2;                                  \\\n"
            "        else if (g_flServer_sim_time > timer) {                                 \\\n"
            "            announcementFlags &= ~clearBits;                                    \\\n"
            "            announcementFlags |= setBits;                                       \\\n"
            "            ServerCreateGlobalSoundEvent(-1, sound, 0);                         \\\n"
            "        }                                                                       \\\n"
            "    } else timer = 0"
        )
        s = must_replace(s, old_lead,
            "static inline void RuleLead(int& announcementFlags, float matchTime, bool condition, float& timer, int clearBits, int setBits, char* sound) {\n"
            "    if (condition) {\n"
            "        if (timer == 0) timer = matchTime + 2;\n"
            "        else if (g_flServer_sim_time > timer) {\n"
            "            announcementFlags &= ~clearBits;\n"
            "            announcementFlags |= setBits;\n"
            "            ServerCreateGlobalSoundEvent(-1, sound, 0);\n"
            "        }\n"
            "    } else timer = 0;\n"
            "}\n"
            "#define RULE_LEAD(c, t, cb, sb, s) RuleLead(announcementFlags, matchTime, c, t, cb, sb, s)", "lead")

    old_loop = (
        "            for (i = 0; i < state.maxClients; ++i) {\n"
        "                if (!state.clients[i].state || !state.clients[i].active)\n"
        "                    continue;\n"
        "                CPlayerState* ps = state.clients[i].playerState;\n"
        "                frags = ps->frags;\n"
        "                if (frags >= limit) {\n"
        "                    scoreLimitHit = 1;\n"
        '                    ((RuleServer*)this)->GameRulesBeginMatchEndAnnouncement(1, FormatSharedBuffer("%s\\n",\n'
        '                        RuleLocalized(NameHandle("FragHit", 0))), clients[i].playerState->netName);\n'
        "                }\n"
        '                RULE_ONE_LEFT(limit - frags, 32, g_flComment_one_left_blue_timer, "coment/1frag.wav", "1frag");\n'
        "            }"
    )
    lv = "i" if g["dm_loop_var"] == "reuse_i" else "j"
    fh = f"for ({'i' if lv == 'i' else 'int j'} = 0; {lv} < state.maxClients; ++{lv}) {{"
    dml = g["dm_client_loop"]
    frag_body = (
        "                if (frags >= limit) {\n"
        "                    scoreLimitHit = 1;\n"
        f'                    ((RuleServer*)this)->GameRulesBeginMatchEndAnnouncement(1, FormatSharedBuffer("%s\\n",\n'
        f'                        RuleLocalized(NameHandle("FragHit", 0))), clients[{lv}].playerState->netName);\n'
        "                }\n"
        '                RULE_ONE_LEFT(limit - frags, 32, g_flComment_one_left_blue_timer, "coment/1frag.wav", "1frag");'
    )
    if dml == "cont_ps":
        new_loop = f"            {fh}\n                if (!state.clients[{lv}].state || !state.clients[{lv}].active) continue;\n                CPlayerState* ps = state.clients[{lv}].playerState;\n                frags = ps->frags;\n{frag_body}\n            }}"
    elif dml == "cont_no_ps":
        new_loop = f"            {fh}\n                if (!state.clients[{lv}].state || !state.clients[{lv}].active) continue;\n                frags = state.clients[{lv}].playerState->frags;\n{frag_body}\n            }}"
    elif dml == "sep_cont_no_ps":
        new_loop = f"            {fh}\n                if (!state.clients[{lv}].state) continue;\n                if (!state.clients[{lv}].active) continue;\n                frags = state.clients[{lv}].playerState->frags;\n{frag_body}\n            }}"
    elif dml == "pos_no_ps":
        new_loop = f"            {fh}\n                if (state.clients[{lv}].state && state.clients[{lv}].active) {{\n                    frags = state.clients[{lv}].playerState->frags;\n{frag_body}\n                }}\n            }}"
    elif dml == "pos_ps":
        new_loop = f"            {fh}\n                if (state.clients[{lv}].state && state.clients[{lv}].active) {{\n                    CPlayerState* ps = state.clients[{lv}].playerState;\n                    frags = ps->frags;\n{frag_body}\n                }}\n            }}"
    elif dml == "nested_pos":
        new_loop = f"            {fh}\n                if (state.clients[{lv}].state) {{\n                    if (state.clients[{lv}].active) {{\n                        frags = state.clients[{lv}].playerState->frags;\n{frag_body}\n                    }}\n                }}\n            }}"
    elif dml == "pos_clients":
        new_loop = f"            {fh}\n                if (clients[{lv}].state && clients[{lv}].active) {{\n                    frags = clients[{lv}].playerState->frags;\n{frag_body}\n                }}\n            }}"
    elif dml == "cl_ptr_cont":
        new_loop = (
            f"            {fh}\n                CClient* cl = &state.clients[{lv}];\n"
            "                if (!cl->state || !cl->active) continue;\n"
            "                frags = cl->playerState->frags;\n"
            "                if (frags >= limit) {\n"
            "                    scoreLimitHit = 1;\n"
            '                    ((RuleServer*)this)->GameRulesBeginMatchEndAnnouncement(1, FormatSharedBuffer("%s\\n",\n'
            '                        RuleLocalized(NameHandle("FragHit", 0))), cl->playerState->netName);\n'
            "                }\n"
            '                RULE_ONE_LEFT(limit - frags, 32, g_flComment_one_left_blue_timer, "coment/1frag.wav", "1frag");\n'
            "            }"
        )
    else:  # cl_ptr_pos
        new_loop = (
            f"            {fh}\n                CClient* cl = &state.clients[{lv}];\n"
            "                if (cl->state && cl->active) {\n"
            "                    frags = cl->playerState->frags;\n"
            "                    if (frags >= limit) {\n"
            "                        scoreLimitHit = 1;\n"
            '                        ((RuleServer*)this)->GameRulesBeginMatchEndAnnouncement(1, FormatSharedBuffer("%s\\n",\n'
            '                            RuleLocalized(NameHandle("FragHit", 0))), cl->playerState->netName);\n'
            "                    }\n"
            '                    RULE_ONE_LEFT(limit - frags, 32, g_flComment_one_left_blue_timer, "coment/1frag.wav", "1frag");\n'
            "                }\n"
            "            }"
        )
    s = must_replace(s, old_loop, new_loop, "rules dm loop")

    md = g["mode_dispatch"]
    if md == "indep_if":
        s = must_replace(s, "    } else if (mode == RulesTeam) {", "    }\n    if (mode == RulesTeam) {", "indep team")
        s = must_replace(s, "    } else if (mode == RulesCTF) {", "    }\n    if (mode == RulesCTF) {", "indep ctf")
        s = must_replace(s, "    } else if (mode == RulesDomination || mode == RulesAssault) {", "    }\n    if (mode == RulesDomination || mode == RulesAssault) {", "indep dom")
    elif md == "goto_time":
        s = must_replace(s, "        if (limit) {\n", "        if (!limit) goto check_time;\n        {\n", "goto time 1")
        s = must_replace(s, "    if (!g_cvar_TimeLimit.numericValue", "check_time:\n    if (!g_cvar_TimeLimit.numericValue", "goto time 2")

    # Always emit inline_depth AFTER path_host.h (right before the target function)
    depth = g["inline_depth"]
    anchor = "void CServer::GameRulesUpdateMatchStateAndLimits()"
    if depth != "d3":
        s = insert_inline_depth(s, depth, anchor)
    return s


# ---------------------------------------------------------------------------
# 7. CWorldCollision::WorldClipBoxTraceToBrush
# ---------------------------------------------------------------------------

def _render_brush(base_src: str, g: dict[str, str]) -> str:
    s = base_src
    if g["helper_inline"] == "static_inline":
        s = s.replace("static __forceinline ", "static inline ")

    if g["y_texel"] == "use_texel":
        s = must_replace(s,
            "                                float vFraction = v - floor(v);\n"
            "                                int y = (int)(vFraction * h);",
            "                                int y = Texel(v, h);", "brush y_texel")
    elif g["y_texel"] == "inline_both":
        s = must_replace(s,
            "                                int x = Texel(u, w);\n"
            "                                float vFraction = v - floor(v);\n"
            "                                int y = (int)(vFraction * h);",
            "                                float uFraction = u - floor(u);\n"
            "                                int x = (int)(uFraction * w);\n"
            "                                float vFraction = v - floor(v);\n"
            "                                int y = (int)(vFraction * h);", "brush y_texel both")

    old_bnds = (
        "                                int r = (int)radius;\n"
        "                                int x1 = x + r;\n"
        "                                int y0 = y - r;\n"
        "                                int y1 = y + r;\n"
        "                                int sum = 0;\n"
        "                                // Wrap each coordinate by at most one texture extent.\n"
        "                                for (int column = x - r; column <= x1; ++column) {"
    )
    bo = g["bounds_order"]
    order_map = {
        "x1_y0_y1_sum": [("x1", "x + r"), ("y0", "y - r"), ("y1", "y + r"), ("sum", "0")],
        "y0_x1_y1_sum": [("y0", "y - r"), ("x1", "x + r"), ("y1", "y + r"), ("sum", "0")],
        "y0_sum_x1_y1": [("y0", "y - r"), ("sum", "0"), ("x1", "x + r"), ("y1", "y + r")],
        "x1_y0_sum_y1": [("x1", "x + r"), ("y0", "y - r"), ("sum", "0"), ("y1", "y + r")],
        "sum_x1_y0_y1": [("sum", "0"), ("x1", "x + r"), ("y0", "y - r"), ("y1", "y + r")],
        "x0_x1_y0_y1_sum": [("x0", "x - r"), ("x1", "x + r"), ("y0", "y - r"), ("y1", "y + r"), ("sum", "0")],
        "y0_y1_x1_sum": [("y0", "y - r"), ("y1", "y + r"), ("x1", "x + r"), ("sum", "0")],
    }
    decls = ["                                int r = (int)radius;"]
    for name, expr in order_map[bo]:
        decls.append(f"                                int {name} = {expr};")
    col_start = "x0" if bo == "x0_x1_y0_y1_sum" else "x - r"
    cs = g["col_scope"]
    if cs == "for_init":
        decls.append(f"                                for (int column = {col_start}; column <= x1; ++column) {{")
    elif cs == "outer_init":
        decls.append(f"                                int column = {col_start};")
        decls.append("                                for (; column <= x1; ++column) {")
    else:
        decls.append("                                int column;")
        decls.append(f"                                for (column = {col_start}; column <= x1; ++column) {{")
    s = must_replace(s, old_bnds, "\n".join(decls), "brush bounds")

    ws = g["wrap_style"]
    old_wrap = (
        "                                    if (column < 0) {\n"
        "                                        width = texture->width;\n"
        "                                        wrappedX = column + width;\n"
        "                                    } else {\n"
        "                                        width = texture->width;\n"
        "                                        if (column >= width)\n"
        "                                            wrappedX = column - width;\n"
        "                                        else\n"
        "                                            wrappedX = column;\n"
        "                                    }"
    )
    if ws == "hoist_w":
        s = must_replace(s, old_wrap,
            "                                    width = texture->width;\n"
            "                                    if (column < 0) wrappedX = column + width;\n"
            "                                    else if (column >= width) wrappedX = column - width;\n"
            "                                    else wrappedX = column;", "brush wrap")
    elif ws == "ternary":
        s = must_replace(s, old_wrap,
            "                                    width = texture->width;\n"
            "                                    wrappedX = (column < 0) ? (column + width) : ((column >= width) ? (column - width) : column);",
            "brush wrap")

    s = insert_inline_depth(s, g["inline_depth"], "void CWorldCollision::WorldClipBoxTraceToBrush(")
    return s


# ---------------------------------------------------------------------------
# Profile registry
# ---------------------------------------------------------------------------

PROFILES: dict[str, TargetProfile] = {
    "walk": TargetProfile(
        key="walk",
        manifest_source="ai_walk_targets_wip.cpp",
        pch_stop="ai_weapon_helpers.h",
        description="AICallback_Walk_GetTargetsFild (33 diffs, closes 5 linker gaps)",
        axes=(
            Axis("history_mode", ("baseline_vol", "plain")),
            Axis("history_init", ("if_lt24", "ternary", "if_else")),
            Axis("copy_order", ("012", "021", "102", "120", "201", "210", "direct_no_dest")),
            Axis("store_order", ("01m2w", "012mw", "m012w", "021mw", "012wm", "w012m")),
            Axis("tail_loop", ("for_h_minus_1", "while_predec", "for_predec", "while_h_gt_0", "for_split_prev", "dowhile_guard")),
            Axis("inner_hist", ("baseline_guard", "plain_for", "cached_prev", "plain_obj_no_vol")),
            Axis("n_scope", ("reuse_n", "local_i")),
            Axis("inline_depth", ("default", "d1", "d2", "d3", "d8")),
        ),
        render_fn=_render_walk,
    ),
    "target_list": TargetProfile(
        key="target_list",
        manifest_source="ideal_bot_target_list_wip.cpp",
        pch_stop="server_services.h",
        description="CIdealWorld::FindBotPathToTargetList (13 diffs vol / 19 plain)",
        axes=(
            Axis("frontier_form", ("baseline_vol", "plain_2d", "flat_1d", "row_ptr", "struct_row", "inline_at", "ptr_arith")),
            Axis("p_loop", ("for_int_pre", "for_int_post", "outer_p", "while_p", "rev_cmp")),
            Axis("j_loop", ("direct_cnt", "cached_cnt", "while_j", "inline_other")),
            Axis("gen_var", ("global_gen", "local_gen")),
            Axis("swap_style", ("if_not_next", "xor_toggle", "sub_toggle")),
            Axis("decl_order", ("cur_add_dep", "dep_cur_add", "n_cur_next")),
            Axis("inline_depth", ("default", "d1", "d2", "d3", "d8")),
        ),
        render_fn=_render_target_list,
    ),
    "map_extract": TargetProfile(
        key="map_extract",
        manifest_source="server_map_extract_wip.cpp",
        pch_stop="guard.h",
        description="ServerExtractMapNameAndIntermissionSpawn (19 diffs)",
        axes=(
            Axis("loop_driver", ("baseline_rme", "while_1_break", "while_text", "for_text", "rme_plain_ref")),
            Axis("init_order", ("baseline", "spawns_counts_text", "text_first", "counts_before_text", "allow_before_text", "found_after_counts")),
            Axis("counts_zero", ("memset", "explicit_4")),
            Axis("entity_scope", ("outer", "inner")),
            Axis("cls_cache", ("repeated", "local_cls")),
            Axis("release_style", ("static_inline", "forceinline")),
            Axis("inline_depth", ("default", "d1", "d2", "d3", "d8")),
        ),
        render_fn=_render_map_extract,
    ),
    "advance": TargetProfile(
        key="advance",
        manifest_source="ideal_bot_advance_wip.cpp",
        pch_stop="entity_client.h",
        description="CIdealWorld::AdvanceBotWaypointIndex (121 diffs)",
        axes=(
            Axis("scan_loop", ("dowhile_t_first", "dowhile_i_first", "for_dual", "for_arr_goto", "for_arr_break", "while_target", "while_arr")),
            Axis("i_decl", ("local_int", "outer_if_int", "fn_top_int", "reg_int")),
            Axis("target_decl", ("inside_if", "before_i")),
            Axis("node_expr", ("cse_direct", "local_tnode", "outer_tnode", "cmp_flipped")),
            Axis("branch_order", ("ne_first", "eq_first")),
            Axis("neighbor_cnt", ("cached", "direct")),
            Axis("add_points", ("t_b0", "plain_ab", "t_a0", "plain_ba")),
            Axis("overlap_cd", ("mins_maxs", "orig_mins", "orig_maxs", "both_orig")),
            Axis("overlap_inline", ("forceinline", "static_inline")),
            Axis("inline_depth", ("default", "d1", "d2", "d3", "d8")),
        ),
        render_fn=_render_advance,
    ),
    "rules": TargetProfile(
        key="rules",
        manifest_source="rules_match_update_wip.cpp",
        pch_stop="path_host.h",
        description="CServer::GameRulesUpdateMatchStateAndLimits (3,222 diffs, -15 B, 4 .data gaps)",
        axes=(
            Axis("dm_client_loop", ("cont_ps", "cont_no_ps", "sep_cont_no_ps", "pos_no_ps", "pos_ps", "nested_pos", "pos_clients", "cl_ptr_cont", "cl_ptr_pos")),
            Axis("rl_style", ("baseline_val", "cref", "nested_if", "ternary", "else_ret", "flag_2lvl_cref", "flag_3lvl_cref", "static_method")),
            Axis("one_left_style", ("macro", "static_inline", "forceinline")),
            Axis("lead_style", ("macro", "static_inline")),
            Axis("mode_dispatch", ("else_if", "indep_if", "goto_time")),
            Axis("dm_loop_var", ("reuse_i", "local_j")),
            Axis("inline_depth", ("d3", "d2", "d4", "d8", "d255")),
        ),
        render_fn=_render_rules,
    ),
    "brush": TargetProfile(
        key="brush",
        manifest_source="world_trace_brush_wip.cpp",
        pch_stop="world_collision.h",
        description="CWorldCollision::WorldClipBoxTraceToBrush (10 diffs, +049a scheduling)",
        axes=(
            Axis("bounds_order", ("x1_y0_y1_sum", "y0_x1_y1_sum", "y0_sum_x1_y1", "x1_y0_sum_y1", "sum_x1_y0_y1", "x0_x1_y0_y1_sum", "y0_y1_x1_sum")),
            Axis("y_texel", ("inline_vfrac", "use_texel", "inline_both")),
            Axis("col_scope", ("for_init", "outer_init", "outer_uninit")),
            Axis("wrap_style", ("baseline", "hoist_w", "ternary")),
            Axis("helper_inline", ("forceinline", "static_inline")),
            Axis("inline_depth", ("default", "d1", "d2", "d3", "d8")),
        ),
        render_fn=_render_brush,
    ),
}


# ---------------------------------------------------------------------------
# Evolutionary / grid search engine
# ---------------------------------------------------------------------------

def _score_tuple(entry: dict) -> tuple:
    if entry.get("error"):
        return (2, 10**9, 10**9, 10**9)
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


def _update_beam(beam: list[dict], new_entries: list[dict], beam_size: int) -> list[dict]:
    merged = sorted(beam + new_entries, key=_score_tuple)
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
        elif target_name.lower() in ("rendogl", "rendd3d8"):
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
        end_va = tm._parse_hex_int(entry["end_va"])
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

    print(
        f"auto_search: target={profile.key} ({entry['source']}) "
        f"va=0x{va:x}..0x{end_va:x} ({spec.orig_len} B) "
        f"mode={args.mode} runner={resolved_runner} jobs={jobs} pop={pop_size} batch={batch_size} "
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
            entries_out.append(rec)
        return entries_out, errs, dt

    def record_if_best(entries_out: list[dict]) -> bool:
        nonlocal best, best_src
        found_exact = False
        for rec in entries_out:
            if rec.get("error"):
                continue
            if best is None or _score_tuple(rec) < _score_tuple(best):
                src_text = rec["src"]
                best_src = src_text
                best = {k: v for k, v in rec.items() if k != "src"}
                diff_map = _genome_diff(best["genome"], default_genome)
                fname = (
                    "EXACT_0diffs.cpp"
                    if best["exact"]
                    else f"best_{best['masked_diffs']}diffs_{best['comp_len']}B.cpp"
                )
                save_path = out_dir / fname
                save_path.write_text(src_text, encoding="utf-8")
                tag = "*** EXACT MATCH (0 DIFFS!) ***" if best["exact"] else "*** NEW BEST ***"
                fd_s = f"+0x{best['first_diff']:x}" if best["first_diff"] is not None else "none"
                print(
                    f"{tag} {best['comp_len']}/{best['orig_len']} ({best['len_delta']:+d}) "
                    f"{best['masked_diffs']} diffs ({best['pct']:.1f}%) first={fd_s} "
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
            beam = _update_beam(beam, res, beam_size)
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
            beam = _update_beam(beam, res, beam_size)
            persist()

            rate = len(res) / dt if dt > 0 else 0.0
            elapsed = _format_duration(time.monotonic() - t_start)
            if best is not None:
                fd_s = f"+0x{best['first_diff']:x}" if best["first_diff"] is not None else "none"
                best_s = f"{best['comp_len']}/{best['orig_len']} ({best['len_delta']:+d}) {best['masked_diffs']} diffs @{fd_s}"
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
        print(f"Best: {best['comp_len']}/{best['orig_len']} ({best['len_delta']:+d}), {best['masked_diffs']} diffs")
        if args.diff_best > 0 and not best["exact"] and best_src is not None:
            _print_diff_best(
                best_src, spec, symbol, args.compiler, flags, include_dirs, resolved_runner, args.diff_best
            )
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("target", nargs="?", help="Profile key or WIP filename substring")
    parser.add_argument("--list", action="store_true", help="List available search profiles and exit")
    parser.add_argument("--template", type=Path, default=None, help="Generic C++ template with /*@AXES...@*/ or /*@axis: a | b @*/")
    parser.add_argument("--dll-target", default="RendOGL", help="Target DLL for --template mode (default: RendOGL)")
    parser.add_argument("--va", default=None, help="Target function start VA (hex) for --template mode")
    parser.add_argument("--end-va", default=None, help="Target function end VA (hex) for --template mode")
    parser.add_argument("--func", default=None, help="Target function name/VA lookup for --template mode")
    parser.add_argument("--symbol", default=None, help="Mangled symbol hint")
    parser.add_argument("--flags", default=None, help="Space-separated VC6 compiler flags override")
    parser.add_argument("--include-dir", type=Path, action="append", default=None, help="Include directory (repeatable)")
    parser.add_argument("--mode", choices=("hybrid", "grid", "evolve", "exhaustive"), default="hybrid")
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
