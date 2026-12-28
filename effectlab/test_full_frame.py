import tempfile
import unittest
from pathlib import Path

from PIL import Image

from check_full_frame import check_bay, glyphs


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
