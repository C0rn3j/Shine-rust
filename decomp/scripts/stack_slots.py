#!/usr/bin/env python3
"""Compare compiled VC6 /FAcs stack slots and C++ locals against original DLL disassembly."""

from __future__ import annotations

import argparse
from collections import Counter, defaultdict
import json
from pathlib import Path
import re
import shlex
import sys
import tempfile

SCRIPT_DIR = Path(__file__).resolve().parent
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

import build
import diff_func
import try_match as tm

_DECL_RE = re.compile(r"^([A-Za-z_?$@][A-Za-z0-9_?$@]*)\s*=\s*(-?\d+)\s*$")
_LINE_RE = re.compile(r"^;\s*(\d+)\s*:\s*(.*)$")
_COD_INSN_RE = re.compile(r"^\s+([0-9a-fA-F]{4,})\t(.*)$")
_COD_PROC_RE = re.compile(r"^(\S+)\s+PROC\b")
_COD_ENDP_RE = re.compile(r"^(\S+)\s+ENDP\b")
_COD_SYM_REF_RE = re.compile(r"(?<![A-Za-z0-9_?$@])([A-Za-z_?$@][A-Za-z0-9_?$@]*)\[(ebp|esp)([+-]\d+)?\]")
_PTR_WIDTH_RE = re.compile(r"\b(BYTE|WORD|DWORD|QWORD|TBYTE)\s+PTR\b", re.IGNORECASE)
_PTR_WIDTH_MAP = {"BYTE": 1, "WORD": 2, "DWORD": 4, "QWORD": 8, "TBYTE": 10}
_STACK_SLOT_RE = re.compile(r"\[(ebp|esp)((?:[+-][a-z0-9*]+)?)([+-]0x[0-9a-fA-F]+)\]")
_SUB_ESP_RE = re.compile(r"^sub\s+esp,\s*0x([0-9a-fA-F]+)$", re.IGNORECASE)
_MOV_EAX_RE = re.compile(r"^mov\s+eax,\s*0x([0-9a-fA-F]+)$", re.IGNORECASE)
_HEX_BYTES_ONLY_RE = re.compile(r"^(?:[0-9a-fA-F]{2}\s*)+$")
_HEX_PREFIX_ASM_RE = re.compile(r"^(?:[0-9a-fA-F]{2}\s+)+\s*([a-zA-Z].*)$")


def _parse_cod_asm_text(raw_tail: str) -> str:
    """Extract the assembly mnemonic+operands part from accumulated .cod instruction text."""
    # Split on tabs and take the first chunk that starts with a mnemonic (not hex bytes).
    parts = [p.strip() for p in raw_tail.split("\t") if p.strip()]
    for idx, part in enumerate(parts):
        if _HEX_BYTES_ONLY_RE.match(part):
            continue
        m = _HEX_PREFIX_ASM_RE.match(part)
        if m:
            rest = [m.group(1)] + parts[idx + 1 :]
            return " ".join(rest)
        return " ".join(parts[idx:])
    return ""


def _parse_width(asm_text: str) -> int | None:
    if not asm_text:
        return None
    m = _PTR_WIDTH_RE.search(asm_text)
    if m:
        return _PTR_WIDTH_MAP.get(m.group(1).upper())
    mnem = asm_text.split(None, 1)[0].lower()
    if mnem == "lea":
        return 0
    return None


def _strip_comment(line: str) -> str:
    return line.split(";", 1)[0].rstrip()


def parse_facs_slots(cod_text: str) -> dict:
    """Parse VC6 /FAcs listing declarations and symbolic stack references."""
    decl_offsets: dict[str, int] = {}
    decl_order: list[str] = []
    by_offset: dict[int, list[str]] = defaultdict(list)

    vars_info: dict[str, dict] = {}
    off_to_vars: dict[int, list[dict]] = defaultdict(list)

    in_proc = False
    cur_line: int | None = None
    cur_off: int | None = None
    cur_tail: list[str] = []

    def flush_insn() -> None:
        nonlocal cur_off, cur_tail
        if cur_off is None:
            cur_tail = []
            return
        asm_text = _parse_cod_asm_text("\t".join(cur_tail))
        asm_clean = _strip_comment(asm_text)
        width = _parse_width(asm_clean)
        for m in _COD_SYM_REF_RE.finditer(asm_clean):
            sym, reg, disp_s = m.group(1), m.group(2), m.group(3)
            if sym not in decl_offsets:
                continue
            disp_arg = int(disp_s) if disp_s else 0
            decl_off = decl_offsets[sym]
            info = vars_info[sym]
            info["refs"] += 1
            if info["first_off"] is None or cur_off < info["first_off"]:
                info["first_off"] = cur_off
            if info["last_off"] is None or cur_off > info["last_off"]:
                info["last_off"] = cur_off
            if cur_line is not None and (info["first_line"] is None or cur_line < info["first_line"]):
                info["first_line"] = cur_line
            if width and width > 0:
                info["widths"].add(width)
            if reg == "ebp":
                info["member_offsets"].add(disp_arg)
            off_to_vars[cur_off].append(
                {
                    "name": sym,
                    "base_reg": reg,
                    "decl_offset": decl_off,
                    "disp_arg": disp_arg,
                    "line": cur_line,
                }
            )
        cur_off = None
        cur_tail = []

    for raw_line in cod_text.splitlines():
        if not in_proc:
            m_decl = _DECL_RE.match(raw_line.strip())
            if m_decl:
                sym = m_decl.group(1)
                off = int(m_decl.group(2))
                if sym not in decl_offsets:
                    decl_offsets[sym] = off
                    decl_order.append(sym)
                    by_offset[off].append(sym)
                    vars_info[sym] = {
                        "name": sym,
                        "decl_offset": off,
                        "decl_idx": len(decl_order) - 1,
                        "refs": 0,
                        "first_off": None,
                        "last_off": None,
                        "first_line": None,
                        "widths": set(),
                        "member_offsets": set(),
                    }
                continue
            if _COD_PROC_RE.match(raw_line):
                in_proc = True
            continue

        if _COD_ENDP_RE.match(raw_line):
            flush_insn()
            break

        m_line = _LINE_RE.match(raw_line)
        if m_line:
            flush_insn()
            cur_line = int(m_line.group(1))
            continue

        m_insn = _COD_INSN_RE.match(raw_line)
        if m_insn:
            flush_insn()
            cur_off = int(m_insn.group(1), 16)
            cur_tail = [m_insn.group(2)]
            continue

        if cur_off is not None and raw_line.startswith("\t"):
            cur_tail.append(raw_line.lstrip("\t"))
            continue

        if raw_line.startswith("$") or not raw_line.strip():
            flush_insn()

    flush_insn()

    for info in vars_info.values():
        info["widths"] = sorted(info["widths"])
        info["member_offsets"] = sorted(info["member_offsets"])

    return {
        "vars": vars_info,
        "by_offset": dict(by_offset),
        "off_to_vars": dict(off_to_vars),
    }


def _fmt_slot(base: str, off_int: int) -> str:
    if off_int < 0:
        return f"[{base}-0x{-off_int:x}]"
    return f"[{base}+0x{off_int:x}]"


def _extract_slot_refs(text: str, frame_kind: str) -> list[tuple[str, int, bool]]:
    refs: list[tuple[str, int, bool]] = []
    for m in _STACK_SLOT_RE.finditer(text):
        base, index_part, disp_s = m.group(1), m.group(2), m.group(3)
        if base != frame_kind:
            continue
        off_int = int(disp_s, 16)
        refs.append((_fmt_slot(base, off_int), off_int, bool(index_part)))
    return refs


def detect_frame_kind(orig_insns: list[tm.Insn], comp_insns: list[tm.Insn]) -> str:
    """Detect whether the function uses an ebp-based or FPO esp-based stack frame."""
    for insn in orig_insns[:12]:
        if insn.text.replace(" ", "").lower() == "movebp,esp":
            return "ebp"
    for insn in comp_insns[:12]:
        if insn.text.replace(" ", "").lower() == "movebp,esp":
            return "ebp"
    ebp_neg = sum(1 for i in orig_insns if "[ebp-" in i.text)
    esp_pos = sum(1 for i in orig_insns if "[esp+" in i.text)
    return "ebp" if ebp_neg > esp_pos else "esp"


def _detect_frame_size(insns: list[tm.Insn]) -> int | None:
    pending_eax: int | None = None
    pending_idx: int = -10
    for idx, insn in enumerate(insns[:24]):
        m_sub = _SUB_ESP_RE.match(insn.text)
        if m_sub:
            return int(m_sub.group(1), 16)
        m_eax = _MOV_EAX_RE.match(insn.text)
        if m_eax:
            pending_eax = int(m_eax.group(1), 16)
            pending_idx = idx
            continue
        if insn.mnemonic == "call" and pending_eax is not None and (idx - pending_idx) <= 4:
            return pending_eax
    return None


def extract_disasm_slots(
    insns: list[tm.Insn],
    frame_kind: str,
) -> tuple[dict[str, dict], int | None]:
    """Extract canonical stack slots, reference counts, spans, and density estimates."""
    frame_size = _detect_frame_size(insns)
    raw_slots: dict[str, dict] = {}
    for insn in insns:
        width = _parse_width(insn.text)
        for slot_name, off_int, indexed in _extract_slot_refs(insn.masked_text, frame_kind):
            rec = raw_slots.get(slot_name)
            if rec is None:
                rec = {
                    "slot": slot_name,
                    "offset_int": off_int,
                    "refs": 0,
                    "first_off": insn.offset,
                    "last_off": insn.offset,
                    "widths": set(),
                    "indexed": False,
                    "sample": f"+{insn.offset:04x}: {insn.masked_text}",
                }
                raw_slots[slot_name] = rec
            rec["refs"] += 1
            if insn.offset < rec["first_off"]:
                rec["first_off"] = insn.offset
            if insn.offset > rec["last_off"]:
                rec["last_off"] = insn.offset
            if width and width > 0:
                rec["widths"].add(width)
            if indexed:
                rec["indexed"] = True

    if frame_kind == "ebp":
        neg_offs = sorted(r["offset_int"] for r in raw_slots.values() if r["offset_int"] < 0)
        next_map = {neg_offs[i]: (neg_offs[i + 1] if i + 1 < len(neg_offs) else 0) for i in range(len(neg_offs))}
        for rec in raw_slots.values():
            widths = sorted(rec["widths"])
            rec["widths"] = widths
            max_w = max(widths) if widths else 4
            off_i = rec["offset_int"]
            if off_i < 0:
                gap = next_map[off_i] - off_i
                est = gap if gap > 0 else max_w
            else:
                est = max_w
            rec["est_size"] = est
            rec["density"] = (rec["refs"] * 1000) // max(est, 1)
    else:
        pos_offs = sorted(r["offset_int"] for r in raw_slots.values())
        next_map = {
            pos_offs[i]: (pos_offs[i + 1] if i + 1 < len(pos_offs) else None)
            for i in range(len(pos_offs))
        }
        for rec in raw_slots.values():
            widths = sorted(rec["widths"])
            rec["widths"] = widths
            max_w = max(widths) if widths else 4
            nxt = next_map[rec["offset_int"]]
            gap = (nxt - rec["offset_int"]) if nxt is not None else max_w
            est = gap if gap > 0 else max_w
            rec["est_size"] = est
            rec["density"] = (rec["refs"] * 1000) // max(est, 1)

    return raw_slots, frame_size


def compare_stack_slots(
    spec: tm.TargetSpec,
    orig_insns: list[tm.Insn],
    comp_insns: list[tm.Insn],
    cod_text: str,
    *,
    align_mode: str = "struct",
) -> dict:
    """Align orig and comp instruction streams and map compiled stack slots & vars to orig slots."""
    orig_work = [
        tm.Insn(i.offset, i.va, i.raw, i.text, i.mnemonic, i.operands, i.masked_text)
        for i in orig_insns
    ]
    omask = tm.orig_reloc_mask(spec, orig_work)
    orig_work = tm.trim_trailing_jump_table(orig_work, omask)
    tm.apply_orig_reloc_mask(orig_work, omask)

    frame_kind = detect_frame_kind(orig_work, comp_insns)
    facs = parse_facs_slots(cod_text)
    orig_slots, orig_frame = extract_disasm_slots(orig_work, frame_kind)
    comp_slots, comp_frame = extract_disasm_slots(comp_insns, frame_kind)

    opcodes = tm.align_normalized(orig_work, comp_insns, mode=align_mode)
    comp_to_orig: dict[str, Counter[str]] = defaultdict(Counter)
    orig_to_comp: dict[str, Counter[str]] = defaultdict(Counter)
    var_to_orig: dict[str, Counter[str]] = defaultdict(Counter)
    slot_to_vars_esp: dict[str, set[str]] = defaultdict(set)

    # Also track esp-frame vars per slot across all instructions.
    if frame_kind == "esp":
        for c_insn in comp_insns:
            c_refs = _extract_slot_refs(c_insn.masked_text, frame_kind)
            vrefs = facs["off_to_vars"].get(c_insn.offset, [])
            if len(c_refs) == len(vrefs) and c_refs:
                for (c_slot, _, _), vr in zip(c_refs, vrefs):
                    slot_to_vars_esp[c_slot].add(vr["name"])
            elif len(c_refs) == 1:
                for vr in vrefs:
                    slot_to_vars_esp[c_refs[0][0]].add(vr["name"])

    for tag, i1, i2, j1, j2 in opcodes:
        if tag != "equal":
            continue
        for o_insn, c_insn in zip(orig_work[i1:i2], comp_insns[j1:j2]):
            o_refs = _extract_slot_refs(o_insn.masked_text, frame_kind)
            c_refs = _extract_slot_refs(c_insn.masked_text, frame_kind)
            if len(o_refs) != len(c_refs) or not o_refs:
                continue
            for (o_slot, _, _), (c_slot, _, _) in zip(o_refs, c_refs):
                comp_to_orig[c_slot][o_slot] += 1
                orig_to_comp[o_slot][c_slot] += 1
            vrefs = facs["off_to_vars"].get(c_insn.offset, [])
            if vrefs:
                if len(vrefs) == len(o_refs):
                    for vr, (o_slot, _, _) in zip(vrefs, o_refs):
                        var_to_orig[vr["name"]][o_slot] += 1
                elif len(o_refs) == 1:
                    only_o = o_refs[0][0]
                    for vr in vrefs:
                        var_to_orig[vr["name"]][only_o] += 1

    # Also associate ebp-frame vars whose member accesses land inside a slot.
    slot_to_member_vars: dict[str, set[str]] = defaultdict(set)
    if frame_kind == "ebp":
        for off_val, vlist in facs["by_offset"].items():
            slot_to_member_vars[_fmt_slot("ebp", off_val)].update(vlist)
        for vlist in facs["off_to_vars"].values():
            for vr in vlist:
                if vr["base_reg"] == "ebp" and vr["disp_arg"]:
                    slot_to_member_vars[_fmt_slot("ebp", vr["decl_offset"] + vr["disp_arg"])].add(vr["name"])

    # Determine primary orig slot per comp slot to flag MERGEs.
    primary_orig_holders: dict[str, list[str]] = defaultdict(list)
    for c_slot, counts in comp_to_orig.items():
        if counts:
            primary_o = counts.most_common(1)[0][0]
            primary_orig_holders[primary_o].append(c_slot)

    slot_rows: list[dict] = []
    status_counts: Counter[str] = Counter()
    for c_slot, c_rec in comp_slots.items():
        omap = comp_to_orig.get(c_slot, Counter())
        total_hits = sum(omap.values())
        if not omap:
            status = "ONLY_COMP"
            primary_o = None
        elif len(omap) == 1:
            only_o = next(iter(omap))
            primary_o = only_o
            status = "MATCH" if only_o == c_slot else "PERM"
        else:
            primary_o = omap.most_common(1)[0][0]
            status = "SPLIT"

        merged_with = (
            sorted(s for s in primary_orig_holders[primary_o] if s != c_slot)
            if primary_o is not None and len(primary_orig_holders[primary_o]) > 1
            else []
        )
        is_merge = bool(merged_with)
        if is_merge:
            status_counts["MERGE"] += 1
        status_counts[status] += 1

        if frame_kind == "ebp":
            var_names = sorted(slot_to_member_vars.get(c_slot, set()))
        else:
            var_names = sorted(slot_to_vars_esp.get(c_slot, set()))

        vars_detail = []
        for vn in var_names:
            vi = facs["vars"].get(vn)
            if vi is None:
                continue
            vars_detail.append(
                {
                    "name": vn,
                    "refs": vi["refs"],
                    "first_line": vi["first_line"],
                    "first_off": vi["first_off"],
                    "last_off": vi["last_off"],
                    "decl_offset": vi["decl_offset"],
                    "orig_map": dict(var_to_orig.get(vn, Counter()).most_common()),
                }
            )
        vars_detail.sort(key=lambda d: (-d["refs"], d["first_line"] or 10**9, d["name"]))

        o_rec = orig_slots.get(primary_o) if primary_o is not None else None
        slot_rows.append(
            {
                "comp_slot": c_slot,
                "offset_int": c_rec["offset_int"],
                "status": status,
                "is_merge": is_merge,
                "merged_with": merged_with,
                "total_hits": total_hits,
                "orig_map": dict(omap.most_common()),
                "primary_orig": primary_o,
                "comp_size": c_rec["est_size"],
                "orig_size": o_rec["est_size"] if o_rec else None,
                "comp_refs": c_rec["refs"],
                "orig_refs": o_rec["refs"] if o_rec else None,
                "comp_density": c_rec["density"],
                "orig_density": o_rec["density"] if o_rec else None,
                "comp_span": [c_rec["first_off"], c_rec["last_off"]],
                "orig_span": [o_rec["first_off"], o_rec["last_off"]] if o_rec else None,
                "vars": vars_detail,
                "sample": c_rec["sample"],
            }
        )

    prio = {"SPLIT": 0, "PERM": 1, "ONLY_COMP": 2, "MATCH": 3}
    slot_rows.sort(
        key=lambda r: (
            0 if r["is_merge"] and r["status"] != "SPLIT" else 1,
            prio.get(r["status"], 9),
            -r["total_hits"],
            r["offset_int"],
        )
    )

    unmatched_orig = []
    for o_slot, o_rec in sorted(orig_slots.items(), key=lambda kv: kv[1]["offset_int"]):
        if o_slot not in orig_to_comp:
            unmatched_orig.append(
                {
                    "orig_slot": o_slot,
                    "offset_int": o_rec["offset_int"],
                    "est_size": o_rec["est_size"],
                    "refs": o_rec["refs"],
                    "density": o_rec["density"],
                    "span": [o_rec["first_off"], o_rec["last_off"]],
                    "sample": o_rec["sample"],
                }
            )
    status_counts["ONLY_ORIG"] = len(unmatched_orig)

    return {
        "name": spec.name,
        "va": f"{spec.va:#x}",
        "end_va": f"{spec.end_va:#x}",
        "frame_kind": frame_kind,
        "align_mode": align_mode,
        "orig_frame_size": orig_frame,
        "comp_frame_size": comp_frame,
        "density_sort_active": bool((comp_frame or 0) > 0x80 or (orig_frame or 0) > 0x80),
        "counts": {
            "matched": status_counts["MATCH"],
            "perm": status_counts["PERM"],
            "split": status_counts["SPLIT"],
            "merge": status_counts["MERGE"],
            "only_comp": status_counts["ONLY_COMP"],
            "only_orig": status_counts["ONLY_ORIG"],
        },
        "slots": slot_rows,
        "unmatched_orig": unmatched_orig,
    }


def _fmt_var_list(vars_detail: list[dict], limit: int = 4) -> str:
    if not vars_detail:
        return "-"
    parts = []
    for v in vars_detail[:limit]:
        ln = f"@L{v['first_line']}" if v["first_line"] is not None else ""
        parts.append(f"{v['name']}:{v['refs']}{ln}")
    if len(vars_detail) > limit:
        parts.append(f"+{len(vars_detail) - limit} more")
    return ", ".join(parts)


def _fmt_orig_map(orig_map: dict[str, int], limit: int = 3) -> str:
    if not orig_map:
        return "-"
    items = list(orig_map.items())
    parts = [f"{k}(x{v})" for k, v in items[:limit]]
    if len(items) > limit:
        parts.append(f"+{len(items) - limit}")
    return ",".join(parts)


def format_stack_report(report: dict, *, show_all: bool = False) -> str:
    lines: list[str] = []
    of = f"0x{report['orig_frame_size']:x}" if report["orig_frame_size"] is not None else "?"
    cf = f"0x{report['comp_frame_size']:x}" if report["comp_frame_size"] is not None else "?"
    c = report["counts"]
    lines.append(f"Stack slot report: {report['name']} ({report['va']}..{report['end_va']})")
    dnote = " | density quicksort ACTIVE (>0x80)" if report["density_sort_active"] else ""
    lines.append(
        f"  Frame: {report['frame_kind']}-based | size orig={of} comp={cf} | align={report['align_mode']}{dnote}"
    )
    lines.append(
        f"  Slots: MATCH={c['matched']} PERM={c['perm']} SPLIT={c['split']} "
        f"MERGE={c['merge']} ONLY_COMP={c['only_comp']} ONLY_ORIG={c['only_orig']}"
    )

    shown = [r for r in report["slots"] if show_all or r["status"] != "MATCH" or r["is_merge"]]
    if shown:
        lines.append("")
        lines.append(
            f"{'CompSlot':<12} {'OrigSlot(s)':<24} {'Status':<11} {'Sz(C/O)':>8} "
            f"{'Refs(C/O)':>9} {'Dens(C/O)':>11} {'Span(C)':>13}  C++ Vars"
        )
        for r in shown:
            st = r["status"] + ("*" if r["is_merge"] else "")
            os_s = str(r["orig_size"]) if r["orig_size"] is not None else "-"
            or_s = str(r["orig_refs"]) if r["orig_refs"] is not None else "-"
            od_s = str(r["orig_density"]) if r["orig_density"] is not None else "-"
            span_s = f"+{r['comp_span'][0]:x}..+{r['comp_span'][1]:x}"
            sz_s = f"{r['comp_size']}/{os_s}"
            lines.append(
                f"{r['comp_slot']:<12} {_fmt_orig_map(r['orig_map']):<24} {st:<11} "
                f"{sz_s:>8}"
                + f" {r['comp_refs']:>4}/{or_s:<4}"
                + f" {r['comp_density']:>5}/{od_s:<5}"
                + f" {span_s:>13}  {_fmt_var_list(r['vars'])}"
            )
    else:
        lines.append("\n  All compiled stack slots match original slots.")

    var_rows = []
    for r in report["slots"]:
        if (r["status"] != "MATCH" or r["is_merge"]) and (
            len(r["vars"]) > 1 or r["status"] == "SPLIT" or r["is_merge"]
        ):
            for v in r["vars"]:
                var_rows.append((r["comp_slot"], r["status"], v))
    if var_rows:
        lines.append("\nVariable breakdown (multi-var / SPLIT / MERGE slots):")
        lines.append(
            f"{'Var':<26} {'CompSlot':<12} {'OrigSlot(s)':<24} {'Refs':>4} {'Line':>6} {'Span':>13}"
        )
        for c_slot, _st, v in var_rows:
            ln = f"L{v['first_line']}" if v["first_line"] is not None else "-"
            sp = (
                f"+{v['first_off']:x}..+{v['last_off']:x}"
                if v["first_off"] is not None and v["last_off"] is not None
                else "-"
            )
            lines.append(
                f"{v['name']:<26} {c_slot:<12} {_fmt_orig_map(v['orig_map']):<24} "
                f"{v['refs']:>4} {ln:>6} {sp:>13}"
            )

    if report["unmatched_orig"]:
        lines.append("\nUnmatched original slots:")
        lines.append(f"{'OrigSlot':<12} {'Sz':>4} {'Refs':>4} {'Dens':>6} {'Span':>13}  Sample")
        for u in report["unmatched_orig"]:
            sp = f"+{u['span'][0]:x}..+{u['span'][1]:x}"
            lines.append(
                f"{u['orig_slot']:<12} {u['est_size']:>4} {u['refs']:>4} {u['density']:>6} {sp:>13}  {u['sample']}"
            )
    return "\n".join(lines)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("sources", nargs="*", type=Path, help="C++ source file (or filter terms with --wip)")
    parser.add_argument("--wip", action="store_true", help="Select draft from src/<target>/wip/manifest.json")
    parser.add_argument("--wip-manifest", type=Path, default=None, help="Explicit path to a WIP manifest.json")
    parser.add_argument("--target", default="ShineEng", help="Target name (default: ShineEng)")
    parser.add_argument("--dll", type=Path, default=None, help="Explicit reference DLL path")
    parser.add_argument("--base", default=None, help="Explicit image base (hex)")
    parser.add_argument("--va", default=None, help="Target function start VA (hex)")
    parser.add_argument("--end-va", default=None, help="Target function end VA (hex)")
    parser.add_argument("--func", default=None, help="Function name lookup (config or CSV)")
    parser.add_argument("--symbol", default=None, help="COFF symbol name or substring")
    parser.add_argument("--compiler", default=tm.DEFAULT_COMPILER, help=f"VC6 compiler dir (default: {tm.DEFAULT_COMPILER})")
    parser.add_argument("--flags", action="append", default=None, help="Compiler flags (repeatable or space-separated)")
    parser.add_argument("-I", "--include", dest="includes", action="append", type=Path, default=[], help="Extra include dir")
    parser.add_argument("--runner", choices=("auto", "wibo", "wine"), default=tm.DEFAULT_RUNNER)
    parser.add_argument("--align-mode", choices=("struct", "stack"), default="struct")
    parser.add_argument("--all-slots", action="store_true", help="Include matched slots in output")
    parser.add_argument("--json", action="store_true", help="Emit JSON report")
    args = parser.parse_args()

    if args.wip or args.wip_manifest is not None:
        manifest_path = args.wip_manifest or (
            tm.DECOMP_ROOT / "src" / args.target / "wip" / "manifest.json"
        )
        filters = [str(p) for p in args.sources] or None
        with tempfile.TemporaryDirectory(prefix="stack-slots-wip-") as tmp_dir:
            wip_results = tm.run_wip_manifest(
                manifest_path,
                filters=filters,
                no_warm=True,
                runner=args.runner,
                work_dir=Path(tmp_dir),
            )
            first = wip_results[0]
            if first.result.error or not first.result.obj_path or not first.result.symbol:
                print(f"Compile failed for {first.source}: {first.result.error}", file=sys.stderr)
                return 1
            cod_text = tm.emit_facs(
                Path(first.result.source_path),
                compiler=first.compiler,
                flags=first.flags,
                include_dirs=first.include_dirs,
                target=first.spec.target,
                symbol_substr=first.result.symbol,
                no_warm=True,
                runner=args.runner,
            )
            orig = tm.load_target_bytes(first.spec)
            funcs, relocs = diff_func.parse_obj_functions(Path(first.result.obj_path))
            comp = diff_func.strip_nop_pad(funcs[first.result.symbol])
            mask = relocs.get(first.result.symbol, set())
            o_insns = tm.disassemble_bytes(orig, first.spec.va)
            c_insns = tm.disassemble_bytes(comp, first.spec.va, mask)
            report = compare_stack_slots(
                first.spec, o_insns, c_insns, cod_text, align_mode=args.align_mode
            )
    else:
        if not args.sources:
            parser.error("provide a source file or --wip")
        src_path = args.sources[0]
        va = tm._parse_hex_int(args.va) if args.va else None
        end_va = tm._parse_hex_int(args.end_va) if args.end_va else None
        base = tm._parse_hex_int(args.base) if args.base else None
        flags: list[str] | None = None
        if args.flags:
            flags = []
            for entry in args.flags:
                flags.extend(shlex.split(entry))
        spec = tm.resolve_target(
            args.target,
            dll_path=args.dll,
            base=base,
            va=va,
            end_va=end_va,
            func=args.func,
        )
        with tempfile.TemporaryDirectory(prefix="stack-slots-cli-") as tmp_dir:
            res = tm.eval_variants(
                [(str(src_path), src_path)],
                spec,
                symbol=args.symbol,
                compiler=args.compiler,
                flags=flags,
                include_dirs=args.includes,
                no_warm=True,
                runner=args.runner,
                work_dir=Path(tmp_dir),
            )[0]
            if res.error or not res.obj_path or not res.symbol:
                print(f"Compile failed for {src_path}: {res.error}", file=sys.stderr)
                return 1
            cod_text = tm.emit_facs(
                src_path,
                compiler=args.compiler,
                flags=flags,
                include_dirs=args.includes,
                target=spec.target,
                symbol_substr=res.symbol,
                no_warm=True,
                runner=args.runner,
            )
            orig = tm.load_target_bytes(spec)
            funcs, relocs = diff_func.parse_obj_functions(Path(res.obj_path))
            comp = diff_func.strip_nop_pad(funcs[res.symbol])
            mask = relocs.get(res.symbol, set())
            o_insns = tm.disassemble_bytes(orig, spec.va)
            c_insns = tm.disassemble_bytes(comp, spec.va, mask)
            report = compare_stack_slots(
                spec, o_insns, c_insns, cod_text, align_mode=args.align_mode
            )

    if args.json:
        print(json.dumps(report, indent=2))
    else:
        print(format_stack_report(report, show_all=args.all_slots))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
