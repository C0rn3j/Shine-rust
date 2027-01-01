#!/usr/bin/env python3
"""Replay a VC6 SP4 EBP frame and search small changes to its reference counts."""
import argparse
from collections import defaultdict
from itertools import combinations, product
import json
from pathlib import Path

from vc6_trace import pack_locals


def aligned(end, size):
    alignment = 1 if size == 1 else 2 if size == 2 else 4
    return (end + alignment - 1) & -alignment


class Frame:
    """Fixed interference, four-byte default alignment, no parameter reuse."""

    def __init__(self, event, start):
        if event.get("event") != "frame" or "references" not in event:
            raise ValueError("use a vc6_trace.py --frame-refs event")
        if event["parameter_slots"] or event["fpo_or_aligned"] or start < 0:
            raise ValueError("requires an EBP frame without parameter slots and a nonnegative start")
        self.start = start
        self.objects = {o["index"]: o for o in event["objects"]}
        self.positions = defaultdict(list)
        for pos, (index, _, _, _) in enumerate(event["references"]):
            self.positions[index].append(pos)
        if any(len(self.positions[i]) != obj["refs"] or not obj["refs"]
               for i, obj in self.objects.items()):
            raise ValueError("incomplete direct reference counts (e.g. alias operands)")
        ordered = self.order({})
        if ordered != event["objects"] or pack_locals(ordered) != event["slots"]:
            raise ValueError("captured object order or packing does not replay")
        self.original = {i: obj["offset"] for i, obj in self.objects.items()}
        if self.offsets({}) != self.original:
            raise ValueError("baseline offsets differ; check --start and frame alignment")

    def order(self, changes):
        # Equal-size objects move ahead of strictly smaller counts only.
        # For a tie, the first object to reach its final count stays first.
        # Additions repeat the last access; deletions remove trailing accesses.
        rows = self.objects.copy()
        for i, delta in changes.items():
            count = rows[i]["refs"] + delta
            if count <= 0:
                raise ValueError(f"change removes object {i}")
            rows[i] = dict(rows[i], refs=count)
        return sorted(rows.values(), key=lambda o: (
            o["size"], -o["refs"], self.positions[o["index"]][min(0, changes.get(o["index"], 0)) - 1]))

    def offsets(self, changes):
        cursor = self.start
        result = {}
        for slot in pack_locals(self.order(changes)):
            size = slot["size"]
            cursor = aligned(cursor + size, size)
            for i in slot["members"]:
                width = self.objects[i]["size"]
                result[i] = -aligned(cursor - size + width, width)
        return result

    def search(self, targets, fixed, candidates, depth):
        """Return all solutions at minimum additional edit count, least collateral movement first."""
        for n in range(depth + 1):
            solutions = []
            for indices in combinations(sorted(set(candidates) - fixed.keys()), n):
                choices = [(-1, 1) if self.objects[i]["refs"] > 1 else (1,) for i in indices]
                for deltas in product(*choices):
                    changes = dict(fixed)
                    changes.update(zip(indices, deltas))
                    offsets = self.offsets(changes)
                    if all(offsets[i] == off for i, off in targets.items()):
                        moved = sum(off != self.original[i] for i, off in offsets.items() if i not in targets)
                        solutions.append((moved, sorted(changes.items())))
            if solutions:
                return sorted(solutions)
        return []


def pair(text):
    a, b = text.split(":")
    return int(a), int(b, 0)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("trace", type=Path)
    parser.add_argument("--event", type=int, default=0, help="zero-based JSONL event")
    parser.add_argument("--start", type=lambda x: int(x, 0), required=True, help="bytes reserved before locals")
    parser.add_argument("--want", type=pair, action="append", default=[], metavar="INDEX:OFFSET")
    parser.add_argument("--change", type=pair, action="append", default=[], metavar="INDEX:DELTA")
    parser.add_argument("--only", type=int, nargs="+", help="limit additional edits to these indices")
    parser.add_argument("--depth", type=int, choices=(0, 1, 2), default=1)
    parser.add_argument("--limit", type=int, default=10)
    args = parser.parse_args()
    try:
        event = json.loads(args.trace.read_text().splitlines()[args.event])
        frame = Frame(event, args.start)
        targets, fixed = dict(args.want), dict(args.change)
        candidates = args.only or list(frame.objects)
        if (set(targets) | set(fixed) | set(candidates)) - frame.objects.keys():
            parser.error("unknown object index")
        offsets = frame.offsets(fixed)
        for i in sorted(set(targets) | set(fixed) or frame.objects.keys()):
            obj = frame.objects[i]
            refs = [event["references"][j] for j in frame.positions[i]]
            print(f'{i:3} {obj["name"] or "<temp>":20} {obj["refs"]:3} refs '
                  f'{obj["offset"]:#x} -> {offsets[i]:#x} tuples {refs[0][1]}..{refs[-1][1]}')
        if targets:
            solutions = frame.search(targets, fixed, candidates, args.depth)
            print(f"{len(solutions)} minimum-edit solutions (fixed interference)")
            for moved, edits in solutions[:args.limit]:
                print(f"{moved} other objects moved:", " ".join(f"{i}:{d:+}" for i, d in edits))
    except (ValueError, IndexError, KeyError) as exc:
        parser.error(str(exc))


if __name__ == "__main__":
    main()
