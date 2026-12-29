"""Build a sealed, eastbound gallery. Run from the repository root."""
import argparse
import hashlib
import json
import os
import re
import shutil
import struct
import subprocess
import tempfile
import threading
import zipfile
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[1]
DATA = ROOT.parent / "NMG/HTT/Data"
WALL, GOLD = "T05/FLOR03G0", "T22/GOLD01Y1"
DETAIL, TRANS = 0x08000000, 0x10000000
PICKUPS = {
    "Weapons": """weapon_pistol weapon_machinegun weapon_shotgun weapon_grenadelauncher
                  weapon_rocketlauncher weapon_hyperblaster weapon_elektra
                  weapon_supersonic weapon_railgun""".split(),
    "Ammo": """ammo_bullets ammo_shells ammo_grenades ammo_slugs ammo_rockets
               ammo_cells ammo_elektra""".split(),
    "Items": """item_health_small item_health item_health_large item_health_mega
                item_medipack item_armor_combat item_armor_body
                item_fatality item_protector item_boomerang""".split(),
}
PICKUP_ALIASES = {
    "weapon_railgun": ["weapon_rifle"],
    "weapon_supersonic": ["weapon_bfg"],
    "ammo_slugs": ["ammo_nails"],
    "item_armor_combat": ["item_armor_shard", "item_armor_jacket"],
    "item_fatality": ["item_quad"],
    "item_medipack": ["item_pack"],
}
SUBMERGED = {"Water01Blue01": "FogWater01Blue01", "Water02Green01": "FogWater02Green01",
             "Water03Yellow01": "FogWater03Yellow01"}


def entries(data, pack):
    """Names in the installed optimized SPCK texture directory."""
    path = next(p for p in (data / "Textures").iterdir() if p.name.lower() == pack.lower())
    with path.open("rb") as f:
        magic, version, optimized, count, offset = struct.unpack("<4s4I", f.read(20))
        if (magic, version, optimized) != (b"SPCK", 1, 1):
            raise ValueError(f"Expected optimized STX: {path}")
        f.seek(offset)
        return {struct.unpack("<56s32x", f.read(88))[0].split(b"\0")[0].lower()
                for _ in range(count)}


def sources(data):
    scripts = {}
    extra = ROOT / "effectlab/LabSprays.ses"
    for path in [*sorted((data / "Effectors").rglob("*")), extra]:
        if path.suffix.lower() == ".ses":
            parts = re.split(r"(?im)^\s*\.effector\s+'([^']+)'", path.read_text("latin1"))
            for name, body in zip(parts[1::2], parts[2::2]):
                body = re.sub(r"//.*", "", body)
                maps = re.findall(r"(?im)^\s*map\s*=\s*['\"]?([\w.-]+/[\w.-]+)", body)
                scripts.setdefault(name.lower(), []).append(dict(
                    name=name, file="Effectors/LabSprays.ses" if path == extra else path.relative_to(data).as_posix(),
                    maps=list(dict.fromkeys(maps)),
                    procedures=re.findall(r"(?im)^\s*procedure\s*=\s*(\w+)", body)))
    return scripts


def cases(data, definitions=None):
    scripts = {k: v[-1]["name"] for k, v in (definitions or sources(data)).items()}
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
        "Atmosphere": ["NightBlueLi", "DayBlue"],
        "Particles": "SparkN01 SparkN02 SparkN03 RainN01 SmokeN01 BubbleN01 SnowN01 SnowN02".split(),
        "Interactive": "button door lift breakable trigger rotating door_rotating hurt gravity".split(),
        "Physics": "ladder playerclip jump".split(),
        "Gameplay": "teleport destination spawn".split(),
        # Append to preserve the positions of all existing camera and gameplay tests.
        "Floors": ["Hell05_purple", "LavaRed01", "FireCtfBlueN01", "FireCtfRedN01"],
        "Heat": "Hell11 Hell13 Hell03 Hell10 HellBlue01 HellGreen01 HellOrange01 HellRed01 LavaGreen01 LavaRed04 Green_Slime01".split(),
        "Liquids": "Water01Blue02 Water01Blue03 Water01Blue06 Water02Green04 Water02Green05 Water03Yellow01 CapsulaWaterGreen01".split(),
        "Displays": "MonitorN01 LightingN11 LightingN18 LightingN19 LightingN20 LightingN25 Mcrystal".split(),
        "Acid": "Acid1 LavaRed02 LavaRed03".split(),
        "Pools": "Water01Blue04 Water01Blue05 Water01Blue07 Water02Green02 Water02Green03 Water02Green06 BloodRed01".split(),
        "LiquidFog": "FogLavaRed01 FogLavaRed02 FogLavaGreen01 FogLavaGreen02 FogWater01Blue01 FogWater02Green01 FogBloodRed01 FogWater03Yellow01".split(),
        "Submerged": list(SUBMERGED),
        "Sparks": [f"Hell{i:02}" for i in range(1, 14)] + ["HellRed02"],
        "Sprays": ["LabImpact", "LabBeam", "Droplets01"],
        "Blood": ["polyBloodExplode", "polyOilExplode", "BloodTrail0", "BloodMark0", "markBloodFlow0"],
        "Projectiles": [
            "RocketFly", "GrenadeFly", "BlasterFly", "SonicFly",
            "RocketExplode", "GrenadeExplode", "BlasterExplode", "SonicExplode",
            "PulserRibbon", "SonicProjectile",
        ],
        "Players": [
            "BasterIdle", "BasterRun", "BasterJump", "BasterFire", "BasterDeath", "LR300Idle",
            "FatmanIdle", "RonIdle", "CatIdle", "PaulIdle", "SoldierIdle",
            "KC301FIdle", "RD600MIdle", "RockRayIdle",
            "BasterPistol", "BasterMachineGun", "BasterShotgun", "BasterGrenade",
            "BasterRifle", "BasterRocket", "BasterHyperBlaster", "BasterElektra",
            "BasterSuperSonic",
        ],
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
    rooms["Water"].append("swim")
    rooms.update(PICKUPS)
    missing = [n for room, names in rooms.items()
               if room not in PICKUPS
               if room not in ("Interactive", "Physics", "Gameplay", "Blood", "Projectiles", "Players")
               for n in names if n not in ("colored", "style", "swim") and n.lower() not in scripts
               and not n.startswith("T00/")]
    if "sonicprojectile" not in scripts:
        missing.append("SonicProjectile")
    pack = entries(data, "t12.stx")
    missing.extend(n for n in standard if n.startswith("T12/") and n[4:].lower().encode() not in pack)
    # Move all missing/broken assets into a dedicated room at the very end.
    missing_set = set(missing)
    missing_bays = []
    for room in list(rooms):
        kept = [n for n in rooms[room] if n not in missing_set]
        for n in rooms[room]:
            if n in missing_set and n not in missing_bays:
                missing_bays.append(n)
        rooms[room] = kept
    rooms["Missing"] = missing_bays
    return rooms, missing


def box(x, y, z, w, d, h, tex=WALL, contents=0, flags=0, face=None, row=0):
    lines = ["{"]
    for axis, length in enumerate((w, d, h)):
        for side in range(2):
            p = [x, y, z]
            p[axis] += side * length
            a, b = p.copy(), p.copy()
            a[(axis + 1 + side) % 3] += 64
            b[(axis + 2 - side) % 3] += 64
            visible = face is None or face == axis * 2 + side
            # Both original ShineMap parsers require separate parenthesis tokens.
            points = " ".join("( %d %d %d )" % tuple(v) for v in (p, a, b))
            c = contents if contents < 2**31 else contents - 2**32
            # North-facing gallery views: S = X, T = -Z. Fit a single 64x128 flag.
            uv = f"{(-x//2)%64} {(z+h)%128} 0 2 1" if tex.startswith("Flag") else "0 0 0 1 1"
            if visible and tex.startswith("labid/"):
                uv = f"{round(-x/0.625)%256} {((z+h)/0.625+row*32)%256} 0 0.625 0.625"
            # SFog takes the first fog side's material, including nodraw sides.
            material = tex if visible or contents & 0x80 else WALL
            lines.append(f"{points} {material} {uv} {c} {flags if visible else 128} 0")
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
            yield box(x - 14 + i*16 + dx, 206, 166 + dz, w, 3, h, GOLD, DETAIL)


CLASSES = dict(button="func_button", door="func_door", lift="func_plat",
               breakable="func_breakable", trigger="trigger_multiple",
               rotating="func_rotating", door_rotating="func_door_rotating",
               hurt="trigger_hurt", gravity="trigger_gravity",
               ladder="CONTENTS_LADDER",
               playerclip="T00/CLIP", swim="Water01Blue01", jump="trigger_push",
               destination="teleport_destination", spawn="info_player_team1",
               colored="light / _color", style="light / style 1",
               polyBloodExplode="polyBloodExplode1..5", polyOilExplode="polyOilExplode1..5",
               RocketFly="Rocket in flight", GrenadeFly="Grenade in flight",
               BlasterFly="Blaster in flight", SonicFly="Sonic in flight",
               RocketExplode="Rocket explosion", GrenadeExplode="Grenade explosion",
               BlasterExplode="Blaster explosion", SonicExplode="Sonic explosion",
               BasterIdle="Baster idle", BasterRun="Baster run", BasterJump="Baster jump",
               BasterFire="Baster fire (MG)", BasterDeath="Baster death", LR300Idle="LR300 idle",
               FatmanIdle="Fatman idle", RonIdle="Ron idle", CatIdle="Cat idle",
               PaulIdle="Paul idle", SoldierIdle="Soldier idle",
               KC301FIdle="KC_301F idle", RD600MIdle="RD_600M idle", RockRayIdle="Rock_Ray idle",
               BasterPistol="Baster w/ Pistol (fire)", BasterMachineGun="Baster w/ MG (fire)",
               BasterShotgun="Baster w/ Shotgun (fire)", BasterGrenade="Baster w/ Grenade (fire)",
               BasterRifle="Baster w/ Rifle (fire)", BasterRocket="Baster w/ Rocket (fire)",
               BasterHyperBlaster="Baster w/ HB (fire)", BasterElektra="Baster w/ Elektra (fire)",
               BasterSuperSonic="Baster w/ Sonic (fire)")

SCENARIOS = {
    "polyBloodExplode": "blood_explode",
    "polyOilExplode": "oil_explode",
    "BloodTrail0": "blood_trail",
    "BloodMark0": "blood_mark",
    "markBloodFlow0": "blood_flow",
    "RocketFly": "rocket_fly",
    "GrenadeFly": "grenade_fly",
    "BlasterFly": "blaster_fly",
    "SonicFly": "sonic_fly",
    "RocketExplode": "rocket_explode",
    "GrenadeExplode": "grenade_explode",
    "BlasterExplode": "blaster_explode",
    "SonicExplode": "sonic_explode",
    "PulserRibbon": "pulser_ribbon",
    "BasterIdle": "baster_idle",
    "BasterRun": "baster_run",
    "BasterJump": "baster_jump",
    "BasterFire": "baster_fire",
    "BasterDeath": "baster_death",
    "LR300Idle": "lr300_idle",
    "FatmanIdle": "fatman_idle",
    "RonIdle": "ron_idle",
    "CatIdle": "cat_idle",
    "PaulIdle": "paul_idle",
    "SoldierIdle": "soldier_idle",
    "KC301FIdle": "kc_301f_idle",
    "RD600MIdle": "rd_600m_idle",
    "RockRayIdle": "rock_ray_idle",
    "BasterPistol": "baster_pistol",
    "BasterMachineGun": "baster_machinegun",
    "BasterShotgun": "baster_shotgun",
    "BasterGrenade": "baster_grenade",
    "BasterRifle": "baster_rifle",
    "BasterRocket": "baster_rocket",
    "BasterHyperBlaster": "baster_hyperblaster",
    "BasterElektra": "baster_elektra",
    "BasterSuperSonic": "baster_supersonic",
}


# Wide sprays open into rooms north of the aisle. Keep the existing entrances
# and all other camera positions fixed. Values: lateral offset, Y, fall distance.
SPRAY_ROOMS = {
    "SnowN01": (-280, 1280, 520),
    "SnowN02": (280, 840, 256),
    "Droplets01": (0, 736, 182),
}


ROWS = [
    ["Materials"],                                                              # Row 1: 53 bays
    ["Flags", "Animation", "Displays", "Mirrors"],                              # Row 2: 56 bays
    ["Liquids", "Pools", "Water", "Submerged", "LiquidFog", "Atmosphere"],      # Row 3: 48 bays
    ["Fire", "Sparks", "Floors", "Heat", "Acid", "Lighting"],                   # Row 4: 52 bays
    ["Interactive", "Physics", "Gameplay", "Weapons", "Ammo", "Items"],         # Row 5: 41 bays
    ["Particles", "Blood", "Sprays", "Projectiles", "Players", "Missing"],      # Row 6: 54 bays
]
CORRIDOR_WALL = "Tech_1/T1_128_0"
ROW_WALLS = [
    "T05/FLOR03G0",       # Row 1: Materials (dark metal mesh)
    "T01/CONC07C0",       # Row 2: Panels & Mirrors (cool slate-blue concrete)
    "Conc_1/C1_128_1",    # Row 3: Water & Atmosphere (sea-green concrete)
    "CASPER/STWALL_1",    # Row 4: Fire, Lava & Lights (warm rust brick stone)
    "Tech_2/T2_1A1",      # Row 5: Mechanics & Pickups (warm tan/gold tech panels)
    "PROBE/METWALL_001",  # Row 6: FX, Players & Missing (deep navy metallic panels)
]
ROW_INFO = [
    ("ROW 1: MATERIALS",           "Shaders · Utility · T12 Grates · Env Maps"),
    ("ROW 2: PANELS & MIRRORS",    "Flags · Animation · Displays · Mirrors"),
    ("ROW 3: WATER & ATMOSPHERE",  "Liquids · Pools · Water · Submerged · Fog"),
    ("ROW 4: FIRE, LAVA & LIGHTS", "Fire · Sparks · Floors · Heat · Acid · Light"),
    ("ROW 5: MECHANICS & PICKUPS", "Interactive · Physics · Weapons · Ammo · Items"),
    ("ROW 6: FX, PLAYERS & MISSING", "Particles · Blood · Sprays · Projectiles · Players"),
]
ROW_PITCH = 512
SPINE_HALF = 88
CORRIDOR_W = 176


def sign_box(x, y, z, w, d, h, faces, frame_tex=CORRIDOR_WALL):
    lines = ["{"]
    for axis, length in enumerate((w, d, h)):
        for side in range(2):
            face_idx = axis * 2 + side
            p = [x, y, z]
            p[axis] += side * length
            a, b = p.copy(), p.copy()
            a[(axis + 1 + side) % 3] += 64
            b[(axis + 2 - side) % 3] += 64
            points = " ".join("( %d %d %d )" % tuple(v) for v in (p, a, b))
            if face_idx in faces:
                tex, row = faces[face_idx]
                if face_idx == 2:
                    u, sx = round(-x / 0.625) % 256, 0.625
                elif face_idx == 3:
                    u, sx = round((x + w) / 0.625) % 256, -0.625
                elif face_idx == 0:
                    u, sx = round((y + d) / 0.625) % 256, -0.625
                elif face_idx == 1:
                    u, sx = round(-y / 0.625) % 256, 0.625
                else:
                    raise ValueError(f"Unsupported vertical sign face {face_idx}")
                v = round((z + h) / 0.625 + row * 32) % 256
                uv = f"{u} {v} 0 {sx:g} 0.625"
                material = tex
            else:
                uv = "0 0 0 1 1"
                material = frame_tex
            lines.append(f"{points} {material} {uv} {DETAIL} 0 0")
    return "\n".join(lines + ["}"])


def hanging_sign(world, x, y, w, d, faces):
    world.append(sign_box(x, y, 180, w, d, 20, faces))
    if w >= d:
        cy = y + (d - 4) // 2
        world.append(box(x + 12, cy, 200, 4, 4, 8, CORRIDOR_WALL, DETAIL))
        world.append(box(x + w - 16, cy, 200, 4, 4, 8, CORRIDOR_WALL, DETAIL))
    else:
        cx = x + (w - 4) // 2
        world.append(box(cx, y + 12, 200, 4, 4, 8, CORRIDOR_WALL, DETAIL))
        world.append(box(cx, y + d - 16, 200, 4, 4, 8, CORRIDOR_WALL, DETAIL))


def spray_room(world, door, center, y, fall, ry=0, wall=WALL):
    # 704 clear units plus two 16-unit walls. The adjacent snow rooms
    # meet at their outside edges. Leave a 144-wide opening under the sign.
    left, right = center - 352, center + 352
    depth, height = y + 352 - 288, fall + 80
    if left < door-72:
        world.append(box(left, ry+272, 0, door-72-left, 16, height, wall))
    if right > door+72:
        world.append(box(door+72, ry+272, 0, right-door-72, 16, height, wall))
    world.extend([
        box(door-88, ry+256, 0, 16, 16, 208, wall),
        box(door+72, ry+256, 0, 16, 16, 208, wall),
        box(door-72, ry+256, 160, 144, 16, 48, wall),
        box(door-72, ry+272, 160, 144, 16, height-160, wall),
        box(left-16, ry+272, 0, 16, depth+32, height, wall),
        box(right, ry+272, 0, 16, depth+32, height, wall),
        box(left, ry+y+352, 0, 704, 16, height, wall),
        box(door-88, ry+256, -16, 176, 16, 16, wall),
        box(left, ry+272, -16, 704, depth+16, 16, wall),
        box(left, ry+288, height, 704, depth, 16, wall),
    ])


def label(key, shot):
    name = shot["name"]
    files = sorted({Path(d["file"]).name for d in shot["definitions"]}, key=str.lower)
    if shot["missing"]:
        source = "MISSING " + (name.split("/")[0] + ".stx" if "/" in name else "effect")
    elif name in PICKUP_ALIASES:
        aliases = PICKUP_ALIASES[name]
        prefix = "alias: " if len(aliases) == 1 else "aliases: "
        source = prefix + ", ".join(aliases)
    elif files:
        source = " + ".join(files)
    elif "/" in name:
        source = name.split("/")[0] + ".stx"
    else:
        source = "EffectLab.map"
    title = CLASSES.get(name, name)
    if name == "Water01Blue08":
        title += " - SOLID MIRROR"
    if name in SPRAY_ROOMS:
        title += f" - {SPRAY_ROOMS[name][2]} unit fall"
    return [key, title, source]


def pack_labels(out, shots, waypoints=()):
    with tempfile.TemporaryDirectory() as tmp:
        # Square pages avoid the engine's power-of-two expansion and mip blur.
        pages = {}
        for shot in shots.values():
            page = shot["panel"]
            if page not in pages:
                pages[page] = Image.new("RGB", (256, 256), "#0b1725")
            image = pages[page]
            draw = ImageDraw.Draw(image)
            key, name, source = shot["label"]
            for text, y, size, color in [(name, 9, 17, "white"),
                                         (f"{key}  /  {source}", 24, 13, "#ffce57")]:
                while True:
                    font = ImageFont.load_default(size=size)
                    if font.getlength(text) <= 248:
                        break
                    size -= 1
                draw.text((128, shot["row"] * 32 + y), text, font=font, fill=color, anchor="mm", stroke_width=0.3)
        for wp in waypoints:
            page = wp["panel"]
            if page not in pages:
                pages[page] = Image.new("RGB", (256, 256), "#142638")
            image = pages[page]
            draw = ImageDraw.Draw(image)
            title, sub = wp["label"]
            for text, y, size, color in [(title, 9, 16, "white"),
                                         (sub, 24, 12, "#7ce8ff")]:
                while True:
                    font = ImageFont.load_default(size=size)
                    if font.getlength(text) <= 248:
                        break
                    size -= 1
                draw.text((128, wp["row"] * 32 + y), text, font=font, fill=color, anchor="mm", stroke_width=0.3)
        for page, image in pages.items():
            image.save(Path(tmp) / (page.split("/")[1] + ".tga"))
        subprocess.run([ROOT / "target/release/stxtool", "pack", tmp, out / "labid.stx"], check=True)


def generate(out, data=DATA, only=None, start=None, sky_panel=False, section=None):
    definitions = sources(data)
    rooms, missing = cases(data, definitions)
    world, objects, shots, actions, waypoints = [], [], {}, {}, []
    if section is not None:
        # Stock ShineMap can recurse indefinitely on TessSize faces far
        # from zero. Keep whole rooms (including portal pairs) together.
        names = list(rooms)
        cuts = [0, names.index("Water"), names.index("Pools"), len(names)]
        if section not in (1, 2, 3):
            raise ValueError(section)
        rooms = {k: rooms[k] for k in names[cuts[section-1]:cuts[section]]}
        count = sum(map(len, rooms.values()))
        if count * 88 + 16 > 9999:
            raise ValueError("EffectLab section exceeds original tessellation bounds")
        start_x = -88 * count
        missing = [n for n in missing if any(n in group for group in rooms.values())]
        layout_rows = [(0, False, list(rooms))]
    else:
        assigned = [r for row in ROWS for r in row]
        assert set(assigned) == set(rooms), (set(assigned) ^ set(rooms))
        layout_rows = [(idx * ROW_PITCH, True, row) for idx, row in enumerate(ROWS)]
    if start is None and section is not None:
        start = next(iter(rooms)) + "01"
    if start is None:
        objects.append(entity("info_player_start", origin="0 64 32", angle=90))
        objects.append(entity("info_player_deathmatch", origin="0 64 32", angle=90))
        objects.append(entity("info_player_intermission", origin="0 64 32", angle=90))

    def emit_bay(x, ry, room, i, n, names, portal_target_x=None, wall=WALL, skip_divider=False):
        cx = x + 88
        key = f"{room}{i:02}"
        active = not only or key == only or (
            room in ("Interactive", "Gameplay") and only.startswith(room)) or (
            only == "Mirrors01" and n == "TlN07")
        spawn_y = ry + (146 if room == "Submerged" else 40)
        chamber = SPRAY_ROOMS.get(n)
        spawn_x = cx
        if chamber:
            dx, spray_y, fall = chamber
            spawn_x, spawn_y = cx + dx, ry + 320
        if key == start:
            objects.append(entity("info_player_start", origin=f"{spawn_x} {spawn_y} 32", angle=90))
            if room == "Players":
                # Put the bot spawn first so lcg:1 spawns the local player at (cx, ry+40, 32)
                # and the preview bot at (cx, ry+180, 1) without telefragging.
                objects.append(entity("info_player_deathmatch", origin=f"{cx} {ry+180} 1", angle=270))
            objects.append(entity("info_player_deathmatch", origin=f"{spawn_x} {spawn_y} 32", angle=90))
            objects.append(entity("info_player_intermission", origin=f"{spawn_x} {spawn_y} 32", angle=90))
        is_map_object = room in PICKUPS or room in ("Interactive", "Physics", "Gameplay") or n in ("style", "colored", "swim")
        is_scenario = room in ("Blood", "Projectiles", "Players") and n in SCENARIOS
        shots[key] = dict(room=room, name=n, pose=[cx, ry+56, 100, 0, 0], times=[1, 1.15],
                          enabled=active and n not in missing, start=key == start,
                          spawn_y=spawn_y, row_y=ry,
                          definitions=[] if (is_map_object or (is_scenario and n.lower() not in definitions)) else definitions.get(n.lower(), []),
                          missing=n in missing,
                          panel=f"labid/b{len(shots)//8:03}", row=len(shots)%8)
        if is_scenario:
            shots[key]["scenario"] = dict(kind=SCENARIOS[n], cx=cx, ry=ry)
        shots[key]["label"] = label(key, shots[key])
        if n == "NightBlueLi" and not only:
            shots[key]["label"][1] += " - NIGHT: SEPARATE MAP"
        if room == "Sprays":
            shots[key]["times"] = [1, 2, 3]
        if chamber:
            shots[key].update(pose=[spawn_x, ry+spray_y-360, fall-80, 0, -12],
                              emitter=[spawn_x, ry+spray_y, fall+10],
                              approach=[cx, ry+40, 56, 0, 0], spawn_y=spawn_y)
        if n == "markBloodFlow0":
            shots[key]["pose"] = [cx, ry+64, 112, 0, 35]
        if room == "Players":
            shots[key]["pose"] = [cx, ry+48, 72, 0, 8]
        if room == "Projectiles" and n == "SonicProjectile":
            shots[key]["times"] = [1, 1.15, 1.3]
        if room in PICKUPS or room in ("Gameplay", "Interactive", "Physics") or n == "swim":
            shots[key]["approach"] = [cx, ry+56, 64, 0, 14]
        if n.startswith("Morph"):
            shots[key]["times"].append(1.65)
        if n == "NightBlueLi":
            shots[key]["times"].extend(range(5, 11))
        if n.startswith("T12/") or room == "Flags":
            shots[key]["back"] = [cx, ry+234, 98, 180, 0]
        if n.startswith("Fog"):
            shots[key]["inside"] = [cx, ry+172, 88, 180, 0]
        if room in ("Water", "Liquids", "Pools") and n != "swim":
            shots[key]["surface"] = [cx, ry+72, 152, 0, 42]
        if room in ("Floors", "Heat", "Acid"):
            shots[key]["pose"] = [cx, ry+64, 112, 0, 45]
            shots[key]["times"] = [1, 1.4]
        if room == "Submerged":
            shots[key].update(pose=[cx, spawn_y, 56, 0, 0], spawn_y=spawn_y,
                              surface=[cx, ry+80, 174, 0, 40], fog=SUBMERGED[n])
        world.append(f"// {key}: {n}")
        sky_wall = active and n in ("NightBlueLi", "DayBlue") and n not in missing
        world.extend([box(x, ry, -16, 176, 256, 16, wall), box(x, ry-16, 0, 176, 16, 208, wall)])
        if chamber:
            spray_room(world, cx, spawn_x, spray_y, fall, ry, wall=wall)
            for ly in (ry+spawn_y-ry+80, ry+spray_y, ry+spray_y+264):
                objects.append(entity("light", origin=f"{spawn_x} {ly} 128", light=650))
            if fall > 256:
                objects.append(entity("light", origin=f"{spawn_x} {ry+spray_y+264} {fall}", light=650))
        else:
            world.append(box(x, ry+256, 0, 176, 16, 208, n, 0, 4, 2) if sky_wall and not sky_panel else
                         box(x, ry+256, 0, 176, 16, 208, wall))
        world.append(box(x, ry, 208, 176, 256, 16, wall))
        if i == 1 and not skip_divider:
            world.append(box(x, ry+128, 0, 16, 128, 208, wall))
        world.append(box(cx-80, ry+244, 187, 160, 2, 20, shots[key]["panel"], DETAIL, face=2,
                         row=shots[key]["row"]))
        objects.append(entity("light", origin=f"{cx} {ry+120} 148", light=540))
        if n in missing or not active:
            return
        def point(kind, z=48, **kw):
            objects.append(entity(kind, origin=f"{cx} {ry+180} {z}", **kw))

        def solid(kind, height, texture=wall, **kw):
            objects.append(entity(kind, box(cx-40, ry+148, 0, 80, 64, height, texture), **kw))

        if room in PICKUPS:
            actions[key] = dict(name=n, original=None, native=None,
                                steps=["start fresh", "approach from south",
                                       "collect; check inventory and respawn"])
        if room in ("Interactive", "Physics", "Gameplay") or n == "swim":
            if n in ("trigger", "hurt", "gravity", "teleport", "destination", "spawn", "playerclip", "jump"):
                for dx in (-48, 44):
                    world.append(box(cx+dx, ry+144, 0, 4, 72, 1, GOLD, DETAIL, face=5))
            actions[key] = dict(name=n, original=None, native=None,
                                steps=["start fresh", "approach from south", {
                "button": "touch; observe adjacent door", "door": "activate button then cross",
                "lift": "ride to top", "breakable": "shoot; wait 6s", "trigger": "cross twice; observe door",
                "rotating": "observe continuous rotation and push",
                "door_rotating": "touch; observe hinged rotation",
                "hurt": "enter; observe periodic damage",
                "gravity": "jump inside low-gravity volume",
                "ladder": "hold forward and look up", "playerclip": "walk then shoot through",
                "swim": "enter and submerge", "jump": "step on pad",
                "teleport": "enter; check destination",
                "destination": "check arrival facing", "spawn": "die and respawn",
            }[n]])
        if n == "button":
            solid("func_button", 12, GOLD, angle=-2, target="labdoor", lip=4)
        elif n == "door":
            solid("func_door", 112, angle=0, targetname="labdoor", speed=100)
        elif n == "rotating":
            objects.append(entity("func_rotating", box(cx-36, ry+148, 24, 72, 16, 72, GOLD),
                                  speed=90, origin=f"{cx} {ry+156} 60"))
        elif n == "door_rotating":
            objects.append(entity("func_door_rotating", box(cx-40, ry+148, 0, 80, 12, 112, wall),
                                  angle=90, speed=90, origin=f"{cx-40} {ry+154} 0"))
        elif n == "hurt":
            solid("trigger_hurt", 80, "T00/TRIGGER", dmg=10)
        elif n == "gravity":
            solid("trigger_gravity", 80, "T00/TRIGGER", gravity=200)
        elif n == "lift":
            objects.append(entity("func_plat", box(cx-48, ry+132, 0, 96, 96, 12, GOLD),
                                  height=80, speed=80))
        elif n == "breakable":
            solid("func_breakable", 84, "TlN01", health=10, respawntime=5)
        elif n == "trigger":
            solid("trigger_multiple", 80, "T00/TRIGGER", target="labdoor", wait=2)
        elif n == "ladder":
            world.append(box(cx-48, ry+190, 0, 96, 16, 144, GOLD, 0x20000001))
        elif n == "playerclip":
            world.append(box(cx-56, ry+180, 0, 112, 8, 128, "T00/CLIP", 0x10000, 128))
        elif n == "jump":
            solid("trigger_push", 12, "JumpArowN01", mangle="80 270 0", speed=400)
        elif n.startswith(("item_", "weapon_", "ammo_")):
            point(n)
        elif n == "teleport":
            solid("teleport", 88, "T00/TRIGGER", target="arrival")
        elif n == "destination":
            point("teleport_destination", targetname="arrival", angle=270)
        elif n == "spawn":
            point("info_player_team1", angle=90)
        elif chamber:
            objects.append(entity("client_effect", origin=f"{spawn_x} {ry+spray_y} {fall+10}",
                                  clefname=n, angle=270))
        elif room in ("Particles", "Sprays"):
            point("client_effect", 120, clefname=n, angle=270)
            if n == "LabImpact":
                world.append(box(cx-48, ry+160, 0, 96, 40, 56, wall, DETAIL))
        elif room == "Projectiles" and n == "SonicProjectile":
            point("client_effect", 108, clefname=n, angle=270)
        elif room in ("Blood", "Projectiles", "Players"):
            return
        elif n in ("style", "colored"):
            point("light", 72, light=450, _color="1 0.1 0.1", style=int(n == "style"))
        elif sky_wall:
            if n == "DayBlue" and not only:
                world.append(box(cx-96, ry+232, 0, 16, 24, 208, wall, DETAIL))
            if sky_panel:
                world.append(box(cx-72, ry+232, 24, 144, 8, 128, n, DETAIL, 4, 2))
            return
        elif room == "Submerged":
            world.append(box(cx-72, ry+112, 0, 144, 136, 112, n, TRANS | 32))
            world.append(box(cx-72, ry+112, 0, 144, 136, 112, SUBMERGED[n], TRANS | 0x80, 0x400, 2))
            world.append(box(cx-64, ry+234, 0, 128, 8, 108, wall, DETAIL))
            world.append(box(cx-32, ry+206, 0, 12, 12, 96, GOLD, DETAIL))
        elif n.startswith("Fog"):
            world.append(box(cx-72, ry+144, 0, 144, 100, 144, n, TRANS | 0x80, 0x400, 2))
            world.append(box(cx-64, ry+230, 4, 128, 8, 132, wall, DETAIL))
            world.append(box(cx-40, ry+190, 0, 20, 20, 100, GOLD, DETAIL))
        elif room in ("Floors", "Heat", "Acid"):
            world.append(box(cx-72, ry+96, 0, 144, 148, 8, n, DETAIL, 0, 5))
        elif room in ("Water", "Liquids", "Pools") or n == "swim":
            if room in ("Water", "Liquids", "Pools") and n != "swim":
                for dx in (-48, 0, 48):
                    world.append(box(cx+dx-6, ry+117, 0, 12, 130, 4, GOLD, DETAIL))
                if n == "Water01Blue08":
                    world.append(box(cx-72, ry+116, 46, 144, 132, 1, "MirrorN01",
                                     DETAIL | TRANS, 0x800, 5))
            world.append(box(cx-72, ry+116, 0, 144, 132, 112 if n == "swim" else 48,
                             "Water01Blue01" if n == "swim" else n, TRANS | 32))
        elif n.startswith("T00/"):
            world.append(box(cx-48, ry+192, 0, 96, 8, 96, n, DETAIL, 128))
        elif n == "PortalN01":
            target_x = portal_target_x if portal_target_x is not None else cx + 176 * (names.index("TlN07") - names.index(n))
            objects.append(entity("target_portal", origin=f"{target_x} {ry+180} 96",
                                  angles="0 90 0", targetname="glass"))
            objects.append(entity("func_portal", box(cx-64, ry+208, 32, 128, 2, 128, n,
                                                     TRANS, 0x800, 2), target="glass"))
        else:
            if room == "Flags":
                world.append(box(cx-68, ry+242, 28, 136, 8, 136, GOLD, DETAIL))
            mirror = n.startswith("Mirror")
            if mirror:
                world.append(box(cx-48, ry, 44, 32, 8, 96, GOLD, DETAIL))
            world.append(box(cx-64, ry+208, 32, 128, 2, 128, n, DETAIL | TRANS,
                             0x800 if mirror else 0, 2))

    prepared_rows = []
    for ry, has_spine, row_rooms in layout_rows:
        bays = [(room, i, n, rooms[room]) for room in row_rooms for i, n in enumerate(rooms[room], 1)]
        if has_spine:
            split = len(bays) // 2
            bay_xs = [(-SPINE_HALF - (split - idx) * 176) if idx < split else (SPINE_HALF + (idx - split) * 176)
                      for idx in range(len(bays))]
        else:
            bay_xs = [start_x + idx * 176 for idx in range(len(bays))]
        prepared_rows.append((ry, has_spine, row_rooms, bays, bay_xs))

    hub_rows = [r for r in prepared_rows if r[1]]
    min_x = min((bay_xs[0] for _, _, _, _, bay_xs in hub_rows), default=0)
    max_x = max((bay_xs[-1] + 176 for _, _, _, _, bay_xs in hub_rows), default=0)
    west_x = min_x - CORRIDOR_W
    east_x = max_x

    def add_waypoint(title, sub):
        idx = len(waypoints)
        entry = dict(panel=f"labid/w{idx // 8:03}", row=idx % 8, label=[title, sub])
        waypoints.append(entry)
        return (entry["panel"], entry["row"])

    def row_range(lo, hi):
        return f"R{lo}" if lo == hi else f"R{lo}-R{hi}"

    def emit_row_connector(ex0, ex1, ry):
        ext_w = ex1 - ex0
        if ext_w <= 0:
            return
        world.extend([
            box(ex0, ry, -16, ext_w, 256, 16, CORRIDOR_WALL),
            box(ex0, ry, 208, ext_w, 256, 16, CORRIDOR_WALL),
            box(ex0, ry - 16, 0, ext_w, 16, 208, CORRIDOR_WALL),
            box(ex0, ry + 256, 0, ext_w, 16, 208, CORRIDOR_WALL),
        ])
        if ext_w <= 352:
            objects.append(entity("light", origin=f"{ex0 + ext_w // 2} {ry + 128} 148", light=480))
        else:
            count = max(1, (ext_w + 175) // 352)
            for li in range(count):
                lx = ex0 + int((li + 0.5) * ext_w / count)
                objects.append(entity("light", origin=f"{lx} {ry + 128} 148", light=480))

    for row_idx, (ry, has_spine, row_rooms, bays, bay_xs) in enumerate(prepared_rows):
        row_wall = ROW_WALLS[row_idx] if has_spine else WALL
        if has_spine:
            # Central spine lobby connecting west and east halves of this row
            world.extend([
                box(-SPINE_HALF, ry, -16, SPINE_HALF * 2, 256, 16, CORRIDOR_WALL),
                box(-SPINE_HALF, ry, 208, SPINE_HALF * 2, 256, 16, CORRIDOR_WALL),
            ])
            objects.append(entity("light", origin=f"0 {ry+128} 148", light=520))
            if row_idx == 0:
                world.append(box(-SPINE_HALF, ry-16, 0, SPINE_HALF * 2, 16, 208, CORRIDOR_WALL))
            if row_idx == len(prepared_rows) - 1:
                world.append(box(-SPINE_HALF, ry+256, 0, SPINE_HALF * 2, 16, 208, CORRIDOR_WALL))
            else:
                gap_y = ry + 256
                gap_d = ROW_PITCH - 256
                world.extend([
                    box(-SPINE_HALF, gap_y, -16, SPINE_HALF * 2, gap_d, 16, CORRIDOR_WALL),
                    box(-SPINE_HALF, gap_y, 208, SPINE_HALF * 2, gap_d, 16, CORRIDOR_WALL),
                    box(-SPINE_HALF-16, gap_y + 16, 0, 16, gap_d - 32, 208, CORRIDOR_WALL),
                    box(SPINE_HALF, gap_y + 16, 0, 16, gap_d - 32, 208, CORRIDOR_WALL),
                ])
                objects.append(entity("light", origin=f"0 {gap_y + gap_d // 2} 148", light=480))
            # Empty horizontal connectors from shorter rows to the west/east end corridors
            emit_row_connector(min_x, bay_xs[0], ry)
            emit_row_connector(bay_xs[-1] + 176, max_x, ry)
            # West and east perimeter corridor lobbies and north-south connectors
            for cx0, outer_x, inner_x in (
                (west_x, west_x - 16, west_x + CORRIDOR_W),
                (east_x, east_x + CORRIDOR_W, east_x - 16),
            ):
                world.extend([
                    box(cx0, ry, -16, CORRIDOR_W, 256, 16, CORRIDOR_WALL),
                    box(cx0, ry, 208, CORRIDOR_W, 256, 16, CORRIDOR_WALL),
                    box(outer_x, ry, 0, 16, 256, 208, CORRIDOR_WALL),
                ])
                if row_idx == 0:
                    world.append(box(cx0, ry - 16, 0, CORRIDOR_W, 16, 208, CORRIDOR_WALL))
                if row_idx == len(prepared_rows) - 1:
                    world.append(box(cx0, ry + 256, 0, CORRIDOR_W, 16, 208, CORRIDOR_WALL))
                else:
                    gap_y = ry + 256
                    gap_d = ROW_PITCH - 256
                    world.extend([
                        box(cx0, gap_y, -16, CORRIDOR_W, gap_d, 16, CORRIDOR_WALL),
                        box(cx0, gap_y, 208, CORRIDOR_W, gap_d, 16, CORRIDOR_WALL),
                        box(outer_x, gap_y, 0, 16, gap_d, 208, CORRIDOR_WALL),
                        box(inner_x, gap_y + 16, 0, 16, gap_d - 32, 208, CORRIDOR_WALL),
                    ])
                    objects.append(entity("light", origin=f"{cx0 + CORRIDOR_W // 2} {gap_y + gap_d // 2} 148", light=480))
                objects.append(entity("light", origin=f"{cx0 + CORRIDOR_W // 2} {ry + 128} 148", light=520))
            # Double-sided hanging ceiling waypoint signs
            row_title, row_sub = ROW_INFO[row_idx]
            row_sign = add_waypoint(row_title, row_sub)
            n_rows = len(prepared_rows)
            if row_idx == 0:
                west_sub = f"Right -> Rows 2-{n_rows}"
                east_sub = f"<- Left: Rows 2-{n_rows}"
            elif row_idx == n_rows - 1:
                west_sub = f"<- Left: Rows 1-{n_rows - 1}"
                east_sub = f"Right -> Rows 1-{n_rows - 1}"
            else:
                south_r = row_range(1, row_idx)
                north_r = row_range(row_idx + 2, n_rows)
                west_sub = f"<- Left: {south_r}  |  Right: {north_r} ->"
                east_sub = f"<- Left: {north_r}  |  Right: {south_r} ->"
            west_dir_sign = add_waypoint("WEST CORRIDOR", west_sub)
            east_dir_sign = add_waypoint("EAST CORRIDOR", east_sub)
            hanging_sign(world, west_x + 8, ry + 126, 160, 4, {2: row_sign, 3: row_sign})
            hanging_sign(world, -80, ry + 126, 160, 4, {2: row_sign, 3: row_sign})
            hanging_sign(world, east_x + 8, ry + 126, 160, 4, {2: row_sign, 3: row_sign})
            hanging_sign(world, min_x + 8, ry + 48, 4, 160, {0: row_sign, 1: west_dir_sign})
            hanging_sign(world, max_x - 12, ry + 48, 4, 160, {0: east_dir_sign, 1: row_sign})
        else:
            world.append(box(bay_xs[0] - 16, ry, 0, 16, 256, 208, row_wall))
            world.append(box(bay_xs[-1] + 176, ry, 0, 16, 256, 208, row_wall))
        cx_by_name = {(r, n): bx + 88 for (r, _, n, _), bx in zip(bays, bay_xs)}
        for (room, i, n, names), bx in zip(bays, bay_xs):
            target_x = cx_by_name.get((room, "TlN07")) if n == "PortalN01" else None
            emit_bay(bx, ry, room, i, n, names, portal_target_x=target_x, wall=row_wall,
                     skip_divider=(has_spine and bx == min_x))

    if (start is not None and start not in shots) or (only and only not in shots):
        raise ValueError((start, only))
    out.mkdir(parents=True, exist_ok=True)
    if any(s["enabled"] and s["name"].startswith("Lab") for s in shots.values()):
        shutil.copyfile(ROOT / "effectlab/LabSprays.ses", out / "LabSprays.ses")
    else:
        (out / "LabSprays.ses").unlink(missing_ok=True)
    (out / "EffectLab.map").write_text("\n".join([
        entity("worldspawn", "\n".join(world), message="EffectLab"), *objects, ""]))
    # Missing sky caps do not invalidate the horizon faces.
    sky = entries(data, "t99.stx")
    if "Atmosphere" in rooms:
        missing.extend(f"T99/{n}" for n in ("SKY03_UP", "SKY01_UP") if n.lower().encode() not in sky)
    for name, value in dict(shots=shots, missing_assets=missing, gameplay=actions, waypoints=waypoints).items():
        (out / f"{name}.json").write_text(json.dumps(value, indent=2) + "\n")


_LABEL_CACHE_LOCK = threading.Lock()


def compile_map(out, *, package_zip=True, label_cache_dir=None, threads=4, log=None):
    if not (out / "shots.json").exists():
        return compile_with_textures(out, DATA / "Textures", threads=threads, log=log)
    shots = json.loads((out / "shots.json").read_text())
    wp_path = out / "waypoints.json"
    waypoints = json.loads(wp_path.read_text()) if wp_path.exists() else []
    if label_cache_dir is not None:
        # Key labid.stx strictly on the rendered panel/label payload so identical galleries share one pack.
        payload = json.dumps(
            dict(
                shots=[(k, s["panel"], s["label"]) for k, s in sorted(shots.items()) if "panel" in s],
                waypoints=[(w["panel"], w["row"], w["label"]) for w in waypoints],
            ),
            separators=(",", ":"),
        ).encode("utf-8")
        cache_key = hashlib.sha256(payload).hexdigest()
        cached = Path(label_cache_dir) / f"labid-{cache_key}.stx"
        with _LABEL_CACHE_LOCK:
            if not cached.exists():
                cached.parent.mkdir(parents=True, exist_ok=True)
                pack_labels(cached.parent, shots, waypoints)
                (cached.parent / "labid.stx").replace(cached)
        dest = out / "labid.stx"
        try:
            os.link(cached, dest)
        except OSError:
            shutil.copyfile(cached, dest)
    else:
        pack_labels(out, shots, waypoints)
    with tempfile.TemporaryDirectory() as tmp:
        textures = Path(tmp) / "Textures"
        textures.mkdir()
        for folder in ("Effectors", "models"):
            (Path(tmp) / folder).symlink_to(DATA / folder)
        for path in (DATA / "Textures").iterdir():
            (textures / path.name).symlink_to(path)
        (textures / "labid.stx").symlink_to((out / "labid.stx").resolve())
        compile_with_textures(out, textures, threads=threads, log=log)
    if package_zip:
        package(out)


def package(out):
    with zipfile.ZipFile(out / "EffectLab.zip", "w", zipfile.ZIP_DEFLATED) as bundle:
        for folder, name in (("Maps", "EffectLab.slv"), ("Textures", "labid.stx"),
                             ("Effectors", "LabSprays.ses")):
            if (out / name).exists():
                bundle.writestr(zipfile.ZipInfo(f"Data/{folder}/{name}"), (out / name).read_bytes(),
                                compress_type=zipfile.ZIP_DEFLATED)


def compile_with_textures(out, textures, *, threads=4, log=None):
    subprocess.run([ROOT / "target/release/ShineMap", "--format", "51", "--textures",
                    textures, "--output", out / "EffectLab.slv",
                    "+bsp", "+vis", "-fast", "+light", "-threads", str(threads),
                    out / "EffectLab.map"], check=True,
                   stdout=log, stderr=subprocess.STDOUT if log else None)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("out", type=Path)
    parser.add_argument("--only")
    parser.add_argument("--start")
    parser.add_argument("--section", type=int, choices=(1, 2, 3),
                        help="center one third of the gallery for the original compilers")
    parser.add_argument("--compile", action="store_true")
    args = parser.parse_args()
    if (args.out / "EffectLab.slv").exists():
        parser.error("Use a fresh output directory to avoid stale SLV/manifest pairs")
    generate(args.out, only=args.only, start=args.start or args.only, section=args.section)
    if args.compile:
        compile_map(args.out)
