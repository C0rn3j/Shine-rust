#!/usr/bin/env python3
"""Run the boundary audit on a disposable x86 program with a known false split."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

from ghidra_mcp import SCRIPTS


FIXTURE = """
import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.AddressSet;
import ghidra.program.model.symbol.SourceType;

public class SplitFixture extends GhidraScript {
    public void run() throws Exception {
        var a = currentProgram.getMinAddress();
        disassemble(a);
        var db = currentProgram.getFunctionManager();
        db.createFunction("Head", a, new AddressSet(a,a), SourceType.USER_DEFINED);
        db.createFunction("Tail", a.add(1), new AddressSet(a.add(1),a.add(6)), SourceType.USER_DEFINED);
        disassemble(a.add(8));
        disassemble(a.add(12));
        db.createFunction("AfterNop", a.add(12), new AddressSet(a.add(12),a.add(14)), SourceType.USER_DEFINED);
        var data = currentProgram.getMemory().createInitializedBlock(
            "table", toAddr(0x1000), 4, (byte)0, monitor, false);
        data.setExecute(false);
        currentProgram.getMemory().setInt(data.getStart(), 8);
    }
}
"""


class BoundaryTests(unittest.TestCase):
    def test_false_split(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            scripts = root / "scripts"
            scripts.mkdir()
            shutil.copy(SCRIPTS / "ghidra/AuditFunctionBoundaries.java", scripts)
            (scripts / "SplitFixture.java").write_text(FIXTURE)
            binary = root / "split.bin"
            # DEC EAX; JZ +1; RET; RET 4; INT3; MOV EAX,EBX; RET; NOP; MOV EAX,ECX; RET
            binary.write_bytes(bytes.fromhex("48 74 01 c3 c2 04 00 cc 89 d8 c3 90 89 c8 c3"))
            output = root / "audit.json"
            result = subprocess.run([
                os.getenv("GHIDRA_HEADLESS", "/opt/ghidra/support/analyzeHeadless"),
                tmp, "fixture", "-import", str(binary), "-processor", "x86:LE:32:default",
                "-cspec", "windows", "-noanalysis", "-scriptPath", str(scripts),
                "-postScript", "SplitFixture.java", "-postScript", "AuditFunctionBoundaries.java",
                str(output)], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, timeout=120)
            self.assertTrue(output.exists(), result.stdout[-2400:])
            audit = json.loads(output.read_text())
            self.assertEqual(audit.get("decompiled_entries"), ["00000000", "00000001", "0000000c"], result.stdout[-1600:])
            findings = {(r["va"], r["reason"]) for r in audit["findings"]}
            for kind in ("incoming-flags", "fallthrough", "mixed-ret"):
                self.assertIn(("00000001", kind), findings)
            self.assertNotIn(("0000000c", "fallthrough"), findings)
            for kind in ("unowned-code", "possible-callback"):
                self.assertIn(("00000008", kind), findings)


if __name__ == "__main__":
    unittest.main()
