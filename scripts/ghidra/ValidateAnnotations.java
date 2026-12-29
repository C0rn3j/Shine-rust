// Read-only prototype, structure and global review. Argument: output JSON.
// @category Shine
import com.google.gson.*;
import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.Address;
import ghidra.program.model.data.*;
import ghidra.program.model.listing.*;
import ghidra.program.model.symbol.*;
import java.nio.file.*;
import java.util.Locale;
import java.util.regex.Pattern;

public class ValidateAnnotations extends GhidraScript {
    protected String scope() {
        return getScriptArgs().length > 1 ? getScriptArgs()[1] : "all";
    }

    private final JsonArray findings = new JsonArray();
    private static final Pattern CC = Pattern.compile("\\b__(cdecl|stdcall|fastcall|thiscall)\\b");
    private static final Pattern ARGS = Pattern.compile(
        "(?i)\\b(\\d{1,3})\\s+(?:explicit\\s+|stack\\s+)?(?:args?|arguments?|parameters?|params?)\\b");
    private static final Pattern RETURNS = Pattern.compile(
        "(?im)(?:^|[.;])\\h*(?:[-*@]\\h*)?returns?\\h*(?::|=|\\h)\\h*" +
        "(void|nothing|a pointer|a value|true|false|NULL|[01])(?=[.,;\\s]|$)");
    private static final Pattern PREFIX = Pattern.compile("^g_([a-z]+)(?=[A-Z_0-9])");

    private DataType base(DataType type) {
        return type instanceof TypeDef alias ? alias.getBaseDataType() : type;
    }

    private void comments(Function f, String sig) {
        var a = f.getEntryPoint();
        String text = String.join("\n", f.getComment(), f.getRepeatableComment(),
            currentProgram.getListing().getComment(CommentType.PRE, a));
        String cc = f.getCallingConventionName();
        var conv = CC.matcher(text);
        if (cc.startsWith("__") && conv.find() && !conv.group().equals(cc))
            flag("comment-convention", a, conv.group() + " vs " + sig);
        var args = ARGS.matcher(text);
        if (!f.hasVarArgs() && args.find()) {
            int count = 0;
            boolean stack = args.group().toLowerCase().contains("stack");
            for (var p : f.getParameters())
                if (stack ? p.isStackVariable() : !p.isAutoParameter()) count++;
            if (Integer.parseInt(args.group(1)) != count)
                flag("comment-arguments", a, args.group() + " vs " + sig);
        }
        var ret = RETURNS.matcher(text);
        DataType type = base(f.getReturnType());
        if (!Undefined.isUndefined(type) && ret.find()) {
            boolean expectsVoid = ret.group(1).matches("(?i)void|nothing");
            if (expectsVoid != (type instanceof VoidDataType) ||
                    (ret.group(1).equalsIgnoreCase("a pointer") && !(type instanceof Pointer)))
                flag("comment-return", a, ret.group() + " vs " + sig);
        }
    }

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
            if (f.getSymbol().getSource() == SourceType.DEFAULT) continue;
            var a = f.getEntryPoint();
            String sig = f.getPrototypeString(false, true);
            comments(f, sig);
            if (Undefined.isUndefined(f.getReturnType())) flag("undefined-return", a, sig);
            boolean receiver = false;
            int stack = 0;
            for (Parameter p : f.getParameters()) {
                if (p.getName().matches("param_\\d+")) flag("generic-parameter", a, p.getName());
                if (p.getName().equals("this") && base(p.getDataType()) instanceof Pointer ptr &&
                        base(ptr.getDataType()) instanceof Structure) receiver = true;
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
                if (base(c.getDataType()) instanceof Array array && array.getNumElements() > 0 &&
                        (c.getLength() != array.getLength() || (array.getDataType().getLength() > 0 &&
                         array.getElementLength() != array.getDataType().getAlignedLength())))
                    flag("array-layout", s.getPathName(), c.getOffset() + " " + array.getPathName());
            }
        }
        var all = currentProgram.getDataTypeManager().getAllDataTypes();
        while (all.hasNext()) {
            monitor.checkCancelled();
            if (!(all.next() instanceof TypeDef alias) || !(base(alias) instanceof Pointer ptr)) continue;
            long delta = ComponentOffsetSettingsDefinition.DEF.getValue(alias.getDefaultSettings());
            if (delta == 0) continue;
            var target = base(ptr.getDataType());
            if (target == null || delta < 0 || delta >= target.getLength() ||
                    alias.getLength() != currentProgram.getDefaultPointerSize())
                flag("adjusted-pointer", alias.getPathName(), "offset=" + delta + " target=" + ptr.getPathName());
        }
    }

    private boolean matches(String prefix, DataType t) {
        boolean integer = t instanceof AbstractIntegerDataType ||
            t instanceof ghidra.program.model.data.Enum || t instanceof BooleanDataType;
        return switch (prefix) {
            case "n", "u" -> integer;
            case "dw" -> integer && t.getLength() == 4;
            case "w" -> integer && t.getLength() == 2;
            case "b" -> integer && (t.getLength() == 1 || t.getLength() == 4);
            case "fl" -> t instanceof AbstractFloatDataType && t.getLength() == 4;
            case "dbl" -> t instanceof AbstractFloatDataType && t.getLength() == 8;
            case "s" -> t instanceof Composite;
            case "p", "pfn" -> t instanceof Pointer;
            case "pp" -> t instanceof Pointer p && base(p.getDataType()) instanceof Pointer;
            case "sz", "psz" -> t instanceof AbstractStringDataType ||
                (t instanceof Pointer p && p.getDataType() != null && p.getDataType().getLength() == 1) ||
                (t instanceof Array a && a.getElementLength() == 1);
            case "a" -> t instanceof Array;
            case "ab" -> t instanceof Array a && a.getElementLength() == 1;
            case "af", "afl" -> t instanceof Array a && base(a.getDataType()) instanceof AbstractFloatDataType;
            case "an" -> t instanceof Array a && matches("n", base(a.getDataType()));
            case "ap", "apsz" -> t instanceof Array a && base(a.getDataType()) instanceof Pointer;
            default -> true;
        };
    }

    private void callback(Data d, boolean namedCallback) throws Exception {
        if (d == null || !d.isInitializedMemory()) return;
        if (d.isArray() || d.isStructure()) {
            if (d.isArray() && base(d.getBaseDataType()) instanceof Array a &&
                    !(base(a.getDataType()) instanceof Pointer || base(a.getDataType()) instanceof Composite ||
                      base(a.getDataType()) instanceof Array)) return;
            if (d.getBaseDataType() instanceof Structure s) {
                for (var c : s.getDefinedComponents()) {
                    if (!(base(c.getDataType()) instanceof Pointer || base(c.getDataType()) instanceof Composite ||
                          base(c.getDataType()) instanceof Array)) continue;
                    callback(d.getComponent(c.getOrdinal()), c.getFieldName() != null && c.getFieldName().startsWith("pfn"));
                }
                return;
            }
            for (int i = 0; i < d.getNumComponents(); i++) {
                monitor.checkCancelled();
                var child = d.getComponent(i);
                if (child != null && child.isDefined())
                    callback(child, child.getFieldName() != null && child.getFieldName().startsWith("pfn"));
            }
        } else if (d.getBaseDataType() instanceof Pointer p && d.getValue() instanceof Address dest &&
                dest.getOffset() != 0 && !dest.isExternalAddress() &&
                (namedCallback || base(p.getDataType()) instanceof FunctionDefinition ||
                 (!currentProgram.getMemory().getBlock(d.getAddress()).isExecute() &&
                  !d.getPathName().startsWith("IMAGE_") && currentProgram.getMemory().getBlock(dest) != null &&
                  currentProgram.getMemory().getBlock(dest).isExecute())) &&
                getFunctionAt(dest) == null && (namedCallback ||
                 base(p.getDataType()) instanceof FunctionDefinition || getFunctionContaining(dest) == null)) {
            flag("missing-callback", d.getAddress(), d.getPathName() + " -> " + dest);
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
            else if (name.toLowerCase(Locale.ROOT).startsWith("g_cvar_") && !name.startsWith("g_cvar_"))
                flag("global-prefix", a, name + " " + d.getDataType().getPathName());
            else if (name.startsWith("g_cvar_") && d.isPointer()) flag("pointer-cvar", a, name);
            else if (name.startsWith("g_cvar_") && !"ShineConsoleVariable".equals(base(d.getDataType()).getName()))
                flag("global-prefix", a, name + " " + d.getDataType().getPathName());
            else {
                var prefix = PREFIX.matcher(name);
                if (prefix.find() && !matches(prefix.group(1), d.getBaseDataType()))
                    flag("global-prefix", a, name + " " + d.getDataType().getPathName());
            }
        }
        for (Data d : ls.getDefinedData(true)) {
            monitor.checkCancelled();
            callback(d, d.getLabel() != null && d.getLabel().startsWith("g_pfn"));
        }
        cvarRegistrations();
    }

    private void checkCvarArg(Address callAddr, Address targetAddr, String source) {
        var ls = currentProgram.getListing();
        var syms = currentProgram.getSymbolTable();
        Data d = ls.getDefinedDataAt(targetAddr);
        Symbol sym = syms.getPrimarySymbol(targetAddr);
        boolean typed = d != null && "ShineConsoleVariable".equals(base(d.getDataType()).getName());
        boolean named = sym != null && sym.getName().startsWith("g_cvar_");
        if (!typed || !named) {
            String desc = source + " arg at " + callAddr;
            if (!typed) desc += " (type=" + (d == null ? "none" : d.getDataType().getPathName()) + ")";
            if (!named) desc += " (name=" + (sym == null ? "none" : sym.getName()) + ")";
            flag("untyped-cvar", targetAddr, desc);
        }
    }

    private Address findBackwardImmDataRef(Instruction callInst, String mnemonic, String destReg) {
        var ls = currentProgram.getListing();
        var fm = currentProgram.getFunctionManager();
        Function fn = fm.getFunctionContaining(callInst.getAddress());
        Instruction cur = callInst;
        for (int i = 0; i < 4; i++) {
            cur = cur.getPrevious();
            if (cur == null) return null;
            if (fn != null && !fn.getBody().contains(cur.getAddress())) return null;
            if (!cur.getMnemonicString().equalsIgnoreCase(mnemonic)) continue;
            if (destReg != null) {
                Object[] op0 = cur.getOpObjects(0);
                if (op0.length != 1 || !op0[0].toString().equalsIgnoreCase(destReg)) continue;
            }
            for (Reference ref : cur.getReferencesFrom()) {
                if (ref.getReferenceType().isData() && ref.getToAddress().isMemoryAddress()) {
                    // For MOV ECX, <imm>, ignore stack/register refs and verify operand is immediate/memory target.
                    int opIdx = destReg != null ? 1 : 0;
                    if (ref.getOperandIndex() == opIdx && ls.getInstructionContaining(ref.getToAddress()) == null)
                        return ref.getToAddress();
                }
            }
        }
        return null;
    }

    private void cvarRegistrations() throws Exception {
        var ls = currentProgram.getListing();
        var syms = currentProgram.getSymbolTable();
        var rm = currentProgram.getReferenceManager();
        for (Symbol sym : syms.getSymbols("ConsoleVariableRegister")) {
            if (sym.getSymbolType() != SymbolType.FUNCTION) continue;
            for (Reference ref : rm.getReferencesTo(sym.getAddress())) {
                monitor.checkCancelled();
                if (!ref.getReferenceType().isCall()) continue;
                Instruction callInst = ls.getInstructionAt(ref.getFromAddress());
                if (callInst == null) continue;
                Address target = findBackwardImmDataRef(callInst, "MOV", "ECX");
                if (target != null) checkCvarArg(callInst.getAddress(), target, "ConsoleVariableRegister");
            }
        }
        for (Symbol sym : syms.getSymbols("g_pfnRegister_cvar")) {
            if (!sym.isGlobal() || !sym.getAddress().isMemoryAddress()) continue;
            for (Reference ref : rm.getReferencesTo(sym.getAddress())) {
                monitor.checkCancelled();
                Instruction callInst = ls.getInstructionAt(ref.getFromAddress());
                if (callInst == null || !callInst.getMnemonicString().equalsIgnoreCase("CALL")) continue;
                Address target = findBackwardImmDataRef(callInst, "PUSH", null);
                if (target != null) checkCvarArg(callInst.getAddress(), target, "g_pfnRegister_cvar");
            }
        }
    }

    public void run() throws Exception {
        switch (scope()) {
            case "all" -> { signatures(); structures(); globals(); }
            case "structures" -> structures();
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
