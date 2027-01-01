#!/usr/bin/env python3
"""Rebuild the July ledge direction loop in the release function's calling context."""
import argparse
import hashlib
import tempfile
from pathlib import Path

from shineeng_ledge_trial import FLAGS, PRIMARY, ROOT, trial_source
import try_match as tm

JULY = ROOT.parent.parent / "htttest/Bin/ShineEng.dll"
JULY_HASH = "8e0263f0e88fe145de8beef52f8858ff4d1de55854b5390fae681ab911c3ff11"
ENTRY = 0x100a0090


def sources():
    source = PRIMARY.read_text()
    for stage in ("July", "thresholds_only", "near_only", "October", "release"):
        draft = source if stage == "release" else trial_source(source)
        if stage in ("July", "thresholds_only"):
            start = draft.index("        if (length < 64)")
            end = draft.index("        } else { \\\n            { float d", start)
            draft = draft[:start] + draft[end:].replace("} else {", "if (length >= 64) {", 1)
            start = draft.index("            if (best < 0 && haveNear)")
            draft = draft[:start] + draft[draft.index("            if (best > 0)", start):]
            draft = draft.replace("nearPoint[3], ", "").replace("            bool haveNear = false;\n", "")
        threshold = "-0.1"
        if stage in ("July", "near_only"):
            threshold = "0.2"
            start = draft.index("#define TRY_DROP_D")
            end = draft.index("#endif", start)
            draft = draft[:start] + draft[start:end].replace("-0.1", threshold) + draft[end:]
        yield stage + "_primary", draft

        # Share only the two selection actions. VC6 decides where to share
        # the projection and comparison; there is no label at the multiply.
        start = draft.index("                if (alignment > 0.75)")
        end = draft.index("                update;", start) + len("                update;")
        draft = draft[:start] + """                if (alignment > 0.75) goto won; \\
                goto comparePoint;""" + draft[end:]
        draft = draft.replace("threshold, update)", "threshold)")
        start = draft.index("                if (!side)")
        end = draft.index("#endif", start) + len("#endif")
        yield stage + "_shared", draft[:start] + f"""                if (!side) {{ TRY_DROP_D(1, 0, {threshold}); }}
                else if (side == 0x40) {{ TRY_DROP_D(-1, 0, 0.2); }}
                else if (side == 0x80) {{ TRY_DROP_D(0, 1, {threshold}); }}
                else if (side == 0xc0) {{ TRY_DROP_D(0, -1, {threshold}); }}
                continue;
won:
                best = 1;
                CopyPoint(chosen, point);
                break;
comparePoint:
                KEEP_BETTER_POINT();""" + draft[end:]


def dispatch(data):
    code = tm.disassemble_bytes(data, ENTRY)
    start, = [t.offset for t in code if t.mnemonic == "and" and t.operands == "eax,0xc0"]
    arms = [i for i, t in enumerate(code) if t.offset > start and t.mnemonic == "cmp"
            and t.operands in ("eax,0x40", "eax,0x80", "eax,0xc0")][:3]
    if [code[i].operands for i in arms] != ["eax,0x40", "eax,0x80", "eax,0xc0"]:
        raise ValueError("unrecognized side dispatch")
    return code, start, arms


def loop(code, start, arms):
    # End after the final increment/backedge, not the earlier best-update edge.
    end = next(t.offset + len(t.raw) for i, t in enumerate(code) if i > arms[-1]
               and t.mnemonic == "jmp" and code[i-1].mnemonic == "inc"
               and int(t.operands, 16) < ENTRY + start)
    region = [t for t in code if start <= t.offset < end]
    branches = {(t.offset-start, t.mnemonic, len(t.raw)): int(t.operands, 16)-ENTRY-start
                for t in region if t.mnemonic.startswith("j")}
    return end-start, len(region), branches


def report(label, data, reference):
    code, start, arms = dispatch(data)
    by_offset = {t.offset: t for t in code}
    edges = []
    # Show the last two instructions before each next arm. For variants
    # with reordered tails those jumps can be loop exits or near paths.
    for side, i in zip(("+X", "-X"), arms):
        for t in code[i-2:i]:
            if t.mnemonic.startswith("j"):
                dest = int(t.operands, 16) - ENTRY
                edges.append(f"{side} +{t.offset:#x} {t.mnemonic} → +{dest:#x} ({by_offset[dest].text})")
    print(f"{label} (dispatch +{start:#x}): {', '.join(edges)}")
    if label.startswith("July"):
        size, count, actual = loop(code, start, arms)
        shared = actual.keys() & reference.keys()
        print(f"  {size} bytes, {count} instructions, {len(actual)} branches; "
              f"{len(shared)}/{len(reference)} branch positions, mnemonics and widths agree; "
              f"{sum(actual[k] == reference[k] for k in shared)} also agree on relative target")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--july", type=Path, default=JULY)
    parser.add_argument("--compiler", default="msvc6.0")
    args = parser.parse_args()
    image = args.july.read_bytes()
    if hashlib.sha256(image).hexdigest() != JULY_HASH:
        raise ValueError("expected the July 2000 ShineEng.dll")
    offset = ENTRY - 0x10000000  # .text file offset == RVA
    data = image[offset:offset+0xd64]
    _, _, reference = loop(*dispatch(data))
    report("July DLL", data, reference)
    variants = dict(sources())
    spec = tm.resolve_target("ShineEng", va=0x100daad0)
    with tempfile.TemporaryDirectory() as tmp:
        results = tm.eval_variants(list(variants.items()), spec, compiler=args.compiler,
                                   flags=FLAGS, work_dir=Path(tmp))
        for result in sorted(results, key=lambda r: list(variants).index(r.label)):
            if result.error:
                raise RuntimeError(result.error)
            obj = tm.diff_func.parse_obj_functions(Path(result.obj_path))[0][result.symbol]
            report(result.label, obj, reference)


if __name__ == "__main__":
    main()
