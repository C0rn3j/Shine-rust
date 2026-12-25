#!/usr/bin/env python3
"""Export progress inventories through the running Ghidra MCP server."""

import errno
import sys
import threading
import time
import urllib.error
from pathlib import Path

from ghidra_mcp import BINARIES, ROOT, Session, request

SCRIPT = ROOT / "shine-rust/scripts/ExportProgressInventory.java"
# The ShineMap CSVs and shinemap.json describe the v50 baseline only.
REPORT_BINARIES = {k: v for k, v in BINARIES.items() if k != "/ShineMap_v51.exe"}
HEARTBEAT_SECONDS = 15


def log(message):
    stamp = time.strftime("%H:%M:%S")
    print(f"[{stamp}] {message}", file=sys.stderr, flush=True)


def run_step(label, action):
    start = time.monotonic()
    log(f"{label}...")
    done = threading.Event()

    def heartbeat():
        while not done.wait(HEARTBEAT_SECONDS):
            log(f"{label} still running ({time.monotonic() - start:.0f}s elapsed)...")

    worker = threading.Thread(target=heartbeat, daemon=True)
    worker.start()
    try:
        result = action()
    except BaseException:
        done.set()
        worker.join(timeout=1)
        log(f"{label} failed after {time.monotonic() - start:.1f}s")
        raise
    done.set()
    worker.join(timeout=1)
    log(f"{label} done in {time.monotonic() - start:.1f}s")
    return result


def main():
    if sys.argv[1:] == ["--list-binaries"]:
        for binary in REPORT_BINARIES.values():
            print(binary)
        return 0
    if sys.argv[1:] == ["--list-programs"]:
        for program in REPORT_BINARIES:
            print(program)
        return 0
    if len(sys.argv) != 3:
        sys.exit("usage: export_progress_mcp.py BASE_URL OUTPUT_DIRECTORY")
    base, directory = sys.argv[1], Path(sys.argv[2])
    log(f"Connecting to Ghidra MCP at {base}")
    try:
        schema = request(base, "/mcp/schema")
    except urllib.error.URLError as exc:
        if isinstance(exc.reason, ConnectionRefusedError) or (
            isinstance(exc.reason, OSError) and exc.reason.errno == errno.ENOENT
        ):
            log("Ghidra MCP is not running; using offline headless export.")
            return 75
        raise
    if not any(item.get("path") == "/run_ghidra_script" for item in schema.get("tools", [])):
        raise RuntimeError("The reachable server does not advertise /run_ghidra_script")

    for program, binary in REPORT_BINARIES.items():
        name = binary.stem
        program_start = time.monotonic()
        session = Session(base, program, request)
        token = run_step(f"[{program}] Verifying baseline metadata & SHA-256", session.verify)
        steps = [
            ("inventory (ExportProgressInventory.java)",
             lambda: session.script(SCRIPT, directory / f"{name}-inventory.json")),
            ("analysis (ExportAnalysis.java)",
             lambda: session.report("inventory", directory / f"{name}-analysis.json")),
            ("validate (ValidateAnnotations.java)",
             lambda: session.report("validate", directory / f"{name}-validation.json")),
            ("stale (AuditStaleReferences.java)",
             lambda: session.report("stale", directory / f"{name}-texts.json", "--snapshot")),
            ("audit (AuditFunctionBoundaries.java, decompiles all functions)",
             lambda: session.report("audit", directory / f"{name}-audit.json")),
        ]
        total = len(steps)
        for index, (description, action) in enumerate(steps, start=1):
            run_step(f"[{program}] ({index}/{total}) {description}", action)
        session.check(token)
        elapsed = time.monotonic() - program_start
        log(f"[{program}] Export finished in {elapsed:.1f}s")
        print(f"Exported {program} through Ghidra MCP", flush=True)
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, ValueError, KeyError, RuntimeError) as exc:
        sys.exit(f"Ghidra MCP export failed: {exc}")
