#!/usr/bin/env python3
import unittest
from pathlib import Path

import vc6_trace as trace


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
