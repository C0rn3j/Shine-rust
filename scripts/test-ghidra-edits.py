#!/usr/bin/env python3
"""Exercise commit and rollback against a disposable, never executed x86 fixture."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

from ghidra_mcp import SCRIPTS


FIXTURE = r"""
import com.google.gson.JsonObject;
import ghidra.program.model.data.IntegerDataType;
import ghidra.program.model.listing.LocalVariableImpl;
import ghidra.program.model.symbol.SourceType;
import java.util.Base64;

public class EditFixture extends ApplyFunctionEdits {
    public void run() throws Exception {
        String mode = getScriptArgs()[0];
        var a = currentProgram.getMinAddress();
        if (mode.equals("setup")) {
            disassemble(a);
            var f = createFunction(a, "Fixture");
            f.addLocalVariable(new LocalVariableImpl("saved", IntegerDataType.dataType,
                -8, currentProgram), SourceType.USER_DEFINED);
            println("FIXTURE_SETUP");
            return;
        }
        var f = getFunctionAt(a);
        if (mode.equals("check")) {
            println("FIXTURE_STATE " + f.getName() + " " + f.getCallingConventionName() +
                " " + f.getReturnType().getName() + " " + f.getParameter(0).getName() +
                " " + f.getLocalVariables()[0].getName() + " " + f.getLocalVariables()[0].getDataType().getName());
            return;
        }
        boolean fail = mode.equals("fail");
        var request = new JsonObject();
        request.addProperty("sha256", currentProgram.getExecutableSHA256());
        request.addProperty("revision", currentProgram.getModificationNumber());
        request.addProperty("function", a.toString());
        request.addProperty("prototype", fail ? "short __stdcall F(int other)" : "int __cdecl F(int input)");
        var edits = new JsonObject();
        var rename = new JsonObject();
        rename.addProperty("name", fail ? "shouldRollback" : "result");
        rename.addProperty("type", fail ? "int" : "uint");
        edits.add(fail ? "result" : "saved", rename);
        if (fail) edits.add("missing", rename);
        request.add("variables", edits);
        setScriptArgs(new String[]{"apply", Base64.getEncoder().encodeToString(request.toString().getBytes())});
        super.run();
    }
}
"""


class EditTests(unittest.TestCase):
    def test_persistence(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            shutil.copy(SCRIPTS / "ghidra/ApplyFunctionEdits.java", root)
            (root / "EditFixture.java").write_text(FIXTURE)
            binary = root / "fixture.bin"
            binary.write_bytes(bytes.fromhex("8b44240483c001c3"))  # return argument + 1

            def run(mode, marker):
                args = [os.getenv("GHIDRA_HEADLESS", "/opt/ghidra/support/analyzeHeadless"),
                        tmp, "sandbox", "-noanalysis", "-scriptPath", tmp]
                if mode == "setup":
                    args += ["-import", str(binary), "-processor", "x86:LE:32:default", "-cspec", "windows"]
                else:
                    args += ["-process", binary.name]
                result = subprocess.run(args + ["-postScript", "EditFixture.java", mode],
                                        stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                                        text=True, timeout=120)
                self.assertIn(marker, result.stdout, result.stdout[-2400:])
                if mode != "fail":
                    self.assertEqual(result.returncode, 0)

            state = "FIXTURE_STATE Fixture __cdecl int input result uint"
            run("setup", "FIXTURE_SETUP")
            run("apply", "SHINE_FUNCTION_EDITS_APPLIED")
            run("check", state)
            run("fail", "Unknown variable after prototype: missing")
            run("check", state)


if __name__ == "__main__":
    unittest.main()
