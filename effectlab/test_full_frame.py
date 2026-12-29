import json
import tempfile
import unittest
from pathlib import Path

from PIL import Image

from check_full_frame import bay_metrics, check_bay, glyphs
from refresh_counts import refresh, verify_shots


class FullFrameTests(unittest.TestCase):
    def test_only_exact_glyph_pixels_are_excluded(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            folder = root / "Bay01/captures"
            folder.mkdir(parents=True)
            (folder / "report.json").write_text('{"start":"Bay01"}')
            white = (255, 255, 255)
            og = Image.new("RGB", (640, 480))
            og.putpixel((4, 8), white)
            og.putpixel((6, 8), white)
            mask, digest = glyphs(og, [(4, 8, 7, 9, white)])
            for frame in ("live20.png", "live23.png"):
                og.save(folder / frame)
                for backend in ("legacy", "modern"):
                    (folder / backend).mkdir(exist_ok=True)
                    native = Image.new("RGB", og.size)
                    native.putpixel((5, 8), (1, 0, 0))
                    native.save(folder / backend / frame)
            self.assertEqual(check_bay(root, "Bay01", mask, sheets=True), [1] * 4)
            with Image.open(folder / "modern/compare-live23.png") as sheet:
                self.assertEqual(sheet.getpixel((645, 488)), white)
                self.assertEqual(sheet.getpixel((644, 488)), (0, 0, 0))
                self.assertEqual(sheet.getpixel((5, 488)), (16, 0, 0))
            og.putpixel((6, 8), (0, 0, 0))
            self.assertNotEqual(glyphs(og, [(4, 8, 7, 9, white)])[1], digest)
            og.save(folder / "live23.png")
            with self.assertRaisesRegex(ValueError, "unexpected OG console"):
                check_bay(root, "Bay01", mask)

    def test_multi_mask_metrics_and_sheets_on_diff(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            folder = root / "Bay02/captures"
            folder.mkdir(parents=True)
            (folder / "report.json").write_text('{"start":"Bay02"}')
            yellow, cyan = (255, 255, 0), (0, 255, 255)
            mask_a = {(10, 10): yellow}
            mask_b = {(20, 20): cyan}
            og = Image.new("RGB", (640, 480))
            og.putpixel((20, 20), cyan)
            og.putpixel((250, 100), (10, 20, 30))
            for frame in ("live20.png", "live23.png"):
                og.save(folder / frame)
                for backend in ("legacy", "modern"):
                    (folder / backend).mkdir(exist_ok=True)
                    native = Image.new("RGB", og.size)
                    if frame == "live23.png":
                        native.putpixel((250, 100), (10, 25, 30))
                    else:
                        native.putpixel((250, 100), (10, 20, 30))
                    native.save(folder / backend / frame)
            metrics = bay_metrics(root, "Bay02", {"a": mask_a, "b": mask_b}, sheets_on_diff=True)
            self.assertEqual(metrics["counts"], [0, 1, 0, 1])
            self.assertEqual(metrics["crop"], 1)
            self.assertEqual(metrics["max_delta"], 5)
            self.assertFalse(metrics["backend_mismatch"])
            self.assertFalse((folder / "legacy/compare-live20.png").exists())
            self.assertTrue((folder / "legacy/compare-live23.png").exists())

    def test_verify_shots_detects_drift_and_mismatched_checkbox(self):
        with tempfile.TemporaryDirectory() as tmp:
            shots_path = Path(tmp) / "shots.json"
            shots_path.write_text(json.dumps({
                "Materials01": {"name": "Red", "missing": False},
                "Missing01": {"name": "Gone", "missing": True},
            }))
            good = (
                "- [x] Materials01 `Red` — 0/0 · 0/0 · 0\n"
                "- [ ] Missing01 `Gone` — missing asset\n"
                "- [ ] Players01 `BasterIdle` — 1/0 · 1/0 · 0 (enhanced)\n"
            )
            errors, std_n, enh_n = verify_shots(shots_path, good)
            self.assertEqual(errors, [])
            self.assertEqual((std_n, enh_n), (2, 1))

            bad = (
                "- [x] Materials01 `Wrong` — 1/0 · 1/0 · 0\n"
                "- [x] Missing01 `Gone` — missing asset\n"
                "- [x] Extra01 `Extra` — 0/0 · 0/0 · 0\n"
                "- [x] Players01 `BasterIdle` — 1/0 · 1/0 · 0 (enhanced)\n"
            )
            errors, _, _ = verify_shots(shots_path, bad)
            joined = "\n".join(errors)
            self.assertIn("Checkbox mismatch: Materials01", joined)
            self.assertIn("Missing row should be unchecked: Missing01", joined)
            self.assertIn("Extra bay IDs", joined)
            self.assertIn("Name mismatch for Materials01", joined)
            self.assertIn("Enhanced checkbox mismatch: Players01", joined)

    def test_refresh_enhanced_updates_only_enhanced_rows(self):
        from unittest.mock import patch
        doc = (
            "- [x] Weapons05 `weapon_rocketlauncher` — 0/0 · 0/0 · 0\n"
            "- [ ] Weapons05 `weapon_rocketlauncher` — 821/861 · 821/861 · 0 (enhanced)\n"
        )
        with patch("refresh_counts.console_masks", return_value={"timeout": {}}), \
             patch("refresh_counts.rows", return_value=[("Weapons05",), ("Materials44",)]), \
             patch("refresh_counts.bay_metrics", return_value={"counts": [49, 1, 49, 1], "crop": 0}):
            updated = refresh(Path("/unused"), doc, enhanced=True)
        self.assertIn("- [x] Weapons05 `weapon_rocketlauncher` — 0/0 · 0/0 · 0\n", updated)
        self.assertIn("- [ ] Weapons05 `weapon_rocketlauncher` — 49/1 · 49/1 · 0 (enhanced)\n", updated)
