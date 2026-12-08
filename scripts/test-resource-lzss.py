#!/usr/bin/env python3
"""Compare bounded SPCK LZSS decoding with the selected engine DLL in Wine."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

root = Path(__file__).resolve().parents[1]
exe = root / "target/i686-pc-windows-gnu/release/Shine.exe"
with tempfile.TemporaryDirectory(prefix="shine-lzss-oracle-", dir="/tmp/opencode") as tmp:
    stage = Path(tmp)
    shutil.copy2(exe, stage / "Shine.exe")
    for source in (root.parent / "Bin", root.parent / "NMG/HTT/Bin"):
        present = {p.name.lower() for p in stage.iterdir()}
        for dll in source.glob("*.dll"):
            if dll.name.lower() not in present:
                shutil.copy2(dll, stage / dll.name)
    env = {k: v for k, v in os.environ.items() if not k.startswith("SHINE_")}
    env.update(WINEPREFIX="/tmp/opencode/shine-oracle-wine", WINEDEBUG="-all",
               SHINE_TEST_RESOURCE_LZSS="1")
    run = subprocess.run(["wine", str(stage / "Shine.exe")], cwd=stage,
                         env=env, timeout=120, capture_output=True)
    logfile = stage / "shine-rust.log"
    log = logfile.read_text(errors="replace") if logfile.exists() else ""
    if run.returncode or "engine resource LZSS DLL comparison passed: 260 cases" not in log:
        raise SystemExit(f"LZSS DLL comparison failed: {run.returncode}\n{log}\n{run.stderr!r}")
    print("PASS: resource LZSS matches engine DLL for 260 bounded cases")
