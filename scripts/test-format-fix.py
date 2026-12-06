#!/usr/bin/env python3
"""Exercise the selected engine's hook installation and format wrapper ABI in Wine."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

root = Path(__file__).resolve().parents[1]
exe = root / "target/i686-pc-windows-gnu/release/Shine.exe"
with tempfile.TemporaryDirectory(prefix="shine-format-", dir="/tmp/opencode") as tmp:
    stage = Path(tmp)
    shutil.copy2(exe, stage / "Shine.exe")
    for dll in (root.parent / "Bin").glob("*.dll"):
        shutil.copy2(dll, stage / dll.name)
    env = {k: v for k, v in os.environ.items() if not k.startswith("SHINE_")}
    env.update(WINEPREFIX="/tmp/opencode/shine-oracle-wine", WINEDEBUG="-all",
               SHINE_TEST_FORMAT_FIX="1")
    run = subprocess.run(["wine", str(stage / "Shine.exe")], cwd=stage,
                         env=env, timeout=120, capture_output=True)
    log_path = stage / "shine-rust.log"
    log = log_path.read_text(errors="replace") if log_path.exists() else ""
    if (run.returncode or "format wrapper ABI/output test passed: 31 cases" not in log or
            "client parser literal message test passed: 4 cases" not in log):
        raise SystemExit(f"format fix test failed: {run.returncode}\n{log}\n{run.stderr!r}")
    print("PASS: checked hook installation, wrapper ABI, and real client parser message cases")
