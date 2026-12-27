"""Original vs native local DM damage on the same connected liquid gallery."""
import argparse
import csv
import hashlib
import os
import shutil
import subprocess
import tempfile
from pathlib import Path
from types import SimpleNamespace

from compare import demo
from generate import ROOT, DATA, TRANS, box, cases, compile_map, digits, entity
from suite import LIQUIDS


def fixture(out):
    rooms, missing = cases(DATA)
    samples = []
    for key in LIQUIDS:
        name = rooms[key[:-2]][int(key[-2:]) - 1]
        if name in missing:
            raise ValueError(f"Missing material {name}")
        # Contents are a brush property. Acid uses the slime hazard.
        mask = 8 if name.startswith("Lava") else 16 if name in ("Acid1", "Green_Slime01") else 32
        samples.append((name, mask, 112))
    for h in (12, 42):
        samples.extend([("LavaRed01", 8, h), ("Green_Slime01", 16, h)])
    world = [box(-16, 0, 0, 16, 256, 208)]
    objects = [entity(k, origin="88 40 32", angle=90) for k in
               ("info_player_start", "info_player_deathmatch", "info_player_intermission")]
    manifest = []
    for i, (name, mask, height) in enumerate(samples):
        x = i * 176
        world.extend([box(x, 0, -16, 176, 256, 16), box(x, -16, 0, 176, 16, 208),
                      box(x, 256, 0, 176, 16, 208), box(x, 0, 208, 176, 256, 16),
                      box(x+16, 112, 0, 144, 136, height, name, TRANS | mask)])
        world.extend(digits(x+88, i+1))
        objects.append(entity("light", origin=f"{x+88} 120 148", light=540))
        manifest.append(f"{name} {mask} {height} {x+88}")
    world.append(box(len(samples)*176, 0, 0, 16, 256, 208))
    (out / "EffectLab.map").write_text("\n".join([
        entity("worldspawn", "\n".join(world), message="Liquid damage"), *objects, ""]))
    (out / "cases.txt").write_text("\n".join(manifest) + "\n")
    (out / "EffectLab.slv").unlink(missing_ok=True)
    compile_map(out)


def summarize(out):
    cases = (out / "cases.txt").read_text().splitlines()
    with (out / "damage.csv").open("w", newline="") as output:
        writer = csv.writer(output, lineterminator="\n")
        writer.writerow(["material", "contents", "level", "initial_armor", "death_tick", "seconds", "tick:hp:armor"])
        for line in (out / "damage.txt").read_text().splitlines():
            trial, tick, _, _, _, _, level, mask, hp, _, _, _, armor = line.split()
            if tick == "0":
                initial = armor
                previous = hp, armor
                changes = []
            if (hp, armor) != previous:
                changes.append(f"{tick}:{hp}:{armor}")
                previous = hp, armor
            if float(hp) <= 0:
                writer.writerow([cases[int(trial) % len(cases)].split()[0],
                                 {"8": "lava", "16": "slime", "32": "water"}[mask],
                                 level, initial, tick, f"{int(tick)*.05:.2f}", " ".join(changes)])


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--replay", action="store_true", help="Reuse the captured map and trace")
    parser.add_argument("--tmm", action="store_true", help="Only run the shipped Mother-Machine pool")
    args = parser.parse_args()
    if not args.tmm:
        run_damage(False, args.replay)
    run_damage(True, args.replay)


def run_damage(tmm, replay):
    out = ROOT / "target/effectlab" / ("tmm-damage" if tmm else "liquid-damage")
    out.mkdir(parents=True, exist_ok=True)
    slv = DATA / "Maps/tmm_dom.slv" if tmm else out / "EffectLab.slv"
    digest = out / "reference.sha256"
    if not replay:
        digest.unlink(missing_ok=True)
        for binary, extra in [("ShineMap", []), ("Shine", ["--target", "i686-pc-windows-gnu"])]:
            subprocess.run(["cargo", "build", "--release", "--bin", binary, *extra], cwd=ROOT, check=True)
        if not tmm:
            fixture(out)
        with tempfile.TemporaryDirectory(dir=out) as tmp:
            stage = Path(tmp)
            empty = stage / "empty"
            empty.touch()
            demo.stage_files(stage, empty, 320, 240, ROOT / "target/i686-pc-windows-gnu/release/Shine.exe",
                             preset="medium")
            folder = stage / "Bin"
            level = stage / "Data/Maps" / slv.name
            if not tmm:
                shutil.copyfile(slv, level)
            try:
                # Split before the default ten-minute DM time limit.
                for part in (("tmm",) if tmm else ("first", "second", "armored-first", "armored-second")):
                    demo.run(stage, SimpleNamespace(width=320, height=240, timeout=540),
                             ["wine", "Shine.exe"], folder,
                             SHINE_STARTUP_CMDS=f"sv_GameType DM; lev {slv.stem} Deathmatch",
                             SHINE_FIXED_DT="0.05", SHINE_DETERMINISTIC_RNG="lcg:1", SHINE_RENDERER_RNG="1",
                             SHINE_CAPTURE_LIVE="1", SHINE_CAPTURE_DEMO_FRAMES="30000",
                             SHINE_TEST_LIQUID_DAMAGE=part, SHINE_MAX_FRAMES="200000")
            finally:
                for name in ("shine-rust.log", "damage.txt"):
                    if (folder / name).exists():
                        shutil.copyfile(folder / name, out / name)
            if not (folder / "damage.txt").read_text().splitlines()[-1].startswith("59 " if tmm else "57 "):
                raise RuntimeError("Incomplete original damage trace")
            digest.write_text(hashlib.sha256(level.read_bytes()).hexdigest())
    if hashlib.sha256(slv.read_bytes()).hexdigest() != digest.read_text():
        raise ValueError("Reference SLV mismatch")
    result = subprocess.run(["cargo", "test", "-p", "shine-launcher", "--lib",
                    "original_tmm_damage_trace" if tmm else "original_liquid_damage_trace",
                    "--", "--ignored", "--nocapture"],
                   cwd=ROOT, env=dict(os.environ, SHINE_TEST_DATA_DIRECTORY=str(DATA)),
                   stdout=subprocess.PIPE, text=True)
    print(result.stdout, end="")
    result.check_returncode()
    if "1 passed;" not in result.stdout:
        raise RuntimeError("The liquid damage test did not run")
    if not tmm:
        summarize(out)


if __name__ == "__main__":
    main()
