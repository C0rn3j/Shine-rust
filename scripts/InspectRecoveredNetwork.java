// Read-only inspection of recovered sample functions in a disposable project.
// @category Shine
import ghidra.app.decompiler.DecompInterface;
import ghidra.app.decompiler.DecompileResults;
import ghidra.app.script.GhidraScript;
import ghidra.program.model.listing.Function;

public class InspectRecoveredNetwork extends GhidraScript {
    @Override public void run() throws Exception {
        DecompInterface decompiler = new DecompInterface();
        try {
            if (!decompiler.openProgram(currentProgram))
                throw new IllegalStateException("Cannot open program in decompiler");
            for (long entry : new long[]{0x10004890L, 0x1012d500L}) {
                Function f = getFunctionAt(toAddr(entry));
                if (f == null) {
                    println("MISSING " + Long.toHexString(entry));
                    continue;
                }
                DecompileResults result = decompiler.decompileFunction(f, 60, monitor);
                if (!result.decompileCompleted()) {
                    println("FAILED " + f.getEntryPoint() + ": " + result.getErrorMessage());
                    continue;
                }
                println("DECOMPILED " + f.getEntryPoint() + "\n" +
                    result.getDecompiledFunction().getC());
            }
        } finally {
            decompiler.dispose();
        }
    }
}
