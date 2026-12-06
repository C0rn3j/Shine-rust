#!/usr/bin/env python3
"""Exercise the actual DLL receive path with a synthetic foreign IPv4 source."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

root = Path(__file__).resolve().parents[1]
exe = root / "target/i686-pc-windows-gnu/release/Shine.exe"
with tempfile.TemporaryDirectory(prefix="shine-datagram-", dir="/tmp/opencode") as tmp:
    stage = Path(tmp)
    shutil.copy2(exe, stage / "Shine.exe")
    for dll in (root.parent / "Bin").glob("*.dll"):
        shutil.copy2(dll, stage / dll.name)
    env = {k: v for k, v in os.environ.items() if not k.startswith("SHINE_")}
    env.update(WINEPREFIX="/tmp/opencode/shine-oracle-wine", WINEDEBUG="-all",
               SHINE_TEST_DATAGRAM_GUARD="1")
    run = subprocess.run(["wine", str(stage / "Shine.exe")], cwd=stage,
                         env=env, timeout=120, capture_output=True)
    logfile = stage / "shine-rust.log"
    log = logfile.read_text(errors="replace") if logfile.exists() else ""
    if run.returncode or "datagram DLL source guard test passed" not in log:
        raise SystemExit(f"datagram test failed: {run.returncode}\n{log}\n{run.stderr!r}")
    print("PASS: actual DLL rejects foreign IP without reporting socket failure")
