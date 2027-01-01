#!/usr/bin/env python3
import unittest
from pathlib import Path

import vc6_trace as trace
from vc6_frame import Frame
from vc6_cross_jump import Sweep, Tuple, equal, operands_equal


def jump(n, target=99):
    return Tuple(n, 16, kind=17, target=target, length=5)


class RegisterTests(unittest.TestCase):
    def test_x87_ranked_products(self):
        self.assertEqual(trace.local_fp_rank(0x10001), 0x10000)
        operands = [[2, 0x1f481, 4, 4004], [2, 0x1abe0, 4, 1375]]
        event = dict(before_lowering=[[12, 4, 0x16f, operands], [13, 4, 0x16e, operands[::-1]]], rounds=[])
        self.assertEqual(trace.check_x87(event), 1)
        operands.reverse()
        with self.assertRaisesRegex(ValueError, "product rank differs"):
            trace.check_x87(event)
        operands.reverse()
        operands[0][1] += 1
        with self.assertRaisesRegex(ValueError, "product rank differs"):
            trace.check_x87(event)

    def test_x87_rescore_and_pruning(self):
        a = dict(ident=6, priority=1, tie=20, weight=2)
        b = dict(ident=7, priority=1, tie=19, weight=1)
        c = dict(ident=8, priority=-1, tie=25, weight=0)
        batch = dict(queue=[a, b, c], spared=[], fits=[[6, False]])
        last = dict(queue=[b, c], spared=[], fits=[[7, True]])
        event = dict(before_lowering=[], rounds=[batch, last])
        trace.check_x87(event)
        batch["fits"].append([7, True])
        with self.assertRaisesRegex(ValueError, "without a rescore"):
            trace.check_x87(event)
        batch["fits"] = [[7, True]]
        with self.assertRaisesRegex(ValueError, "fit order"):
            trace.check_x87(event)
        batch["queue"] = [b, a, c]
        with self.assertRaisesRegex(ValueError, "queue order"):
            trace.check_x87(event)
        event["rounds"] = [last]
        last["fits"] = []
        with self.assertRaisesRegex(ValueError, "incomplete"):
            trace.check_x87(event)

    def test_global_costs_and_tie_order(self):
        row = dict(ident=12, order=[2, 1, 3], allowed=[1, 2], prefs=[[1, 3]], chosen=2,
                   neighbours=[dict(weight=8, allowed=[1], prefs=[[1, 3], [2, 7]]),
                               dict(weight=8, allowed=[2], prefs=[]),
                               dict(weight=0, allowed=[1], prefs=[[1, 10]])],
                   costs=[0, 800, 800, 0, 0, 0, 0, 0, 0])
        trace.check_colors(dict(choices=[row]))
        with self.assertRaisesRegex(ValueError, "choice differs"):
            trace.check_colors(dict(choices=[dict(row, chosen=1)]))
        with self.assertRaisesRegex(ValueError, "costs differ"):
            trace.check_colors(dict(choices=[dict(row, prefs=[])]))

    def test_scratch_rotation(self):
        def choice(start, end, reg, caller, busy=(), conflicts=(), preferred=0):
            return dict(ordinal=1, cursor=start, next_cursor=end, chosen=reg, caller=caller,
                        busy=busy, conflicts=conflicts, preferred=preferred)
        choices = [
            choice(1, 3, 2, "0x1072ebd5", busy=[1], preferred=1),
            choice(3, 3, 1, "0x1072ec84", preferred=1),
            choice(3, 2, 1, "0x1072ebd5", conflicts=[3]),
            choice(2, 2, 7, "0x1072edf8", conflicts=[1, 2, 3]),
            choice(2, 2, 7, "0x1072ed40", busy=[1, 2, 3, 7]),
        ]
        event = dict(order=[1, 2, 3, 7], speed=True, choices=choices)
        trace.check_local(event)
        self.assertEqual([x["reason"] for x in choices],
                         ["rotation", "preferred", "rotation", "fallback", "pressure"])
        choices[0]["chosen"] = 3
        with self.assertRaisesRegex(ValueError, "expected register"):
            trace.check_local(event)


class FrameTests(unittest.TestCase):
    def example(self):
        objects = [dict(index=i, cls=4, size=4, refs=2, conflicts=[1-i], offset=-20-4*i)
                   for i in range(2)]
        return dict(event="frame", objects=objects, parameter_slots=0, fpo_or_aligned=False,
                    references=[[i, n, 0, "src"] for n, i in enumerate([1, 0, 0, 1])],
                    slots=trace.pack_locals(objects))

    def test_last_reference_breaks_ties(self):
        frame = Frame(self.example(), 16)
        self.assertEqual(frame.search({1: -20}, {}, [0, 1], 1),
                         [(1, [(0, -1)]), (1, [(1, 1)])])
        self.assertEqual(frame.search({0: -20}, {}, [0], 1), [(0, [])])
        self.assertEqual(frame.offsets({0: -1, 1: -1}), {1: -20, 0: -24})

    def test_reject_incomplete_replay(self):
        event = self.example()
        with self.assertRaisesRegex(ValueError, "baseline offsets"):
            Frame(event, 0)
        event["references"].pop()
        with self.assertRaisesRegex(ValueError, "incomplete"):
            Frame(event, 16)

    def test_reverse_scan_and_two_sided_interference(self):
        objects = [dict(index=i, cls=4, size=size, refs=1, conflicts=conflicts)
                   for i, (size, conflicts) in enumerate([(4, [1]), (4, []), (8, []),
                                                           (8, [2]), (24, [])])]
        self.assertEqual(trace.pack_locals(objects), [
            dict(size=8, refs=2, members=[0, 3]),
            dict(size=8, refs=2, members=[1, 2]),
            dict(size=24, refs=1, members=[4]),
        ])

    def test_density_threshold_and_equal_pivot(self):
        objects = [dict(index=i, cls=3, size=32, refs=1, conflicts=list(range(i)))
                   for i in range(5)]
        self.assertEqual([s["members"] for s in trace.pack_locals(objects[:4])],
                         [[0], [1], [2], [3]])
        self.assertEqual([s["members"] for s in trace.pack_locals(objects)],
                         [[2], [0], [3], [1], [4]])


class TupleTests(unittest.TestCase):
    def test_operands(self):
        a = [5, 0x1004, 33, -5, 0x81, 0x49, [1, 0x2004, 7], None]
        b = [5, 0x5004, 33, -5, 1, 1, [1, 0x3004, 7], None]
        self.assertTrue(operands_equal([a, [11, 0, 7]], [b]))
        self.assertTrue(operands_equal([[10, 0, 3]], [[10, 0, 4]]))
        self.assertFalse(operands_equal([[10, 0, 3]], []))
        self.assertFalse(operands_equal([[0, 0]], [[0, 0]]))
        self.assertFalse(operands_equal([[7, 0, 2, 1]], [[7, 0, 2, 2]]))
        b[-2][-1] = 8
        self.assertFalse(operands_equal([a], [b]))

    def test_extended_operands(self):
        one = (0x3fff << 64) | (1 << 63)
        self.assertFalse(operands_equal([[9, 0, one]], [[9, 0, one+1]]))
        self.assertTrue(operands_equal([[9, 0, 0]], [[9, 0, 1 << 79]]))

    def test_tuple_kinds(self):
        self.assertTrue(equal(Tuple(1, 1, typ=0x1004), Tuple(2, 1, typ=0x8004)))
        self.assertFalse(equal(Tuple(1, 1, 14, cond=3), Tuple(2, 1, 14, cond=4)))
        self.assertFalse(equal(jump(1, 7), jump(2, 8)))
        self.assertTrue(equal(jump(1, 7), jump(2, 8), adjacent=True))
        self.assertFalse(equal(Tuple(1, 1, 19), Tuple(2, 1, 19)))

    def test_swap_restarts_with_new_anchor(self):
        stream = [jump(0, 50), Tuple(1, 1, length=7), jump(2),
                  Tuple(3, 3), Tuple(4, 1, length=7), jump(5),
                  Tuple(6, 6), Tuple(7, 1, length=7), jump(8)]
        sweep = Sweep(stream, [2, 5, 8])
        events = sweep.run()
        self.assertEqual([(e["candidate"], e["anchor"]) for e in events if e["event"] == "pair"],
                         [(5, 2), (8, 5)])
        self.assertEqual(sweep.order, [5, 8])
        self.assertNotIn(1, sweep.chain)
        self.assertEqual(sweep.chain[sweep.chain.index(stream[2].target)+1], 4)
        self.assertEqual(events[-1]["score"], 12)

    def test_internal_split_changes_next_suffix(self):
        # The 12-byte match ends with an internal jump, then a short store.
        # Keep the prefix and jump, redirect only the store. A later scan
        # must now see the new target and its newly inserted label.
        stream = [Tuple(0, 2), Tuple(1, 1, length=1), jump(2, 50),
                  Tuple(3, 4, length=1), jump(4), Tuple(5, 3),
                  Tuple(6, 1, length=1), jump(7, 50), Tuple(8, 4, length=1), jump(9)]
        sweep = Sweep(stream, [9, 4])
        events = sweep.run()
        self.assertEqual(events[-1], dict(event="merge", removed=4, survivor=9,
                                         start_after=2, target_after=7, credit=20))
        self.assertNotIn(3, sweep.chain)
        self.assertIn(1, sweep.chain)
        self.assertEqual(sweep.nodes[4].target, sweep.chain[sweep.chain.index(8)-1])
        self.assertEqual(sweep._suffix(4, 9)[2], [(4, 9)])

    def test_changed_label_and_markers(self):
        stream = [Tuple(0, 2), Tuple(1, 0x1ae, 26), Tuple(2, 0x1bc, 22),
                  Tuple(3, 1, length=19), jump(4), Tuple(5, 3),
                  Tuple(6, 0x1ae, 26), Tuple(7, 1, length=19), jump(8), jump(9, 1)]
        sweep = Sweep(stream, [8, 4])
        sweep.run()
        self.assertEqual(sweep.nodes[9].target, 6)
        self.assertIn(2, sweep.chain)
        self.assertEqual(sweep.nodes[8].credit, 24)

    def test_cutoff_and_order(self):
        def replay(order):
            stream = [Tuple(0, 2), Tuple(1, 1, length=20), jump(2),
                      Tuple(3, 3), Tuple(4, 1, length=20), jump(5)]
            return Sweep(stream, order).run()
        self.assertEqual(replay([2, 5])[-1]["score"], 20)
        self.assertEqual(replay([5, 2])[-1]["score"], 20)

    def test_snapshot_replay_and_reorder(self):
        stream = [Tuple(0, 2), Tuple(1, 1), jump(2), Tuple(3, 3), Tuple(4, 1), jump(5)]
        events = [dict(event="snapshot", stream=[vars(t) for t in stream], order=[2, 5], label=99),
                  dict(event="pair", candidate=5, anchor=2, credits=[0, 0]),
                  dict(event="length", id=4, length=21),
                  dict(event="merge", removed=5, survivor=2, start_after=3, target_after=0, credit=21)]
        self.assertEqual(trace.replay(events)[-1]["survivor"], 2)
        self.assertEqual(trace.replay(events, [5, 2])[-1]["survivor"], 5)
        with self.assertRaises(ValueError):
            trace.replay(events, [5, 5])
        events[-1]["credit"] = 22
        with self.assertRaisesRegex(ValueError, "model event"):
            trace.replay(events)

    def test_supplemental_lengths(self):
        stream = [Tuple(0, 2), Tuple(1, 1), jump(2), Tuple(3, 3), Tuple(4, 1), jump(5)]
        events = [dict(event="snapshot", stream=[vars(t) for t in stream], order=[2, 5], label=99)]
        with self.assertRaisesRegex(ValueError, "missing encoded length"):
            trace.replay(events, [5, 2])
        self.assertEqual(trace.replay(events, [5, 2], lengths={1: 7})[-1]["score"], 12)
        with self.assertRaisesRegex(ValueError, "already measured"):
            trace.replay(events, [5, 2], lengths={2: 2})


class TraceTests(unittest.TestCase):
    def test_strict_cutoff_and_split(self):
        self.assertEqual(trace.size_test(20, 0, 0), (20, None))
        self.assertEqual(trace.size_test(11, 0, 0, split=True), (11, 20))
        self.assertEqual(trace.size_test(20, 21, 0), (41, 41))
        self.assertEqual(trace.size_test(20, 0, 21), (41, 62))
        self.assertEqual(trace.size_test(21, 0, 65535), (65556, 19))

    def test_order_changes_survivors(self):
        lengths = {(747, 896): 21, (589, 896): 20}
        self.assertEqual(list(trace.simulate([896, 747, 589], lengths)),
                         [(747, 896, 21, 21), (589, 896, 41, 62)])
        self.assertEqual(list(trace.simulate([896, 589, 747], lengths)),
                         [(747, 896, 21, 21)])

    def test_near_path_credit_sequence(self):
        lengths = {(x, 709): 21 for x in (550, 419, 854)}
        self.assertEqual(list(trace.simulate([709, 550, 419, 854], lengths)),
                         [(550, 709, 21, 21), (419, 709, 42, 63), (854, 709, 84, 147)])

    def test_credit_mismatch(self):
        events = [dict(event="pair", credits=[0, 21]),
                  dict(event="size", score=41, threshold=20), dict(event="merge", credit=62)]
        self.assertEqual(trace.check_credits(events), 1)
        events[-1]["credit"] = 41
        with self.assertRaises(ValueError):
            trace.check_credits(events)

    def test_source_deduplication(self):
        source = Path(__file__)
        self.assertEqual(len(list(trace.variants([source, source]))), 1)
        with self.assertRaises(ValueError):
            list(trace.variants([source], ledge=True))


if __name__ == "__main__":
    unittest.main()
