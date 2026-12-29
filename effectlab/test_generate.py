import json
import re
from suite import LIQUIDS
from pathlib import Path
import tempfile
import unittest

from generate import box, generate, cases, DATA, PICKUP_ALIASES, CORRIDOR_W, CORRIDOR_WALL, ROW_INFO, ROW_PITCH, ROWS, ROW_WALLS, WALL


class Gallery(unittest.TestCase):
    def test_original_compiler_sections_cover_gallery(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            generate(root)
            full = json.loads((root / "shots.json").read_text())
            seen = set()
            missing = set()
            for section in (1, 2, 3):
                out = root / str(section)
                generate(out, section=section)
                shots = json.loads((out / "shots.json").read_text())
                missing.update(json.loads((out / "missing_assets.json").read_text()))
                self.assertTrue(seen.isdisjoint(shots))
                seen.update(shots)
                self.assertEqual(sum(s["start"] for s in shots.values()), 1)
                for key, shot in shots.items():
                    for field in ("room", "name", "enabled", "label"):
                        self.assertEqual(shot[field], full[key][field], key)
                text = (out / "EffectLab.map").read_text()
                xs = [int(x) for x in re.findall(r"\( (-?\d+) ", text)]
                self.assertLessEqual(max(map(abs, xs)), 9999)
                self.assertEqual(text.count(" labid/"), len(shots))
            self.assertEqual(seen, set(full))
            self.assertEqual(missing, set(json.loads((root / "missing_assets.json").read_text())))

    def test_original_shinemap_plane_tokens(self):
        faces = box(-20872, 0, 0, 16, 256, 208).splitlines()[1:-1]
        self.assertEqual(len(faces), 6)
        for face in faces:
            tokens = face.split()
            self.assertEqual(tokens[:15:5], ["("] * 3)
            self.assertEqual(tokens[4:15:5], [")"] * 3)

    def test_pickups_cover_native_classes(self):
        repo = Path(__file__).resolve().parents[1]
        source = (repo / "src/frontend/map_view/loader_materials.rs").read_text()
        table = source.split("fn pickup_spec_for_classname(", 1)[1].split("\n}", 1)[0]
        classes = set(re.findall(r'"((?:weapon|ammo|item)_\w+)"', table))
        models_src = (repo / "src/frontend/map_view/loader/models.rs").read_text()
        skip_block = models_src.split("// Skip aliases not registered", 1)[1].split("continue;", 1)[0]
        skipped = set(re.findall(r'"((?:weapon|ammo|item)_\w+)"', skip_block))
        documented = {a for aliases in PICKUP_ALIASES.values() for a in aliases}
        self.assertEqual(documented, skipped)
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            generate(out)
            shots = json.loads((out / "shots.json").read_text())
            text = (out / "EffectLab.map").read_text()
            pickups = [s for s in shots.values() if s["room"] in ("Weapons", "Ammo", "Items")]
            self.assertCountEqual([s["name"] for s in pickups], classes - skipped)
            by_name = {s["name"]: s for s in pickups}
            for shot in pickups:
                self.assertTrue(shot["enabled"])
                self.assertLess(abs(shot["pose"][0]), 6000)
                self.assertIn(f'"classname" "{shot["name"]}"', text)
            for alias in skipped:
                self.assertNotIn(f'"classname" "{alias}"', text)
            for real_name, aliases in PICKUP_ALIASES.items():
                for alias in aliases:
                    self.assertIn(alias, by_name[real_name]["label"][2])
            gameplay = [s["name"] for s in shots.values() if s["room"] == "Gameplay"]
            self.assertNotIn("item_health", gameplay)
            self.assertNotIn("weapon_shotgun", gameplay)

    def test_gallery_feature_bindings(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            generate(out)
            shots = json.loads((out / "shots.json").read_text())
            self.assertEqual(Path(__file__).with_name("live-bays.txt").read_text().splitlines(),
                             [f"{s['kind']}:{s['cx']}:{s['ry']}" for shot in shots.values()
                              if (s := shot.get("scenario"))])
            text = (out / "EffectLab.map").read_text()
            for key, shot in shots.items():
                if shot["enabled"] and shot["definitions"] and not shot.get("scenario"):
                    self.assertTrue(f' {shot["name"]} ' in text or
                                    f'"clefname" "{shot["name"]}"' in text, key)
            for key, token in [("Flags11", "DeformVertexes"), ("Animation08", "Sequence"),
                               ("Lighting01", "CoronaN01"), ("Atmosphere01", "Lightning"),
                               ("Particles07", "WaveForm"), ("Water02", "Pacific01")]:
                source = shots[key]["definitions"][0]
                body = (DATA / source["file"]).read_text("latin1").split(
                    "'" + source["name"] + "'", 1)[1].split(".Effector", 1)[0]
                self.assertIn(token.lower(), body.lower(), key)
            for token in ('"style" "1"', '"_color" "1 0.1 0.1"', '"target" "glass"',
                          '"targetname" "glass"', ' MirrorN01 ', '"clefname" "LabImpact"'):
                self.assertIn(token, text)
            procs = (DATA / "Effectors/basic/spark_procedures.ses").read_text("latin1")
            used = set()
            for key, shot in shots.items():
                if key.startswith("Sparks"):
                    proc, = shot["definitions"][0]["procedures"]
                    block = procs.split(f"'Sparks::{proc}'")[1].split("TexProcedure")[0]
                    used.update(re.findall(r"Spark '(\w+)'", block))
            self.assertEqual(used, set(re.findall(r"Spark '(\w+)'", procs)))

    def test_signs_identify_sources_and_missing_assets(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            generate(out)
            shots = json.loads((out / "shots.json").read_text())
            self.assertEqual(len({(s["panel"], s["row"]) for s in shots.values()}), len(shots))
            self.assertEqual(shots["Flags11"]["label"], ["Flags11", "FlagPinkDirtHole", "Flag.ses"])
            self.assertEqual(shots["Water02"]["label"],
                             ["Water02", "Water01Blue08 - SOLID MIRROR", "liquids_basic.ses"])
            self.assertIn("T13/FLAG01VA", shots["Flags11"]["definitions"][0]["maps"])
            self.assertEqual(shots["Interactive03"]["label"][1:], ["func_plat", "EffectLab.map"])
            self.assertEqual(shots["Materials07"]["label"][2], "Technical.ses")
            self.assertTrue(shots["Missing01"]["label"][2].startswith("MISSING"))
            self.assertFalse(any(s["missing"] for k, s in shots.items() if not k.startswith("Missing")))
            self.assertEqual((out / "EffectLab.map").read_text().count(" labid/"), len(shots) + len(ROWS) * 10)
            wps = json.loads((out / "waypoints.json").read_text())
            self.assertEqual(len(wps), len(ROWS) * 3)
            self.assertEqual(len({(w["panel"], w["row"]) for w in wps}), len(wps))
            self.assertTrue(all(w["panel"].startswith("labid/w") for w in wps))

    def test_liquid_suite_covers_shipped_basic_script_and_acid(self):
        rooms, missing = cases(DATA)
        names = {f"{room}{i:02}": name for room, values in rooms.items()
                 for i, name in enumerate(values, 1)}
        script = (DATA / "Effectors/basic/liquids_basic.ses").read_text("latin1")
        expected = set(re.findall(r"(?im)^\s*\.effector\s+'([^']+)'", script)) | {"Acid1"}
        self.assertEqual(len(LIQUIDS), len(expected))
        self.assertEqual({names[key] for key in LIQUIDS}, expected)
        self.assertTrue(expected.isdisjoint(missing))

    def test_inventory(self):
        rooms, missing = cases(DATA)
        self.assertEqual(len(rooms), 29)
        self.assertEqual(len(rooms["Missing"]), 5)
        self.assertEqual(len(rooms["Blood"]), 5)
        self.assertEqual(len(rooms["Projectiles"]), 10)
        self.assertEqual(len(rooms["Players"]), 23)
        self.assertNotIn("SonicProjectile", missing)
        script = (DATA / "Effectors/basic/liquid_fog.ses").read_text("latin1")
        self.assertEqual(rooms["LiquidFog"], re.findall(r"(?im)^\s*\.effector\s+'([^']+)'", script))
        self.assertTrue(set(rooms["LiquidFog"]).isdisjoint(missing))
        self.assertEqual(rooms["Acid"][0], "Acid1")
        self.assertTrue(set(rooms["Acid"] + rooms["Pools"]).isdisjoint(missing))
        wing = rooms["Heat"] + rooms["Liquids"] + rooms["Displays"]
        self.assertEqual(len(set(wing)), 25)
        self.assertTrue(set(wing).isdisjoint(missing))
        self.assertEqual(rooms["Floors"][:2], ["Hell05_purple", "LavaRed01"])
        self.assertTrue(set(rooms["Floors"]).isdisjoint(missing))
        self.assertEqual(len(set(rooms["Flags"])), 15)
        self.assertEqual(rooms["Flags"][10], "FlagPinkDirtHole")
        self.assertEqual(rooms["Animation"][7], "OverFlareN01")
        self.assertEqual(len(rooms["Atmosphere"]), 18)
        self.assertEqual(len([s for s in rooms["Materials"] if s.startswith("T12/")]), 39)
        self.assertEqual(len([s for s in rooms["Missing"] if s.startswith("T12/")]), 1)
        self.assertNotIn("FlagPinkDirtHole", missing)

    def test_focus_preserves_poses(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            generate(out)
            shots = json.loads((out / "shots.json").read_text())
            text = (out / "EffectLab.map").read_bytes()
            generate(out)
            self.assertEqual(text, (out / "EffectLab.map").read_bytes())
            self.assertEqual(len({(s["pose"][0], s["pose"][1]) for s in shots.values()}), len(shots))
            self.assertEqual(len(json.loads((out / "gameplay.json").read_text())), 42)
            generate(out, only="Flags11")
            focused = json.loads((out / "shots.json").read_text())
            self.assertEqual([k for k, s in focused.items() if s["enabled"]], ["Flags11"])
            for key, shot in shots.items():
                self.assertEqual(shot["pose"], focused[key]["pose"])
            text = (out / "EffectLab.map").read_text()
            self.assertIn(" FlagPinkDirtHole ", text)
            self.assertNotIn(" FlagYellow ", text)

    def test_procedural_floor_top_and_camera(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            generate(out, only="Floors01", start="Floors01")
            shot = json.loads((out / "shots.json").read_text())["Floors01"]
            self.assertEqual(shot["pose"][4], 45)
            faces = [line for line in (out / "EffectLab.map").read_text().splitlines()
                     if " Hell05_purple " in line]
            self.assertEqual(len(faces), 1)
            self.assertEqual(faces[0].split()[3:15:5], ["8"] * 3)

    def test_wide_sprays_have_separate_rooms_and_visible_impacts(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            generate(out)
            shots = json.loads((out / "shots.json").read_text())
            text = (out / "EffectLab.map").read_text()
            spans = []
            for key, fall in [("Particles07", 520), ("Particles08", 256), ("Sprays03", 182)]:
                shot = shots[key]
                x, y, z = shot["emitter"]
                self.assertEqual(z - fall, 10)
                self.assertIn(f"{fall} unit fall", shot["label"][1])
                self.assertIn(f'"origin" "{x} {y} {z}"', text)
                self.assertLessEqual(abs(shot["approach"][0] - x) + 72, 352)
                self.assertGreater(y - shot["spawn_y"], 352)
                self.assertIn(box(x-352, y+352, 0, 704, 16, fall+80, ROW_WALLS[5]), text)
                spans.append((x-368, x+368))
            for a, b in zip(spans, spans[1:]):
                self.assertLessEqual(a[1], b[0])

    def test_sky_is_a_boundary_face(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            generate(out)
            shots = json.loads((out / "shots.json").read_text())
            self.assertIn("NIGHT: SEPARATE MAP", shots["Atmosphere01"]["label"][1])
            ry = shots["Atmosphere02"]["pose"][1] - 56
            divider = box(shots["Atmosphere02"]["pose"][0]-96, ry+232, 0, 16, 24, 208,
                          ROW_WALLS[2], contents=0x08000000)
            self.assertIn(divider, (out / "EffectLab.map").read_text())
            for key, name in [("Atmosphere01", "NightBlueLi"), ("Atmosphere02", "DayBlue")]:
                generate(out, only=key, start=key)
                self.assertEqual(json.loads((out / "shots.json").read_text())[key]["label"][1], name)
                self.assertNotIn(divider, (out / "EffectLab.map").read_text())
                lines = (out / "EffectLab.map").read_text().splitlines()
                faces = [line for line in lines if " NightBlueLi " in line or " DayBlue " in line]
                self.assertEqual(len(faces), 1)
                self.assertEqual(faces[0].split()[12:16], [str(ry+256), "0", ")", name])
                self.assertTrue(faces[0].endswith(" 0 4 0"))

    def test_dynamic_rooms_preserve_existing_coordinates_and_bounds(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            generate(out)
            shots = json.loads((out / "shots.json").read_text())
            # Multi-row hub keeps all bays compactly within ±6000 X (well inside ShineMap's ±32768).
            for key in shots:
                self.assertLess(abs(shots[key]["pose"][0]) + 104, 6000, key)
                self.assertLess(abs(shots[key]["pose"][1]) + 256, 5000, key)
            # Static looping SonicProjectile client_effect is emitted directly in the map.
            text = (out / "EffectLab.map").read_text()
            self.assertIn('"clefname" "SonicProjectile"', text)
            # Scenario metadata only appears on dynamic bays.
            self.assertNotIn("scenario", shots["Flags11"])
            self.assertEqual(shots["Blood01"]["scenario"]["kind"], "blood_explode")
            self.assertEqual(shots["Projectiles01"]["scenario"]["kind"], "rocket_fly")
            self.assertEqual(shots["Players04"]["scenario"]["kind"], "baster_fire")
            self.assertNotIn("scenario", shots["Projectiles10"])

    def test_hub_default_spawn_and_perimeter_corridors(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            generate(out)
            shots = json.loads((out / "shots.json").read_text())
            text = (out / "EffectLab.map").read_text()
            self.assertEqual(sum(s["start"] for s in shots.values()), 0)
            for cls in ("info_player_start", "info_player_deathmatch", "info_player_intermission"):
                self.assertRegex(
                    text,
                    rf'"classname" "{cls}"\n"origin" "0 64 32"\n"angle" "90"',
                )
            xs = [s["pose"][0] for s in shots.values() if s["pose"][1] < len(ROWS) * ROW_PITCH]
            min_x = min(xs) - 88
            max_x = max(xs) + 88
            west_x = min_x - CORRIDOR_W
            east_x = max_x
            # Each row uses a distinct opaque wall texture; corridors use CORRIDOR_WALL.
            self.assertEqual(len(set(ROW_WALLS)), len(ROWS))
            for tex in (*ROW_WALLS, CORRIDOR_WALL):
                self.assertIn(f" {tex} ", text)
            # swim moved into Water (Water05); Acid sits on Row 4 with Floors and Heat.
            self.assertEqual(shots["Water05"]["name"], "swim")
            self.assertNotIn("swim", [s["name"] for s in shots.values() if s["room"] == "Physics"])
            acid_ys = {s["pose"][1] - 64 for s in shots.values() if s["room"] == "Acid"}
            self.assertEqual(acid_ys, {3 * ROW_PITCH})
            # Outer perimeter walls present on every row; no dead-end caps at row ends.
            for row_idx in range(len(ROWS)):
                ry = row_idx * ROW_PITCH
                self.assertIn(box(west_x - 16, ry, 0, 16, 256, 208, CORRIDOR_WALL), text)
                self.assertIn(box(east_x + CORRIDOR_W, ry, 0, 16, 256, 208, CORRIDOR_WALL), text)
                if row_idx < len(ROWS) - 1:
                    gap_y = ry + 256
                    gap_d = ROW_PITCH - 256
                    self.assertIn(box(west_x, gap_y, -16, CORRIDOR_W, gap_d, 16, CORRIDOR_WALL), text)
                    self.assertIn(box(east_x, gap_y, -16, CORRIDOR_W, gap_d, 16, CORRIDOR_WALL), text)
            # Waypoint signs written and referenced in map.
            self.assertTrue((out / "waypoints.json").exists())
            self.assertIn(" labid/w000 ", text)
            # Every bay records row_y and spawn_y for summarize.py / visibility checks.
            for key, shot in shots.items():
                self.assertIn("row_y", shot, key)
                self.assertIn("spawn_y", shot, key)
                self.assertEqual(shot["row_y"] % ROW_PITCH, 0, key)
                if shot["room"] == "Submerged":
                    self.assertEqual(shot["spawn_y"], shot["row_y"] + 146, key)
                elif "emitter" in shot:
                    self.assertEqual(shot["spawn_y"], shot["row_y"] + 320, key)
                else:
                    self.assertEqual(shot["spawn_y"], shot["row_y"] + 40, key)
            # Explicit --start still spawns at the requested bay.
            generate(out, start="Flags11")
            explicit = json.loads((out / "shots.json").read_text())
            self.assertEqual([k for k, s in explicit.items() if s["start"]], ["Flags11"])
            # All map coordinates stay well inside ±6000 X.
            all_xs = [int(x) for x in re.findall(r"\( (-?\d+) ", text)]
            self.assertLess(max(map(abs, all_xs)), 6000)

    def test_isolated_portal_keeps_target(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            generate(out, only="Mirrors01", start="Mirrors01")
            text = (out / "EffectLab.map").read_text()
            self.assertIn('"classname" "func_portal"', text)
            self.assertIn('"target" "glass"', text)
            self.assertIn('"targetname" "glass"', text)
            self.assertIn(" TlN07 ", text)


if __name__ == "__main__":
    unittest.main()
