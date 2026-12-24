#!/usr/bin/env python3
"""Export both progress inventories through the running Ghidra MCP server."""

import errno
import sys
import urllib.error
from pathlib import Path

from ghidra_mcp import PROGRAMS, ROOT, Session, request

SCRIPT = ROOT / "shine-rust/scripts/ExportProgressInventory.java"


def main():
    if len(sys.argv) != 3:
        sys.exit("usage: export_progress_mcp.py BASE_URL OUTPUT_DIRECTORY")
    base, directory = sys.argv[1], Path(sys.argv[2])
    try:
        schema = request(base, "/mcp/schema")
    except urllib.error.URLError as exc:
        if isinstance(exc.reason, ConnectionRefusedError) or (
            isinstance(exc.reason, OSError) and exc.reason.errno == errno.ENOENT
        ):
            print("Ghidra MCP is not running; using offline headless export.", file=sys.stderr)
            return 75
        raise
    if not any(item.get("path") == "/run_ghidra_script" for item in schema.get("tools", [])):
        raise RuntimeError("The reachable server does not advertise /run_ghidra_script")

    for name in PROGRAMS:
        program = f"/{name}.dll"
        session = Session(base, program, request)
        token = session.verify()
        session.script(SCRIPT, directory / f"{name}-inventory.json")
        session.report("inventory", directory / f"{name}-analysis.json")
        session.report("validate", directory / f"{name}-validation.json")
        session.report("stale", directory / f"{name}-texts.json", "--snapshot")
        session.report("audit", directory / f"{name}-audit.json")
        session.check(token)
        print(f"Exported {program} through Ghidra MCP")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, ValueError, KeyError, RuntimeError) as exc:
        sys.exit(f"Ghidra MCP export failed: {exc}")
