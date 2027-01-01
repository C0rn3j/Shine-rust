#!/usr/bin/env python3
"""Bound the possible credit donors in the primary ledge draft's first exit visit."""
import argparse
from collections import Counter
from dataclasses import replace
from itertools import permutations, product
import json
from pathlib import Path

from shineeng_ledge_probe import check_targets, signature
from vc6_cross_jump import equal
from vc6_optimizer import Optimizer, Tuple, replay_phases


TAILS = (896, 747, 604, 589)
PLAN = ((604, 747), (589, 747), (747, 896))


def schedules(live=TAILS):
    """Relax C2's anchor order: allow any remaining pair after each merge."""
    if len(live) == 1:
        yield ()
        return
    for candidate, anchor in permutations(live, 2):
        for rest in schedules(tuple(n for n in live if n != candidate)):
            yield ((candidate, anchor), *rest)


class Primary(Optimizer):
    plan = None
    seed = 0
    cuts = None
    placement = None

    def visit_label(self, i, t):
        if t.id != 905 or self.plan is None or self.cuts is not None:
            return super().visit_label(i, t)
        if self.placement:
            chain, targets = self.placement
            self.chain[self.chain.index(390):self.chain.index(936)+1] = chain
            for n, target in zip((433, 565, 723, 869), targets):
                self.nodes[n].target = target
        self.destination = t.id
        self.order = [n for n in self.refs[905] if n in self.nodes and self.nodes[n].target == 905]
        if self.order != [896, 709, 550, 419, 747, 854, 604, 589]:
            raise ValueError(f"unexpected primary exit order: {self.order}")
        self.marks = dict.fromkeys(self.order, 0)
        self.round = 0
        for n in self.order:
            self.nodes[n].credit = 0
        self.cuts = []
        for candidate, anchor in self.plan:
            if (candidate, anchor) == (589, 747) and self.seed:
                # Diagnostic lower bound only; C2 must earn this in a real visit.
                self.nodes[747].credit = self.seed
            start = len(self.events)
            self.pair(candidate, anchor)
            merges = [e for e in self.events[start:] if e["event"] == "merge"]
            if not merges:
                break
            m, = merges
            self.cuts.append((m["start_after"], m["target_after"], m["credit"]))
            if m["removed"] != candidate:
                break
        # Resume normal sweeps for the near references, success exit and layout.
        return bool(self.cuts)


def placements(base, goal, run):
    """Test local donor feasibility; do not infer C++ reachability from a hit."""
    # This is the live stream just before processing 905. The fourth copy
    # now ends with 896, after the x87 cleanup blocks have been combined.
    blocks = [list(range(n, n+15)) for n in (575, 590, 733, 879)]
    blocks[-1][-1] = 896
    moved = {n for block in blocks for n in block}
    fixed = [i for i in base.chain if 390 <= i <= 936 and i not in moved]
    totals = Counter()
    for counts in product(range(5), repeat=4):
        if sum(counts) != 4:
            continue
        chain = fixed.copy()
        remaining = blocks.copy()
        for size, before in zip(counts, (443, 605, 748, 894)):
            pos = chain.index(before)
            chain[pos:pos] = [n for block in remaining[:size] for n in block]
            del remaining[:size]
        # The four copies are identical. Keep their physical order fixed
        # and enumerate the assignment of all four incoming branches.
        for targets in permutations((575, 590, 733, 879)):
            opt = Optimizer([replace(base.nodes[n]) for n in chain], base.refs)
            for n, target in zip((433, 565, 723, 869), targets):
                opt.nodes[n].target = target
            opt.destination = 905
            opt.order = list(TAILS)
            opt.marks = dict.fromkeys(TAILS, 0)
            totals["layouts"] += 1
            for path in explore(opt, totals, ()):
                full = run(tuple(step[:2] for step in path), placement=(chain, targets))
                if full.cuts != [step[2:] for step in path]:
                    raise ValueError("local and full sweep disagree")
                rows = signature(full)
                totals["matches"] += rows == goal
                totals[f"{len(rows)} emitting tuples"] += 1
                totals["anchor reused as candidate"] += path[-2][1] == path[-1][0]
                totals["third projection folded into fourth"] += any(
                    e["event"] == "merge" and (e["start_after"], e["target_after"]) == (709, 856)
                    for e in full.events)
                if totals["third with outer exits"] == 1 or rows == goal:
                    print("Placement, targets, pairs and cuts:", counts, targets, path)
    print("Local placement search:", dict(totals))


def explore(opt, totals, history):
    # Keep both outer success exits for their subsequent 442 -> 878 merge.
    # Stop at the desired cut, or once the candidate/anchor prefix is gone.
    for candidate, anchor in permutations(opt.order, 2):
        child = Optimizer([replace(opt.nodes[n]) if opt.nodes[n].kind == 17 else opt.nodes[n]
                           for n in opt.chain], opt.refs)
        child.destination = 905
        child.order = opt.order.copy()
        child.marks = dict.fromkeys(child.order, 0)
        child.pair(candidate, anchor)
        totals["pairs"] += 1
        if not {442, 878, 557, 715} <= child.nodes.keys():
            continue
        if child.events[-1]["event"] != "merge":
            continue
        cut = child.events[-1]
        path = (*history, (candidate, anchor, cut["start_after"], cut["target_after"], cut["credit"]))
        if (cut["start_after"], cut["target_after"]) == (557, 715):
            totals["third with outer exits"] += 1
            yield path
        elif len(child.order) > 1:
            yield from explore(child, totals, path)


def analyze(events, search=False):
    replay_phases(events)
    entry = next(e for e in events if e["event"] == "phase")
    widths = {e["id"]: e["length"] for e in events if e["event"] == "length"}
    rows = [Tuple(**t, length=widths.get(t["id"])) for t in entry["stream"]]
    if len(rows) <= 932 or rows[402].target != 420 or rows[692].target != 710:
        raise ValueError("expected primary ledge draft")
    for start in (434, 566, 870):
        for k in range(7):
            source, copy = rows[724+k], rows[start+k]
            if not equal(source, copy) or source.length is None:
                raise ValueError("unexpected best-point copy")
            copy.length = source.length

    def run(plan=None, seed=0, placement=None):
        opt = Primary([replace(t) for t in rows], entry["orders"])
        opt.plan, opt.seed, opt.placement = plan, seed, placement
        list(opt.optimize())
        opt.layout()
        return opt

    goal = signature(run())
    if len(goal) != 1375 or goal[370][-1] != 674 or goal[467][-1] != 679:
        raise ValueError("unexpected primary branch positions")
    goal[467] = (*goal[467][:-1], 576)
    counts = Counter()
    donors = Counter()
    for plan in schedules():
        opt = run(plan)
        cuts = [(a, b) for a, b, _ in opt.cuts]
        counts["tried"] += 1
        counts["complete"] += len(cuts) == 3
        counts["matched"] += signature(opt) == goal
        if (557, 715) in cuts:
            counts["third"] += 1
            donors[tuple(opt.cuts[:cuts.index((557, 715))])] += 1
            counts["fourth lost"] += 878 not in opt.nodes
    print(dict(counts))
    for prior, count in donors.items():
        print(f"Prior cuts (candidate, anchor, credit): {prior}: {count}")
    for seed in (0, 1, 21):
        opt = run(PLAN, seed)
        print(f"Diagnostic seed {seed}: {opt.cuts}; emitting tuples match: {signature(opt) == goal}")
        if seed and signature(opt) == goal:
            check_targets(opt, ((402, 857, 864), (589, 716, 718)))
    if search:
        class Capture(Optimizer):
            def visit_label(self, i, t):
                if t.id == 905:
                    placements(self, goal, run)
                    self.visit_label = super().visit_label
                return super().visit_label(i, t)
        Capture([replace(t) for t in rows], entry["orders"]).sweep()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("trace", type=Path, help="primary --phases JSONL")
    parser.add_argument("--search", action="store_true", help="rearrange the four comparison tails")
    args = parser.parse_args()
    analyze(list(map(json.loads, args.trace.read_text().splitlines())), args.search)
