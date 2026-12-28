"""Coarse visibility checks for EffectLab's fixed 640x480 live views.

For the additional spray checks, capture these bays from shine-rust:
python3 effectlab/suite.py target/sprays Particles01 Particles04 Particles05 Particles06
python3 effectlab/check_visibility.py target/sprays --particles
"""
import argparse
import sys
from pathlib import Path

from PIL import Image, ImageChops, ImageStat
from summarize import gold_pixels, rows
from suite import LIQUIDS


def check_liquids(root):
    seen = set()
    failed = []
    for key, name, frame, *_ in rows(root):
        if key not in LIQUIDS:
            continue
        seen.add(key)
        # Thin strip just below the near-horizontal pool surface; the low
        # pads instead occupy the foreground left of the weapon.
        pad = key.startswith(("Heat", "Acid", "Floors"))
        box = (176, 350, 360, 464) if pad else (180, 269, 380, 286)
        for backend in ("", "legacy", "modern"):
            folder = root / key / "captures" / backend
            with Image.open(folder / f"{frame}.png") as image:
                crop = image.convert("RGB").crop(box)
            if not backend:
                original = crop
            stats = ImageStat.Stat(crop)
            error = sum(ImageStat.Stat(ImageChops.difference(original, crop)).mean) / 3
            label = f"{key} {name} {frame} {backend or 'original'}"
            print(f"{label}: crop MAE {error:.2f}")
            if max(stats.stddev) < 1 or error > (20 if pad else 12):
                failed.append(f"{label}: flat or mismatched liquid crop ({error:.2f})")
            if frame == "live23":
                with Image.open(folder / "live20.png") as image:
                    before = image.convert("RGB").crop(box)
                motion = sum(ImageStat.Stat(ImageChops.difference(before, crop)).mean) / 3
                if motion < 0.25:
                    failed.append(f"{label}: little frame change ({motion:.2f})")
    failed.extend(f"Missing comparison: {key}" for key in sorted(set(LIQUIDS) - seen))
    if failed:
        sys.exit("\n".join(failed))


def bright(rgb):
    return min(rgb) > 160


def colorful(rgb):
    return max(rgb) - min(rgb) > 75


def count(path, predicate, bounds):
    if predicate is None:
        return gold_pixels(path)
    with Image.open(path) as image:
        if image.size != (640, 480):
            raise ValueError(f"Unexpected size: {path}")
        crop = image.convert("RGB").crop(bounds)
        return sum(n for n, rgb in crop.getcolors(crop.width * crop.height) if predicate(rgb))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--submerged", action="store_true", help="Check combined water, fog and view tint")
    mode.add_argument("--liquids", action="store_true", help="Check all liquid surface crops and frame changes")
    mode.add_argument("--liquid-fog", action="store_true", help="Check the eight liquid fog volumes")
    mode.add_argument("--particles", action="store_true", help="Check the four additional spray bays only")
    mode.add_argument("--sky-panels", action="store_true", help="Expect the rear wall behind each sky panel")
    mode.add_argument("--floors", action="store_true", help="Check only the four animated floor bays")
    args = parser.parse_args()
    root = args.root
    if args.liquids:
        check_liquids(root)
        sys.exit(0)
    center = (168, 87, 472, 280)
    horizon = (254, 114, 400, 272)
    fire = (210, 60, 430, 270)
    floor = (176, 350, 360, 464)  # exclude weapon, labels and adjacent samples
    floors = {
        "Floors01": (lambda c: min(c[0], c[2]) > c[1] + 30, 1500, floor),
        "Floors02": (lambda c: c[0] > 120 and c[0] > c[1] > c[2] + 15, 8000, floor),
        "Floors03": (lambda c: c[2] > max(c[:2]) + 25, 400, floor),
        "Floors04": (lambda c: c[0] > max(c[1:]) + 25, 400, floor),
    }
    cases = {
        **floors,
        "Fire01": (lambda c: c[0] > c[1] + 50, 20000, fire),
        "Atmosphere01": (lambda c: c[2] > c[0] + 10, 8000, horizon),
        "Atmosphere02": (lambda c: c[0] > c[2] + 10, 8000, horizon),
        "Flags11": (None, 1000, None),          # gold through holes
        "Atmosphere05": (bright, 5000, center), # white fog
        # The tall room puts the first flakes near the ceiling, above
        # the wall lights. At this distance they sample smaller mip levels.
        "Particles07": (lambda c: min(c) > 70, 30, (240, 50, 400, 125)),
        "Mirrors01": (colorful, 5000, center),  # remote stained glass
        "Mirrors09": (colorful, 500, center),   # reflected gold
    }
    if args.floors:
        cases = floors
    fog_box = (198, 120, 442, 270)
    if args.submerged:
        cases = {
            "Submerged01": (lambda c: c[2] > c[1] > c[0] + 20, 18000, fog_box),
            "Submerged02": (lambda c: c[1] > max(c[0], c[2]) + 25, 18000, fog_box),
            "Submerged03": (lambda c: c[0] > c[1] > c[2] + 20, 18000, fog_box),
        }
    if args.liquid_fog:
        red = lambda c: c[0] > c[1] + 50 and c[0] > 110
        green = lambda c: c[1] > max(c[0], c[2]) + 70
        blue = lambda c: min(c[1], c[2]) > c[0] + 50 and c[2] > c[1]
        yellow = lambda c: min(c[0], c[1]) > c[2] + 60
        cases = {f"LiquidFog{i:02}": (predicate, 18000, fog_box) for i, predicate in
                 enumerate([red, red, green, green, blue, green, red, yellow], 1)}
    if args.sky_panels:
        cases = {key: (lambda c: max(c) < 12, 18000, horizon)
                 for key in ("Atmosphere01", "Atmosphere02")}
    if args.particles:
        # Exclude the gold numbers and neighboring snow. Smoke rises
        # above the standard crop; the bare wall here has ~90 bright pixels.
        cases = {
            "Particles01": (lambda c: c[0] > 130 and c[0] > c[1] + 30, 10, (290, 75, 350, 145)),
            "Particles04": (lambda c: c[2] >= c[0] + 4, 400, center),
            "Particles05": (lambda c: min(c) >= 46, 200, (310, 48, 330, 88)),
            "Particles06": (bright, 100, (292, 55, 348, 130)),
        }
    checked = set()
    failed = []
    for row in rows(root):
        key, name, frame = row[:3]
        if key not in cases:
            continue
        # A uniformly bright panel passed the pixel test even when the
        # opacity gradient was wrong (MAE > 33 on both backends).
        if key == "Atmosphere05":
            for backend, error in zip(("legacy", "modern"), row[11:13]):
                if not 0 <= error <= 8:
                    failed.append(f"{key} {frame} {backend}: fog MAE {error} outside [0, 8]")
        checked.add(key)
        if args.submerged and max(row[11:13]) > 5:
            failed.append(f"{key} {frame}: submerged full-frame MAE exceeds 5")
        predicate, minimum, bounds = cases[key]
        for backend in ("", "legacy", "modern"):
            path = root / key / "captures" / backend / f"{frame}.png"
            if args.submerged and backend:
                # Check both tint and alignment without registering the images.
                with Image.open(path.parent.parent / path.name) as og, Image.open(path) as native:
                    for part, box, limit in (("glove", (431, 431, 491, 476), 5),
                                             ("pistol", (411, 341, 468, 381), 11)):
                        crops = [im.crop(box).convert("RGB") for im in (og, native)]
                        mae = sum(ImageStat.Stat(ImageChops.difference(*crops)).mean) / 3
                        if mae > (2 if part == "glove" else 8):
                            failed.append(f"{path}: {part} alignment crop MAE {mae:.2f}")
                        a, b = [ImageStat.Stat(im).mean for im in crops]
                        delta = max(abs(x - y) for x, y in zip(a, b))
                        if delta > limit:
                            failed.append(f"{path}: {part} mean channel difference {delta:.2f} > {limit}")
            pixels = count(path, predicate, bounds)
            print(f"{key} {name} {frame} {backend or 'original'}: {pixels}")
            if pixels < minimum:
                failed.append(f"{path}: {pixels} < {minimum}")
            if key in floors and frame == "live23":
                with Image.open(path.with_name("live20.png")) as a, Image.open(path) as b:
                    delta = ImageChops.difference(a.convert("RGB").crop(floor), b.convert("RGB").crop(floor))
                    if sum(ImageStat.Stat(delta).mean) / 3 < 0.5:
                        failed.append(f"{path}: no appreciable floor motion")
            if bounds in (horizon, fire, fog_box):
                with Image.open(path) as image:
                    crop = image.convert("RGB").crop(bounds)
                if not backend:
                    reference = crop
                else:
                    error = sum(ImageStat.Stat(ImageChops.difference(reference, crop)).mean) / 3
                    limit = {fire: 1, fog_box: 3, horizon: 5}[bounds]
                    if error > limit:
                        failed.append(f"{path}: crop MAE {error:.2f} > {limit}")
    failed.extend(f"Missing comparison: {key}" for key in sorted(cases.keys() - checked))
    if failed:
        sys.exit("\n".join(failed))
