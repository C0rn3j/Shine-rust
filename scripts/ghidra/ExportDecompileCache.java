// Read-only full-program decompilation cache exporter. Argument: output JSON.
// @category Shine
import com.google.gson.*;
import ghidra.app.decompiler.DecompInterface;
import ghidra.app.script.GhidraScript;
import ghidra.program.model.listing.Function;
import java.nio.file.*;

public class ExportDecompileCache extends GhidraScript {
    public void run() throws Exception {
        JsonObject root = new JsonObject();
        JsonObject program = new JsonObject();
        program.addProperty("name", currentProgram.getName());
        program.addProperty("sha256", currentProgram.getExecutableSHA256());
        root.add("program", program);

        JsonObject functions = new JsonObject();
        JsonArray failed = new JsonArray();
        DecompInterface decompiler = new DecompInterface();
        try {
            decompiler.toggleSyntaxTree(true);
            if (!decompiler.openProgram(currentProgram))
                throw new IllegalStateException(decompiler.getLastMessage());
            var manager = currentProgram.getFunctionManager();
            monitor.initialize(manager.getFunctionCount());
            for (Function f : manager.getFunctions(true)) {
                monitor.checkCancelled();
                if (f.isExternal()) {
                    monitor.incrementProgress(1);
                    continue;
                }
                String va = f.getEntryPoint().toString().toLowerCase();
                String name = f.getName(true);
                var result = decompiler.decompileFunction(f, 15, monitor);
                monitor.checkCancelled();
                var code = result.decompileCompleted() ? result.getDecompiledFunction() : null;
                if (code == null) {
                    JsonObject err = new JsonObject();
                    err.addProperty("va", va);
                    err.addProperty("name", name);
                    err.addProperty("error", result.getErrorMessage());
                    failed.add(err);
                } else {
                    JsonObject entry = new JsonObject();
                    entry.addProperty("name", name);
                    entry.addProperty("signature", f.getPrototypeString(false, false));
                    entry.addProperty("code", code.getC());
                    functions.add(va, entry);
                }
                monitor.incrementProgress(1);
            }
        } finally {
            decompiler.dispose();
        }
        root.add("functions", functions);
        root.add("failed", failed);
        Path out = getScriptArgs().length == 0
            ? askFile("New decompile cache JSON", "Save").toPath()
            : Path.of(getScriptArgs()[0]);
        Files.writeString(out, root.toString(), StandardOpenOption.CREATE_NEW);
    }
}
