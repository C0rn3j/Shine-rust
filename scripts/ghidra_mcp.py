#!/usr/bin/env python3
"""Baseline-checked client for the local Ghidra HTTP bridge."""

import argparse
import base64
import difflib
import fcntl
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import urllib.parse
import urllib.request

ROOT = Path(__file__).resolve().parents[2]
SCRIPTS = Path(__file__).resolve().parent
CACHE_DIR = SCRIPTS.parent / ".cache" / "ghidra"
PROGRAMS = {
    "ShineEng": "0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70",
    "RendOGL": "24aea8b78d580fd190ab4ae786e0ad879e88ed648dbd0d74259a0f9bb6cae493",
    "RendD3D8": "61ea2d2a7003d635a9269e87a6833f8ca8d45c088b793e6d203ce17950f90d06",
    "ShineMap_v50": "de64f7d6fa57af0334c9e018584a3d690aeffa571025c70e199c91dcb009d6f0",
    "ShineMap_v51": "3d07660b6ff2bed62339d51d4eab8c3173e5e79d486fd9b25e2df6d6035dac02",
    "ShineRadiant": "e1fb325cb4a069ca86f2c15c98b474c48649b8db31045d28a8b21faf08c1b5a2",
}
BINARIES = {
    "/ShineEng.dll": ROOT / "Bin/ShineEng.dll",
    "/RendOGL.dll": ROOT / "Bin/RendOGL.dll",
    "/RendD3D8.dll": ROOT / "NMG/HTT/Bin/RendD3D8.dll",
    "/ShineMap_v50.exe": ROOT / "Shine-archive/tools/ShineTools_extracted/ShineMap.exe",
    "/ShineMap_v51.exe": ROOT / "Bin/srad/ShineRadiant/ShineMap.exe",
    "/ShineRadiant.exe": ROOT / "Bin/srad/ShineRadiant/ShineRadiant.exe",
}
REPORTS = {"audit": "AuditFunctionBoundaries", "validate": "ValidateAnnotations",
           "inventory": "ExportAnalysis", "stale": "AuditStaleReferences"}
# MCP copies only one Java file into its script bundle. Use the same scoped
# implementation as the corresponding Script Manager subclasses.
SCOPES = {"signatures": "validate", "globals": "validate", "structures": "validate",
          "quick": "audit", "callbacks": "audit",
          "unregistered": "audit", "classes": "inventory", "calls": "inventory",
          "vtables": "inventory"}


def cache_path(program, base_dir=None):
    return (Path(base_dir) if base_dir is not None else CACHE_DIR) / Path(program).stem


def request(base, path, *, query=None, body=None, timeout=15):
    url = base.rstrip("/") + path
    if query:
        url += "?" + urllib.parse.urlencode(query)
    data = None if body is None else json.dumps(body).encode()
    headers = {} if body is None else {"Content-Type": "application/json"}
    with urllib.request.urlopen(urllib.request.Request(url, data=data, headers=headers),
                                timeout=timeout) as response:
        return json.load(response)


class Session:
    def __init__(self, base, program, transport=request):
        if program not in BINARIES:
            raise ValueError(f"Expected an explicit project path, got {program!r}")
        self.base, self.program, self.transport = base, program, transport
        self.digest = PROGRAMS[Path(program).stem]
        self.binary = BINARIES[program].resolve()
        self.identity = None

    def _call(self, path, body=None, timeout=120, **params):
        result = self.transport(self.base, "/" + path, query={**params, "program": self.program},
                                body=body, timeout=timeout)
        if result.get("error") or result.get("success") is False or result.get("failed"):
            raise RuntimeError(f"{path}: {result}")
        return result

    def token(self):
        return self._call("get_change_token")["token"]

    def verify(self):
        info = self._call("get_metadata")
        if Path(info.get("executable_path", "")).resolve() != self.binary:
            raise RuntimeError(f"{self.program}: unexpected executable path: {info}")
        opts = self._call("get_program_options", group="Program Information")
        values = {item["name"]: item["value"] for item in opts["options"]}
        if values.get("Executable SHA256", "").lower() != self.digest:
            raise RuntimeError(f"{self.program}: unexpected recorded SHA-256")
        token = self.token()
        stat = self.binary.stat()
        key = (self.base, token.split(":")[1], stat.st_dev, stat.st_ino,
               stat.st_size, stat.st_mtime_ns, stat.st_ctime_ns)
        if self.identity != key:
            if hashlib.sha256(self.binary.read_bytes()).hexdigest() != self.digest:
                raise RuntimeError(f"{self.program}: on-disk SHA-256 mismatch")
            self.identity = key
        return token

    def check(self, token):
        if self.token() != token:
            raise RuntimeError("Program changed during operation; discard results and retry")

    def script(self, script, output, *args):
        token = self.verify()
        output = Path(output).absolute()
        if output.suffix != ".json" or output.is_symlink():
            raise ValueError("Expected a .json output file, not a symlink")
        output.parent.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=output.parent) as tmp:
            fresh = Path(tmp) / "report.json"
            words = [str(fresh), *args]
            if any(not w or any(c.isspace() for c in w) for w in words):
                raise ValueError("MCP script arguments cannot contain whitespace or be empty")
            # The bridge copies scripts to a shared OSGi bundle for all programs.
            with Path(__file__).open("rb") as lock:
                fcntl.flock(lock, fcntl.LOCK_EX)
                self.check(token)
                result = self._call("run_ghidra_script", {
                    "script_name": str(script), "args": " ".join(words), "timeout_seconds": 300,
                }, timeout=320)
            if not result.get("success") or not fresh.is_file():
                raise RuntimeError(f"{self.program}: script failed: {result}")
            with fresh.open() as stream:
                report = json.load(stream)
            if report["program"]["sha256"].lower() != self.digest:
                raise RuntimeError("Exported inventory SHA-256 mismatch")
            self.check(token)
            # Keep the exporter's no-clobber guarantee, including concurrent writers.
            os.link(fresh, output)
            return report

    def report(self, name, output, *args):
        source = REPORTS[SCOPES.get(name, name)]
        if name in SCOPES:
            args = (name,)
        return self.script(SCRIPTS / "ghidra" / (source + ".java"), output, *args)

    def layout(self, path, size, fields):
        with tempfile.TemporaryDirectory() as tmp:
            inventory = self.script(SCRIPTS / "ExportProgressInventory.java",
                                    Path(tmp) / "inventory.json")
            assert_layout(inventory, path, size, fields)

    def decompile(self, addresses):
        """Return a consistent snapshot, keyed by function entry VA."""
        addresses = list(dict.fromkeys(addresses))
        if not addresses or any(not re.fullmatch("[0-9a-fA-F]{8}", a) for a in addresses):
            raise ValueError("Use eight-digit hexadecimal VAs")
        token = self.verify()
        rows = {}
        for i in range(0, len(addresses), 20):
            batch = addresses[i:i+20]
            data = self._call("get_functions", functions=",".join(batch),
                              fields="entry_point,signature,decompiled_code")["functions"]
            for addr in batch:
                row = data.get(addr, {})
                if not row.get("decompiled_code") or row.get("entry_point", "").lower() != addr.lower():
                    raise RuntimeError(f"{addr} is not a decompilable entry: {row.get('error', '')}")
                rows[addr.lower()] = row
        self.check(token)
        return token, rows

    def check_cache(self, directory=None):
        """Check whether the local decompile cache matches the verified live program."""
        token = self.verify()
        target = cache_path(self.program, directory)
        manifest_path = target / "manifest.json"
        if not manifest_path.is_file():
            return {"fresh": False, "path": str(target), "program": self.program,
                    "sha256": self.digest, "live_token": token, "cached_token": None,
                    "function_count": 0, "reason": "missing"}
        try:
            manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
        except (OSError, ValueError):
            return {"fresh": False, "path": str(target), "program": self.program,
                    "sha256": self.digest, "live_token": token, "cached_token": None,
                    "function_count": 0, "reason": "invalid"}
        if manifest.get("sha256", "").lower() != self.digest:
            reason = "sha256-mismatch"
        elif manifest.get("change_token") != token:
            reason = "token-mismatch"
        else:
            reason = "ok"
        return {"fresh": reason == "ok", "path": str(target), "program": self.program,
                "sha256": self.digest, "live_token": token,
                "cached_token": manifest.get("change_token"),
                "function_count": manifest.get("function_count", 0), "reason": reason}

    def export_cache(self, directory=None, *, force=False):
        """Export every decompiled function to .cache/ghidra/<DLL>/<va>.c with manifest.json."""
        status = self.check_cache(directory)
        if status["fresh"] and not force:
            return dict(status, exported=False)
        token = status["live_token"]
        target = Path(status["path"])
        target.parent.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=target.parent) as tmp:
            tmp_dir = Path(tmp)
            dump = tmp_dir / "cache.json"
            report = self.script(SCRIPTS / "ghidra" / "ExportDecompileCache.java", dump)
            self.check(token)
            functions = report["functions"]
            failed = report.get("failed", [])
            stage = tmp_dir / "stage"
            stage.mkdir()
            for va, entry in functions.items():
                if not re.fullmatch("[0-9a-fA-F]+", va):
                    raise ValueError(f"Unexpected function address in cache export: {va!r}")
                header = f"// {va.lower()} {entry['name']}\n// {entry['signature']}\n\n"
                (stage / f"{va.lower()}.c").write_text(header + entry["code"], encoding="utf-8")
            manifest = {
                "program": self.program,
                "sha256": self.digest,
                "change_token": token,
                "function_count": len(functions),
                "failed_count": len(failed),
            }
            (stage / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
            backup = target.parent / (target.name + ".old")
            if backup.exists():
                shutil.rmtree(backup)
            moved_old = False
            if target.exists():
                os.replace(target, backup)
                moved_old = True
            try:
                os.replace(stage, target)
            except Exception:
                if moved_old and not target.exists():
                    os.replace(backup, target)
                raise
            if moved_old:
                shutil.rmtree(backup)
        return {"fresh": True, "exported": True, "path": str(target), "program": self.program,
                "sha256": self.digest, "change_token": token,
                "function_count": len(functions), "failed_count": len(failed)}

    def create_struct(self, name, expected_size, fields, *, category="/ghidra-mcp", dry_run=False):
        """Create a struct, move it to category (#721), and assert its exact byte size."""
        if not isinstance(name, str) or not name.strip():
            raise ValueError("Expected a non-empty struct name")
        if not isinstance(expected_size, int) or expected_size <= 0:
            raise ValueError("Expected a positive integer byte size")
        if (not isinstance(fields, list) or not fields
                or any(not isinstance(f, dict) or not str(f.get("name", "")).strip()
                       or not str(f.get("type", "")).strip() for f in fields)):
            raise ValueError("Expected a non-empty list of {name, type} field objects")
        token = self.verify()
        if dry_run:
            return {"dry_run": True, "program": self.program, "token": token,
                    "name": name, "category": category, "expected_size": expected_size,
                    "fields": fields}
        self._call("create_struct", {"name": name, "category_path": category, "fields": fields})
        self._call("move_data_type_to_category", {"type_name": name, "category_path": category})
        layout = self._call("get_struct_layout", struct_name=name)
        if layout.get("size") != expected_size:
            raise RuntimeError(f"{name}: expected {expected_size}B, got {layout.get('size')}B")
        return {"status": "success", "program": self.program, "name": name,
                "category": category, "size": layout["size"], "fields": layout.get("fields", [])}

    def edit(self, address, *, prototype=None, variables=None, apply=False, expected=None):
        """One transaction per request. Never retry a write after a timeout."""
        if prototype is None and variables is None:
            raise ValueError("Provide a prototype, variables or both")
        token, before = self.decompile([address])
        if prototype is not None:
            if not isinstance(prototype, str) or not prototype.strip():
                raise ValueError("Expected a C declaration")
            path = "set_function_prototype"
            body = {"function_address": address, "prototype": prototype}
        if variables is not None:
            if not isinstance(variables, dict) or not variables:
                raise ValueError("Expected a nonempty variable mapping")
            path = "set_variables"
            body = {"function": address, "variables": variables}
            if prototype is not None:
                for key, change in variables.items():
                    if (key.startswith("Stack[") or not isinstance(change, dict) or not change
                            or change.keys() - {"name", "type"}
                            or any(not isinstance(v, str) or not v.strip() for v in change.values())):
                        raise ValueError("Combined edits require named variables with name/type fields")
                    if change.get("name") != key and change.get("name") in variables:
                        raise ValueError("A rename would collide with another variable in this batch")
                path = "run_ghidra_script"
                body["prototype"] = prototype
        # Some bridge versions silently ignore dry_run in a POST body.
        payload = json.dumps([self.base, self.program, token, path, body], sort_keys=True)
        ticket = hashlib.sha256(payload.encode()).hexdigest()
        if not apply:
            return {"current": before[address.lower()]["signature"], "request": body,
                    "token": ticket}
        if ticket != expected:
            raise RuntimeError("Apply requires the current preview token")
        if path == "run_ghidra_script":
            packet = dict(body, sha256=self.digest, revision=int(token.rsplit(":", 1)[1]))
            encoded = base64.b64encode(json.dumps(packet, sort_keys=True).encode()).decode()
            with Path(__file__).open("rb") as lock:
                fcntl.flock(lock, fcntl.LOCK_EX)
                self.check(token)
                result = self._call(path, {
                    "script_name": str(SCRIPTS / "ghidra/ApplyFunctionEdits.java"),
                    "args": "apply " + encoded, "timeout_seconds": 120,
                }, timeout=140)
            if not result.get("success") or "SHINE_FUNCTION_EDITS_APPLIED" not in result.get("console_output", ""):
                raise RuntimeError("Unconfirmed combined edit; inspect the function before retrying")
            result = {"success": True, "function": address}
        else:
            self.check(token)
            result = self._call(path, body)
        _, after = self.decompile([address])
        def lines(snapshot):
            return snapshot[address.lower()]["decompiled_code"].splitlines(True)
        return {"result": result, "diff": "".join(difflib.unified_diff(
            lines(before), lines(after), "before", "after"))}


def assert_layout(inventory, path, size, fields):
    """Verify a mapping of field name to byte offset from ExportProgressInventory."""
    row = next((s for s in inventory["structs"] if s["path"] == path), None)
    if row is None:
        raise ValueError(f"Missing structure: {path}")
    offsets = {c["name"]: c["offset"] for c in row["fields"]}
    if row["size"] != size or any(offsets.get(k) != v for k, v in fields.items()):
        raise ValueError(f"Layout mismatch: {path} size={row['size']} offsets={offsets}")


def diagnostics(code):
    return sorted(set(re.findall(r"WARNING:[^\n]*|\b(?:unaff|in_stack|extraout)_\w+", code)))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--url", default=os.getenv("GHIDRA_MCP_URL", "http://127.0.0.1:8089"))
    parser.add_argument("program", choices=list(BINARIES))
    commands = parser.add_subparsers(dest="command", required=True)
    for name in (*REPORTS, *SCOPES):
        cmd = commands.add_parser(name)
        cmd.add_argument("output", type=Path)
        if name == "stale":
            cmd.add_argument("names", nargs="+")
    cmd = commands.add_parser("layout")
    cmd.add_argument("path")
    cmd.add_argument("size", type=lambda s: int(s, 0))
    cmd.add_argument("fields", type=json.loads, help="JSON field name to byte offset mapping")
    cmd = commands.add_parser("decompile")
    cmd.add_argument("directory", type=Path)
    cmd.add_argument("addresses", nargs="+")
    cmd.add_argument("--compare", type=Path, help="directory with earlier .c snapshots")
    cmd = commands.add_parser("edit")
    cmd.add_argument("address")
    cmd.add_argument("--prototype")
    cmd.add_argument("--variables", type=json.loads)
    cmd.add_argument("--apply", metavar="PREVIEW_TOKEN")
    cmd = commands.add_parser("export-cache")
    cmd.add_argument("--dir", type=Path, help="cache root directory (default: .cache/ghidra)")
    cmd.add_argument("--force", action="store_true", help="re-export even if manifest is fresh")
    cmd = commands.add_parser("check-cache")
    cmd.add_argument("--dir", type=Path, help="cache root directory (default: .cache/ghidra)")
    cmd = commands.add_parser("create-struct")
    cmd.add_argument("name")
    cmd.add_argument("size", type=lambda s: int(s, 0))
    cmd.add_argument("fields", type=json.loads, help="JSON list of {name, type} field objects")
    cmd.add_argument("--category", default="/ghidra-mcp")
    cmd.add_argument("--dry-run", action="store_true")
    args = parser.parse_args()
    session = Session(args.url, args.program)
    if args.command == "layout":
        if not isinstance(args.fields, dict):
            parser.error("Expected a JSON field mapping")
        session.layout(args.path, args.size, args.fields)
        print(args.path, "layout OK")
    elif args.command == "create-struct":
        print(json.dumps(session.create_struct(args.name, args.size, args.fields,
                                               category=args.category, dry_run=args.dry_run), indent=2))
    elif args.command == "export-cache":
        print(json.dumps(session.export_cache(args.dir, force=args.force), indent=2))
    elif args.command == "check-cache":
        status = session.check_cache(args.dir)
        print(json.dumps(status, indent=2))
        if not status["fresh"]:
            sys.exit(1)
    elif args.command == "edit":
        print(json.dumps(session.edit(args.address, prototype=args.prototype, variables=args.variables,
                                      apply=args.apply is not None, expected=args.apply), indent=2))
    elif args.command == "decompile":
        token, rows = session.decompile(args.addresses)
        args.directory.mkdir(parents=True, exist_ok=True)
        print(token)
        for addr, row in rows.items():
            code = row["decompiled_code"]
            hints = set(diagnostics(code))
            if args.compare:
                previous = (args.compare / (addr + ".c")).read_text()
                hints.difference_update(diagnostics(previous))
                print("".join(difflib.unified_diff(previous.splitlines(True), code.splitlines(True),
                                                   "before/" + addr, "after/" + addr)), end="")
            with (args.directory / (addr + ".c")).open("x") as stream:
                stream.write(code)
            print(addr, row["signature"], *sorted(hints))
    else:
        report = session.report(args.command, args.output, *getattr(args, "names", []))
        print(args.output, {k: len(v) for k, v in report.items() if isinstance(v, list)})
        if args.command == "stale":
            patterns = [part for name in args.names for part in ("-e", name)]
            search = subprocess.run(["git", "grep", "-nIF", *patterns, "--", "."],
                                    cwd=SCRIPTS.parent)
            if search.returncode not in (0, 1):
                raise RuntimeError("Repository search failed")


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, RuntimeError, KeyError) as exc:
        sys.exit(f"Ghidra MCP: {exc}")
