// Recover the startup system callback and adjacent orphaned vtable functions.
// No arguments previews changes and rolls back; "apply" commits the transaction.
// Save the program/project normally after applying. Does not alter the DLL.
// @category Shine
import java.util.Arrays;
import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.Address;
import ghidra.program.model.listing.Function;

public class RecoverStartupSystemCallbacks extends GhidraScript {
    private static final String HASH =
        "0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70";
    // Targets first, so Ghidra can recognize the following forwarding entries.
    private static final long[][] ENTRIES = {
        {0x10147b70L, 0x10147f98L},
        {0x10148030L, 0x10148045L},
        {0x10148050L, 0x101480a2L},
        {0x101480b0L, 0x101480d2L},
        {0x10130b00L, 0x10130b04L},
        {0x10130b10L, 0x10130b26L},
        {0x10130b30L, 0x10130b34L},
        {0x10130b40L, 0x10130b56L},
        {0x10130b60L, 0x10130b76L}
    };
    private static final String[] NAMES = {
        "SystemStartupConfigCandidate", "SystemLogMessageCandidate",
        "SystemFormattedMessageCandidate", "SystemMessageCandidate",
        "SystemStartupConfigForwarder", "SystemArgumentCallbackForwarder",
        "SystemLogMessageForwarder", "SystemMessageBoxCandidate",
        "SystemMessageBox2Candidate"
    };
    private static final byte[][] PREFIXES = {
        {0x56,0x57,(byte)0xb9,(byte)0xd0,(byte)0x95,0x19,0x10,(byte)0xe8},
        {(byte)0xa1,(byte)0xe0,(byte)0xcb,0x46,0x10,0x68,0x74,(byte)0x98},
        {(byte)0x8b,0x4c,0x24,0x04,(byte)0x81,(byte)0xec,0x00,0x08},
        {(byte)0xa1,(byte)0xe0,(byte)0xcb,0x46,0x10,0x56,(byte)0x8b,0x74},
        {(byte)0xe9,0x6b,0x70,0x01,0x00},
        {(byte)0x8b,0x44,0x24,0x0c,(byte)0x8b,0x54,0x24,0x08},
        {(byte)0xe9,(byte)0xfb,0x74,0x01,0x00},
        {(byte)0x8b,0x44,0x24,0x04,0x6a,0x30,0x68,0x20},
        {(byte)0x8b,0x44,0x24,0x04,0x6a,0x30,0x68,0x2c}
    };
    private static final long[][] POINTERS = {
        {0x1015c8b4L, 0x10130b00L},
        {0x1015beb0L, 0x10130b00L},
        {0x1015c984L, 0x10147b70L},
        {0x1015c8b8L, 0x10130b30L},
        {0x1015c988L, 0x10148030L}
    };

    @Override public void run() throws Exception {
        String[] args = getScriptArgs();
        if (args.length > 1 || (args.length == 1 && !"apply".equals(args[0])))
            throw new IllegalArgumentException("Use no arguments for preview, or 'apply'");
        boolean apply = args.length == 1;
        if (!HASH.equalsIgnoreCase(currentProgram.getExecutableSHA256()) ||
            currentProgram.getImageBase().getOffset() != 0x10000000L)
            throw new IllegalStateException("Wrong engine baseline or image base");
        for (long[] pointer : POINTERS)
            if (Integer.toUnsignedLong(currentProgram.getMemory().getInt(toAddr(pointer[0]))) != pointer[1])
                throw new IllegalStateException("Vtable pointer mismatch at " + toAddr(pointer[0]));
        for (int i = 0; i < ENTRIES.length; i++) {
            byte[] actual = new byte[PREFIXES[i].length];
            currentProgram.getMemory().getBytes(toAddr(ENTRIES[i][0]), actual);
            if (!Arrays.equals(actual, PREFIXES[i]))
                throw new IllegalStateException("Entry bytes differ: " + toAddr(ENTRIES[i][0]));
        }
        int transaction = currentProgram.startTransaction("Recover startup system callbacks");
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
                println((apply ? "CREATED " : "PREVIEW ") + entry + " " + function.getName());
            }
            commit = apply;
        } finally {
            currentProgram.endTransaction(transaction, commit);
        }
    }
}
