import hashlib
import unittest

import progress_page as page


class ProgressPageTests(unittest.TestCase):
    def test_pixel_metrics(self):
        self.assertEqual(page.scores({"changed_pixels": 1, "mean_absolute_error": 25.5}, 4),
                         {"exact": 75, "similarity": 90, "mae": 25.5})
        self.assertNotEqual(page.percent(99.9999), "100.00%")
        for count, error in [(5, 0), (0, -1), (0, float("nan"))]:
            with self.assertRaises(ValueError):
                page.scores({"changed_pixels": count, "mean_absolute_error": error}, 4)

    def test_single_mode_report(self):
        demo = page.ROOT / "demos/enter-sp-2bots.sdm"
        report = dict(demo=str(demo), sha256=hashlib.sha256(demo.read_bytes()).hexdigest(),
                      width=2, height=2, backend="legacy", coronas=1, frames={})
        for n, changed in [("10", 4), ("2", 0)]:
            report["frames"][n] = {"original": {}, "playback": {
                "pixels": {"changed_pixels": changed, "mean_absolute_error": changed * 10}}}
        data = page.snapshot(report, "a" * 40)
        self.assertEqual(data["demo"], demo.stem)
        results = page.comparisons(data)
        self.assertEqual(list(results), ["playback"])
        self.assertEqual(list(results["playback"]["frames"]), ["2", "10"])
        self.assertEqual(results["playback"]["average"]["exact"], 50)
        data["sha256"] = "0" * 64
        with self.assertRaisesRegex(ValueError, "Demo differs"):
            page.comparisons(data)


if __name__ == "__main__":
    unittest.main()
