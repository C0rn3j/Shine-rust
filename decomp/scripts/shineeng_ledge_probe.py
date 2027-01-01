#!/usr/bin/env python3
"""Test how long the outer ledge draft needs its extra positive projection."""
import argparse
from dataclasses import replace
import json
from pathlib import Path

import try_match as tm
from vc6_cross_jump import equal
from vc6_optimizer import Optimizer, Tuple, replay_phases


def initial(events):
    entry = next(e for e in events if e["event"] == "phase")
    widths = {e["id"]: e["length"] for e in events if e["event"] == "length"}
    opt = Optimizer([Tuple(**t, length=widths.get(t["id"])) for t in entry["stream"]],
                    entry["orders"])
    if (opt.nodes[402].target != 828 or opt.nodes[818].op != 0x46
            or opt.nodes[819].op != 0x46 or opt.nodes[828].fixed
            or [t.id for t in opt.incoming(828)] != [402]):
        raise ValueError("expected the outer draft's initial tuple numbering")
    return opt


def simulate(events, lifetime):
    opt = initial(events)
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


def fork(opt, position=866, via=866, inverse=False):
    """Split the positive Y far edge between equivalent projections.

    The repeated condition reads the flags from 654; the optional intermediate
    jump delays threading. Insert both blocks behind existing terminators.
    """
    def insert(before, template, target):
        i = opt.chain.index(before)
        node = replace(opt.nodes[template], id=opt.fresh, target=None)
        opt.fresh += 1
        opt.nodes[node.id] = node
        opt.chain.insert(i, node.id)
        opt.retarget(node, target)
        return node.id

    if opt.nodes[654].target != 672 or opt.nodes[654].typ != 1:
        raise ValueError("unexpected third direction branch")
    opt.retarget(opt.nodes[402], opt.label(opt.chain.index(819)))
    branch = insert(position, 654, 672 if inverse else 828)
    if inverse:
        opt.nodes[branch].typ = 2
    insert(position, 827, 828 if inverse else 672)
    dest = opt.label(opt.chain.index(branch))
    if via is not None:
        hop = insert(via, 827, dest)
        dest = opt.label(opt.chain.index(hop))
    opt.retarget(opt.nodes[654], dest)
    return branch


def compare_reuse(events, goal):
    """Vary the prefix before a second JE, keeping its delayed entry fixed."""
    phase = next(e for e in events if e["event"] == "phase")
    if not any("paired" in t for t in phase["stream"]):
        raise ValueError("recapture --phases with tuple flags & 4")
    for first in (653, 652, 651, 650):
        opt = initial(events)
        if [opt.nodes[i].op for i in range(650, 654)] != [96, 93, 110, 51]:
            raise ValueError("unexpected distance comparison")
        branch = fork(opt)
        # Clone just the indicated suffix, including the original operands.
        # These are optimizer inputs, not executable C++ candidates.
        for i in range(first, 654):
            clone = replace(opt.nodes[i], id=opt.fresh)
            opt.fresh += 1
            opt.nodes[clone.id] = clone
            opt.chain.insert(opt.chain.index(branch), clone.id)
        list(opt.optimize())
        opt.layout()
        bypass = any(e["event"] == "reuse" and e["branch"] == 654 for e in opt.events)
        rows = signature(opt)
        print(f"Repeat {first}..653: bypass={bypass}, {len(rows)} emitting tuples, match={rows == goal}")
        if bypass != (first == 653) or (rows == goal) != bypass:
            raise ValueError("unexpected taken-edge compare reuse")
        if rows == goal:
            check_targets(opt)


def search(events, goal):
    """Try both guard orientations at each far/near exit in the last two arms."""
    base = initial(events)
    sites = [n for i, n in enumerate(base.chain) if 655 <= n <= 907
             and base.nodes[n].kind == 26 and base.at(i-1).jump]
    for delayed in (False, True):
        hits = attempted = 0
        examples = []
        for at in sites:
            for via in sites if delayed else [None]:
                for inverse in (False, True):
                    attempted += 1
                    opt = initial(events)
                    fork(opt, at, via, inverse)
                    # Hoisting can expose a second copy of FNSTSW AX.
                    # Use the measured width only for identical operands.
                    if opt.nodes[540].length is None and equal(opt.nodes[540], opt.nodes[535]):
                        opt.nodes[540].length = opt.nodes[535].length
                    list(opt.optimize())
                    opt.layout()
                    if signature(opt) == goal:
                        hits += 1
                        if len(examples) < 3:
                            examples.append((at, via, inverse))
        print(f"Delayed={delayed}: {hits}/{attempted} matches; "
              f"(guard, hop, inverse) {examples}")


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


def check_targets(opt, runs=((402, 819, 826), (566, 678, 680))):
    spec = tm.resolve_target("ShineEng", va=0x100daad0)
    code = tm.disassemble_bytes(tm.load_target_bytes(spec), spec.va)
    jumps = [i for i, ins in enumerate(code) if ins.mnemonic.startswith("j")]
    branches = [n for n in opt.chain if opt.nodes[n].kind == 17 and opt.nodes[n].op != 0x18c]
    mapping = dict(zip(branches, jumps, strict=True))
    for source, target, following in runs:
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
    parser.add_argument("--search", action="store_true", help="enumerate guard and jump placements")
    parser.add_argument("--reuse", action="store_true", help="test repeated TEST and x87 prefixes")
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
    # Derive the target independently of the protected-label experiment.
    goal = original.copy()
    goal[370] = (*goal[370][:-1], 674)
    if rows != goal:
        raise ValueError("protected simulation did not reach the expected fourth-arm multiply")
    for via in (None, 866):
        opt = initial(events)
        branch = fork(opt, via=via)
        history = []
        for _ in opt.optimize():
            history.append((opt.nodes[654].target, branch in opt.nodes))
        opt.layout()
        matched = signature(opt) == goal
        print(f"Via {via}: (654 target, guard alive) {history}; emitting tuples match: {matched}")
        if via is not None:
            if not matched:
                raise ValueError("ordinary branch replay differs from protected result")
            check_targets(opt)
    if args.reuse:
        compare_reuse(events, goal)
    if args.search:
        search(events, goal)


if __name__ == "__main__":
    main()
