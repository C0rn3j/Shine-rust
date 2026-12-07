#!/usr/bin/env python3
"""Verify selected installed networking calls and opt-out in isolated Wine."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

root = Path(__file__).resolve().parents[1]
exe = root / "target/i686-pc-windows-gnu/release/Shine.exe"
with tempfile.TemporaryDirectory(prefix="shine-network-hooks-", dir="/tmp/opencode") as tmp:
    stage = Path(tmp)
    shutil.copy2(exe, stage / "Shine.exe")
    for dll in (root.parent / "Bin").glob("*.dll"):
        shutil.copy2(dll, stage / dll.name)
    for mode in ("default", "helpers-off", "scanner-off", "all-off"):
        logfile = stage / "shine-rust.log"
        if logfile.exists():
            logfile.unlink()
        env = {k: v for k, v in os.environ.items() if not k.startswith("SHINE_")}
        env.update(WINEPREFIX="/tmp/opencode/shine-oracle-wine", WINEDEBUG="-all",
                   SHINE_TEST_NETWORK_HOOKS="1")
        if mode in ("helpers-off", "all-off"):
            env["SHINE_REPLACE_NETWORK_HELPERS"] = "0"
        if mode in ("scanner-off", "all-off"):
            env["SHINE_REPLACE_NETWORK_PORT_SCAN"] = "0"
        run = subprocess.run(["wine", str(stage / "Shine.exe")], cwd=stage,
                             env=env, timeout=120, capture_output=True)
        log = logfile.read_text(errors="replace") if logfile.exists() else ""
        if run.returncode or "network helper installed-call test passed" not in log:
            raise SystemExit(f"network hook test failed mode={mode}: {run.returncode}\n{log}\n{run.stderr!r}")
        print("PASS:", mode)
