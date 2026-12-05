"""GDB Python command: shine-first-use BASE MANIFEST LOG.

Load with `source .../first-use-gdb.py` after connecting and stopping the target.
Manifest rows are RVA, expected first bytes in hex, and a label, separated by
whitespace. The caller is responsible for authenticating the loaded image.
"""
import gdb
import os
import shlex


class FirstUse(gdb.Breakpoint):
    def __init__(self, address, rva, label, output):
        kind = (gdb.BP_HARDWARE_BREAKPOINT if os.environ.get("SHINE_GDB_HARDWARE") == "1"
                else gdb.BP_BREAKPOINT)
        super().__init__(f"*{address:#x}", type=kind, internal=True)
        self.silent = True
        self.rva = rva
        self.label = label
        self.output = output

    def stop(self):
        self.enabled = False
        self.output.write(f"first-use rva=0x{self.rva:x} name={self.label}\n")
        self.output.flush()
        return False


class InstallFirstUse(gdb.Command):
    def __init__(self):
        super().__init__("shine-first-use", gdb.COMMAND_USER)
        self.output = None
        self.breakpoints = []

    def invoke(self, arg, from_tty):
        args = shlex.split(arg)
        if len(args) != 3:
            raise gdb.GdbError("usage: shine-first-use BASE MANIFEST LOG")
        if self.output is not None:
            raise gdb.GdbError("already installed; restart GDB for a new trace")
        base = int(gdb.parse_and_eval(args[0]))
        rows = []
        with open(args[1], encoding="utf-8") as manifest:
            for number, line in enumerate(manifest, 1):
                line = line.strip()
                if not line or line.startswith("#"):
                    continue
                try:
                    rva, expected, label = line.split()
                    rows.append((int(rva, 0), bytes.fromhex(expected), label))
                except ValueError as exc:
                    raise gdb.GdbError(f"invalid manifest line {number}: {exc}")
        if not rows or any(not expected for _, expected, _ in rows):
            raise gdb.GdbError("manifest must contain entries with expected bytes")
        if len({rva for rva, _, _ in rows}) != len(rows):
            raise gdb.GdbError("duplicate RVA in manifest")
        inferior = gdb.selected_inferior()
        skipped = []
        valid = []
        skip_mismatch = os.environ.get("SHINE_GDB_SKIP_MISMATCH") == "1"
        # Validate all bytes before planting any breakpoint.
        for rva, expected, label in rows:
            try:
                actual = bytes(inferior.read_memory(base + rva, len(expected)))
            except gdb.MemoryError:
                actual = None
            if actual != expected:
                if not skip_mismatch:
                    raise gdb.GdbError(f"entry bytes differ or unreadable at {rva:#x} ({label})")
                skipped.append((rva, label, actual))
            else:
                valid.append((rva, expected, label))
        if not valid:
            raise gdb.GdbError("no valid entries remain")
        self.output = open(args[2], "x", encoding="utf-8", buffering=1)
        try:
            self.output.write(f"first-use begin base={base:#x} entries={len(valid)} skipped={len(skipped)}\n")
            for rva, label, actual in skipped:
                detail = actual.hex() if actual is not None else "unreadable"
                self.output.write(f"skipped rva=0x{rva:x} name={label} actual={detail}\n")
            for rva, _, label in valid:
                self.breakpoints.append(FirstUse(base + rva, rva, label, self.output))
        except Exception:
            for breakpoint in self.breakpoints:
                breakpoint.delete()
            self.output.close()
            self.output = None
            raise
        gdb.write(f"Installed {len(valid)} first-use breakpoints, skipped {len(skipped)}; continue the target.\n")


InstallFirstUse()
