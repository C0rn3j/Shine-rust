// Export the open program without changing it. Run from Ghidra Script Manager
// or as a headless post-script.
// @category Shine
import java.io.*;
import java.nio.charset.StandardCharsets;
import com.google.gson.*;
import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.Address;
import ghidra.program.model.data.*;
import ghidra.program.model.listing.*;
import ghidra.program.model.symbol.*;

public class ExportProgressInventory extends GhidraScript {
    private static void string(JsonObject o, String k, String v) {
        if (v == null) o.add(k, JsonNull.INSTANCE); else o.addProperty(k, v);
    }

    @Override public void run() throws Exception {
        String[] args = getScriptArgs();
        File out = args.length > 0 ? new File(args[0]) :
            askFile("Save current program progress inventory (JSON)", "Save");
        if (out.exists()) throw new IOException("Refusing to overwrite: " + out);
        JsonObject root = new JsonObject();
        root.addProperty("schema", 1);
        JsonObject program = new JsonObject();
        string(program, "name", currentProgram.getName());
        string(program, "sha256", currentProgram.getExecutableSHA256());
        string(program, "image_base", currentProgram.getImageBase().toString());
        root.add("program", program);
        JsonArray functions = new JsonArray();
        FunctionIterator it = currentProgram.getFunctionManager().getFunctions(true);
        while (it.hasNext()) {
            monitor.checkCancelled();
            Function f = it.next();
            JsonObject row = new JsonObject();
            Address address = f.getEntryPoint();
            string(row, "address", address.toString());
            string(row, "rva", address.getAddressSpace().equals(currentProgram.getImageBase().getAddressSpace())
                ? Long.toHexString(address.subtract(currentProgram.getImageBase())) : null);
            string(row, "name", f.getName(true));
            string(row, "signature", f.getSignature().getPrototypeString());
            string(row, "return_type", f.getReturnType().getPathName());
            JsonArray parameters = new JsonArray();
            for (Parameter param : f.getParameters()) {
                JsonObject item = new JsonObject();
                item.addProperty("ordinal", param.getOrdinal());
                string(item, "name", param.getName());
                string(item, "type", param.getDataType().getPathName());
                parameters.add(item);
            }
            row.add("parameters", parameters);
            string(row, "calling_convention", f.getCallingConventionName());
            row.addProperty("body_size", f.getBody().getNumAddresses());
            row.addProperty("thunk", f.isThunk());
            row.addProperty("external", f.isExternal());
            string(row, "comment", f.getComment());
            string(row, "entry_pre_comment", currentProgram.getListing().getComment(
                CodeUnit.PRE_COMMENT, address));
            functions.add(row);
        }
        root.add("functions", functions);
        JsonArray structs = new JsonArray();
        java.util.Iterator<DataType> types = currentProgram.getDataTypeManager().getAllDataTypes();
        while (types.hasNext()) {
            monitor.checkCancelled();
            DataType type = types.next();
            if (!(type instanceof Structure)) continue;
            Structure s = (Structure) type;
            JsonObject row = new JsonObject();
            string(row, "path", s.getPathName());
            row.addProperty("size", s.getLength());
            row.addProperty("alignment", s.getAlignment());
            row.addProperty("packed", s.isPackingEnabled());
            string(row, "description", s.getDescription());
            JsonArray fields = new JsonArray();
            for (DataTypeComponent field : s.getDefinedComponents()) {
                JsonObject item = new JsonObject();
                item.addProperty("offset", field.getOffset());
                item.addProperty("length", field.getLength());
                string(item, "name", field.getFieldName());
                string(item, "type", field.getDataType().getPathName());
                string(item, "comment", field.getComment());
                if (field.getDataType() instanceof BitFieldDataType) {
                    BitFieldDataType bits = (BitFieldDataType) field.getDataType();
                    item.addProperty("bit_size", bits.getDeclaredBitSize());
                    item.addProperty("bit_offset", bits.getBitOffset());
                }
                fields.add(item);
            }
            row.add("fields", fields);
            structs.add(row);
        }
        root.add("structs", structs);
        JsonArray enums = new JsonArray();
        java.util.Iterator<DataType> enumTypes = currentProgram.getDataTypeManager().getAllDataTypes();
        while (enumTypes.hasNext()) {
            monitor.checkCancelled();
            DataType type = enumTypes.next();
            if (!(type instanceof ghidra.program.model.data.Enum)) continue;
            ghidra.program.model.data.Enum e = (ghidra.program.model.data.Enum) type;
            JsonObject row = new JsonObject();
            string(row, "path", e.getPathName());
            row.addProperty("size", e.getLength());
            string(row, "description", e.getDescription());
            JsonObject values = new JsonObject();
            for (String memberName : e.getNames()) {
                values.addProperty(memberName, e.getValue(memberName));
            }
            row.add("values", values);
            enums.add(row);
        }
        root.add("enums", enums);
        JsonArray globals = new JsonArray();
        DataIterator dataIt = currentProgram.getListing().getDefinedData(true);
        while (dataIt.hasNext()) {
            monitor.checkCancelled();
            Data data = dataIt.next();
            Address address = data.getAddress();
            if (!address.getAddressSpace().equals(currentProgram.getImageBase().getAddressSpace())) continue;
            Symbol sym = currentProgram.getSymbolTable().getPrimarySymbol(address);
            if (sym == null || sym.isDynamic()) continue;
            String symName = sym.getName(true);
            if (symName.startsWith("DAT_")) continue;
            JsonObject row = new JsonObject();
            string(row, "address", address.toString());
            string(row, "rva", Long.toHexString(address.subtract(currentProgram.getImageBase())));
            string(row, "name", symName);
            string(row, "type", data.getDataType().getPathName());
            row.addProperty("size", data.getLength());
            row.addProperty("xref_count", currentProgram.getReferenceManager().getReferenceCountTo(address));
            String plate = currentProgram.getListing().getComment(CodeUnit.PLATE_COMMENT, address);
            String pre = currentProgram.getListing().getComment(CodeUnit.PRE_COMMENT, address);
            String comment = (plate != null && !plate.isEmpty()) ? plate : pre;
            string(row, "comment", comment);
            globals.add(row);
        }
        root.add("globals", globals);
        try (Writer writer = new OutputStreamWriter(new FileOutputStream(out), StandardCharsets.UTF_8)) {
            new GsonBuilder().setPrettyPrinting().disableHtmlEscaping().create().toJson(root, writer);
        }
        println("Exported " + functions.size() + " functions, " + structs.size() + " structs, " + enums.size() + " enums, and " + globals.size() + " globals to " + out);
    }
}
