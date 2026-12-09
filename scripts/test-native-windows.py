#!/usr/bin/env python3
"""Run the native Windows scaffold under Wine without any game files."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

root = Path(__file__).resolve().parents[1]
exe = root / "target/x86_64-pc-windows-gnu/release/ShineNative.exe"
with tempfile.TemporaryDirectory(prefix="shine-native-", dir="/tmp/opencode") as tmp:
    stage = Path(tmp)
    shutil.copy2(exe, stage / "ShineNative.exe")
    env = {k: v for k, v in os.environ.items() if not k.startswith("SHINE_")}
    env.update(WINEPREFIX="/tmp/opencode/shine-oracle-wine", WINEDEBUG="-all")
    result = subprocess.run(["wine", str(stage / "ShineNative.exe")], cwd=stage,
                            env=env, capture_output=True, timeout=120)
    stderr = result.stderr.decode(errors="replace")
    if result.returncode != 1 or "native windows startup" not in stderr \
            or "ConfigFileConstructAndLoad" not in stderr or "no game was launched" not in stderr:
        raise SystemExit(f"native startup failed: {result.returncode}\n{stderr}")
    if sorted(p.name for p in stage.iterdir()) != ["ShineNative.exe"]:
        raise SystemExit("native startup unexpectedly created files")
    print("PASS: native Windows startup without game DLLs")
