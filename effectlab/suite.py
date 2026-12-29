"""Collect original and native comparisons at selected bays, optionally in parallel."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import os
import queue
import shutil
import subprocess
import sys
import threading
import traceback
from pathlib import Path

from generate import DATA, cases, generate, compile_map

DEFAULT = ["Materials12", "Flags11", "Animation08", "Water02", "Fire01", "Lighting01",
           "Mirrors01", "Mirrors09", "Atmosphere01", "Atmosphere02", "Atmosphere05", "Particles07",
           "Interactive02", "Physics02", "Gameplay01", "Weapons03", "Sprays01", "Sparks10",
           "Floors01", "Floors02", "Floors03", "Floors04",
           "Heat01", "Heat02", "Liquids01", "Displays01", "Displays02", "Displays07"]

LIQUIDS = ["Acid01", "Heat09", "Heat10", "Heat11", "Floors02"] + [
    f"{room}{i:02}" for room, count in (("Water", 4), ("Liquids", 7), ("Pools", 7))
    for i in range(1, count + 1)
] + ["Acid02", "Acid03"]

DYNAMIC = (
    [f"Blood{i:02}" for i in range(1, 6)]
    + [f"Projectiles{i:02}" for i in range(1, 11)]
    + [f"Players{i:02}" for i in range(1, 24)]
)

MODELS = (
    ["Materials44"]
    + [f"Players{i:02}" for i in range(1, 24)]
    + [f"Weapons{i:02}" for i in range(1, 10)]
    + [f"Ammo{i:02}" for i in range(1, 8)]
    + [f"Items{i:02}" for i in range(1, 11)]
    + ["Mirrors09", "Mirrors10", "Mirrors11"]
    + ["Projectiles01", "Projectiles02", "Projectiles05", "Projectiles06"]
)


def all_enabled_bays():
    rooms, missing = cases(DATA)
    missing_set = set(missing)
    return [
        f"{room}{i:02}"
        for room, names in rooms.items()
        if room != "Missing"
        for i, name in enumerate(names, 1)
        if name not in missing_set
    ]


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("out", type=Path)
    parser.add_argument("--gallery", action="store_true", help="Include native gallery at Flags11")
    parser.add_argument("--reference", type=Path, help="Reuse compiled bays and original captures from a prior suite")
    parser.add_argument("--resume", action="store_true",
                        help="Reuse an existing output directory and skip bays with captures/report.json")
    preset = parser.add_mutually_exclusive_group()
    preset.add_argument("--all", action="store_true", help="Run all enabled non-missing bays in generator order")
    preset.add_argument("--models", action="store_true",
                        help="Run all 56 stencil-shadow model bays plus Materials44 console control")
    preset.add_argument("--sky-panels", action="store_true", help="Run interior sky occlusion cases only")
    preset.add_argument("--liquids", action="store_true", help="Compare the 25 liquid bays")
    preset.add_argument("--dynamic", action="store_true", help="Compare the 38 blood, projectile, and player bays")
    parser.add_argument("--enhanced-shadows", action="store_true",
                        help="Enable stencil shadow volumes (OG Shadows=1, Native --enhanced-shadows 1)")
    parser.add_argument("-j", "--jobs", type=int, default=max(1, min(8, (os.cpu_count() or 1) // 2)),
                        help="Parallel worker count (each worker gets its own stage, Xvfb, Wine prefix, and UDP port)")
    parser.add_argument("--backend", choices=("legacy", "modern", "both"), default="both",
                        help="Native OpenGL backend(s) to compare")
    parser.add_argument("bays", nargs="*", default=DEFAULT)
    args = parser.parse_args()
    if args.jobs < 1:
        parser.error("--jobs must be >= 1")
    preset_selected = args.all or args.models or args.liquids or args.dynamic or args.sky_panels
    if preset_selected and (args.bays != DEFAULT or args.gallery):
        parser.error("Preset flags select their own bays without a gallery")
    if args.all:
        args.bays = all_enabled_bays()
    elif args.models:
        args.bays = MODELS
    elif args.liquids:
        args.bays = LIQUIDS
    elif args.dynamic:
        args.bays = DYNAMIC
    args.out.mkdir(parents=True, exist_ok=args.resume)
    failed = []
    failed_lock = threading.Lock()
    skies = ("Atmosphere01", "Atmosphere02")
    for key in (skies if args.sky_panels else args.bays):
        if not key.isascii() or not key.isalnum():
            parser.error(f"Invalid bay {key}")

    import compare

    bays = list(skies if args.sky_panels else args.bays)
    if args.resume:
        pending = []
        for key in bays:
            lab = args.out / key
            if (lab / "captures/report.json").is_file():
                continue
            if lab.exists():
                shutil.rmtree(lab)
            pending.append(key)
        skipped = len(bays) - len(pending)
        if skipped:
            print(f"Resuming: skipping {skipped} completed bay(s), running {len(pending)}")
        bays = pending
    jobs = max(1, min(args.jobs, len(bays)))
    label_cache = args.out / ".label-cache"
    shinemap_threads = 1 if jobs > 1 else 4

    def run_bay(key, stage, display, udp_port, lp_num_threads):
        lab = args.out / key
        try:
            # The engine supports one sky effector per map.
            if args.reference:
                lab.mkdir()
                for name in ("shots.json", "EffectLab.slv"):
                    compare.demo.link_or_copy(args.reference / key / name, lab / name)
                labels = args.reference / key / "labid.stx"
                if labels.exists():
                    compare.demo.link_or_copy(labels, lab / labels.name)
                sprays = args.reference / key / "LabSprays.ses"
                if sprays.exists():
                    compare.demo.link_or_copy(sprays, lab / sprays.name)
                log_mode = "w"
            else:
                generate(lab, start=key, only=key if key in skies else None, sky_panel=args.sky_panels)
                with (lab / "run.log").open("w") as log:
                    compile_map(lab, package_zip=False, label_cache_dir=label_cache,
                                threads=shinemap_threads, log=log)
                log_mode = "a"
            with (lab / "run.log").open(log_mode) as log:
                options = [str(lab), str(lab / "captures"), "--backend", args.backend]
                if args.enhanced_shadows:
                    options.append("--enhanced-shadows")
                if args.reference:
                    options.extend(["--reference", str(args.reference / key / "captures")])
                if key == "Flags11" and args.gallery:
                    options.append("--gallery")
                try:
                    compare.main(
                        options,
                        replay_stage=stage,
                        log=log,
                        display=display,
                        udp_port=udp_port,
                        keep_wineserver=True,
                        lp_num_threads=lp_num_threads,
                    )
                except Exception:
                    traceback.print_exc(file=log)
                    with failed_lock:
                        failed.append(key)
        except subprocess.CalledProcessError:
            with failed_lock:
                failed.append(key)
        except Exception:
            with failed_lock:
                failed.append(key)
            raise

    work = queue.Queue()
    for key in bays:
        work.put(key)
    ports = compare.demo.reserve_udp_ports(jobs) if not args.reference else [None] * jobs
    lp_threads = 1 if (jobs > 1 or args.backend == "both") else None

    def worker(udp_port):
        with compare.staged_game(args.out, enhanced_shadows=args.enhanced_shadows) as stage, compare.demo.persistent_xvfb(640, 480) as display:
            try:
                while True:
                    try:
                        key = work.get_nowait()
                    except queue.Empty:
                        return
                    run_bay(key, stage, display, udp_port, lp_threads)
            finally:
                if not args.reference:
                    compare.demo.kill_wineserver(stage)

    try:
        with ThreadPoolExecutor(max_workers=jobs) as pool:
            futures = [pool.submit(worker, port) for port in ports]
            for fut in futures:
                fut.result()
    finally:
        shutil.rmtree(label_cache, ignore_errors=True)
    if failed:
        sys.exit(f"Failed: {failed}")
