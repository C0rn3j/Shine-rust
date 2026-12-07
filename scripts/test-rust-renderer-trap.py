#!/usr/bin/env python3
"""Exercise the synthetic renderer factory stop in a disposable Wine directory."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

root = Path(__file__).resolve().parents[1]
exe = root / "target/i686-pc-windows-gnu/release/Shine.exe"
with tempfile.TemporaryDirectory(prefix="shine-renderer-trap-", dir="/tmp/opencode") as tmp:
    bin_dir = Path(tmp) / "Bin"
    bin_dir.mkdir()
    shutil.copy2(exe, bin_dir / "Shine.exe")
    for source in (root.parent / "Bin", root.parent / "NMG/HTT/Bin"):
        present = {p.name.lower() for p in bin_dir.iterdir()}
        for dll in source.glob("*.dll"):
            if dll.name.lower() not in present and dll.name.lower() != "rendogl.dll":
                shutil.copy2(dll, bin_dir / dll.name)
    env = {k: v for k, v in os.environ.items() if not k.startswith("SHINE_")}
    env.update(WINEPREFIX="/tmp/opencode/shine-oracle-wine", WINEDEBUG="-all",
               SHINE_RUST_RENDERER="1", SHINE_RUST_RENDERER_TRAP="1",
               SHINE_TEST_RUST_RENDERER_TRAP="1")
    for case in ("success", "missing_export", "missing_cvar", "window", "engine_window"):
        logfile = bin_dir / "shine-rust.log"
        if logfile.exists():
            logfile.unlink()
        env.pop("SHINE_TEST_RUST_RENDERER_MISSING_EXPORT", None)
        env.pop("SHINE_TEST_RUST_RENDERER_MISSING_CVAR", None)
        env.pop("SHINE_TEST_RUST_RENDERER_WINDOW", None)
        env.pop("SHINE_TEST_RUST_RENDERER_ENGINE_WINDOW", None)
        if case == "missing_export":
            env["SHINE_TEST_RUST_RENDERER_MISSING_EXPORT"] = "1"
        if case == "missing_cvar":
            env["SHINE_TEST_RUST_RENDERER_MISSING_CVAR"] = "1"
        if case in ("window", "engine_window"):
            env["SHINE_TEST_RUST_RENDERER_WINDOW"] = "1"
        if case == "engine_window":
            env["SHINE_TEST_RUST_RENDERER_ENGINE_WINDOW"] = "1"
        run = subprocess.run(["wine", str(bin_dir / "Shine.exe")], cwd=bin_dir,
                             env=env, timeout=120, capture_output=True)
        log = logfile.read_text(errors="replace") if logfile.exists() else ""
        expected = ["renderer trap synthetic test: invoking loader",
                    "experimental factory published placeholder registries"]
        if case == "missing_export":
            expected.append("driver probe failed: missing driver export shine_test_missing_gl_export; libraries released")
        elif case == "missing_cvar":
            expected.append("video settings failed: missing cvar vid_height")
        elif case in ("window", "engine_window"):
            expected.append("video settings 800x600")
            if not any(item in log for item in (
                "temporary WGL context created; GL_RENDERER=",
                "temporary WGL context failed:",
            )):
                raise SystemExit(f"graphical probe produced no result:\n{log}\n{run.stderr!r}")
            print("Graphical probe:", next(line for line in log.splitlines() if "temporary WGL context " in line))
            if "temporary WGL context created; GL_RENDERER=" in log and "core fixed-function GL state initialized" not in log:
                raise SystemExit(f"graphics succeeded without initial state:\n{log}")
            if "temporary WGL context created; GL_RENDERER=" in log and "candidate 256x32 fog pixels uploaded" not in log:
                raise SystemExit(f"graphics succeeded without fog upload:\n{log}")
            if "temporary HWND published to engine output" in log and "previous engine HWND restored" not in log:
                raise SystemExit(f"published HWND not restored:\n{log}")
        else:
            expected += ["context-creation exports resolved and libraries released",
                         "video settings 800x600 fullscreen=0 position=20,30 color=32 depth=24 alpha=8 stencil=8",
                         "UNIMPLEMENTED window/context creation"]
        if run.returncode != 1 or any(item not in log for item in expected):
            raise SystemExit(f"renderer trap test failed ({case}): {run.returncode}\n{log}\n{run.stderr!r}")
    print("PASS: driver probe, synthetic video settings, and failure stops without RendOGL.dll")
