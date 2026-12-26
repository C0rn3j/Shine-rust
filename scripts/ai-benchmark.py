#!/usr/bin/env python3
"""Run a multi-map OG vs. ShineNative AI parity scorecard using cached OG Wine traces.

First run populates /tmp/shine-og-ai-cache (deterministic OG traces + CIdealWorld logs);
subsequent runs only re-execute ShineNative (~2s total for all 9 scenarios) and can diff
against a saved JSON baseline.
"""

from __future__ import annotations

import argparse
import concurrent.futures
import json
import os
import subprocess
import sys
import tempfile
import time
from pathlib import Path
from typing import Any, Dict, List, Optional


REPO_ROOT = Path(__file__).resolve().parent.parent
COMPARE_SCRIPT = REPO_ROOT / "scripts" / "compare-ai.py"

DEFAULT_SCENARIOS: List[Dict[str, Any]] = [
    {"id": "enter_dm", "map": "enter", "mode": "dm", "bots": "Baster t=1 s=0 n=Baster;LR300 t=2 s=0 n=LR300"},
    {"id": "Cross_dm", "map": "Cross", "mode": "dm", "bots": "Baster t=1 s=0 n=Baster;LR300 t=2 s=0 n=LR300"},
    {"id": "Requiem_tdm", "map": "Requiem", "mode": "tdm", "bots": "Baster t=1 s=0 n=Baster;LR300 t=2 s=0 n=LR300"},
    {"id": "Orcstone_dm", "map": "Orcstone", "mode": "dm", "bots": "Baster t=1 s=0 n=Baster;LR300 t=2 s=0 n=LR300"},
    {"id": "af_ctf", "map": "af", "mode": "ctf", "bots": "Baster t=1 s=0 n=Baster;LR300 t=2 s=0 n=LR300"},
    {
        "id": "dl_ctf_2v2",
        "map": "dl",
        "mode": "ctf",
        "bots": "LR300 t=1 s=0 m=kc_301f n=KC;LR300 t=1 s=0 m=LR300 n=LR300;Baster t=2 s=0 m=Ron n=Ron;Baster t=2 s=0 m=Paul n=Paul",
    },
    {
        "id": "Guards_ctf_2v2",
        "map": "Guards",
        "mode": "ctf",
        "bots": "LR300 t=1 s=0 m=kc_301f n=KC;LR300 t=1 s=0 m=LR300 n=LR300;Baster t=2 s=0 m=Ron n=Ron;Baster t=2 s=0 m=Paul n=Paul",
    },
    {"id": "dem_dom", "map": "dem_dom", "mode": "dom", "bots": "Baster t=1 s=0 n=Baster;LR300 t=2 s=0 n=LR300"},
    {"id": "tmm_dom", "map": "tmm_dom", "mode": "dom", "bots": "Baster t=1 s=0 n=Baster;LR300 t=2 s=0 n=LR300"},
]


def run_scenario(
    sc: Dict[str, Any],
    duration: float,
    dt: float,
    rng: str,
    pathing: str,
    cache_og: bool,
    og_cache_dir: Optional[Path],
    pin_airborne: bool,
    legacy_og_bugs: bool = False,
) -> Dict[str, Any]:
    with tempfile.NamedTemporaryFile(prefix=f"ai-bench-{sc['id']}-", suffix=".json", delete=False) as tf:
        json_path = Path(tf.name)
    try:
        cmd = [
            sys.executable,
            str(COMPARE_SCRIPT),
            "--map",
            sc["map"],
            "--mode",
            sc["mode"],
            "--bots",
            sc["bots"],
            "--duration",
            f"{duration:.3f}",
            "--dt",
            f"{dt}",
            "--rng",
            rng,
            "--pathing",
            pathing,
            "--quiet",
            "--json-out",
            str(json_path),
        ]
        if cache_og:
            cmd.append("--cache-og")
        if og_cache_dir is not None:
            cmd.extend(["--og-cache-dir", str(og_cache_dir)])
        if pin_airborne:
            cmd.append("--pin-airborne")
        if legacy_og_bugs:
            cmd.append("--legacy-og-bugs")

        t0 = time.monotonic()
        res = subprocess.run(cmd, capture_output=True, text=True, check=False)
        elapsed = time.monotonic() - t0
        if res.returncode != 0 or not json_path.is_file() or json_path.stat().st_size == 0:
            return {
                "id": sc["id"],
                "map": sc["map"],
                "mode": sc["mode"],
                "error": (res.stderr or res.stdout or f"exit {res.returncode}").strip(),
                "elapsed_s": round(elapsed, 2),
            }
        data = json.loads(json_path.read_text(encoding="utf-8"))
        data["id"] = sc["id"]
        data["elapsed_s"] = round(elapsed, 2)
        return data
    finally:
        json_path.unlink(missing_ok=True)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--maps", default="", help="Comma-separated filter matching scenario id or map name (e.g. enter,Cross,af)")
    parser.add_argument("--duration", type=float, default=12.0, help="Match duration in seconds (default: 12.0)")
    parser.add_argument("--dt", type=float, default=0.05, help="Fixed simulation step (default: 0.05)")
    parser.add_argument("--rng", default="const:16383", help="RNG mode (default: const:16383)")
    parser.add_argument("--pathing", default="og", choices=["og", "fasttrace", "recursive", "dijkstra"], help="ShineNative pathing mode (default: og)")
    parser.add_argument("--legacy-og-bugs", action="store_true", help="Pass --legacy-og-bugs (SHINE_AI_LEGACY_OG_BUGS=1) to compare-ai.py")
    parser.add_argument("--no-cache", action="store_true", help="Force fresh OG Wine runs instead of using --cache-og")
    parser.add_argument(
        "-j",
        "--jobs",
        type=int,
        default=0,
        help="Parallel worker count (default: 0 = auto: cpu_count when cached, 1 with --no-cache)",
    )
    parser.add_argument("--og-cache-dir", type=Path, default=None, help="Custom OG cache directory")
    parser.add_argument("--pin-airborne", action="store_true", help="Pass --pin-airborne to compare-ai.py")
    parser.add_argument("--build", action="store_true", help="Build ShineNative (--release) once before running")
    parser.add_argument("--save-baseline", type=Path, default=None, help="Write benchmark results JSON to path")
    parser.add_argument("--diff-baseline", type=Path, default=None, help="Compare against a saved baseline JSON")
    parser.add_argument(
        "--fail-on-regression",
        type=float,
        default=None,
        help="Exit non-zero if any bot's mean_dPos regresses by more than N units vs --diff-baseline",
    )
    args = parser.parse_args()

    if args.build:
        print("Building ShineNative (--release)...")
        res = subprocess.run(["cargo", "build", "--release", "--bin", "ShineNative"], cwd=str(REPO_ROOT), check=False)
        if res.returncode != 0:
            return res.returncode

    scenarios = DEFAULT_SCENARIOS
    if args.maps.strip():
        wanted = {m.strip().lower() for m in args.maps.split(",") if m.strip()}
        scenarios = [s for s in DEFAULT_SCENARIOS if s["id"].lower() in wanted or s["map"].lower() in wanted]
        if not scenarios:
            print(f"ERROR: --maps={args.maps!r} matched 0 scenarios.", file=sys.stderr)
            return 2

    baseline_by_id: Dict[str, Dict[str, Any]] = {}
    if args.diff_baseline is not None:
        if not args.diff_baseline.is_file():
            print(f"ERROR: baseline file not found: {args.diff_baseline}", file=sys.stderr)
            return 2
        raw = json.loads(args.diff_baseline.read_text(encoding="utf-8"))
        for row in raw.get("scenarios", []):
            baseline_by_id[row["id"]] = row

    jobs = args.jobs if args.jobs > 0 else (1 if args.no_cache else min(len(scenarios), os.cpu_count() or 4))

    compare_mod = None
    if not args.no_cache:
        import importlib.util
        spec = importlib.util.spec_from_file_location("compare_ai", COMPARE_SCRIPT)
        if spec is not None and spec.loader is not None:
            mod = importlib.util.module_from_spec(spec)
            sys.modules["compare_ai"] = mod
            spec.loader.exec_module(mod)
            compare_mod = mod

    def is_cached(sc: Dict[str, Any]) -> bool:
        if compare_mod is None:
            return False
        cache_root = args.og_cache_dir if args.og_cache_dir is not None else compare_mod.DEFAULT_OG_CACHE_DIR
        bots = [b.strip() for b in sc["bots"].split(";") if b.strip()]
        key = compare_mod.compute_og_cache_key(
            sc["map"], sc["mode"], bots, args.duration, args.dt, args.rng, compare_mod.DEFAULT_SHINE_EXE
        )
        trace = cache_root / f"{sc['map'].lower()}_{sc['mode']}_{key}" / "og-trace.log"
        return trace.is_file() and trace.stat().st_size > 0

    t_total = time.monotonic()
    results_by_idx: Dict[int, Dict[str, Any]] = {}
    cached_indices: List[int] = []
    uncached_indices: List[int] = []
    for i, sc in enumerate(scenarios):
        (cached_indices if is_cached(sc) else uncached_indices).append(i)

    # Run OG Wine cache misses sequentially so parallel Wine processes never collide.
    for i in uncached_indices:
        results_by_idx[i] = run_scenario(
            scenarios[i],
            args.duration,
            args.dt,
            args.rng,
            args.pathing,
            cache_og=not args.no_cache,
            og_cache_dir=args.og_cache_dir,
            pin_airborne=args.pin_airborne,
            legacy_og_bugs=args.legacy_og_bugs,
        )

    if jobs <= 1 or len(cached_indices) <= 1:
        for i in cached_indices:
            results_by_idx[i] = run_scenario(
                scenarios[i],
                args.duration,
                args.dt,
                args.rng,
                args.pathing,
                cache_og=not args.no_cache,
                og_cache_dir=args.og_cache_dir,
                pin_airborne=args.pin_airborne,
                legacy_og_bugs=args.legacy_og_bugs,
            )
    else:
        with concurrent.futures.ThreadPoolExecutor(max_workers=jobs) as pool:
            futs = {
                i: pool.submit(
                    run_scenario,
                    scenarios[i],
                    args.duration,
                    args.dt,
                    args.rng,
                    args.pathing,
                    cache_og=not args.no_cache,
                    og_cache_dir=args.og_cache_dir,
                    pin_airborne=args.pin_airborne,
                    legacy_og_bugs=args.legacy_og_bugs,
                )
                for i in cached_indices
            }
            for i, f in futs.items():
                results_by_idx[i] = f.result()

    results = [results_by_idx[i] for i in range(len(scenarios))]
    total_s = time.monotonic() - t_total

    hdr = f"{'Scenario':<15} | {'Bot':<7} | {'OG/Nat':<9} | {'mean_dPos':>9} | {'lagMean':>8} | {'lag':>6} | {'max_dPos':>8} | {'spd OG/N':>9} | {'postDiv':>7} | {'OG':>4} | {'Time':>5}"
    if baseline_by_id:
        hdr += f" | {'delta':>8} | {'lagD':>8}"
    print(hdr)
    print("-" * len(hdr))

    errors = 0
    regressions: List[str] = []
    all_means: List[float] = []
    all_lag_means: List[float] = []
    for r in results:
        if "error" in r:
            errors += 1
            print(f"{r['id']:<15} | ERROR: {r['error']}")
            continue
        samples_str = f"{r['og_samples']}/{r['native_samples']}"
        og_src = "hit" if r.get("cached_og") else "run"
        base_r = baseline_by_id.get(r["id"], {})
        base_bots = base_r.get("bots", {})
        for idx, (bot, stats) in enumerate(r["bots"].items()):
            sc_col = r["id"] if idx == 0 else ""
            samp_col = samples_str if idx == 0 else ""
            og_col = og_src if idx == 0 else ""
            t_col = f"{r['elapsed_s']:.1f}s" if idx == 0 else ""
            mean_d = stats["mean_dpos"]
            lag_mean = stats.get("lag_mean_dpos", mean_d)
            best_lag = stats.get("best_lag_s", 0.0)
            spd_str = f"{stats.get('og_avg_speed', 0.0):3.0f}/{stats.get('native_avg_speed', 0.0):3.0f}"
            all_means.append(mean_d)
            all_lag_means.append(lag_mean)
            post_div = f"{stats['first_post_startup_div_t']:.1f}s" if stats.get("first_post_startup_div_t") is not None else "none"
            line = (
                f"{sc_col:<15} | {bot:<7} | {samp_col:<9} | {mean_d:8.1f}u | "
                f"{lag_mean:7.1f}u | {best_lag:+5.1f}s | {stats['max_dpos']:7.1f}u | "
                f"{spd_str:>9} | {post_div:>7} | {og_col:>4} | {t_col:>5}"
            )
            if baseline_by_id:
                if bot in base_bots:
                    delta = mean_d - base_bots[bot]["mean_dpos"]
                    line += f" | {delta:+7.1f}u"
                    if "lag_mean_dpos" in base_bots[bot]:
                        lag_delta = lag_mean - base_bots[bot]["lag_mean_dpos"]
                        line += f" | {lag_delta:+7.1f}u"
                    else:
                        line += f" | {'n/a':>8}"
                    if args.fail_on_regression is not None and delta > args.fail_on_regression:
                        regressions.append(f"{r['id']}/{bot}: {delta:+.1f}u")
                else:
                    line += f" | {'n/a':>8} | {'n/a':>8}"
            print(line)

    overall_mean = sum(all_means) / len(all_means) if all_means else 0.0
    overall_lag_mean = sum(all_lag_means) / len(all_lag_means) if all_lag_means else 0.0
    print("-" * len(hdr))
    print(
        f"Scenarios: {len(results)} ({errors} errors), bot-tracks: {len(all_means)}, "
        f"overall mean_dPos: {overall_mean:.1f}u, overall lagMean: {overall_lag_mean:.1f}u, "
        f"wall time: {total_s:.1f}s"
    )

    if args.save_baseline is not None:
        args.save_baseline.parent.mkdir(parents=True, exist_ok=True)
        payload = {
            "duration": args.duration,
            "dt": args.dt,
            "rng": args.rng,
            "pathing": args.pathing,
            "overall_mean_dpos": round(overall_mean, 2),
            "overall_lag_mean_dpos": round(overall_lag_mean, 2),
            "scenarios": results,
        }
        args.save_baseline.write_text(json.dumps(payload, indent=2) + "\n", encoding="utf-8")
        print(f"Saved baseline to {args.save_baseline}")

    if errors:
        return 1
    if regressions:
        print(f"REGRESSIONS (> +{args.fail_on_regression:.1f}u): {', '.join(regressions)}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
