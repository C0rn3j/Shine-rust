import unittest

from compare import live_metadata


class LiveClocks(unittest.TestCase):
    trace = "640 480 0 2.03833 21 1.999999 2640 40 55.39 0 1 0 0 0 1 1 1.3333334"

    def test_archived_trace_keeps_its_metadata(self):
        old = live_metadata(self.trace, (640, 480))
        current = live_metadata(self.trace + " 2.03833 1471.9", (640, 480))
        self.assertEqual(current.pop("material_time"), 1471.9)
        self.assertEqual(current.pop("scene_time"), 2.03833)
        self.assertEqual(current, old)

    def test_reject_incomplete_or_invalid_clocks(self):
        for suffix in (" 1", " 1 nan", " inf 1", " 1 -1", " 1 2 3"):
            with self.subTest(suffix=suffix), self.assertRaises(ValueError):
                live_metadata(self.trace + suffix, (640, 480))
