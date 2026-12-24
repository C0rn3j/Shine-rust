// Literal (case-sensitive) search. Arguments: output JSON, one or more old names.
// @category Shine
import com.google.gson.*;
import ghidra.app.script.GhidraScript;
import ghidra.program.model.data.*;
import ghidra.program.model.listing.*;
import java.nio.file.*;
import java.util.*;

public class AuditStaleReferences extends GhidraScript {
    private final JsonArray hits = new JsonArray();
    private List<String> names;

    private void check(String kind, Object key, String text) {
        if (text == null || text.isBlank()) return;
        if (names.isEmpty()) {
            JsonObject row = new JsonObject();
            row.addProperty("kind", kind);
            row.addProperty("key", key.toString());
            row.addProperty("text", text);
            hits.add(row);
            return;
        }
        for (String name : names) {
            int i = text.indexOf(name);
            if (i < 0) continue;
            JsonObject row = new JsonObject();
            row.addProperty("name", name);
            row.addProperty("kind", kind);
            row.addProperty("key", key.toString());
            row.addProperty("excerpt", text.substring(Math.max(0,i-60), Math.min(text.length(),i+name.length()+60)));
            hits.add(row);
        }
    }

    public void run() throws Exception {
        String[] args = getScriptArgs();
        if (args.length == 0)
            args = new String[]{askFile("New reference report", "Save").getAbsolutePath(),
                                askString("Stale references", "Old name")};
        if (args.length < 2) throw new IllegalArgumentException("Expected output and old names");
        names = Arrays.asList(args).subList(1, args.length);
        if (names.equals(List.of("--snapshot"))) names = List.of();
        if (names.stream().anyMatch(String::isBlank)) throw new IllegalArgumentException("Empty name");
        for (var sym : currentProgram.getSymbolTable().getAllSymbols(false)) {
            monitor.checkCancelled();
            check("symbol", sym.getAddress(), sym.getName(true));
        }
        var ls = currentProgram.getListing();
        for (var a : ls.getCommentAddressIterator(currentProgram.getMemory(), true)) {
            monitor.checkCancelled();
            for (CommentType type : CommentType.values())
                check(type.name(), a, ls.getComment(type, a));
        }
        for (var f : ls.getFunctions(true)) {
            monitor.checkCancelled();
            check("function", f.getEntryPoint(), f.getComment());
            check("repeatable", f.getEntryPoint(), f.getRepeatableComment());
            for (var v : f.getAllVariables()) check("variable", f.getEntryPoint(), v.getComment());
        }
        var types = currentProgram.getDataTypeManager().getAllDataTypes();
        while (types.hasNext()) {
            monitor.checkCancelled();
            var t = types.next();
            check("type", t.getPathName(), t.getPathName());
            check("description", t.getPathName(), t.getDescription());
            if (t instanceof Composite c)
                for (var field : c.getDefinedComponents()) {
                    String key = t.getPathName() + "+" + field.getOffset();
                    check("field", key, field.getFieldName());
                    check("field-comment", key, field.getComment());
                }
            if (t instanceof ghidra.program.model.data.Enum e)
                for (String name : e.getNames()) {
                    check("enum", t.getPathName(), name);
                    check("enum-comment", t.getPathName(), e.getComment(name));
                }
        }
        var bookmarks = currentProgram.getBookmarkManager().getBookmarksIterator();
        while (bookmarks.hasNext()) {
            monitor.checkCancelled();
            var b = bookmarks.next();
            check("bookmark", b.getAddress(), b.getCategory() + " " + b.getComment());
        }
        JsonObject root = new JsonObject(), program = new JsonObject();
        program.addProperty("name", currentProgram.getName());
        program.addProperty("sha256", currentProgram.getExecutableSHA256());
        root.add("program", program);
        root.add(names.isEmpty() ? "annotations" : "hits", hits);
        Files.writeString(Path.of(args[0]), root.toString(), StandardOpenOption.CREATE_NEW);
    }
}
