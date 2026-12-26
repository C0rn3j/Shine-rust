#!/usr/bin/env python3
"""Unit tests for scripts/compare-physics.py."""

import gzip
import json
import runpy
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

MOD = runpy.run_path(str(Path(__file__).with_name("compare-physics.py")))
SCRIPT = Path(__file__).with_name("compare-physics.py")


class ComparePhysicsTests(unittest.TestCase):
    def test_parse_scenarios_and_ticks(self):
        with tempfile.TemporaryDirectory() as tmp:
            p = Path(tmp) / "s.txt"
            p.write_text(
                "# comment\n"
                "case 1 start 10 20 30 0 0 0 90 0 1 watch *13,d1\n"
                "  seg 0.5 127 0 0 90 0 0x0\n"
                "  seg 0.25 0 0 127 90 0 0x0002\n"
                "\n"
                "case 2 start 0 0 0 0 0 0 0 0 0\n"
                "  seg 0.1 -127 64 0 180 -10 0\n"
            )
            cases = MOD["parse_scenarios"](p)
            self.assertEqual(len(cases), 2)
            self.assertEqual(cases[0].watch, ["*13", "d1"])
            self.assertEqual(cases[0].segments[1].buttons, 2)
            self.assertEqual(MOD["seg_ticks"](0.5, 1 / 60), 30)
            self.assertEqual(MOD["seg_ticks"](0.001, 1 / 20), 1)
            self.assertEqual(cases[1].watch, [])

    def test_parse_rejects_bad_headers(self):
        with tempfile.TemporaryDirectory() as tmp:
            p = Path(tmp) / "bad.txt"
            p.write_text("seg 0.1 0 0 0 0 0 0\n")
            with self.assertRaises(ValueError):
                MOD["parse_scenarios"](p)
            p.write_text("case 1 start 0 0 0 0 0 0 0 0 2\nseg 0.1 0 0 0 0 0 0\n")
            with self.assertRaises(ValueError):
                MOD["parse_scenarios"](p)

    def test_compare_case_pass_and_failures(self):
        with tempfile.TemporaryDirectory() as tmp:
            p = Path(tmp) / "s.txt"
            p.write_text("case 1 start 0 0 0 0 0 0 0 0 1 watch *13\nseg 0.1 0 0 0 0 0 0\n")
            case = MOD["parse_scenarios"](p)[0]
            dt = 0.1
            actor_og = {
                (1, 0): {"pos": (0.0, 0.0, 0.0), "vel": (0.0, 0.0, 0.0), "on_ground": 1, "water_level": 0, "health": 500.0},
                (1, 1): {"pos": (10.0, 0.0, 0.0), "vel": (100.0, 0.0, 0.0), "on_ground": 1, "water_level": 0, "health": 500.0},
            }
            actor_ok = {
                (1, 0): {"pos": (0.0, 0.0, 0.0), "vel": (0.0, 0.0, 0.0), "on_ground": 1, "water_level": 0, "health": 500.0},
                (1, 1): {"pos": (10.005, 0.0, 0.0), "vel": (100.005, 0.0, 0.0), "on_ground": 1, "water_level": 0, "health": 500.0},
            }
            mov_og = {
                (1, 0, "*13"): {"pos": (0.0, 0.0, 0.0), "vel": (0.0, 0.0, 0.0), "move_state": 1},
                (1, 1, "*13"): {"pos": (0.0, 0.0, 20.0), "vel": (0.0, 0.0, 200.0), "move_state": 2},
            }
            res = MOD["compare_case"](case, dt, actor_og, actor_ok, mov_og, mov_og, 0.01, 0.01, 0.01)
            self.assertFalse(res["failed"])

            # Mover mismatch fails independently of matching actor.
            mov_bad = dict(mov_og)
            mov_bad[(1, 1, "*13")] = {"pos": (0.0, 0.0, 18.0), "vel": (0.0, 0.0, 200.0), "move_state": 2}
            res_m = MOD["compare_case"](case, dt, actor_og, actor_ok, mov_og, mov_bad, 0.01, 0.01, 0.01)
            self.assertTrue(res_m["failed"])
            self.assertIsNone(res_m["actor_first_diff"])
            self.assertEqual(res_m["mover_first_diff"]["tick"], 1)

            # Ground mismatch fails even with identical position/velocity.
            actor_g = dict(actor_og)
            actor_g[(1, 1)] = dict(actor_og[(1, 1)], on_ground=0)
            res_g = MOD["compare_case"](case, dt, actor_og, actor_g, mov_og, mov_og, 0.01, 0.01, 0.01)
            self.assertTrue(res_g["failed"])
            self.assertEqual(res_g["ground_mismatches"], 1)

    def test_csv_readers_accept_gzip(self):
        with tempfile.TemporaryDirectory() as tmp:
            a_gz = Path(tmp) / "og-20.actor.csv.gz"
            a_gz.write_bytes(gzip.compress(b"1,0,1.0,0,1,2,3,4,5,6,1,0,0,0,0,500\n"))
            rows = MOD["read_actor_csv"](a_gz)
            self.assertEqual(rows[(1, 0)]["pos"], (1.0, 2.0, 3.0))
            m_gz = Path(tmp) / "og-20.movers.csv.gz"
            m_gz.write_bytes(gzip.compress(b"1,0,1.0,*13,func_door,d1,0,0,10,0,0,200,2\n"))
            mrows = MOD["read_movers_csv"](m_gz)
            self.assertEqual(mrows[(1, 0, "*13")]["move_state"], 2)

    def test_reference_identity_mismatch_rejected(self):
        with tempfile.TemporaryDirectory() as tmp:
            scen = Path(tmp) / "s.txt"
            scen.write_text("case 1 start 0 0 0 0 0 0 0 0 1\nseg 0.1 0 0 0 0 0 0\n")
            ref = Path(tmp) / "ref"
            ref.mkdir()
            (ref / "identity.json").write_text(
                json.dumps({"map": "other", "scenarios_sha256": "deadbeef", "engine_sha256": MOD["ENGINE_SHA256"], "rates": [20]})
            )
            proc = subprocess.run(
                [sys.executable, str(SCRIPT), "--map", "enter", "--scenarios", str(scen), "--rates", "20", "--reference", str(ref), "--out", str(Path(tmp) / "out")],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertNotEqual(proc.returncode, 0)
            self.assertIn("identity mismatch", proc.stderr)


if __name__ == "__main__":
    unittest.main()
