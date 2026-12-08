// Preview and recover missing queued-fan functions in the exact RendOGL.dll.
// No arguments: create in a transaction, print bodies, then roll back.
// "apply": commit only if every candidate succeeds; save the project afterwards.
// Review preview bodies, especially callback switch tables, before applying.
// This is a bounded inventory, not a scan of all undefined functions.
// @category Shine
import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.Address;
import ghidra.program.model.listing.Function;

public class RecoverRendOGLFanFunctions extends GhidraScript {
    private static final String HASH =
        "24aea8b78d580fd190ab4ae786e0ad879e88ed648dbd0d74259a0f9bb6cae493";
    private static final long VTABLE_3D = 0x2009000cL;
    private static final long VTABLE_2D = 0x2009004cL;
    private static final long[] SLOTS_3D = {
        0x200412d0L, 0x20028f60L, 0x2006e950L, 0x2006e970L,
        0x2000c5d0L, 0x2000c5d0L, 0x2000e2c0L, 0x2000c5f0L,
        0x200294b0L, 0x2000e260L, 0x2000e280L, 0x2000e2a0L,
        0x2000e2b0L, 0x2000e2c0L, 0x2001cb10L, 0x2000e2d0L
    };
    private static final long[] SLOTS_2D = {
        0x200412d0L, 0x200295c0L, 0x2006e950L, 0x2006e970L,
        0x2000c5d0L, 0x2000c5d0L, 0x2000e2c0L, 0x2000c5f0L,
        0x20029970L, 0x2000e260L, 0x2000e280L, 0x2000e2a0L,
        0x2000e2b0L, 0x2000e2c0L, 0x2001cb10L, 0x2000e2d0L
    };
    // Distinct entry points only. Bounds exclude adjacent code and jump-table data.
    // 0x2001cb10 is deliberately excluded: it belongs to an existing disjoint
    // Unwind@2008c0d0 body and requires separate manual analysis.
    private static final long[][] ENTRIES = {
        {0x20028f00L, 0x20028f29L}, {0x20028f30L, 0x20028f5dL},
        {0x20028f60L, 0x200292faL}, {0x20029480L, 0x200294a2L},
        {0x20029560L, 0x20029589L}, {0x20029590L, 0x200295bdL},
        {0x200295c0L, 0x20029908L}, {0x20029940L, 0x20029962L},
        {0x2006e950L, 0x2006e954L}, {0x2006e970L, 0x2006e974L},
        {0x2000c5d0L, 0x2000c5d2L}, {0x2000c5f0L, 0x2000c5f4L},
        {0x2000e260L, 0x2000e27fL}, {0x2000e280L, 0x2000e29fL},
        {0x2000e2a0L, 0x2000e2afL}, {0x2000e2b0L, 0x2000e2bfL},
        {0x2000e2c0L, 0x2000e2c2L}, {0x2000e2d0L, 0x2000e2d7L}
    };

    private void verifyTable(long base, long[] targets) throws Exception {
        for (int i = 0; i < targets.length; i++) {
            Address slot = toAddr(base + i * 4);
            long actual = Integer.toUnsignedLong(currentProgram.getMemory().getInt(slot));
            if (actual != targets[i])
                throw new IllegalStateException("Vtable mismatch at " + slot);
        }
    }

    private void verifyBytes(long address, int... expected) throws Exception {
        for (int i = 0; i < expected.length; i++) {
            int actual = currentProgram.getMemory().getByte(toAddr(address + i)) & 0xff;
            if (actual != expected[i])
                throw new IllegalStateException("Code mismatch at " + toAddr(address + i));
        }
    }

    @Override public void run() throws Exception {
        String[] args = getScriptArgs();
        if (args.length > 1 || (args.length == 1 && !"apply".equals(args[0])))
            throw new IllegalArgumentException("Use no arguments for preview, or 'apply'");
        boolean apply = args.length == 1;
        if (!HASH.equalsIgnoreCase(currentProgram.getExecutableSHA256()) ||
            currentProgram.getImageBase().getOffset() != 0x20000000L)
            throw new IllegalStateException("Wrong RendOGL baseline or image base");
        verifyTable(VTABLE_3D, SLOTS_3D);
        verifyTable(VTABLE_2D, SLOTS_2D);
        // Verify array initializers explicitly name the constructors and arrays.
        verifyBytes(0x20028f00L, 0x68,0x00,0xe2,0x00,0x20,0x68,0x80,0x94,0x02,0x20);
        verifyBytes(0x20029560L, 0x68,0x00,0xe2,0x00,0x20,0x68,0x40,0x99,0x02,0x20);
        verifyBytes(0x20029487L, 0xc7,0x00,0x0c,0x00,0x09,0x20);
        verifyBytes(0x20029947L, 0xc7,0x00,0x4c,0x00,0x09,0x20);

        Function shared = getFunctionContaining(toAddr(0x2001cb10L));
        println("MANUAL REVIEW 2001cb10 shared vtable slot +0x38: " +
            (shared == null ? "not in a defined function" :
             shared.getName() + " entry=" + shared.getEntryPoint() +
             " body=" + shared.getBody()) +
            "; excluded from recovery");

        int transaction = currentProgram.startTransaction("Recover RendOGL fan functions");
        boolean commit = false;
        int created = 0, skipped = 0, conflicts = 0;
        try {
            for (long[] candidate : ENTRIES) {
                monitor.checkCancelled();
                Address entry = toAddr(candidate[0]);
                Address last = toAddr(candidate[1]);
                Function existing = getFunctionContaining(entry);
                if (existing != null) {
                    if (existing.getEntryPoint().equals(entry)) {
                        println("SKIP " + entry + " existing " + existing.getName() +
                            " body=" + existing.getBody());
                        skipped++;
                    } else {
                        println("CONFLICT " + entry + " inside " + existing.getEntryPoint() +
                            " body=" + existing.getBody());
                        conflicts++;
                    }
                    continue;
                }
                if (!disassemble(entry)) {
                    println("CONFLICT " + entry + " cannot disassemble");
                    conflicts++;
                    continue;
                }
                Function function = createFunction(entry, null);
                if (function == null || !function.getEntryPoint().equals(entry)) {
                    println("CONFLICT " + entry + " cannot create function");
                    conflicts++;
                    continue;
                }
                if (function.getBody().getMinAddress().compareTo(entry) < 0 ||
                    function.getBody().getMaxAddress().compareTo(last) > 0) {
                    println("CONFLICT " + entry + " body exceeds allowed end " + last +
                        " body=" + function.getBody());
                    conflicts++;
                    continue;
                }
                println((apply ? "CREATED " : "PREVIEW ") + entry +
                    " body=" + function.getBody());
                created++;
            }
            println("SUMMARY created=" + created + " existing=" + skipped +
                " conflicts=" + conflicts + " mode=" + (apply ? "apply" : "preview"));
            if (apply && conflicts != 0)
                throw new IllegalStateException("Conflicts detected; all changes rolled back");
            commit = apply;
        } finally {
            currentProgram.endTransaction(transaction, commit);
        }
    }
}
