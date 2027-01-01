import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch
from xml.etree import ElementTree

import progress_page as page


class ProgressPageTests(unittest.TestCase):
    def test_capture_uses_new_report(self):
        def compare(command, **kwargs):
            self.assertIn("--repeat", command)
            self.assertEqual(command[command.index("--preset") + 1], "all")
            self.assertEqual(command[command.index("--mode") + 1], "both")
            output = Path(command[command.index("--out") + 1])
            output.mkdir()
            for preset in page.PRESETS:
                options = page.settings(preset)[0]
                pixels = dict(changed_pixels=4, mean_absolute_error=1, max_delta=10)
                digest = hashlib.sha256((page.ROOT / "demos/enter-sp-2bots.sdm").read_bytes()).hexdigest()
                report = dict(demo="enter-sp-2bots", sha256=digest, backend="legacy", width=1280,
                              height=720, coronas=int(options["coronas"]), preset=preset, settings=options,
                              frames={"0": {mode: {"pixels": pixels} for mode in page.MODES}})
                (output / preset).mkdir()
                (output / preset / "report.json").write_text(json.dumps(report))
            path = output / "high/report.json"
            path.write_text(json.dumps(dict(report, width=800)))
            with self.assertRaisesRegex(ValueError, "Inconsistent"):
                page.read_suite(output, "a" * 40)
            path.write_text(json.dumps(report))

        with patch.object(subprocess, "check_output", return_value="b" * 40 + "\n"), \
                patch.object(subprocess, "run", side_effect=compare):
            data = page.capture()
        self.assertEqual(data["revision"], "b" * 40)
        self.assertEqual(tuple(data["presets"]), page.PRESETS)
        self.assertEqual(data["presets"]["high"]["frames"]["0"]["playback"]["changed_pixels"], 4)
        results = page.suite_results(data)
        html = page.render(data, results, {})
        for preset in page.PRESETS:
            self.assertIn(f"{preset.title()} by frame", html)
        del data["presets"]["low"]["frames"]["0"]["repeat"]
        with self.assertRaisesRegex(ValueError, "Inconsistent"):
            page.suite_results(data)

    def test_pixel_metrics(self):
        self.assertEqual(page.scores({"changed_pixels": 1, "mean_absolute_error": 25.5}, 4),
                         {"exact": 75, "similarity": 90, "mae": 25.5})
        self.assertNotEqual(page.percent(99.9999), "100.00%")
        for count, error in [(5, 0), (0, -1), (0, float("nan"))]:
            with self.assertRaises(ValueError):
                page.scores({"changed_pixels": count, "mean_absolute_error": error}, 4)

    def test_single_mode_report(self):
        demo = page.ROOT / "demos/enter-sp-2bots.sdm"
        report = dict(demo=str(demo), sha256=hashlib.sha256(demo.read_bytes()).hexdigest(),
                      width=2, height=2, backend="legacy", coronas=1, frames={})
        for n, changed in [("10", 4), ("2", 0)]:
            report["frames"][n] = {"original": {}, "playback": {
                "pixels": {"changed_pixels": changed, "mean_absolute_error": changed * 10, "max_delta": 40}}}
        data = page.snapshot(report, "a" * 40)
        self.assertEqual(data["demo"], demo.stem)
        results = page.comparisons(data)
        self.assertEqual(list(results), ["playback"])
        self.assertEqual(list(results["playback"]["frames"]), ["2", "10"])
        self.assertEqual(results["playback"]["average"]["exact"], 50)
        svg = page.summary_svg({"low": {}, "high": results},
                               {"Example": {"functions": 4, "milestones": {"identified": 3}},
                                "ShineMap_v50": {"functions": 2, "milestones": {"identified": 0}},
                                "ShineMap_v51": {"functions": 3, "milestones": {"identified": 0}},
                                "ShineRadiant": {"functions": 5, "milestones": {"identified": 0}}})
        labels = list(ElementTree.fromstring(svg).itertext())
        self.assertIn("50.00%", labels)
        self.assertIn("75.00%", labels)
        data["sha256"] = "0" * 64
        with self.assertRaisesRegex(ValueError, "Demo differs"):
            page.comparisons(data)

    def test_code_inventory_rendogl(self):
        inv = page.code_inventory("RendOGL")
        self.assertGreater(inv["all_functions"], inv["code_functions"])
        self.assertGreater(inv["all_bytes"], inv["code_bytes"])
        self.assertGreater(inv["code_functions"], 0)
        self.assertGreater(inv["code_bytes"], 0)

    def test_decomp_real_progress_all_targets(self):
        summary = page.load_decomp_progress(page.DECOMP_PROGRESS)
        names = [t["name"] for t in summary["targets"]]
        for name in ("RendOGL", "ShineEng", "RendD3D8", "ShineMap_v50", "ShineMap_v51"):
            self.assertIn(name, names)
        for target in summary["targets"]:
            inv = target["inventory_totals"]
            self.assertGreaterEqual(target["exact_code_funcs"], 0)
            self.assertLessEqual(target["exact_code_funcs"], inv["code_functions"])
            self.assertGreaterEqual(target["exact_func_pct"], 0.0)
            self.assertLessEqual(target["exact_func_pct"], 100.0)
            self.assertGreaterEqual(target["exact_code_bytes"], 0)
            self.assertLessEqual(target["exact_code_bytes"], inv["code_bytes"])
            self.assertGreaterEqual(target["exact_code_pct"], 0.0)
            self.assertLessEqual(target["exact_code_pct"], 100.0)
        totals = summary["totals"]
        self.assertGreaterEqual(totals["exact_code_funcs"], 0)
        self.assertLessEqual(totals["exact_code_funcs"], totals["code_functions"])
        self.assertGreaterEqual(totals["exact_func_pct"], 0.0)
        self.assertLessEqual(totals["exact_func_pct"], 100.0)
        self.assertGreaterEqual(totals["exact_code_bytes"], 0)
        self.assertLessEqual(totals["exact_code_bytes"], totals["code_bytes"])
        self.assertGreaterEqual(totals["exact_code_pct"], 0.0)
        self.assertLessEqual(totals["exact_code_pct"], 100.0)
        html = page.render_decomp(summary)
        for binary in ("RendOGL.dll", "ShineEng.dll", "RendD3D8.dll", "ShineMap_v50.exe", "ShineMap_v51.exe"):
            self.assertIn(binary, html)
        for name in names:
            self.assertIn(f'id="target-{name}"', html)
            self.assertIn(f'href="#target-{name}"', html)
        self.assertIn("<strong>Total</strong>", html)

    def test_decomp_code_progress_excludes_helpers_and_uses_ghidra_sizes(self):
        def make_fn(name, va, size):
            return {
                "name": name,
                "va": va,
                "end_va": hex(int(va, 16) + size),
                "orig_bytes": size,
                "comp_bytes": size,
                "raw_matched_bytes": size,
                "masked_matched_bytes": size,
                "reloc_bytes": 0,
                "exact": True,
                "status": "match",
            }

        sample = {
            "schema_version": 1,
            "revision": "c" * 40,
            "targets": [
                {
                    "name": "ShineEng",
                    "binary": "ShineEng.dll",
                    "sha256": "d" * 64,
                    "image_base": "0x10000000",
                    "config": "config/shineeng_symbols.json",
                    "inventory": "ShineEng",
                    "units": [
                        {
                            "source": "src/ShineEng/unit_a.cpp",
                            "compiler": "msvc6.4",
                            "flags": ["/nologo", "/c", "/O2"],
                            "functions": [
                                make_fn("AICallback_S_UpdateEnemy", "0x100c4c40", 2472),
                                make_fn("RegisterExitCallback_100065b0", "0x100065a0", 12),
                                make_fn("ThunkInitClientNetworkGlobals_10001010", "0x10001000", 5),
                                make_fn("SyntheticUnmappedFunction", "0x101ffff0", 31),
                            ],
                        },
                        {
                            "source": "src/ShineEng/unit_b.cpp",
                            "compiler": "msvc6.4",
                            "flags": ["/nologo", "/c", "/O2"],
                            "functions": [
                                make_fn("AICallback_S_UpdateEnemy_dup", "0x100c4c40", 2472),
                            ],
                        },
                    ],
                }
            ],
        }
        with tempfile.TemporaryDirectory() as tmp:
            decomp_json = Path(tmp) / "decomp.json"
            decomp_json.write_text(json.dumps(sample), encoding="utf-8")
            summary = page.load_decomp_progress(decomp_json)
            target = summary["targets"][0]
            self.assertEqual(target["exact_funcs"], 5)
            self.assertEqual(target["exact_code_funcs"], 1)
            self.assertEqual(target["exact_code_bytes"], 71)
            self.assertLessEqual(target["exact_func_pct"], 100.0)
            self.assertLessEqual(target["exact_code_pct"], 100.0)
            self.assertEqual(summary["totals"]["exact_code_funcs"], 1)
            self.assertEqual(summary["totals"]["exact_code_bytes"], 71)
            self.assertNotIn("code_sizes", target["inventory_totals"])

            # A matching early-return prologue alone cannot cover the body.
            funcs = sample["targets"][0]["units"][0]["functions"]
            funcs[:] = [
                make_fn("ServerSpawnTemporaryEvent", "0x1005ab20", 18),
                make_fn("ServerSpawnTemporaryEventWithParameter", "0x1005abf0", 209),
                make_fn("CheckArrayUnwindException", "0x10150b6b", 10),
            ]
            sample["targets"][0]["units"].pop()
            decomp_json.write_text(json.dumps(sample), encoding="utf-8")
            target = page.load_decomp_progress(decomp_json)["targets"][0]
            self.assertEqual((target["exact_code_funcs"], target["exact_code_bytes"]), (1, 209))
            funcs[0] = make_fn("ServerSpawnTemporaryEvent", "0x1005ab20", 199)
            decomp_json.write_text(json.dumps(sample), encoding="utf-8")
            target = page.load_decomp_progress(decomp_json)["targets"][0]
            self.assertEqual((target["exact_code_funcs"], target["exact_code_bytes"]), (2, 408))
            _, sizes = page._code_inventory_details("ShineEng")
            self.assertTrue({0x1005AB32, 0x1005AC02, 0x10150B6B}.isdisjoint(sizes))

    def test_decomp_progress_validation_and_render(self):
        inv = page.code_inventory("RendOGL")
        sample = {
            "schema_version": 1,
            "revision": "c" * 40,
            "targets": [
                {
                    "name": "RendOGL",
                    "binary": "RendOGL.dll",
                    "sha256": "d" * 64,
                    "image_base": "0x20000000",
                    "config": "config/rendogl_symbols.json",
                    "inventory": "RendOGL",
                    "units": [
                        {
                            "source": "src/RendOGL/math_util.cpp",
                            "compiler": "msvc6.4",
                            "flags": ["/nologo", "/c", "/O2", "/G5"],
                            "functions": [
                                {
                                    "name": "MultiplyMatrix3x3",
                                    "va": "0x20001e50",
                                    "end_va": "0x20001f37",
                                    "orig_bytes": 231,
                                    "comp_bytes": 231,
                                    "raw_matched_bytes": 231,
                                    "masked_matched_bytes": 231,
                                    "reloc_bytes": 0,
                                    "exact": True,
                                    "status": "match",
                                },
                                {
                                    "name": "FindBestNormalTableIndex",
                                    "va": "0x20001a20",
                                    "end_va": "0x20001a79",
                                    "orig_bytes": 89,
                                    "comp_bytes": 89,
                                    "raw_matched_bytes": 77,
                                    "masked_matched_bytes": 85,
                                    "reloc_bytes": 8,
                                    "exact": False,
                                    "status": "diff",
                                },
                            ],
                        }
                    ],
                }
            ],
        }
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = Path(tmp)
            decomp_json = tmp_path / "decomp.json"
            decomp_json.write_text(json.dumps(sample), encoding="utf-8")
            summary = page.load_decomp_progress(decomp_json)
            self.assertEqual(summary["totals"]["exact_funcs"], 1)
            self.assertEqual(summary["totals"]["tracked_funcs"], 2)
            self.assertEqual(summary["totals"]["exact_bytes"], 231)
            self.assertEqual(summary["totals"]["tracked_bytes"], 320)
            self.assertEqual(summary["totals"]["code_bytes"], inv["code_bytes"])

            svg = page.decomp_summary_svg(summary)
            labels = list(ElementTree.fromstring(svg).itertext())
            self.assertIn("Matched code (bytes)", labels)
            self.assertIn("Matched functions", labels)
            self.assertIn("Tracked units", labels)
            self.assertIn(f'231 / {inv["code_bytes"]:,} B', labels)
            self.assertIn("1 / 2 funcs · 1 unit", labels)

            html = page.render_decomp(summary)
            self.assertIn("../progress.html", html)
            self.assertIn("src/RendOGL/math_util.cpp", html)
            self.assertIn("MultiplyMatrix3x3", html)
            self.assertIn("FindBestNormalTableIndex", html)
            self.assertIn("MATCH", html)
            self.assertIn("DIFF", html)

            out_dir = tmp_path / "site"
            with patch.object(
                sys,
                "argv",
                ["progress_page.py", "--out", str(out_dir), "--decomp-progress", str(decomp_json)],
            ):
                page.main()
            for rel in (
                "index.html",
                "progress.html",
                "progress.svg",
                "progress.json",
                "decomp/index.html",
                "decomp/progress.html",
                "decomp/progress.svg",
                "decomp/progress.json",
            ):
                self.assertTrue((out_dir / rel).is_file(), f"Missing {rel}")
            self.assertIn("decomp/progress.html", (out_dir / "progress.html").read_text(encoding="utf-8"))

            # Reject unsupported schema version.
            decomp_json.write_text(json.dumps({**sample, "schema_version": 2}), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "schema_version"):
                page.load_decomp_progress(decomp_json)

            # Reject matched bytes > orig_bytes.
            bad = json.loads(json.dumps(sample))
            bad["targets"][0]["units"][0]["functions"][0]["masked_matched_bytes"] = 999
            decomp_json.write_text(json.dumps(bad), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "exceed orig_bytes"):
                page.load_decomp_progress(decomp_json)

            # Reject inconsistent exact/status.
            bad2 = json.loads(json.dumps(sample))
            bad2["targets"][0]["units"][0]["functions"][1]["exact"] = True
            decomp_json.write_text(json.dumps(bad2), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "Inconsistent exact/status"):
                page.load_decomp_progress(decomp_json)


if __name__ == "__main__":
    unittest.main()
