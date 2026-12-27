import unittest

from compare import droplet_seeds, live_metadata, spray_replay


class SprayReplay(unittest.TestCase):
    def test_pool_angle_follows_last_spray(self):
        counts = [5240, 6928, 8176, 9204, 10612, 11340, 12488, 13036, 14304, 15933]
        trace = "blood_flow 9 1.4887695 27632 192 0\n"
        seeds, replay = spray_replay(counts, trace)
        self.assertEqual(replay, trace.rstrip() + " 19598\n")
        self.assertEqual(seeds, list(droplet_seeds(counts[:-1] + [15932])))
        self.assertEqual(counts[-1], 15933)

    def test_seed_before_each_emission(self):
        state = 1
        for _ in range(21):
            state = (214013 * state + 2531011) & 0xffffffff
        self.assertEqual(list(droplet_seeds([21, 42])), [1, state])
        with self.assertRaises(ValueError):
            list(droplet_seeds([42, 21]))


class LiveClocks(unittest.TestCase):
    trace = "640 480 0 2.03833 21 1.999999 2640 40 55.39 0 1 0 0 0 1 1 1.3333334"

    def test_archived_trace_keeps_its_metadata(self):
        old = live_metadata(self.trace, (640, 480))
        current = live_metadata(self.trace + " 2.03833 1471.9", (640, 480))
        self.assertEqual(current.pop("material_time"), 1471.9)
        self.assertEqual(current.pop("scene_time"), 2.03833)
        self.assertEqual(current, old)

    def test_weapon_spring_preserves_renderer_clocks(self):
        meta = live_metadata(self.trace + " 2 1471 0 0 -0.048", (640, 480))
        self.assertEqual(meta["weapon_spring"], [0, 0, -0.048])
        self.assertEqual((meta["scene_time"], meta["material_time"]), (2, 1471))

    def test_reject_incomplete_or_invalid_clocks(self):
        for suffix in (" 1", " 1 nan", " inf 1", " 1 -1", " 1 2 3", " 1 2 0 0 nan"):
            with self.subTest(suffix=suffix), self.assertRaises(ValueError):
                live_metadata(self.trace + suffix, (640, 480))
