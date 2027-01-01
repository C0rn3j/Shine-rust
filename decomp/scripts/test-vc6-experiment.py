#!/usr/bin/env python3
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch

import vc6_experiment as exp


def example(score=41):
    return [dict(event="function", tuples=1000), dict(event="order", label=905),
            dict(event="pair", candidate=589, anchor=896),
            dict(event="size", score=score),
            dict(event="merge", survivor=896, credit=score+21, start_after=557, target_after=861)]


def row(code, diffs, branch=None):
    return dict(code=code, diffs=diffs, delta=0, branch=branch)


class ExperimentTests(unittest.TestCase):
    def test_batch_failure_isolation(self):
        cases = {"a": ("first", "a"), "b": ("second", "b"), "c": ("third", "c")}
        def result(key, error=None):
            return SimpleNamespace(label=key, error=error)
        first = [result("a", "batch failed"), result("b", "batch failed"), result("c")]
        retry = [result("a"), result("b", "syntax error")]
        with patch.object(exp.tm, "eval_variants", side_effect=[first, retry]) as build:
            results = exp.compile_cases(cases, None, [], Path("scratch"))
            self.assertEqual(build.call_args.args[0], [("a", "a"), ("b", "b")])
            self.assertEqual(build.call_args.kwargs["batch_size"], 1)
            self.assertEqual(build.call_args.kwargs["work_dir"], Path("scratch/retry"))
        self.assertEqual([r.error for r in results.values()], [None, "syntax error", None])

    def test_compare(self):
        baseline = exp.decisions(example())
        self.assertEqual(exp.changes(baseline, baseline), [])
        changed = exp.changes(baseline, exp.decisions(example(20)))
        self.assertEqual(len(changed), 1)
        self.assertIn("score=41", exp.compact(changed, 1))
        self.assertIn("score=20", exp.compact(changed, 1))
        self.assertFalse(exp.decisions(example(), 932))

    def test_repeated_rejects_and_limit(self):
        events = example()
        events.extend(events[2:4])
        events.append(dict(event="pair", candidate=1, anchor=2))
        changed = exp.changes(exp.decisions(events), {})
        self.assertEqual(len(changed), 2)
        self.assertEqual(changed[-1]["key"], (1, 905, 589, 2))
        self.assertIn("1 more", exp.compact(changed, 1))
        self.assertIn("reject vs", exp.compact(changed, 2))

    def test_merge_swap_and_removal(self):
        events = example()
        events[-1]["survivor"] = 589
        diff = exp.changes(exp.decisions(example()), exp.decisions(events))
        self.assertIn("swap 896", exp.compact(diff, 1))
        self.assertIn("absent", exp.compact(exp.changes(exp.decisions(events), {}), 1))
        with self.assertRaises(ValueError):
            exp.decisions([dict(event="snapshot")])

    def test_templates_and_bounds(self):
        with tempfile.TemporaryDirectory() as d:
            path = Path(d) / "v.cpp"
            path.write_text("/*@a: a | b @*//*@b: 1 | 2 @*//*@a@*/")
            self.assertEqual([x[1] for x in exp.generate([path], False, 4)], ["a1a", "a2a", "b1b", "b2b"])
            with self.assertRaises(ValueError):
                list(exp.generate([path], False, 3))

    def test_shortlist(self):
        rows = [row("base", 10), row("same", 11), row("base", 10), dict(error="bad"),
                row("goal", 13, "jmp +0x42"), row("best", 3), row("match", 0), row("best", 3)]
        self.assertEqual(exp.shortlist(rows, 3, "jmp +0x42"), [0, 6, 5, 4])
        self.assertEqual(rows[7]["duplicate_of"], 5)
        self.assertEqual(rows[3]["status"], "error")
        self.assertEqual(rows[1]["status"], "outside shortlist")
        self.assertEqual(exp.outcome(rows[5], rows[0]), "improved")
        self.assertEqual(exp.outcome(rows[4], rows[0]), "rejected")
        self.assertEqual(exp.outcome(rows[6], rows[0]), "masked match")
        with self.assertRaises(ValueError):
            exp.shortlist([dict(error="no baseline")], 1, None)

    def test_branch_requires_instruction_boundary(self):
        raw = bytes.fromhex("eb 01 90 c3")
        self.assertEqual(exp.branch(raw, 0x1000, 0), "jmp +0x3")
        self.assertIsNone(exp.branch(raw, 0x1000, 1))
        self.assertIsNone(exp.branch(bytes.fromhex("eb 7f"), 0x1000, 0))


if __name__ == "__main__":
    unittest.main()
