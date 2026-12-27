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
REPO = "https://github.com/C0rn3j/Shine-rust"
MODES = {"playback": "Native playback", "render": "Original camera", "repeat": "Original repeat"}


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


def render(data, results, modules):
    revision = data["revision"]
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
<a href="{REPO}">Shine Rust</a> · <a href="progress.json">Raw data</a>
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


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, default=ROOT / "target/progress")
    source = parser.add_mutually_exclusive_group()
    source.add_argument("--record", type=Path, help="import a --preset all --mode both --repeat output directory")
    source.add_argument("--capture", action="store_true", help="run compare-demo.py and refresh the snapshot")
    parser.add_argument("--progress-dir", type=Path, default=PROGRESS, help="inventory and demo measurement directory")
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
    html = render(data, results, modules)
    args.out.mkdir(parents=True, exist_ok=True)
    for filename in ("index.html", "progress.html"):
        (args.out / filename).write_text(html, encoding="utf-8")
    (args.out / "progress.svg").write_text(summary_svg(results, modules), encoding="utf-8")
    (args.out / "progress.json").write_text(json.dumps(
        dict(capture=data, comparisons=results, libraries=modules), indent=2, allow_nan=False) + "\n")
    if args.record or args.capture:
        measurement.write_text(json.dumps(data, indent=2, allow_nan=False) + "\n")
        print(f"Updated {measurement}")


if __name__ == "__main__":
    main()
