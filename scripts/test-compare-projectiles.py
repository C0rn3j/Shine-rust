import runpy
import tempfile
import unittest
import xml.etree.ElementTree as ET
from pathlib import Path

tool = runpy.run_path(str(Path(__file__).with_name("compare-projectiles.py")))


class ProjectileComparison(unittest.TestCase):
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

    def test_identical_and_plot(self):
        self.assertIsNone(tool["compare"](self.track, self.track, 0, 0)["first"])
        tool["plot"](self.path, self.track, self.track)
        ET.parse(self.path)


if __name__ == "__main__":
    unittest.main()
