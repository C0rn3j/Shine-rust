// Read-only x86 entry, orphan code and callback review. Argument: output JSON.
// @category Shine
import com.google.gson.*;
import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.*;
import ghidra.program.model.listing.*;
import java.nio.file.*;
import java.util.*;

public class AuditFunctionBoundaries extends GhidraScript {
    protected String scope() {
        return getScriptArgs().length > 1 ? getScriptArgs()[1] : "all";
    }

    private final JsonArray findings = new JsonArray();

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
            if (i.getMnemonicString().matches("J(?!MP|ECXZ).*|CMOV.*|SET.*|ADC|SBB|RCL|RCR"))
                flag("incoming-flags", a, end, i.toString());
            if (!f.isThunk() && !currentProgram.getSymbolTable().isExternalEntryPoint(a) &&
                    !currentProgram.getReferenceManager().hasReferencesTo(a))
                flag("no-references", a, end, f.getName());
            Set<Long> pops = new TreeSet<>();
            for (Instruction ins : ls.getInstructions(f.getBody(), true))
                if (ins.getMnemonicString().equals("RET"))
                    pops.add(ins.getNumOperands() == 0 ? 0L : ins.getScalar(0).getUnsignedValue());
            if (pops.size() > 1) flag("mixed-ret", a, end, pops.toString());
        }
        for (AddressRange range : unassigned) {
            monitor.checkCancelled();
            Address start = range.getMinAddress(), end = range.getMaxAddress();
            Instruction first = ls.getInstructionAt(start);
            if (first == null) first = ls.getInstructionAfter(start);
            if (first != null && range.contains(first.getAddress())) {
                for (Instruction ins : ls.getInstructions(new AddressSet(start,end),true)) {
                    if (ins.getMnemonicString().matches("INT3|NOP")) continue;
                    flag("unowned-code", ins.getAddress(), end, ins.toString());
                    break;
                }
            }
            else if (ls.getDefinedDataContaining(start) == null && mem.getBlock(start).isInitialized()) {
                Address cursor = start;
                while (cursor.compareTo(end) <= 0) {
                    int b = mem.getByte(cursor) & 255;
                    if (b != 0 && b != 0xcc && b != 0x90) {
                        flag("executable-gap", cursor, end, "May include embedded data");
                        break;
                    }
                    cursor = cursor.next();
                }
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
            case "all" -> { boundaries(false); callbacks(); }
            case "callbacks" -> callbacks();
            case "unregistered" -> boundaries(true);
            default -> throw new IllegalArgumentException(scope());
        }
        JsonObject root = new JsonObject(), program = new JsonObject();
        program.addProperty("name", currentProgram.getName());
        program.addProperty("sha256", currentProgram.getExecutableSHA256());
        root.add("program", program);
        root.add("findings", findings);
        Path out = getScriptArgs().length == 0 ? askFile("New boundary report", "Save").toPath()
                                               : Path.of(getScriptArgs()[0]);
        Files.writeString(out, root.toString(), StandardOpenOption.CREATE_NEW);
    }
}
