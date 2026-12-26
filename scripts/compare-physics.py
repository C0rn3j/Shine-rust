#!/usr/bin/env python3
"""Compare player and elevator/mover physics between OG Shine.exe (-dedicated) and ShineNative."""

from __future__ import annotations

import argparse
import csv
import gzip
import hashlib
import json
import math
import os
import re
import runpy
import shutil
import subprocess
import tempfile
import time
from dataclasses import dataclass
from pathlib import Path
from typing import Dict, List, Optional, Tuple


AI = runpy.run_path(str(Path(__file__).with_name("compare-ai.py")))
ROOT: Path = AI["REPO_ROOT"]
ENGINE_SHA256 = "0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70"


@dataclass
class Segment:
    duration: float
    fwd: int
    side: int
    up: int
    yaw: float
    pitch: float
    buttons: int


@dataclass
class Case:
    case_id: int
    pos: Tuple[float, float, float]
    vel: Tuple[float, float, float]
    yaw: float
    pitch: float
    grounded: int
    watch: List[str]
    segments: List[Segment]
    raw_lines: List[str]


def seg_ticks(duration: float, dt: float) -> int:
    return int(max(1.0, round(duration / dt)))


def parse_buttons(token: str) -> int:
    if token.lower().startswith("0x"):
        val = int(token, 16)
    else:
        val = int(token)
    if not (0 <= val <= 0xFFFF):
        raise ValueError(f"buttons out of u16 range: {token}")
    return val


def parse_scenarios(path: Path) -> List[Case]:
    cases: List[Case] = []
    seen = set()
    current: Optional[Case] = None

    for line_no, raw in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        stripped = raw.split("#", 1)[0].strip()
        if not stripped:
            continue
        toks = stripped.split()
        head = toks[0]
        if head == "case":
            if current is not None:
                if not current.segments:
                    raise ValueError(f"case {current.case_id} has no seg lines")
                cases.append(current)
            if len(toks) < 12 or toks[2] != "start":
                raise ValueError(f"{path}:{line_no}: invalid case header: {stripped}")
            cid = int(toks[1])
            if cid <= 0 or cid in seen:
                raise ValueError(f"{path}:{line_no}: invalid or duplicate case id {cid}")
            seen.add(cid)
            vals = [float(t) for t in toks[3:11]]
            if not all(math.isfinite(v) for v in vals):
                raise ValueError(f"{path}:{line_no}: non-finite start value")
            if toks[11] not in ("0", "1"):
                raise ValueError(f"{path}:{line_no}: grounded must be 0 or 1")
            watch: List[str] = []
            if len(toks) > 12:
                if len(toks) != 14 or toks[12] != "watch":
                    raise ValueError(f"{path}:{line_no}: expected optional 'watch <list>'")
                watch = [w.strip().lower() for w in toks[13].split(",") if w.strip()]
            current = Case(
                case_id=cid,
                pos=(vals[0], vals[1], vals[2]),
                vel=(vals[3], vals[4], vals[5]),
                yaw=vals[6],
                pitch=vals[7],
                grounded=int(toks[11]),
                watch=watch,
                segments=[],
                raw_lines=[stripped],
            )
        elif head == "seg":
            if current is None:
                raise ValueError(f"{path}:{line_no}: seg before case")
            if len(toks) != 8:
                raise ValueError(f"{path}:{line_no}: seg expects 7 args")
            dur = float(toks[1])
            if not math.isfinite(dur) or dur <= 0:
                raise ValueError(f"{path}:{line_no}: invalid duration {toks[1]}")
            fwd, side, up = int(toks[2]), int(toks[3]), int(toks[4])
            if any(not (-127 <= a <= 127) for a in (fwd, side, up)):
                raise ValueError(f"{path}:{line_no}: axis out of -127..127")
            yaw, pitch = float(toks[5]), float(toks[6])
            if not (math.isfinite(yaw) and math.isfinite(pitch)):
                raise ValueError(f"{path}:{line_no}: non-finite angle")
            buttons = parse_buttons(toks[7])
            current.segments.append(Segment(dur, fwd, side, up, yaw, pitch, buttons))
            current.raw_lines.append(stripped)
        else:
            raise ValueError(f"{path}:{line_no}: unknown directive {head!r}")

    if current is not None:
        if not current.segments:
            raise ValueError(f"case {current.case_id} has no seg lines")
        cases.append(current)
    if not cases:
        raise ValueError(f"{path}: empty scenario file")
    return cases


def read_text_maybe_gz(path: Path) -> str:
    if path.suffix == ".gz":
        return gzip.decompress(path.read_bytes()).decode("utf-8")
    return path.read_text(encoding="utf-8")


def read_actor_csv(path: Path) -> Dict[Tuple[int, int], dict]:
    rows: Dict[Tuple[int, int], dict] = {}
    text = read_text_maybe_gz(path)
    for line_no, r in enumerate(csv.reader(text.splitlines()), 1):
        if len(r) != 16:
            raise ValueError(f"{path}:{line_no}: expected 16 actor cols, got {len(r)}: {r}")
        cid, tick = int(r[0]), int(r[1])
        vals = [float(x) for x in (r[2], r[3], r[4], r[5], r[6], r[7], r[8], r[9], r[14], r[15])]
        if not all(math.isfinite(v) for v in vals):
            raise ValueError(f"{path}:{line_no}: non-finite actor value")
        rows[(cid, tick)] = {
            "server_time": vals[0],
            "dt": vals[1],
            "pos": (vals[2], vals[3], vals[4]),
            "vel": (vals[5], vals[6], vals[7]),
            "on_ground": int(r[10]),
            "ground_ent": int(r[11]),
            "water_level": int(r[12]),
            "pm_flags": int(r[13]),
            "pm_time": vals[8],
            "health": vals[9],
        }
    return rows


def read_movers_csv(path: Path) -> Dict[Tuple[int, int, str], dict]:
    rows: Dict[Tuple[int, int, str], dict] = {}
    text = read_text_maybe_gz(path)
    for line_no, r in enumerate(csv.reader(text.splitlines()), 1):
        if len(r) != 13:
            raise ValueError(f"{path}:{line_no}: expected 13 mover cols, got {len(r)}: {r}")
        cid, tick = int(r[0]), int(r[1])
        model = r[3].lower()
        vals = [float(x) for x in (r[2], r[6], r[7], r[8], r[9], r[10], r[11])]
        if not all(math.isfinite(v) for v in vals):
            raise ValueError(f"{path}:{line_no}: non-finite mover value")
        rows[(cid, tick, model)] = {
            "server_time": vals[0],
            "model": model,
            "classname": r[4],
            "targetname": r[5],
            "pos": (vals[1], vals[2], vals[3]),
            "vel": (vals[4], vals[5], vals[6]),
            "move_state": int(r[12]),
        }
    return rows


def compare_case(
    case: Case,
    dt: float,
    og_actor: Dict[Tuple[int, int], dict],
    nat_actor: Dict[Tuple[int, int], dict],
    og_movers: Dict[Tuple[int, int, str], dict],
    nat_movers: Dict[Tuple[int, int, str], dict],
    pos_tol: float,
    vel_tol: float,
    mover_tol: float,
) -> dict:
    expected_ticks = sum(seg_ticks(s.duration, dt) for s in case.segments) + 1
    cid = case.case_id

    actor_first_diff = None
    actor_max_pos = 0.0
    actor_max_vel = 0.0
    ground_mismatches = 0
    water_mismatches = 0
    health_mismatches = 0
    missing_actor = 0

    for tick in range(expected_ticks):
        a = og_actor.get((cid, tick))
        b = nat_actor.get((cid, tick))
        if a is None or b is None:
            missing_actor += 1
            if actor_first_diff is None:
                actor_first_diff = {"tick": tick, "reason": "missing", "og": a, "native": b}
            continue
        dp = math.dist(a["pos"], b["pos"])
        dv = math.dist(a["vel"], b["vel"])
        actor_max_pos = max(actor_max_pos, dp)
        actor_max_vel = max(actor_max_vel, dv)
        g_bad = a["on_ground"] != b["on_ground"]
        w_bad = a["water_level"] != b["water_level"]
        h_bad = abs(a["health"] - b["health"]) > 0.01
        if g_bad:
            ground_mismatches += 1
        if w_bad:
            water_mismatches += 1
        if h_bad:
            health_mismatches += 1
        if actor_first_diff is None and (dp > pos_tol or dv > vel_tol or g_bad or w_bad or h_bad):
            actor_first_diff = {
                "tick": tick,
                "t_rel": round(tick * dt, 5),
                "dp": dp,
                "dv": dv,
                "og": a,
                "native": b,
            }

    mover_models = sorted(
        {m for (c, _t, m) in og_movers if c == cid} | {m for (c, _t, m) in nat_movers if c == cid}
    )
    mover_first_diff = None
    mover_max_pos = 0.0
    mover_max_vel = 0.0
    mover_state_mismatches = 0
    missing_movers = 0

    for tick in range(expected_ticks):
        for model in mover_models:
            a = og_movers.get((cid, tick, model))
            b = nat_movers.get((cid, tick, model))
            if a is None or b is None:
                missing_movers += 1
                if mover_first_diff is None:
                    mover_first_diff = {
                        "tick": tick,
                        "model": model,
                        "reason": "missing",
                        "og": a,
                        "native": b,
                    }
                continue
            dp = math.dist(a["pos"], b["pos"])
            dv = math.dist(a["vel"], b["vel"])
            mover_max_pos = max(mover_max_pos, dp)
            mover_max_vel = max(mover_max_vel, dv)
            s_bad = a["move_state"] != b["move_state"]
            if s_bad:
                mover_state_mismatches += 1
            if mover_first_diff is None and (dp > mover_tol or dv > mover_tol or s_bad):
                mover_first_diff = {
                    "tick": tick,
                    "t_rel": round(tick * dt, 5),
                    "model": model,
                    "dp": dp,
                    "dv": dv,
                    "og": a,
                    "native": b,
                }

    failed = (actor_first_diff is not None) or (mover_first_diff is not None)
    return {
        "case_id": cid,
        "ticks": expected_ticks,
        "watch_models": mover_models,
        "actor_max_pos_err": actor_max_pos,
        "actor_max_vel_err": actor_max_vel,
        "ground_mismatches": ground_mismatches,
        "water_mismatches": water_mismatches,
        "health_mismatches": health_mismatches,
        "missing_actor": missing_actor,
        "actor_first_diff": actor_first_diff,
        "mover_max_pos_err": mover_max_pos,
        "mover_max_vel_err": mover_max_vel,
        "mover_state_mismatches": mover_state_mismatches,
        "missing_movers": missing_movers,
        "mover_first_diff": mover_first_diff,
        "failed": failed,
    }


def sha256_file(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def capture_og_rate(
    stage: Path,
    map_name: str,
    cases: List[Case],
    dt: float,
    out_actor: Path,
    out_movers: Path,
    log_path: Path,
) -> None:
    folder = stage / "Bin"
    actor_chunks: List[bytes] = []
    mover_chunks: List[bytes] = []
    logs: List[str] = []

    for case in cases:
        scen_file = folder / "physics_case.txt"
        scen_file.write_text("\n".join(case.raw_lines) + "\n", encoding="utf-8")
        actor_tmp = folder / "og.actor.csv"
        movers_tmp = folder / "og.movers.csv"
        actor_tmp.unlink(missing_ok=True)
        movers_tmp.unlink(missing_ok=True)

        total_dur = sum(s.duration for s in case.segments)
        max_frames = int(10 + (6.0 + total_dur) / dt)
        env = {
            k: v
            for k, v in os.environ.items()
            if k not in ("DISPLAY", "WAYLAND_DISPLAY") and not k.startswith("SHINE_")
        }
        env.update(
            WINEPREFIX=str(stage / "wineprefix"),
            WINEDLLOVERRIDES="winedbg.exe=d;mscoree,mshtml=",
            WINEDEBUG="-all",
            SHINE_DETERMINISTIC_RNG="const:16383",
            SHINE_FIXED_DT=str(dt),
            SHINE_MAX_FRAMES=str(max_frames),
            SHINE_STARTUP_CMDS=f"sv_GameType DM; lev {map_name} Deathmatch",
            SHINE_PHYSICS_SCENARIO="physics_case.txt",
            SHINE_PHYSICS_TRACE_OG="og",
        )
        res = None
        for attempt in range(5):
            actor_tmp.unlink(missing_ok=True)
            movers_tmp.unlink(missing_ok=True)
            res = subprocess.run(
                ["wine", "Shine.exe", "-dedicated"],
                cwd=folder,
                env=env,
                capture_output=True,
                text=True,
                timeout=90,
                check=False,
            )
            combined = f"{res.stdout}{res.stderr}"
            if (
                res.returncode == 0
                and "overflowed its stack" not in combined
                and actor_tmp.is_file()
                and movers_tmp.is_file()
            ):
                break
            logs.append(f"=== case {case.case_id} attempt={attempt+1} exit={res.returncode} (retrying) ===\n{combined}")
            time.sleep(0.5)
        else:
            log_path.write_text("\n".join(logs), encoding="utf-8")
            raise RuntimeError(
                f"OG physics capture failed on case {case.case_id} (exit {res.returncode}); see {log_path}"
            )
        logs.append(f"=== case {case.case_id} exit={res.returncode} ===\n{res.stdout}{res.stderr}")
        actor_chunks.append(actor_tmp.read_bytes())
        mover_chunks.append(movers_tmp.read_bytes())

    log_path.write_text("\n".join(logs), encoding="utf-8")
    out_actor.write_bytes(b"".join(actor_chunks))
    out_movers.write_bytes(b"".join(mover_chunks))


def build_identity(map_name: str, scenarios_path: Path, rates: List[int]) -> dict:
    return {
        "map": map_name.lower(),
        "scenarios_sha256": sha256_file(scenarios_path),
        "engine_sha256": ENGINE_SHA256,
        "rates": rates,
    }


def main() -> int:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--map", required=True)
    p.add_argument("--scenarios", type=Path, required=True)
    p.add_argument("--rates", default="20,60,120")
    p.add_argument("--repeat", type=int, default=2)
    p.add_argument("--pos-tol", type=float, default=0.01)
    p.add_argument("--vel-tol", type=float, default=0.01)
    p.add_argument("--mover-tol", type=float, default=0.01)
    p.add_argument("--reference", type=Path, help="Read compressed OG references without Wine")
    p.add_argument("--save-reference", type=Path, help="Save compressed OG references + identity.json")
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--report-only", action="store_true", help="Exit 0 even if diffs are found")
    p.add_argument("--data", type=Path, default=AI["DEFAULT_DATA_DIR"])
    p.add_argument("--native", type=Path, default=AI["DEFAULT_SHINE_NATIVE"])
    p.add_argument("--exe", type=Path, default=AI["DEFAULT_SHINE_EXE"])
    args = p.parse_args()

    rates = [int(x) for x in args.rates.split(",") if x.strip()]
    if (
        not re.fullmatch(r"[a-zA-Z0-9_-]+", args.map)
        or not rates
        or not all(10 <= hz <= 500 for hz in rates)
        or args.repeat < 1
    ):
        p.error("invalid map, rates, or repeat count")

    cases = parse_scenarios(args.scenarios)
    out = args.out
    out.mkdir(parents=True, exist_ok=True)
    identity = build_identity(args.map, args.scenarios, rates)

    if args.reference is not None:
        ref_id_path = args.reference / "identity.json"
        if not ref_id_path.is_file():
            raise RuntimeError(f"missing reference identity: {ref_id_path}")
        ref_id = json.loads(ref_id_path.read_text(encoding="utf-8"))
        for k in ("map", "scenarios_sha256", "engine_sha256"):
            if ref_id.get(k) != identity[k]:
                raise RuntimeError(
                    f"reference identity mismatch for {k}: ref={ref_id.get(k)!r} cur={identity[k]!r}"
                )
        for hz in rates:
            if hz not in ref_id.get("rates", []):
                raise RuntimeError(f"rate {hz}Hz missing from reference {ref_id.get('rates')}")

    if args.save_reference is not None:
        args.save_reference.mkdir(parents=True, exist_ok=True)

    results: Dict[str, dict] = {}
    with tempfile.TemporaryDirectory(prefix="shine-phys-stage-") as stage_tmp:
        stage = Path(stage_tmp)
        data_dir = args.data
        if args.reference is None:
            AI["stage_og_dir"](stage, args.exe, args.data)
            data_dir = stage / "Data"

        for hz in rates:
            dt = 1.0 / hz
            if args.reference is not None:
                og_actor_path = args.reference / f"og-{hz}.actor.csv.gz"
                og_movers_path = args.reference / f"og-{hz}.movers.csv.gz"
            else:
                og_actor_path = out / f"og-{hz}.actor.csv"
                og_movers_path = out / f"og-{hz}.movers.csv"
                capture_og_rate(
                    stage,
                    args.map,
                    cases,
                    dt,
                    og_actor_path,
                    og_movers_path,
                    out / f"og-{hz}.log",
                )
                first_actor = og_actor_path.read_bytes()
                first_movers = og_movers_path.read_bytes()
                for rep in range(2, args.repeat + 1):
                    rep_actor = out / f"og-{hz}.rep{rep}.actor.csv"
                    rep_movers = out / f"og-{hz}.rep{rep}.movers.csv"
                    capture_og_rate(
                        stage,
                        args.map,
                        cases,
                        dt,
                        rep_actor,
                        rep_movers,
                        out / f"og-{hz}.rep{rep}.log",
                    )
                    if rep_actor.read_bytes() != first_actor or rep_movers.read_bytes() != first_movers:
                        raise RuntimeError(f"OG capture not byte-for-byte repeatable at {hz}Hz (rep {rep})")
                    rep_actor.unlink(missing_ok=True)
                    rep_movers.unlink(missing_ok=True)
                if args.save_reference is not None:
                    (args.save_reference / f"og-{hz}.actor.csv.gz").write_bytes(gzip.compress(first_actor))
                    (args.save_reference / f"og-{hz}.movers.csv.gz").write_bytes(gzip.compress(first_movers))

            nat_prefix = out / f"native-{hz}"
            subprocess.run(
                [
                    str(args.native.resolve()),
                    "--physics-trace",
                    str(args.scenarios.resolve()),
                    str(nat_prefix.resolve()),
                    str(data_dir.resolve()),
                    args.map,
                    str(dt),
                ],
                check=True,
                timeout=90,
            )

            og_actor = read_actor_csv(og_actor_path)
            og_movers = read_movers_csv(og_movers_path)
            nat_actor = read_actor_csv(Path(f"{nat_prefix}.actor.csv"))
            nat_movers = read_movers_csv(Path(f"{nat_prefix}.movers.csv"))

            for case in cases:
                key = f"{hz}Hz/case{case.case_id}"
                res = compare_case(
                    case,
                    dt,
                    og_actor,
                    nat_actor,
                    og_movers,
                    nat_movers,
                    args.pos_tol,
                    args.vel_tol,
                    args.mover_tol,
                )
                results[key] = res
                status = "FAIL" if res["failed"] else "PASS"
                print(
                    f"{key:14s} {status}  "
                    f"actor(maxΔp={res['actor_max_pos_err']:.5f} maxΔv={res['actor_max_vel_err']:.5f} "
                    f"gBad={res['ground_mismatches']})  "
                    f"mover(maxΔp={res['mover_max_pos_err']:.5f} maxΔv={res['mover_max_vel_err']:.5f} "
                    f"sBad={res['mover_state_mismatches']})"
                )

    if args.save_reference is not None:
        (args.save_reference / "identity.json").write_text(
            json.dumps(identity, indent=2) + "\n", encoding="utf-8"
        )
    (out / "identity.json").write_text(json.dumps(identity, indent=2) + "\n", encoding="utf-8")
    (out / "run.json").write_text(
        json.dumps(
            {
                "pos_tol": args.pos_tol,
                "vel_tol": args.vel_tol,
                "mover_tol": args.mover_tol,
                "rates": rates,
                "repeat": args.repeat,
            },
            indent=2,
        )
        + "\n",
        encoding="utf-8",
    )
    (out / "report.json").write_text(json.dumps(results, indent=2) + "\n", encoding="utf-8")

    failures = sum(1 for r in results.values() if r["failed"])
    print(f"{len(results)} comparisons, {failures} failures")
    if args.report_only:
        return 0
    return 1 if failures else 0


if __name__ == "__main__":
    raise SystemExit(main())
