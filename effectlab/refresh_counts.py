"""Refresh existing two-frame checklist rows from a verified suite."""
import argparse
from pathlib import Path
import re

from PIL import ImageChops

from check_full_frame import check_bay, console_mask, image
from summarize import rows


def crop_count(folder, key):
    box = (200, 52, 440, 290)
    if key.startswith(("Water", "Liquids", "Pools")):
        box = (180, 269, 380, 286)
    elif key.startswith(("Floors", "Heat", "Acid")):
        box = (176, 350, 360, 464)
    worst = 0
    for frame in ("live20.png", "live23.png"):
        original = image(folder / frame).crop(box)
        for backend in ("legacy", "modern"):
            native = image(folder / backend / frame).crop(box)
            r, g, b = ImageChops.difference(original, native).split()
            peak = ImageChops.lighter(r, ImageChops.lighter(g, b))
            worst = max(worst, peak.width * peak.height - peak.histogram()[0])
    return worst


def refresh(root, text):
    mask = console_mask(root)
    for key in sorted({row[0] for row in rows(root)}):
        counts = check_bay(root, key, mask)
        crop = crop_count(root / key / "captures", key)
        pattern = rf"^- \[[ x]\] ({re.escape(key)} .+? — )\d+/\d+ · \d+/\d+ · \d+$"
        mark = " " if any(counts) else "x"
        values = "{}/{} · {}/{}".format(*counts)
        text, changed = re.subn(pattern, rf"- [{mark}] \g<1>{values} · {crop}", text, flags=re.M)
        if changed != 1:
            raise ValueError(f"{key}: expected one numeric checklist row, got {changed}")
    return text


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("suite", type=Path)
    parser.add_argument("document", type=Path)
    args = parser.parse_args()
    args.document.write_text(refresh(args.suite, args.document.read_text()))
