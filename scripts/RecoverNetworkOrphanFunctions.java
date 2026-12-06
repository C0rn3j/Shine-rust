// Recover reviewed network callbacks and command/message handlers.
// No arguments previews all changes in a transaction that is rolled back.
// Pass "apply" to commit; save the program/project normally afterwards.
// @category Shine
import java.util.Arrays;
import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.Address;
import ghidra.program.model.listing.Function;

public class RecoverNetworkOrphanFunctions extends GhidraScript {
    private static final String HASH =
        "0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70";

    // Entry, expected last byte. Names describe behavior observed in assembly;
    // the two higher-level message handlers remain intentionally conservative.
    private static final long[][] ENTRIES = {
        {0x10002a90L, 0x10002b1eL},
        {0x10002b20L, 0x10002bf4L},
        {0x100031b0L, 0x100032d3L},
        {0x100032e0L, 0x1000346fL},
        {0x10003690L, 0x100036c5L},
        {0x10003700L, 0x10003723L},
        {0x10053750L, 0x100537beL},
        {0x10067880L, 0x1006796bL},
        {0x1013f1c0L, 0x1013f382L},
        {0x10141250L, 0x1014137bL}
    };
    private static final String[] NAMES = {
        "NetworkListenCommand", "NetworkMaxPlayersCommand",
        "NetworkConnectionSendScheduled", "NetworkConnectionPollScheduled",
        "NetworkMasterListRequestScheduled", "NetworkCopyLoopbackConnectRequest",
        "ServerQueueCurrentClientFormattedOpcode4",
        "BotBroadcastPlayerInfo",
        "NetworkPlayerNameCommand", "ServerBroadcastMessageCandidate"
    };
    private static final byte[][] PREFIXES = {
        {(byte)0xb9,(byte)0x98,(byte)0x8d,0x34,0x10,(byte)0xe8,0x56,0x18},
        {(byte)0xb9,(byte)0x98,(byte)0x8d,0x34,0x10,(byte)0xe8,(byte)0xc6,0x17},
        {(byte)0xa1,0x30,(byte)0xc7,0x19,0x10,0x56,(byte)0x85,(byte)0xc0},
        {(byte)0xa1,0x30,(byte)0xc7,0x19,0x10,0x56,0x33,(byte)0xf6},
        {(byte)0xa1,(byte)0xe8,(byte)0xcf,0x19,0x10,(byte)0x85,(byte)0xc0,0x74},
        {0x68,0x68,(byte)0xd0,0x19,0x10,(byte)0xe8,(byte)0x96,0x15},
        {(byte)0x8b,0x4c,0x24,0x04,(byte)0x81,(byte)0xec,0x00,0x04},
        {(byte)0xa1,(byte)0x90,0x7b,0x2a,0x10,0x53,0x55,0x33},
        {0x53,0x57,(byte)0xb9,(byte)0x98,(byte)0x8d,0x34,0x10,(byte)0xe8},
        {(byte)0xa1,(byte)0xf8,0x79,0x33,0x10,(byte)0x81,(byte)0xec,0x00}
    };
    private static final long[][] CALLBACK_POINTERS = {
        {0x10168760L, 0x100031b0L},
        {0x10168778L, 0x100032e0L},
        {0x10168790L, 0x10003690L}
    };

    @Override public void run() throws Exception {
        String[] args = getScriptArgs();
        if (args.length > 1 || (args.length == 1 && !"apply".equals(args[0])))
            throw new IllegalArgumentException("Use no arguments for preview, or 'apply'");
        boolean apply = args.length == 1;
        if (!HASH.equalsIgnoreCase(currentProgram.getExecutableSHA256()) ||
            currentProgram.getImageBase().getOffset() != 0x10000000L)
            throw new IllegalStateException("Wrong engine baseline or image base");

        for (long[] pointer : CALLBACK_POINTERS) {
            if (Integer.toUnsignedLong(currentProgram.getMemory().getInt(toAddr(pointer[0]))) != pointer[1])
                throw new IllegalStateException("Callback pointer mismatch at " + toAddr(pointer[0]));
        }
        for (int i = 0; i < ENTRIES.length; i++) {
            byte[] actual = new byte[PREFIXES[i].length];
            currentProgram.getMemory().getBytes(toAddr(ENTRIES[i][0]), actual);
            if (!Arrays.equals(actual, PREFIXES[i]))
                throw new IllegalStateException("Entry bytes differ: " + toAddr(ENTRIES[i][0]));
        }

        int transaction = currentProgram.startTransaction("Recover orphan network functions");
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
                        throw new IllegalStateException("Conflicting existing function for " +
                            entry + ": " + existing.getEntryPoint() + " body=" + existing.getBody());
                    println("SKIP " + entry + " existing " + existing.getName());
                    continue;
                }
                disassemble(entry);
                Function function = createFunction(entry, NAMES[i]);
                if (function == null)
                    throw new IllegalStateException("Cannot create function at " + entry);
                if (!function.getBody().getMinAddress().equals(entry) ||
                    !function.getBody().getMaxAddress().equals(end))
                    throw new IllegalStateException("Unexpected body for " + entry + ": " +
                        function.getBody() + ", expected end " + end);
                println((apply ? "CREATED " : "PREVIEW ") + entry + " " +
                    function.getName() + " body=" + function.getBody());
            }
            commit = apply;
        } finally {
            currentProgram.endTransaction(transaction, commit);
        }
    }
}
