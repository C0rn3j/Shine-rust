#!/usr/bin/env python3
"""Exercise the launcher engine toggle in a disposable DLL-free directory."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

root = Path(__file__).resolve().parents[1]
exe = root / "target/i686-pc-windows-gnu/release/Shine.exe"
env = {k: v for k, v in os.environ.items() if not k.startswith("SHINE_")}
env.update(WINEPREFIX="/tmp/opencode/shine-oracle-wine", WINEDEBUG="-all")

with tempfile.TemporaryDirectory(prefix="shine-rust-engine-", dir="/tmp/opencode") as tmp:
    directory = Path(tmp)
    shutil.copy2(exe, directory / "Shine.exe")
    for value in ("1", "0", "unexpected"):
        logfile = directory / "shine-rust.log"
        if logfile.exists():
            logfile.unlink()
        env["SHINE_RUST_ENGINE"] = value
        run = subprocess.run(["wine", str(directory / "Shine.exe"), "-DEDICATED"], cwd=directory,
                             env=env, timeout=120, capture_output=True)
        log = logfile.read_text(errors="replace") if logfile.exists() else ""
        if run.returncode == 0:
            raise SystemExit(f"{value}: expected failure\n{log}")
        if value == "1":
            expected = ("experimental Rust engine selected", "allocating 0x9c bytes",
                         "network mode selection", "dedicated=true", "aborting")
            if any(item not in log for item in expected) or "loading ShineEng.dll" in log:
                raise SystemExit(f"{value}: unexpected log\n{log}")
        elif "loading ShineEng.dll" not in log or "LoadLibraryA failed" not in log:
            raise SystemExit(f"{value}: expected original DLL path\n{log}")
    logfile = directory / "shine-rust.log"
    if logfile.exists():
        logfile.unlink()
    env["SHINE_RUST_ENGINE"] = "1"
    run = subprocess.run(["wine", str(directory / "Shine.exe"), "-DEDICATED", "-notcp"],
                         cwd=directory, env=env, timeout=120, capture_output=True)
    log = logfile.read_text(errors="replace") if logfile.exists() else ""
    if run.returncode == 0 or "game protocol and rule initialization" not in log or "loading ShineEng.dll" in log:
        raise SystemExit(f"-notcp: unexpected result\n{log}")
print("Rust engine toggle: DLL-free abort and opt-outs passed")
