"""Build the static progress site from versioned measurements, without game assets."""
import argparse
from collections import Counter
import csv
import hashlib
from html import escape
import json
from pathlib import Path
import re
from statistics import mean
import subprocess
import sys
import tempfile

from re_tracking import MILESTONES
from demo_presets import PRESETS, settings

ROOT = Path(__file__).resolve().parents[1]
PROGRESS = ROOT / "progress"
DECOMP_PROGRESS = ROOT / "decomp/progress.json"
REPO = "https://github.com/C0rn3j/Shine-rust"
MODES = {"playback": "Native playback", "render": "Original camera", "repeat": "Original repeat"}
DECOMP_STATUS_LABELS = {"match": "MATCH", "diff": "DIFF", "missing": "MISSING"}


def snapshot(report, revision):
    """Keep only reproducible capture settings and measurements from compare-demo.py."""
    data = {k: report[k] for k in ("sha256", "backend", "width", "height", "coronas")}
    data["demo"] = Path(report["demo"]).stem
    data["revision"] = revision
    if "original_rng" in report:
        if report["original_rng"] != "lcg:1":
            raise ValueError("Unexpected original RNG")
        data["original_rng"] = report["original_rng"]
    data["frames"] = {
        n: {mode: {k: row[mode]["pixels"][k] for k in ("changed_pixels", "mean_absolute_error", "max_delta")}
            for mode in MODES if mode in row}
        for n, row in report["frames"].items()
    }
    return data


def read_suite(directory, revision):
    suite = {}
    for preset in PRESETS:
        report = json.loads((directory / preset / "report.json").read_text())
        expected = settings(preset)[0]
        if (report.get("preset") != preset or report.get("settings") != expected
                or report["coronas"] != expected["coronas"]):
            raise ValueError(f"Unexpected settings for {preset}")
        data = snapshot(report, revision)
        frames = data.pop("frames")
        data.pop("coronas")
        if not suite:
            common = data
        if data != common:
            raise ValueError(f"Inconsistent capture metadata for {preset}")
        suite[preset] = dict(settings=expected, frames=frames)
    return dict(common, presets=suite)


def suite_results(data):
    suite = data["presets"]
    frame_ids = suite["high"]["frames"].keys()
    result = {}
    for preset in PRESETS:
        frames = suite[preset]["frames"]
        if frames.keys() != frame_ids or any(row.keys() != MODES.keys() for row in frames.values()):
            raise ValueError(f"Inconsistent frames or modes for {preset}")
        result[preset] = comparisons(dict(data, frames=frames))
    return result


def capture():
    revision = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
    with tempfile.TemporaryDirectory(prefix="shine-progress-") as tmp:
        output = Path(tmp) / "comparison"
        subprocess.run([sys.executable, "scripts/compare-demo.py", "--demo", "enter-sp-2bots",
                        "--frames", "0,30,50,660,740,1000", "--width", "1280", "--height", "720",
                        "--backend", "legacy", "--mode", "both", "--repeat", "--preset", "all",
                        "--out", str(output)], cwd=ROOT, check=True)
        return read_suite(output, revision)


def scores(pixels, area):
    changed = pixels["changed_pixels"]
    error = pixels["mean_absolute_error"]
    if area <= 0 or not 0 <= changed <= area or not 0 <= error <= 255:
        raise ValueError("Invalid screenshot measurements")
    return {"exact": 100 * (area - changed) / area, "similarity": 100 * (255 - error) / 255,
            "mae": error}


def comparisons(data):
    if not re.fullmatch("[0-9a-f]{40}", data["revision"]):
        raise ValueError("Supply the full commit hash of the captured build")
    demo = ROOT / "demos" / (Path(data["demo"]).name + ".sdm")
    if hashlib.sha256(demo.read_bytes()).hexdigest() != data["sha256"]:
        raise ValueError("Demo differs from the capture; refresh progress/demo.json")
    frames = data["frames"]
    if not frames or any(not re.fullmatch("[0-9]+", n) or not row.keys() & MODES.keys()
                         for n, row in frames.items()):
        raise ValueError("Empty or invalid comparison")
    result = {}
    for mode in MODES:
        if any(mode in row for row in frames.values()):
            rows = {n: scores(frames[n][mode], data["width"] * data["height"])
                    for n in sorted(frames, key=int)}
            result[mode] = {"frames": rows, "average": {
                key: mean(row[key] for row in rows.values()) for key in ("exact", "similarity", "mae")}}
    return result


def inventory(dll, manifest, directory=PROGRESS):
    def read(suffix):
        with (directory / f"{dll}{suffix}.csv").open(encoding="utf-8", newline="") as stream:
            return list(csv.DictReader(stream))

    functions = read("")
    reviews = read("-re")
    if not functions or Counter(r["address"] for r in functions) != Counter(r["address"] for r in reviews):
        raise ValueError(f"{dll}: refresh mismatched function and review inventories")
    entries = json.loads((PROGRESS / manifest).read_text())["functions"]
    if {int(k, 16) for k in entries} - {int(r["rva"], 16) for r in functions if r["rva"]}:
        raise ValueError(f"{dll}: manifest contains unknown functions")
    return {
        "functions": len(functions), "structures": len(read("-structs")), "enums": len(read("-enums")),
        "review": sum(r["priority"] == "review" for r in reviews),
        "milestones": {k: sum(r[k] in ("named", "verified") for r in reviews) for k in MILESTONES},
        "tracked": len(entries),
        **{key: Counter(entry[key] for entry in entries.values())
           for key in ("implementation", "verification", "deployment")},
    }


def percent(value):
    return "&gt;99.99%" if 99.995 <= value < 100 else f"{value:.2f}%"


def summary_svg(results, modules):
    average = results["high"]["playback"]["average"]
    # Keep the runtime DLL metric comparable across compiler and editor inventory updates.
    runtime = [v for name, v in modules.items() if not name.startswith(("ShineMap", "ShineRadiant"))]
    named = sum(v["milestones"]["identified"] for v in runtime)
    total = sum(v["functions"] for v in runtime)
    metrics = [("High · exact pixels", average["exact"]),
               ("High · RGB similarity", average["similarity"]),
               ("DLL functions named", 100 * named / total)]
    parts = ['<svg xmlns="http://www.w3.org/2000/svg" width="780" height="106" viewBox="0 0 780 106">',
             '<rect width="780" height="106" rx="10" fill="#17232d"/>',
             '<g font-family="sans-serif" fill="#eaf4fa">']
    for i, (label, value) in enumerate(metrics):
        x = i * 260 + 18
        parts.append(f'<text x="{x}" y="27" font-size="16">{label}</text>'
                     f'<text x="{x}" y="65" font-size="30" font-weight="bold">{percent(value)}</text>'
                     f'<rect x="{x}" y="82" width="224" height="6" rx="3" fill="#465867"/>'
                     f'<rect x="{x}" y="82" width="{2.24 * value:.2f}" height="6" rx="3" fill="#5ce0bc"/>')
    return "\n".join(parts + ["</g></svg>"])


def bar(value):
    return f'<progress max="100" value="{value}"></progress> {percent(value)}'


def table(headers, rows):
    head = "".join(f'<th scope="col">{label}</th>' for label in headers)
    body = "".join(f'<tr><th scope="row">{label}</th>' +
                   "".join(f"<td>{value}</td>" for value in cells) + "</tr>" for label, *cells in rows)
    return f'<div class="scroll"><table><thead><tr>{head}</tr></thead><tbody>{body}</tbody></table></div>'


def render(data, results, modules, has_decomp=False):
    revision = data["revision"]
    decomp_nav = ' · <a href="decomp/progress.html">Decomp progress</a>' if has_decomp else ""
    parts = [f"""<!doctype html>
<html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>Shine Rust · Progress</title>
<style>
:root{{color-scheme:light dark;--accent:light-dark(#007562,#5ce0bc)}}
body{{font:16px/1.5 system-ui;margin:auto;max-width:960px;padding:2rem 1rem}}
a,summary{{color:var(--accent)}}summary{{cursor:pointer;font-weight:bold;padding:.65rem 0}}
h1,h2{{line-height:1.2}}h2{{margin-top:2rem}}.scroll{{overflow:auto}}
table{{border-collapse:collapse;width:100%;font-variant-numeric:tabular-nums}}
td,th{{text-align:right;padding:.45rem .6rem;border-bottom:1px solid #8885;white-space:nowrap}}
th:first-child{{text-align:left}}thead{{background:#8882}}progress{{width:8rem;accent-color:var(--accent)}}
@media(max-width:680px){{progress{{display:none}}td,th{{padding:.4rem;font-size:.88rem}}}}
</style><body><main>
<a href="{REPO}">Shine Rust</a>{decomp_nav} · <a href="progress.json">Raw data</a>
<h1>Project progress</h1>
<img src="progress.svg" width="780" style="max-width:100%" alt="Summary of screenshot and naming metrics below">
<h2>Demo screenshot match</h2>
<p>{escape(data['demo'])} · {len(data['presets']['high']['frames'])} frames per preset · {data['width']} × {data['height']} ·
{escape(data['backend'])} OpenGL · original RNG: {escape(data.get('original_rng', 'uncontrolled'))} ·
capture baseline <a href="{REPO}/commit/{revision}">{revision[:7]}</a></p>"""]

    def metrics(label, row):
        return label, bar(row["exact"]), bar(row["similarity"]), f'{row["mae"]:.3f}'

    columns = ["Exact pixels", "RGB similarity", "RGB MAE"]
    parts.append(table(["Preset", "Comparison", *columns], [
        (preset.title(), *metrics(MODES[mode], results[preset][mode]["average"]))
        for mode in MODES for preset in PRESETS]))
    parts.append(f"""<p>Exact pixels have identical red, green and blue values. RGB similarity is
100 × (1 − MAE / 255), where MAE is the mean absolute channel error. Each frame has equal weight.</p>
<p>Native playback uses its own clock and camera. Original camera supplies the original view and time
to ShineNative. Original repeat checks reproducibility across two original runs.
<a href="{REPO}/blob/main/docs/DEMOS.md#what-each-comparison-measures">Capture method</a></p>""")
    def setting(key, value):
        if key == "world_detail":
            return ("High", "Medium", "Low")[value]
        return "On" if value else "Off"

    presets = data["presets"]
    parts.append("<details><summary>Requested graphics settings</summary>" +
                 table(["Setting", *(p.title() for p in PRESETS)], [
                     (escape(key.replace("_", " ").capitalize()),
                      *(setting(key, presets[p]["settings"][key]) for p in PRESETS))
                     for key in presets["high"]["settings"]]) + "</details>")
    for preset in PRESETS:
        parts.append(f"<details><summary>{preset.title()} by frame</summary>" +
                     table(["Frame", "Comparison", *columns], [
                         (n, *metrics(MODES[mode], row)) for mode, result in results[preset].items()
                         for n, row in result["frames"].items()]) + "</details>")

    parts.append("<h2>Reverse engineering</h2>")
    parts.append(table(["Program", "Functions", "Structures", "Enums", "For review"],
                       [(dll, v["functions"], v["structures"], v["enums"], v["review"])
                        for dll, v in modules.items()]))
    parts.append("""<p>Each milestone counts functions independently across the full inventory, including
compiler helpers. A name alone gives no assurance of correct behavior. Review counts use the
<code>review</code> priority in the exported inventories.</p>""")
    headers = ["Milestone", *modules]
    parts.append(table(headers, [
        ["Named or identified" if key == "identified" else key.replace("_", " ").capitalize().replace("Abi", "ABI"),
         *(f'{v["milestones"][key]:,} · {bar(100 * v["milestones"][key] / v["functions"])}'
           for v in modules.values())] for key in MILESTONES]))
    parts.append("""<h2>Rust implementation</h2>
<p>Tracked functions have a Rust manifest entry. Candidates, guards and bypasses count as tracked.
These counts cover the engine, renderer, map compilers and editor and cannot measure overall game completion.</p>""")
    parts.append(table(["Program", "Tracked / functions", "Tracked share", "Fully implemented"],
                       [(dll, f'{v["tracked"]} / {v["functions"]:,}', bar(100 * v["tracked"] / v["functions"]),
                         v["implementation"].get("fully_implemented", 0)) for dll, v in modules.items()]))
    for field in ("implementation", "verification", "deployment"):
        keys = sorted(set().union(*(v[field] for v in modules.values())))
        parts.append(table([field.title(), *modules], [
            [key.replace("_", " ").capitalize(), *(v[field].get(key, 0) for v in modules.values())]
            for key in keys]))
    parts.append(f'<p><a href="{REPO}/tree/main/progress">Inventories and counting rules</a></p></main></body></html>')
    return "\n".join(parts)


# ServerSpawnTemporaryEvent[WithParameter] branches past an early return
# into a second Ghidra body sharing the first body's 12-byte stack frame.
# Only join reviewed splits: containment alone can also mean a nested helper.
# (entry, continuation, exclusive end)
CODE_SPLITS = {
    "ShineEng": ((0x1005AB20, 0x1005AB32, 0x1005ABE7),
                 (0x1005ABF0, 0x1005AC02, 0x1005ACC1)),
}


def _code_inventory_details(dll, directory=PROGRESS):
    def read(suffix):
        with (directory / f"{dll}{suffix}.csv").open(encoding="utf-8", newline="") as stream:
            return list(csv.DictReader(stream))

    quality = read("-function-quality")
    reviews = read("-re")
    if not quality or Counter(r["address"] for r in quality) != Counter(r["address"] for r in reviews):
        raise ValueError(f"{dll}: refresh mismatched function-quality and review inventories")
    categories = {r["address"]: r["category"] for r in reviews}
    all_bytes = 0
    code_sizes = {}
    for row in quality:
        size = int(row["body_size"])
        if size < 0:
            raise ValueError(f"{dll}: negative body_size for {row['address']}")
        all_bytes += size
        if categories[row["address"]] == "unclassified":
            code_sizes[int(row["address"], 16)] = size
    for entry, continuation, end in CODE_SPLITS.get(dll, ()):
        if continuation not in code_sizes:
            continue  # Ghidra may already have merged the bodies.
        if code_sizes.get(entry) != continuation - entry or code_sizes[continuation] != end - continuation:
            raise ValueError(f"{dll}: review changed split function at {entry:#x}")
        code_sizes[entry] += code_sizes.pop(continuation)
    summary = {
        "all_functions": len(quality),
        "all_bytes": all_bytes,
        "code_functions": len(code_sizes),
        "code_bytes": sum(code_sizes.values()),
    }
    return summary, code_sizes


def code_inventory(dll, directory=PROGRESS):
    return _code_inventory_details(dll, directory)[0]


def _require_int(obj, key, minimum=0):
    value = obj.get(key)
    if not isinstance(value, int) or isinstance(value, bool) or value < minimum:
        raise ValueError(f"Invalid integer field {key!r}: {value!r}")
    return value


def _parse_va(value, name):
    if not isinstance(value, str) or not value.strip():
        raise ValueError(f"Invalid address {value!r} for {name!r}")
    try:
        va = int(value, 16)
    except ValueError as exc:
        raise ValueError(f"Invalid address {value!r} for {name!r}") from exc
    if va < 0:
        raise ValueError(f"Negative address {value!r} for {name!r}")
    return va


def load_decomp_progress(path, progress_dir=PROGRESS):
    raw = json.loads(Path(path).read_text(encoding="utf-8"))
    if raw.get("schema_version") != 1:
        raise ValueError(f"Unsupported decomp schema_version: {raw.get('schema_version')!r}")
    revision = raw.get("revision", "")
    if not isinstance(revision, str) or not re.fullmatch("[0-9a-f]{40}", revision):
        raise ValueError("Decomp progress revision must be a 40-char lowercase hex commit hash")
    raw_targets = raw.get("targets")
    if not isinstance(raw_targets, list) or not raw_targets:
        raise ValueError("Decomp progress must contain a non-empty targets list")

    targets = []
    totals = {
        "all_functions": 0,
        "all_bytes": 0,
        "code_functions": 0,
        "code_bytes": 0,
        "tracked_funcs": 0,
        "exact_funcs": 0,
        "exact_code_funcs": 0,
        "tracked_bytes": 0,
        "exact_bytes": 0,
        "exact_code_bytes": 0,
        "masked_bytes": 0,
        "unit_count": 0,
    }
    for target in raw_targets:
        sha256 = target.get("sha256", "")
        if not isinstance(sha256, str) or not re.fullmatch("[0-9a-f]{64}", sha256):
            raise ValueError(f"Invalid sha256 for target {target.get('name')!r}")
        inv_name = target.get("inventory") or target["name"]
        inv, code_sizes = _code_inventory_details(inv_name, progress_dir)
        split_sizes = {entry: end - entry for entry, _, end in CODE_SPLITS.get(inv_name, ())}
        units = []
        t_tracked_funcs = 0
        t_exact_funcs = 0
        t_tracked_bytes = 0
        t_exact_bytes = 0
        t_masked_bytes = 0
        matched_code_vas = set()
        for unit in target.get("units", []):
            funcs = []
            u_exact_funcs = 0
            u_tracked_bytes = 0
            u_exact_bytes = 0
            u_masked_bytes = 0
            for fn in unit.get("functions", []):
                va = _parse_va(fn.get("va"), fn.get("name"))
                orig_bytes = _require_int(fn, "orig_bytes", 0)
                comp_bytes = _require_int(fn, "comp_bytes", 0)
                raw_matched = _require_int(fn, "raw_matched_bytes", 0)
                masked_matched = _require_int(fn, "masked_matched_bytes", 0)
                reloc_bytes = _require_int(fn, "reloc_bytes", 0)
                if masked_matched > orig_bytes or raw_matched > orig_bytes:
                    raise ValueError(f"Matched bytes exceed orig_bytes for {fn.get('name')!r}")
                status = fn.get("status")
                if status not in DECOMP_STATUS_LABELS:
                    raise ValueError(f"Invalid status {status!r} for {fn.get('name')!r}")
                exact = bool(fn.get("exact"))
                if exact and status != "match":
                    raise ValueError(f"Inconsistent exact/status for {fn.get('name')!r}")
                u_tracked_bytes += orig_bytes
                u_masked_bytes += masked_matched
                if exact:
                    u_exact_funcs += 1
                    u_exact_bytes += orig_bytes
                    if va in code_sizes and orig_bytes >= split_sizes.get(va, 0):
                        matched_code_vas.add(va)
                funcs.append({
                    **fn,
                    "orig_bytes": orig_bytes,
                    "comp_bytes": comp_bytes,
                    "raw_matched_bytes": raw_matched,
                    "masked_matched_bytes": masked_matched,
                    "reloc_bytes": reloc_bytes,
                    "exact": exact,
                    "status": status,
                })
            u_tracked_funcs = len(funcs)
            t_tracked_funcs += u_tracked_funcs
            t_exact_funcs += u_exact_funcs
            t_tracked_bytes += u_tracked_bytes
            t_exact_bytes += u_exact_bytes
            t_masked_bytes += u_masked_bytes
            units.append({
                "source": unit["source"],
                "compiler": unit.get("compiler", "msvc6.4"),
                "flags": list(unit.get("flags", [])),
                "functions": funcs,
                "tracked_funcs": u_tracked_funcs,
                "exact_funcs": u_exact_funcs,
                "tracked_bytes": u_tracked_bytes,
                "exact_bytes": u_exact_bytes,
                "masked_bytes": u_masked_bytes,
                "exact_byte_pct": 100.0 * u_exact_bytes / u_tracked_bytes if u_tracked_bytes else 0.0,
                "masked_byte_pct": 100.0 * u_masked_bytes / u_tracked_bytes if u_tracked_bytes else 0.0,
            })

        t_exact_code_funcs = len(matched_code_vas)
        t_exact_code_bytes = sum(code_sizes[va] for va in matched_code_vas)
        t_entry = {
            "name": target["name"],
            "binary": target["binary"],
            "sha256": sha256,
            "image_base": target.get("image_base", ""),
            "config": target.get("config", ""),
            "inventory": inv_name,
            "inventory_totals": inv,
            "units": units,
            "unit_count": len(units),
            "tracked_funcs": t_tracked_funcs,
            "exact_funcs": t_exact_funcs,
            "exact_code_funcs": t_exact_code_funcs,
            "tracked_bytes": t_tracked_bytes,
            "exact_bytes": t_exact_bytes,
            "exact_code_bytes": t_exact_code_bytes,
            "masked_bytes": t_masked_bytes,
            "exact_code_pct": 100.0 * t_exact_code_bytes / inv["code_bytes"] if inv["code_bytes"] else 0.0,
            "exact_func_pct": 100.0 * t_exact_code_funcs / inv["code_functions"] if inv["code_functions"] else 0.0,
            "tracked_byte_pct": 100.0 * t_exact_bytes / t_tracked_bytes if t_tracked_bytes else 0.0,
        }
        targets.append(t_entry)
        totals["all_functions"] += inv["all_functions"]
        totals["all_bytes"] += inv["all_bytes"]
        totals["code_functions"] += inv["code_functions"]
        totals["code_bytes"] += inv["code_bytes"]
        totals["tracked_funcs"] += t_tracked_funcs
        totals["exact_funcs"] += t_exact_funcs
        totals["exact_code_funcs"] += t_exact_code_funcs
        totals["tracked_bytes"] += t_tracked_bytes
        totals["exact_bytes"] += t_exact_bytes
        totals["exact_code_bytes"] += t_exact_code_bytes
        totals["masked_bytes"] += t_masked_bytes
        totals["unit_count"] += len(units)

    totals["exact_code_pct"] = (
        100.0 * totals["exact_code_bytes"] / totals["code_bytes"] if totals["code_bytes"] else 0.0
    )
    totals["exact_func_pct"] = (
        100.0 * totals["exact_code_funcs"] / totals["code_functions"] if totals["code_functions"] else 0.0
    )
    totals["tracked_byte_pct"] = (
        100.0 * totals["exact_bytes"] / totals["tracked_bytes"] if totals["tracked_bytes"] else 0.0
    )
    return {
        "schema_version": 1,
        "revision": revision,
        "targets": targets,
        "totals": totals,
    }


def decomp_summary_svg(summary):
    totals = summary["totals"]
    metrics = [
        (
            "Matched code (bytes)",
            totals["exact_code_pct"],
            f'{totals["exact_code_bytes"]:,} / {totals["code_bytes"]:,} B',
        ),
        (
            "Matched functions",
            totals["exact_func_pct"],
            f'{totals["exact_code_funcs"]:,} / {totals["code_functions"]:,} code funcs',
        ),
        (
            "Tracked units",
            totals["tracked_byte_pct"],
            f'{totals["exact_funcs"]:,} / {totals["tracked_funcs"]:,} funcs · {totals["unit_count"]:,} unit'
            + ("s" if totals["unit_count"] != 1 else ""),
        ),
    ]
    parts = [
        '<svg xmlns="http://www.w3.org/2000/svg" width="780" height="124" viewBox="0 0 780 124">',
        '<rect width="780" height="124" rx="10" fill="#17232d"/>',
        '<g font-family="sans-serif" fill="#eaf4fa">',
    ]
    for i, (label, value, caption) in enumerate(metrics):
        x = i * 260 + 18
        fill_w = max(0.0, min(224.0, 2.24 * value))
        parts.append(
            f'<text x="{x}" y="27" font-size="16">{escape(label)}</text>'
            f'<text x="{x}" y="65" font-size="30" font-weight="bold">{percent(value)}</text>'
            f'<rect x="{x}" y="82" width="224" height="6" rx="3" fill="#465867"/>'
            f'<rect x="{x}" y="82" width="{fill_w:.2f}" height="6" rx="3" fill="#5ce0bc"/>'
            f'<text x="{x}" y="108" font-size="12" fill="#9cb3c4">{escape(caption)}</text>'
        )
    return "\n".join(parts + ["</g></svg>"])


def render_decomp(summary):
    revision = summary["revision"]
    targets = summary["targets"]
    compilers = sorted({u["compiler"] for t in targets for u in t["units"]})
    compiler_label = " / ".join(compilers) if compilers else "MSVC 6.0"
    sha_summary = ", ".join(f'{escape(t["binary"])} <code>{t["sha256"][:12]}</code>' for t in targets)
    parts = [f"""<!doctype html>
<html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>Shine Rust · Decompilation Progress</title>
<style>
:root{{color-scheme:light dark;--accent:light-dark(#007562,#5ce0bc);--muted:light-dark(#55636e,#9cb3c4)}}
body{{font:16px/1.5 system-ui;margin:auto;max-width:960px;padding:2rem 1rem}}
a,summary{{color:var(--accent)}}summary{{cursor:pointer;font-weight:bold;padding:.65rem 0}}
h1,h2{{line-height:1.2}}h2{{margin-top:2rem}}.scroll{{overflow:auto}}
table{{border-collapse:collapse;width:100%;font-variant-numeric:tabular-nums}}
td,th{{text-align:right;padding:.45rem .6rem;border-bottom:1px solid #8885;white-space:nowrap}}
th:first-child{{text-align:left}}thead{{background:#8882}}progress{{width:8rem;accent-color:var(--accent)}}
.muted{{color:var(--muted)}}.badge-match{{color:var(--accent);font-weight:bold}}.badge-diff{{color:light-dark(#9a5b00,#f0b95b);font-weight:bold}}.badge-missing{{color:light-dark(#b02a2a,#f07a7a);font-weight:bold}}
@media(max-width:680px){{progress{{display:none}}td,th{{padding:.4rem;font-size:.88rem}}}}
</style><body><main>
<a href="{REPO}">Shine Rust</a> · <a href="../progress.html">Project progress</a> · <a href="progress.json">Raw data</a>
<h1>Matching C++ decompilation progress</h1>
<img src="progress.svg" width="780" style="max-width:100%" alt="Summary of matched C++ decompilation progress">
<p>Toolchain: {escape(compiler_label)} · targets: {sha_summary} · measurement baseline
<a href="{REPO}/commit/{revision}">{revision[:7]}</a></p>"""]

    parts.append("<h2>Targets</h2>")
    target_rows = [
            (
                f'<a href="#target-{escape(t["name"])}">{escape(t["binary"])}</a>',
                f'{t["exact_code_funcs"]:,} / {t["inventory_totals"]["code_functions"]:,} · {bar(t["exact_func_pct"])}',
                f'{t["exact_code_bytes"]:,} / {t["inventory_totals"]["code_bytes"]:,} B · {bar(t["exact_code_pct"])}',
                f'{t["tracked_funcs"]:,}',
                f'{t["tracked_bytes"]:,} B',
                f'{t["unit_count"]}',
            )
            for t in targets
    ]
    if len(targets) > 1:
        tot = summary["totals"]
        target_rows.append((
            "<strong>Total</strong>",
            f'{tot["exact_code_funcs"]:,} / {tot["code_functions"]:,} · {bar(tot["exact_func_pct"])}',
            f'{tot["exact_code_bytes"]:,} / {tot["code_bytes"]:,} B · {bar(tot["exact_code_pct"])}',
            f'{tot["tracked_funcs"]:,}',
            f'{tot["tracked_bytes"]:,} B',
            f'{tot["unit_count"]}',
        ))
    parts.append(table(
        ["Binary", "Matched / code funcs", "Matched / code bytes", "Tracked funcs", "Tracked bytes", "Units"],
        target_rows,
    ))
    inv_notes = ", ".join(
        f'{escape(t["binary"])}: {t["inventory_totals"]["all_functions"]:,} total funcs / '
        f'{t["inventory_totals"]["all_bytes"]:,} total B'
        for t in targets
    )
    parts.append(
        "<p class=\"muted\"><code>Matched / code funcs</code> and <code>Matched / code bytes</code> count "
        "only unique matched functions in the <code>unclassified</code> code inventory from "
        "<code>progress/&lt;DLL&gt;-function-quality.csv</code> using each function's Ghidra "
        "<code>body_size</code> (excluding compiler/CRT helpers such as <code>catch</code>, "
        "<code>unwind</code>, <code>exit-registration</code>, <code>thunk</code>, "
        "<code>exception-handler</code>, <code>crt-*</code>, <code>stack-probe</code>, "
        "<code>arithmetic-helper</code>, and functions absent from the inventory). "
        "The two ShineEng temporary event functions each combine a prologue and a continuation "
        "listed separately by Ghidra. Each requires a match covering both parts. "
        "<code>Tracked funcs</code> and <code>Tracked bytes</code> include all functions tracked in the "
        "decomp (such as reconstructed CRT helpers and thunks needed for 1:1 DLL matching). "
        f"Full inventory counts: {inv_notes}.</p>"
    )

    parts.append("<h2>Translation units</h2>")
    unit_rows = []
    for t in targets:
        for u in t["units"]:
            src_url = f'{REPO}/blob/main/decomp/{u["source"]}'
            flags_str = " ".join(u["flags"])
            unit_rows.append((
                f'<a href="{escape(src_url)}"><code>{escape(u["source"])}</code></a>',
                escape(t["binary"]),
                f'<code>{escape(u["compiler"])}</code> <span class="muted">{escape(flags_str)}</span>',
                f'{u["exact_funcs"]} / {u["tracked_funcs"]}',
                f'{u["exact_bytes"]:,} / {u["tracked_bytes"]:,} B · {bar(u["exact_byte_pct"])}',
                percent(u["masked_byte_pct"]),
            ))
    parts.append(table(
        ["Source", "Binary", "Compiler & flags", "Matched funcs", "Exact bytes", "Masked accuracy"],
        unit_rows,
    ))

    parts.append("<h2>Functions by unit</h2>")
    for t in targets:
        parts.append(f'<h3 id="target-{escape(t["name"])}">{escape(t["binary"])}</h3>')
        for u in t["units"]:
            summary_label = (
                f'{escape(t["binary"])} · {escape(u["source"])} '
                f'({u["exact_funcs"]}/{u["tracked_funcs"]} matched, '
                f'{u["exact_bytes"]:,}/{u["tracked_bytes"]:,} B)'
            )
            rows = []
            for fn in u["functions"]:
                orig = fn["orig_bytes"]
                masked_pct = 100.0 * fn["masked_matched_bytes"] / orig if orig else 100.0
                status = fn["status"]
                badge = f'<span class="badge-{status}">{DECOMP_STATUS_LABELS[status]}</span>'
                rows.append((
                    f'<code>{escape(fn["name"])}</code>',
                    f'<code>{escape(fn["va"])}</code>',
                    f'{orig:,}',
                    f'{fn["comp_bytes"]:,}',
                    bar(masked_pct),
                    f'{fn["reloc_bytes"]:,}',
                    badge,
                ))
            open_attr = " open" if len(u["functions"]) <= 50 else ""
            parts.append(
                f'<details{open_attr}><summary>{summary_label}</summary>'
                + table(["Function", "VA", "Orig B", "Comp B", "Masked match", "Reloc B", "Status"], rows)
                + "</details>"
            )

    parts.append(
        f'<p><a href="{REPO}/tree/main/decomp">Decomp harness</a> · '
        f'<a href="{REPO}/tree/main/progress">Inventories and counting rules</a></p></main></body></html>'
    )
    return "\n".join(parts)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, default=ROOT / "target/progress")
    source = parser.add_mutually_exclusive_group()
    source.add_argument("--record", type=Path, help="import a --preset all --mode both --repeat output directory")
    source.add_argument("--capture", action="store_true", help="run compare-demo.py and refresh the snapshot")
    parser.add_argument("--progress-dir", type=Path, default=PROGRESS, help="inventory and demo measurement directory")
    parser.add_argument("--decomp-progress", type=Path, default=DECOMP_PROGRESS, help="decomp progress JSON path")
    parser.add_argument("--revision", help="full commit hash used to capture --record")
    args = parser.parse_args()
    if bool(args.record) != bool(args.revision):
        parser.error("--record and --revision must be used together")
    measurement = args.progress_dir / "demo.json"
    if args.capture:
        data = capture()
    elif args.record:
        data = read_suite(args.record, args.revision)
    else:
        data = json.loads(measurement.read_text())
    results = suite_results(data)
    modules = {"ShineEng": inventory("ShineEng", "shineeng.json", args.progress_dir),
               "RendOGL": inventory("RendOGL", "opengl.json", args.progress_dir),
               "RendD3D8": inventory("RendD3D8", "d3d8.json", args.progress_dir),
               "ShineMap_v50": inventory("ShineMap_v50", "shinemap_v50.json", args.progress_dir),
               "ShineMap_v51": inventory("ShineMap_v51", "shinemap_v51.json", args.progress_dir),
               "ShineRadiant": inventory("ShineRadiant", "shineradiant.json", args.progress_dir)}
    has_decomp = args.decomp_progress.exists()
    html = render(data, results, modules, has_decomp=has_decomp)
    args.out.mkdir(parents=True, exist_ok=True)
    for filename in ("index.html", "progress.html"):
        (args.out / filename).write_text(html, encoding="utf-8")
    (args.out / "progress.svg").write_text(summary_svg(results, modules), encoding="utf-8")
    (args.out / "progress.json").write_text(json.dumps(
        dict(capture=data, comparisons=results, libraries=modules), indent=2, allow_nan=False) + "\n")
    if has_decomp:
        decomp_summary = load_decomp_progress(args.decomp_progress, args.progress_dir)
        decomp_out = args.out / "decomp"
        decomp_out.mkdir(parents=True, exist_ok=True)
        decomp_html = render_decomp(decomp_summary)
        for filename in ("index.html", "progress.html"):
            (decomp_out / filename).write_text(decomp_html, encoding="utf-8")
        (decomp_out / "progress.svg").write_text(decomp_summary_svg(decomp_summary), encoding="utf-8")
        (decomp_out / "progress.json").write_text(
            json.dumps(decomp_summary, indent=2, allow_nan=False) + "\n", encoding="utf-8"
        )
    if args.record or args.capture:
        measurement.write_text(json.dumps(data, indent=2, allow_nan=False) + "\n")
        print(f"Updated {measurement}")


if __name__ == "__main__":
    main()
