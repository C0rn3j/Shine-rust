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
    for missing in (False, True):
        logfile = bin_dir / "shine-rust.log"
        if logfile.exists():
            logfile.unlink()
        if missing:
            env["SHINE_TEST_RUST_RENDERER_MISSING_EXPORT"] = "1"
        run = subprocess.run(["wine", str(bin_dir / "Shine.exe")], cwd=bin_dir,
                             env=env, timeout=120, capture_output=True)
        log = logfile.read_text(errors="replace") if logfile.exists() else ""
        expected = ["renderer trap synthetic test: invoking loader",
                    "experimental factory published placeholder registries"]
        if missing:
            expected.append("driver probe failed: missing driver export shine_test_missing_gl_export; libraries released")
        else:
            expected += ["context-creation exports resolved and libraries released",
                         "UNIMPLEMENTED video configuration and window/context creation"]
        if run.returncode != 1 or any(item not in log for item in expected):
            raise SystemExit(f"renderer trap test failed (missing={missing}): {run.returncode}\n{log}\n{run.stderr!r}")
    print("PASS: default driver probe and missing-export failure stop without RendOGL.dll")
