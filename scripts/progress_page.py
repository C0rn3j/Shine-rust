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

from re_tracking import MILESTONES

ROOT = Path(__file__).resolve().parents[1]
PROGRESS = ROOT / "progress"
SNAPSHOT = PROGRESS / "demo.json"
REPO = "https://github.com/C0rn3j/Shine-rust"
MODES = {"playback": "Native playback", "render": "Original camera", "repeat": "Original repeat"}


def snapshot(report, revision):
    """Keep only reproducible capture settings and measurements from compare-demo.py."""
    data = {k: report[k] for k in ("sha256", "backend", "width", "height", "coronas")}
    data["demo"] = Path(report["demo"]).stem
    data["revision"] = revision
    data["frames"] = {
        n: {mode: row[mode]["pixels"] for mode in MODES if mode in row}
        for n, row in report["frames"].items()
    }
    return data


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
    if not frames or not frames[next(iter(frames))]:
        raise ValueError("Empty comparison")
    result = {}
    for mode in MODES:
        if any(mode in row for row in frames.values()):
            rows = {n: scores(frames[n][mode], data["width"] * data["height"])
                    for n in sorted(frames, key=int)}
            result[mode] = {"frames": rows, "average": {
                key: mean(row[key] for row in rows.values()) for key in ("exact", "similarity", "mae")}}
    return result


def inventory(dll, manifest):
    def read(suffix):
        with (PROGRESS / f"{dll}{suffix}.csv").open(encoding="utf-8", newline="") as stream:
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
<h2>Demo screenshot match</h2>
<p>{escape(data['demo'])} · {len(data['frames'])} frames · {data['width']} × {data['height']} ·
{escape(data['backend'])} OpenGL · coronas {'on' if data['coronas'] else 'off'} ·
captured at <a href="{REPO}/commit/{revision}">{revision[:7]}</a></p>"""]

    def metrics(label, row):
        return label, bar(row["exact"]), bar(row["similarity"]), f'{row["mae"]:.3f}'

    columns = ["Exact pixels", "RGB similarity", "RGB MAE"]
    parts.append(table(["Comparison", *columns], [metrics(MODES[m], v["average"]) for m, v in results.items()]))
    parts.append(f"""<p>Exact pixels have identical red, green and blue values. RGB similarity is
100 × (1 − MAE / 255), where MAE is the mean absolute channel error. Each frame has equal weight.</p>
<p>Native playback uses its own clock and camera. Original camera supplies the original view and time
to ShineNative. Original repeat compares two runs of the original to show natural variation.
<a href="{REPO}/blob/main/docs/DEMOS.md#what-each-comparison-measures">Capture method</a></p>""")
    for mode, result in results.items():
        parts.append(f"<details><summary>{MODES[mode]} by frame</summary>" +
                     table(["Frame", *columns], [metrics(n, row) for n, row in result["frames"].items()]) +
                     "</details>")

    parts.append("<h2>Reverse engineering</h2>")
    parts.append(table(["Library", "Functions", "Structures", "Enums", "For review"],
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
These counts cover selected DLL functions and cannot measure overall game completion.</p>""")
    parts.append(table(["Library", "Tracked / functions", "Tracked share", "Fully implemented"],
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
    parser.add_argument("--record", type=Path, help="update progress/demo.json from a comparison report")
    parser.add_argument("--revision", help="full commit hash used to capture --record")
    args = parser.parse_args()
    if bool(args.record) != bool(args.revision):
        parser.error("--record and --revision must be used together")
    data = (snapshot(json.loads(args.record.read_text()), args.revision) if args.record
            else json.loads(SNAPSHOT.read_text()))
    results = comparisons(data)
    modules = {"ShineEng": inventory("ShineEng", "shineeng.json"), "RendOGL": inventory("RendOGL", "opengl.json")}
    html = render(data, results, modules)
    args.out.mkdir(parents=True, exist_ok=True)
    for filename in ("index.html", "progress.html"):
        (args.out / filename).write_text(html, encoding="utf-8")
    (args.out / "progress.json").write_text(json.dumps(
        dict(capture=data, comparisons=results, libraries=modules), indent=2, allow_nan=False) + "\n")
    if args.record:
        SNAPSHOT.write_text(json.dumps(data, indent=2, allow_nan=False) + "\n")


if __name__ == "__main__":
    main()
