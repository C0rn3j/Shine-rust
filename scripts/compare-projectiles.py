#!/usr/bin/env python3
"""Compare fixed-step server and live native projectile motion on a shipped map."""
import argparse
import csv
import gzip
import hashlib
import json
import math
import os
from pathlib import Path
import re
import runpy
import shutil
import subprocess
import tempfile
from typing import NamedTuple

AI = runpy.run_path(str(Path(__file__).with_name("compare-ai.py")))
ROOT = AI["REPO_ROOT"]
ENGINE = "0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70"


class Sample(NamedTuple):
    tick: int
    dt: float
    event: str
    pos: tuple
    vel: tuple


def scenarios(path):
    cases = {}
    for line in path.read_text().splitlines():
        if not line.strip():
            continue
        key, kind, *coords = line.split()
        fire = kind == "fire"
        if fire:
            kind = coords.pop(0)
        key = int(key)
        values = tuple(map(float, coords))
        if (key in cases or not 0 < key <= 65535 or kind not in ("grenade", "rocket", "blaster", "sonic")
                or len(values) not in ((5, 8, 12, 13, 14) if fire else (6,))
                or (len(values) >= 12 and not (values[11].is_integer() and 0 <= values[11] <= 200))
                or (len(values) >= 13 and not (len(values) == 14 and kind == "sonic" and coords[12:] == ["0","4"])
                    and (kind == "sonic" or not values[12].is_integer() or not 1 <= values[12] <= 2000))
                or (len(values) == 14 and coords[13] not in ("-1", "1", "2", "3", "4", "5"))
                or not all(abs(v) <= 32768 for v in values)):
            raise ValueError(f"invalid scenario: {line}")
        cases[key] = (kind, values)
    if not cases:
        raise ValueError("empty scenario file")
    return cases


def read_trace(path, cases, starts=None):
    tracks = {key: [] for key in cases}
    with path.open(newline="") as stream:
        for line, row in enumerate(csv.reader(stream), 1):
            key, tick, dt, event, *xyz = row
            track = tracks[int(key)]
            if len(xyz) == 7:
                time = float(xyz.pop())
                if not math.isfinite(time):
                    raise ValueError(f"{path}:{line}: invalid clock")
                if starts is not None and event == "spawn":
                    starts[int(key)] = time
            values = tuple(map(float, xyz))
            sample = Sample(int(tick), float(dt), event, values[:3], values[3:])
            if (len(values) != 6 or not all(map(math.isfinite, (*values, sample.dt)))
                    or sample.tick != len(track) or (sample.tick == 0) != (event == "spawn")
                    or event not in {"spawn", "move", "bounce", "rest", "explode"}
                    or (track and track[-1].event == "explode")):
                raise ValueError(f"{path}:{line}: invalid sample {row}")
            track.append(sample)
    for key, track in tracks.items():
        if len(track) < 2:
            raise ValueError(f"{path}: missing motion for {key}")
        if len(cases[key][1]) == 6 and math.dist(track[0].pos + track[0].vel, cases[key][1]) > 0.001:
            raise ValueError(f"{path}: wrong initial conditions for {key}: {track[0]}")
    return tracks


def target_states(path, targets, tracks, delayed=(), slots=None, moving=None, steps=None, churn=False, triggers=()):
    steps = steps or {}
    moving = moving or {}
    states = {key: {} for key in targets}
    with path.open(newline="") as stream:
        for row in csv.reader(stream):
            key, tick, *values = row
            key, tick = int(key), int(tick)
            if key not in targets:
                continue
            width = 9 if key in moving else 5
            if slots is not None and key in delayed and tick == tracks[key][-1].tick:
                if len(values) != width + 2 + churn:
                    raise ValueError(f"{path}: missing Sonic entity slots for {key}")
                shot, wave, *released = map(int, values[width:])
                if min(shot, wave) <= 0 or shot == wave:
                    raise ValueError(f"{path}: invalid Sonic entity slots")
                slots[key] = (shot, wave, *released)
                values = values[:width]
            values = tuple(map(float, values))
            after = key in delayed and tick > tracks[key][-1].tick
            trigger = key in triggers and tick > tracks[key][-1].tick
            if (len(values) != width + 2 * after + trigger or not all(map(math.isfinite, values))
                    or (trigger and values[-1] not in (0, 1, 2))
                    or (width == 9 and values[8] not in (0, 1))
                    or tick != len(states[key]) or (key not in delayed and tick > tracks[key][-1].tick + steps.get(key, 0))):
                raise ValueError(f"{path}: invalid target state {row}")
            states[key][tick] = values
    for key, samples in states.items():
        start = moving.get(key, (500., 0., 0., 0., 0.))
        if 0 not in samples or math.dist(samples[0], start) > .001:
            raise ValueError(f"{path}: wrong target start for {key}: {samples.get(0)}")
        if tracks[key][-1].tick + steps.get(key, 0) not in samples:
            raise ValueError(f"{path}: missing target end for {key}")
        if key in delayed and len(samples) <= len(tracks[key]):
            raise ValueError(f"{path}: missing delayed target samples for {key}")
    return states


def churn_offsets(ids):
    """Relative to the freed entity; zero identifies exact reuse."""
    if len(ids) != 3 or not all(0 < slot < 1024 for slot in ids) or ids[0] == ids[1]:
        raise ValueError(f"invalid churn slots: {ids}")
    shot, cloud, released = ids
    return shot - released, cloud - released


def compare_target(og, native, velocity_tol, position_tol=.01):
    error = math.dist(og[2:5], native[2:5])
    delayed = len(og) == len(native) and len(og) in (7, 11)
    timing = delayed and (abs(og[-2]-native[-2]) > 1e-5 or abs(og[-1]-native[-1]) > 1e-6)
    moving = min(len(og), len(native)) >= 9
    position = math.dist(og[5:8], native[5:8]) if moving else 0.
    return dict(original=og, native=native, velocity_error=error, position_error=position,
                failed=len(og) != len(native) or timing or og[1] != native[1] or position > position_tol
                or (moving and og[8] != native[8])
                or (len(og) == 10 and og[-1] != native[-1])
                or abs(og[0]-native[0]) > (.001 if delayed else 0) or error > velocity_tol)


def bot_inputs(path):
    """Keep spawn, command inputs and AI brake counts. Exclude movement outcomes."""
    rows = [line.split() for line in path.read_text().splitlines()]
    if any(len(r) != 24 for r in rows):
        raise ValueError(f"{path}: malformed movement trace")
    shooter, target = [r for r in rows if r[1] == "1"]
    if shooter[0] == target[0]:
        raise ValueError("missing distinct bot spawns")
    inputs = [" ".join(target[10:13])]
    for r in rows:
        if r[0] == target[0] and r[1] == "0":
            inputs.append(" ".join([r[2], *r[5:9], r[23]]))
    return "\n".join(inputs) + "\n"


def cloud_schedule(samples, actual, impact):
    """Check every think even after an actor state has diverged."""
    expected = [samples[i][-2:] for i in range(impact + 1, len(samples))]
    predicted = [actual[i][-2:] for i in range(impact + 1, len(actual))]
    failed = len(expected) != len(predicted) or any(
        abs(t - u) > 1e-5 or abs(dt - du) > 1e-6
        for (t, dt), (u, du) in zip(expected, predicted))
    return dict(samples=[len(expected), len(predicted)], failed=failed)


def compare(original, native, pos_tol, vel_tol):
    first = None
    max_pos = max_vel = 0.0
    for a, b in zip(original, native):
        dp, dv = math.dist(a.pos, b.pos), math.dist(a.vel, b.vel)
        max_pos, max_vel = max(max_pos, dp), max(max_vel, dv)
        if first is None and (a.event != b.event or a.tick != b.tick or abs(a.dt-b.dt) > 1e-6
                              or dp > pos_tol or dv > vel_tol):
            first = (a, b)
    if first is None and len(original) != len(native):
        i = min(len(original), len(native))
        first = (next(iter(original[i:]), None), next(iter(native[i:]), None))
    def contacts(track):
        elapsed = 0.
        events = []
        for sample in track:
            elapsed += sample.dt
            if sample.event in ("bounce", "explode"):
                events.append(dict(tick=sample.tick, seconds=elapsed, event=sample.event,
                                   position=sample.pos, velocity=sample.vel))
        return events
    return dict(first=first, max_position=max_pos, max_velocity=max_vel,
                contacts=dict(original=contacts(original), native=contacts(native)),
                launch_position_error=math.dist(original[0].pos, native[0].pos),
                launch_velocity_error=math.dist(original[0].vel, native[0].vel),
                samples=[len(original), len(native)])


def validate_duration(tracks, dt, seconds):
    for key, track in tracks.items():
        if any(not 0 < s.dt <= dt+1e-6 for s in track[1:]):
            raise ValueError(f"{key}: simulation step differs from requested {dt}")
        if track[-1].event != "explode" and sum(s.dt for s in track) < seconds-1e-5:
            raise ValueError(f"{key}: incomplete trace ending at {track[-1]}")


def within_window(tracks, dt, seconds):
    """OG runs to removal so subsequent launch times are stable across windows."""
    horizon = math.ceil(seconds/dt - 1e-7)*dt
    for track in tracks.values():
        elapsed = 0.
        for i, sample in enumerate(track):
            elapsed += sample.dt
            if elapsed >= horizon - 1e-9:
                del track[i+1:]
                break


def capture(stage, dest, args, dt):
    if args.churn and not args.continuous:
        # Isolate world effects, trigger state and allocator history.
        parts = []
        for line in args.scenarios.read_text().splitlines():
            if not line.strip():
                continue
            trial = stage / "trial.txt"
            trial.write_text(line + "\n")
            part = dest.with_suffix(f".trial-{len(parts)+1}.csv")
            capture_server(stage, part, argparse.Namespace(**{**vars(args), "scenarios": trial}), dt)
            if part.with_suffix(".slots.txt").exists():
                raise ValueError("unexpected allocator snapshot during churn")
            parts.append(part)
        for suffix in (".csv", ".hits.csv"):
            dest.with_suffix(suffix).write_bytes(b"".join(p.with_suffix(suffix).read_bytes() for p in parts))
        return
    capture_server(stage, dest, args, dt)


def capture_server(stage, dest, args, dt):
    folder = stage / "Bin"
    cases = scenarios(args.scenarios)
    follow_frames = sum(int(v[12]) for _, v in cases.values() if len(v) >= 13)
    shutil.copyfile(args.scenarios, folder / "scenarios.txt")
    trace = folder / "og.csv"
    trace.unlink(missing_ok=True)
    hits = folder / "hits.csv"
    hits.unlink(missing_ok=True)
    slots = folder / "slots.txt"
    slots.unlink(missing_ok=True)
    env = {k: v for k, v in os.environ.items()
           if k not in ("DISPLAY", "WAYLAND_DISPLAY") and not k.startswith("SHINE_")}
    env.update(WINEPREFIX=str(stage / "wineprefix"), WINEDLLOVERRIDES="mscoree,mshtml=",
               WINEDEBUG="-all", SHINE_DETERMINISTIC_RNG="const:16383", SHINE_BOT_CONTROL_LOG="1",
               SHINE_FIXED_DT=str(dt), SHINE_MAX_FRAMES=str(int(5 + (2 + 65*len(cases)) / dt) + follow_frames),
               SHINE_STARTUP_CMDS=f"sv_GameType DM; lev {args.map} Deathmatch",
               SHINE_PROJECTILE_SCENARIO="scenarios.txt", SHINE_PROJECTILE_TRACE_OG="og.csv")
    if args.churn:
        env["SHINE_PROJECTILE_CHURN"] = "1"
    with dest.with_suffix(".log").open("w") as log:
        try:
            subprocess.run(["wine", "Shine.exe", "-dedicated"], cwd=folder, env=env,
                           stdout=log, stderr=subprocess.STDOUT, timeout=90, check=True)
        except subprocess.SubprocessError:
            if trace.exists():
                shutil.copyfile(trace, dest.with_suffix(".partial.csv"))
            raise
    shutil.copyfile(trace, dest)
    if (folder / "bot-moves.txt").exists():
        shutil.move(folder / "bot-moves.txt", dest.with_suffix(".bot-moves.txt"))
    if (folder / "controls.txt").exists():
        shutil.move(folder / "controls.txt", dest.with_suffix(".controls.txt"))
    if args.continuous:
        shutil.move(folder / "events.txt", dest.with_suffix(".events.txt"))
    if slots.exists():
        shutil.copyfile(slots, dest.with_suffix(".slots.txt"))
    if hits.is_file():
        shutil.copyfile(hits, dest.with_suffix(".hits.csv"))


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def plot(path, original, native):
    """Overlay projections and component errors without a plotting dependency."""
    svg = ['<svg xmlns="http://www.w3.org/2000/svg" width="900" height="680">',
           '<rect width="100%" height="100%" fill="white"/>',
           '<text x="20" y="24" fill="#12558b">Original (solid)</text>',
           '<text x="180" y="24" fill="#c74a19">Native (dashed); dots = events</text>']
    errors = [(a.tick, math.dist(a.pos, b.pos), math.dist(a.vel, b.vel))
              for a, b in zip(original, native)]
    for i, label in enumerate(("X / Y", "X / Z", "Tick / position error", "Tick / velocity error")):
        x, y = 30 + 440*(i % 2), 80 + 315*(i // 2)
        if i < 2:
            lines = [[(s.pos[0], s.pos[i+1], s.event != "move") for s in track]
                     for track in (original, native)]
        else:
            lines = [[(e[0], e[i-1], False) for e in errors]]
        xs, ys, _ = zip(*(point for line in lines for point in line))
        sx, sy = 380/(max(xs)-min(xs) or 1), 240/(max(ys)-min(ys) or 1)
        if i < 2:
            sx = sy = min(sx, sy)
        svg.append(f'<text x="{x}" y="{y-12}">{label} [{min(xs):.5g}, {max(xs):.5g}]'
                   f' / [{min(ys):.5g}, {max(ys):.5g}]</text>')
        svg.append(f'<rect x="{x}" y="{y}" width="380" height="240" fill="#edf1f5"/>')
        for line, color, dash in zip(lines, ("#12558b", "#c74a19"), ("none", "5 3")):
            points = []
            for u, v, mark in line:
                a, b = x+(u-min(xs))*sx, y+240-(v-min(ys))*sy
                points.append(f"{a:.2f},{b:.2f}")
                if mark:
                    svg.append(f'<circle cx="{a}" cy="{b}" r="3" fill="{color}"/>')
            svg.append(f'<polyline points="{" ".join(points)}" fill="none" stroke="{color}"'
                       f' stroke-width="2" stroke-dasharray="{dash}"/>')
    path.write_text("\n".join(svg + ["</svg>"]))


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--map", default="enter")
    p.add_argument("--scenarios", type=Path, default=ROOT / "tests/projectiles/enter.txt")
    p.add_argument("--rates", default="20,60,120")
    p.add_argument("--seconds", type=float, default=4.)
    p.add_argument("--repeat", type=int, default=2)
    p.add_argument("--position", type=float, default=.01)
    p.add_argument("--velocity", type=float, default=.01)
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--plots", action="store_true")
    p.add_argument("--churn", action="store_true", help="Run the three independent Sonic entity reuse trials")
    p.add_argument("--continuous", action="store_true", help="Keep the same server across churn trials")
    p.add_argument("--bot-inputs", action="store_true", help="Diagnostic replay of target commands instead of autonomous decisions")
    p.add_argument("--legacy-og-bugs", action="store_true", help="Enable SHINE_AI_LEGACY_OG_BUGS=1 during native projectile bot trace")
    p.add_argument("--reference", type=Path, help="Reuse a previous capture without Wine")
    p.add_argument("--data", type=Path, default=AI["DEFAULT_DATA_DIR"])
    p.add_argument("--native", type=Path, default=AI["DEFAULT_SHINE_NATIVE"])
    p.add_argument("--exe", type=Path, default=AI["DEFAULT_SHINE_EXE"])
    args = p.parse_args()
    if args.continuous and not args.churn:
        p.error("--continuous requires --churn")
    rates = list(map(int, args.rates.split(",")))
    if (not re.fullmatch(r"[a-zA-Z0-9_-]+", args.map) or not 0 < args.seconds <= 60
            or not all(10 <= hz <= 500 for hz in rates) or args.repeat < 1
            or not all(0 <= t < math.inf for t in (args.position, args.velocity))):
        p.error("invalid map, duration, rate, repeat count or tolerance")
    cases = scenarios(args.scenarios)
    targets = {k for k, (_, v) in cases.items() if len(v) >= 8}
    moving = {k: (500., v[11], *v[8:11], *v[5:8], 1.) for k, (_, v) in cases.items() if len(v) >= 12}
    steps = {k: int(v[12]) for k, (_, v) in cases.items() if len(v) >= 13}
    triggers = {k for k, (_, v) in cases.items() if len(v) == 14 and v[13] in (3, 5)}
    autonomous = {k for k, (_, v) in cases.items() if len(v) == 14 and v[13] in (4, 5)}
    for k in triggers & autonomous:
        moving[k] = (30., *moving[k][1:])
    if autonomous and (len(cases) != 1 or args.churn):
        p.error("production bot trials require a fresh single-shot server")
    if args.bot_inputs and not autonomous - triggers:
        p.error("--bot-inputs requires a surviving production bot")
    data = args.data.resolve()
    level = next(f for f in (data / "Maps").iterdir() if f.name.lower() == args.map.lower()+".slv")
    identity = dict(engine=ENGINE, map=digest(level), scenarios=digest(args.scenarios),
                    seconds=args.seconds)
    if args.churn:
        if list(cases) != [1, 2, 3] or any(kind != "sonic" or len(v) != 8 for kind, v in cases.values()):
            p.error("--churn requires three Sonic target shots numbered 1, 2, 3")
        identity["churn"] = 1
        if args.continuous:
            identity["continuous"] = True
    if any(len(values) != 6 for _, values in cases.values()):
        identity["rules"] = digest(data / "Scripts/DMRules.scr")
    if args.reference:
        if json.loads((args.reference / "identity.json").read_text()) != identity:
            p.error("reference input mismatch")
    elif digest(AI["DEFAULT_BASELINE_BIN_DIR"] / "ShineEng.dll") != ENGINE:
        p.error("unexpected ShineEng.dll")
    out = args.out.resolve()
    out.mkdir(parents=True)
    (out / "identity.json").write_text(json.dumps(identity, indent=2))
    metadata = dict(native_sha256=digest(args.native), rates=rates, map_name=args.map, bot_inputs=args.bot_inputs,
                    position_tolerance=args.position, velocity_tolerance=args.velocity,
                    reference=str(args.reference) if args.reference else None,
                    original_runs=0 if args.reference else args.repeat,
                    launcher_sha256=None if args.reference else digest(args.exe))
    (out / "run.json").write_text(json.dumps(metadata, indent=2))
    shutil.copyfile(args.scenarios, out / "scenarios.txt")
    results = {}
    with tempfile.TemporaryDirectory(dir=out) as tmp:
        stage = Path(tmp)
        if not args.reference:
            AI["stage_og_dir"](stage, args.exe, data)
        for hz in rates:
            dt = 1 / hz
            og = out / f"og-{hz}.csv"
            if args.reference:
                source = args.reference / og.name
                if targets:
                    shutil.copyfile(source.with_suffix(".hits.csv"), og.with_suffix(".hits.csv"))
                    if args.bot_inputs:
                        shutil.copyfile(source.with_suffix(".bot-moves.txt"), og.with_suffix(".bot-moves.txt"))
                    if args.continuous:
                        shutil.copyfile(source.with_suffix(".events.txt"), og.with_suffix(".events.txt"))
                    if not args.churn and source.with_suffix(".slots.txt").exists():
                        shutil.copyfile(source.with_suffix(".slots.txt"), og.with_suffix(".slots.txt"))
                if source.is_file():
                    shutil.copyfile(source, og)
                else:
                    with gzip.open(str(source)+".gz", "rb") as stream, og.open("wb") as target:
                        shutil.copyfileobj(stream, target)
            else:
                capture(stage, og, args, dt)
                for n in range(1, args.repeat):
                    other = out / f"og-{hz}-{n}.csv"
                    capture(stage, other, args, dt)
                    if autonomous and digest(og.with_suffix(".bot-moves.txt")) != digest(other.with_suffix(".bot-moves.txt")):
                        raise ValueError(f"OG bot commands differ at {hz} Hz")
                    if args.continuous and digest(og.with_suffix(".events.txt")) != digest(other.with_suffix(".events.txt")):
                        raise ValueError(f"OG actor callbacks differ at {hz} Hz")
                    if og.with_suffix(".slots.txt").exists() and digest(og.with_suffix(".slots.txt")) != digest(other.with_suffix(".slots.txt")):
                        raise ValueError(f"OG pre-launch allocator states differ at {hz} Hz")
                    if digest(og) != digest(other):
                        raise ValueError(f"OG runs differ at {hz} Hz")
                    if targets and digest(og.with_suffix(".hits.csv")) != digest(other.with_suffix(".hits.csv")):
                        raise ValueError(f"OG target states differ at {hz} Hz")
            starts = {}
            original = read_trace(og, cases, starts)
            within_window(original, dt, args.seconds)
            validate_duration(original, dt, args.seconds)
            observed = {}
            if targets:
                delayed = {k for k in targets if cases[k][0] == "sonic"}
                expected_hits = target_states(og.with_suffix(".hits.csv"), targets, original, delayed, observed, moving, steps, args.churn, triggers)
            clock = out / f"launch-{hz}.txt"
            clock.write_text("".join(f"{key} {starts[key]}\n" for key in cases))
            if args.bot_inputs:
                clock.with_suffix(".commands").write_text(bot_inputs(og.with_suffix(".bot-moves.txt")))
            if args.continuous:
                shutil.copyfile(og.with_suffix(".events.txt"), clock.with_suffix(".events.txt"))
            if args.churn or autonomous:
                if og.with_suffix(".slots.txt").exists():
                    raise ValueError("unexpected allocator snapshot")
            elif targets and delayed:
                snapshot = og.with_suffix(".slots.txt")
                keys = [int(line.split()[0]) for line in snapshot.read_text().splitlines()]
                if sorted(keys) != sorted(delayed):
                    raise ValueError(f"{snapshot}: expected one allocator state per Sonic target")
                shutil.copyfile(snapshot, clock.with_suffix(".slots.txt"))
            native = out / f"native-{hz}.csv"
            native_env = os.environ.copy()
            native_env["SHINE_AI_DETERMINISTIC"] = os.environ.get("SHINE_AI_DETERMINISTIC", "const:16383")
            if args.legacy_og_bugs:
                native_env["SHINE_AI_LEGACY_OG_BUGS"] = "1"
            subprocess.run([args.native.resolve(), "--projectile-trace", out / "scenarios.txt",
                            native, stage / "Data" if not args.reference else data, args.map, str(dt),
                            str(args.seconds), clock, *(["--bot-inputs"] if args.bot_inputs else
                            ["--continuous" if args.continuous else "--churn"] if args.churn else [])], cwd=out, env=native_env, check=True, timeout=90)
            actual = read_trace(native, cases)
            validate_duration(actual, dt, args.seconds)
            if targets:
                actual_hits = target_states(native.with_suffix(".hits.csv"), targets, actual, delayed, moving=moving, steps=steps, triggers=triggers)
                allocated = {}
                for line in native.with_suffix(".slots.txt").read_text().splitlines():
                    key, shot, cloud, *released = map(int, line.split())
                    if key in allocated or key not in delayed:
                        raise ValueError(f"unexpected native allocation for {key}")
                    allocated[key] = (shot, cloud, *released)
            for key, (kind, _) in cases.items():
                name = f"{hz}Hz/{key}/{kind}"
                result = compare(original[key], actual[key], args.position, args.velocity)
                if key in targets:
                    a, b = expected_hits[key], actual_hits[key]
                    result["target"] = compare_target(a[len(a)-1], b[len(b)-1], args.velocity, args.position)
                    result["target"]["samples"] = [len(a), len(b)]
                    result["target"]["failed"] |= len(a) != len(b)
                    if key in delayed:
                        result["cloud_schedule"] = cloud_schedule(a, b, original[key][-1].tick)
                        result["target"]["failed"] |= result["cloud_schedule"]["failed"]
                        shot, cloud = observed[key][:2]
                        result["slots"] = dict(original=observed[key], native=allocated.get(key),
                                               deferred=cloud < shot)
                        if args.churn:
                            # The static map occupies different absolute indices.
                            expected = churn_offsets(observed[key])
                            predicted = churn_offsets(allocated.get(key, ()))
                            result["slots"].update(original_offsets=expected, native_offsets=predicted)
                            result["target"]["failed"] |= expected != predicted
                        elif key in autonomous:
                            predicted = allocated[key]
                            mismatch = cloud - shot != predicted[1] - predicted[0]
                            result["slots"]["failed"] = mismatch
                            result["target"]["failed"] |= mismatch
                        else:
                            result["target"]["failed"] |= observed[key] != allocated.get(key)
                    for tick in range(min(len(a), len(b))):
                        state = compare_target(expected_hits[key][tick], actual_hits[key][tick], args.velocity, args.position)
                        if state["failed"]:
                            result["target"]["first_difference"] = dict(tick=tick, **state)
                            result["target"]["failed"] = True
                            break
                result["failed"] = bool(result["first"]) or result.get("target", {}).get("failed", False)
                results[name] = result
                if args.plots:
                    plot(out / f"{hz}-{key}.svg", original[key], actual[key])
                print(name, "FAIL" if result["failed"] else "PASS",
                      "max Δpos=%.6g Δvel=%.6g" % (result["max_position"], result["max_velocity"]),
                      result["first"] or "", result.get("target", ""))
            (out / "report.json").write_text(json.dumps(results, indent=2))
    failures = sum(r["failed"] for r in results.values())
    if "rules" in identity:
        print("Launch mismatches:", sum(r["launch_position_error"] > args.position or
              r["launch_velocity_error"] > args.velocity for r in results.values()))
    if targets:
        print("Target mismatches:", sum(r.get("target", {}).get("failed", False)
              for r in results.values()))
    print(f"{len(results)} comparisons, {failures} failures")
    return int(bool(failures))


if __name__ == "__main__":
    raise SystemExit(main())
