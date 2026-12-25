import runpy
import tempfile
import unittest
import xml.etree.ElementTree as ET
from pathlib import Path

tool = runpy.run_path(str(Path(__file__).with_name("compare-projectiles.py")))


class ProjectileComparison(unittest.TestCase):
    def test_bot_replay_excludes_observed_positions_and_velocities(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "moves"
            def row(actor, spawn):
                return f"{actor} {spawn} 1.2 1.1 1.3 -80 0 0 -90 1.2 4 5 6 " + "999 " * 10 + "1\n"
            path.write_text(row(1, 1) + row(2, 1) + row(1, 0) + row(2, 0))
            self.assertEqual(tool["bot_inputs"](path), "4 5 6\n1.2 -80 0 0 -90 1\n")
            path.write_text(row(1, 1) + row(1, 1))
            with self.assertRaises(ValueError):
                tool["bot_inputs"](path)

    def test_cloud_schedule_checks_later_dispatches_despite_motion_difference(self):
        samples = {0: (), 1: (400, 1., .01), 2: (390, 1.1, .02)}
        actual = {**samples, 1: (300, 1., .01)}
        self.assertFalse(tool["cloud_schedule"](samples, actual, 0)["failed"])
        actual[2] = (300, 1.1, .03)
        self.assertTrue(tool["cloud_schedule"](samples, actual, 0)["failed"])
        del actual[2]
        self.assertTrue(tool["cloud_schedule"](samples, actual, 0)["failed"])

    def test_actor_event_phase_is_exact(self):
        state = (473., 0., 120., 0., 0., 96., -128., 4., 1.)
        for phase in (0, 1, 2):
            result = tool["compare_target"](state + (1,), state + (phase,), .01)
            self.assertEqual(result["failed"], phase != 1)

    def test_steering_requires_a_follow_window(self):
        prefix = "1 fire rocket -32 -128 4 0 0 64 -128 36 0 0 0 50 "
        for suffix in ("0 1", "60 6", "60 1.5"):
            self.path.write_text(prefix + suffix)
            self.assertRaises(ValueError, tool["scenarios"], self.path)

    def test_churn_distinguishes_reuse_from_same_dispatch_order(self):
        offsets = tool["churn_offsets"]
        self.assertEqual(offsets((51, 48, 48)), offsets((4, 1, 1)))
        self.assertNotEqual(offsets((51, 52, 48)), offsets((1, 4, 1)))
        for ids in [(), (2, 2, 1), (2, 1, 0), (1024, 1, 1)]:
            self.assertRaises(ValueError, offsets, ids)

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.path = Path(tmp.name) / "trace.csv"
        self.spawn = "1,0,0,spawn,1,2,3,4,5,6\n"
        self.motion = "1,1,0.05,move,1.2,2.25,3.3,4,5,6\n"
        self.track = self.read(self.spawn + self.motion)

    def read(self, text):
        self.path.write_text(text)
        return tool["read_trace"](self.path, {1: ("rocket", (1, 2, 3, 4, 5, 6))})[1]

    def test_bad_trace(self):
        for data in ("", self.spawn, self.spawn + self.motion * 2,
                     self.spawn + self.motion.replace("1.2", "nan"),
                     self.spawn.replace("1,2", "2,2") + self.motion):
            with self.subTest(data=data), self.assertRaises(ValueError):
                self.read(data)

    def test_differences(self):
        a, b = self.track
        for changed in (b._replace(event="bounce"), b._replace(dt=.01),
                        b._replace(pos=a.pos), b._replace(vel=(4, 5, 7))):
            r = tool["compare"](self.track, [a, changed], .01, .01)
            self.assertEqual(r["first"], (b, changed))
        r = tool["compare"](self.track, [a], .01, .01)
        self.assertEqual(r["first"], (b, None))

    def test_contact_report_uses_dispatch_time_and_rebound(self):
        a, b = self.track
        hit = b._replace(tick=2, event="bounce", dt=.01, vel=(-4, 5, 6))
        track = [a, b._replace(dt=.04), hit]
        result = tool["compare"](track, track, .01, .01)
        for side in ("original", "native"):
            contact, = result["contacts"][side]
            self.assertAlmostEqual(contact["seconds"], .05)
            self.assertEqual(contact["velocity"], hit.vel)
            self.assertEqual(contact["tick"], 2)

    def test_incomplete_or_wrong_rate(self):
        for dt, duration in ((.05, 2), (.025, .025)):
            with self.assertRaises(ValueError):
                tool["validate_duration"]({1: self.track}, dt, duration)
        tool["validate_duration"]({1: self.track}, .05, .05)

    def test_window_keeps_scheduled_substeps(self):
        a, b = self.track
        track = [a, b._replace(dt=.04), b._replace(dt=.01, tick=2), b._replace(tick=3)]
        tool["within_window"]({1: track}, .05, .05)
        self.assertEqual(len(track), 3)

    def test_capture_launch_time_only(self):
        self.path.write_text(self.spawn.strip() + ",1.1\n" + self.motion.strip() + ",1.15\n")
        starts = {}
        parsed = tool["read_trace"](self.path, {1: ("rocket", (1, 2, 3, 4, 5, 6))}, starts)
        self.assertEqual(starts, {1: 1.1})
        self.assertEqual(parsed[1], self.track)

    def test_fire_compares_spawn_instead_of_imposing_pose(self):
        self.path.write_text("1 fire rocket 0 0 4 0 0\n")
        cases = tool["scenarios"](self.path)
        a = self.read(self.spawn + self.motion)
        self.assertEqual(tool["read_trace"](self.path, cases)[1], a)
        changed = [a[0]._replace(pos=(0, 0, 4)), a[1]]
        self.assertEqual(tool["compare"](a, changed, .01, .01)["first"][0].tick, 0)

    def test_target_requires_start_and_end_and_detects_damage_or_push(self):
        start = "1,0,500,0,0,0,0\n"
        self.path.write_text(start)
        with self.assertRaises(ValueError):
            tool["target_states"](self.path, {1}, {1: self.track})
        self.path.write_text(start + "1,1,411,0,80,0,-12\n")
        end = tool["target_states"](self.path, {1}, {1: self.track})[1][1]
        self.assertFalse(tool["compare_target"](end, end, .01)["failed"])
        for change in [(410,0,80,0,-12), (411,0,80,0,12), (411,1,80,0,-12)]:
            self.assertTrue(tool["compare_target"](end, change, .01)["failed"])

    def test_moving_target_checks_pose_velocity_armor_and_ground(self):
        self.path.write_text("1 fire rocket -32 -128 4 0 0 64 -140 4 0 100 0 50\n")
        self.assertEqual(len(tool["scenarios"](self.path)[1][1]), 12)
        start = (500., 50., 0., 100., 0., 64., -140., 4., 1.)
        self.path.write_text("1,0,500,50,0,100,0,64,-140,4,1\n1,1,473,0,75,92,-206,64,-130,4,1\n")
        end = tool["target_states"](self.path, {1}, {1: self.track}, moving={1: start})[1][1]
        for i in range(9):
            change = list(end)
            change[i] -= 1
            self.assertTrue(tool["compare_target"](end, change, .01)["failed"])

    def test_landing_requires_complete_post_impact_motion(self):
        self.path.write_text("1 fire rocket -32 -128 4 0 0 64 -128 4 0 0 0 0 2\n")
        self.assertEqual(tool["scenarios"](self.path)[1][1][-1], 2)
        initial = {1: (500., 0., 0., 0., 0., 64., -128., 4., 1.)}
        for count in (3, 4, 5):
            self.path.write_text("".join(f"1,{i},500,0,0,0,0,64,-128,4,1\n" for i in range(count)))
            def read():
                return tool["target_states"](self.path, {1}, {1: self.track}, moving=initial, steps={1: 2})
            if count == 4:
                self.assertEqual(len(read()[1]), count)
            else:
                self.assertRaises(ValueError, read)

    def test_sonic_requires_delayed_samples_and_compares_clocks(self):
        rows = "1,0,500,0,0,0,0\n1,1,500,0,0,0,0,17,14\n"
        self.path.write_text(rows)
        with self.assertRaises(ValueError):
            tool["target_states"](self.path, {1}, {1: self.track}, {1}, {})
        self.path.write_text(rows + "1,2,419.0454,0,0,0,0,1.3,0.05\n")
        slots = {}
        state = tool["target_states"](self.path, {1}, {1: self.track}, {1}, slots)[1][2]
        self.assertLess(slots[1][1], slots[1][0])
        for i in (0, 4, 5, 6):
            changed = list(state)
            changed[i] += .02
            self.assertTrue(tool["compare_target"](state, changed, .01)["failed"])

    def test_identical_and_plot(self):
        self.assertIsNone(tool["compare"](self.track, self.track, 0, 0)["first"])
        tool["plot"](self.path, self.track, self.track)
        ET.parse(self.path)


if __name__ == "__main__":
    unittest.main()
