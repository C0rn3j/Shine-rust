"""Coarse visibility checks for EffectLab's fixed 640x480 live views."""
import sys
from pathlib import Path

from PIL import Image
from summarize import gold_pixels, rows


def bright(rgb):
    return min(rgb) > 160


def colorful(rgb):
    return max(rgb) - min(rgb) > 75


def count(path, predicate):
    if predicate is None:
        return gold_pixels(path)
    with Image.open(path) as image:
        crop = image.convert("RGB").crop((168, 87, 472, 280))
        return sum(n for n, rgb in crop.getcolors(crop.width * crop.height) if predicate(rgb))


if __name__ == "__main__":
    root = Path(sys.argv[1])
    cases = {
        "Flags11": (None, 1000),          # gold through holes
        "Atmosphere05": (bright, 5000),   # white fog
        "Particles07": (bright, 40),      # snow
        "Mirrors01": (colorful, 5000),    # remote stained glass
        "Mirrors09": (colorful, 500),     # reflected gold
    }
    checked = set()
    failed = []
    for key, name, frame, *_ in rows(root):
        if key not in cases:
            continue
        checked.add(key)
        predicate, minimum = cases[key]
        for backend in ("", "legacy", "modern"):
            path = root / key / "captures" / backend / f"{frame}.png"
            pixels = count(path, predicate)
            print(f"{key} {name} {frame} {backend or 'original'}: {pixels}")
            if pixels < minimum:
                failed.append(f"{path}: {pixels} < {minimum}")
    failed.extend(f"Missing comparison: {key}" for key in sorted(cases.keys() - checked))
    if failed:
        sys.exit("\n".join(failed))
