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
    protected String scope() {
        return getScriptArgs().length > 1 ? getScriptArgs()[1] : "all";
    }

    // Verified ShineEng x86 registration stubs use push parent; push name;
    // mov ecx, node; call ShineClassHierarchyNode constructor.
    private JsonArray registrations() throws Exception {
        JsonArray edges = new JsonArray();
        if (!"0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70"
                .equalsIgnoreCase(currentProgram.getExecutableSHA256())) return edges;
        for (var ref : getReferencesTo(toAddr(0x1014c1c0L))) {
            monitor.checkCancelled();
            if (!ref.getReferenceType().isCall()) continue;
            Address site = ref.getFromAddress();
            Address start = site.subtract(15);
            if (getByte(start) != 0x68 || getByte(start.add(5)) != 0x68 ||
                    (getByte(start.add(10)) & 255) != 0xb9 || getInstructionAt(start) == null)
                continue;
            var child = pointer(start.add(11));
            var parent = pointer(start.add(1));
            var name = pointer(start.add(6));
            var mem = currentProgram.getMemory();
            if (!mem.contains(child) || !mem.contains(parent) || !mem.contains(name)) continue;
            JsonObject r = row(edges, child);
            r.addProperty("parent", parent.toString());
            r.addProperty("site", site.toString());
            r.addProperty("name_address", name.toString());
            Data text = getDataAt(name);
            if (text != null && text.getValue() instanceof String s) r.addProperty("name", s);
        }
        return edges;
    }

    // Verified ShineEng x86 factory registration stubs use 6 immediate pushes
    // (hierarchy_node, flags, class_id, name, registry, creator), mov ecx, factory;
    // call ShineEntityFactory::RegistryConstructDualIndexedFactory.
    private JsonArray factories() throws Exception {
        JsonArray edges = new JsonArray();
        if (!"0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70"
                .equalsIgnoreCase(currentProgram.getExecutableSHA256())) return edges;
        var mem = currentProgram.getMemory();
        var exec = mem.getExecuteSet();
        for (var ref : getReferencesTo(toAddr(0x1014a030L))) {
            monitor.checkCancelled();
            if (!ref.getReferenceType().isCall()) continue;
            Address site = ref.getFromAddress();
            Address movEcx = site.subtract(5);
            if ((getByte(movEcx) & 255) != 0xb9) continue;
            Address factory = pointer(movEcx.add(1));
            if (!mem.contains(factory)) continue;
            long[] vals = null;
            for (int mask = 0; mask < 64 && vals == null; mask++) {
                int total = 0;
                for (int k = 0; k < 6; k++) total += ((mask >> k) & 1) == 1 ? 5 : 2;
                Address start = movEcx.subtract(total);
                Address p = start;
                long[] cand = new long[6];
                boolean ok = true;
                for (int k = 0; k < 6; k++) {
                    int op = getByte(p) & 255;
                    boolean isLong = ((mask >> k) & 1) == 1;
                    if (isLong && op == 0x68) {
                        cand[k] = Integer.toUnsignedLong(mem.getInt(p.add(1)));
                        p = p.add(5);
                    } else if (!isLong && op == 0x6a) {
                        cand[k] = Integer.toUnsignedLong(getByte(p.add(1)));
                        p = p.add(2);
                    } else {
                        ok = false;
                        break;
                    }
                }
                if (ok && p.equals(movEcx) && getInstructionAt(start) != null) {
                    Address creator = toAddr(cand[5]);
                    Address registry = toAddr(cand[4]);
                    Address nameAddr = toAddr(cand[3]);
                    if (exec.contains(creator) && mem.contains(registry) && mem.contains(nameAddr))
                        vals = cand;
                }
            }
            if (vals == null) continue;
            Address node = toAddr(vals[0]);
            Address nameAddr = toAddr(vals[3]);
            Address registry = toAddr(vals[4]);
            Address creator = toAddr(vals[5]);
            JsonObject r = row(edges, factory);
            r.addProperty("site", site.toString());
            r.addProperty("creator", creator.toString());
            r.addProperty("registry", registry.toString());
            r.addProperty("name_address", nameAddr.toString());
            r.addProperty("class_id", vals[2]);
            r.addProperty("flags", vals[1]);
            r.addProperty("hierarchy_node", node.getOffset() == 0 ? "" : node.toString());
            Data text = getDataAt(nameAddr);
            if (text != null && text.getValue() instanceof String s) r.addProperty("name", s);
            else {
                String raw = readCString(nameAddr);
                if (raw != null) r.addProperty("name", raw);
            }
        }
        return edges;
    }

    private String readCString(Address addr) {
        try {
            var mem = currentProgram.getMemory();
            StringBuilder sb = new StringBuilder();
            for (int i = 0; i < 128; i++) {
                int b = mem.getByte(addr.add(i)) & 255;
                if (b == 0) return sb.length() > 0 ? sb.toString() : null;
                if (b < 32 || b >= 127) return null;
                sb.append((char) b);
            }
        } catch (Exception ignored) {}
        return null;
    }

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
        Map<String, JsonArray> pointerUses = new TreeMap<>();
        Set<Address> definedPointers = new HashSet<>();
        boolean all = scope().equals("all");
        boolean graph = all || scope().equals("calls");
        boolean hierarchy = all || scope().equals("classes");
        boolean vtables = all || scope().equals("vtables");
        if (!graph && !hierarchy && !vtables) throw new IllegalArgumentException(scope());
        if (graph) for (Function f : ls.getFunctions(true)) {
            monitor.checkCancelled();
            if (all) for (Variable v : f.getAllVariables()) {
                if (!(v.getDataType() instanceof TypeDef alias) ||
                    !(alias.getBaseDataType() instanceof Pointer)) continue;
                var users = pointerUses.computeIfAbsent(alias.getPathName(), k -> new JsonArray());
                JsonObject use = row(users, f.getEntryPoint());
                use.addProperty("kind", v instanceof Parameter ? "parameter" : "local");
                use.addProperty("name", v.getName());
                use.addProperty("storage", v.getVariableStorage().toString());
            }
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
                    JsonArray references = new JsonArray();
                    for (var ref : i.getReferencesFrom())
                        if (ref.getReferenceType().isCall()) references.add(ref.getToAddress().toString());
                    if (references.size() > 0) r.add("call_references", references);
                }
            }
        }
        Set<Address> tables = new TreeSet<>();
        if (vtables) for (Symbol s : st.getAllSymbols(false)) {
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
        if (hierarchy) for (Data d : ls.getDefinedData(true)) {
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
            if (all && d.isPointer() && d.getValue() instanceof Address dest && exec.contains(dest)) {
                definedPointers.add(a);
                var r = row(callbacks, a);
                r.addProperty("source", "pointer");
                r.addProperty("label", d.getLabel());
                target(r, dest);
            }
        }
        // Include untyped tables and pointers inside structures. Preserve their weaker evidence.
        if (all) for (var block : mem.getBlocks()) {
            if (!block.isInitialized() || block.isExecute() || !block.isRead()) continue;
            for (long p = (block.getStart().getOffset()+3)&~3L; p+3 <= block.getEnd().getOffset(); p+=4) {
                if ((p & 4095) == 0) monitor.checkCancelled();
                Address slot = toAddr(p);
                if (definedPointers.contains(slot)) continue;
                Address dest = pointer(slot);
                if (!exec.contains(dest)) continue;
                var r = row(callbacks, slot);
                r.addProperty("source", "aligned-word");
                var sym = st.getPrimarySymbol(slot);
                if (sym != null) r.addProperty("label", sym.getName(true));
                target(r, dest);
            }
        }
        var types = currentProgram.getDataTypeManager().getAllDataTypes();
        while (all && types.hasNext()) {
            monitor.checkCancelled();
            var t = types.next();
            if (t instanceof TypeDef alias) {
                JsonObject r = new JsonObject();
                r.addProperty("path", alias.getPathName());
                r.addProperty("target", alias.getDataType().getPathName());
                r.addProperty("size", alias.getLength());
                if (alias.getBaseDataType() instanceof Pointer ptr) {
                    if (ptr.getDataType() != null)
                        r.addProperty("pointee", ptr.getDataType().getPathName());
                    var setting = ComponentOffsetSettingsDefinition.DEF;
                    if (setting.hasValue(alias.getDefaultSettings()))
                        r.addProperty("component_offset", setting.getValue(alias.getDefaultSettings()));
                    if (pointerUses.containsKey(alias.getPathName()))
                        r.add("uses", pointerUses.get(alias.getPathName()));
                }
                typedefs.add(r);
            }
        }
        JsonObject root = new JsonObject(), program = new JsonObject();
        program.addProperty("name", currentProgram.getName());
        program.addProperty("sha256", currentProgram.getExecutableSHA256());
        program.addProperty("image_base", currentProgram.getImageBase().toString());
        root.add("program", program);
        if (graph) root.add("calls", calls);
        if (vtables) root.add("vtable_candidates", slots);
        if (hierarchy) {
            root.add("class_records", classes);
            root.add("registrations", registrations());
            root.add("factories", factories());
        }
        if (all) {
            root.add("code_pointers", callbacks);
            root.add("typedefs", typedefs);
        }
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
