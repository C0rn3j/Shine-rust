"""Verify capture provenance and emit a compact CSV for a suite directory."""
import argparse
import csv
import hashlib
import json
import math
from pathlib import Path
import sys

from PIL import Image, ImageDraw


def gold_pixels(path):
    """Fixed interior crop excludes neighboring panels, HUD and weapon."""
    with Image.open(path) as image:
        if image.size != (640, 480):
            raise ValueError(f"Unexpected size: {path}")
        crop = image.convert("RGB").crop((205, 85, 435, 270))
        pixels = crop.get_flattened_data() if hasattr(crop, "get_flattened_data") else crop.getdata()
        return sum(r > 55 and g > 35 and r > g and g > 2*b for r, g, b in pixels)


def rows(root):
    reports = sorted(root.glob("*/captures/report.json"))
    if not reports:
        raise ValueError(f"No capture reports under {root}")
    for path in reports:
        lab = path.parents[1]
        report = json.loads(path.read_text())
        key = report["start"]
        shot = json.loads((lab / "shots.json").read_text())[key]
        digest = hashlib.sha256((lab / "EffectLab.slv").read_bytes()).hexdigest()
        if digest != report["sha256"] or key != lab.name or not shot["enabled"]:
            raise ValueError(f"Mismatched or disabled fixture: {path}")
        for field, filename in (("labels_sha256", "labid.stx"), ("sprays_sha256", "LabSprays.ses")):
            if field in report and hashlib.sha256((lab / filename).read_bytes()).hexdigest() != report[field]:
                raise ValueError(f"Mismatched {filename}: {path}")
        if set(report["frames"]) != {"live20", "live23"}:
            raise ValueError(f"Incomplete frames: {path}")
        for frame, meta in report["frames"].items():
            x, y, z, yaw, pitch, roll, fov = meta["camera"]
            if "material_time" in meta:
                pose = [x, y, z, yaw, pitch, meta["scene_time"], fov, meta["material_time"]]
                if key.startswith("Submerged") or "weapon_spring" in meta or len(report["poses"][frame]) == 9:
                    px, py = meta["projection_xy"]
                    pose.append(py / px)
                pose.extend(meta.get("weapon_spring", []))
                pose.extend(meta.get("weapon_bob", []))
                if len(report["poses"][frame]) == 20:
                    pose.extend(meta["forward"] + meta["up"])
                if report["poses"][frame] != pose:
                    raise ValueError(f"Native replay differs from captured pose or clocks: {path} {frame}")
            row_y = shot.get("row_y")
            if row_y is None:
                if key.startswith("Submerged") and "spawn_y" in shot:
                    row_y = shot["spawn_y"] - 146
                elif "emitter" in shot and "spawn_y" in shot:
                    row_y = shot["spawn_y"] - 320
                else:
                    row_y = (int(shot["pose"][1]) // 512) * 512
            if key.startswith("Submerged") and not (row_y + 112 < y < row_y + 248 and 0 < z < 112):
                raise ValueError(f"Camera outside water: {path} {frame}")
            # Sonic knockback displaces and pitches the view after spawn.
            # Verify the spawn on the initial trace and bound the later motion.
            sonic = (shot.get("scenario") == report.get("scenario")
                     and (shot.get("scenario") or {}).get("kind") == "sonic_explode")
            spawn_y = shot.get("spawn_y", row_y + 40)
            if sonic:
                sx, sy, _, syaw, spitch = report["poses"]["live0"][:5]
                if (abs(sx - shot["pose"][0]) > 1 or abs(sy - spawn_y) > 1
                        or max(abs(syaw), abs(spitch)) > .1):
                    raise ValueError(f"Unexpected initial spawn: {path}")
            if (abs(x - shot["pose"][0]) > 1 or abs(y - spawn_y) > (32 if sonic else 1)
                    or max(abs(yaw), abs(roll)) > .1 or abs(pitch) > (2 if sonic else .1)
                    or not math.isclose(fov, 73.74, abs_tol=3 if key.startswith("Submerged") else .1)):
                raise ValueError(f"Unexpected spawn or projection: {path} {frame}")
            errors = [report["comparisons"][b][frame]["mean_absolute_error"]
                      for b in ("legacy", "modern")]
            gold = [gold_pixels(path.parent / b / f"{frame}.png")
                    for b in ("", "legacy", "modern")] if key == "Flags11" else [""] * 3
            yield [key, shot["name"], frame, meta["time"], x, y, z, yaw, pitch, roll, fov,
                   *[round(v, 5) for v in errors], *gold, digest,
                   meta.get("scene_time", ""), meta.get("material_time", "")]


def sheet(root, records, output):
    samples = [row for row in records if row[2] == "live20"]
    canvas = Image.new("RGB", (960, 26 + 264 * len(samples)), "#15171b")
    draw = ImageDraw.Draw(canvas)
    for column, title in enumerate(("Original", "Legacy", "Modern")):
        draw.text((column * 320 + 8, 6), title)
    for i, (key, name, frame, *_) in enumerate(samples):
        y = 26 + i * 264
        draw.text((8, y + 4), f"{key} / {name}", fill="#f3bf58")
        for column, backend in enumerate(("", "legacy", "modern")):
            with Image.open(root / key / "captures" / backend / f"{frame}.png") as image:
                canvas.paste(image.resize((320, 240)), (column * 320, y + 24))
    canvas.save(output)


def gallery_sheet(root, output):
    """Keep disabled and utility slots labelled so gaps are distinguishable from render bugs."""
    lab = root / "Flags11"
    shots = json.loads((lab / "shots.json").read_text())
    columns = 6
    canvas = Image.new("RGB", (columns * 240, math.ceil(len(shots) / columns) * 208), "#15171b")
    draw = ImageDraw.Draw(canvas)
    for i, (key, shot) in enumerate(shots.items()):
        x, y = i % columns * 240, i // columns * 208
        draw.text((x + 5, y + 6), f"{key} / {shot['name']}", fill="#f3bf58")
        if not shot["enabled"]:
            draw.text((x + 5, y + 90), "Missing asset", fill="#ff9280")
            continue
        view = next((v for v in ("surface", "approach") if v in shot), "0")
        with Image.open(lab / "captures" / "modern" / f"{key}_{view}.png") as image:
            canvas.paste(image.resize((240, 180)), (x, y + 24))
        if shot["name"].startswith("T00/"):
            draw.text((x + 5, y + 90), "Invisible utility surface")
    canvas.save(output)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("root", type=Path)
    parser.add_argument("--sheet", type=Path)
    parser.add_argument("--gallery", type=Path, help="Modern contact sheet; requires suite.py --gallery")
    args = parser.parse_args()
    records = list(rows(args.root))
    if args.sheet:
        sheet(args.root, records, args.sheet)
    if args.gallery:
        gallery_sheet(args.root, args.gallery)
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow(("bay name frame seconds x y z yaw pitch roll vfov legacy_mae modern_mae "
                     "original_gold legacy_gold modern_gold slv_sha256 scene_time material_time").split())
    writer.writerows(records)
