"""Compare original and native SDM playback in an isolated Wine/Xvfb stage."""
import argparse
from contextlib import contextmanager
from functools import cache
import hashlib
import json
import math
import os
from pathlib import Path
import re
import shutil
import socket
import struct
import subprocess
import sys
import tempfile

from PIL import Image, ImageChops, ImageStat
from demo_presets import PRESETS, settings

ROOT = Path(__file__).resolve().parents[1]
GAME = ROOT.parent / "NMG/HTT"
TARGET = "i686-pc-windows-gnu"


OVERLAY_FILES = {
    ("Maps", "EffectLab.slv"),
    ("Textures", "labid.stx"),
    ("Effectors", "LabSprays.ses"),
}


def link_data_tree(source, dest):
    """Mirror GAME/Data using symlinks while keeping overlay files safely isolated."""
    dest.mkdir(parents=True, exist_ok=True)
    for entry in source.iterdir():
        if entry.name in ("Demos", "Cache", "Save"):
            continue
        target = dest / entry.name
        if entry.is_dir() and entry.name in ("Maps", "Textures", "Effectors"):
            target.mkdir(exist_ok=True)
            for child in entry.iterdir():
                if (entry.name, child.name) in OVERLAY_FILES:
                    continue
                (target / child.name).symlink_to(child.resolve())
        else:
            target.symlink_to(entry.resolve())
    for sub in ("Demos", "Cache", "Save"):
        (dest / sub).mkdir(exist_ok=True)


WRITABLE_BIN_FILES = {"shine.ini", "shineeng.dll", "rendogl.dll", "shine.exe",
                       "shinelog.txt", "og-trace.txt", "shine-rust.log"}


def link_or_copy(source, dest):
    """Hardlink when on the same filesystem, otherwise copy."""
    source, dest = Path(source), Path(dest)
    dest.unlink(missing_ok=True)
    try:
        os.link(source, dest)
    except OSError:
        shutil.copyfile(source, dest)


def link_bin_tree(source, dest):
    """Mirror GAME/Bin with symlinks, skipping files overwritten or written per stage."""
    dest.mkdir(parents=True, exist_ok=True)
    for entry in source.iterdir():
        if entry.name.lower() in WRITABLE_BIN_FILES:
            continue
        (dest / entry.name).symlink_to(entry.resolve())


def stage_files(stage, demo, width, height, launcher, coronas=1, preset=None, *, symlink_data=True):
    dest = stage / "Bin"
    if symlink_data:
        link_bin_tree(GAME / "Bin", dest)
        shutil.copyfile(GAME / "Bin/Shine.ini", dest / "Shine.ini")
    else:
        shutil.copytree(GAME / "Bin", dest)
    for dll in ("ShineEng.dll", "RendOGL.dll"):
        link_or_copy(ROOT.parent / "Bin" / dll, dest / dll)
    link_or_copy(launcher, dest / "Shine.exe")
    ini = dest / "Shine.ini"
    text = ini.read_bytes().decode("latin1")
    options = dict(width=width, height=height, fullscreen=0, colordepth=32,
                           Intro_played=1, WelcomeWin=0, drawfps=0, NoSound=1, gamma="1.0",
                           Coronas=coronas, CoronaFade=8, smoketrail=1, BrassTrail=1)
    toml_sections = []
    if preset:
        native_options, ini_options = settings(preset)
        options.update(ini_options)
        toml_sections.append("[advanced_graphics]\n" + "".join(
            f"{k} = {json.dumps(v)}\n" for k, v in native_options.items()))
    toml_sections.append("[game_options]\nsmoke_trails = true\n")
    config = stage / "local/ShineNative/Shine.toml"
    config.parent.mkdir(parents=True, exist_ok=True)
    config.write_text("\n".join(toml_sections))
    for key, value in options.items():
        text, count = re.subn(rf"(?im)^({key}[ \t]*=[ \t]*)[^\r\n]*", rf"\g<1>{value}", text)
        if not count:
            raise ValueError(f"Missing Shine.ini key {key}")
    ini.write_bytes(text.encode("latin1"))
    if symlink_data:
        link_data_tree(GAME / "Data", stage / "Data")
    else:
        shutil.copytree(GAME / "Data", stage / "Data", ignore=shutil.ignore_patterns("Demos", "Cache", "Save"))
        for sub in ("Demos", "Cache", "Save"):
            (stage / "Data" / sub).mkdir(exist_ok=True)
    shutil.copyfile(demo, stage / "Data/Demos/compare.sdm")


@cache
def xvfb_options():
    # Arch's -a path sleeps three seconds per launch. --auto-display
    # waits for Xvfb's -displayfd readiness signal before the optional delay.
    help_text = subprocess.run(["xvfb-run", "--help"], stdout=subprocess.PIPE,
                               stderr=subprocess.STDOUT).stdout
    if b"--auto-display" in help_text and b"--wait" in help_text:
        return ["--auto-display", "--wait=0"]
    return ["-a"]


def reserve_udp_ports(count):
    """Reserve `count` distinct ephemeral UDP ports for parallel OG Wine workers."""
    sockets = []
    ports = []
    try:
        for _ in range(count):
            sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
            sock.bind(("0.0.0.0", 0))
            sockets.append(sock)
            ports.append(sock.getsockname()[1])
    finally:
        for sock in sockets:
            sock.close()
    return ports


@contextmanager
def persistent_xvfb(width, height):
    """Run one Xvfb display for a worker instead of invoking xvfb-run per command."""
    screen = f"{max(1920, width + 256)}x{max(1080, height + 256)}x24"
    rfd, wfd = os.pipe()
    proc = None
    try:
        proc = subprocess.Popen(
            ["Xvfb", "-displayfd", str(wfd), "-screen", "0", screen, "-nolisten", "tcp"],
            pass_fds=(wfd,), stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
        )
        os.close(wfd)
        wfd = -1
        data = b""
        while not data.endswith(b"\n"):
            chunk = os.read(rfd, 64)
            if not chunk:
                raise RuntimeError("Xvfb exited before reporting a display number")
            data += chunk
        display = f":{data.decode().strip()}"
        yield display
    finally:
        if wfd != -1:
            os.close(wfd)
        os.close(rfd)
        if proc is not None and proc.poll() is None:
            proc.terminate()
            try:
                proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait(timeout=5)


def run_env(stage, **settings):
    env = {k: v for k, v in os.environ.items() if not k.startswith("SHINE_") and k != "WAYLAND_DISPLAY"}
    env.update(HOME=str(stage), XDG_CONFIG_HOME=str(stage / "config"), XDG_DATA_HOME=str(stage / "local"),
               XDG_CACHE_HOME=str(stage / "cache"), LIBGL_ALWAYS_SOFTWARE="1", SDL_VIDEO_DRIVER="x11",
               SDL_AUDIO_DRIVER="dummy", WINEPREFIX=str(stage / "prefix"), WINEDEBUG="-all",
               WINEDLLOVERRIDES="mscoree,mshtml=", **settings)
    return env


def kill_wineserver(stage):
    subprocess.run(["wineserver", "-k"], env=run_env(stage), timeout=10,
                   stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def run(stage, args, command, cwd, *, log=None, display=None, keep_wineserver=False, **settings):
    env = run_env(stage, **settings)
    try:
        if display:
            env["DISPLAY"] = display
            subprocess.run(["timeout", "-k", "5", str(args.timeout), *command],
                           env=env, cwd=cwd, check=True, stdout=log, stderr=subprocess.STDOUT if log else None)
        else:
            screen = f"-screen 0 {max(1920,args.width+256)}x{max(1080,args.height+256)}x24 -nolisten tcp"
            subprocess.run(["xvfb-run", *xvfb_options(), "-s", screen, "timeout", "-k", "5", str(args.timeout), *command],
                           env=env, cwd=cwd, check=True, stdout=log, stderr=subprocess.STDOUT if log else None)
    finally:
        if command[0] == "wine" and not keep_wineserver:
            kill_wineserver(stage)


def original(stage, args):
    folder = stage / "Bin"
    trace = folder / "og-trace.txt"
    trace.unlink(missing_ok=True)
    log = folder / "shine-rust.log"
    log.unlink(missing_ok=True)
    try:
        run(stage, args, ["wine", "Shine.exe"], folder, SHINE_STARTUP_CMDS="timedemo compare",
            SHINE_DETERMINISTIC_RNG="lcg:1", SHINE_RENDERER_RNG="1",
            SHINE_TRACE_DEMO_RNG=os.environ.get("SHINE_TRACE_DEMO_RNG", "0"),
            SHINE_FIXED_DT="0.05", SHINE_MAX_FRAMES=str(max(args.frames)+300),
            SHINE_CAPTURE_DEMO_FRAMES=",".join(map(str, args.frames)))
        messages = log.read_text(errors="replace")
        if os.environ.get("SHINE_TRACE_DEMO_RNG") == "1":
            for line in messages.splitlines():
                if "demo RNG frame=" in line:
                    print(line, file=sys.stderr)
        if "deterministic RNG installed: mode=lcg:1 " not in messages or "RendOGL deterministic RNG installed" not in messages:
            raise RuntimeError("Missing deterministic engine or renderer RNG; rebuild Shine.exe")
        for n in args.frames:
            if not (folder / f"og-{n}.rgba").exists():
                raise RuntimeError(f"OG did not present requested frame {n}")
        rows = [og_metadata(line, (args.width, args.height)) for line in trace.read_text().splitlines()]
        if len(rows) != max(args.frames)+1:
            raise RuntimeError("Incomplete original trace")
        return rows
    except Exception:
        if log.exists():
            print(log.read_text(errors="replace")[-2000:])
        raise


def og_metadata(line, size):
    values = list(map(float, line.split()))
    if len(values) != 17 or not all(map(math.isfinite, values)) or tuple(values[:2]) != size:
        raise ValueError(f"Bad OG viewport or metadata: {values}, requested {size}")
    w, h, count, time, sequence, snap, x, y, z, fx, fy, fz, ux, uy, uz, px, py = values
    if (abs(math.hypot(fx, fy, fz) - 1) > .001 or abs(math.hypot(ux, uy, uz) - 1) > .001
            or abs(fx*ux + fy*uy + fz*uz) > .001 or px <= 0 or py <= 0):
        raise ValueError(f"Missing OG world view: {values}")
    yaw = math.atan2(-fx, fy)
    # Both the SDM and native camera use positive pitch looking down.
    pitch = math.atan2(-fz, math.hypot(fx, fy))
    roll = math.atan2(ux*math.cos(yaw) + uy*math.sin(yaw), uz / math.cos(pitch))
    camera = [x, y, z, *map(math.degrees, (yaw, pitch, roll, 2*math.atan(1/py)))]
    # Restore the DLL float before comparing with native's f64 presentation time.
    time, = struct.unpack("f", struct.pack("f", time))
    return dict(counter=int(count), time=time, staged_sequence=int(sequence), snapshot_time=snap,
                camera=camera, projection_xy=[px, py], forward=[fx, fy, fz], up=[ux, uy, uz])


def image(path, size):
    if path.stat().st_size != math.prod(size)*4:
        raise ValueError(f"Wrong framebuffer size: {path}")
    rgb = Image.frombytes("RGBA", size, path.read_bytes(), "raw", "RGBA", 0, -1).convert("RGB")
    if all(lo == hi for lo, hi in rgb.getextrema()):
        raise ValueError(f"Blank framebuffer: {path}")
    path.unlink()
    return rgb


def compare(a, b, path):
    diff = ImageChops.difference(a, b)
    diff.save(path)
    r, g, blue = diff.split()
    peak = ImageChops.lighter(ImageChops.lighter(r, g), blue)
    return dict(changed_pixels=math.prod(a.size)-peak.histogram()[0], max_delta=peak.getextrema()[1],
                mean_absolute_error=sum(ImageStat.Stat(diff).mean)/3)


def native(stage, args, binary, cameras):
    lines = []
    for n in range(max(args.frames)+1):
        if cameras:
            px, py = cameras[n]["projection_xy"]
            pitch, _, fov = cameras[n]["camera"][4:]
            if abs(py/px - args.width/args.height) > .001 or abs(pitch) > 89 or not 50 <= fov <= 120:
                raise ValueError(f"Native cannot reproduce original projection at frame {n}; try --mode playback")
        values = [cameras[n]["time"], *cameras[n]["camera"]] if cameras else ["-"]
        lines.append(" ".join(map(str, [int(n in args.frames), *values])))
    (stage / "capture.txt").write_text("\n".join(lines))
    run(stage, args, [binary, "--exact", "frontend::sdl3_window::demo_capture::capture_timedemo",
                      "--ignored", "--nocapture"], stage, SHINE_GL_BACKEND=args.backend,
        SHINE_LEGACY="1",
        SHINE_CAPTURE_WIDTH=str(args.width), SHINE_CAPTURE_HEIGHT=str(args.height),
        SHINE_CAPTURE_CORONAS=str(args.coronas))


def artifact(*command):
    result = subprocess.run(["cargo", *command, "--message-format=json"],
                            cwd=ROOT, text=True, stdout=subprocess.PIPE)
    messages = [json.loads(line) for line in result.stdout.splitlines()]
    if result.returncode:
        for item in messages:
            if item.get("message", {}).get("level") == "error":
                print(item["message"]["rendered"], file=sys.stderr)
        result.check_returncode()
    binary, = [v["executable"] for v in messages if v.get("executable")]
    return Path(binary)


def delta(a, b):
    return dict(time_seconds=b["time"]-a["time"], snapshot_seconds=b["snapshot_time"]-a["snapshot_time"],
                position_distance=math.dist(a["camera"][:3], b["camera"][:3]),
                angles_degrees=[(y-x+180) % 360-180 for x, y in zip(a["camera"][3:6], b["camera"][3:6])],
                vertical_fov_degrees=b["camera"][6]-a["camera"][6])


def report(args, records):
    pages = ["<!doctype html><meta charset=utf-8><title>SDM comparison</title>",
             "<style>body{background:#181b20;color:white;font:16px sans-serif}img{width:32%}</style>",
             "<h1>SDM comparison</h1><p>Left: original. Center: comparison. Right: absolute RGB difference.</p>"]
    for n, entry in records.items():
        base = f"frame-{n:06d}"
        folder = args.out / base
        (folder / "metadata.json").write_text(json.dumps(entry, indent=2, allow_nan=False))
        pages.append(f'<h2><a href="{base}/metadata.json">Frame {n}</a></h2>')
        for mode, data in entry.items():
            if mode == "original":
                continue
            metrics, change = data["pixels"], data["delta"]
            msg = (f'{mode}: {metrics["changed_pixels"]} changed pixels, '
                   f'MAE {metrics["mean_absolute_error"]:.3f}, time Δ {change["time_seconds"]*1000:.3f} ms, '
                   f'snapshot Δ {change["snapshot_seconds"]*1000:.3f} ms, '
                   f'eye Δ {change["position_distance"]:.3f}, FOV Δ {change["vertical_fov_degrees"]:.3f}°')
            print(n, msg)
            pages.append(f"<p>{msg}</p>")
            for name in ("original", mode, mode+"-diff"):
                path = f"{base}/{name}.png"
                pages.append(f'<a href="{path}"><img src="{path}" alt="{name}"></a>')
    (args.out / "report.html").write_text("\n".join(pages), encoding="utf-8")
    preset = args.preset
    (args.out / "report.json").write_text(json.dumps(dict(
        demo=args.demo, sha256=args.digest, backend=args.backend, width=args.width, height=args.height,
        original_rng="lcg:1", coronas=args.coronas, smoke_trails=True, preset=preset,
        settings=settings(preset)[0] if preset else {},
        frames=records), indent=2, allow_nan=False))
    print(args.out / "report.html")
    for mode in ("playback", "render"):
        for n, record in records.items():
            if mode not in record:
                continue
            if args.max_mae is not None and record[mode]["pixels"]["mean_absolute_error"] > args.max_mae:
                raise SystemExit(f"{mode} frame {n}: RGB error exceeds --max-mae")
            if args.max_time_ms is not None and abs(record[mode]["delta"]["time_seconds"])*1000 > args.max_time_ms:
                raise SystemExit(f"{mode} frame {n}: clock difference exceeds --max-time-ms")
            if args.max_snapshot_ms is not None and abs(record[mode]["delta"]["snapshot_seconds"])*1000 > args.max_snapshot_ms:
                raise SystemExit(f"{mode} frame {n}: snapshot difference exceeds --max-snapshot-ms")


def execute(stage, args, binary):
    size = args.width, args.height
    records = {n: {} for n in args.frames}
    for n in records:
        (args.out / f"frame-{n:06d}").mkdir()
    ini = stage / "Bin/Shine.ini"
    initial_ini = ini.read_bytes()
    modes = ["original"] + (["repeat"] if args.repeat else [])
    modes += ["playback", "render"] if args.mode == "both" else [args.mode]
    for mode in modes:
        print(f"Capturing {mode} through frame {max(args.frames)}", flush=True)
        og = mode in ("original", "repeat")
        if og:
            ini.write_bytes(initial_ini)
            rows = original(stage, args)
            if mode == "original":
                reference = rows
            (args.out / f"{mode}-trace.json").write_text(json.dumps(rows, indent=2))
        else:
            native(stage, args, binary, reference if mode == "render" else None)
        for n, record in records.items():
            dest = args.out / f"frame-{n:06d}"
            if og:
                meta = rows[n]
                rgb = image(stage / f"Bin/og-{n}.rgba", size)
            else:
                time, seq, snap, *camera = map(float, (stage / f"native-{n}.txt").read_text().split())
                meta = dict(time=time, sequence=int(seq), snapshot_time=snap, camera=camera)
                rgb = image(stage / f"native-{n}.rgba", size)
            rgb.save(dest / f"{mode}.png")
            if mode == "original":
                record[mode] = meta
                continue
            with Image.open(dest / "original.png") as original_rgb:
                pixels = compare(original_rgb, rgb, dest / f"{mode}-diff.png")
                pair = Image.new("RGB", (2*args.width, args.height))
                pair.paste(original_rgb)
                pair.paste(rgb, (args.width, 0))
                pair.save(dest / f"{mode}-side-by-side.png")
            record[mode] = dict(metadata=meta, delta=delta(record["original"], meta), pixels=pixels)
    report(args, records)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--demo", default="enter-sp-2bots")
    parser.add_argument("--frames", default="0,30,50")
    parser.add_argument("--width", type=int, default=800)
    parser.add_argument("--height", type=int, default=600)
    parser.add_argument("--timeout", type=int, default=300)
    parser.add_argument("--mode", choices=["both", "render", "playback"], default="both")
    parser.add_argument("--backend", choices=["legacy", "modern"], default="legacy")
    parser.add_argument("--repeat", action="store_true", help="also measure OG vs OG")
    graphics = parser.add_mutually_exclusive_group()
    graphics.add_argument("--preset", choices=[*PRESETS, "all"], help="match graphics settings in both engines")
    graphics.add_argument("--coronas", type=int, choices=[0, 1], default=1,
                        help="set lamp coronas in both renderers (default: 1)")
    parser.add_argument("--max-mae", type=float, help="fail after reporting if mean RGB error exceeds this")
    parser.add_argument("--max-time-ms", type=float, help="fail after reporting if absolute clock drift exceeds this")
    parser.add_argument("--max-snapshot-ms", type=float, help="limit absolute active snapshot timestamp drift in ms")
    parser.add_argument("--out", type=Path, default=Path("demo-comparison"))
    parser.add_argument("--prebuilt", nargs=2, type=Path, metavar=("SHINE_EXE", "LIB_TEST"),
                        help="reuse a trusted launcher and native cargo test --lib executable")
    args = parser.parse_args()
    try:
        args.frames = sorted(set(map(int, args.frames.split(","))))
    except ValueError:
        parser.error("expected comma-separated frame numbers")
    if not (0 <= min(args.frames) <= max(args.frames) <= 1_000_000 and 0 < args.timeout
            and 320 <= args.width <= 4096 and 240 <= args.height <= 4096):
        parser.error("invalid frames, timeout or dimensions")
    demo = Path(args.demo)
    if not demo.is_file():
        demo = ROOT / "demos" / demo.with_suffix(".sdm")
    if not demo.is_file():
        parser.error(f"Missing demo: {demo}")
    if any(v is not None and (v < 0 or not math.isfinite(v)) for v in (args.max_mae, args.max_time_ms, args.max_snapshot_ms)):
        parser.error("comparison limits must be finite and nonnegative")
    with demo.open("rb") as stream:
        args.digest = hashlib.file_digest(stream, "sha256").hexdigest()
    args.out = args.out.resolve()
    args.out.mkdir(parents=True, exist_ok=False)
    if args.prebuilt:
        launcher, binary = (p.resolve(strict=True) for p in args.prebuilt)
    else:
        launcher = artifact("build", "--release", "--bin", "Shine", "--target", TARGET)
        binary = artifact("test", "--release", "--lib", "-p", "shine-launcher", "--no-run")
        print(f"Built {launcher} and {binary}", flush=True)
    for preset in PRESETS if args.preset == "all" else (args.preset,):
        run_args = argparse.Namespace(**vars(args))
        run_args.preset = preset
        if preset:
            print(f"Graphics preset: {preset}", flush=True)
            run_args.coronas = int(settings(preset)[0]["coronas"])
        if args.preset == "all":
            run_args.out = args.out / preset
            run_args.out.mkdir()
        with tempfile.TemporaryDirectory(prefix="shine-compare-") as tmp:
            stage = Path(tmp).resolve()
            stage_files(stage, demo, args.width, args.height, launcher, run_args.coronas, preset)
            execute(stage, run_args, binary)


if __name__ == "__main__":
    main()
