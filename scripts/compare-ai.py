#!/usr/bin/env python3
"""Compare bot AI behavior between original Shine.exe (via Wine -dedicated) and ShineNative.

Runs both engines deterministically with fixed dt, collects structured [AI_TRACE]
timelines (10 Hz) plus ShineEng.dll's built-in CIdealWorld rule logs (Data/Cache/*.log),
and reports the exact first objective, target, waypoint, and position divergences.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import os
import re
import shutil
import subprocess
import sys
import tempfile
from dataclasses import dataclass
from pathlib import Path
from typing import Any, Dict, List, Optional, Tuple


REPO_ROOT = Path(__file__).resolve().parent.parent
WORKSPACE_ROOT = REPO_ROOT.parent
DEFAULT_DATA_DIR = WORKSPACE_ROOT / "NMG" / "HTT" / "Data"
DEFAULT_ORIG_BIN_DIR = WORKSPACE_ROOT / "NMG" / "HTT" / "Bin"
DEFAULT_BASELINE_BIN_DIR = WORKSPACE_ROOT / "Bin"
DEFAULT_SHINE_EXE = REPO_ROOT / "target" / "i686-pc-windows-gnu" / "release" / "Shine.exe"
DEFAULT_SHINE_NATIVE = REPO_ROOT / "target" / "release" / "ShineNative"
DEFAULT_OG_CACHE_DIR = Path("/tmp/shine-og-ai-cache")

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


def find_ci_dir(parent: Path, name: str) -> Optional[Path]:
    direct = parent / name
    if direct.is_dir():
        return direct
    target = name.lower()
    if parent.is_dir():
        for entry in parent.iterdir():
            if entry.is_dir() and entry.name.lower() == target:
                return entry
    return None


def validate_bot_scripts(bots: List[str], data_dir: Path) -> Optional[str]:
    scripts_dir = find_ci_dir(data_dir, "Scripts")
    if scripts_dir is None:
        return None
    valid_stems = sorted(
        {
            p.stem.lower(): p.stem
            for p in scripts_dir.iterdir()
            if p.is_file() and p.suffix.lower() in (".map", ".7z")
        }.items()
    )
    valid_lower = {k for k, _ in valid_stems}
    display_valid = ", ".join(v for _, v in valid_stems)
    for spec in bots:
        tokens = spec.split()
        if not tokens:
            continue
        script = tokens[0]
        if script.lower() not in valid_lower:
            return (
                f"ERROR: Bot script '{script}' not found in {scripts_dir} "
                f"(valid scripts: {display_valid}).\n"
                f"  Hint: pass one of the shipped scripts as the first token and put model/name in m=/n=, e.g.\n"
                f"        'LR300 t=1 s=0 m=kc_301f n={script}'"
            )
    return None


def check_stale_binary(shine_native: Path) -> Optional[Path]:
    if not shine_native.is_file():
        return None
    bin_mtime = shine_native.stat().st_mtime
    src_dir = REPO_ROOT / "src"
    if not src_dir.is_dir():
        return None
    newest_src: Optional[Path] = None
    newest_mtime = bin_mtime
    for p in src_dir.rglob("*.rs"):
        if p.name == "tests.rs" or p.name.endswith("_tests.rs"):
            continue
        try:
            mt = p.stat().st_mtime
        except OSError:
            continue
        if mt > newest_mtime:
            newest_mtime = mt
            newest_src = p
    return newest_src


def compute_og_cache_key(
    map_name: str,
    mode: str,
    bots: List[str],
    duration: float,
    dt: float,
    rng: str,
    shine_exe: Path,
) -> str:
    h = hashlib.sha256()
    dll = DEFAULT_BASELINE_BIN_DIR / "ShineEng.dll"
    dll_sig = f"{dll.stat().st_size}:{int(dll.stat().st_mtime)}" if dll.is_file() else "missing"
    exe_sig = f"{shine_exe.stat().st_size}:{int(shine_exe.stat().st_mtime)}" if shine_exe.is_file() else "missing"
    payload = json.dumps(
        {
            "v": 1,
            "map": map_name.lower(),
            "mode": MODE_TO_OG[mode],
            "sv_gt": MODE_TO_SV_GAMETYPE[mode],
            "bots": bots,
            "duration": round(duration, 4),
            "dt": round(dt, 6),
            "rng": rng,
            "dll": dll_sig,
            "exe": exe_sig,
        },
        sort_keys=True,
    )
    h.update(payload.encode("utf-8"))
    return h.hexdigest()[:16]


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


def extract_initial_spawns(
    og_samples: List[TraceSample],
    bot_names: List[str],
    pin_airborne: bool = False,
) -> Optional[str]:
    pins: List[str] = []
    for name in bot_names:
        bot_rows = [s for s in og_samples if s.bot == name and s.pos is not None]
        if not bot_rows:
            return None
        if pin_airborne:
            chosen = bot_rows[0]
        else:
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
    legacy_og_bugs: bool = False,
) -> Path:
    env = os.environ.copy()
    env.update(
        {
            "SHINE_AI_DETERMINISTIC": rng if (rng.startswith("const") or rng.startswith("lcg")) else "1",
            "SHINE_AI_TRACE": "1",
            "SHINE_AI_TRACE_STEP": "0.1",
            "SHINE_AI_TRACE_OUT": str(out_path),
            "SHINE_AI_PATHING": pathing,
        }
    )
    if legacy_og_bugs:
        env["SHINE_AI_LEGACY_OG_BUGS"] = "1"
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
    if legacy_og_bugs:
        cmd.append("--legacy-og-bugs")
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


def dump_og_log_frames(cache_dir: Path, bot_name: str, frame_spec: str) -> str:
    logs = sorted(cache_dir.glob(f"{bot_name}*.log"))
    if not logs:
        return f"(no OG bot .log found for {bot_name} in {cache_dir})"
    if ":" in frame_spec:
        lo_s, hi_s = frame_spec.split(":", 1)
        lo = int(lo_s) if lo_s else 0
        hi = int(hi_s) if hi_s else 999999
    else:
        lo = int(frame_spec)
        hi = lo
    text = logs[0].read_bytes().decode("cp1251", errors="replace")
    frame_re = re.compile(r"^(\d{5})\.\d\|")
    out: List[str] = []
    cur_frame: Optional[int] = None
    for i, ln in enumerate(text.splitlines(), 1):
        m = frame_re.match(ln)
        if m:
            cur_frame = int(m.group(1))
        if cur_frame is not None and lo <= cur_frame <= hi:
            out.append(f"{i:5d}: {ln}")
    return "\n".join(out) if out else f"(no lines in frames {lo}..{hi} in {logs[0].name})"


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
    ignore_before: float,
    quiet: bool = False,
) -> Tuple[int, Dict[str, Any]]:
    og_by_key: Dict[Tuple[str, int], TraceSample] = {}
    for s in og_samples:
        og_by_key[(s.bot, int(round(s.t * 10)))] = s
    nat_by_key: Dict[Tuple[str, int], TraceSample] = {}
    for s in nat_samples:
        nat_by_key[(s.bot, int(round(s.t * 10)))] = s

    all_ticks = sorted({k[1] for k in og_by_key} | {k[1] for k in nat_by_key})
    if not all_ticks:
        print("ERROR: No [AI_TRACE] samples found to compare.", file=sys.stderr)
        return 1, {}

    if not quiet:
        print(
            f"Samples: OG={len(og_samples)}, Native={len(nat_samples)}, "
            f"ticks={len(all_ticks)} ({all_ticks[0]/10:.2f}s..{all_ticks[-1]/10:.2f}s)"
        )
        print()

    summary: Dict[str, Any] = {
        "og_samples": len(og_samples),
        "native_samples": len(nat_samples),
        "ticks": len(all_ticks),
        "bots": {},
    }

    for bot in bot_names:
        if not quiet:
            print(f"==================== BOT: {bot} ====================")
            print(
                f"{'t':>5} | {'OG obj / target_cls':<34} | {'OG pos':<17} | "
                f"{'Native obj / target_cls':<34} | {'Native pos':<17} | {'dPos':>6}"
            )
            print("-" * 126)

        first_target_diff: Optional[Tuple[float, TraceSample, TraceSample]] = None
        first_post_startup_diff: Optional[Tuple[float, TraceSample, TraceSample]] = None
        first_pos_diff: Optional[Tuple[float, float, TraceSample, TraceSample]] = None
        max_d = 0.0
        dists: List[float] = []

        step_tenths = max(1, int(round(timeline_every * 10)))
        for tk in all_ticks:
            o = og_by_key.get((bot, tk))
            n = nat_by_key.get((bot, tk))
            if o is None or n is None:
                continue
            t_sec = tk / 10.0
            d = dist3(o.pos, n.pos)
            if d is not None:
                dists.append(d)
                if d > max_d:
                    max_d = d
                if first_pos_diff is None and d > pos_threshold:
                    first_pos_diff = (t_sec, d, o, n)

            # Ignore initial airborne OB_Respawn/OB_Landing frames before OG picks first real objective.
            if o.obj not in ("OB_Respawn", "OB_Landing", "none"):
                og_cls = o.target_cls or o.obj
                nat_cls = n.target_cls or n.obj
                t_dist = dist3(o.target, n.target)
                is_diff = og_cls != nat_cls and (t_dist is None or t_dist > 64.0)
                if is_diff:
                    if first_target_diff is None:
                        first_target_diff = (t_sec, o, n)
                    if first_post_startup_diff is None and t_sec >= ignore_before - 1e-6:
                        first_post_startup_diff = (t_sec, o, n)

            if not quiet and (
                tk % step_tenths == 0
                or (first_target_diff and abs(first_target_diff[0] - t_sec) < 1e-6)
                or (first_post_startup_diff and abs(first_post_startup_diff[0] - t_sec) < 1e-6)
            ):
                og_label = f"{o.obj}:{o.target_cls}" if o.target_cls else o.obj
                nat_label = f"{n.obj}:{n.target_cls}" if n.target_cls else n.obj
                d_str = f"{d:6.1f}" if d is not None else "   n/a"
                print(
                    f"{t_sec:5.2f} | {og_label[:34]:<34} | {fmt_short_pt(o.pos):<17} | "
                    f"{nat_label[:34]:<34} | {fmt_short_pt(n.pos):<17} | {d_str}"
                )

        mean_d = sum(dists) / len(dists) if dists else 0.0
        best_lag_s = 0.0
        lag_mean_d = mean_d
        min_pairs = min(40, len(dists))
        if min_pairs > 0:
            for lag_tenths in range(-30, 31):
                pair_dists: List[float] = []
                for tk in all_ticks:
                    o_lag = og_by_key.get((bot, tk + lag_tenths))
                    n_lag = nat_by_key.get((bot, tk))
                    if o_lag is not None and n_lag is not None:
                        d_lag = dist3(o_lag.pos, n_lag.pos)
                        if d_lag is not None:
                            pair_dists.append(d_lag)
                if len(pair_dists) >= min_pairs:
                    m_lag = sum(pair_dists) / len(pair_dists)
                    if m_lag < lag_mean_d:
                        lag_mean_d = m_lag
                        best_lag_s = lag_tenths / 10.0

        def avg_hspeed(samples: List[TraceSample]) -> float:
            vs = [
                math.hypot(s.vel[0], s.vel[1])
                for s in samples
                if s.bot == bot and s.t >= 1.5 and s.vel is not None
            ]
            return sum(vs) / len(vs) if vs else 0.0

        og_spd = avg_hspeed(og_samples)
        nat_spd = avg_hspeed(nat_samples)

        summary["bots"][bot] = {
            "matched_ticks": len(dists),
            "mean_dpos": round(mean_d, 2),
            "max_dpos": round(max_d, 2),
            "best_lag_s": round(best_lag_s, 2),
            "lag_mean_dpos": round(lag_mean_d, 2),
            "og_avg_speed": round(og_spd, 1),
            "native_avg_speed": round(nat_spd, 1),
            "first_div_t": round(first_target_diff[0], 2) if first_target_diff else None,
            "first_post_startup_div_t": round(first_post_startup_diff[0], 2) if first_post_startup_diff else None,
            "first_pos_drift_t": round(first_pos_diff[0], 2) if first_pos_diff else None,
        }

        if not quiet:
            print()
            print(
                f"Summary [{bot}]: matched_ticks={len(dists)}, mean_dPos={mean_d:.1f}u, "
                f"max_dPos={max_d:.1f}u, lagMean={lag_mean_d:.1f}u ({best_lag_s:+.1f}s), "
                f"spd=OG {og_spd:.0f}/Nat {nat_spd:.0f} u/s"
            )
            if first_target_diff:
                t_div, o, n = first_target_diff
                print(f"  First target divergence at t={t_div:.2f}s:")
                print(f"    OG    : obj={o.obj} cls={o.target_cls or '-'} target={fmt_short_pt(o.target)} wp={fmt_short_pt(o.wp)} pos={fmt_short_pt(o.pos)}")
                print(f"    Native: obj={n.obj} role={n.role} cls={n.target_cls or '-'} target={fmt_short_pt(n.target)} wp={fmt_short_pt(n.wp)} pos={fmt_short_pt(n.pos)}")
                if n.top:
                    print(f"    Native top scored: {n.top}")
                if first_post_startup_diff and abs(first_post_startup_diff[0] - t_div) > 1e-6:
                    t_ps, ops, nps = first_post_startup_diff
                    print(f"  First post-startup divergence (t>={ignore_before:.2f}s) at t={t_ps:.2f}s:")
                    print(f"    OG    : obj={ops.obj} cls={ops.target_cls or '-'} target={fmt_short_pt(ops.target)} wp={fmt_short_pt(ops.wp)} pos={fmt_short_pt(ops.pos)}")
                    print(f"    Native: obj={nps.obj} role={nps.role} cls={nps.target_cls or '-'} target={fmt_short_pt(nps.target)} wp={fmt_short_pt(nps.wp)} pos={fmt_short_pt(nps.pos)}")
                if show_og_log:
                    t_excerpt = first_post_startup_diff[0] if first_post_startup_diff else t_div
                    print(f"  --- OG CIdealWorld log excerpt ({bot}*.log around t={t_excerpt:.2f}s) ---")
                    print(extract_og_log_excerpt(cache_dir, bot, t_excerpt))
            else:
                print("  No target divergence detected!")
            if first_pos_diff:
                t_pd, d_pd, o, n = first_pos_diff
                print(f"  First position drift > {pos_threshold:.0f}u at t={t_pd:.2f}s (d={d_pd:.1f}u): OG={fmt_short_pt(o.pos)} vs Native={fmt_short_pt(n.pos)}")
            print()

    return 0, summary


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
    parser.add_argument("--pathing", default="og", choices=["og", "fasttrace", "recursive", "dijkstra"], help="ShineNative SHINE_AI_PATHING (default: og)")
    parser.add_argument("--legacy-og-bugs", action="store_true", help="Enable SHINE_AI_LEGACY_OG_BUGS=1 to simulate verified OG ShineEng.dll AI bugs")
    parser.add_argument("--no-pin-spawns", action="store_true", help="Do not pin ShineNative initial spawns to OG's landed spawns")
    parser.add_argument("--pin-airborne", action="store_true", help="Pin ShineNative to OG's initial t=1.10s airborne pose instead of landed pose")
    parser.add_argument("--ignore-before", type=float, default=1.4, help="Secondary post-startup divergence cutoff in seconds (default: 1.4)")
    parser.add_argument("--pos-threshold", type=float, default=48.0, help="Position drift alert threshold in units (default: 48)")
    parser.add_argument("--timeline-every", type=float, default=0.5, help="Print timeline row every N seconds (default: 0.5)")
    parser.add_argument("--no-og-log", action="store_true", help="Omit OG CIdealWorld .log excerpt")
    parser.add_argument("--dump-og-log", nargs=2, metavar=("BOT", "FRAMES"), help="Dump decoded OG CIdealWorld log for BOT over FRAMES (e.g. 0:10 or 4)")
    parser.add_argument("--cache-og", action="store_true", help="Reuse/populate cached deterministic OG Wine trace + logs")
    parser.add_argument("--og-cache-dir", type=Path, default=DEFAULT_OG_CACHE_DIR, help=f"OG cache root (default: {DEFAULT_OG_CACHE_DIR})")
    parser.add_argument("--build", action="store_true", help="Run cargo build --release --bin ShineNative before comparing")
    parser.add_argument("--json-out", type=Path, default=None, help="Write structured comparison summary JSON to path")
    parser.add_argument("--quiet", action="store_true", help="Suppress timeline/summary stdout (useful with --json-out)")
    parser.add_argument("--keep-dir", type=Path, default=None, help="Directory to save staged artifacts & logs instead of a temp dir")
    parser.add_argument("--shine-exe", type=Path, default=DEFAULT_SHINE_EXE)
    parser.add_argument("--shine-native", type=Path, default=DEFAULT_SHINE_NATIVE)
    parser.add_argument("--data", type=Path, default=DEFAULT_DATA_DIR)
    parser.add_argument("--timeout", type=int, default=60, help="Wine hard timeout in seconds (default: 60)")
    args = parser.parse_args()

    if args.build:
        if not args.quiet:
            print("Building ShineNative (--release)...")
        res = subprocess.run(
            ["cargo", "build", "--release", "--bin", "ShineNative"],
            cwd=str(REPO_ROOT),
            check=False,
        )
        if res.returncode != 0:
            return res.returncode

    for label, p in [("Shine.exe", args.shine_exe), ("ShineNative", args.shine_native), ("Data dir", args.data)]:
        if not p.exists():
            print(f"ERROR: {label} not found at {p}", file=sys.stderr)
            return 2

    stale = check_stale_binary(args.shine_native)
    if stale is not None and not args.quiet:
        print(
            f"WARNING: {args.shine_native.name} is older than {stale.relative_to(REPO_ROOT)} "
            f"(pass --build or run `cargo build --release --bin ShineNative`).",
            file=sys.stderr,
        )

    bots = [b.strip() for b in args.bots.split(";") if b.strip()]
    err = validate_bot_scripts(bots, args.data)
    if err:
        print(err, file=sys.stderr)
        return 2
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
        cached_og = False
        og_cache_entry: Optional[Path] = None
        if args.cache_og:
            key = compute_og_cache_key(args.map, args.mode, bots, args.duration, args.dt, args.rng, args.shine_exe)
            og_cache_entry = args.og_cache_dir / f"{args.map.lower()}_{args.mode}_{key}"

        if og_cache_entry is not None and (og_cache_entry / "og-trace.log").is_file() and (og_cache_entry / "og-trace.log").stat().st_size > 0:
            cached_og = True
            og_trace_path = og_cache_entry / "og-trace.log"
            cache_dir = og_cache_entry / "Cache"
            if not args.quiet:
                print(f"Using cached OG trace ({og_cache_entry.name})...")
            if args.keep_dir is not None:
                (stage / "Bin").mkdir(parents=True, exist_ok=True)
                shutil.copy2(og_trace_path, stage / "Bin" / "og-trace.log")
                if cache_dir.is_dir():
                    shutil.copytree(cache_dir, stage / "Data" / "Cache", dirs_exist_ok=True)
                og_trace_path = stage / "Bin" / "og-trace.log"
                cache_dir = stage / "Data" / "Cache"
        else:
            stage_og_dir(stage, args.shine_exe, args.data)
            if not args.quiet:
                print(
                    f"Running OG Shine.exe -dedicated ({args.map}, {args.mode}, dt={args.dt}, "
                    f"duration={args.duration}s, rng={args.rng})..."
                )
            og_trace_path, cache_dir = run_og(
                stage, args.map, args.mode, bots, args.duration, args.dt, args.rng, args.timeout
            )
            og_samples = parse_trace_file(og_trace_path)
            if not og_samples:
                print(f"ERROR: OG produced 0 [AI_TRACE] lines. Inspect {stage / 'Bin' / 'shine-rust.log'}.", file=sys.stderr)
                cleanup = False
                return 1
            if og_cache_entry is not None and og_trace_path.is_file():
                tmp_cache = args.og_cache_dir / f".tmp-{os.getpid()}-{og_cache_entry.name}"
                tmp_cache.mkdir(parents=True, exist_ok=True)
                shutil.copy2(og_trace_path, tmp_cache / "og-trace.log")
                if cache_dir.is_dir():
                    shutil.copytree(cache_dir, tmp_cache / "Cache", dirs_exist_ok=True)
                if og_cache_entry.exists():
                    shutil.rmtree(og_cache_entry, ignore_errors=True)
                tmp_cache.rename(og_cache_entry)

        og_samples = parse_trace_file(og_trace_path)
        if not og_samples:
            print(f"ERROR: OG produced 0 [AI_TRACE] lines. Inspect {stage / 'Bin' / 'shine-rust.log'}.", file=sys.stderr)
            cleanup = False
            return 1

        if args.dump_og_log:
            bot_q, frames_q = args.dump_og_log
            print(f"=== OG CIdealWorld log ({bot_q}, frames {frames_q}) ===")
            print(dump_og_log_frames(cache_dir, bot_q, frames_q))
            print()

        pin_spawns = None if args.no_pin_spawns else extract_initial_spawns(og_samples, bot_names, args.pin_airborne)
        if pin_spawns and not args.quiet:
            mode_lbl = "airborne" if args.pin_airborne else "landed"
            print(f"Pinning ShineNative spawns to OG {mode_lbl} positions: {pin_spawns}")

        native_trace_path = stage / "native-trace.log"
        if not args.quiet:
            legacy_lbl = ", legacy-og-bugs" if args.legacy_og_bugs else ""
            print(f"Running ShineNative --ai-trace (pathing={args.pathing}{legacy_lbl})...")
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
            legacy_og_bugs=args.legacy_og_bugs,
        )
        nat_samples = parse_trace_file(native_trace_path)
        if args.keep_dir is not None and not args.quiet:
            print(f"Artifacts saved in: {stage}")
            print(f"  OG trace    : {og_trace_path}")
            print(f"  Native trace: {native_trace_path}")
            print(f"  OG AI logs  : {cache_dir}")
            print()

        rc, summary = compare_traces(
            og_samples,
            nat_samples,
            bot_names,
            cache_dir,
            args.pos_threshold,
            args.timeline_every,
            not args.no_og_log,
            args.ignore_before,
            quiet=args.quiet,
        )
        if args.json_out is not None:
            summary["map"] = args.map
            summary["mode"] = args.mode
            summary["bots_spec"] = ";".join(bots)
            summary["duration"] = args.duration
            summary["dt"] = args.dt
            summary["rng"] = args.rng
            summary["pathing"] = args.pathing
            summary["cached_og"] = cached_og
            args.json_out.parent.mkdir(parents=True, exist_ok=True)
            args.json_out.write_text(json.dumps(summary, indent=2) + "\n", encoding="utf-8")
        return rc
    finally:
        if cleanup:
            shutil.rmtree(stage, ignore_errors=True)


if __name__ == "__main__":
    raise SystemExit(main())
