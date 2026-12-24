// Apply a reviewed prototype and named variables together. Use ghidra_mcp.py edit.
// @category Shine
import com.google.gson.*;
import ghidra.app.cmd.function.*;
import ghidra.app.decompiler.DecompInterface;
import ghidra.app.script.GhidraScript;
import ghidra.app.util.parser.FunctionSignatureParser;
import ghidra.program.model.data.DataTypeConflictHandler;
import ghidra.program.model.listing.*;
import ghidra.program.model.pcode.*;
import ghidra.program.model.symbol.SourceType;
import ghidra.util.data.DataTypeParser;
import java.nio.charset.StandardCharsets;
import java.util.*;
import java.util.regex.Pattern;

public class ApplyFunctionEdits extends GhidraScript {
    private static final SourceType USER = SourceType.USER_DEFINED;

    private void signature(Function f, String text) throws Exception {
        var parser = new FunctionSignatureParser(currentProgram.getDataTypeManager(), null);
        var convention = Pattern.compile("\\b__(cdecl|thiscall|stdcall|fastcall)\\b")
            .matcher(text.substring(0, text.indexOf('(')));
        String cc = convention.find() ? convention.group() : null;
        if (cc != null) text = text.substring(0, convention.start()) + text.substring(convention.end());
        var sig = parser.parse(f.getSignature(), text);
        if (cc != null) sig.setCallingConvention(cc);
        var apply = new ApplyFunctionSignatureCmd(f.getEntryPoint(), sig, USER,
            cc == null, false, DataTypeConflictHandler.DEFAULT_HANDLER, FunctionRenameOption.NO_CHANGE);
        if (!apply.applyTo(currentProgram, monitor))
            throw new IllegalArgumentException("Signature: " + apply.getStatusMsg());
        if (cc != null && !cc.equals(f.getCallingConventionName()))
            throw new IllegalStateException("Calling convention was not applied");
    }

    private void variables(Function f, JsonObject edits) throws Exception {
        var db = currentProgram.getDataTypeManager();
        var parser = new DataTypeParser(db, db, null, DataTypeParser.AllowedDataTypes.FIXED_LENGTH);
        var decompiler = new DecompInterface();
        try {
            if (!decompiler.openProgram(currentProgram))
                throw new IllegalStateException(decompiler.getLastMessage());
            var result = decompiler.decompileFunction(f, 45, monitor);
            if (!result.decompileCompleted()) throw new IllegalStateException(result.getErrorMessage());
            var symbols = result.getHighFunction().getLocalSymbolMap().getSymbols();
            Map<String, HighSymbol> locals = new HashMap<>();
            while (symbols.hasNext()) {
                var symbol = symbols.next();
                if (locals.put(symbol.getName(), symbol) != null && edits.has(symbol.getName()))
                    throw new IllegalArgumentException("Ambiguous variable: " + symbol.getName());
            }
            for (var entry : edits.entrySet()) {
                String key = entry.getKey();
                JsonObject change = entry.getValue().getAsJsonObject();
                if (change.size() == 0 || !Set.of("name", "type").containsAll(change.keySet()))
                    throw new IllegalArgumentException("Expected name and/or type for " + key);
                var symbol = locals.get(key);
                String name = change.has("name") ? change.get("name").getAsString() : key;
                var type = change.has("type") ? parser.parse(change.get("type").getAsString()) : null;
                if (name.isBlank() || key.equals("this") || (change.has("type") && type == null))
                    throw new IllegalArgumentException("Invalid variable edit: " + key);
                // Unused parameters need not be present in the decompiler's symbol map.
                Variable stored = null;
                for (Variable v : f.getAllVariables()) {
                    if (!key.equals(v.getName())) continue;
                    if (stored != null || v instanceof Parameter p && p.isAutoParameter())
                        throw new IllegalArgumentException("Ambiguous or automatic variable: " + key);
                    stored = v;
                }
                if (stored != null) {
                    if (type != null) stored.setDataType(type, USER);
                    if (!name.equals(key)) stored.setName(name, USER);
                } else if (symbol != null && !symbol.isParameter()) {
                    HighFunctionDBUtil.updateDBVariable(symbol, name, type, USER);
                } else throw new IllegalArgumentException("Unknown variable after prototype: " + key);
            }
        } finally {
            decompiler.dispose();
        }
    }

    public void run() throws Exception {
        String[] args = getScriptArgs();
        if (args.length != 2 || !args[0].equals("apply"))
            throw new IllegalArgumentException("Use ghidra_mcp.py edit with a reviewed preview token");
        var data = JsonParser.parseString(new String(Base64.getDecoder().decode(args[1]),
            StandardCharsets.UTF_8)).getAsJsonObject();
        int tx = currentProgram.startTransaction("Apply prototype and variable edits");
        boolean commit = false;
        try {
            if (!data.get("sha256").getAsString().equalsIgnoreCase(currentProgram.getExecutableSHA256())
                    || data.get("revision").getAsLong() != currentProgram.getModificationNumber())
                throw new IllegalStateException("Wrong binary or stale revision");
            Function f = getFunctionAt(toAddr(data.get("function").getAsString()));
            if (f == null || f.isThunk() || f.hasCustomVariableStorage())
                throw new IllegalArgumentException("Requires an ordinary function with dynamic storage");
            signature(f, data.get("prototype").getAsString());
            variables(f, data.getAsJsonObject("variables"));
            monitor.checkCancelled();
            commit = true;
        } finally {
            currentProgram.endTransaction(tx, commit);
        }
        println("SHINE_FUNCTION_EDITS_APPLIED");
    }
}
