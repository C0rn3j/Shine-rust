"""Mutable VC6 SP4 post-lowering jump optimization, /O2 speed path."""
from dataclasses import replace
from itertools import combinations, zip_longest

from vc6_cross_jump import Sweep, Tuple, equal


# Tables in the pinned SP4 image at 107a01fc, 107a1e0c and 107a1e50.
INVERSE = (0, 2, 1, 6, 5, 4, 3, 10, 9, 8, 7, 12, 11, 14, 13, 16, 15)
IMPLIES = (0, 0x662, 4, 0x2c, 0x54, 32, 64, 0x284, 0x504, 512, 1024,
           2048, 4096, 8192, 16384, 32768, 65536)
EXCLUDES = (0, 0x19c, 2, 0x52, 0x2a, 16, 8, 0x502, 0x282, 256, 128,
            4096, 2048, 16384, 8192, 65536, 32768)


class Optimizer(Sweep):
    """Keep ordered references across label visits, including newly inserted jumps."""
    def __init__(self, stream, orders):
        super().__init__(stream, [])
        self.refs = {int(k): list(v) for k, v in orders.items()}
        self.last_thread = None

    def at(self, i):
        return self.nodes[self.chain[i]]

    def real(self, i, step=1, stop_label=False):
        i += step
        while 0 <= i < len(self.chain):
            t = self.at(i)
            if t.emits or (stop_label and t.kind == 26):
                return t
            i += step
        return None

    def record(self, action, **data):
        self.events.append(dict(event=action, **data))
        return True

    def retarget(self, branch, target):
        if branch.jump:
            old = self.refs.get(branch.target, [])
            if branch.id in old:
                old.remove(branch.id)
            self.refs.setdefault(target, []).insert(0, branch.id)
        branch.target = target

    def incoming(self, label):
        return [t for t in self.nodes.values() if t.target == label]

    def erase(self, start, stop):
        for n in self.chain[start:stop]:
            del self.nodes[n]
        del self.chain[start:stop]

    def label(self, pos):
        if pos < len(self.chain) and self.at(pos).kind == 26:
            return self.chain[pos]
        n = self.fresh
        self.fresh += 1
        self.nodes[n] = Tuple(n, 0x1ae, 26, emits=False, length=0)
        self.chain.insert(pos, n)
        return n

    def fallthrough(self, jump):
        left, right = jump.id, jump.target
        pairs = [(left, right)]
        while True:
            i, j = self.chain.index(left), self.chain.index(right)
            while i and self.at(i-1).skip:
                if self.chain[i-1] == jump.target:
                    return False
                i -= 1
            while j and self.at(j-1).skip:
                j -= 1
            if not i or not j:
                break
            a, b = self.at(i-1), self.at(j-1)
            if b.id == jump.id or (a.kind == 17 and not a.jump) or not equal(a, b):
                break
            left, right = a.id, b.id
            pairs.append((left, right))
        if len(pairs) == 1:
            return False
        self._fix_labels(pairs, True)
        pos = self.chain.index(right)
        while pos and self.at(pos-1).skip:
            pos -= 1
        dest = self.label(pos)
        self.retarget(jump, dest)
        start, stop = self.chain.index(left), self.chain.index(jump.id)
        removed = self.chain[start:stop]
        self.erase(start, stop)
        return self.record("fallthrough", jump=jump.id, removed=removed, target=right)

    def sink(self, x, y):
        if not (0 < x.op < 0x144 and 0 < y.op < 0x144):
            return False
        a, b, pairs, _ = self._suffix(x.id, y.id, sink=True)
        if len(pairs) == 1:
            return False
        self._fix_labels(pairs, True)
        start, stop = self.chain.index(b.id)+1, self.chain.index(y.id)
        tail = self.chain[start:stop]
        del self.chain[start:stop]
        self.erase(self.chain.index(a.id)+1, self.chain.index(x.id))
        pos = self.chain.index(x.target)
        self.chain[pos:pos] = tail
        dest = self.label(pos)
        self.retarget(x, dest)
        self.retarget(y, dest)
        return self.record("sink", jumps=[x.id, y.id], tail=tail)

    def visit_label(self, i, t):
        incoming = self.incoming(t.id)
        if not t.fixed and not incoming:
            self.erase(i, i+1)
            return self.record("unused", label=t.id)
        nxt = self.real(i)
        dest = None
        if not t.fixed and i+1 < len(self.chain) and self.at(i+1).kind == 26:
            dest = self.chain[i+1]
        elif not t.fixed and nxt and nxt.jump and not nxt.fixed and nxt.target in self.nodes and nxt.target != t.id:
            if not any(j.fixed for j in incoming):
                dest = nxt.target
        if dest is not None:
            for n in list(self.refs.get(t.id, [])):
                if n in self.nodes and self.nodes[n].target == t.id:
                    self.retarget(self.nodes[n], dest)
            for branch in incoming:
                if branch.target == t.id:
                    self.retarget(branch, dest)
            self.erase(i, i+1)
            return self.record("redirect", label=t.id, target=dest)
        order = [n for n in self.refs.get(t.id, []) if n in self.nodes and self.nodes[n].target == t.id]
        if len(order) < 2:
            return False
        self.order = order
        self.marks = dict.fromkeys(order, 0)
        self.destination, self.round = t.id, 0
        for n in order:
            self.nodes[n].credit = 0
        self.record("order", label=t.id, refs=order)
        start = len(self.events)
        super().run()
        if any(e["event"] == "merge" for e in self.events[start:]):
            return True
        prev = self.real(self.chain.index(t.id), -1)
        if prev and prev.boundary:
            return any(self.sink(self.nodes[x], self.nodes[y]) for x, y in combinations(order, 2))
        return False

    def reuse_taken_compare(self, i, t):
        # SP4 1072f364: direct equal-comparison case. Never scan through
        # an x87 load/compare to reach a matching TEST AH,mask.
        cmp = self.real(i, -1)
        if not cmp or cmp.op not in (0x2f, 0x30, 0x33):
            return False
        pos = self.chain.index(t.target) + 1
        while pos < len(self.chain):
            other = self.at(pos)
            if other.kind == 26 and self.incoming(other.id):
                return False
            if other.emits:
                # 1072f415 can skip one matching instruction, provided
                # both contiguous pairs carry flags & 4.
                if cmp.paired and other.paired and pos+1 < len(self.chain) and self.chain[0] != cmp.id:
                    k = self.chain.index(cmp.id)
                    before, after = self.at(k-1), self.at(pos+1)
                    if (before.emits and before.paired and after.emits and after.paired
                            and before.id != other.id and equal(before, other)):
                        pos += 1
                        other = after
                if other == cmp or not equal(cmp, other):
                    return False
                dest = self.label(pos+1)
                self.retarget(t, dest)
                return self.record("reuse", branch=t.id, other=other.id, label=dest)
            pos += 1
        return False

    def conditional(self, i, t):
        nxt = self.real(i)
        cc = t.typ & 255
        if not nxt or cc >= len(INVERSE):
            return False
        j = self.chain.index(nxt.id)
        clear = not any(self.nodes[n].kind == 26 for n in self.chain[i+1:j])
        if nxt.jump and nxt.target == t.target and nxt.op != 0x18c:
            self.erase(i, i+1)
            return self.record("redundant", jump=t.id)
        if clear and nxt.jump and not nxt.fixed and nxt.target in self.nodes:
            pos = self.chain.index(t.target)
            if pos > j and not any(self.nodes[n].emits for n in self.chain[j+1:pos]):
                t.typ = (t.typ & ~255) | INVERSE[cc]
                self.retarget(t, nxt.target)
                self.erase(j, j+1)
                return self.record("invert", jump=t.id, target=t.target)
        if clear and nxt.kind == 17 and nxt.cond and (nxt.typ & 255) < len(IMPLIES):
            if IMPLIES[nxt.typ & 255] & (1 << cc):
                self.erase(j, j+1)
                return self.record("redundant", jump=nxt.id)
        pos = self.chain.index(t.target)
        other = self.real(pos)
        if other and other.kind == 17 and other.cond and other != t:
            dest = None
            if EXCLUDES[cc] & (1 << (other.typ & 31)):
                dest = self.label(self.chain.index(other.id)+1)
            else:
                for _ in range(4):
                    if not (other and other.kind == 17 and not other.jump and
                            other.target in self.nodes and IMPLIES[cc] & (1 << (other.typ & 31))):
                        break
                    dest = other.target
                    other = self.real(self.chain.index(dest))
            if dest is not None and dest != t.target and self.last_thread != (t.id, dest):
                self.last_thread = t.id, dest
                self.retarget(t, dest)
                return self.record("thread", jump=t.id, target=dest)
        prev = self.real(pos, -1, True)
        if not prev or not prev.boundary or len(self.incoming(t.target)) != 1:
            return self.reuse_taken_compare(i, t)
        count = 0
        left, right = i+1, pos+1
        while True:
            # hoist_common_successor_heads walks past markers independently.
            while left < len(self.chain) and self.at(left).op == 0x1bc:
                left += 1
            while right < len(self.chain) and self.at(right).op == 0x1bc:
                right += 1
            if max(left, right) >= len(self.chain):
                break
            a, b = self.at(left), self.at(right)
            if a.kind == 26 or b.kind == 26 or b.id == t.id or not equal(a, b):
                break
            # SP4's integer flags overlap the Jcc condition registers.
            # The x87 status register at 0x107adf78 is separate.
            if a.emits and any(d[0] == 10 or (d[0] == 1 and any(
                    s[0] == 1 and (s[2] == d[2] or (d[2] == 0x107adcd8
                        and 0x107add2c <= s[2] <= 0x107adf24))
                    for s in t.src)) for d in a.dst):
                break
            count += 1
            left += 1
            right += 1
        if count:
            self.chain.insert(left-1, self.chain.pop(i))
            self.erase(pos+1, right)
            return self.record("hoist", jump=t.id, count=count)
        return self.reuse_taken_compare(i, t)

    def visit(self, i, t):
        if t.kind == 26:
            return self.visit_label(i, t)
        if t.boundary or t.kind == 19:
            j = i+1
            while j < len(self.chain) and self.at(j).kind not in (22, 23, 24, 25, 26):
                j += 1
            if j > i+1:
                self.erase(i+1, j)
                return self.record("unreachable", after=t.id, count=j-i-1)
        if t.kind != 17 or t.fixed or t.target not in self.nodes:
            return False
        pos = self.chain.index(t.target)
        if i < pos and not any(self.nodes[n].emits and self.nodes[n].op != 0x18c
                               for n in self.chain[i+1:pos]):
            for j in range(pos-1, i, -1):
                if self.at(j).op == 0x18c:
                    self.erase(j, j+1)
            self.erase(i, i+1)
            return self.record("next", jump=t.id)
        return self.fallthrough(t) if t.jump else self.conditional(i, t)

    def sweep(self):
        changes = 0
        i = 0
        while i < len(self.chain):
            t = self.at(i)
            if not self.visit(i, t):
                i += 1
                continue
            changes += 1
            if changes > 10000:
                raise ValueError(f"restart loop at {t.id}")
            i = self.chain.index(t.id) if t.id in self.nodes else min(i, len(self.chain))
            i = next((k for k in range(i-1, -1, -1) if self.at(k).kind in (17, 26)), i)
        return changes

    def optimize(self):
        for _ in range(17):
            changes = self.sweep()
            yield changes
            if not changes:
                break

    def layout(self):
        """block_mover: move forward ranges, then splice or clone single blocks."""
        for ranges in (True, False):
            i = 0
            budget = 10 * len(self.chain)
            while i+1 < len(self.chain):
                budget -= 1
                if budget < 0:
                    raise ValueError("block layout failed to converge")
                t = self.at(i)
                i += 1
                if not t.jump or t.fixed or t.target not in self.nodes:
                    continue
                pos = self.chain.index(t.target)
                if ranges:
                    if pos <= i or self.at(i).kind != 26 or not self.at(pos-1).boundary:
                        continue
                    end = next((j for j in range(pos+1, len(self.chain)) if self.at(j).boundary), None)
                    if end is None:
                        continue
                    moved = self.chain[i:pos]
                    self.chain[i-1:end+1] = self.chain[pos:end+1] + moved
                    del self.nodes[t.id]
                    self.record("move", jump=t.id, first=moved[0], last=moved[-1])
                    i = self.chain.index(moved[0])
                    continue
                if pos >= i and not any(self.nodes[n].emits for n in self.chain[i:pos]):
                    self.erase(i-1, i)
                    i -= 1
                    self.record("next", jump=t.id)
                    continue
                internal = False
                for j in range(pos+1, len(self.chain)):
                    end = self.at(j)
                    if end.op == 0x162:
                        continue
                    if end.kind in (15, 17, 19, 24) or (end.emits and not 0 < end.op < 0x144):
                        break
                    internal |= end.kind == 26
                else:
                    continue
                if (end.id == t.id or end.kind in (19, 24) or not 0 < end.op < 0x144 or
                        (end.kind == 17 and (not end.jump or end.target in (None, t.target)))):
                    continue
                prev = self.real(pos, -1, True)
                if not internal and prev and prev.jump and prev.target != t.target:
                    block = self.chain[pos:j+1]
                    del self.chain[pos:j+1]
                    i = self.chain.index(t.id)
                    self.chain[i:i+1] = block
                    del self.nodes[t.id]
                    self.record("splice", jump=t.id, target=t.target, last=end.id)
                    i += len(block)-1
                    continue
                size = 0
                for n in self.chain[pos+1:j+1]:
                    ins = self.nodes[n]
                    if ins.emits:
                        if ins.length is None:
                            raise ValueError(f"missing layout width for tuple {n}")
                        self.record("length", id=n, length=ins.length)
                        size += ins.length
                        if size > 20:
                            break
                if size > 20:
                    continue
                clones = []
                for n in self.chain[pos+1:j+1]:
                    ins = self.nodes[n]
                    if ins.kind == 26:
                        continue
                    clone = replace(ins, id=self.fresh)
                    self.nodes[clone.id] = clone
                    self.fresh += 1
                    clones.append(clone.id)
                    if clone.jump:
                        self.retarget(clone, clone.target)
                self.chain[i-1:i] = clones
                del self.nodes[t.id]
                self.record("clone", jump=t.id, target=t.target, size=size)
                i += len(clones)-1


def state(stream, orders):
    """C2 recycles freed tuple and label addresses. Compare edges by position."""
    positions = {t.id: i for i, t in enumerate(stream)}
    if len(positions) != len(stream):
        raise ValueError("duplicate tuple in phase")
    for t in stream:
        src = t.src
        if t.target is not None and src and src[0][0] == 4:
            src = [src[0][:2], *src[1:]]
        refs = tuple(positions[n] for n in orders.get(t.id, ()) if n in positions
                     and stream[positions[n]].target == t.id) if t.kind == 26 else ()
        yield (t.kind, t.op, t.typ, t.emits, t.fixed, t.paired, t.cond, positions.get(t.target, t.target),
               tuple(src), tuple(t.dst), refs)


def replay_phases(events):
    """Replay each function from its first snapshot, checking every transition."""
    result = []
    opt = None
    widths = []
    expected = "function"
    for event in events:
        if event["event"] == "function":
            if expected != "function":
                raise ValueError("incomplete function before next trace")
            expected = "sweep"
            opt = None
            continue
        if event["event"] == "length" and opt is not None and expected != "function":
            widths.append((event["id"], event["length"]))
            continue
        phase = event.get("phase")
        layout_entry = opt is not None and expected == "sweep" and phase == "layout"
        if event["event"] != "phase" or (phase != expected and not layout_entry):
            raise ValueError(f"expected {expected}, got {phase or event['event']}")
        stream = [Tuple(**row) for row in event["stream"]]
        orders = {int(k): v for k, v in event["orders"].items()}
        if opt is None:
            opt = Optimizer(stream, orders)
            sweeps = opt.optimize()
            number = 0
            continue
        number += 1
        label = "layout" if phase == "end" else f"sweep {number}"
        for n, length in widths:
            if n in opt.nodes:
                opt.nodes[n].length = length
        opt.events.clear()
        if phase == "end":
            first_clone = opt.fresh
            opt.layout()
            expected = "function"
        else:
            changes = next(sweeps)
            expected = "layout" if not changes or number == 17 else "sweep"
            if phase != expected:
                raise ValueError(f"{label}: predicted next phase {expected}, observed {phase}")
            expected = "end" if phase == "layout" else "sweep"
        predicted = [opt.nodes[n] for n in opt.chain]
        measured = [(e["id"], e["length"]) for e in opt.events if e["event"] == "length"]
        if phase == "end":
            # GDB assigns IDs by storage address, which can be recycled.
            # Correlate clones by final position; still check every width and
            # the full stream, including operands and resolved branch targets.
            clones = {a.id: b.id for a, b in zip(predicted, stream) if a.id >= first_clone}
            measured = [(clones.get(n, n), width) for n, width in measured]
        for what, a, b in (("width", measured, widths),
                           ("tuple", state(predicted, opt.refs), state(stream, orders))):
            for i, (x, y) in enumerate(zip_longest(a, b)):
                if x != y:
                    raise ValueError(f"{label}, {what} {i}: predicted {x}, observed {y}")
        result.append(dict(phase=label, tuples=len(stream), widths=len(widths),
                           events=list(opt.events)))
        widths.clear()
    if expected != "function" or not result:
        raise ValueError(f"incomplete phase trace: expected {expected}")
    return result


def main():
    """Compare verified passes offline, keeping layout separate from sweeps."""
    import argparse
    import json
    from collections import Counter
    from pathlib import Path

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("traces", type=Path, nargs="+", help="vc6_trace.py --phases JSONL")
    args = parser.parse_args()
    reports = {}
    for path in args.traces:
        with path.open() as f:
            try:
                passes = replay_phases(map(json.loads, f))
            except ValueError as exc:
                parser.error(f"{path}: {exc}")
        function = 1
        for p in passes:
            reports.setdefault((function, p["phase"]), []).append((path, p))
            function += p["phase"] == "layout"
    for (fn, phase), rows in sorted(reports.items(), key=lambda item: (
            item[0][0], 18 if item[0][1] == "layout" else int(item[0][1].split()[1]))):
        print(f"Function {fn}, {phase}")
        for path, p in rows:
            counts = Counter(e["event"] for e in p["events"])
            actions = " ".join(f"{k}={v}" for k, v in sorted(counts.items())
                               if k not in ("length", "order", "pair", "size", "merge"))
            merges = " ".join(f'{e["start_after"]}->{e["target_after"]}:{e["credit"]}'
                              for e in p["events"] if e["event"] == "merge")
            print(f'  {path}: {p["tuples"]} tuples, {p["widths"]} widths {actions}'.rstrip())
            if merges:
                print(f"    merges (start_after->target_after:credit) {merges}")


if __name__ == "__main__":
    main()
