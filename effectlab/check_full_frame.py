"""Compare EffectLab live RGB frames, including weapon, excluding console glyphs."""
import argparse
import hashlib
import json
from pathlib import Path

from PIL import Image, ImageChops


def image(path):
    with Image.open(path) as src:
        if src.size != (640, 480):
            raise ValueError(f"{path}: expected 640x480")
        return src.convert("RGB")


def console_mask(root):
    # Derive the fixed text from OG alone. Other bays can have white signs
    # behind these messages, so never select by color on the frame under test.
    ref = image(root / "Materials44/captures/live20.png")
    yellow = (255, 255, 0)
    lines = [(4, 7, 403, 19, yellow), (4, 23, 70, 32, yellow),
             (4, 37, 184, 47, (255, 255, 255))]
    mask = {}
    bits = bytearray()
    for left, top, right, bottom, color in lines:
        for y in range(top, bottom):
            for x in range(left, right):
                matches = ref.getpixel((x, y)) == color
                bits.append(matches)
                if matches:
                    mask[x, y] = color
    if hashlib.sha256(bits).hexdigest() != "b6d52e8b788e514d306a3b09f98c6d9e2a62d64a6f25fbb1e3d35c6659e168b2":
        raise ValueError("Unexpected Materials44 console glyphs; inspect OG before masking")
    return mask


def check_bay(root, key, mask, *, sheets=False):
    folder = root / key / "captures"
    if json.loads((folder / "report.json").read_text())["start"] != key:
        raise ValueError(f"{key}: wrong spawn")
    counts = []
    for backend in ("legacy", "modern"):
        for frame in ("live20.png", "live23.png"):
            og = image(folder / frame)
            native = image(folder / backend / frame)
            delta = ImageChops.difference(og, native)
            for xy, color in mask.items():
                if og.getpixel(xy) != color:
                    raise ValueError(f"{key} {frame}: unexpected OG console at {xy}")
                delta.putpixel(xy, (0, 0, 0))
            red, green, blue = delta.split()
            peak = ImageChops.lighter(red, ImageChops.lighter(green, blue))
            counts.append(sum(peak.histogram()[1:]))
            if sheets:
                sheet = Image.new("RGB", (1280, 960))
                sheet.paste(og, (0, 0))
                sheet.paste(native, (640, 0))
                sheet.paste(delta.point(lambda n: min(255, n * 16)), (0, 480))
                sheet.paste(peak.point(lambda n: 255 if n else 0), (640, 480))
                sheet.save(folder / backend / f"compare-{frame}")
    return counts


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path, help="suite.py output including Materials44")
    parser.add_argument("bays", nargs="*", default=["Materials44"])
    parser.add_argument("--sheets", action="store_true", help="Save OG, Native, 16× RGB difference and changed pixels per frame and backend")
    args = parser.parse_args()
    mask = console_mask(args.root)
    failed = False
    for key in args.bays:
        counts = check_bay(args.root, key, mask, sheets=args.sheets)
        print(f"{key}: Legacy {counts[0]}/{counts[1]} · Modern {counts[2]}/{counts[3]}")
        failed |= any(counts)
    raise SystemExit(int(failed))
