// Recover individually reviewed networking vtable entries. Default is preview.
// The optional argument "apply" commits the recovered functions to the open
// Ghidra program; save the program/project normally afterwards.
// @category Shine
import java.util.Arrays;
import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.Address;
import ghidra.program.model.listing.Function;

public class RecoverNetworkVtableFunctions extends GhidraScript {
    private static final String HASH =
        "0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70";

    // slot, entry, expected last instruction byte. These cover the known
    // transport/LAN vtables, not every networking function in the binary.
    private static final long[][] ENTRIES = {
        {0x101563d4L, 0x100054b0L, 0x10005577L},
        {0x101563d8L, 0x10005670L, 0x100059cbL},
        {0x1015bcd4L, 0x1012d990L, 0x1012da18L},
        {0x1015bd10L, 0x1012da20L, 0x1012da4cL},
        {0x1015bce8L, 0x1012dc00L, 0x1012dc3eL},
        {0x101563a4L, 0x10004960L, 0x10004998L},
        {0x101563acL, 0x10005d50L, 0x10005da3L},
        {0x101563b0L, 0x10005cf0L, 0x10005d4cL},
        {0x101563b4L, 0x10004f20L, 0x10004f6aL},
        {0x101563b8L, 0x100044c0L, 0x1000462bL},
        {0x101563bcL, 0x10004460L, 0x100044b6L},
        {0x101563c0L, 0x10004940L, 0x10004955L},
        {0x101563c4L, 0x10004900L, 0x10004938L},
        {0x101563c8L, 0x100059d0L, 0x10005b49L},
        {0x101563ccL, 0x10005490L, 0x1000549aL},
        {0x101563d0L, 0x100054a0L, 0x100054aaL},
        {0x1015bcd0L, 0x1012d940L, 0x1012d983L},
        {0x1015bcd8L, 0x1012da50L, 0x1012da71L},
        {0x1015bce0L, 0x1012da80L, 0x1012dac3L},
        {0x1015bcf0L, 0x1012dc40L, 0x1012dc7cL},
        {0x1015bcf4L, 0x1012dc80L, 0x1012dcf9L},
        {0x1015bcf8L, 0x1012dd00L, 0x1012dd6fL},
        {0x1015bcfcL, 0x1012dd70L, 0x1012dde1L},
        {0x1015bd00L, 0x1012ddf0L, 0x1012df20L},
        {0x1015bd04L, 0x1012df30L, 0x1012df69L},
        {0x1015bd08L, 0x1012df70L, 0x1012df86L},
        {0x1015bd0cL, 0x1012df90L, 0x1012dfa7L}
    };
    private static final byte[][] PREFIXES = {
        {(byte)0xa1,(byte)0xf4,(byte)0xcf,0x19,0x10,0x56},
        {(byte)0x83,(byte)0xec,0x14,0x33,(byte)0xc0,0x53},
        {(byte)0x83,(byte)0xec,0x14,0x56,0x6a,0x11},
        {0x56,0x57,(byte)0x8b,(byte)0xf1,0x33,(byte)0xff},
        {(byte)0x8b,0x44,0x24,0x10,(byte)0x8b,0x4c},
        {(byte)0xa1,0x4c,0x3b,0x19,0x10,0x56},
        {(byte)0x8b,0x15,0x4c,0x3b,0x19,0x10},
        {(byte)0xa1,0x4c,0x3b,0x19,0x10,0x53},
        {(byte)0x8b,0x15,0x4c,0x3b,0x19,0x10},
        {(byte)0xa1,0x60,0x1a,0x3b,0x10,(byte)0x83},
        {0x53,0x56,(byte)0x8b,0x74,0x24,0x0c},
        {(byte)0x8b,0x54,0x24,0x04,(byte)0x8b,0x0d},
        {(byte)0xa1,0x4c,0x3b,0x19,0x10,0x57},
        {(byte)0x83,(byte)0xec,0x10,0x56,0x57,(byte)0x8b},
        {(byte)0x8b,0x0d,0x2c,0x3b,0x19,0x10},
        {(byte)0x8b,0x0d,0x2c,0x3b,0x19,0x10},
        {(byte)0x8b,0x44,0x24,0x04,0x56,(byte)0x85},
        {(byte)0x8b,0x44,0x24,0x04,(byte)0x8b,(byte)0x91},
        {0x51,0x56,(byte)0x8b,(byte)0xf1,(byte)0x8b,(byte)0x86},
        {(byte)0x8b,0x44,0x24,0x04,0x56,(byte)0x8b},
        {(byte)0x83,(byte)0xec,0x10,(byte)0x8d,0x44,0x24},
        {0x51,0x53,(byte)0x8b,0x5c,0x24,0x10},
        {0x56,0x57,(byte)0x8b,0x7c,0x24,0x0c},
        {(byte)0x81,(byte)0xec,0x00,0x01,0x00,0x00},
        {(byte)0x8b,0x44,0x24,0x04,(byte)0x8b,0x4c},
        {(byte)0x8b,0x44,0x24,0x04,0x66,(byte)0x8b},
        {(byte)0x8b,0x44,0x24,0x08,0x50,(byte)0xff}
    };

    @Override public void run() throws Exception {
        String[] args = getScriptArgs();
        if (args.length > 1 || (args.length == 1 && !"apply".equals(args[0])))
            throw new IllegalArgumentException("Use no arguments for preview, or 'apply'");
        boolean apply = args.length == 1;
        if (!HASH.equalsIgnoreCase(currentProgram.getExecutableSHA256()) ||
            currentProgram.getImageBase().getOffset() != 0x10000000L)
            throw new IllegalStateException("Wrong engine baseline or image base");

        for (int i = 0; i < ENTRIES.length; i++) {
            long[] candidate = ENTRIES[i];
            Address slot = toAddr(candidate[0]);
            Address entry = toAddr(candidate[1]);
            if (Integer.toUnsignedLong(currentProgram.getMemory().getInt(slot)) != candidate[1])
                throw new IllegalStateException("Vtable entry mismatch at " + slot);
            byte[] actual = new byte[PREFIXES[i].length];
            currentProgram.getMemory().getBytes(entry, actual);
            if (!Arrays.equals(actual, PREFIXES[i]))
                throw new IllegalStateException("Entry bytes differ: " + entry);
            Function present = getFunctionContaining(entry);
            if (present != null) {
                if (!present.getEntryPoint().equals(entry) ||
                    !present.getBody().getMinAddress().equals(entry) ||
                    !present.getBody().getMaxAddress().equals(toAddr(candidate[2])))
                    throw new IllegalStateException("Conflicting existing function for " + entry +
                        ": " + present.getEntryPoint() + " body=" + present.getBody());
                println("SKIP " + entry + " already in " + present.getEntryPoint());
                continue;
            }
            int transaction = currentProgram.startTransaction("Recover network vtable entry");
            boolean commit = false;
            try {
                disassemble(entry);
                Function function = createFunction(entry, null);
                if (function == null)
                    throw new IllegalStateException("Cannot create function at " + entry);
                if (!function.getBody().getMinAddress().equals(entry) ||
                    !function.getBody().getMaxAddress().equals(toAddr(candidate[2])))
                    throw new IllegalStateException("Unexpected body for " + entry + ": " +
                        function.getBody() + ", expected end " + toAddr(candidate[2]));
                println((apply ? "CREATED " : "PREVIEW ") + entry + " body=" + function.getBody());
                commit = apply;
            } finally {
                currentProgram.endTransaction(transaction, commit);
            }
        }
    }
}
