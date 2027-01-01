#!/usr/bin/env python3
"""Rank source variants and trace VC6 SP4 optimizer passes under GDB/wibo."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shlex
import subprocess
import tempfile

import try_match as tm
from vc6_cross_jump import Sweep, Tuple, size_test

ROOT = Path(__file__).resolve().parents[1]
BIN = ROOT / "tools/msvc6.4/Bin"
C2_HASH = "5649bd68ed833fcf4396c4a0a834e94ab1ec162316b3cbc3d8a9beabdc54e517"
FLAGS = ["/nologo", "/c", "/O2", "/G5", "/GX", "/EHc-"]


def pack_locals(objects):
    """Replay SP4's greedy packing and density sort for a frame without parameter slots."""
    slots = []
    conflicts = {}
    for obj in objects:
        if obj["cls"] == 5:
            raise ValueError("parameter reuse requires a separate packing pass")
        index, size = obj["index"], obj["size"]
        conflicts[index] = set(obj["conflicts"])
        for slot in reversed(slots):
            if size <= 2 * slot["size"] and all(
                other not in conflicts[index] and index not in conflicts[other]
                for other in slot["members"]
            ):
                break
        else:
            slot = dict(size=size, refs=0, members=[])
            slots.append(slot)
        slot["members"].append(index)
        slot["size"] = max(slot["size"], size)
        slot["refs"] += obj["refs"]

    def density(slot):
        return slot["refs"] * 1000 // slot["size"]

    # SP4 moves its midpoint pivot to the front and partitions on strict >.
    pending = [(0, len(slots) - 1)] if sum(s["size"] for s in slots) > 128 else []
    while pending:
        lo, hi = pending.pop()
        if lo >= hi:
            continue
        mid = (lo + hi) // 2
        slots[lo], slots[mid] = slots[mid], slots[lo]
        pivot = lo
        for i in range(lo + 1, hi + 1):
            if density(slots[i]) > density(slots[lo]):
                pivot += 1
                slots[i], slots[pivot] = slots[pivot], slots[i]
        slots[lo], slots[pivot] = slots[pivot], slots[lo]
        pending.extend(((lo, pivot - 1), (pivot + 1, hi)))
    for slot in slots:
        slot["members"].sort()
    return slots


def replay(events, order=None, *, lengths=None):
    """Rebuild the first selected label pass using measured instruction lengths."""
    start = next((i for i, e in enumerate(events) if e["event"] == "snapshot"), None)
    if start is None:
        raise ValueError("no snapshot: check --model-label against the order events")
    snap = events[start]
    stream = [Tuple(**row) for row in snap["stream"]]
    nodes = {t.id: t for t in stream}
    expected = []
    for event in events[start+1:]:
        kind = event["event"]
        if kind == "function" or (kind == "order" and
                (event["label"] != snap["label"] or (expected and event["mark"] == 1))):
            break
        if kind == "length":
            nodes[event["id"]].length = event["length"]
        if kind in ("pair", "merge", "length"):
            expected.append(event)
    if order is not None:
        if sorted(order) != sorted(snap["order"]):
            raise ValueError("order must permute the captured unconditional references")
        for ident, length in (lengths or {}).items():
            if nodes[ident].length is not None or not 0 <= length <= 15:
                raise ValueError(f"invalid or already measured width for {ident}")
            nodes[ident].length = length
    elif lengths:
        raise ValueError("supplemental lengths require a proposed order")
    predicted = Sweep(stream, snap["order"] if order is None else order).run()
    if order is None:
        actual = [e for e in predicted if e["event"] != "size"]
        if actual != expected:
            i = next(i for i in range(max(len(actual), len(expected))) if actual[i:i+1] != expected[i:i+1])
            raise ValueError(f"model event {i}: predicted {actual[i:i+1]}, observed {expected[i:i+1]}")
    return predicted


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


def check_local(event):
    """Replay preference, rotating scratch and fallback selection from live constraints."""
    order = event["order"]
    scratch = [i for i in order if i <= 3]
    cursor = scratch[0]
    for row in event["choices"]:
        available = set(range(1, 9)) - set(row["busy"]) - set(row["conflicts"])
        if cursor != row["cursor"]:
            raise ValueError(f'cursor discontinuity at tuple {row["ordinal"]}')
        pos = scratch.index(cursor)
        rotation = scratch[pos:] + scratch[:pos] if event["speed"] else []
        if row["preferred"] in available:
            chosen, reason = row["preferred"], "preferred"
        elif any(i in available for i in rotation):
            chosen = next(i for i in rotation if i in available)
            cursor = scratch[(scratch.index(chosen) + 1) % len(scratch)]
            reason = "rotation"
        elif any(i in available for i in order):
            chosen, reason = next(i for i in order if i in available), "fallback"
        else:
            # A spill, holder move or consumer hoist needs future uses to predict.
            chosen, reason = row["chosen"], "pressure"
        callers = {"preferred": "0x1072ec84", "rotation": "0x1072ebd5", "fallback": "0x1072edf8"}
        if ((chosen, cursor) != (row["chosen"], row["next_cursor"])
                or (reason in callers and row["caller"] != callers[reason])):
            raise ValueError(f"expected register {chosen}, cursor {cursor}: {row}")
        row["reason"] = reason


def check_colors(event):
    """Rebuild SP4's costs. Break signed cost ties by the register class's scan order."""
    for row in event["choices"]:
        costs = [0] * 9
        for neighbour in row["neighbours"]:
            if neighbour["weight"] <= 0:
                continue
            for reg, count in neighbour["prefs"]:
                if reg in neighbour["allowed"]:
                    costs[reg] += count
            if len(neighbour["allowed"]) == 1:
                costs[neighbour["allowed"][0]] += 100 * neighbour["weight"]
        for reg, count in row["prefs"]:
            costs[reg] -= count
        costs = [(cost + 2**31) % 2**32 - 2**31 for cost in costs]
        if costs != row["costs"]:
            raise ValueError(f'global costs differ for {row["ident"]}: {costs} vs {row["costs"]}')
        legal = [i for i in row["order"] if i in row["allowed"]]
        if not legal or min(legal, key=costs.__getitem__) != row["chosen"]:
            raise ValueError(f"global register choice differs: {row}")


def local_fp_rank(ident):
    """SP4 pack_expression_cost for a direct, non-temporary local leaf."""
    folded = (ident >> 16) ^ (ident & 0xffff)
    return 0x10000 | ((folded & 0x7ff) << 5) | (folded >> 11)


def check_x87(event):
    """Check ranked local products and queue prefixes up to each rescore."""
    products = 0
    for ordinal, _, op, sources in event["before_lowering"]:
        if op != 0x16f or len(sources) != 2 or not all(
                kind == 2 and cls == 4 and rank for kind, rank, cls, _ in sources):
            continue
        ranks = [s[1] for s in sources]
        if ranks != [local_fp_rank(s[3]) for s in sources] or ranks[0] < ranks[1]:
            raise ValueError(f"x87 local product rank differs at tuple {ordinal}: {sources}")
        products += 1
    for i, batch in enumerate(event["rounds"]):
        queue = batch["queue"]
        keys = [(r["priority"], r["tie"]) for r in queue]
        if keys != sorted(keys, reverse=True):
            raise ValueError(f"x87 queue order differs in round {i}")
        expected = [r["ident"] for r in queue if r["weight"] > 0 or r["ident"] in batch["spared"]]
        actual = [ident for ident, _ in batch["fits"]]
        if any(not fits for _, fits in batch["fits"][:-1]):
            raise ValueError(f"x87 fit failure without a rescore in round {i}")
        if actual != expected[:len(actual)]:
            raise ValueError(f"x87 fit order differs in round {i}: {actual} vs {expected}")
        if i == len(event["rounds"]) - 1 and len(actual) != len(expected):
            raise ValueError("incomplete x87 fit sequence")
    return products


def trace(path, obj, includes, minimum, watch, model=-1, phases=False, early=False, allocation=False,
          globopt=False, reuse=False, frame=False, frame_refs=False, local=False, colors=False, x87=False,
          flags=FLAGS):
    def win(p):
        return "Z:" + str(p.resolve()).replace("/", "\\")

    cmd = ["gdb", "-nx", "-q", "-batch", "-ex", "set confirm off", "-ex", "set python print-stack full",
           "-ex", "handle SIGSEGV nostop noprint pass", "-ex", "starti",
           "-ex", "source scripts/vc6_trace_gdb.py", "-ex", "continue",
           "-ex", "quit $_exitcode", "--args", "wibo", str(BIN / "CL.EXE"),
           *flags, *("/I" + win(p) for p in includes), "/Fo" + win(obj), win(path)]
    proc = subprocess.run(cmd, cwd=ROOT, text=True, stdout=subprocess.PIPE,
                          stderr=subprocess.STDOUT, timeout=120,
                          env=dict(os.environ, C2_MIN=str(minimum), C2_WATCH=str(watch),
                                   C2_MODEL=str(model), C2_PHASES=str(int(phases)), C2_EARLY=str(int(early)),
                                   C2_ALLOCATION=str(int(allocation)), C2_GLOBOPT=str(int(globopt)),
                                   C2_REUSE=str(int(reuse)), C2_FRAME=str(int(frame or frame_refs)),
                                   C2_FRAME_REFS=str(int(frame_refs)), C2_LOCAL=str(int(local)),
                                   C2_COLORS=str(int(colors)), C2_X87=str(int(x87))))
    events = [json.loads(line[3:]) for line in proc.stdout.splitlines() if line.startswith("C2 ")]
    if (proc.returncode or not obj.exists() or "Python Exception" in proc.stdout
            or "Traceback" in proc.stdout or not events):
        details = "\n".join(line for line in proc.stdout.splitlines() if not line.startswith("C2 "))
        raise RuntimeError(f"Trace failed or no function met --min-tuples:\n{details[-1800:]}\n"
                           f"Captured {len(events)} events: {[e.get('phase') for e in events if 'phase' in e]}")
    if watch >= 0 and not any(e["event"] == "write" for e in events):
        raise RuntimeError(f"No predecessor changes observed for tuple {watch}")
    return events


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("sources", nargs="+", type=Path)
    parser.add_argument("--target", default="ShineEng")
    parser.add_argument("--flags", type=shlex.split, default=FLAGS,
                        help="replace all SP4 flags for ranking and tracing (default: %(default)s)")
    parser.add_argument("--va", required=True, type=lambda s: int(s, 0))
    parser.add_argument("--top", type=int, default=1)
    parser.add_argument("--min-tuples", type=int, default=1)
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument("--watch", type=int, default=-1, help="watch one tuple's prev instead of merges")
    modes.add_argument("--model-label", type=int, default=-1, help="capture and replay one label's first pass")
    modes.add_argument("--phases", action="store_true", help="capture every jump sweep and block layout")
    modes.add_argument("--early", action="store_true", help="trace control flow across lowering and register allocation")
    modes.add_argument("--allocation", action="store_true", help="track inserted jumps through register allocation")
    modes.add_argument("--local", action="store_true", help="record and replay local scratch register choices")
    modes.add_argument("--colors", action="store_true", help="trace global register costs and live range operands")
    modes.add_argument("--x87", action="store_true", help="trace x87 live range queues, fit tests and copy folding")
    modes.add_argument("--frame", action="store_true", help="capture packed stack objects, interference and slot membership")
    modes.add_argument("--frame-refs", action="store_true", help="also record direct frame operand order for vc6_frame.py")
    modes.add_argument("--globopt", action="store_true", help="capture branches and FP literals around global optimization")
    modes.add_argument("--reuse", action="store_true", help="trace taken-edge compare reuse in late jump sweeps")
    parser.add_argument("--ledge", action="store_true", help="generate ledge dispatch and exit variants")
    parser.add_argument("--out", type=Path, required=True, help="new directory for ranked sources and traces")
    args = parser.parse_args()
    if args.top < 1 or args.min_tuples < 1:
        parser.error("--top and --min-tuples must be positive")
    if not any(flag.lower() in ("/c", "-c") for flag in args.flags):
        parser.error("--flags must include /c for an object-only compile")
    if hashlib.sha256((BIN / "c2.dll").read_bytes()).hexdigest() != C2_HASH:
        parser.error("unsupported c2.dll; trace addresses require the bundled VC6 SP4 build")
    spec = tm.resolve_target(args.target, va=args.va)
    cases = {digest: (label, text) for label, text, digest in variants(args.sources, args.ledge)}
    includes = list(dict.fromkeys(p.resolve().parent for p in args.sources))
    args.out.mkdir(parents=True)
    with tempfile.TemporaryDirectory() as tmp:
        # Match the debugger's include search, including sibling .cpp wrappers
        # that the matcher's header overlay deliberately leaves out.
        flags = [*args.flags, *("/I" + tm.build.win_path(p) for p in includes)]
        results = tm.eval_variants([(key, text) for key, (_, text) in cases.items()], spec,
                                   flags=flags, compiler="msvc6.4", runner="wibo",
                                   work_dir=Path(tmp))
        ranking = [dict(source=cases[r.label][0], sha256=r.label, flags=args.flags, diffs=r.masked_diffs,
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
                           args.min_tuples, args.watch, args.model_label, args.phases, args.early, args.allocation,
                           args.globopt, args.reuse, args.frame, args.frame_refs, args.local, args.colors, args.x87,
                           flags=args.flags)
            def body(path):
                return tm.diff_func.parse_obj_functions(Path(path))[0][result.symbol]
            if body(obj) != body(result.obj_path):
                raise RuntimeError(f"{name}: traced code differs from ranked object")
            log = src.with_suffix(".jsonl")
            if args.local:
                for e in events:
                    check_local(e)
            log.write_text("".join(json.dumps(e) + "\n" for e in events))
            if args.x87:
                products = sum(check_x87(e) for e in events)
                count = sum(len(b["fits"]) for e in events for b in e["rounds"])
                summary = f"{products} ranked local products verified, {count} x87 fit tests in verified queue order"
            elif args.colors:
                for e in events:
                    check_colors(e)
                summary = f'{sum(len(e["choices"]) for e in events)} global register choices verified'
            elif args.local:
                choices = [c for e in events for c in e["choices"]]
                pressure = sum(c["reason"] == "pressure" for c in choices)
                summary = f"{len(choices)-pressure} local register choices verified, {pressure} pressure cases"
            elif args.frame or args.frame_refs:
                for e in events:
                    if not e["parameter_slots"] and not any(o["cls"] == 5 for o in e["objects"]):
                        if pack_locals(e["objects"]) != e["slots"]:
                            raise ValueError(f'{e["function"]}: stack packing replay differs; see {log}')
                summary = ", ".join(f'{e["function"]}: {len(e["objects"])} objects in '
                                    f'{len(e["slots"])} slots' for e in events)
            elif args.reuse:
                probes = sum(e["event"] == "compare" for e in events)
                hits = sum(e["event"] == "reuse" for e in events)
                summary = f"{hits}/{probes} taken-edge comparisons bypassed"
            elif args.allocation:
                summary = "tracked jumps: " + ", ".join(
                    f'{e["stage"]}={sum("caller" in b for b in e["branches"].values())}' for e in events)
            elif args.early or args.globopt:
                summary = "branches: " + ", ".join(
                    f'{e["stage"]}={sum(t[0] == 17 for t in e["rows"])}' for e in events)
            elif args.phases:
                from vc6_optimizer import replay_phases
                predicted = replay_phases(events)
                src.with_suffix(".model.json").write_text(json.dumps(predicted, indent=2) + "\n")
                summary = (f'{len(predicted)} transitions verified, '
                           f'{sum(p["widths"] for p in predicted)} widths checked')
            elif args.model_label >= 0:
                predicted = replay(events)
                src.with_suffix(".model.json").write_text(json.dumps(predicted, indent=2) + "\n")
                count = sum(e["event"] == "pair" for e in predicted)
                summary = f"{count} pair{'s' if count != 1 else ''} replayed"
            else:
                summary = f"{check_credits(events)} credits checked"
            print(f"{name}: {result.masked_diffs} masked differences, {summary}, "
                  f"{len(events)} events in {log}")


if __name__ == "__main__":
    main()
