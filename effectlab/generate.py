"""Build a sealed, eastbound gallery. Run from the repository root."""
import argparse
import json
import re
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DATA = ROOT.parent / "NMG/HTT/Data"
WALL, GOLD = "T05/FLOR03G0", "T22/GOLD01Y1"
DETAIL, TRANS = 0x08000000, 0x10000000


def cases(data):
    scripts = {}
    for path in sorted((data / "Effectors").rglob("*")):
        if path.suffix.lower() == ".ses":
            for name in re.findall(r"(?im)^\s*\.effector\s+'([^']+)'", path.read_text("latin1")):
                scripts[name.lower()] = name
    table = (ROOT / "docs/ShineMap.md").read_text().split("### Standard effects")[1]
    standard = []
    for row in re.findall(r"^\| ([^|]+) \|", table, re.M)[2:]:
        name = row.strip().removesuffix(".tga")
        if name == "Tesla1 - 4":
            standard.extend(f"Tesla{i}" for i in range(1, 5))
        elif name == "T12/HOLE????":
            standard.extend(sorted(v for k, v in scripts.items() if re.fullmatch("t12/hole....", k)))
        else:
            standard.append(name)
    rooms = {
        "Materials": [],
        "Flags": [],
        "Animation": [],
        "Water": ["Water01Blue01", "Water01Blue08", "Water02Green01"],
        "Fire": [f"FireN{i:02}" for i in range(1, 10)] + ["FireBlue", "HotMetalN01"],
        "Lighting": ["LampFlareN01", "colored", "style"],
        "Mirrors": ["PortalN01"],
        "Atmosphere": ["StormBlueLi", "DayBlue"],
        "Particles": "SparkN01 SparkN02 SparkN03 RainN01 SmokeN01 BubbleN01 SnowN01 SnowN02".split(),
        "Interactive": "button door lift breakable trigger".split(),
        "Physics": "ladder playerclip swim jump".split(),
        "Gameplay": "item_health weapon_shotgun teleport destination spawn".split(),
    }
    for name in standard:
        for prefix, room in [
            ("Flag", "Flags"), (("Morph", "Scroll", "OverFlare", "FA01", "JumpArow"), "Animation"),
            ("Pool", "Water"), (("Tesla", "Lighting"), "Fire"), (("Mirror", "Tl"), "Mirrors"),
            ("Fog", "Atmosphere"), ("", "Materials"),
        ]:
            if name.startswith(prefix):
                rooms[room].append(name)
                break
    missing = [n for room, names in rooms.items() if room not in ("Interactive", "Physics", "Gameplay")
               for n in names if n not in ("colored", "style") and n.lower() not in scripts
               and not n.startswith("T00/")]
    pack = (data / "Textures/T12.stx").read_bytes().lower()
    missing.extend(n for n in standard if n.startswith("T12/") and n[4:].lower().encode() not in pack)
    return rooms, missing


def box(x, y, z, w, d, h, tex=WALL, contents=0, flags=0, face=None):
    lines = ["{"]
    for axis, length in enumerate((w, d, h)):
        for side in range(2):
            p = [x, y, z]
            p[axis] += side * length
            a, b = p.copy(), p.copy()
            a[(axis + 1 + side) % 3] += 64
            b[(axis + 2 - side) % 3] += 64
            visible = face is None or face == axis * 2 + side
            points = " ".join("(%d %d %d)" % tuple(v) for v in (p, a, b))
            c = contents if contents < 2**31 else contents - 2**32
            lines.append(f"{points} {tex if visible else WALL} 0 0 0 1 1 {c} {flags if visible else 128} 0")
    return "\n".join(lines + ["}"])


def entity(kind, brush="", **keys):
    fields = {"classname": kind, **keys}
    return "{\n" + "".join(f'"{k}" "{v}"\n' for k, v in fields.items()) + brush + "\n}"


def digits(x, number):
    # Two seven-segment gold digits per bay, numbered locally in each room.
    for i, digit in enumerate(f"{number:02}"):
        for s in ("abcdef", "bc", "abdeg", "abcdg", "bcfg", "acdfg", "acdefg",
                  "abc", "abcdefg", "abcdfg")[int(digit)]:
            dx, dz, w, h = dict(a=(2, 20, 8, 2), b=(10, 12, 2, 8), c=(10, 2, 2, 8),
                                d=(2, 0, 8, 2), e=(0, 2, 2, 8), f=(0, 12, 2, 8),
                                g=(2, 10, 8, 2))[s]
            yield box(x - 14 + i*16 + dx, 253, 168 + dz, w, 3, h, GOLD, DETAIL)


def generate(out, data=DATA, only=None):
    rooms, missing = cases(data)
    world, objects, shots, actions = [], [], {}, {}
    x = -15048
    world.append(box(x-16, 0, 0, 16, 256, 208))
    for room, names in rooms.items():
        if room == "Flags":
            spawn = x + 88 + names.index("FlagPinkDirtHole") * 176
            for kind in ("info_player_start", "info_player_deathmatch", "info_player_intermission"):
                objects.append(entity(kind, origin=f"{spawn} 64 32", angle=90))
        for i, n in enumerate(names, 1):
            cx = x + 88
            key = f"{room}{i:02}"
            shots[key] = dict(room=room, name=n, pose=[cx, 56, 100, 0, 0], times=[1, 1.15])
            world.append(f"// {key}: {n}")
            world.extend([box(x, 0, -16, 176, 256, 16), box(x, -16, 0, 176, 16, 208),
                          box(x, 256, 0, 176, 16, 208),
                          box(x, 0, 208, 176, 256, 16)])
            if i == 1:
                world.append(box(x, 128, 0, 16, 128, 208))
            world.extend(digits(cx, i))
            objects.append(entity("light", origin=f"{cx} 120 148", light=260))
            x += 176
            if n in missing or (only and key != only):
                continue
            def point(kind, z=48, **kw):
                objects.append(entity(kind, origin=f"{cx} 180 {z}", **kw))

            def solid(kind, height, texture=WALL, **kw):
                objects.append(entity(kind, box(cx-40, 148, 0, 80, 64, height, texture), **kw))

            if room in ("Interactive", "Physics", "Gameplay"):
                actions[key] = dict(name=n, steps=["start fresh", "approach from south", {
                    "button": "touch; observe adjacent door", "door": "activate button then cross",
                    "lift": "ride to top", "breakable": "shoot; wait 6s", "trigger": "cross twice; observe door",
                    "ladder": "hold forward and look up", "playerclip": "walk then shoot through",
                    "swim": "enter and submerge", "jump": "step on pad", "item_health": "take damage then collect",
                    "weapon_shotgun": "collect and fire", "teleport": "enter; check destination",
                    "destination": "check arrival facing", "spawn": "die and respawn",
                }[n]])
            if n == "button":
                solid("func_button", 12, GOLD, angle=-2, target="labdoor", lip=4)
            elif n == "door":
                solid("func_door", 112, angle=0, targetname="labdoor", speed=100)
            elif n == "lift":
                solid("func_door", 64, GOLD, angle=-1, lip=4)
            elif n == "breakable":
                solid("func_breakable", 84, "TlN01", health=10, respawntime=5)
            elif n == "trigger":
                solid("trigger_multiple", 80, "T00/TRIGGER", target="labdoor", wait=2)
            elif n == "ladder":
                world.append(box(cx-48, 190, 0, 96, 16, 144, GOLD, 0x20000001))
            elif n == "playerclip":
                world.append(box(cx-56, 180, 0, 112, 8, 128, "T00/CLIP", 0x10000, 128))
            elif n == "jump":
                solid("trigger_push", 12, "JumpArowN01", mangle="-80 270 0", speed=400)
            elif n.startswith(("item_", "weapon_")):
                point(n)
            elif n == "teleport":
                solid("teleport", 88, "T00/TRIGGER", target="arrival")
            elif n == "destination":
                point("teleport_destination", targetname="arrival", angle=270)
            elif n == "spawn":
                point("info_player_deathmatch", angle=90)
            elif room == "Particles":
                point("client_effect", 120, clefname=n, angle=270)
            elif n in ("style", "colored"):
                point("light", 72, light=450, _color="1 0.1 0.1", style=int(n == "style"))
            elif n in ("StormBlueLi", "DayBlue"):
                world.append(box(cx-72, 232, 24, 144, 8, 128, n, DETAIL, 4, 2))
            elif n.startswith("Fog"):
                world.append(box(cx-72, 144, 0, 144, 100, 144, n, TRANS | 0x80, 0x400, 2))
            elif room == "Water" or n == "swim":
                world.append(box(cx-72, 116, 0, 144, 132, 112 if n == "swim" else 48,
                                 "Water01Blue01" if n == "swim" else n, TRANS | 32))
            elif n.startswith("T00/"):
                world.append(box(cx-48, 192, 0, 96, 8, 96, n, DETAIL, 128))
            else:
                if room == "Flags":
                    world.append(box(cx-68, 242, 28, 136, 8, 136, "T09/LITE03V0", DETAIL))
                mirror = n.startswith(("Mirror", "Portal"))
                world.append(box(cx-64, 208, 32, 128, 2, 128, n, DETAIL | TRANS,
                                 0x800 if mirror else 0, 2))
    world.append(box(x, 0, 0, 16, 256, 208))
    if only and only not in shots:
        raise ValueError(only)
    out.mkdir(parents=True, exist_ok=True)
    (out / "EffectLab.map").write_text("\n".join([
        entity("worldspawn", "\n".join(world), message="EffectLab"), *objects, ""]))
    for name, value in dict(shots=shots, missing_assets=missing, gameplay=actions).items():
        (out / f"{name}.json").write_text(json.dumps(value, indent=2) + "\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("out", type=Path)
    parser.add_argument("--only")
    parser.add_argument("--compile", action="store_true")
    args = parser.parse_args()
    generate(args.out, only=args.only)
    if args.compile:
        subprocess.run([ROOT / "target/release/ShineMap", "--format", "51", "--textures",
                        DATA / "Textures", "--output", args.out / "EffectLab.slv",
                        "+bsp", "+vis", "-fast", "+light", "-threads", "4",
                        args.out / "EffectLab.map"], check=True)
