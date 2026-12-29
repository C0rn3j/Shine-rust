import unittest

from compare import live_metadata, map_spray_draws, mirror_player, spray_replay, spawn_spray_records, sonic_cloud_records, staged_game


class StagedSettings(unittest.TestCase):
    def test_staged_game_enables_smoke_and_brass_trails(self):
        import tomllib
        from pathlib import Path
        from tempfile import TemporaryDirectory
        from unittest.mock import patch
        import compare

        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            game = root / "game"
            (game / "Bin").mkdir(parents=True)
            (game / "Data").mkdir()
            (root / "Bin").mkdir()
            for name in ("ShineEng.dll", "RendOGL.dll"):
                (root / "Bin" / name).touch()
            launcher = root / "repo/target/i686-pc-windows-gnu/release/Shine.exe"
            launcher.parent.mkdir(parents=True)
            launcher.touch()
            keys = "width height fullscreen colordepth Intro_played WelcomeWin drawfps NoSound gamma CoronaFade smoketrail BrassTrail DrawInterface"
            (game / "Bin/Shine.ini").write_text(
                "".join(f"{k} = 0\n" for k in [*keys.split(), *compare.demo.settings("medium")[1]])
            )
            with patch.dict(compare.demo.stage_files.__globals__, GAME=game, ROOT=root / "repo"), \
                 patch.object(compare, "ROOT", root / "repo"):
                with staged_game(root) as stage:
                    ini = dict(line.split(" = ") for line in (stage / "Bin/Shine.ini").read_text().splitlines())
                    toml_cfg = tomllib.loads((stage / "local/ShineNative/Shine.toml").read_text())
                    self.assertEqual(ini["smoketrail"], "1")
                    self.assertEqual(ini["BrassTrail"], "1")
                    self.assertIs(toml_cfg["game_options"]["smoke_trails"], True)


class ExplosionReplay(unittest.TestCase):
    def test_room_emitter_survives_visibility_changes(self):
        from compare import emitter_draws
        snow = "spray RNG draws=5080 origin=Some([12040.0, 1280.0, 530.0])\n"
        other = "spray RNG draws=5121 origin=Some([12776.0, 840.0, 266.0])\n"
        log = snow + other + "demo RNG frame=0\n" + snow.replace("5080", "8016") + "demo RNG frame=1\n"
        self.assertEqual(emitter_draws(log, 2, [12040, 1280, 530]), [5080, 8016])
        with self.assertRaises(ValueError):
            emitter_draws(log, 2, [12776, 840, 266])

    def test_static_spawn_requires_initial_draw_and_survives_log_removal(self):
        from pathlib import Path
        from tempfile import TemporaryDirectory
        from compare import static_spawn_trace
        with TemporaryDirectory() as folder:
            root = Path(folder)
            log, output = root / "shine-rust.log", root / "lab-state.txt"
            record = "spray RNG draws=1032 origin=Some([14432.0, 40.0, 29.0])\n"
            log.write_text(record + "demo RNG frame=1 draws=1200\n")
            self.assertFalse(static_spawn_trace(root, output, [14432, 40]))
            log.write_text(record + "demo RNG frame=0 draws=1200\n")
            self.assertTrue(static_spawn_trace(root, output, [14432, 40]))
            self.assertEqual(output.read_text(), "spawn_spray 0 14432.0 40.0 29.0 1032\n")
            log.unlink()
            self.assertTrue(static_spawn_trace(root, output, [14432, 40]))

    def test_selects_client_tick_and_preserves_spray_order(self):
        from compare import explosion_spray_records
        log = """demo RNG frame=17 draws=24676
spray RNG draws=24677 origin=Some([28688.0, 40.0, 0.012499809])
demo RNG frame=18 draws=25644
spray RNG draws=27244 origin=Some([28688.0, 240.0, 96.0])
spray RNG draws=27385 origin=Some([28688.0, 240.0, 96.0])
spray RNG draws=27826 origin=Some([28688.0, 240.0, 96.0])
spray RNG draws=27901 origin=Some([28512.0, 244.0, 96.0])"""
        self.assertEqual(list(explosion_spray_records(log, (17, 28688, 240, 96), False)),
                         [f"explosion_spray 19 25644 {d}\n" for d in (27244, 27385, 27826)])
        self.assertEqual(list(explosion_spray_records(log, (18, 28512, 251.9875, 96), True)),
                         ["explosion_spray 19 25644 27901\n"])


class SonicReplay(unittest.TestCase):
    def test_selects_impact_origin_after_tick(self):
        log = """demo RNG frame=16 draws=23355
spray RNG draws=23357 origin=Some([29040.0, 40.0, 0.012499809])
spray RNG draws=24004 origin=Some([29040.0, 251.9875, 96.0])
demo RNG frame=17 draws=24085
spray RNG draws=25153 origin=Some([29040.0, 251.9875, 96.0])"""
        self.assertEqual(list(sonic_cloud_records(log, [29040, 251.9875, 96])),
                         ["sonic_cloud 17 24004\n", "sonic_cloud 18 25153\n"])


class MirrorReplay(unittest.TestCase):
    def test_player_model_and_color(self):
        self.assertEqual(mirror_player("color = 3\nmodel = players/fatman\n"), "fatman:3")
        self.assertEqual(mirror_player("Model=Players\\RD_600M\nColor=0"), "RD_600M:0")
        self.assertIsNone(mirror_player("model=players/fatman\nColorDepth=32"))
        self.assertIsNone(mirror_player("model=players/../bad\ncolor=1"))


class SprayReplay(unittest.TestCase):
    def test_spawn_follows_camera_xy_and_ignores_later_impacts(self):
        log = """spray RNG draws=17 origin=Some([100.0, 40.0, 29.0])
spray RNG draws=120 origin=Some([80.0, 180.0, 120.0])
demo RNG frame=0
spray RNG draws=170 origin=Some([80.0, 180.0, 120.0])
spray RNG draws=180 origin=Some([220.0, 40.0, 10.0])
demo RNG frame=1"""
        self.assertEqual(list(spawn_spray_records(log, [100, 40])),
                         ["spawn_spray 0 100.0 40.0 29.0 17\n"])
        self.assertEqual(list(spawn_spray_records("spray RNG draws=17\ndemo RNG frame=0", [100, 40])), [])

    def test_compare_emits_spawn_spray_for_non_explode_scenarios(self):
        import json
        from pathlib import Path
        from tempfile import TemporaryDirectory
        from unittest.mock import patch
        import compare

        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            lab = root / "lab"
            ref = root / "ref"
            out = root / "out"
            stage = root / "stage"
            (stage / "Bin").mkdir(parents=True)
            (stage / "Bin/Shine.ini").write_text("")
            (stage / "Data/Maps").mkdir(parents=True)
            (stage / "Data/Textures").mkdir(parents=True)
            (stage / "Data/Effectors").mkdir(parents=True)
            lab.mkdir()
            ref.mkdir()
            slv = lab / "EffectLab.slv"
            slv.write_bytes(b"SLV")
            import hashlib
            digest = hashlib.sha256(b"SLV").hexdigest()
            (lab / "shots.json").write_text(json.dumps({
                "Projectiles01": {
                    "name": "RocketFly",
                    "enabled": True,
                    "start": True,
                    "scenario": {"kind": "rocket_fly", "cx": -100, "ry": 200},
                }
            }))
            (ref / "og-trace.txt").write_text(
                "".join(
                    f"640 480 0 {1.0 + i * 0.05:.6f} {i} {1.0 + i * 0.05:.6f} -100 200 56 0 1 0 0 0 1 1 1.3333334\n"
                    for i in range(24)
                )
            )
            (ref / "lab-state.txt").write_text("rocket_fly 0\n")
            (ref / "shine-rust.log").write_text(
                "spray RNG draws=1033 origin=Some([-100.0, 200.0, 29.0])\ndemo RNG frame=0 draws=2000\n"
            )
            (ref / "report.json").write_text(json.dumps({
                "sha256": digest,
                "start": "Projectiles01",
                "size": [640, 480],
                "original_graphics": {**compare.demo.settings("medium")[1], "DrawInterface": 0, "smoketrail": 1, "BrassTrail": 1},
                "commands": "sv_GameType DM; lev EffectLab Deathmatch",
                "fixed_dt": 0.05,
                "gamma": 1,
                "inputs": [],
                "scenario": {"kind": "rocket_fly", "cx": -100, "ry": 200},
                "frames": {
                    k: compare.live_metadata(line, (640, 480))
                    for k, line in [("live20", (ref / "og-trace.txt").read_text().splitlines()[20]),
                                    ("live23", (ref / "og-trace.txt").read_text().splitlines()[23])]
                },
            }))
            from PIL import Image
            for k in ("live20", "live23"):
                Image.new("RGB", (640, 480)).save(ref / f"{k}.png")

            def fake_run(_stage, _args, cmd, _cwd, **_env):
                if "--out-dir" in cmd:
                    dest = Path(cmd[cmd.index("--out-dir") + 1])
                    for k in ("live20", "live23"):
                        Image.new("RGB", (640, 480)).save(dest / f"{k}.png")

            with patch.object(compare.demo, "run", side_effect=fake_run):
                compare.main([str(lab), str(out), "--reference", str(ref), "--backend", "legacy"], replay_stage=stage)

            state = (out / "lab-state.txt").read_text()
            self.assertIn("spawn_spray 0 -100.0 200.0 29.0 1033\n", state)

    def test_map_sprays_follow_optional_spawn_burst(self):
        def frame(i, draws):
            return "".join(f"spray RNG draws={d}\n" for d in draws) + f"demo RNG frame={i}\n"
        rolls = [2514, 2715, 2916, 3117, 4018, 5019, 5080, 5121, 5162, 5203, 5219]
        log = frame(0, [1033] + rolls) + frame(1, [r + 3000 for r in rolls])
        self.assertEqual(map_spray_draws(log, 2), [2514, 5514])
        self.assertIsNone(map_spray_draws(frame(0, []), 1))

    def test_pool_angle_follows_last_spray(self):
        counts = [5240, 6928, 8176, 9204, 10612, 11340, 12488, 13036, 14304, 15933]
        trace = "blood_flow 9 1.4887695 27632 192 0\n"
        draws, replay = spray_replay(counts, trace)
        self.assertEqual(replay, trace.rstrip() + " 19598\n")
        self.assertEqual(draws[-1], 15932 - 78)
        self.assertEqual(counts[-1], 15933)
        multi = trace + "spawn_spray 0 27632.0 192.0 29.0 1033\n"
        _, replay_multi = spray_replay(counts, multi)
        self.assertEqual(replay_multi, "blood_flow 9 1.4887695 27632 192 0 19598\nspawn_spray 0 27632.0 192.0 29.0 1033\n")

    def test_draw_count_before_each_line_pair(self):
        self.assertEqual(spray_replay([78, 156], ""), ([0, 78], ""))
        with self.assertRaises(ValueError):
            spray_replay([156, 78], "")
        with self.assertRaises(ValueError):
            spray_replay([77], "")


class LiveClocks(unittest.TestCase):
    trace = "640 480 0 2.03833 21 1.999999 2640 40 55.39 0 1 0 0 0 1 1 1.3333334"

    def test_archived_trace_keeps_its_metadata(self):
        old = live_metadata(self.trace, (640, 480))
        current = live_metadata(self.trace + " 2.03833 1471.9", (640, 480))
        self.assertEqual(current.pop("material_time"), 1471.9)
        self.assertEqual(current.pop("scene_time"), 2.03833)
        self.assertEqual(current, old)

    def test_weapon_spring_preserves_renderer_clocks(self):
        meta = live_metadata(self.trace + " 2 1471 0 0 -0.048", (640, 480))
        self.assertEqual(meta["weapon_spring"], [0, 0, -0.048])
        self.assertEqual((meta["scene_time"], meta["material_time"]), (2, 1471))

    def test_weapon_bob_preserves_spring(self):
        meta = live_metadata(self.trace + " 2 1471 0 0 -0.048 175 -0.5", (640, 480))
        self.assertEqual(meta["weapon_spring"], [0, 0, -0.048])
        self.assertEqual(meta["weapon_bob"], [175, -0.5])
        for suffix in (" 175", " nan 0", " 175 inf"):
            with self.subTest(suffix=suffix), self.assertRaises(ValueError):
                live_metadata(self.trace + " 2 1471 0 0 0" + suffix, (640, 480))

    def test_reject_incomplete_or_invalid_clocks(self):
        for suffix in (" 1", " 1 nan", " inf 1", " 1 -1", " 1 2 3", " 1 2 0 0 nan"):
            with self.subTest(suffix=suffix), self.assertRaises(ValueError):
                live_metadata(self.trace + suffix, (640, 480))


class SummarizeRows(unittest.TestCase):
    def test_rows_accept_offset_rows_and_submerged_row_y(self):
        import hashlib
        import json
        from pathlib import Path
        from tempfile import TemporaryDirectory
        from summarize import rows

        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            for key, ry, spawn_y, cam_z in [
                ("Acid01", 1536, 1576, 56),
                ("Submerged01", 1024, 1170, 56),
            ]:
                lab = root / key
                cap = lab / "captures"
                cap.mkdir(parents=True)
                slv = lab / "EffectLab.slv"
                slv.write_bytes(b"SLV")
                digest = hashlib.sha256(b"SLV").hexdigest()
                (lab / "shots.json").write_text(json.dumps({
                    key: {
                        "name": key,
                        "enabled": True,
                        "pose": [88, ry + 56, 100, 0, 0],
                        "row_y": ry,
                        "spawn_y": spawn_y,
                    }
                }))
                meta = lambda t: {
                    "time": t,
                    "camera": [88, spawn_y, cam_z, 0, 0, 0, 73.74],
                }
                (cap / "report.json").write_text(json.dumps({
                    "start": key,
                    "sha256": digest,
                    "frames": {"live20": meta(1.0), "live23": meta(1.15)},
                    "comparisons": {
                        "legacy": {"live20": {"mean_absolute_error": 0}, "live23": {"mean_absolute_error": 0}},
                        "modern": {"live20": {"mean_absolute_error": 0}, "live23": {"mean_absolute_error": 0}},
                    },
                }))
            parsed = list(rows(root))
            self.assertEqual(len(parsed), 4)
            self.assertEqual({r[0] for r in parsed}, {"Acid01", "Submerged01"})
