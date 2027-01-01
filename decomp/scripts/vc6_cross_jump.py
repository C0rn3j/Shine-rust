"""Replay one VC6 SP4 cross_jump_label_refs pass over a mutable tuple stream."""
from dataclasses import dataclass


def size_test(counted, candidate, anchor, threshold=20, split=False):
    score = counted + max(candidate, anchor)
    if score <= threshold and not split:
        return score, None
    return score, max(threshold, score + anchor) & 0xffff


def operand_key(operand):
    """Canonicalize C2 type classes and recursive base/index operands."""
    if operand is None:
        return None
    kind, typ, *data = operand
    if typ >> 12 in (1, 2, 3, 5):
        typ = 0x1000 | (typ & 0xfff)
    if kind == 0:
        return object()  # C2 never matches an invalid operand.
    if kind in (10, 11):
        data = ()
    elif kind in (5, 6):
        sym, disp, flags, flags11, base, index = data
        data = (sym, disp, flags & 15, flags11 & 7, operand_key(base), operand_key(index))
    return kind, typ, *data


def _extended(bits):
    """Canonical x87 value without rounding to a Python double; None is unordered."""
    exponent = (bits >> 64) & 0x7fff
    mantissa = bits & ((1 << 64) - 1)
    if (exponent == 0x7fff and mantissa != 1 << 63) or (exponent and not mantissa >> 63):
        return None
    if not mantissa:
        return 0
    return bits >> 79, max(1, exponent), mantissa


def operands_equal(xs, ys):
    xs = [operand_key(x) for x in xs if x[0] != 11]
    ys = [operand_key(y) for y in ys if y[0] != 11]
    for x, y in zip(xs, ys):
        if x == y:
            continue
        if not isinstance(x, tuple) or not isinstance(y, tuple) or x[:2] != y[:2] or x[0] != 9:
            return False
        # SP4 uses FCOMPP followed by JE (including unordered).
        left, right = _extended(x[2]), _extended(y[2])
        if left is not None and right is not None and left != right:
            return False
    return len(xs) == len(ys)


@dataclass
class Tuple:
    id: int
    op: int
    kind: int = 12
    typ: int = 0
    src: tuple = ()
    dst: tuple = ()
    cond: int = 0
    target: int | None = None
    length: int | None = None  # None means emitted but not measured.
    emits: bool = True
    credit: int = 0
    fixed: bool = False
    paired: bool = False  # tuple flags & 4, used by SP4 compare elimination

    @property
    def skip(self):
        return self.kind == 26 or self.op == 0x1bc

    @property
    def jump(self):
        return self.kind == 17 and not self.cond and self.op != 0x18b

    @property
    def boundary(self):
        return self.jump or self.kind == 15


def equal(a, b, adjacent=False):
    if a.op != b.op or a.kind != b.kind or a.kind in (19, 20, 21):
        return False
    if a.kind == 22:
        if a.op == 0x1b9:
            raise ValueError("invalid C2 special tuple")
        if a.op in (0x1b3, 0x1b4, 0x1b5, 0x1bc):
            return a.op == 0x1bc
    if a.kind == 17:
        if (a.typ ^ b.typ) & 0xff:
            return False
        if a.target is not None or b.target is not None:
            return adjacent or (a.target == b.target and operands_equal(a.src[1:], b.src[1:]))
        return operands_equal(a.src, b.src)
    return (not ((a.typ ^ b.typ) & 0xfff) and (a.kind != 14 or a.cond == b.cond)
            and operands_equal(a.dst, b.dst) and operands_equal(a.src, b.src))


class Sweep:
    """IDs stay stable while labels move, jumps retarget and ranges disappear."""
    def __init__(self, stream, order, speed=True):
        self.nodes = {t.id: t for t in stream}
        self.chain = list(self.nodes)
        self.order = list(order)
        if len(self.nodes) != len(stream) or len(set(order)) != len(order):
            raise ValueError("duplicate tuple or reference")
        self.speed = speed
        self.fresh = max(self.chain, default=0) + 1
        self.events = []
        self.marks = dict.fromkeys(order, 0)
        self.round = 0
        self.destination = self.nodes[order[0]].target if order else None
        for ref in order:
            if not self.nodes[ref].jump or self.nodes[ref].target != self.destination:
                raise ValueError(f"{ref} is not an unconditional jump to {self.destination}")
            self.nodes[ref].credit = 0

    def _fix_labels(self, pairs, markers):
        # Walk corresponding gaps in forward order. Labels at the same
        # position share a destination; markers move only on the final pass.
        for left, right in reversed(pairs):
            if left not in self.chain or right not in self.chain:
                continue
            i = self.chain.index(left)
            j = self.chain.index(right)
            while i and self.nodes[self.chain[i-1]].skip:
                i -= 1
            while j and self.nodes[self.chain[j-1]].skip:
                j -= 1
            pos = self.chain[j]
            for ident in self.chain[i:self.chain.index(left)]:
                t = self.nodes[ident]
                if t.kind != 26 and not markers:
                    continue
                self.chain.remove(ident)
                if t.kind == 26 and self.nodes[pos].kind == 26:
                    for branch in self.nodes.values():
                        if branch.target == ident:
                            self.retarget(branch, pos)
                            if branch.jump and pos == self.destination and branch.id not in self.marks:
                                self.order.insert(0, branch.id)
                                self.marks[branch.id] = self.round
                    self.chain.insert(self.chain.index(pos) + 1, ident)
                else:
                    self.chain.insert(self.chain.index(pos), ident)

    def retarget(self, branch, target):
        branch.target = target

    def _suffix(self, candidate, anchor, *, sink=False):
        left, right = candidate, anchor
        pairs = [(left, right)]
        split = None
        seen_branch = moved_left = moved_right = False
        while True:
            i, j = self.chain.index(left), self.chain.index(right)
            if not i or not j:
                raise ValueError("snapshot needs a leading boundary tuple")
            prev = self.nodes[self.chain[i-1]]
            if not seen_branch and (prev.kind == 14 or (prev.kind == 17 and not prev.jump)):
                seen_branch = True
                if moved_left and moved_right:
                    self._fix_labels(pairs, False)
                    i, j = self.chain.index(left), self.chain.index(right)
            while i and self.nodes[self.chain[i-1]].skip and (not sink or self.nodes[self.chain[i-1]].kind == 26):
                i -= 1
                moved_left = True
            while j and self.nodes[self.chain[j-1]].skip and (not sink or self.nodes[self.chain[j-1]].kind == 26):
                j -= 1
                moved_right = True
            if not i or not j:
                raise ValueError("missing tuple before suffix")
            left, right = self.chain[i-1], self.chain[j-1]
            a, b = self.nodes[left], self.nodes[right]
            if left == anchor or right == candidate:
                break
            if a.jump or a.kind == 19:
                split = (left, right)
            adjacent = (a.target is not None and a.target in self.chain and b.target in self.chain
                        and abs(self.chain.index(a.target) - self.chain.index(b.target)) == 1)
            if not equal(a, b, adjacent):
                break
            pairs.append((left, right))
        return a, b, pairs, split

    def pair(self, candidate, anchor):
        x, y = self.nodes[candidate], self.nodes[anchor]
        self.events.append(dict(event="pair", candidate=candidate, anchor=anchor,
                                credits=[x.credit, y.credit]))
        if not (0 < x.op < 0x144 and 0 < y.op < 0x144):
            return None
        a, b, pairs, split = self._suffix(candidate, anchor)
        if len(pairs) == 1:
            return None
        swapped = False
        if self.speed and not a.boundary:
            if b.boundary:
                x, y, a, b = y, x, b, a
                pairs = [(r, l) for l, r in pairs]
                swapped = True
            else:
                counted = 0
                counterparts = dict(pairs)
                for ident in self.chain[self.chain.index(a.id)+1:self.chain.index(x.id)+1]:
                    instruction = self.nodes[ident]
                    if not instruction.emits or instruction.skip:
                        continue
                    length = instruction.length
                    if length is None and ident in counterparts:
                        # Reordered references can reverse which copy C2 measured.
                        other = self.nodes[counterparts[ident]]
                        if other.emits and equal(instruction, other):
                            length = other.length
                    if length is None:
                        raise ValueError(f"missing encoded length for tuple {ident}")
                    self.events.append(dict(event="length", id=ident, length=length))
                    counted += length
                    if counted >= 20:
                        break
                score, credit = size_test(counted, x.credit, y.credit, split=split is not None)
                self.events.append(dict(event="size", start_after=a.id, score=score, threshold=20))
                if credit is None:
                    return None
                if score <= 20:
                    a, b = (self.nodes[n] for n in split)
                    pairs = pairs[:pairs.index(split)] if split in pairs else pairs
                y.credit = credit
        self.events.append(dict(event="merge", removed=x.id, survivor=y.id,
                                start_after=a.id, target_after=b.id, credit=y.credit))
        self._fix_labels(pairs, True)
        pos = self.chain.index(b.id) + int(b.emits)
        while pos < len(self.chain) and self.nodes[self.chain[pos]].kind == 25:
            pos += 1
        if pos < len(self.chain) and self.nodes[self.chain[pos]].kind == 26:
            self.retarget(x, self.chain[pos])
        else:
            self.retarget(x, self.fresh)
            self.nodes[self.fresh] = Tuple(self.fresh, 0x1ae, 26, length=0, emits=False)
            self.chain.insert(self.chain.index(b.id) + 1, self.fresh)
            self.fresh += 1
        start, stop = self.chain.index(a.id)+1, self.chain.index(x.id)
        for ident in self.chain[start:stop]:
            del self.nodes[ident]
        del self.chain[start:stop]
        self.order = [n for n in self.order if n != x.id and n in self.nodes]
        return swapped

    def run(self):
        while self.order:
            anchor = next((n for n in self.order if self.marks[n] is not None), None)
            if anchor is None:
                break
            self.round += 1
            while True:
                later = self.order[self.order.index(anchor)+1:]
                candidate = next((n for n in later if self.marks[n] is not None
                                  and self.marks[n] < self.round), None)
                if candidate is None:
                    self.marks[anchor] = None
                    break
                swapped = self.pair(candidate, anchor)
                if swapped:
                    break
                if swapped is None:
                    self.marks[candidate] = self.round
        return self.events
