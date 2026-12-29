"""Verify exact RGB on the grates captured by suite.py (Materials10–48)."""
import argparse
import json
from pathlib import Path

from PIL import Image, ImageChops


def check_bay(bay):
    captures = bay / "captures"
    report = json.loads((captures / "report.json").read_text())
    if report["start"] != bay.name or report["size"] != [640, 480]:
        raise ValueError(f"{bay}: expected a 640x480 live capture at this bay")
    # Keep the shaded lower rows. Stop above the weapon and below the console.
    box = (200, 52, 440, 290)
    failures = []
    for frame in ("live20.png", "live23.png"):
        og = Image.open(captures / frame).convert("RGB").crop(box)
        if og.getcolors(1) is not None:
            raise ValueError(f"{bay.name} {frame}: flat OG reference")
        for backend in ("legacy", "modern"):
            native = Image.open(captures / backend / frame).convert("RGB").crop(box)
            bounds = ImageChops.difference(og, native).getbbox()
            if bounds:
                failures.append(f"{bay.name} {backend} {frame}: RGB differences at crop bounds {bounds}")
    return failures


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("bays", nargs="*", default=[f"Materials{i:02}" for i in range(10, 49)])
    args = parser.parse_args()
    errors = [error for key in args.bays for error in check_bay(args.root / key)]
    if errors:
        raise SystemExit("\n".join(errors))
    print(f"{len(args.bays)} cutout crops matched OG on both frames and backends")
