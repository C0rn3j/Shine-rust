#!/usr/bin/env python3
"""Check opt-in renderer hook installation without the original renderer DLL."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

root = Path(__file__).resolve().parents[1]
exe = root / "target/i686-pc-windows-gnu/release/Shine.exe"
with tempfile.TemporaryDirectory(prefix="shine-rust-renderer-", dir="/tmp/opencode") as tmp:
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
               SHINE_RUST_RENDERER="1", SHINE_TEST_HOOKS_ONLY="1")
    run = subprocess.run(["wine", str(bin_dir / "Shine.exe")], cwd=bin_dir,
                         env=env, timeout=120, capture_output=True)
    logfile = bin_dir / "shine-rust.log"
    log = logfile.read_text(errors="replace") if logfile.exists() else ""
    expected = ["legacy fullscreen resolution clamp bypassed", "call RVA=0x13be04 ", "call RVA=0x13bec6 ",
                "Rust renderer scaffold installed", "hook installation test complete"]
    if run.returncode or any(item not in log for item in expected) or "RendOGL fixes unavailable" in log:
        raise SystemExit(f"renderer hook test failed: {run.returncode}\n{log}\n{run.stderr!r}")
    print("PASS: renderer hooks installed without RendOGL.dll (startup not exercised)")
