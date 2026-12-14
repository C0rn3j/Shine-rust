#!/usr/bin/env python3
"""Export both progress inventories through the running Ghidra MCP server."""

import errno
import json
import sys
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SCRIPT = ROOT / "shine-rust/scripts/ExportProgressInventory.java"
PROGRAMS = {
    "ShineEng": "0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70",
    "RendOGL": "24aea8b78d580fd190ab4ae786e0ad879e88ed648dbd0d74259a0f9bb6cae493",
}


def request(base, path, *, query=None, body=None, timeout=15):
    url = base.rstrip("/") + path
    if query:
        url += "?" + urllib.parse.urlencode(query)
    data = None if body is None else json.dumps(body).encode()
    headers = {} if body is None else {"Content-Type": "application/json"}
    with urllib.request.urlopen(urllib.request.Request(url, data=data, headers=headers),
                                timeout=timeout) as response:
        return json.load(response)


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

    for name, digest in PROGRAMS.items():
        program = f"/{name}.dll"
        query = {"program": program}
        metadata = request(base, "/get_metadata", query=query)
        expected = (ROOT / "Bin" / f"{name}.dll").resolve()
        if Path(metadata.get("executable_path", "")).resolve() != expected:
            raise RuntimeError(f"{program}: unexpected executable path: {metadata}")
        options = request(base, "/get_program_options",
                          query={**query, "group": "Program Information"})
        values = {item["name"]: item["value"] for item in options["options"]}
        if values.get("Executable SHA256", "").lower() != digest:
            raise RuntimeError(f"{program}: unexpected recorded SHA-256")
        output = directory / f"{name}-inventory.json"
        if any(c.isspace() for c in str(output)):
            raise RuntimeError("MCP script arguments cannot contain whitespace")
        result = request(base, "/run_ghidra_script", query=query, body={
            "script_name": str(SCRIPT), "args": str(output), "timeout_seconds": 300,
        }, timeout=320)
        if not result.get("success") or not output.is_file():
            raise RuntimeError(f"{program}: export failed: {result}")
        with output.open() as stream:
            inventory = json.load(stream)
        if inventory.get("program", {}).get("sha256", "").lower() != digest:
            raise RuntimeError(f"{program}: exported inventory SHA-256 mismatch")
        print(f"Exported {program} through Ghidra MCP")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, ValueError, KeyError, RuntimeError) as exc:
        sys.exit(f"Ghidra MCP export failed: {exc}")
