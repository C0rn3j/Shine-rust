#!/usr/bin/env python3
"""Visual parity test suite comparing ShineNative Legacy (OpenGL 1.1) vs Modern
(OpenGL 3.3 Core / WebGL 2.0 shader & command-queue backend).

Runs deterministic headless snapshots via `ShineNative --render-snapshot` inside
a disposable Xvfb session (`-nolisten tcp`), asserts zero GL errors, opaque
framebuffer alpha (no RGBA FBO alpha leak), tight Legacy-vs-Modern RGB parity,
and non-blank rendering of key procedural textures (e.g., Enter lobby screens
Hell11, Hell13, and MonitorN01).
"""

from __future__ import annotations

import argparse
import os
from pathlib import Path
import shutil
import select
import struct
import subprocess
import sys
import tempfile
import zlib

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_DATA_DIR = ROOT.parent / "NMG" / "HTT" / "Data"
DEFAULT_BIN = ROOT / "target" / "release" / "ShineNative"

PNG_SIG = b"\x89PNG\r\n\x1a\n"


def _paeth(a: int, b: int, c: int) -> int:
    p = a + b - c
    pa = abs(p - a)
    pb = abs(p - b)
    pc = abs(p - c)
    if pa <= pb and pa <= pc:
        return a
    if pb <= pc:
        return b
    return c


def read_rgba_png(path: Path) -> tuple[int, int, bytes]:
    """Decode an 8-bit RGBA (or RGB) non-interlaced PNG using only stdlib."""
    raw = path.read_bytes()
    if not raw.startswith(PNG_SIG):
        raise ValueError(f"{path}: not a PNG")
    pos = 8
    width = height = bit_depth = color_type = interlace = 0
    idat = bytearray()
    while pos + 8 <= len(raw):
        length, ctype = struct.unpack(">I4s", raw[pos : pos + 8])
        pos += 8
        chunk = raw[pos : pos + length]
        pos += length + 4  # skip CRC
        if ctype == b"IHDR":
            width, height, bit_depth, color_type, _comp, _filt, interlace = struct.unpack(
                ">IIBBBBB", chunk
            )
        elif ctype == b"IDAT":
            idat.extend(chunk)
        elif ctype == b"IEND":
            break
    if bit_depth != 8 or color_type not in (2, 6) or interlace != 0:
        raise ValueError(
            f"{path}: unsupported PNG format depth={bit_depth} color={color_type} interlace={interlace}"
        )
    bpp = 4 if color_type == 6 else 3
    stride = width * bpp
    decompressed = zlib.decompress(bytes(idat))
    expected = (stride + 1) * height
    if len(decompressed) != expected:
        raise ValueError(f"{path}: decompressed length {len(decompressed)} != {expected}")

    out = bytearray(width * height * 4)
    prev = bytearray(stride)
    src_off = 0
    for y in range(height):
        ftype = decompressed[src_off]
        src_off += 1
        row = bytearray(decompressed[src_off : src_off + stride])
        src_off += stride
        if ftype == 0:
            pass
        elif ftype == 1:
            for i in range(bpp, stride):
                row[i] = (row[i] + row[i - bpp]) & 0xFF
        elif ftype == 2:
            for i in range(stride):
                row[i] = (row[i] + prev[i]) & 0xFF
        elif ftype == 3:
            for i in range(stride):
                left = row[i - bpp] if i >= bpp else 0
                row[i] = (row[i] + ((left + prev[i]) >> 1)) & 0xFF
        elif ftype == 4:
            for i in range(stride):
                left = row[i - bpp] if i >= bpp else 0
                up = prev[i]
                up_left = prev[i - bpp] if i >= bpp else 0
                row[i] = (row[i] + _paeth(left, up, up_left)) & 0xFF
        else:
            raise ValueError(f"{path}: unknown PNG filter {ftype}")
        prev = row
        dst_row = y * width * 4
        if bpp == 4:
            out[dst_row : dst_row + stride] = row
        else:
            for x in range(width):
                out[dst_row + x * 4 : dst_row + x * 4 + 3] = row[x * 3 : x * 3 + 3]
                out[dst_row + x * 4 + 3] = 255
    return width, height, bytes(out)


def _png_chunk(ctype: bytes, data: bytes) -> bytes:
    crc = zlib.crc32(ctype)
    crc = zlib.crc32(data, crc) & 0xFFFFFFFF
    return struct.pack(">I", len(data)) + ctype + data + struct.pack(">I", crc)


def write_rgba_png(path: Path, width: int, height: int, rgba: bytes) -> None:
    stride = width * 4
    rows = bytearray()
    for y in range(height):
        rows.append(0)
        rows.extend(rgba[y * stride : (y + 1) * stride])
    ihdr = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    png = (
        PNG_SIG
        + _png_chunk(b"IHDR", ihdr)
        + _png_chunk(b"IDAT", zlib.compress(bytes(rows), 6))
        + _png_chunk(b"IEND", b"")
    )
    path.write_bytes(png)


def compare_rgba(
    leg: bytes, mod: bytes, width: int, height: int, diff_out: Path | None = None
) -> dict[str, float | int]:
    if len(leg) != len(mod):
        raise ValueError(f"buffer length mismatch: {len(leg)} vs {len(mod)}")
    n_pixels = width * height
    total_abs = 0
    max_abs = 0
    gt20 = 0
    min_a_leg = 255
    min_a_mod = 255
    diff_buf = bytearray(len(leg)) if diff_out is not None else None

    for i in range(0, len(leg), 4):
        dr = abs(leg[i] - mod[i])
        dg = abs(leg[i + 1] - mod[i + 1])
        db = abs(leg[i + 2] - mod[i + 2])
        al = leg[i + 3]
        am = mod[i + 3]
        if al < min_a_leg:
            min_a_leg = al
        if am < min_a_mod:
            min_a_mod = am
        total_abs += dr + dg + db
        m = dr if dr >= dg else dg
        if db > m:
            m = db
        if m > max_abs:
            max_abs = m
        if m > 20:
            gt20 += 1
        if diff_buf is not None:
            diff_buf[i] = min(255, dr * 10)
            diff_buf[i + 1] = min(255, dg * 10)
            diff_buf[i + 2] = min(255, db * 10)
            diff_buf[i + 3] = 255

    if diff_out is not None and diff_buf is not None:
        write_rgba_png(diff_out, width, height, bytes(diff_buf))

    return {
        "mae_rgb": total_abs / (n_pixels * 3),
        "max_abs": max_abs,
        "pct_gt20": (gt20 * 100.0) / n_pixels,
        "min_a_leg": min_a_leg,
        "min_a_mod": min_a_mod,
    }


def check_hell11_screen(rgba: bytes, width: int, height: int) -> str | None:
    """Enter lobby lava-fire screen (Hell11 / Sparks::HellFire11) must render warm fire pixels."""
    x0, x1 = int(width * 0.35), int(width * 0.65)
    y0, y1 = int(height * 0.25), int(height * 0.75)
    warm = 0
    total = (x1 - x0) * (y1 - y0)
    for y in range(y0, y1):
        row = y * width * 4
        for x in range(x0, x1):
            off = row + x * 4
            r, g, b = rgba[off], rgba[off + 1], rgba[off + 2]
            if r >= 180 and r >= b + 60:
                warm += 1
    pct = (warm * 100.0) / max(1, total)
    if pct < 5.0:
        return f"Hell11 screen looks missing/dark (only {pct:.2f}% warm fire pixels in center crop)"
    return None


def check_hell13_screen(rgba: bytes, width: int, height: int) -> str | None:
    """Enter lobby black-yellow screen (Hell13 / Sparks::HellFire13) must render bright yellow flame over black."""
    x0, x1 = int(width * 0.35), int(width * 0.65)
    y0, y1 = int(height * 0.25), int(height * 0.75)
    yellow = 0
    dark = 0
    total = (x1 - x0) * (y1 - y0)
    for y in range(y0, y1):
        row = y * width * 4
        for x in range(x0, x1):
            off = row + x * 4
            r, g, b = rgba[off], rgba[off + 1], rgba[off + 2]
            if r >= 180 and g >= 130 and b <= 110:
                yellow += 1
            if r <= 30 and g <= 30 and b <= 30:
                dark += 1
    ypct = (yellow * 100.0) / max(1, total)
    dpct = (dark * 100.0) / max(1, total)
    if ypct < 3.0 or dpct < 5.0:
        return (
            f"Hell13 black-yellow screen looks wrong "
            f"(yellow={ypct:.2f}%, dark={dpct:.2f}% in center crop)"
        )
    return None


def check_monitor_screen(rgba: bytes, width: int, height: int) -> str | None:
    """Enter lobby MonitorN01 (Sparks::MonitorNoise) must render high-frequency grayscale noise."""
    x0, x1 = int(width * 0.38), int(width * 0.62)
    y0, y1 = int(height * 0.30), int(height * 0.70)
    diffs = 0
    pairs = 0
    for y in range(y0, y1):
        row = y * width * 4
        for x in range(x0, x1 - 1):
            off = row + x * 4
            l0 = rgba[off]
            l1 = rgba[off + 4]
            diffs += abs(l0 - l1)
            pairs += 1
    mean_step = diffs / max(1, pairs)
    if mean_step < 10.0:
        return f"MonitorN01 screen lacks static noise (mean adjacent pixel delta={mean_step:.2f})"
    return None


def check_bump_floor_not_black(rgba: bytes, width: int, height: int) -> str | None:
    """Requesting bump mapping without NV register combiners must keep the floor lit."""
    x0, x1 = int(width * 0.05), int(width * 0.45)
    y0, y1 = int(height * 0.68), int(height * 0.95)
    luma_sum = 0
    total = (x1 - x0) * (y1 - y0)
    for y in range(y0, y1):
        row = y * width * 4
        for x in range(x0, x1):
            off = row + x * 4
            luma_sum += rgba[off] + rgba[off + 1] + rgba[off + 2]
    mean_luma = luma_sum / max(1, total * 3)
    if mean_luma < 70.0:
        return f"Enter lobby floor too dark/black (mean luma={mean_luma:.1f} < 70.0)"
    return None


def check_catwalk_lighting(rgba: bytes, width: int, height: int) -> str | None:
    """Check the baked orange hotspot and the chrome pipe at gamma 1."""
    if width * 3 != height * 4 or width < 160:
        return None  # The reference crops assume a 4:3 projection.

    def red(x0: int, y0: int, x1: int, y1: int) -> float:
        xs = range(x0 * width // 640, x1 * width // 640)
        ys = range(y0 * height // 480, y1 * height // 480)
        return sum(rgba[(y * width + x) * 4] for y in ys for x in xs) / (len(xs) * len(ys))

    # Original fixed-camera means: 100.5, 60.4 and 85.0 respectively.
    hot = red(220, 210, 270, 240)
    outer = red(110, 80, 170, 130)
    pipe = red(410, 255, 515, 295)
    if not (abs(hot - 100.5) <= 5 and abs(outer - 60.4) <= 5 and abs(pipe - 85.0) <= 5):
        return f"Enter catwalk lighting: red means hotspot={hot:.1f}, outer={outer:.1f}, pipe={pipe:.1f}"
    if (width, height) == (640, 480):
        # The last chrome layer supplies the detail UVs. Its horizontal
        # streaks change more across rows than across columns.
        def step(offset: int) -> float:
            return sum(abs(rgba[i] - rgba[i + offset])
                       for y in range(255, 294) for x in range(410, 514)
                       for i in [4 * (y * width + x)]) / (39 * 104)
        if step(width * 4) <= step(4):
            return "Enter pipe detail does not follow the chrome layer's coordinates"
    return None


CONTENT_CHECKS = {
    "catwalk_fire": check_catwalk_lighting,
    "lobby_hell11": check_hell11_screen,
    "lobby_hell13": check_hell13_screen,
    "lobby_monitor": check_monitor_screen,
    "spawn_bump": check_bump_floor_not_black,
}


# Suite definitions: (suite_id, map_name, gamma, bump_mapping, shots_spec)
SUITES = [
    (
        "enter_mirror",
        "enter",
        1.8,
        False,
        # Camera yaw zero faces +Y. Look at the rotating panel at (224,-1664,64).
        "front:224,-1568,64,180,0,0;"
        "turn:128,-1664,64,-90,0,1.0;"
        "oblique:160,-1600,64,225,0,1.5",
    ),
    (
        "enter_sonic",
        "enter",
        1.8,
        False,
        "before:-32,-128,60,180,0,0;"
        "cloud:-32,-128,60,180,0,0.08;"
        "early:-32,-128,60,180,0,0.15;"
        "burst:-32,-128,60,180,0,0.20;"
        "passing:-32,-128,60,180,0,0.25;"
        "reflected:-32,-128,60,180,0,0.35;"
        "late:-32,-128,60,180,0,0.60",
    ),
    (
        "enter_fbo",
        "enter",
        1.8,
        False,
        "spawn:-32,-128,60,180,0,1.0;"
        "lobby_screens:-80,-128,80,150,0,1.0;"
        "lobby_hell11:-240,-304,128,90,0,1.5;"
        "lobby_hell13:-192,-16,128,0,0,1.5;"
        "lobby_monitor:-240,-128,160,90,0,1.5;"
        "main_hall:-250,-800,120,270,0,1.0;"
        "purple_floor:-100,-550,90,270,35,1.5",
    ),
    (
        "enter_bump",
        "enter",
        1.8,
        True,
        "spawn_bump:-32,-128,60,180,0,1.0;"
        "lobby_screens:-80,-128,80,150,0,1.0;"
        "main_hall:-250,-800,120,270,0,1.0",
    ),
    (
        "enter_catwalk",
        "enter",
        1.0,
        True,
        "catwalk_fire:480,900,80,-90,0,1.0",
    ),
    (
        "enter_direct",
        "enter",
        1.0,
        False,
        "lobby_screens:-80,-128,80,150,0,1.0",
    ),
    (
        "af",
        "af",
        1.8,
        False,
        "sky:0,0,200,0,-15,1.0;spawn:0,0,100,90,5,1.0",
    ),
    (
        "af_bump",
        "af",
        1.8,
        True,
        "spawn:0,0,100,90,5,1.0",
    ),
    (
        "dem",
        "dem",
        1.8,
        False,
        "hall:0,0,120,0,0,1.0;view2:0,0,120,180,0,1.0",
    ),
    (
        "halls",
        "halls",
        1.8,
        False,
        "center:0,0,120,45,10,1.0",
    ),
    (
        "requiem",
        "requiem",
        1.8,
        False,
        "room:0,0,120,0,0,1.0",
    ),
    (
        "prayer",
        "prayer",
        1.8,
        False,
        "pool:0,0,120,0,20,1.0",
    ),
]


def start_xvfb() -> tuple[subprocess.Popen[bytes], str]:
    xvfb_bin = shutil.which("Xvfb")
    if not xvfb_bin:
        raise RuntimeError("Xvfb not found in PATH (required for headless GL parity tests)")
    # Xvfb selects an available display and writes its number once ready.
    proc = subprocess.Popen(
        [xvfb_bin, "-displayfd", "1", "-screen", "0", "1024x768x24", "-nolisten", "tcp"],
        stdout=subprocess.PIPE,
    )
    assert proc.stdout is not None
    try:
        if select.select([proc.stdout], [], [], 10)[0]:
            number = proc.stdout.readline().strip()
            if number.isdigit():
                return proc, ":" + number.decode("ascii")
        raise RuntimeError("Xvfb did not report a ready display")
    except BaseException:
        stop_xvfb(proc)
        raise


def stop_xvfb(proc: subprocess.Popen[bytes]) -> None:
    # SIGTERM lets Xvfb remove its lock and socket between repeated sweeps.
    proc.terminate()
    try:
        proc.wait(timeout=5)
    except subprocess.TimeoutExpired:
        proc.kill()
        proc.wait()


def run_snapshot_pass(
    binary: Path,
    data_dir: Path,
    display: str,
    backend: str,
    map_name: str,
    gamma: float,
    bump_mapping: bool,
    shots: str,
    out_dir: Path,
    width: int,
    height: int,
    timeout_sec: int,
    sonic: bool = False,
    portals: bool = True,
) -> None:
    out_dir.mkdir(parents=True, exist_ok=True)
    env = os.environ.copy()
    env["DISPLAY"] = display
    env["SDL_VIDEODRIVER"] = "x11"
    env.setdefault("LIBGL_ALWAYS_SOFTWARE", "1")
    cmd = [
        "timeout",
        "-s",
        "KILL",
        str(timeout_sec),
        str(binary),
        "--render-snapshot",
        "--data",
        str(data_dir),
        "--map",
        map_name,
        "--backend",
        backend,
        "--width",
        str(width),
        "--height",
        str(height),
        "--gamma",
        f"{gamma:.3f}",
        "--portals",
        "1" if portals else "0",
        "--detail",
        "1",
        "--fog",
        "1",
        "--coronas",
        "1",
        "--bump",
        "1" if bump_mapping else "0",
        "--shots",
        shots,
        "--out-dir",
        str(out_dir),
    ]
    if sonic:
        cmd.extend(["--sonic-at", "-32,-304,65", "--show-weapon", "0"])
    res = subprocess.run(cmd, env=env, capture_output=True, text=True)
    if res.returncode != 0:
        raise RuntimeError(
            f"ShineNative --render-snapshot failed (backend={backend} map={map_name} "
            f"gamma={gamma} exit={res.returncode}):\n{res.stderr.strip() or res.stdout.strip()}"
        )


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Verify visual parity between ShineNative OpenGL 1.1 (legacy) and GL 3.3 Core / WebGL 2.0 (modern)."
    )
    parser.add_argument("--bin", type=Path, default=DEFAULT_BIN, help="Path to ShineNative binary")
    parser.add_argument("--data", type=Path, default=DEFAULT_DATA_DIR, help="Path to HTT Data directory")
    parser.add_argument("--width", type=int, default=640)
    parser.add_argument("--height", type=int, default=480)
    parser.add_argument("--max-mae", type=float, default=1.0, help="Max allowed RGB MAE (0..255)")
    parser.add_argument(
        "--max-pct-gt20",
        type=float,
        default=0.5,
        help="Max allowed %% of pixels with max channel delta > 20",
    )
    parser.add_argument("--timeout", type=int, default=90, help="Per-invocation kill timeout in seconds")
    parser.add_argument("--quick", action="store_true", help="Run only the Enter map suites")
    parser.add_argument("--suite", action="append", help="Filter to specific suite id(s)")
    parser.add_argument(
        "--keep-diffs",
        type=Path,
        default=None,
        help="Directory to save legacy, modern, and 10x amplified diff PNGs",
    )
    args = parser.parse_args()

    if not args.bin.is_file():
        print(
            f"ERROR: ShineNative binary not found at {args.bin}\n"
            f"Build it first with: cargo build --release --bin ShineNative",
            file=sys.stderr,
        )
        return 2
    if not (args.data / "Maps").is_dir():
        print(f"ERROR: HTT Data/Maps directory not found at {args.data / 'Maps'}", file=sys.stderr)
        return 2

    selected = SUITES
    if args.quick:
        selected = [s for s in selected if s[1] == "enter"]
    if args.suite:
        wanted = set(args.suite)
        selected = [s for s in selected if s[0] in wanted]
    if not selected:
        print("ERROR: no suites matched filter", file=sys.stderr)
        return 2

    if args.keep_diffs is not None:
        args.keep_diffs.mkdir(parents=True, exist_ok=True)

    xvfb_proc, display = start_xvfb()
    failures: list[str] = []
    failed_shots = 0
    total_shots = 0

    try:
        with tempfile.TemporaryDirectory(prefix="shine_gl_parity_") as tmp:
            tmp_root = Path(tmp)
            for suite_id, map_name, gamma, bump_mapping, shots_spec in selected:
                leg_dir = tmp_root / suite_id / "legacy"
                mod_dir = tmp_root / suite_id / "modern"
                run_snapshot_pass(
                    args.bin, args.data, display, "legacy", map_name, gamma, bump_mapping,
                    shots_spec, leg_dir, args.width, args.height, args.timeout,
                    sonic=suite_id == "enter_sonic",
                )
                run_snapshot_pass(
                    args.bin, args.data, display, "modern", map_name, gamma, bump_mapping,
                    shots_spec, mod_dir, args.width, args.height, args.timeout,
                    sonic=suite_id == "enter_sonic",
                )
                if suite_id == "enter_mirror":
                    control_dir = tmp_root / suite_id / "no_portals"
                    run_snapshot_pass(
                        args.bin, args.data, display, "modern", map_name, gamma, bump_mapping,
                        shots_spec, control_dir, args.width, args.height, args.timeout, portals=False,
                    )

                shot_names = [entry.split(":", 1)[0].strip() for entry in shots_spec.split(";") if entry.strip()]
                for shot_name in shot_names:
                    total_shots += 1
                    leg_png = leg_dir / f"{shot_name}.png"
                    mod_png = mod_dir / f"{shot_name}.png"
                    lw, lh, leg_rgba = read_rgba_png(leg_png)
                    mw, mh, mod_rgba = read_rgba_png(mod_png)
                    if (lw, lh) != (mw, mh):
                        failures.append(f"{suite_id}/{shot_name}: size mismatch {(lw, lh)} vs {(mw, mh)}")
                        continue

                    diff_out = None
                    if args.keep_diffs is not None:
                        shutil.copy2(leg_png, args.keep_diffs / f"{suite_id}_{shot_name}_legacy.png")
                        shutil.copy2(mod_png, args.keep_diffs / f"{suite_id}_{shot_name}_modern.png")
                        diff_out = args.keep_diffs / f"{suite_id}_{shot_name}_diff10x.png"

                    stats = compare_rgba(leg_rgba, mod_rgba, lw, lh, diff_out=diff_out)
                    shot_errors: list[str] = []
                    if suite_id == "enter_mirror":
                        # Both backends could agree on an empty mirror frame.
                        control = control_dir / f"{shot_name}.png"
                        cw, ch, disabled = read_rgba_png(control)
                        if (cw, ch) != (mw, mh):
                            shot_errors.append("portal control size mismatch")
                        else:
                            delta = compare_rgba(disabled, mod_rgba, mw, mh)["mae_rgb"]
                            if delta < 3.0:
                                shot_errors.append(f"disabling the mirror changed too little (MAE {delta:.3f})")
                        if args.keep_diffs is not None:
                            shutil.copy2(control, args.keep_diffs / f"{suite_id}_{shot_name}_no_portals.png")
                    if suite_id == "enter_sonic":
                        # Two empty renders would also agree. Check the blue cloud
                        # stays local before the wave expands toward the camera.
                        if shot_name == "before":
                            base_blue = mod_rgba[2::4]
                        else:
                            coverage = sum(b > a + 36 for a, b in zip(base_blue, mod_rgba[2::4])) / (lw * lh)
                            bounds = {"cloud": (0.001, 0.05), "early": (0.05, 0.45), "burst": (0.5, 1.0)}
                            if shot_name in bounds:
                                low, high = bounds[shot_name]
                                if not low <= coverage <= high:
                                    shot_errors.append(f"Sonic blue coverage {coverage:.1%} outside {low:.1%}–{high:.1%}")
                    if stats["min_a_leg"] != 255 or stats["min_a_mod"] != 255:
                        shot_errors.append(
                            f"non-opaque alpha leak minA=({stats['min_a_leg']},{stats['min_a_mod']})"
                        )
                    if stats["mae_rgb"] > args.max_mae:
                        shot_errors.append(f"MAE {stats['mae_rgb']:.3f} > {args.max_mae:.3f}")
                    if stats["pct_gt20"] > args.max_pct_gt20:
                        shot_errors.append(
                            f">20 diff {stats['pct_gt20']:.2f}% > {args.max_pct_gt20:.2f}%"
                        )

                    content_fn = CONTENT_CHECKS.get(shot_name)
                    if content_fn is not None:
                        for label, buf in (("legacy", leg_rgba), ("modern", mod_rgba)):
                            err = content_fn(buf, lw, lh)
                            if err is not None:
                                shot_errors.append(f"{label}: {err}")

                    status = "FAIL" if shot_errors else "PASS"
                    print(
                        f"[{status}] {suite_id:12s} {shot_name:14s} "
                        f"MAE={stats['mae_rgb']:6.3f} max={stats['max_abs']:3d} "
                        f">20={stats['pct_gt20']:5.2f}% minA=({stats['min_a_leg']},{stats['min_a_mod']})"
                    )
                    if shot_errors:
                        failed_shots += 1
                    for err in shot_errors:
                        print(f"       -> {err}")
                        failures.append(f"{suite_id}/{shot_name}: {err}")
    finally:
        stop_xvfb(xvfb_proc)

    print(
        f"\nGL parity summary: {total_shots - failed_shots}/{total_shots} shots passed, "
        f"{len(failures)} failure(s)."
    )
    return 1 if failures else 0


if __name__ == "__main__":
    raise SystemExit(main())
