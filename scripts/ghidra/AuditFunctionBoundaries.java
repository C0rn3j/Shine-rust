// Read-only x86 entry, orphan code and callback review. Argument: output JSON.
// @category Shine
import com.google.gson.*;
import ghidra.app.decompiler.DecompInterface;
import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.*;
import ghidra.program.model.data.*;
import ghidra.program.model.listing.*;
import ghidra.program.model.pcode.*;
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
    private static final Pattern WARNING = Pattern.compile("(?m)^\\s*(?://|/\\*)\\s*WARNING:\\s*([^\\r\\n]+)");
    private static final Pattern PLACEHOLDER = Pattern.compile(
        "(?i)^(?:[a-z]{0,4})?(?:unk(?:nown)?|field|pad(?:ding)?|reserved)(?:_|[0-9]|$).*");
    private final Map<String, Set<Address>> uses = new TreeMap<>();

    private DataType base(DataType t) {
        return t instanceof TypeDef alias ? alias.getBaseDataType() : t;
    }

    // Walk back from an actual memory access, through casts and constant byte
    // displacements. Do not propagate offsets across PHIs, calls or dynamic indexes.
    private void access(Address entry, PcodeOp op, int width) {
        Varnode value = op.getInput(1);
        Address site = op.getSeqnum().getTarget();
        long offset = 0;
        for (int depth = 0; value != null && depth < 12; depth++) {
            var high = value.getHigh();
            DataType type = high == null ? null : high.getDataType();
            var def = value.getDef();
            // Ghidra can preserve the original pointer type after p + constant.
            // Continue to the base so p[1].field is visible to the reviewer.
            if (def != null && def.getOpcode() == PcodeOp.PTRADD &&
                    def.getInput(1).isConstant() && def.getInput(0).getHigh() != null &&
                    base(def.getInput(0).getHigh().getDataType()) instanceof Pointer source &&
                    base(source.getDataType()) instanceof Structure) {
                offset += (long)(int)def.getInput(1).getOffset() * def.getInput(2).getOffset();
                value = def.getInput(0);
                continue;
            }
            if (base(type) instanceof Pointer ptr && base(ptr.getDataType()) instanceof Structure s &&
                    s.getLength() > 0 && !s.isNotYetDefined()) {
                long adjust = type instanceof TypeDef ?
                    ComponentOffsetSettingsDefinition.DEF.getValue(type.getDefaultSettings()) : 0;
                long at = offset + adjust;
                String evidence = site + " " + s.getPathName() + " offset=" + at + " width=" + width;
                if (at < 0 || at + width > s.getLength()) {
                    flag("structure-access", entry, site, evidence + " size=" + s.getLength());
                } else {
                    var c = s.getComponentContaining((int)at);
                    if (c == null) return;
                    String field = c.getFieldName();
                    if (field == null || PLACEHOLDER.matcher(field).matches()) {
                        String key = s.getPathName() + "+" + c.getOffset() + ":" +
                            (field == null ? "<unnamed>" : field);
                        uses.computeIfAbsent(key, k -> new TreeSet<>()).add(site);
                    }
                    if (base(c.getDataType()) instanceof Array array &&
                            (at + width > (long)c.getOffset() + c.getLength() ||
                             (array.getElementLength() == width && (at - c.getOffset()) % width != 0)))
                        flag("array-access", entry, site, evidence + " array=" + field +
                            " stride=" + array.getElementLength());
                }
                return;
            }
            if (def == null) return;
            switch (def.getOpcode()) {
                case PcodeOp.CAST, PcodeOp.COPY -> { }
                case PcodeOp.PTRSUB, PcodeOp.INT_ADD, PcodeOp.INT_SUB, PcodeOp.PTRADD -> {
                    var delta = def.getInput(1);
                    if (!delta.isConstant()) return;
                    long step = (int)delta.getOffset();
                    if (def.getOpcode() == PcodeOp.PTRADD) step *= def.getInput(2).getOffset();
                    offset += def.getOpcode() == PcodeOp.INT_SUB ? -step : step;
                }
                default -> { return; }
            }
            value = def.getInput(0);
        }
    }

    private void accesses(Address entry, HighFunction high) {
        var ops = high.getPcodeOps();
        while (ops.hasNext()) {
            var op = ops.next();
            if (op.getOpcode() == PcodeOp.LOAD) access(entry, op, op.getOutput().getSize());
            if (op.getOpcode() == PcodeOp.STORE) access(entry, op, op.getInput(2).getSize());
            if (op.getOpcode() == PcodeOp.PTRADD && op.getInput(0).getHigh() != null &&
                    base(op.getInput(0).getHigh().getDataType()) instanceof Pointer ptr &&
                    ptr.getDataType() != null && ptr.getDataType().getLength() > 0) {
                int element = ptr.getDataType().getLength();
                long step = op.getInput(2).getOffset();
                if (op.getInput(1).isConstant()) step *= (int)op.getInput(1).getOffset();
                if (step % element != 0)
                    flag("pointer-stride", entry, op.getSeqnum().getTarget(),
                        op.getSeqnum().getTarget() + " " + ptr.getDataType().getPathName() +
                        " element=" + element + " step=" + step);
            }
        }
    }

    // Distinct high symbols sharing the same stack start are candidates for
    // lifetime reuse. Parameter writes alone do not prove a new lifetime.
    private void stackSlots(Function f, HighFunction high) {
        Map<Integer, Set<String>> slots = new TreeMap<>();
        var symbols = high.getLocalSymbolMap().getSymbols();
        while (symbols.hasNext()) {
            var sym = symbols.next();
            var storage = sym.getStorage();
            if (storage == null || !storage.isStackStorage()) continue;
            String description = (sym.isParameter() ? "parameter " : "local ") +
                sym.getName() + ":" + sym.getDataType().getPathName() +
                (sym.getPCAddress() == null ? "" : "@" + sym.getPCAddress());
            slots.computeIfAbsent(storage.getStackOffset(), k -> new TreeSet<>()).add(description);
        }
        for (var slot : slots.entrySet()) {
            if (slot.getValue().size() > 1)
                flag("shared-stack-slot", f.getEntryPoint(), f.getBody().getMaxAddress(),
                    "stack[" + slot.getKey() + "] " + String.join("; ", slot.getValue()));
        }
    }

    private void dependencies() throws Exception {
        var decompiler = new DecompInterface();
        try {
            decompiler.toggleSyntaxTree(true);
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
                if (code == null || result.getHighFunction() == null) {
                    flag("decompile-failed", a, end, result.getErrorMessage());
                } else {
                    Set<String> hints = new TreeSet<>();
                    var matcher = DEPENDENCY.matcher(code.getC());
                    while (matcher.find()) hints.add(matcher.group());
                    if (!hints.isEmpty()) flag("register-or-stack", a, end, String.join(" ", hints));
                    var warnings = WARNING.matcher(code.getC());
                    while (warnings.find()) flag("decompiler-warning", a, end,
                        warnings.group(1).replaceFirst("\\s*\\*/\\s*$", "").strip());
                    accesses(a, result.getHighFunction());
                    stackSlots(f, result.getHighFunction());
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
                    !f.getBody().contains(prev.getAddress()) && !prev.getMnemonicString().matches("INT3|NOP"))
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
        JsonArray fields = new JsonArray();
        for (var item : uses.entrySet()) {
            if (item.getValue().size() < 5) continue;
            JsonObject row = new JsonObject();
            row.addProperty("field", item.getKey());
            row.addProperty("count", item.getValue().size());
            row.addProperty("examples", item.getValue().stream().limit(5).map(Object::toString).toList().toString());
            fields.add(row);
        }
        if (scanned.size() != 0) root.add("placeholder_fields", fields);
        if (scanned.size() != 0) root.add("decompiled_entries", scanned);
        Path out = getScriptArgs().length == 0 ? askFile("New boundary report", "Save").toPath()
                                               : Path.of(getScriptArgs()[0]);
        Files.writeString(out, root.toString(), StandardOpenOption.CREATE_NEW);
    }
}
