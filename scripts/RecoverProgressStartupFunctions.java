// Recover two startup functions referenced by the ShineEng progress manifest.
// No arguments previews the transaction and rolls it back; "apply" commits it.
// Save the program after applying. This does not modify the original DLL.
// @category Shine
import java.util.Arrays;
import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.Address;
import ghidra.program.model.listing.Function;

public class RecoverProgressStartupFunctions extends GhidraScript {
    private static final String HASH =
        "0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70";
    // Both ranges end before the next independently defined function.
    private static final long[][] ENTRIES = {
        {0x1013c280L, 0x1013c302L},
        {0x10147310L, 0x1014751bL}
    };
    private static final String[] NAMES = {
        "OpenSystemDevicesCandidate", "ParseInputBindingConfigEntryCandidate"
    };
    private static final byte[][] PREFIXES = {
        {(byte)0xa1,(byte)0xe0,(byte)0xcb,0x46,0x10,0x56,(byte)0x8b,(byte)0xf1},
        {(byte)0x81,(byte)0xec,(byte)0x8c,0x01,0x00,0x00,0x53,0x55}
    };

    @Override public void run() throws Exception {
        String[] args = getScriptArgs();
        if (args.length > 1 || (args.length == 1 && !"apply".equals(args[0])))
            throw new IllegalArgumentException("Use no arguments for preview, or 'apply'");
        boolean apply = args.length == 1;
        if (!HASH.equalsIgnoreCase(currentProgram.getExecutableSHA256()) ||
            currentProgram.getImageBase().getOffset() != 0x10000000L)
            throw new IllegalStateException("Wrong engine baseline or image base");

        // LoadInputBindingsFromConfig pushes the input callback's address.
        byte[] callbackPush = {(byte)0x68, 0x10, 0x73, 0x14, 0x10};
        byte[] actualPush = new byte[callbackPush.length];
        currentProgram.getMemory().getBytes(toAddr(0x10147888L), actualPush);
        if (!Arrays.equals(callbackPush, actualPush))
            throw new IllegalStateException("Input callback reference differs");
        for (int i = 0; i < ENTRIES.length; i++) {
            byte[] actual = new byte[PREFIXES[i].length];
            currentProgram.getMemory().getBytes(toAddr(ENTRIES[i][0]), actual);
            if (!Arrays.equals(actual, PREFIXES[i]))
                throw new IllegalStateException("Entry bytes differ: " + toAddr(ENTRIES[i][0]));
        }

        int transaction = currentProgram.startTransaction("Recover progress startup functions");
        boolean commit = false;
        try {
            for (int i = 0; i < ENTRIES.length; i++) {
                monitor.checkCancelled();
                Address entry = toAddr(ENTRIES[i][0]);
                Address end = toAddr(ENTRIES[i][1]);
                Function existing = getFunctionContaining(entry);
                if (existing != null) {
                    if (!existing.getEntryPoint().equals(entry) ||
                        !existing.getBody().getMinAddress().equals(entry) ||
                        !existing.getBody().getMaxAddress().equals(end))
                        throw new IllegalStateException("Conflicting existing function at " + entry);
                    println("SKIP " + entry + " existing " + existing.getName());
                    continue;
                }
                disassemble(entry);
                Function function = createFunction(entry, NAMES[i]);
                if (function == null || !function.getBody().getMinAddress().equals(entry) ||
                    !function.getBody().getMaxAddress().equals(end))
                    throw new IllegalStateException("Unexpected function body at " + entry);
                println((apply ? "CREATED " : "PREVIEW ") + entry + " " +
                    function.getName() + " body=" + function.getBody());
            }
            commit = apply;
        } finally {
            currentProgram.endTransaction(transaction, commit);
        }
    }
}
