// Read-only x86 entry, orphan code and callback review. Argument: output JSON.
// @category Shine
import com.google.gson.*;
import ghidra.app.decompiler.DecompInterface;
import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.*;
import ghidra.program.model.listing.*;
import java.nio.file.*;
import java.util.*;
import java.util.regex.Pattern;

public class AuditFunctionBoundaries extends GhidraScript {
    protected String scope() {
        return getScriptArgs().length > 1 ? getScriptArgs()[1] : "all";
    }

    private final JsonArray findings = new JsonArray();
    private final JsonArray scanned = new JsonArray();
    private static final Pattern DEPENDENCY =
        Pattern.compile("\\b(?:unaff|in_stack|extraout)_\\w+");

    private void dependencies() throws Exception {
        var decompiler = new DecompInterface();
        try {
            decompiler.toggleSyntaxTree(false);
            if (!decompiler.openProgram(currentProgram))
                throw new IllegalStateException(decompiler.getLastMessage());
            var functions = currentProgram.getFunctionManager();
            monitor.initialize(functions.getFunctionCount());
            for (Function f : functions.getFunctions(true)) {
                monitor.checkCancelled();
                Address a = f.getEntryPoint(), end = f.getBody().getMaxAddress();
                var result = decompiler.decompileFunction(f, 15, monitor);
                monitor.checkCancelled();
                var code = result.decompileCompleted() ? result.getDecompiledFunction() : null;
                if (code == null) {
                    flag("decompile-failed", a, end, result.getErrorMessage());
                } else {
                    Set<String> hints = new TreeSet<>();
                    var matcher = DEPENDENCY.matcher(code.getC());
                    while (matcher.find()) hints.add(matcher.group());
                    if (!hints.isEmpty()) flag("register-or-stack", a, end, String.join(" ", hints));
                }
                scanned.add(a.toString());
                monitor.incrementProgress(1);
            }
        } finally {
            decompiler.dispose();
        }
    }

    private void flag(String reason, Address start, Address end, String evidence) {
        JsonObject row = new JsonObject();
        row.addProperty("reason", reason);
        row.addProperty("va", start.toString());
        row.addProperty("rva", Long.toHexString(start.subtract(currentProgram.getImageBase())));
        row.addProperty("end_inclusive", end.toString());
        row.addProperty("evidence", evidence);
        findings.add(row);
    }

    private void boundaries(boolean gapsOnly) throws Exception {
        var ls = currentProgram.getListing();
        var mem = currentProgram.getMemory();
        var exec = mem.getExecuteSet();
        var unassigned = new AddressSet(exec);
        for (Function f : ls.getFunctions(true)) {
            monitor.checkCancelled();
            unassigned.delete(f.getBody());
            if (gapsOnly) continue;
            Address a = f.getEntryPoint();
            Instruction i = ls.getInstructionAt(a);
            if (i == null) {
                flag("missing-instruction", a, a, f.getName());
                continue;
            }
            Address end = f.getBody().getMaxAddress();
            Instruction prev = ls.getInstructionBefore(a);
            if (prev != null && a.equals(prev.getFallThrough()) &&
                    !f.getBody().contains(prev.getAddress()) && !prev.getMnemonicString().equals("INT3"))
                flag("fallthrough", a, end, prev.getAddress() + " " + prev + " -> " + i);
            if (i.getMnemonicString().matches("J(?!MP|ECXZ|CXZ).*|CMOV.*|SET.*|ADC|SBB|RCL|RCR"))
                flag("incoming-flags", a, end, prev == null ? i.toString() :
                    prev.getAddress() + " " + prev + " ; " + i);
            if (!f.isThunk() && !currentProgram.getSymbolTable().isExternalEntryPoint(a) &&
                    !currentProgram.getReferenceManager().hasReferencesTo(a))
                flag("no-references", a, end, f.getName());
            Set<Long> pops = new TreeSet<>();
            for (Instruction ins : ls.getInstructions(f.getBody(), true))
                if (ins.getMnemonicString().equals("RET"))
                    pops.add(ins.getNumOperands() == 0 ? 0L : ins.getScalar(0).getUnsignedValue());
            if (pops.size() > 1) flag("mixed-ret", a, end, pops.toString());
            String cc = f.getCallingConventionName();
            if (!f.hasVarArgs() && !f.hasCustomVariableStorage() &&
                    cc.matches("__(thiscall|stdcall|fastcall|cdecl)")) {
                int expected = 0;
                if (!cc.equals("__cdecl")) for (Parameter p : f.getParameters())
                    if (p.isStackVariable())
                        expected = Math.max(expected, p.getStackOffset() - 4 + ((p.getLength()+3)&~3));
                if (!pops.isEmpty() && !pops.equals(Set.of((long)expected)))
                    flag("stack-cleanup", a, end, cc + " expected " + expected + ", RET " + pops);
            }
        }
        for (AddressRange range : unassigned) {
            monitor.checkCancelled();
            Address start = range.getMinAddress(), end = range.getMaxAddress();
            Address cursor = start;
            while (cursor != null && cursor.compareTo(end) <= 0) {
                monitor.checkCancelled();
                var ins = ls.getInstructionAt(cursor);
                if (ins != null) {
                    if (ins.getMnemonicString().matches("INT3|NOP")) {
                        cursor = ins.getMaxAddress().next();
                        continue;
                    }
                    var first = ins;
                    while (ins.getFallThrough() != null && range.contains(ins.getFallThrough()) &&
                            ins.getFallThrough().equals(ins.getMaxAddress().next())) {
                        var next = ls.getInstructionAt(ins.getFallThrough());
                        if (next == null || next.getMnemonicString().matches("INT3|NOP")) break;
                        ins = next;
                    }
                    flag("unowned-code", cursor, ins.getMaxAddress(), first.toString());
                    cursor = ins.getMaxAddress().next();
                    continue;
                }
                var data = ls.getDefinedDataContaining(cursor);
                if (data != null) {
                    cursor = data.getMaxAddress().next();
                    continue;
                }
                var block = mem.getBlock(cursor);
                if (!block.isInitialized()) {
                    cursor = block.getEnd().next();
                    continue;
                }
                Address last = block.getEnd().compareTo(end) < 0 ? block.getEnd() : end;
                var next = ls.getDefinedCodeUnitAfter(cursor);
                if (next != null && next.getMinAddress().compareTo(last) <= 0)
                    last = next.getMinAddress().previous();
                for (Address p = cursor; p != null && p.compareTo(last) <= 0; p = p.next()) {
                    int b = mem.getByte(p) & 255;
                    if (b == 0 || b == 0xcc || b == 0x90) continue;
                    flag("executable-gap", p, last, "May include embedded data");
                    break;
                }
                cursor = last.next();
            }
        }
    }

    private void callbacks() throws Exception {
        var mem = currentProgram.getMemory();
        var exec = mem.getExecuteSet();
        // Include untyped tables; an aligned word alone is weak evidence.
        Set<String> seen = new HashSet<>();
        for (var block : mem.getBlocks()) {
            if (!block.isInitialized() || block.isExecute() || !block.isRead()) continue;
            for (long p = (block.getStart().getOffset()+3)&~3L; p+3 <= block.getEnd().getOffset(); p+=4) {
                if ((p & 4095) == 0) monitor.checkCancelled();
                Address source = toAddr(p);
                Address target = toAddr(Integer.toUnsignedLong(mem.getInt(source)));
                if (exec.contains(target) && getFunctionAt(target) == null) {
                    seen.add(source + ":" + target);
                    flag(getFunctionContaining(target) == null ? "possible-callback" : "interior-pointer",
                         target, target, block.getName() + ":" + source);
                }
            }
        }
        var refs = currentProgram.getReferenceManager();
        for (Address dest : refs.getReferenceDestinationIterator(exec, true)) {
            monitor.checkCancelled();
            if (getFunctionAt(dest) != null) continue;
            for (var ref : refs.getReferencesTo(dest)) {
                Address src = ref.getFromAddress();
                // Skip switch tables pointing to blocks in known functions.
                if ((ref.getReferenceType().isCall() ||
                        (ref.getReferenceType().isData() && getFunctionContaining(dest) == null)) &&
                        !seen.contains(src + ":" + dest))
                    flag("nonentry-reference", dest, dest, src + " " + ref.getReferenceType());
            }
        }
    }

    public void run() throws Exception {
        switch (scope()) {
            case "all" -> { boundaries(false); callbacks(); dependencies(); }
            case "quick" -> { boundaries(false); callbacks(); }
            case "callbacks" -> callbacks();
            case "unregistered" -> boundaries(true);
            default -> throw new IllegalArgumentException(scope());
        }
        JsonObject root = new JsonObject(), program = new JsonObject();
        program.addProperty("name", currentProgram.getName());
        program.addProperty("sha256", currentProgram.getExecutableSHA256());
        root.add("program", program);
        root.add("findings", findings);
        if (scanned.size() != 0) root.add("decompiled_entries", scanned);
        Path out = getScriptArgs().length == 0 ? askFile("New boundary report", "Save").toPath()
                                               : Path.of(getScriptArgs()[0]);
        Files.writeString(out, root.toString(), StandardOpenOption.CREATE_NEW);
    }
}
