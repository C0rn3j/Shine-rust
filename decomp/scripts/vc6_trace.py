#!/usr/bin/env python3
"""Rank source variants and trace VC6 SP4 cross-jumps under GDB/wibo."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile

import try_match as tm

ROOT = Path(__file__).resolve().parents[1]
BIN = ROOT / "tools/msvc6.4/Bin"
C2_HASH = "5649bd68ed833fcf4396c4a0a834e94ab1ec162316b3cbc3d8a9beabdc54e517"
FLAGS = ["/nologo", "/c", "/O2", "/G5", "/GX", "/EHc-"]


def size_test(counted, candidate, anchor, threshold=20, split=False):
    """SP4 size-tested path only. Return (score, new anchor credit or None)."""
    score = counted + max(candidate, anchor)
    if score <= threshold and not split:
        return score, None
    return score, max(threshold, score + anchor) & 0xffff


def simulate(order, lengths):
    """Predict survivors for fixed common suffix lengths keyed by (candidate, anchor).

    Assumes no swaps, internal jumps, or changing suffixes. Missing pairs do
    not match. Lengths must already stop at the first total >= 20 bytes.
    """
    credits = dict.fromkeys(order, 0)
    for index, anchor in enumerate(order):
        if anchor not in credits:
            continue
        for candidate in order[index + 1:]:
            key = candidate, anchor
            if candidate not in credits or key not in lengths:
                continue
            score, credit = size_test(lengths[key], credits[candidate], credits[anchor])
            if credit is not None:
                credits[anchor] = credit
                del credits[candidate]
                yield candidate, anchor, score, credit


def check_credits(events):
    """Validate successful size-tested merges against observed incoming credits."""
    pair = size = None
    checked = 0
    for event in events:
        if event["event"] == "pair":
            pair, size = event, None
        elif event["event"] == "size":
            size = event
        elif event["event"] == "merge" and size and pair:
            credits = pair["credits"]
            counted = size["score"] - max(credits)
            _, expected = size_test(counted, *credits, threshold=size["threshold"], split=True)
            if counted < 0 or event["credit"] != expected:
                raise ValueError(f"Unexpected credit: {pair}, {size}, {event}")
            checked += 1
            pair = size = None
    return checked


def variants(paths, ledge=False):
    seen = set()
    for path in paths:
        source = path.read_text()
        options = [("base", source)]
        if ledge:
            guard = "if (!side) { KEEP_BETTER_POINT(); continue; }"
            arm = "TRY_DROP_D(0, 1, -0.1, KEEP_BETTER_POINT());"
            if source.count(guard) != 1 or source.count(arm) != 1:
                raise ValueError(f"{path}: expected the primary ledge draft")
            for reverse in (False, True):
                for early in (False, True):
                    text = source.replace(guard, guard.replace("!side", "side")) if reverse else source
                    if early:
                        text = text.replace(arm, arm + " continue;")
                    options.append((f"reverse{int(reverse)}-continue{int(early)}", text))
        for name, text in options:
            digest = hashlib.sha256(text.encode()).hexdigest()
            if digest not in seen:
                seen.add(digest)
                yield f"{path}:{name}", text, digest


def trace(path, obj, includes, minimum, watch):
    def win(p):
        return "Z:" + str(p.resolve()).replace("/", "\\")

    cmd = ["gdb", "-nx", "-q", "-batch", "-ex", "set confirm off",
           "-ex", "handle SIGSEGV nostop noprint pass", "-ex", "starti",
           "-ex", "source scripts/vc6_trace_gdb.py", "-ex", "continue",
           "-ex", "quit $_exitcode", "--args", "wibo", str(BIN / "CL.EXE"),
           *FLAGS, *("/I" + win(p) for p in includes), "/Fo" + win(obj), win(path)]
    proc = subprocess.run(cmd, cwd=ROOT, text=True, stdout=subprocess.PIPE,
                          stderr=subprocess.STDOUT, timeout=120,
                          env=dict(os.environ, C2_MIN=str(minimum), C2_WATCH=str(watch)))
    events = [json.loads(line[3:]) for line in proc.stdout.splitlines() if line.startswith("C2 ")]
    if (proc.returncode or not obj.exists() or "Python Exception" in proc.stdout
            or "Traceback" in proc.stdout or not events):
        raise RuntimeError(f"Trace failed or no function met --min-tuples:\n{proc.stdout[-2000:]}")
    if watch >= 0 and not any(e["event"] == "write" for e in events):
        raise RuntimeError(f"No predecessor changes observed for tuple {watch}")
    return events


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("sources", nargs="+", type=Path)
    parser.add_argument("--target", default="ShineEng")
    parser.add_argument("--va", required=True, type=lambda s: int(s, 0))
    parser.add_argument("--top", type=int, default=1)
    parser.add_argument("--min-tuples", type=int, default=1)
    parser.add_argument("--watch", type=int, default=-1, help="watch one tuple's prev instead of merges")
    parser.add_argument("--ledge", action="store_true", help="generate ledge dispatch and exit variants")
    parser.add_argument("--out", type=Path, required=True, help="new directory for ranked sources and traces")
    args = parser.parse_args()
    if args.top < 1 or args.min_tuples < 1:
        parser.error("--top and --min-tuples must be positive")
    if hashlib.sha256((BIN / "c2.dll").read_bytes()).hexdigest() != C2_HASH:
        parser.error("unsupported c2.dll; trace addresses require the bundled VC6 SP4 build")
    spec = tm.resolve_target(args.target, va=args.va)
    cases = {digest: (label, text) for label, text, digest in variants(args.sources, args.ledge)}
    includes = list(dict.fromkeys(p.resolve().parent for p in args.sources))
    args.out.mkdir(parents=True)
    with tempfile.TemporaryDirectory() as tmp:
        results = tm.eval_variants([(key, text) for key, (_, text) in cases.items()], spec,
                                   flags=FLAGS, compiler="msvc6.4", runner="wibo",
                                   include_dirs=includes, work_dir=Path(tmp))
        ranking = [dict(source=cases[r.label][0], sha256=r.label, diffs=r.masked_diffs,
                        delta=r.len_delta, error=r.error) for r in results]
        (args.out / "ranking.json").write_text(json.dumps(ranking, indent=2) + "\n")
        for r in results:
            if r.error:
                raise RuntimeError(f"{cases[r.label][0]}: {r.error}")
        for n, result in enumerate(results[:args.top], 1):
            name, text = cases[result.label]
            src = args.out / f"{n}.cpp"
            src.write_text(text)
            obj = Path(tmp) / f"traced{n}.obj"
            events = trace(src, obj, [*includes, ROOT / "include", ROOT / "src" / args.target],
                           args.min_tuples, args.watch)
            def body(path):
                return tm.diff_func.parse_obj_functions(Path(path))[0][result.symbol]
            if body(obj) != body(result.obj_path):
                raise RuntimeError(f"{name}: traced code differs from ranked object")
            log = src.with_suffix(".jsonl")
            log.write_text("".join(json.dumps(e) + "\n" for e in events))
            checked = check_credits(events)
            print(f"{name}: {result.masked_diffs} masked differences, {checked} credits checked, "
                  f"{len(events)} events in {log}")


if __name__ == "__main__":
    main()
