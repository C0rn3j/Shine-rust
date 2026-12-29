"""Use the staged original DLLs as the camera and screenshot reference."""
import argparse
from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager, nullcontext
import hashlib
import importlib
import json
import math
import re
import shutil
import sys
import tempfile
from pathlib import Path

from PIL import Image
from generate import ROOT

sys.path.insert(0, str(ROOT / "scripts"))
demo = importlib.import_module("compare-demo")


def mirror_player(ini):
    model = re.search(r"(?im)^model[ \t]*=[ \t]*players[/\\](\w+)[ \t]*$", ini)
    color = re.search(r"(?im)^color[ \t]*=[ \t]*(\d+)[ \t]*$", ini)
    return f"{model[1]}:{color[1]}" if model and color else None


def live_metadata(line, size):
    fields = line.split()
    if len(fields) == 17:
        # Archived live captures predate the renderer-clock column.
        return demo.og_metadata(line, size)
    if len(fields) not in (19, 22, 24):
        raise ValueError(f"Bad live trace: {line}")
    meta = demo.og_metadata(" ".join(fields[:17]), size)
    scene, material = map(float, fields[17:19])
    if len(fields) >= 22:
        offsets = list(map(float, fields[19:22]))
        if not all(map(math.isfinite, offsets)):
            raise ValueError(f"Bad weapon spring: {offsets}")
        meta["weapon_spring"] = offsets
    if len(fields) == 24:
        bob = list(map(float, fields[22:]))
        if not all(map(math.isfinite, bob)):
            raise ValueError(f"Bad weapon bob: {bob}")
        meta["weapon_bob"] = bob
    if not all(math.isfinite(t) and t >= 0 for t in (scene, material)):
        raise ValueError(f"Bad renderer clocks: {scene}, {material}")
    return dict(meta, scene_time=scene, material_time=material)


@contextmanager
def staged_game(parent, enhanced_shadows=False):
    with tempfile.TemporaryDirectory(dir=parent) as tmp:
        stage = Path(tmp).resolve()
        empty = stage / "empty"
        empty.touch()
        demo.stage_files(stage, empty, 640, 480, ROOT / "target/i686-pc-windows-gnu/release/Shine.exe",
                         preset="medium", symlink_data=True)
        ini = stage / "Bin/Shine.ini"
        text = re.sub(rb"(?im)^DrawInterface *= *1", b"DrawInterface = 0", ini.read_bytes())
        if enhanced_shadows:
            text = re.sub(rb"(?im)^Shadows *= *[01]", b"Shadows = 1", text)
        ini.write_bytes(text)
        yield stage


def crt_states(indices):
    state, cursor = 1, 0
    for start in indices:
        if not cursor <= start <= 10_000_000:
            raise ValueError("Invalid spray RNG trace")
        for _ in range(cursor, start):
            state = (214013 * state + 2531011) & 0xffffffff
        cursor = start
        yield state


def spray_replay(draws, trace):
    """Find LabImpact's primary emission after its collision sparks."""
    counts = draws.copy()
    fields = trace.split()
    if fields and fields[0] in ("blood_flow", "blood_explode", "oil_explode", "blood_trail"):
        frame = int(fields[1])
        if not 0 <= frame < len(counts):
            raise ValueError("Sprite spawn outside RNG trace")
        counts[frame] -= 1
        if fields[0] == "blood_flow":
            state = next(crt_states([draws[frame]]))
            trace = f"{trace.strip()} {(state >> 16) & 0x7fff}\n"
    # The last three emitters each roll their count once. LabImpact emits
    # two lines, LabBeam one beam (no position/yaw/pitch rolls), Droplets01
    # one drop. No drops reach their collision plane within 24 frames.
    rolls = (1 + 2 * 20) + (1 + 15) + (1 + 20)
    if any(not rolls <= n <= 10_000_000 for n in counts) or counts != sorted(counts):
        raise ValueError("Invalid spray RNG trace")
    return [n - rolls for n in counts], trace


def emitter_draws(log, frames, origin):
    """A closed room's PVS can omit arbitrary other emitters after startup."""
    starts = []
    pending = []
    for line in log.splitlines():
        if match := re.search(r"spray RNG draws=(\d+) origin=Some\(\[([^]]+)\]\)", line):
            if list(map(float, match[2].split(","))) == origin:
                pending.append(int(match[1]))
        elif match := re.search(r"demo RNG frame=(\d+)", line):
            if int(match[1]) != len(starts) or len(pending) != 1:
                raise ValueError(f"Expected one spray at {origin} on frame {match[1]}")
            starts.append(pending.pop())
            if len(starts) == frames:
                return starts
    raise ValueError(f"Incomplete spray trace for {origin}")


def map_spray_draws(log, frames):
    """Locate the first of the gallery's eight particle and three spray emitters."""
    starts = []
    pending = []
    for line in log.splitlines():
        if match := re.search(r"spray RNG draws=(\d+)", line):
            pending.append(int(match[1]))
        elif match := re.search(r"demo RNG frame=(\d+)", line):
            # A temporary player-spawn emitter can precede the map emitters.
            if len(pending) < 11:
                return None
            if int(match[1]) != len(starts) or pending[-1] - pending[-2] != 16 or pending[-2] - pending[-3] != 41:
                raise ValueError("Unexpected EffectLab spray order")
            starts.append(pending[-11])
            pending.clear()
            if len(starts) == frames:
                return starts
    return None


def spawn_spray_records(log, camera_xy):
    """The stationary lab camera follows the local spawn vertically.

    Map emitters and later bullet impacts have different horizontal origins.
    """
    pending = []
    for line in log.splitlines():
        if match := re.search(r"spray RNG draws=(\d+) origin=Some\(\[([^]]+)\]\)", line):
            pending.append(match.groups())
        elif match := re.search(r"demo RNG frame=(\d+)", line):
            if pending:
                draws, xyz = pending[0]
                if list(map(float, xyz.split(",")[:2])) == list(camera_xy):
                    yield f"spawn_spray {match[1]} {xyz.replace(',', '')} {draws}\n"
            pending.clear()


def static_spawn_trace(reference, output, camera_xy):
    """Keep enough information to replay a static capture without its bridge log."""
    if output.exists():
        return output.read_text().startswith("spawn_spray 0 ")
    log = reference / "shine-rust.log"
    if not log.exists():
        return False
    records = list(spawn_spray_records(log.read_text(errors="replace"), camera_xy))
    if not records or not records[0].startswith("spawn_spray 0 "):
        return False
    output.write_text("".join(records))
    return True


def sonic_cloud_records(log, origin):
    """Renderer draws since the last demo tick belong to the next snapshot."""
    frame = None
    for line in log.splitlines():
        if tick := re.search(r"demo RNG frame=(\d+)", line):
            frame = int(tick[1]) + 1
        elif frame is not None and (roll := re.search(r"spray RNG draws=(\d+) origin=Some\(\[([^]]+)\]\)", line)):
            if list(map(float, roll[2].split(","))) == origin:
                yield f"sonic_cloud {frame} {roll[1]}\n"


def explosion_spray_records(log, event, rocket):
    """Keep the client tick and the renderer draw offset for each burst."""
    origin = list(map(float, event[1:]))
    if rocket:
        origin = list(map(round, origin))
        origin[1] -= 8  # The lab wall faces -Y.
    tick = None
    for line in log.splitlines():
        if m := re.search(r"demo RNG frame=(\d+) draws=(\d+)", line):
            tick = int(m[1]), int(m[2])
        elif tick and tick[0] >= int(event[0]) and (m := re.search(r"spray RNG draws=(\d+) origin=Some\(\[([^]]+)\]\)", line)):
            if list(map(float, m[2].split(","))) == origin:
                yield f"explosion_spray {tick[0]+1} {tick[1]} {m[1]}\n"


def main(argv=None, *, replay_stage=None, log=None, display=None, udp_port=None,
         keep_wineserver=False, lp_num_threads=None):
    parser = argparse.ArgumentParser()
    parser.add_argument("lab", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--gallery", action="store_true")
    parser.add_argument("--enhanced-shadows", action="store_true",
                        help="Enable stencil shadow volumes (OG Shadows=1, Native --enhanced-shadows 1)")
    parser.add_argument("--backend", choices=("legacy", "modern", "both"), default="both",
                        help="Native OpenGL backend(s) to compare")
    source = parser.add_mutually_exclusive_group()
    source.add_argument("--native-only", action="store_true", help="Render gallery without Wine")
    source.add_argument("--reference", type=Path, help="Reuse a matching original captures directory")
    args = parser.parse_args(argv)
    args.width, args.height, args.timeout = 640, 480, 90
    size = args.width, args.height
    out = args.output.resolve()
    out.mkdir(parents=True)
    slv = args.lab / "EffectLab.slv"
    shots = json.loads((args.lab / "shots.json").read_text())
    with (nullcontext(replay_stage) if replay_stage else staged_game(out, enhanced_shadows=args.enhanced_shadows)) as stage:
        folder = stage / "Bin"
        level = stage / "Data/Maps/EffectLab.slv"
        if level.is_symlink():
            level.unlink()
        shutil.copyfile(slv, level)
        labels = args.lab / "labid.stx"
        labels_digest = hashlib.sha256(labels.read_bytes()).hexdigest() if labels.exists() else None
        if any("panel" in shot for shot in shots.values()):
            target = stage / "Data/Textures/labid.stx"
            stamp = stage / "Data/Textures/.labid.sha256"
            if target.is_symlink() or not target.exists() or not stamp.exists() or stamp.read_text() != labels_digest:
                demo.link_or_copy(labels, target)
                stamp.write_text(labels_digest)
        else:
            (stage / "Data/Textures/labid.stx").unlink(missing_ok=True)
            (stage / "Data/Textures/.labid.sha256").unlink(missing_ok=True)
        sprays = args.lab / "LabSprays.ses"
        if any(s["enabled"] and s["name"] in ("LabImpact", "LabBeam") for s in shots.values()):
            target = stage / "Data/Effectors/LabSprays.ses"
            if target.is_symlink():
                target.unlink()
            shutil.copyfile(sprays, target)
        elif replay_stage:
            target = stage / "Data/Effectors/LabSprays.ses"
            target.unlink(missing_ok=True)
            original = demo.GAME / "Data/Effectors/LabSprays.ses"
            if original.exists():
                shutil.copyfile(original, target)
        digest = hashlib.sha256(level.read_bytes()).hexdigest()
        start_key = next((k for k, s in shots.items() if s["start"]), None)
        if start_key is None and not args.native_only:
            raise ValueError("No start bay set in shots.json")
        scenario = shots[start_key].get("scenario") if start_key else None
        mirror_trace = bool(start_key) and start_key.startswith("Mirrors") and not scenario
        cmd = "sv_GameType DM; lev EffectLab Deathmatch"
        if scenario:
            kind = scenario["kind"]
            player_models = {
                "lr300_idle": "LR300",
                "fatman_idle": "Fatman",
                "ron_idle": "Ron",
                "cat_idle": "Cat",
                "paul_idle": "Paul",
                "soldier_idle": "Soldier",
                "kc_301f_idle": "KC_301F",
                "rd_600m_idle": "RD_600M",
                "rock_ray_idle": "Rock_Ray",
            }
            if kind in player_models:
                model = player_models[kind]
                if model in ("LR300", "Ron"):
                    cmd += f"; bot {model} t=1 s=0 n=LabBot"
                else:
                    cmd += f"; bot Baster t=1 s=0 m={model.lower()} n=LabBot"
            elif kind.startswith("baster_"):
                cmd += "; bot Baster t=1 s=0 n=LabBot"
        frames = [] if args.native_only else [20, 23]
        graphics = {"detail": 0, "bump": 0, "portals": 1, "fog": 1, "coronas": 1, "sky": 1, "lightmaps": 1, "mipmaps": 1, "smoke-trails": 1}
        if args.enhanced_shadows:
            graphics["enhanced-shadows"] = 1
        orig_gfx = dict(demo.settings("medium")[1], DrawInterface=0, smoketrail=1, BrassTrail=1)
        graphics["sky-quality"] = orig_gfx["SkyQuality"]
        if args.enhanced_shadows:
            orig_gfx["Shadows"] = 1
        report = dict(sha256=digest, commands=cmd, inputs=[], size=size, gamma=1, fixed_dt=.05,
                      start=start_key,
                      original_graphics=orig_gfx,
                      native_graphics=dict(graphics, portals_recursive=0, show_weapon=1),
                      frames={}, comparisons={})
        if scenario:
            report["scenario"] = scenario
        if appearance := mirror_player((folder / "Shine.ini").read_text("latin1")):
            report["mirror_player"] = appearance
        if replay_stage:
            for name in ("shine-rust.log", "ShineLog.txt", "og-trace.txt", "lab-state.txt"):
                (folder / name).unlink(missing_ok=True)
            for old in folder.glob("og-*.rgba"):
                old.unlink(missing_ok=True)
        if labels_digest is not None:
            report["labels_sha256"] = labels_digest
        if sprays.exists():
            report["sprays_sha256"] = hashlib.sha256(sprays.read_bytes()).hexdigest()
        if args.reference:
            previous = json.loads((args.reference / "report.json").read_text())
            if "mirror_player" in previous and previous["mirror_player"] != report.get("mirror_player"):
                raise ValueError("Reference player appearance mismatch")
            if previous.get("labels_sha256") != report.get("labels_sha256"):
                raise ValueError("Reference label pack mismatch")
            if previous.get("sprays_sha256") != report.get("sprays_sha256"):
                raise ValueError("Reference particle script mismatch")
            if previous.get("scenario") != report.get("scenario"):
                raise ValueError("Reference scenario mismatch")
            for field in ("sha256", "start", "size", "original_graphics", "commands", "fixed_dt", "gamma", "inputs"):
                if previous[field] != json.loads(json.dumps(report[field])):
                    raise ValueError(f"Original reference mismatch: {field}")
            report["reference"] = str(args.reference)
            if "rng_draws" in previous:
                report["rng_draws"] = previous["rng_draws"]
            if "map_spray_draws" in previous:
                report["map_spray_draws"] = previous["map_spray_draws"]
            demo.link_or_copy(args.reference / "og-trace.txt", out / "og-trace.txt")
            if (args.reference / "lab-state.txt").exists():
                shutil.copyfile(args.reference / "lab-state.txt", out / "lab-state.txt")
            lines = (out / "og-trace.txt").read_text().splitlines()
        elif frames:
            extra_env = {}
            if scenario:
                extra_env["SHINE_LAB_SCENARIO"] = f"{scenario['kind']}:{scenario['cx']}:{scenario.get('ry', 0)}"
            elif mirror_trace:
                extra_env["SHINE_LAB_SCENARIO"] = "mirror_player:0"
            try:
                wine_cmd = ["wine", "Shine.exe"]
                if udp_port is not None:
                    wine_cmd.extend(["-udpport", str(udp_port)])
                if lp_num_threads is not None:
                    extra_env["LP_NUM_THREADS"] = str(lp_num_threads)
                demo.run(stage, args, wine_cmd, folder, log=log, display=display,
                         keep_wineserver=keep_wineserver,
                         SHINE_STARTUP_CMDS=cmd,
                         SHINE_FIXED_DT="0.05", SHINE_DETERMINISTIC_RNG="lcg:1", SHINE_RENDERER_RNG="1",
                         SHINE_TRACE_DEMO_RNG="1",
                         SHINE_CAPTURE_LIVE="1", SHINE_CAPTURE_DEMO_FRAMES=",".join(map(str, frames)),
                         SHINE_MAX_FRAMES="50000", **extra_env)
            finally:
                for name in ("shine-rust.log", "ShineLog.txt", "og-trace.txt", "lab-state.txt"):
                    if (folder / name).exists():
                        shutil.copyfile(folder / name, out / name)
            lines = (out / "og-trace.txt").read_text().splitlines()
            # Adjacent bays can see particles crossing the dividers.
            if start_key and start_key.startswith(("Particles", "Sprays", "Blood")) and sprays.exists() and max(frames) < 24:
                trace = (out / "shine-rust.log").read_text(errors="replace")
                origin = shots[start_key].get("emitter")
                starts = (emitter_draws(trace, max(frames) + 1, origin) if origin
                          else map_spray_draws(trace, max(frames) + 1))
                if starts:
                    report["map_spray_draws"] = starts
                counts = {int(i): int(n) for i, n in re.findall(r"demo RNG frame=(\d+) draws=(\d+)", trace)}
                if counts:
                    report["rng_draws"] = [counts[i] for i in range(max(frames) + 1)]
        else:
            report.update(original_graphics=None, commands=None, fixed_dt=None)
        live, gallery = {}, {}
        # Scripted sprays advance per presented frame. Replay the entire
        # original camera trace, even when only retaining two screenshots.
        for n in range(max(frames, default=-1) + 1):
            key = f"live{n}"
            meta = live_metadata(lines[n], size)
            px, py = meta["projection_xy"]
            submerged = bool(report["start"]) and report["start"].startswith("Submerged")
            if abs(py / px - args.width / args.height) > (.12 if submerged else .001) or abs(meta["camera"][5]) > .01:
                raise ValueError(f"Unsupported projection or roll: {meta}")
            live[key] = [*meta["camera"][:5], meta.get("scene_time", meta["time"]), meta["camera"][6]]
            if "material_time" in meta:
                live[key].append(meta["material_time"])
                # Preserve the renderer's f32 projection ratio even at 4:3.
                live[key].append(py / px)
                live[key].extend(meta.get("weapon_spring", []))
                live[key].extend(meta.get("weapon_bob", []))
                if "weapon_bob" in meta:
                    live[key].extend(meta["forward"] + meta["up"])
            elif submerged:
                raise ValueError("Submerged replay requires renderer clocks")
            if n not in frames:
                continue
            report["frames"][key] = meta
            if args.reference:
                if previous["frames"][key] != json.loads(json.dumps(meta)):
                    raise ValueError(f"Reference trace mismatch: {key}")
                demo.link_or_copy(args.reference / f"{key}.png", out / f"{key}.png")
            else:
                demo.image(folder / f"og-{n}.rgba", size).save(out / f"{key}.png")
        if args.gallery or args.native_only:
            for key, shot in shots.items():
                if not shot["enabled"]:
                    continue
                for j, t in enumerate(shot["times"]):
                    gallery[f"{key}_{j}"] = [*shot["pose"], t]
                for view in ("inside", "back", "surface", "approach"):
                    if view in shot:
                        gallery[f"{key}_{view}"] = [*shot[view], shot["times"][0]]
        report["poses"] = {**live, **gallery}
        lab_trace = out / "lab-state.txt"
        if scenario and scenario["kind"].endswith("_explode") and lab_trace.exists():
            log_path = (args.reference or out) / "shine-rust.log"
            raw = lab_trace.read_text()
            event = re.search(r"^explode (\d+) \S+ (\S+) (\S+) (\S+)", raw, re.M)
            if log_path.exists() and event:
                trace = log_path.read_text(errors="replace")
                kind = scenario["kind"]
                with lab_trace.open("a") as stream:
                    if kind == "blaster_explode" and "explode_rng " not in raw:
                        if match := re.search(rf"demo RNG frame={event[1]} draws=(\d+)", trace):
                            stream.write(f"explode_rng {match[1]}\n")
                    if kind == "sonic_explode":
                        if "sonic_cloud " not in raw:
                            stream.writelines(sonic_cloud_records(trace, list(map(float, event.groups()[1:]))))
                        if "spawn_spray " not in raw:
                            stream.writelines(spawn_spray_records(trace, live["live0"][:2]))
                    if kind in ("rocket_explode", "grenade_explode"):
                        if "explosion_spray " not in raw:
                            stream.writelines(explosion_spray_records(trace, event.groups(), kind == "rocket_explode"))
                        if "spawn_spray " not in raw:
                            stream.writelines(spawn_spray_records(trace, live["live0"][:2]))
        if start_key and (start_key.startswith("Players") or mirror_trace) and not args.reference and lab_trace.exists():
            trace = (out / "shine-rust.log").read_text(errors="replace")
            with lab_trace.open("a") as stream:
                stream.writelines(spawn_spray_records(trace, live["live0"][:2]))
        if "rng_draws" in report:
            raw = lab_trace.read_text() if scenario and lab_trace.exists() else ""
            spray_draws, replay = spray_replay(report["rng_draws"], raw)
            if replay != raw:
                lab_trace = out / "lab-replay.txt"
                lab_trace.write_text(replay)
        # A local spawn can survive into frame 20 even on a static tour.
        # Older captures only store these draws in the original bridge log.
        spawn_only = False
        if live and not scenario and not mirror_trace:
            spawn_only = static_spawn_trace(args.reference or out, lab_trace, live["live0"][:2])
        backends = ("legacy", "modern") if args.backend == "both" else (args.backend,)
        native_extra = {"LP_NUM_THREADS": str(lp_num_threads)} if lp_num_threads is not None else {}

        def run_backend(backend):
            dest = out / backend
            dest.mkdir()
            command = [ROOT / "target/release/ShineNative", "--render-snapshot",
                     "--data", stage / "Data", "--map", "EffectLab", "--backend", backend,
                     "--width", "640", "--height", "480", "--gamma", "1",
                     *[arg for k, v in graphics.items() for arg in ("--"+k, str(v))],
                     "--portals-recursive", "0", "--out-dir", dest]
            # A separate process prevents gallery order from changing live state.
            for poses in (live, gallery):
                if not poses:
                    continue
                keys = list(poses) if poses is live else sorted(poses, key=lambda k: poses[k][-1])
                spec = ";".join(k + ":" + ",".join(map(str, poses[k])) for k in keys)
                live_flag = str(int(poses is live))
                saved = report["frames"] if poses is live else poses
                selection = [arg for k in saved for arg in ("--save-shot", k)] if poses is live else []
                lab_args = []
                if poses is live and spawn_only:
                    lab_args.extend(["--lab-scenario", "spawn_only:0", "--lab-trace", str(lab_trace)])
                if poses is live and "mirror_player" in report:
                    lab_args.extend(["--mirror-player", report["mirror_player"]])
                    if mirror_trace and lab_trace.exists():
                        lab_args.extend(["--lab-scenario", "mirror_player:0", "--lab-trace", str(lab_trace)])
                if poses is live and "map_spray_draws" in report:
                    shot = shots[start_key]
                    emitter = shot["name"] if "emitter" in shot else "SparkN01"
                    lab_args.extend(["--lab-spray-draws", emitter + ":" + ",".join(map(str, report["map_spray_draws"]))])
                elif poses is live and "rng_draws" in report:
                    lab_args.extend(["--lab-spray-draws", "LabImpact:" + ",".join(map(str, spray_draws))])
                if poses is live and scenario:
                    lab_args.extend(["--lab-scenario", f"{scenario['kind']}:{scenario['cx']}:{scenario.get('ry', 0)}"])
                    if lab_trace.exists():
                        lab_args.extend(["--lab-trace", str(lab_trace)])
                demo.run(stage, args, [*command, "--replay-frames", live_flag,
                         "--spawn-draw", live_flag, "--shots", spec, *selection, *lab_args],
                         stage, log=log, display=display, **native_extra)
                for k in saved:
                    image = dest / f"{k}.png"
                    if not image.is_file():
                        raise ValueError(f"Missing {backend} screenshot: {k}")
            return backend, {
                k: demo.compare(Image.open(out / f"{k}.png").convert("RGB"),
                                Image.open(dest / f"{k}.png").convert("RGB"), dest / f"{k}-diff.png")
                for k in report["frames"]}

        if hashlib.sha256(level.read_bytes()).hexdigest() != digest:
            raise ValueError("SLV changed")
        if len(backends) == 2:
            with ThreadPoolExecutor(max_workers=2) as pool:
                for backend, metrics in pool.map(run_backend, backends):
                    report["comparisons"][backend] = metrics
        else:
            backend, metrics = run_backend(backends[0])
            report["comparisons"][backend] = metrics
        (out / "report.json").write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    main()
