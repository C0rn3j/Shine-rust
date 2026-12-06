// Update only the two known stale recovery comments after functions exist.
// @category Shine
import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.Address;
import ghidra.program.model.listing.CodeUnit;
import ghidra.program.model.listing.Function;

public class UpdateNetworkRecoveryComments extends GhidraScript {
    @Override public void run() throws Exception {
        String hash = "0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70";
        if (!hash.equalsIgnoreCase(currentProgram.getExecutableSHA256()))
            throw new IllegalStateException("Wrong engine baseline");
        long[] entries = {0x10004890L, 0x1012d500L};
        for (long entry : entries) {
            Address address = toAddr(entry);
            Function function = getFunctionAt(address);
            CodeUnit instruction = currentProgram.getListing().getInstructionAt(address);
            if (function == null || instruction == null) {
                println("SKIP " + address + ": function or instruction missing");
                continue;
            }
            String comment = instruction.getComment(CodeUnit.EOL_COMMENT);
            if (comment != null && comment.contains("Not yet recovered in annotated project")) {
                instruction.setComment(CodeUnit.EOL_COMMENT,
                    comment.replace("Not yet recovered in annotated project",
                                    "Recovered in annotated project; review boundaries and signature"));
                println("UPDATED " + address);
            } else {
                println("SKIP " + address + ": comment absent or changed");
            }
        }
        for (long entry : new long[]{0x100054b0L, 0x10005670L}) {
            Address address = toAddr(entry);
            CodeUnit instruction = currentProgram.getListing().getInstructionAt(address);
            if (getFunctionAt(address) == null || instruction == null) {
                println("SKIP " + address + ": function or instruction missing");
                continue;
            }
            String comment = instruction.getComment(CodeUnit.EOL_COMMENT);
            if (comment != null && comment.contains("not yet defined as a Ghidra function")) {
                instruction.setComment(CodeUnit.EOL_COMMENT, comment.replace(
                    "not yet defined as a Ghidra function",
                    "recovered as a candidate Ghidra function; signature requires review"));
                println("UPDATED " + address);
            } else {
                println("SKIP " + address + ": comment absent or changed");
            }
        }
    }
}
