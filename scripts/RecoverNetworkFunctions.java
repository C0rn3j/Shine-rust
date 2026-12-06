// Recover two vtable-only candidates after verifying their identity and bytes.
// Run on a disposable project first; review function bodies before saving.
// @category Shine
import java.util.Arrays;
import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.Address;
import ghidra.program.model.listing.Function;

public class RecoverNetworkFunctions extends GhidraScript {
    private static final String HASH =
        "0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70";
    private static final long[] ENTRIES = {0x10004890L, 0x1012d500L};
    private static final byte[][] PREFIXES = {
        {(byte)0xa1, (byte)0xec, 0x12, 0x1a, 0x10, 0x68, 0x70, 0x46},
        {(byte)0xa1, 0x60, 0x1a, 0x3b, 0x10, (byte)0x81, (byte)0xec, 0x10}
    };

    @Override public void run() throws Exception {
        if (!HASH.equalsIgnoreCase(currentProgram.getExecutableSHA256()) ||
            currentProgram.getImageBase().getOffset() != 0x10000000L)
            throw new IllegalStateException("Wrong engine baseline or image base");

        for (int i = 0; i < ENTRIES.length; i++) {
            Address address = toAddr(ENTRIES[i]);
            byte[] actual = new byte[PREFIXES[i].length];
            currentProgram.getMemory().getBytes(address, actual);
            if (!Arrays.equals(actual, PREFIXES[i]))
                throw new IllegalStateException("Entry bytes differ: " + address);
            Function existing = getFunctionContaining(address);
            if (existing != null) {
                println("SKIP " + address + ": already in " + existing.getName());
                continue;
            }
            if (!disassemble(address)) {
                println("SKIP " + address + ": disassembly failed");
                continue;
            }
            Function function = createFunction(address, null);
            if (function == null) {
                println("SKIP " + address + ": function creation failed");
                continue;
            }
            println("CREATED " + address + " body=" + function.getBody());
        }
    }
}
