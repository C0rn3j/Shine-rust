#!/usr/bin/env python3
import unittest
from dataclasses import asdict
from unittest.mock import patch

from vc6_optimizer import Optimizer, Tuple, replay_phases, state


def label(n):
    return Tuple(n, 430, 26, emits=False)


def jump(n, target, cc=0):
    return Tuple(n, 15 if cc else 16, 17, typ=cc, target=target, cond=int(bool(cc)))


def phase(name, *stream):
    return dict(event="phase", phase=name, stream=list(map(asdict, stream)), orders={})


class OptimizerTests(unittest.TestCase):
    def test_compare_pair_requires_all_four_flags(self):
        for missing in (None, 1, 2, 6, 7):
            def op(n, code):
                return Tuple(n, code, paired=n != missing)
            branch = jump(3, 5, 6)
            opt = Optimizer([op(1, 1), op(2, 47), branch, jump(4, 9), label(5),
                             op(6, 1), op(7, 47), jump(8, 9, 2), label(9)], {9: [4]})
            self.assertEqual(opt.reuse_taken_compare(2, branch), missing is None)
            if missing is None:
                self.assertEqual(opt.chain[opt.chain.index(branch.target)+1], 8)

    def test_taken_compare_reuses_flags_on_one_edge(self):
        branch = jump(6, 9, 6)
        opt = Optimizer([Tuple(5, 47), branch, Tuple(7, 45), jump(8, 14),
                         label(9), Tuple(10, 47), jump(11, 14, 2), jump(12, 9),
                         label(14)], {9: [12], 14: [8]})
        self.assertTrue(opt.conditional(1, branch))
        self.assertEqual(opt.chain[opt.chain.index(branch.target)+1], 11)
        self.assertEqual(opt.nodes[12].target, 9)
        self.assertEqual(opt.events[-1]["event"], "reuse")

    def test_taken_compare_stops_at_x87_reload(self):
        branch = jump(654, 672, 1)
        opt = Optimizer([Tuple(653, 51), branch, Tuple(656, 354), jump(671, 718),
                         label(672), Tuple(674, 96), Tuple(676, 93), Tuple(677, 110),
                         Tuple(678, 51), jump(679, 718, 1), label(718)], {718: [671]})
        self.assertFalse(opt.conditional(1, branch))
        self.assertEqual(branch.target, 672)

    def test_hoist_across_marker_stops_at_integer_flags(self):
        branch = jump(1, 6, 1)
        branch.src = [[4, 0, 0], [1, 0x8000, 0x107aded0]]
        def compare(n, reg):
            return Tuple(n, 0x5d if reg == 0x107adf78 else 0x33,
                         dst=[[1, 0x8000, reg]])
        opt = Optimizer([branch, Tuple(2, 0x1bc, 22, emits=False),
                         compare(3, 0x107adf78), compare(4, 0x107adcd8), jump(5, 9),
                         label(6), compare(7, 0x107adf78), compare(8, 0x107adcd8),
                         label(9)], {9: [5]})
        self.assertTrue(opt.conditional(0, branch))
        self.assertEqual(opt.chain, [2, 3, 1, 4, 5, 6, 8, 9])

    def test_layout_width_uses_clone_position(self):
        def layout(opt):
            opt.nodes[opt.fresh] = Tuple(opt.fresh, 1)
            opt.chain.append(opt.fresh)
            opt.record("length", id=opt.fresh, length=3)
            opt.fresh += 1
        seq = [dict(event="function"), phase("sweep", Tuple(1, 1)),
               phase("layout", Tuple(1, 1)), dict(event="length", id=42, length=3),
               phase("end", Tuple(1, 1), Tuple(42, 1))]
        with patch.object(Optimizer, "layout", layout):
            self.assertEqual(replay_phases(seq)[-1]["widths"], 1)
            for key, value in (("id", 1), ("length", 2)):
                bad = seq[:-2] + [dict(seq[-2], **{key: value}), seq[-1]]
                with self.assertRaisesRegex(ValueError, "layout, width 0"):
                    replay_phases(bad)

    def test_invert(self):
        branch = jump(1, 3, 6)
        opt = Optimizer([branch, jump(2, 4), label(3), label(4)], {4: [2]})
        self.assertTrue(opt.conditional(0, branch))
        self.assertEqual((branch.typ, branch.target, opt.chain), (3, 4, [1, 3, 4]))

    def test_thread(self):
        branch = jump(1, 3, 1)
        opt = Optimizer([branch, Tuple(2, 1), label(3), jump(4, 6, 2),
                         Tuple(5, 2), label(6)], {})
        self.assertTrue(opt.conditional(0, branch))
        self.assertEqual(opt.chain[opt.chain.index(branch.target)+1], 5)

    def test_fallthrough_reuses_label(self):
        branch = jump(2, 5)
        opt = Optimizer([Tuple(0, 3), Tuple(1, 1), branch, label(3), Tuple(4, 1),
                         label(5)], {5: [2]})
        self.assertTrue(opt.fallthrough(branch))
        self.assertEqual((opt.chain, branch.target), ([0, 2, 3, 4, 5], 3))

    def test_forward_move(self):
        opt = Optimizer([jump(1, 4), label(2), Tuple(3, 2, 15), label(4),
                         Tuple(5, 3, 15)], {4: [1]})
        opt.layout()
        self.assertEqual(opt.chain, [4, 5, 2, 3])

    def test_clone_limit(self):
        for width in (20, 21, None):
            opt = Optimizer([Tuple(0, 3), label(1), Tuple(2, 3, 15, length=width),
                             jump(3, 1), Tuple(4, 433, 24)], {1: [3]})
            if width is None:
                with self.assertRaisesRegex(ValueError, "missing layout width"):
                    opt.layout()
                continue
            opt.layout()
            self.assertEqual(3 in opt.chain, width > 20)
            self.assertEqual(opt.chain[3], 5 if width == 20 else 3)

    def test_order_and_recycled_ids(self):
        a = [jump(1, 3), jump(2, 3), label(3)]
        b = [jump(4, 6), jump(5, 6), label(6)]
        expected = list(state(a, {3: [2, 1]}))
        self.assertEqual(expected, list(state(b, {6: [5, 4]})))
        self.assertNotEqual(expected, list(state(b, {6: [4, 5]})))

    def test_replay_multiple_functions(self):
        seq = [dict(event="function"), phase("sweep", jump(1, 2), label(2), Tuple(3, 1)),
               phase("sweep", Tuple(3, 1)), phase("layout", Tuple(3, 1)), phase("end", Tuple(3, 1))]
        self.assertEqual(len(replay_phases(seq * 2)), 6)
        with self.assertRaisesRegex(ValueError, "incomplete"):
            replay_phases(seq[:-1])
        with self.assertRaisesRegex(ValueError, "layout, tuple 0"):
            replay_phases(seq[:-1] + [phase("end", Tuple(3, 2))])
        with self.assertRaisesRegex(ValueError, "sweep 1, width 0"):
            replay_phases(seq[:2] + [dict(event="length", id=1, length=5)] + seq[2:])

    def test_sweep_limit(self):
        opt = Optimizer([], {})
        with patch.object(opt, "sweep", return_value=1):
            self.assertEqual(list(opt.optimize()), [1]*17)


if __name__ == "__main__":
    unittest.main()
