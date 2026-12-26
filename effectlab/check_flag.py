"""Check Materials01 against OG and save full-screen difference sheets."""
import argparse
import json
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFont, ImageStat


def check_flag(root):
    captures = root / "Materials01/captures"
    frames = json.loads((captures / "report.json").read_text())["frames"]
    failures = []
    for frame in ("live20", "live23"):
        og = Image.open(captures / f"{frame}.png").convert("RGB")
        # Inside the moving edges, clear of the console and weapon.
        box = (200, 48, 440, 282)
        if og.size != (640, 480) or ImageStat.Stat(og.crop(box)).stddev[0] < 15:
            raise ValueError(f"{frame}: expected the textured red flag")
        for backend in ("legacy", "modern"):
            folder = captures / backend
            native = Image.open(folder / f"{frame}.png").convert("RGB")
            delta = ImageChops.difference(og, native)
            r, g, b = delta.split()
            peak = ImageChops.lighter(r, ImageChops.lighter(g, b))
            crop = peak.crop(box)
            changed = crop.width * crop.height - crop.histogram()[0]
            maximum = crop.getextrema()[1]
            print(f"{backend} {frame}: {changed} flag pixels differ, maximum delta {maximum}")
            if maximum > 1 or changed > 100:
                failures.append(f"{backend} {frame}")
            # Check every pixel except the console strip and the fixed
            # hand/pistol rectangle. Keep both in the full-screen diff.
            # The third console line can extend through y=48 (net_crypt).
            regions = [(0, 49, 640, 300), (0, 300, 378, 480), (561, 300, 640, 480)]
            background = [peak.crop(region) for region in regions]
            dots = sum(sum(area.histogram()[1:]) for area in background)
            worst = max(area.getextrema()[1] for area in background)
            print(f"{backend} {frame}: {dots} background pixels differ, maximum delta {worst}")
            if dots:
                failures.append(f"{backend} {frame} background")
            weapon = peak.crop((378, 300, 561, 480))
            hist = weapon.histogram()
            error = int(sum(ImageStat.Stat(delta.crop((378, 300, 561, 480))).sum))
            print(f"{backend} {frame}: {sum(hist[1:])} weapon pixels differ, "
                  f"{sum(hist[6:])} above 5, total absolute RGB error {error}")
            # Archived captures lack the independent landing spring.
            if "weapon_spring" in frames[frame] and (
                sum(hist[1:]) > 200 or error > 750 or sum(hist[6:]) > 3
            ):
                failures.append(f"{backend} {frame} weapon")
            mask = peak.point(lambda v: 255 if v else 0)
            amplified = delta.point(lambda v: min(255, v * 8))
            sheet = Image.new("RGB", (1310, 1050), "#171b22")
            draw = ImageDraw.Draw(sheet)
            panels = [(f"OG / {frame}", og), (f"ShineNative / {backend}", native),
                      ("Absolute RGB difference x8", amplified), ("White = any difference", mask)]
            for i, (label, image) in enumerate(panels):
                x, y = 10 + i % 2 * 650, i // 2 * 520
                draw.text((x, y + 8), label, font=ImageFont.load_default(size=20))
                sheet.paste(image, (x, y + 40))
            sheet.save(folder / f"{frame}-full.png")
    if failures:
        raise SystemExit(f"Flag comparison failed: {failures}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    check_flag(parser.parse_args().root)
