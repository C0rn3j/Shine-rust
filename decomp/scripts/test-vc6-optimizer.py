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
