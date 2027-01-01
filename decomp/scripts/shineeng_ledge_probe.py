#!/usr/bin/env python3
"""Test how long the outer ledge draft needs its extra positive projection."""
import argparse
import json
from pathlib import Path

import try_match as tm
from vc6_optimizer import Optimizer, Tuple, replay_phases


def simulate(events, lifetime):
    entry = next(e for e in events if e["event"] == "phase")
    widths = {e["id"]: e["length"] for e in events if e["event"] == "length"}
    opt = Optimizer([Tuple(**t, length=widths.get(t["id"])) for t in entry["stream"]],
                    entry["orders"])
    if (opt.nodes[402].target != 828 or opt.nodes[818].op != 0x46
            or opt.nodes[819].op != 0x46 or opt.nodes[828].fixed
            or [t.id for t in opt.incoming(828)] != [402]):
        raise ValueError("expected the outer draft's initial tuple numbering")
    if lifetime is not None:
        # Model a shared multiply after the fourth direction's sign change.
        opt.retarget(opt.nodes[402], opt.label(opt.chain.index(819)))
        # Stand in for a live predecessor. This is a counterfactual, not a
        # claim that C2 marks the label fixed in the compiled source.
        opt.nodes[828].fixed = lifetime > 0
    for sweep, _ in enumerate(opt.optimize(), 1):
        if sweep == lifetime:
            opt.nodes[828].fixed = False
    opt.layout()
    return opt


def signature(opt):
    """Compare every emitting tuple and resolve targets past zero-width labels."""
    positions = {}
    rows = []
    for n in opt.chain:
        positions[n] = len(rows)
        if opt.nodes[n].emits:
            rows.append(opt.nodes[n])
    return [(t.kind, t.op, t.typ, t.cond, t.fixed, t.dst,
             t.src if t.target is None else t.src[1:], positions.get(t.target)) for t in rows]


def check_targets(opt):
    spec = tm.resolve_target("ShineEng", va=0x100daad0)
    code = tm.disassemble_bytes(tm.load_target_bytes(spec), spec.va)
    jumps = [i for i, ins in enumerate(code) if ins.mnemonic.startswith("j")]
    branches = [n for n in opt.chain if opt.nodes[n].kind == 17 and opt.nodes[n].op != 0x18c]
    mapping = dict(zip(branches, jumps, strict=True))
    for source, target, following in [(402, 819, 826), (566, 678, 680)]:
        # Only these two short x87 runs have one instruction per real tuple.
        start = opt.chain.index(opt.nodes[source].target)
        run = [n for n in opt.chain[start:opt.chain.index(following)] if opt.nodes[n].emits]
        if not run or run[0] != target:
            raise ValueError(f"unexpected target for {source}: {run}")
        ins = code[mapping[source]]
        dest = code[mapping[following] - len(run)].offset
        if int(ins.operands, 16) != spec.va + dest:
            raise ValueError(f"tuple {source} predicts +{dest:#x}, DLL has {ins.operands}")
        print(f"  tuple {source} -> {target}: DLL +{ins.offset:#x} -> +{dest:#x}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("trace", type=Path, help="outer WIP draft --phases JSONL")
    args = parser.parse_args()
    events = list(map(json.loads, args.trace.read_text().splitlines()))
    if sum(e["event"] == "function" for e in events) != 1:
        parser.error("select just the ledge function with --min-tuples 1000")
    replay_phases(events)
    original = signature(simulate(events, None))
    for lifetime in range(3):
        opt = simulate(events, lifetime)
        rows = signature(opt)
        cuts = [e["count"] for e in opt.events if e["event"] == "unreachable" and e["after"] == 827]
        print(f"Keep 828 for {lifetime} sweeps: {len(rows)} emitting tuples; cuts after 827: {cuts}")
        if lifetime == 2:
            changes = [i for i, (x, y) in enumerate(zip(original, rows, strict=True)) if x != y]
            if changes != [370] or original[370][:-1] != rows[370][:-1]:
                raise ValueError(f"unexpected tuple changes: {changes}")
            check_targets(opt)


if __name__ == "__main__":
    main()
