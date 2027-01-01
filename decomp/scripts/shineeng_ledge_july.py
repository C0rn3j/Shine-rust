#!/usr/bin/env python3
"""Verify July's direction loop and compare it with later ledge implementations."""
import argparse
import hashlib
import struct
import tempfile
from pathlib import Path

from shineeng_ledge_trial import FLAGS, PRIMARY, ROOT, trial_source
import try_match as tm
from verify_rendogl import read_coff

JULY = ROOT.parent.parent / "htttest/Bin/ShineEng.dll"
JULY_HASH = "8e0263f0e88fe145de8beef52f8858ff4d1de55854b5390fae681ab911c3ff11"
ENTRY = 0x100a0090
FIXTURE = Path(__file__).parent / "fixtures/shineeng_ledge_july.cpp"
LITERALS = {
    0x10102008: ("f", 64), 0x10102010: ("f", -1), 0x10102050: ("d", 0.75),
    0x101020b0: ("f", 0), 0x101020b4: ("f", 1), 0x10102210: ("d", 0.2),
    0x10102238: ("f", 40),
}


def verify_loop(result, image):
    """Resolve only COFF DIR32 references to independently verified FP literals."""
    literals = {}
    for va, (fmt, value) in LITERALS.items():
        raw = struct.pack("<" + fmt, value)
        if not image.startswith(raw, va - 0x10000000):
            raise ValueError(f"unexpected July literal at {va:#x}")
        literals[raw] = va
    sections, names = read_coff(Path(result.obj_path))
    (section, offset), = [(s, off) for name, s, off in names.values()
                          if name == result.symbol and s > 0]
    obj, relocs = sections[section]
    _, dispatch_offset, _ = dispatch(obj[offset:])
    start = offset + dispatch_offset - (0x48b - 0x3ec)
    size = 0x8d1 - 0x3ec
    code = bytearray(obj[start:start+size])
    count = 0
    for pos, index, kind in relocs:
        if start <= pos < start + size:
            name, sec, add = names[index]
            if kind != 6 or not name.startswith("__real@") or sec <= 0 or add:
                raise ValueError(f"unexpected loop relocation: {name}")
            if obj[pos:pos+4] != bytes(4):
                raise ValueError(f"unexpected addend at {pos:#x}")
            struct.pack_into("<I", code, pos-start, literals[sections[sec][0]])
            count += 1
    original = ENTRY - 0x10000000 + 0x3ec
    if count != 37 or code != image[original:original+size]:
        raise ValueError(f"July loop mismatch ({count} relocations)")
    print(f"July +0x3ec..+0x8d1: {size} exact bytes after {count} literal relocations")


def historical_stages():
    """Keep the July search and vary only the thresholds and near-point handling."""
    source = FIXTURE.read_text()
    for thresholds, near in ((False, False), (True, False), (False, True), (True, True)):
        text = source.replace("dy, project)", "dy, project, closeProject, threshold)")
        limit = "-0.1" if thresholds else "0.2"
        text = text.replace("if (alignment >= 0.2)", "if (alignment >= threshold)")
        text = text.replace("if (alignment >= threshold)", f"if (alignment >= {limit})", 1)
        for pair in ("1, 0", "-1, 0", "0, 1", "0, -1"):
            project = "DIRECT()" if pair == "0, 1" else "PROJECT()"
            far = "0.2" if pair == "-1, 0" else limit
            text = text.replace(f"TRY_DROP({pair}, {project})",
                                f"TRY_DROP({pair}, {project}, {project}, {far})")
        if near:
            text = text.replace("if (length >= 64) {", f"""if (length < 64) {{ \\
            closeProject; \\
            if (alignment >= {limit}) {{ CopyPoint(nearPoint, point); haveNear = true; }} \\
        }} else {{""")
            text = text.replace("        for (int slot", """        Point nearPoint;
        bool haveNear = false;
        for (int slot""")
            text = text.replace("        if (best > 0) {", """        if (best < 0 && haveNear) {
            best = 1;
            CopyPoint(chosen, nearPoint);
        }
        if (best > 0) {""")
        yield f"j{int(thresholds)}{int(near)}", text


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
    parser.add_argument("--stages", type=Path, help="write four trace inputs to a new directory")
    args = parser.parse_args()
    image = args.july.read_bytes()
    if hashlib.sha256(image).hexdigest() != JULY_HASH:
        raise ValueError("expected the July 2000 ShineEng.dll")
    offset = ENTRY - 0x10000000  # .text file offset == RVA
    data = image[offset:offset+0xd64]
    _, _, reference = loop(*dispatch(data))
    report("July DLL", data, reference)
    variants = {"July_fixture": FIXTURE.read_text(), **dict(historical_stages()), **dict(sources())}
    spec = tm.resolve_target("ShineEng", va=0x100daad0)
    with tempfile.TemporaryDirectory() as tmp:
        results = tm.eval_variants(list(variants.items()), spec, compiler=args.compiler,
                                   flags=FLAGS, work_dir=Path(tmp))
        for result in sorted(results, key=lambda r: list(variants).index(r.label)):
            if result.error:
                raise RuntimeError(result.error)
            if result.label in ("July_fixture", "j00"):
                verify_loop(result, image)
            obj = tm.diff_func.parse_obj_functions(Path(result.obj_path))[0][result.symbol]
            report(result.label, obj, reference)
    if args.stages:
        args.stages.mkdir(parents=True)
        for label, text in historical_stages():
            (args.stages / f"{label}.cpp").write_text(text)


if __name__ == "__main__":
    main()
