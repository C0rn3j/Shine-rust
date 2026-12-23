#!/usr/bin/env python3
"""Compare bot AI behavior between original Shine.exe (via Wine -dedicated) and ShineNative.

Runs both engines deterministically with fixed dt, collects structured [AI_TRACE]
timelines (10 Hz) plus ShineEng.dll's built-in CIdealWorld rule logs (Data/Cache/*.log),
and reports the exact first objective, target, waypoint, and position divergences.
"""

from __future__ import annotations

import argparse
import math
import os
import re
import shutil
import subprocess
import sys
import tempfile
from dataclasses import dataclass, field
from pathlib import Path
from typing import Dict, List, Optional, Tuple


REPO_ROOT = Path(__file__).resolve().parent.parent
WORKSPACE_ROOT = REPO_ROOT.parent
DEFAULT_DATA_DIR = WORKSPACE_ROOT / "NMG" / "HTT" / "Data"
DEFAULT_ORIG_BIN_DIR = WORKSPACE_ROOT / "NMG" / "HTT" / "Bin"
DEFAULT_BASELINE_BIN_DIR = WORKSPACE_ROOT / "Bin"
DEFAULT_SHINE_EXE = REPO_ROOT / "target" / "i686-pc-windows-gnu" / "release" / "Shine.exe"
DEFAULT_SHINE_NATIVE = REPO_ROOT / "target" / "release" / "ShineNative"

MODE_TO_OG = {
    "dm": "Deathmatch",
    "deathmatch": "Deathmatch",
    "tdm": "Team",
    "team": "Team",
    "teamdeathmatch": "Team",
    "ctf": "CTF",
    "dom": "Domination",
    "domination": "Domination",
    "assault": "Assault",
}

MODE_TO_SV_GAMETYPE = {
    "dm": "DM",
    "deathmatch": "DM",
    "tdm": "Team",
    "team": "Team",
    "teamdeathmatch": "Team",
    "ctf": "CTF",
    "dom": "Domination",
    "domination": "Domination",
    "assault": "Assault",
}

TRACE_KV_RE = re.compile(r"(\w+)=([^\s]+)")
PT_RE = re.compile(r"(?:#(\d+))?\((-?\d+(?:\.\d+)?),(-?\d+(?:\.\d+)?),(-?\d+(?:\.\d+)?)\)")


@dataclass
class TraceSample:
    t: float
    bot: str
    team: str = "?"
    pos: Optional[Tuple[float, float, float]] = None
    vel: Optional[Tuple[float, float, float]] = None
    yaw: float = 0.0
    hp: int = 0
    arm: int = 0
    weap: int = 0
    own_w: str = "0x0001"
    stuck: str = "0"
    role: str = ""
    nav: str = ""
    obj: str = "none"
    target: Optional[Tuple[float, float, float]] = None
    target_cls: str = ""
    wp: Optional[Tuple[float, float, float]] = None
    wp_id: Optional[int] = None
    top: str = ""
    raw: str = ""


def parse_point(s: str) -> Tuple[Optional[int], Optional[Tuple[float, float, float]]]:
    if not s or s == "none":
        return None, None
    m = PT_RE.fullmatch(s)
    if not m:
        return None, None
    wp_id = int(m.group(1)) if m.group(1) is not None else None
    return wp_id, (float(m.group(2)), float(m.group(3)), float(m.group(4)))


def parse_trace_file(path: Path) -> List[TraceSample]:
    samples: List[TraceSample] = []
    if not path.is_file():
        return samples
    for line in path.read_text(encoding="utf-8", errors="replace").splitlines():
        if "[AI_TRACE]" not in line:
            continue
        kv = dict(TRACE_KV_RE.findall(line))
        if "t" not in kv or "bot" not in kv:
            continue
        _, pos = parse_point(kv.get("pos", ""))
        _, vel = parse_point(kv.get("vel", ""))
        _, target = parse_point(kv.get("target", ""))
        wp_id, wp = parse_point(kv.get("wp", ""))
        samples.append(
            TraceSample(
                t=float(kv["t"]),
                bot=kv["bot"],
                team=kv.get("team", "?"),
                pos=pos,
                vel=vel,
                yaw=float(kv.get("yaw", "0")),
                hp=int(float(kv.get("hp", "0"))),
                arm=int(float(kv.get("arm", "0"))),
                weap=int(float(kv.get("weap", "0"))),
                own_w=kv.get("own_w", "0x0001"),
                stuck=kv.get("stuck", "0"),
                role=kv.get("role", ""),
                nav=kv.get("nav", ""),
                obj=kv.get("obj", "none"),
                target=target,
                target_cls=kv.get("target_cls", ""),
                wp=wp,
                wp_id=wp_id,
                top=kv.get("top", ""),
                raw=line,
            )
        )
    return samples


def dist3(a: Optional[Tuple[float, float, float]], b: Optional[Tuple[float, float, float]]) -> Optional[float]:
    if a is None or b is None:
        return None
    return math.sqrt((a[0] - b[0]) ** 2 + (a[1] - b[1]) ** 2 + (a[2] - b[2]) ** 2)


def dist_xy(a: Optional[Tuple[float, float, float]], b: Optional[Tuple[float, float, float]]) -> Optional[float]:
    if a is None or b is None:
        return None
    return math.hypot(a[0] - b[0], a[1] - b[1])


def stage_og_dir(stage: Path, shine_exe: Path, data_dir: Path) -> Path:
    bin_dir = stage / "Bin"
    data_stage = stage / "Data"
    (data_stage / "Cache").mkdir(parents=True, exist_ok=True)
    (data_stage / "Save").mkdir(parents=True, exist_ok=True)
    (stage / "wineprefix").mkdir(parents=True, exist_ok=True)
    bin_dir.mkdir(parents=True, exist_ok=True)

    for entry in DEFAULT_ORIG_BIN_DIR.iterdir():
        dst = bin_dir / entry.name
        if entry.is_file():
            shutil.copy2(entry, dst)
    shutil.copy2(DEFAULT_BASELINE_BIN_DIR / "ShineEng.dll", bin_dir / "ShineEng.dll")
    shutil.copy2(DEFAULT_BASELINE_BIN_DIR / "RendOGL.dll", bin_dir / "RendOGL.dll")
    shutil.copy2(shine_exe, bin_dir / "Shine.exe")

    for entry in data_dir.iterdir():
        if entry.name in ("Cache", "Save"):
            continue
        dst = data_stage / entry.name
        if not dst.exists():
            dst.symlink_to(entry)
    return bin_dir


def run_og(
    stage: Path,
    map_name: str,
    mode: str,
    bots: List[str],
    duration: float,
    dt: float,
    rng: str,
    timeout_sec: int,
) -> Tuple[Path, Path]:
    bin_dir = stage / "Bin"
    og_mode = MODE_TO_OG[mode]
    sv_gt = MODE_TO_SV_GAMETYPE[mode]
    cmds = [
        "ai_write_bot_log 1",
        "ai_ophistory 1",
        f"sv_GameType {sv_gt}",
        f"lev {map_name} {og_mode}",
    ]
    for b in bots:
        cmds.append(f"bot {b}")
    startup_cmds = "; ".join(cmds)

    trace_path = bin_dir / "og-trace.log"
    env = os.environ.copy()
    env.pop("WAYLAND_DISPLAY", None)
    env.pop("DISPLAY", None)
    env.update(
        {
            "WINEPREFIX": str(stage / "wineprefix"),
            "WINEDLLOVERRIDES": "mscoree,mshtml=",
            "WINEDEBUG": "-all",
            "SHINE_DETERMINISTIC_RNG": rng,
            "SHINE_FIXED_DT": f"{dt}",
            "SHINE_STOP_AT_TIME": f"{1.0 + duration:.3f}",
            "SHINE_STARTUP_CMDS": startup_cmds,
            "SHINE_AI_TRACE_OG": "og-trace.log",
        }
    )
    subprocess.run(
        ["timeout", "-s", "KILL", f"{timeout_sec}s", "wine", "Shine.exe", "-dedicated"],
        cwd=str(bin_dir),
        env=env,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
        check=False,
    )
    return trace_path, stage / "Data" / "Cache"


def extract_initial_spawns(og_samples: List[TraceSample], bot_names: List[str]) -> Optional[str]:
    pins: List[str] = []
    for name in bot_names:
        bot_rows = [s for s in og_samples if s.bot == name and s.pos is not None]
        if not bot_rows:
            return None
        # Prefer first grounded tick (|vz| < 5.0) so drop-height differences don't skew tick 0.
        chosen = next((s for s in bot_rows if s.vel is not None and abs(s.vel[2]) < 5.0), bot_rows[0])
        x, y, z = chosen.pos
        pins.append(f"{x:.2f},{y:.2f},{z:.2f},{chosen.yaw:.2f}")
    return ";".join(pins)


def run_native(
    shine_native: Path,
    data_dir: Path,
    out_path: Path,
    map_name: str,
    mode: str,
    bots: List[str],
    duration: float,
    dt: float,
    rng: str,
    pin_spawns: Optional[str],
    pathing: str,
) -> Path:
    env = os.environ.copy()
    env.update(
        {
            "SHINE_AI_DETERMINISTIC": rng if rng.startswith("const") else "1",
            "SHINE_AI_TRACE": "1",
            "SHINE_AI_TRACE_STEP": "0.1",
            "SHINE_AI_TRACE_OUT": str(out_path),
            "SHINE_AI_PATHING": pathing,
        }
    )
    cmd = [
        str(shine_native),
        "--ai-trace",
        "--data",
        str(data_dir),
        "--map",
        map_name,
        "--mode",
        mode,
        "--bots",
        ";".join(bots),
        "--duration",
        f"{duration:.3f}",
        "--dt",
        f"{dt}",
        "--start-time",
        "1.0",
    ]
    if pin_spawns:
        cmd.extend(["--pin-spawns", pin_spawns])
    res = subprocess.run(cmd, env=env, capture_output=True, text=True, check=False)
    if res.returncode != 0:
        raise RuntimeError(f"ShineNative --ai-trace failed ({res.returncode}): {res.stderr.strip()}")
    return out_path


def extract_og_log_excerpt(cache_dir: Path, bot_name: str, target_t: float, max_lines: int = 35) -> str:
    logs = sorted(cache_dir.glob(f"{bot_name}*.log"))
    if not logs:
        return "(no OG bot .log found in Data/Cache)"
    raw = logs[0].read_bytes()
    text = raw.decode("cp1251", errors="replace")
    lines = text.splitlines()
    # OG logs tag each tick with frame number `00003.0|...` (frame ≈ round((t - 1.0) * 10)).
    approx_frame = max(0, int(round((target_t - 1.0) * 10.0)))
    frame_re = re.compile(r"^(\d{5})\.\d\|")
    start_idx = None
    for i, ln in enumerate(lines):
        m = frame_re.match(ln)
        if m and int(m.group(1)) >= max(0, approx_frame - 1):
            start_idx = i
            break
    if start_idx is None:
        return "\n".join(lines[-max_lines:])
    return "\n".join(lines[start_idx : start_idx + max_lines])


def fmt_short_pt(p: Optional[Tuple[float, float, float]]) -> str:
    if p is None:
        return "none"
    return f"({p[0]:.0f},{p[1]:.0f},{p[2]:.0f})"


def compare_traces(
    og_samples: List[TraceSample],
    nat_samples: List[TraceSample],
    bot_names: List[str],
    cache_dir: Path,
    pos_threshold: float,
    timeline_every: float,
    show_og_log: bool,
) -> int:
    og_by_key: Dict[Tuple[str, int], TraceSample] = {}
    for s in og_samples:
        og_by_key[(s.bot, int(round(s.t * 10)))] = s
    nat_by_key: Dict[Tuple[str, int], TraceSample] = {}
    for s in nat_samples:
        nat_by_key[(s.bot, int(round(s.t * 10)))] = s

    all_ticks = sorted({k[1] for k in og_by_key} | {k[1] for k in nat_by_key})
    if not all_ticks:
        print("ERROR: No [AI_TRACE] samples found to compare.")
        return 1

    print(f"Samples: OG={len(og_samples)}, Native={len(nat_samples)}, ticks={len(all_ticks)} ({all_ticks[0]/10:.2f}s..{all_ticks[-1]/10:.2f}s)")
    print()

    for bot in bot_names:
        print(f"==================== BOT: {bot} ====================")
        first_target_diff: Optional[Tuple[float, TraceSample, TraceSample]] = None
        first_pos_diff: Optional[Tuple[float, float, TraceSample, TraceSample]] = None
        max_d = 0.0
        dists: List[float] = []

        print(f"{'t':>5} | {'OG obj / target_cls':<34} | {'OG pos':<17} | {'Native obj / target_cls':<34} | {'Native pos':<17} | {'dPos':>6}")
        print("-" * 126)

        step_tenths = max(1, int(round(timeline_every * 10)))
        for tk in all_ticks:
            o = og_by_key.get((bot, tk))
            n = nat_by_key.get((bot, tk))
            if o is None or n is None:
                continue
            d = dist3(o.pos, n.pos)
            if d is not None:
                dists.append(d)
                if d > max_d:
                    max_d = d
                if first_pos_diff is None and d > pos_threshold:
                    first_pos_diff = (tk / 10.0, d, o, n)

            # Ignore initial airborne OB_Respawn/OB_Landing frames before OG picks first real objective.
            if first_target_diff is None and o.obj not in ("OB_Respawn", "OB_Landing", "none"):
                og_cls = o.target_cls or o.obj
                nat_cls = n.target_cls or n.obj
                t_dist = dist3(o.target, n.target)
                if og_cls != nat_cls and (t_dist is None or t_dist > 64.0):
                    first_target_diff = (tk / 10.0, o, n)

            if tk % step_tenths == 0 or (first_target_diff and abs(first_target_diff[0] - tk / 10.0) < 1e-6):
                og_label = f"{o.obj}:{o.target_cls}" if o.target_cls else o.obj
                nat_label = f"{n.obj}:{n.target_cls}" if n.target_cls else n.obj
                d_str = f"{d:6.1f}" if d is not None else "   n/a"
                print(
                    f"{tk/10:5.2f} | {og_label[:34]:<34} | {fmt_short_pt(o.pos):<17} | "
                    f"{nat_label[:34]:<34} | {fmt_short_pt(n.pos):<17} | {d_str}"
                )

        mean_d = sum(dists) / len(dists) if dists else 0.0
        print()
        print(f"Summary [{bot}]: matched_ticks={len(dists)}, mean_dPos={mean_d:.1f}u, max_dPos={max_d:.1f}u")
        if first_target_diff:
            t_div, o, n = first_target_diff
            print(f"  First target divergence at t={t_div:.2f}s:")
            print(f"    OG    : obj={o.obj} cls={o.target_cls or '-'} target={fmt_short_pt(o.target)} wp={fmt_short_pt(o.wp)} pos={fmt_short_pt(o.pos)}")
            print(f"    Native: obj={n.obj} role={n.role} cls={n.target_cls or '-'} target={fmt_short_pt(n.target)} wp={fmt_short_pt(n.wp)} pos={fmt_short_pt(n.pos)}")
            if n.top:
                print(f"    Native top scored: {n.top}")
            if show_og_log:
                print(f"  --- OG CIdealWorld log excerpt ({bot}*.log around t={t_div:.2f}s) ---")
                print(extract_og_log_excerpt(cache_dir, bot, t_div))
        else:
            print("  No target divergence detected!")
        if first_pos_diff:
            t_pd, d_pd, o, n = first_pos_diff
            print(f"  First position drift > {pos_threshold:.0f}u at t={t_pd:.2f}s (d={d_pd:.1f}u): OG={fmt_short_pt(o.pos)} vs Native={fmt_short_pt(n.pos)}")
        print()
    return 0


def parse_bot_names(bots: List[str]) -> List[str]:
    names: List[str] = []
    for spec in bots:
        tokens = spec.split()
        name = None
        for tok in tokens[1:]:
            if tok.startswith("n="):
                name = tok[2:]
                break
        names.append(name or tokens[0])
    return names


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--map", default="af", help="Map name without .slv (default: af)")
    parser.add_argument("--mode", default="ctf", choices=sorted(MODE_TO_OG.keys()), help="Game mode (default: ctf)")
    parser.add_argument(
        "--bots",
        default="Baster t=1 s=0 n=Baster;LR300 t=2 s=0 n=LR300",
        help="Semicolon-separated bot specs",
    )
    parser.add_argument("--duration", type=float, default=10.0, help="Simulated match duration in seconds (default: 10.0)")
    parser.add_argument("--dt", type=float, default=0.05, help="Fixed simulation step in seconds (default: 0.05)")
    parser.add_argument("--rng", default="const:16383", help="RNG mode for Shine.exe (default: const:16383)")
    parser.add_argument("--pathing", default="og", choices=["og", "dijkstra"], help="ShineNative SHINE_AI_PATHING (default: og)")
    parser.add_argument("--no-pin-spawns", action="store_true", help="Do not pin ShineNative initial spawns to OG's landed spawns")
    parser.add_argument("--pos-threshold", type=float, default=48.0, help="Position drift alert threshold in units (default: 48)")
    parser.add_argument("--timeline-every", type=float, default=0.5, help="Print timeline row every N seconds (default: 0.5)")
    parser.add_argument("--no-og-log", action="store_true", help="Omit OG CIdealWorld .log excerpt")
    parser.add_argument("--keep-dir", type=Path, default=None, help="Directory to save staged artifacts & logs instead of a temp dir")
    parser.add_argument("--shine-exe", type=Path, default=DEFAULT_SHINE_EXE)
    parser.add_argument("--shine-native", type=Path, default=DEFAULT_SHINE_NATIVE)
    parser.add_argument("--data", type=Path, default=DEFAULT_DATA_DIR)
    parser.add_argument("--timeout", type=int, default=60, help="Wine hard timeout in seconds (default: 60)")
    args = parser.parse_args()

    for label, p in [("Shine.exe", args.shine_exe), ("ShineNative", args.shine_native), ("Data dir", args.data)]:
        if not p.exists():
            print(f"ERROR: {label} not found at {p}", file=sys.stderr)
            return 2

    bots = [b.strip() for b in args.bots.split(";") if b.strip()]
    bot_names = parse_bot_names(bots)

    if args.keep_dir is not None:
        stage = args.keep_dir.resolve()
        if stage.exists():
            shutil.rmtree(stage)
        stage.mkdir(parents=True, exist_ok=True)
        cleanup = False
    else:
        stage = Path(tempfile.mkdtemp(prefix="shine-ai-compare-"))
        cleanup = True

    try:
        stage_og_dir(stage, args.shine_exe, args.data)
        print(f"Running OG Shine.exe -dedicated ({args.map}, {args.mode}, dt={args.dt}, duration={args.duration}s, rng={args.rng})...")
        og_trace_path, cache_dir = run_og(
            stage, args.map, args.mode, bots, args.duration, args.dt, args.rng, args.timeout
        )
        og_samples = parse_trace_file(og_trace_path)
        if not og_samples:
            print(f"ERROR: OG produced 0 [AI_TRACE] lines. Inspect {stage / 'Bin' / 'shine-rust.log'}.", file=sys.stderr)
            cleanup = False
            return 1

        pin_spawns = None if args.no_pin_spawns else extract_initial_spawns(og_samples, bot_names)
        if pin_spawns:
            print(f"Pinning ShineNative spawns to OG landed positions: {pin_spawns}")

        native_trace_path = stage / "native-trace.log"
        print(f"Running ShineNative --ai-trace (pathing={args.pathing})...")
        run_native(
            args.shine_native,
            args.data,
            native_trace_path,
            args.map,
            args.mode,
            bots,
            args.duration,
            args.dt,
            args.rng,
            pin_spawns,
            args.pathing,
        )
        nat_samples = parse_trace_file(native_trace_path)
        if args.keep_dir is not None:
            print(f"Artifacts saved in: {stage}")
            print(f"  OG trace    : {og_trace_path}")
            print(f"  Native trace: {native_trace_path}")
            print(f"  OG AI logs  : {cache_dir}")
            print()

        return compare_traces(
            og_samples,
            nat_samples,
            bot_names,
            cache_dir,
            args.pos_threshold,
            args.timeline_every,
            not args.no_og_log,
        )
    finally:
        if cleanup:
            shutil.rmtree(stage, ignore_errors=True)


if __name__ == "__main__":
    raise SystemExit(main())
