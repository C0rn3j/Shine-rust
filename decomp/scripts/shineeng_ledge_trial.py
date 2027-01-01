#!/usr/bin/env python3
"""Compare the ledge direction loop with Trial-LT after restoring hardware sqrt."""
import argparse
import hashlib
from pathlib import Path
import tempfile

import try_match as tm
from vc6_trace import FLAGS, ROOT


PRIMARY = ROOT / "scripts/fixtures/ideal_bot_ledge_drop_wip.cpp"
TRIAL = ROOT.parent.parent / "NMG-archive/Trial-LT/Bin/ShineEng.dll"
TRIAL_HASH = "5641f939ba9288c59ec4a1a7422bd3f292087d742352b87f9c81db8d9adcba96"
ENTRY = 0x100b39a0
START = 0x414
STOP = 0x889


def trial_source(source):
    # Change just the two normalization operations in the direction macro.
    for old, new in [
        ("static inline float Normalize3Len(float* v) {",
         'extern "C" double __cdecl sqrt(double);\n#pragma intrinsic(sqrt)\n'
         'static inline float Normalize3Len(float* v) {'),
        ("float length = FastRoot(v[2]", "float length = (float)sqrt(v[2]"),
        ("Normalize3(toGoal);", "Normalize3Len(toGoal);"),
    ]:
        if source.count(old) != 1:
            raise ValueError(f"expected a single {old!r} in the draft")
        source = source.replace(old, new)
    return source


def branches(code):
    # Compare offsets relative to the dispatch. The loop header precedes
    # the dispatch by different amounts in the trial and the modern draft.
    start, = [t.offset for t in code if t.mnemonic == "and" and t.operands == "eax,0xc0"]
    region = [t for t in code if start <= t.offset < start + STOP - START]
    result = {}
    for t in region:
        if t.mnemonic.startswith("j"):
            target = int(t.operands, 16) - ENTRY
            result[t.offset-start] = (t.mnemonic, len(t.raw), target-start)
    return start, len(region), result


def compare(image, source, compiler):
    data = image.read_bytes()
    if hashlib.sha256(data).hexdigest() != TRIAL_HASH:
        raise ValueError("expected the October 2000 Trial-LT ShineEng.dll")
    offset = ENTRY - 0x10000000  # .text file offset == RVA in this image
    original = tm.disassemble_bytes(data[offset:offset+STOP], ENTRY)
    start, count, expected = branches(original)
    if start != START or len(expected) != 39:
        raise ValueError("unexpected trial dispatch")
    spec = tm.resolve_target("ShineEng", va=0x100daad0)
    with tempfile.TemporaryDirectory() as tmp:
        result, = tm.eval_variants([("trial", trial_source(source.read_text()))], spec,
                                   compiler=compiler, flags=FLAGS, work_dir=Path(tmp))
        if result.error:
            raise RuntimeError(result.error)
        obj = tm.diff_func.parse_obj_functions(Path(result.obj_path))[0][result.symbol]
    actual_start, actual_count, actual = branches(tm.disassemble_bytes(obj, ENTRY))
    print(f"{compiler}: dispatch +{actual_start:#x} vs trial +{start:#x}; "
          f"{actual_count}/{count} instructions in equal byte windows")
    if {i: t[:2] for i, t in actual.items()} != {i: t[:2] for i, t in expected.items()}:
        print("Branch positions or opcodes differ; cannot align destinations.")
        return
    print(f"All {len(expected)} branch positions and opcodes agree. Destination differences:")
    for i, (m, _, dest) in expected.items():
        other = actual[i][2]
        if dest != other:
            print(f"  trial +{start+i:#x} {m} +{start+dest:#x}; "
                  f"draft +{actual_start+i:#x} {m} +{actual_start+other:#x}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path, nargs="?", default=PRIMARY)
    parser.add_argument("--trial", type=Path, default=TRIAL)
    parser.add_argument("--compiler", default="msvc6.0")
    parser.add_argument("--emit", type=Path, help="save the trial draft for compiler tracing")
    args = parser.parse_args()
    compare(args.trial, args.source, args.compiler)
    if args.emit:
        with args.emit.open("x") as f:
            f.write(trial_source(args.source.read_text()))
