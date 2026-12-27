import json
import re
from suite import LIQUIDS
from pathlib import Path
import tempfile
import unittest

from generate import generate, cases, DATA


class Gallery(unittest.TestCase):
    def test_signs_identify_sources_and_missing_assets(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            generate(out)
            shots = json.loads((out / "shots.json").read_text())
            self.assertEqual(len({(s["panel"], s["row"]) for s in shots.values()}), len(shots))
            self.assertEqual(shots["Flags11"]["label"], ["Flags11", "FlagPinkDirtHole", "Flag.ses"])
            self.assertIn("T13/FLAG01VA", shots["Flags11"]["definitions"][0]["maps"])
            self.assertEqual(shots["Interactive03"]["label"][1:], ["func_plat", "EffectLab.map"])
            self.assertEqual(shots["Materials07"]["label"][2], "Technical.ses")
            self.assertTrue(shots["Animation10"]["label"][2].startswith("MISSING"))
            self.assertEqual((out / "EffectLab.map").read_text().count(" labid/"), len(shots))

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
        self.assertEqual(len(rooms), 20)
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
        self.assertEqual(len([s for s in rooms["Materials"] if s.startswith("T12/")]), 40)
        self.assertNotIn("FlagPinkDirtHole", missing)

    def test_focus_preserves_poses(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            generate(out)
            shots = json.loads((out / "shots.json").read_text())
            text = (out / "EffectLab.map").read_bytes()
            generate(out)
            self.assertEqual(text, (out / "EffectLab.map").read_bytes())
            self.assertEqual(len({s["pose"][0] for s in shots.values()}), len(shots))
            self.assertEqual(len(json.loads((out / "gameplay.json").read_text())), 14)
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
            self.assertEqual(faces[0].count(" 8)"), 3)

    def test_sky_is_a_boundary_face(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            for key, name in [("Atmosphere01", "NightBlueLi"), ("Atmosphere02", "DayBlue")]:
                generate(out, only=key, start=key)
                lines = (out / "EffectLab.map").read_text().splitlines()
                faces = [line for line in lines if " NightBlueLi " in line or " DayBlue " in line]
                self.assertEqual(len(faces), 1)
                self.assertIn(f" 256 0) {name} ", faces[0])
                self.assertTrue(faces[0].endswith(" 0 4 0"))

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
