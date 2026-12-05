#!/usr/bin/env python3
"""Exercise first-use breakpoints against the original DLL in the oracle."""
import hashlib
import os
from pathlib import Path
import re
import select
import shutil
import signal
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
EXPECTED = "0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70"


def main():
    exe = ROOT / "target/i686-pc-windows-gnu/release/Shine.exe"
    dlls = ROOT.parent / "Bin"
    if not exe.is_file() or not (dlls / "ShineEng.dll").is_file():
        raise RuntimeError("build the release launcher and provide ../Bin/ShineEng.dll")
    if hashlib.sha256((dlls / "ShineEng.dll").read_bytes()).hexdigest() != EXPECTED:
        raise RuntimeError("engine DLL hash mismatch")
    env = {k: v for k, v in os.environ.items() if not k.startswith("SHINE_")}
    prefix_root = Path(os.environ.get("XDG_CACHE_HOME", Path.home() / ".cache"))
    prefix_root.mkdir(parents=True, exist_ok=True)
    env.update(WINEPREFIX=str((prefix_root / "shine-trace-wine").resolve()), WINEDEBUG="-all",
               SHINE_TEST_RENDER_PARSER="1", SHINE_TEST_DEBUG_READY="1",
               SHINE_GDB_HARDWARE="1", DEBUGINFOD_URLS="")
    with tempfile.TemporaryDirectory(prefix="shine-debug-") as tmp:
        work = Path(tmp)
        shutil.copy2(exe, work / "Shine.exe")
        for dll in dlls.glob("*.dll"):
            shutil.copy2(dll, work / dll.name)
        manifest = work / "entries.txt"
        manifest.write_text("0x263f0 53558b5c2410568b ParseRendererSelection\n"
                            "0x260f0 33c0 FUN_100260f0\n", encoding="utf-8")
        trace = work / "first-use.txt"
        launcher_log = work / "shine-rust.log"
        # Wine prints an OS-selected port; it accepts just one debugger client.
        server = subprocess.Popen(
            ["winedbg", "--gdb", "--no-start", str(work / "Shine.exe")],
            cwd=work, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
            text=True, bufsize=1, start_new_session=True)
        try:
            deadline = time.monotonic() + 60
            lines = []
            port = None
            while time.monotonic() < deadline and server.poll() is None:
                ready, _, _ = select.select([server.stdout], [], [], 1)
                if not ready:
                    continue
                line = server.stdout.readline()
                lines.append(line)
                match = re.search(r"target remote [^:\s]+:(\d+)", line)
                if match:
                    port = int(match.group(1))
                    break
            if port is None:
                raise RuntimeError("Wine debugger did not advertise a port: " + "".join(lines))
            # DebugBreak fires after LoadLibrary, before either tested function.
            python = (
                "import re; "
                f"text=open({str(launcher_log)!r}).read(); "
                "base=int(re.search(r'loaded engine=(0x[0-9a-fA-F]+)', text).group(1),16); "
                f"gdb.execute('shine-first-use %#x {manifest} {trace}' % base)"
            )
            commands = [
                "set pagination off", "set confirm off",
                f"target remote localhost:{port}", "continue",
                f"source {ROOT / 'scripts/first-use-gdb.py'}",
                f"python {python}", "continue",
            ]
            argv = ["gdb", "-q", "-batch"]
            for command in commands:
                argv.extend(["-ex", command])
            result = subprocess.run(argv, cwd=work, env=env, capture_output=True,
                                    text=True, timeout=90)
            print(result.stdout)
            if result.stderr:
                print(result.stderr, file=sys.stderr)
            log = launcher_log.read_text(errors="replace") if launcher_log.exists() else ""
            hits = trace.read_text() if trace.exists() else ""
            print(log)
            print(hits)
            if (result.returncode != 0
                    or "renderer parser comparison passed:" not in log
                    or "global reset comparison passed:" not in log
                    or "object field comparison passed:" not in log
                    or hits.count("name=ParseRendererSelection") != 1
                    or hits.count("name=FUN_100260f0") != 1):
                raise RuntimeError("debugger/oracle results incomplete")
            print("PASS: Wine/GDB recorded each repeatedly called DLL entry once.")
        finally:
            if server.poll() is None:
                os.killpg(server.pid, signal.SIGTERM)
                try:
                    server.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    os.killpg(server.pid, signal.SIGKILL)
                    server.wait()
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, RuntimeError, subprocess.TimeoutExpired) as exc:
        print(f"first-use Wine test failed: {exc}", file=sys.stderr)
        sys.exit(1)
