// Read-only prototype, structure and global review. Argument: output JSON.
// @category Shine
import com.google.gson.*;
import ghidra.app.script.GhidraScript;
import ghidra.program.model.data.*;
import ghidra.program.model.listing.*;
import ghidra.program.model.symbol.*;
import java.nio.file.*;

public class ValidateAnnotations extends GhidraScript {
    protected String scope() {
        return getScriptArgs().length > 1 ? getScriptArgs()[1] : "all";
    }

    private final JsonArray findings = new JsonArray();

    private void flag(String kind, Object key, String detail) {
        JsonObject row = new JsonObject();
        row.addProperty("kind", kind);
        row.addProperty("key", key.toString());
        row.addProperty("detail", detail);
        findings.add(row);
    }

    private void signatures() throws Exception {
        var ls = currentProgram.getListing();
        for (Function f : ls.getFunctions(true)) {
            monitor.checkCancelled();
            if (f.isThunk() || f.getSymbol().getSource() == SourceType.DEFAULT) continue;
            var a = f.getEntryPoint();
            String sig = f.getPrototypeString(true, true);
            if (Undefined.isUndefined(f.getReturnType())) flag("undefined-return", a, sig);
            boolean receiver = false;
            int stack = 0;
            for (Parameter p : f.getParameters()) {
                if (p.getName().matches("param_\\d+")) flag("generic-parameter", a, p.getName());
                if (p.getName().equals("this") && p.getDataType() instanceof Pointer ptr &&
                        ptr.getDataType() instanceof Structure) receiver = true;
                if (p.isStackVariable())
                    stack = Math.max(stack, p.getStackOffset() - 4 + ((p.getLength()+3)&~3));
            }
            String cc = f.getCallingConventionName();
            if ("__thiscall".equals(cc) && !receiver) flag("untyped-this", a, sig);
            if (f.hasVarArgs() || f.hasCustomVariableStorage() ||
                    !cc.matches("__(thiscall|stdcall|fastcall|cdecl)")) continue;
            int expected = cc.equals("__cdecl") ? 0 : stack;
            for (Instruction i : ls.getInstructions(f.getBody(), true)) {
                if (!i.getMnemonicString().equals("RET")) continue;
                long actual = i.getNumOperands() == 0 ? 0 : i.getScalar(0).getUnsignedValue();
                if (actual != expected)
                    flag("stack-cleanup", a, sig + " expected " + expected + " at " + i.getAddress() + ": " + i);
            }
        }
    }

    private void structures() throws Exception {
        var types = currentProgram.getDataTypeManager().getAllStructures();
        while (types.hasNext()) {
            monitor.checkCancelled();
            Structure s = types.next();
            for (var c : s.getDefinedComponents()) {
                String text = c.getDataType().getPathName() + " " + c.getComment();
                if (text.contains("-BAD-") || text.contains("was deleted") ||
                        (long)c.getOffset() + c.getLength() > s.getLength())
                    flag("structure-field", s.getPathName(), c.getOffset() + " " + text);
            }
        }
    }

    private void globals() throws Exception {
        var ls = currentProgram.getListing();
        for (Symbol sym : currentProgram.getSymbolTable().getAllSymbols(false)) {
            monitor.checkCancelled();
            if (sym.getSymbolType() != SymbolType.LABEL || sym.getSource() == SourceType.DEFAULT ||
                    !sym.isGlobal() || !sym.getAddress().isMemoryAddress()) continue;
            var a = sym.getAddress();
            if (ls.getInstructionContaining(a) != null) continue;
            Data d = ls.getDefinedDataContaining(a);
            String name = sym.getName();
            if (d == null || Undefined.isUndefined(d.getDataType())) flag("undefined-global", a, name);
            else if (!d.getAddress().equals(a)) flag("shadowed-global", a, name + " inside " + d.getAddress());
            else if (name.startsWith("g_cvar_") && d.isPointer()) flag("pointer-cvar", a, name);
            else if (name.startsWith("g_fl") && !(d.getBaseDataType() instanceof AbstractFloatDataType))
                flag("float-prefix", a, name + " " + d.getDataType());
        }
    }

    public void run() throws Exception {
        switch (scope()) {
            case "all" -> { signatures(); structures(); globals(); }
            case "signatures" -> signatures();
            case "globals" -> globals();
            default -> throw new IllegalArgumentException(scope());
        }
        JsonObject root = new JsonObject(), program = new JsonObject();
        program.addProperty("name", currentProgram.getName());
        program.addProperty("sha256", currentProgram.getExecutableSHA256());
        root.add("program", program);
        root.add("findings", findings);
        Path out = getScriptArgs().length == 0 ? askFile("New annotation report", "Save").toPath()
                                               : Path.of(getScriptArgs()[0]);
        Files.writeString(out, root.toString(), StandardOpenOption.CREATE_NEW);
    }
}
