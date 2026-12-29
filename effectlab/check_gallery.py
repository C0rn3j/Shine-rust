"""Verify the complete gallery and make a short, labelled visual index."""
import argparse
import json
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFont


TOUR = """Materials12 Flags11 Animation08 Water02 Fire01 Lighting01 Mirrors01 Atmosphere01
          Particles07 Interactive03 Physics04 Gameplay01 Weapons03 Sprays01 Sprays02 Sparks10 Lighting03""".split()


def check(lab):
    shots = json.loads((lab / "shots.json").read_text())
    for backend in ("legacy", "modern"):
        folder = lab / "captures" / backend
        count = 0
        for key, shot in shots.items():
            if not shot["enabled"]:
                continue
            views = [str(i) for i in range(len(shot["times"]))]
            views.extend(v for v in ("surface", "back", "inside", "approach") if v in shot)
            for view in views:
                with Image.open(folder / f"{key}_{view}.png") as image:
                    if image.size != (640, 480):
                        raise ValueError(f"{backend}: wrong dimensions for {key}_{view}")
                    image.verify()
                count += 1
        # Compare inside the exhibit, clear of the weapon, labels and adjacent bays.
        moving = ["Animation08", "Animation16", "Lighting03", "Particles07", "Particles08",
                  "Sprays01", "Sprays03", *[f"Sparks{i:02}" for i in range(1, 15)],
                  *[f"Flags{i:02}" for i in range(1, 16)]]
        # A map client_effect has no beam endpoint. Previously the neighboring
        # droplets crossed this crop and incorrectly counted as beam motion.
        for key in [*moving, "Sprays02"]:
            frames = []
            for index in (0, 1):
                with Image.open(folder / f"{key}_{index}.png") as image:
                    frames.append(image.convert("RGB").crop((206, 120, 378, 342)))
            changed = ImageChops.difference(*frames).getbbox()
            if key == "Sprays02" and changed:
                raise ValueError(f"{backend}: unexpected motion in endpoint-free LabBeam")
            if key in moving and not changed:
                raise ValueError(f"{backend}: stationary {key}")
        print(f"{backend}: {count} views, {len(moving)} animated samples changed")
        sheet = Image.new("RGB", (4 * 320, 4 * 282), "#0b1725")
        draw = ImageDraw.Draw(sheet)
        font = ImageFont.load_default(size=15)
        for i, key in enumerate(TOUR):
            shot = shots[key]
            view = "0" if "emitter" in shot else next((v for v in ("surface", "approach") if v in shot), "0")
            x, y = (i % 4) * 320, (i // 4) * 282
            with Image.open(folder / f"{key}_{view}.png") as image:
                sheet.paste(image.resize((320, 240)), (x, y))
            bay, name, source = shot["label"]
            draw.text((x+6, y+242), f"{bay}   {name}", font=font, fill="white")
            draw.text((x+6, y+260), source, font=font, fill="#ffce57")
        sheet.save(folder / "tour.png")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("lab", type=Path)
    check(parser.parse_args().lab)
