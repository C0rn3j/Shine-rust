// Read-only analysis inventory. Argument: output JSON. Vtable extents are candidates.
// @category Shine
import com.google.gson.*;
import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.*;
import ghidra.program.model.data.*;
import ghidra.program.model.listing.*;
import ghidra.program.model.symbol.*;
import java.nio.file.*;
import java.util.*;

public class ExportAnalysis extends GhidraScript {
    private JsonObject row(JsonArray rows, Address a) {
        JsonObject r = new JsonObject();
        r.addProperty("va", a.toString());
        r.addProperty("rva", Long.toHexString(a.subtract(currentProgram.getImageBase())));
        rows.add(r);
        return r;
    }

    private Address pointer(Address a) throws Exception {
        return toAddr(Integer.toUnsignedLong(currentProgram.getMemory().getInt(a)));
    }

    private void target(JsonObject r, Address a) {
        r.addProperty("target", a.toString());
        Function f = getFunctionAt(a);
        if (f != null) {
            r.addProperty("function", f.getName(true));
            r.addProperty("signature", f.getPrototypeString(false,true));
            r.addProperty("thunk", f.isThunk());
        }
    }

    public void run() throws Exception {
        var mem = currentProgram.getMemory();
        var ls = currentProgram.getListing();
        var exec = mem.getExecuteSet();
        var st = currentProgram.getSymbolTable();
        JsonArray calls = new JsonArray(), slots = new JsonArray(), classes = new JsonArray();
        JsonArray callbacks = new JsonArray(), typedefs = new JsonArray();
        for (Function f : ls.getFunctions(true)) {
            monitor.checkCancelled();
            for (Instruction i : ls.getInstructions(f.getBody(), true)) {
                if (!i.getFlowType().isCall()) continue;
                var r = row(calls, i.getAddress());
                r.addProperty("caller", f.getEntryPoint().toString());
                Address[] dest = i.getFlows();
                if (!i.getFlowType().isComputed() && dest.length == 1) {
                    r.addProperty("kind", "direct");
                    target(r, dest[0]);
                } else {
                    r.addProperty("kind", "indirect");
                    r.addProperty("operand", i.toString());
                }
            }
        }
        Set<Address> tables = new TreeSet<>();
        for (Symbol s : st.getAllSymbols(false)) {
            monitor.checkCancelled();
            if (s.getSymbolType() == SymbolType.LABEL && mem.contains(s.getAddress()) &&
                    s.getName().matches("(?i).*(vftable|vtable).*")) tables.add(s.getAddress());
        }
        for (Address table : tables) {
            var block = mem.getBlock(table);
            if (!block.isInitialized() || block.isExecute()) continue;
            for (int offset=0; offset<4096 && table.getOffset()+offset+3<=block.getEnd().getOffset(); offset+=4) {
                Address slot = table.add(offset);
                if (offset > 0 && (tables.contains(slot) || hasCodeReference(slot))) break;
                Address dest = pointer(slot);
                if (!exec.contains(dest)) break;
                var r = row(slots, slot);
                r.addProperty("table", table.toString());
                r.addProperty("name", st.getPrimarySymbol(table).getName(true));
                r.addProperty("offset", offset);
                target(r, dest);
            }
        }
        for (Data d : ls.getDefinedData(true)) {
            monitor.checkCancelled();
            Address a = d.getAddress();
            String type = d.getBaseDataType().getName();
            if (type.equals("ShineClassHierarchyNode") || type.equals("ShineEntityFactory")) {
                var r = row(classes, a);
                r.addProperty("type", type);
                r.addProperty("name", d.getLabel());
                JsonArray users = new JsonArray();
                for (var ref : getReferencesTo(a)) {
                    Function f = getFunctionContaining(ref.getFromAddress());
                    if (f != null) users.add(f.getName(true));
                }
                r.add("referenced_by", users);
                // BSS records are initialized at runtime. Zero bytes do not prove a root class.
                if (mem.getBlock(a).isInitialized() && d.getLength() >= 12) {
                    if (type.equals("ShineClassHierarchyNode"))
                        r.addProperty("static_parent_word", pointer(a.add(8)).toString());
                    else r.addProperty("static_creator_word", pointer(a.add(8)).toString());
                }
            }
            if (d.isPointer() && d.getValue() instanceof Address dest && exec.contains(dest)) {
                var r = row(callbacks, a);
                r.addProperty("label", d.getLabel());
                target(r, dest);
            }
        }
        var types = currentProgram.getDataTypeManager().getAllDataTypes();
        while (types.hasNext()) {
            monitor.checkCancelled();
            var t = types.next();
            if (t instanceof TypeDef alias) {
                JsonObject r = new JsonObject();
                r.addProperty("path", alias.getPathName());
                r.addProperty("target", alias.getDataType().getPathName());
                r.addProperty("size", alias.getLength());
                typedefs.add(r);
            }
        }
        JsonObject root = new JsonObject(), program = new JsonObject();
        program.addProperty("name", currentProgram.getName());
        program.addProperty("sha256", currentProgram.getExecutableSHA256());
        root.add("program", program);
        root.add("calls", calls);
        root.add("vtable_candidates", slots);
        root.add("class_records", classes);
        root.add("code_pointers", callbacks);
        root.add("typedefs", typedefs);
        Path out = getScriptArgs().length == 0 ? askFile("New analysis inventory", "Save").toPath()
                                               : Path.of(getScriptArgs()[0]);
        Files.writeString(out, root.toString(), StandardOpenOption.CREATE_NEW);
    }

    // Adjacent unnamed vtables often begin with a constructor reference.
    private boolean hasCodeReference(Address slot) {
        for (var ref : getReferencesTo(slot))
            if (getInstructionAt(ref.getFromAddress()) != null) return true;
        return false;
    }
}
