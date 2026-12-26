"""Capture all nine original first-person holsters and draws in local DM."""
from compare import ROOT, demo
from pathlib import Path
from types import SimpleNamespace
import shutil
import os
import subprocess
import tempfile
import argparse


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--fire", action="store_true")
    fire = parser.parse_args().fire
    subprocess.run(["cargo", "build", "--release", "--bin", "Shine",
                    "--target", "i686-pc-windows-gnu"], cwd=ROOT, check=True)
    out = ROOT / "target/effectlab" / ("weapon-fire" if fire else "weapon-switch")
    out.mkdir(parents=True, exist_ok=True)
    (out / "switch.txt").unlink(missing_ok=True)
    (out / "fire.txt").unlink(missing_ok=True)
    with tempfile.TemporaryDirectory(dir=out) as tmp:
        stage = Path(tmp)
        empty = stage / "empty"
        empty.touch()
        demo.stage_files(stage, empty, 640, 480, ROOT / "target/i686-pc-windows-gnu/release/Shine.exe",
                         preset="medium")
        folder = stage / "Bin"
        try:
            demo.run(stage, SimpleNamespace(width=640, height=480, timeout=360 if fire else 120),
                     ["wine", "Shine.exe"], folder,
                     SHINE_STARTUP_CMDS="sv_GameType DM; lev Enter Deathmatch",
                     SHINE_FIXED_DT="0.05", SHINE_DETERMINISTIC_RNG="lcg:1", SHINE_RENDERER_RNG="1",
                     SHINE_CAPTURE_LIVE="1", SHINE_CAPTURE_DEMO_FRAMES="8249" if fire else "819",
                     SHINE_TEST_WEAPON_SWITCH="fire" if fire else "1", SHINE_MAX_FRAMES="50000")
            if not (folder / "switch.txt").is_file():
                raise RuntimeError("Original did not produce the weapon trace")
        finally:
            for name in ("shine-rust.log", "switch.txt", "fire.txt"):
                if (folder / name).exists():
                    shutil.copyfile(folder / name, out / name)
    subprocess.run(["cargo", "test", "-p", "shine-launcher", "--lib",
                    "original_weapon_fire_trace" if fire else "original_weapon_switch_trace",
                    "--", "--ignored", "--nocapture"],
                   cwd=ROOT, env=dict(os.environ, SHINE_TEST_DATA_DIRECTORY=str(ROOT.parent / "NMG/HTT/Data")),
                   check=True)


if __name__ == "__main__":
    main()
