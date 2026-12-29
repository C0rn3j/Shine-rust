"""Math and file contracts for the staged comparison tool."""
import math
from pathlib import Path
import runpy
import tempfile
import tomllib
from types import SimpleNamespace
import unittest
from unittest.mock import patch

from PIL import Image

tool = runpy.run_path(str(Path(__file__).with_name("compare-demo.py")))


class Comparison(unittest.TestCase):
    def test_preset_staging(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            game = root / "game"
            (game / "Bin").mkdir(parents=True)
            (game / "Data").mkdir()
            (root / "Bin").mkdir()
            for name in ("ShineEng.dll", "RendOGL.dll"):
                (root / "Bin" / name).touch()
            source = game / "Bin/Shine.ini"
            keys = "width height fullscreen colordepth Intro_played WelcomeWin drawfps NoSound gamma CoronaFade smoketrail BrassTrail"
            source.write_text("".join(f"{key} = -1\n" for key in [*keys.split(), *tool["settings"]("low")[1]]))
            stage_files = tool["stage_files"]
            with patch.dict(stage_files.__globals__, GAME=game, ROOT=root / "repo"):
                for level, preset in enumerate(tool["PRESETS"]):
                    stage = root / preset
                    stage_files(stage, source, 1280, 720, source, preset=preset)
                    ini = dict(line.split(" = ") for line in (stage / "Bin/Shine.ini").read_text().splitlines())
                    toml_cfg = tomllib.loads((stage / "local/ShineNative/Shine.toml").read_text())
                    cfg = toml_cfg["advanced_graphics"]
                    self.assertEqual(len(cfg), 24)
                    self.assertEqual(cfg["world_detail"], 2 - level)
                    self.assertEqual(int(ini["CurveSubdivisions"]), 6 - 2 * level)
                    self.assertEqual(cfg["portals"], ini["NoPortals"] == "0")
                    self.assertEqual(cfg["coronas"], ini["Coronas"] == "1")
                    self.assertEqual(cfg["trilinear_filter"], ini["texturefilter"] == "GL_LINEAR_MIPMAP_LINEAR")
                    self.assertEqual(cfg["bump_mapping"], preset == "high")
                    self.assertEqual(ini["smoketrail"], "1")
                    self.assertEqual(ini["BrassTrail"], "1")
                    self.assertIs(toml_cfg["game_options"]["smoke_trails"], True)
                stage = root / "no-preset"
                stage_files(stage, source, 1280, 720, source, preset=None)
                ini = dict(line.split(" = ") for line in (stage / "Bin/Shine.ini").read_text().splitlines())
                toml_cfg = tomllib.loads((stage / "local/ShineNative/Shine.toml").read_text())
                self.assertEqual(ini["smoketrail"], "1")
                self.assertEqual(ini["BrassTrail"], "1")
                self.assertIs(toml_cfg["game_options"]["smoke_trails"], True)

    def test_symlink_staging_excludes_overlay_files(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            game = root / "game"
            for sub, name in (("Maps", "EffectLab.slv"), ("Maps", "enter.slv"),
                              ("Textures", "labid.stx"), ("Textures", "wall.stx"),
                              ("Effectors", "LabSprays.ses"), ("Effectors", "main.ses"),
                              ("Models", "a.smd")):
                p = game / "Data" / sub / name
                p.parent.mkdir(parents=True, exist_ok=True)
                p.write_text("orig")
            dest = root / "stage/Data"
            tool["link_data_tree"](game / "Data", dest)
            for rel in ("Maps/EffectLab.slv", "Textures/labid.stx", "Effectors/LabSprays.ses"):
                self.assertFalse((dest / rel).exists())
            for rel in ("Maps/enter.slv", "Textures/wall.stx", "Effectors/main.ses", "Models"):
                self.assertTrue((dest / rel).is_symlink())
            bin_src = game / "Bin"
            bin_src.mkdir()
            for name in ("Shine.ini", "ShineEng.dll", "RendOGL.dll", "Shine.exe", "Zlib.dll"):
                (bin_src / name).write_text("orig")
            bin_dst = root / "stage/Bin"
            tool["link_bin_tree"](bin_src, bin_dst)
            for name in ("Shine.ini", "ShineEng.dll", "RendOGL.dll", "Shine.exe"):
                self.assertFalse((bin_dst / name).exists())
            self.assertTrue((bin_dst / "Zlib.dll").is_symlink())

    def test_projection_and_axes(self):
        line = "800 600 1 1.0666672 4 1.0500017 -160 64 88 0 -1 0 0 0 1 1 1.3333334"
        row = tool["og_metadata"](line, (800, 600))
        self.assertAlmostEqual(abs(row["camera"][3]), 180)
        self.assertAlmostEqual(row["camera"][6], math.degrees(2*math.atan(.75)), places=5)
        self.assertEqual(row["camera"][:3], [-160, 64, 88])
        tilted = line.replace("0 -1 0 0 0 1", "0 -0.8 0.6 0 0.6 0.8")
        self.assertAlmostEqual(tool["og_metadata"](tilted, (800, 600))["camera"][4], -36.86989765)
        down = line.replace("0 -1 0 0 0 1", "0 -0.8 -0.6 0 -0.6 0.8")
        self.assertAlmostEqual(tool["og_metadata"](down, (800, 600))["camera"][4], 36.86989765)
        with self.assertRaises(ValueError):
            tool["og_metadata"](line, (600, 800))
        with self.assertRaises(ValueError):
            tool["og_metadata"](line.replace("88", "nan"), (800, 600))

    def test_wrap(self):
        row = dict(time=1, snapshot_time=1, camera=[0, 0, 0, 179, 0, 0, 75])
        other = dict(row, camera=[3, 4, 0, -179, 0, 0, 75])
        change = tool["delta"](row, other)
        self.assertEqual(change["angles_degrees"], [2, 0, 0])
        self.assertEqual(change["position_distance"], 5)

    def test_bottom_up_rgba_and_pixel_count(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "frame"
            path.write_bytes(bytes([0, 0, 0, 1, 255, 0, 255, 0]))
            rgb = tool["image"](path, (1, 2))
            self.assertEqual(rgb.getpixel((0, 0)), (255, 0, 255))
            metrics = tool["compare"](rgb, Image.new("RGB", (1, 2)), path.with_suffix(".png"))
            self.assertEqual(metrics, dict(changed_pixels=1, max_delta=255, mean_absolute_error=85))

    def test_limit_leaves_report_for_diagnosis(self):
        with tempfile.TemporaryDirectory() as tmp:
            dest = Path(tmp)
            (dest / "frame-000003").mkdir()
            args = SimpleNamespace(out=dest, demo="example", digest="test", backend="legacy", coronas=1, preset=None,
                                   width=1, height=2, max_mae=None, max_time_ms=1, max_snapshot_ms=0)
            row = dict(time=1, snapshot_time=1, camera=[0]*7)
            comparison = dict(delta=tool["delta"](row, dict(row, time=1.002)),
                              pixels=dict(changed_pixels=0, mean_absolute_error=0))
            with self.assertRaisesRegex(SystemExit, "clock difference"):
                tool["report"](args, {3: dict(original=row, playback=comparison)})
            self.assertTrue((dest / "report.json").is_file())
            self.assertIn("frame-000003/playback-diff.png", (dest / "report.html").read_text())
            comparison["delta"] = tool["delta"](row, dict(row, snapshot_time=0.984375))
            with self.assertRaisesRegex(SystemExit, "snapshot difference"):
                tool["report"](args, {3: dict(original=row, playback=comparison)})
            args.max_snapshot_ms = 15.625
            tool["report"](args, {3: dict(original=row, playback=comparison)})


if __name__ == "__main__":
    unittest.main()
